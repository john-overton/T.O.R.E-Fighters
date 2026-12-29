//! Staying inside the envelope (docs/spec/ai.md, "Staying inside the
//! envelope", 2026-12-23).
//!
//! Opinionated, T.O.R.E, John, 2026-12-23: "the AI should not intentionally
//! fly a plane outside its envelope or dangerously hit the edge of it's
//! envelope, all the AI had to was cut throttle and add brakes and recover".
//! The rule is John's; the margins and the recovery law below are agent
//! decisions (2026-12-23).
//!
//! Two parts, both on the AI side only. The flight model is not changed; this
//! module only asks it where its limits are ([`flight::State::positive_g_limit_at`],
//! [`flight::State::overspeed_limit_fps`]).
//!
//! - **Avoidance.** [`safe_maximum`] caps the fastest speed the AI plans
//!   with ([`super::SpeedLimits::maximum`], so every activity's asked speed)
//!   a margin below the speed where the loaded aircraft's positive G limit
//!   falls under what it needs to manoeuvre, and a margin below the overspeed
//!   (structural failure) speed.
//! - **Recovery.** [`recovery`] says when an aircraft is at or past one of
//!   those edges anyway (a dive, a gust of speed at the edge); the mission
//!   then flies [`RECOVERY_PITCH_DEG`] nose up, wings level, at idle with the
//!   airbrake out until it is back under the planned maximum.

use crate::flight;
use crate::models::FlightModel;

/// Agent decision (2026-12-23): the loaded G the planned top speed keeps in
/// hand. The same 1.2 G the AI has planned its top speed with since
/// 2026-09-29 ([`super::mission::TOP_SPEED_G_MARGIN`]).
pub const EDGE_G: f64 = super::mission::TOP_SPEED_G_MARGIN;
/// Agent decision (2026-12-23): when no speed leaves [`EDGE_G`], the planned
/// top speed still keeps the aircraft where it can hold level flight.
pub const LEVEL_G: f64 = 1.0;
/// Agent decision (2026-12-23): the planned top speed stays this share below
/// the G edge, 4 percent (16 kt for a B-52 at 400 kt). The AI's throttle law
/// holds its asked speed within a few knots in level flight; the margin is
/// for the climbs, descents and turns of ordinary flying.
pub const EDGE_SPEED_MARGIN: f64 = 0.04;
/// Agent decision (2026-12-23): the planned top speed is at most this share
/// of the overspeed speed: 95 percent, where the overspeed buffet starts
/// ([`flight::OVERSPEED_SHAKE_START`]).
pub const OVERSPEED_PLAN_RATIO: f64 = flight::OVERSPEED_SHAKE_START;
/// Agent decision (2026-12-23): a recovery starts at this share of the
/// overspeed speed (the structure starts failing past 100 percent).
pub const RECOVERY_OVERSPEED_RATIO: f64 = 0.98;
/// Agent decision (2026-12-23): a recovery starts when the loaded positive
/// G limit on the fast side of the envelope is under this: the aircraft
/// cannot hold level flight there.
pub const RECOVERY_G: f64 = 1.0;
/// Agent decision (2026-12-23): the flight path a recovery climbs to, nose
/// up, unless the activity asked for more. Climbing is the quickest way to
/// trade the excess speed away.
pub const RECOVERY_PITCH_DEG: f64 = 5.0;
/// The speed either side of a row's edge the G is read at, ft/s.
const EDGE_PROBE_FPS: f64 = 0.5;

/// Where the loaded positive G limit, read from the fast side of the
/// envelope, falls under a need.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Edge {
    /// The G limit is under the need at every row's top speed: there is no
    /// speed range that gives it.
    Never,
    /// The need is met up to this speed, ft/s, and not just past it.
    At(f64),
    /// The need is still met past the fastest row's top speed (the hybrid
    /// model's fast-side hold): the overspeed speed is the only edge.
    Holds,
}

/// The fast-side G edge for `need_g` at the aircraft's altitude, flaps, fuel
/// and stores. The G limit only changes at the edges of the envelope's rows
/// (the hybrid model's low-speed ramp is on the slow side), so it is read
/// just inside and just past each row's top speed, fastest first.
pub fn fast_g_edge(flight: &flight::State, need_g: f64) -> Edge {
    let rows = flight::RowSpeeds::of(flight);
    let mut tops: Vec<f64> = rows
        .rows()
        .filter_map(|(_, speeds)| speeds.map(|(_, high)| high))
        .filter(|high| high.is_finite() && *high > EDGE_PROBE_FPS)
        .collect();
    tops.sort_by(|a, b| b.total_cmp(a));
    tops.dedup();
    for top in tops {
        if flight.positive_g_limit_at(top - EDGE_PROBE_FPS) >= need_g {
            return if flight.positive_g_limit_at(top + EDGE_PROBE_FPS) >= need_g {
                Edge::Holds
            } else {
                Edge::At(top)
            };
        }
    }
    Edge::Never
}

