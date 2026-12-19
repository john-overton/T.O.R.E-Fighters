//! The loaded-performance sweep (`--loadperf-probe`, 2026-12-19): does the
//! load-dependent drag leave any aircraft underpowered? For each aircraft it
//! builds three loads through the Load Ordnance rules (clean, the default
//! mission load and the heaviest legal load) and flies each on every adapter
//! the aircraft has: the takeoff ground roll and climb-out (hybrid only; the
//! legacy adapter has no ground start), level acceleration at full military
//! and afterburner power at a low and a medium altitude (which gives the
//! maximum level speed and the specific excess power, so the climb rate), and
//! a moderate level turn at the cruise altitude. Rotorcraft on the hybrid
//! adapter are judged by their own trims instead (hover, fastest trimmed
//! level flight). It prints one `loadperf:` line per aircraft, adapter and
//! load; the thresholds that judge them live with the battery scenarios
//! (`tools/battery_scenarios/flight_loads.py`, docs/testing/lane-flight.md).
//!
//! Scripted pilots on flat ground at sea level in a standard atmosphere, no
//! wind, fuel held constant (unlimited fuel), so the weight is the takeoff
//! weight throughout. It records the model, not a best pilot.
use crate::{AppResult, ordnance::Ordnance};
use std::collections::BTreeMap;
use tore_formats::{aircraft::AircraftId, weapons::Weapon};
use tore_sim::{
    attitude::Basis,
    combat::{live::TankStore, loadout::Loadout},
    flight::{PilotInput, State},
    models::FlightModel,
    research::Surface,
    telemetry::Atmosphere,
};
use tore_world::{aircraft_type::AircraftType, combat::Combat};

const KT: f64 = 1.687_81;
const HZ: usize = 120;
const GRAVITY: f64 = 32.174;

/// What the thresholds judge an aircraft as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Fighter,
    Heavy,
    Rotorcraft,
}

impl Class {
    fn of(id: AircraftId, state: &State) -> Self {
        if state
            .model()
            .powered_lift()
            .is_some_and(|lift| lift.rotor.is_some())
        {
            return Self::Rotorcraft;
        }
        match id {
            AircraftId::C130
            | AircraftId::Ac130
            | AircraftId::E3
            | AircraftId::Il76
            | AircraftId::E2
            | AircraftId::B747
            | AircraftId::A310
            | AircraftId::B52
            | AircraftId::B2
            | AircraftId::B1b
            | AircraftId::Tu160
            | AircraftId::Tu95
            | AircraftId::Tu26 => Self::Heavy,
            _ => Self::Fighter,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::Fighter => "fighter",
            Self::Heavy => "heavy",
            Self::Rotorcraft => "rotorcraft",
        }
    }
    /// The low and medium altitudes, ft. The medium one is also the cruise
    /// and attack altitude the turn is flown at.
    fn altitudes(self) -> [f64; 2] {
        match self {
            Self::Fighter => [1_000., 15_000.],
            Self::Heavy => [1_000., 20_000.],
            Self::Rotorcraft => [1_000., 5_000.],
        }
    }
    /// The moderate turn: bank in degrees and the speed it starts at, kt true.
    fn turn(self) -> (f64, f64) {
        match self {
            Self::Fighter => (45., 350.),
            Self::Heavy => (30., 250.),
            Self::Rotorcraft => (30., 100.),
        }
    }
}

/// The record names in a load, for the report.
fn describe(load: &Loadout) -> String {
    let mut parts = Vec::new();
    for (station, quantity) in load.configuration.stations.iter().zip(&load.quantities) {
        if *quantity > 0 && !station.internal {
            parts.push(format!(
                "{}x{}",
                station.weapon.source.trim_end_matches(".JT"),
                quantity
            ));
        }
    }
    for tank in &load.configuration.tanks {
        if let (Some(store), true) = (&tank.store, tank.quantity > 0) {
            parts.push(format!(
                "{}x{}",
                store.source.trim_end_matches(".GAS"),
                tank.quantity
            ));
        }
    }
    for pod in &load.configuration.designator_pods {
        parts.push(pod.store.source.clone());
    }
    if parts.is_empty() {
        "none".into()
    } else {
        parts.join("+")
    }
}

/// Mass of the stores in internal weapon bays (location 3), lb.
fn bay_lbs(load: &Loadout) -> f64 {
    load.configuration
        .stations
        .iter()
        .zip(&load.quantities)
        .zip(&load.hardpoints)
        .filter(|((station, _), hardpoint)| !station.internal && hardpoint.location == 3)
        .map(|((station, quantity), _)| station.weapon.carried_weight_lb() * f64::from(*quantity))
        .sum()
}

