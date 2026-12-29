//! Airfield sequences for AI aircraft: waiting, taxi, takeoff, marshal,
//! approach, landing, rollout and parking.
//!
//! The behaviour is specified in
//! [`docs/spec/ai-airfield.md`](../../../../docs/spec/ai-airfield.md) from the
//! recovered retail takeoff and landing handlers (source points in
//! `docs/formats/ai.md`, "Airfield takeoff and landing sequences") and the
//! manual. Every constant below names its provenance: `spec-derived` (retail
//! handler or manual page) or `fitted` (agent decision, 2026-09-23), with the
//! retail value alongside where the hybrid flight model cannot hold it.
//!
//! [`Sequence::step`] is pure and deterministic: it reads one [`Situation`]
//! and returns one [`Command`]. The mission evaluates the retail gates (turn,
//! runway free, earlier wing members down, parking slot) and passes them in.

use super::controller::Activity;
use crate::airport::{ApproachEnd, Runway};
use crate::runway_wind::FEET_PER_SECOND_PER_KNOT as KNOT;
use tore_formats::aircraft::AircraftId;

/// A copyable view of one runway, enough for an AI aircraft to line up, take
/// off from and land on it. Built from the host's [`Runway`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunwayView {
    /// Airport identity, as used by the tower service.
    pub airport: u32,
    /// Runway object identity.
    pub object: u32,
    /// Runway centre on the approach centerline, feet.
    pub center: [f64; 3],
    /// Primary (near-end) departure heading, radians, clockwise from +Z.
    pub heading: f64,
    pub length_ft: f64,
    pub elevation_ft: f64,
    /// The airport's own taxi, takeoff, landing and parking points, when its
    /// STRIP shape supplies them.
    pub anchors: Option<AirfieldAnchors>,
}

/// World positions (feet) of one airport's STRIP template points, in the
/// roles recovered in `docs/formats/native-strip.md`. Headings are radians,
/// clockwise from +Z.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirfieldAnchors {
    /// Box 0x25 (parking-area exit) then 0x26, 0x27, 0x28 (taxiway legs; 0x28
    /// sits on the extended centerline behind the takeoff spot).
    pub taxi_out: [[f64; 3]; 4],
    /// Box 0x11.
    pub takeoff_spot: [f64; 3],
    pub takeoff_heading: f64,
    /// Box 0x12: landing aim point and centre of the marshal square.
    pub landing_point: [f64; 3],
    pub landing_heading: f64,
    /// Boxes 0x29 (rollout end), 0x2a (runway exit), 0x2b (return taxiway),
    /// 0x2c (parking-area entry).
    pub taxi_in: [[f64; 3]; 4],
    /// Boxes 0x19..0x21: nine parking slots.
    pub parking: [[f64; 3]; 9],
    /// Parked heading: airport heading plus 90 degrees.
    pub parking_heading: f64,
}

impl From<&Runway> for RunwayView {
    fn from(runway: &Runway) -> Self {
        Self {
            airport: runway.airport,
            object: runway.object,
            center: runway.approach_center,
            heading: runway.heading,
            length_ft: runway.length_ft,
            elevation_ft: runway.elevation_ft,
            anchors: None,
        }
    }
}

impl RunwayView {
    pub fn with_anchors(mut self, anchors: Option<AirfieldAnchors>) -> Self {
        self.anchors = anchors;
        self
    }
    /// Threshold point of either end, at runway elevation.
    pub fn threshold(&self, end: ApproachEnd) -> [f64; 3] {
        let sign = if end == ApproachEnd::Near { -1. } else { 1. };
        [
            self.center[0] + self.heading.sin() * self.length_ft * 0.5 * sign,
            self.elevation_ft,
            self.center[2] + self.heading.cos() * self.length_ft * 0.5 * sign,
        ]
    }

    /// Heading for a departure or approach toward the given end's opposite.
    pub fn heading_from(&self, end: ApproachEnd) -> f64 {
        if end == ApproachEnd::Near {
            self.heading
        } else {
            (self.heading + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU)
        }
    }
}

/// How an AI aircraft begins the mission on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroundStart {
    pub runway: RunwayView,
    /// The end the wing departs from.
    pub end: ApproachEnd,
    /// Departure order within the wing: the leader is 0, so the first AI
    /// wingman of a human-led wing is 1.
    pub order: u8,
}

/// Where an aircraft is within an airfield sequence. Airborne free flight is
/// the absence of a phase. Retail B48 state numbers are in brackets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    /// [1] Stopped with brakes set until its turn and a free runway.
    Waiting,
    /// [2..5] Taxiing out along the airport's taxi anchors.
    Taxi,
    /// [6] Lining up on the runway centerline at the takeoff spot.
    LineUp,
    /// [0x11] Takeoff roll and rotation.
    TakeoffRoll,
    /// [0x12] Climbing out on runway heading.
    ClimbOut,
    /// Private route toward the airport before the landing hand-off. Free
    /// flight [0x1f] for the warning gates.
    Inbound,
    /// [0x13] Holding in the marshal square until cleared to land.
    Marshal,
    /// [0x14] Flying the three approach gates, gear down.
    Approach,
    /// [0x15] Final descent to the landing point.
    Final,
    /// [0x17] Braking on the runway after touchdown.
    Rollout,
    /// [0x1b..0x1e] Taxiing clear of the runway toward parking.
    TaxiClear,
    /// [0x1a] Parked for good.
    Parked,
    /// [0xa] A vertical type on its spot, 5 s before it lifts off (slice H2).
    VerticalHold,
    /// [0xb] Climbing straight up at 25 ft/s.
    VerticalClimb,
    /// [0xc] A vectoring jet accelerating from its vertical climb into
    /// wingborne flight.
    Transition,
    /// [0x18] A vertical type slowing from the last approach gate to a hover
    /// over the landing point.
    HoverApproach,
    /// [0x18] The vertical descent to the landing point, or onto a parking
    /// slot at the end of an air taxi.
    VerticalDescent,
    /// [0x18] On the ground at the landing point, 5 s before it moves on.
    Settle,
    /// A helicopter or the V-22 air taxiing to its parking slot (the lead's
    /// default, accepted by John on 2026-10-12).
    AirTaxi,
}

impl Phase {
    /// The B47 warning gate reads takeoff, early-approach and late-landing
    /// states from this.
    pub fn flight_state(self) -> super::threat::FlightState {
        use super::threat::FlightState;
        match self {
            Self::Waiting
            | Self::Taxi
            | Self::LineUp
            | Self::TakeoffRoll
            | Self::ClimbOut
            | Self::VerticalHold
            | Self::VerticalClimb
            | Self::Transition => FlightState::TakingOff,
            Self::Inbound => FlightState::Free,
            Self::Marshal | Self::Approach => FlightState::EarlyApproach,
            Self::Final
            | Self::Rollout
            | Self::TaxiClear
            | Self::Parked
            | Self::HoverApproach
            | Self::VerticalDescent
            | Self::Settle
            | Self::AirTaxi => FlightState::LateLanding,
        }
    }
}

/// How an aircraft takes off and lands (slice H2, docs/spec/ai-airfield.md
/// "Vertical takeoff and landing"). Retail sends a helicopter (type flag 8)
/// and a STOVL jet to their own takeoff and landing states.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lift {
    /// A runway takeoff and landing.
    #[default]
    Conventional,
    /// The helicopters and the V-22: a vertical takeoff from where it
    /// stands, with no taxi, and a vertical landing at the landing point
    /// followed by an air taxi to its parking slot.
    Rotor,
    /// An AV-8 or Yak-141 light enough to hover: it taxis to the takeoff
    /// spot and takes off vertically, lands vertically at the landing point
    /// and taxis to its parking slot.
    Jet,
    /// An AV-8 or Yak-141 too heavy to hover: retail's short takeoff
    /// (nozzles 60, 40 and 20 degrees) and a runway landing.
    ShortJet,
}

impl Lift {
    /// Takes off and lands vertically.
    pub fn vertical(self) -> bool {
        matches!(self, Self::Rotor | Self::Jet)
    }
}

/// Lift controls an airfield phase sets directly, on top of its control:
/// the collective of a helicopter or the V-22 and the nozzle angle of a
/// vectoring jet, degrees from aft, and the engine switch (a parked
/// helicopter shuts down, slice HF1). `None` leaves the demand where it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LiftDemand {
    pub collective: Option<f64>,
    pub nozzle_deg: Option<f64>,
    pub engine: Option<bool>,
}

/// Why an aircraft is landing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LandingReason {
    /// Bug out: return to base and stop answering orders.
    BugOut,
    /// The player ordered the wing to land at a chosen airport.
    Ordered,
    /// Bingo fuel.
    Fuel,
    /// An AI wingman joining its landing leader (B48 join-landing).
    JoinLeader,
    /// An autonomous return caused by a live system fault.
    Damage,
}

impl LandingReason {
    /// Whether a later disengage or formation order cancels this landing
    /// while it is still in the early approach (fitted, agent decision
    /// 2026-09-23). Bug out, fuel and damage landings cannot be cancelled.
    pub fn cancellable(self) -> bool {
        matches!(self, Self::Ordered | Self::JoinLeader)
    }
}

/// A landing request carried on the wing channel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LandingOrder {
    pub runway: RunwayView,
    pub reason: LandingReason,
}

// ---------------------------------------------------------------------------
// Takeoff numbers.

/// Spec-derived (hold state, 0x4bb314): the takeoff gates are re-tested every
/// 5 s while waiting; the marshal clearance is re-tested on the same cadence.
pub const GATE_RECHECK_S: f64 = 5.0;
/// Spec-derived (airport taxi speed +0xf9): 50 ft/s, 30 kt.
pub const TAXI_SPEED_FPS: f64 = 50.0;
/// Fitted taxi throttle limit. Since BMB-AI (2026-11-16) an aircraft whose
/// wheels resist more than 0.2 throttle can overcome (the B-52's rolling
/// deceleration is 4.8 ft/s squared, 0.53 throttle of its eight engines at
/// 488,000 lb; 0.4 sat at its spot for 15 minutes) adds that throttle to the
/// taxi law and may use all of it: [`Situation::taxi_throttle_floor`].
pub const TAXI_THROTTLE_MAX: f64 = 0.4;
/// Spec-derived: a quarter of the taxi speed when 5 to 45 degrees off the
/// line-up aim. Retail stops and pivots at 45 degrees or more; the hybrid
/// ground model cannot turn a stopped aircraft, so it creeps round at this
/// speed instead (fitted).
pub const SLOW_TAXI_FPS: f64 = 12.5;
pub const PIVOT_HEADING_DEG: f64 = 45.0;
pub const ALIGNED_HEADING_DEG: f64 = 5.0;
/// Spec-derived: within this distance of the takeoff spot the taxiway legs
/// are skipped (and, with anchors, only the turn gate applies).
pub const SPOT_SHORTCUT_FT: f64 = 475.0;
/// Spec-derived: an aircraft on the ground this close to the takeoff spot
/// keeps the runway from being free.
pub const SPOT_OCCUPIED_FT: f64 = 125.0;
/// Spec-derived: further than this from the spot while lining up, go back
/// to waiting.
pub const LINEUP_RESET_FT: f64 = 26_400.0;
/// Spec-derived: a taxiway leg ends within 50 ft of the line through its
/// anchor running 10000 ft back along the reversed runway heading.
pub const LEG_LINE_TOLERANCE_FT: f64 = 50.0;
pub const LEG_LINE_LENGTH_FT: f64 = 10_000.0;
/// Spec-derived: on the centerline within 50 ft, taxi straight to the spot
/// and stop within 10 ft; otherwise aim 50 ft closer along the centerline.
pub const CENTERLINE_TOLERANCE_FT: f64 = 50.0;
pub const SPOT_STOP_FT: f64 = 10.0;
pub const LINEUP_AIM_STEP_FT: f64 = 50.0;
/// Fitted fallback without airport anchors: the line-up spot is on the
/// centerline this far ahead of the aircraft's parking place.
pub const LINEUP_AHEAD_FT: f64 = 200.0;
/// Spec-derived roll: full power for 5 s after reaching minimum speed, then
/// 4 s with the nose 4 degrees above the path (+0x10b).
pub const ROLL_FULL_POWER_S: f64 = 5.0;
pub const ROTATION_S: f64 = 4.0;
pub const ROTATION_NOSE_DEG: f64 = 4.0;
/// Fitted: an aircraft still on its wheels after the rotation window asks
/// for this much nose instead. Retail moves on to the climb regardless.
pub const LATE_ROTATION_NOSE_DEG: f64 = 8.0;
/// Fitted: an afterburning aircraft lights the burner only when it passes
/// this fraction of the runway still below minimum speed. Retail burner use
/// during the roll is unknown.
pub const BURNER_RUNWAY_FRACTION: f64 = 0.5;
/// Spec-derived: climb-out flight path (+0x10b cap) and its end height above
/// terrain, where gear and flaps come up and free flight resumes.
pub const CLIMB_OUT_PITCH_DEG: f64 = 4.0;
pub const CLIMB_OUT_COMPLETE_AGL_FT: f64 = 650.0;
/// Fitted safety: the climb-out ends this long after liftoff in any case.
pub const CLIMB_OUT_TIMEOUT_S: f64 = 90.0;
/// Spec-derived: the human player counts as on its takeoff roll (state
/// 0x11) from this ground speed.
pub const PLAYER_ROLLING_FPS: f64 = 7.0;

// ---------------------------------------------------------------------------
// Vertical takeoff and landing numbers (slice H2).

/// Spec-derived (state 0xa): a vertical type holds 5 s on its spot before
/// it lifts off, and (state 0x18) 5 s on the ground after a vertical
/// landing.
pub const VERTICAL_HOLD_S: f64 = 5.0;
/// Spec-derived (state 0xb): the vertical climb, ft/s, and where it ends
/// above the ground: 500 ft for a helicopter, which then finishes, and
/// 800 ft for a jet, which accelerates.
pub const VERTICAL_CLIMB_FPS: f64 = 25.0;
pub const ROTOR_CLIMB_AGL_FT: f64 = 500.0;
pub const JET_CLIMB_AGL_FT: f64 = 800.0;
/// Fitted: the climb counts as done this close below its height, and ends
/// this long after liftoff in any case.
pub const CLIMB_REACHED_FT: f64 = 25.0;
pub const VERTICAL_CLIMB_TIMEOUT_S: f64 = 60.0;
/// Spec-derived (state 0xc): a jet accelerates to its minimum speed plus
/// 73 ft/s before it is wingborne. Fitted: it gives up after this long.
pub const TRANSITION_MARGIN_FPS: f64 = 73.0;
/// Fitted (agent decision, slice H2): the jet's hover law holds the nozzles
/// at 60 degrees or more, which cannot carry it to wingborne speed, so at
/// this share of its minimum speed the wingborne steering takes over, at
/// full power on a gentle climb, and the nozzles go aft from 60 degrees to
/// none as the speed builds to the end of the transition.
pub const TRANSITION_HANDOVER_SHARE: f64 = 0.6;
pub const TRANSITION_CLIMB_DEG: f64 = 2.0;
pub const TRANSITION_TIMEOUT_S: f64 = 60.0;
/// Spec-derived short takeoff (states 0xd..0x10): a 10 degree climb to
/// 250 ft above the ground, nozzles at 60, 40 and 20 degrees.
pub const SHORT_CLIMB_DEG: f64 = 10.0;
pub const SHORT_CLIMB_AGL_FT: f64 = 250.0;
pub const SHORT_NOZZLES_DEG: [f64; 3] = [60.0, 40.0, 20.0];
/// Fitted: on the short takeoff roll the nozzles come down to their first
/// angle at this share of the minimum speed (retail rolls to the minimum
/// speed with them down already; the hybrid jet would then lift off at a
/// crawl and settle back).
pub const SHORT_NOZZLE_SPEED_SHARE: f64 = 0.7;
/// Fitted (agent decision, 2026-10-12): a jet hovers when its engines hold
/// its weight vertically at no more than this throttle; heavier, it makes
/// a short takeoff or a runway landing (the manual: "fully loaded ... never
/// be able to fully hover").
pub const HOVER_THROTTLE_LIMIT: f64 = 0.9;
/// Spec-derived: nozzles vertical for the hold, aft once wingborne.
pub const HOVER_NOZZLE_DEG: f64 = 90.0;
/// Spec-derived (state 0x13): a helicopter's marshal square has corners
/// 10,000 ft out (inside half that, the +X+Z corner), and it holds at
/// (3 maximum + corner) / 4.
pub const ROTOR_MARSHAL_DISTANCE_FT: f64 = 10_000.0;
pub const ROTOR_MARSHAL_INNER_FT: f64 = 5_000.0;
/// Fitted (agent decision, 2026-10-12): a helicopter holds this high above
/// the airfield, plus [`ROTOR_MARSHAL_STEP_FT`] per wing position. Retail's
/// helicopter marshal height is not recovered; the fighters' 6,000 ft plus
/// 1,000 ft per position would send a helicopter up to 8,000 ft to land.
pub const ROTOR_MARSHAL_AGL_FT: f64 = 2_000.0;
pub const ROTOR_MARSHAL_STEP_FT: f64 = 500.0;
/// Spec-derived (state 0x14 for vertical types): the gates stand 500 ft
/// higher, a fourth gate stands 6,000 ft out, and a helicopter flies them
/// at no more than 146 ft/s (86 kt).
pub const VERTICAL_GATE_RAISE_FT: f64 = 500.0;
pub const FOURTH_GATE_FT: f64 = 6_000.0;
pub const VERTICAL_GATE_SPEED_FPS: f64 = 146.0;
/// Fitted: the gate a helicopter's approach begins at ([`Sequence::first_gate`]).
pub const ROTOR_FIRST_GATE: usize = 2;
/// Fitted: from the last gate a vertical type slows to a hover over the
/// landing point at this deceleration, and starts down within this of it
/// and this slow.
pub const HOVER_DECELERATION_FPS2: f64 = 4.0;
pub const OVER_POINT_FT: f64 = 50.0;
pub const OVER_POINT_FPS: f64 = 10.0;
/// Spec-derived (state 0x18): retail's vertical descent is 50 ft/s.
/// Fitted (agent decision, slice H2): the hybrid physics cannot arrest that
/// near the ground (an AH-64 at full collective makes 1.05 g and touched
/// down at 28 ft/s, an AV-8 at 26 ft/s), so every vertical type comes down
/// at no more than [`JET_DESCENT_FPS`], 20 ft/s, sinks no faster than a
/// twentieth of its wheel height a second, and no slower than 5 ft/s, so it
/// arrives at half the shared touchdown rule's 10 ft/s
/// (docs/spec/touchdown.md).
pub const VERTICAL_DESCENT_FPS: f64 = 50.0;
pub const JET_DESCENT_FPS: f64 = 20.0;
/// Fitted: the descent's sink builds up at this rate, ft/s², from the
/// hover, so the throttle or collective is not chopped at once.
pub const DESCENT_RAMP_FPS2: f64 = 5.0;
pub const DESCENT_SHARE_PER_S: f64 = 0.05;
pub const TOUCHDOWN_SINK_FPS: f64 = 5.0;
/// Fitted: below this wheel height the descent goes on only while the
/// shared touchdown rule would accept a touchdown now; otherwise it holds
/// its height until it would.
pub const TOUCHDOWN_CHECK_FT: f64 = 30.0;
/// Fitted: the descent is set at this wheel height below the ground, so
/// it ends on the wheels.
pub const SET_DOWN_FT: f64 = -10.0;
/// Fitted: the air taxi to parking flies this high, at most this fast
/// (15 kt), and sets down within this of the slot.
pub const AIR_TAXI_AGL_FT: f64 = 20.0;
pub const AIR_TAXI_FPS: f64 = 25.0;
pub const AIR_TAXI_REACHED_FT: f64 = 15.0;
/// Fitted: a vertical type holds its heading toward a target farther than
/// this, and the target's heading closer in.
pub const AIR_TAXI_TURN_FT: f64 = 100.0;
/// Fitted: the hover laws close a vertical climb's or descent's point at
/// no more than this, ft/s.
pub const HOVER_CREEP_FPS: f64 = 10.0;

// ---------------------------------------------------------------------------
// Landing numbers.

/// Spec-derived: nine parking slots per airport (boxes 0x19..0x21).
pub const PARKING_SLOTS: u32 = 9;

/// Fitted (agent, 2026-12-27): a parking slot is in the way of the taxi in
/// to another when its centre lies within this distance of the straight
/// last leg, from the parking-area entry to that slot. Slots at Southampton
/// stand about 250 ft apart along the leg.
pub const PARKING_PATH_CLEARANCE_FT: f64 = 100.0;

/// The parking slot a conventional landing takes as it clears the runway
/// (2026-12-27): slots are taken in landing order, not in the order the
/// aircraft left the marshal, since the traffic pattern lets a later one
/// land first. `taken` are the slots held by aircraft already on the ground
/// at this airport (parked, taxiing in or waiting to depart). Of the slots
/// not taken whose last taxi leg (parking-area entry to slot) passes no
/// taken slot, the one in the way of the fewest other free slots' legs, so
/// the aircraft behind can still reach theirs; ties to the lowest. Else the
/// lowest slot not taken; else `own` (the one reserved at the marshal).
pub fn clear_slot(
    anchors: Option<&AirfieldAnchors>,
    taken: &[u32],
    own: Option<u32>,
) -> Option<u32> {
    let free: Vec<u32> = (0..PARKING_SLOTS).filter(|j| !taken.contains(j)).collect();
    let Some(a) = anchors else {
        return free.first().copied().or(own);
    };
    let entry = a.taxi_in[3];
    let at = |i: u32| a.parking[i.min(PARKING_SLOTS - 1) as usize];
    // Whether slot `i` stands in the way of the last taxi leg to `j`.
    let blocks = |i: u32, j: u32| {
        i != j && segment_distance(at(i), entry, at(j)) <= PARKING_PATH_CLEARANCE_FT
    };
    free.iter()
        .copied()
        .filter(|&j| taken.iter().all(|&i| !blocks(i, j)))
        .min_by_key(|&j| (free.iter().filter(|&&k| blocks(j, k)).count(), j))
        .or_else(|| free.first().copied())
        .or(own)
}

