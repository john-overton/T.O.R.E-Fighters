//! The traffic pattern a conventional AI aircraft lands from (2026-12-27,
//! docs/spec/ai-airfield.md "The traffic pattern"; John: "All planes should
//! work themselves into a pattern based on weight, and landing speed", after
//! the FAA's Airplane Flying Handbook, chapter 8).
//!
//! Everything here is in the landing frame: `along` is feet along the landing
//! course from the landing point (the ILS aim point, 1,000 ft past the
//! threshold; negative before it), `cross` feet right of the centre line. A
//! left-hand pattern (`side` -1) flies its downwind on the left of the landing
//! course and turns left; a right-hand one (`side` +1) the mirror image.
//!
//! The pattern is planned once, as the aircraft leaves the marshal, from its
//! present weight and speeds; [`Pattern::advance`] moves it from leg to leg
//! and [`Pattern::guide`] says how to fly the leg. Both are pure.

use super::{
    AirGuidance, BANK_SPEED_MARGIN, GO_AROUND_PITCH_DEG, KNOT, NO_BANK_LIMIT_DEG, Situation,
    TERRAIN_HOLD_FT, wrap_deg,
};
use crate::airport::{AIM_PAST_THRESHOLD_FT, glide_path_height_ft};

/// Gravity, ft/s squared.
const G_FPS2: f64 = 32.174;