/// No external store: every station that is not internal (the gun) emptied,
/// tanks and designator pods off. The tank keeps the default's fuel.
pub fn clean(default: &Loadout) -> AppResult<Loadout> {
    let mut load = default.clone();
    for (station, quantity) in load
        .configuration
        .stations
        .iter()
        .zip(load.quantities.iter_mut())
    {
        if !station.internal {
            *quantity = 0;
        }
    }
    load.configuration.designator_pods.clear();
    load.clear_tanks()?;
    // A full tank, unless that alone is over the maximum takeoff weight (the
    // B-52H), as the default load's tank is capped.
    load.fuel_lbs = load.internal_capacity_lbs;
    let excess = load.total_lbs() - load.maximum_lbs;
    if excess > 0. {
        load.fuel_lbs = (load.fuel_lbs - excess).floor().max(0.);
    }
    Ok(load)
}

/// What one station row can be changed to: each weapon or tank the page's
/// catalog offers it at the station's capacity, one step fewer of what it
/// holds, or nothing. Only changes the Load Ordnance rules accept.
fn alternatives(
    load: &Loadout,
    row: tore_sim::combat::loadout::EditableStation,
    weapons: &[Weapon],
    tanks: &[TankStore],
) -> Vec<Loadout> {
    let mut out = Vec::new();
    let mut keep = |trial: Loadout| {
        if trial.validate_for_editing().is_ok() {
            out.push(trial);
        }
    };
    if let Some(slot) = row.weapon
        && !load.configuration.stations[slot].internal
    {
        for weapon in weapons {
            if !(1..32767).contains(&load.capacity(slot, weapon)) {
                continue;
            }
            let mut trial = load.clone();
            if trial.select(slot, weapon.clone()).is_ok() {
                keep(trial);
            }
        }
        if load.quantities[slot] > 0 {
            let mut trial = load.clone();
            trial.change(slot, -1);
            keep(trial);
        }
    }
    if let Some(slot) = row.tank {
        for tank in tanks {
            if load.tank_capacity(slot, tank) <= 0 {
                continue;
            }
            let mut trial = load.clone();
            if trial.select_tank(slot, tank.clone()).is_ok() {
                keep(trial);
            }
        }
        if load.configuration.tanks[slot].quantity > 0 {
            let mut trial = load.clone();
            if trial.change_tank(slot, -1).is_ok() {
                keep(trial);
            }
        }
    }
    out
}

/// The heaviest load the Load Ordnance page allows with the default's tank.
/// Each station first takes, of everything the page's catalog offers it, the
/// weapon or tank that weighs most at the station's capacity. While that is
/// over the maximum takeoff weight, the load takes the change (a lighter
/// store on one station, or one step fewer) that loses least, or the
/// heaviest change that fits once one does. The load-dependent drag is a
/// mass law, so the heaviest load is its worst case.
pub fn heaviest(default: &Loadout, weapons: &[Weapon], tanks: &[TankStore]) -> AppResult<Loadout> {
    let mut load = clean(default)?;
    load.fuel_lbs = default.fuel_lbs;
    let rows = load.editable_stations();
    for row in &rows {
        if let Some(best) = alternatives(&load, *row, weapons, tanks)
            .into_iter()
            .filter(|trial| trial.total_lbs() > load.total_lbs())
            .max_by(|a, b| a.total_lbs().total_cmp(&b.total_lbs()))
        {
            load = best;
        }
    }
    while load.total_lbs() > load.maximum_lbs {
        let total = load.total_lbs();
        let lighter: Vec<Loadout> = rows
            .iter()
            .flat_map(|row| alternatives(&load, *row, weapons, tanks))
            .filter(|trial| trial.total_lbs() < total)
            .collect();
        let heaviest_first = |a: &&Loadout, b: &&Loadout| a.total_lbs().total_cmp(&b.total_lbs());
        let fits = lighter
            .iter()
            .filter(|trial| trial.total_lbs() <= load.maximum_lbs)
            .max_by(heaviest_first);
        let Some(next) = fits.or_else(|| lighter.iter().max_by(heaviest_first)) else {
            return Err(
                "the heaviest load could not be brought under the maximum takeoff weight".into(),
            );
        };
        load = next.clone();
    }
    load.validate()?;
    Ok(load)
}

/// Ground far below: the airborne runs never touch it.
fn high_ground(_: f64, _: f64) -> Surface {
    Surface::runway(-60_000.)
}

fn sound_kt(altitude: f64) -> f64 {
    let t = Atmosphere::standard(altitude).map_or(288.15, |a| a.temperature_k);
    (1.4 * 287.053 * t).sqrt() / 0.514_444
}

/// Energy height, ft: what climbing at constant speed turns excess power into.
fn energy(s: &State) -> f64 {
    s.position[1] + s.speed * s.speed / (2. * GRAVITY)
}

/// The altitude-hold stick of the performance probe.
fn hold_altitude(s: &State, altitude: f64) -> f64 {
    (0.004 * (altitude - s.position[1]) - 0.04 * s.velocity[1] - 0.5 * s.pitch_rate).clamp(-1., 1.)
}