/// Whether the last taxi leg to slot `j` passes one of `taken`
/// ([`PARKING_PATH_CLEARANCE_FT`]); for the airfield audit and tests.
pub fn parking_leg_blocked(anchors: &AirfieldAnchors, taken: &[u32], j: u32) -> bool {
    let at = |i: u32| anchors.parking[i.min(PARKING_SLOTS - 1) as usize];
    taken.iter().any(|&i| {
        i != j && segment_distance(at(i), anchors.taxi_in[3], at(j)) <= PARKING_PATH_CLEARANCE_FT
    })
}
/// Spec-derived marshal square: corners 52800 ft out on each world axis
/// from the landing point; inside 26400 ft go to the +X+Z corner.
pub const MARSHAL_DISTANCE_FT: f64 = 52_800.0;
pub const MARSHAL_INNER_FT: f64 = 26_400.0;
/// Spec-derived: marshal altitude 6000 ft plus 1000 ft per wing position,
/// absolute. Fitted floor: never below 1000 ft above the airfield.
pub const MARSHAL_ALTITUDE_FT: f64 = 6_000.0;
pub const MARSHAL_STEP_FT: f64 = 1_000.0;
pub const MARSHAL_FLOOR_FT: f64 = 1_000.0;
/// Approach: three gates back from the landing point, at 4/6, 2/6 and 1/6
/// of the marshal distance (spec-derived), each done within 250 ft
/// horizontally, on the player's 3 degree ILS glide path angle
/// (opinionated, requested by John on 2026-09-29; retail used 6 degrees,
/// recorded in docs/formats/ai.md).
pub const APPROACH_PATH_DEG: f64 = crate::airport::GLIDE_SLOPE_DEGREES;
pub const APPROACH_GATES_FT: [f64; 3] = [35_200.0, 17_600.0, 8_800.0];
pub const GATE_CAPTURE_FT: f64 = 250.0;
/// Fitted: a gate also counts as flown once it is abeam or behind and
/// within this distance, because the hybrid model's turn radius at marshal
/// speed is far larger than the 250 ft capture circle.
pub const GATE_PASSED_FT: f64 = 5_000.0;
/// Spec-derived: at most 366 ft/s (217 kt) from the second gate on, and at
/// most 293 ft/s (174 kt) on final. The final cap is lifted since B9
/// (2026-12-27; see [`final_speed`]); the constant stays for reference.
pub const GATE_SPEED_LIMIT_FPS: f64 = 366.0;
pub const FINAL_SPEED_LIMIT_FPS: f64 = 293.0;
/// Bank protection (B6; opinionated, John 2026-12-27: aircraft must not bank
/// beyond what their speed supports; the FAA's stall margin in a turn, the
/// margin's value an agent decision): before the final, airfield flight banks
/// no further than leaves the speed this multiple of the slowest speed that
/// holds the turn's load factor in the present flaps and weight. Slower than
/// this multiple of the minimum level speed it flies wings level.
pub const BANK_SPEED_MARGIN: f64 = 1.2;
/// Fitted (agent, 2026-12-27): below this multiple of the minimum level
/// speed (with the flaps as commanded) the airfield's flight before the final
/// adds full power (B6).
pub const POWER_SPEED_MARGIN: f64 = 1.05;
/// Fitted (agent, 2026-12-27): on the final, above this wheel height, the
/// bank is capped at the pattern's bank and at what the lift holds at the
/// present speed (no margin). Below it the final's own laws hold the wings
/// level.
pub const FINAL_BANK_CAP_ABOVE_FT: f64 = 50.0;
/// Fitted: final speed as a multiple of the clean envelope minimum, under
/// the retail cap. Retail also holds the nose 17 degrees above the path on
/// final (+0x10f); the hybrid model sets its own angle of attack, so that
/// is not requested.
pub const APPROACH_SPEED_FACTOR: f64 = 1.1;
/// Fitted: glide-path correction gain and limit on final.
pub const GLIDE_CORRECTION_DEG_PER_FT: f64 = 0.02;
pub const GLIDE_CORRECTION_LIMIT_DEG: f64 = 3.0;
/// Fitted flare. Retail has no flare state; the hybrid touchdown check
/// would reject the full-path sink rate at the wheels (6 degrees in retail,
/// 3 degrees since 2026-09-29, about 12 ft/s at 137 kt, eased to the 1.5
/// degree minimum, about 6 ft/s).
pub const FLARE_HEIGHT_FT: f64 = 60.0;
pub const FLARE_PITCH_DEG: f64 = -1.5;
/// Fitted height-to-sink horizon. A fast descent must start easing before
/// the fixed 60 ft throttle-close height to allow the pitch controller to act.
/// 4 s since 2026-09-29 (6 s before): with the weight-scaled stall speeds the
/// finals are faster and 6 s floated a high F/A-18D past the go-around point.
pub const FLARE_SETTLE_S: f64 = 4.0;
/// Fitted (agent decision, 2026-09-29): wheel clearance over the ground
/// short of the threshold below which a final holds level.
pub const FINAL_TERRAIN_CLEARANCE_FT: f64 = 40.0;
/// Fitted: wings held level below this wheel height.
pub const WINGS_LEVEL_HEIGHT_FT: f64 = 50.0;
/// Fitted (agent, 2026-12-21): the landing's decrab begins this many seconds
/// before the touchdown at the present sink ([`decrab_share`]).
pub const DECRAB_START_S: f64 = 2.0;
/// Fitted (agent, 2026-12-21): and is whole this many seconds before it.
pub const DECRAB_FULL_S: f64 = 0.5;
/// Fitted: final lateral look-ahead bounds (a quarter of the remaining
/// distance) and the largest intercept angle.
pub const FINAL_LOOKAHEAD_MIN_FT: f64 = 1500.0;
pub const FINAL_LOOKAHEAD_MAX_FT: f64 = 8000.0;
/// Fitted (B52-9, 2026-11-16): the shortest lookahead for an aircraft whose
/// wheels need over 0.2 throttle to taxi ([`Situation::heavy_airfield`], the
/// B-52 at every weight). The 80,000 lb B-52 snaked 190 ft
/// right and 150 ft left of the line down the final with the shared 1,500 ft
/// and touched down 140 ft off the centre line, on the grass; at 3,000 ft it
/// touches down within 5 ft of it.
pub const HEAVY_FINAL_LOOKAHEAD_MIN_FT: f64 = 3000.0;

/// Fitted (BMB-AI2, 2026-11-16): the aircraft that fly the heavy airfield laws
/// of B52-9, the final's [`HEAVY_FINAL_LOOKAHEAD_MIN_FT`] and the taxi coast
/// ([`Situation::heavy_airfield`]). B52-9 gated them on
/// [`Situation::taxi_throttle_floor`] above zero, which a per-aircraft ground
/// fit (the Tu-26's rolling deceleration, T26-8) could switch on or off. They
/// are named instead: the B-52, the Tu-26 and the Tu-95, the three whose
/// wheels need power to taxi and whose long, slow-turning bodies snaked on
/// the final. The B-1B and the Tu-160 are kept out: both fly the shared laws
/// and pass the heavy airfield scenarios (B1B-9, BMB-AI2). A new aircraft gets
/// the laws by an arm here, never by its ground fit. Every law asks this one
/// predicate, so a third law is one `if heavy_airfield(s)`.
pub fn heavy_airfield(s: &Situation) -> bool {
    s.heavy_airfield
}

/// [`heavy_airfield`] of an aircraft id, which fills [`Situation::heavy_airfield`].
pub fn is_heavy_airfield_aircraft(aircraft: AircraftId) -> bool {
    matches!(
        aircraft.source(),
        AircraftId::B52 | AircraftId::Tu26 | AircraftId::Tu95
    )
}
pub const FINAL_INTERCEPT_LIMIT_DEG: f64 = 60.0;
/// Fitted: aim point a quarter of the way down the runway when the airport
/// has no landing anchor (manual p.65-68).
pub const AIM_POINT_FRACTION: f64 = 0.25;
/// Fitted: flaps come down below 200 kt on the approach (the manual's
/// p.64 takeoff flap speed).
pub const FLAPS_SPEED_FPS: f64 = 200.0 * KNOT;
/// Fitted (BMB-AI, 2026-11-16): the flaps also come down below this multiple
/// of the slowest speed the aircraft plans with them up. The 200 kt rule
/// alone left an aircraft whose clean minimum is above 200 kt (a B-2, B-52 or
/// F-117 near its takeoff weight, 204 to 229 kt) with its flaps up for the
/// whole approach: it never flew slower than the clean minimum, so it never
/// reached the speed that lowers the flaps, and the clean minimum was the
/// speed it landed at. An aircraft whose clean minimum is under
/// 200 / this (190 kt) keeps the 200 kt rule exactly.
pub const FLAPS_CLEAN_MARGIN: f64 = 1.05;
/// Fitted (BMB-AI, 2026-11-16): after liftoff the gear stays down, the flaps
/// stay down and the climb-out goes on until the aircraft is this much faster
/// than its clean minimum, because raising the flaps below it stalls it: the
/// AI B-2 at Athens raised them at 154 kt (its clean minimum 213 kt) and flew
/// into the ground 10 s later.
pub const CLIMB_FLAPS_UP_MARGIN: f64 = 1.05;
/// Fitted (BMB-AI): while it is slower than that, the climb-out flight path.
pub const SLOW_CLIMB_OUT_PITCH_DEG: f64 = 1.5;
/// Fitted (BMB-AI): while it is slower than that, the gear comes up above
/// this height (the gear's drag is what keeps a heavy from accelerating).
pub const SLOW_CLIMB_GEAR_UP_FT: f64 = 100.0;
/// Fitted (BMB-AI): the climb-out of an aircraft still below its clean
/// minimum ends this long after liftoff in any case.
pub const SLOW_CLIMB_OUT_TIMEOUT_S: f64 = 400.0;
/// Fitted: the speedbrake opens when this much faster than requested
/// during the marshal, approach and final.
pub const SPEEDBRAKE_MARGIN_FPS: f64 = 50.0;

// Go-around (fitted safety; retail has none). Inside the gate a badly
// aligned final is abandoned and flown again from the marshal.
pub const GO_AROUND_GATE_FT: f64 = 6_000.0;
/// B8 (fitted, agent, 2026-12-27): a final goes around when the runway is
/// still taken this close to its landing point, 2,000 ft before the
/// threshold and about 160 ft up the path. At 6,000 ft a follower went round
/// while its leader, 25 s ahead, was about to clear.
pub const RUNWAY_TAKEN_FT: f64 = 3_000.0;
/// B7 stability gate (opinionated, John 2026-12-27: a stable approach or a
/// go-around; the limits fitted, agent, from the FAA's stabilized approach
/// criteria): at the gate the aircraft is within this of the centre line
/// and this of its course (a heavy a little more), no more than this above
/// its pattern speed nor below its final speed, and sinks no more than
/// this faster than the 3 degree path. Judged within this band under the
/// gate height.
pub const STABLE_CROSS_FT: f64 = 200.0;
pub const STABLE_CROSS_HEAVY_FT: f64 = 300.0;
pub const STABLE_HEADING_DEG: f64 = 15.0;
pub const STABLE_HEADING_HEAVY_DEG: f64 = 20.0;
pub const STABLE_FAST_FPS: f64 = 20.0 * KNOT;
pub const STABLE_SLOW_FPS: f64 = 10.0 * KNOT;
pub const STABLE_EXTRA_SINK_FPS: f64 = 15.0;
pub const STABLE_GATE_BAND_FT: f64 = 150.0;
pub const GO_AROUND_CROSS_TRACK_FT: f64 = 300.0;
pub const GO_AROUND_HEADING_DEG: f64 = 30.0;
/// Still airborne this fraction of the runway past the aim point.
pub const GO_AROUND_OVERRUN_FRACTION: f64 = 0.35;
/// A bounce above this wheel height during the rollout is a go-around.
pub const BOUNCE_HEIGHT_FT: f64 = 15.0;
/// Fitted go-around climb (John, 2026-09-23: abort and try again rather
/// than eject): full power on the landing course at this flight-path angle
/// (level until above minimum speed) until this height above the runway or
/// this long, then the marshal. The gear comes up above
/// [`GO_AROUND_GEAR_UP_FT`] and the flaps above [`FLAPS_SPEED_FPS`].
pub const GO_AROUND_PITCH_DEG: f64 = 8.0;
pub const GO_AROUND_CLIMB_FT: f64 = 1_000.0;
pub const GO_AROUND_CLIMB_S: f64 = 60.0;
pub const GO_AROUND_GEAR_UP_FT: f64 = 200.0;
/// Fitted (agent decision, 2026-09-29): how far below the final path, and
/// down to what height, a final is abandoned for a go-around.
pub const PATH_LOST_FT: f64 = 150.0;
pub const PATH_LOST_FLOOR_FT: f64 = 100.0;
/// Fitted: a hazardous final steeper than the steepest commanded glide
/// goes around even when the projected touchdown is over pavement.
pub const GO_AROUND_DESCENT_DEG: f64 = APPROACH_PATH_DEG + GLIDE_CORRECTION_LIMIT_DEG;
/// Fitted terrain clearance on the way to the runway (agent decision,
/// 2026-09-23; retail steers the gates by the B44 floor alone, which looks
/// 1,000 ft ahead). Real approaches such as Simferopol's from the south pass
/// through mountains, so on the route home, at marshal, on the gates and in
/// a go-around the aircraft neither descends within
/// [`TERRAIN_HOLD_FT`] of the highest terrain in the next
/// [`TERRAIN_LOOKAHEAD_FT`] nor stays within [`TERRAIN_CLIMB_FT`] of it,
/// where it climbs at [`TERRAIN_CLIMB_DEG`]. Terrain less than
/// [`TERRAIN_IGNORED_FT`] above the landing point is ignored, so the final
/// gates over a flat airfield are flown as before.
pub const TERRAIN_LOOKAHEAD_FT: f64 = 12_000.0;
pub const TERRAIN_HOLD_FT: f64 = 1_000.0;
pub const TERRAIN_CLIMB_FT: f64 = 500.0;
pub const TERRAIN_CLIMB_DEG: f64 = 20.0;
pub const TERRAIN_IGNORED_FT: f64 = 300.0;
/// Fitted: elevator held during the rollout. Retail holds the nose 8
/// degrees up for 2 s at 146 ft/s; on the hybrid model that lifts the
/// aircraft off again.
pub const ROLLOUT_ELEVATOR: f64 = -0.5;
/// Spec-derived: the rollout ends below 1 ft/s.
pub const ROLLOUT_STOPPED_FPS: f64 = 1.0;
/// Fitted (agent decision, slice CL-AP 2026-10-11): approaching an anchor
/// it stops at, a taxiing aircraft holds the speed from which this
/// deceleration stops it there (never below [`SLOW_TAXI_FPS`]). At full
/// taxi speed the stop used to run about 90 ft past the anchor, off the end
/// of a taxiway corner.
pub const STOP_APPROACH_DECEL_FPS2: f64 = 2.0;
/// Fitted: a taxi-in anchor counts as reached within this distance.
pub const ANCHOR_REACHED_FT: f64 = 30.0;
/// Spec-derived: throttle closed within 200 ft of the parking slot.
pub const PARK_THROTTLE_OFF_FT: f64 = 200.0;

// After landing without airport anchors (fitted).
/// Parking spots start this far before the far end of the runway.
pub const PARK_FROM_FAR_END_FT: f64 = 400.0;
/// Each lower slot moves the spot back by this much.
pub const PARK_SPACING_FT: f64 = 250.0;
/// Spots alternate this far right and left of the centerline.
pub const PARK_OFFSET_FT: f64 = 40.0;
/// A spot is at least this far ahead of where the rollout ended.
pub const PARK_MINIMUM_ROLL_FT: f64 = 150.0;
/// And never closer than this to the far end.
pub const PARK_END_MARGIN_FT: f64 = 60.0;
/// Below this ground speed an aircraft counts as stopped.
pub const STOPPED_FPS: f64 = 0.5;

/// Fitted inversion of the hybrid nosewheel steering in `flight.rs`: full
/// rudder turns a rolling aircraft at about 0.3 rad/s from 40 ft/s up.
const NOSEWHEEL_YAW_RATE_RAD_S: f64 = 0.3;
const NOSEWHEEL_FULL_SPEED_FPS: f64 = 40.0;
/// Fitted: ground heading error, degrees, to requested turn rate, deg/s.
const GROUND_HEADING_GAIN: f64 = 1.0;
/// Fitted (agent decision, slice CL-AP 2026-10-11): on the ground a held
/// heading error builds a rudder trim at this rate per degree per second,
/// up to [`GROUND_TRIM_LIMIT`], so a steady crosswind on the takeoff roll,
/// the rollout or the taxiway no longer leaves the aircraft holding a
/// heading 7 degrees off and running onto the grass (a Vladivostok takeoff
/// drifted 158 ft off the centre line). It learns only while rolling and
/// within [`GROUND_TRIM_ERROR_DEG`] of the heading it wants, so a turn onto
/// the next taxiway does not wind it up. The first value, 0.02, still let a
/// Redfor wingman at Burevestnik (KURILE 3) creep 110 ft east of the centre
/// line before the trim built up, so it is 0.06.
pub const GROUND_TRIM_GAIN: f64 = 0.06;
pub const GROUND_TRIM_LIMIT: f64 = 0.6;
pub const GROUND_TRIM_ERROR_DEG: f64 = 15.0;
/// Below this ground speed the rudder trim is held, feet per second.
const GROUND_TRIM_SPEED_FPS: f64 = 5.0;
/// Fitted: taxi pure-pursuit look-ahead.
const TAXI_LOOKAHEAD_FT: f64 = 80.0;
/// Fitted (agent decision, slice CL-AP 2026-10-11, for John's "ensure AI
/// actually taxi on taxiways instead of grass"): taxiing along a leg the
/// aircraft aims at the point this far ahead of it on the line from the
/// leg's start to its anchor, not at the anchor itself. Aiming at an anchor
/// thousands of feet away turned a steady nosewheel bias (a crosswind) into
/// a drift of over 100 ft off the runway or taxiway; along the line it is a
/// few feet. 120 ft keeps the heading loop well damped at taxi speed.
pub const TAXI_LEG_LOOKAHEAD_FT: f64 = 120.0;

/// What the aircraft knows about itself and its clearances this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Situation {
    pub tick: u64,
    pub position: [f64; 3],
    pub velocity: [f64; 3],
    pub heading_deg: f64,
    pub body_pitch_deg: f64,
    /// Air-relative speed, ft/s.
    pub speed_fps: f64,
    /// Wheels supported by the researched contact model.
    pub on_ground: bool,
    /// Height above the terrain under the aircraft.
    pub agl_ft: f64,
    /// Highest terrain along the track over the next
    /// [`TERRAIN_LOOKAHEAD_FT`], feet above sea level.
    pub terrain_ahead_ft: f64,
    /// Wheel clearance: position height minus this is wheel height.
    pub ground_clearance_ft: f64,
    /// Loaded envelope limits at the current altitude.
    pub minimum_speed_fps: f64,
    /// On the approach, the highest ground on the straight line to the gate
    /// being flown to, feet above sea level (`f64::MIN` elsewhere).
    pub terrain_to_gate_ft: f64,
    /// Slowest speed with the fitted approach G margin in hand (0 when the
    /// model has no low-speed lift ramp).
    pub approach_minimum_fps: f64,
    /// The same limit with the flaps up (BMB-AI, 2026-11-16): the slowest
    /// the aircraft plans to fly clean. Equal to `minimum_speed_fps` while
    /// the flaps are up.
    pub clean_minimum_fps: f64,
    /// The most throttle the taxi laws ask for ([`TAXI_THROTTLE_MAX`] unless
    /// the wheels' resistance calls for more, BMB-AI).
    pub taxi_throttle_max: f64,
    /// The throttle the taxi laws add to hold an aircraft's wheels moving:
    /// 0 for every aircraft but one whose rolling resistance needs more than
    /// 0.2 throttle (BMB-AI, the B-52).
    pub taxi_throttle_floor: f64,
    /// The aircraft flies the heavy airfield laws (BMB-AI2): the final's
    /// 3,000 ft lookahead and the taxi coast, by [`heavy_airfield`].
    pub heavy_airfield: bool,
    pub maximum_speed_fps: f64,
    pub corner_speed_fps: f64,
    /// B48 cruise speed.
    pub cruise_speed_fps: f64,
    pub has_afterburner: bool,
    /// World wind at the aircraft, ft/s.
    pub wind: [f64; 3],
    /// Position in the wing, leader 0.
    pub wing_position: u8,
    /// Turn gate: every earlier wing member is past its first taxi leg and
    /// a human leader is airborne.
    pub turn_clear: bool,
    /// Runway-free gate at this airport.
    pub runway_free: bool,
    /// Every earlier wing member landing here is on the ground.
    pub wing_landed: bool,
    /// The parking slot this aircraft may hold, if any is free; in the
    /// rollout, the one it takes as it clears the runway ([`clear_slot`]).
    pub free_slot: Option<u32>,
    /// A vertical type: the shared touchdown rule
    /// ([`crate::touchdown`]) would accept a touchdown now, at this sink
    /// and ground speed on the ground below (slice H2). Always true for a
    /// conventional aircraft, which never reads it.
    pub touchdown_safe: bool,
    /// A vectoring jet: its engines hold its weight, stores included, in a
    /// hover at no more than [`HOVER_THROTTLE_LIMIT`] (slice H2). Read at
    /// the takeoff spot to choose the vertical or the short takeoff.
    pub hover_capable: bool,
    /// A helicopter or the V-22 flying home past threat rings it knows: the
    /// point it flies to first, world X/Z (slice H2, the H4 follow-up).
    /// `None` flies straight home.
    pub detour: Option<[f64; 2]>,
    /// The traffic pattern's inputs (2026-12-27): the minimum level speed
    /// with the flaps down, ft/s.
    pub flaps_minimum_fps: f64,
    /// Maximum takeoff weight, lb (a heavy flies a wider, higher pattern).
    pub max_takeoff_lbs: f64,
    /// The slowest speed, flaps up, at which the bank protection
    /// ([`BANK_SPEED_MARGIN`]) still allows the pattern bank, ft/s
    /// (2026-12-27; 0 outside airfield flight or when the model has no
    /// envelope rows to read).
    pub turn_minimum_fps: f64,
    /// The same with the flaps down, ft/s.
    pub turn_minimum_flaps_fps: f64,
    /// Bank, degrees, right wing down.
    pub bank_deg: f64,
    /// The ground and known threats under each side's circuit, read when the
    /// pattern is planned ([`Sequence::wants_pattern_survey`]).
    pub survey: pattern::Survey,
    /// B8: no traffic stands in the way of a straight-in.
    pub straight_in_clear: bool,
    /// B8: the traffic ahead leaves room to turn base now.
    pub base_clear: bool,
    /// B8: the pattern has room for one more (and no player priority holds
    /// the field): a conventional landing may leave the marshal.
    pub pattern_open: bool,
    /// B8: another aircraft is on the runway (a landing roll, a departure
    /// lining up or rolling, a player rolling): a final goes around.
    pub runway_occupied: bool,
    /// B10 (2026-12-27): internal fuel, lb.
    pub fuel_lbs: f64,
    /// B10: the most fuel this heavy can land with on this runway and stop
    /// with the margin, lb, when the mission worked it out this tick
    /// ([`Sequence::wants_runway_check`]); infinite when it always fits or
    /// never will.
    pub landing_fuel_lbs: Option<f64>,
    /// B10: where the mission would put the hold, world feet (`y` its
    /// altitude), when it worked out the landing fuel this tick.
    pub hold_centre: Option<[f64; 3]>,
}

/// B10 (opinionated, John 2026-12-27: a heavy too heavy for its runway
/// "burn[s] fuel at a medium altitude pattern until they hit the threshold
/// to land (say 10-15k feet at a 20 nm distance band)"; B11 dumps it
/// there instead): the hold a heavy flies until it is light enough.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FuelHold {
    /// Land at or under this internal fuel, lb.
    pub landing_fuel_lbs: f64,
    /// The orbit's centre, world feet; `y` its altitude.
    pub centre: [f64; 3],
}

/// B10 (fitted, agent): the hold's orbit radius, ft (5 nm).
pub const HOLD_RADIUS_FT: f64 = 30_380.0;
/// B10 (fitted, agent): the runway check repeats this often in the marshal
/// and the hold, ticks (60 s).
pub const RUNWAY_CHECK_TICKS: u64 = 60 * 120;

/// Direct inputs for a supported aircraft, or guidance for an airborne one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    /// Throttle 0..1, elevator and rudder -1..1; ailerons stay neutral.
    Ground {
        throttle: f64,
        pitch: f64,
        yaw: f64,
    },
    Air(AirGuidance),
    /// A hover or slow flight (slice H1, for the vertical sequences of
    /// slice H2): flown by the rotor adapter on a helicopter or the V-22
    /// and by the jet-lift law on the AV-8 and Yak-141.
    Hover(super::rotor_adapter::HoverGuidance),
}

/// Airborne guidance, flown through the ordinary steering adapter.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AirGuidance {
    pub heading_deg: f64,
    pub flight_path_pitch_deg: f64,
    pub speed_fps: f64,
    /// Hold the wings level instead of banking toward the heading.
    pub wings_level: bool,
    /// Apply the B44 terrain floor.
    pub terrain_floor: bool,
    /// Full military power regardless of the speed error.
    pub full_power: bool,
    /// The approach and final, gear down: the landing's rudder
    /// ([`super::steering_adapter::FineRudder::Landing`]) and its decrab;
    /// `None` is general flight.
    pub landing: Option<super::steering_adapter::LandingRudder>,
    /// The most bank this guidance asks for, degrees (a pattern leg's turn
    /// bank, 2026-12-27); [`NO_BANK_LIMIT_DEG`] leaves the aircraft's own.
    pub bank_limit_deg: f64,
}

/// [`AirGuidance::bank_limit_deg`] when the guidance sets no bank of its own.
pub const NO_BANK_LIMIT_DEG: f64 = 90.0;

/// One tick's airfield output.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Command {
    pub control: Control,
    pub gear_down: bool,
    pub flaps_down: bool,
    /// Wheel brakes; the host shares this switch with the airbrake.
    pub brakes: bool,
    pub afterburner: bool,
    pub activity: Activity,
    /// Collective and nozzle set directly (vertical types only).
    pub lift: LiftDemand,
}

/// What [`Sequence::step`] produced.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Step {
    pub command: Command,
    /// The takeoff sequence has finished: hand back to normal flight.
    pub complete: bool,
    /// This tick abandoned a final (fitted go-around or bounce).
    pub go_around: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Departure,
    Landing(LandingReason),
}

