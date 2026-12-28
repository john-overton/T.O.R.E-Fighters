//! The follow-through (docs/spec/ai-strike.md, "Update FOLLOW-THROUGH";
//! John, 2026-12-27): only the rounds a target needs, the watch, what comes
//! after it, winchester and the egress. Synthetic pictures and solutions
//! only; the host's part (which rounds fly at what) is played by hand.
use super::super::tests::*;
use super::*;
use crate::ai::awareness::ground::{GroundPicture, Subjects};
use crate::ai::engagement::{StrikeObjective, StrikeRole};
use crate::ai::helicopter_threat::Ring;
use crate::checkpoint::{Models, from_bytes, to_bytes};
use crate::combat::sight::Gimbal;

const OTHER: u32 = 0x5000_0002;
/// John's replay of 2026-12-24: the B-52 fired at the factory from 10 nm.
const FAR_TARGET_AT: Vector = [0., 0., 60_000.];

/// A B-52-like heavy at 20,000 ft, 10 nm south of a factory, twelve radar
/// missiles on its pylons and the seeker locked (due) on it.
fn heavy_world() -> World {
    let mut inputs = inputs(
        vec![Store {
            rounds: 12,
            ..store(1, StoreKind::RadarAgm)
        }],
        None,
    );
    inputs.class = StrikeClass::Heavy;
    inputs.solution = Some(locked(FAR_TARGET_AT));
    World {
        own: own([0., 20_000., 0.], 700.),
        picture: picture(&[ground(TARGET, FAR_TARGET_AT, 0x200, None)], Vec::new()),
        inputs,
    }
}

fn locked(at: Vector) -> Solution {
    Solution {
        impact: None,
        ..solution(at, at, true)
    }
}

/// The host after a release: one more of its rounds flies at `target`.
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

/// Steps `strike` from `from` to `to`, the host debiting a store for each
/// release and putting the round in flight (`covers` rounds destroy the
/// target); returns the releases.
fn run(strike: &mut Strike, world: &mut World, from: u64, to: u64, covers: u32) -> u32 {
    let mut released = 0;
    for tick in from..to {
        let order = strike.step(&world.context(tick));
        if order.release.is_some() {
            released += 1;
            world.inputs.stores[0].rounds -= 1;
            flying(world, TARGET, released, released >= covers);
        }
    }
    released
}

#[test]
fn the_heavy_fires_one_round_at_a_target_one_destroys_and_watches_it_regression() {
    // Before 0.2.3 the in-flight test read a guidance the AI's round never
    // had, so the B-52 already past its exit distance went Attack, Exit,
    // Turn back, Attack every two ticks and fired eleven AGM-84E in 0.5 s.
    let mut world = heavy_world();
    let mut strike = Strike::new(3);
    let released = run(&mut strike, &mut world, 0, 120 * 10, 1);
    assert_eq!(released, 1);
    assert_eq!(strike.phase(), Phase::Assess);
    assert_eq!(strike.target(), Some(TARGET));
    assert_eq!(strike.pass_number(), 1, "no new pass while the round flies");
}

#[test]
fn a_target_that_needs_two_rounds_gets_two_at_the_stores_cadence() {
    // A ship: one round does not sink it, two do.
    let mut world = heavy_world();
    let mut strike = Strike::new(3);
    let mut ticks = Vec::new();
    for tick in 0..120 * 10 {
        let order = strike.step(&world.context(tick));
        if order.release.is_some() {
            ticks.push(tick);
            world.inputs.stores[0].rounds -= 1;
            let n = ticks.len() as u32;
            flying(&mut world, TARGET, n, n >= 2);
        }
    }
    assert_eq!(ticks.len(), 2);
    assert_eq!(ticks[1] - ticks[0], 30, "the store's cadence");
    assert_eq!(strike.phase(), Phase::Assess);
}

#[test]
fn a_miss_is_followed_by_a_second_shot() {
    let mut world = heavy_world();
    let mut strike = Strike::new(3);
    assert_eq!(run(&mut strike, &mut world, 0, 120 * 5, 1), 1);
    assert_eq!(strike.phase(), Phase::Assess);
    // The round lands and misses: nothing flies, the factory stands.
    flying(&mut world, TARGET, 0, false);
    strike.step(&world.context(120 * 5));
    assert_eq!(strike.phase(), Phase::TurnBack);
    world.own.heading_deg = 0.;
    let second = run(&mut strike, &mut world, 120 * 5 + 1, 120 * 10, 1);
    assert_eq!(second, 1);
    assert_eq!(strike.pass_number(), 2);
}