/// The drag factor `1 + loading * loadedDrag / 100` a what-if law would give
/// this load (`TORE_LOADPERF_LAW`, development only, fixed-wing: the rotorcraft
/// law leaves fuel out; the game's law is
/// unchanged). `None` for the game's own law.
///
/// - `retail`: the decoded original's loading, fuel and stores over the
///   maximum takeoff weight less the empty weight, at most 100 percent
///   (`tore_formats::flight_model::loading`).
/// - `nobay`: the game's law without the stores in internal bays.
/// - `cap:N`: the game's law, the added drag held to at most N percent.
fn what_if_factor(law: &str, s: &State, bay_lbs: f64) -> AppResult<Option<f64>> {
    let c = s.model().configuration();
    let percent = c.aerodynamics.loaded_drag_percent / 100.;
    let carried = s.fuel + s.carried_lbs();
    let game = 1. + carried / c.mass.empty_lbs * percent;
    Ok(Some(match law {
        "game" => return Ok(None),
        "retail" => {
            let span = (c.mass.max_takeoff_lbs - c.mass.empty_lbs).max(1.);
            1. + (carried / span).min(1.) * percent
        }
        "nobay" => 1. + (carried - bay_lbs).max(0.) / c.mass.empty_lbs * percent,
        other => match other
            .strip_prefix("cap:")
            .and_then(|n| n.parse::<f64>().ok())
        {
            Some(cap) => game.min(1. + cap / 100.),
            None => return Err(format!("unknown TORE_LOADPERF_LAW {other}").into()),
        },
    }))
}

/// The loaded aircraft at rest before any run: the game's own reset of the
/// load onto a fresh flight (fuel, payload, external tanks), fuel held. A
/// what-if law is flown by giving this flight's record the `loadedDrag` that
/// makes the game's law equal it for this load (the load is constant: fuel
/// is held).
fn prepare(
    data: &BTreeMap<String, Vec<u8>>,
    kind: &AircraftType,
    load: &Loadout,
    hybrid: bool,
    law: &str,
) -> AppResult<State> {
    let build = |profile: &tore_formats::aircraft::Aircraft| -> AppResult<State> {
        let mut combat = Combat::with_loadout(kind, load)?;
        let mut s = State::new(profile, [0., 1_000., 0.])?;
        if hybrid {
            s.enable_research(1)?;
        }
        combat.reset(&mut s)?;
        s.cheats.unlimited_fuel = true;
        s.update_stall_scale();
        Ok(s)
    };
    // What-if record values (`TORE_LOADPERF_FIELD=gearDrag=23,...`,
    // development only): PLANE block words of every aircraft swept.
    let fields = std::env::var("TORE_LOADPERF_FIELD").unwrap_or_default();
    let mut profile = AircraftType::load(data, kind.profile.id)?.profile;
    for pair in fields.split(',').filter(|p| !p.is_empty()) {
        let (key, value) = pair
            .split_once('=')
            .ok_or_else(|| format!("TORE_LOADPERF_FIELD {pair} is not key=value"))?;
        profile
            .fields
            .get_mut(key)
            .ok_or_else(|| format!("the record has no {key}"))?
            .value = value.to_owned();
    }
    let s = build(&profile)?;
    let Some(factor) = what_if_factor(law, &s, bay_lbs(load))? else {
        return Ok(s);
    };
    let c = s.model().configuration();
    let loading = (s.fuel + s.carried_lbs()) / c.mass.empty_lbs;
    if loading <= 0. {
        return Ok(s);
    }
    let percent = ((factor - 1.) / loading * 100.).round().max(0.);
    profile
        .fields
        .get_mut("loadedDrag")
        .ok_or("the record has no loadedDrag")?
        .value = format!("{percent:.0}");
    build(&profile)
}

/// `base` in level flight at `altitude` and `kt` true, gear and flaps up,
/// full throttle, afterburner as asked.
fn airborne(base: &State, altitude: f64, kt: f64, burner: bool) -> State {
    let mut s = base.clone();
    s.position = [0., altitude, 0.];
    s.yaw = 0.;
    s.pitch = 0.;
    s.bank = 0.;
    s.speed = kt * KT;
    s.velocity = Basis::new(0., 0., 0.).forward.map(|v| v * s.speed);
    s.gear_down = false;
    s.gear = 0.;
    s.flaps_down = false;
    s.flaps = 0.;
    s.brake_out = false;
    s.brake = 0.;
    s.throttle = 1.;
    s.burner = burner;
    s.update_stall_scale();
    if s.research.is_some() {
        // A vectoring jet trims its nozzles for forward flight, as a mission's
        // airborne start does; a conventional aircraft is left as it is.
        s.start_airborne([0.; 3]);
        s.throttle = 1.;
        s.burner = burner;
    }
    s
}