/// One aircraft's running takeoff or landing sequence.
#[derive(Clone, Debug, PartialEq)]
pub struct Sequence {
    kind: Kind,
    phase: Phase,
    runway: RunwayView,
    /// Departure: the end departed from. Landing: the end crossed first.
    end: ApproachEnd,
    order: u8,
    /// Sub-step within the phase: taxi leg, approach gate.
    leg: usize,
    /// A taxiway queue starts on this leg instead of returning to parking.
    queue_leg: Option<usize>,
    leg_origin: [f64; 3],
    /// Braking to a stop before the next leg.
    stopping: bool,
    /// Takeoff spot (departure).
    spot: [f64; 3],
    /// Roll: tick minimum speed was reached.
    timer: Option<u64>,
    next_check: u64,
    liftoff_tick: Option<u64>,
    slot: Option<u32>,
    /// Private route leg flown before the landing hand-off, (altitude, speed).
    route: Option<(f64, f64)>,
    marshal_target: Option<[f64; 3]>,
    park: Option<[f64; 3]>,
    flaps_up: bool,
    go_arounds: u32,
    /// Tick a go-around climb began; the marshal hold waits for it to end.
    climb_away: Option<u64>,
    /// A hazard was judged not catastrophic: abort at the next step.
    abort: bool,
    /// Rudder trim learned on the ground ([`GROUND_TRIM_GAIN`]).
    ground_trim: f64,
    /// How it takes off and lands (slice H2).
    lift: Lift,
    /// A vertical phase's held heading, degrees (slice H2).
    hover_heading: f64,
    /// The traffic pattern of a conventional landing (2026-12-27), planned as
    /// it leaves the marshal; kept on the final for its stability gate.
    pattern: Option<pattern::Pattern>,
    /// B10: the most fuel it can land with, lb, once worked out.
    landing_fuel: Option<f64>,
    /// B10: the next tick the runway check is due.
    next_runway_check: u64,
    /// B10: holding until light enough to stop on the runway.
    fuel_hold: Option<FuelHold>,
    /// B11: fuel dumped on this landing, lb.
    dumped_lbs: f64,
}

impl Sequence {
    /// A ground start at `position`, holding with brakes set until its turn.
    /// `slot` is the parking slot it starts in, when it starts in one.
    pub fn departure(start: GroundStart, position: [f64; 3], slot: Option<u32>) -> Self {
        let mut sequence = Self::new(Kind::Departure, Phase::Waiting, start.runway, start.end);
        sequence.order = start.order;
        sequence.slot = slot;
        if slot.is_none()
            && let Some(anchors) = start.runway.anchors
        {
            sequence.queue_leg = (1..4).rev().find(|&leg| {
                segment_distance(position, anchors.taxi_out[leg - 1], anchors.taxi_out[leg]) <= 1.0
            });
        }
        sequence.spot = match start.runway.anchors {
            Some(anchors) => anchors.takeoff_spot,
            None => {
                // Fitted fallback: the centerline point ahead of the parking place.
                let (along, _) = sequence.frame(position, sequence.runway.threshold(start.end));
                sequence.point(
                    sequence.runway.threshold(start.end),
                    along + LINEUP_AHEAD_FT,
                    0.0,
                )
            }
        };
        sequence
    }

    /// Start a landing from free flight. With airport anchors the retail
    /// landing heading is used; without them the runway end is chosen by
    /// wind when one end has at least a knot more headwind, otherwise the
    /// end facing the aircraft's arrival (fitted). `route` is the private
    /// return leg `(altitude_ft, speed_fps)` flown to the B48 hand-off.
    pub fn landing(
        order: LandingOrder,
        position: [f64; 3],
        wind: [f64; 3],
        max_takeoff_lbs: f64,
        route: Option<(f64, f64)>,
    ) -> Self {
        let end = choose_landing_end(&order.runway, position, wind, max_takeoff_lbs);
        let phase = if route.is_some() {
            Phase::Inbound
        } else {
            Phase::Marshal
        };
        let mut sequence = Self::new(Kind::Landing(order.reason), phase, order.runway, end);
        sequence.route = route;
        sequence.flaps_up = true;
        sequence
    }

    /// Fitted (agent decision, 2026-09-29): a runway without anchors, whose
    /// landing end was chosen by the arrival side because the wind did not
    /// decide, lands on the other end instead when the ground stands above
    /// the 3 degree path to the chosen end and less so to the other. An
    /// anchored airport's landing heading, and a wind choice, stand.
    pub fn prefer_clear_approach(
        &mut self,
        wind: [f64; 3],
        max_takeoff_lbs: f64,
        ground: &dyn Fn(f64, f64) -> f64,
    ) {
        if self.runway.anchors.is_some() || self.is_departure() {
            return;
        }
        let headwind = |end: ApproachEnd| {
            crate::runway_wind::assessment(max_takeoff_lbs, wind, self.runway.heading_from(end))
                .map_or(0.0, |a| a.headwind_knots - a.tailwind_knots)
        };
        if (headwind(ApproachEnd::Near) - headwind(ApproachEnd::Far)).abs() >= 1.0 {
            return;
        }
        let other = match self.end {
            ApproachEnd::Near => ApproachEnd::Far,
            ApproachEnd::Far => ApproachEnd::Near,
        };
        let chosen = path_obstruction_ft(&self.runway, self.end, ground);
        if chosen > 0.0 && path_obstruction_ft(&self.runway, other, ground) < chosen {
            self.end = other;
        }
    }

    fn new(kind: Kind, phase: Phase, runway: RunwayView, end: ApproachEnd) -> Self {
        Self {
            kind,
            phase,
            runway,
            end,
            order: 0,
            leg: 0,
            queue_leg: None,
            leg_origin: [0.0; 3],
            stopping: false,
            spot: runway.center,
            timer: None,
            next_check: 0,
            liftoff_tick: None,
            slot: None,
            route: None,
            marshal_target: None,
            park: None,
            flaps_up: false,
            go_arounds: 0,
            climb_away: None,
            abort: false,
            ground_trim: 0.0,
            lift: Lift::Conventional,
            hover_heading: 0.0,
            pattern: None,
            landing_fuel: None,
            next_runway_check: 0,
            fuel_hold: None,
            dumped_lbs: 0.0,
        }
    }

    /// Take off or land as `lift` says (slice H2). A helicopter's departure
    /// lifts off from where it stands, so it has no taxi queue.
    pub fn with_lift(mut self, lift: Lift) -> Self {
        self.lift = lift;
        if lift == Lift::Rotor && self.is_departure() {
            self.queue_leg = None;
        }
        self
    }

    pub fn lift(&self) -> Lift {
        self.lift
    }

    /// The sequence put straight into `phase` (tests of later phases).
    #[cfg(test)]
    pub(crate) fn at_phase(mut self, phase: Phase, heading_deg: f64) -> Self {
        self.phase = phase;
        self.hover_heading = heading_deg;
        self
    }

    /// Ask for an abort instead of an ejection (opinionated, John
    /// 2026-09-23): on the approach gates or final it goes around; holding
    /// at marshal it climbs away first; taking off it simply carries on.
    pub fn request_go_around(&mut self) {
        self.abort = true;
    }

    /// Whether this phase judges a hazard as abort-or-eject rather than the
    /// ordinary ejection rule: the takeoff roll and climb-out, and the
    /// landing from the marshal to the end of the rollout.
    pub fn guards_ejection(&self) -> bool {
        matches!(
            self.phase,
            Phase::TakeoffRoll
                | Phase::ClimbOut
                | Phase::Marshal
                | Phase::Approach
                | Phase::Final
                | Phase::Rollout
                // A hover or a slow descent near the ground is the plan, not
                // a hazard (slice H2).
                | Phase::VerticalHold
                | Phase::VerticalClimb
                | Phase::Transition
                | Phase::HoverApproach
                | Phase::VerticalDescent
                | Phase::Settle
                | Phase::AirTaxi
        )
    }

