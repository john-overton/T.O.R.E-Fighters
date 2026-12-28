//! Headless takeoff and landing sequences on a synthetic flat runway, flown
//! by the F/A-18D model with synthetic record values.
use super::tests::{object, setup, synthetic_profile};
use super::*;
use crate::ai::airfield::{self, GroundStart, LandingOrder, LandingReason, Phase, RunwayView};
use crate::ai::targeting::Side;
use crate::ai::wing::{Formation, ReceiverOutcome, RejectReason, WingRequest};
use crate::airport::ApproachEnd;

const AIRPORT: u32 = 7;
const HUMAN: u32 = 10;

fn runway() -> RunwayView {
    RunwayView {
        airport: AIRPORT,
        object: 70,
        center: [0., 0., 0.],
        heading: 0.,
        length_ft: 8000.,
        elevation_ft: 0.,
        anchors: None,
    }
}

/// Landable within the runway rectangle, flat terrain elsewhere.
fn surface(x: f64, z: f64) -> Surface {
    if x.abs() <= 100. && z.abs() <= 4000. {
        Surface::runway(0.)
    } else {
        Surface::terrain(0.)
    }
}

fn hornet(id: u32, member: u8, position: [f64; 3], yaw: f64) -> AiActor {
    let mut setup = setup(id, 1, member, position, yaw);
    let mut flight = flight::State::new(&synthetic_profile(AircraftId::F18), position).unwrap();
    assert!(matches!(
        flight.model(),
        crate::models::AircraftModel::F18(_)
    ));
    flight.yaw = yaw;
    flight.velocity = crate::attitude::Basis::new(yaw, 0., 0.)
        .forward
        .map(|v| v * flight.speed);
    setup.flight = flight;
    setup.home_airport = None;
    AiActor::new(setup).unwrap()
}

fn parked(id: u32, order: u8, position: [f64; 3]) -> AiActor {
    let mut actor = hornet(id, order, position, 0.);
    actor.flight_mut().enable_research(id as i32).unwrap();
    actor.flight_mut().start_on_runway(position, 0.).unwrap();
    actor.start_on_ground(GroundStart {
        runway: runway(),
        end: ApproachEnd::Near,
        order,
    });
    actor
}

fn world(mission: &AiMission, extra: Option<WorldObject>) -> Vec<WorldObject> {
    mission
        .actors()
        .iter()
        .map(|a| {
            let mut o = object(a, 1);
            o.on_ground = a.flight().research.as_ref().is_some_and(|r| r.on_ground);
            o
        })
        .chain(extra)
        .collect()
}

fn step(mission: &mut AiMission, extra: Option<WorldObject>) -> MissionOutput {
    let world = world(mission, extra);
    mission
        .step_with_surface(&world, &|x, z| surface(x, z).height, &surface, TimeOfDay(0))
        .unwrap()
}

/// A scripted human leader: parked until `release_s`, then a takeoff roll
/// at 8 ft/s^2 with liftoff at 250 ft/s and a 20 ft/s climb.
fn human(template: &AiActor, t: f64, release_s: f64) -> WorldObject {
    let mut o = object(template, 1);
    o.id = HUMAN;
    o.human_controlled = true;
    let rolling = (t - release_s).max(0.);
    let speed = (8. * rolling).min(400.);
    let liftoff = 250. / 8.;
    let along = if rolling < liftoff {
        4. * rolling * rolling
    } else {
        4. * liftoff * liftoff + 250. * (rolling - liftoff) + 0.5 * 8. * (rolling - liftoff).powi(2)
    };
    let climb = (rolling - liftoff).max(0.) * 20.;
    o.position = [0., climb, -3000. + along];
    o.velocity = [0., if climb > 0. { 20. } else { 0. }, speed];
    o.speed = ScalarSpeed(speed);
    o.heading_deg = 0.;
    o.on_ground = climb <= 0.;
    o
}

fn crashed(mission: &AiMission) -> bool {
    mission.actors().iter().any(|a| a.flight().crashed)
}

fn on_ground(actor: &AiActor) -> bool {
    actor
        .flight()
        .research
        .as_ref()
        .is_some_and(|r| r.on_ground)
}

#[test]
fn ground_started_wingmen_wait_for_the_human_leader_then_depart_in_order() {
    let mut mission = AiMission::new();
    mission.push(parked(1, 1, [40., 0., -3250.]));
    mission.push(parked(2, 2, [-40., 0., -3500.]));
    mission.set_external_leader(Side(1), 0, HUMAN);
    mission.start_in_formation();
    let starts: Vec<_> = mission
        .actors()
        .iter()
        .map(|a| a.flight().position)
        .collect();
    let template = hornet(99, 0, [0.; 3], 0.);
    let release_s = 30.;
    let mut roll_start = [None::<u64>; 2];
    let mut liftoff = [None::<u64>; 2];
    let mut completed = [None::<u64>; 2];
    // Bug out is ignored on the ground.
    assert_eq!(
        mission
            .order(2, land(LandingReason::BugOut))
            .unwrap()
            .unwrap(),
        ReceiverOutcome::Rejected(RejectReason::OnAirfield)
    );
    for tick in 0..(240 * 120) {
        let t = tick as f64 / 120.;
        let out = step(&mut mission, Some(human(&template, t, release_s)));
        assert!(!crashed(&mission), "crash at {t:.1}s");
        for (i, actor) in mission.actors().iter().enumerate() {
            if t < release_s {
                // The leader is parked: wingmen hold their spots.
                let moved = distance(actor.flight().position, starts[i]);
                assert!(moved < 1., "wingman {i} moved {moved} ft at {t:.1}s");
                assert_eq!(actor.activity(), Activity::Waiting);
            }
            trace(tick, actor);
            if roll_start[i].is_none() && actor.airfield_phase() == Some(Phase::TakeoffRoll) {
                roll_start[i] = Some(tick);
            }
            if liftoff[i].is_none() && !on_ground(actor) {
                liftoff[i] = Some(tick);
            }
            if completed[i].is_none() && liftoff[i].is_some() && actor.airfield_phase().is_none() {
                completed[i] = Some(tick);
            }
        }
        assert!(out.activities.len() >= 2);
    }
    let [r1, r2] = roll_start.map(|t| t.expect("each wingman started its roll"));
    let [l1, l2] = liftoff.map(|t| t.expect("each wingman lifted off"));
    assert!(
        completed.iter().all(Option::is_some),
        "each wingman finished its climb-out"
    );
    // One at a time, leader first: wingman 1 waits for the human leader to
    // be airborne, wingman 2 for the runway to be free again.
    let human_airborne = (release_s + 250. / 8.) * 120.;
    assert!(r1 as f64 > human_airborne, "wingman 1 rolled too early");
    assert!(r2 > l1, "wingman 2 rolled before wingman 1 was airborne");
    assert!(l2 > l1);
    for actor in mission.actors() {
        let f = actor.flight();
        assert!(
            f.position[1] > 1000.,
            "{} too low: {:?}",
            actor.id(),
            f.position
        );
        assert!(f.gear < 0.01 && f.flaps < 0.01, "gear and flaps up");
        assert!(
            matches!(actor.activity(), Activity::Formation | Activity::Rejoining),
            "{:?}",
            actor.activity()
        );
    }
}

fn trace(tick: u64, actor: &AiActor) {
    if std::env::var("TRACE").is_ok() && tick.is_multiple_of(240) {
        let f = actor.flight();
        eprintln!(
            "t{:.0} {} {:?} {:?} {:?} pos [{:.0} {:.0} {:.0}] v{:.0} vy{:.1} hdg{:.1} pitch{:.1} bank{:.1} gear{:.1} flaps{:.1} thr{:.2}",
            tick as f64 / 120.,
            actor.id(),
            actor.airfield_phase(),
            actor.airfield().and_then(|s| s.pattern()).map(|p| p.leg),
            actor.activity(),
            f.position[0],
            f.position[1],
            f.position[2],
            f.speed,
            f.velocity[1],
            f.yaw.to_degrees(),
            f.pitch.to_degrees(),
            f.bank.to_degrees(),
            f.gear,
            f.flaps,
            f.throttle
        );
    }
}

/// Run until the actor parks, returning the tick, or panic after `limit_s`.
fn fly_until_parked(mission: &mut AiMission, id: u32, limit_s: u64) -> u64 {
    for tick in 0..limit_s * 120 {
        step(mission, None);
        let actor = mission.actor(id).unwrap();
        trace(tick, actor);
        assert!(
            !actor.flight().crashed,
            "crashed at {:.1}s",
            tick as f64 / 120.
        );
        if actor.airfield_phase() == Some(Phase::Parked) {
            return tick;
        }
    }
    let actor = mission.actor(id).unwrap();
    panic!(
        "not parked after {limit_s}s: {:?} at {:?}",
        actor.airfield_phase(),
        actor.flight().position
    );
}

fn assert_parked_on_runway(actor: &AiActor) {
    let f = actor.flight();
    assert!(on_ground(actor), "on the ground");
    assert!(f.speed < 1., "stopped: {}", f.speed);
    assert!(
        surface(f.position[0], f.position[2]).landable,
        "on the runway: {:?}",
        f.position
    );
    assert!(f.gear > 0.99);
    assert_eq!(actor.activity(), Activity::Landed);
}

fn land(reason: LandingReason) -> WingRequest {
    WingRequest::Land(LandingOrder {
        runway: runway(),
        reason,
    })
}

#[test]
fn an_airborne_wingman_ordered_to_land_flies_the_approach_and_parks() {
    let mut mission = AiMission::new();
    // Legacy flight model, 15 nm south and 90 degrees off the final course.
    mission.push(hornet(
        1,
        1,
        [30_000., 6_000., -90_000.],
        -std::f64::consts::FRAC_PI_2,
    ));
    assert!(mission.actor(1).unwrap().flight().research.is_none());
    let outcome = mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    assert_eq!(outcome, ReceiverOutcome::AppliedNoMotion);
    step(&mut mission, None);
    let actor = mission.actor(1).unwrap();
    // The legacy actor switched to the researched model in flight, airborne.
    let research = actor.flight().research.as_ref().expect("researched model");
    assert!(!research.on_ground && !actor.flight().crashed);
    assert!(actor.flight().position[1] > 5_900.);
    assert_eq!(actor.airfield_phase(), Some(Phase::Inbound));
    fly_until_parked(&mut mission, 1, 1500);
    let actor = mission.actor(1).unwrap();
    assert_parked_on_runway(actor);
    // Touchdown and rollout toward the far end of the chosen runway end.
    assert!(actor.flight().position[2] > 0.);
    // Parked aircraft stay parked and refuse orders, with their engines
    // shut down (slice HF1, John 2026-10-13).
    for _ in 0..600 {
        step(&mut mission, None);
    }
    assert_parked_on_runway(mission.actor(1).unwrap());
    assert!(!mission.actor(1).unwrap().flight().engine, "engines off");
    assert_eq!(
        mission
            .order(1, WingRequest::FormationSelection(Formation::Echelon))
            .unwrap()
            .unwrap(),
        ReceiverOutcome::Rejected(RejectReason::Landed)
    );
}

