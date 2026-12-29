//! The AI's jammer review in the world's tick (SAM-2, 2026-11-16,
//! docs/radar.md "Update SAM-2 (2026-11-16)"): the decision lands on the
//! combat row at each review and holds between reviews.
use super::tick_tests::mission;
use super::*;
use tore_sim::sensors::{Generation, JammerProfile, self_protection::REVIEW_TICKS};

fn b52_ecm() -> JammerProfile {
    JammerProfile {
        record: "B52.ECM".into(),
        generation: Generation::Transitional,
        strength: 0.30,
        band: 0,
        radio_frequency: true,
    }
}

fn row(world: &World, id: u32) -> &tore_sim::combat::live::Target {
    world
        .combat
        .state
        .targets
        .iter()
        .find(|t| t.id == id)
        .unwrap()
}

#[test]
fn a_surface_radar_lock_switches_an_ai_jammer_on_at_the_review_and_it_holds_between() {
    let mut world = mission();
    let id = world.ai_wings.as_ref().unwrap().slots()[0].id;
    world
        .combat
        .state
        .targets
        .iter_mut()
        .find(|t| t.id == id)
        .unwrap()
        .jammer = Some(b52_ecm());
    // A surface radar locks it (as the last surface tick left the locks).
    world.combat.surface.locks.push((id, 3));
    assert!(world.tick().is_multiple_of(REVIEW_TICKS));
    world.step_ai_jammers();
    assert!(row(&world, id).jammer_active);
    let cues = world
        .jammer_review
        .iter()
        .find(|(i, _)| *i == id)
        .unwrap()
        .1;
    assert!(cues.locked && cues.jam());
    // Every reviewed aircraft's row holds what its cues say.
    for (plane, cues) in &world.jammer_review {
        assert_eq!(row(&world, *plane).jammer_active, cues.jam());
    }
    // An AI aircraft without a jammer never jams, locked or not.
    let other = world.ai_wings.as_ref().unwrap().slots()[1].id;
    world.combat.surface.locks.push((other, 3));
    world.step_ai_jammers();
    assert!(!row(&world, other).jammer_active);

    // Between reviews the row keeps its decision, lock or none.
    let mut out = TickOutput::default();
    let mut input = SeatInput {
        tick: world.tick(),
        ..SeatInput::default()
    };
    world.step(&[input.clone()], &mut out).unwrap();
    assert!(!world.tick().is_multiple_of(REVIEW_TICKS));
    world.combat.surface.locks.clear();
    world.step_ai_jammers();
    assert!(row(&world, id).jammer_active, "no review between");

    // With its engine stopped its jammer has no power at the next review.
    while !world.tick().is_multiple_of(REVIEW_TICKS) {
        input.tick = world.tick();
        world.step(&[input.clone()], &mut out).unwrap();
    }
    world.combat.surface.locks.push((id, 3));
    world
        .ai_wings
        .as_mut()
        .unwrap()
        .mission_mut()
        .actor_mut(id)
        .unwrap()
        .flight_mut()
        .engine = false;
    world.step_ai_jammers();
    assert!(!row(&world, id).jammer_active);
}