/// Opinionated (John, 2026-12-27; FAA ch. 8 "a medium-bank turn"): the
/// pattern's turns are flown at this bank, a heavy's at
/// [`HEAVY_PATTERN_BANK_DEG`].
pub const PATTERN_BANK_DEG: f64 = 30.0;
pub const HEAVY_PATTERN_BANK_DEG: f64 = 25.0;
/// Fitted (agent): a heavy is an aircraft whose maximum takeoff weight is at
/// least this, pounds (the ICAO wake class "heavy", 136,000 kg).
pub const HEAVY_TAKEOFF_LBS: f64 = 300_000.0;
/// Opinionated (John, 2026-12-27): the pattern speed is the larger of this
/// multiple of the flaps-down minimum level speed and
/// [`BANK_SPEED_MARGIN`] times the present configuration's minimum.
pub const PATTERN_FLAPS_SPEED_FACTOR: f64 = 1.3;
/// Opinionated (John; FAA ch. 8 "1/2 to 1 mile out"): the downwind leg is at
/// least half a nautical mile out, and at least two turn diameters plus this
/// share, so the turn onto base and onto final never meet.
pub const MIN_DOWNWIND_OFFSET_FT: f64 = 3_038.0;
pub const DOWNWIND_OFFSET_MARGIN: f64 = 0.15;
/// Pattern height above the runway, ft (FAA ch. 8: 1,000 ft usual; jets and
/// heavies fly higher, 1,500 ft our choice, John 2026-12-27). A light or
/// propeller aircraft, one whose pattern speed is at most
/// [`LIGHT_PATTERN_SPEED_FPS`] (fitted, agent: the props and light jets
/// cannot be told apart by their records), flies 1,000 ft.
pub const PATTERN_HEIGHT_FT: f64 = 1_500.0;
pub const LIGHT_PATTERN_HEIGHT_FT: f64 = 1_000.0;
pub const LIGHT_PATTERN_SPEED_FPS: f64 = 140.0 * KNOT;
/// FAA ch. 8: from the far side, cross midfield at least 500 ft above the
/// pattern; a heavy at least 2,000 ft over the field.
pub const CROSSOVER_ABOVE_FT: f64 = 500.0;
pub const HEAVY_CROSSOVER_FT: f64 = 2_000.0;
/// Fitted (agent): the far-side entry goes this far beyond the downwind
/// (FAA: "approximately 2 miles") before it turns back, or two turn radii.
pub const CROSSOVER_OUT_FT: f64 = 9_000.0;
/// Fitted (agent): the 45 degree entry leg is at least this long (FAA: of
/// "sufficient length"), and at least two turn radii.
pub const ENTRY_LEG_FT: f64 = 6_076.0;
/// Fitted (agent): an aircraft more than this share of the downwind offset
/// on the far side of the centre line crosses over midfield to enter.
pub const FAR_SIDE_SHARE: f64 = 0.5;
/// Opinionated (John, 2026-12-27): the final is established, and the aircraft
/// stable, by this wheel height: a heavy 1,000 ft, everyone else 500 ft. The
/// base leg is moved out so the turn onto final ends at least this high.
pub const HEAVY_STABLE_HEIGHT_FT: f64 = 1_000.0;
pub const STABLE_HEIGHT_FT: f64 = 500.0;
/// Fitted (agent): the turn onto final ends this far above the stability
/// gate on the path, so the line-up has settled before it is judged (ending
/// it at the gate failed the gate on its last few degrees of turn).
pub const ROLL_OUT_ABOVE_GATE_FT: f64 = 300.0;
/// Fitted (agent): the final counts as established within this many feet of
/// the centre line and degrees of the landing course (after the crab).
pub const ESTABLISHED_CROSS_FT: f64 = 150.0;
pub const ESTABLISHED_HEADING_DEG: f64 = 15.0;
/// Fitted (agent): and no more than this below the 3 degree path (half the
/// final's path-lost margin).
pub const ESTABLISHED_BELOW_PATH_FT: f64 = 75.0;
/// Fitted (agent): nor more than this above it (a final handed over 1,900 ft
/// above the path 37,000 ft out floated past its touchdown and went around).
pub const ESTABLISHED_ABOVE_PATH_FT: f64 = 150.0;
/// Fitted (agent): leg changes use the turn radius flown now, capped at this
/// multiple of the planned radius.
pub const SWITCH_RADIUS_FACTOR: f64 = 1.5;
/// Fitted (agent): a straight-in is taken within this many degrees of the
/// landing course, outside the final fix, at or under the path plus
/// [`STRAIGHT_IN_ABOVE_PATH_FT`] and inside this angle off the centre line
/// seen from the landing point.
pub const STRAIGHT_IN_HEADING_DEG: f64 = 30.0;
pub const STRAIGHT_IN_ABOVE_PATH_FT: f64 = 100.0;
pub const STRAIGHT_IN_ANGLE_DEG: f64 = 15.0;
/// Fitted (agent): a turn onto the next leg starts this many turn radii
/// before the leg's end (a 90 degree turn's lead is one radius).
pub const TURN_LEAD_RADII: f64 = 1.0;
/// Fitted (agent): a pattern leg is tracked by the heading that rolls out on
/// it along a circle of the turn radius flown now, and close to it by
/// aiming this far down the leg, whichever is gentler.
pub const TRACK_LOOKAHEAD_MIN_FT: f64 = 2_000.0;
pub const TRACK_CLOSE_FT: f64 = 600.0;
/// Fitted (agent): the leg is tracked from where the aircraft will be this
/// many seconds ahead (the bank's lag behind the heading it is given).
pub const TRACK_LEAD_S: f64 = 2.0;
/// Fitted (agent): the vertical path's correction gain and limit, as the
/// final's ([`super::GLIDE_CORRECTION_DEG_PER_FT`]).
pub const PROFILE_GAIN_DEG_PER_FT: f64 = 0.02;
pub const PROFILE_CORRECTION_DEG: f64 = 3.0;
/// Fitted (agent): more than this far off the planned height, a leg flies
/// to its height by its end (and no nearer than
/// [`OFF_PROFILE_DISTANCE_FT`]), no steeper than [`OFF_PROFILE_PITCH_DEG`].
pub const OFF_PROFILE_FT: f64 = 150.0;
pub const OFF_PROFILE_DISTANCE_FT: f64 = 4_000.0;
pub const OFF_PROFILE_PITCH_DEG: f64 = 6.0;
/// Fitted (agent): no descent in a turn steeper than this bank while below
/// the leg's height (B6, "no descent below the leg's height in a turn").
pub const TURN_BANK_DEG: f64 = 10.0;
/// Fitted (agent): the go-around climbs straight ahead to within this of the
/// pattern height (FAA ch. 8: "within 300 feet of the traffic pattern
/// altitude") and past the runway's far end before it turns crosswind.
pub const UPWIND_TURN_BELOW_FT: f64 = 300.0;
/// Fitted (agent): the join and crossover legs fly at least this fast while
/// more than [`JOIN_SLOW_FT`] from their point (FAA: "no greater than 200
/// knots" in a towered pattern; 250 kt below 10,000 ft on the way in).
pub const JOIN_SPEED_FPS: f64 = 250.0 * KNOT;
pub const JOIN_SLOW_FT: f64 = 18_000.0;
/// Fitted (agent): the flaps come down on the entry (see [`Pattern::guide`]);
/// until then the aircraft flies at the flaps' speed less this.
pub const FLAPS_MARGIN_FPS: f64 = 5.0 * KNOT;
/// Opinionated (John, 2026-12-27; B8): a downwind leg is extended by at most
/// this much past its planned base for traffic, then the aircraft leaves the
/// pattern for the marshal.
pub const MAX_EXTENSION_FT: f64 = 30_000.0;

/// B8 (fitted, agent, 2026-12-27): at most this many conventional landings
/// fly one field's pattern and final at once; the rest hold at the marshal.
pub const PATTERN_CAPACITY: usize = 4;
/// B8 (fitted, agent): estimated arrival times use at least this speed, ft/s.
pub const ETA_SPEED_FLOOR_FPS: f64 = 150.0;
/// B8 (fitted, agent; measured in docs/spec/ai-airfield.md "Traffic"): how
/// long a landing holds the runway after it touches down, s. The next
/// aircraft turns base only when it will arrive at least this long after the
/// one ahead.
pub const RUNWAY_OCCUPANCY_S: f64 = 40.0;
pub const HEAVY_RUNWAY_OCCUPANCY_S: f64 = 60.0;