/// A level acceleration run: full power, altitude held, until the speed
/// settles or reaches the envelope's top speed.
#[derive(Default)]
struct Level {
    /// Speed it settled at (or stopped at), kt true.
    end_kt: f64,
    settled: bool,
    /// Stopped at the top speed of the 1 G envelope (the overspeed limit).
    edge: bool,
    /// Stopped because full back stick could no longer hold the altitude
    /// (500 ft lost): the speed then is `end_kt`.
    sink: bool,
    crashed: bool,
    /// Best specific excess power seen, ft/s, and the speed there, kt.
    best_ps: f64,
    best_ps_kt: f64,
    /// Largest altitude error, ft.
    drift_ft: f64,
    /// The loading drag factor `1 + loading * loadedDrag / 100` the model
    /// applied, from its trace: the load drag over the clean airframe drag.
    drag_factor: Option<f64>,
}

fn level(base: &State, altitude: f64, from_kt: f64, burner: bool, seconds: usize) -> Level {
    let mut s = airborne(base, altitude, from_kt, burner);
    let mut out = Level::default();
    let mut window = (energy(&s), s.speed);
    let mut speeds = Vec::new();
    for second in 0..seconds {
        for _ in 0..HZ {
            let input = PilotInput {
                pitch: hold_altitude(&s, altitude),
                roll: (-2. * s.bank).clamp(-1., 1.),
                throttle: Some(1.),
                ..Default::default()
            };
            s.step_surface(&input, high_ground);
            if s.crashed {
                out.crashed = true;
                out.end_kt = s.speed / KT;
                return out;
            }
            out.drift_ft = out.drift_ft.max((s.position[1] - altitude).abs());
        }
        if out.drift_ft > 500. {
            out.sink = true;
            break;
        }
        if out.drag_factor.is_none()
            && let Some(t) = s.trace().adapter.as_ref()
            && t.forces.drag.airframe_lbf > 0.
        {
            out.drag_factor = Some(1. + t.forces.drag.load_lbf / t.forces.drag.airframe_lbf);
        }
        speeds.push(s.speed / KT);
        if std::env::var_os("TORE_LOADPERF_TRACE").is_some() && second % 5 == 0 {
            eprintln!(
                "trace level alt={altitude:.0} burner={burner} t={second} kt={:.1} y={:.0} pitch={:.2} g={:.2} crashed={}",
                s.speed / KT,
                s.position[1],
                s.pitch.to_degrees(),
                s.g,
                s.crashed
            );
        }
        if (second + 1) % 2 == 0 {
            let ps = (energy(&s) - window.0) / 2.;
            if ps > out.best_ps {
                out.best_ps = ps;
                out.best_ps_kt = 0.5 * (s.speed + window.1) / KT;
            }
            window = (energy(&s), s.speed);
        }
        if s.overspeed_ratio().is_some_and(|r| r >= 0.995) {
            out.edge = true;
            break;
        }
        if second >= 20 && speeds.len() >= 6 {
            let n = speeds.len();
            if (speeds[n - 1] - speeds[n - 6]).abs() / 5. < 0.05 {
                out.settled = true;
                break;
            }
        }
    }
    out.end_kt = s.speed / KT;
    out
}

/// A level turn at a constant bank, altitude held, the throttle holding the
/// start speed up to full military power (a pilot's turn).
#[derive(Default)]
struct Turn {
    end_kt: f64,
    /// Mean throttle over the last 20 s (1 is full military power).
    throttle: f64,
    /// Speed change over the last 20 s, kt/s (negative: still slowing).
    trend: f64,
    /// Largest altitude error after the first 10 s, ft.
    drift_ft: f64,
    g: f64,
    /// Lowest envelope G limit met in the turn (hybrid; the legacy adapter
    /// keeps no trace): under the bank's load factor the turn is lift-limited
    /// at that speed, not short of thrust.
    limit_g: Option<f64>,
    crashed: bool,
}

fn turn(base: &State, altitude: f64, kt: f64, bank_deg: f64) -> Turn {
    let seconds = 120;
    let mut s = airborne(base, altitude, kt, false);
    s.throttle = 0.7;
    let mut integral = 0.7;
    let bank = bank_deg.to_radians();
    s.bank = bank;
    let feed = (1. / bank.cos() - 1.) / 6.5;
    let mut out = Turn::default();
    let mut speeds = Vec::new();
    for second in 0..seconds {
        for _ in 0..HZ {
            let error = altitude - s.position[1];
            let error_kt = kt - s.speed / KT;
            integral = (integral + 0.01 * error_kt / HZ as f64).clamp(0., 1.);
            let throttle = (integral + 0.05 * error_kt).clamp(0., 1.);
            let input = PilotInput {
                pitch: (feed + 0.003 * error - 0.05 * s.velocity[1]).clamp(-1., 1.),
                roll: (2. * (bank - s.bank)).clamp(-1., 1.),
                throttle: Some(throttle),
                ..Default::default()
            };
            s.step_surface(&input, high_ground);
            if s.crashed {
                out.crashed = true;
                out.end_kt = s.speed / KT;
                return out;
            }
            if second >= 10 {
                out.drift_ft = out.drift_ft.max(error.abs());
            }
            out.g = s.g;
            if let Some(limit) = s.trace().adapter.as_ref().map(|t| t.envelope.limits_g[1]) {
                out.limit_g = Some(out.limit_g.map_or(limit, |l: f64| l.min(limit)));
            }
            if second >= seconds - 20 {
                out.throttle += s.throttle / (20 * HZ) as f64;
            }
        }
        speeds.push(s.speed / KT);
    }
    out.end_kt = s.speed / KT;
    let n = speeds.len();
    out.trend = (speeds[n - 1] - speeds[n - 21]) / 20.;
    out
}

