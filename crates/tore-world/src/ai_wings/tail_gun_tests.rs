//! B52-6 (2026-11-15): the AI's slewed gun, the B-52's tail gun. A gun row
//! whose record points it astern (`slewH` 32,760, 30 degree arcs) is a
//! defensive gun for an AI aircraft: it engages a fighter inside its rear
//! arc, swings its barrel to the lead point, and never turns the aircraft to
//! lay it. A forward gun keeps the nose-laid rules. The synthetic half builds
//! on the same fixtures as the physical gun tests of `ai_wings`; the retail
//! half reads the user's own `B52.PT` and skips without an install.
use super::tests::{build, flat, player_object};
use super::*;
use std::path::PathBuf;
use tore_formats::aircraft::Aircraft;
use tore_import::MediaSource;
use tore_sim::ai::gunner;
use tore_sim::ai::{
    gunnery,
    weapon_service::{RequestId, StationId},
    wing::{TargetOrder, WingRequest},
};
use tore_sim::combat::slew::Slew;

fn tail_gun() -> Slew {
    Slew::from_record([32_760, 0, 5_460, 5_460])
}

/// An AI aircraft (actor 3) at `at`, flying along +z with one M61 station
/// of three rounds on `slew`, ordered to free selection and advanced one
/// step with the player at `player`.
fn gunner(
    slew: Slew,
    at: Vector,
    player: Vector,
) -> (AiWings, Vec<live::Target>, tore_formats::weapons::Weapon) {
    let (mut wings, mut targets) = build(None);
    for actor in wings.mission.actors_mut() {
        actor.set_stations(Vec::new());
    }
    let mut gun = crate::test_support::combat_fixture(false)
        .own()
        .configuration()
        .stations[0]
        .weapon
        .clone();
    gun.source = "M61.JT".into();
    let actor = wings.mission.actor_mut(3).unwrap();
    let mut stations = simple_stations(0, 3, AI_STORE_SPEED);
    stations[0].slew = slew;
    // The B-52's real gun row has no angle limit of its own (the arcs are the slew's).
    stations[0].employment_limit_deg = None;
    actor.set_stations(stations);
    actor.set_guns([(1, gun.clone())].into());
    actor.flight_mut().position = at;
    actor.flight_mut().yaw = 0.;
    wings
        .mission
        .order(3, WingRequest::TargetAssignment(TargetOrder::FreeSelection))
        .unwrap()
        .unwrap();
    wings
        .advance(player_object(player), &mut targets, &flat)
        .unwrap();
    (wings, targets, gun)
}

fn event(target: u32) -> LaunchEvent {
    LaunchEvent {
        actor: 3,
        station: StationId(1),
        target,
        request_id: RequestId(7),
        projectiles: 1,
    }
}

/// The fixture's one fighter (id 1) sits at (0, 20,000, 0) whatever the player
/// argument says, so each test places the gunner (actor 3) around it.
///
/// A fighter 1,500 ft astern is inside the tail gun's arcs: the round leaves
/// astern, along the lead to the fighter, and the aircraft is not turned.
#[test]
fn an_ai_tail_gun_engages_a_fighter_astern_and_fires_back_at_it() {
    let at = [0., 20_000., 1_500.];
    let (mut wings, _, gun) = gunner(tail_gun(), at, [0., 20_000., 0.]);
    let actor = wings.mission.actor(3).unwrap();
    let observed = actor.gun_target().expect("the fighter is observed");
    let solution = gunnery::solve_mounted(
        &gun,
        &crate::combat::launcher(actor.flight()),
        actor.stations()[0].mount,
        tail_gun(),
        observed,
    )
    .unwrap();
    assert!(solution.aligned, "astern is inside the arcs");
    assert!(solution.aim.direction[2] < -0.95, "{:?}", solution.aim);
    let yaw = actor.flight().yaw;
    let mut rounds = Vec::new();
    let emitted = wings.realise(&event(observed.id), &mut rounds, &gun, 1, &[], Some(0));
    assert_eq!(emitted, 1, "the tail gun fires");
    assert_eq!(wings.mission.actor(3).unwrap().rounds_remaining(), 2);
    let direction = rounds[0].direction;
    assert!(direction[2] < -0.95, "fired astern: {direction:?}");
    // BMB-AI: the barrel is laid by a gunner with an aim error and a lag, so the
    // round leaves near the exact lead (a few degrees at most), not along it.
    let off = direction
        .iter()
        .zip(solution.aim.direction)
        .map(|(got, want)| got * want)
        .sum::<f64>()
        .clamp(-1., 1.)
        .acos()
        .to_degrees();
    assert!(off < 6., "{off} degrees off the lead");
    assert!(off > 0., "the exact lead is no longer fired along");
    assert_eq!(wings.mission.actor(3).unwrap().flight().yaw, yaw);
}

