//! The bomber pilot: retail's `B.AI` (docs/spec/ai.md, "B21: The bomber
//! pilot").
//!
//! The family is the one every record bound to the compiled `b.BI` script
//! flies ([`super::controller::BehaviorFamily::of_script`]): the B-2, B-52,
//! Tu-160, Tu-26 and Tu-95. It never attacks an aircraft; the guns defend it.
//! What it does, by source:
//!
//! - **Evade a fighter** (`B.AI` `evade`, retail-backed): a skill chance of
//!   [`STRAIGHT_PERCENT`] to fly straight on at maximum speed for 6 s;
//!   otherwise, 30,000 ft or more from the fighter, fly directly away from it
//!   level at maximum speed in 3 s legs; closer, jink away from it: four 4 s
//!   legs at maximum speed about the heading away, a pitch weave (65 percent)
//!   or a turning weave (35 percent). Flying away keeps a pursuer astern, in
//!   the tail guns' arcs.
//! - **A missile launch** (`B.AI` `ir_launch` / `radar_launch`,
//!   retail-backed): break 90 degrees left or right (a coin flip) at corner
//!   speed until the heading is reached, and tell the wing to break the same
//!   way.
//! - **A hit** (`B.AI` `hit`): nothing.
//! - **When to evade** (opinionated, agent proposal accepted by the
//!   coordinator, 2026-12-19): retail evades a fighter the mission's `react`
//!   masks name, which T.O.R.E's AI aircraft do not read. A bomber starts
//!   evading the nearest hostile fighter it holds inside [`EVADE_START_FT`]
//!   (retail's "always evaded" band). Each time a command ends it chooses
//!   again, and keeps evading that fighter while retail's threat perception
//!   would (native, docs/formats/ai.md "Threat perception": inside
//!   20,000 ft, or inside 30 statute miles with the bomber within 100
//!   degrees of the fighter's nose).
//!
//! Every draw comes from the controller's own checkpointed decision stream,
//! like every other controller choice, so a run repeats exactly and a
//! checkpoint resumes it.

use super::experience::PerLevel;
use super::{DecisionRandom, Experience};

/// A bomber starts evading a hostile fighter this close, slant feet
/// (opinionated, agent proposal accepted by the coordinator, 2026-12-19;
/// retail always evades a threat inside it).
pub const EVADE_START_FT: f64 = 20_000.;
/// Retail's threat perception: no threat beyond 30 statute miles is evaded.
pub const PERCEIVED_FT: f64 = 158_400.;
/// Between [`EVADE_START_FT`] and [`PERCEIVED_FT`] a threat is evaded only
/// while the bomber is within this of the threat's nose (horizontal).
pub const PERCEIVED_NOSE_DEG: f64 = 100.;
/// `B.AI`: this far from the fighter or more the bomber flies away from it
/// instead of jinking.
pub const EXTEND_FT: f64 = 30_000.;
/// `B.AI`: beyond this the jink's pitch is halved and its turn smaller.
pub const JINK_NEAR_FT: f64 = 10_000.;
/// `B.AI` `chance 40251005`: the percent chance, Novice to Ace, of just
/// flying straight on.
pub const STRAIGHT_PERCENT: PerLevel<u8> = [40, 25, 10, 5];
/// `B.AI` `straight`: current heading, engagement pitch, maximum speed, 6 s.
pub const STRAIGHT_S: u8 = 6;
/// `B.AI`: the fly-away leg, level at maximum speed, 3 s.
pub const EXTEND_S: u8 = 3;
/// `B.AI` asks for 4 to 7 jink legs; the engine clamps a jink to four
/// (docs/formats/ai.md, "Exit run and jink").
pub const JINK_LEGS: u8 = 4;
/// `B.AI`: each jink leg lasts 4 s at maximum speed.
pub const JINK_LEG_S: u8 = 4;
/// `B.AI`: the percent chance of a pitching jink; otherwise a turning one.
pub const PITCH_JINK_PERCENT: u8 = 65;
/// `B.AI`: the jink's pitch step, degrees, both kinds (the fourth jink
/// operand, 10).
pub const JINK_PITCH_STEP_DEG: i32 = 10;
/// `B.AI`: the turning jink's heading step, degrees, inside
/// [`JINK_NEAR_FT`], and beyond it.
pub const TURN_JINK_DEG: i32 = 15;
pub const TURN_JINK_FAR_DEG: i32 = 8;
/// `B.AI`: above this a climbing jink pitch is turned into a dive, feet.
pub const DIVE_ABOVE_FT: f64 = 20_000.;
/// `B.AI`: above this, slower than the minimum speed plus
/// [`SLOW_MARGIN_FPS`], a climbing jink pitch is turned into a dive.
pub const SLOW_ABOVE_FT: f64 = 5_000.;
pub const SLOW_MARGIN_FPS: f64 = 75.;
/// `B.AI`: the missile break turn, degrees either side.
pub const BREAK_TURN_DEG: i32 = 90;
/// The break is a geometric command: it ends within this of its heading
/// (fitted, agent).
pub const BREAK_DONE_DEG: f64 = 5.;
/// The longest a break is held if its heading is never reached, seconds
/// (fitted, agent).
pub const BREAK_LIMIT_S: u8 = 15;