/// B8: how long a landing holds the runway, s.
pub fn runway_occupancy_s(heavy: bool) -> f64 {
    if heavy {
        HEAVY_RUNWAY_OCCUPANCY_S
    } else {
        RUNWAY_OCCUPANCY_S
    }
}

/// One leg of the pattern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leg {
    /// Toward the start of the 45 degree entry, at pattern height.
    Join,
    /// The 45 degree entry to midfield downwind.
    Entry,
    /// From the far side: to midfield over the runway, above the pattern.
    Crossover,
    /// Out from midfield on the pattern side, descending to pattern height
    /// once clear of the downwind.
    Outbound,
    Downwind,
    Base,
    /// The turn onto final and the line-up, until established; a straight-in
    /// flies only this leg.
    Intercept,
    /// A go-around: straight ahead, climbing to pattern height.
    Upwind,
    /// From the upwind leg out to the downwind.
    Crosswind,
}

/// One aircraft's pattern, planned when it leaves the marshal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pattern {
    pub leg: Leg,
    /// -1 left-hand, +1 right-hand.
    pub side: f64,
    /// Downwind offset from the centre line, ft.
    pub offset_ft: f64,
    /// Turn radius over the ground at the pattern speed and bank, ft.
    pub radius_ft: f64,
    /// Pattern height above the runway, ft.
    pub height_ft: f64,
    /// A far-side entry's crossing height above the runway, ft.
    pub cross_height_ft: f64,
    /// The planned base leg, along (ft).
    pub base_along_ft: f64,
    /// The base leg flown, along (ft): the planned one, or further out when
    /// the downwind is extended for traffic.
    pub turn_along_ft: f64,
    /// Turn bank, degrees.
    pub bank_deg: f64,
    pub heavy: bool,
    /// The stability gate's wheel height, ft.
    pub gate_ft: f64,
    /// The gate has been judged on this final.
    pub gate_judged: bool,
    /// Runway length, ft.
    pub runway_ft: f64,
    /// Heading held straight ahead in a go-around's climb, degrees.
    pub upwind_heading_deg: f64,
}

/// What the aircraft is doing relative to the landing frame, this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Where {
    pub along: f64,
    pub cross: f64,
    /// Landing course, degrees.
    pub course_deg: f64,
    /// Wheel height above the runway, ft.
    pub height: f64,
}

/// What [`Pattern::advance`] decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    None,
    /// Established on final: hand over to the final.
    Established,
    /// Overshot the final without establishing: go around.
    Unstable,
    /// The downwind cannot be extended any further for traffic: leave for
    /// the marshal.
    Overflow,
}

/// The pattern speed (B1): 1.3 times the flaps-down minimum level speed at
/// the present weight (the turns onto base and final are flown with the
/// flaps down, so the geometry is sized on it), never under the bank
/// protection's margin over the approach minimum, nor under the slowest
/// speed at which the bank protection still allows the pattern bank (fitted,
/// agent, 2026-12-27: an F-117, whose 228 kt pattern speed is above the speed
/// its flaps come down at, had no bank at all there, flew its downwind
/// straight on and never turned base). That is the flaps-down speed when the
/// pattern is flown with the flaps down, and the clean one when it is flown
/// too fast for them.
pub fn pattern_speed(s: &Situation) -> f64 {
    let base = (PATTERN_FLAPS_SPEED_FACTOR * s.flaps_minimum_fps)
        .max(BANK_SPEED_MARGIN * s.approach_minimum_fps);
    let flaps = super::flaps_speed(s);
    let speed = if base < flaps {
        base.max(s.turn_minimum_flaps_fps)
    } else {
        base
    };
    if speed < flaps {
        speed
    } else {
        speed.max(s.turn_minimum_fps)
    }
}

/// The speed flown before the flaps come down: [`PATTERN_FLAPS_SPEED_FACTOR`]
/// times the clean minimum (fitted, agent: 1.2 times it would leave the bank
/// protection no bank at all), never under the pattern speed.
pub fn clean_pattern_speed(s: &Situation) -> f64 {
    (PATTERN_FLAPS_SPEED_FACTOR * s.clean_minimum_fps).max(pattern_speed(s))
}

/// Ground turn radius at `speed_fps` and `bank_deg` with `wind_fps` of wind
/// behind it at worst, ft.
pub fn turn_radius_ft(speed_fps: f64, wind_fps: f64, bank_deg: f64) -> f64 {
    (speed_fps + wind_fps).powi(2) / (G_FPS2 * bank_deg.to_radians().tan())
}

/// The distance before the threshold, ft, at which the 3 degree path stands
/// `height_ft` over the runway.
pub fn path_distance_ft(height_ft: f64) -> f64 {
    height_ft / crate::airport::GLIDE_SLOPE_DEGREES.to_radians().tan() - AIM_PAST_THRESHOLD_FT
}

/// What the plan reads about the ground and threats under each side's
/// circuit: [left, right].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Survey {
    /// Highest ground under the circuit, ft above the runway.
    pub ground_ft: [f64; 2],
    /// A known threat ring covers part of the circuit.
    pub threat: [bool; 2],
}

