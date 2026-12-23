//! The AI envelope harnesses (2026-12-23, docs/spec/ai.md, "Staying inside the
//! envelope"): `--ai-envelope-probe ALT_FT:KT:PITCH_DEG:SECONDS` flies one AI
//! aircraft (`--aircraft`, with its default stores and fuel) alone from that
//! start, so with no target it flies straight at its planned top speed, and
//! prints one `ai-envelope:` line a second and a summary; `--ai-envelope-scan`
//! prints, for every fixed-wing AI aircraft, where its envelope ends and
//! whether full power in level flight takes it there. App harnesses against
//! imported media, not mission state; nothing is written.
use crate::{
    AppResult,
    ai_wings::{AiFlightModel, AiWings, HumanAircraft, HumanSlot},
    combat,
    terrain::Terrain,
};
use std::collections::BTreeMap;
use tore_formats::aircraft::{Aircraft, AircraftId};
use tore_sim::{
    ai::envelope,
    attitude::Basis,
    combat::live,
    flight::{self, PilotInput},
    models::FlightModel,
};

const KT: f64 = 1.68781;
/// Where the probe's aircraft starts: the middle of the theater, flying north.
const START: [f64; 2] = [848_000., 815_000.];

fn parse_aircraft(
    resources: &BTreeMap<String, Vec<u8>>,
    id: AircraftId,
) -> AppResult<(Aircraft, live::Configuration)> {
    let aircraft = Aircraft::parse_as(
        resources
            .get(id.pt())
            .ok_or_else(|| format!("missing {}", id.pt()))?,
        id,
    )?;
    let config = live::Configuration::from_source(&aircraft, |name| {
        resources
            .get(name)
            .cloned()
            .ok_or_else(|| std::io::Error::other(format!("missing {name}")))
    })?;
    Ok((aircraft, config))
}

/// One AI aircraft of `id` alone in a mission at `altitude`, as the roster
/// probe builds one: its default stores, its full tank.
fn lone_wing(
    resources: &BTreeMap<String, Vec<u8>>,
    id: AircraftId,
    config: &live::Configuration,
    altitude: f64,
) -> AppResult<(live::State, AiWings)> {
    use tore_sim::ai::launch::{self, WingId, WingSelection, resolve_wings};
    let wings = resolve_wings(
        &[WingSelection {
            wing: WingId::new(launch::Side::Enemy, 0)?,
            aircraft: id,
            count: 1,
            // Experienced, the replay's B-52 (2026-12-23).
            skill_level: 2,
        }],
        None,
    )?;
    let mut combat = live::State::new(config.clone(), true)?;
    combat.add_dummy(
        config,
        [START[0], altitude, START[1]],
        Basis::new(0.0, 0.0, 0.0),
        live::Side(2),
    );
    let bridge = AiWings::build(&wings, &combat.targets, false, resources)?;
    Ok((combat, bridge))
}

