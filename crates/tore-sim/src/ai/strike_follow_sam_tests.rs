//! A fixed-wing striker and the SAMs it knows (the coordinator's SAM check
//! of 2026-12-27; John: "If something can't be attacked due to SAM coverage
//! and the bomber is aware of it, it should try to escape at a safe
//! distance. If it can attack outside attack range that is fine"). A
//! B-52-like heavy with unguided bombs flown on a simple kinematic model
//! (the steer's heading at once, its speed held): a target a known SAM
//! covers is not attacked and the ring is not entered; one it can bomb from
//! outside is attacked; a SAM it does not know changes nothing; and the
//! watch's circle and the wait outside the rings bend round a ring.
use super::super::tests::*;
use super::*;
use crate::ai::awareness::ground::{GroundPicture, Subjects};
use crate::ai::engagement::{StrikeObjective, StrikeRole};
use crate::ai::helicopter_threat::Decision;

const SAM: u32 = 0x5000_0009;
const FACTORY_AT: Vector = [0., 0., 60_000.];
/// 4,000 ft beyond the factory on the line in.
const SAM_AT: Vector = [0., 0., 64_000.];
/// An SA-6-like launch reach against a signature-100 aircraft; with the
/// ring margin its ring is 77,000 ft.
const SA6_REACH_FT: f64 = 75_000.;
const BOMB_THROW_FT: f64 = 25_000.;

/// A heavy at 20,000 ft and 700 ft/s, `from_ft` south of the factory,
/// twelve bombs; a SAM of `reach_ft` beyond the factory, in its briefing
/// (`known`) or only in the world.
fn bomber(from_ft: f64, reach_ft: f64, known: bool) -> World {
    let mut inputs = inputs(
        vec![Store {
            rounds: 12,
            ..store(1, StoreKind::Bomb)
        }],
        None,
    );
    inputs.class = StrikeClass::Heavy;
    // Ordered onto the factory, the briefing's point on it: the ingress
    // flies there and chooses 10 nm out, or at a known ring's edge.
    let mut briefed = GroundPicture::new(StrikeRole::Strike);
    briefed.set_ordered(Some(TARGET));
    briefed.set_objective(StrikeObjective {
        targets: Vec::new(),
        defenses: if known { vec![SAM] } else { Vec::new() },
        point: Some(FACTORY_AT),
    });
    briefed.rebuild(
        0,
        Vec::new(),
        &Subjects::new(&[
            ground(TARGET, FACTORY_AT, 0x200, None),
            ground(SAM, SAM_AT, 0x1000, site(reach_ft, 0., true)),
        ]),
        Vec::new(),
    );
    World {
        own: own([0., 20_000., FACTORY_AT[2] - from_ft], 700.),
        picture: briefed,
        inputs,
    }
}

/// The host's bomb solution: the impact if released now, the throw ahead.
fn bomb_solution(world: &World) -> Solution {
    let b = world.own.heading_deg.to_radians();
    let p = world.own.position;
    Solution {
        impact: Some([
            p[0] + b.sin() * BOMB_THROW_FT,
            0.,
            p[2] + b.cos() * BOMB_THROW_FT,
        ]),
        ..solution(FACTORY_AT, FACTORY_AT, false)
    }
}

/// Flies `ticks` steps: the steer's heading at once, the speed held.
/// Returns the releases and the closest it came to the SAM.
fn fly(strike: &mut Strike, world: &mut World, ticks: u64) -> (u32, f64) {
    let mut released = 0;
    let mut closest = f64::INFINITY;
    for tick in 0..ticks {
        world.inputs.solution = Some(bomb_solution(world));
        let order = strike.step(&world.context(tick));
        if order.release.is_some() {
            released += 1;
        }
        if let Some(steer) = order.steer {
            world.own.heading_deg = steer.heading_deg;
        }
        let b = world.own.heading_deg.to_radians();
        let step = world.own.speed.0 / 120.;
        world.own.position[0] += b.sin() * step;
        world.own.position[2] += b.cos() * step;
        closest = closest.min(horizontal(world.own.position, SAM_AT));
    }
    (released, closest)
}

fn ring_ft() -> f64 {
    SA6_REACH_FT + threat::RING_MARGIN_FT
}

#[test]
fn a_bomber_does_not_enter_the_ring_of_a_known_sam_over_its_target_and_goes_home() {
    // 100,000 ft out: the ring's edge (77,000 ft from the site) is 27,000 ft
    // ahead, farther out than the 10 nm choice.
    let mut world = bomber(100_000., SA6_REACH_FT, true);
    let mut strike = Strike::new(3);
    let (released, closest) = fly(&mut strike, &mut world, 120 * 120);
    assert_eq!(released, 0);
    assert!(
        closest >= ring_ft(),
        "came {closest:.0} ft from the site, inside its {:.0} ft ring",
        ring_ft()
    );
    assert_eq!(
        strike.threat_call().map(|c| c.decision),
        Some(Decision::Home),
        "target defended, RTB"
    );
    assert!(strike.home(), "{:?}", strike.phase());
}