#[test]
fn player_landing_priority_holds_ai_at_marshal_until_cleared() {
    let mut mission = AiMission::new();
    mission.push(hornet(1, 1, [0., 4_000., -100_000.], 0.));
    mission.set_priority_landing(HUMAN, Some(AIRPORT));
    mission.set_priority_landing(HUMAN, Some(AIRPORT));
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    let mut marshal_since = None;
    for tick in 0..600 * 120 {
        step(&mut mission, None);
        let actor = mission.actor(1).unwrap();
        trace(tick, actor);
        assert!(!actor.flight().crashed);
        assert_ne!(
            actor.airfield_phase(),
            Some(Phase::Final),
            "final while held"
        );
        if actor.airfield_phase() == Some(Phase::Marshal) {
            let since = *marshal_since.get_or_insert(tick);
            assert_eq!(actor.activity(), Activity::HoldingMarshal);
            if tick - since > 120 * 120 {
                break;
            }
            if tick - since > 60 * 120 {
                // Holding in the marshal square at 6000 ft plus 1000 ft for
                // wing position 1.
                let f = actor.flight();
                let off = f.position[0].hypot(f.position[2] + 2_000.);
                assert!(off < 90_000., "{off} ft from the landing point");
                assert!((f.position[1] - 7_000.).abs() < 1_000., "{:?}", f.position);
            }
        }
    }
    assert!(marshal_since.is_some(), "never reached marshal");
    mission.set_priority_landing(HUMAN, None);
    fly_until_parked(&mut mission, 1, 1500);
    assert_parked_on_runway(mission.actor(1).unwrap());
}

#[test]
fn every_human_holds_its_own_landing_priority() {
    const OTHER: u32 = HUMAN + 1;
    let mut mission = AiMission::new();
    mission.push(hornet(1, 1, [0., 4_000., -100_000.], 0.));
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    let free = |mission: &mut AiMission| {
        step(mission, None);
        mission.actor(1).unwrap().trace().clearance.runway_free
    };
    // The sequence, and with it the runway gate, starts once the landing
    // order is running.
    for _ in 0..600 {
        if mission.actor(1).unwrap().airfield().is_some() {
            break;
        }
        step(&mut mission, None);
    }
    assert!(mission.actor(1).unwrap().airfield().is_some());
    assert!(free(&mut mission), "nobody holds priority");
    mission.set_priority_landing(HUMAN, Some(AIRPORT));
    mission.set_priority_landing(OTHER, Some(AIRPORT));
    assert!(!free(&mut mission), "two humans hold it");
    mission.set_priority_landing(HUMAN, None);
    assert!(!free(&mut mission), "the other human still holds it");
    assert_eq!(mission.priority_landing(HUMAN), None);
    assert_eq!(mission.priority_landing(OTHER), Some(AIRPORT));
    mission.set_priority_landing(OTHER, None);
    assert!(free(&mut mission), "both released");
}

#[test]
fn a_bugged_out_wingman_leaves_the_wing_ignores_orders_and_lands() {
    let mut mission = AiMission::new();
    mission.push(hornet(1, 1, [0., 8_000., -120_000.], 0.));
    mission.set_external_leader(Side(1), 0, HUMAN);
    mission.start_in_formation();
    let lead = |mission: &AiMission, t: f64| {
        let mut o = object(mission.actor(1).unwrap(), 1);
        o.id = HUMAN;
        o.human_controlled = true;
        o.position = [0., 8_000., -119_000. - 700. * t];
        o.velocity = [0., 0., -700.];
        o.heading_deg = 180.;
        o
    };
    for tick in 0..10 * 120 {
        let leader = lead(&mission, tick as f64 / 120.);
        step(&mut mission, Some(leader));
    }
    assert!(
        mission
            .order(1, land(LandingReason::BugOut))
            .unwrap()
            .is_ok()
    );
    let actor = mission.actor(1).unwrap();
    assert!(actor.bugged_out());
    assert_eq!(actor.landing_order().unwrap().reason, LandingReason::BugOut);
    for request in [
        WingRequest::FormationSelection(Formation::Echelon),
        WingRequest::TargetAssignment(crate::ai::wing::TargetOrder::HoldFire),
        land(LandingReason::Ordered),
    ] {
        assert_eq!(
            mission.order(1, request).unwrap().unwrap(),
            ReceiverOutcome::Rejected(RejectReason::BuggedOut)
        );
    }
    let start = 10 * 120;
    for tick in start..start + 60 * 120 {
        let leader = lead(&mission, tick as f64 / 120.);
        step(&mut mission, Some(leader));
        let actor = mission.actor(1).unwrap();
        assert!(!matches!(
            actor.activity(),
            Activity::Formation | Activity::Rejoining
        ));
    }
    let actor = mission.actor(1).unwrap();
    assert!(actor.bugged_out());
    assert!(
        actor.flight().position[2] > -110_000.,
        "heading home, not following the leader south: {:?}",
        actor.flight().position
    );
    fly_until_parked(&mut mission, 1, 1500);
    assert_parked_on_runway(mission.actor(1).unwrap());
    assert!(mission.actor(1).unwrap().bugged_out());
}

#[test]
fn bingo_fuel_with_a_home_runway_lands_there() {
    let mut mission = AiMission::new();
    let mut actor = hornet(1, 0, [20_000., 9_000., 60_000.], std::f64::consts::PI);
    actor.set_home_runway(Some(runway()));
    // Endurance well under time-to-home plus five minutes: bingo.
    actor.set_internal_fuel(300.);
    mission.push(actor);
    step(&mut mission, None);
    assert_eq!(
        mission.actor(1).unwrap().landing_order().map(|o| o.reason),
        Some(LandingReason::Fuel)
    );
    fly_until_parked(&mut mission, 1, 1500);
    let actor = mission.actor(1).unwrap();
    assert_parked_on_runway(actor);
    // Arriving from the north with no wind, it lands toward the south.
    assert!(
        actor.flight().position[2] < 0.,
        "{:?}",
        actor.flight().position
    );
}

#[test]
fn ai_wingmen_join_their_leaders_landing_and_wait_their_turn() {
    let mut mission = AiMission::new();
    mission.push(hornet(1, 0, [0., 6_000., -110_000.], 0.));
    mission.push(hornet(2, 1, [-600., 6_000., -110_600.], 0.));
    mission.start_in_formation();
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    let mut joined = None;
    let mut wingman_final = None;
    let mut leader_rolled_out = None;
    for tick in 0..1_200 * 120 {
        step(&mut mission, None);
        assert!(!crashed(&mission), "crash at {:.0}s", tick as f64 / 120.);
        let (leader, wingman) = (mission.actor(1).unwrap(), mission.actor(2).unwrap());
        trace(tick, leader);
        trace(tick, wingman);
        if joined.is_none() && wingman.landing_order().is_some() {
            assert_eq!(
                wingman.landing_order().unwrap().reason,
                LandingReason::JoinLeader
            );
            joined = Some(tick);
        }
        if leader_rolled_out.is_none()
            && matches!(
                leader.airfield_phase(),
                Some(Phase::TaxiClear | Phase::Parked)
            )
        {
            leader_rolled_out = Some(tick);
        }
        if wingman_final.is_none() && wingman.airfield_phase() == Some(Phase::Rollout) {
            wingman_final = Some(tick);
        }
        if leader.airfield_phase() == Some(Phase::Parked)
            && wingman.airfield_phase() == Some(Phase::Parked)
        {
            break;
        }
    }
    assert!(joined.is_some(), "wingman never joined the landing");
    // One aircraft on the runway at a time: the wingman, spaced behind the
    // leader in the traffic pattern (2026-12-27), touches down after the
    // leader's rollout.
    assert!(wingman_final.unwrap() >= leader_rolled_out.unwrap());
    let (leader, wingman) = (mission.actor(1).unwrap(), mission.actor(2).unwrap());
    assert_parked_on_runway(leader);
    assert_parked_on_runway(wingman);
    assert!(distance(leader.flight().position, wingman.flight().position) > 100.);
}

#[test]
fn a_wingman_stops_following_a_destroyed_leader_down() {
    // Battery finding (2026-09-28): an enemy wingman joined its damaged
    // leader's landing and kept landing after the leader ejected. Wing abort
    // applies when the leader is neither landing nor on the ground.
    let mut mission = AiMission::new();
    mission.push(hornet(1, 0, [0., 6_000., -110_000.], 0.));
    mission.push(hornet(2, 1, [-600., 6_000., -110_600.], 0.));
    mission.start_in_formation();
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    let mut joined = false;
    for _ in 0..600 * 120 {
        step(&mut mission, None);
        let wingman = mission.actor(2).unwrap();
        if wingman.airfield_phase().is_some()
            && wingman.landing_order().map(|o| o.reason) == Some(LandingReason::JoinLeader)
        {
            joined = true;
            break;
        }
    }
    assert!(joined, "the wingman never joined the leader's landing");
    mission.actor_mut(1).unwrap().set_alive(false);
    step(&mut mission, None);
    let wingman = mission.actor(2).unwrap();
    // It now leads the wing (lead succession), and a leader counts as
    // landing for itself, so the succession itself stops the join (the bug
    // bash's rule of 2026-09-29, kept under multiplayer's succession).
    assert!(wingman.identity().is_leader());
    assert!(
        wingman.landing_order().is_none(),
        "still joining a dead leader"
    );
    assert!(wingman.airfield_phase().is_none());
}