/// `--ai-envelope-probe`: the flight, one line a second.
#[allow(clippy::too_many_arguments)]
pub fn probe(
    resources: &BTreeMap<String, Vec<u8>>,
    world: &Terrain,
    id: AircraftId,
    altitude: f64,
    knots: f64,
    pitch_deg: f64,
    seconds: f64,
    researched: bool,
    fuel: Option<f64>,
) -> AppResult<()> {
    let (aircraft, config) = parse_aircraft(resources, id)?;
    let (mut combat, mut bridge) = lone_wing(resources, id, &config, altitude)?;
    if researched {
        bridge.set_flight_model(AiFlightModel::AllHybrid)?;
    }
    bridge.configure_envelope_probe(knots * KT, pitch_deg.to_radians(), fuel);
    // The player is far off on the other side of the theater, low, so the
    // AI aircraft has nobody to fight.
    let mut player = flight::State::new(&aircraft, [40_000., 3_000., 40_000.])?;
    player.cheats.unlimited_fuel = true;
    let height = |x: f64, z: f64| f64::from(world.height(x as f32, z as f32));
    {
        let actor = &bridge.mission().actors()[0];
        let f = actor.flight();
        let c = f.model().configuration();
        println!(
            "ai-envelope: setup aircraft={} adapter={} alt_ft={altitude:.0} kt={knots:.0} pitch_deg={pitch_deg:.1} fuel_lb={:.0} payload_lb={:.0} empty_lb={:.0} divisor={:.3} airbrake={}",
            id.pt(),
            if f.research.is_some() {
                "hybrid"
            } else {
                "legacy"
            },
            f.fuel,
            f.carried_lbs(),
            c.mass.empty_lbs,
            1. + (f.fuel + f.carried_lbs()) / c.mass.empty_lbs
                * c.aerodynamics.loaded_elevator_percent
                / 100.,
            envelope::has_airbrake(f),
        );
    }
    let ticks = (seconds * 120.).round() as u64;
    let (mut below_1g_ticks, mut recovering_ticks, mut peak_ratio, mut lowest) =
        (0_u64, 0_u64, 0_f64, f64::MAX);
    let mut lost: Option<(f64, String)> = None;
    let mut first_recovery: Option<f64> = None;
    for tick in 0..ticks {
        player.step(&PilotInput::default(), height);
        combat.step(
            &[live::OwnshipInput {
                aircraft: combat.own().aircraft,
                held: false,
                launcher: combat::launcher(&player),
            }],
            height,
        );
        let own = combat.own();
        let human = HumanAircraft::new(HumanSlot::SINGLE_PLAYER, &player, own);
        bridge.step(&mut combat, &[human], world)?;
        let actor = &bridge.mission().actors()[0];
        let f = actor.flight();
        let t = (tick + 1) as f64 / 120.;
        let g_limit = f.positive_g_limit_at(f.speed);
        let ratio = f.overspeed_ratio().unwrap_or(0.);
        let recovery = actor
            .trace()
            .fly
            .as_ref()
            .and_then(|fly| fly.envelope)
            .map(|e| e.recovery.reason.label());
        if !f.crashed {
            if g_limit < 1. {
                below_1g_ticks += 1;
            }
            if recovery.is_some() {
                recovering_ticks += 1;
                first_recovery.get_or_insert(t);
            }
            peak_ratio = peak_ratio.max(ratio);
            lowest = lowest.min(f.position[1]);
        }
        if lost.is_none() && (f.crashed || !actor.alive()) {
            let why = if f.systems.structure.failed {
                "structure"
            } else if f.position[1] - height(f.position[0], f.position[2]) < 100. {
                "ground"
            } else {
                "other"
            };
            lost = Some((t, why.to_owned()));
            println!(
                "ai-envelope: LOST t={t:.2} reason={why} kt={:.1}",
                f.speed / KT
            );
        }
        if (tick + 1) % 120 == 0 {
            let limits = tore_sim::ai::mission::speed_limits_of(f);
            let v = f.velocity;
            let path = v[1].atan2(v[0].hypot(v[2])).to_degrees();
            println!(
                "ai-envelope: t={t:.0} kt={:.1} alt_ft={:.0} path_deg={path:.1} g={:.2} g_limit={g_limit:.2} overspeed={ratio:.3} max_kt={:.1} throttle={:.2} brake={:.2} elevator={:.2} recovery={} activity={:?}",
                f.speed / KT,
                f.position[1],
                f.g,
                limits.maximum.0 / KT,
                f.throttle,
                f.brake,
                f.elevator,
                recovery.unwrap_or("none").replace(' ', "_"),
                actor.activity(),
            );
        }
        if lost.is_some() {
            break;
        }
    }
    println!(
        "ai-envelope: summary aircraft={} destroyed={} lost_at={} reason={} below_1g_s={:.1} recovering_s={:.1} first_recovery={} peak_overspeed={peak_ratio:.3} lowest_ft={lowest:.0}",
        id.pt(),
        if lost.is_some() { "yes" } else { "no" },
        lost.as_ref()
            .map_or("none".into(), |(t, _)| format!("{t:.2}")),
        lost.as_ref().map_or("none", |(_, why)| why.as_str()),
        below_1g_ticks as f64 / 120.,
        recovering_ticks as f64 / 120.,
        first_recovery.map_or("none".into(), |t| format!("{t:.2}")),
    );
    Ok(())
}

/// What full power in level flight does from `start`, at the AI's planned
/// maximum `planned`: wings level, the altitude held by a plain pitch law,
/// for up to `seconds`. `below_1g` counts only the fast side, past `planned`.
struct Level {
    settled_kt: f64,
    held: bool,
    below_1g: bool,
    overspeed: bool,
    destroyed: bool,
}