impl Default for Survey {
    fn default() -> Self {
        Self {
            ground_ft: [f64::MIN; 2],
            threat: [false; 2],
        }
    }
}

/// The pattern's bank for this aircraft: 25 degrees for a heavy, else 30.
/// The marshal and B10's hold fly it too.
pub fn pattern_bank_deg(s: &Situation) -> f64 {
    if s.max_takeoff_lbs >= HEAVY_TAKEOFF_LBS {
        HEAVY_PATTERN_BANK_DEG
    } else {
        PATTERN_BANK_DEG
    }
}

impl Pattern {
    /// The pattern's geometry for one side, before the entry is chosen.
    pub fn geometry(s: &Situation, side: f64, runway_ft: f64, base_height_ft: f64) -> Self {
        let heavy = s.max_takeoff_lbs >= HEAVY_TAKEOFF_LBS;
        let bank = pattern_bank_deg(s);
        let speed = pattern_speed(s);
        let wind = (s.wind[0].hypot(s.wind[2])).min(60.0);
        let radius = turn_radius_ft(speed, wind, bank);
        let offset = MIN_DOWNWIND_OFFSET_FT.max(2.0 * radius * (1.0 + DOWNWIND_OFFSET_MARGIN));
        let gate = if heavy {
            HEAVY_STABLE_HEIGHT_FT
        } else {
            STABLE_HEIGHT_FT
        };
        // The final is at least as long as the offset (the base about 45
        // degrees from the threshold) and long enough to roll out at the gate.
        let final_ft = offset.max(path_distance_ft(gate + ROLL_OUT_ABOVE_GATE_FT));
        let base_along = -(AIM_PAST_THRESHOLD_FT + final_ft) - TURN_LEAD_RADII * radius;
        let height = base_height_ft;
        let cross_height = if heavy {
            (height + CROSSOVER_ABOVE_FT).max(HEAVY_CROSSOVER_FT)
        } else {
            height + CROSSOVER_ABOVE_FT
        };
        Self {
            leg: Leg::Join,
            side,
            offset_ft: offset,
            radius_ft: radius,
            height_ft: height,
            cross_height_ft: cross_height,
            base_along_ft: base_along,
            turn_along_ft: base_along,
            bank_deg: bank,
            heavy,
            gate_ft: gate,
            gate_judged: false,
            runway_ft,
            upwind_heading_deg: 0.0,
        }
    }

    /// The pattern height before any terrain is known: 1,500 ft, 1,000 ft for
    /// a light or slow aircraft.
    pub fn base_height_ft(s: &Situation) -> f64 {
        if s.max_takeoff_lbs < HEAVY_TAKEOFF_LBS && pattern_speed(s) <= LIGHT_PATTERN_SPEED_FPS {
            LIGHT_PATTERN_HEIGHT_FT
        } else {
            PATTERN_HEIGHT_FT
        }
    }

    /// Plan the pattern (B1 to B4): the side (left unless the survey finds
    /// terrain or a known ring on it and less on the right), the height
    /// (raised over the ground under the circuit) and the entry by the
    /// arrival side.
    pub fn plan(s: &Situation, at: Where, runway_ft: f64, survey: &Survey) -> Self {
        let base = Self::base_height_ft(s);
        let needed = |i: usize| base.max(survey.ground_ft[i] + TERRAIN_HOLD_FT);
        // Left unless something blocks it that the right is clear of.
        let left_blocked = survey.threat[0] || needed(0) > base;
        let right_better = (!survey.threat[1] && survey.threat[0])
            || (survey.threat[1] == survey.threat[0] && needed(1) < needed(0));
        let (side, index) = if left_blocked && right_better {
            (1.0, 1)
        } else {
            (-1.0, 0)
        };
        let mut pattern = Self::geometry(s, side, runway_ft, needed(index));
        pattern.cross_height_ft = if pattern.heavy {
            (pattern.height_ft + CROSSOVER_ABOVE_FT).max(HEAVY_CROSSOVER_FT)
        } else {
            pattern.height_ft + CROSSOVER_ABOVE_FT
        };
        pattern.leg = pattern.entry_leg(s, at);
        pattern
    }

    /// B4: straight-in when lined up outside the final fix at or under the
    /// path; from the far side, over midfield; from the pattern side between
    /// the base turn and midfield, onto the downwind (FAA ch. 8 allows it);
    /// otherwise (the centre line included, and beyond the base turn too
    /// high for a straight-in) the 45 degree entry to midfield downwind.
    fn entry_leg(&self, s: &Situation, at: Where) -> Leg {
        let off = wrap_deg(s.heading_deg - at.course_deg).abs();
        let out = -at.along - AIM_PAST_THRESHOLD_FT;
        let fix = path_distance_ft(self.gate_ft);
        let path = glide_path_height_ft(out);
        let outside = at.cross * self.side;
        if s.straight_in_clear
            && off <= STRAIGHT_IN_HEADING_DEG
            && out > fix
            && at.height <= path + STRAIGHT_IN_ABOVE_PATH_FT
            && at.cross.abs() <= (-at.along) * STRAIGHT_IN_ANGLE_DEG.to_radians().tan()
        {
            Leg::Intercept
        } else if outside < -FAR_SIDE_SHARE * self.offset_ft {
            Leg::Crossover
        } else if outside >= FAR_SIDE_SHARE * self.offset_ft
            && (self.base_along_ft..=self.midfield()).contains(&at.along)
        {
            Leg::Downwind
        } else {
            Leg::Join
        }
    }