#[test]
fn the_next_wingman_leads_when_the_leader_is_lost() {
    // Lead succession (John, 2026-09-28; it replaces the bug bash's
    // renumbering at his decision of 2026-09-29): every aircraft keeps its
    // member number, the lowest-numbered living member takes the lead, and
    // the flight re-forms behind it in member order.
    let mut mission = AiMission::new();
    mission.push(hornet(1, 0, [0., 6_000., 0.], 0.));
    mission.push(hornet(2, 1, [-600., 6_000., -600.], 0.));
    mission.push(hornet(3, 2, [600., 6_000., -600.], 0.));
    mission.start_in_formation();
    step(&mut mission, None);
    let side = mission.actor(1).unwrap().identity().side;
    let wing = mission.actor(1).unwrap().identity().wing;
    assert_eq!(mission.wing_leader(side, wing), Some(1));
    mission.actor_mut(1).unwrap().set_alive(false);
    step(&mut mission, None);
    let member = |mission: &AiMission, id| mission.actor(id).unwrap().identity().member;
    assert_eq!(
        (
            member(&mission, 1),
            member(&mission, 2),
            member(&mission, 3)
        ),
        (0, 1, 2),
        "numbers never change"
    );
    assert_eq!(mission.wing_leader(side, wing), Some(2));
    assert!(mission.actor(2).unwrap().identity().is_leader());
    assert!(!mission.actor(3).unwrap().identity().is_leader());
    assert_eq!(
        mission.actor(3).unwrap().wing_slot(),
        1,
        "the flight re-forms"
    );
    // The survivor keeps leading when a later wingman is lost.
    mission.actor_mut(3).unwrap().set_alive(false);
    step(&mut mission, None);
    assert_eq!(mission.wing_leader(side, wing), Some(2));
}

#[test]
fn a_hybrid_aircraft_may_always_ask_for_1_g_inside_its_1_g_envelope() {
    // Before 2026-09-29 a loaded aircraft slowing on final was held to
    // 1 G divided by its loading and sank into the ground short of the runway.
    let mut actor = hornet(1, 0, [0., 1_000., 0.], 0.);
    actor.flight_mut().enable_research(1).unwrap();
    let config = actor.flight().model().configuration().clone();
    let one_g = config
        .aerodynamics
        .envelopes
        .iter()
        .find(|e| e.g == 1)
        .and_then(|e| e.speeds(1_000.))
        .unwrap();
    let mut checked = 0;
    let mut speed = one_g.0;
    while speed <= one_g.1 {
        actor.flight_mut().speed = speed;
        let (positive, _) = actor.g_limits();
        assert!(positive >= 1.0, "{positive:.2} G at {speed:.0} ft/s");
        checked += 1;
        speed += 10.;
    }
    assert!(checked > 5);
    // The approach floor keeps the fitted lift margin in hand, flaps down.
    let floor = actor.approach_minimum_fps();
    assert!(floor > one_g.0 * 0.75, "{floor:.0}");
    actor.flight_mut().flaps = 1.0;
    actor.flight_mut().speed = floor;
    assert!(actor.g_limits().0 >= APPROACH_G_MARGIN - 1e-9);
}

#[test]
fn ai_speed_limits_stay_where_the_loaded_aircraft_can_hold_1_g() {
    // 2026-09-29, after the weight-scaled stall speeds: finals built on the
    // 0 G row's slow edge sank, and full power near the top speed left a
    // loaded legacy-model fighter under 1 G.
    for research in [false, true] {
        let mut actor = hornet(1, 0, [0., 5_000., 0.], 0.);
        if research {
            actor.flight_mut().enable_research(1).unwrap();
        }
        let limits = actor.speed_limits();
        let level = actor
            .flight()
            .minimum_level_speed(5_000., actor.flight().flaps);
        assert!(
            limits.minimum.0 >= level - 1e-9,
            "{research}: {limits:?} {level}"
        );
        let config = actor.flight().model().configuration().clone();
        let load = 1.0
            + (actor.flight().fuel + actor.flight().payload_lbs) / config.mass.empty_lbs
                * config.aerodynamics.loaded_elevator_percent
                / 100.0;
        let top = limits.maximum.0;
        assert!(
            config.aerodynamics.envelopes.iter().any(|e| {
                f64::from(e.g) / load >= TOP_SPEED_G_MARGIN
                    && e.speeds(5_000.)
                        .is_some_and(|(low, high)| top >= low && top <= high)
            }),
            "{research}: no row with the G margin at {top}"
        );
    }
}

#[test]
fn a_wing_returns_to_base_once_no_hostile_aircraft_remains() {
    // John, 2026-09-29: mission return to base.
    let mut mission = AiMission::new();
    let mut leader = hornet(1, 0, [0., 6_000., -60_000.], 0.);
    leader.set_home_runway(Some(runway()));
    mission.push(leader);
    let mut lone = hornet(2, 0, [0., 6_000., 60_000.], 0.);
    lone.identity.wing = 2;
    mission.push(lone);
    let mut hostile = object(mission.actor(1).unwrap(), 2);
    hostile.id = 50;
    hostile.position = [0., 6_000., 200_000.];
    for _ in 0..240 {
        step(&mut mission, Some(hostile.clone()));
    }
    assert_eq!(mission.actor(1).unwrap().landing_order(), None);
    assert!(!mission.actor(2).unwrap().controller.mission_complete());
    hostile.alive = false;
    hostile.destroyed = true;
    step(&mut mission, Some(hostile));
    assert_eq!(
        mission.actor(1).unwrap().landing_order().map(|o| o.reason),
        Some(LandingReason::Ordered)
    );
    assert!(
        mission.actor(2).unwrap().controller.mission_complete(),
        "without a runway it flies home and holds"
    );
}

#[test]
fn aircraft_meeting_head_on_both_turn_right_and_pass_clear() {
    // John, 2026-09-29: traffic avoidance outside formation.
    let mut mission = AiMission::new();
    mission.push(hornet(1, 0, [0., 6_000., -6_000.], 0.));
    let mut other = hornet(2, 0, [0., 6_000., 6_000.], std::f64::consts::PI);
    other.identity.wing = 2;
    mission.push(other);
    let held = |mission: &AiMission, id| mission.actor(id).unwrap().avoiding_heading_deg();
    let speed = mission.actor(1).unwrap().flight().speed;
    // Outside the look-ahead nothing changes.
    step(&mut mission, None);
    assert_eq!(held(&mission, 1), None, "closing at {:.0} ft/s", 2. * speed);
    let mut started = false;
    for _ in 0..10 * 120 {
        step(&mut mission, None);
        if held(&mission, 1).is_some() {
            started = true;
            break;
        }
    }
    assert!(started);
    assert_eq!(held(&mission, 1).map(f64::round), Some(AVOID_TURN_DEG));
    assert_eq!(
        held(&mission, 2).map(f64::round),
        Some(180. + AVOID_TURN_DEG)
    );
    let mut closest = f64::INFINITY;
    let mut cleared = None;
    for tick in 0..20 * 120 {
        step(&mut mission, None);
        let (a, b) = (mission.actor(1).unwrap(), mission.actor(2).unwrap());
        let d: f64 = (0..3)
            .map(|i| (a.flight().position[i] - b.flight().position[i]).powi(2))
            .sum::<f64>()
            .sqrt();
        closest = closest.min(d);
        if cleared.is_none() && held(&mission, 1).is_none() {
            cleared = Some(tick);
        }
        // The held heading never flaps to the other side.
        if let Some(h) = held(&mission, 1) {
            assert_eq!(h.round(), AVOID_TURN_DEG);
        }
    }
    assert!(closest > AVOID_SEPARATION_FT, "closest {closest:.0} ft");
    assert!(cleared.is_some(), "the avoidance ends once clear");
}

#[test]
fn a_new_conflict_after_the_first_has_cleared_turns_away_from_the_new_aircraft() {
    // B4 (2026-10-06): two flightmates that both turned right for one
    // head-on aircraft held that heading against each other for half a
    // minute and collided, because a held heading was renewed by any
    // conflict. The heading belongs to the aircraft that set it; once that
    // one is clear, a conflict with another sets a new heading, away from it.
    let mut mission = AiMission::new();
    mission.push(hornet(1, 0, [0., 6_000., -6_000.], 0.));
    let speed = mission.actor(1).unwrap().flight().speed;
    let held = |mission: &AiMission| mission.actor(1).unwrap().avoiding_heading_deg();
    // A head-on aircraft: the AI turns right.
    let mut started = false;
    for tick in 0..10 * 120 {
        let t = tick as f64 / 120.;
        let template = mission.actor(1).unwrap();
        let mut o = object(template, 1);
        o.id = 20;
        o.human_controlled = true;
        o.position = [0., 6_000., 6_000. - speed * t];
        o.velocity = [0., 0., -speed];
        o.heading_deg = 180.;
        step_with(&mut mission, &[o]);
        if held(&mission).is_some() {
            started = true;
            break;
        }
    }
    assert!(started);
    assert_eq!(held(&mission).map(f64::round), Some(AVOID_TURN_DEG));
    // That aircraft is gone; another closes from the right, the side the AI
    // is turning to.
    let template = mission.actor(1).unwrap();
    let (position, velocity, yaw) = (
        template.flight().position,
        template.flight().velocity,
        template.flight().yaw.to_degrees(),
    );
    let mut o = object(template, 1);
    o.id = 21;
    o.human_controlled = true;
    let right = [yaw.to_radians().cos(), 0., -yaw.to_radians().sin()];
    o.position = std::array::from_fn(|i| position[i] + 250. * right[i]);
    o.velocity = std::array::from_fn(|i| velocity[i] - 80. * right[i]);
    step_with(&mut mission, &[o]);
    let heading = held(&mission).expect("still avoiding");
    let away = (yaw - AVOID_TURN_DEG).rem_euclid(360.);
    let off = ((heading - away + 180.).rem_euclid(360.) - 180.).abs();
    assert!(
        off < 2.,
        "held {heading:.1}, want {away:.1} (away from the new aircraft)"
    );
}

#[test]
fn traffic_avoidance_sees_every_human_flown_aircraft() {
    // The bug bash's traffic avoidance (John, 2026-09-29) with several human
    // pilots: every human-flown aircraft is traffic. The first human flies
    // well clear; the second meets the AI aircraft head-on and is avoided as
    // an AI aircraft would be.
    let mut mission = AiMission::new();
    mission.push(hornet(1, 0, [0., 6_000., -6_000.], 0.));
    let speed = mission.actor(1).unwrap().flight().speed;
    let mut started = None;
    for tick in 0..10 * 120 {
        let t = tick as f64 / 120.;
        let mut world = world(&mission, None);
        let template = mission.actor(1).unwrap();
        for (id, x, z, direction) in [(20, 50_000., -6_000., 1.), (21, 0., 6_000., -1.)] {
            let mut o = object(template, 1);
            o.id = id;
            o.human_controlled = true;
            o.position = [x, 6_000., z + direction * speed * t];
            o.velocity = [0., 0., direction * speed];
            o.heading_deg = if direction > 0. { 0. } else { 180. };
            world.push(o);
        }
        mission
            .step_with_surface(&world, &|x, z| surface(x, z).height, &surface, TimeOfDay(0))
            .unwrap();
        if let Some(heading) = mission.actor(1).unwrap().avoiding_heading_deg() {
            started = Some(heading);
            break;
        }
    }
    assert_eq!(started.map(f64::round), Some(AVOID_TURN_DEG));
}