/// Takeoff from a flat sea-level runway and the climb-out after it.
#[derive(Default)]
struct Takeoff {
    /// Ground roll to liftoff, ft, and the speed there, kt.
    liftoff: Option<(f64, f64)>,
    /// Climb rate over the 30 s to one minute after liftoff, ft/min.
    climb_fpm: Option<f64>,
    /// Height one minute after liftoff, ft.
    height_60s: Option<f64>,
    /// Where it crashed, if it did: phase, seconds, height, speed and pitch.
    crash: Option<String>,
}

fn crash_note(phase: &str, second: usize, s: &State) -> Option<String> {
    Some(format!(
        "{phase}@{second}s,{:.0}ft,{:.0}kt,pitch{:.1}",
        s.position[1],
        s.speed / KT,
        s.pitch.to_degrees()
    ))
}

fn takeoff(base: &State, burner: bool) -> AppResult<Takeoff> {
    let mut s = base.clone();
    s.start_on_runway([0.; 3], 0.)?;
    s.brake_out = false;
    s.throttle = 1.;
    s.burner = burner;
    let runway = |_: f64, _: f64| Surface::runway(0.);
    let mut out = Takeoff::default();
    // The app's takeoff script: a steady 0.35 back stick until 100 ft up,
    // pulled to full back stick if the nose has not come up by 1.3 times the
    // loaded minimum speed with full flaps (a vectoring jet at its maximum
    // weight needs more than 0.6 to rotate on its nozzles-aft roll).
    let clearance = s.position[1];
    let rotate_late = 1.3 * s.minimum_level_speed(0., 1.);
    for tick in 0..HZ * 240 {
        // The gear comes up once the aircraft is 10 ft up and climbing, as a
        // pilot raises it (the app's own takeoff script keeps it down).
        let commands = if s.gear_down && s.position[1] > clearance + 10. && s.velocity[1] > 0. {
            vec![tore_sim::flight::PilotCommand::Set(
                tore_sim::flight::Switch::Gear,
                false,
            )]
        } else {
            Vec::new()
        };
        s.step_surface(
            &PilotInput {
                pitch: if s.speed > rotate_late { 1. } else { 0.35 },
                throttle: Some(1.),
                commands,
                ..Default::default()
            },
            runway,
        );
        if s.crashed {
            out.crash = crash_note("roll", tick / HZ, &s);
            return Ok(out);
        }
        if std::env::var_os("TORE_LOADPERF_TRACE").is_some() && tick % (2 * HZ) == 0 {
            let adapter = s.trace().adapter.as_ref();
            eprintln!(
                "trace takeoff t={} x={:.0} kt={:.1} y={:.1} pitch={:.2} gear={:.2} flaps={:.2} drag={:?} thrust={:?}",
                tick / HZ,
                s.position[0].hypot(s.position[2]),
                s.speed / KT,
                s.position[1],
                s.pitch.to_degrees(),
                s.gear,
                s.flaps,
                adapter.map(|t| t.forces.drag),
                adapter.map(|t| t.power.thrust_lbf),
            );
        }
        if out.liftoff.is_none() && !s.research.as_ref().is_some_and(|r| r.on_ground) && s.ticks > 1
        {
            out.liftoff = Some((s.position[0].hypot(s.position[2]), s.speed / KT));
        }
        if s.position[1] > clearance + 100. {
            break;
        }
        if s.position[0].hypot(s.position[2]) > 30_000. {
            out.liftoff = None;
            break;
        }
    }
    if out.liftoff.is_none() || s.position[1] <= clearance + 100. {
        out.liftoff = None;
        return Ok(out);
    }
    // Climb-out: flaps up past 300 ft once 1.05 times the loaded flaps-up
    // minimum level speed is reached, the pitch flying a safe climb speed
    // (the bomber probe's integrating speed hold), 1.2 times the liftoff
    // speed or 1.15 times that minimum, whichever is higher, the nose never
    // under 2 degrees up. A climb at that speed, not the best climb: the
    // level runs give that.
    let liftoff_kt = out.liftoff.map_or(150., |l| l.1);
    let clean_min = s.minimum_level_speed(0., 0.) / KT;
    let target = (1.2 * liftoff_kt).max(1.15 * clean_min);
    let floor = 2.;
    let mut want = s.pitch.to_degrees().max(5.);
    let mut last = s.speed / KT;
    let mut half = None;
    for second in 0..60 {
        for _ in 0..HZ {
            let speed = s.speed / KT;
            want = (want + (speed - target) * 0.004 / HZ as f64).clamp(floor, 25.);
            let accel = (speed - last) * HZ as f64;
            last = speed;
            let command = (want + 0.12 * (speed - target) + 1.5 * accel).clamp(floor, 25.);
            let mut commands = Vec::new();
            if s.gear_down && s.position[1] > 50. {
                commands.push(tore_sim::flight::PilotCommand::Set(
                    tore_sim::flight::Switch::Gear,
                    false,
                ));
            }
            if s.flaps_down && s.position[1] > 300. && speed > 1.05 * clean_min {
                commands.push(tore_sim::flight::PilotCommand::Set(
                    tore_sim::flight::Switch::Flaps,
                    false,
                ));
            }
            s.step_surface(
                &PilotInput {
                    pitch: (0.06 * (command - s.pitch.to_degrees())
                        - 0.03 * s.pitch_rate.to_degrees())
                    .clamp(-1., 1.),
                    roll: (-2. * s.bank).clamp(-1., 1.),
                    throttle: Some(1.),
                    commands,
                    ..Default::default()
                },
                runway,
            );
            if s.crashed {
                out.crash = crash_note("climb", second, &s);
                return Ok(out);
            }
        }
        if second == 29 {
            half = Some(s.position[1]);
        }
    }
    out.height_60s = Some(s.position[1]);
    out.climb_fpm = half.map(|h| (s.position[1] - h) * 2.);
    Ok(out)
}