#[test]
fn inside_the_ring_when_it_learns_the_sam_it_leaves_by_the_shortest_way_out() {
    // 50,000 ft out: 54,000 ft from the site, well inside its ring.
    let mut world = bomber(50_000., SA6_REACH_FT, true);
    let mut strike = Strike::new(3);
    let mut last = horizontal(world.own.position, SAM_AT);
    for tick in 0..120 * 60 {
        world.inputs.solution = Some(bomb_solution(&world));
        let order = strike.step(&world.context(tick));
        assert!(order.release.is_none());
        if let Some(steer) = order.steer {
            world.own.heading_deg = steer.heading_deg;
        }
        let b = world.own.heading_deg.to_radians();
        world.own.position[0] += b.sin() * world.own.speed.0 / 120.;
        world.own.position[2] += b.cos() * world.own.speed.0 / 120.;
        let now = horizontal(world.own.position, SAM_AT);
        if tick > 0 && strike.phase() != Phase::Home {
            assert!(
                now >= last - 1e-6,
                "tick {tick}: deeper in, {now:.0} < {last:.0}"
            );
        }
        last = now;
        if strike.home() {
            break;
        }
    }
    assert!(strike.home(), "{:?}", strike.phase());
    assert!(last >= ring_ft(), "home only outside the ring: {last:.0}");
}

#[test]
fn a_sam_it_does_not_know_changes_nothing() {
    // The same site, in the world but neither briefed nor seen: the bomber
    // flies its pass on into the ring (no hidden knowledge).
    let mut world = bomber(100_000., SA6_REACH_FT, false);
    let mut strike = Strike::new(3);
    let (_, closest) = fly(&mut strike, &mut world, 120 * 60);
    assert!(closest < ring_ft(), "{closest:.0}");
    assert!(strike.threat_call().is_none());
}

#[test]
fn a_target_it_can_bomb_from_outside_a_small_ring_is_attacked() {
    // A short-range site (10,000 ft, its ring 12,000) 4,000 ft beyond the
    // factory: the level release 25,000 ft short, and the turn after it,
    // stand outside the ring.
    let mut world = bomber(100_000., 10_000., true);
    let mut strike = Strike::new(3);
    fly(&mut strike, &mut world, 120 * 60);
    assert!(strike.threat_call().is_none(), "{:?}", strike.threat_call());
    assert_eq!(strike.phase(), Phase::Attack);
    assert_eq!(strike.target(), Some(TARGET));
}

#[test]
fn the_watch_circle_bends_round_a_ring_it_would_run_into() {
    let mut world = bomber(20_000., 10_000., true);
    // A site 25,000 ft east of the factory: it does not cover it, but the
    // circle about the factory at 20,000 ft runs through its 12,000 ft ring.
    let side_at = [25_000., 0., FACTORY_AT[2]];
    world.picture = picture(
        &[
            ground(TARGET, FACTORY_AT, 0x200, None),
            ground(SAM, side_at, 0x1000, site(10_000., 0., true)),
        ],
        vec![SAM],
    );
    let mut strike = Strike::new(3);
    strike.target = Some(TARGET);
    strike.assess_ft = Some(20_000.);
    strike.phase = Phase::Assess;
    // On the circle, south-east of the factory, heading round it toward
    // the ring.
    world.own.position = [14_142., 20_000., FACTORY_AT[2] - 14_142.];
    world.own.heading_deg = 45.;
    let cx = world.context(0);
    let rings = threat::jet_rings(cx.picture, cx.side);
    let steer = strike.assess_steer(&cx, Some(FACTORY_AT));
    let look = ring_look_ft(&cx);
    let b = steer.heading_deg.to_radians();
    let ahead = [
        world.own.position[0] + b.sin() * look,
        world.own.position[1],
        world.own.position[2] + b.cos() * look,
    ];
    assert!(
        threat::clear(&rings, world.own.position, ahead),
        "heading {} runs into the ring",
        steer.heading_deg
    );
}

#[test]
fn the_wait_outside_the_rings_bends_round_the_ring_it_just_left() {
    let mut world = bomber(100_000., SA6_REACH_FT, true);
    let mut strike = Strike::new(3);
    strike.phase = Phase::Egress;
    // Just outside the ring, due west of the site, heading north along its
    // edge: the wait's left-hand turn would carry it back in.
    world.own.position = [-(ring_ft() + 500.), 20_000., SAM_AT[2]];
    world.own.heading_deg = 0.;
    let mut cx = world.context(0);
    cx.wing.busy = true;
    let rings = threat::jet_rings(cx.picture, cx.side);
    assert!(threat::inside(&rings, world.own.position).is_none());
    let steer = strike.egress_steer(&cx);
    let look = ring_look_ft(&cx);
    let b = steer.heading_deg.to_radians();
    let ahead = [
        world.own.position[0] + b.sin() * look,
        world.own.position[1],
        world.own.position[2] + b.cos() * look,
    ];
    assert!(
        threat::clear(&rings, world.own.position, ahead),
        "heading {} runs back in",
        steer.heading_deg
    );
}

#[test]
fn clear_of_keeps_a_clear_heading_and_turns_the_least_off_a_blocked_one() {
    let rings = [threat::Ring {
        id: 1,
        centre: [0., 0., 20_000.],
        radius_ft: 10_000.,
    }];
    // East is clear: kept.
    assert_eq!(clear_of(&rings, [0.; 3], 90., 15_000.), 90.);
    // North runs in: the nearest clear heading either side.
    let h = clear_of(&rings, [0.; 3], 0., 15_000.);
    assert!(angle_difference(h, 0.).abs() > 0. && angle_difference(h, 0.).abs() <= 90.);
    // No ring: unchanged.
    assert_eq!(clear_of(&[], [0.; 3], 0., 15_000.), 0.);
}