#[test]
fn a_side_still_taking_off_does_not_return_to_base() {
    let mut mission = AiMission::new();
    let mut airborne = hornet(1, 0, [0., 6_000., -60_000.], 0.);
    airborne.set_home_runway(Some(runway()));
    airborne.identity.wing = 2;
    mission.push(airborne);
    mission.push(parked(2, 1, [40., 0., -3250.]));
    let mut hostile = object(mission.actor(1).unwrap(), 2);
    hostile.id = 50;
    hostile.position = [0., 6_000., 200_000.];
    step(&mut mission, Some(hostile.clone()));
    hostile.alive = false;
    hostile.destroyed = true;
    for _ in 0..120 {
        step(&mut mission, Some(hostile.clone()));
    }
    assert_eq!(mission.actor(1).unwrap().landing_order(), None);
}

#[test]
fn a_mission_without_hostile_aircraft_never_returns_to_base() {
    let mut mission = AiMission::new();
    let mut leader = hornet(1, 0, [0., 6_000., -60_000.], 0.);
    leader.set_home_runway(Some(runway()));
    mission.push(leader);
    for _ in 0..120 {
        step(&mut mission, None);
    }
    assert_eq!(mission.actor(1).unwrap().landing_order(), None);
}

#[test]
fn a_formation_order_cancels_an_ordered_landing_in_the_early_approach() {
    let mut mission = AiMission::new();
    mission.push(hornet(1, 1, [0., 6_000., -110_000.], 0.));
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    for _ in 0..120 {
        step(&mut mission, None);
    }
    assert_eq!(
        mission.actor(1).unwrap().airfield_phase(),
        Some(Phase::Inbound)
    );
    mission
        .order(1, WingRequest::FormationSelection(Formation::Echelon))
        .unwrap()
        .unwrap();
    let actor = mission.actor(1).unwrap();
    assert!(actor.landing_order().is_none() && actor.airfield_phase().is_none());
    step(&mut mission, None);
    assert!(mission.actor(1).unwrap().airfield_phase().is_none());
}

/// A synthetic airport layout in the retail anchor roles: parking to the
/// east, a parallel taxiway, the takeoff spot near the south threshold and a
/// taxi-back route from the rollout end.
fn anchored_runway() -> RunwayView {
    let at = |x: f64, z: f64| [x, 0., z];
    RunwayView {
        anchors: Some(airfield::AirfieldAnchors {
            taxi_out: [
                at(1_200., -1_000.),
                at(600., -1_000.),
                at(600., -4_100.),
                at(0., -4_070.),
            ],
            takeoff_spot: at(0., -3_700.),
            takeoff_heading: 0.,
            landing_point: at(0., -2_000.),
            landing_heading: 0.,
            taxi_in: [
                at(0., 1_000.),
                at(600., 1_300.),
                at(600., 0.),
                at(1_200., -500.),
            ],
            parking: std::array::from_fn(|k| at(1_500., -2_000. + 250. * k as f64)),
            parking_heading: std::f64::consts::FRAC_PI_2,
        }),
        ..runway()
    }
}

#[test]
fn anchored_airport_wingmen_taxi_out_from_parking_and_depart_in_order() {
    let runway = anchored_runway();
    let anchors = runway.anchors.unwrap();
    let mut mission = AiMission::new();
    for (id, order) in [(1, 1u8), (2, 2u8)] {
        let slot = anchors.parking[usize::from(order - 1)];
        let mut actor = hornet(id, order, slot, anchors.parking_heading);
        actor.flight_mut().enable_research(id as i32).unwrap();
        actor
            .flight_mut()
            .start_on_runway(slot, anchors.parking_heading)
            .unwrap();
        actor.start_on_ground(GroundStart {
            runway,
            end: ApproachEnd::Near,
            order,
        });
        mission.push(actor);
    }
    mission.set_external_leader(Side(1), 0, HUMAN);
    mission.start_in_formation();
    let template = hornet(99, 0, [0.; 3], 0.);
    // The scripted human sits on the takeoff spot, 700 ft further on than
    // the fallback test's spot.
    let human_at = |t: f64| {
        let mut o = human(&template, t, 30.);
        o.position[2] -= 700.;
        o
    };
    let mut liftoff = [None::<u64>; 2];
    let mut left_parking = [None::<u64>; 2];
    let mut taxi_legs = [0usize; 2];
    for tick in 0..(400 * 120) {
        let t = tick as f64 / 120.;
        step(&mut mission, Some(human_at(t)));
        assert!(!crashed(&mission), "crash at {t:.1}s");
        for (i, actor) in mission.actors().iter().enumerate() {
            trace(tick, actor);
            if actor.airfield_phase() == Some(Phase::Taxi) {
                left_parking[i].get_or_insert(tick);
                taxi_legs[i] =
                    taxi_legs[i].max(mission.actors()[i].airfield.as_ref().map_or(0, |s| s.leg()));
            }
            if liftoff[i].is_none() && !on_ground(actor) {
                liftoff[i] = Some(tick);
            }
        }
        if mission
            .actors()
            .iter()
            .all(|a| a.airfield_phase().is_none())
        {
            break;
        }
    }
    let [p1, p2] = left_parking.map(|t| t.expect("each wingman taxied out"));
    let [l1, l2] = liftoff.map(|t| t.expect("each wingman lifted off"));
    // Wingman 1 leaves parking once the human is airborne; wingman 2 once
    // wingman 1 is past its first taxiway leg.
    assert!(
        p1 as f64 / 120. > 30. + 250. / 8.,
        "wingman 1 left too early"
    );
    assert!(p2 > p1);
    assert!(l2 > l1);
    assert!(taxi_legs.iter().all(|legs| *legs >= 2), "{taxi_legs:?}");
    for actor in mission.actors() {
        assert!(
            actor.airfield_phase().is_none(),
            "{:?}",
            actor.airfield_phase()
        );
        assert!(actor.flight().position[1] > 600.);
    }
}

#[test]
fn anchored_airport_landing_taxis_back_to_a_parking_slot() {
    let runway = anchored_runway();
    let anchors = runway.anchors.unwrap();
    let mut mission = AiMission::new();
    mission.push(hornet(1, 1, [-20_000., 7_000., -80_000.], 0.3));
    mission
        .order(
            1,
            WingRequest::Land(LandingOrder {
                runway,
                reason: LandingReason::Ordered,
            }),
        )
        .unwrap()
        .unwrap();
    fly_until_parked(&mut mission, 1, 1500);
    let actor = mission.actor(1).unwrap();
    let f = actor.flight();
    assert!(on_ground(actor) && f.speed < 1.);
    assert_eq!(actor.airfield.as_ref().unwrap().slot(), Some(0));
    let slot = anchors.parking[0];
    let off = (f.position[0] - slot[0]).hypot(f.position[2] - slot[2]);
    assert!(
        off <= airfield::PARK_THROTTLE_OFF_FT + 50.,
        "{off} ft from slot 0"
    );
}

fn warning() -> super::super::controller::ThreatReport {
    super::super::controller::ThreatReport {
        missile_id: 500,
        seeker: SeekerClass::Radar,
        launcher_id: 77,
        launcher_same_side: false,
        distance_at_launch_ft: 20_000.,
        launch_tick: 0,
    }
}

#[test]
fn warnings_are_ignored_on_the_ground_and_abandon_an_early_approach() {
    // B47: ignored while taking off.
    let mut mission = AiMission::new();
    mission.push(parked(1, 1, [40., 0., -3250.]));
    mission.set_external_leader(Side(1), 0, HUMAN);
    let template = hornet(99, 0, [0.; 3], 0.);
    mission.actor_mut(1).unwrap().report_threat(warning());
    step(&mut mission, Some(human(&template, 0., 1e9)));
    let actor = mission.actor(1).unwrap();
    assert_eq!(actor.airfield_phase(), Some(Phase::Waiting));
    assert!(actor.pending_threats.is_empty());

    // B47: abandoned in the first approach states, resumed afterwards.
    let mut mission = AiMission::new();
    mission.push(hornet(1, 1, [0., 6_000., -50_000.], 0.));
    mission.set_priority_landing(HUMAN, Some(AIRPORT));
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    for _ in 0..240 {
        step(&mut mission, None);
    }
    assert_eq!(
        mission.actor(1).unwrap().airfield_phase(),
        Some(Phase::Marshal)
    );
    mission.actor_mut(1).unwrap().report_threat(warning());
    step(&mut mission, None);
    let actor = mission.actor(1).unwrap();
    assert_eq!(actor.airfield_phase(), None);
    assert!(
        actor.landing_order().is_some(),
        "the landing is kept for later"
    );
    for _ in 0..240 {
        step(&mut mission, None);
    }
    assert!(
        mission.actor(1).unwrap().airfield_phase().is_some(),
        "landing resumed"
    );
}

/// Regression (review, 2026-09-23): a landing cancelled on the approach gates
/// used to leave the gear and flaps down and the speedbrake open in free
/// flight. Leaving a landing now raises and closes them.
#[test]
fn cancelling_a_landing_on_the_gates_cleans_the_aircraft_up() {
    let mut mission = AiMission::new();
    mission.push(hornet(1, 1, [0., 6_000., -60_000.], 0.));
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    let mut on_gates = false;
    for _ in 0..300 * 120 {
        step(&mut mission, None);
        let actor = mission.actor(1).unwrap();
        assert!(!actor.flight().crashed);
        if actor.airfield_phase() == Some(Phase::Approach) && actor.flight().gear_down {
            on_gates = true;
            break;
        }
    }
    assert!(on_gates, "never reached the approach gates gear down");
    mission
        .order(1, WingRequest::FormationSelection(Formation::Echelon))
        .unwrap()
        .unwrap();
    let f = mission.actor(1).unwrap().flight();
    assert!(
        !f.gear_down && !f.flaps_down && !f.brake_out,
        "{:?}",
        (f.gear_down, f.flaps_down, f.brake_out)
    );
    step(&mut mission, None);
    assert!(mission.actor(1).unwrap().airfield_phase().is_none());
}

/// Regression (review, 2026-09-23): cancelling a wingman's join of its
/// leader's landing did not stick; the join was re-issued the next tick.
#[test]
fn a_cancelled_join_stays_cancelled_while_the_leader_lands() {
    let mut mission = AiMission::new();
    mission.push(hornet(1, 0, [0., 6_000., -60_000.], 0.));
    mission.push(hornet(2, 1, [-600., 6_000., -60_600.], 0.));
    mission.start_in_formation();
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    let mut joined = false;
    for _ in 0..60 * 120 {
        step(&mut mission, None);
        if mission.actor(2).unwrap().landing_order().is_some() {
            joined = true;
            break;
        }
    }
    assert!(joined, "wingman never joined the landing");
    mission
        .order(2, WingRequest::FormationSelection(Formation::Echelon))
        .unwrap()
        .unwrap();
    for _ in 0..30 * 120 {
        step(&mut mission, None);
        let wingman = mission.actor(2).unwrap();
        assert!(
            wingman.landing_order().is_none() && wingman.airfield_phase().is_none(),
            "the cancelled join came back"
        );
    }
}

