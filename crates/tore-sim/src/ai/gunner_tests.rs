//! The AI gunner (2026-12-19): the barrel, the reaction, the target rule,
//! several gunners, determinism and checkpoints, and the aim error's
//! calibration against John's hit shares at the reference geometry.
use super::*;
use crate::attitude::{Basis, dot, unit};
use crate::combat::{gunsight, live};

/// The bomber flies along +z at this speed, feet a second.
const SPEED: f64 = 750.;
/// The tail gun's mount, feet right, up and forward of the reference point.
const MOUNT: Vector = [0., 2., -150.];

fn tail() -> Slew {
    Slew::from_record([32_760, 0, 5_460, 5_460])
}

/// A gun with an M61-like cadence (16 rounds a half second), range
/// (7,500 ft) and round speed (synthetic numbers, no retail record).
fn gun() -> Weapon {
    let mut weapon = gunsight::tests::weapon();
    for zone in &mut weapon.seeker.zones {
        zone.maximum_range = 7_500;
    }
    weapon.burst.actual_rounds_per_game = 8;
    weapon.movement.initial_speed = 3_300;
    weapon.movement.maximum_speed = 3_300;
    weapon.movement.corner_speed = 3_300;
    weapon.movement.final_speed = 2_500;
    weapon
}

fn launcher(tick: u64) -> live::Launcher {
    let t = tick as f64 / 120.;
    live::Launcher {
        position: [0., 20_000., SPEED * t],
        basis: Basis::new(0., 0., 0.),
        speed_fps: SPEED,
        velocity: [0., 0., SPEED],
        radar: false,
        radar_power: false,
        alive: true,
        body_present: true,
        bay_ready: true,
        jammer: false,
        controls: crate::sensors::Controls::default(),
        deployed: Default::default(),
    }
}

fn turret(weapon: &Weapon, slew: Slew) -> Turret<'_> {
    Turret {
        station: StationId(3),
        weapon,
        mount: MOUNT,
        slew,
        armed: true,
        minimum_range_ft: 0.,
        maximum_range_ft: 7_500.,
    }
}

/// A fighter flying the bomber's course and speed, `offset` from the gun's
/// muzzle (feet, world axes), drifting at `drift` feet a second.
fn fighter(id: u32, tick: u64, offset: Vector, drift: Vector) -> Candidate {
    drifted(id, tick, tick, offset, drift)
}

/// [`fighter`] `since` ticks after it was `offset` from the muzzle.
fn drifted(id: u32, tick: u64, since: u64, offset: Vector, drift: Vector) -> Candidate {
    let own = launcher(tick);
    let t = since as f64 / 120.;
    Candidate {
        target: Target {
            id,
            position: std::array::from_fn(|i| {
                own.position[i] + MOUNT[i] + offset[i] + drift[i] * t
            }),
            velocity: std::array::from_fn(|i| own.velocity[i] + drift[i]),
            basis: Basis::new(0., 0., 0.),
        },
        blocked: false,
    }
}

fn inputs<'a>(
    tick: u64,
    skill: Experience,
    launcher: &'a live::Launcher,
    candidates: &'a [Candidate],
) -> Inputs<'a> {
    Inputs {
        tick,
        actor: 7,
        skill,
        launcher,
        held: false,
        candidates,
    }
}

/// Whether a round of `gunner` fired now at `target` hits it: the round
/// leaves along the barrel with its own scatter and the gun's shared
/// dispersion, and it meets the target's measured volume
/// ([`live::aircraft_contact`]) where the exact lead puts the target, at
/// the lead's range. Gravity and the round's speed are the lead's, so this
/// is the angular part of the miss, which is what the gunner controls.
fn hits(
    weapon: &Weapon,
    slew: Slew,
    gunner: &Gunner,
    tick: u64,
    target: Target,
    round: u32,
) -> bool {
    let own = launcher(tick);
    let Some(solution) = gunnery::solve_mounted(weapon, &own, MOUNT, slew, target) else {
        return false;
    };
    let laid = Slew::scattered(
        slew.barrel_direction(own.basis, gunner.barrel()),
        u64::from(round).wrapping_mul(0x9e37_79b9) ^ gunner.burst(),
    );
    let flown = live::projectile_launch_direction(weapon, laid, round, 7, 3);
    let muzzle: Vector = std::array::from_fn(|i| own.position[i] + MOUNT[i]);
    let lead = unit(solution.aim.direction);
    let point: Vector = std::array::from_fn(|i| muzzle[i] + lead[i] * solution.range_ft);
    let reach = solution.range_ft / dot(flown, lead).max(0.5);
    let at: Vector = std::array::from_fn(|i| muzzle[i] + flown[i] * reach);
    live::aircraft_contact(
        std::array::from_fn(|i| at[i] - flown[i] * 80.),
        std::array::from_fn(|i| at[i] + flown[i] * 80.),
        point,
        target.basis,
        live::AIRCRAFT_RADIUS_FT,
    )
    .is_some()
}