/// The same fighter 1,500 ft ahead is outside the arcs: the tail gun does
/// not fire, and a forward gun (no slew) with the fighter behind it does not
/// fire either (its rule is unchanged: it must be laid on the target).
#[test]
fn an_ai_tail_gun_holds_its_fire_ahead_and_a_forward_gun_is_unchanged_astern() {
    let (mut ahead, _, gun) = gunner(tail_gun(), [0., 20_000., -1_500.], [0., 20_000., 0.]);
    let observed = ahead.mission.actor(3).unwrap().gun_target().unwrap();
    let mut rounds = Vec::new();
    assert_eq!(
        ahead.realise(&event(observed.id), &mut rounds, &gun, 1, &[], Some(0)),
        0
    );
    assert!(rounds.is_empty());
    let (mut forward, _, gun) = gunner(Slew::default(), [0., 20_000., 1_500.], [0., 20_000., 0.]);
    let observed = forward.mission.actor(3).unwrap().gun_target().unwrap();
    assert_eq!(
        forward.realise(&event(observed.id), &mut rounds, &gun, 1, &[], Some(0)),
        0
    );
    assert_eq!(forward.mission.actor(3).unwrap().rounds_remaining(), 3);
}

/// Where the gunner flies so the fighter at (0, 20,000, 0) is `degrees` off
/// its tail (to its right) and `range` ft away.
fn bearing_from_tail(degrees: f64, range: f64) -> Vector {
    let a = degrees.to_radians();
    [-range * a.sin(), 20_000., range * a.cos()]
}

/// The whole path, not just the release: the controller picks the tail gun
/// for a fighter behind the AI aircraft, asks for rounds, and never turns the
/// aircraft to lay it. The same AI aircraft with a forward gun and the fighter
/// behind it asks for none in the same time.
#[test]
fn the_ai_controller_asks_for_tail_gun_rounds_against_a_fighter_behind_it() {
    let launches = |slew: Slew| {
        let (mut wings, mut targets, _) = gunner(slew, [0., 20_000., 1_500.], [0., 20_000., 0.]);
        let held = wings.mission.actor(3).unwrap().flight().clone();
        let mut asked = 0;
        for _ in 0..240 {
            *wings.mission.actor_mut(3).unwrap().flight_mut() = held.clone();
            let output = wings
                .advance(player_object([0., 20_000., 0.]), &mut targets, &flat)
                .unwrap();
            asked += output
                .launches
                .iter()
                .filter(|e| e.actor == 3 && e.station == StationId(1))
                .count();
            // Flown back to where it was, the aircraft's yaw is the held
            // one: the controller's steering is not what the test measures.
        }
        asked
    };
    assert!(launches(tail_gun()) > 0, "the tail gun asks for rounds");
    assert_eq!(launches(Slew::default()), 0, "a forward gun cannot");
}