    /// Midfield, along (ft).
    pub fn midfield(&self) -> f64 {
        -AIM_PAST_THRESHOLD_FT + 0.5 * self.runway_ft
    }

    fn threshold(&self) -> f64 {
        -AIM_PAST_THRESHOLD_FT
    }

    fn far_end(&self) -> f64 {
        -AIM_PAST_THRESHOLD_FT + self.runway_ft
    }

    fn entry_length(&self) -> f64 {
        ENTRY_LEG_FT.max(2.0 * self.radius_ft)
    }

    /// The 45 degree entry's start and end (midfield downwind), (along, cross).
    pub fn entry_line(&self) -> ([f64; 2], [f64; 2]) {
        let end = [self.midfield(), self.side * self.offset_ft];
        let l = self.entry_length() * std::f64::consts::FRAC_1_SQRT_2;
        ([end[0] + l, end[1] + self.side * l], end)
    }

    fn outbound_end(&self) -> f64 {
        self.offset_ft + CROSSOVER_OUT_FT.max(2.0 * self.radius_ft)
    }

    /// The point the present leg flies toward, (along, cross): for the
    /// terrain under the way there and the go-around's straight ahead.
    pub fn leg_end(&self) -> [f64; 2] {
        let d = self.side * self.offset_ft;
        match self.leg {
            Leg::Join => self.entry_line().0,
            Leg::Entry => self.entry_line().1,
            Leg::Crossover => [self.midfield(), 0.0],
            Leg::Outbound => [self.midfield(), self.side * self.outbound_end()],
            Leg::Downwind => [self.turn_along_ft, d],
            Leg::Base => [self.turn_along_ft, 0.0],
            Leg::Intercept => [0.0, 0.0],
            Leg::Upwind => [self.far_end(), 0.0],
            Leg::Crosswind => [self.turn_along_ft, d],
        }
    }

    /// Every leg's end and the runway, to sample the ground and the threats
    /// under the circuit: (along, cross).
    pub fn circuit(&self) -> Vec<[f64; 2]> {
        let d = self.side * self.offset_ft;
        let (start, mid) = self.entry_line();
        let mut points = vec![start, mid];
        // Downwind, base and final every ~2,000 ft.
        let steps = |from: [f64; 2], to: [f64; 2], points: &mut Vec<[f64; 2]>| {
            let n = ((to[0] - from[0]).hypot(to[1] - from[1]) / 2_000.0)
                .ceil()
                .max(1.0) as usize;
            for i in 1..=n {
                let f = i as f64 / n as f64;
                points.push([
                    from[0] + (to[0] - from[0]) * f,
                    from[1] + (to[1] - from[1]) * f,
                ]);
            }
        };
        steps([self.far_end(), d], [self.base_along_ft, d], &mut points);
        steps(
            [self.base_along_ft, d],
            [self.base_along_ft, 0.0],
            &mut points,
        );
        steps([self.base_along_ft, 0.0], [0.0, 0.0], &mut points);
        points
    }

    /// The track distance from here to the landing point along the legs
    /// still to fly, ft (B8's order and spacing, and the descent profile).
    pub fn remaining_ft(&self, at: Where) -> f64 {
        let d = self.offset_ft;
        let final_from_base = -self.turn_along_ft;
        let downwind_on = |along: f64| (along - self.turn_along_ft).max(0.0) + d + final_from_base;
        match self.leg {
            Leg::Join => {
                let (start, mid) = self.entry_line();
                (start[0] - at.along).hypot(start[1] - at.cross)
                    + self.entry_length()
                    + downwind_on(mid[0])
            }
            Leg::Entry => {
                let (_, mid) = self.entry_line();
                (mid[0] - at.along).hypot(mid[1] - at.cross) + downwind_on(mid[0])
            }
            Leg::Crossover | Leg::Outbound => {
                (self.midfield() - at.along).hypot(at.cross)
                    + 2.0 * self.outbound_end()
                    + self.entry_length()
                    + downwind_on(self.midfield())
            }
            Leg::Downwind | Leg::Crosswind => {
                (d - at.cross * self.side).abs() + downwind_on(at.along)
            }
            Leg::Base => (at.cross * self.side).max(0.0) + final_from_base,
            Leg::Intercept => (-at.along).max(0.0) + at.cross.abs(),
            Leg::Upwind => (self.far_end() - at.along).abs() + d + downwind_on(self.far_end()),
        }
    }