/// Agent decision (2026-12-23): the planned G edge is read at the altitude
/// rounded to the nearest 100 ft and with the weight of fuel and stores
/// rounded up (heavier) to the next 500 lb, so an aircraft works it out
/// about once a second in a fight rather than every tick, as its fuel burns
/// and its altitude moves. A row's top moves a few ft/s in 100 ft, against a
/// margin of 4 percent.
pub const EDGE_ALTITUDE_STEP_FT: f64 = 100.0;
/// See [`EDGE_ALTITUDE_STEP_FT`].
pub const EDGE_WEIGHT_STEP_LB: f64 = 500.0;
/// G edges kept per thread by [`g_edge_fps`]: enough for every aircraft of
/// a large fight.
const EDGES_KEPT: usize = 64;
/// What the planned G edge is read with: the configuration (held, so its
/// allocation is not used again for another while it is kept) and the bits
/// of everything else [`flight::State::positive_g_limit_at`] reads but the
/// airspeed, the altitude and weight rounded.
#[derive(Clone)]
struct EdgeKey {
    configuration: std::sync::Arc<crate::models::config::Configuration>,
    state: [u64; 4],
    hybrid: bool,
    extra_g: bool,
}
impl EdgeKey {
    fn of(flight: &flight::State) -> (Self, f64, f64) {
        let altitude = (flight.position[1] / EDGE_ALTITUDE_STEP_FT).round() * EDGE_ALTITUDE_STEP_FT;
        let weight = ((flight.fuel + flight.carried_lbs()) / EDGE_WEIGHT_STEP_LB).ceil()
            * EDGE_WEIGHT_STEP_LB;
        let key = Self {
            configuration: flight.model().configuration_arc().clone(),
            state: [
                altitude.to_bits(),
                weight.to_bits(),
                flight.flaps.to_bits(),
                flight.stall_scale().to_bits(),
            ],
            hybrid: flight.research.is_some(),
            extra_g: flight.cheats.extra_g,
        };
        (key, altitude, weight)
    }
    fn same(&self, other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.configuration, &other.configuration)
            && self.state == other.state
            && self.hybrid == other.hybrid
            && self.extra_g == other.extra_g
    }
}
type KeptEdges = (Vec<(EdgeKey, Option<f64>)>, usize);
thread_local! {
    static EDGES: std::cell::RefCell<KeptEdges> =
        const { std::cell::RefCell::new((Vec::new(), 0)) };
}

/// The speed past which the loaded aircraft loses the G it needs: the
/// [`EDGE_G`] edge, or, when no speed gives that, the [`LEVEL_G`] edge, read
/// at the rounded altitude and weight of [`EDGE_ALTITUDE_STEP_FT`]. The
/// answer depends on those alone, never on which aircraft asked first.
pub fn g_edge_fps(flight: &flight::State) -> Option<f64> {
    let (key, altitude, weight) = EdgeKey::of(flight);
    if let Some(found) = EDGES.with(|kept| {
        let kept = kept.borrow();
        kept.0
            .iter()
            .find(|(k, _)| k.same(&key))
            .map(|(_, edge)| *edge)
    }) {
        return found;
    }
    let mut rounded = flight.clone();
    rounded.position[1] = altitude;
    rounded.fuel = weight - flight.carried_lbs();
    let edge = g_edge_uncached(&rounded);
    EDGES.with(|kept| {
        let mut kept = kept.borrow_mut();
        let (entries, next) = &mut *kept;
        if entries.len() < EDGES_KEPT {
            entries.push((key, edge));
            *next = entries.len() % EDGES_KEPT;
        } else {
            entries[*next] = (key, edge);
            *next = (*next + 1) % EDGES_KEPT;
        }
    });
    edge
}

fn g_edge_uncached(flight: &flight::State) -> Option<f64> {
    match fast_g_edge(flight, EDGE_G) {
        Edge::At(speed) => Some(speed),
        Edge::Holds => None,
        Edge::Never => match fast_g_edge(flight, LEVEL_G) {
            Edge::At(speed) => Some(speed),
            Edge::Holds | Edge::Never => None,
        },
    }
}