/// The fastest level flight a rotorcraft trims at `altitude`, kt true, in
/// 5 kt steps; `None` when it cannot even hover there.
fn rotor_top_speed(base: &State, altitude: f64) -> (Option<f64>, Option<f64>) {
    let trim = |kt: f64| -> Option<f64> {
        let mut s = base.clone();
        s.position = [0., altitude, 0.];
        s.velocity = [0.; 3];
        s.speed = 0.;
        let lift = s.model().powered_lift()?;
        let fps = kt * KT;
        let ok = if let Some(tilt) = lift.tiltrotor {
            s.trim_tiltrotor(fps, 0.) || s.trim_tiltrotor(fps, tilt.helicopter_nacelle_degrees)
        } else if kt == 0. {
            s.trim_hover()
        } else {
            s.trim_single_rotor(fps) || s.trim_tandem(fps)
        };
        ok.then_some(s.lift_controls.collective)
    };
    let hover = trim(0.);
    let mut top = None;
    let mut misses = 0;
    let mut kt = 10.;
    while kt <= 400. && misses < 4 {
        if trim(kt).is_some() {
            top = Some(kt);
            misses = 0;
        } else if top.is_some() {
            misses += 1;
        }
        kt += 5.;
    }
    (hover, top)
}

fn number(value: Option<f64>, digits: usize) -> String {
    value.map_or_else(|| "none".into(), |v| format!("{v:.digits$}"))
}