#[test]
fn another_target_is_attacked_while_the_round_flies_and_with_none_left_it_goes_home() {
    let other_at = [20_000., 0., 60_000.];
    let subjects = [
        ground(TARGET, FAR_TARGET_AT, 0x200, None),
        ground(OTHER, other_at, 0x200, None),
    ];
    let mut briefed = GroundPicture::new(StrikeRole::Strike);
    briefed.set_objective(StrikeObjective {
        targets: vec![TARGET, OTHER],
        defenses: Vec::new(),
        point: Some(FAR_TARGET_AT),
    });
    briefed.rebuild(0, Vec::new(), &Subjects::new(&subjects), Vec::new());
    let mut world = heavy_world();
    world.picture = briefed;
    let mut strike = Strike::new(3);
    let mut released = 0;
    if strike.step(&world.context(0)).release.is_some() {
        released += 1;
        world.inputs.stores[0].rounds -= 1;
    }
    let picked = strike.target().expect("a target");
    let (next, next_at) = if picked == TARGET {
        (OTHER, other_at)
    } else {
        (TARGET, FAR_TARGET_AT)
    };
    let picked_at = if picked == TARGET {
        FAR_TARGET_AT
    } else {
        other_at
    };
    world.inputs.solution = Some(Solution {
        target: picked,
        ..locked(picked_at)
    });
    if released > 0 {
        flying(&mut world, picked, 1, true);
    }
    for tick in 1..40 {
        if strike.step(&world.context(tick)).release.is_some() {
            released += 1;
            world.inputs.stores[0].rounds -= 1;
            flying(&mut world, picked, 1, true);
        }
    }
    assert_eq!(released, 1);
    // Its round flies at the first; the other needs one: it goes for it
    // at once rather than watching.
    assert!(
        matches!(strike.phase(), Phase::TurnBack | Phase::Attack),
        "{:?}",
        strike.phase()
    );
    assert_eq!(strike.target(), Some(next));
    // Both destroyed, nothing flying, no ring: home at once.
    world.inputs.in_flight.clear();
    let mut a = ground(picked, picked_at, 0x200, None);
    a.object.destroyed = true;
    let mut b = ground(next, next_at, 0x200, None);
    b.object.destroyed = true;
    world
        .picture
        .rebuild(0, Vec::new(), &Subjects::new(&[a, b]), Vec::new());
    world.inputs.solution = None;
    world.own.heading_deg = bearing_deg(world.own.position, next_at);
    strike.step(&world.context(40));
    assert!(strike.home(), "{:?}", strike.phase());
}

#[test]
fn a_destroyed_target_after_the_watch_is_followed_by_home_when_none_is_left() {
    let mut world = heavy_world();
    let mut strike = Strike::new(3);
    assert_eq!(run(&mut strike, &mut world, 0, 120 * 5, 1), 1);
    assert_eq!(strike.phase(), Phase::Assess);
    flying(&mut world, TARGET, 0, false);
    world.inputs.solution = Some(Solution {
        target_alive: false,
        ..locked(FAR_TARGET_AT)
    });
    strike.step(&world.context(120 * 5));
    assert!(strike.home(), "{:?}", strike.phase());
}

#[test]
fn a_striker_that_is_done_waits_outside_the_rings_for_its_wing() {
    let mut world = heavy_world();
    world.inputs.stores[0].rounds = 1;
    let mut strike = Strike::new(3);
    let busy = |tick: u64, world: &World, strike: &mut Strike, busy: bool| {
        let mut cx = world.context(tick);
        cx.wing.busy = busy;
        strike.step(&cx)
    };
    let mut released = 0;
    for tick in 0..40 {
        if busy(tick, &world, &mut strike, true).release.is_some() {
            released += 1;
            world.inputs.stores[0].rounds = 0;
            flying(&mut world, TARGET, 1, true);
        }
    }
    assert_eq!(released, 1);
    // Winchester, no ring about it, but a wing mate still strikes: it
    // circles where it is.
    assert_eq!(strike.phase(), Phase::Egress);
    let steer = busy(40, &world, &mut strike, true)
        .steer
        .expect("it circles");
    assert_eq!(steer.speed, level_speed(&world.context(40)));
    assert!(!strike.home());
    // The mate is done: home together.
    busy(41, &world, &mut strike, false);
    assert!(strike.home());
}