    /// The turn radius over the ground at the speed flown now and the
    /// pattern's bank, never under the planned one, ft.
    pub fn flown_radius_ft(&self, s: &Situation) -> f64 {
        let wind = s.wind[0].hypot(s.wind[2]).min(60.0);
        self.radius_ft
            .max(turn_radius_ft(s.speed_fps, wind, self.bank_deg))
    }

    /// Move from leg to leg (B4, B5, B7 and B8's extension). `base_clear`:
    /// the traffic ahead leaves room to turn base now.
    pub fn advance(&mut self, s: &Situation, at: Where, base_clear: bool) -> Event {
        // The turn radius for the leg changes: the one flown now, but no more
        // than half again the plan's (an aircraft still slowing from a fast
        // arrival would otherwise turn base from miles out).
        let r = self
            .flown_radius_ft(s)
            .min(SWITCH_RADIUS_FACTOR * self.radius_ft);
        let d = self.offset_ft;
        let side = self.side;
        match self.leg {
            Leg::Join => {
                let (start, end) = self.entry_line();
                let to_start = (start[0] - at.along).hypot(start[1] - at.cross);
                // Past the start, or near it, the entry is tracked.
                let dir = [end[0] - start[0], end[1] - start[1]];
                let length = dir[0].hypot(dir[1]);
                let progress =
                    ((at.along - start[0]) * dir[0] + (at.cross - start[1]) * dir[1]) / length;
                if to_start <= r.max(TRACK_LOOKAHEAD_MIN_FT)
                    || (progress > 0.0 && to_start < 2.0 * r)
                {
                    self.leg = Leg::Entry;
                }
            }
            Leg::Entry => {
                let (start, end) = self.entry_line();
                let dir = [end[0] - start[0], end[1] - start[1]];
                let length = dir[0].hypot(dir[1]);
                let progress =
                    ((at.along - start[0]) * dir[0] + (at.cross - start[1]) * dir[1]) / length;
                // A 45 degree turn leads by r tan(22.5).
                if progress >= length - r * (std::f64::consts::FRAC_PI_8).tan() {
                    self.leg = Leg::Downwind;
                }
            }
            Leg::Crossover => {
                if at.cross * side >= 0.0
                    || (self.midfield() - at.along).hypot(at.cross) <= r.min(2_000.0)
                {
                    self.leg = Leg::Outbound;
                }
            }
            Leg::Outbound => {
                if at.cross * side >= self.outbound_end() - r {
                    self.leg = Leg::Entry;
                }
            }
            Leg::Downwind => {
                if at.along <= self.turn_along_ft + TURN_LEAD_RADII * r {
                    if base_clear {
                        self.leg = Leg::Base;
                    } else if self.base_along_ft - (at.along - TURN_LEAD_RADII * r)
                        > MAX_EXTENSION_FT
                    {
                        return Event::Overflow;
                    } else {
                        // B8: extend the downwind for the traffic ahead.
                        self.turn_along_ft = at.along - TURN_LEAD_RADII * r;
                    }
                }
            }
            Leg::Base => {
                if at.cross * side <= TURN_LEAD_RADII * r {
                    self.leg = Leg::Intercept;
                }
            }
            Leg::Intercept => {
                let off = wrap_deg(s.heading_deg - at.course_deg - crab_deg(s, at.course_deg));
                // Established: on the centre line, on the course, and on
                // the path (a long line-up flies level at the pattern height
                // until the path comes down to it, as an ILS is intercepted
                // from below).
                let path = glide_path_height_ft(-at.along - AIM_PAST_THRESHOLD_FT);
                if at.cross.abs() <= ESTABLISHED_CROSS_FT
                    && off.abs() <= ESTABLISHED_HEADING_DEG
                    && at.height >= path - ESTABLISHED_BELOW_PATH_FT
                    && at.height <= path + ESTABLISHED_ABOVE_PATH_FT
                {
                    return Event::Established;
                }
                // Within the go-around gate and still not lined up.
                if at.along > -super::GO_AROUND_GATE_FT {
                    return Event::Unstable;
                }
            }
            Leg::Upwind => {
                // Past the runway's far end (or away from it), at the
                // pattern height or well past the end.
                let clear = at.along >= self.far_end()
                    || at.cross.abs() >= 0.5 * d
                    || at.along < self.base_along_ft;
                let high = at.height >= self.height_ft - UPWIND_TURN_BELOW_FT;
                if (clear && high) || at.along > self.far_end() + 3.0 * r {
                    self.leg = Leg::Crosswind;
                    self.turn_along_ft = at.along;
                }
            }
            Leg::Crosswind => {
                if at.cross * side >= d - TURN_LEAD_RADII * r {
                    self.leg = Leg::Downwind;
                    self.turn_along_ft = self.base_along_ft;
                }
            }
        }
        Event::None
    }