/// The tail gun's gunner and the pilot's label (2026-12-19). The gunner
/// fires whole bursts at the fighter astern and says so in its own read-out
/// (`Firing` for each whole half-second burst); the pilot's activity does not
/// follow the rounds (it used to change about 30 times in a burst: Attacking
/// on the ticks a round left, the pilot's label in between).
#[test]
fn a_tail_gun_burst_is_the_gunners_and_leaves_the_pilots_label_alone() {
    let (mut wings, mut targets, _) = gunner(tail_gun(), [0., 20_000., 1_500.], [0., 20_000., 0.]);
    // A full magazine, so no burst is cut short by the last round.
    for station in wings.mission.actor_mut(3).unwrap().stations_mut() {
        station.store.rounds = tore_sim::ai::weapon_service::Rounds::Finite(10_000);
    }
    let held = wings.mission.actor(3).unwrap().flight().clone();
    let (mut changes, mut last, mut rounds) = (0, None, 0);
    let mut runs = Vec::new();
    let mut run = 0;
    for _ in 0..360 {
        *wings.mission.actor_mut(3).unwrap().flight_mut() = held.clone();
        let output = wings
            .advance(player_object([0., 20_000., 0.]), &mut targets, &flat)
            .unwrap();
        rounds += output.launches.iter().filter(|e| e.actor == 3).count();
        let actor = wings.mission.actor(3).unwrap();
        let activity = actor.activity();
        changes += usize::from(last.is_some_and(|l| l != activity));
        last = Some(activity);
        let firing = actor.gunners()[0].readout().phase == gunner::GunnerPhase::Firing;
        if firing {
            run += 1;
        } else if run > 0 {
            runs.push(run);
            run = 0;
        }
    }
    assert!(rounds >= 6, "the tail gun fires bursts: {rounds} rounds");
    assert!(
        changes <= 2,
        "{changes} pilot label changes in 3 s of bursts"
    );
    assert!(runs.len() >= 2, "{runs:?}");
    // Whole half-second bursts (a burst the fighter's own manoeuvres cut
    // short may end early).
    assert!(
        runs.iter().filter(|r| **r >= 50).count() >= 2,
        "whole bursts: {runs:?}"
    );
}

/// A bomber whose pilot has no target at all (disengaging, weapons free for
/// self-defence) still has its tail gunner fire at a fighter on its tail:
/// the gunner picks its own target (John, 2026-12-19: "Turrets should pick
/// their own targets").
#[test]
fn a_tail_gunner_fires_when_the_pilot_has_no_target() {
    let (mut wings, mut targets, _) = gunner(tail_gun(), [0., 20_000., 1_500.], [0., 20_000., 0.]);
    wings
        .mission
        .actor_mut(3)
        .unwrap()
        .set_assignment(tore_sim::ai::engagement::Assignment {
            role: tore_sim::ai::engagement::Role::Disengage,
            stance: tore_sim::ai::engagement::Stance::SelfDefense,
            ..Default::default()
        });
    let held = wings.mission.actor(3).unwrap().flight().clone();
    let mut asked = 0;
    for _ in 0..240 {
        *wings.mission.actor_mut(3).unwrap().flight_mut() = held.clone();
        let output = wings
            .advance(player_object([0., 20_000., 0.]), &mut targets, &flat)
            .unwrap();
        let actor = wings.mission.actor(3).unwrap();
        assert_eq!(actor.controller().target(), None, "the pilot has no target");
        asked += output.launches.iter().filter(|e| e.actor == 3).count();
    }
    assert!(asked > 0, "the gunner fires on its own target");
    // Weapons held: the gunner holds too.
    wings
        .mission
        .actor_mut(3)
        .unwrap()
        .set_assignment(tore_sim::ai::engagement::Assignment {
            role: tore_sim::ai::engagement::Role::Disengage,
            stance: tore_sim::ai::engagement::Stance::WeaponsHold,
            ..Default::default()
        });
    for _ in 0..240 {
        *wings.mission.actor_mut(3).unwrap().flight_mut() = held.clone();
        let output = wings
            .advance(player_object([0., 20_000., 0.]), &mut targets, &flat)
            .unwrap();
        assert!(output.launches.iter().all(|e| e.actor != 3), "held");
    }
}

/// A damaged bomber's pilot turns for home with its weapons held (it starts
/// no fight on the way), but its tail gunner still shoots at the fighter on
/// its tail (agent decision, 2026-12-19: self-defence, the gunner apart from
/// the pilot). Before, the hold silenced the gunner, and a bomber flying its
/// landing never served its turrets at all, so in the bomber-against-Su-27
/// fights the tail guns never fired.
#[test]
fn a_damaged_bombers_tail_gunner_still_fires_on_the_way_home() {
    let (mut wings, mut targets, _) = gunner(tail_gun(), [0., 20_000., 1_500.], [0., 20_000., 0.]);
    let mut held = wings.mission.actor(3).unwrap().flight().clone();
    // A hydraulics hit: reason enough to go home (`damage::Response`).
    held.systems.counts[14] = 1;
    let mut asked = 0;
    for _ in 0..240 {
        *wings.mission.actor_mut(3).unwrap().flight_mut() = held.clone();
        let output = wings
            .advance(player_object([0., 20_000., 0.]), &mut targets, &flat)
            .unwrap();
        asked += output.launches.iter().filter(|e| e.actor == 3).count();
    }
    let actor = wings.mission.actor(3).unwrap();
    assert!(actor.damage_return().is_some(), "the pilot is going home");
    assert!(actor.controller().weapons_held(), "the pilot holds fire");
    assert!(asked > 0, "the gunner still fires");
}