/// One aircraft, every adapter, every load.
fn sweep(data: &BTreeMap<String, Vec<u8>>, key: &str, id: AircraftId) -> AppResult<()> {
    let kind = AircraftType::load(data, id)?;
    let law_name = std::env::var("TORE_LOADPERF_LAW").unwrap_or_else(|_| "game".into());
    let read = |name: &str| {
        data.get(name)
            .cloned()
            .ok_or_else(|| std::io::Error::other(format!("missing loadout resource {name}")))
    };
    let default = Loadout::new(&kind.profile, read)?;
    let ordnance = Ordnance::new(default.clone(), data)?;
    let heavy = heaviest(
        &default,
        ordnance.catalog_weapons(),
        ordnance.catalog_tanks(),
    );
    let loads = [
        ("clean", clean(&default)),
        ("default", Ok(default.clone())),
        ("heavy", heavy),
    ];
    for (name, load) in loads {
        let load = match load {
            Ok(load) => load,
            Err(error) => {
                println!("loadperf: aircraft={key} load={name} error=\"{error}\"");
                continue;
            }
        };
        for hybrid in [true, false] {
            let model = if hybrid { "hybrid" } else { "legacy" };
            let base = match prepare(data, &kind, &load, hybrid, &law_name) {
                Ok(base) => base,
                Err(error) => {
                    println!(
                        "loadperf: aircraft={key} model={model} load={name} error=\"{error}\""
                    );
                    continue;
                }
            };
            let c = base.model().configuration();
            let class = Class::of(id, &base);
            let afterburner = c.propulsion.afterburner_thrust_lbf > 0.;
            let empty = c.mass.empty_lbs;
            let carried = base.carried_lbs();
            let gross = empty + base.fuel + carried;
            // The loading law as the model states it, and the payload the
            // load ordnance total implies: the two must agree.
            let law =
                1. + (base.fuel + carried) / empty * c.aerodynamics.loaded_drag_percent / 100.;
            let implied = load.total_lbs() - load.empty_lbs - load.fuel_lbs;
            let mut line = format!(
                "loadperf: aircraft={key} model={model} load={name} law={law_name} class={} afterburner={afterburner} empty_lb={empty:.0} fuel_lb={:.0} carried_lb={carried:.0} load_total_payload_lb={implied:.0} external_fuel_lb={:.0} bay_lb={:.0} gross_lb={gross:.0} max_takeoff_lb={:.0} loaded_drag_pct={:.0} drag_law={law:.3} gear_drag={} flaps_drag={}",
                class.name(),
                base.fuel,
                base.systems.external_lbs(),
                bay_lbs(&load) + 0.,
                c.mass.max_takeoff_lbs,
                c.aerodynamics.loaded_drag_percent,
                c.native.drag.gear,
                c.native.drag.flaps,
            );
            let [low, medium] = class.altitudes();
            if class == Class::Rotorcraft && hybrid {
                let (hover, low_top) = rotor_top_speed(&base, low);
                let (_, medium_top) = rotor_top_speed(&base, medium);
                line += &format!(
                    " hover_collective={} vmax_low_kt={} vmax_medium_kt={}",
                    number(hover, 3),
                    number(low_top, 0),
                    number(medium_top, 0),
                );
                println!("{line} stores={}", describe(&load));
                continue;
            }
            if hybrid {
                let t = takeoff(&base, afterburner)?;
                line += &format!(
                    " roll_ft={} liftoff_kt={} climbout_fpm={} height_60s_ft={} takeoff_crashed={} takeoff_crash={}",
                    number(t.liftoff.map(|l| l.0), 0),
                    number(t.liftoff.map(|l| l.1), 1),
                    number(t.climb_fpm, 0),
                    number(t.height_60s, 0),
                    t.crash.is_some(),
                    t.crash.as_deref().unwrap_or("none"),
                );
            }
            let seconds = if class == Class::Heavy { 900 } else { 600 };
            // The medium altitude's slowest level flight and military top
            // speed, for the turn's speed.
            let mut turn_band = (0., f64::MAX);
            for (band, altitude) in [("low", low), ("medium", medium)] {
                let mut floor = base.clone();
                floor.position[1] = altitude;
                floor.update_stall_scale();
                let slow = floor.minimum_level_speed(altitude, 0.) / KT;
                let top = floor.overspeed_limit_fps().unwrap_or(0.) / KT;
                let start = (1.3 * slow).max(if class == Class::Heavy { 160. } else { 200. });
                let start = if top > 0. {
                    start.min(0.7 * top)
                } else {
                    start
                };
                line += &format!(
                    " {band}_alt_ft={altitude:.0} {band}_top_kt={top:.0} {band}_min_kt={slow:.0}"
                );
                for burner in [false, true] {
                    if burner && !afterburner {
                        continue;
                    }
                    let power = if burner { "ab" } else { "mil" };
                    let run = level(&base, altitude, start, burner, seconds);
                    if band == "medium" && !burner {
                        turn_band = (slow, run.end_kt.min(0.9 * top));
                    }
                    line += &format!(
                        " {band}_{power}_vmax_kt={:.0} {band}_{power}_mach={:.2} {band}_{power}_settled={} {band}_{power}_edge={} {band}_{power}_sink={} {band}_{power}_crashed={} {band}_{power}_roc_fpm={:.0} {band}_{power}_roc_kt={:.0} {band}_{power}_drift_ft={:.0} {band}_{power}_drag_factor={}",
                        run.end_kt,
                        run.end_kt / sound_kt(altitude),
                        run.settled,
                        run.edge,
                        run.sink,
                        run.crashed,
                        run.best_ps * 60.,
                        run.best_ps_kt,
                        run.drift_ft,
                        number(run.drag_factor, 3),
                    );
                }
            }
            // At the class's cruise speed, or 1.5 times the slowest level
            // flight if that is faster (a loaded bomber's 1 G minimum at
            // 20,000 ft is about 270 kt; at 1.3 times it a loaded Tu-160's
            // envelope still allows only 1.15 G, under a 30 degree bank's
            // 1.155), never faster than military power holds level.
            let (bank, kt) = class.turn();
            let kt = kt.max(1.5 * turn_band.0).min(0.95 * turn_band.1);
            let t = turn(&base, medium, kt, bank);
            line += &format!(
                " turn_bank_deg={bank:.0} turn_start_kt={kt:.0} turn_end_kt={:.0} turn_throttle={:.2} turn_trend_kt_s={:.2} turn_drift_ft={:.0} turn_g={:.2} turn_limit_g={} turn_crashed={}",
                t.end_kt,
                t.throttle,
                t.trend,
                t.drift_ft,
                t.g,
                number(t.limit_g, 2),
                t.crashed
            );
            println!("{line} stores={}", describe(&load));
        }
    }
    Ok(())
}