    /// A go-around into the pattern (B7): straight ahead, climbing to the
    /// pattern height, then crosswind and downwind.
    pub fn go_around(&mut self, s: &Situation, course_deg: f64) {
        self.leg = Leg::Upwind;
        self.gate_judged = false;
        self.turn_along_ft = self.base_along_ft;
        // Straight ahead: the runway's course when roughly on it, else the
        // heading it has.
        self.upwind_heading_deg = if wrap_deg(s.heading_deg - course_deg).abs() <= 30.0 {
            course_deg
        } else {
            s.heading_deg
        };
    }

    /// The pattern's planned wheel height here, ft over the runway, and the
    /// profile's descent angle, degrees (B2, B5): level at pattern height
    /// until abeam the threshold, then down a straight line in track
    /// distance to the height of the 3 degree path where the turn onto final
    /// ends, and the path from there.
    pub fn planned_height(&self, at: Where) -> (f64, f64) {
        let roll_out = -(self.turn_along_ft + TURN_LEAD_RADII * self.radius_ft);
        let path_at = |distance: f64| glide_path_height_ft(distance - AIM_PAST_THRESHOLD_FT);
        let slope = crate::airport::GLIDE_SLOPE_DEGREES;
        let h1 = path_at(roll_out).min(self.height_ft);
        // Track distance to the landing point abeam the threshold, and at the
        // roll-out.
        let s0 = (self.threshold() - self.turn_along_ft) + self.offset_ft - self.turn_along_ft;
        let s1 = roll_out;
        match self.leg {
            Leg::Downwind if at.along > self.threshold() => (self.height_ft, 0.0),
            Leg::Downwind | Leg::Base => {
                let s = self.remaining_ft(at).min(s0);
                if s0 - s1 < 1.0 {
                    return (h1, 0.0);
                }
                let angle = ((self.height_ft - h1) / (s0 - s1)).atan().to_degrees();
                (
                    h1 + (self.height_ft - h1) * (s - s1).max(0.0) / (s0 - s1),
                    angle,
                )
            }
            Leg::Intercept => {
                let path = path_at(-at.along);
                if path <= self.height_ft {
                    (path, slope)
                } else {
                    (self.height_ft, 0.0)
                }
            }
            Leg::Crossover => (self.cross_height_ft, 0.0),
            Leg::Outbound => {
                if at.cross * self.side >= self.offset_ft + self.radius_ft {
                    (self.height_ft, 0.0)
                } else {
                    (self.cross_height_ft, 0.0)
                }
            }
            Leg::Join | Leg::Entry | Leg::Upwind | Leg::Crosswind => (self.height_ft, 0.0),
        }
    }