/// Rounds fired and rounds that hit over `seconds` against one fighter
/// `offset` from the muzzle drifting at `drift`; a fighter that drifts out
/// past 25 degrees off the tail starts again 25 degrees off the other side.
fn shoot(skill: Experience, offset: Vector, drift: Vector, seconds: u64) -> (u32, u32) {
    let weapon = gun();
    let slew = tail();
    let turret = turret(&weapon, slew);
    let mut gunner = Gunner::new(StationId(3));
    let (mut fired, mut hit) = (0, 0);
    let (mut start, mut origin) = (0, offset);
    for tick in 0..seconds * 120 {
        let own = launcher(tick);
        let mut candidate = drifted(1, tick, tick - start, origin, drift);
        let relative: Vector =
            std::array::from_fn(|i| candidate.target.position[i] - own.position[i] - MOUNT[i]);
        if relative[0].atan2(-relative[2]).abs() > 25_f64.to_radians() {
            let a = -drift[0].signum() * 25_f64.to_radians();
            let range = offset[0].hypot(offset[2]);
            (start, origin) = (tick, [range * a.sin(), offset[1], -range * a.cos()]);
            candidate = drifted(1, tick, 0, origin, drift);
        }
        let candidates = [candidate];
        if gunner.step(&turret, &inputs(tick, skill, &own, &candidates)) == Some(1) {
            fired += 1;
            hit += u32::from(hits(&weapon, slew, &gunner, tick, candidate.target, fired));
        }
    }
    (fired, hit)
}

fn share(skill: Experience, range: f64, rate_deg_s: f64, seconds: u64) -> f64 {
    let drift = [range * rate_deg_s.to_radians(), 0., 0.];
    let (fired, hit) = shoot(skill, [0., 0., -range], drift, seconds);
    f64::from(hit) / f64::from(fired.max(1))
}

/// The kinematic model of a gunner's rounds (the angular miss against the
/// measured aircraft volume): the share that hits rises with skill and
/// falls with range. John's numbers themselves (2026-12-19: 75 percent at
/// Ace and 15 points less a level, a fighter steady 1,250 ft astern) are
/// met through the whole bridge and combat path, with the retail gun, in
/// `ai_wings::tail_gun_tests`, which [`AIM_ERROR_DEG`] is fitted to.
#[test]
fn the_hit_share_rises_with_skill_and_falls_with_range() {
    let near: Vec<f64> = Experience::ALL
        .iter()
        .map(|skill| share(*skill, REFERENCE_RANGE_FT, 0., 120))
        .collect();
    assert!(near.windows(2).all(|w| w[0] + 0.05 < w[1]), "{near:?}");
    assert!(near[0] > 0.15 && near[3] < 0.95, "{near:?}");
    for skill in Experience::ALL {
        let far = share(skill, 3_000., 0., 120);
        assert!(far < 0.6 * near[skill as usize], "{skill:?}: {far}");
    }
}

/// The falloff the spec reports, printed with `--ignored --nocapture`.
#[test]
#[ignore = "prints the calibration table"]
fn print_the_hit_share_table() {
    for skill in Experience::ALL {
        let ranges: Vec<String> = [500., 1_000., 1_250., 1_500., 2_000., 3_000., 4_000., 6_000.]
            .iter()
            .map(|r| format!("{r}:{:.2}", share(skill, *r, 0., 240)))
            .collect();
        let rates: Vec<String> = [0., 2., 5., 10., 20., 40.]
            .iter()
            .map(|w| format!("{w}:{:.2}", share(skill, REFERENCE_RANGE_FT, *w, 240)))
            .collect();
        println!(
            "{skill:?} range {} | rate deg/s {}",
            ranges.join(" "),
            rates.join(" ")
        );
    }
}