/// A fighter 10 degrees off the tail is inside the 30 degree arcs and 40
/// degrees off is not (the lead of a fighter closing at 760 ft/s moves each
/// a little further round, 16 and 59 degrees).
#[test]
fn an_ai_tail_gun_does_not_reach_past_its_arcs() {
    for (degrees, fires) in [(10., true), (40., false)] {
        let at = bearing_from_tail(degrees, 3_000.);
        let (mut wings, _, gun) = gunner(tail_gun(), at, [0., 20_000., 0.]);
        let observed = wings.mission.actor(3).unwrap().gun_target().unwrap();
        let mut rounds = Vec::new();
        let emitted = wings.realise(&event(observed.id), &mut rounds, &gun, 1, &[], Some(0));
        assert_eq!(emitted == 1, fires, "{degrees} degrees off the tail");
    }
}

fn install() -> PathBuf {
    std::env::var_os("TORE_GAME_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../gameassets/fighters-anthology"),
        PathBuf::from,
    )
}

/// The real `B52.PT` row 4 reads as a tail gun in the combat configuration,
/// and the AI's station spec carries it (read from the user's install).
#[test]
fn the_retail_b52_gun_row_is_a_slewed_tail_gun_in_the_configuration_and_the_ai_spec() {
    let Ok(media) = MediaSource::detect(&install()) else {
        eprintln!("skipped: no retail install at {}", install().display());
        return;
    };
    let archives: Vec<_> = ["FA_1.LIB", "FA_2.LIB", "FA_4B.LIB", "FA_4D.LIB"]
        .iter()
        .filter_map(|name| media.archive(name).ok())
        .collect();
    let read = |name: &str| -> std::io::Result<Vec<u8>> {
        archives
            .iter()
            .find_map(|library| library.read(name).ok())
            .ok_or_else(|| std::io::Error::other(format!("missing {name}")))
    };
    let bytes = read(AircraftId::B52.pt()).expect("B52.PT");
    let aircraft = Aircraft::parse_as(&bytes, AircraftId::B52).expect("B52.PT parses");
    let config = live::Configuration::from_source(&aircraft, &read).expect("B52.PT loads");
    let gun = config
        .stations
        .iter()
        .position(|s| s.weapon.source.eq_ignore_ascii_case("M61.JT"))
        .expect("the tail gun");
    let slew = config.stations[gun].slew;
    assert!(slew.is_slewed());
    assert!((slew.rest[0] - std::f64::consts::PI).abs() < 1e-9);
    assert!((slew.limit[0] - 30_f64.to_radians()).abs() < 1e-9);
    // The Harpoons and the bay rows are not guns: they carry no slew.
    for (index, station) in config.stations.iter().enumerate() {
        if index != gun {
            assert!(!station.slew.is_slewed(), "{}", station.weapon.source);
        }
    }
    // The AI is given the same slew and no strafing gun.
    let specs = station_specs(&config, false);
    assert_eq!(specs[gun].slew, slew);
    assert!(
        super::strike::describe(&config, &specs)
            .iter()
            .all(|store| store.station != StationId(gun as u8)),
        "a tail gun is not a strafing gun"
    );
    // Flown by the AI with the real record (its gun zone and the Harpoons
    // on the pylons), the tail gun still asks for rounds against a fighter
    // 12 degrees off the tail, and the aircraft is not turned to lay it.
    let (mut wings, mut targets) = build(None);
    for actor in wings.mission.actors_mut() {
        actor.set_stations(Vec::new());
    }
    let weapon = config.stations[gun].weapon.clone();
    let actor = wings.mission.actor_mut(3).unwrap();
    actor.set_stations(specs.clone());
    actor.set_guns([(gun as u8, weapon)].into());
    actor.flight_mut().position = bearing_from_tail(12., 3_000.);
    actor.flight_mut().yaw = 0.;
    wings
        .mission
        .order(3, WingRequest::TargetAssignment(TargetOrder::FreeSelection))
        .unwrap()
        .unwrap();
    let held = {
        wings
            .advance(player_object([0., 20_000., 0.]), &mut targets, &flat)
            .unwrap();
        wings.mission.actor(3).unwrap().flight().clone()
    };
    let mut asked = 0;
    for _ in 0..240 {
        *wings.mission.actor_mut(3).unwrap().flight_mut() = held.clone();
        let output = wings
            .advance(player_object([0., 20_000., 0.]), &mut targets, &flat)
            .unwrap();
        asked += output
            .launches
            .iter()
            .filter(|e| e.actor == 3 && e.station == StationId(gun as u8))
            .count();
    }
    assert!(asked > 0, "the retail tail gun asks for rounds astern");
    // Fired by a human, the round leaves astern from the tail cone.
    let basis = tore_sim::attitude::Basis::new(0.4, 0.1, 0.0);
    let direction = config.stations[gun].fire_direction(basis);
    for (got, nose) in direction.iter().zip(basis.forward) {
        assert!((got + nose).abs() < 1e-9);
    }
}