/// Regression (review, 2026-09-23): legacy-adapter aircraft read the runway
/// plane as their ground inside an airport box. They keep the terrain height.
#[test]
fn legacy_aircraft_keep_the_terrain_height_over_a_runway() {
    let mut mission = AiMission::new();
    mission.push(hornet(1, 1, [0., 3_000., -1_000.], 0.));
    assert!(mission.actor(1).unwrap().flight().research.is_none());
    let world = world(&mission, None);
    // A raised runway plane under a terrain of 0 ft.
    let raised = |x: f64, z: f64| {
        if x.abs() <= 100. && z.abs() <= 4000. {
            Surface::runway(2_990.)
        } else {
            Surface::terrain(0.)
        }
    };
    mission
        .step_with_surface(&world, &|_, _| 0., &raised, TimeOfDay(0))
        .unwrap();
    let actor = mission.actor(1).unwrap();
    assert!(!actor.flight().crashed && actor.flight().escape.is_none());
    assert!(actor.flight().position[1] > 2_900.);
}

/// Fly an ordered landing until final below `below_ft`, then put the
/// aircraft `height_ft` above the runway at `z` on the centerline, descending
/// at `path_deg`: a low, sinking final that the recovery estimate calls a
/// dive, with `damage` applied. The synthetic runway is paved from z -4,000
/// to 4,000 ft.
/// The fixture's speed on its steep final, ft/s.
const FIXTURE_FINAL_FPS: f64 = 330.0;

fn steep_final(below_ft: f64, height_ft: f64, path_deg: f64, z: f64, damage: f64) -> AiMission {
    // The synthetic record has no ejection seat; give it one (flags 0x10).
    let position = [0., 6_000., -60_000.];
    let mut profile = synthetic_profile(AircraftId::F18);
    let flags = profile.fields.get_mut("flags").unwrap();
    flags.value = (flags.number().unwrap() as i64 | 0x10).to_string();
    let mut setup = setup(1, 1, 1, position, 0.);
    let mut flight = flight::State::new(&profile, position).unwrap();
    flight.velocity = [0., 0., flight.speed];
    setup.flight = flight;
    setup.home_airport = None;
    let mut mission = AiMission::new();
    mission.push(AiActor::new(setup).unwrap());
    assert!(mission.actor(1).unwrap().flight().seat_available());
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    for tick in 0..400 * 120 {
        step(&mut mission, None);
        let actor = mission.actor(1).unwrap();
        trace(tick, actor);
        assert!(!actor.flight().crashed);
        if actor.airfield_phase() == Some(Phase::Final) && actor.flight().position[1] < below_ft {
            let f = mission.actor_mut(1).unwrap().flight_mut();
            f.position = [0., height_ft, z];
            f.yaw = 0.;
            f.bank = 0.;
            f.pitch = -path_deg.to_radians();
            f.velocity = crate::attitude::Basis::new(f.yaw, f.pitch, 0.)
                .forward
                .map(|v| v * f.speed);
            // About the speed the old final still had here, just past the
            // third gate (under its 366 ft/s limit). The pattern's final has
            // slowed to its final speed by 400 ft (2026-12-27), too slow for
            // these sink angles to be a hazard; the fixture is about the
            // sink, not the speed.
            f.speed = f.speed.max(FIXTURE_FINAL_FPS);
            f.velocity = crate::attitude::Basis::new(f.yaw, f.pitch, 0.)
                .forward
                .map(|v| v * f.speed);
            f.damage_fraction = damage;
            assert!(
                crate::ejection::assess(f, |_, _| 0.).is_some(),
                "the fixture must be an ejection hazard: speed {:.0}",
                f.speed
            );
            return mission;
        }
    }
    panic!("never reached final");
}

/// Fly `seconds` and fail on any ejection or crash; returns the go-arounds.
fn fly_without_ejecting(mission: &mut AiMission, seconds: u64) -> u32 {
    for tick in 0..seconds * 120 {
        step(mission, None);
        let actor = mission.actor(1).unwrap();
        trace(tick, actor);
        assert!(actor.flight().escape.is_none(), "ejected at {tick}");
        assert!(!actor.flight().crashed, "crashed at {tick}");
        if actor.airfield_phase() == Some(Phase::Parked) {
            break;
        }
    }
    mission
        .actor(1)
        .unwrap()
        .airfield()
        .map_or(0, |s| s.go_arounds())
}

/// Opinionated (John, 2026-09-23): a steep, fast-sinking final that would
/// touch down short of the runway is a go-around, not an ejection; the
/// aircraft then tries again and lands.
#[test]
fn a_steep_sinking_final_short_of_the_runway_goes_around_instead_of_ejecting() {
    let mut mission = steep_final(400., 60., 9., -5_600., 0.);
    assert!(fly_without_ejecting(&mut mission, 20) >= 1, "no go-around");
    assert!(mission.actor(1).unwrap().flight().position[1] > 300.);
    fly_until_parked(&mut mission, 1, 900);
    assert!(mission.actor(1).unwrap().flight().escape.is_none());
}

/// A recoverable bad final is still a go-around when pavement is below it.
/// Waiting until impact is unavoidable defeats the airfield ejection guard.
#[test]
fn a_steep_sinking_final_over_the_runway_goes_around_instead_of_ejecting() {
    let mut mission = steep_final(400., 80., 12., -3_600., 0.);
    assert!(fly_without_ejecting(&mut mission, 20) >= 1, "no go-around");
    assert!(mission.actor(1).unwrap().flight().position[1] > 300.);
    fly_until_parked(&mut mission, 1, 900);
    assert!(mission.actor(1).unwrap().flight().escape.is_none());
}

/// Normal landing geometry over the runway, low and sinking, is neither an
/// ejection nor a go-around: the aircraft flares and lands. Normal is the
/// 3 degree path plus some correction since 2026-09-29 (6 degrees before).
#[test]
fn a_low_sinking_final_over_the_runway_lands_without_ejecting() {
    let mut mission = steep_final(400., 60., 4.5, -3_600., 0.);
    assert_eq!(fly_without_ejecting(&mut mission, 120), 0);
    assert_eq!(
        mission.actor(1).unwrap().airfield_phase(),
        Some(Phase::Parked)
    );
}

/// A catastrophe on final (critical damage) still ejects.
#[test]
fn a_critically_damaged_aircraft_on_final_still_ejects() {
    let mut mission = steep_final(600., 180., 20., -3_600., 0.6);
    let mut ejected = false;
    for tick in 0..10 * 120 {
        step(&mut mission, None);
        let actor = mission.actor(1).unwrap();
        trace(tick, actor);
        if actor.flight().escape.is_some() {
            ejected = true;
            break;
        }
    }
    assert!(ejected, "a critically damaged lander must still eject");
}

/// Regression, found at Simferopol (UKR, 2026-09-23): the straight line
/// from the marshal to the approach gates ran through the mountains south
/// of the field and aircraft flew into them. On the way to the runway they
/// now keep clear of high terrain ahead, then land. Since the 3 degree path
/// (2026-09-29) the ridge stands above the path to the south-facing
/// approach, so this runway without anchors is landed from the north.
#[test]
fn a_runway_without_anchors_is_landed_from_the_clear_side() {
    let ridge = |_x: f64, z: f64| {
        if (-30_000.0..=-24_000.0).contains(&z) {
            3_000.
        } else {
            0.
        }
    };
    let mut near = super::super::airfield::Sequence::landing(
        LandingOrder {
            runway: runway(),
            reason: LandingReason::Ordered,
        },
        [0., 7_000., -80_000.],
        [0.; 3],
        40_000.,
        None,
    );
    assert_eq!(near.end(), ApproachEnd::Near);
    assert!(airfield::path_obstruction_ft(&runway(), ApproachEnd::Near, &ridge) > 1_000.);
    assert!(airfield::path_obstruction_ft(&runway(), ApproachEnd::Far, &ridge) <= 0.);
    near.prefer_clear_approach([0.; 3], 40_000., &ridge);
    assert_eq!(near.end(), ApproachEnd::Far);
    // Flat ground keeps the arrival side.
    let mut flat = super::super::airfield::Sequence::landing(
        LandingOrder {
            runway: runway(),
            reason: LandingReason::Ordered,
        },
        [0., 7_000., -80_000.],
        [0.; 3],
        40_000.,
        None,
    );
    flat.prefer_clear_approach([0.; 3], 40_000., &|_, _| 0.);
    assert_eq!(flat.end(), ApproachEnd::Near);
}

/// The ridge approach as a whole flight.
#[test]
fn the_approach_climbs_over_a_ridge_under_the_gates() {
    // A 3,000 ft ridge across the approach, 22,000 to 28,000 ft short of
    // the landing point, above the straight line between the first two
    // gates; the runway and the rest of the world are at sea level.
    let ridge = |x: f64, z: f64| {
        if (-30_000.0..=-24_000.0).contains(&z) {
            Surface::terrain(3_000.)
        } else {
            surface(x, z)
        }
    };
    let mut mission = AiMission::new();
    mission.push(hornet(1, 1, [0., 7_000., -80_000.], 0.));
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    let mut lowest_over_ridge = f64::MAX;
    for tick in 0..1_500 * 120 {
        let world = world(&mission, None);
        mission
            .step_with_surface(&world, &|x, z| ridge(x, z).height, &ridge, TimeOfDay(0))
            .unwrap();
        let actor = mission.actor(1).unwrap();
        trace(tick, actor);
        let f = actor.flight();
        assert!(
            !f.crashed,
            "crashed at {:.0}s at {:?}",
            tick as f64 / 120.,
            f.position
        );
        if (-30_000.0..=-24_000.0).contains(&f.position[2]) {
            lowest_over_ridge = lowest_over_ridge.min(f.position[1] - 3_000.);
        }
        if actor.airfield_phase() == Some(Phase::Parked) {
            break;
        }
    }
    assert!(
        lowest_over_ridge > 300.,
        "{lowest_over_ridge:.0} ft over the ridge"
    );
    assert_parked_on_runway(mission.actor(1).unwrap());
}