/// The fastest speed the AI plans with, ft/s: `maximum` (the envelope's
/// own planning maximum) held [`EDGE_SPEED_MARGIN`] under the G edge and at
/// most [`OVERSPEED_PLAN_RATIO`] of the overspeed speed, never under
/// `minimum`.
pub fn safe_maximum(flight: &flight::State, minimum: f64, maximum: f64) -> f64 {
    let mut cap = maximum;
    if let Some(edge) = g_edge_fps(flight) {
        cap = cap.min(edge * (1.0 - EDGE_SPEED_MARGIN));
    }
    if let Some(over) = flight.overspeed_limit_fps() {
        cap = cap.min(over * OVERSPEED_PLAN_RATIO);
    }
    cap.max(minimum)
}

/// Why an aircraft is recovering.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    /// Past the fast G edge: the loaded G limit is under [`RECOVERY_G`].
    GLimit,
    /// At [`RECOVERY_OVERSPEED_RATIO`] of the overspeed speed or past it.
    Overspeed,
    /// Back inside both edges but not yet under the planned maximum, with
    /// the airbrake still out from the recovery.
    Slowing,
}

impl Reason {
    pub fn label(self) -> &'static str {
        match self {
            Self::GLimit => "past the G edge",
            Self::Overspeed => "near overspeed",
            Self::Slowing => "slowing to the planned maximum",
        }
    }
}

/// A recovery this tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Recovery {
    pub reason: Reason,
    /// The flight model's loaded positive G limit at the current speed.
    pub g_limit: f64,
    /// Airspeed over the overspeed speed, when the aircraft has one here.
    pub overspeed_ratio: Option<f64>,
    /// The aircraft has an airbrake with drag, so the recovery puts it out.
    pub airbrake: bool,
}

/// The aircraft has an airbrake that slows it.
pub fn has_airbrake(flight: &flight::State) -> bool {
    flight.model().configuration().native.drag.airbrake > 0
}

/// Whether the aircraft must recover this tick, and why. `planned_maximum`
/// is its [`safe_maximum`]: a recovery that put the airbrake out keeps
/// flying until the aircraft is under it ([`Reason::Slowing`]), so the
/// airbrake is not flicked in and out at the edge. An aircraft without an
/// airbrake has nothing to remember the recovery by and stops recovering as
/// soon as it is back inside both edges.
pub fn recovery(flight: &flight::State, planned_maximum: f64) -> Option<Recovery> {
    if flight.crashed
        || flight.research.as_ref().is_some_and(|r| r.on_ground)
        || !flight.speed.is_finite()
    {
        return None;
    }
    let g_limit = flight.positive_g_limit_at(flight.speed);
    let overspeed_ratio = flight.overspeed_ratio();
    let airbrake = has_airbrake(flight);
    let reason = if overspeed_ratio.is_some_and(|r| r >= RECOVERY_OVERSPEED_RATIO) {
        Reason::Overspeed
    } else if g_limit < RECOVERY_G
        && matches!(fast_g_edge(flight, RECOVERY_G), Edge::At(edge) if flight.speed >= edge)
    {
        Reason::GLimit
    } else if airbrake && flight.brake_out && flight.speed > planned_maximum {
        Reason::Slowing
    } else {
        return None;
    };
    Some(Recovery {
        reason,
        g_limit,
        overspeed_ratio,
        airbrake,
    })
}

/// A synthetic aircraft with nested rows for the envelope tests: at 12,000
/// ft the 1 G row reaches 1,680 ft/s, the 2 G row 1,404 and the 3 to 6 G
/// rows 1,204. Its loaded elevator share is 40 percent of an empty weight of
/// 10,000 lb, so 15,750 lb of fuel and stores divide the G by 1.63, the
/// replay's B-52: 0.61 G past the 2 G row, 1.23 G inside it.
#[cfg(test)]
pub(crate) fn edge_aircraft() -> tore_formats::aircraft::Aircraft {
    let mut a = crate::flight::integration_tests::profile();
    a.envelopes = (-2..=6)
        .map(|g| tore_formats::aircraft::Envelope {
            g,
            points: match g {
                2 => vec![[200., 0.], [250., 50000.], [1100., 50000.], [1500., 0.]],
                3..=6 => vec![[300., 0.], [350., 50000.], [900., 50000.], [1300., 0.]],
                _ => vec![[200., 0.], [250., 50000.], [1300., 50000.], [1800., 0.]],
            },
        })
        .collect();
    a
}

