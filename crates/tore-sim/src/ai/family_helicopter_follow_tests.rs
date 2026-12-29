//! A helicopter's follow-through (docs/spec/ai-strike.md, "Update
//! HELICOPTER FOLLOW-THROUGH"; John, 2026-12-27): its own rounds seen under
//! `Rules::Energy`, only what the target needs, the watch, the attack
//! again, winchester, the egress and the wing. Synthetic pictures and
//! solutions only; the host's part (which rounds fly at what) is played by
//! hand.
use super::super::super::tests::{
    TARGET, TARGET_AT, World, ground, inputs, own, picture, site, solution,
};
use super::super::super::{InFlight, Order, Phase, Segment, Store, StoreKind, Strike};
use super::*;
use crate::ai::awareness::ground::{GroundPicture, Subjects};
use crate::ai::engagement::{StrikeObjective, StrikeRole};
use crate::ai::weapon_service::StationId;
use crate::checkpoint::{Models, from_bytes, to_bytes};

const OTHER: u32 = 0x5000_0002;
const OTHER_AT: Vector = [8_000., 0., 30_000.];

fn store(kind: StoreKind, rounds: u32) -> Store {
    Store {
        station: StationId(1),
        kind,
        rounds,
        cadence_ticks: 30,
        fire_range_ft: 10_000.,
        look_deg: 180.,
        minimum_range_ft: 500.,
        maximum_range_ft: 18_000.,
        round_speed_fps: None,
        release_speed_share: 1.,
        bomb_body: Default::default(),
        fuze_arm_s: 0.,
        frag_radius_ft: 0.,
        falls_free: false,
        flight: None,
        bay: false,
    }
}

/// A Mi-24 at 1,500 ft, 24,000 ft south of the truck, heading north, with
/// `rounds` of `kind`.
fn world(kind: StoreKind, rounds: u32) -> World {
    let mut inputs = inputs(vec![store(kind, rounds)], None);
    inputs.class = StrikeClass::Helicopter;
    World {
        own: own([0., 1_500., 0.], 200.),
        picture: picture(&[ground(TARGET, TARGET_AT, 0x200, None)], Vec::new()),
        inputs,
    }
}

/// The host's count of the rounds flying at `target`.
fn flying(world: &mut World, target: u32, own: u32, covered: bool) {
    world.inputs.in_flight.retain(|f| f.target != target);
    if own > 0 || covered {
        world.inputs.in_flight.push(InFlight {
            target,
            own,
            covered,
        });
        world.inputs.in_flight.sort_by_key(|f| f.target);
    }
}

/// The choice and the pop-up's pull 9,000 ft short of the target, the
/// shot due: the next step may release.
fn into_the_pull(strike: &mut Strike, world: &mut World) {
    strike.step(&world.context(1));
    assert_eq!(strike.phase(), Phase::Attack);
    world.own.position = [0., 1_500., TARGET_AT[2] - 9_000.];
    strike.step(&world.context(2));
    assert_eq!(strike.segment(), Segment::Pull);
    world.inputs.solution = Some(solution(TARGET_AT, TARGET_AT, true));
}

/// Steps from `from` to `to`, the host debiting the store for each release
/// and putting the round in flight (`covers` of its rounds destroy the
/// target); returns the ticks of the releases.
fn run(strike: &mut Strike, world: &mut World, from: u64, to: u64, covers: u32) -> Vec<u64> {
    let mut ticks = Vec::new();
    for tick in from..to {
        let order = strike.step(&world.context(tick));
        if order.release.is_some() {
            ticks.push(tick);
            world.inputs.stores[0].rounds -= 1;
            let n = ticks.len() as u32;
            flying(world, TARGET, n, n >= covers);
        }
    }
    ticks
}

/// Out past the exit's end, nose on the target: the turn back chooses.
fn past_the_exit(world: &mut World) {
    world.own.position = [0., 1_500., TARGET_AT[2] - 30_000.];
    world.own.heading_deg = 0.;
}