/// `--loadperf-probe all|AIRCRAFT[,AIRCRAFT...]`.
pub fn run(data: &BTreeMap<String, Vec<u8>>, spec: &str) -> AppResult<()> {
    let ids: Vec<(String, AircraftId)> = if spec == "all" {
        AircraftId::ALL
            .into_iter()
            .chain([AircraftId::Faxx, AircraftId::TornadoClean])
            .map(|id| (id.selection_key().to_ascii_lowercase(), id))
            .collect()
    } else {
        spec.split(',')
            .map(|key| Ok((key.to_owned(), AircraftId::parse(key)?)))
            .collect::<tore_formats::Result<_>>()?
    };
    for (key, id) in ids {
        if let Err(error) = sweep(data, &key, id) {
            println!("loadperf: aircraft={key} error=\"{error}\"");
        }
    }
    println!("loadperf: done");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tore_formats::aircraft::Hardpoint;

    /// Two wing stations (a light store, room for 4) and an internal gun,
    /// synthetic numbers only.
    fn fixture() -> (Loadout, Vec<Weapon>) {
        let mut config = tore_world::test_support::combat_fixture(true)
            .own()
            .configuration()
            .clone();
        config.stations[0].weapon.source = "AIM9M.JT".into();
        config.stations[0].weapon.flags |= 0x10002;
        config.stations[0].count = 4;
        let mut gun = config.stations[0].clone();
        gun.weapon.source = "M61.JT".into();
        gun.weapon.flags |= 0x80;
        gun.internal = true;
        gun.count = 500;
        config.stations.push(config.stations[0].clone());
        config.stations.push(gun);
        config.hardpoint_slots = vec![Some(0), Some(1), Some(2)];
        let light = config.stations[0].weapon.clone();
        let mut heavy = light.clone();
        heavy.source = "AIM120.JT".into();
        heavy.weight = light.weight * 40;
        let loadout = Loadout {
            aircraft: config.aircraft,
            configuration: config,
            quantities: vec![2, 0, 500],
            fuel_lbs: 1_000.,
            internal_capacity_lbs: 3_000.,
            empty_lbs: 10_000.,
            maximum_lbs: 20_000.,
            cheat: false,
            tank_hardpoints: vec![],
            hardpoints: (0..3)
                .map(|i| Hardpoint {
                    location: if i == 2 { 2 } else { 4 },
                    flags: if i == 2 { 8 } else { 0x60 },
                    position: [0; 3],
                    store: Some(if i == 2 { "M61.JT" } else { "AIM9M.JT" }.into()),
                    count: if i == 2 { 500 } else { 4 },
                    weight_class: 0,
                    slew: [0; 4],
                })
                .collect(),
        };
        (loadout, vec![light, heavy])
    }

    fn payload(load: &Loadout) -> f64 {
        load.total_lbs() - load.empty_lbs - load.fuel_lbs
    }

    #[test]
    fn clean_keeps_the_gun_and_fills_the_tank() {
        let (default, _) = fixture();
        let load = clean(&default).unwrap();
        assert_eq!(load.quantities, vec![0, 0, 500]);
        assert_eq!(payload(&load), 0.);
        assert_eq!(load.fuel_lbs, 3_000.);
    }

    #[test]
    fn clean_caps_the_tank_at_the_maximum_takeoff_weight() {
        let (mut default, _) = fixture();
        default.maximum_lbs = 12_000.;
        let load = clean(&default).unwrap();
        assert_eq!(load.fuel_lbs, 2_000.);
        load.validate().unwrap();
    }

    #[test]
    fn heaviest_takes_the_heaviest_store_everywhere_it_fits() {
        let (default, weapons) = fixture();
        let heavy_lb = weapons[1].carried_weight_lb();
        let load = heaviest(&default, &weapons, &[]).unwrap();
        for slot in 0..2 {
            assert_eq!(load.configuration.stations[slot].weapon.source, "AIM120.JT");
            assert_eq!(
                i32::from(load.quantities[slot]),
                load.capacity(slot, &weapons[1])
            );
        }
        assert_eq!(load.quantities[2], 500, "the gun is not a store");
        assert_eq!(load.fuel_lbs, default.fuel_lbs);
        let stations = f64::from(load.quantities[0] + load.quantities[1]);
        assert!((payload(&load) - stations * heavy_lb).abs() < 1e-6);
        load.validate().unwrap();
    }

    #[test]
    fn heaviest_steps_down_to_the_maximum_takeoff_weight() {
        let (mut default, weapons) = fixture();
        let heavy_lb = weapons[1].carried_weight_lb();
        let full = heaviest(&default, &weapons, &[]).unwrap();
        // Room for all but one and a half heavy stores.
        default.maximum_lbs = full.total_lbs() - 1.5 * heavy_lb;
        let load = heaviest(&default, &weapons, &[]).unwrap();
        load.validate().unwrap();
        assert!(load.total_lbs() <= load.maximum_lbs);
        // Nothing the page allows is heavier and still fits: two heavy stores
        // fewer would waste a whole store's weight.
        assert!(load.total_lbs() > default.maximum_lbs - heavy_lb);
    }
}