#[test]
fn queued_wingmen_hold_short_then_depart_without_retracing_the_parking_route() {
    let runway = anchored_runway();
    let anchors = runway.anchors.unwrap();
    let mut mission = AiMission::new();
    for (id, order, offset) in [(1, 1, 0.), (2, 2, 200.)] {
        let end = anchors.taxi_out[3];
        let start = anchors.taxi_out[2];
        let dx = end[0] - start[0];
        let dz = end[2] - start[2];
        let length = dx.hypot(dz);
        let slot = [
            end[0] - dx * offset / length,
            0.,
            end[2] - dz * offset / length,
        ];
        let heading = dx.atan2(dz);
        let mut actor = hornet(id, order, slot, heading);
        actor.flight_mut().enable_research(id as i32).unwrap();
        actor.flight_mut().start_on_runway(slot, heading).unwrap();
        actor.start_on_ground(GroundStart {
            runway,
            end: ApproachEnd::Near,
            order,
        });
        mission.push(actor);
    }
    mission.set_external_leader(Side(1), 0, HUMAN);
    let template = hornet(99, 0, [0.; 3], 0.);
    let mut lifted = [None, None];
    for tick in 0..300 * 120 {
        let mut leader = human(&template, tick as f64 / 120., 30.);
        leader.position[2] -= 700.;
        let grounded = leader.on_ground;
        step(&mut mission, Some(leader));
        assert!(!crashed(&mission));
        for (i, actor) in mission.actors().iter().enumerate() {
            if grounded {
                assert_eq!(actor.airfield_phase(), Some(Phase::Waiting));
            }
            if actor.airfield_phase() == Some(Phase::Taxi) {
                assert_eq!(actor.airfield().unwrap().leg(), 3);
            }
            if !on_ground(actor) {
                lifted[i].get_or_insert(tick);
            }
        }
        if lifted[0].is_none() {
            assert_eq!(
                mission.actor(2).unwrap().airfield_phase(),
                Some(Phase::Waiting)
            );
        }
        if mission
            .actors()
            .iter()
            .all(|a| a.airfield_phase().is_none())
        {
            break;
        }
    }
    assert!(lifted[0].is_some() && lifted[1] > lifted[0]);
    assert!(
        mission
            .actors()
            .iter()
            .all(|a| a.airfield_phase().is_none())
    );
}

#[test]
fn wounded_pilot_stops_attack_returns_lands_and_is_treated() {
    let mut mission = AiMission::new();
    let mut actor = hornet(1, 0, [0., 4000., -30000.], 0.);
    actor.set_home_runway(Some(runway()));
    actor.flight_mut().systems.hit(34, 0.7);
    mission.push(actor);
    let output = step(&mut mission, None);
    assert!(output.launches.is_empty());
    let actor = mission.actor(1).unwrap();
    assert_eq!(
        actor.damage_return(),
        Some(super::super::damage::Reason::Pilot)
    );
    assert_eq!(actor.landing_order().unwrap().reason, LandingReason::Damage);
    assert!(matches!(
        actor.airfield_phase(),
        Some(Phase::Inbound | Phase::Marshal)
    ));
    assert!(actor.controller().target().is_none());
    for order in [
        WingRequest::FormationSelection(Formation::Echelon),
        WingRequest::TargetAssignment(super::super::wing::TargetOrder::FreeSelection),
    ] {
        assert_eq!(
            mission.order(1, order).unwrap().unwrap(),
            ReceiverOutcome::Rejected(RejectReason::DamageRecovery)
        );
    }
    assert_eq!(
        mission
            .order(1, land(LandingReason::Ordered))
            .unwrap()
            .unwrap(),
        ReceiverOutcome::AppliedNoMotion
    );
    mission
        .order(
            1,
            WingRequest::TargetAssignment(super::super::wing::TargetOrder::HoldFire),
        )
        .unwrap()
        .unwrap();
    assert_eq!(
        mission.actor(1).unwrap().landing_order().unwrap().reason,
        LandingReason::Ordered
    );
    fly_until_parked(&mut mission, 1, 850);
    let actor = mission.actor(1).unwrap();
    assert_parked_on_runway(actor);
    assert!(!actor.flight().systems.pilot.wounded() && !actor.flight().systems.pilot.dead);
}

#[test]
fn faults_hold_departure_but_dummies_ignore_even_fatal_system_faults() {
    let mut mission = AiMission::new();
    let mut actor = parked(1, 0, [0., 0., -3000.]);
    actor.flight_mut().systems.hit(7, 0.7);
    mission.push(actor);
    for _ in 0..240 {
        assert!(step(&mut mission, None).launches.is_empty());
        let actor = mission.actor(1).unwrap();
        assert_eq!(actor.last_input().throttle, Some(0.));
        assert_eq!(actor.activity(), Activity::Waiting);
        assert!(actor.trace().damage.ground_hold);
    }
    assert!(mission.actor(1).unwrap().flight().speed < 1.);
    let mut dummy = hornet(2, 0, [0., 5000., 0.], 0.);
    dummy.set_dummy();
    for fault in [7, 11, 26, 34] {
        dummy.flight_mut().systems.hit(fault, 0.7);
    }
    let start = dummy.flight().position;
    let velocity = dummy.flight().velocity;
    let mut mission = AiMission::new();
    mission.push(dummy);
    for _ in 0..1200 {
        step(&mut mission, None);
    }
    let actor = mission.actor(2).unwrap();
    assert!(actor.alive() && actor.flight().escape.is_none());
    assert!(actor.damage_return().is_none());
    for i in 0..3 {
        assert!((actor.flight().position[i] - start[i] - velocity[i] * 10.).abs() < 1e-6);
    }
}

#[test]
fn compressor_policy_preserves_safety_and_jammed_throttle_in_both_adapters() {
    for researched in [false, true] {
        let mut actor = hornet(1, 0, [0., 8000., 0.], 0.);
        if researched {
            actor.flight_mut().enable_research(1).unwrap();
        }
        actor.flight_mut().systems.hit(7, 0.8);
        let mut mission = AiMission::new();
        mission.push(actor);
        step(&mut mission, None);
        let actor = mission.actor(1).unwrap();
        assert!(actor.last_input().throttle.is_some_and(|t| t <= 0.25));
        assert!(!actor.flight().burner);
        assert_eq!(actor.activity(), Activity::ReturningToBase);
        let actor = mission.actor_mut(1).unwrap();
        actor.flight_mut().speed = actor.speed_limits().minimum.0 * 1.2;
        step(&mut mission, None);
        assert!(mission.actor(1).unwrap().trace().damage.safety_power);
        let actor = mission.actor_mut(1).unwrap();
        actor.flight_mut().speed = 800.;
        actor.flight_mut().throttle = 0.8;
        actor.flight_mut().systems.hit(29, 0.8);
        step(&mut mission, None);
        let actor = mission.actor(1).unwrap();
        assert!(actor.last_input().throttle.is_some_and(|t| t <= 0.25));
        assert_eq!(actor.flight().throttle, 0.8);
        assert_eq!(actor.trace().damage.throttle_locked, Some(0.8));
    }
}

#[test]
fn airborne_fire_ejects_alive_after_confirmation_and_ground_fire_does_not() {
    for grounded in [false, true] {
        let mut actor = if grounded {
            parked(1, 0, [0., 0., -3000.])
        } else {
            hornet(1, 0, [0., 8000., 0.], 0.)
        };
        let mut profile = synthetic_profile(AircraftId::F18);
        profile.fields.get_mut("flags").unwrap().value = "16".into();
        let position = actor.flight().position;
        actor.flight = flight::State::new(&profile, position).unwrap();
        if grounded {
            actor.flight.enable_research(1).unwrap();
            actor.flight.start_on_runway(position, 0.).unwrap();
        }
        actor.flight_mut().systems.hit(11, 0.7);
        actor.escape_monitor = crate::ejection::Monitor::seeded(0);
        let mut mission = AiMission::new();
        mission.push(actor);
        for _ in 0..119 {
            step(&mut mission, None);
        }
        assert!(mission.actor(1).unwrap().flight().escape.is_none());
        step(&mut mission, None);
        let actor = mission.actor(1).unwrap();
        assert_eq!(actor.flight().escape.is_some(), !grounded);
        assert!(!actor.flight().systems.pilot.dead);
    }
}

#[test]
fn wounded_aircraft_of_every_profile_defend_then_resume_recovery_without_hidden_targets() {
    for id in AircraftId::SELECTABLE {
        for researched in [false, true] {
            let mut start = setup(1, 1, 0, [0., 8000., 0.], 0.);
            start.identity.aircraft = id;
            start.home_airport = None;
            start.flight =
                flight::State::new(&synthetic_profile(id), start.flight.position).unwrap();
            if researched {
                start.flight.enable_research(1).unwrap();
            }
            start.flight.systems.hit(34, 0.7);
            let mut actor = AiActor::new(start).unwrap();
            actor.report_hit();
            let mut mission = AiMission::new();
            mission.push(actor);
            assert!(step(&mut mission, None).launches.is_empty());
            assert_eq!(mission.actor(1).unwrap().activity(), Activity::Defending);
            for _ in 0..241 {
                assert!(step(&mut mission, None).launches.is_empty());
            }
            let actor = mission.actor(1).unwrap();
            assert_eq!(
                actor.activity(),
                Activity::ReturningToBase,
                "{id:?} researched={researched}"
            );
            assert!(actor.controller().target().is_none());
            assert!(!actor.trace().damage.home_known);
            assert!(actor.landing_order().is_none());
            assert!(actor.own_state(&|_, _| 0.).g_limit <= 2.5);
        }
    }
}

/// A wingman of the human `HUMAN` flying level at 6,000 ft, with a home
/// runway, and the human alongside it.
fn wing_of_a_human() -> (AiMission, WorldObject) {
    let mut mission = AiMission::new();
    let mut wingman = hornet(1, 1, [0., 6_000., -60_000.], 0.);
    wingman.set_home_runway(Some(runway()));
    mission.push(wingman);
    mission.set_external_leader(Side(1), 0, HUMAN);
    mission.start_in_formation();
    let mut human = object(mission.actor(1).unwrap(), 1);
    human.id = HUMAN;
    human.human_controlled = true;
    human.position = [-600., 6_000., -59_400.];
    (mission, human)
}

/// A hostile aircraft the wingman remembers seeing at `position` on this tick.
fn remember_hostile(mission: &mut AiMission, id: u32, position: [f64; 3]) {
    let tick = mission.tick();
    let actor = mission.actor_mut(1).unwrap();
    let target = TargetView {
        infrared_strength: 1.,
        id,
        side: Side(2),
        position,
        heading_deg: 0.,
        pitch_deg: 0.,
        speed: ScalarSpeed(500.),
        maximum_speed: ScalarSpeed(1_000.),
        is_aircraft: true,
        is_fighter: true,
        human_controlled: false,
        valid: true,
        type_allowed: true,
        seeker_eligible: true,
        wing_attackers: 0,
        terrain_blocked: false,
        sensor_supported: true,
        link_track: false,
    };
    actor.awareness.observe(
        tick,
        &[awareness::Observation {
            target,
            velocity: [0.; 3],
            source: ObservationSource::Visual,
        }],
    );
}