/// Which `B.AI` move is flying.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The 90 degree missile break.
    Break,
    /// The skill chance: straight on at maximum speed.
    Straight,
    /// Directly away from a fighter 30,000 ft or more away.
    Extend,
    /// The jink away from a closer fighter.
    Jink,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Break => "missile break",
            Self::Straight => "straight on",
            Self::Extend => "extending away",
            Self::Jink => "jinking away",
        }
    }
}

/// The speed a leg asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    Maximum,
    Corner,
}

/// One leg of a move: heading and flight-path pitch held for `seconds` (0
/// for the break, which ends on its heading).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Leg {
    pub heading_deg: f64,
    pub pitch_deg: f64,
    pub speed: Speed,
    pub seconds: u8,
}

/// A planned move: its legs, queued at once as retail's jink queues them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plan {
    pub kind: Kind,
    pub legs: [Leg; JINK_LEGS as usize],
    pub count: u8,
}

/// The move in flight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Maneuver {
    pub plan: Plan,
    /// The fighter evaded; `None` for a break.
    pub threat: Option<u32>,
    /// The leg flying, from 0.
    pub leg: u8,
    /// The tick that leg started.
    pub leg_started: u64,
    /// The motion identity of that leg.
    pub motion_id: u64,
}

impl Maneuver {
    pub fn current(&self) -> Leg {
        self.plan.legs[usize::from(self.leg)]
    }
}

/// The bomber pilot's own state, held by the controller and checkpointed
/// with it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pilot {
    pub maneuver: Option<Maneuver>,
    /// The fighter being evaded, kept between moves while retail's threat
    /// perception still evades it.
    pub threat: Option<u32>,
}

/// A hostile fighter as the bomber sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    pub id: u32,
    /// Slant distance, feet.
    pub distance_ft: f64,
    /// Horizontal bearing from the bomber to the fighter, degrees.
    pub bearing_deg: f64,
    /// Horizontal angle between the fighter's heading and the line from it
    /// to the bomber, degrees.
    pub off_nose_deg: f64,
}

impl Threat {
    /// The threat from the bomber at `own` to a fighter at `position` flying
    /// `heading_deg`.
    pub fn of(id: u32, own: [f64; 3], position: [f64; 3], heading_deg: f64) -> Self {
        let d: [f64; 3] = std::array::from_fn(|i| position[i] - own[i]);
        let bearing_deg = d[0].atan2(d[2]).to_degrees().rem_euclid(360.);
        let back = (bearing_deg + 180.).rem_euclid(360.);
        Self {
            id,
            distance_ft: (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(),
            bearing_deg,
            off_nose_deg: angle_between(heading_deg, back),
        }
    }

    /// Close enough to start an evade (opinionated trigger).
    pub fn starts_evade(&self) -> bool {
        self.distance_ft <= EVADE_START_FT
    }

    /// Retail's threat perception would still evade it.
    pub fn perceived(&self) -> bool {
        self.distance_ft <= EVADE_START_FT
            || (self.distance_ft <= PERCEIVED_FT && self.off_nose_deg <= PERCEIVED_NOSE_DEG)
    }
}

/// What the evade reads of the bomber.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    pub heading_deg: f64,
    pub altitude_ft: f64,
    pub speed_fps: f64,
    pub minimum_fps: f64,
    /// The engagement pitch toward the fighter (the fitted B10/B13 rule).
    pub engagement_pitch_deg: f64,
}

