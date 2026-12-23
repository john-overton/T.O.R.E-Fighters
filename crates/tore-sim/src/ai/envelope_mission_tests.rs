//! The envelope recovery flown by a whole AI actor (docs/spec/ai.md,
//! "Staying inside the envelope", 2026-12-23): the synthetic aircraft of
//! [`crate::ai::envelope::edge_aircraft`], loaded as the replay's B-52 was,
//! alone with no target, so its activity flies straight at its planned top
//! speed.
use super::tests::{flat, object, setup};
use super::*;
use crate::ai::envelope::{self, Reason};
use tore_input::{PilotCommand, Switch};

const EDGE: f64 = 1404.;

fn lone(speed: f64, pitch_deg: f64) -> AiMission {
    let mut mission = AiMission::new();
    let mut s = setup(1, 1, 0, [0., 12_000., 0.], 0.);
    s.flight = envelope::edge_state(speed, false);
    mission.push(AiActor::new(s).unwrap());
    let actor = mission.actor_mut(1).unwrap();
    let f = actor.flight_mut();
    // AiActor::new weighs its stations; the replay's 1.63 divisor again.
    f.fuel = 5_000.;
    f.payload_lbs = 10_750.;
    f.pitch = pitch_deg.to_radians();
    let basis = crate::attitude::Basis::new(0., f.pitch, 0.);
    f.velocity = basis.forward.map(|v| v * speed);
    mission
}

fn step(mission: &mut AiMission) {
    let world: Vec<_> = mission.actors().iter().map(|a| object(a, 1)).collect();
    mission.step(&world, &flat, TimeOfDay(0)).unwrap();
}

fn recovery_of(actor: &AiActor) -> Option<envelope::Recovery> {
    actor
        .trace()
        .fly
        .as_ref()
        .and_then(|f| f.envelope)
        .map(|e| e.recovery)
}

#[test]
fn past_the_g_edge_the_actor_cuts_the_power_brakes_and_pulls_full_aft() {
    let mut mission = lone(EDGE + 20., 0.);
    step(&mut mission);
    let actor = mission.actor(1).unwrap();
    let r = recovery_of(actor).expect("no recovery past the G edge");
    assert_eq!(r.reason, Reason::GLimit);
    let input = actor.last_input();
    assert_eq!(input.throttle, Some(0.));
    assert!(
        input
            .commands
            .contains(&PilotCommand::Set(Switch::Airbrake, true))
    );
    assert!(
        input
            .commands
            .contains(&PilotCommand::Set(Switch::Burner, false))
    );
    // The loaded limit is 0.61 G: every stick from about -0.24 aft gives
    // it, and the recovery asks for all of it with the stick full aft, not
    // the nose-down -0.24 of the replay.
    assert!(input.pitch > 0.99, "stick {}", input.pitch);
    let intent = actor.trace().fly.as_ref().unwrap().intent.unwrap();
    assert!(intent.flight_path_pitch_deg >= envelope::RECOVERY_PITCH_DEG);
    assert_eq!(intent.bank, crate::ai::motion::Bank::Explicit(0));
    assert!(!intent.afterburner);
}

#[test]
fn the_actor_recovers_and_comes_back_inside_its_margins() {
    let mut mission = lone(EDGE + 20., -5.);
    let mut recovering = 0;
    let mut lowest = f64::MAX;
    for _ in 0..(120 * 60) {
        step(&mut mission);
        let actor = mission.actor(1).unwrap();
        assert!(actor.alive(), "lost at {:?}", actor.flight().position);
        recovering += usize::from(recovery_of(actor).is_some());
        lowest = lowest.min(actor.flight().position[1]);
    }
    let actor = mission.actor(1).unwrap();
    let f = actor.flight();
    assert!(
        recovering > 0 && recovering < 120 * 20,
        "{recovering} ticks"
    );
    assert!(recovery_of(actor).is_none());
    assert!(!f.brake_out, "the airbrake stayed out");
    assert!(
        f.positive_g_limit_at(f.speed) >= 1.2,
        "g limit {}",
        f.positive_g_limit_at(f.speed)
    );
    // Back to its planned top speed, which sits under the G edge at the
    // altitude it recovered at (the rows widen lower down).
    let planned = super::speed_limits_of(f).maximum.0;
    let edge = envelope::g_edge_fps(f).unwrap();
    assert!(f.speed <= planned + 5., "{} over {planned}", f.speed);
    assert!(planned <= edge * (1. - envelope::EDGE_SPEED_MARGIN) + 1e-9);
    assert!(lowest > 10_000., "lowest {lowest}");
    assert!(f.overspeed_ratio().unwrap() < envelope::OVERSPEED_PLAN_RATIO);
}

#[test]
fn at_full_power_inside_the_margin_the_actor_never_reaches_the_edge() {
    // The replay: straight flight at the planned top speed. The plan now
    // sits 4 percent under the G edge, so no recovery is needed at all.
    let mut mission = lone(EDGE * 0.95, 0.);
    for _ in 0..(120 * 90) {
        step(&mut mission);
        let actor = mission.actor(1).unwrap();
        let f = actor.flight();
        assert!(actor.alive());
        assert!(
            recovery_of(actor).is_none(),
            "recovered at {} ft/s",
            f.speed
        );
        assert!(f.speed < EDGE, "{}", f.speed);
    }
}

#[test]
fn near_overspeed_the_actor_recovers_on_the_hybrid_too() {
    let mut mission = AiMission::new();
    let mut s = setup(1, 1, 0, [0., 12_000., 0.], 0.);
    s.flight = envelope::edge_state(1680. * 0.99, true);
    mission.push(AiActor::new(s).unwrap());
    step(&mut mission);
    let actor = mission.actor(1).unwrap();
    let r = recovery_of(actor).expect("no recovery near overspeed");
    assert_eq!(r.reason, Reason::Overspeed);
    assert_eq!(actor.last_input().throttle, Some(0.));
}