/// The barrel swings no faster than its rate, closes on the lead with its
/// lag, never leaves the arcs, and catches a fighter that enters them.
#[test]
fn the_barrel_swings_at_its_rate_inside_the_arcs_and_meets_a_fighter_entering_them() {
    let weapon = gun();
    let slew = tail();
    let turret = turret(&weapon, slew);
    let mut gunner = Gunner::new(StationId(3));
    // 32 degrees off the tail at 1,500 ft (its lead 38 degrees off): outside
    // the 30 degree arc but within the entry margin, closing on the tail at
    // 10 degrees a second.
    let a = 32_f64.to_radians();
    let offset = [-1_500. * a.sin(), 0., -1_500. * a.cos()];
    let drift = [1_500. * 10_f64.to_radians(), 0., 0.];
    let mut previous = gunner.barrel();
    let most = BARREL_SLEW_DEG_PER_S.to_radians() / 120. + 1e-12;
    let mut first = None;
    for tick in 0..240 {
        let own = launcher(tick);
        let candidates = [fighter(1, tick, offset, drift)];
        let fired = gunner.step(&turret, &inputs(tick, Experience::Ace, &own, &candidates));
        let barrel = gunner.barrel();
        let moved = (barrel[0] - previous[0]).hypot(barrel[1] - previous[1]);
        assert!(moved <= most, "tick {tick}: {moved} rad in a tick");
        assert!(
            barrel[0].abs() <= slew.limit[0] + 1e-12 && barrel[1].abs() <= slew.limit[1] + 1e-12
        );
        previous = barrel;
        if tick == 0 {
            assert_eq!(
                gunner.target(),
                Some(1),
                "a contact about to enter is tracked"
            );
            assert_eq!(gunner.readout().phase, GunnerPhase::Acquiring);
        }
        if fired.is_some() && first.is_none() {
            first = Some(tick);
        }
    }
    // The barrel was waiting at the arc's edge; it fires once the fighter is
    // inside (half a second in) and the barrel is on.
    let first = first.expect("the gunner fires once the fighter is in the arcs");
    assert!((60..200).contains(&first), "first round at tick {first}");
    // A fighter dead ahead is nobody's target.
    let mut idle = Gunner::new(StationId(3));
    let own = launcher(0);
    let ahead = [fighter(1, 0, [0., 0., 1_500.], [0.; 3])];
    assert_eq!(
        idle.step(&turret, &inputs(0, Experience::Ace, &own, &ahead)),
        None
    );
    assert_eq!(idle.target(), None);
}

/// The first burst at a new target waits the gunner's reaction: 1.5, 1.0,
/// 0.6 and 0.3 seconds, Novice to Ace.
#[test]
fn the_first_burst_waits_the_reaction_time_of_the_skill() {
    let weapon = gun();
    let turret = turret(&weapon, tail());
    for (skill, seconds) in Experience::ALL.into_iter().zip(REACTION_S) {
        let mut gunner = Gunner::new(StationId(3));
        let first = (0..400u64).find(|tick| {
            let own = launcher(*tick);
            let candidates = [fighter(1, *tick, [0., 0., -1_250.], [0.; 3])];
            gunner
                .step(&turret, &inputs(*tick, skill, &own, &candidates))
                .is_some()
        });
        let wanted = (seconds * 120.).round() as u64;
        assert_eq!(first, Some(wanted), "{skill:?}");
    }
}

/// Held weapons, an empty or inhibited turret and terrain in the way fire
/// nothing; held or empty, the gunner has no target.
#[test]
fn held_empty_or_blocked_turrets_do_not_fire() {
    let weapon = gun();
    for case in 0..3 {
        let mut turret = turret(&weapon, tail());
        let mut gunner = Gunner::new(StationId(3));
        let mut fired = 0;
        for tick in 0..600 {
            let own = launcher(tick);
            let mut candidates = [fighter(1, tick, [0., 0., -1_000.], [0.; 3])];
            candidates[0].blocked = case == 2;
            turret.armed = case != 1;
            let mut inputs = inputs(tick, Experience::Ace, &own, &candidates);
            inputs.held = case == 0;
            fired += usize::from(gunner.step(&turret, &inputs).is_some());
        }
        assert_eq!(fired, 0, "case {case}");
        assert_eq!(gunner.target().is_some(), case == 2, "case {case}");
    }
}