#[test]
fn a_covered_target_is_not_taken_and_the_striker_watches_instead() {
    let mut world = heavy_world();
    flying(&mut world, TARGET, 0, true);
    let mut strike = Strike::new(3);
    let order = strike.step(&world.context(0));
    assert!(order.release.is_none());
    assert_eq!(
        strike.phase(),
        Phase::Assess,
        "a wing mate's rounds fly at it"
    );
    // They land and destroy it: nothing left, home.
    flying(&mut world, TARGET, 0, false);
    let mut fallen = ground(TARGET, FAR_TARGET_AT, 0x200, None);
    fallen.object.destroyed = true;
    world.picture = picture(&[fallen], Vec::new());
    strike.step(&world.context(ASSESS_SETTLE_TICKS));
    assert!(strike.home());
}

#[test]
fn winchester_on_a_fire_and_forget_round_with_no_ring_goes_straight_home() {
    let mut world = heavy_world();
    world.inputs.stores[0].rounds = 1;
    let mut strike = Strike::new(3);
    assert_eq!(run(&mut strike, &mut world, 0, 40, 1), 1);
    assert!(strike.home(), "{:?}", strike.phase());
}

/// A SAM site 20,000 ft east of the striker with a 40,000 ft ring: the
/// striker stands inside it, the target outside.
fn ringed(world: &mut World) -> Vector {
    let site_at = [20_000., 0., 0.];
    let subjects = [
        ground(TARGET, FAR_TARGET_AT, 0x200, None),
        ground(0x5000_0009, site_at, CLASS_SAM, site(38_000., 0., true)),
    ];
    world.picture = picture(&subjects, vec![0x5000_0009]);
    site_at
}

#[test]
fn winchester_inside_a_known_ring_egresses_the_shortest_way_out_before_home() {
    let mut world = heavy_world();
    let site_at = ringed(&mut world);
    world.inputs.stores[0].rounds = 1;
    let mut strike = Strike::new(3);
    assert_eq!(run(&mut strike, &mut world, 0, 40, 1), 1);
    assert_eq!(strike.phase(), Phase::Egress);
    // Straight away from the site: west.
    let steer = strike
        .step(&world.context(40))
        .steer
        .expect("the egress flies");
    assert!(
        (steer.heading_deg - 270.).abs() < 1e-9,
        "{}",
        steer.heading_deg
    );
    assert_eq!(steer.speed, SpeedRequest::Maximum);
    // Still inside: still out.
    world.own.position = [-10_000., 20_000., 0.];
    strike.step(&world.context(60));
    assert_eq!(strike.phase(), Phase::Egress);
    // Outside the ring: home, and the landing may begin.
    world.own.position = [-25_000., 20_000., 0.];
    strike.step(&world.context(120));
    assert!(strike.home());
    let _ = site_at;
}

#[test]
fn winchester_on_its_own_laser_bomb_guides_it_to_impact_then_egresses() {
    let mut world = quiet_world();
    world.inputs = inputs(
        vec![Store {
            rounds: 1,
            ..store(2, StoreKind::Laser)
        }],
        None,
    );
    world.inputs.designator = true;
    world.inputs.lase = LaseInputs {
        sensor: Some(LaseSensor {
            gimbal: Gimbal::Hemisphere,
            reach_ft: 60_760.,
        }),
        target: Some((TARGET_AT, true)),
        ..LaseInputs::default()
    };
    world.own = own([0., 8_000., 6_000.], 600.);
    world.inputs.solution = Some(Solution {
        station: StationId(2),
        ..solution(TARGET_AT, [0., 0., 0.], true)
    });
    let mut strike = Strike::new(9);
    let first = strike.step(&world.context(0)).release.is_some();
    assert!(first || strike.step(&world.context(30)).release.is_some());
    assert_eq!(strike.phase(), Phase::Lase, "it guides its bomb");
    world.inputs.stores[0].rounds = 0;
    world.inputs.lase.own_flight = true;
    for tick in 31..120 * 20 {
        strike.step(&world.context(tick));
        assert_eq!(strike.phase(), Phase::Lase, "{tick}");
    }
    // Down: no exit and turn back, home (no ring about it).
    world.inputs.lase.own_flight = false;
    strike.step(&world.context(120 * 20));
    assert!(strike.home(), "{:?}", strike.phase());
}