/// An enemy aircraft alive for the whole test, so the mission is not over
/// and the ordinary return to base never starts. It stands on the ground far
/// away, where the sensorless test aircraft (which see every air target)
/// cannot see it.
fn distant_enemy(template: &AiActor) -> WorldObject {
    let mut hostile = object(template, 2);
    hostile.id = 50;
    hostile.position = [0., 0., 400_000.];
    hostile.on_ground = true;
    hostile
}

fn step_with(mission: &mut AiMission, extra: &[WorldObject]) -> MissionOutput {
    let world: Vec<_> = world(mission, None)
        .into_iter()
        .chain(extra.iter().cloned())
        .collect();
    mission
        .step_with_surface(&world, &|x, z| surface(x, z).height, &surface, TimeOfDay(0))
        .unwrap()
}

#[test]
fn an_ai_that_takes_the_lead_from_a_lost_human_and_knows_no_enemy_returns_to_base() {
    // John, 2026-09-30: with nothing to search for, the new lead goes home.
    let (mut mission, mut human) = wing_of_a_human();
    let enemy = distant_enemy(mission.actor(1).unwrap());
    for _ in 0..120 {
        step_with(&mut mission, &[human.clone(), enemy.clone()]);
    }
    assert!(mission.opportunities().is_empty());
    assert_eq!(mission.actor(1).unwrap().landing_order(), None);
    human.alive = false;
    step_with(&mut mission, &[human.clone(), enemy.clone()]);
    assert_eq!(mission.wing_leader(Side(1), 0), Some(1));
    step_with(&mut mission, &[human, enemy]);
    let opportunity = mission.opportunity(Side(1), 0).unwrap();
    assert_eq!(
        opportunity.home.map(|(_, reason)| reason),
        Some(crate::ai::opportunity::HomeReason::SearchOver(
            crate::ai::opportunity::SearchEnd::NothingKnown
        ))
    );
    assert_eq!(
        mission.actor(1).unwrap().landing_order().map(|o| o.reason),
        Some(LandingReason::Ordered)
    );
}

#[test]
fn the_new_lead_searches_the_enemys_last_known_position_then_returns_to_base() {
    use crate::ai::opportunity::{DWELL_TICKS, HomeReason};
    let (mut mission, mut human) = wing_of_a_human();
    // The lost human had its wing on a patrol; the mission of opportunity
    // replaces it with free engagement.
    mission
        .actor_mut(1)
        .unwrap()
        .set_assignment(engagement::Assignment {
            role: engagement::Role::CombatAirPatrol,
            ..Default::default()
        });
    let enemy = distant_enemy(mission.actor(1).unwrap());
    let last_seen = [30_000., 6_000., -50_000.];
    remember_hostile(&mut mission, enemy.id, last_seen);
    step_with(&mut mission, &[human.clone(), enemy.clone()]);
    human.alive = false;
    step_with(&mut mission, &[human.clone(), enemy.clone()]);
    assert_eq!(
        *mission.actor(1).unwrap().assignment(),
        engagement::Assignment::default()
    );
    let horizontal = |mission: &AiMission| {
        let p = mission.actor(1).unwrap().flight().position;
        (p[0] - last_seen[0]).hypot(p[2] - last_seen[2])
    };
    let start = horizontal(&mission);
    let mut arrived = None;
    let mut closest = f64::INFINITY;
    for tick in 0..(180 * 120) {
        step_with(&mut mission, &[human.clone(), enemy.clone()]);
        let actor = mission.actor(1).unwrap();
        assert!(!actor.flight().crashed);
        let opportunity = mission.opportunity(Side(1), 0).unwrap();
        if opportunity.home.is_some() {
            break;
        }
        assert_eq!(actor.activity(), Activity::Searching, "tick {tick}");
        assert_eq!(
            actor.controller().wing_search().map(|c| c.id),
            Some(enemy.id)
        );
        closest = closest.min(horizontal(&mission));
        if arrived.is_none() && opportunity.arrived_tick.is_some() {
            arrived = Some(tick);
        }
    }
    let arrived = arrived.expect("reached the last known position");
    assert!(start > 25_000., "{start:.0}");
    assert!(closest < 6_076., "circled over it: closest {closest:.0} ft");
    let opportunity = mission.opportunity(Side(1), 0).unwrap();
    let (home_tick, reason) = opportunity.home.expect("the search ended");
    assert_eq!(
        reason,
        HomeReason::SearchOver(crate::ai::opportunity::SearchEnd::AllSearched)
    );
    assert!(home_tick - opportunity.started_tick >= DWELL_TICKS + arrived as u64 - 1);
    let actor = mission.actor(1).unwrap();
    assert_eq!(
        actor.landing_order().map(|o| o.reason),
        Some(LandingReason::Ordered)
    );
    assert_eq!(actor.controller().wing_search(), None);
}

#[test]
fn a_wing_under_weapons_hold_returns_to_base_when_its_human_is_lost() {
    use crate::ai::opportunity::HomeReason;
    let (mut mission, mut human) = wing_of_a_human();
    let hold = engagement::Assignment {
        stance: engagement::Stance::WeaponsHold,
        ..Default::default()
    };
    mission.actor_mut(1).unwrap().set_assignment(hold.clone());
    let enemy = distant_enemy(mission.actor(1).unwrap());
    remember_hostile(&mut mission, enemy.id, [30_000., 6_000., -50_000.]);
    step_with(&mut mission, &[human.clone(), enemy.clone()]);
    human.alive = false;
    step_with(&mut mission, &[human.clone(), enemy.clone()]);
    step_with(&mut mission, &[human, enemy]);
    assert_eq!(
        mission
            .opportunity(Side(1), 0)
            .and_then(|o| o.home)
            .map(|(_, reason)| reason),
        Some(HomeReason::NotCleared)
    );
    let actor = mission.actor(1).unwrap();
    assert_eq!(*actor.assignment(), hold, "its rules stay");
    assert_eq!(
        actor.landing_order().map(|o| o.reason),
        Some(LandingReason::Ordered)
    );
}

#[test]
fn an_ai_led_wing_that_loses_its_leader_keeps_its_own_succession() {
    // Only a lost human starts a mission of opportunity.
    let mut mission = AiMission::new();
    let mut leader = hornet(1, 0, [0., 6_000., -60_000.], 0.);
    leader.set_home_runway(Some(runway()));
    mission.push(leader);
    let mut wingman = hornet(2, 1, [600., 6_000., -60_600.], 0.);
    wingman.set_home_runway(Some(runway()));
    mission.push(wingman);
    mission.start_in_formation();
    let enemy = distant_enemy(mission.actor(1).unwrap());
    step_with(&mut mission, std::slice::from_ref(&enemy));
    mission.actor_mut(1).unwrap().set_alive(false);
    for _ in 0..120 {
        step_with(&mut mission, std::slice::from_ref(&enemy));
    }
    assert_eq!(mission.wing_leader(Side(1), 0), Some(2));
    assert!(mission.opportunities().is_empty());
    assert_eq!(mission.actor(2).unwrap().landing_order(), None);
}

#[test]
fn the_new_lead_engages_a_hostile_it_sees() {
    let (mut mission, mut human) = wing_of_a_human();
    let mut enemy = distant_enemy(mission.actor(1).unwrap());
    enemy.on_ground = false;
    enemy.position = [0., 6_000., -30_000.];
    step_with(&mut mission, &[human.clone(), enemy.clone()]);
    // Under its human leader the wingman holds formation and does not attack.
    assert_eq!(mission.actor(1).unwrap().controller().target(), None);
    human.alive = false;
    let mut engaged = None;
    for tick in 0..240 {
        step_with(&mut mission, &[human.clone(), enemy.clone()]);
        if mission.actor(1).unwrap().controller().target() == Some(enemy.id) {
            engaged = Some(tick);
            break;
        }
    }
    assert!(engaged.is_some(), "the new lead never engaged");
    let opportunity = mission.opportunity(Side(1), 0).unwrap();
    assert_eq!(opportunity.home, None);
    assert_eq!(opportunity.last_contact_tick + 1, mission.tick());
}

#[test]
fn wingmen_still_waiting_to_take_off_stay_parked_when_their_wing_goes_home() {
    let mut mission = AiMission::new();
    mission.push(parked(1, 1, [40., 0., -3250.]));
    mission.push(parked(2, 2, [-40., 0., -3500.]));
    mission.set_external_leader(Side(1), 0, HUMAN);
    mission.start_in_formation();
    let template = hornet(99, 0, [0.; 3], 0.);
    let mut leader = human(&template, 0., 1_000.);
    step(&mut mission, Some(leader.clone()));
    // The human is lost on the runway before anyone has taken off.
    leader.alive = false;
    for _ in 0..(120 * 120) {
        step(&mut mission, Some(leader.clone()));
    }
    assert_eq!(
        mission
            .opportunity(Side(1), 0)
            .and_then(|o| o.home)
            .map(|(_, reason)| reason),
        Some(crate::ai::opportunity::HomeReason::SearchOver(
            crate::ai::opportunity::SearchEnd::NothingKnown
        ))
    );
    for id in [1, 2] {
        assert_eq!(
            mission.actor(id).unwrap().airfield_phase(),
            Some(Phase::Waiting),
            "aircraft {id}"
        );
    }
}

#[test]
fn a_stood_down_wingman_does_not_hold_up_its_sides_return_to_base() {
    let mut mission = AiMission::new();
    mission.push(parked(1, 1, [40., 0., -3250.]));
    let mut other = hornet(3, 0, [0., 6_000., -60_000.], 0.);
    other.identity.wing = 2;
    other.set_home_runway(Some(runway()));
    mission.push(other);
    mission.set_external_leader(Side(1), 0, HUMAN);
    mission.start_in_formation();
    let template = hornet(99, 0, [0.; 3], 0.);
    let mut leader = human(&template, 0., 1_000.);
    let mut hostile = object(&template, 2);
    hostile.id = 50;
    hostile.position = [0., 0., 400_000.];
    hostile.on_ground = true;
    step(&mut mission, Some(leader.clone()));
    leader.alive = false;
    for _ in 0..120 {
        let world: Vec<_> = world(&mission, Some(leader.clone()))
            .into_iter()
            .chain([hostile.clone()])
            .collect();
        mission
            .step_with_surface(&world, &|x, z| surface(x, z).height, &surface, TimeOfDay(0))
            .unwrap();
    }
    assert_eq!(
        mission.actor(1).unwrap().airfield_phase(),
        Some(Phase::Waiting)
    );
    // The last enemy goes down: the other wing still goes home.
    hostile.alive = false;
    hostile.destroyed = true;
    let world: Vec<_> = world(&mission, Some(leader))
        .into_iter()
        .chain([hostile])
        .collect();
    mission
        .step_with_surface(&world, &|x, z| surface(x, z).height, &surface, TimeOfDay(0))
        .unwrap();
    assert_eq!(
        mission.actor(3).unwrap().landing_order().map(|o| o.reason),
        Some(LandingReason::Ordered)
    );
}