#[test]
fn it_sees_its_own_seeker_round_under_energy_and_fires_one_that_destroys() {
    // Under Rules::Energy the seeker round has no guidance, so the host's
    // guidance test (guided_in_flight) stays false; the count sees it.
    let mut world = world(StoreKind::Seeker, 4);
    let mut strike = Strike::new(3);
    into_the_pull(&mut strike, &mut world);
    let ticks = run(&mut strike, &mut world, 3, 3 + 120 * 5, 1);
    assert_eq!(ticks, vec![3], "one round, the one it needs");
    assert_eq!(strike.phase(), Phase::Exit, "fire and forget: it leaves");
}

#[test]
fn a_target_that_needs_two_rounds_gets_two_at_the_stores_cadence_and_no_guide() {
    let mut world = world(StoreKind::Seeker, 4);
    let mut strike = Strike::new(3);
    into_the_pull(&mut strike, &mut world);
    let order_tick = 3;
    let mut ticks = Vec::new();
    for tick in order_tick..order_tick + 120 * 5 {
        let order = strike.step(&world.context(tick));
        if order.release.is_some() {
            ticks.push(tick);
            // A fire-and-forget round is not guided: no guide segment.
            assert_ne!(strike.segment(), Segment::Guide);
            world.inputs.stores[0].rounds -= 1;
            let n = ticks.len() as u32;
            flying(&mut world, TARGET, n, n >= 2);
        }
    }
    assert_eq!(ticks, vec![3, 33], "two, at the store's cadence");
    assert_eq!(strike.phase(), Phase::Exit);
}

#[test]
fn the_at2_is_held_to_impact_on_the_count_and_one_leaves_a_pass() {
    // The AT-2's command link: one round a pass, the line held while the
    // count says it flies even with the guidance test false.
    let mut world = world(StoreKind::Command, 4);
    let mut strike = Strike::new(3);
    into_the_pull(&mut strike, &mut world);
    let order = strike.step(&world.context(3));
    assert!(order.release.is_some());
    assert_eq!(strike.segment(), Segment::Guide);
    world.inputs.stores[0].rounds -= 1;
    flying(&mut world, TARGET, 1, false);
    for tick in 4..600 {
        let order = strike.step(&world.context(tick));
        assert!(order.release.is_none(), "one a pass, tick {tick}");
        assert_eq!(strike.segment(), Segment::Guide, "tick {tick}");
    }
    flying(&mut world, TARGET, 0, false);
    strike.step(&world.context(600));
    assert_eq!(strike.phase(), Phase::Exit);
}

#[test]
fn it_watches_its_round_land_and_attacks_again_after_a_miss() {
    let mut world = world(StoreKind::Seeker, 4);
    let mut strike = Strike::new(3);
    into_the_pull(&mut strike, &mut world);
    assert_eq!(run(&mut strike, &mut world, 3, 200, 1).len(), 1);
    assert_eq!(strike.phase(), Phase::Exit);
    // At the exit's end the round still flies: it turns back, and with
    // nothing else needing a round it watches on the hold-off's circle.
    past_the_exit(&mut world);
    strike.step(&world.context(200));
    assert_eq!(strike.phase(), Phase::TurnBack);
    let order = strike.step(&world.context(201));
    assert_eq!(strike.phase(), Phase::Assess);
    assert_eq!(strike.target(), Some(TARGET));
    assert!(order.release.is_none());
    let circle = order.steer.expect("it circles");
    assert_eq!(
        circle.speed,
        SpeedRequest::Explicit(crate::ai::helicopter_defense::strike_speed(
            &world.own.limits
        ))
    );
    for tick in 202..400 {
        strike.step(&world.context(tick));
        assert_eq!(strike.phase(), Phase::Assess, "tick {tick}");
    }
    // The round misses: nothing flies and the truck stands. Again.
    flying(&mut world, TARGET, 0, false);
    strike.step(&world.context(400));
    assert_eq!(strike.phase(), Phase::Attack);
    assert_eq!(strike.target(), Some(TARGET));
    assert_eq!(strike.pass_number(), 2);
}