/// BMB-C1 and BMB-C2, with B52-6/7's mount: the Tu-26's and Tu-95's tail
/// gun (`T23_1.JT`, row 3 of each record) reads 180 degrees in the combat
/// configuration and fires astern; the Tu-95's dorsal and ventral rows (5
/// and 6, cleared by BMB-C2, restored by John on 2026-12-19) are slewed
/// turrets too, aft and 20 degrees up and down (read from the user's
/// install).
#[test]
fn the_retail_tu26_and_tu95_gun_rows_are_slewed_tail_guns_that_fire_astern() {
    let Ok(media) = MediaSource::detect(&install()) else {
        eprintln!("skipped: no retail install at {}", install().display());
        return;
    };
    let archives: Vec<_> = ["FA_1.LIB", "FA_2.LIB", "FA_4B.LIB", "FA_4D.LIB"]
        .iter()
        .filter_map(|name| media.archive(name).ok())
        .collect();
    let read = |name: &str| -> std::io::Result<Vec<u8>> {
        archives
            .iter()
            .find_map(|library| library.read(name).ok())
            .ok_or_else(|| std::io::Error::other(format!("missing {name}")))
    };
    for id in [AircraftId::Tu26, AircraftId::Tu95] {
        let bytes = read(id.pt()).expect("the record");
        let aircraft = Aircraft::parse_as(&bytes, id).expect("the record parses");
        let config = live::Configuration::from_source(&aircraft, &read).expect("the record loads");
        let guns: Vec<usize> = config
            .stations
            .iter()
            .enumerate()
            .filter(|(_, s)| s.weapon.source.eq_ignore_ascii_case("T23_1.JT"))
            .map(|(i, _)| i)
            .collect();
        // The Tu-26 has the tail gun alone; the Tu-95 the tail gun and its
        // upper and lower turrets (John, 2026-12-19), in record order.
        let turrets = if id == AircraftId::Tu95 { 3 } else { 1 };
        assert_eq!(guns.len(), turrets, "{id:?}: its turrets");
        let slew = config.stations[guns[0]].slew;
        assert!(slew.is_slewed(), "{id:?}");
        assert!((slew.rest[0] - std::f64::consts::PI).abs() < 1e-9, "{id:?}");
        for (gun, up) in guns.iter().skip(1).zip([1., -1.]) {
            let turret = config.stations[*gun].slew;
            assert!(turret.is_slewed(), "{id:?}");
            assert!((turret.rest[0] - std::f64::consts::PI).abs() < 1e-9);
            assert!((turret.rest[1] - up * 20f64.to_radians()).abs() < 1e-3);
            assert_eq!(config.stations[*gun].count, 2_000);
        }
        for (index, station) in config.stations.iter().enumerate() {
            if !guns.contains(&index) {
                assert!(
                    !station.slew.is_slewed(),
                    "{id:?}: {}",
                    station.weapon.source
                );
            }
        }
        let basis = tore_sim::attitude::Basis::new(0.4, 0.1, 0.0);
        let direction = config.stations[guns[0]].fire_direction(basis);
        for (got, nose) in direction.iter().zip(basis.forward) {
            assert!((got + nose).abs() < 1e-9, "{id:?} fires astern");
        }
    }
}