/// The target rule: the closest in the arcs, kept until another in the arcs
/// is much closer; the pilot's target is not an input at all.
#[test]
fn the_gunner_takes_the_closest_in_its_arcs_and_keeps_it_against_a_slightly_closer_one() {
    let weapon = gun();
    let turret = turret(&weapon, tail());
    let mut gunner = Gunner::new(StationId(3));
    let own = launcher(0);
    let a = 20_f64.to_radians();
    let candidates = [
        fighter(4, 0, [0., 0., -3_000.], [0.; 3]),
        fighter(5, 0, [-2_000. * a.sin(), 0., -2_000. * a.cos()], [0.; 3]),
        // Closer but outside the arcs and the margin: not a candidate.
        fighter(6, 0, [-800., 0., -300.], [0.; 3]),
    ];
    gunner.step(&turret, &inputs(0, Experience::Ace, &own, &candidates));
    assert_eq!(gunner.target(), Some(5));
    // A third comes in at 1,500 ft: not under 60 percent of 2,000, kept.
    let own = launcher(1);
    let mut closer = candidates;
    closer[0] = fighter(4, 1, [0., 0., -1_500.], [0.; 3]);
    gunner.step(&turret, &inputs(1, Experience::Ace, &own, &closer));
    assert_eq!(gunner.target(), Some(5));
    // At 1,000 ft it is: the gunner switches.
    let own = launcher(2);
    closer[0] = fighter(4, 2, [0., 0., -1_000.], [0.; 3]);
    gunner.step(&turret, &inputs(2, Experience::Ace, &own, &closer));
    assert_eq!(gunner.target(), Some(4));
}

/// Two turrets (the Tu-95's dorsal and ventral rows) each take the fighter
/// in their own arcs and fire at it in the same seconds.
#[test]
fn two_gunners_fire_at_two_targets_at_once() {
    let weapon = gun();
    let upper = Slew::from_record([32_760, 3_640, 8_190, 910]);
    let lower = Slew::from_record([32_760, -3_640, 8_190, 910]);
    let turrets = [
        Turret {
            station: StationId(5),
            ..turret(&weapon, upper)
        },
        Turret {
            station: StationId(6),
            ..turret(&weapon, lower)
        },
    ];
    let mut gunners = [Gunner::new(StationId(5)), Gunner::new(StationId(6))];
    let e = 16_f64.to_radians();
    let mut fired = [
        std::collections::BTreeSet::new(),
        std::collections::BTreeSet::new(),
    ];
    for tick in 0..360 {
        let own = launcher(tick);
        let candidates = [
            fighter(8, tick, [0., 2_000. * e.sin(), -2_000. * e.cos()], [0.; 3]),
            fighter(9, tick, [0., -1_800. * e.sin(), -1_800. * e.cos()], [0.; 3]),
        ];
        for (at, gunner) in gunners.iter_mut().enumerate() {
            if let Some(target) = gunner.step(
                &turrets[at],
                &inputs(tick, Experience::Average, &own, &candidates),
            ) {
                fired[at].insert(target);
            }
        }
    }
    assert_eq!(fired[0].iter().copied().collect::<Vec<_>>(), [8]);
    assert_eq!(fired[1].iter().copied().collect::<Vec<_>>(), [9]);
}