#[test]
fn a_destroyed_target_is_followed_by_the_next_then_home() {
    let mut world = world(StoreKind::Seeker, 4);
    let mut briefed = GroundPicture::new(StrikeRole::Strike);
    briefed.set_objective(StrikeObjective {
        targets: vec![TARGET, OTHER],
        defenses: Vec::new(),
        point: Some(TARGET_AT),
    });
    briefed.rebuild(
        0,
        Vec::new(),
        &Subjects::new(&[
            ground(TARGET, TARGET_AT, 0x200, None),
            ground(OTHER, OTHER_AT, 0x200, None),
        ]),
        Vec::new(),
    );
    world.picture = briefed;
    let mut strike = Strike::new(3);
    strike.step(&world.context(1));
    let first = strike.target().expect("a target");
    // Its round flies at the first: the choice takes the other meanwhile.
    flying(&mut world, first, 1, true);
    strike.enter(Phase::TurnBack, 2);
    world.own.heading_deg = bearing_deg(
        world.own.position,
        if first == TARGET { TARGET_AT } else { OTHER_AT },
    );
    strike.step(&world.context(2));
    let second = strike.target().expect("the other");
    assert_ne!(second, first);
    assert_eq!(strike.phase(), Phase::Attack);
    // Both destroyed and nothing flying: home, no ring about it.
    let mut a = ground(TARGET, TARGET_AT, 0x200, None);
    a.object.destroyed = true;
    let mut b = ground(OTHER, OTHER_AT, 0x200, None);
    b.object.destroyed = true;
    world
        .picture
        .rebuild(0, Vec::new(), &Subjects::new(&[a, b]), Vec::new());
    world.inputs.in_flight.clear();
    strike.enter(Phase::TurnBack, 3);
    strike.step(&world.context(3));
    assert_eq!(strike.phase(), Phase::Home);
}

#[test]
fn a_target_a_wing_mates_rounds_cover_gets_none_and_is_watched() {
    let mut world = world(StoreKind::Seeker, 4);
    flying(&mut world, TARGET, 0, true);
    let mut strike = Strike::new(3);
    strike.step(&world.context(1));
    assert_eq!(strike.phase(), Phase::Assess);
    world.own.position = [0., 1_500., TARGET_AT[2] - 9_000.];
    world.inputs.solution = Some(solution(TARGET_AT, TARGET_AT, true));
    for tick in 2..300 {
        assert!(strike.step(&world.context(tick)).release.is_none());
    }
    // The mate's round misses: it takes the target itself.
    flying(&mut world, TARGET, 0, false);
    strike.step(&world.context(300));
    assert_eq!(strike.phase(), Phase::Attack);
}

#[test]
fn covered_by_a_mates_round_during_its_approach_it_holds_its_fire() {
    let mut world = world(StoreKind::Seeker, 4);
    let mut strike = Strike::new(3);
    into_the_pull(&mut strike, &mut world);
    flying(&mut world, TARGET, 0, true);
    let order = strike.step(&world.context(3));
    assert!(order.release.is_none());
    assert_eq!(strike.phase(), Phase::Assess);
}

#[test]
fn winchester_with_a_fire_and_forget_round_it_leaves_and_goes_home_without_turning_back() {
    let mut world = world(StoreKind::Seeker, 1);
    let mut strike = Strike::new(3);
    into_the_pull(&mut strike, &mut world);
    // One round that will not do it alone: the store is empty all the same.
    assert_eq!(run(&mut strike, &mut world, 3, 200, 2).len(), 1);
    assert_eq!(strike.phase(), Phase::Exit, "it leaves at once");
    past_the_exit(&mut world);
    strike.step(&world.context(200));
    assert_eq!(strike.phase(), Phase::Home, "no turn back over the target");
}

#[test]
fn winchester_with_its_at2_it_guides_to_impact_then_leaves_and_goes_home() {
    let mut world = world(StoreKind::Command, 1);
    let mut strike = Strike::new(3);
    into_the_pull(&mut strike, &mut world);
    assert!(strike.step(&world.context(3)).release.is_some());
    world.inputs.stores[0].rounds = 0;
    flying(&mut world, TARGET, 1, false);
    for tick in 4..400 {
        strike.step(&world.context(tick));
        assert_eq!(strike.segment(), Segment::Guide, "stays to impact");
    }
    flying(&mut world, TARGET, 0, false);
    strike.step(&world.context(400));
    assert_eq!(strike.phase(), Phase::Exit);
    past_the_exit(&mut world);
    strike.step(&world.context(401));
    assert_eq!(strike.phase(), Phase::Home);
}