/// The calibration probe (2026-12-19): real rounds against a real target.
/// AI actor 3 carries one turret (`weapon` on `mount`, `slew`, a deep
/// magazine) at `skill` and flies straight along +z at 750 ft/s; the player
/// flies the same course and speed `range` ft astern of the gun, `side` ft to
/// one side and `up` ft above it. For `seconds` the bridge steps the AI (the
/// gunner picks the player and fires), realises the rounds, and combat flies
/// them and scores their hits on the player. Returns the rounds fired and the
/// rounds that struck the player (the ledger's hits, whatever damage each
/// round's roll then did). The player's hit points are topped up every tick,
/// so the count runs on.
#[allow(clippy::too_many_arguments)]
fn trail(
    weapon: &tore_formats::weapons::Weapon,
    mount: Vector,
    slew: Slew,
    skill: tore_sim::ai::Experience,
    range: f64,
    side: f64,
    up: f64,
    seconds: u64,
) -> (u32, u32) {
    use tore_sim::ai::experience::{ExperienceOrigin, ResolvedExperience};
    use tore_sim::ai::weapon_service::Rounds;
    const SPEED: f64 = 750.;
    let (mut wings, targets) = build(None);
    for actor in wings.mission.actors_mut() {
        actor.set_stations(Vec::new());
    }
    let mut combat = crate::test_support::combat_fixture(false);
    combat.targets = targets;
    let actor = wings.mission.actor_mut(3).unwrap();
    let mut stations = simple_stations(0, 1, AI_STORE_SPEED);
    stations[0].slew = slew;
    stations[0].mount = mount;
    stations[0].employment_limit_deg = None;
    stations[0].store.rounds = Rounds::Finite(1_000_000);
    actor.set_stations(stations);
    actor.set_guns([(1, weapon.clone())].into());
    actor.set_experience(ResolvedExperience {
        level: skill,
        origin: ExperienceOrigin::ExplicitPerObject,
    });
    wings.weapons.insert((3, 1), weapon.clone());
    wings
        .mission
        .order(3, WingRequest::TargetAssignment(TargetOrder::FreeSelection))
        .unwrap()
        .unwrap();
    let mut player =
        flight::State::new(&crate::test_support::aircraft(), [0., 20_000., 0.]).unwrap();
    let (mut fired, mut hit) = (0, 0);
    for tick in 0..seconds * 120 {
        let t = tick as f64 / 120.;
        // The fixture's friendly F/A-18s (1 and 2) are kept far off, so the
        // player is the only fighter the gunner can take.
        for (id, x) in [(1, 60_000.), (2, 62_000.)] {
            wings.mission.actor_mut(id).unwrap().flight_mut().position = [x, 20_000., 0.];
        }
        let bomber = wings.mission.actor_mut(3).unwrap().flight_mut();
        bomber.position = [0., 20_000., SPEED * t];
        bomber.velocity = [0., 0., SPEED];
        bomber.speed = SPEED;
        (bomber.yaw, bomber.pitch, bomber.bank) = (0., 0., 0.);
        player.position = [-side, 20_000. + mount[1] + up, SPEED * t + mount[2] - range];
        player.velocity = [0., 0., SPEED];
        player.speed = SPEED;
        (player.yaw, player.pitch, player.bank) = (0., 0., 0.);
        // The world's order: combat flies the rounds in the air, then the AI
        // steps and its new rounds join them (`World::step`).
        combat.own_mut().hp = 1_000_000;
        combat.step(
            &[tore_sim::combat::live::OwnshipInput {
                aircraft: 0,
                held: false,
                launcher: crate::combat::launcher(&player),
            }],
            flat,
        );
        // Every round that struck, whatever damage its roll did.
        hit += combat
            .ledger
            .take_outcomes()
            .iter()
            .filter(|o| matches!(o.resolution, tore_sim::combat::ledger::Resolution::Hit(_)))
            .count() as u32;
        let before = wings.mission.actor(3).unwrap().rounds_remaining();
        wings
            .step(
                &mut combat,
                &[super::tests::human(&player)],
                &crate::test_support::terrain(),
            )
            .unwrap();
        fired += before - wings.mission.actor(3).unwrap().rounds_remaining();
    }
    (fired, hit)
}