/// The skill chance of flying straight on.
pub fn straight_percent(level: Experience) -> u8 {
    STRAIGHT_PERCENT[level.index()]
}

fn leg(heading_deg: f64, pitch_deg: f64, speed: Speed, seconds: u8) -> Leg {
    Leg {
        heading_deg: heading_deg.rem_euclid(360.),
        pitch_deg,
        speed,
        seconds,
    }
}

fn single(kind: Kind, first: Leg) -> Plan {
    Plan {
        kind,
        legs: [first; JINK_LEGS as usize],
        count: 1,
    }
}

/// `B.AI` `evade` against a fighter.
pub fn evade(own: &Own, threat: &Threat, level: Experience, random: &mut DecisionRandom) -> Plan {
    if random
        .site("bomber evade straight")
        .chance(straight_percent(level))
    {
        return single(
            Kind::Straight,
            leg(
                own.heading_deg,
                own.engagement_pitch_deg,
                Speed::Maximum,
                STRAIGHT_S,
            ),
        );
    }
    let away = threat.bearing_deg + 180.;
    if threat.distance_ft >= EXTEND_FT {
        return single(Kind::Extend, leg(away, 0., Speed::Maximum, EXTEND_S));
    }
    let near = threat.distance_ft < JINK_NEAR_FT;
    let (pitch, turn) = if random.site("bomber pitch jink").chance(PITCH_JINK_PERCENT) {
        // `random 15 - 7`: -7 through +7, a climb turned to a dive when high
        // or slow, halved (toward zero) when the fighter is not close.
        let mut pitch = random.site("bomber jink pitch").range(-7, 7);
        if pitch > 0 && own.altitude_ft > DIVE_ABOVE_FT {
            pitch = -pitch;
        }
        if pitch > 0
            && own.altitude_ft > SLOW_ABOVE_FT
            && own.speed_fps < own.minimum_fps + SLOW_MARGIN_FPS
        {
            pitch = -pitch;
        }
        if !near {
            pitch /= 2;
        }
        (pitch, 0)
    } else {
        (
            0,
            if near {
                TURN_JINK_DEG
            } else {
                TURN_JINK_FAR_DEG
            },
        )
    };
    // The engine picks the turn's side and which way the pitch weave starts
    // with one random bit each.
    let side = if random.site("bomber jink side").choose(2) == 0 {
        -1
    } else {
        1
    };
    let up = if random.site("bomber jink pitch first").choose(2) == 0 {
        -1
    } else {
        1
    };
    let legs = std::array::from_fn(|i| {
        // Heading alternates away + turn and away; pitch alternates either
        // side of the jink pitch by the step.
        let odd = i % 2 == 1;
        let turn_deg = if odd { 0 } else { side * turn };
        let weave = if odd { -up } else { up };
        leg(
            away + f64::from(turn_deg),
            f64::from(pitch + weave * JINK_PITCH_STEP_DEG),
            Speed::Maximum,
            JINK_LEG_S,
        )
    });
    Plan {
        kind: Kind::Jink,
        legs,
        count: JINK_LEGS,
    }
}

/// `B.AI` `ir_launch` / `radar_launch`: the plan and the heading offset the
/// wing is told to break by.
pub fn missile_break(
    heading_deg: f64,
    engagement_pitch_deg: f64,
    random: &mut DecisionRandom,
) -> (Plan, i32) {
    let offset = if random.site("bomber break side").chance(50) {
        -BREAK_TURN_DEG
    } else {
        BREAK_TURN_DEG
    };
    (
        single(
            Kind::Break,
            leg(
                heading_deg + f64::from(offset),
                engagement_pitch_deg,
                Speed::Corner,
                0,
            ),
        ),
        offset,
    )
}

/// The smaller angle between two headings, 0 to 180 degrees.
pub fn angle_between(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.);
    d.min(360. - d)
}

#[cfg(test)]
#[path = "bomber_tests.rs"]
mod tests;