fn level_full_power(start: &flight::State, planned: f64, seconds: u32) -> Level {
    let mut s = start.clone();
    s.cheats.unlimited_fuel = true;
    let altitude = s.position[1];
    let ground = |_: f64, _: f64| tore_sim::research::Surface::runway(-60_000.);
    let (mut below_1g, mut overspeed) = (false, false);
    let mut last = s.speed;
    for second in 0..seconds {
        for _ in 0..120 {
            let error = altitude - s.position[1];
            let input = PilotInput {
                pitch: (0.004 * error - 0.04 * s.velocity[1] - 0.5 * s.pitch_rate).clamp(-1., 1.),
                roll: (-2. * s.bank).clamp(-1., 1.),
                throttle: Some(1.),
                commands: vec![tore_input::PilotCommand::Set(
                    tore_input::Switch::Burner,
                    true,
                )],
                ..Default::default()
            };
            if s.research.is_some() {
                s.step_surface(&input, ground);
            } else {
                s.step(&input, |_, _| -60_000.);
            }
            below_1g |= s.speed > planned && s.positive_g_limit_at(s.speed) < 1.;
            overspeed |= s.overspeed_ratio().is_some_and(|r| r > 1.);
            if s.crashed {
                return Level {
                    settled_kt: s.speed / KT,
                    held: false,
                    below_1g,
                    overspeed,
                    destroyed: true,
                };
            }
        }
        if second > 60 && (s.speed - last).abs() < 0.05 {
            break;
        }
        last = s.speed;
    }
    Level {
        settled_kt: s.speed / KT,
        held: (s.position[1] - altitude).abs() < 500.,
        below_1g,
        overspeed,
        destroyed: false,
    }
}

/// `--ai-envelope-scan`: the roster table.
pub fn scan(resources: &BTreeMap<String, Vec<u8>>) -> AppResult<()> {
    let filter: Option<Vec<String>> = std::env::var("TORE_ENVELOPE_SCAN").ok().map(|v| {
        v.split(',')
            .map(|s| s.trim().to_ascii_uppercase())
            .collect()
    });
    for id in AircraftId::ALL {
        if filter
            .as_ref()
            .is_some_and(|f| !f.iter().any(|n| id.pt().trim_end_matches(".PT") == n))
        {
            continue;
        }
        let (_, config) = parse_aircraft(resources, id)?;
        let (_, bridge) = lone_wing(resources, id, &config, 10_000.)?;
        let built = bridge.mission().actors()[0].flight().clone();
        for researched in [false, true] {
            let mut base = built.clone();
            if researched && base.research.is_none() {
                base.enable_research(1)?;
            }
            if tore_sim::ai::rotor_adapter::flies(&base) {
                continue;
            }
            for (load, payload) in [("default", built.carried_lbs()), ("no-stores", 0.)] {
                for altitude in [5_000., 12_000., 25_000., 35_000.] {
                    let mut s = base.clone();
                    s.payload_lbs = payload;
                    s.position = [0., altitude, 0.];
                    let limits = tore_sim::ai::mission::speed_limits_of(&s);
                    let Some(over) = s.overspeed_limit_fps() else {
                        println!(
                            "ai-envelope scan: {} {} load={load} alt={altitude:.0} above the ceiling",
                            id.pt(),
                            if researched { "hybrid" } else { "legacy" },
                        );
                        continue;
                    };
                    s.speed = limits.maximum.0;
                    s.velocity = [0., 0., s.speed];
                    s.yaw = 0.;
                    s.pitch = 0.;
                    s.bank = 0.;
                    let c = s.model().configuration();
                    let divisor = 1.
                        + (s.fuel + s.carried_lbs()) / c.mass.empty_lbs
                            * c.aerodynamics.loaded_elevator_percent
                            / 100.;
                    let edge = envelope::g_edge_fps(&s);
                    let level = level_full_power(&s, limits.maximum.0, 240);
                    println!(
                        "ai-envelope scan: {} {} load={load} alt={altitude:.0} divisor={divisor:.2} airbrake={} overspeed_kt={:.0} g_edge_kt={} planned_max_kt={:.0} full_power_kt={:.0} held={} below_1g={} overspeed={} destroyed={}",
                        id.pt(),
                        if researched { "hybrid" } else { "legacy" },
                        if envelope::has_airbrake(&s) {
                            "yes"
                        } else {
                            "no"
                        },
                        over / KT,
                        edge.map_or("none".into(), |e| format!("{:.0}", e / KT)),
                        limits.maximum.0 / KT,
                        level.settled_kt,
                        yes(level.held),
                        yes(level.below_1g),
                        yes(level.overspeed),
                        yes(level.destroyed),
                    );
                }
            }
        }
    }
    Ok(())
}

fn yes(v: bool) -> &'static str {
    if v { "yes" } else { "no" }
}