    /// True while a go-around is still climbing away from the runway.
    pub fn climbing_away(&self) -> bool {
        self.climb_away.is_some()
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn runway(&self) -> &RunwayView {
        &self.runway
    }

    pub fn end(&self) -> ApproachEnd {
        self.end
    }

    /// Departure order, meaningful for a departure only.
    pub fn order(&self) -> u8 {
        self.order
    }

    /// Taxi leg or approach gate within the current phase.
    pub fn leg(&self) -> usize {
        self.leg
    }

    pub fn is_departure(&self) -> bool {
        self.kind == Kind::Departure
    }

    pub fn landing_reason(&self) -> Option<LandingReason> {
        match self.kind {
            Kind::Landing(reason) => Some(reason),
            Kind::Departure => None,
        }
    }

    /// The parking slot held at this airport.
    pub fn slot(&self) -> Option<u32> {
        self.slot
    }

    pub fn go_arounds(&self) -> u32 {
        self.go_arounds
    }

    /// B10: the mission works out the landing fuel this tick (a heavy's
    /// conventional landing in its marshal or hold, once a minute).
    pub fn wants_runway_check(&self, tick: u64) -> bool {
        self.uses_pattern()
            && matches!(self.phase, Phase::Inbound | Phase::Marshal)
            && tick >= self.next_runway_check
    }

    /// B10: the hold, while too heavy to stop on the runway.
    pub fn fuel_hold(&self) -> Option<&FuelHold> {
        self.fuel_hold.as_ref()
    }

    /// B11: dump down to this internal fuel now, lb: holding, and level in
    /// the hold's orbit. The mission adds the aircraft's own conditions.
    pub fn dump_target_lbs(&self) -> Option<f64> {
        self.fuel_hold
            .filter(|_| self.phase == Phase::Marshal && self.climb_away.is_none())
            .map(|h| h.landing_fuel_lbs)
    }

    /// B11: count fuel dumped on this landing.
    pub fn record_dump(&mut self, pounds: f64) {
        self.dumped_lbs += pounds;
    }

    /// B11: fuel dumped on this landing, lb.
    pub fn dumped_lbs(&self) -> f64 {
        self.dumped_lbs
    }

    /// The traffic pattern, once planned (2026-12-27).
    pub fn pattern(&self) -> Option<&pattern::Pattern> {
        self.pattern.as_ref()
    }

    /// Where `s` puts the aircraft in the landing frame.
    pub fn pattern_where(&self, s: &Situation) -> pattern::Where {
        let (along, cross) = self.frame(s.position, self.landing_point());
        pattern::Where {
            along,
            cross,
            course_deg: self.course().to_degrees(),
            height: s.position[1] - self.runway.elevation_ft - s.ground_clearance_ft,
        }
    }

    /// The mission reads the ground and the known threat rings under each
    /// side's circuit ([`Self::pattern_circuit`]) into
    /// [`Situation::survey`] this tick: a conventional landing about to plan
    /// its pattern (its marshal clearance check, or its approach before the
    /// plan).
    pub fn wants_pattern_survey(&self, tick: u64) -> bool {
        !self.lift.vertical()
            && !self.is_departure()
            && match self.phase {
                Phase::Marshal => tick >= self.next_check,
                Phase::Approach => self.pattern.is_none(),
                _ => false,
            }
    }

    /// World points along one side's circuit (`side` -1 left, +1 right) as
    /// the pattern would be planned for `s`: the entry, the downwind, the base
    /// and the final.
    pub fn pattern_circuit(&self, s: &Situation, side: f64) -> Vec<[f64; 3]> {
        let geometry = pattern::Pattern::geometry(
            s,
            side,
            self.runway.length_ft,
            pattern::Pattern::base_height_ft(s),
        );
        let origin = self.landing_point();
        geometry
            .circuit()
            .into_iter()
            .map(|[along, cross]| self.point(origin, along, cross))
            .collect()
    }

    /// The point the approach flies toward now: the pattern leg's end, or a
    /// vertical type's gate. The mission samples the ground on the way.
    pub fn approach_target(&self) -> [f64; 3] {
        match self.pattern {
            Some(p) if self.phase == Phase::Approach => {
                let [along, cross] = p.leg_end();
                self.point(self.landing_point(), along, cross)
            }
            _ => self.gate(self.leg),
        }
    }

    /// Track distance to the landing point along the pattern still to fly,
    /// ft (B8); `None` before the pattern is planned.
    pub fn pattern_remaining_ft(&self, s: &Situation) -> Option<f64> {
        let p = self.pattern?;
        match self.phase {
            Phase::Approach => Some(p.remaining_ft(self.pattern_where(s))),
            Phase::Final => Some((-self.pattern_where(s).along).max(0.0)),
            _ => None,
        }
    }

    /// Takeoff spot for a departure; the airport's own spot otherwise. A
    /// helicopter lifts off where it stands, so it keeps no spot clear.
    pub fn takeoff_spot(&self) -> Option<[f64; 3]> {
        if self.is_departure() {
            (self.lift != Lift::Rotor).then_some(self.spot)
        } else {
            self.runway.anchors.map(|a| a.takeoff_spot)
        }
    }

    /// Retail turn gate: states 1..3 (holding, taxi to anchor 0, first
    /// taxiway leg) keep later wing members waiting.
    pub fn holds_followers(&self) -> bool {
        match self.phase {
            Phase::Waiting => true,
            Phase::Taxi => self.queue_leg.is_some() || self.leg <= 1,
            _ => false,
        }
    }

    /// Retail runway-free gate: states 2, 3, 6..0x11, 0x14..0x19 and 0x1b
    /// keep the runway busy. Taxiing clear counts as free at once. Of the
    /// vertical states, the hold (0xa) and the vertical landing (0x18,
    /// with its 5 s on the ground) block; the climb (0xb), the
    /// acceleration (0xc) and the air taxi to parking do not.
    pub fn blocks_runway(&self) -> bool {
        match self.phase {
            Phase::Taxi => self.queue_leg.is_some() || self.leg <= 1,
            // A conventional landing in its traffic pattern (2026-12-27)
            // holds the runway from its base turn on; vertical types from
            // the start of their approach as before.
            Phase::Approach => match self.pattern {
                Some(p) if !self.lift.vertical() => {
                    matches!(p.leg, pattern::Leg::Base | pattern::Leg::Intercept)
                }
                _ => true,
            },
            Phase::LineUp
            | Phase::TakeoffRoll
            | Phase::Final
            | Phase::Rollout
            | Phase::VerticalHold
            | Phase::HoverApproach
            | Phase::Settle => true,
            Phase::VerticalDescent => self.park.is_none() || self.lift != Lift::Rotor,
            _ => false,
        }
    }

    /// A conventional landing, which flies the traffic pattern (2026-12-27).
    pub fn uses_pattern(&self) -> bool {
        !self.is_departure() && !self.lift.vertical()
    }

    /// A heavy aircraft's pattern (B8's runway occupancy).
    pub fn heavy(&self) -> bool {
        self.pattern.is_some_and(|p| p.heavy)
    }

    /// B8: a conventional landing flying its traffic pattern or its final.
    pub fn in_pattern(&self) -> bool {
        !self.is_departure()
            && !self.lift.vertical()
            && (self.phase == Phase::Final
                || (self.phase == Phase::Approach && self.pattern.is_some()))
    }

    /// B8: on the runway: a landing roll, a departure from its taxi onto
    /// the runway to its takeoff roll, a vertical type's runway phases.
    pub fn occupies_runway(&self) -> bool {
        if self.is_departure() || self.lift.vertical() {
            self.phase != Phase::Approach && self.blocks_runway()
        } else {
            self.phase == Phase::Rollout
        }
    }

    /// B8: track distance to the landing point from `position`, ft: the
    /// pattern still to fly, or the final; `None` otherwise.
    pub fn remaining_to_land_ft(&self, position: [f64; 3]) -> Option<f64> {
        if !self.in_pattern() {
            return None;
        }
        let (along, cross) = self.frame(position, self.landing_point());
        match (self.phase, self.pattern) {
            (Phase::Approach, Some(p)) => Some(p.remaining_ft(pattern::Where {
                along,
                cross,
                course_deg: self.course().to_degrees(),
                height: 0.0,
            })),
            _ => Some((-along).max(0.0) + cross.abs()),
        }
    }

    /// Down at this airport after a landing: on its wheels or air taxiing
    /// to its slot (a later wing member may then come in).
    pub fn landed(&self) -> bool {
        !self.is_departure()
            && (matches!(
                self.phase,
                Phase::Rollout | Phase::TaxiClear | Phase::Parked | Phase::Settle | Phase::AirTaxi
            ) || (self.phase == Phase::VerticalDescent
                && self.lift == Lift::Rotor
                && self.park.is_some()))
    }

    /// Landing point: the player's ILS aim point on the landing end,
    /// [`crate::airport::AIM_PAST_THRESHOLD_FT`] past its threshold on the
    /// runway plane (opinionated, requested by John on 2026-09-29, so AI and
    /// player fly one glide path). With anchors the end is the one facing the
    /// airport's landing heading. Retail aimed at the landing anchor (box
    /// 0x12), or without anchors a quarter of the way down the runway.
    pub fn landing_point(&self) -> [f64; 3] {
        let end = self.landing_end();
        let threshold = self.runway.threshold(end);
        let heading = self.runway.heading_from(end);
        let aim = crate::airport::AIM_PAST_THRESHOLD_FT;
        [
            threshold[0] + heading.sin() * aim,
            self.runway.elevation_ft,
            threshold[2] + heading.cos() * aim,
        ]
    }

    /// The runway end landed on: with anchors, the end whose approach
    /// heading is nearest the airport's landing heading.
    pub fn landing_end(&self) -> ApproachEnd {
        match self.runway.anchors {
            Some(anchors) => {
                let off = |end| {
                    wrap_deg((self.runway.heading_from(end) - anchors.landing_heading).to_degrees())
                        .abs()
                };
                if off(ApproachEnd::Near) <= off(ApproachEnd::Far) {
                    ApproachEnd::Near
                } else {
                    ApproachEnd::Far
                }
            }
            None => self.end,
        }
    }

    fn landing_course(&self) -> f64 {
        self.runway
            .anchors
            .map_or(self.runway.heading_from(self.end), |a| a.landing_heading)
    }

    fn takeoff_course(&self) -> f64 {
        self.runway
            .anchors
            .map_or(self.runway.heading_from(self.end), |a| a.takeoff_heading)
    }

    /// The course of the runway this sequence departs or lands on,
    /// degrees.
    pub fn course_deg(&self) -> f64 {
        self.course().to_degrees()
    }

    /// Where `position` lies from the landing point: feet along the course
    /// and feet right of the centre line.
    pub fn landing_frame(&self, position: [f64; 3]) -> (f64, f64) {
        self.frame(position, self.landing_point())
    }

    fn course(&self) -> f64 {
        if self.is_departure() {
            self.takeoff_course()
        } else {
            self.landing_course()
        }
    }

    /// Approach gate `k` (0..3, and 3 for a vertical type's fourth): on the
    /// approach path back from the landing point. A vertical type's gates
    /// stand [`VERTICAL_GATE_RAISE_FT`] higher (retail state 0x14).
    pub fn gate(&self, k: usize) -> [f64; 3] {
        let vertical = self.lift.vertical();
        let distance = if vertical && k >= 3 {
            FOURTH_GATE_FT
        } else {
            APPROACH_GATES_FT[k.min(2)]
        };
        let mut p = self.point(self.landing_point(), -distance, 0.0);
        p[1] = self.landing_point()[1]
            + crate::airport::glide_path_height_ft(
                distance - crate::airport::AIM_PAST_THRESHOLD_FT,
            )
            + if vertical {
                VERTICAL_GATE_RAISE_FT
            } else {
                0.0
            };
        p
    }

    /// How many approach gates this aircraft flies: three, four for a
    /// vertical type.
    pub fn gates(&self) -> usize {
        if self.lift.vertical() { 4 } else { 3 }
    }

    /// The first approach gate flown. Fitted (agent decision, slice H2): a
    /// helicopter flies only the gates inside its 10,000 ft marshal square
    /// (8,800 and 6,000 ft out); flying out to the 35,200 ft gate at 86 kt
    /// and back took nine minutes.
    pub fn first_gate(&self) -> usize {
        if self.lift == Lift::Rotor {
            ROTOR_FIRST_GATE
        } else {
            0
        }
    }

    /// Marshal corner for a position: by the aircraft's octant around the
    /// landing point, so the hold circulates +Z, +X, -Z, -X. A helicopter's
    /// square is the smaller retail one, and lower (fitted).
    pub fn marshal_corner(&self, position: [f64; 3], wing_position: u8) -> [f64; 3] {
        let center = self.landing_point();
        let rotor = self.lift == Lift::Rotor;
        let (distance, inner) = if rotor {
            (ROTOR_MARSHAL_DISTANCE_FT, ROTOR_MARSHAL_INNER_FT)
        } else {
            (MARSHAL_DISTANCE_FT, MARSHAL_INNER_FT)
        };
        let (dx, dz) = (position[0] - center[0], position[2] - center[2]);
        let (sx, sz) = if dx.hypot(dz) <= inner {
            (1.0, 1.0)
        } else {
            match dx.atan2(dz).to_degrees().rem_euclid(360.0) {
                b if !(45.0..315.0).contains(&b) => (1.0, 1.0),
                b if b < 135.0 => (1.0, -1.0),
                b if b < 225.0 => (-1.0, -1.0),
                _ => (-1.0, 1.0),
            }
        };
        let altitude = if rotor {
            center[1] + ROTOR_MARSHAL_AGL_FT + ROTOR_MARSHAL_STEP_FT * f64::from(wing_position)
        } else {
            (MARSHAL_ALTITUDE_FT + MARSHAL_STEP_FT * f64::from(wing_position))
                .max(center[1] + MARSHAL_FLOOR_FT)
        };
        [
            center[0] + sx * distance,
            altitude,
            center[2] + sz * distance,
        ]
    }

    /// Along-course and right-of-course distances from `origin`.
    fn frame(&self, position: [f64; 3], origin: [f64; 3]) -> (f64, f64) {
        let h = self.course();
        let (dx, dz) = (position[0] - origin[0], position[2] - origin[2]);
        (dx * h.sin() + dz * h.cos(), dx * h.cos() - dz * h.sin())
    }

    fn point(&self, origin: [f64; 3], along: f64, cross: f64) -> [f64; 3] {
        let h = self.course();
        [
            origin[0] + h.sin() * along + h.cos() * cross,
            origin[1],
            origin[2] + h.cos() * along - h.sin() * cross,
        ]
    }

    fn enter(&mut self, phase: Phase, s: &Situation) {
        self.phase = phase;
        // Each ground phase learns its own trim: the wind acts on a rolling
        // and a taxiing aircraft differently.
        self.ground_trim = 0.0;
        self.leg = 0;
        self.leg_origin = s.position;
        self.stopping = false;
        self.timer = None;
        self.next_check = s.tick;
    }

    /// Enter a vertical phase (slice H2): its clock starts now, and it
    /// holds `heading_deg`.
    fn enter_vertical(&mut self, phase: Phase, s: &Situation, heading_deg: f64) {
        self.enter(phase, s);
        self.timer = Some(s.tick);
        self.hover_heading = heading_deg;
    }

    fn next_leg(&mut self, s: &Situation) {
        self.leg += 1;
        self.leg_origin = s.position;
        self.stopping = false;
    }

    /// Advance one tick.
    pub fn step(&mut self, s: &Situation) -> Step {
        let height = s.position[1] - self.runway.elevation_ft - s.ground_clearance_ft;
        let mut complete = false;
        let mut go_around = false;
        let stopped = horizontal(s.velocity) < STOPPED_FPS;
        let due = s.tick >= self.next_check;
        if due {
            self.next_check = s.tick + recheck_ticks(GATE_RECHECK_S);
        }
        let to_spot = horizontal_distance(s.position, self.spot);
        let aborting = std::mem::take(&mut self.abort);
        if let Some(start) = self.climb_away
            && (height >= GO_AROUND_CLIMB_FT || seconds(s.tick - start) >= GO_AROUND_CLIMB_S)
        {
            self.climb_away = None;
        }
        // B10: a heavy too heavy for the runway holds until light enough
        // (B11 dumps the fuel there). Worked out from the inbound on, as a
        // landing can pass through the marshal in one tick; since
        // 2026-12-27 a hold found on the inbound starts the marshal there.
        if matches!(self.phase, Phase::Inbound | Phase::Marshal) {
            if let Some(limit) = s.landing_fuel_lbs {
                self.landing_fuel = Some(limit);
                self.next_runway_check = s.tick + RUNWAY_CHECK_TICKS;
                if self.fuel_hold.is_none() && s.fuel_lbs > limit {
                    self.fuel_hold = s.hold_centre.map(|centre| FuelHold {
                        landing_fuel_lbs: limit,
                        centre,
                    });
                }
                if let Some(h) = self.fuel_hold.as_mut() {
                    h.landing_fuel_lbs = limit;
                }
            }
            if self
                .fuel_hold
                .is_some_and(|h| s.fuel_lbs <= h.landing_fuel_lbs + 1.0)
            {
                self.fuel_hold = None;
            }
        }
        // Phase transitions first, so the command matches the new phase.
        match self.phase {
            Phase::Waiting if self.lift == Lift::Rotor => {
                // Retail state 1 to 0xa: a helicopter lifts off where it
                // stands, on its turn with the runway free.
                if due && s.turn_clear && s.runway_free {
                    self.enter_vertical(Phase::VerticalHold, s, s.heading_deg);
                }
            }
            Phase::Waiting => {
                let anchored = self.runway.anchors.is_some();
                let near = anchored && to_spot <= SPOT_SHORTCUT_FT;
                if due && s.turn_clear && ((near && self.queue_leg.is_none()) || s.runway_free) {
                    // Fitted (agent decision, slice CL-AP 2026-10-11): an
                    // aircraft queued on the taxi-out legs taxis them out
                    // even when it waits within the shortcut distance of
                    // the spot. The fourth of a wing waits on the parallel
                    // taxiway abeam the spot, and went straight to the
                    // takeoff roll from there, on the taxiway.
                    self.enter(
                        if anchored && (!near || self.queue_leg.is_some()) {
                            Phase::Taxi
                        } else {
                            Phase::LineUp
                        },
                        s,
                    );
                    if self.phase == Phase::Taxi
                        && let Some(leg) = self.queue_leg
                    {
                        self.leg = leg;
                    }
                }
            }
            Phase::Taxi => {
                let anchors = self.runway.anchors.expect("taxi legs need anchors");
                if (to_spot <= SPOT_SHORTCUT_FT && self.queue_leg.is_none()) || self.leg > 3 {
                    self.enter(Phase::LineUp, s);
                } else if self.stopping {
                    if stopped {
                        self.next_leg(s);
                    }
                } else {
                    let anchor = anchors.taxi_out[self.leg];
                    if self.leg == 0 {
                        let leg = sub(anchor, self.leg_origin);
                        if dot2(sub(s.position, anchor), leg) >= 0.0
                            || horizontal_distance(s.position, anchor) < ANCHOR_REACHED_FT
                        {
                            // Retail stops dead at anchor 0.
                            self.stopping = true;
                        }
                    } else {
                        let back = self.point(anchor, -LEG_LINE_LENGTH_FT, 0.0);
                        if segment_distance(s.position, anchor, back) <= LEG_LINE_TOLERANCE_FT {
                            if self.leg == 3 {
                                self.enter(Phase::LineUp, s);
                            } else {
                                self.next_leg(s);
                            }
                        }
                    }
                }
            }
            Phase::LineUp => {
                if to_spot > LINEUP_RESET_FT {
                    self.enter(Phase::Waiting, s);
                } else {
                    let (along, _) = self.frame(s.position, self.spot);
                    if -along <= SPOT_STOP_FT {
                        self.stopping = true;
                    }
                    if self.stopping && stopped {
                        // A jet decides at the spot, with its stores on: a
                        // vertical takeoff if it can hover, else retail's
                        // short takeoff.
                        if matches!(self.lift, Lift::Jet | Lift::ShortJet) {
                            self.lift = if s.hover_capable {
                                Lift::Jet
                            } else {
                                Lift::ShortJet
                            };
                        }
                        if self.lift == Lift::Jet {
                            // Retail: a STOVL jet on the takeoff spot
                            // takes off vertically (0xa).
                            let course = self.takeoff_course().to_degrees();
                            self.enter_vertical(Phase::VerticalHold, s, course);
                        } else {
                            self.enter(Phase::TakeoffRoll, s);
                        }
                    }
                }
            }
            Phase::TakeoffRoll => {
                if s.speed_fps >= s.minimum_speed_fps {
                    self.timer.get_or_insert(s.tick);
                }
                if !s.on_ground {
                    self.liftoff_tick = Some(s.tick);
                    self.enter(Phase::ClimbOut, s);
                }
            }
            Phase::ClimbOut => {
                let since = seconds(s.tick - self.liftoff_tick.unwrap_or(s.tick));
                // Retail short takeoff (0xd..0x10): done at its minimum
                // speed plus 73 ft/s once 250 ft up.
                let short_done = self.lift == Lift::ShortJet
                    && s.agl_ft >= SHORT_CLIMB_AGL_FT
                    && s.speed_fps >= s.minimum_speed_fps + TRANSITION_MARGIN_FPS;
                // BMB-AI: not while the flaps cannot come up yet (a heavy
                // below its clean minimum); a safety timeout still ends it.
                let slow = too_slow_for_flaps_up(s);
                let timeout = if slow {
                    SLOW_CLIMB_OUT_TIMEOUT_S
                } else {
                    CLIMB_OUT_TIMEOUT_S
                };
                if short_done
                    || (s.agl_ft >= CLIMB_OUT_COMPLETE_AGL_FT && !slow)
                    || since >= timeout
                {
                    complete = true;
                    self.flaps_up = true;
                    self.slot = None;
                }
            }
            Phase::Inbound => {
                // B10 (2026-12-27): a heavy that must hold goes to its hold
                // as soon as it knows, not first to the marshal: past a
                // field near a known ring the marshal can be inside it.
                if self.fuel_hold.is_some()
                    || horizontal_distance(s.position, self.landing_point())
                        <= super::route::LANDING_HANDOFF_FT
                {
                    self.enter(Phase::Marshal, s);
                }
            }
            Phase::Marshal => {
                if aborting && self.climb_away.is_none() {
                    self.climb_away = Some(s.tick);
                }
                if due && self.climb_away.is_none() && self.fuel_hold.is_none() {
                    self.marshal_target = Some(self.marshal_corner(s.position, s.wing_position));
                    let slot = self.slot.or(s.free_slot);
                    // A conventional landing joins the traffic pattern when
                    // it has room (B8); a vertical type waits for the
                    // runway as before.
                    let clear = if self.lift.vertical() {
                        s.runway_free
                    } else {
                        s.pattern_open
                    };
                    if clear && s.wing_landed && slot.is_some() {
                        self.slot = slot;
                        self.enter(Phase::Approach, s);
                        self.leg = self.first_gate();
                        // A conventional landing plans its traffic pattern
                        // here, from its weight and speeds (2026-12-27).
                        self.pattern = (!self.lift.vertical()).then(|| {
                            pattern::Pattern::plan(
                                s,
                                self.pattern_where(s),
                                self.runway.length_ft,
                                &s.survey,
                            )
                        });
                    }
                }
            }
            Phase::Approach if !self.lift.vertical() => {
                let at = self.pattern_where(s);
                let length = self.runway.length_ft;
                let plan = self
                    .pattern
                    .get_or_insert_with(|| pattern::Pattern::plan(s, at, length, &s.survey));
                if aborting {
                    go_around = true;
                } else {
                    match plan.advance(s, at, s.base_clear) {
                        pattern::Event::Established => self.enter(Phase::Final, s),
                        pattern::Event::Unstable => go_around = true,
                        pattern::Event::Overflow => {
                            // B8: no room in the traffic; back to the marshal.
                            self.pattern = None;
                            self.enter(Phase::Marshal, s);
                        }
                        pattern::Event::None => {}
                    }
                }
            }
            Phase::Approach => {
                let gate = self.gate(self.leg);
                let distance = horizontal_distance(s.position, gate);
                let heading = s.heading_deg.to_radians();
                let ahead = (gate[0] - s.position[0]) * heading.sin()
                    + (gate[2] - s.position[2]) * heading.cos();
                if aborting {
                    go_around = true;
                } else if distance <= GATE_CAPTURE_FT
                    || (ahead <= 0.0 && distance <= GATE_PASSED_FT)
                {
                    if self.leg + 1 < self.gates() {
                        self.next_leg(s);
                    } else if self.lift.vertical() {
                        // Retail 0x18: a vertical type comes to a hover.
                        let course = self.landing_course().to_degrees();
                        self.enter_vertical(Phase::HoverApproach, s, course);
                    } else {
                        self.enter(Phase::Final, s);
                    }
                }
            }
            Phase::Final => {
                if s.on_ground {
                    self.enter(Phase::Rollout, s);
                } else if aborting
                    || self.abandon_final(s)
                    || self.unstable_at_gate(s, height)
                    || self.runway_taken(s, height)
                {
                    go_around = true;
                }
            }
            Phase::Rollout => {
                if !s.on_ground && height > BOUNCE_HEIGHT_FT {
                    go_around = true;
                } else if s.on_ground && horizontal(s.velocity) < ROLLOUT_STOPPED_FPS {
                    // Its parking slot in landing order (2026-12-27): the
                    // one the clearance offers now replaces the one
                    // reserved as it left the marshal.
                    self.slot = s.free_slot.or(self.slot);
                    self.park = Some(self.park_point(s));
                    self.enter(Phase::TaxiClear, s);
                }
            }
            Phase::TaxiClear => {
                if self.stopping {
                    if stopped {
                        self.next_leg(s);
                    }
                } else {
                    let target = self.taxi_in_target();
                    let reached = if self.parking_leg() {
                        horizontal_distance(s.position, target) <= PARK_THROTTLE_OFF_FT && stopped
                    } else {
                        horizontal_distance(s.position, target) <= ANCHOR_REACHED_FT
                            || dot2(sub(s.position, target), sub(target, self.leg_origin)) >= 0.0
                    };
                    if reached {
                        if self.parking_leg() {
                            self.enter(Phase::Parked, s);
                        } else {
                            // Retail stops at each taxi-back anchor.
                            self.stopping = true;
                        }
                    }
                }
            }
            Phase::Parked => {}
            Phase::VerticalHold
            | Phase::VerticalClimb
            | Phase::Transition
            | Phase::HoverApproach
            | Phase::VerticalDescent
            | Phase::Settle
            | Phase::AirTaxi => complete = self.vertical_transition(s),
        }
        if go_around {
            self.go_arounds += 1;
            self.flaps_up = true;
            let course = self.course().to_degrees();
            match self.pattern.as_mut() {
                // B7 (2026-12-27): a conventional landing goes around into
                // its traffic pattern: upwind, crosswind, downwind.
                Some(p) if !self.lift.vertical() => {
                    p.go_around(s, course);
                    self.enter(Phase::Approach, s);
                }
                _ => {
                    self.pattern = None;
                    self.enter(Phase::Marshal, s);
                    self.climb_away = Some(s.tick);
                }
            }
        }
        let command = self.command(s, height, complete);
        Step {
            command,
            complete,
            go_around,
        }
    }

    /// B7 (2026-12-27): judged once, as the final passes its stability
    /// gate's height (1,000 ft for a heavy, 500 ft otherwise): off the
    /// centre line, off the course, too fast or slow or sinking too fast is
    /// unstable, and goes around into the pattern.
    fn unstable_at_gate(&mut self, s: &Situation, height: f64) -> bool {
        let Some(p) = self.pattern.as_mut() else {
            return false;
        };
        // Only when passing the gate's height from above (an aircraft put
        // on the final below it is judged by the final's own rules).
        if p.gate_judged || height > p.gate_ft || height < p.gate_ft - STABLE_GATE_BAND_FT {
            return false;
        }
        p.gate_judged = true;
        let heavy = p.heavy;
        let (_, cross) = self.frame(s.position, self.landing_point());
        let course = self.course().to_degrees();
        let off = wrap_deg(s.heading_deg - course - pattern::crab_deg(s, course)).abs();
        let path_sink = s.speed_fps * crate::airport::GLIDE_SLOPE_DEGREES.to_radians().tan();
        let (cross_limit, heading_limit) = if heavy {
            (STABLE_CROSS_HEAVY_FT, STABLE_HEADING_HEAVY_DEG)
        } else {
            (STABLE_CROSS_FT, STABLE_HEADING_DEG)
        };
        cross.abs() > cross_limit
            || off > heading_limit
            || s.speed_fps > pattern::pattern_speed(s) + STABLE_FAST_FPS
            || s.speed_fps < conventional_final_speed(s) - STABLE_SLOW_FPS
            || -s.velocity[1] > path_sink + STABLE_EXTRA_SINK_FPS
    }

    /// B8 (2026-12-27): another aircraft on the runway as a conventional
    /// final comes within the go-around gate: go around.
    fn runway_taken(&self, s: &Situation, height: f64) -> bool {
        if self.lift.vertical() || !s.runway_occupied || height < FLARE_HEIGHT_FT {
            return false;
        }
        let (along, _) = self.frame(s.position, self.landing_point());
        along > -RUNWAY_TAKEN_FT
    }

    fn abandon_final(&self, s: &Situation) -> bool {
        let (along, cross) = self.frame(s.position, self.landing_point());
        if along > self.runway.length_ft * GO_AROUND_OVERRUN_FRACTION {
            return true;
        }
        if self.path_lost(s) {
            return true;
        }
        (-GO_AROUND_GATE_FT..0.0).contains(&along)
            && (cross.abs() > GO_AROUND_CROSS_TRACK_FT
                || wrap_deg(self.course().to_degrees() - s.heading_deg).abs()
                    > GO_AROUND_HEADING_DEG)
    }

    /// The height the 6 degree final path asks for here, and the wheel
    /// height above the runway.
    fn final_path(&self, s: &Situation) -> (f64, f64) {
        let (along, _) = self.frame(s.position, self.landing_point());
        let height = s.position[1] - self.runway.elevation_ft - s.ground_clearance_ft;
        (
            crate::airport::glide_path_height_ft(-along - crate::airport::AIM_PAST_THRESHOLD_FT),
            height,
        )
    }

    /// Fitted (agent decision, 2026-10-20): a fixed-wing aircraft past its
    /// first gate flies down the extended centerline to gates on the 3
    /// degree path, and while its wheels are no more than [`PATH_LOST_FT`]
    /// below that path the terrain hold and climb stand down, as on the
    /// final. Where ground rises toward the gates the path itself can pass
    /// only 150 to 500 ft above it (VLA Petrovka from the south), inside the
    /// 1,000 ft hold and the 500 ft climb, and holding the aircraft that
    /// far above the ground brought it to the last gate 900 ft above the
    /// path, too high for the final to recover.
    fn on_centerline_path(&self, s: &Situation) -> bool {
        if self.phase != Phase::Approach || self.lift.vertical() {
            return false;
        }
        // The pattern's line-up onto final (2026-12-27), as the gates past
        // the first were.
        let lined_up = match self.pattern {
            Some(p) => p.leg == pattern::Leg::Intercept,
            None => self.leg > self.first_gate(),
        };
        if !lined_up {
            return false;
        }
        let (path, height) = self.final_path(s);
        height >= path - PATH_LOST_FT
    }

    /// Fitted (agent decision, 2026-09-29): a final that has sunk more than
    /// [`PATH_LOST_FT`] below its path while still above
    /// [`PATH_LOST_FLOOR_FT`] goes around while it has height to climb away,
    /// instead of sinking on until the ground is a second away.
    fn path_lost(&self, s: &Situation) -> bool {
        let (path, height) = self.final_path(s);
        height > PATH_LOST_FLOOR_FT && height < path - PATH_LOST_FT
    }

    /// Whether the current taxi-clear leg is the one into the parking spot.
    fn parking_leg(&self) -> bool {
        self.runway.anchors.is_none() || self.leg >= 4
    }

    fn taxi_in_target(&self) -> [f64; 3] {
        match self.runway.anchors {
            Some(anchors) if self.leg < 4 => anchors.taxi_in[self.leg],
            Some(anchors) => {
                anchors.parking[self.slot.unwrap_or(0).min(PARKING_SLOTS - 1) as usize]
            }
            None => self.park.unwrap_or(self.spot),
        }
    }

    /// Rudder for a ground heading: the proportional rudder plus the trim
    /// a held error has built up ([`GROUND_TRIM_GAIN`]).
    fn steer(&mut self, s: &Situation, heading_deg: f64) -> f64 {
        let error = wrap_deg(heading_deg - s.heading_deg);
        if horizontal(s.velocity) >= GROUND_TRIM_SPEED_FPS && error.abs() < GROUND_TRIM_ERROR_DEG {
            self.ground_trim = (self.ground_trim + GROUND_TRIM_GAIN * error / 120.0)
                .clamp(-GROUND_TRIM_LIMIT, GROUND_TRIM_LIMIT);
        }
        (ground_yaw(s, heading_deg) + self.ground_trim).clamp(-1.0, 1.0)
    }

    /// Where the current taxi leg starts: the previous anchor, or for the
    /// first leg out the start position and for the first leg in the
    /// landing point (so the rollout end is reached along the runway's
    /// centre line). Without anchors, where the leg began.
    fn taxi_leg_start(&self) -> [f64; 3] {
        match (self.phase, self.runway.anchors) {
            (Phase::Taxi, Some(anchors)) if self.leg > 0 => anchors.taxi_out[self.leg.min(4) - 1],
            (Phase::TaxiClear, Some(anchors)) if self.leg > 0 => {
                anchors.taxi_in[self.leg.min(4) - 1]
            }
            (Phase::TaxiClear, Some(_)) => self.landing_point(),
            _ => self.leg_origin,
        }
    }

    /// Fitted parking spot without anchors: toward the far end, one spot per
    /// slot, alternating sides of the centerline.
    fn park_point(&self, s: &Situation) -> [f64; 3] {
        let threshold = self.runway.threshold(self.end);
        let (along, _) = self.frame(s.position, threshold);
        let slot = self.slot.unwrap_or(0);
        let spot =
            (self.runway.length_ft - PARK_FROM_FAR_END_FT - f64::from(slot) * PARK_SPACING_FT)
                .max(along + PARK_MINIMUM_ROLL_FT)
                .min(self.runway.length_ft - PARK_END_MARGIN_FT);
        let side = if slot.is_multiple_of(2) { 1.0 } else { -1.0 };
        self.point(threshold, spot, side * PARK_OFFSET_FT)
    }

    fn command(&mut self, s: &Situation, height: f64, complete: bool) -> Command {
        let course = self.course().to_degrees();
        let ground = |throttle: f64, pitch: f64, yaw: f64| Control::Ground {
            throttle,
            pitch,
            yaw,
        };
        let mut command = Command {
            control: ground(0.0, 0.0, 0.0),
            gear_down: true,
            flaps_down: !self.flaps_up,
            brakes: true,
            afterburner: false,
            activity: self.activity(),
            lift: LiftDemand::default(),
        };
        match self.phase {
            // A helicopter waits with its engines governed and the
            // collective down (the throttle is its engines' power lever);
            // parked for good it shuts down (slice H2).
            Phase::Waiting if self.lift == Lift::Rotor => {
                command.control = ground(1.0, 0.0, 0.0);
                command.lift.collective = Some(0.0);
            }
            // Parked for good, every aircraft shuts down: engines off (and
            // a helicopter's collective down, so its rotor runs down)
            // (slice HF1; opinionated, John 2026-10-13, helicopters first,
            // then fixed-wing "when they finish too").
            Phase::Parked => {
                if self.lift == Lift::Rotor {
                    command.lift.collective = Some(0.0);
                }
                command.lift.engine = Some(false);
            }
            Phase::Waiting => {}
            Phase::Taxi | Phase::TaxiClear => {
                let target = if self.phase == Phase::Taxi {
                    self.runway
                        .anchors
                        .map_or(self.spot, |a| a.taxi_out[self.leg.min(3)])
                } else {
                    self.taxi_in_target()
                };
                let aim = leg_aim(
                    s.position,
                    self.taxi_leg_start(),
                    target,
                    TAXI_LEG_LOOKAHEAD_FT,
                );
                let mut heading = bearing_deg(s.position, aim);
                // Fitted (T95-9, moved onto the heavy airfield predicate at
                // the batch B and C integration, 2026-11-16): an aircraft
                // that flies the heavy airfield laws ([`heavy_airfield`]: the
                // B-52, the Tu-26 and the Tu-95, whose wheels need power to
                // taxi) rolls on past an anchor it has been told to stop at
                // (its brakes are weak), and steering for the anchor behind
                // it turned it round through 150 degrees and 30 ft off the
                // pavement. Once stopping it holds the leg's own course
                // instead.
                if self.stopping && heavy_airfield(s) {
                    heading = bearing_deg(self.taxi_leg_start(), target);
                }
                let error = wrap_deg(heading - s.heading_deg).abs();
                let parking_close = self.phase == Phase::TaxiClear
                    && self.parking_leg()
                    && horizontal_distance(s.position, target) <= PARK_THROTTLE_OFF_FT;
                if self.stopping || parking_close {
                    command.control = ground(0.0, 0.0, self.steer(s, heading));
                } else {
                    let mut speed = taxi_speed(error);
                    // Slow for an anchor it stops at (the first one out,
                    // every one in), so it stops there, not 90 ft on.
                    let stops = if self.phase == Phase::Taxi {
                        self.leg == 0
                    } else {
                        !self.parking_leg()
                    };
                    if stops {
                        let d = horizontal_distance(s.position, target);
                        speed = speed.min(
                            (2.0 * STOP_APPROACH_DECEL_FPS2 * d)
                                .sqrt()
                                .max(SLOW_TAXI_FPS),
                        );
                    }
                    let (throttle, brakes) = taxi_throttle(horizontal(s.velocity), speed, s);
                    command.control = ground(throttle, 0.0, self.steer(s, heading));
                    command.brakes = brakes;
                }
                if self.phase == Phase::TaxiClear {
                    command.flaps_down = false;
                }
            }
            Phase::LineUp => {
                let (along, cross) = self.frame(s.position, self.spot);
                let remaining = -along;
                let (heading, speed) = if cross.abs() <= CENTERLINE_TOLERANCE_FT {
                    // On the centerline: straight to the spot, slowing to stop.
                    let heading = course
                        + (-cross)
                            .atan2(remaining.max(TAXI_LOOKAHEAD_FT))
                            .to_degrees();
                    let speed = (remaining * 0.5)
                        .clamp(5.0, TAXI_SPEED_FPS)
                        .min(taxi_speed(wrap_deg(heading - s.heading_deg).abs()));
                    (heading, speed)
                } else {
                    let distance = horizontal_distance(s.position, self.spot);
                    let mut back = (distance - LINEUP_AIM_STEP_FT).max(0.0);
                    // Fitted (agent decision, slice CL-AP 2026-10-11): never
                    // aim farther back than the last taxi anchor, which
                    // stands on the centre line behind the spot where the
                    // taxiway meets it. Aiming as far back as it was away
                    // took a wingman queued on that taxiway across the
                    // grass behind it.
                    if let Some(anchors) = self.runway.anchors {
                        let (along, cross) = self.frame(anchors.taxi_out[3], self.spot);
                        if along < 0.0 && cross.abs() <= CENTERLINE_TOLERANCE_FT {
                            back = back.min(-along);
                        }
                    }
                    let aim = self.point(self.spot, -back, 0.0);
                    let heading = bearing_deg(s.position, aim);
                    (heading, taxi_speed(wrap_deg(heading - s.heading_deg).abs()))
                };
                if self.stopping {
                    command.control = ground(0.0, 0.0, self.steer(s, heading));
                } else {
                    let (throttle, brakes) = taxi_throttle(horizontal(s.velocity), speed, s);
                    command.control = ground(throttle, 0.0, self.steer(s, heading));
                    command.brakes = brakes;
                }
            }
            Phase::TakeoffRoll => {
                let rotating = self
                    .timer
                    .map(|t| seconds(s.tick - t) - ROLL_FULL_POWER_S)
                    .filter(|t| *t >= 0.0);
                let requested = match rotating {
                    Some(t) if t < ROTATION_S => ROTATION_NOSE_DEG,
                    Some(_) => LATE_ROTATION_NOSE_DEG,
                    None => 0.0,
                };
                // B44: no pitch-up on the ground below minimum speed.
                let target = super::steering::ground_pitch_override(
                    0.0,
                    requested,
                    super::ScalarSpeed(s.speed_fps),
                    super::ScalarSpeed(s.minimum_speed_fps),
                    false,
                )
                .unwrap_or(0.0);
                let pitch = if target > 0.0 {
                    ((target - s.body_pitch_deg) * 0.15 + target / 16.0).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                let (along, cross) = self.frame(s.position, self.spot);
                let heading = course + (-cross).atan2(400.0).to_degrees().clamp(-5.0, 5.0);
                command.control = ground(1.0, pitch, self.steer(s, heading));
                command.brakes = false;
                command.flaps_down = true;
                command.afterburner = s.has_afterburner
                    && along > self.runway.length_ft * BURNER_RUNWAY_FRACTION
                    && s.speed_fps < s.minimum_speed_fps;
                if self.lift == Lift::ShortJet {
                    // Retail short takeoff: the nozzles come down for the
                    // last of the roll (fitted share of the minimum speed).
                    command.lift.nozzle_deg = Some(
                        if s.speed_fps >= SHORT_NOZZLE_SPEED_SHARE * s.minimum_speed_fps {
                            SHORT_NOZZLES_DEG[0]
                        } else {
                            0.0
                        },
                    );
                }
            }
            Phase::ClimbOut => {
                let short = self.lift == Lift::ShortJet;
                // Retail short takeoff: 10 degrees with the nozzles at 40
                // up to 250 ft, then at 20 while it gathers speed.
                let low = short && s.agl_ft < SHORT_CLIMB_AGL_FT;
                // BMB-AI: a heavy below its clean minimum climbs shallow with
                // its gear up until it has the speed to raise the flaps.
                let slow = !short && too_slow_for_flaps_up(s);
                command.control = Control::Air(AirGuidance {
                    heading_deg: course,
                    flight_path_pitch_deg: if low {
                        SHORT_CLIMB_DEG
                    } else if slow {
                        SLOW_CLIMB_OUT_PITCH_DEG
                    } else {
                        CLIMB_OUT_PITCH_DEG
                    },
                    speed_fps: s.maximum_speed_fps,
                    wings_level: height < WINGS_LEVEL_HEIGHT_FT,
                    terrain_floor: false,
                    full_power: true,
                    landing: None,
                    bank_limit_deg: NO_BANK_LIMIT_DEG,
                });
                command.brakes = false;
                command.gear_down = !(complete || slow && height >= SLOW_CLIMB_GEAR_UP_FT);
                command.flaps_down = !complete;
                command.afterburner = s.has_afterburner && s.speed_fps < s.minimum_speed_fps;
                if short {
                    command.lift.nozzle_deg = Some(if complete {
                        0.0
                    } else if low {
                        SHORT_NOZZLES_DEG[1]
                    } else {
                        SHORT_NOZZLES_DEG[2]
                    });
                }
            }
            Phase::Inbound => {
                let (mut target, speed) = self.inbound_target(s);
                // Round the threat rings it knows (slice H2).
                if let Some([x, z]) = s.detour {
                    target = [x, target[1], z];
                }
                command.control = Control::Air(fly_to(s, target, speed));
                command.gear_down = false;
                command.flaps_down = false;
                command.brakes = false;
            }
            Phase::Marshal if self.climb_away.is_some() => {
                // Go-around: full power, wings free, on the landing course.
                command.control = Control::Air(AirGuidance {
                    heading_deg: course,
                    flight_path_pitch_deg: if s.speed_fps < s.minimum_speed_fps {
                        0.0
                    } else {
                        GO_AROUND_PITCH_DEG
                    },
                    speed_fps: s.maximum_speed_fps,
                    wings_level: false,
                    terrain_floor: true,
                    full_power: true,
                    landing: None,
                    bank_limit_deg: NO_BANK_LIMIT_DEG,
                });
                command.gear_down = height < GO_AROUND_GEAR_UP_FT;
                command.flaps_down = s.speed_fps < flaps_speed(s);
                command.brakes = false;
            }
            Phase::Marshal if self.fuel_hold.is_some() && self.climb_away.is_none() => {
                let hold = self.fuel_hold.expect("checked above");
                command.control = Control::Air(hold_guidance(s, &hold));
                command.gear_down = false;
                command.flaps_down = false;
            }
            Phase::Marshal => {
                let target = self
                    .marshal_target
                    .unwrap_or_else(|| self.marshal_corner(s.position, s.wing_position));
                let mut guidance = fly_to(s, target, self.marshal_speed(s));
                // A conventional marshal turns at the pattern's bank
                // (2026-12-27): a light heavy's speed alone allowed 49
                // degrees after its B10 hold.
                if !self.lift.vertical() {
                    guidance.bank_limit_deg = pattern::pattern_bank_deg(s);
                }
                command.control = Control::Air(guidance);
                command.gear_down = false;
                command.flaps_down = false;
            }
            Phase::Approach if self.pattern.is_some() && !self.lift.vertical() => {
                let plan = self.pattern.expect("checked above");
                let at = self.pattern_where(s);
                // No landing's rudder on the pattern's legs: its wings-level
                // band made the turn onto final a slow flat yaw. The final
                // has it as before.
                let (guidance, gear, flaps_point) = plan.guide(s, at, self.flaps_up);
                command.control = Control::Air(guidance);
                command.gear_down = gear;
                if plan.leg == pattern::Leg::Upwind {
                    command.flaps_down = !self.flaps_up || s.speed_fps < flaps_speed(s);
                } else {
                    // First flaps abeam midfield (FAA ch. 8), once slow
                    // enough for them.
                    self.flaps_up = self.flaps_up && !(flaps_point && s.speed_fps < flaps_speed(s));
                    command.flaps_down = !self.flaps_up;
                }
            }
            Phase::Approach => {
                let speed = match self.lift {
                    // Retail: a helicopter at most 146 ft/s on the gates.
                    Lift::Rotor => self.marshal_speed(s).min(VERTICAL_GATE_SPEED_FPS),
                    // A jet slows to its final speed for the fourth gate,
                    // where it comes to the hover.
                    Lift::Jet if self.leg >= 3 => final_speed(s),
                    _ if self.leg == 0 => self.marshal_speed(s),
                    _ => self.marshal_speed(s).min(GATE_SPEED_LIMIT_FPS),
                };
                // Gear down on the gates: the landing's rudder lines up the
                // last few degrees (T.O.R.E, John, 2026-12-21).
                command.control = Control::Air(AirGuidance {
                    landing: Some(super::steering_adapter::LandingRudder::default()),
                    ..fly_to(s, self.gate(self.leg), speed)
                });
                self.flaps_up = self.flaps_up && s.speed_fps >= flaps_speed(s);
                command.flaps_down = !self.flaps_up;
            }
            Phase::Final => {
                let (along, cross) = self.frame(s.position, self.landing_point());
                let to_aim = -along;
                // The player's ILS path, in wheel height above the runway.
                let path = crate::airport::glide_path_height_ft(
                    to_aim - crate::airport::AIM_PAST_THRESHOLD_FT,
                );
                let mut pitch = -APPROACH_PATH_DEG
                    + ((path - height) * GLIDE_CORRECTION_DEG_PER_FT)
                        .clamp(-GLIDE_CORRECTION_LIMIT_DEG, GLIDE_CORRECTION_LIMIT_DEG);
                // Begin easing at a height proportional to descent speed,
                // before a fast final consumes the pitch response time.
                // Keep at least the fitted 1.5 degree descent to the wheels.
                let flare = (-height / (FLARE_SETTLE_S * s.speed_fps.max(1.0)))
                    .atan()
                    .to_degrees()
                    .min(FLARE_PITCH_DEG);
                pitch = pitch.max(flare);
                // Fitted (agent decision, 2026-09-29): short of the threshold,
                // where terrain can stand above the runway (KURILE 3, NSK 6),
                // hold level rather than descend with the wheels closer than
                // FINAL_TERRAIN_CLEARANCE_FT to the ground below.
                if to_aim > crate::airport::AIM_PAST_THRESHOLD_FT
                    && s.agl_ft - s.ground_clearance_ft < FINAL_TERRAIN_CLEARANCE_FT
                {
                    pitch = pitch.max(0.0);
                }
                // Fitted (B52-9): an aircraft whose wheels need power to taxi
                // (the B-52) is slow to roll and yaw, and the shared lookahead
                // let it snake across the line (190 ft right, then 150 ft
                // left of it at the touchdown, off the runway's edge).
                let lookahead_min = if heavy_airfield(s) {
                    HEAVY_FINAL_LOOKAHEAD_MIN_FT
                } else {
                    FINAL_LOOKAHEAD_MIN_FT
                };
                let lookahead = (to_aim * 0.25).clamp(lookahead_min, FINAL_LOOKAHEAD_MAX_FT);
                let h = self.course();
                let crosswind = s.wind[0] * h.cos() - s.wind[2] * h.sin();
                let correction = -(crosswind / s.speed_fps.max(1.0)).clamp(-0.5, 0.5).asin();
                let heading = course
                    + (-cross)
                        .atan2(lookahead)
                        .to_degrees()
                        .clamp(-FINAL_INTERCEPT_LIMIT_DEG, FINAL_INTERCEPT_LIMIT_DEG)
                    + correction.to_degrees();
                self.flaps_up = self.flaps_up && s.speed_fps >= flaps_speed(s);
                command.control = Control::Air(AirGuidance {
                    heading_deg: heading,
                    flight_path_pitch_deg: pitch,
                    // Fitted: the throttle closes in the flare so the
                    // aircraft settles instead of floating on its speed hold.
                    speed_fps: if height < FLARE_HEIGHT_FT {
                        s.minimum_speed_fps
                    } else if self.lift.vertical() {
                        final_speed(s)
                    } else {
                        conventional_final_speed(s)
                    },
                    wings_level: height < WINGS_LEVEL_HEIGHT_FT,
                    terrain_floor: false,
                    full_power: false,
                    landing: Some(super::steering_adapter::LandingRudder {
                        crab_deg: correction.to_degrees(),
                        decrab: decrab_share(height, s.velocity[1]),
                    }),
                    bank_limit_deg: NO_BANK_LIMIT_DEG,
                });
                command.flaps_down = !self.flaps_up;
            }
            Phase::Rollout => {
                let (_, cross) = self.frame(s.position, self.landing_point());
                let heading = course + (-cross).atan2(500.0).to_degrees().clamp(-10.0, 10.0);
                command.control = ground(0.0, ROLLOUT_ELEVATOR, self.steer(s, heading));
                command.flaps_down = true;
            }
            Phase::VerticalHold
            | Phase::VerticalClimb
            | Phase::Transition
            | Phase::HoverApproach
            | Phase::VerticalDescent
            | Phase::Settle
            | Phase::AirTaxi => self.vertical_command(s, complete, &mut command),
        }
        if self.phase == Phase::TaxiClear && self.lift == Lift::Jet {
            // After a vertical landing a jet taxis in with its nozzles aft.
            command.lift.nozzle_deg = Some(0.0);
        }
        // Fitted (agent decision, 2026-09-29): on the approach the ground
        // that counts is the ground on the way to the gate being flown to,
        // and a hold stops the descent without holding the heading, so the
        // aircraft keeps steering for its gate above the terrain and joins
        // the path once past it. On the 3 degree path the lower gates put
        // hills beyond them inside the 12,000 ft look-ahead, and holding the
        // heading flew the aircraft away from its gate for minutes (NSK 6).
        let approach = self.phase == Phase::Approach;
        let terrain = if approach {
            s.terrain_to_gate_ft
        } else {
            s.terrain_ahead_ft
        };
        if let Control::Air(guidance) = &mut command.control
            && matches!(
                self.phase,
                Phase::ClimbOut | Phase::Inbound | Phase::Marshal | Phase::Approach
            )
            && terrain > self.landing_point()[1] + TERRAIN_IGNORED_FT
            && !self.on_centerline_path(s)
        {
            let clearance = s.position[1] - terrain;
            if clearance < TERRAIN_CLIMB_FT || (!approach && clearance < TERRAIN_HOLD_FT) {
                // Preserve lift while clearing a ridge. A steep turn toward
                // the next marshal corner could otherwise undo the climb.
                guidance.wings_level = true;
                guidance.heading_deg = s.heading_deg;
            }
            if clearance < TERRAIN_CLIMB_FT {
                guidance.flight_path_pitch_deg =
                    guidance.flight_path_pitch_deg.max(TERRAIN_CLIMB_DEG);
                guidance.full_power = true;
            } else if clearance < TERRAIN_HOLD_FT {
                guidance.flight_path_pitch_deg = guidance.flight_path_pitch_deg.max(0.0);
            }
        }
        // Not in the flare: a speedbrake there makes the aircraft balloon.
        let flaring = self.phase == Phase::Final
            && height
                < (s.speed_fps * FLARE_SETTLE_S * GO_AROUND_DESCENT_DEG.to_radians().tan())
                    .max(FLARE_HEIGHT_FT);
        if let Control::Air(guidance) = command.control
            && matches!(self.phase, Phase::Marshal | Phase::Approach | Phase::Final)
        {
            // Fitted (agent decision, 2026-09-29): never with the aircraft
            // below its final path; the drag then only deepens the sink.
            let below_path = self.phase == Phase::Final && {
                let (path, height) = self.final_path(s);
                height < path
            };
            command.brakes = !guidance.full_power
                && !flaring
                && !below_path
                && s.speed_fps > guidance.speed_fps + SPEEDBRAKE_MARGIN_FPS;
        }
        command
    }

    /// The private route leg: toward the airport at the route's altitude and
    /// speed, through the B48 route command.
    fn inbound_target(&self, s: &Situation) -> ([f64; 3], f64) {
        let target = self.landing_point();
        let distance = horizontal_distance(s.position, target);
        let (altitude, speed) = match self.route {
            // A helicopter goes home at its own cruise and at its marshal
            // height over the field, not on the fighters' route (fitted,
            // slice H2; the cruise is slice H3's).
            _ if self.lift == Lift::Rotor => (target[1] + ROTOR_MARSHAL_AGL_FT, s.cruise_speed_fps),
            Some(route) => route,
            None => (target[1], s.cruise_speed_fps),
        };
        let command = super::route::route_command(
            &super::route::RouteInputs {
                waypoint: Some(super::route::Waypoint {
                    altitude_ft: altitude,
                    speed: super::ScalarSpeed(speed),
                    landing: true,
                    distance_ft: distance,
                }),
                has_airport: true,
                // The private route carries no leader altitude jitter.
                wing_leader: false,
                limits: super::SpeedLimits {
                    minimum: super::ScalarSpeed(s.minimum_speed_fps),
                    maximum: super::ScalarSpeed(s.maximum_speed_fps.max(s.minimum_speed_fps)),
                    corner: super::ScalarSpeed(s.corner_speed_fps),
                },
            },
            &mut super::DecisionRandom::seeded(0),
        );
        match command {
            Ok(super::route::RouteCommand::Fly {
                altitude_ft, speed, ..
            }) => ([target[0], altitude_ft, target[2]], speed.0),
            _ => ([target[0], altitude, target[2]], speed),
        }
    }

    fn activity(&self) -> Activity {
        match self.phase {
            Phase::Waiting => Activity::Waiting,
            Phase::Taxi | Phase::LineUp | Phase::TaxiClear | Phase::AirTaxi => Activity::Taxiing,
            Phase::TakeoffRoll
            | Phase::ClimbOut
            | Phase::VerticalHold
            | Phase::VerticalClimb
            | Phase::Transition => Activity::TakingOff,
            Phase::Inbound => Activity::ReturningToBase,
            Phase::Marshal => Activity::HoldingMarshal,
            Phase::Approach
            | Phase::Final
            | Phase::Rollout
            | Phase::HoverApproach
            | Phase::VerticalDescent
            | Phase::Settle => Activity::Landing,
            Phase::Parked => Activity::Landed,
        }
    }

    /// Spec-derived marshal and first-gate speed: (maximum + corner) / 2;
    /// a helicopter's (3 maximum + corner) / 4.
    fn marshal_speed(&self, s: &Situation) -> f64 {
        if self.lift == Lift::Rotor {
            (3.0 * s.maximum_speed_fps + s.corner_speed_fps) / 4.0
        } else {
            (s.maximum_speed_fps + s.corner_speed_fps) / 2.0
        }
    }
}

/// The speed below which the flaps come down on the approach and in a
/// go-around: the retail 200 kt, or [`FLAPS_CLEAN_MARGIN`] times the clean
/// minimum when that is higher (BMB-AI).
fn flaps_speed(s: &Situation) -> f64 {
    FLAPS_SPEED_FPS.max(FLAPS_CLEAN_MARGIN * s.clean_minimum_fps)
}

/// Whether the aircraft is too slow after liftoff to raise its flaps: below
/// [`CLIMB_FLAPS_UP_MARGIN`] times its clean minimum, for an aircraft whose
/// clean minimum is high enough that [`flaps_speed`] is not the retail 200 kt
/// (BMB-AI).
fn too_slow_for_flaps_up(s: &Situation) -> bool {
    // Only an aircraft the flaps law also holds (its flaps-up minimum is above
    // 190 kt): the transports, whose clean minimum is 100 to 180 kt, finish
    // their climb-out at 650 ft exactly as before.
    FLAPS_CLEAN_MARGIN * s.clean_minimum_fps > FLAPS_SPEED_FPS
        && s.speed_fps < CLIMB_FLAPS_UP_MARGIN * s.clean_minimum_fps
}

/// Final speed: the fitted multiple of minimum speed under the retail cap.
/// B10: a clockwise orbit of [`HOLD_RADIUS_FT`] round the hold's centre at
/// its altitude, at the pattern's heavy bank, at 250 kt or the clean pattern
/// speed if faster.
fn hold_guidance(s: &Situation, hold: &FuelHold) -> AirGuidance {
    let (dx, dz) = (
        s.position[0] - hold.centre[0],
        s.position[2] - hold.centre[2],
    );
    let distance = dx.hypot(dz);
    let bearing = dx.atan2(dz).to_degrees();
    let turn = pattern::turn_radius_ft(s.speed_fps, 0.0, pattern::HEAVY_PATTERN_BANK_DEG);
    // Outside the circle the track is on the right: turn toward it. On the
    // way out to it, round the known rings first (2026-12-27).
    let heading = match s.detour {
        Some([x, z]) => (x - s.position[0]).atan2(z - s.position[2]).to_degrees(),
        None => bearing + 90.0 + pattern::intercept_deg(distance - HOLD_RADIUS_FT, turn),
    };
    let pitch = (hold.centre[1] - s.position[1])
        .atan2(8_000.0)
        .to_degrees()
        .clamp(-6.0, 6.0);
    AirGuidance {
        heading_deg: heading,
        flight_path_pitch_deg: pitch,
        speed_fps: pattern::clean_pattern_speed(s)
            .max(pattern::JOIN_SPEED_FPS.min(s.maximum_speed_fps)),
        wings_level: false,
        terrain_floor: true,
        full_power: false,
        landing: None,
        bank_limit_deg: pattern::HEAVY_PATTERN_BANK_DEG,
    }
}

/// The final's speed: 1.1 times the minimum, with the approach lift margin.
/// B9 (opinionated, John 2026-12-27): the retail 293 ft/s cap no longer
/// applies; it only ever bound an aircraft whose safe final is faster (a
/// full B-52's), and holding that one to the cap flew it below its safe
/// speed.
fn final_speed(s: &Situation) -> f64 {
    (APPROACH_SPEED_FACTOR * s.minimum_speed_fps).max(s.approach_minimum_fps)
}

/// A conventional final's speed: [`final_speed`] for the flaps down, even
/// while they are still up (fitted, agent, 2026-12-27). With the 293 ft/s
/// cap gone (B9) a Tu-26 whose 1.1 times its clean minimum (221 kt) is over
/// the speed its flaps come down at (`flaps_speed`) held that speed with
/// its flaps up all the way down, touched down at 211 kt and ran 1,774 ft
/// off a 5,532 ft runway; the cap used to slow it through the flaps' speed
/// (167 kt, 37 ft left). Aimed at the flaps-down speed it slows through
/// `flaps_speed`, which is never under 1.05 times its clean minimum, and
/// lowers them. Unchanged once the flaps are down, and for any aircraft
/// whose flaps-down speed is still over `flaps_speed` (it keeps them up, as
/// before, and so the speed it flies is its clean final's).
fn conventional_final_speed(s: &Situation) -> f64 {
    let flaps_down = (APPROACH_SPEED_FACTOR * s.minimum_speed_fps.min(s.flaps_minimum_fps))
        .max(s.approach_minimum_fps);
    if flaps_down < flaps_speed(s) {
        flaps_down
    } else {
        final_speed(s)
    }
}

/// Fitted runway-end choice; see [`Sequence::landing`].
pub fn choose_landing_end(
    runway: &RunwayView,
    position: [f64; 3],
    wind: [f64; 3],
    max_takeoff_lbs: f64,
) -> ApproachEnd {
    let headwind = |end: ApproachEnd| {
        crate::runway_wind::assessment(max_takeoff_lbs, wind, runway.heading_from(end))
            .map_or(0.0, |a| a.headwind_knots - a.tailwind_knots)
    };
    let (near, far) = (headwind(ApproachEnd::Near), headwind(ApproachEnd::Far));
    if (near - far).abs() >= 1.0 {
        return if near > far {
            ApproachEnd::Near
        } else {
            ApproachEnd::Far
        };
    }
    // Arrival side: an aircraft behind the near threshold lands toward the
    // runway heading.
    let along = (position[0] - runway.center[0]) * runway.heading.sin()
        + (position[2] - runway.center[2]) * runway.heading.cos();
    if along <= 0.0 {
        ApproachEnd::Near
    } else {
        ApproachEnd::Far
    }
}

/// How far, in feet, the ground stands above the 3 degree approach path
/// to `end` anywhere from the aim point out to the first gate (negative
/// when the path is clear by that much everywhere).
pub fn path_obstruction_ft(
    runway: &RunwayView,
    end: ApproachEnd,
    ground: &dyn Fn(f64, f64) -> f64,
) -> f64 {
    let threshold = runway.threshold(end);
    let heading = runway.heading_from(end);
    let (sin, cos) = (heading.sin(), heading.cos());
    let aim = crate::airport::AIM_PAST_THRESHOLD_FT;
    let mut worst = f64::MIN;
    let mut out = 0.0;
    while out <= APPROACH_GATES_FT[0] {
        // `out` feet before the aim point, along the approach.
        let back = out - aim;
        let (x, z) = (threshold[0] - sin * back, threshold[2] - cos * back);
        let path = runway.elevation_ft + crate::airport::glide_path_height_ft(back);
        worst = worst.max(ground(x, z) - path);
        out += 1_000.0;
    }
    worst
}

/// Fly toward a point: heading straight at it, flight path toward its
/// altitude over at least 5000 ft, within 10 degrees (fitted).
fn fly_to(s: &Situation, target: [f64; 3], speed: f64) -> AirGuidance {
    let dx = target[0] - s.position[0];
    let dz = target[2] - s.position[2];
    AirGuidance {
        heading_deg: dx.atan2(dz).to_degrees(),
        flight_path_pitch_deg: (target[1] - s.position[1])
            .atan2(dx.hypot(dz).max(5000.0))
            .to_degrees()
            .clamp(-10.0, 10.0),
        speed_fps: speed,
        wings_level: false,
        terrain_floor: true,
        full_power: false,
        landing: None,
        bank_limit_deg: NO_BANK_LIMIT_DEG,
    }
}

/// The landing's decrab (opinionated, T.O.R.E, John, 2026-12-21: crab on
/// the approach, then take the crab out with rudder before the touchdown;
/// the timing is fitted, agent): none until the wheels are
/// [`DECRAB_START_S`] from the runway at the present sink, all of it from
/// [`DECRAB_FULL_S`], and only with the wings held level (below
/// [`WINGS_LEVEL_HEIGHT_FT`]). The side force turns the path toward the nose
/// within about a second, so a decrab begun earlier lets the aircraft drift
/// downwind before it touches.
pub fn decrab_share(height_ft: f64, vertical_fps: f64) -> f64 {
    if height_ft >= WINGS_LEVEL_HEIGHT_FT {
        return 0.0;
    }
    let to_touchdown = height_ft.max(0.0) / (-vertical_fps).max(1.0);
    ((DECRAB_START_S - to_touchdown) / (DECRAB_START_S - DECRAB_FULL_S)).clamp(0.0, 1.0)
}

/// Spec-derived taxi speed by heading error: 50 ft/s under 5 degrees,
/// otherwise a quarter of it (see [`SLOW_TAXI_FPS`] for the pivot case).
fn taxi_speed(heading_error_deg: f64) -> f64 {
    if heading_error_deg < ALIGNED_HEADING_DEG {
        TAXI_SPEED_FPS
    } else {
        SLOW_TAXI_FPS
    }
}

/// Fitted taxi speed control: gentle power below the target, brakes well
/// above it. An aircraft whose wheels need power to taxi
/// ([`Situation::heavy_airfield`], the B-52) coasts when it is over the
/// target (B52-9): its rolling deceleration, 4.8 ft/s squared, does the
/// slowing, where the floor held the throttle on and it ran past the anchor
/// it stops at, turned back for it and swung 30 ft off the taxiway.
fn taxi_throttle(speed: f64, target: f64, s: &Situation) -> (f64, bool) {
    if speed > target + 8.0 {
        (0.0, true)
    } else if heavy_airfield(s) && speed > target {
        (0.0, false)
    } else {
        (
            (s.taxi_throttle_floor + 0.05 + (target - speed) * 0.02)
                .clamp(0.0, s.taxi_throttle_max),
            false,
        )
    }
}

/// Rudder for a ground heading. The requested turn rate is bounded by the
/// B44 ground turn floor (35 deg/s) and inverted through the fitted
/// nosewheel authority.
fn ground_yaw(s: &Situation, heading_deg: f64) -> f64 {
    let error = wrap_deg(heading_deg - s.heading_deg);
    let limit = super::steering::GROUND_TURN_RATE_FLOOR_DEG_PER_S;
    let rate = (error * GROUND_HEADING_GAIN)
        .clamp(-limit, limit)
        .to_radians();
    let authority = NOSEWHEEL_YAW_RATE_RAD_S
        * (s.speed_fps.max(horizontal(s.velocity)) / NOSEWHEEL_FULL_SPEED_FPS).clamp(0.0, 1.0);
    (rate / authority.max(0.05)).clamp(-1.0, 1.0)
}

/// The point `lookahead` feet ahead of `position`'s projection on the line
/// from `from` to `to`, never past `to` (see [`TAXI_LEG_LOOKAHEAD_FT`]).
fn leg_aim(position: [f64; 3], from: [f64; 3], to: [f64; 3], lookahead: f64) -> [f64; 3] {
    let leg = sub(to, from);
    let length = horizontal(leg);
    if length < 1.0 {
        return to;
    }
    let along = (dot2(sub(position, from), leg) / length).clamp(0.0, length);
    let at = ((along + lookahead) / length).min(1.0);
    [from[0] + leg[0] * at, to[1], from[2] + leg[2] * at]
}

fn recheck_ticks(seconds: f64) -> u64 {
    (seconds * 120.0).round() as u64
}

fn bearing_deg(from: [f64; 3], to: [f64; 3]) -> f64 {
    (to[0] - from[0]).atan2(to[2] - from[2]).to_degrees()
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot2(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[2] * b[2]
}

/// Horizontal distance from `p` to the segment `a`..`b`.
fn segment_distance(p: [f64; 3], a: [f64; 3], b: [f64; 3]) -> f64 {
    let ab = sub(b, a);
    let length = dot2(ab, ab);
    let t = if length > 0.0 {
        (dot2(sub(p, a), ab) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    horizontal_distance(p, [a[0] + ab[0] * t, 0.0, a[2] + ab[2] * t])
}

fn horizontal(v: [f64; 3]) -> f64 {
    v[0].hypot(v[2])
}

fn horizontal_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).hypot(a[2] - b[2])
}

fn seconds(ticks: u64) -> f64 {
    ticks as f64 / 120.0
}

fn wrap_deg(value: f64) -> f64 {
    (value + 180.0).rem_euclid(360.0) - 180.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::threat::FlightState;

    fn runway() -> RunwayView {
        RunwayView {
            airport: 1,
            object: 2,
            center: [0., 0., 0.],
            heading: 0.,
            length_ft: 8000.,
            elevation_ft: 0.,
            anchors: None,
        }
    }

    fn landing() -> Sequence {
        Sequence::landing(
            LandingOrder {
                runway: runway(),
                reason: LandingReason::Ordered,
            },
            [0., 5000., -90_000.],
            [0.; 3],
            40_000.,
            None,
        )
    }

    /// On the final course `out_ft` before the landing point, `height_ft`
    /// above the runway, at `speed_fps`.
    fn on_final(seq: &Sequence, out_ft: f64, height_ft: f64, speed_fps: f64) -> Situation {
        let lp = seq.landing_point();
        let course = seq.course();
        let position = [
            lp[0] - out_ft * course.sin(),
            height_ft + 8.,
            lp[2] - out_ft * course.cos(),
        ];
        Situation {
            tick: 1,
            position,
            velocity: [speed_fps * course.sin(), 0., speed_fps * course.cos()],
            heading_deg: course.to_degrees(),
            body_pitch_deg: 0.,
            speed_fps,
            on_ground: false,
            agl_ft: height_ft,
            terrain_ahead_ft: 0.,
            ground_clearance_ft: 8.,
            minimum_speed_fps: 150.,
            terrain_to_gate_ft: f64::MIN,
            approach_minimum_fps: 230.,
            clean_minimum_fps: 170.,
            taxi_throttle_max: TAXI_THROTTLE_MAX,
            taxi_throttle_floor: 0.,
            heavy_airfield: false,
            maximum_speed_fps: 1500.,
            corner_speed_fps: 400.,
            cruise_speed_fps: 440.,
            has_afterburner: true,
            wind: [0.; 3],
            wing_position: 0,
            turn_clear: true,
            runway_free: true,
            wing_landed: true,
            free_slot: Some(0),
            touchdown_safe: true,
            hover_capable: true,
            detour: None,
            flaps_minimum_fps: 150.0,
            turn_minimum_fps: 0.0,
            turn_minimum_flaps_fps: 0.0,
            max_takeoff_lbs: 50_000.0,
            bank_deg: 0.0,
            survey: pattern::Survey::default(),
            straight_in_clear: true,
            base_clear: true,
            pattern_open: true,
            runway_occupied: false,
            fuel_lbs: 10_000.0,
            landing_fuel_lbs: None,
            hold_centre: None,
        }
    }

    /// Where `s` is in the landing frame of `seq`.
    fn at(seq: &Sequence, s: &Situation) -> pattern::Where {
        seq.pattern_where(s)
    }

    /// `s` moved to (`along`, `cross`) in the landing frame at `height` over
    /// the runway, heading `heading_off` degrees from the landing course.
    fn placed(
        seq: &Sequence,
        mut s: Situation,
        along: f64,
        cross: f64,
        height: f64,
        heading_off: f64,
    ) -> Situation {
        let p = seq.point(seq.landing_point(), along, cross);
        s.position = [p[0], height + s.ground_clearance_ft, p[2]];
        s.agl_ft = height;
        s.heading_deg = seq.course().to_degrees() + heading_off;
        s
    }

    /// 2026-12-27: the pattern speed leaves the bank protection the pattern
    /// bank: the flaps-down turn speed when the pattern is flown with the
    /// flaps down, the clean one when it is flown too fast for them (the
    /// F-117 that never turned base).
    #[test]
    fn the_pattern_speed_leaves_the_pattern_bank() {
        use pattern::*;
        let seq = landing();
        let mut s = on_final(&seq, 40_000., 1_500., 300.);
        s.approach_minimum_fps = 0.;
        s.clean_minimum_fps = 200.;
        s.flaps_minimum_fps = 150.;
        let base = PATTERN_FLAPS_SPEED_FACTOR * 150.;
        assert!(base < flaps_speed(&s));
        assert!((pattern_speed(&s) - base).abs() < 1e-9);
        // Flown with the flaps down: their turn speed raises it.
        s.turn_minimum_flaps_fps = base + 20.;
        s.turn_minimum_fps = 500.;
        assert_eq!(pattern_speed(&s), base + 20.);
        // No flaps to lower (the F-117's minimum is the same with them): the
        // clean turn speed.
        s.flaps_minimum_fps = 260.;
        s.clean_minimum_fps = 260.;
        s.turn_minimum_flaps_fps = 0.;
        s.turn_minimum_fps = 400.;
        assert!(PATTERN_FLAPS_SPEED_FACTOR * 260. >= flaps_speed(&s));
        assert_eq!(pattern_speed(&s), 400.);
        // Nothing to read: unchanged.
        s.turn_minimum_fps = 0.;
        assert!((pattern_speed(&s) - PATTERN_FLAPS_SPEED_FACTOR * 260.).abs() < 1e-9);
    }

    #[test]
    fn the_pattern_is_sized_by_weight_and_landing_speed() {
        use pattern::*;
        let seq = landing();
        let fighter = on_final(&seq, 40_000., 1_500., 300.);
        let mut heavy = fighter;
        heavy.max_takeoff_lbs = 488_000.;
        heavy.flaps_minimum_fps = 260.;
        heavy.approach_minimum_fps = 280.;
        let f = Pattern::geometry(&fighter, -1.0, 8_000., Pattern::base_height_ft(&fighter));
        let h = Pattern::geometry(&heavy, -1.0, 8_000., Pattern::base_height_ft(&heavy));
        // A heavy turns at 25 degrees, a fighter at 30.
        assert_eq!((f.bank_deg, h.bank_deg), (30.0, 25.0));
        assert!(h.heavy && !f.heavy);
        // Both downwinds leave room for two turns, and at least half a mile.
        for p in [f, h] {
            assert!(p.offset_ft >= 2.0 * p.radius_ft * 1.15 - 1.0);
            assert!(p.offset_ft >= MIN_DOWNWIND_OFFSET_FT);
        }
        assert!(
            h.radius_ft > 1.5 * f.radius_ft,
            "{} {}",
            h.radius_ft,
            f.radius_ft
        );
        // Jets and heavies fly 1,500 ft; a slow light aircraft 1,000 ft.
        assert_eq!((f.height_ft, h.height_ft), (1_500.0, 1_500.0));
        let mut light = fighter;
        light.flaps_minimum_fps = 90.;
        light.approach_minimum_fps = 100.;
        assert_eq!(Pattern::base_height_ft(&light), 1_000.0);
        // The base leg is far enough out that the final starts at or above
        // the stability gate on the 3 degree path.
        for p in [f, h] {
            let roll_out = -(p.base_along_ft + p.radius_ft);
            assert!(crate::airport::glide_path_height_ft(roll_out - 1_000.) >= p.gate_ft - 1.0);
        }
        // A heavy's far-side crossing is at least 2,000 ft.
        assert!(h.cross_height_ft >= 2_000.0);
        assert_eq!(f.cross_height_ft, 2_000.0);
    }

    #[test]
    fn the_entry_is_chosen_by_the_side_the_aircraft_arrives_from() {
        use pattern::*;
        let seq = landing();
        let base = on_final(&seq, 40_000., 1_500., 300.);
        let plan = |along, cross, height, off| {
            let s = placed(&seq, base, along, cross, height, off);
            Pattern::plan(&s, at(&seq, &s), 8_000., &Survey::default())
        };
        // Left-hand by default: from the left a 45 degree entry, from the
        // right over the field.
        assert_eq!(plan(10_000., -30_000., 3_000., 90.).leg, Leg::Join);
        assert_eq!(plan(10_000., -30_000., 3_000., 90.).side, -1.0);
        assert_eq!(plan(10_000., 30_000., 3_000., -90.).leg, Leg::Crossover);
        // Lined up outside the final fix at or under the path: straight in.
        let path = crate::airport::glide_path_height_ft(30_000. - 1_000.);
        assert_eq!(plan(-30_000., 200., path, 5.).leg, Leg::Intercept);
        // Too high, too far off course or heading off the course: the pattern.
        assert_ne!(plan(-30_000., 200., path + 500., 5.).leg, Leg::Intercept);
        assert_ne!(plan(-30_000., 200., path, 60.).leg, Leg::Intercept);
        assert_ne!(plan(-30_000., 12_000., path, 5.).leg, Leg::Intercept);
        // Traffic in the way: no straight-in.
        let mut s = placed(&seq, base, -30_000., 200., path, 5.);
        s.straight_in_clear = false;
        assert_ne!(
            Pattern::plan(&s, at(&seq, &s), 8_000., &Survey::default()).leg,
            Leg::Intercept
        );
    }

    #[test]
    fn the_pattern_side_and_height_avoid_terrain_and_threats() {
        use pattern::*;
        let seq = landing();
        let s = placed(
            &seq,
            on_final(&seq, 40_000., 1_500., 300.),
            10_000.,
            -30_000.,
            3_000.,
            90.,
        );
        let plan = |survey: Survey| Pattern::plan(&s, at(&seq, &s), 8_000., &survey);
        let clear = Survey {
            ground_ft: [0.0, 0.0],
            threat: [false, false],
        };
        assert_eq!(plan(clear).side, -1.0);
        // High ground on the left only: right-hand, at the usual height.
        let p = plan(Survey {
            ground_ft: [2_000.0, 0.0],
            ..clear
        });
        assert_eq!((p.side, p.height_ft), (1.0, 1_500.0));
        // A known threat on the left only: right-hand.
        assert_eq!(
            plan(Survey {
                threat: [true, false],
                ..clear
            })
            .side,
            1.0
        );
        // Both sides high: the lower, raised 1,000 ft over its ground.
        let p = plan(Survey {
            ground_ft: [2_000.0, 1_200.0],
            ..clear
        });
        assert_eq!((p.side, p.height_ft), (1.0, 2_200.0));
        // A threat on both: left, over its ground.
        assert_eq!(
            plan(Survey {
                ground_ft: [800.0, 0.0],
                threat: [true, true]
            })
            .side,
            1.0
        );
        assert_eq!(
            plan(Survey {
                threat: [true, true],
                ..clear
            })
            .side,
            -1.0
        );
    }

    #[test]
    fn the_pattern_rolls_out_on_its_legs_and_extends_the_downwind_for_traffic() {
        use pattern::*;
        // The roll-out heading: perpendicular a radius out, along the leg on it.
        // Perpendicular a radius out (the close-in law caps it at 81).
        assert!(intercept_deg(4_000., 4_000.) > 80.0);
        assert!((intercept_deg(40_000., 4_000.) - 89.1).abs() < 0.1);
        assert_eq!(intercept_deg(0., 4_000.), 0.0);
        assert!(intercept_deg(-1_000., 4_000.) < 0.0);
        assert!(intercept_deg(100., 4_000.) < 10.0);
        let seq = landing();
        let base = on_final(&seq, 40_000., 1_500., 300.);
        let s = placed(&seq, base, 10_000., -30_000., 1_500., 90.);
        let mut p = Pattern::plan(&s, at(&seq, &s), 8_000., &Survey::default());
        p.leg = Leg::Downwind;
        // At the base turn with traffic ahead: the downwind goes on.
        let turn = placed(
            &seq,
            base,
            p.base_along_ft + p.radius_ft,
            -p.offset_ft,
            1_000.,
            180.,
        );
        assert_eq!(p.advance(&turn, at(&seq, &turn), false), Event::None);
        assert_eq!(p.leg, Leg::Downwind);
        assert!(p.turn_along_ft < p.base_along_ft);
        // Clear: base.
        let later = placed(
            &seq,
            base,
            p.turn_along_ft + p.radius_ft,
            -p.offset_ft,
            900.,
            180.,
        );
        assert_eq!(p.advance(&later, at(&seq, &later), true), Event::None);
        assert_eq!(p.leg, Leg::Base);
        // Too far out for traffic: back to the marshal.
        let mut q = Pattern::plan(&s, at(&seq, &s), 8_000., &Survey::default());
        q.leg = Leg::Downwind;
        let far = placed(
            &seq,
            base,
            q.base_along_ft - MAX_EXTENSION_FT,
            -q.offset_ft,
            1_000.,
            180.,
        );
        assert_eq!(q.advance(&far, at(&seq, &far), false), Event::Overflow);
        // The track distance left shrinks leg by leg.
        let mut r = Pattern::plan(&s, at(&seq, &s), 8_000., &Survey::default());
        r.leg = Leg::Downwind;
        let w = at(&seq, &placed(&seq, s, 0., -r.offset_ft, 1_500., 180.));
        let downwind = r.remaining_ft(w);
        r.leg = Leg::Base;
        let w = at(
            &seq,
            &placed(&seq, s, r.base_along_ft, -r.offset_ft / 2., 1_000., 90.),
        );
        assert!(r.remaining_ft(w) < downwind);
    }

    #[test]
    fn a_final_below_its_path_goes_around_early_and_never_holds_the_speedbrake() {
        // John, 2026-09-29: AI finals hold their path (fitted numbers).
        let path = |out: f64| out * APPROACH_PATH_DEG.to_radians().tan();
        let final_step = |height: f64, speed: f64| {
            let mut seq = landing();
            seq.phase = Phase::Final;
            let step = seq.step(&on_final(&seq, 8000., height, speed));
            (step, seq.phase())
        };
        // Fast and above the path: the speedbrake opens and the final goes on.
        let (step, phase) = final_step(path(8000.) + 100., 400.);
        assert!(step.command.brakes && !step.go_around);
        assert_eq!(phase, Phase::Final);
        // Fast but below the path: no speedbrake.
        let (step, _) = final_step(path(8000.) - 50., 400.);
        assert!(!step.command.brakes && !step.go_around);
        // More than PATH_LOST_FT below it: go around while there is height.
        let (step, phase) = final_step(path(8000.) - PATH_LOST_FT - 20., 240.);
        assert!(step.go_around);
        assert_eq!(phase, Phase::Marshal);
        // Under the floor the ordinary flare and landing rules apply instead.
        let (step, _) = final_step(PATH_LOST_FLOOR_FT - 20., 240.);
        assert!(!step.go_around);
    }

    #[test]
    fn a_heavy_too_heavy_for_its_runway_holds_until_light_enough() {
        // B10 (John 2026-12-27): it holds at 10,000 to 15,000 ft in a 20 nm
        // band until it can stop; B11 dumps the fuel there.
        let mut seq = landing();
        seq.phase = Phase::Marshal;
        let centre = [0., 12_000., -121_520.];
        let mut s = on_final(&seq, 30_000., 4_000., 400.);
        s.max_takeoff_lbs = 488_000.;
        s.fuel_lbs = 280_000.;
        s.landing_fuel_lbs = Some(150_000.);
        s.hold_centre = Some(centre);
        assert!(seq.wants_runway_check(s.tick));
        let step = seq.step(&s);
        assert_eq!(seq.phase(), Phase::Marshal);
        let hold = *seq.fuel_hold().expect("too heavy: it holds");
        assert_eq!((hold.landing_fuel_lbs, hold.centre), (150_000., centre));
        assert_eq!(seq.dump_target_lbs(), Some(150_000.));
        let Control::Air(g) = step.command.control else {
            panic!("the hold is flown")
        };
        assert_eq!(g.bank_limit_deg, pattern::HEAVY_PATTERN_BANK_DEG);
        assert!(g.flight_path_pitch_deg > 0., "it climbs to the hold");
        // Not again until a minute on; every tick it stays in the marshal.
        assert!(!seq.wants_runway_check(s.tick + 1));
        s.landing_fuel_lbs = None;
        for tick in [700, 1_300, 1_900] {
            s.tick = tick;
            seq.step(&s);
            assert_eq!(seq.phase(), Phase::Marshal, "held at tick {tick}");
        }
        // Light enough: the hold ends and the landing joins the pattern.
        s.fuel_lbs = 149_000.;
        s.tick = 2_500;
        seq.step(&s);
        assert!(seq.fuel_hold().is_none() && seq.dump_target_lbs().is_none());
        s.tick = 3_200;
        seq.step(&s);
        assert_eq!(seq.phase(), Phase::Approach);
    }

    /// 2026-12-27: a hold found on the inbound, far beyond the marshal,
    /// starts there: the heavy flies to its hold, not first to the field.
    #[test]
    fn a_hold_found_on_the_inbound_starts_there() {
        let mut seq = landing();
        seq.phase = Phase::Inbound;
        let centre = [0., 12_000., -121_520.];
        let mut s = on_final(&seq, 200_000., 12_000., 400.);
        s.max_takeoff_lbs = 488_000.;
        s.fuel_lbs = 280_000.;
        s.landing_fuel_lbs = Some(150_000.);
        s.hold_centre = Some(centre);
        let step = seq.step(&s);
        assert_eq!(seq.phase(), Phase::Marshal);
        assert!(seq.fuel_hold().is_some());
        let Control::Air(g) = step.command.control else {
            panic!("the hold is flown")
        };
        assert_eq!(g.bank_limit_deg, pattern::HEAVY_PATTERN_BANK_DEG);
        // One that fits flies on to the marshal as before.
        let mut seq = landing();
        seq.phase = Phase::Inbound;
        s.landing_fuel_lbs = Some(300_000.);
        seq.step(&s);
        assert_eq!(seq.phase(), Phase::Inbound);
    }

    #[test]
    fn a_heavy_that_fits_or_is_damaged_does_not_hold() {
        let mut seq = landing();
        seq.phase = Phase::Marshal;
        let mut s = on_final(&seq, 30_000., 4_000., 400.);
        s.fuel_lbs = 280_000.;
        s.hold_centre = Some([0., 12_000., -121_520.]);
        // Fits (or never will, or damaged: the mission passes infinity).
        s.landing_fuel_lbs = Some(f64::INFINITY);
        seq.step(&s);
        assert!(seq.fuel_hold().is_none());
        assert_eq!(seq.phase(), Phase::Approach);
        // A hold in progress ends at once when damage overrides it.
        let mut seq = landing();
        seq.phase = Phase::Marshal;
        s.landing_fuel_lbs = Some(150_000.);
        seq.step(&s);
        assert!(seq.fuel_hold().is_some());
        s.landing_fuel_lbs = Some(f64::INFINITY);
        s.tick += 1;
        seq.step(&s);
        assert!(seq.fuel_hold().is_none());
    }

    #[test]
    fn the_hold_is_an_orbit_round_its_centre() {
        let hold = FuelHold {
            landing_fuel_lbs: 1.,
            centre: [0., 12_000., 0.],
        };
        let mut s = on_final(&landing(), 0., 12_000., 420.);
        // On the circle due north of the centre: fly east (clockwise).
        s.position = [0., 12_000., HOLD_RADIUS_FT];
        let g = hold_guidance(&s, &hold);
        assert!((g.heading_deg.rem_euclid(360.) - 90.).abs() < 1.);
        assert!(g.flight_path_pitch_deg.abs() < 0.1);
        // Far outside: turn in toward the circle; inside: out to it.
        s.position = [0., 12_000., 3. * HOLD_RADIUS_FT];
        let outside = hold_guidance(&s, &hold).heading_deg.rem_euclid(360.);
        s.position = [0., 12_000., 0.3 * HOLD_RADIUS_FT];
        let inside = hold_guidance(&s, &hold).heading_deg.rem_euclid(360.);
        assert!(outside > 90. && outside <= 180., "outside {outside}");
        assert!((0. ..90.).contains(&inside), "inside {inside}");
    }

    /// 2026-12-27: on the way out to the hold a known ring across the leg
    /// is flown round (the mission's detour point), as on the way home.
    #[test]
    fn the_way_out_to_the_hold_goes_round_a_known_ring() {
        let hold = FuelHold {
            landing_fuel_lbs: 1.,
            centre: [0., 12_000., 0.],
        };
        let mut s = on_final(&landing(), 0., 12_000., 420.);
        s.position = [0., 12_000., 4. * HOLD_RADIUS_FT];
        s.detour = Some([60_000., 4. * HOLD_RADIUS_FT]);
        let g = hold_guidance(&s, &hold);
        assert!(
            (g.heading_deg.rem_euclid(360.) - 90.).abs() < 1e-6,
            "{}",
            g.heading_deg
        );
        assert_eq!(g.bank_limit_deg, pattern::HEAVY_PATTERN_BANK_DEG);
    }

    /// `seq` on the approach with its pattern planned for `s` and on `leg`.
    fn on_leg(seq: &mut Sequence, s: &Situation, leg: pattern::Leg) {
        seq.phase = Phase::Approach;
        let mut p =
            pattern::Pattern::plan(s, seq.pattern_where(s), 8_000., &pattern::Survey::default());
        p.leg = leg;
        seq.pattern = Some(p);
    }

    #[test]
    fn the_approach_minds_only_the_ground_on_the_way_to_its_leg() {
        // 2026-09-29: holding the heading over hills beyond the gate flew a
        // pair away from its gates for 700 s at NSK 6. The pattern
        // (2026-12-27) keeps the rule for the end of the leg it flies.
        let guide = |to_leg_end: f64, ahead: f64| {
            let mut seq = landing();
            let s0 = on_final(&seq, 40_000., 1_500., 300.);
            on_leg(&mut seq, &s0, pattern::Leg::Downwind);
            let offset = seq.pattern.unwrap().offset_ft;
            // On the downwind, abeam the far end, 300 ft inside it.
            let mut s = placed(&seq, s0, 6_000., -(offset - 300.), 1_500., 180.);
            s.terrain_ahead_ft = ahead;
            s.terrain_to_gate_ft = to_leg_end;
            match seq.step(&s).command.control {
                Control::Air(g) => (g.heading_deg, g.flight_path_pitch_deg, g.wings_level),
                other => panic!("{other:?}"),
            }
        };
        let (free_heading, _, _) = guide(0., 0.);
        // Hills beyond the leg's end change nothing.
        assert_eq!(guide(0., 1_400.), guide(0., 0.));
        // Hills on the way: no descent, but still steering along the leg.
        let (heading, pitch, level) = guide(1_000., 0.);
        assert_eq!(heading, free_heading);
        assert!(pitch >= 0. && !level);
        // Close above them: climb, wings level.
        let (_, pitch, level) = guide(1_200., 0.);
        assert!(pitch >= TERRAIN_CLIMB_DEG && level);
    }

    #[test]
    fn on_the_line_up_the_path_over_rising_ground_is_flown_down() {
        // 2026-10-20: at VLA Petrovka the 3 degree path runs 150 to 500 ft
        // above rising ground under the gates; the terrain hold kept an
        // F/A-18D 1,000 ft above it and it crossed the threshold 579 ft up.
        // The pattern's line-up onto the final keeps the rule (2026-12-27).
        let path = |out: f64| crate::airport::glide_path_height_ft(out - 1_000.);
        let guide = |leg: pattern::Leg, above_path: f64| {
            let mut seq = landing();
            let out = 16_000.;
            let height = path(out) + above_path;
            let s0 = on_final(&seq, out, height, 300.);
            on_leg(&mut seq, &s0, leg);
            // 400 ft off the centre line, closing on it: not yet established.
            let mut s = placed(&seq, s0, -out, 400., height, -20.);
            // Ground 300 ft under the aircraft on the way to the leg's end,
            // more than 300 ft above the runway: inside the hold and the
            // climb.
            s.terrain_to_gate_ft = s.position[1] - 300.;
            match seq.step(&s).command.control {
                Control::Air(g) => (g.flight_path_pitch_deg, g.wings_level),
                other => panic!("{other:?}"),
            }
        };
        // On the line-up, above the path or a little below it, the aircraft
        // keeps descending on the path.
        for above in [300., 0., -PATH_LOST_FT + 10.] {
            let (pitch, level) = guide(pattern::Leg::Intercept, above);
            if above > 0. {
                assert!(pitch < 0., "{above} ft above the path: {pitch}");
            }
            assert!(
                pitch < TERRAIN_CLIMB_DEG && !level,
                "{above}: {pitch} {level}"
            );
        }
        // Well below the path the terrain climb still applies.
        let (pitch, level) = guide(pattern::Leg::Intercept, -PATH_LOST_FT - 50.);
        assert!(pitch >= TERRAIN_CLIMB_DEG && level);
        // On the way into the pattern it applies too.
        let (pitch, level) = guide(pattern::Leg::Join, 300.);
        assert!(pitch >= TERRAIN_CLIMB_DEG && level);
    }

    #[test]
    fn a_final_over_high_ground_short_of_the_threshold_holds_level() {
        let pitch = |agl: f64| {
            let mut seq = landing();
            seq.phase = Phase::Final;
            let mut s = on_final(&seq, 3000., 105., 240.);
            s.agl_ft = agl;
            match seq.step(&s).command.control {
                Control::Air(g) => g.flight_path_pitch_deg,
                other => panic!("{other:?}"),
            }
        };
        assert!(pitch(113.) < -1.0, "over flat ground it descends");
        assert!(pitch(8. + FINAL_TERRAIN_CLEARANCE_FT - 5.) >= 0.0);
    }

    #[test]
    fn the_final_speed_keeps_the_approach_lift_margin() {
        let seq = landing();
        let mut s = on_final(&seq, 5000., 525., 240.);
        assert_eq!(final_speed(&s), 230.);
        s.approach_minimum_fps = 0.;
        assert!((final_speed(&s) - APPROACH_SPEED_FACTOR * 150.).abs() < 1e-9);
        // B9: a safe final faster than the retail 293 ft/s is flown.
        s.approach_minimum_fps = 400.;
        assert_eq!(final_speed(&s), 400.);
        assert!(final_speed(&s) > FINAL_SPEED_LIMIT_FPS);
    }

    /// 2026-12-27: a conventional final aims at its flaps-down speed while
    /// its flaps are still up, when that is under the flaps' speed, so it
    /// slows through the flaps' speed and lowers them (the Tu-26 trap).
    #[test]
    fn a_conventional_final_aims_at_its_flaps_down_speed() {
        let seq = landing();
        let mut s = on_final(&seq, 5000., 525., 240.);
        s.approach_minimum_fps = 0.;
        // Flaps up: a clean minimum of 340 ft/s, 1.1 times it over the
        // flaps' speed (1.05 times it), and 260 ft/s with them down.
        s.minimum_speed_fps = 340.;
        s.clean_minimum_fps = 340.;
        s.flaps_minimum_fps = 260.;
        assert!(final_speed(&s) > flaps_speed(&s));
        assert!((conventional_final_speed(&s) - APPROACH_SPEED_FACTOR * 260.).abs() < 1e-9);
        // The approach lift margin still bounds it.
        s.approach_minimum_fps = 320.;
        assert_eq!(conventional_final_speed(&s), 320.);
        // A flaps-down speed still over the flaps' speed keeps the clean
        // final, flaps up, as before.
        s.approach_minimum_fps = 400.;
        assert_eq!(conventional_final_speed(&s), final_speed(&s));
        // Flaps down: the same law as before.
        let mut down = on_final(&seq, 5000., 525., 240.);
        down.flaps_minimum_fps = down.minimum_speed_fps;
        assert_eq!(conventional_final_speed(&down), final_speed(&down));
    }

    #[test]
    fn phases_map_to_the_b47_flight_states() {
        use Phase::*;
        for phase in [Waiting, Taxi, LineUp, TakeoffRoll, ClimbOut] {
            assert_eq!(phase.flight_state(), FlightState::TakingOff);
        }
        assert_eq!(Inbound.flight_state(), FlightState::Free);
        for phase in [Marshal, Approach] {
            assert_eq!(phase.flight_state(), FlightState::EarlyApproach);
        }
        for phase in [Final, Rollout, TaxiClear, Parked] {
            assert_eq!(phase.flight_state(), FlightState::LateLanding);
        }
    }

    #[test]
    fn landing_end_follows_the_wind_then_the_arrival_side() {
        let r = runway();
        let south = [0., 5000., -50_000.];
        let north = [0., 5000., 50_000.];
        // Calm: land toward the side the aircraft is not on.
        assert_eq!(
            choose_landing_end(&r, south, [0.; 3], 40_000.),
            ApproachEnd::Near
        );
        assert_eq!(
            choose_landing_end(&r, north, [0.; 3], 40_000.),
            ApproachEnd::Far
        );
        // A 15 kt wind blowing toward the south favours landing north.
        let from_north = [0., 0., -15. * KNOT];
        assert_eq!(
            choose_landing_end(&r, north, from_north, 40_000.),
            ApproachEnd::Near
        );
        // Half a knot is not enough to override the arrival side.
        let breath = [0., 0., -0.4 * KNOT];
        assert_eq!(
            choose_landing_end(&r, north, breath, 40_000.),
            ApproachEnd::Far
        );
    }

    #[test]
    fn approach_gates_sit_on_the_player_ils_path() {
        // John, 2026-09-29: the AI flies the player's 3 degree ILS path to
        // its aim point 1,000 ft past the threshold (retail: 6 degrees to a
        // quarter of the way down, gates about 3,700, 1,850 and 925 ft up).
        let s = landing();
        let aim = s.landing_point();
        assert_eq!(aim, [0., 0., -3000.]);
        for (k, (distance, height)) in [(35_200., 1_845.), (17_600., 922.), (8_800., 461.)]
            .into_iter()
            .enumerate()
        {
            let gate = s.gate(k);
            assert!((gate[2] - (aim[2] - distance)).abs() < 1e-6);
            assert!((gate[1] - height).abs() < 5., "{gate:?}");
        }
    }

    #[test]
    fn marshal_corners_circulate_clockwise_by_octant() {
        let s = landing();
        let aim = s.landing_point();
        let far = 60_000.;
        let corner = |dx: f64, dz: f64| {
            let c = s.marshal_corner([aim[0] + dx, 5000., aim[2] + dz], 2);
            ((c[0] - aim[0]).signum(), (c[2] - aim[2]).signum(), c[1])
        };
        assert_eq!(corner(0., far), (1., 1., 8_000.));
        assert_eq!(corner(far, 0.), (1., -1., 8_000.));
        assert_eq!(corner(0., -far), (-1., -1., 8_000.));
        assert_eq!(corner(-far, 0.), (-1., 1., 8_000.));
        // Inside 26400 ft always the +X+Z corner.
        assert_eq!(corner(-10_000., -10_000.), (1., 1., 8_000.));
    }

    #[test]
    fn runway_and_turn_gates_follow_the_retail_state_lists() {
        let start = GroundStart {
            runway: runway(),
            end: ApproachEnd::Near,
            order: 1,
        };
        let mut s = Sequence::departure(start, [40., 0., -3500.], None);
        // Fallback spot: on the centerline 200 ft ahead.
        assert!((s.spot[0]).abs() < 1e-9 && (s.spot[2] + 3300.).abs() < 1e-9);
        let cases = [
            (Phase::Waiting, 0, true, false),
            (Phase::Taxi, 0, true, true),
            (Phase::Taxi, 1, true, true),
            (Phase::Taxi, 2, false, false),
            (Phase::LineUp, 0, false, true),
            (Phase::TakeoffRoll, 0, false, true),
            (Phase::ClimbOut, 0, false, false),
            (Phase::Marshal, 0, false, false),
            (Phase::Approach, 0, false, true),
            (Phase::Final, 0, false, true),
            (Phase::Rollout, 0, false, true),
            (Phase::TaxiClear, 0, false, false),
            (Phase::Parked, 0, false, false),
        ];
        for (phase, leg, holds, blocks) in cases {
            s.phase = phase;
            s.leg = leg;
            assert_eq!(s.holds_followers(), holds, "{phase:?} {leg}");
            assert_eq!(s.blocks_runway(), blocks, "{phase:?} {leg}");
        }
    }

    #[test]
    fn waiting_rechecks_the_gates_every_five_seconds() {
        let start = GroundStart {
            runway: runway(),
            end: ApproachEnd::Near,
            order: 1,
        };
        let mut s = Sequence::departure(start, [40., 0., -3500.], None);
        let mut situation = Situation {
            tick: 0,
            position: [40., 8., -3500.],
            velocity: [0.; 3],
            heading_deg: 0.,
            body_pitch_deg: 0.,
            speed_fps: 0.,
            on_ground: true,
            agl_ft: 8.,
            terrain_ahead_ft: 0.,
            ground_clearance_ft: 8.,
            minimum_speed_fps: 170.,
            terrain_to_gate_ft: f64::MIN,
            approach_minimum_fps: 0.,
            clean_minimum_fps: 170.,
            taxi_throttle_max: TAXI_THROTTLE_MAX,
            taxi_throttle_floor: 0.,
            heavy_airfield: false,
            maximum_speed_fps: 1500.,
            corner_speed_fps: 400.,
            cruise_speed_fps: 440.,
            has_afterburner: true,
            wind: [0.; 3],
            wing_position: 1,
            turn_clear: false,
            runway_free: false,
            wing_landed: true,
            free_slot: None,
            touchdown_safe: true,
            hover_capable: true,
            detour: None,
            flaps_minimum_fps: 150.0,
            turn_minimum_fps: 0.0,
            turn_minimum_flaps_fps: 0.0,
            max_takeoff_lbs: 50_000.0,
            bank_deg: 0.0,
            survey: pattern::Survey::default(),
            straight_in_clear: true,
            base_clear: true,
            pattern_open: true,
            runway_occupied: false,
            fuel_lbs: 10_000.0,
            landing_fuel_lbs: None,
            hold_centre: None,
        };
        let step = s.step(&situation);
        assert_eq!(step.command.activity, Activity::Waiting);
        assert!(step.command.brakes && step.command.gear_down);
        // Cleared one tick later: still waiting until the next 5 s check.
        situation.turn_clear = true;
        situation.runway_free = true;
        for tick in 1..600 {
            situation.tick = tick;
            s.step(&situation);
            assert_eq!(s.phase(), Phase::Waiting, "{tick}");
        }
        situation.tick = 600;
        s.step(&situation);
        assert_eq!(s.phase(), Phase::LineUp);
    }

    /// A field laid out like the redrawn base plans: parallel taxiway 450 ft
    /// right, cross taxiway 190 ft behind the threshold, apron beyond.
    fn anchored() -> RunwayView {
        let p = |x: f64, z: f64| [x, 0., z];
        RunwayView {
            center: [0., 0., 4000.],
            anchors: Some(AirfieldAnchors {
                taxi_out: [p(450., 1300.), p(450., -190.), p(225., -190.), p(0., -190.)],
                takeoff_spot: p(0., 0.),
                takeoff_heading: 0.,
                landing_point: p(0., 1000.),
                landing_heading: 0.,
                taxi_in: [p(0., 7750.), p(225., 7750.), p(420., 7750.), p(450., 4600.)],
                parking: std::array::from_fn(|k| p(900., 2000. + 250. * k as f64)),
                parking_heading: -std::f64::consts::FRAC_PI_2,
            }),
            ..runway()
        }
    }

    fn on_ground(position: [f64; 3], heading_deg: f64, speed_fps: f64) -> Situation {
        let h = heading_deg.to_radians();
        Situation {
            position,
            velocity: [speed_fps * h.sin(), 0., speed_fps * h.cos()],
            heading_deg,
            speed_fps,
            on_ground: true,
            agl_ft: 8.,
            ..on_final(&landing(), 0., 0., speed_fps)
        }
    }

    /// Slice CL-AP: taxiing along a leg the aircraft aims a little ahead on
    /// the leg's line, so a sideways error is steered out within a few
    /// hundred feet instead of being carried toward an anchor far away.
    #[test]
    fn taxiing_aims_along_the_leg_not_at_its_far_anchor() {
        let from = [0., 0., 0.];
        let to = [0., 0., 3000.];
        let aim = leg_aim([60., 0., 500.], from, to, TAXI_LEG_LOOKAHEAD_FT);
        assert_eq!(aim, [0., 0., 620.]);
        // Past the end it aims at the anchor.
        assert_eq!(
            leg_aim([0., 0., 2950.], from, to, TAXI_LEG_LOOKAHEAD_FT),
            to
        );
        // From the side of the line, the heading back to it is steep.
        let heading = bearing_deg([60., 0., 500.], aim);
        assert!(heading < -25., "{heading}");
    }

    /// Slice CL-AP: a heading error held on the ground (a crosswind on the
    /// roll) builds rudder trim; a large error (a turn) does not.
    #[test]
    fn a_held_heading_error_on_the_ground_builds_rudder_trim() {
        let start = GroundStart {
            runway: anchored(),
            end: ApproachEnd::Near,
            order: 1,
        };
        let mut seq = Sequence::departure(start, [0., 0., -100.], None);
        let s = on_ground([0., 0., 500.], 355., 150.);
        let first = seq.steer(&s, 0.);
        for _ in 0..240 {
            seq.steer(&s, 0.);
        }
        let later = seq.steer(&s, 0.);
        assert!(later > first + 0.1, "{first} -> {later}");
        assert!(seq.ground_trim <= GROUND_TRIM_LIMIT);
        let mut turning = Sequence::departure(start, [0., 0., -100.], None);
        for _ in 0..240 {
            turning.steer(&on_ground([0., 0., 500.], 270., 20.), 0.);
        }
        assert_eq!(turning.ground_trim, 0.0);
    }

    /// Slice CL-AP: the fourth of a wing waits on the parallel taxiway
    /// abeam the takeoff spot, inside the leg shortcut distance. It taxis
    /// its legs out; it neither lines up nor rolls from the taxiway.
    #[test]
    fn a_wingman_queued_abeam_the_spot_taxis_its_legs() {
        let start = GroundStart {
            runway: anchored(),
            end: ApproachEnd::Near,
            order: 3,
        };
        let position = [450., 0., -4.];
        let mut seq = Sequence::departure(start, position, None);
        let s = on_ground(position, 180., 0.);
        seq.step(&s);
        assert_eq!(seq.phase(), Phase::Taxi);
        assert_eq!(seq.leg(), 1);
        let s = Situation {
            tick: 2,
            ..on_ground([450., 0., -60.], 180., 20.)
        };
        seq.step(&s);
        assert_eq!(seq.phase(), Phase::Taxi, "the shortcut skipped its legs");
    }

    /// Slice CL-AP: lining up from the cross taxiway the aircraft aims no
    /// farther back than the anchor where that taxiway meets the centre
    /// line, so it stays on the taxiway rather than cutting behind it.
    #[test]
    fn lining_up_aims_no_farther_back_than_the_last_anchor() {
        let start = GroundStart {
            runway: anchored(),
            end: ApproachEnd::Near,
            order: 1,
        };
        let position = [-400., 0., -190.];
        let mut seq = Sequence::departure(start, position, None);
        seq.queue_leg = None;
        let s = on_ground(position, 90., 10.);
        seq.step(&s);
        assert_eq!(seq.phase(), Phase::LineUp);
        let step = seq.step(&Situation { tick: 2, ..s });
        let Control::Ground { yaw, .. } = step.command.control else {
            panic!("ground control");
        };
        // Heading 90 toward (0, -190) needs no turn; the old aim 350 ft
        // behind the spot asked for a right turn toward the grass.
        assert!(yaw.abs() < 0.05, "{yaw}");
    }

    /// 2026-12-27: parking slots are taken in landing order. The case of
    /// `ai-merged-airfield-f18-wing4`: 1-2 parked in slot 0; 1-3 and 1-4
    /// reserved slots 1 and 2 leaving the marshal, then 1-4 landed first.
    /// As reserved, 1-3 taxied to slot 1 through 1-4 parked in slot 2.
    #[test]
    fn parking_slots_are_taken_in_landing_order() {
        let a = anchored().anchors.unwrap();
        assert!(parking_leg_blocked(&a, &[0, 2], 1), "the old order");
        // 1-4 clears the runway first and takes slot 1, 1-3 then slot 2.
        assert_eq!(clear_slot(Some(&a), &[0], Some(2)), Some(1));
        assert!(!parking_leg_blocked(&a, &[0], 1));
        assert_eq!(clear_slot(Some(&a), &[0, 1], Some(1)), Some(2));
        assert!(!parking_leg_blocked(&a, &[0, 1], 2));
        // From an empty apron, landing after landing never passes a held
        // slot, and every slot is used.
        let mut taken = Vec::new();
        while let Some(pick) = clear_slot(Some(&a), &taken, None) {
            if taken.contains(&pick) {
                break;
            }
            assert!(!parking_leg_blocked(&a, &taken, pick), "{taken:?} {pick}");
            taken.push(pick);
        }
        assert_eq!(taken.len(), PARKING_SLOTS as usize);
        // No anchors: the lowest free; none free: the one reserved.
        assert_eq!(clear_slot(None, &[0, 2], Some(5)), Some(1));
        let all: Vec<u32> = (0..PARKING_SLOTS).collect();
        assert_eq!(clear_slot(Some(&a), &all, Some(4)), Some(4));
    }

    /// 2026-12-27: stopping on the runway, a conventional landing takes the
    /// slot its clearance offers then, not the one it reserved.
    #[test]
    fn a_rollout_takes_its_slot_as_it_stops() {
        let mut seq = landing();
        seq.runway = anchored();
        seq.phase = Phase::Rollout;
        seq.slot = Some(2);
        let mut s = on_ground([0., 0., 3000.], 0., 0.5);
        s.free_slot = Some(1);
        seq.step(&s);
        assert_eq!(seq.phase(), Phase::TaxiClear);
        assert_eq!(seq.slot(), Some(1));
    }

    /// Slice CL-AP: approaching an anchor it stops at, a taxiing aircraft
    /// slows so it stops there rather than 90 ft on.
    #[test]
    fn taxiing_slows_for_the_anchor_it_stops_at() {
        let mut seq = landing();
        seq.runway = anchored();
        seq.phase = Phase::TaxiClear;
        seq.leg = 2;
        seq.slot = Some(0);
        seq.leg_origin = [225., 0., 7750.];
        let ground = |seq: &mut Sequence, s: &Situation| {
            let step = seq.step(s);
            match step.command.control {
                Control::Ground { throttle, .. } => (throttle, step.command.brakes),
                Control::Air(_) | Control::Hover(_) => panic!("ground control"),
            }
        };
        let near = on_ground([380., 0., 7750.], 90., 50.);
        assert!(
            ground(&mut seq.clone(), &near).1,
            "no brakes 40 ft before the stop at 50 ft/s"
        );
        let mut far = seq.clone();
        far.leg = 1;
        far.leg_origin = [0., 0., 7750.];
        let (throttle, brakes) = ground(&mut far, &on_ground([-300., 0., 7750.], 90., 40.));
        assert!(!brakes && throttle > 0.0, "{throttle} {brakes}");
    }

    /// T95-9: a taxiing aircraft that flies the heavy airfield laws (the Tu-95,
    /// the Tu-26, the B-52: [`heavy_airfield`]) that has rolled 20 ft past an anchor it is stopping at holds
    /// the leg's course while it stops; a fighter's law is the old one
    /// exactly and steers back for the anchor behind it.
    #[test]
    fn a_heavy_stopping_past_an_anchor_holds_the_legs_course() {
        let yaw_of = |floor: f64| {
            let mut seq = landing();
            seq.runway = anchored();
            seq.phase = Phase::TaxiClear;
            seq.leg = 1;
            seq.slot = Some(0);
            seq.leg_origin = [0., 0., 7750.];
            seq.stopping = true;
            // 20 ft past the anchor at (225, 7750) and 4 ft to its side, heading
            // along the leg (90 degrees), rolling at 8 ft/s.
            let mut s = on_ground([245., 0., 7754.], 90., 8.);
            s.taxi_throttle_floor = floor;
            s.heavy_airfield = floor > 0.;
            match seq.step(&s).command.control {
                Control::Ground { yaw, .. } => yaw,
                other => panic!("{other:?}"),
            }
        };
        let fighter = yaw_of(0.);
        let heavy = yaw_of(0.58);
        // The fighter turns hard for the anchor 20 ft behind it; the heavy
        // holds the leg's own course and asks for no turn.
        assert!(fighter.abs() > 0.5, "{fighter}");
        assert!(heavy.abs() < 0.05, "{heavy}");
    }

    // -----------------------------------------------------------------------
    // Slice H2: the vertical phases.

    fn hover_of(command: &Command) -> crate::ai::rotor_adapter::HoverGuidance {
        match command.control {
            Control::Hover(h) => h,
            other => panic!("hover control, got {other:?}"),
        }
    }

    fn departure(lift: Lift, position: [f64; 3]) -> Sequence {
        let start = GroundStart {
            runway: runway(),
            end: ApproachEnd::Near,
            order: 1,
        };
        Sequence::departure(start, position, None).with_lift(lift)
    }

    /// Retail 1 to 0xa to 0xb: a helicopter lifts off where it stands on
    /// its turn with the runway free (no taxi), holds 5 s with the
    /// collective down and its engines governed, climbs straight up at
    /// 25 ft/s over its spot, and finishes at 500 ft.
    #[test]
    fn a_helicopter_lifts_off_where_it_stands_holds_five_seconds_and_climbs_to_500_ft() {
        let spot = [300., 8., -3000.];
        let mut seq = departure(Lift::Rotor, spot);
        let mut s = on_ground(spot, 90., 0.);
        s.tick = 0;
        let step = seq.step(&s);
        assert_eq!(seq.phase(), Phase::VerticalHold);
        assert!(step.command.brakes && step.command.lift.collective == Some(0.0));
        assert!(
            matches!(step.command.control, Control::Ground { throttle, .. } if throttle == 1.0)
        );
        assert!(seq.blocks_runway() && !seq.holds_followers());
        for tick in 1..600 {
            s.tick = tick;
            seq.step(&s);
            assert_eq!(seq.phase(), Phase::VerticalHold, "{tick}");
        }
        s.tick = 600;
        let step = seq.step(&s);
        assert_eq!(seq.phase(), Phase::VerticalClimb);
        assert!(!seq.blocks_runway(), "retail 0xb leaves the runway free");
        let h = hover_of(&step.command);
        assert_eq!(h.point, [300., -3000.]);
        assert_eq!(h.height_agl_ft, ROTOR_CLIMB_AGL_FT);
        assert_eq!(h.max_climb_fps, VERTICAL_CLIMB_FPS);
        assert_eq!(h.heading_deg, 90.);
        assert_eq!(step.command.activity, Activity::TakingOff);
        // 470 ft up: still climbing; 475 ft: done, gear up.
        s.on_ground = false;
        s.agl_ft = 470. + s.ground_clearance_ft;
        s.tick = 700;
        assert!(!seq.step(&s).complete);
        s.agl_ft = ROTOR_CLIMB_AGL_FT - CLIMB_REACHED_FT + s.ground_clearance_ft;
        let step = seq.step(&s);
        assert!(step.complete && !step.command.gear_down);
    }

    /// A hovering jet taxis to the takeoff spot, then takes off vertically
    /// (nozzles down for the hold), climbs to 800 ft and accelerates to its
    /// minimum speed plus 73 ft/s, the nozzles going aft at the end.
    #[test]
    fn a_hovering_jet_lines_up_then_takes_off_vertically_to_800_ft_and_accelerates() {
        let mut seq = departure(Lift::Jet, [40., 0., -3500.]);
        seq.phase = Phase::LineUp;
        seq.stopping = true;
        let s = on_ground(seq.spot, 0., 0.);
        let step = seq.step(&s);
        assert_eq!(seq.phase(), Phase::VerticalHold);
        assert_eq!(step.command.lift.nozzle_deg, Some(HOVER_NOZZLE_DEG));
        let mut s = Situation {
            tick: s.tick + 600,
            ..s
        };
        seq.step(&s);
        assert_eq!(seq.phase(), Phase::VerticalClimb);
        s.on_ground = false;
        s.agl_ft = JET_CLIMB_AGL_FT;
        s.tick = 700;
        let step = seq.step(&s);
        assert!(!step.complete);
        assert_eq!(seq.phase(), Phase::Transition);
        let h = hover_of(&seq.step(&s).command);
        let target = s.minimum_speed_fps + TRANSITION_MARGIN_FPS;
        assert!((h.velocity_fps[1] - target).abs() < 1e-9 && h.velocity_fps[0].abs() < 1e-9);
        s.speed_fps = target;
        let step = seq.step(&s);
        assert!(step.complete);
        assert_eq!(step.command.lift.nozzle_deg, Some(0.0));
    }

    /// A jet decides at the takeoff spot, stores on: too heavy to hover, it
    /// rolls for the short takeoff instead of holding for a vertical one.
    #[test]
    fn a_jet_too_heavy_at_the_spot_rolls_for_the_short_takeoff() {
        let mut seq = departure(Lift::Jet, [40., 0., -3500.]);
        seq.phase = Phase::LineUp;
        seq.stopping = true;
        let s = Situation {
            hover_capable: false,
            ..on_ground(seq.spot, 0., 0.)
        };
        seq.step(&s);
        assert_eq!(
            (seq.phase(), seq.lift()),
            (Phase::TakeoffRoll, Lift::ShortJet)
        );
    }

    /// Retail's short takeoff for a jet too heavy to hover: nozzles down to
    /// 60 degrees late in the roll, 40 to 250 ft at a 10 degree climb, then
    /// 20 until it is fast enough, then aft.
    #[test]
    fn a_heavy_jet_makes_the_retail_short_takeoff() {
        let mut seq = departure(Lift::ShortJet, [40., 0., -3500.]);
        seq.phase = Phase::TakeoffRoll;
        let nozzle = |seq: &mut Sequence, s: &Situation| seq.step(s).command.lift.nozzle_deg;
        let mut s = on_ground(seq.spot, 0., 50.);
        assert_eq!(nozzle(&mut seq, &s), Some(0.0));
        s.speed_fps = SHORT_NOZZLE_SPEED_SHARE * s.minimum_speed_fps;
        assert_eq!(nozzle(&mut seq, &s), Some(SHORT_NOZZLES_DEG[0]));
        s.on_ground = false;
        s.agl_ft = 100.;
        seq.step(&s);
        assert_eq!(seq.phase(), Phase::ClimbOut);
        let step = seq.step(&s);
        assert_eq!(step.command.lift.nozzle_deg, Some(SHORT_NOZZLES_DEG[1]));
        assert!(matches!(step.command.control,
            Control::Air(g) if g.flight_path_pitch_deg == SHORT_CLIMB_DEG));
        s.agl_ft = 300.;
        assert_eq!(nozzle(&mut seq, &s), Some(SHORT_NOZZLES_DEG[2]));
        s.speed_fps = s.minimum_speed_fps + TRANSITION_MARGIN_FPS;
        let step = seq.step(&s);
        assert!(step.complete && step.command.lift.nozzle_deg == Some(0.0));
    }

    /// BMB-AI (2026-11-16): the flaps come down at 200 kt for every aircraft
    /// that can fly slower than that clean, exactly as before; an aircraft
    /// whose clean minimum is above 190 kt (a B-2, B-52 or F-117 near its
    /// takeoff weight, 204 to 229 kt) lowers them 5 percent above that
    /// minimum, which it could never reach below 200 kt: with the flaps
    /// stuck up it landed at its clean minimum, 224 kt for the F-117.
    #[test]
    fn the_flaps_come_down_at_200_kt_unless_the_clean_minimum_is_higher() {
        // On the pattern's downwind (2026-12-27; the gates before it).
        let down = |clean_minimum_fps: f64, speed_fps: f64| {
            let mut seq = landing();
            let mut s = on_final(&seq, 20_000., 2_000., speed_fps);
            s.clean_minimum_fps = clean_minimum_fps;
            on_leg(&mut seq, &s, pattern::Leg::Downwind);
            let offset = seq.pattern.unwrap().offset_ft;
            let s = placed(&seq, s, 6_000., -offset, 1_500., 180.);
            seq.step(&s).command.flaps_down
        };
        let kt = |knots: f64| knots * KNOT;
        // A fighter (135 kt clean): the 200 kt rule, whatever its weight.
        assert!(!down(kt(135.), kt(201.)));
        assert!(down(kt(135.), kt(199.)));
        // A heavy at 224 kt clean: the flaps come down below 235 kt, not 200.
        assert!(!down(kt(224.), kt(236.)));
        assert!(down(kt(224.), kt(234.)));
        // The threshold is the retail 200 kt up to a 190 kt clean minimum.
        let seq_s = |clean: f64| {
            let mut s = on_final(&landing(), 20_000., 2_000., 300.);
            s.clean_minimum_fps = clean;
            flaps_speed(&s)
        };
        assert_eq!(seq_s(kt(190.)), FLAPS_SPEED_FPS);
        assert!(seq_s(kt(229.)) > kt(240.));
    }

    /// BMB-AI: after liftoff a heavy that is slower than its clean minimum
    /// keeps its flaps and its climb-out going (the AI B-2 raised them at
    /// 154 kt, its clean minimum 213 kt, and flew into the ground 10 s
    /// later), climbs shallow and raises its gear above 100 ft; an aircraft
    /// that is fast enough finishes at 650 ft as before.
    #[test]
    fn a_climb_out_below_the_clean_minimum_keeps_the_flaps_and_waits_for_speed() {
        let step = |speed_kt: f64, agl_ft: f64, clean_kt: f64, since_s: f64| {
            let mut seq = departure(Lift::Conventional, [40., 0., -3500.]);
            seq.phase = Phase::ClimbOut;
            seq.liftoff_tick = Some(0);
            let mut s = on_ground(seq.spot, 0., speed_kt * KNOT);
            s.on_ground = false;
            s.agl_ft = agl_ft;
            s.position[1] = agl_ft + s.ground_clearance_ft;
            s.clean_minimum_fps = clean_kt * KNOT;
            s.tick = (since_s * 120.) as u64;
            let step = seq.step(&s);
            let guidance = match step.command.control {
                Control::Air(g) => g,
                other => panic!("{other:?}"),
            };
            (step, guidance)
        };
        // Fast enough (a fighter at 160 kt, clean minimum 135): the old rule.
        let (done, g) = step(160., 700., 135., 20.);
        assert!(done.complete);
        assert_eq!(g.flight_path_pitch_deg, CLIMB_OUT_PITCH_DEG);
        // A transport slower than its clean minimum (100 kt against 110) is not held: its clean
        // minimum is under 190 kt, so it finishes at 650 ft as before.
        assert!(step(100., 700., 110., 20.).0.complete);
        let (early, _) = step(160., 300., 135., 20.);
        assert!(!early.complete && early.command.gear_down && early.command.flaps_down);
        // The B-2: 154 kt against a 213 kt clean minimum, 700 ft up.
        let (heavy, g) = step(154., 700., 213., 50.);
        assert!(!heavy.complete, "it must not raise its flaps yet");
        assert!(heavy.command.flaps_down);
        assert_eq!(g.flight_path_pitch_deg, SLOW_CLIMB_OUT_PITCH_DEG);
        // Its gear stays down to 100 ft and comes up above.
        assert!(step(154., 60., 213., 10.).0.command.gear_down);
        assert!(!step(154., 150., 213., 20.).0.command.gear_down);
        // Once 5 percent above the clean minimum and past 650 ft it finishes.
        assert!(step(224., 700., 213., 150.).0.complete);
        // The safety timeout ends a climb-out that never gets there.
        assert!(!step(154., 700., 213., 399.).0.complete);
        assert!(step(154., 700., 213., 401.).0.complete);
    }

    /// BMB-AI: the taxi law is the shared one (0.05 plus 0.02 a ft/s below
    /// the target, 0.4 at most) unless the aircraft's wheels resist more than
    /// 0.2 throttle can overcome, which adds that throttle (the B-52).
    #[test]
    fn the_taxi_throttle_adds_the_floor_a_heavy_needs_and_nothing_to_a_fighter() {
        let mut s = on_ground([0.; 3], 0., 0.);
        assert_eq!(taxi_throttle(0., 50., &s), (0.4, false));
        assert_eq!(taxi_throttle(48., 50., &s), (0.05 + 2. * 0.02, false));
        assert_eq!(taxi_throttle(60., 50., &s), (0., true));
        // The B-52: 0.58 floor, all the throttle there is. The floor alone
        // adds throttle; the coast is the heavy airfield's (BMB-AI2).
        s.taxi_throttle_floor = 0.58;
        s.taxi_throttle_max = 1.0;
        assert_eq!(taxi_throttle(0., 50., &s), (1.0, false));
        let (throttle, _) = taxi_throttle(48., 50., &s);
        assert!((throttle - (0.58 + 0.05 + 0.04)).abs() < 1e-12);
        assert_eq!(taxi_throttle(60., 50., &s), (0., true));
        // BMB-AI2: a ground fit that needs the floor does not coast by it.
        assert_eq!(taxi_throttle(50.5, 50., &s), (0.58 + 0.05 - 0.01, false));
    }

    /// B52-9: a taxiing aircraft whose wheels need power (the B-52) stops
    /// feeding the throttle once it is over the speed it wants, so it can
    /// stop at a taxiway anchor; a fighter's law is the old one exactly.
    #[test]
    fn a_heavy_coasts_over_its_taxi_speed_and_a_fighter_keeps_its_law() {
        let mut s = on_ground([0.; 3], 0., 0.);
        // A fighter 4 ft/s over: the old law, 0.05 less 0.08, clamped to 0.
        assert_eq!(taxi_throttle(54., 50., &s), (0.0, false));
        assert_eq!(taxi_throttle(50., 50., &s), (0.05, false));
        s.taxi_throttle_floor = 0.58;
        s.taxi_throttle_max = 1.0;
        s.heavy_airfield = true;
        // The B-52 at the same speeds: over the target it coasts (its wheels
        // slow it), 8 ft/s over it brakes, under it the floor applies.
        assert_eq!(taxi_throttle(50.5, 50., &s), (0.0, false));
        assert_eq!(taxi_throttle(58.5, 50., &s), (0.0, true));
        let (throttle, brakes) = taxi_throttle(50., 50., &s);
        assert!(!brakes && (throttle - 0.63).abs() < 1e-12);
    }

    /// B52-9: the final's lateral lookahead is 3,000 ft at the least for an
    /// aircraft whose wheels need power to taxi, 1,500 ft for every other:
    /// 150 ft off the line and 6,000 ft out it asks for a gentler intercept.
    #[test]
    fn a_heavy_final_closes_on_the_line_more_gently_than_a_fighter() {
        let heading = |heavy: bool| {
            let mut seq = landing();
            seq.phase = Phase::Final;
            let mut s = on_final(&seq, 6000., 330., 240.);
            s.position[0] += 150.;
            // The floor alone does not lengthen it (BMB-AI2); the flag does.
            s.taxi_throttle_floor = 0.58;
            s.heavy_airfield = heavy;
            match seq.step(&s).command.control {
                Control::Air(g) => wrap_deg(g.heading_deg - seq.course().to_degrees()),
                other => panic!("{other:?}"),
            }
        };
        let fighter = heading(false);
        let heavy = heading(true);
        assert!(
            (fighter + (150f64).atan2(FINAL_LOOKAHEAD_MIN_FT).to_degrees()).abs() < 0.01,
            "{fighter}"
        );
        assert!(
            (heavy + (150f64).atan2(HEAVY_FINAL_LOOKAHEAD_MIN_FT).to_degrees()).abs() < 0.01,
            "{heavy}"
        );
        assert!(heavy.abs() < fighter.abs());
    }

    /// BMB-AI2: the heavy airfield laws are named by aircraft, the B-52, the
    /// Tu-26 and the Tu-95, not by a ground fit's taxi floor.
    #[test]
    fn the_heavy_airfield_laws_are_named_by_aircraft() {
        for id in [AircraftId::B52, AircraftId::Tu26, AircraftId::Tu95] {
            assert!(is_heavy_airfield_aircraft(id), "{id:?}");
        }
        for id in AircraftId::ALL {
            let named = matches!(id, AircraftId::B52 | AircraftId::Tu26 | AircraftId::Tu95);
            assert_eq!(is_heavy_airfield_aircraft(id), named, "{id:?}");
        }
        for id in [
            AircraftId::B1b,
            AircraftId::Tu160,
            AircraftId::B2,
            AircraftId::F111,
            AircraftId::F117,
            AircraftId::Su34,
            AircraftId::E3,
            AircraftId::C130,
            AircraftId::B747,
            AircraftId::Il76,
            AircraftId::F18,
        ] {
            assert!(!is_heavy_airfield_aircraft(id), "{id:?}");
        }
    }

    fn vertical_landing(lift: Lift) -> Sequence {
        landing().with_lift(lift)
    }

    /// Retail 0x13/0x14 for vertical types: a helicopter's marshal square
    /// is 10,000 ft, lower (fitted); four gates 500 ft higher, the fourth
    /// 6,000 ft out, at most 146 ft/s for a helicopter.
    #[test]
    fn a_vertical_type_flies_four_raised_gates_and_a_helicopter_a_small_marshal_square() {
        let fixed = landing();
        let heli = vertical_landing(Lift::Rotor);
        assert_eq!((fixed.gates(), heli.gates()), (3, 4));
        assert_eq!(
            (fixed.first_gate(), heli.first_gate()),
            (0, ROTOR_FIRST_GATE)
        );
        assert_eq!(vertical_landing(Lift::Jet).first_gate(), 0);
        // Cleared from the marshal, a helicopter starts at the 8,800 ft gate.
        let mut cleared = heli.clone();
        cleared.step(&on_final(&heli, 60_000., 2_500., 140.));
        assert_eq!((cleared.phase(), cleared.leg()), (Phase::Approach, 2));
        for k in 0..3 {
            assert!((heli.gate(k)[1] - fixed.gate(k)[1] - VERTICAL_GATE_RAISE_FT).abs() < 1e-9);
        }
        let aim = heli.landing_point();
        assert!((heli.gate(3)[2] - (aim[2] - FOURTH_GATE_FT)).abs() < 1e-9);
        let corner = heli.marshal_corner([aim[0], 3000., aim[2] + 60_000.], 1);
        assert_eq!(
            corner,
            [
                aim[0] + ROTOR_MARSHAL_DISTANCE_FT,
                aim[1] + ROTOR_MARSHAL_AGL_FT + ROTOR_MARSHAL_STEP_FT,
                aim[2] + ROTOR_MARSHAL_DISTANCE_FT
            ]
        );
        let mut seq = heli.clone();
        seq.phase = Phase::Approach;
        let s = on_final(&seq, 40_000., 2_000., 140.);
        let Control::Air(g) = seq.step(&s).command.control else {
            panic!("air guidance");
        };
        assert!(g.speed_fps <= VERTICAL_GATE_SPEED_FPS);
        // The last gate leads to the hover approach, not the final.
        seq.leg = 3;
        let gate = seq.gate(3);
        let s = Situation {
            position: [gate[0], gate[1] + 8., gate[2]],
            ..s
        };
        seq.step(&s);
        assert_eq!(seq.phase(), Phase::HoverApproach);
        assert!(seq.blocks_runway());
    }

    /// Retail 0x18: over the landing point, slow, it comes straight down,
    /// at 50 ft/s high up and 5 ft/s at the wheels; within 30 ft of the
    /// ground it goes on only while the shared touchdown rule would accept
    /// a touchdown; down, it sits 5 s, then a helicopter air taxis to its
    /// slot, sets down there and shuts down, and a jet taxis in.
    #[test]
    fn the_vertical_landing_comes_down_over_the_point_sits_and_goes_to_parking() {
        for lift in [Lift::Rotor, Lift::Jet] {
            let mut seq = vertical_landing(lift).at_phase(Phase::HoverApproach, 0.);
            seq.slot = Some(2);
            let aim = seq.landing_point();
            let mut s = on_ground([aim[0] + 30., 0., aim[2]], 0., 0.);
            s.on_ground = false;
            s.agl_ft = 700.;
            s.velocity = [0., 0., 20.];
            seq.step(&s);
            assert_eq!(seq.phase(), Phase::HoverApproach, "too fast to start down");
            s.velocity = [0., 0., 5.];
            seq.step(&s);
            assert_eq!(seq.phase(), Phase::VerticalDescent, "{lift:?}");
            // The sink builds up from the hover.
            let h = hover_of(&seq.step(&s).command);
            assert_eq!(h.max_descent_fps, TOUCHDOWN_SINK_FPS);
            assert_eq!(h.height_agl_ft, SET_DOWN_FT);
            s.tick += 20 * 120;
            let h = hover_of(&seq.step(&s).command);
            assert_eq!(h.max_descent_fps, JET_DESCENT_FPS);
            s.agl_ft = 20. + s.ground_clearance_ft;
            let h = hover_of(&seq.step(&s).command);
            assert_eq!(h.max_descent_fps, TOUCHDOWN_SINK_FPS);
            // The touchdown rule would refuse: it holds its height.
            s.touchdown_safe = false;
            let h = hover_of(&seq.step(&s).command);
            assert!((h.height_agl_ft - 20.).abs() < 1e-9, "{h:?}");
            s.touchdown_safe = true;
            s.on_ground = true;
            s.agl_ft = s.ground_clearance_ft;
            s.tick = 1_000;
            seq.step(&s);
            assert_eq!(seq.phase(), Phase::Settle);
            assert!(seq.blocks_runway() && seq.landed());
            s.tick = 1_000 + 599;
            seq.step(&s);
            assert_eq!(seq.phase(), Phase::Settle);
            s.tick = 1_600;
            let step = seq.step(&s);
            if lift == Lift::Jet {
                assert_eq!(seq.phase(), Phase::TaxiClear);
                assert_eq!(step.command.lift.nozzle_deg, Some(0.0));
                continue;
            }
            assert_eq!(seq.phase(), Phase::AirTaxi);
            assert!(!seq.blocks_runway() && seq.landed());
            let slot = seq.park.unwrap();
            // Straight up over the landing point first.
            let h = hover_of(&step.command);
            assert_eq!(
                (h.point, h.height_agl_ft),
                ([s.position[0], s.position[2]], AIR_TAXI_AGL_FT)
            );
            assert_eq!(step.command.activity, Activity::Taxiing);
            // Up: on to the slot.
            s.on_ground = false;
            s.agl_ft = AIR_TAXI_AGL_FT + s.ground_clearance_ft;
            let h = hover_of(&seq.step(&s).command);
            assert_eq!(
                (h.point, h.height_agl_ft),
                ([slot[0], slot[2]], AIR_TAXI_AGL_FT)
            );
            assert_eq!(h.max_speed_fps, AIR_TAXI_FPS);
            // Over the slot: down, then parked with the engines shut down.
            s.on_ground = false;
            s.position = [slot[0] + 5., 30., slot[2]];
            seq.step(&s);
            assert_eq!(seq.phase(), Phase::VerticalDescent);
            assert!(!seq.blocks_runway());
            let h = hover_of(&seq.step(&s).command);
            assert_eq!(h.point, [slot[0], slot[2]]);
            s.on_ground = true;
            seq.step(&s);
            assert_eq!(seq.phase(), Phase::Parked);
            let step = seq.step(&s);
            assert_eq!(step.command.lift.collective, Some(0.0));
            assert_eq!(step.command.lift.engine, Some(false));
            assert!(
                matches!(step.command.control, Control::Ground { throttle, .. } if throttle == 0.0)
            );
        }
    }

    #[test]
    fn the_descent_rate_runs_from_twenty_down_to_five_feet_a_second() {
        use super::vertical::{descent_limit, descent_rate};
        assert_eq!(descent_rate(1_200.), JET_DESCENT_FPS);
        assert_eq!(descent_rate(200.), 10.);
        assert_eq!(descent_rate(10.), TOUCHDOWN_SINK_FPS);
        assert_eq!(descent_limit(800., 1., false), TOUCHDOWN_SINK_FPS);
        assert_eq!(descent_limit(800., 3., false), 15.);
        assert_eq!(descent_limit(800., 20., false), JET_DESCENT_FPS);
        assert_eq!(descent_limit(800., 0., true), TOUCHDOWN_SINK_FPS);
    }

    #[test]
    fn the_vertical_phases_guard_ejection_and_map_to_flight_states() {
        use Phase::*;
        let mut seq = vertical_landing(Lift::Rotor);
        for phase in [VerticalHold, VerticalClimb, Transition] {
            assert_eq!(phase.flight_state(), FlightState::TakingOff);
            seq.phase = phase;
            assert!(seq.guards_ejection());
        }
        for phase in [HoverApproach, VerticalDescent, Settle, AirTaxi] {
            assert_eq!(phase.flight_state(), FlightState::LateLanding);
            seq.phase = phase;
            assert!(seq.guards_ejection());
        }
    }

    /// The inbound leg flies to the detour point the mission found round a
    /// threat ring, at the route's height.
    #[test]
    fn the_inbound_leg_flies_to_the_detour_point() {
        let mut seq = Sequence::landing(
            LandingOrder {
                runway: runway(),
                reason: LandingReason::Ordered,
            },
            [0., 2000., -200_000.],
            [0.; 3],
            20_000.,
            Some((2000., 200.)),
        )
        .with_lift(Lift::Rotor);
        let mut s = on_final(&seq, 197_000., 2000., 200.);
        let straight = seq.step(&s).command.control;
        s.detour = Some([-50_000., -150_000.]);
        let Control::Air(g) = seq.step(&s).command.control else {
            panic!("air");
        };
        assert_ne!(Control::Air(g), straight);
        assert!((g.heading_deg - (-45.)).abs() < 0.5, "{}", g.heading_deg);
    }
}

// Exact checkpoints (docs/formats/checkpoint.md).
#[path = "airfield_checkpoint.rs"]
mod checkpoint;

// The vertical takeoff and landing phases (slice H2).
#[path = "airfield_vertical.rs"]
pub mod vertical;

// The traffic pattern (2026-12-27).
#[path = "airfield_pattern.rs"]
pub mod pattern;