    /// How to fly the present leg (B5, B6): the heading that tracks the leg
    /// with the wind's crab, the pitch for the planned height, the speed and
    /// the turn bank. `flaps_up`: the flaps are still up.
    pub fn guide(&self, s: &Situation, at: Where, flaps_up: bool) -> (AirGuidance, bool, bool) {
        let course = at.course_deg;
        let d = self.side * self.offset_ft;
        let back = course + 180.0;
        // Every leg as (heading of the leg, a point on it) or a point to fly to.
        enum Way {
            Track(f64, [f64; 2]),
            To([f64; 2]),
            Heading(f64),
        }
        let way = match self.leg {
            Leg::Join => Way::To(self.entry_line().0),
            Leg::Entry => {
                let (start, end) = self.entry_line();
                Way::Track(
                    course + heading_of(end[0] - start[0], end[1] - start[1]),
                    start,
                )
            }
            Leg::Crossover => Way::To([self.midfield(), 0.0]),
            Leg::Outbound => Way::Track(course + 90.0 * self.side, [self.midfield(), 0.0]),
            Leg::Downwind => Way::Track(back, [0.0, d]),
            Leg::Base => Way::Track(course - 90.0 * self.side, [self.turn_along_ft, 0.0]),
            Leg::Intercept => Way::Track(course, [0.0, 0.0]),
            Leg::Upwind => Way::Heading(self.upwind_heading_deg),
            Leg::Crosswind => Way::Track(course + 90.0 * self.side, [self.turn_along_ft, 0.0]),
        };
        let flown = self.flown_radius_ft(s);
        let heading = match way {
            Way::Track(leg, point) => {
                // Signed distance right of the leg line.
                let h = (leg - course).to_radians();
                let (da, dc) = (at.along - point[0], at.cross - point[1]);
                let right = dc * h.cos() - da * h.sin();
                // Where the aircraft will be by the time its bank answers,
                // so the roll-out starts before the line, not on it.
                let closing = s.speed_fps * wrap_deg(s.heading_deg - leg).to_radians().sin();
                let ahead = right + closing * TRACK_LEAD_S;
                let predicted = if ahead * right <= 0.0 { 0.0 } else { ahead };
                leg - intercept_deg(predicted, flown) + crab_deg(s, leg)
            }
            Way::To(point) => {
                let leg = course + heading_of(point[0] - at.along, point[1] - at.cross);
                leg + crab_deg(s, leg)
            }
            Way::Heading(h) => h,
        };
        let (target, angle) = self.planned_height(at);
        // On the profile: its angle and a small correction. Well off it:
        // to the leg's height by the leg's end, no steeper than
        // [`OFF_PROFILE_PITCH_DEG`].
        let error = target - at.height;
        let end = self.leg_end();
        let distance = (end[0] - at.along)
            .hypot(end[1] - at.cross)
            .max(OFF_PROFILE_DISTANCE_FT);
        let reach = error
            .atan2(distance)
            .to_degrees()
            .clamp(-OFF_PROFILE_PITCH_DEG, OFF_PROFILE_PITCH_DEG);
        let on_profile = -angle
            + (error * PROFILE_GAIN_DEG_PER_FT)
                .clamp(-PROFILE_CORRECTION_DEG, PROFILE_CORRECTION_DEG);
        let mut pitch = match self.leg {
            Leg::Join | Leg::Crossover | Leg::Outbound => reach,
            _ if error < -OFF_PROFILE_FT => on_profile.min(reach),
            _ if error > OFF_PROFILE_FT => on_profile.max(reach),
            _ => on_profile,
        };
        // B6: no descent below the leg's height in a turn.
        if (s.bank_deg.abs() > TURN_BANK_DEG || wrap_deg(heading - s.heading_deg).abs() > 20.0)
            && at.height < target
        {
            pitch = pitch.max(0.0);
        }
        let mut full_power = false;
        let climbing = self.leg == Leg::Upwind;
        // The go-around climbs at its pitch on full power to near the
        // pattern height, then levels there.
        if climbing && at.height < self.height_ft - UPWIND_TURN_BELOW_FT {
            pitch = if s.speed_fps < s.minimum_speed_fps {
                0.0
            } else {
                GO_AROUND_PITCH_DEG
            };
            full_power = true;
        }
        // Speeds (B1): fast while far out on the way in, slowing for the
        // flaps near the entry, which lowers them; the pattern speed from
        // there. (The sim has one flap setting, so the FAA's flaps abeam
        // midfield would leave the entry's and downwind's turns flown clean,
        // far faster and wider than the geometry: a full B-52 turned at 300
        // kt on a 17,000 ft radius. Agent decision, 2026-12-27.)
        let pattern = pattern_speed(s);
        let slow_for_flaps = clean_pattern_speed(s)
            .min(super::flaps_speed(s) - FLAPS_MARGIN_FPS)
            .max(pattern);
        let flaps_point = matches!(
            self.leg,
            Leg::Entry | Leg::Downwind | Leg::Base | Leg::Intercept | Leg::Crosswind
        );
        let speed = match self.leg {
            Leg::Join | Leg::Crossover | Leg::Outbound => {
                let end = self.leg_end();
                if (end[0] - at.along).hypot(end[1] - at.cross) > JOIN_SLOW_FT {
                    slow_for_flaps.max(JOIN_SPEED_FPS.min(s.maximum_speed_fps))
                } else {
                    slow_for_flaps
                }
            }
            Leg::Upwind if full_power => s.maximum_speed_fps,
            _ if flaps_up => slow_for_flaps,
            _ => pattern,
        };
        // Gear down from the downwind on (a straight-in from its start).
        let gear = matches!(self.leg, Leg::Downwind | Leg::Base | Leg::Intercept)
            || (climbing && at.height < super::GO_AROUND_GEAR_UP_FT);
        (
            AirGuidance {
                heading_deg: heading,
                flight_path_pitch_deg: pitch.clamp(-10.0, 15.0),
                speed_fps: speed,
                wings_level: false,
                terrain_floor: true,
                full_power,
                landing: None,
                bank_limit_deg: if climbing && at.height < 400.0 {
                    // A go-around's first 400 ft: wings near level.
                    10.0
                } else {
                    self.bank_deg.min(NO_BANK_LIMIT_DEG)
                },
            },
            gear,
            flaps_point,
        )
    }
}

/// How far to turn toward a leg `right_ft` to its right (negative: left of
/// it), degrees: the heading off the leg that rolls out on it along a circle
/// of `radius_ft`, gentler close in.
pub fn intercept_deg(right_ft: f64, radius_ft: f64) -> f64 {
    let x = right_ft.abs();
    let circle = (1.0 - (x / radius_ft.max(1.0)).min(1.0))
        .acos()
        .to_degrees();
    let close = (x / TRACK_CLOSE_FT).atan().to_degrees();
    circle.min(close).copysign(right_ft)
}

/// Heading, degrees from the landing course, of a step (`along`, `cross`).
fn heading_of(along: f64, cross: f64) -> f64 {
    cross.atan2(along).to_degrees()
}

/// The wind's crab on a leg flown on `leg_deg` (B5: "wind corrected on every
/// leg"), degrees.
pub fn crab_deg(s: &Situation, leg_deg: f64) -> f64 {
    let h = leg_deg.to_radians();
    let crosswind = s.wind[0] * h.cos() - s.wind[2] * h.sin();
    -(crosswind / s.speed_fps.max(1.0))
        .clamp(-0.5, 0.5)
        .asin()
        .to_degrees()
}