#[test]
fn done_with_a_wing_mate_still_on_the_strike_it_waits_on_the_circle() {
    let mut world = world(StoreKind::Seeker, 1);
    let mut strike = Strike::new(3);
    let step = |strike: &mut Strike, world: &World, tick: u64, busy: bool| -> Order {
        let mut cx = world.context(tick);
        cx.wing.busy = busy;
        strike.step(&cx)
    };
    step(&mut strike, &world, 1, true);
    world.own.position = [0., 1_500., TARGET_AT[2] - 9_000.];
    step(&mut strike, &world, 2, true);
    world.inputs.solution = Some(solution(TARGET_AT, TARGET_AT, true));
    assert!(step(&mut strike, &world, 3, true).release.is_some());
    world.inputs.stores[0].rounds = 0;
    flying(&mut world, TARGET, 1, true);
    for tick in 4..100 {
        step(&mut strike, &world, tick, true);
    }
    assert_eq!(strike.phase(), Phase::Exit);
    past_the_exit(&mut world);
    let order = step(&mut strike, &world, 100, true);
    assert_eq!(strike.phase(), Phase::Egress);
    assert!(!strike.on_strike(), "a waiting mate holds no one up");
    let order = if order.steer.is_some() {
        order
    } else {
        step(&mut strike, &world, 101, true)
    };
    assert!(order.steer.is_some(), "it circles");
    for tick in 102..300 {
        step(&mut strike, &world, tick, true);
        assert_eq!(strike.phase(), Phase::Egress, "tick {tick}");
    }
    step(&mut strike, &world, 300, false);
    assert_eq!(strike.phase(), Phase::Home, "home with the last one");
}

#[test]
fn going_home_inside_a_known_ring_it_leaves_by_the_shortest_way_first() {
    // A SAM 6,000 ft east of where it is, reaching 10,000 ft (its ring
    // 12,000 ft with the margin).
    let mut world = world(StoreKind::Seeker, 0);
    let sam_at = [6_000., 0., 0.];
    let sam = 0x5000_0009;
    world.picture = picture(
        &[
            ground(TARGET, TARGET_AT, 0x200, None),
            ground(sam, sam_at, 0x1000, site(10_000., 0., true)),
        ],
        vec![sam],
    );
    world.own.heading_deg = 90.;
    let mut strike = Strike::new(3);
    go_home(&mut strike, &world.context(1));
    assert_eq!(strike.phase(), Phase::Egress);
    let order = strike.step(&world.context(2));
    let out = order.steer.expect("it steers out");
    // Straight away from the site: west.
    assert!(
        angle_difference(out.heading_deg, 270.).abs() < 1e-6,
        "{}",
        out.heading_deg
    );
    assert_eq!(order.activity, Some(Activity::ReturningToBase));
    // Outside the ring: home.
    world.own.position = [-7_000., 1_500., 0.];
    strike.step(&world.context(3));
    assert_eq!(strike.phase(), Phase::Home);
}

#[test]
fn the_watch_and_the_egress_round_trip_through_a_checkpoint() {
    let models = Models::default();
    let mut world = world(StoreKind::Seeker, 4);
    flying(&mut world, TARGET, 0, true);
    let mut strike = Strike::new(3);
    strike.step(&world.context(1));
    assert_eq!(strike.phase(), Phase::Assess);
    let mut twin: Strike = from_bytes(&to_bytes(&strike, &models).unwrap(), &models).unwrap();
    assert_eq!(twin, strike);
    for tick in 2..200 {
        assert_eq!(
            strike.step(&world.context(tick)),
            twin.step(&world.context(tick))
        );
    }
    let mut cx = world.context(200);
    cx.wing.busy = true;
    go_home(&mut strike, &cx);
    strike.step(&cx);
    assert_eq!(strike.phase(), Phase::Egress);
    let mut twin: Strike = from_bytes(&to_bytes(&strike, &models).unwrap(), &models).unwrap();
    assert_eq!(twin, strike);
    for tick in 201..300 {
        let mut cx = world.context(tick);
        cx.wing.busy = true;
        assert_eq!(strike.step(&cx), twin.step(&cx));
    }
}

#[test]
fn the_gunship_keeps_its_own_rules() {
    let mut world = world(StoreKind::Seeker, 4);
    let strike = Strike::new(3);
    assert!(follows(&strike, &world.context(0)));
    world.inputs.class = StrikeClass::Gunship;
    assert!(!follows(&strike, &world.context(0)));
}