#[test]
fn a_known_sam_over_the_target_sends_an_unguided_striker_home_at_its_turn_back() {
    // A bomb pass is over; at the exit distance the striker finds a known
    // missile site covering the target: not safe to go on, home now.
    let mut world = quiet_world();
    let subjects = [
        ground(TARGET, TARGET_AT, 0x200, None),
        ground(
            0x5000_0009,
            [0., 0., 30_000.],
            CLASS_SAM,
            site(20_000., 0., true),
        ),
    ];
    let mut strike = Strike::new(9);
    strike.step(&world.context(0));
    strike.exit(&world.context(1));
    world.picture = picture(&subjects, vec![0x5000_0009]);
    world.own.position = [0., 6_000., -40_000.];
    world.own.heading_deg = 180.;
    strike.step(&world.context(120 * 60));
    assert!(strike.home(), "{:?}", strike.phase());
    // With no site it turns back as before.
    let mut world = quiet_world();
    let mut strike = Strike::new(9);
    strike.step(&world.context(0));
    strike.exit(&world.context(1));
    world.own.position = [0., 6_000., -40_000.];
    strike.step(&world.context(120 * 60));
    assert_eq!(strike.phase(), Phase::TurnBack);
}

#[test]
fn the_way_out_is_the_shortest_and_kept_against_a_near_equal() {
    let ring = Ring {
        id: 1,
        centre: [0., 0., 0.],
        radius_ft: 10_000.,
    };
    // East of the centre: due east, 8,000 ft.
    let (heading, distance) = escape_heading(&[ring], [2_000., 0., 0.], 0., None).unwrap();
    assert_eq!(heading, 90.);
    assert!((distance - 8_000.).abs() <= EGRESS_WALK_FT);
    // Outside: none.
    assert!(escape_heading(&[ring], [12_000., 0., 0.], 0., None).is_none());
    // A way being flown that is nearly as short is kept.
    let (kept, _) = escape_heading(&[ring], [2_000., 0., 0.], 0., Some(80.)).unwrap();
    assert_eq!(kept, 80.);
    // Two rings side by side: the way out leaves both.
    let east = Ring {
        id: 2,
        centre: [15_000., 0., 0.],
        radius_ft: 10_000.,
    };
    let (heading, _) = escape_heading(&[ring, east], [7_000., 0., 0.], 0., None).unwrap();
    assert!(heading == 0. || heading == 180., "{heading}");
}

#[test]
fn a_watch_and_an_egress_round_trip_through_a_checkpoint() {
    let models = Models::default();
    for winchester in [false, true] {
        let mut world = heavy_world();
        if winchester {
            ringed(&mut world);
            world.inputs.stores[0].rounds = 1;
        }
        let mut strike = Strike::new(3);
        run(&mut strike, &mut world, 0, 60, 1);
        assert_eq!(
            strike.phase(),
            if winchester {
                Phase::Egress
            } else {
                Phase::Assess
            }
        );
        let mut restored: Strike =
            from_bytes(&to_bytes(&strike, &models).unwrap(), &models).unwrap();
        assert_eq!(restored, strike);
        for tick in 60..200 {
            let a = strike.step(&world.context(tick));
            let b = restored.step(&world.context(tick));
            assert_eq!(a, b, "{tick}");
        }
    }
}

#[test]
fn helicopters_and_takeovers_keep_their_own_rules() {
    let mut world = heavy_world();
    world.inputs.class = StrikeClass::Helicopter;
    let strike = Strike::new(3);
    assert!(!strike.follows_through(&world.context(0)));
    world.inputs.class = StrikeClass::Gunship;
    assert!(!strike.follows_through(&world.context(0)));
    world.inputs.class = StrikeClass::Fighter;
    assert!(strike.follows_through(&world.context(0)));
}