/// The retail B-52 M61, its mount and its slew, from the user's install.
fn retail_tail_gun(id: AircraftId) -> Option<(tore_formats::weapons::Weapon, Vector, Slew)> {
    let media = MediaSource::detect(&install()).ok()?;
    let archives: Vec<_> = ["FA_1.LIB", "FA_2.LIB", "FA_4B.LIB", "FA_4D.LIB"]
        .iter()
        .filter_map(|name| media.archive(name).ok())
        .collect();
    let read = |name: &str| -> std::io::Result<Vec<u8>> {
        archives
            .iter()
            .find_map(|library| library.read(name).ok())
            .ok_or_else(|| std::io::Error::other(format!("missing {name}")))
    };
    let bytes = read(id.pt()).ok()?;
    let aircraft = Aircraft::parse_as(&bytes, id).ok()?;
    let config = live::Configuration::from_source(&aircraft, &read).ok()?;
    let specs = station_specs(&config, false);
    let gun = config
        .stations
        .iter()
        .position(|s| s.slew.is_slewed() && live::is_gun(&s.weapon))?;
    Some((
        config.stations[gun].weapon.clone(),
        specs[gun].mount,
        specs[gun].slew,
    ))
}

/// John's accuracy (2026-12-19): a gunner hits with 75 percent of the rounds
/// it fires at a fighter flying steady 1,250 ft dead astern at Ace, and 15
/// points less a level. Since rounds carry the aircraft's velocity John kept
/// the lower shares the same aim gives (2026-12-22: 62, 47, 33 and 22
/// percent, `gunner::REFERENCE_HIT_SHARE`). Measured with real rounds through
/// the bridge and combat on the retail B-52 tail gun (read from the user's
/// install; skipped without one), each within 5 points.
#[test]
fn a_tail_gunner_hits_with_johns_share_of_its_rounds_at_the_reference_geometry() {
    let Some((weapon, mount, slew)) = retail_tail_gun(AircraftId::B52) else {
        eprintln!("skipped: no retail install at {}", install().display());
        return;
    };
    for skill in tore_sim::ai::Experience::ALL {
        let (fired, hit) = trail(
            &weapon,
            mount,
            slew,
            skill,
            gunner::REFERENCE_RANGE_FT,
            0.,
            0.,
            60,
        );
        let share = f64::from(hit) / f64::from(fired.max(1));
        let wanted = gunner::REFERENCE_HIT_SHARE[skill as usize];
        assert!(fired > 200, "{skill:?}: {fired} rounds");
        assert!(
            (share - wanted).abs() <= 0.05,
            "{skill:?}: {hit} of {fired} ({share:.3}), wanted {wanted}"
        );
    }
}

/// The calibration table the spec reports, printed with `--ignored
/// --nocapture` (set `TORE_GAME_DIR` for the retail gun).
#[test]
#[ignore = "prints the calibration probe's table"]
fn print_the_tail_gunners_hit_shares() {
    for id in [AircraftId::B52, AircraftId::Tu95] {
        let Some((weapon, mount, slew)) = retail_tail_gun(id) else {
            eprintln!("skipped: no retail install");
            return;
        };
        for skill in tore_sim::ai::Experience::ALL {
            let mut line = format!("{id:?} {skill:?}");
            for range in [500., 1_000., 1_250., 1_500., 2_000., 3_000., 4_500.] {
                let (fired, hit) = trail(&weapon, mount, slew, skill, range, 0., 0., 60);
                line += &format!(
                    " {range}:{hit}/{fired}={:.2}",
                    f64::from(hit) / f64::from(fired.max(1))
                );
            }
            for degrees in [10_f64, 20.] {
                let a = degrees.to_radians();
                let (fired, hit) = trail(
                    &weapon,
                    mount,
                    slew,
                    skill,
                    1_250. * a.cos(),
                    1_250. * a.sin(),
                    0.,
                    60,
                );
                line += &format!(
                    " off{degrees}:{hit}/{fired}={:.2}",
                    f64::from(hit) / f64::from(fired.max(1))
                );
            }
            println!("{line}");
        }
    }
}