/// The same inputs give the same gunner, tick for tick; a gunner restored
/// from a checkpoint mid-burst goes on exactly as the original.
#[test]
fn a_gunner_is_deterministic_and_survives_a_checkpoint_mid_burst() {
    use crate::checkpoint::{Models, round_trip};
    let weapon = gun();
    let turret = turret(&weapon, tail());
    let run = |from: Option<Gunner>, ticks: std::ops::Range<u64>| {
        let mut gunner = from.unwrap_or_else(|| Gunner::new(StationId(3)));
        let mut shots = Vec::new();
        for tick in ticks {
            let own = launcher(tick);
            let candidates = [fighter(1, tick, [40., 10., -1_400.], [30., 0., 0.])];
            if gunner
                .step(
                    &turret,
                    &inputs(tick, Experience::Experienced, &own, &candidates),
                )
                .is_some()
            {
                shots.push((tick, gunner.barrel()));
            }
        }
        (gunner, shots)
    };
    let (whole, all) = run(None, 0..600);
    eprintln!("{:?}", all.iter().map(|s| s.0).collect::<Vec<_>>());
    assert_eq!(run(None, 0..600), (whole.clone(), all.clone()));
    let (half, first) = run(None, 0..247);
    assert_eq!(
        half.readout().phase,
        GunnerPhase::Firing,
        "the cut is mid-burst"
    );
    let restored = round_trip(&half, &Models::default()).unwrap();
    assert_eq!(restored, half);
    let (end, rest) = run(Some(restored), 247..600);
    assert_eq!(end, whole);
    assert_eq!([first, rest].concat(), all);
}

/// The turret's lead with rounds that carry the bomber's velocity
/// (2026-12-22): a round fired along the barrel the lead lays meets a
/// fighter closing from astern or falling back and drifting across.
#[test]
fn a_turret_round_laid_on_the_lead_meets_its_target_with_the_bombers_velocity() {
    let weapon = gunsight::tests::momentum_gun();
    let slew = tail();
    let own = launcher(0);
    let muzzle: Vector = std::array::from_fn(|i| own.position[i] + MOUNT[i]);
    for (offset, drift) in [
        ([80., 40., -1_200.], [60., 10., 150.]),
        ([-150., -60., -2_000.], [-90., 25., 60.]),
        ([0., 0., -900.], [0., 0., -100.]),
    ] {
        let target = fighter(1, 0, offset, drift).target;
        let solution =
            gunnery::solve_mounted(&weapon, &own, MOUNT, slew, target).expect("a lead astern");
        assert!(solution.aligned, "{offset:?} is inside the arcs");
        let barrel = unit(solution.aim.direction);
        let (position, velocity) = (target.position, target.velocity);
        let at = |t: f64| -> Vector { std::array::from_fn(|i| position[i] + velocity[i] * t) };
        let (miss, seconds) = gunsight::tests::closest(&weapon, muzzle, barrel, own.velocity, at);
        assert!(
            miss < 3.,
            "{offset:?}: the round passes {miss:.2} ft from the fighter"
        );
        assert!((seconds - solution.seconds).abs() < 0.02);
    }
}

/// A forward gun's lead (the AI pilot's) is the nose's line in the
/// aircraft's moving frame: with the nose on it, a slipping aircraft's
/// round meets the target.
#[test]
fn a_forward_gun_on_its_lead_meets_the_target_from_a_slipping_aircraft() {
    let weapon = gunsight::tests::momentum_gun();
    let mount = [1., -2., 10.];
    let mut own = launcher(0);
    let target = Target {
        id: 1,
        position: [400., 20_300., 2_500.],
        velocity: [200., 20., 650.],
        basis: Basis::new(0., 0., 0.),
    };
    // Point the nose along the lead a few times (the lead moves with the
    // nose, through the muzzle), slipping 70 ft/s to the right throughout.
    let mut solution = None;
    for _ in 0..12 {
        let found = gunnery::solve(&weapon, &own, mount, target).expect("a lead");
        let d = unit(found.aim.direction);
        own.basis = Basis::new(d[0].atan2(d[2]), d[1].asin(), 0.);
        own.velocity =
            std::array::from_fn(|i| own.basis.forward[i] * 750. + own.basis.right[i] * 70.);
        solution = Some(found);
    }
    let solution = solution.unwrap();
    assert!(
        solution.aligned && solution.miss_ft < 1.,
        "{}",
        solution.miss_ft
    );
    let muzzle: Vector = std::array::from_fn(|i| {
        own.position[i]
            + own.basis.right[i] * mount[0]
            + own.basis.up[i] * mount[1]
            + own.basis.forward[i] * mount[2]
    });
    let (position, velocity) = (target.position, target.velocity);
    let at = |t: f64| -> Vector { std::array::from_fn(|i| position[i] + velocity[i] * t) };
    let (miss, _) = gunsight::tests::closest(&weapon, muzzle, own.basis.forward, own.velocity, at);
    assert!(miss < 2., "the round passes {miss:.2} ft from the target");
}