/// [`edge_aircraft`] at 12,000 ft, level and heading north at `speed`,
/// loaded to the 1.63 divisor, on the legacy adapter or the hybrid one.
#[cfg(test)]
pub(crate) fn edge_state(speed: f64, hybrid: bool) -> flight::State {
    let mut s = flight::State::new(&edge_aircraft(), [0., 12_000., 0.]).unwrap();
    if hybrid {
        s.enable_research(1).unwrap();
    }
    s.fuel = 5_000.;
    s.payload_lbs = 10_750.;
    s.yaw = 0.;
    s.pitch = 0.;
    s.bank = 0.;
    s.speed = speed;
    s.velocity = [0., 0., speed];
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const EDGE: f64 = 1404.;
    const OVERSPEED: f64 = 1680.;

    #[test]
    fn the_fixture_has_the_replays_loaded_limits() {
        let s = edge_state(1000., false);
        assert!((s.positive_g_limit_at(EDGE - 1.) - 2. / 1.63).abs() < 1e-3);
        assert!((s.positive_g_limit_at(EDGE + 1.) - 1. / 1.63).abs() < 1e-3);
        assert!((s.overspeed_limit_fps().unwrap() - OVERSPEED).abs() < 1e-6);
        assert!(has_airbrake(&s));
    }

    #[test]
    fn the_g_edge_is_the_top_of_the_fastest_row_that_keeps_the_g() {
        let legacy = edge_state(1000., false);
        assert_eq!(fast_g_edge(&legacy, EDGE_G), Edge::At(EDGE));
        assert_eq!(g_edge_fps(&legacy), Some(EDGE));
        // 1.9 G loaded needs the 3 to 6 G rows; no row gives 4 G loaded.
        assert_eq!(fast_g_edge(&legacy, 1.9), Edge::At(1204.));
        assert_eq!(fast_g_edge(&legacy, 4.), Edge::Never);
        assert_eq!(fast_g_edge(&legacy, LEVEL_G), Edge::At(EDGE));
        // The hybrid model keeps the 2 G row's G past its top speed (the
        // fast-side hold): only the overspeed speed is an edge.
        let hybrid = edge_state(1000., true);
        assert_eq!(fast_g_edge(&hybrid, EDGE_G), Edge::Holds);
        assert_eq!(g_edge_fps(&hybrid), None);
    }

    #[test]
    fn the_planned_edge_is_read_at_the_rounded_altitude_and_weight() {
        let mut s = edge_state(1000., false);
        for (fuel, altitude) in [
            (5_000., 12_000.),
            (1_000., 12_040.),
            (30_000., 11_960.),
            (5_123., 30_000.),
        ] {
            s.fuel = fuel;
            s.position[1] = altitude;
            let mut rounded = s.clone();
            rounded.position[1] = (altitude / 100.).round() * 100.;
            rounded.fuel = ((fuel + s.payload_lbs) / 500.).ceil() * 500. - s.payload_lbs;
            // Asked twice, the second from the kept answer.
            assert_eq!(
                g_edge_fps(&s),
                g_edge_uncached(&rounded),
                "{fuel} {altitude}"
            );
            assert_eq!(
                g_edge_fps(&s),
                g_edge_uncached(&rounded),
                "{fuel} {altitude}"
            );
        }
        s.enable_research(1).unwrap();
        assert_eq!(g_edge_fps(&s), None);
    }

    #[test]
    fn a_heavier_load_falls_back_to_the_level_flight_edge() {
        // With no row above 2 G and a 1.8 divisor, 2 / 1.8 = 1.11 G: under
        // the 1.2 G margin everywhere, but the aircraft still holds level
        // flight up to the 2 G row's top.
        let mut a = edge_aircraft();
        a.envelopes.retain(|e| e.g <= 2);
        let mut s = flight::State::new(&a, [0., 12_000., 0.]).unwrap();
        s.fuel = 5_000.;
        s.payload_lbs = 15_000.;
        s.speed = 1000.;
        assert_eq!(fast_g_edge(&s, EDGE_G), Edge::Never);
        assert_eq!(g_edge_fps(&s), Some(EDGE));
    }

    #[test]
    fn the_planned_maximum_keeps_its_margins() {
        let legacy = edge_state(1000., false);
        let cap = safe_maximum(&legacy, 400., 1600.);
        assert!(
            (cap - EDGE * (1. - EDGE_SPEED_MARGIN)).abs() < 1e-9,
            "{cap}"
        );
        // On the hybrid adapter the overspeed margin is the cap.
        let hybrid = edge_state(1000., true);
        let cap = safe_maximum(&hybrid, 400., 1700.);
        assert!(
            (cap - OVERSPEED * OVERSPEED_PLAN_RATIO).abs() < 1e-9,
            "{cap}"
        );
        // A slower envelope maximum stands, and the cap never goes under
        // the minimum.
        assert_eq!(safe_maximum(&legacy, 400., 1000.), 1000.);
        assert_eq!(safe_maximum(&legacy, 1390., 1600.), 1390.);
    }

    #[test]
    fn the_ais_speed_limits_carry_the_margins() {
        for hybrid in [false, true] {
            let s = edge_state(1000., hybrid);
            let limits = super::super::mission::speed_limits_of(&s);
            // The legacy adapter keeps its margin under the G edge; the
            // hybrid holds the 2 G row's G past it, so only the overspeed
            // margin binds there.
            if !hybrid {
                assert!(
                    limits.maximum.0 <= EDGE * (1. - EDGE_SPEED_MARGIN) + 1e-9,
                    "{limits:?}"
                );
            }
            assert!(limits.maximum.0 <= OVERSPEED * OVERSPEED_PLAN_RATIO);
            assert!(limits.minimum.0 < limits.maximum.0);
        }
    }

    #[test]
    fn recovery_starts_past_the_g_edge_and_near_overspeed() {
        let planned = EDGE * (1. - EDGE_SPEED_MARGIN);
        // Inside the edge: nothing.
        assert_eq!(recovery(&edge_state(1380., false), planned), None);
        // Past the 2 G row: 0.61 G.
        let r = recovery(&edge_state(EDGE + 10., false), planned).unwrap();
        assert_eq!(r.reason, Reason::GLimit);
        assert!(r.g_limit < 1. && r.airbrake);
        // On the hybrid model the same speed keeps its G: no recovery.
        assert_eq!(recovery(&edge_state(EDGE + 10., true), planned), None);
        // Near overspeed on either model.
        for hybrid in [false, true] {
            let r = recovery(&edge_state(OVERSPEED * 0.985, hybrid), planned).unwrap();
            assert_eq!(r.reason, Reason::Overspeed);
            assert!((r.overspeed_ratio.unwrap() - 0.985).abs() < 1e-9);
        }
        // The slow side of the envelope is not a recovery: with a 2.2
        // divisor the 2 G row gives 0.91 G at 220 ft/s, and slowing would
        // not help.
        let mut slow = edge_state(220., false);
        slow.payload_lbs = 25_000.;
        assert!(slow.positive_g_limit_at(slow.speed) < 1.);
        assert_eq!(recovery(&slow, planned), None);
    }

    #[test]
    fn a_recovery_with_its_airbrake_out_slows_to_the_planned_maximum() {
        let planned = EDGE * (1. - EDGE_SPEED_MARGIN);
        let mut s = edge_state(1390., false);
        assert_eq!(recovery(&s, planned), None);
        s.brake_out = true;
        assert_eq!(recovery(&s, planned).unwrap().reason, Reason::Slowing);
        s.speed = planned - 1.;
        assert_eq!(recovery(&s, planned), None);
        // Without an airbrake there is nothing to hold it by.
        let mut plain = edge_aircraft();
        plain.fields.get_mut("airBrakesDrag").unwrap().value = "0".into();
        let mut s = flight::State::new(&plain, [0., 12_000., 0.]).unwrap();
        s.fuel = 5_000.;
        s.payload_lbs = 10_750.;
        s.speed = 1390.;
        s.brake_out = true;
        assert!(!has_airbrake(&s));
        assert_eq!(recovery(&s, planned), None);
        s.speed = EDGE + 10.;
        let r = recovery(&s, planned).unwrap();
        assert_eq!(r.reason, Reason::GLimit);
        assert!(!r.airbrake);
    }

    #[test]
    fn no_recovery_on_the_ground_or_after_a_crash() {
        let planned = EDGE * (1. - EDGE_SPEED_MARGIN);
        let mut s = edge_state(EDGE + 10., false);
        s.crashed = true;
        assert_eq!(recovery(&s, planned), None);
    }
}