#[test]
fn with_no_enemy_found_the_new_lead_flies_the_wings_waypoints_then_returns_to_base() {
    // John, 2026-09-30: "go after enemy first, if no enemy or threat found,
    // then waypoints, if no waypoints, then direct RTB".
    use crate::ai::opportunity::HomeReason;
    let (mut mission, mut human) = wing_of_a_human();
    let route = vec![[25_000., 7_000., -40_000.], [25_000., 7_000., -5_000.]];
    mission.set_wing_route(Side(1), 0, route.clone());
    let enemy = distant_enemy(mission.actor(1).unwrap());
    step_with(&mut mission, &[human.clone(), enemy.clone()]);
    human.alive = false;
    step_with(&mut mission, &[human.clone(), enemy.clone()]);
    let mut flown = Vec::new();
    for tick in 0..(300 * 120) {
        step_with(&mut mission, &[human.clone(), enemy.clone()]);
        let actor = mission.actor(1).unwrap();
        assert!(!actor.flight().crashed);
        if mission.opportunity(Side(1), 0).unwrap().home.is_some() {
            break;
        }
        let waypoint = actor.controller().wing_route().expect("flying the route");
        assert_eq!(actor.activity(), Activity::Searching, "tick {tick}");
        if flown.last() != Some(&waypoint) {
            flown.push(waypoint);
        }
    }
    assert_eq!(flown, route, "both waypoints in order");
    let opportunity = mission.opportunity(Side(1), 0).unwrap();
    assert_eq!(
        opportunity.home.map(|(_, reason)| reason),
        Some(HomeReason::RouteFlown)
    );
    let p = mission.actor(1).unwrap().flight().position;
    assert!(
        (p[0] - route[1][0]).hypot(p[2] - route[1][2]) < 10_000.,
        "went home from the last waypoint, {p:?}"
    );
    assert_eq!(
        mission.actor(1).unwrap().landing_order().map(|o| o.reason),
        Some(LandingReason::Ordered)
    );
}

#[test]
fn a_strike_wing_keeps_its_ground_mission_after_the_last_bandit_dies() {
    let mut mission = AiMission::new();
    let mut leader = hornet(1, 0, [0., 6_000., -60_000.], 0.);
    leader.set_home_runway(Some(runway()));
    leader.set_strike_role(engagement::StrikeRole::Strike);
    leader.set_strike_objective(engagement::StrikeObjective {
        targets: vec![100],
        defenses: Vec::new(),
        point: Some([0., 0., 100_000.]),
    });
    mission.push(leader);
    let mut hostile = object(mission.actor(1).unwrap(), 2);
    hostile.id = 50;
    hostile.position = [0., 6_000., 200_000.];
    step(&mut mission, Some(hostile.clone()));
    hostile.alive = false;
    hostile.destroyed = true;
    step(&mut mission, Some(hostile));
    assert_eq!(mission.actor(1).unwrap().landing_order(), None);
    assert!(!mission.actor(1).unwrap().controller.mission_complete());
}

/// B6 (2026-12-27): the airfield's bank protection follows the speed: none
/// under 1.2 times the minimum level speed, more as the speed grows, and at
/// the speed that is 1.2 times the 30 degree turn's minimum, about 30.
#[test]
fn the_airfield_bank_limit_keeps_the_turn_twenty_percent_over_its_minimum() {
    let mut actor = hornet(1, 1, [0., 3_000., 0.], 0.);
    actor.flight_mut().enable_research(1).unwrap();
    let minimum = actor.speed_limits().minimum.0;
    fn at(actor: &mut AiActor, speed: f64) -> f64 {
        actor.flight_mut().speed = speed;
        actor.airfield_bank_limit_deg()
    }
    assert_eq!(at(&mut actor, 1.1 * minimum), 0.0);
    assert_eq!(at(&mut actor, 1.19 * minimum), 0.0);
    let a = at(&mut actor, 1.3 * minimum);
    let b = at(&mut actor, 1.6 * minimum);
    let c = at(&mut actor, 2.2 * minimum);
    assert!(0.0 < a && a < b && b <= c, "{a} {b} {c}");
    assert!(c < 90.0);
    // The slowest speed that holds a 30 degree turn's 1.155 G: 1.2 times it
    // allows 30 degrees, a little slower does not. (The model's G steps up
    // at its envelope rows' edges, so the limit is not smooth.)
    let mut v = 0.5 * minimum;
    loop {
        let rows = crate::flight::RowSpeeds::of(actor.flight());
        if actor.loaded_g_at(&rows, v) >= 1.0 / 30f64.to_radians().cos() {
            break;
        }
        v += 0.5;
    }
    let at_margin = at(&mut actor, 1.2 * v);
    let under = at(&mut actor, 1.2 * (v - 1.0));
    assert!(
        at_margin >= 29.9 && under < 30.0,
        "{at_margin} {under} at {v}"
    );
}

/// B6: on the way to the runway the aircraft never banks past the protection
/// by more than its roll lag, from 15 nm out and 90 degrees off the course.
#[test]
fn an_approach_never_banks_past_what_its_speed_supports() {
    let mut mission = AiMission::new();
    mission.push(hornet(
        1,
        1,
        [30_000., 6_000., -90_000.],
        -std::f64::consts::FRAC_PI_2,
    ));
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    let mut worst: f64 = 0.0;
    for tick in 0..1500 * 120 {
        step(&mut mission, None);
        let actor = mission.actor(1).unwrap();
        trace(tick, actor);
        assert!(!actor.flight().crashed);
        if matches!(
            actor.airfield_phase(),
            Some(Phase::Inbound | Phase::Marshal | Phase::Approach)
        ) && actor.flight().research.is_some()
        {
            let over = actor.flight().bank.to_degrees().abs() - actor.airfield_bank_limit_deg();
            worst = worst.max(over);
        }
        if actor.airfield_phase() == Some(Phase::Parked) {
            break;
        }
    }
    assert_eq!(
        mission.actor(1).unwrap().airfield_phase(),
        Some(Phase::Parked)
    );
    assert!(worst < 8.0, "banked {worst:.1} degrees past the protection");
}

/// The traffic pattern (2026-12-27): from every direction an aircraft flies
/// the pattern at its bank, stays at pattern height until its descent, and
/// lands without a go-around.
#[test]
fn every_arrival_direction_flies_the_pattern_and_lands() {
    use crate::ai::airfield::pattern::Leg;
    let mut entries = Vec::new();
    for k in 0..8 {
        let bearing = f64::from(k) * std::f64::consts::FRAC_PI_4;
        let position = [40_000. * bearing.sin(), 4_000., 40_000. * bearing.cos()];
        // Heading for the field.
        let yaw = (-position[0]).atan2(-position[2]);
        let mut mission = AiMission::new();
        mission.push(hornet(1, 1, position, yaw));
        mission
            .order(1, land(LandingReason::Ordered))
            .unwrap()
            .unwrap();
        let mut worst_bank: f64 = 0.0;
        let mut lowest = f64::INFINITY;
        let mut first = None;
        for tick in 0..1_200 * 120 {
            step(&mut mission, None);
            let actor = mission.actor(1).unwrap();
            trace(tick, actor);
            assert!(!actor.flight().crashed, "bearing {k}: crashed");
            let sequence = actor.airfield().unwrap();
            if let Some(p) = sequence
                .pattern()
                .filter(|_| sequence.phase() == Phase::Approach)
            {
                first.get_or_insert(p.leg);
                worst_bank = worst_bank.max(actor.flight().bank.to_degrees().abs());
                if !matches!(p.leg, Leg::Base | Leg::Intercept) {
                    lowest = lowest.min(actor.flight().position[1]);
                }
            }
            if actor.airfield_phase() == Some(Phase::Parked) {
                break;
            }
        }
        let actor = mission.actor(1).unwrap();
        assert_eq!(actor.airfield_phase(), Some(Phase::Parked), "bearing {k}");
        assert_parked_on_runway(actor);
        assert_eq!(
            actor.airfield().map_or(0, |s| s.go_arounds()),
            0,
            "bearing {k}: went around"
        );
        assert!(worst_bank < 34.0, "bearing {k}: banked {worst_bank:.0}");
        assert!(
            lowest > 900.0,
            "bearing {k}: {lowest:.0} ft before the base"
        );
        entries.push(first.unwrap());
    }
    // Both sides of the field were met: over the field and the pattern side.
    assert!(entries.contains(&Leg::Crossover), "{entries:?}");
    assert!(
        entries
            .iter()
            .any(|l| matches!(l, Leg::Join | Leg::Downwind)),
        "{entries:?}"
    );
}

/// B8: a four-ship recovers through one pattern in order, and never has two
/// aircraft on the runway.
#[test]
fn a_four_ship_recovers_with_one_aircraft_on_the_runway_at_a_time() {
    let mut mission = AiMission::new();
    for member in 0..4u8 {
        let offset = f64::from(member) * 600.;
        mission.push(hornet(
            u32::from(member) + 1,
            member,
            [-offset, 6_000., -110_000. - offset],
            0.,
        ));
    }
    mission.start_in_formation();
    mission
        .order(1, land(LandingReason::Ordered))
        .unwrap()
        .unwrap();
    let mut touchdowns = Vec::new();
    for tick in 0..2_400 * 120 {
        step(&mut mission, None);
        assert!(!crashed(&mission), "crash at {:.0}s", tick as f64 / 120.);
        let on_runway = mission
            .actors()
            .iter()
            .filter(|a| a.airfield_phase() == Some(Phase::Rollout))
            .count();
        assert!(
            on_runway <= 1,
            "two on the runway at {:.0}s",
            tick as f64 / 120.
        );
        for a in mission.actors() {
            trace(tick, a);
            if a.airfield_phase() == Some(Phase::Rollout) && !touchdowns.contains(&a.id()) {
                touchdowns.push(a.id());
            }
        }
        if mission
            .actors()
            .iter()
            .all(|a| a.airfield_phase() == Some(Phase::Parked))
        {
            break;
        }
    }
    assert_eq!(touchdowns.len(), 4, "{touchdowns:?}");
    for a in mission.actors() {
        assert_parked_on_runway(a);
    }
}
