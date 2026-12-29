//! Deterministic 120 Hz free-flight adapter. PT facts are recovered; integration is authored.
mod airframe;
pub mod exact;
pub mod powered;
pub mod trace;
use crate::attitude::{Basis, cross, dot, unit};
use crate::models::{Conditions, FlightModel};
use tore_formats::aircraft::Aircraft;
pub use tore_input::{FlightAxis, PilotCommand, PilotInput, Switch};
pub use trace::FlightTrace;
pub const DT: f64 = 1.0 / 120.0;
/// B11 (fitted, coordinator, 2026-12-27): a full internal load dumps in
/// this many seconds (30 min; a B-52 about 170 lb/s).
pub const FUEL_DUMP_SECONDS: f64 = 1_800.0;
/// The message shown when the gear key is pressed with weight on the wheels.
pub const GROUND_SENSOR_MESSAGE: &str = "Ground sensor preventing gear retraction";
/// Hover hold's announcements (VTOL overhaul design 5.4).
pub const HOVER_HOLD_ENGAGED: &str = "Hover hold engaged";
pub const HOVER_HOLD_OFF: &str = "Hover hold off";
/// Share of its top speed at which the cockpit starts to shake, and the share at
/// which the shake is at its clear maximum (agent decisions on numbers John
/// asked for, 2026-09-29).
pub const OVERSPEED_SHAKE_START: f64 = 0.95;
pub const OVERSPEED_SHAKE_FULL: f64 = 1.0;
/// Continuous overspeed deadline at the fixed 120 Hz simulation rate.
pub const OVERSPEED_DEADLINE_TICKS: u32 = 1200;
// Weight-scaled stall speed (hybrid adapter): the imported envelope's left edges
// are the aircraft's minimum speeds at its reference weight, and they grow with
// the square root of the weight over it. The reference weight is the empty weight
// times a fitted fraction per aircraft,
// [`crate::models::STALL_REFERENCE_FRACTIONS`]. `opinionated` (requested by John,
// 2026-09-29; the reference weights are agent decisions,
// docs/spec/takeoff-ground-contact.md).
static RETAIL_STALL_SPEEDS: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
/// `--retail-stall-speeds`: switch the weight scaling off for the whole process, so
/// the retail polygon speeds stay reproducible.
pub fn retail_stall_speeds() -> bool {
    // `TORE_RETAIL_STALL_SPEEDS=1` does the same for test runs, which cannot
    // pass the flag (for example to compare the golden fingerprints).
    static ENVIRONMENT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    RETAIL_STALL_SPEEDS.load(std::sync::atomic::Ordering::Relaxed)
        || *ENVIRONMENT.get_or_init(|| std::env::var_os("TORE_RETAIL_STALL_SPEEDS").is_some())
}
pub fn set_retail_stall_speeds(retail: bool) {
    RETAIL_STALL_SPEEDS.store(retail, std::sync::atomic::Ordering::Relaxed);
}
/// The row above which the weight scaling of the slow edges has faded out.
pub const STALL_SCALE_FADE_G: i32 = 4;
/// The multiplier for the slow edge of the `g` row, given the multiplier `scale`
/// for the 1 G and 2 G rows. The rows for 2 G and under (and the 0 G and
/// negative rows they mirror) take all of it, which sets the stall, liftoff and
/// approach speeds. It fades linearly to nothing at the 4 G row
/// ([`STALL_SCALE_FADE_G`], about twice the stall speed) and the rows above it are
/// the imported ones. Weight already takes G off at every speed through the
/// loaded-elevator divisor, so scaling the high-G edges too would count it twice
/// and cost a fuelled fighter most of its G at combat speed: an F/A-18D at
/// 450 knots would pull 3.8 G instead of 7.6. `opinionated` (requested by John,
/// 2026-09-29; agent decision). `top_g` is the aircraft's highest row, so an
/// aircraft with fewer rows fades sooner.
pub fn row_scale(g: i32, top_g: i32, scale: f64) -> f64 {
    let g = g.abs();
    let end = STALL_SCALE_FADE_G.min(top_g);
    if g <= 2 || end <= 2 {
        return scale;
    }
    let share = f64::from((end - g).max(0)) / f64::from(end - 2);
    1. + (scale - 1.) * share.clamp(0., 1.)
}
/// The envelope with its slow edge multiplied by `scale`: the vertices from the
/// first (slowest, lowest) up to the highest one make the slow side of the
/// polygon, and are moved out; the fast side stays. Each moved vertex is held
/// to the fast side at its height so the polygon cannot cross itself. Every imported
/// envelope row is drawn this way (checked for all 12 aircraft).
pub fn scale_left_edge(
    envelope: &tore_formats::aircraft::Envelope,
    scale: f64,
) -> tore_formats::aircraft::Envelope {
    let mut scaled = envelope.clone();
    let top = envelope
        .points
        .iter()
        .map(|p| p[1])
        .fold(f64::NEG_INFINITY, f64::max);
    let Some(top_index) = envelope.points.iter().position(|p| p[1] == top) else {
        return scaled;
    };
    for (point, original) in scaled.points[..=top_index].iter_mut().zip(&envelope.points) {
        // Held to the fast side of the polygon at the same height.
        let fast = envelope
            .speeds(original[1])
            .map_or(original[0], |(_, high)| high);
        point[0] = (original[0] * scale).min(fast.max(original[0]));
    }
    scaled
}
/// Stall speed multiplier for an aircraft of `weight_lbs` whose polygon holds at
/// `reference_lbs`: the square root of the weight ratio, finite for any input.
pub fn stall_scale_for(weight_lbs: f64, reference_lbs: f64) -> f64 {
    if reference_lbs.is_nan() || reference_lbs <= 0. || !weight_lbs.is_finite() {
        return 1.;
    }
    (weight_lbs.max(0.25 * reference_lbs) / reference_lbs).sqrt()
}
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    model: crate::models::AircraftModel,
    pub research: Option<crate::research::Research>,
    /// The imported envelope polygons before the weight scaling, and the scale
    /// the model's polygons carry now (see [`State::stall_scale`]).
    raw_envelopes: Option<std::sync::Arc<Vec<tore_formats::aircraft::Envelope>>>,
    envelope_scale: f64,
    pub native: Option<crate::native::Native>,
    pub position: [f64; 3],
    pub yaw: f64,
    pub pitch: f64,
    pub bank: f64,
    pub speed: f64,
    pub velocity: [f64; 3],
    pub roll_rate: f64,
    pub pitch_rate: f64,
    /// Additional body roll/pitch/yaw rates from low-speed powered control.
    pub auxiliary_rates: [f64; 3],
    pub vertical_speed: f64,
    /// Achieved aerodynamic normal load along aircraft up, excluding gravity/contact.
    pub g: f64,
    pub maneuver: crate::telemetry::Maneuver,
    lift_g: f64,
    pub throttle: f64,
    /// The powered-lift aircraft's own state; defaults on every other one.
    pub lift_controls: powered::LiftState,
    /// Display-only gun mount heading/PI and elevation/(PI/2), populated in draw clones.
    pub gun_aim: [[f64; 2]; 3],
    /// Display-only linked gun membership, bits 0..2.
    pub gun_group: u8,
    /// Display-only: a swing-wing aircraft's wing is held to its fixed-store
    /// sweep limit because a store hangs on a fixed wing pylon (the F-111F's
    /// outer pair, 26 degrees or less; F111-5, 2026-11-16). Combat knows what
    /// is carried, the flight does not: the world sets it on the frame's
    /// presented clone, and every drawing of the wing and of the swivelling
    /// stations reads it ([`crate::combat::swing::SwingSpec::turn_carrying`]).
    /// False everywhere else, never coded on the wire or in a checkpoint.
    pub wing_hold: bool,
    /// Display-only: a swing-wing aircraft's present wing turn, radians from
    /// the drawn pose, when the aircraft's wing moves at a sweep rate (the
    /// F-111F's, F111-8, 2026-11-16: [`crate::combat::swing::SwingSpec::sweep_rate_dps`]).
    /// Combat keeps the turn, the flight does not: the world sets it on the
    /// frame's presented clone and every drawing of the wing and of the
    /// swivelling stations reads it. `None` everywhere else, and for any
    /// state drawn without a combat configuration (a replay's rebuilt player,
    /// another aircraft's pose), which take the schedule's turn at once
    /// ([`crate::combat::swing::SwingSpec::turn_carrying`]). Never coded on the
    /// wire or in a checkpoint.
    pub wing_turn: Option<f64>,
    pub fuel: f64,
    pub systems: crate::aircraft_systems::Systems,
    pub payload_lbs: f64,
    pub engine: bool,
    pub burner: bool,
    pub exhaust: f64,
    pub rudder: f64,
    pub elevator: f64,
    pub aileron: f64,
    pub gear: f64,
    pub flaps: f64,
    pub brake: f64,
    pub hook: f64,
    /// Fitted presentation only, no flight-force or launch gate coupling.
    pub bay: f64,
    pub bay_open: bool,
    pub bay_auto_open: bool,
    pub gear_down: bool,
    pub flaps_down: bool,
    pub brake_out: bool,
    pub hook_down: bool,
    pub radar: bool,
    pub jammer: bool,
    /// Player sensor controls: scope channel, display range and history.
    pub sensors: crate::sensors::Controls,
    /// Combat presentation health, no additional flight-force coupling.
    pub damage_fraction: f64,
    /// Fitted localized damage body pair selected by combat impact location.
    pub damage_variant: Option<usize>,
    pub damage_regions: [f64; crate::combat::live::DAMAGE_SECTIONS],
    pub autopilot: crate::autopilot::Autopilot,
    pub escape: Option<crate::ejection::Escape>,
    /// A two-seater's second crew member, ejected ahead of the pilot
    /// ([`crate::ejection::CREW_LEAD_TICKS`]). Stepped with the pilot's
    /// escape, drawn and recorded. Not part of the wire's exact state (see
    /// [`crate::flight::exact`]), but coded by a checkpoint after it
    /// ([`crate::checkpoint::save_flight`]).
    pub crew_escape: Option<crate::ejection::Escape>,
    pub(crate) eject_armed_at: Option<u64>,
    pub crashed: bool,
    pub wreck: Option<crate::wreck::Wreck>,
    pub ticks: u64,
    /// Continuous ticks strictly above the current altitude's speed limit.
    pub overspeed_ticks: u32,
    /// Seeded simulation generator for the legacy adapter's failure checks.
    failure_rng: tore_formats::flight_model::clock_rng::NativeRng,
    /// Player-only session cheats. The native research path ignores them.
    pub cheats: crate::cheats::Cheats,
    /// Fading body [roll, pitch, yaw] rates from a missile blast, rad/s.
    pub jolt: [f64; 3],
    /// Write-only record of the last step. Read it through [`State::trace`].
    pub(crate) trace: trace::Slot,
}
/// The airborne start speed of a variety aircraft at `altitude`: 65 percent of
/// its top speed there, never above 95 percent of top speed or below 130
/// percent of clean stall speed. Other aircraft have no such rule.
fn variety_start_speed(model: &crate::models::AircraftModel, altitude: f64) -> Option<f64> {
    if !matches!(model, crate::models::AircraftModel::Variety(_)) {
        return None;
    }
    let (stall, top) = model
        .configuration()
        .aerodynamics
        .envelopes
        .iter()
        .find(|e| e.g == 1)
        .and_then(|e| e.speeds(altitude))?;
    Some((top * 0.65).max(stall * 1.3).min(top * 0.95))
}
impl State {
    pub fn new(a: &Aircraft, position: [f64; 3]) -> tore_formats::Result<Self> {
        Ok(Self::from_model(
            crate::models::AircraftModel::for_aircraft(a)?,
            position,
        ))
    }
    /// Actual support state, including the legacy adapter's wheel/CG floor.
    pub fn supported_at(&self, height: f64) -> bool {
        if self.native.is_some() || self.crashed {
            return false;
        }
        self.research.as_ref().map_or_else(
            || {
                self.position[1]
                    <= height + self.model.configuration().equipment.ground_clearance_ft + 1e-6
            },
            |research| research.on_ground,
        )
    }
    /// Shared presentation signal. Legacy has a fitted speed warning, not a spin state.
    pub fn stall_alert(
        &self,
        ground_height: f64,
    ) -> Option<tore_formats::flight_model::departure::DepartureMode> {
        use tore_formats::flight_model::departure::DepartureMode;
        if self.crashed
            || self.position[1]
                <= ground_height + self.model.configuration().equipment.ground_clearance_ft
        {
            return None;
        }
        if self.research.is_some()
            && self.model.powered_lift().is_some_and(|lift| {
                lift.kind == crate::models::variety::LiftKind::Helicopter
                    || self.lift_controls.hover_fraction(lift.kind) > 0.5
            })
        {
            return None;
        }
        let mode = if let Some(n) = &self.native {
            n.state.as_ref().map(|s| s.departure.departure.mode)?
        } else if let Some(r) = &self.research {
            if r.on_ground {
                return None;
            }
            r.departure.mode
        } else {
            let stall = self
                .model
                .configuration()
                .aerodynamics
                .envelopes
                .iter()
                .find(|e| e.g == 1)?
                .speeds(self.position[1])?
                .0;
            if self.speed < stall {
                DepartureMode::Warning
            } else {
                DepartureMode::Normal
            }
        };
        (mode != DepartureMode::Normal).then_some(mode)
    }
    /// Gives an airborne start that has not flown yet the speed its aircraft's
    /// start rule calls for at the altitude it now has. `from_model` picks the
    /// speed at the altitude it is built at; a host that moves the start to
    /// the mission's altitude afterwards calls this once, with the wind the
    /// start was given (velocity is ground-relative). Only the variety
    /// aircraft's rule (65 percent of top speed at the start altitude)
    /// depends on altitude: every other aircraft keeps its fixed start speed,
    /// and a powered-lift aircraft that starts at rest stays at rest.
    pub fn retune_airborne_start_speed(&mut self, wind: [f64; 3]) {
        if self.ticks != 0 || self.native.is_some() || self.speed <= 0. {
            return;
        }
        let Some(speed) = variety_start_speed(&self.model, self.position[1]) else {
            return;
        };
        let forward = Basis::new(self.yaw, self.pitch, self.bank).forward;
        self.speed = speed;
        self.velocity = std::array::from_fn(|i| forward[i] * speed + wind[i]);
    }
    /// The model, to change in tests.
    #[cfg(test)]
    pub(crate) fn model_mut(&mut self) -> &mut crate::models::AircraftModel {
        &mut self.model
    }
    pub fn model(&self) -> &crate::models::AircraftModel {
        &self.model
    }
    /// Configure a model before constructing a flight; live fuel/payload remain state.
    pub fn from_model(model: crate::models::AircraftModel, position: [f64; 3]) -> Self {
        let fuel = model.configuration().mass.internal_fuel_lbs;
        let lift = model.powered_lift();
        let mut lift_controls = powered::LiftState::for_kind(lift.map(|lift| lift.kind));
        let mut throttle = 0.7;
        let default_speed = 450. * 1.68781;
        let mut speed = variety_start_speed(&model, position[1]).unwrap_or(default_speed);
        if let Some(lift) = lift
            && lift.kind != crate::models::variety::LiftKind::VectorJet
        {
            speed = 0.;
            throttle = 1.;
            lift_controls.conversion = 1.;
            lift_controls.conversion_actual = 1.;
            // The aircraft that trim into forward flight start at the
            // variety rule's speed (slice P7); the others still hover.
            if powered::trim::starts_in_forward_flight(&lift, model.configuration()) {
                speed = variety_start_speed(&model, position[1]).unwrap_or(0.);
            }
        }
        // A vectoring jet's engine is already turning at the start throttle
        // (VTOL overhaul slice P4: the engine spools, so it cannot start at
        // zero thrust).
        if lift.is_some_and(|lift| lift.kind == crate::models::variety::LiftKind::VectorJet) {
            let lapse = (-position[1].max(0.) / model.tuning().thrust_lapse_feet).exp();
            lift_controls.drive.engine_output[0] =
                model.configuration().propulsion.military_thrust_lbf * throttle * lapse;
            lift_controls.thrust_lbf = lift_controls.drive.engine_output[0];
        }
        let fixed_gear = model.fixed_gear();
        let mut state = Self {
            model,
            research: None,
            raw_envelopes: None,
            envelope_scale: 1.,
            native: None,
            position,
            yaw: 0.3,
            pitch: 0.,
            bank: 0.,
            speed,
            // The ported fighters keep the original two-step product
            // (`v * 450 * 1.68781`), so their start velocity stays bit-identical.
            velocity: Basis::new(0.3, 0., 0.).forward.map(|v| {
                if speed == default_speed {
                    v * 450. * 1.68781
                } else {
                    v * speed
                }
            }),
            roll_rate: 0.,
            pitch_rate: 0.,
            auxiliary_rates: [0.; 3],
            vertical_speed: 0.,
            g: 1.,
            lift_g: 1.,
            maneuver: crate::telemetry::Maneuver::default(),
            throttle,
            lift_controls,
            gun_aim: [[0.; 2]; 3],
            gun_group: 0,
            wing_hold: false,
            wing_turn: None,
            fuel,
            systems: Default::default(),
            payload_lbs: 0.,
            engine: true,
            burner: false,
            exhaust: 0.,
            rudder: 0.,
            elevator: 0.,
            aileron: 0.,
            gear: if fixed_gear { 1. } else { 0. },
            flaps: 0.,
            brake: 0.,
            hook: 0.,
            bay: 0.,
            bay_open: false,
            bay_auto_open: false,
            gear_down: fixed_gear,
            flaps_down: false,
            brake_out: false,
            hook_down: false,
            radar: true,
            jammer: false,
            sensors: crate::sensors::Controls::default(),
            damage_fraction: 0.,
            damage_variant: None,
            damage_regions: [0.; crate::combat::live::DAMAGE_SECTIONS],
            autopilot: Default::default(),
            escape: None,
            crew_escape: None,
            eject_armed_at: None,
            crashed: false,
            wreck: None,
            ticks: 0,
            overspeed_ticks: 0,
            failure_rng: tore_formats::flight_model::clock_rng::NativeRng::seeded(1).unwrap(),
            cheats: Default::default(),
            jolt: [0.; 3],
            trace: Default::default(),
        };
        // A rotorcraft is built with the collective and lift of the hover its
        // rotors trim to (the airborne start, `start_airborne`, trims it again
        // for forward flight). With no trim in the controls' travel (a
        // hopelessly heavy aircraft) the collective is full.
        if lift.is_some_and(|lift| lift.kind != crate::models::variety::LiftKind::VectorJet) {
            let mut hover = state.clone();
            let (collective, thrust) = if hover.trim_hover() {
                (
                    hover.lift_controls.collective_actual,
                    hover.lift_controls.thrust_lbf,
                )
            } else {
                (1., 0.)
            };
            state.lift_controls.collective = collective;
            state.lift_controls.collective_actual = collective;
            state.lift_controls.thrust_lbf = thrust;
        }
        state
    }
    /// What the last step used and applied, with the inputs that caused each
    /// effect, for the telemetry panel and replay logs. Nothing in the
    /// simulation reads it, and it takes no part in `State` equality.
    pub fn trace(&self) -> &FlightTrace {
        &self.trace.0
    }
    /// Fitted creator ground start. The caller verifies the chosen runway surface.
    pub fn start_on_runway(
        &mut self,
        position: [f64; 3],
        heading: f64,
    ) -> tore_formats::Result<()> {
        if self.native.is_some() || self.research.is_none() {
            return Err(std::io::Error::other(
                "Ground start requires the researched flight model; choose Airborne for this adapter.",
            ));
        }
        if position.iter().any(|v| !v.is_finite()) || !heading.is_finite() {
            return Err(std::io::Error::other("Invalid runway start pose"));
        }
        self.position = position;
        self.position[1] += self.model.configuration().equipment.ground_clearance_ft;
        self.yaw = heading;
        self.pitch = 0.;
        self.bank = 0.;
        self.speed = 0.;
        self.velocity = [0.; 3];
        self.vertical_speed = 0.;
        self.roll_rate = 0.;
        self.pitch_rate = 0.;
        self.auxiliary_rates = [0.; 3];
        self.throttle = 0.;
        self.lift_controls.reset_ground();
        self.engine = true;
        self.burner = false;
        self.exhaust = 0.;
        self.gear_down = true;
        self.gear = 1.;
        self.flaps_down = true;
        self.flaps = 1.;
        self.brake_out = true;
        self.brake = 1.;
        self.hook_down = false;
        self.hook = 0.;
        self.rudder = 0.;
        self.elevator = 0.;
        self.aileron = 0.;
        self.autopilot = Default::default();
        self.crashed = false;
        self.research.as_mut().unwrap().on_ground = true;
        self.start_on_ground();
        Ok(())
    }
    /// Interpolate presentation only, leaving fixed-tick state and discrete controls untouched.
    pub fn presented(&self, previous: &Self, alpha: f64) -> Self {
        if self.crashed
            && self
                .wreck
                .as_ref()
                .is_none_or(|w| w.phase != crate::wreck::Phase::Falling)
        {
            return self.clone();
        }
        let alpha = alpha.clamp(0., 1.);
        let lerp = |a: f64, b: f64| a + (b - a) * alpha;
        let mut result = self.clone();
        for i in 0..3 {
            result.position[i] = lerp(previous.position[i], self.position[i]);
        }
        [result.yaw, result.pitch, result.bank] =
            Basis::new(previous.yaw, previous.pitch, previous.bank)
                .blended(Basis::new(self.yaw, self.pitch, self.bank), alpha)
                .angles();
        result.velocity = std::array::from_fn(|i| lerp(previous.velocity[i], self.velocity[i]));
        result.speed = lerp(previous.speed, self.speed);
        result.vertical_speed = lerp(previous.vertical_speed, self.vertical_speed);
        result.g = lerp(previous.g, self.g);
        result.gear = lerp(previous.gear, self.gear);
        result.flaps = lerp(previous.flaps, self.flaps);
        result.brake = lerp(previous.brake, self.brake);
        result.hook = lerp(previous.hook, self.hook);
        result.bay = lerp(previous.bay, self.bay);
        result.exhaust = lerp(previous.exhaust, self.exhaust);
        result.lift_controls.vector_pitch_actual = lerp(
            previous.lift_controls.vector_pitch_actual,
            self.lift_controls.vector_pitch_actual,
        );
        result.lift_controls.vector_yaw_actual = lerp(
            previous.lift_controls.vector_yaw_actual,
            self.lift_controls.vector_yaw_actual,
        );
        result.lift_controls.conversion_actual = lerp(
            previous.lift_controls.conversion_actual,
            self.lift_controls.conversion_actual,
        );
        result.lift_controls.collective_actual = lerp(
            previous.lift_controls.collective_actual,
            self.lift_controls.collective_actual,
        );
        result.rudder = lerp(previous.rudder, self.rudder);
        result.elevator = lerp(previous.elevator, self.elevator);
        result.aileron = lerp(previous.aileron, self.aileron);
        // The rotors' drawn angle and disk tilt (slice P7b).
        result.lift_controls.drive.rotor_turns = lerp(
            previous.lift_controls.drive.rotor_turns,
            self.lift_controls.drive.rotor_turns,
        );
        for (rotor, (before, after)) in result.lift_controls.rotors.iter_mut().zip(
            previous
                .lift_controls
                .rotors
                .iter()
                .zip(&self.lift_controls.rotors),
        ) {
            rotor.tilt = std::array::from_fn(|i| lerp(before.tilt[i], after.tilt[i]));
        }
        result
    }
    pub fn wreck_power(&self, engine_count: u8) -> crate::wreck::Power {
        if !self.engine || self.fuel + self.systems.external_lbs() <= 0. {
            return crate::wreck::Power {
                engine_count,
                ..Default::default()
            };
        }
        let c = self.model.configuration();
        let ab = self.burner
            && !self.systems.has(8)
            && self.throttle > c.equipment.afterburner_throttle
            && c.propulsion.afterburner_thrust_lbf > 0.;
        let thrust = if ab {
            c.propulsion.afterburner_thrust_lbf
        } else {
            c.propulsion.military_thrust_lbf * self.throttle
        };
        let flow = if ab {
            c.propulsion.afterburner_fuel_lbs_per_second
        } else {
            c.propulsion.military_fuel_lbs_per_second * self.throttle
        } * self.systems.power_available();
        let mass = c.mass.empty_lbs + self.fuel + self.carried_lbs();
        let lapse = self
            .model
            .response(Conditions {
                altitude_msl_ft: self.position[1],
                tas_fps: self.speed,
                load_factor: self.g,
            })
            .thrust_lapse;
        crate::wreck::Power {
            acceleration: self
                .systems
                .engine
                .thrust_shares(engine_count)
                .map(|share| share * thrust * lapse / mass * 32.174),
            engine_count,
            fuel_seconds: if flow > 0. {
                (self.fuel + self.systems.external_lbs()) / flow
            } else {
                0.
            },
        }
    }
    pub fn airburst(&self) -> bool {
        self.wreck
            .as_ref()
            .is_some_and(|w| w.phase == crate::wreck::Phase::Exploded)
    }
    pub fn ground_impact(&self) -> bool {
        self.wreck
            .as_ref()
            .is_some_and(|w| w.phase == crate::wreck::Phase::Grounded)
    }
    pub fn wreck_gone(&self) -> bool {
        self.airburst() || self.ground_impact()
    }
    fn finish_ground_crash(&mut self, height: f64) {
        if self.crashed
            && self.wreck.is_none()
            && self.position[1] <= height + self.model.configuration().equipment.ground_clearance_ft
        {
            let mut wreck = crate::wreck::Wreck::new(0, self.ticks, [0.; 3]);
            wreck.phase = crate::wreck::Phase::Grounded;
            self.wreck = Some(wreck);
            self.engine = false;
            self.burner = false;
            self.exhaust = 0.;
            self.velocity = [0.; 3];
            self.speed = 0.;
            self.vertical_speed = 0.;
            self.damage_fraction = 1.;
            self.systems.kill_pilot("Pilot killed in ground impact");
        }
    }
    fn vectoring_blocks_afterburner(&self) -> bool {
        self.research.is_some()
            && self
                .model
                .powered_lift()
                .is_some_and(|lift| lift.kind == crate::models::variety::LiftKind::VectorJet)
            && self.lift_controls.vector_pitch_actual >= 0.2
    }
    pub fn afterburner_active(&self) -> bool {
        !self.vectoring_blocks_afterburner()
            && self.engine
            && !self.systems.has(8)
            && self.systems.power_available() > 0.
            && self.model.configuration().propulsion.afterburner_thrust_lbf > 0.
            && self.fuel + self.systems.external_lbs() > 0.
            && self.burner
            && self.throttle > self.model.configuration().equipment.afterburner_throttle
            && !self.crashed
    }
    /// Why the afterburner is dark with its switch on, in the order
    /// [`State::afterburner_active`] checks. For the telemetry record only.
    fn burner_block(&self) -> Option<trace::BurnerBlock> {
        use trace::BurnerBlock::*;
        let c = self.model.configuration();
        if !self.burner {
            None
        } else if !self.engine {
            Some(EngineOff)
        } else if self.systems.has(8) {
            Some(Failed)
        } else if self.systems.power_available() <= 0. {
            Some(NoPower)
        } else if c.propulsion.afterburner_thrust_lbf <= 0. {
            Some(NotFitted)
        } else if self.fuel + self.systems.external_lbs() <= 0. {
            Some(NoFuel)
        } else if self.throttle <= c.equipment.afterburner_throttle {
            Some(ThrottleLow)
        } else if self.vectoring_blocks_afterburner() {
            Some(Vectoring)
        } else {
            None
        }
    }
    /// What every radar reads of the gear, flaps and bay doors now: their
    /// actual travel, never the switches (docs/radar.md, "Update SAM-2
    /// (2026-11-16)"). The RCS page, the combat launcher of a human seat, the
    /// AI's view of a human seat and an AI aircraft's own row all take it
    /// from here. The bay travels only on an aircraft with reviewed bays
    /// ([`Self::bay_available`]), so every other aircraft reads bay 0.
    pub fn deployed(&self) -> crate::sensors::Deployed {
        crate::sensors::Deployed {
            gear: self.gear,
            flaps: self.flaps,
            bay: self.bay,
        }
    }
    /// Whether the aircraft has reviewed internal bays: the F-22 family and
    /// every aircraft with a row in [`crate::combat::bays::STATIONS`] (the
    /// F-117 so far). The bay travel, the release doors and the open-bay
    /// signature term all follow it.
    pub fn bay_available(&self) -> bool {
        match &self.model {
            crate::models::AircraftModel::F22(_) => true,
            crate::models::AircraftModel::Variety(v) => crate::combat::bays::reviewed(v.id),
            _ => false,
        }
    }
    /// Hook capability includes explicitly authored concept equipment.
    pub fn hook_available(&self) -> bool {
        self.model.configuration().hook_available
    }
    /// Weight is on the main wheels: the researched contact model has the
    /// aircraft rolling on the ground. The legacy adapter has no ground
    /// contact, so it never reports it.
    pub fn weight_on_wheels(&self) -> bool {
        self.research.as_ref().is_some_and(|r| r.on_ground)
    }
    pub fn command(&mut self, command: PilotCommand) {
        if command == PilotCommand::Eject {
            self.request_ejection();
            return;
        }
        if self.crashed {
            return;
        }
        let (switch, setting) = match command {
            PilotCommand::Eject => unreachable!(),
            PilotCommand::Throttle(value) => {
                if value.is_finite() && self.systems.controls.throttle_lock.is_none() {
                    self.throttle = value.clamp(0., 1.);
                }
                return;
            }
            PilotCommand::AdjustThrottle(value) => {
                if value.is_finite() && self.systems.controls.throttle_lock.is_none() {
                    self.throttle = (self.throttle + value).clamp(0., 1.);
                }
                return;
            }
            PilotCommand::SetAxis(axis, value) => {
                self.command_lift_axis(axis, value, false);
                return;
            }
            PilotCommand::AdjustAxis(axis, value) => {
                self.command_lift_axis(axis, value, true);
                return;
            }
            PilotCommand::Lift(command) => {
                self.command_lift(command);
                return;
            }
            PilotCommand::NeutralVector => {
                if self.research.is_some() && self.native.is_none() {
                    self.lift_controls.vector_pitch = 0.;
                    self.lift_controls.vector_yaw = 0.;
                    if self.flight_axis_available(FlightAxis::Conversion) {
                        self.lift_controls.conversion = 0.;
                    }
                }
                return;
            }
            PilotCommand::Toggle(switch) => (switch, None),
            PilotCommand::Set(switch, value) => (switch, Some(value)),
        };
        if switch == Switch::Gear && self.model.fixed_gear() {
            self.gear_down = true;
            self.gear = 1.;
            if setting.is_none() {
                self.systems
                    .notify("Landing gear is fixed on this aircraft");
            }
            return;
        }
        if switch == Switch::Engine
            && setting.unwrap_or(!self.engine)
            && self.systems.power_available() <= 0.
        {
            self.systems
                .notify("Engine restart unavailable due to damage");
            return;
        }
        if (switch == Switch::Hook && !self.hook_available())
            || (switch == Switch::Bay && !self.bay_available())
            || (switch == Switch::Burner
                && self.model.configuration().propulsion.afterburner_thrust_lbf == 0.)
        {
            return;
        }
        if matches!(
            switch,
            Switch::Autopilot | Switch::WaypointAutopilot | Switch::HoverHold
        ) {
            // Hover hold and the rotorcraft and jet A modes have conditions
            // of their own (VTOL overhaul slice P9, docs/spec/autopilot.md).
            if let Some(refusal) = self.autopilot_refusal(switch, setting) {
                self.systems.notify(refusal);
                return;
            }
            if !self.systems.autopilot_available()
                || self.damage_regions[3..].iter().any(|v| *v > 0.)
                || (switch == Switch::WaypointAutopilot && self.systems.has(33))
            {
                self.systems.notify("Autopilot unavailable due to damage");
                self.autopilot.disengage();
                return;
            }
            let hovering = self.autopilot.mode() == crate::autopilot::Mode::Hover;
            self.autopilot
                .select(switch, setting, self.yaw, self.position[1]);
            if !hovering && self.autopilot.mode() == crate::autopilot::Mode::Hover {
                self.systems.notify(HOVER_HOLD_ENGAGED);
            }
            return;
        }
        // The ground sensor: with weight on the wheels the gear cannot be
        // raised, for every aircraft and every seat, as in the retail game.
        // The message is T.O.R.E's addition, given on each refused press
        // (`opinionated`, requested by John, 2026-09-30;
        // docs/spec/gear-on-the-ground.md).
        if switch == Switch::Gear
            && self.gear_down
            && !setting.unwrap_or(!self.gear_down)
            && self.weight_on_wheels()
        {
            self.systems.notify(GROUND_SENSOR_MESSAGE);
            return;
        }
        let target = match switch {
            Switch::Gear => &mut self.gear_down,
            Switch::Flaps => &mut self.flaps_down,
            Switch::Airbrake => &mut self.brake_out,
            Switch::Hook => &mut self.hook_down,
            Switch::Bay => &mut self.bay_open,
            Switch::Engine => &mut self.engine,
            Switch::Burner => &mut self.burner,
            Switch::Radar => &mut self.radar,
            Switch::Jammer => &mut self.jammer,
            Switch::Autopilot | Switch::WaypointAutopilot | Switch::HoverHold => unreachable!(),
        };
        *target = setting.unwrap_or(!*target);
    }
    /// Store mass the flight model carries. Ignore weapon weights leaves only
    /// the fuel still in external tanks.
    pub fn carried_lbs(&self) -> f64 {
        if self.cheats.ignore_weapon_weights {
            self.systems.external_lbs()
        } else {
            self.payload_lbs
        }
    }
    /// Fuel dump (B11; opinionated, John 2026-12-27: "a "dump fuel" function
    /// ... that allows a plane to quickly dump fuel in a long distance
    /// pattern to land safely"; a T.O.R.E change for every aircraft whatever
    /// the real one could do; rate fitted): one tick's dump of internal fuel
    /// at the full internal capacity over [`FUEL_DUMP_SECONDS`], never under
    /// `down_to_lbs`. Returns the pounds dumped. Deterministic, and nothing
    /// to checkpoint but the fuel itself; the AI calls it in its heavy hold,
    /// and a player command could call it later.
    pub fn dump_fuel(&mut self, down_to_lbs: f64) -> f64 {
        if self.cheats.unlimited_fuel {
            return 0.0;
        }
        let rate = self.model.configuration().mass.internal_fuel_lbs / FUEL_DUMP_SECONDS;
        let pounds = (self.fuel - down_to_lbs.max(0.0)).clamp(0.0, rate * DT);
        self.fuel -= pounds;
        pounds
    }

    /// Runtime fuel debit, with external fuel mass removed from payload as consumed.
    pub(crate) fn consume_fuel(&mut self, pounds: f64) {
        if self.cheats.unlimited_fuel {
            return;
        }
        let before = self.systems.external_lbs();
        self.systems.consume(&mut self.fuel, pounds);
        self.payload_lbs = (self.payload_lbs - before + self.systems.external_lbs()).max(0.);
    }
    fn advance_systems(&mut self, ground: f64) {
        if self.crashed {
            return;
        }
        let restarting = self.systems.engine.flameout > 0.;
        let landed =
            self.research.as_ref().is_some_and(|r| r.on_ground) && self.supported_at(ground);
        // Unlimited fuel also covers damage leaks.
        let mut fuel = self.fuel;
        self.systems.advance(
            self.engine,
            self.throttle,
            self.g,
            self.damage_fraction,
            landed,
            &mut fuel,
        );
        if !self.cheats.unlimited_fuel {
            self.fuel = fuel;
        }
        if restarting && self.systems.engine.flameout == 0. && self.systems.power_available() > 0. {
            self.engine = true;
        }
        if self.systems.power_available() <= 0. {
            self.engine = false;
            self.burner = false;
        }
        if self.systems.fatal() {
            self.crashed = true;
        }
    }
    /// The multiplier on every left edge of the imported speed envelope that the
    /// model's polygons carry now: the square root of the weight over the
    /// reference weight (the empty weight times
    /// [`crate::models::AircraftModel::stall_reference_fraction`], one fitted
    /// value per aircraft), so 1 at the reference weight and higher the more
    /// fuel and stores it carries (above 1 even bare for an aircraft whose
    /// fraction is under 1). It follows fuel burn, jettisoned
    /// stores and expended ordnance. Hybrid adapter only; the legacy adapter and
    /// `--retail-stall-speeds` keep 1.
    ///
    /// The model's own configuration holds the scaled polygons
    /// ([`State::update_stall_scale`] rewrites them when the weight has moved by
    /// a quarter of a percent), so the flight model, the autopilot and the AI all
    /// read the same weight-scaled speeds from `model().configuration()`.
    pub fn stall_scale(&self) -> f64 {
        self.envelope_scale
    }
    /// The scale the weight calls for now, before the quarter-percent rule.
    pub fn target_stall_scale(&self) -> f64 {
        if self.research.is_none() || retail_stall_speeds() {
            return 1.;
        }
        let mass = self.model.configuration().mass;
        stall_scale_for(
            mass.empty_lbs + self.fuel + self.carried_lbs(),
            mass.empty_lbs * self.model.stall_reference_fraction(),
        )
    }
    /// Bring the model's envelope polygons to the weight now. Called every step
    /// by the hybrid adapter and when it is enabled; deterministic (a pure
    /// function of the weight, updated only past a 0.25 percent change).
    pub fn update_stall_scale(&mut self) {
        let target = self.target_stall_scale();
        if (target / self.envelope_scale - 1.).abs() < 0.0025
            && !(target == 1. && self.envelope_scale != 1.)
        {
            return;
        }
        self.install_stall_scale(target);
    }
    /// [`Self::update_stall_scale`] without the quarter-percent rule: the
    /// polygons scaled for exactly this weight. For a copy whose answer must
    /// depend on its weight alone (B10's landing roll, 2026-12-27), never
    /// for a flying aircraft.
    pub fn rescale_stall_exactly(&mut self) {
        let target = self.target_stall_scale();
        self.install_stall_scale(target);
    }
    /// A fresh aircraft for working out a landing roll (B10, 2026-12-27):
    /// this one's model, imported polygons, stores, systems and cheats, at
    /// `fuel_lbs`, standing on a flat runway at `elevation_ft` with the
    /// researched model seeded with `seed`, its stall speeds scaled for
    /// exactly that weight. None of this flight's own state is carried, so
    /// the roll depends on the weight and the runway alone.
    pub fn landing_roll_copy(
        &self,
        fuel_lbs: f64,
        elevation_ft: f64,
        seed: i32,
    ) -> tore_formats::Result<Self> {
        let at = [0.0, elevation_ft, 0.0];
        let mut copy = Self::from_model(self.model.clone(), at);
        copy.raw_envelopes = self.raw_envelopes.clone();
        copy.payload_lbs = self.payload_lbs;
        copy.systems = self.systems.clone();
        copy.cheats = self.cheats;
        copy.fuel = fuel_lbs.max(0.0);
        copy.enable_research(seed)?;
        copy.start_on_runway(at, 0.0)?;
        copy.rescale_stall_exactly();
        Ok(copy)
    }
    fn install_stall_scale(&mut self, target: f64) {
        let raw = self
            .raw_envelopes
            .get_or_insert_with(|| {
                std::sync::Arc::new(self.model.configuration().aerodynamics.envelopes.clone())
            })
            .clone();
        let configuration = self.scaled_configuration(&raw, target);
        if self.model.set_configuration(configuration).is_ok() {
            self.envelope_scale = target;
        }
    }
    /// The model's configuration with the `raw` envelope polygons scaled for
    /// `scale`: what [`State::update_stall_scale`] installs, and what the exact
    /// decoder rebuilds.
    fn scaled_configuration(
        &self,
        raw: &[tore_formats::aircraft::Envelope],
        scale: f64,
    ) -> crate::models::config::Configuration {
        let mut configuration = self.model.configuration().clone();
        let top = raw.iter().map(|e| e.g).max().unwrap_or(1);
        configuration.aerodynamics.envelopes = raw
            .iter()
            .map(|e| scale_left_edge(e, row_scale(e.g, top, scale)))
            .collect();
        configuration
    }
    /// The model's polygons before the weight scaling: the imported ones, with
    /// a variety aircraft's fitted top-speed correction
    /// (docs/spec/variety-flight.md, "Top speeds").
    pub fn retail_envelopes(&self) -> &[tore_formats::aircraft::Envelope] {
        self.raw_envelopes
            .as_deref()
            .map_or(&self.model.configuration().aerodynamics.envelopes, |v| v)
    }
    /// The lowest speed at which the loaded aircraft can hold 1 G at `altitude_ft`
    /// with the flaps at `flaps` (0 up, 1 full): the flapped stall speed plus the
    /// part of the ramp to the next G row that the loading divisor takes.
    /// Hybrid adapter; weight-scaled like the model itself.
    pub fn minimum_level_speed(&self, altitude_ft: f64, flaps: f64) -> f64 {
        let c = self.model.configuration();
        let Some(one) = c.aerodynamics.envelopes.iter().find(|e| e.g == 1) else {
            return 0.;
        };
        let Some((clean, _)) = one.speeds(altitude_ft) else {
            return 0.;
        };
        self.minimum_level_speed_from(
            clean,
            c.aerodynamics
                .envelopes
                .iter()
                .filter(|e| e.g > 1)
                .map(|e| (e.g, e.speeds(altitude_ft))),
            flaps,
        )
    }
    /// [`Self::minimum_level_speed`] from the rows' bands already worked out
    /// at that altitude ([`RowSpeeds`] of this model's envelopes).
    pub fn minimum_level_speed_with(&self, rows: &RowSpeeds, flaps: f64) -> f64 {
        let Some((clean, _)) = rows.one_g() else {
            return 0.;
        };
        self.minimum_level_speed_from(clean, rows.bands(), flaps)
    }
    /// The rule of [`Self::minimum_level_speed`] from the 1 G row's slow edge
    /// (`clean`) and the rows' G and bands, in row order.
    fn minimum_level_speed_from(
        &self,
        clean: f64,
        bands: impl Iterator<Item = (i32, Option<(f64, f64)>)>,
        flaps: f64,
    ) -> f64 {
        let c = self.model.configuration();
        let stall = clean * (1. - 0.25 * flaps);
        let loading = (self.fuel + self.carried_lbs()) / c.mass.empty_lbs;
        let divisor = 1. + loading * c.aerodynamics.loaded_elevator_percent / 100.;
        let next = bands
            .filter(|(g, _)| *g > 1)
            .filter_map(|(g, speeds)| speeds.map(|speeds| (speeds.0, g)))
            .filter(|(low, _)| *low > stall)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        match next {
            Some((low, g)) => {
                let share = ((divisor - 1.) / f64::from(g - 1)).clamp(0., 1.);
                stall + share * (low - stall)
            }
            None => stall,
        }
    }
    /// The aircraft's 1 G minimum speed with the clean wing, weight-scaled.
    pub fn clean_stall_speed(&self) -> Option<f64> {
        let envelope = self
            .model
            .configuration()
            .aerodynamics
            .envelopes
            .iter()
            .find(|e| e.g == 1)?;
        envelope.speeds(self.position[1]).map(|speeds| speeds.0)
    }
    /// The speed the overspeed rule limits this aircraft to, ft/s: the top
    /// speed at this altitude (the right edge of its 1 G envelope, the figure
    /// the envelope window and the flight probe use), or, for a rotorcraft on
    /// the hybrid adapter whose rotor table sets a structural speed, that
    /// speed (its never-exceed speed; the envelope row of a helicopter is a
    /// performance figure, not a structural one). `None` above the ceiling,
    /// where the envelope has no speed range, and for the restricted native
    /// path.
    pub fn overspeed_limit_fps(&self) -> Option<f64> {
        if self.native.is_some() {
            return None;
        }
        let env = self
            .model
            .configuration()
            .aerodynamics
            .envelopes
            .iter()
            .find(|e| e.g == 1)?;
        let (_, top) = env.speeds(self.position[1])?;
        Some(self.structural_speed_fps().unwrap_or(top))
    }
    /// The loaded positive G limit this aircraft's flight model would give at
    /// airspeed `speed_fps`, at its current altitude, flaps, fuel and stores:
    /// the envelope's G over the loading, with the adapter's own rules (the
    /// hybrid 1 G floor, fast-side hold and low-speed ramp). A query only; the
    /// step reads the same limits at its own airspeed. The AI reads it to keep
    /// clear of the edge of its envelope (docs/spec/ai.md, "Staying inside
    /// the envelope").
    pub fn positive_g_limit_at(&self, speed_fps: f64) -> f64 {
        self.envelope_limits_at(self.model.configuration(), speed_fps)
            .limits[1]
    }
    /// The structural speed of a rotorcraft on the hybrid adapter, ft/s, from
    /// its rotor table; `None` for every other aircraft, which keep the
    /// envelope's top speed.
    pub fn structural_speed_fps(&self) -> Option<f64> {
        self.research.as_ref()?;
        // The V-22's is calibrated and follows its nacelles (slice P5).
        if let Some(limit) = self.tiltrotor_structural_fps() {
            return Some(limit);
        }
        let kt = self.model.powered_lift()?.rotor?.structural_kt?;
        Some(kt * crate::runway_wind::FEET_PER_SECOND_PER_KNOT)
    }
    /// Airspeed as a share of the limit [`State::overspeed_limit_fps`]. `None`
    /// where that has none.
    pub fn overspeed_ratio(&self) -> Option<f64> {
        let top = self.overspeed_limit_fps()?;
        (top > 0.).then(|| self.speed / top)
    }
    /// Time-based structural failure, docs/spec/overspeed.md. All state and
    /// random draws live in sim and are included in exact network snapshots.
    fn check_overspeed(&mut self) {
        if self.crashed || self.systems.structure.failed {
            return;
        }
        if !self.overspeed_ratio().is_some_and(|ratio| ratio > 1.) {
            self.overspeed_ticks = 0;
            return;
        }
        self.overspeed_ticks = (self.overspeed_ticks + 1).min(OVERSPEED_DEADLINE_TICKS);
        if self.cheats.invulnerable() {
            return;
        }
        let due = self.overspeed_ticks > 600 && self.overspeed_ticks.is_multiple_of(120);
        let lost = self.overspeed_ticks >= OVERSPEED_DEADLINE_TICKS
            || (due
                && self
                    .research
                    .as_mut()
                    .map_or(&mut self.failure_rng, |r| &mut r.rng)
                    .chance(25)
                    .expect("bounded simulation generator"));
        if lost {
            self.systems
                .destroy(crate::aircraft_systems::LossCause::Overspeed);
            self.crashed = true;
        }
    }
    /// Requested articulation schedule, expressed in radians from actual
    /// horizontal ground speed, not airspeed. Tire geometry is fitted.
    pub fn nosewheel_angle(&self) -> f64 {
        self.rudder.clamp(-1., 1.) * std::f64::consts::FRAC_PI_2 * self.nosewheel_authority()
    }
    /// Available steering fraction, independent of pedal position. Shared by
    /// the HUD and wheel animation; the steering law remains in the sim.
    pub fn nosewheel_authority(&self) -> f64 {
        if self.gear < 0.99 || !self.weight_on_wheels() {
            return 0.;
        }
        nosewheel_authority(self.velocity[0].hypot(self.velocity[2]))
    }
    pub fn step(&mut self, input: &PilotInput, ground: impl Fn(f64, f64) -> f64) {
        self.step_surface(input, |x, z| {
            crate::research::Surface::terrain(ground(x, z))
        });
    }
    /// Lowers the tank to what the maximum takeoff weight leaves room for with
    /// `pounds` of stores aboard (a whole pound, never below empty), for an
    /// aircraft started with a load its full tank would put over the maximum
    /// (the B-1B, the F-111F and the B-52H with their default loads). It never
    /// raises the tank, and it does not touch the payload check:
    /// [`Self::set_payload`] still refuses a load over the maximum.
    pub fn fit_fuel_to_payload(&mut self, pounds: f64) {
        if !pounds.is_finite() || pounds < 0. {
            return;
        }
        let mass = self.model.configuration().mass;
        let room = (mass.max_takeoff_lbs - mass.empty_lbs - pounds)
            .floor()
            .max(0.);
        if self.fuel > room {
            self.fuel = room;
        }
    }
    /// Mass-only payload API until loadout/weapon release is integrated.
    pub fn set_payload(&mut self, pounds: f64) -> tore_formats::Result<()> {
        // A record may carry more fuel than its maximum takeoff weight allows
        // with stores aboard (the real B-52H, BMB-A2 2026-11-15). The tank
        // then starts at what the maximum leaves room for, as
        // `Loadout::cap_default_fuel` does for the loadout (coordinator fix,
        // 2026-11-15, after B52-2 found the B-52H could not start).
        // Only such a record is touched: any other still refuses a payload
        // over its maximum.
        let mass = self.model.configuration().mass;
        if pounds.is_finite()
            && pounds >= 0.
            && mass.empty_lbs + mass.internal_fuel_lbs > mass.max_takeoff_lbs
        {
            let room = (mass.max_takeoff_lbs - mass.empty_lbs - pounds).floor();
            if self.fuel > room {
                self.fuel = room.max(0.);
            }
        }
        if !pounds.is_finite()
            || pounds < 0.
            || pounds + self.fuel + self.model.configuration().mass.empty_lbs
                > self.model.configuration().mass.max_takeoff_lbs
        {
            return Err(std::io::Error::other(
                "payload outside aircraft mass limits",
            ));
        }
        self.payload_lbs = pounds;
        Ok(())
    }
    pub fn enable_native(
        &mut self,
        tables: std::sync::Arc<crate::native::Tables>,
        seed: i32,
    ) -> tore_formats::Result<()> {
        self.model.configuration().joined_native()?;
        if self.research.is_some() {
            return Err(std::io::Error::other(
                "native and hybrid modes are mutually exclusive",
            ));
        }
        self.native = Some(crate::native::Native::new(tables, seed)?);
        Ok(())
    }
    pub fn native_fault(&self) -> Option<&str> {
        self.native.as_ref().and_then(|n| n.fault.as_deref())
    }
    pub fn enable_research(&mut self, seed: i32) -> tore_formats::Result<()> {
        if self.native.is_some() {
            return Err(std::io::Error::other(
                "native and hybrid modes are mutually exclusive",
            ));
        }
        self.research = Some(crate::research::Research::new(seed)?);
        self.update_stall_scale();
        Ok(())
    }
    /// Authored coupling of recovered disturbance rates. Rotate the body basis
    /// without Euler singularities; velocity remains independent. Native movement
    /// and display-angle coupling/rounding are still a separate acceptance gate.
    /// A missile blast at `blast` knocks the aircraft away from it, whether or
    /// not it did damage. `strength` is 1 for a 100-point warhead. Fitted
    /// kick sizes: docs/spec/cheats.md#missile-hit-jolt.
    pub fn jolt_from(&mut self, blast: [f64; 3], strength: f64) {
        self.jolt_scaled(blast, strength, 1.);
    }
    /// [`Self::jolt_from`] with the whole knock (rates and push) scaled by
    /// `share` after the strength's clamp: a flak burst passes on half
    /// ([`crate::combat::live::FLAK_JOLT_SHARE`]; John, 2026-10-14).
    pub fn jolt_scaled(&mut self, blast: [f64; 3], strength: f64, share: f64) {
        if self.crashed || self.native.is_some() {
            return;
        }
        let strength = strength.clamp(0.5, 2.) * share.max(0.);
        if strength <= 0. {
            return;
        }
        let away = crate::attitude::unit(std::array::from_fn(|i| self.position[i] - blast[i]));
        let basis = Basis::new(self.yaw, self.pitch, self.bank);
        let side = dot(away, basis.right);
        // A blast straight behind still rolls the aircraft a little.
        let roll_side = if side.abs() < 0.3 {
            0.3_f64.copysign(side + 1e-9)
        } else {
            side
        };
        let kick = [
            JOLT_ROLL_RATE * roll_side,
            JOLT_PITCH_RATE * dot(away, basis.up),
            JOLT_YAW_RATE * side,
        ];
        for (rate, add) in self.jolt.iter_mut().zip(kick) {
            *rate += add * strength;
        }
        for (v, a) in self.velocity.iter_mut().zip(away) {
            *v += a * JOLT_PUSH_FPS * strength;
        }
        self.trace.0.blast = Some(trace::Blast {
            kick: kick.map(|add| add * strength),
            push_fps: JOLT_PUSH_FPS * strength,
            strength,
        });
    }
    /// No crashes: bounce off the ground instead of crashing, keeping the
    /// horizontal speed. The nose kicks up if it was pointing down.
    pub(crate) fn ricochet(&mut self, floor: f64) {
        self.position[1] = floor + 1.;
        self.velocity[1] = (-self.velocity[1] * RICOCHET_RESTITUTION).max(RICOCHET_MIN_FPS);
        if self.pitch < 0. {
            self.pitch *= -0.5;
        }
        self.speed = dot(self.velocity, self.velocity).sqrt();
        self.vertical_speed = self.velocity[1];
    }
    /// No crashes against a building: back out to `from` and bounce away at
    /// half speed, turned around.
    pub fn rebound(&mut self, from: [f64; 3]) {
        self.position = from;
        self.velocity = [
            -self.velocity[0] * 0.5,
            self.velocity[1].abs() * 0.5,
            -self.velocity[2] * 0.5,
        ];
        self.yaw += std::f64::consts::PI;
        self.speed = dot(self.velocity, self.velocity).sqrt();
        self.vertical_speed = self.velocity[1];
        self.trace.0.rebound = true;
    }
    fn apply_jolt(&mut self) {
        if self.jolt == [0.; 3] {
            return;
        }
        if self.crashed {
            self.jolt = [0.; 3];
            return;
        }
        self.trace.0.jolt = Some(self.jolt);
        let [roll, pitch, yaw] = self.jolt;
        let basis = Basis::new(self.yaw, self.pitch, self.bank);
        let rotation = std::array::from_fn(|i| {
            (basis.up[i] * yaw - basis.right[i] * pitch - basis.forward[i] * roll) * DT
        });
        [self.yaw, self.pitch, self.bank] = basis.rotated(rotation).angles();
        let fade = (-DT / JOLT_FADE_SECONDS).exp();
        for rate in &mut self.jolt {
            *rate *= fade;
            if rate.abs() < 1e-3 {
                *rate = 0.;
            }
        }
    }
    pub fn apply_turbulence(&mut self, d: crate::turbulence::Disturbance) {
        if self.crashed || self.native.is_some() {
            return;
        }
        self.trace.0.turbulence = Some(d);
        let basis = Basis::new(self.yaw, self.pitch, self.bank);
        let rotation = std::array::from_fn(|i| {
            (basis.up[i] * d.yaw - basis.right[i] * d.pitch - basis.forward[i] * d.roll) * DT
        });
        [self.yaw, self.pitch, self.bank] = basis.rotated(rotation).angles();
        self.position[1] += d.vertical_fps * DT;
    }

    /// Advance one fixed step over `ground`. The telemetry record is reset
    /// first and stamped with the tick afterwards.
    pub fn step_surface(
        &mut self,
        input: &PilotInput,
        ground: impl Fn(f64, f64) -> crate::research::Surface,
    ) {
        self.trace.0 = FlightTrace::default();
        if self.model.fixed_gear() {
            self.gear_down = true;
            self.gear = 1.;
        }
        let hovering = self.autopilot.mode() == crate::autopilot::Mode::Hover;
        // The step asks for the surface under one point several times (the
        // autopilot, the systems, the wind coupling, the contact check). The
        // answer for a point is the same each time within a step, so the last
        // one asked is kept, keyed on the bits of the point.
        let last = std::cell::Cell::new(None::<([u64; 2], crate::research::Surface)>);
        let ground = |x: f64, z: f64| {
            let key = [x.to_bits(), z.to_bits()];
            match last.get() {
                Some((at, surface)) if at == key => surface,
                _ => {
                    let surface = ground(x, z);
                    last.set(Some((key, surface)));
                    surface
                }
            }
        };
        self.step_once(input, ground);
        if hovering && self.autopilot.mode() != crate::autopilot::Mode::Hover {
            self.systems.notify(HOVER_HOLD_OFF);
        }
        self.trace.0.tick = self.ticks;
    }
    fn step_once(
        &mut self,
        input: &PilotInput,
        ground: impl Fn(f64, f64) -> crate::research::Surface,
    ) {
        for command in &input.commands {
            if *command == PilotCommand::Eject {
                self.request_ejection();
            }
        }
        self.step_escape(|x, z| ground(x, z).height);
        if self.crashed {
            self.trace.0.path = trace::Path::Wreck;
            self.autopilot.disengage();
            self.finish_ground_crash(ground(self.position[0], self.position[2]).height);
            if self.wreck_gone() {
                if self.escape.is_some() {
                    self.ticks += 1;
                }
                return;
            }
            if self.wreck.is_none() {
                let mut wreck = crate::wreck::Wreck::new(
                    0,
                    self.ticks,
                    [-self.pitch_rate, 0., -self.roll_rate],
                );
                wreck.power = self.wreck_power(self.systems.engine.count());
                self.wreck = Some(wreck);
            }
            self.ticks += 1;
            let mut basis = Basis::new(self.yaw, self.pitch, self.bank);
            let wreck = self.wreck.as_mut().unwrap();
            let before = wreck.power.fuel_seconds;
            wreck.step(
                &mut self.position,
                &mut self.velocity,
                &mut basis,
                |x, z| ground(x, z).height,
            );
            let remaining = wreck.power.fuel_seconds;
            let falling = wreck.phase == crate::wreck::Phase::Falling;
            let phase = wreck.phase;
            if phase == crate::wreck::Phase::Grounded {
                self.systems.kill_pilot("Pilot killed in ground impact");
            } else if phase == crate::wreck::Phase::Exploded {
                self.systems
                    .kill_pilot("Pilot killed in aircraft explosion");
            }
            if before > 0. && remaining < before {
                self.consume_fuel(
                    (self.fuel + self.systems.external_lbs()) * (before - remaining) / before,
                );
            }
            if !falling || remaining <= 0. {
                self.engine = false;
                self.burner = false;
                self.exhaust = 0.;
            }
            [self.yaw, self.pitch, self.bank] = basis.angles();
            self.speed = dot(self.velocity, self.velocity).sqrt();
            self.vertical_speed = self.velocity[1];
            return;
        }
        let mut input = input.bounded();
        input.commands.retain(|command| {
            if *command == PilotCommand::Eject {
                return false;
            }
            if matches!(
                command,
                PilotCommand::Toggle(
                    Switch::Autopilot | Switch::WaypointAutopilot | Switch::HoverHold
                ) | PilotCommand::Set(
                    Switch::Autopilot | Switch::WaypointAutopilot | Switch::HoverHold,
                    _
                )
            ) {
                self.command(*command);
                false
            } else {
                // Hover hold takes the cyclic trim keys as nudges of its
                // point, and the rotorcraft modes drop Trim set (slice P9).
                let mut autopilot = std::mem::take(&mut self.autopilot);
                let taken = autopilot.intercept(*command, self);
                self.autopilot = autopilot;
                !taken
            }
        });
        use crate::autopilot::Mode;
        let engaged = self.autopilot.mode();
        let release = if !self.systems.autopilot_available() {
            Some(trace::Release::SystemsDamage)
        } else if self.damage_regions[3..].iter().any(|v| *v > 0.) {
            Some(trace::Release::AirframeDamage)
        } else if self.systems.has(33) && self.autopilot.mode() == Mode::Waypoint {
            Some(trace::Release::NavigationFailed)
        } else {
            None
        };
        if release.is_some() {
            self.autopilot.disengage();
        }
        let pilot = [input.pitch, input.roll, input.yaw];
        let surface = ground(self.position[0], self.position[2]);
        let height = surface.height;
        let mut autopilot = std::mem::take(&mut self.autopilot);
        let let_go = autopilot.apply_over(self, &surface, &mut input);
        self.autopilot = autopilot;
        if let_go == Some(trace::Release::TooSlow) {
            self.systems.notify("Autopilot off: too slow");
        }
        if engaged != Mode::Off {
            let clearance = self.model.configuration().equipment.ground_clearance_ft;
            // `Autopilot::apply` lets go on the ground, when crashed, or when
            // the pilot moves the stick (and, in hover hold, the collective,
            // or on an engine or hydraulic failure).
            let released = release.or(let_go).or_else(|| {
                (self.autopilot.mode() == Mode::Off).then_some(
                    if self.crashed || self.position[1] <= height + clearance {
                        trace::Release::Ground
                    } else {
                        trace::Release::PilotOverride
                    },
                )
            });
            self.trace.0.autopilot = Some(trace::AutopilotTrace {
                mode: engaged,
                pilot,
                commanded: [input.pitch, input.roll, input.yaw],
                collective: if self.autopilot.mode() == Mode::Off {
                    None
                } else {
                    input.collective
                },
                released,
            });
        }
        self.step_controlled(&input, &ground);
        self.check_overspeed();
        self.apply_jolt();
        self.finish_ground_crash(ground(self.position[0], self.position[2]).height);
        let steering = self.autopilot.mode() != Mode::Off;
        if self.crashed
            || self.position[1]
                <= ground(self.position[0], self.position[2]).height
                    + self.model.configuration().equipment.ground_clearance_ft
        {
            self.autopilot.disengage();
        }
        if steering
            && self.autopilot.mode() == Mode::Off
            && let Some(record) = &mut self.trace.0.autopilot
            && record.released.is_none()
        {
            record.released = Some(trace::Release::Ground);
        }
    }

    fn step_controlled(
        &mut self,
        input: &PilotInput,
        ground: impl Fn(f64, f64) -> crate::research::Surface,
    ) {
        let stopped = |crashed: bool| {
            trace::Path::Stopped(if crashed {
                trace::Stop::Crashed
            } else {
                trace::Stop::NativeFault
            })
        };
        if self.crashed || self.native_fault().is_some() {
            self.trace.0.path = stopped(self.crashed);
            return;
        }
        let mut input = input.bounded();
        self.update_stall_scale();
        self.advance_systems(ground(self.position[0], self.position[2]).height);
        let requested = [input.pitch, input.roll, input.yaw];
        [input.pitch, input.roll, input.yaw] = self.systems.controls(
            [input.pitch, input.roll, input.yaw],
            [self.elevator, self.aileron, self.rudder],
            self.ticks,
        );
        self.trace.0.controls = Some(trace::ControlTrace {
            requested,
            output: [input.pitch, input.roll, input.yaw],
            hydraulic: self.systems.fluids.hydraulic,
            condition: self.systems.controls.condition(),
        });
        let regional = crate::aircraft_systems::regional_effects(self.damage_regions);
        let aero = regional.commands([input.pitch, input.roll, input.yaw]);
        if let Some(held_at) = self.systems.controls.throttle_lock {
            self.trace.0.throttle_lock = Some(trace::ThrottleLock {
                held_at,
                ignored_rate: input.throttle_rate,
                ignored_setting: input.throttle.is_some()
                    || input.commands.iter().any(|command| {
                        matches!(
                            command,
                            PilotCommand::Throttle(_) | PilotCommand::AdjustThrottle(_)
                        )
                    }),
            });
        }
        if self.systems.controls.throttle_lock.is_some() {
            input.throttle_rate = 0.;
        }
        let input = &input;
        if self.native.is_some() {
            if self.crashed || self.native_fault().is_some() {
                self.trace.0.path = stopped(self.crashed);
                return;
            }
            let mut candidate = self.clone();
            match crate::native::step(&mut candidate, input, ground) {
                Ok(()) => {
                    *self = candidate;
                    self.trace.0.path = trace::Path::Native;
                }
                Err(e) => {
                    self.native.as_mut().unwrap().fault = Some(e.to_string());
                    self.trace.0.path = stopped(false);
                }
            }
            return;
        }
        let input = input.bounded();
        if let Some(value) = input.throttle {
            self.command(PilotCommand::Throttle(value));
        }
        for command in &input.commands {
            self.command(*command);
        }
        self.update_lift_demands(&input);
        let model = self.model.clone();
        let c = model.configuration();
        if self.crashed {
            self.trace.0.path = stopped(true);
            return;
        }
        self.trace.0.path = if self.research.is_some() {
            trace::Path::Hybrid
        } else {
            trace::Path::Legacy
        };
        let mut t = trace::AdapterTrace {
            regional: trace::RegionalTrace {
                damage: [
                    self.damage_regions[3],
                    self.damage_regions[4],
                    self.damage_regions[5],
                ],
                effects: regional,
                commands: aero,
            },
            ..Default::default()
        };
        // Fitted tire grip suppresses wind coupling at low ground speed. Once
        // airborne, wind remains pure advection and does not change airspeed.
        let initial_surface = ground(self.position[0], self.position[2]);
        let wheel_contact = self.research.as_ref().is_some_and(|r| r.on_ground);
        let horizontal_speed = self.velocity[0].hypot(self.velocity[2]);
        let static_attitude_hold = wheel_contact
            && horizontal_speed <= 1e-9
            && self.throttle <= 0.
            && input.pitch.abs() <= 1e-9
            && input.roll.abs() <= 1e-9
            && input.yaw.abs() <= 1e-9;
        let runway_wind_fraction = if wheel_contact {
            let assessment = crate::runway_wind::assessment(
                c.mass.max_takeoff_lbs,
                initial_surface.wind,
                self.yaw,
            )
            .expect("validated aircraft mass and surface wind");
            let ground_motion = crate::runway_wind::ground_motion_fraction(horizontal_speed);
            let fraction = assessment
                .crosswind_fraction
                .max(assessment.tailwind_fraction)
                * ground_motion;
            t.runway_wind = Some(trace::RunwayWind {
                assessment,
                ground_motion,
                fraction,
            });
            fraction
        } else {
            0.
        };
        let air_wind = initial_surface.wind;
        for (v, w) in self.velocity.iter_mut().zip(air_wind) {
            *v -= w;
        }
        if self.research.is_some() {
            self.speed = dot(self.velocity, self.velocity).sqrt();
        }
        t.air = trace::AirTrace {
            altitude_ft: self.position[1],
            airspeed_fps: self.speed,
            wind_fps: air_wind,
            ground_speed_fps: horizontal_speed,
            on_wheels: wheel_contact,
        };
        t.parked_attitude = static_attitude_hold;
        self.ticks += 1;
        // The rotors' drawn angle, on every adapter (slice P7b).
        self.lift_controls.drive.advance_turns();
        self.throttle = (self.throttle
            + input.throttle_rate * DT * c.equipment.throttle_rate_per_second)
            .clamp(0., 1.);
        for (v, on, movable) in [
            (&mut self.gear, self.gear_down, self.systems.device_free(16)),
            (
                &mut self.flaps,
                self.flaps_down,
                self.systems.device_free(17),
            ),
            (
                &mut self.brake,
                self.brake_out,
                self.systems.device_free(18),
            ),
            (
                &mut self.hook,
                self.hook_down,
                self.systems.fluids.hydraulic > 0.,
            ),
        ] {
            if !movable {
                continue;
            }
            *v = (*v + (if on { 1. } else { -1. }) * DT / c.equipment.deployment_seconds)
                .clamp(0., 1.);
        }
        let hydraulics = self.systems.fluids.hydraulic > 0.;
        let device = |commanded: bool, position: f64, jammed: bool| trace::Device {
            commanded,
            position,
            blocked: if !hydraulics {
                Some(trace::Block::NoHydraulics)
            } else if jammed {
                Some(trace::Block::Jammed)
            } else {
                None
            },
        };
        t.devices = trace::Devices {
            gear: device(self.gear_down, self.gear, self.systems.has(16)),
            flaps: device(self.flaps_down, self.flaps, self.systems.has(17)),
            airbrake: device(self.brake_out, self.brake, self.systems.has(18)),
            hook: device(self.hook_down, self.hook, false),
        };
        let bay_target = f64::from(self.bay_available() && (self.bay_open || self.bay_auto_open));
        self.bay += (bay_target - self.bay).clamp(-DT, DT);
        let fuel_starved = self.fuel + self.systems.external_lbs() <= 0.;
        if fuel_starved {
            self.engine = false;
            self.burner = false;
        }
        let ab = self.afterburner_active()
            && c.propulsion.afterburner_thrust_lbf > 0.
            && !(self.research.is_some()
                && model
                    .powered_lift()
                    .is_some_and(|lift| lift.kind == crate::models::variety::LiftKind::VectorJet)
                && self.lift_controls.vector_pitch_actual >= 0.2);
        let burner_blocked = if ab { None } else { self.burner_block() };
        let target = f64::from(ab);
        self.exhaust = (self.exhaust
            + (target - self.exhaust).clamp(
                -DT / c.equipment.exhaust_seconds,
                DT / c.equipment.exhaust_seconds,
            ))
        .clamp(0., 1.);
        if self.systems.fluids.hydraulic > 0. {
            self.rudder += (input.yaw - self.rudder) * (DT / c.equipment.control_seconds);
            self.elevator += (input.pitch - self.elevator) * (DT / c.equipment.control_seconds);
            self.aileron += (input.roll - self.aileron) * (DT / c.equipment.control_seconds);
        }
        // A rotorcraft burns by the power its rotors draw (slice HF2), not by
        // the record's flow; everything else by the record.
        let rotor_rate = self
            .research
            .is_some()
            .then(|| self.rotorcraft_fuel_flow())
            .flatten();
        let rate = match rotor_rate {
            Some(rate) => rate,
            None if ab => c.propulsion.afterburner_fuel_lbs_per_second,
            None => c.propulsion.military_fuel_lbs_per_second * self.throttle,
        };
        if self.engine {
            self.consume_fuel(rate * DT);
        }
        if self.research.is_some()
            && let Some(lift) = model.powered_lift()
        {
            // The stick through the trim-set latch, plus the trim (slice P6).
            let stick = self.trimmed_stick(aero);
            self.step_powered(
                lift,
                c,
                stick,
                initial_surface,
                runway_wind_fraction,
                t,
                &ground,
                ab,
                rate,
            );
            return;
        }
        let envelope = self.envelope_limits(c);
        let airframe::EnvelopeLimits {
            clean_stall,
            top_speed: vmax,
            stall,
            authority,
            loading,
            limits: [lo, hi],
            ..
        } = envelope;
        let mut command =
            (1. + aero[0] * if aero[0] > 0. { hi - 1. } else { 1. - lo }).clamp(lo, hi) * authority;
        t.envelope = envelope.trace(aero[0], command);
        let drag_percent = self.device_drag_percent(vmax);
        let mut flap = (1., 0.);
        if self.research.is_some() {
            let scaled_flap_lift = drag_percent * c.aerodynamics.flaps_lift_f8 / 100.;
            let flap_lift_f8 = if wheel_contact {
                scaled_flap_lift * 0.5
            } else {
                c.aerodynamics.flaps_lift_f8 * (1. - self.gear) + scaled_flap_lift * self.gear
            };
            let factor = 1. + self.flaps * flap_lift_f8 / 256.;
            command *= factor;
            flap = (factor, flap_lift_f8);
        }
        let wing_damaged = self.systems.has(25);
        if wing_damaged {
            command *= 0.5;
        }
        command *= regional.lift;
        let requested_g = command;
        let mut spin_factor = 1.;
        if let Some(r) = &mut self.research {
            t.departure = Some(r.advance(
                c,
                self.speed,
                stall,
                aero[0],
                aero[2],
                self.throttle,
                self.bank,
                self.roll_rate,
                dot(
                    Basis::new(self.yaw, self.pitch, self.bank).forward,
                    unit(self.velocity),
                ),
                !self.cheats.no_spins,
            ));
            spin_factor = 1. - 0.85 * r.spin_blend(c);
            command *= spin_factor;
        }
        let severity = self.research.as_ref().map_or(0, |r| r.severity_f8);
        let stalled = self.research.as_ref().is_some_and(|r| r.stall_active);
        let (mut control_scale, lift_scale) = if stalled {
            let (controls, lift) =
                tore_formats::flight_model::departure::stall_authority(severity, [1024; 3], 256);
            (controls.map(|v| v as f64 / 1024.), lift as f64 / 256.)
        } else {
            ([1.; 3], 1.)
        };
        let spin_fraction = self.research.as_ref().map_or(0., |r| r.spin_blend(c));
        let spin_controls = self.research.as_ref().map_or(1., |r| {
            r.surface_effectiveness(
                c,
                dot(
                    Basis::new(self.yaw, self.pitch, self.bank).forward,
                    unit(self.velocity),
                ),
            )
        });
        let stall_controls = control_scale;
        control_scale[0] *= spin_controls;
        control_scale[2] *= spin_controls;
        t.scaling = trace::ScalingTrace {
            stalled,
            severity_f8: severity,
            stall_controls,
            stall_lift: lift_scale,
            spin_blend: spin_fraction,
            spin_controls,
            controls: control_scale,
        };
        self.lift_g += (command - self.lift_g) * (DT * 4.).min(1.);
        t.lift = trace::LiftTrace {
            drag_percent,
            flap_factor: flap.0,
            flap_lift_f8: flap.1,
            wing_damaged,
            commanded_g: requested_g,
            spin_factor,
            target_g: command,
            lagged_g: self.lift_g,
        };
        let basis = Basis::new(self.yaw, self.pitch, self.bank);
        let roll_limit = if self.research.is_some() {
            c.aerodynamics.roll_limit_rad_per_second.clamp(0.1, 6.)
        } else {
            c.tuning.legacy_roll_limit_rad_per_second
        };
        let tuning = model.tuning();
        let roll_command = aero[1] * roll_limit * authority * control_scale[0];
        // Aircraft-owned source controls for the new ports. Existing adapters remain selected as before.
        if let Some(profile) = c.controls {
            use crate::models::handling::{approach, auxiliary_authority};
            let roll_authority =
                (self.speed / (2. * stall.max(1.))).clamp(0., 1.) * control_scale[0];
            self.roll_rate = approach(
                self.roll_rate,
                aero[1],
                if self.research.is_some() {
                    profile.hybrid_roll.unwrap_or(profile.roll)
                } else {
                    profile.roll
                },
                roll_authority,
                DT,
            );
            let on_ground = self.position[1]
                <= ground(self.position[0], self.position[2]).height
                    + c.equipment.ground_clearance_ft;
            let powered = self.engine && self.fuel > 0.;
            let scale = auxiliary_authority(self.speed, self.throttle, powered, on_ground);
            for (i, command) in [aero[1], aero[0], aero[2]].into_iter().enumerate() {
                self.auxiliary_rates[i] = if !powered || on_ground {
                    0.
                } else {
                    approach(
                        self.auxiliary_rates[i],
                        command * scale,
                        profile.auxiliary[i],
                        1.,
                        DT,
                    )
                };
            }
            t.rotation.roll = trace::RollLaw::Profile {
                authority: roll_authority,
                auxiliary: scale,
                powered,
                on_ground,
            };
        } else {
            self.roll_rate += (roll_command - self.roll_rate) * (DT / tuning.roll_response_seconds);
            t.rotation.roll = trace::RollLaw::Lag {
                limit: roll_limit,
                command: roll_command,
            };
        }
        let normal_pitch =
            (requested_g - basis.up[1]) * control_scale[1] * 32.174 / self.speed.max(60.);
        let spin_pitch = 40_f64.to_radians() * aero[0] * spin_controls * authority;
        let pitch_command = normal_pitch * (1. - spin_fraction) + spin_pitch * spin_fraction;
        self.pitch_rate += (pitch_command - self.pitch_rate) * (DT / tuning.pitch_response_seconds);
        t.rotation.normal_pitch = normal_pitch;
        t.rotation.spin_pitch = spin_pitch;
        t.rotation.pitch_command = pitch_command;
        // Authored trim target, not decoded gpullAOA units. Preserve a positive
        // nose/flight-path separation under load rather than aligning to zero AoA.
        let direction = unit(self.velocity);
        let along = dot(basis.up, direction);
        let lift_axis = unit(std::array::from_fn(|i| basis.up[i] - along * direction[i]));
        let response = model.response(Conditions {
            altitude_msl_ft: self.position[1],
            tas_fps: self.speed,
            load_factor: self.lift_g,
        });
        let alpha = if self.research.is_some()
            && let Some(blend) = low_speed_alignment_fraction(self.speed, stall, clean_stall)
        {
            let low_speed = (tuning.trim_degrees + 8. * self.elevator)
                .clamp(0., 10.)
                .to_radians();
            t.rotation.low_speed_trim = Some(trace::LowSpeedTrim {
                trim_rad: low_speed,
                blend,
            });
            low_speed + (response.trim_aoa_rad - low_speed) * blend
        } else {
            response.trim_aoa_rad
        };
        let desired_nose =
            std::array::from_fn(|i| direction[i] * alpha.cos() + lift_axis[i] * alpha.sin());
        let alignment = cross(basis.forward, desired_nose);
        // The gravity component across aircraft-right contributes to body yaw
        // as the flight path turns. Pitch alone misses this during a banked pull.
        let turn_yaw = -basis.right[1] * 32.174 / self.speed.max(60.);
        let rudder_yaw = (self.rudder * regional.authority[2] + regional.yaw_bias)
            * control_scale[2]
            * tuning.rudder_rate
            * authority;
        let slip_roll = if wheel_contact {
            0.
        } else {
            -dot(basis.right, direction) * tuning.sideslip_roll * authority * control_scale[0]
        };
        let mut rotation = std::array::from_fn(|i| {
            DT * (-basis.right[i] * (self.pitch_rate + self.auxiliary_rates[1])
                - basis.forward[i] * (self.roll_rate + self.auxiliary_rates[0] + slip_roll)
                + basis.up[i] * (turn_yaw + rudder_yaw + self.auxiliary_rates[2])
                + alignment[i] * tuning.alignment_rate * authority)
        });
        t.rotation.model_trim_rad = response.trim_aoa_rad;
        t.rotation.trim_rad = alpha;
        t.rotation.alignment = dot(alignment, alignment).sqrt() * tuning.alignment_rate * authority;
        t.rotation.turn_yaw = turn_yaw;
        t.rotation.rudder_yaw = rudder_yaw;
        t.rotation.auxiliary_yaw = self.auxiliary_rates[2];
        if let Some(r) = &self.research {
            if r.on_ground && self.gear >= 0.99 {
                let angle = nosewheel_angle(self.rudder, horizontal_speed);
                let ground_velocity = std::array::from_fn(|i| self.velocity[i] + air_wind[i]);
                let yaw_rate = dot(ground_velocity, basis.forward) / 18. * angle.sin();
                for (i, v) in rotation.iter_mut().enumerate() {
                    *v += basis.up[i] * yaw_rate * DT;
                }
                t.rotation.ground_steering_yaw = yaw_rate;
            }
            for (i, v) in rotation.iter_mut().enumerate() {
                *v += DT * basis.up[i] * r.spin_rate;
            }
            t.rotation.spin_yaw = r.spin_rate;
        }
        if static_attitude_hold {
            rotation = [0.; 3];
        }
        self.maneuver = crate::telemetry::Maneuver {
            tick: self.ticks,
            commanded_g: requested_g,
            lift_g: self.lift_g * lift_scale,
            body_rates_rad_per_second: [
                -dot(rotation, basis.forward) / DT,
                -dot(rotation, basis.right) / DT,
                dot(rotation, basis.up) / DT,
            ],
            rudder_command: aero[2],
            rudder_deflection: self.rudder,
            effective_rudder: (self.rudder * regional.authority[2] + regional.yaw_bias)
                * control_scale[2],
            departure: self.research.as_ref().map(|r| r.departure.mode),
            stall_severity_f8: severity,
            ..Default::default()
        };
        let basis = basis.rotated(rotation);
        [self.yaw, self.pitch, self.bank] = basis.angles();
        let max_thrust = c
            .propulsion
            .afterburner_thrust_lbf
            .max(c.propulsion.military_thrust_lbf);
        let lapse = response.thrust_lapse;
        let rated_thrust = if self.engine {
            if ab {
                max_thrust
            } else {
                c.propulsion.military_thrust_lbf * self.throttle
            }
        } else {
            0.
        };
        let thrust = rated_thrust * lapse * self.systems.power_available();
        t.power = trace::PowerTrace {
            engine: self.engine,
            fuel_starved,
            afterburner: ab,
            burner_blocked,
            throttle: self.throttle,
            afterburner_throttle: c.equipment.afterburner_throttle,
            fuel_flow_lbs_per_second: if self.engine { rate } else { 0. },
            unlimited_fuel: self.cheats.unlimited_fuel,
            rated_thrust_lbf: rated_thrust,
            lapse,
            power_available: self.systems.power_available(),
            thrust_lbf: thrust,
        };
        let carried = self.carried_lbs();
        let weight = c.mass.empty_lbs + self.fuel + carried;
        // Drag normalized against the source 1G upper envelope. This is not the native force law.
        // Fitted symmetric slip loss, based on air-relative motion rather than
        // rudder command or the native display-slip offset. Aircraft-owned tuning.
        let slip_fraction = dot(unit(self.velocity), basis.right);
        let slip_drag = weight * tuning.sideslip_drag * slip_fraction.powi(2) * authority;
        let (drag, drag_trace) = self.airframe_drag(
            c,
            airframe::DragInputs {
                weight,
                top_speed: vmax,
                reference_thrust: max_thrust,
                lapse,
                loading,
                load_factor: self.lift_g,
                slip_drag,
                drag_percent,
                wheel_contact,
                damage_percent: regional.drag_percent,
            },
        );
        let direction = unit(self.velocity);
        let along = dot(basis.up, direction);
        let lift = unit(std::array::from_fn(|i| basis.up[i] - along * direction[i]));
        // Specific force along body-up. Thrust is body-forward; drag can have
        // a normal component when attitude differs from the air-relative path.
        self.g = dot(lift, basis.up) * self.lift_g * lift_scale
            - dot(direction, basis.up) * drag / weight;
        let support_g = basis.forward[1] * thrust / weight - direction[1] * drag / weight
            + lift[1] * self.lift_g * lift_scale;
        let wheel_load_fraction = (1. - support_g).clamp(0., 1.);
        let static_hold = wheel_contact
            && horizontal_speed <= 1e-9
            && self.throttle <= 0.
            && wheel_load_fraction > 0.02;
        self.maneuver.achieved_g = self.g;
        t.parked_position = static_hold;
        t.forces = trace::ForceTrace {
            weight_lbs: weight,
            carried_lbs: carried,
            payload_lbs: self.payload_lbs,
            ignore_weapon_weights: self.cheats.ignore_weapon_weights,
            drag: drag_trace,
            achieved_g: self.g,
            support_g,
            wheel_load: wheel_load_fraction,
            speed_capped_from_fps: None,
        };
        let side_acceleration = if wheel_contact {
            0.
        } else {
            -dot(self.velocity, basis.right) * tuning.sideslip_force * authority
        };
        for i in 0..3 {
            self.velocity[i] += (basis.right[i] * side_acceleration
                + basis.forward[i] * thrust / weight * 32.174
                - direction[i] * drag / weight * 32.174
                + lift[i] * self.lift_g * lift_scale * 32.174
                - if i == 1 { 32.174 } else { 0. })
                * DT;
        }
        self.speed = dot(self.velocity, self.velocity).sqrt();
        if self.speed > 6000. {
            t.forces.speed_capped_from_fps = Some(self.speed);
            self.velocity = self.velocity.map(|v| v * 6000. / self.speed);
            self.speed = 6000.;
        }
        self.trace.0.adapter = Some(t);
        for (v, w) in self.velocity.iter_mut().zip(air_wind) {
            *v += w;
        }
        if static_hold {
            self.velocity[0] = 0.;
            self.velocity[2] = 0.;
            self.speed = self.velocity[1].abs();
        }
        self.vertical_speed = self.velocity[1];
        let previous_position = self.advance_position();
        let surface = ground(self.position[0], self.position[2]);
        let research = self.research.take();
        self.finish_contact(
            research,
            c,
            surface,
            airframe::ContactInputs {
                wheel_load: wheel_load_fraction,
                runway_wind_fraction,
                previous_position,
                parked_in_wind: static_hold.then_some(air_wind),
            },
        );
    }
}

/// Full articulation through 10 mph, linearly removed by 50 mph (John,
/// 2026-10-12, was 25 mph; opinionated).
fn nosewheel_angle(rudder: f64, ground_speed_fps: f64) -> f64 {
    rudder.clamp(-1., 1.) * std::f64::consts::FRAC_PI_2 * nosewheel_authority(ground_speed_fps)
}

fn nosewheel_authority(ground_speed_fps: f64) -> f64 {
    let mph = ground_speed_fps.abs() * 3600. / 5280.;
    ((50. - mph) / 40.).clamp(0., 1.)
}

/// Fitted missile-blast jolt at strength 1, fading with [`JOLT_FADE_SECONDS`].
const JOLT_ROLL_RATE: f64 = 60. * std::f64::consts::PI / 180.;
const JOLT_PITCH_RATE: f64 = 30. * std::f64::consts::PI / 180.;
const JOLT_YAW_RATE: f64 = 15. * std::f64::consts::PI / 180.;
const JOLT_FADE_SECONDS: f64 = 0.15;
const JOLT_PUSH_FPS: f64 = 15.;
/// Fitted No crashes bounce: share of the impact speed kept, and a floor.
const RICOCHET_RESTITUTION: f64 = 0.5;
const RICOCHET_MIN_FPS: f64 = 20.;

pub(crate) fn low_speed_positive_g_ceiling(
    c: &crate::models::config::Configuration,
    altitude_ft: f64,
    speed_fps: f64,
    effective_stall_fps: f64,
    extra_g: bool,
) -> Option<f64> {
    low_speed_ceiling(c, altitude_ft, speed_fps, effective_stall_fps, extra_g)
        .map(|ceiling| ceiling.limit_g)
}

/// The hybrid fast-side hold: when `speed_fps` is past the fast edge of every
/// envelope row above 1 G at `altitude_ft`, the G of the row whose fast edge
/// reaches furthest (the higher G on a tie). The 1 G row's fast edge is the
/// aircraft's top speed, which the overspeed rule governs, so the band between
/// the two edges and the overspeed beyond it keep that row's pull rather than
/// only 1 G. Where no row above 1 G reaches the altitude, past the 1 G row's
/// edge the hold is 1 G. Fitted rule, agent decision 2026-10-08; see
/// docs/FLIGHT-MODEL.md.
pub fn fast_side_hold(
    envelopes: &[tore_formats::aircraft::Envelope],
    altitude_ft: f64,
    speed_fps: f64,
) -> Option<trace::FastSideHold> {
    let (edge_fps, g) = envelopes
        .iter()
        .filter(|envelope| envelope.g > 1)
        .filter_map(|envelope| {
            envelope
                .speeds(altitude_ft)
                .map(|speeds| (speeds.1, envelope.g))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
        // Near the ceiling only the 1 G row may reach this altitude: past
        // its edge the aircraft still keeps 1 G.
        .or_else(|| {
            envelopes
                .iter()
                .find(|envelope| envelope.g == 1)?
                .speeds(altitude_ft)
                .map(|speeds| (speeds.1, 1))
        })?;
    (speed_fps > edge_fps).then(|| trace::FastSideHold {
        g: f64::from(g),
        edge_fps,
    })
}

/// The hybrid positive-G ramp from 1 G at the effective stall speed to the
/// next envelope row above 1 G, with the values that place the speed on it.
fn low_speed_ceiling(
    c: &crate::models::config::Configuration,
    altitude_ft: f64,
    speed_fps: f64,
    effective_stall_fps: f64,
    extra_g: bool,
) -> Option<trace::LowSpeedCeiling> {
    let next = low_speed_ramp_end(
        c.aerodynamics
            .envelopes
            .iter()
            .filter(|envelope| envelope.g > 1)
            .map(|envelope| (envelope.g, envelope.speeds(altitude_ft))),
        effective_stall_fps,
    )?;
    low_speed_ceiling_on(next, speed_fps, effective_stall_fps, extra_g)
}

/// Where the hybrid low-speed ramp ends: the slow edge and G of the envelope
/// row above 1 G whose slow edge is the lowest one above
/// `effective_stall_fps`, from each row's G and speed band (`rows`, in row
/// order). The first such row on a tie.
pub(crate) fn low_speed_ramp_end(
    rows: impl Iterator<Item = (i32, Option<(f64, f64)>)>,
    effective_stall_fps: f64,
) -> Option<(f64, i32)> {
    rows.filter(|(g, _)| *g > 1)
        .filter_map(|(g, speeds)| speeds.map(|speeds| (speeds.0, g)))
        .filter(|(minimum, _)| *minimum > effective_stall_fps)
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// [`low_speed_ceiling`] at `speed_fps`, given where its ramp ends
/// ([`low_speed_ramp_end`]), which does not depend on the speed.
pub(crate) fn low_speed_ceiling_on(
    next: (f64, i32),
    speed_fps: f64,
    effective_stall_fps: f64,
    extra_g: bool,
) -> Option<trace::LowSpeedCeiling> {
    if speed_fps >= next.0 {
        return None;
    }
    let fraction =
        ((speed_fps - effective_stall_fps) / (next.0 - effective_stall_fps)).clamp(0., 1.);
    let top = if extra_g {
        f64::from(next.1).max(crate::cheats::EXTRA_G)
    } else {
        f64::from(next.1)
    };
    Some(trace::LowSpeedCeiling {
        limit_g: 1. + fraction * (top - 1.),
        from_fps: effective_stall_fps,
        to_fps: next.0,
        to_g: top,
        fraction,
    })
}

/// Every envelope row's speed band at one altitude, worked out once, in row
/// order, for the code that reads several rows several times at the same
/// altitude. Each band is exactly `Envelope::speeds` at that altitude.
pub struct RowSpeeds<'a> {
    envelopes: &'a [tore_formats::aircraft::Envelope],
    bands: std::rc::Rc<[Option<(f64, f64)>]>,
}
/// Bands kept per thread by [`RowSpeeds::of`]: enough for every aircraft
/// of a large fight to ask several times in its step.
const ROW_BANDS_KEPT: usize = 64;
/// Each kept entry: the configuration (held, so its allocation is not used
/// again for another while it is kept), the altitude's bits and the bands.
type KeptBands = (
    std::sync::Arc<crate::models::config::Configuration>,
    u64,
    std::rc::Rc<[Option<(f64, f64)>]>,
);
thread_local! {
    static ROW_BANDS: std::cell::RefCell<(Vec<KeptBands>, usize)> =
        const { std::cell::RefCell::new((Vec::new(), 0)) };
}
impl<'a> RowSpeeds<'a> {
    pub fn new(envelopes: &'a [tore_formats::aircraft::Envelope], altitude_ft: f64) -> Self {
        Self {
            envelopes,
            bands: envelopes
                .iter()
                .map(|envelope| envelope.speeds(altitude_ft))
                .collect(),
        }
    }
    /// The bands of `flight`'s envelope rows at its altitude, as
    /// [`Self::new`] works them out, kept per thread for the next ask with
    /// the same configuration at the same altitude, bit for bit (the AI
    /// reads them several times in an aircraft's step).
    pub fn of(flight: &'a State) -> Self {
        let configuration = flight.model().configuration_arc();
        let envelopes = &configuration.aerodynamics.envelopes;
        let altitude = flight.position[1];
        let bits = altitude.to_bits();
        ROW_BANDS.with(|kept| {
            let mut kept = kept.borrow_mut();
            let (entries, next) = &mut *kept;
            // The newest first: the last aircraft to ask asks again.
            let newest = next
                .checked_sub(1)
                .unwrap_or(entries.len().saturating_sub(1));
            let found = (0..entries.len())
                .map(|back| (newest + entries.len() - back) % entries.len())
                .find(|&at| {
                    entries[at].1 == bits && std::sync::Arc::ptr_eq(&entries[at].0, configuration)
                });
            if let Some(at) = found {
                return Self {
                    envelopes,
                    bands: entries[at].2.clone(),
                };
            }
            let rows = Self::new(envelopes, altitude);
            let entry = (configuration.clone(), bits, rows.bands.clone());
            if entries.len() < ROW_BANDS_KEPT {
                entries.push(entry);
                *next = entries.len() % ROW_BANDS_KEPT;
            } else {
                entries[*next] = entry;
                *next = (*next + 1) % ROW_BANDS_KEPT;
            }
            rows
        })
    }
    /// Each row with its band, in row order.
    pub fn rows(
        &self,
    ) -> impl Iterator<Item = (&'a tore_formats::aircraft::Envelope, Option<(f64, f64)>)> + Clone + '_
    {
        self.envelopes.iter().zip(self.bands.iter().copied())
    }
    /// Each row's G with its band, in row order.
    pub fn bands(&self) -> impl Iterator<Item = (i32, Option<(f64, f64)>)> + Clone + '_ {
        self.rows().map(|(envelope, speeds)| (envelope.g, speeds))
    }
    /// The band of the first 1 G row, if there is one and it reaches here.
    pub fn one_g(&self) -> Option<(f64, f64)> {
        self.rows().find(|(envelope, _)| envelope.g == 1)?.1
    }
}

fn low_speed_alignment_fraction(
    speed_fps: f64,
    effective_stall_fps: f64,
    clean_stall_fps: f64,
) -> Option<f64> {
    let end = clean_stall_fps * 2.;
    if speed_fps >= end || end <= effective_stall_fps {
        None
    } else {
        Some(((speed_fps - effective_stall_fps) / (end - effective_stall_fps)).clamp(0., 1.))
    }
}

pub struct Clock {
    pub remainder: f64,
}
impl Clock {
    pub fn steps(&mut self, seconds: f64) -> usize {
        self.steps_scaled(seconds, 1.)
    }
    pub fn steps_scaled(&mut self, seconds: f64, scale: f64) -> usize {
        self.remainder += seconds.clamp(0., 0.25) * scale.clamp(0.5, 8.);
        let n = ((self.remainder + 1e-10) / DT).floor() as usize;
        self.remainder -= n as f64 * DT;
        n
    }
}
/// Lift available above an aircraft's 1 G ceiling, as a share of 1 G: the ratio
/// of the air density at `altitude_ft` to the density at the ceiling. The
/// altitudes are clamped to the standard atmosphere's range (up to 100,000 ft),
/// so the ratio stays finite and below one however high the aircraft goes.
pub fn ceiling_lift_ratio(altitude_ft: f64, ceiling_ft: f64) -> f64 {
    use crate::telemetry::Atmosphere;
    let density = |altitude: f64| {
        Atmosphere::standard(altitude.clamp(-2_000., 100_000.))
            .map(|a| a.density_kg_m3())
            .unwrap_or(f64::NAN)
    };
    let ratio = density(altitude_ft) / density(ceiling_ft);
    if ratio.is_finite() {
        ratio.clamp(0., 1.)
    } else {
        1.
    }
}

#[cfg(test)]
mod tests {
    use super::integration_tests::profile;
    use super::*;
    #[test]
    fn a_variety_airborne_start_follows_the_altitude_it_is_moved_to() {
        use crate::models::variety::{VarietyFlightModel, tests::synthetic};
        use tore_formats::aircraft::AircraftId;
        let wind = [12., 0., -5.];
        let (mut checked, mut moved) = (0, 0);
        for id in AircraftId::SELECTABLE {
            if VarietyFlightModel::identity(id).is_none() {
                continue;
            }
            let aircraft = synthetic(id);
            let mut s = State::new(&aircraft, [0., 5000., 0.]).unwrap();
            if s.speed <= 0. {
                // Helicopters and the V22 start at rest, whatever the altitude.
                s.position[1] = 25000.;
                s.retune_airborne_start_speed(wind);
                assert_eq!(s.speed, 0., "{id:?}");
                continue;
            }
            let built_high = State::new(&aircraft, [0., 25000., 0.]).unwrap();
            moved += usize::from(built_high.speed != s.speed);
            s.position[1] = 25000.;
            s.retune_airborne_start_speed(wind);
            assert_eq!(s.speed, built_high.speed, "{id:?}");
            let forward = Basis::new(s.yaw, s.pitch, s.bank).forward;
            for i in 0..3 {
                assert!((s.velocity[i] - (forward[i] * s.speed + wind[i])).abs() < 1e-9);
            }
            // Retuning again changes nothing, and a flown state is left alone.
            let again = s.clone();
            s.retune_airborne_start_speed(wind);
            assert_eq!(s, again, "{id:?}");
            s.ticks = 1;
            s.position[1] = 5000.;
            s.retune_airborne_start_speed(wind);
            assert_eq!(
                s,
                {
                    let mut t = again.clone();
                    t.position[1] = 5000.;
                    t.ticks = 1;
                    t
                },
                "{id:?}"
            );
            checked += 1;
        }
        assert!(checked > 10 && moved > 5, "{checked} {moved}");
    }
    #[test]
    fn a_fuel_dump_takes_a_full_load_in_thirty_minutes_and_stops_at_its_floor() {
        // B11 (John 2026-12-27; rate fitted, coordinator): capacity / 1,800 s.
        let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
        let capacity = s.model().configuration().mass.internal_fuel_lbs;
        s.fuel = capacity;
        let per_tick = capacity / FUEL_DUMP_SECONDS * DT;
        assert!((s.dump_fuel(0.) - per_tick).abs() < 1e-9);
        let mut ticks = 1;
        while s.dump_fuel(0.25 * capacity) > 0. {
            ticks += 1;
        }
        assert!(
            (s.fuel - 0.25 * capacity).abs() < 1e-9,
            "stops at its floor"
        );
        assert_eq!(ticks, (0.75 * FUEL_DUMP_SECONDS / DT).ceil() as u32);
        // Never under the floor, never above what there is; none on the
        // unlimited fuel cheat.
        assert_eq!(s.dump_fuel(0.5 * capacity), 0.);
        s.cheats.unlimited_fuel = true;
        assert_eq!(s.dump_fuel(0.), 0.);
    }

    #[test]
    fn a_ported_fighters_airborne_start_speed_ignores_the_altitude() {
        let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
        let before = s.clone();
        s.position[1] = 25000.;
        s.retune_airborne_start_speed([3., 0., 4.]);
        assert_eq!(s.speed, 450. * 1.68781);
        assert_eq!(s.velocity, before.velocity);
        // The start velocity is the original two-step product, bit for bit:
        // `v * (450 * 1.68781)` differs from it in the last digit.
        assert_eq!(
            before.velocity,
            Basis::new(0.3, 0., 0.).forward.map(|v| v * 450. * 1.68781)
        );
    }
    #[test]
    fn airborne_player_ground_impact_is_terminal_and_kills_pilot_without_a_poll() {
        let mut s = State::new(&profile(), [0., 8.1, 0.]).unwrap();
        s.crashed = true;
        s.velocity = [0., -100., 0.];
        for _ in 0..120 {
            s.step(&PilotInput::default(), |_, _| 0.);
            if s.ground_impact() {
                break;
            }
        }
        assert!(s.ground_impact() && s.wreck_gone());
        assert!(s.systems.pilot.dead);
        assert!(!s.engine && !s.burner);
        assert_eq!(s.wreck.as_ref().unwrap().polls, 0);
        let impact = s.clone();
        s.step(&PilotInput::default(), |_, _| 0.);
        assert_eq!(s, impact);
    }
    #[test]
    fn above_its_ceiling_an_aircraft_cannot_hold_level_flight() {
        // The synthetic 1 G envelope reaches 50,000 ft (manual p. 90: above the
        // ceiling the air is too thin to lift the weight).
        let sink = |altitude: f64| {
            let mut s = State::new(&profile(), [0., altitude, 0.]).unwrap();
            s.enable_research(1).unwrap();
            for _ in 0..600 {
                s.step(&PilotInput::default(), |_, _| 0.);
            }
            s.velocity[1]
        };
        let inside = sink(45_000.);
        let above = sink(65_000.);
        assert!(inside > -10., "{inside}");
        assert!(above < -50. && above < inside - 40., "{above} vs {inside}");
    }
    #[test]
    fn a_loaded_aircraft_holds_level_flight_on_the_outer_band_of_its_envelope() {
        // The 1 G row runs past 2,000 ft/s but every other row stops near 1,700 at 10,000 ft, so
        // at 1,750 ft/s only the 1 G row holds. Loading takes away manoeuvring G,
        // not the 1 G the envelope grants.
        let mut aircraft = profile();
        for envelope in &mut aircraft.envelopes {
            if envelope.g == 1 {
                envelope.points = vec![[200., 0.], [250., 50000.], [2000., 50000.], [2100., 0.]];
            }
        }
        let mut s = State::new(&aircraft, [0., 10_000., 0.]).unwrap();
        s.enable_research(1).unwrap();
        s.set_payload(3_500.).unwrap();
        s.speed = 1_750.;
        s.velocity = [0., 0., 1_750.];
        s.yaw = 0.;
        s.pitch = 0.;
        s.throttle = 1.;
        s.step(&PilotInput::default(), |_, _| 0.);
        let limits = s.trace().adapter.unwrap().envelope.limits_g;
        assert_eq!(s.trace().adapter.unwrap().envelope.rows, 1);
        assert!(limits[1] >= 1., "the upper G limit is {}", limits[1]);
    }
    /// A synthetic transport shaped like the decoded heavies: the 3 G and
    /// 2 G rows stop well short of the 1 G row's fast edge (the top speed).
    /// Round numbers, not retail values.
    fn transport() -> Aircraft {
        let mut a =
            crate::models::variety::tests::synthetic(tore_formats::aircraft::AircraftId::Il76);
        a.envelopes = vec![
            tore_formats::aircraft::Envelope {
                g: 1,
                points: vec![[200., 0.], [300., 25_000.], [700., 30_000.], [780., 0.]],
            },
            tore_formats::aircraft::Envelope {
                g: 2,
                points: vec![[280., 0.], [380., 22_000.], [650., 24_000.], [720., 0.]],
            },
            tore_formats::aircraft::Envelope {
                g: 3,
                points: vec![[360., 0.], [460., 18_000.], [620., 18_000.], [680., 0.]],
            },
        ];
        a
    }
    fn level(a: &Aircraft, altitude: f64, speed: f64) -> State {
        let mut s = State::new(a, [0., altitude, 0.]).unwrap();
        s.enable_research(1).unwrap();
        s.yaw = 0.;
        s.pitch = 0.;
        s.bank = 0.;
        s.speed = speed;
        s.velocity = [0., 0., speed];
        s.throttle = 1.;
        s
    }
    #[test]
    fn the_step_asks_for_each_surface_once_and_flies_as_it_did() {
        // `step_surface` keeps the last surface asked for. A flight stepped
        // through it must equal one stepped by `step_once` over the same
        // ground, tick for tick, while the ground is asked for less often.
        use crate::research::Surface;
        let a = transport();
        fn ground(calls: &std::cell::Cell<u32>, x: f64, z: f64) -> Surface {
            calls.set(calls.get() + 1);
            // Rolling ground, a wind and a stretch of water.
            let mut surface = Surface::terrain(40. * (x / 700.).sin() + 25. * (z / 900.).cos());
            surface.wind = [6., 0., -3.];
            surface.water = x > 6_000.;
            surface.slope_deg = 2.;
            surface
        }
        let calls = std::cell::Cell::new(0u32);
        let plain = std::cell::Cell::new(0u32);
        // Low and slow so that the ground matters, then a climb.
        for (altitude, speed) in [(60., 330.), (400., 420.), (8_000., 600.)] {
            let mut memoized = level(&a, altitude, speed);
            memoized.pitch = -0.05;
            memoized.velocity = Basis::new(0., memoized.pitch, 0.)
                .forward
                .map(|v| v * speed);
            let mut direct = memoized.clone();
            for tick in 0..900 {
                let input = PilotInput {
                    pitch: if tick > 300 { 0.4 } else { -0.1 },
                    ..Default::default()
                };
                memoized.step_surface(&input, |x, z| ground(&calls, x, z));
                direct.trace.0 = FlightTrace::default();
                direct.step_once(&input, |x, z| ground(&plain, x, z));
                direct.trace.0.tick = direct.ticks;
                assert_eq!(memoized, direct, "{altitude} ft, tick {tick}");
            }
        }
        assert!(
            calls.get() < plain.get(),
            "{} of {}",
            calls.get(),
            plain.get()
        );
    }
    #[test]
    fn a_heavy_keeps_its_pull_from_the_last_g_row_up_to_and_past_its_top_speed() {
        // John, 2026-10-08: heavies went from pulling 2 G to nothing well below
        // overspeed, and the AI flew an E-3 into the ground at about 400 kt.
        // Past the 2 G row's fast edge only the 1 G row held, so a full pull
        // gave 1 G. The fast-side hold keeps the 2 G row's pull instead.
        let a = transport();
        let mut previous = f64::INFINITY;
        for step in 0..=24 {
            let speed = 500. + 15. * f64::from(step);
            let mut s = level(&a, 1_000., speed);
            s.step(
                &PilotInput {
                    pitch: 1.,
                    ..Default::default()
                },
                |_, _| 0.,
            );
            let e = s.trace().adapter.unwrap().envelope;
            let floor = 2. / e.load_divisor;
            assert!(
                e.limits_g[1] >= floor - 1e-9,
                "{speed} ft/s: positive limit {} below the 2 G row's {floor}",
                e.limits_g[1]
            );
            assert_eq!(e.fast_hold.is_some(), speed > 718.5, "{speed} ft/s");
            // Never rising with speed on the fast side, and no step bigger
            // than one row.
            assert!(e.limits_g[1] <= previous + 1e-9);
            assert!(
                previous.is_infinite() || previous - e.limits_g[1] <= 1. / e.load_divisor + 1e-9
            );
            previous = e.limits_g[1];
        }
        // At 97 percent of top speed a full aft stick pulls the 2 G row's
        // loaded value and the nose comes up.
        let mut s = level(&a, 1_000., 0.97 * 779.);
        let mut peak = 0_f64;
        for _ in 0..240 {
            s.step(
                &PilotInput {
                    pitch: 1.,
                    ..Default::default()
                },
                |_, _| 0.,
            );
            peak = peak.max(s.g);
        }
        let divisor = s.trace().adapter.unwrap().envelope.load_divisor;
        assert!(
            peak > 2. / divisor - 0.05,
            "peak {peak} G, divisor {divisor}"
        );
        assert!(
            s.pitch > 3_f64.to_radians(),
            "pitch {}",
            s.pitch.to_degrees()
        );
    }
    #[test]
    fn the_fast_side_hold_leaves_a_fighter_staircase_alone() {
        // Rows 2..6 end 50 ft/s apart below the 1 G row's 1,800 ft/s edge. Inside
        // any row above 1 G the limit is still that row, exactly as before; the
        // hold only starts past the 2 G row's edge.
        let mut a = profile();
        for e in &mut a.envelopes {
            if e.g > 1 {
                let fast = 1_800. - 50. * f64::from(e.g);
                e.points = vec![
                    [200., 0.],
                    [250., 50_000.],
                    [fast - 100., 50_000.],
                    [fast, 0.],
                ];
            }
        }
        for (speed, row, held) in [
            (1_400., 6., false),
            (1_520., 5., false),
            (1_640., 3., false),
            (1_690., 2., false),
            (1_710., 2., true),
            (1_790., 2., true),
            (1_850., 2., true),
        ] {
            let mut s = level(&a, 1_000., speed);
            s.step(&PilotInput::default(), |_, _| 0.);
            let e = s.trace().adapter.unwrap().envelope;
            assert_eq!(e.envelope_g[1], row, "{speed} ft/s");
            assert_eq!(e.fast_hold.is_some(), held, "{speed} ft/s");
        }
        assert_eq!(fast_side_hold(&a.envelopes, 60_000., 1_000.), None);
        // Above the 2 G row's ceiling, past the 1 G edge, the hold is 1 G.
        let heavy = transport().envelopes;
        assert_eq!(fast_side_hold(&heavy, 27_000., 600.), None);
        assert_eq!(fast_side_hold(&heavy, 27_000., 800.).map(|h| h.g), Some(1.));
    }
    #[test]
    fn an_ai_heavy_recovers_from_a_fast_descent_instead_of_hitting_the_ground() {
        use crate::ai::{
            ScalarSpeed, SpeedLimits,
            controller::{Completion, MotionIntent},
            motion::{Bank, CompletionAxis, Duration, MotionRequest, PitchRequest, SpeedRequest},
            steering::CommandMode,
            steering_adapter::ControlAdapter,
        };
        let a = transport();
        for (altitude, speed, dive) in [(5_000., 750., 20.), (8_000., 740., 30.)] {
            let mut s = level(&a, altitude, speed);
            s.pitch = -f64::to_radians(dive);
            s.velocity = Basis::new(0., s.pitch, 0.).forward.map(|v| v * speed);
            let level_out = MotionIntent {
                formation_flight: false,
                afterburner: false,
                id: 1,
                request: MotionRequest::new(
                    0,
                    PitchRequest::Explicit(0),
                    Bank::Unconstrained,
                    SpeedRequest::Explicit(ScalarSpeed(speed)),
                    Duration::Timed(5),
                ),
                heading_deg: 0.,
                flight_path_pitch_deg: 0.,
                speed: ScalarSpeed(speed),
                bank: Bank::Unconstrained,
                completion: Completion::Axis(CompletionAxis::Heading),
                steering_point: None,
                mode: CommandMode::Ordinary,
            };
            let limits = SpeedLimits {
                minimum: ScalarSpeed(300.),
                maximum: ScalarSpeed(780.),
                corner: ScalarSpeed(600.),
            };
            let mut adapter = ControlAdapter::new();
            let mut lowest = altitude;
            for _ in 0..120 * 30 {
                let output = adapter
                    .controls(&s, &level_out, &limits, 3., 30., 60., Some(0.), DT)
                    .unwrap();
                s.step(&output.input, |_, _| 0.);
                lowest = lowest.min(s.position[1]);
            }
            assert!(
                !s.crashed,
                "{altitude} ft, {dive} degrees: lowest {lowest:.0} ft"
            );
            assert!(
                lowest > altitude * 0.4,
                "lowest {lowest:.0} ft from {altitude}"
            );
            let path = s.velocity[1].atan2(s.velocity[0].hypot(s.velocity[2]));
            assert!(
                path.to_degrees().abs() < 3.,
                "flight path {}",
                path.to_degrees()
            );
        }
    }
    #[test]
    fn the_legacy_adapter_keeps_the_old_envelope_limits() {
        // Both fitted envelope rules are hybrid only: the legacy compatibility
        // path still divides the limit by the loading and does not thin the lift.
        let mut aircraft = profile();
        for envelope in &mut aircraft.envelopes {
            if envelope.g == 1 {
                envelope.points = vec![[200., 0.], [250., 50000.], [2000., 50000.], [2100., 0.]];
            }
        }
        let limit = |altitude: f64, speed: f64, research: bool| {
            let mut s = State::new(&aircraft, [0., altitude, 0.]).unwrap();
            if research {
                s.enable_research(1).unwrap();
            }
            s.set_payload(3_500.).unwrap();
            s.speed = speed;
            s.velocity = [0., 0., speed];
            s.step(&PilotInput::default(), |_, _| 0.);
            let envelope = s.trace().adapter.unwrap().envelope;
            (envelope.limits_g[1], envelope.load_divisor)
        };
        // Outer band (only the 1 G row holds): legacy stays at 1 / divisor.
        let (legacy, divisor) = limit(10_000., 1_750., false);
        assert!(divisor > 1.);
        assert!((legacy - 1. / divisor).abs() < 1e-12, "{legacy} {divisor}");
        assert!(limit(10_000., 1_750., true).0 >= 1.);
        // Above the ceiling: legacy still gets 1 / divisor, hybrid less.
        let (legacy, divisor) = limit(65_000., 1_000., false);
        assert!((legacy - 1. / divisor).abs() < 1e-12, "{legacy} {divisor}");
        assert!(limit(65_000., 1_000., true).0 < legacy);
    }
    #[test]
    fn the_ceiling_lift_ratio_stays_finite_and_small_above_100000_feet() {
        let at = |altitude: f64| ceiling_lift_ratio(altitude, 60_000.);
        assert_eq!(at(50_000.), 1.);
        let (a, b, c) = (at(70_000.), at(100_000.), at(150_000.));
        assert!(a < 1. && b < a, "{a} {b}");
        assert!(c.is_finite() && c > 0. && c <= b, "{c} {b}");
        assert_eq!(ceiling_lift_ratio(f64::NAN, 60_000.), 1.);
    }
    #[test]
    fn overspeed_has_five_safe_seconds_seeded_rolls_and_a_ten_second_deadline() {
        for research in [false, true] {
            let mut deadlines = 0;
            let mut early = 0;
            for seed in 1..100 {
                let mut s = State::new(&profile(), [0., 10000., 0.]).unwrap();
                if research {
                    s.enable_research(seed).unwrap();
                } else {
                    s.failure_rng =
                        tore_formats::flight_model::clock_rng::NativeRng::seeded(seed).unwrap();
                }
                let mut expected_rng = s
                    .research
                    .as_ref()
                    .map_or(&s.failure_rng, |r| &r.rng)
                    .clone();
                s.speed = 1700. * 1.01;
                let mut expected_loss = 1200;
                for tick in [720, 840, 960, 1080] {
                    if expected_rng.chance(25).unwrap() {
                        expected_loss = tick;
                        break;
                    }
                }
                let mut copy = s.clone();
                for tick in 1..=expected_loss {
                    s.check_overspeed();
                    copy.check_overspeed();
                    assert_eq!(s, copy, "deterministic at {tick}");
                    assert_eq!(s.crashed, tick == expected_loss, "seed={seed}, tick={tick}");
                }
                assert_eq!(
                    s.systems.structure.cause,
                    Some(crate::aircraft_systems::LossCause::Overspeed)
                );
                if expected_loss == 1200 {
                    deadlines += 1;
                } else {
                    early += 1;
                }
            }
            assert!(deadlines > 0 && early > 0);
        }
    }
    #[test]
    fn overspeed_resets_at_the_limit_and_invulnerability_keeps_the_warning() {
        let mut s = State::new(&profile(), [0., 10000., 0.]).unwrap();
        s.enable_research(1).unwrap();
        s.speed = 1700. * 2.;
        for _ in 0..719 {
            s.check_overspeed();
        }
        assert!(!s.crashed);
        s.speed = 1700.;
        s.check_overspeed();
        assert_eq!(s.overspeed_ticks, 0);
        s.speed = 1700. * 2.;
        for _ in 0..600 {
            s.check_overspeed();
        }
        assert!(!s.crashed);
        s.cheats.damage = crate::cheats::Damage::Invulnerable;
        for _ in 0..1800 {
            s.check_overspeed();
        }
        assert!(!s.crashed);
        assert!(s.overspeed_ratio().unwrap() > OVERSPEED_SHAKE_FULL);
    }
    #[test]
    fn nosewheel_authority_is_available_with_centered_pedals_only_on_the_ground() {
        let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
        s.gear = 1.;
        assert_eq!(s.nosewheel_authority(), 0.);
        s.enable_research(1).unwrap();
        s.start_on_runway([0.; 3], 0.).unwrap();
        for (mph, fraction) in [(0., 1.), (10., 1.), (30., 0.5), (50., 0.), (60., 0.)] {
            s.velocity = [mph * 5280. / 3600., 0., 0.];
            s.rudder = 0.;
            assert!((s.nosewheel_authority() - fraction).abs() < 1e-12);
            assert_eq!(s.nosewheel_angle(), 0.);
            s.rudder = -1.;
            assert!((s.nosewheel_angle().to_degrees() + 90. * fraction).abs() < 1e-10);
        }
        s.velocity = [0.; 3];
        s.gear = 0.5;
        assert_eq!(s.nosewheel_authority(), 0.);
    }
    #[test]
    fn nosewheel_schedule_uses_mph_and_has_no_stationary_rotation() {
        for (mph, degrees) in [(0., 90.), (10., 90.), (30., 45.), (50., 0.), (100., 0.)] {
            for sign in [-1., 1.] {
                assert!(
                    (nosewheel_angle(sign, mph * 5280. / 3600.).to_degrees() - sign * degrees)
                        .abs()
                        < 1e-10
                );
            }
        }
        for mph in [0., 5., 10., 30., 50., 60.] {
            let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
            s.enable_research(1).unwrap();
            s.start_on_runway([0.; 3], 0.).unwrap();
            s.velocity = [0., 0., mph * 5280. / 3600.];
            s.speed = s.velocity[2];
            s.rudder = 1.;
            s.step_surface(
                &PilotInput {
                    yaw: 1.,
                    ..Default::default()
                },
                |_, _| crate::research::Surface::runway(0.),
            );
            let yaw = s
                .trace()
                .adapter
                .as_ref()
                .unwrap()
                .rotation
                .ground_steering_yaw;
            assert_eq!(yaw > 0., mph > 0. && mph < 50., "{mph} mph: {yaw}");
        }
    }
    #[test]
    fn rudder_turns_the_flight_path_and_banks_without_engine_thrust() {
        for research in [false, true] {
            for sign in [-1., 1.] {
                let mut s = State::new(&profile(), [0., 10000., 0.]).unwrap();
                if research {
                    s.enable_research(1).unwrap();
                }
                s.yaw = 0.;
                s.velocity = [0., 0., s.speed];
                s.engine = false;
                s.throttle = 0.;
                for _ in 0..360 {
                    s.step(
                        &PilotInput {
                            yaw: sign,
                            ..Default::default()
                        },
                        |_, _| 0.,
                    );
                }
                assert!(
                    s.velocity[0] * sign > 10.,
                    "path did not follow rudder: {:?}",
                    s.velocity
                );
                assert!(s.bank * sign > 0.01, "no roll coupling: {}", s.bank);
                assert!(!s.crashed);
            }
        }
    }
    #[test]
    fn stall_speed_scales_with_the_square_root_of_the_weight() {
        // The reference weight is the empty weight times the aircraft's fitted
        // fraction: bare, the polygon's edge is scaled by 1 / sqrt(fraction).
        let mut bare = State::new(&profile(), [0., 1024., 0.]).unwrap();
        bare.enable_research(1).unwrap();
        bare.fuel = 0.;
        bare.payload_lbs = 0.;
        bare.update_stall_scale();
        let fraction = bare.model().stall_reference_fraction();
        assert!(
            fraction != 1.,
            "the fixture would not tell the fraction apart"
        );
        let base = 1. / fraction.sqrt();
        assert!((bare.stall_scale() - base).abs() < 1e-12);
        let raw = |s: &State, g: i32| {
            s.retail_envelopes()
                .iter()
                .find(|e| e.g == g)
                .unwrap()
                .speeds(1024.)
                .unwrap()
        };
        let edge = raw(&bare, 1).0;
        assert!((bare.clean_stall_speed().unwrap() - edge * base).abs() < 1e-9);
        // Heavier means faster, as the square root of the weight; burning fuel
        // brings it back down and jettisoned stores take it down too.
        let empty = bare.model().configuration().mass.empty_lbs;
        let mut heavy = bare.clone();
        heavy.fuel = empty * 0.5;
        heavy.payload_lbs = empty * 0.25;
        heavy.update_stall_scale();
        let scale = heavy.stall_scale();
        assert!((scale - (1.75 / fraction).sqrt()).abs() < 1e-12, "{scale}");
        assert!((heavy.clean_stall_speed().unwrap() - edge * scale).abs() < 1e-9);
        let mut burned = heavy.clone();
        burned.fuel = empty * 0.1;
        burned.update_stall_scale();
        assert!(burned.stall_scale() < scale && burned.stall_scale() > base);
        let mut dropped = heavy.clone();
        dropped.payload_lbs = 0.;
        dropped.update_stall_scale();
        assert!(dropped.stall_scale() < scale);
        // A tiny change in weight leaves the polygons alone (a quarter percent).
        let mut nudged = heavy.clone();
        nudged.fuel -= 1.;
        nudged.update_stall_scale();
        assert_eq!(nudged.stall_scale(), scale);
        // The low rows scale, fading out by the 4 G row; the fast edge (top
        // speed) never does.
        for e in &heavy.model().configuration().aerodynamics.envelopes {
            let (raw_low, raw_high) = raw(&heavy, e.g);
            if let Some((low, high)) = e.speeds(1024.) {
                let row = row_scale(e.g, 6, scale);
                assert!(low >= raw_low && low <= (raw_low * row).min(raw_high) + 1e-9);
                assert!((high - raw_high).abs() < 1e-9);
                if e.g.abs() >= STALL_SCALE_FADE_G {
                    assert_eq!(low, raw_low, "row {} is the imported one", e.g);
                }
            }
        }
        // The legacy adapter is unchanged.
        let mut legacy = State::new(&profile(), [0., 1024., 0.]).unwrap();
        legacy.fuel = empty;
        legacy.update_stall_scale();
        assert_eq!(legacy.stall_scale(), 1.);
        // Finite for any input.
        assert_eq!(stall_scale_for(f64::NAN, 100.), 1.);
        assert_eq!(stall_scale_for(0., 100.), 0.5);
        assert_eq!(stall_scale_for(100., 0.), 1.);
        assert_eq!(stall_scale_for(100., 100.), 1.);
    }
    #[test]
    fn the_weight_scale_fades_out_by_the_fourth_g_row() {
        assert_eq!(row_scale(1, 9, 1.4), 1.4);
        assert_eq!(row_scale(2, 9, 1.4), 1.4);
        assert_eq!(row_scale(-2, 9, 1.4), 1.4);
        assert!((row_scale(3, 9, 1.4) - 1.2).abs() < 1e-12);
        assert_eq!(row_scale(4, 9, 1.4), 1.);
        assert_eq!(row_scale(-4, 9, 1.4), 1.);
        assert_eq!(row_scale(9, 9, 1.4), 1.);
        // Few rows: the fade ends at the top one.
        assert_eq!(row_scale(3, 3, 1.4), 1.);
        assert_eq!(row_scale(1, 1, 1.4), 1.4);
    }
    #[test]
    fn a_fuelled_aircraft_keeps_its_combat_speed_g_and_only_loses_it_slow() {
        // Rows whose slow edge grows with the square root of the G, as the
        // imported ones do: 200 sqrt(g) ft/s at sea level, up to 6 G.
        let rows = || {
            let mut a = profile();
            for e in &mut a.envelopes {
                let root = f64::from(e.g.abs().max(1)).sqrt();
                e.points[0][0] = 200. * root;
                e.points[1][0] = 250. * root;
            }
            a
        };
        // The G rows a full back stick can use at `speed`, fuelled and bare.
        let rows_at = |fuelled: bool, speed: f64| {
            let mut s = State::new(&rows(), [0., 5_000., 0.]).unwrap();
            s.enable_research(1).unwrap();
            let empty = s.model().configuration().mass.empty_lbs;
            s.fuel = if fuelled { empty * 0.8 } else { 0. };
            s.payload_lbs = 0.;
            s.update_stall_scale();
            s.speed = speed;
            s.velocity = [0., 0., speed];
            s.step(
                &PilotInput {
                    pitch: 1.,
                    ..Default::default()
                },
                |_, _| 0.,
            );
            let e = s.trace().adapter.as_ref().unwrap().envelope;
            (e.envelope_g[1], e.stall_scale)
        };
        let raw = State::new(&rows(), [0., 5_000., 0.]).unwrap();
        let low = |g: i32| {
            raw.retail_envelopes()
                .iter()
                .find(|e| e.g == g)
                .unwrap()
                .speeds(5_000.)
                .unwrap()
                .0
        };
        // At and above the top row's own speed every row is there, as imported
        // (the weight enters only through the loaded-elevator divisor).
        let (heavy, scale) = rows_at(true, low(6) * 1.02);
        assert!(scale > 1.15);
        assert_eq!(heavy, 6.);
        assert_eq!(heavy, rows_at(false, low(6) * 1.02).0);
        // In the middle the 4 G row and above are the imported ones too.
        assert_eq!(rows_at(true, low(4) * 1.02).0, 4.);
        // Slow, the weight costs G: just over the 2 G edge it is short of 2 G.
        let slow = low(2) * 1.05;
        assert_eq!(rows_at(false, slow).0, 2.);
        assert_eq!(rows_at(true, slow).0, 1.);
    }
    #[test]
    fn scaling_an_envelope_moves_only_its_slow_side() {
        let e = tore_formats::aircraft::Envelope {
            g: 1,
            points: vec![
                [200., 0.],
                [235., 13_000.],
                [870., 60_000.],
                [1_302., 60_000.],
                [1_632., 51_000.],
                [1_190., 0.],
            ],
        };
        let scaled = scale_left_edge(&e, 1.3);
        assert_eq!(scaled.points[0], [260., 0.]);
        assert_eq!(scaled.points[1][0], 235. * 1.3);
        assert_eq!(scaled.points[2][0], 870. * 1.3);
        assert_eq!(scaled.points[3..], e.points[3..]);
        // A huge scale cannot push the ceiling past the fast side.
        let capped = scale_left_edge(&e, 10.);
        assert!(capped.points[2][0] <= 1_302.);
        assert!(capped.points[0][0] <= 1_190.);
        assert_eq!(scale_left_edge(&e, 1.), e);
    }
    #[test]
    fn the_flap_factor_and_the_ramp_use_the_scaled_stall_speed() {
        let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
        s.enable_research(1).unwrap();
        s.fuel = s.model().configuration().mass.empty_lbs;
        s.flaps = 1.;
        s.speed = 300.;
        s.velocity = [0., 0., 300.];
        s.command(PilotCommand::Set(Switch::Flaps, true));
        s.step(&PilotInput::default(), |_, _| 0.);
        let e = s.trace().adapter.as_ref().unwrap().envelope;
        assert!((e.stall_scale - s.stall_scale()).abs() < 1e-9);
        // Twice the empty weight over the fitted reference: sqrt(2 / 1.33).
        assert!(e.stall_scale > 1.2);
        assert!(e.flaps > 0.);
        assert!((e.stall_fps - e.clean_stall_fps * (1. - 0.25 * e.flaps)).abs() < 1e-9);
        let raw = s
            .retail_envelopes()
            .iter()
            .find(|x| x.g == 1)
            .unwrap()
            .speeds(5000.)
            .unwrap()
            .0;
        assert!((e.clean_stall_fps - raw * e.stall_scale).abs() < 1e-6);
        // The heavier the aircraft, the higher the speed that holds 1 G.
        let mut light = s.clone();
        light.fuel = 0.;
        light.update_stall_scale();
        assert!(s.minimum_level_speed(5000., 1.) > light.minimum_level_speed(5000., 1.));
    }
    #[test]
    fn an_invulnerable_player_is_not_lost_to_overspeed_but_still_feels_it() {
        let mut s = State::new(&profile(), [0., 10_000., 0.]).unwrap();
        s.enable_research(1).unwrap();
        s.cheats.damage = crate::cheats::Damage::Invulnerable;
        s.speed = 1_700. * 1.6;
        s.velocity = [0., 0., s.speed];
        s.step(&PilotInput::default(), |_, _| 0.);
        assert!(!s.crashed && s.systems.structure.cause.is_none());
        assert!(s.overspeed_ratio().unwrap() > OVERSPEED_SHAKE_FULL);
        assert!(crate::g_effects::overspeed_shake(s.overspeed_ratio().unwrap(), 1.3) != [0.; 2]);
        // Out of bounds stays fatal with Invulnerable on.
        s.systems
            .destroy(crate::aircraft_systems::LossCause::OutOfBounds);
        assert!(s.systems.fatal());
    }
    #[test]
    fn normal_flight_stays_under_the_overspeed_limits() {
        // Level flight at full power settles near the top speed, far from 1.5.
        let mut s = State::new(&profile(), [0., 10_000., 0.]).unwrap();
        s.enable_research(1).unwrap();
        s.throttle = 1.;
        s.burner = true;
        let mut peak = 0.0_f64;
        for _ in 0..120 * 120 {
            s.step(&PilotInput::default(), |_, _| 0.);
            peak = peak.max(s.overspeed_ratio().unwrap_or(0.));
        }
        assert!(!s.crashed && peak < 1.1, "{peak}");
        assert!(s.overspeed_ratio().is_some());
        let mut high = State::new(&profile(), [0., 60_000., 0.]).unwrap();
        high.step(&PilotInput::default(), |_, _| 0.);
        assert_eq!(high.overspeed_ratio(), None);
    }
    /// With weight on the wheels the gear key does nothing but give the
    /// ground-sensor message, on each press, for a Set and a Toggle alike.
    #[test]
    fn the_ground_sensor_keeps_the_gear_down_with_weight_on_the_wheels() {
        let mut s = State::new(&profile(), [0., 0., 0.]).unwrap();
        s.enable_research(1).unwrap();
        s.start_on_runway([0., 0., 0.], 0.).unwrap();
        s.brake_out = false;
        s.brake = 0.;
        s.throttle = 0.;
        s.speed = 135.; // about 80 knots, too slow to fly
        s.velocity = [0., 0., 135.];
        let surface = |_, _| crate::research::Surface::runway(0.);
        let mut presses = 0;
        for tick in 0..120 * 12 {
            let commands = match tick {
                0 | 240 => {
                    presses += 1;
                    vec![PilotCommand::Set(Switch::Gear, false)]
                }
                120 | 360 => {
                    presses += 1;
                    vec![PilotCommand::Toggle(Switch::Gear)]
                }
                _ => vec![],
            };
            s.step_surface(
                &PilotInput {
                    commands,
                    ..Default::default()
                },
                surface,
            );
            assert!(s.gear_down && s.gear == 1., "tick {tick}");
        }
        assert!(s.weight_on_wheels() && !s.crashed);
        assert_eq!(presses, 4);
        let refusals = s
            .systems
            .messages
            .iter()
            .filter(|m| m.as_str() == GROUND_SENSOR_MESSAGE)
            .count();
        assert_eq!(refusals, presses, "{:?}", s.systems.messages);
        assert_eq!(
            GROUND_SENSOR_MESSAGE,
            "Ground sensor preventing gear retraction"
        );
        // Nothing else was said during the roll.
        assert_eq!(s.systems.messages.len(), presses);
        // Gear down and already-down requests are not refused.
        s.systems.messages.clear();
        s.command(PilotCommand::Set(Switch::Gear, true));
        s.command(PilotCommand::Toggle(Switch::Flaps));
        assert!(s.systems.messages.is_empty());
    }
    /// The key works as before once the main wheels leave the ground: refused
    /// through the takeoff roll, accepted in the air.
    #[test]
    fn the_gear_key_works_again_once_the_wheels_leave_the_ground() {
        let mut s = State::new(&profile(), [0., 0., 0.]).unwrap();
        s.enable_research(1).unwrap();
        s.start_on_runway([0., 0., 0.], 0.).unwrap();
        s.brake_out = false;
        s.brake = 0.;
        s.throttle = 1.;
        s.burner = true;
        let surface = |_, _| crate::research::Surface::runway(0.);
        let mut refused = 0;
        let mut liftoff = None;
        for tick in 0..120 * 60 {
            let on_wheels = s.weight_on_wheels();
            let pull = s.speed > 180.;
            let mut input = PilotInput {
                pitch: if pull { 1. } else { 0. },
                ..Default::default()
            };
            if tick % 60 == 0 {
                input.commands = vec![PilotCommand::Set(Switch::Gear, false)];
            }
            s.step_surface(&input, surface);
            if tick % 60 == 0 && on_wheels {
                assert!(
                    s.gear_down,
                    "tick {tick}: gear raised with weight on wheels"
                );
                refused += 1;
            }
            if !s.weight_on_wheels() && liftoff.is_none() {
                liftoff = Some(tick);
            }
            if liftoff.is_some_and(|t| tick > t + 240) {
                break;
            }
        }
        assert!(refused > 0 && liftoff.is_some(), "{refused} {liftoff:?}");
        assert!(!s.gear_down && s.gear < 1., "gear {}", s.gear);
        assert!(!s.crashed);
    }
    /// The legacy adapter has no ground contact, so nothing holds its gear.
    #[test]
    fn the_legacy_adapter_has_no_ground_sensor() {
        let mut s = State::new(&profile(), [0., 0., 0.]).unwrap();
        assert!(s.research.is_none() && !s.weight_on_wheels());
        s.gear_down = true;
        s.command(PilotCommand::Set(Switch::Gear, false));
        assert!(!s.gear_down && s.systems.messages.is_empty());
    }
    #[test]
    fn retracting_the_gear_in_the_air_is_normal() {
        let mut s = State::new(&profile(), [0., 2_000., 0.]).unwrap();
        s.enable_research(1).unwrap();
        s.gear_down = true;
        s.gear = 1.;
        s.command(PilotCommand::Set(Switch::Gear, false));
        for _ in 0..120 * 5 {
            s.step(&PilotInput::default(), |_, _| 0.);
        }
        assert_eq!(s.gear, 0.);
        assert!(
            !s.crashed
                && s.systems
                    .messages
                    .iter()
                    .all(|m| m != GROUND_SENSOR_MESSAGE)
        );
    }
    #[test]
    fn direct_ground_crash_finishes_in_the_same_tick() {
        let mut s = State::new(&profile(), [0., 1., 0.]).unwrap();
        s.velocity = [0., -100., 0.];
        s.step(&PilotInput::default(), |_, _| 0.);
        assert!(s.crashed && s.ground_impact() && s.systems.pilot.dead);
        assert_eq!(s.damage_fraction, 1.);
    }
    #[test]
    fn destroyed_ownship_tumbles_with_surviving_engine_thrust_and_ignores_controls() {
        let mut s = State::new(&profile(), [0., 10000., 0.]).unwrap();
        s.systems = crate::aircraft_systems::Systems::new(2, [0.; 9]);
        s.systems.hit(9, s.throttle);
        let before = s.clone();
        s.crashed = true;
        let mut replica = s.clone();
        s.command(PilotCommand::Throttle(0.));
        s.command(PilotCommand::Set(Switch::Engine, false));
        assert_eq!(s, replica, "direct UI commands cannot control a wreck");
        for _ in 0..119 {
            s.step(
                &PilotInput {
                    pitch: 1.,
                    roll: 1.,
                    throttle: Some(0.),
                    ..Default::default()
                },
                |_, _| 0.,
            );
            replica.step(&PilotInput::default(), |_, _| 0.);
        }
        assert_eq!(s, replica);
        assert_ne!(s.position, before.position);
        assert_ne!(
            [s.yaw, s.pitch, s.bank],
            [before.yaw, before.pitch, before.bank]
        );
        let wreck = s.wreck.as_ref().unwrap();
        assert_eq!(wreck.polls, 0);
        assert_eq!(wreck.power.acceleration[0], 0.);
        assert!(wreck.power.acceleration[1] > 0.);
        assert!(s.engine);
        assert!(s.fuel < before.fuel);
        let mut dead_engines = before;
        dead_engines.systems.hit(10, dead_engines.throttle);
        dead_engines.crashed = true;
        dead_engines.step(&PilotInput::default(), |_, _| 0.);
        assert_eq!(dead_engines.wreck.as_ref().unwrap().power.total(), 0.);
    }
    #[test]
    fn torn_wing_changes_motion_without_fabricating_aileron_movement() {
        let mut healthy = State::new(&profile(), [0., 15000., 0.]).unwrap();
        let mut torn = healthy.clone();
        torn.damage_regions[3] = 0.75;
        for _ in 0..120 {
            healthy.step(&PilotInput::default(), |_, _| 0.);
            torn.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!(torn.bank < healthy.bank - 0.01);
        assert!(torn.g < healthy.g);
        assert_eq!(torn.aileron, healthy.aileron);
        assert!(torn.speed < healthy.speed);
        assert!(!torn.crashed);
    }
    #[test]
    fn damage_controls_devices_thrust_and_autopilot_affect_flight() {
        let aircraft = profile();
        let mut healthy = State::new(&aircraft, [0., 15000., 0.]).unwrap();
        let mut damaged = healthy.clone();
        damaged.systems.hit(5, 0.7);
        damaged.systems.hit(19, 0.7);
        damaged.systems.hit(16, 0.7);
        damaged.command(PilotCommand::Toggle(Switch::Autopilot));
        assert_eq!(damaged.autopilot.mode(), crate::autopilot::Mode::Off);
        let input = PilotInput {
            pitch: 0.5,
            commands: vec![PilotCommand::Set(Switch::Gear, true)],
            ..Default::default()
        };
        for _ in 0..120 {
            healthy.step(&input, |_, _| 0.);
            damaged.step(&input, |_, _| 0.);
        }
        assert_eq!(damaged.gear, 0.);
        assert!(healthy.gear > 0.);
        assert!(damaged.elevator < healthy.elevator * 0.6);
        assert!(damaged.g < healthy.g);
        let mut engine_only = State::new(&aircraft, [0., 15000., 0.]).unwrap();
        let mut intact = engine_only.clone();
        engine_only.systems.hit(9, 0.7);
        for _ in 0..120 {
            engine_only.step(&PilotInput::default(), |_, _| 0.);
            intact.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!(engine_only.speed < intact.speed);
        assert!(!engine_only.engine);
        engine_only.command(PilotCommand::Set(Switch::Engine, true));
        assert!(!engine_only.engine);
    }
    #[test]
    fn fuel_cheat_stops_burn_and_weight_cheat_keeps_only_external_fuel() {
        let mut normal = State::new(&profile(), [0., 15000., 0.]).unwrap();
        normal.payload_lbs = 3000.;
        let mut cheat = normal.clone();
        cheat.cheats.unlimited_fuel = true;
        cheat.cheats.ignore_weapon_weights = true;
        let fuel = cheat.fuel;
        let input = PilotInput {
            throttle: Some(1.),
            ..Default::default()
        };
        for _ in 0..240 {
            normal.step(&input, |_, _| 0.);
            cheat.step(&input, |_, _| 0.);
        }
        assert_eq!(cheat.fuel, fuel);
        assert!(normal.fuel < fuel);
        assert_eq!(cheat.carried_lbs(), cheat.systems.external_lbs());
        assert_eq!(normal.carried_lbs(), normal.payload_lbs);
        assert!(cheat.speed > normal.speed, "lighter and cleaner");
    }
    #[test]
    fn a_flak_share_halves_the_knock_and_the_push() {
        // John, 2026-10-14: flak pushes half as hard; the clamp's floor (0.5)
        // applies before the share, so a weak flak burst is halved too.
        let calm = State::new(&profile(), [0., 15000., 0.]).unwrap();
        let blast = [
            calm.position[0] + 60.,
            calm.position[1] - 60.,
            calm.position[2],
        ];
        for strength in [0.1, 1., 3.] {
            let (mut whole, mut half) = (calm.clone(), calm.clone());
            whole.jolt_from(blast, strength);
            half.jolt_scaled(blast, strength, 0.5);
            for i in 0..3 {
                assert!((half.jolt[i] - whole.jolt[i] * 0.5).abs() < 1e-12);
                let push = |s: &State| s.velocity[i] - calm.velocity[i];
                assert!((push(&half) - push(&whole) * 0.5).abs() < 1e-9);
            }
        }
    }
    #[test]
    fn a_blast_knocks_the_aircraft_away_and_fades() {
        let calm = State::new(&profile(), [0., 15000., 0.]).unwrap();
        let basis = Basis::new(calm.yaw, calm.pitch, calm.bank);
        // Burst below and to the right of the aircraft.
        let blast =
            std::array::from_fn(|i| calm.position[i] + basis.right[i] * 40. - basis.up[i] * 40.);
        let mut hit = calm.clone();
        hit.jolt_from(blast, 1.);
        assert!(hit.jolt[0] < 0., "rolls away from a right-side burst");
        assert!(hit.jolt[1] > 0., "pitches away from a burst below");
        let mut calm = calm;
        for _ in 0..12 {
            calm.step(&PilotInput::default(), |_, _| 0.);
            hit.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!(hit.bank < calm.bank - 1f64.to_radians());
        assert!(hit.pitch > calm.pitch);
        for _ in 0..180 {
            hit.step(&PilotInput::default(), |_, _| 0.);
        }
        assert_eq!(hit.jolt, [0.; 3], "gone within 1.5 s");
    }
    #[test]
    fn no_crashes_ricochets_off_the_legacy_floor() {
        let mut s = State::new(&profile(), [0., 20., 0.]).unwrap();
        s.cheats.no_crashes = true;
        s.pitch = -0.2;
        s.velocity = [0., -80., 600.];
        for _ in 0..30 {
            s.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!(!s.crashed);
        assert!(s.position[1] > 0.);
    }
    #[test]
    fn extra_g_commands_nine_g_at_full_stick() {
        let mut normal = State::new(&profile(), [0., 15000., 0.]).unwrap();
        normal.speed = 600. * 1.68781;
        normal.velocity = Basis::new(normal.yaw, 0., 0.)
            .forward
            .map(|v| v * normal.speed);
        normal.payload_lbs = 3000.;
        let mut cheat = normal.clone();
        cheat.cheats.extra_g = true;
        let input = PilotInput {
            pitch: 1.,
            ..Default::default()
        };
        normal.step(&input, |_, _| 0.);
        cheat.step(&input, |_, _| 0.);
        assert!(normal.maneuver.commanded_g < 9.);
        assert!((cheat.maneuver.commanded_g - 9.).abs() < 1e-9);
    }
    #[test]
    fn stuck_throttle_frozen_hydraulics_and_external_fuel_cannot_be_bypassed() {
        let mut s = State::new(&profile(), [0., 15000., 0.]).unwrap();
        s.systems.hit(29, s.throttle);
        s.systems.fluids.hydraulic = 0.;
        s.elevator = 0.2;
        s.aileron = -0.1;
        s.rudder = 0.3;
        s.step(
            &PilotInput {
                throttle: Some(1.),
                throttle_rate: 1.,
                pitch: -1.,
                roll: 1.,
                yaw: -1.,
                ..Default::default()
            },
            |_, _| 0.,
        );
        assert_eq!(s.throttle, 0.7);
        assert_eq!([s.elevator, s.aileron, s.rudder], [0.2, -0.1, 0.3]);
        s.systems =
            crate::aircraft_systems::Systems::new(2, [100., 0., 0., 0., 0., 0., 0., 0., 0.]);
        s.payload_lbs = 120.;
        s.fuel = 0.;
        s.engine = true;
        s.step(&PilotInput::default(), |_, _| 0.);
        assert!(s.engine);
        assert!(s.systems.external_lbs() < 100.);
        assert!((s.payload_lbs - s.systems.external_lbs() - 20.).abs() < 1e-9);
    }
    #[test]
    fn faxx_and_f22n_hook_starts_stowed_deploys_and_reverses_without_enabling_f22() {
        use tore_formats::aircraft::AircraftId;
        let mut a = profile();
        a.id = AircraftId::F22;
        a.name = "F-22".into();
        a.shape = "F22.SH".into();
        let mut donor = State::new(&a, [0., 15000., 0.]).unwrap();
        donor.command(PilotCommand::Toggle(Switch::Hook));
        assert!(!donor.hook_available());
        assert!(!donor.hook_down);
        a.id = AircraftId::F22n;
        a.shape = "F22N.SH".into();
        let mut carrier = State::new(&a, [0., 15000., 0.]).unwrap();
        assert!(carrier.hook_available());
        assert_eq!(carrier.hook, 0.);
        carrier.command(PilotCommand::Toggle(Switch::Hook));
        assert!(carrier.hook_down);
        a.id = AircraftId::Faxx;
        let mut s = State::new(&a, [0., 15000., 0.]).unwrap();
        assert!(s.hook_available());
        assert_eq!(s.hook, 0.);
        assert!(!s.hook_down);
        s.command(PilotCommand::Toggle(Switch::Hook));
        for _ in 0..180 {
            s.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!((s.hook - 0.5).abs() < 1e-9);
        let previous = s.clone();
        s.command(PilotCommand::Toggle(Switch::Hook));
        for _ in 0..90 {
            s.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!((s.hook - 0.25).abs() < 1e-9);
        assert!((s.presented(&previous, 0.5).hook - 0.375).abs() < 1e-9);
        s.command(PilotCommand::Set(Switch::Hook, true));
        for _ in 0..270 {
            s.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!((s.hook - 1.).abs() < 1e-9);
        s.command(PilotCommand::Set(Switch::Hook, false));
        for _ in 0..361 {
            s.step(&PilotInput::default(), |_, _| 0.);
        }
        assert_eq!(s.hook, 0.);
    }
    #[test]
    fn faxx_preserves_donor_response_and_bay_support() {
        use tore_formats::aircraft::AircraftId;
        let mut a = profile();
        a.id = AircraftId::F22n;
        a.name = "F-22".into();
        a.shape = "F22N.SH".into();
        let mut donor = State::new(&a, [0., 15000., 0.]).unwrap();
        a.id = AircraftId::Faxx;
        let mut concept = State::new(&a, [0., 15000., 0.]).unwrap();
        assert!(concept.bay_available());
        let input = PilotInput {
            yaw: 1.,
            ..Default::default()
        };
        for _ in 0..120 {
            donor.step(&input, |_, _| 0.);
            concept.step(&input, |_, _| 0.);
        }
        assert_eq!(concept.position, donor.position);
        assert_eq!(concept.yaw, donor.yaw);
        assert_eq!(concept.rudder, donor.rudder);
    }
    #[test]
    fn bay_travel_reverses_interpolates_and_ignores_unsupported_aircraft() {
        let mut a = profile();
        let mut unsupported = State::new(&a, [0., 15000., 0.]).unwrap();
        unsupported.command(PilotCommand::Toggle(Switch::Bay));
        assert!(!unsupported.bay_open);
        a.id = tore_formats::aircraft::AircraftId::F22;
        a.name = "F-22".into();
        a.shape = "F22.SH".into();
        let mut s = State::new(&a, [0., 15000., 0.]).unwrap();
        s.command(PilotCommand::Toggle(Switch::Bay));
        let previous = s.clone();
        for _ in 0..60 {
            s.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!((s.bay - 0.5).abs() < 1e-9);
        assert!((s.presented(&previous, 0.5).bay - 0.25).abs() < 1e-9);
        s.command(PilotCommand::Toggle(Switch::Bay));
        for _ in 0..30 {
            s.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!((s.bay - 0.25).abs() < 1e-9);
        s.bay_auto_open = true;
        for _ in 0..90 {
            s.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!((s.bay - 1.).abs() < 1e-9);
        s.bay_auto_open = false;
        for _ in 0..120 {
            s.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!(s.bay < 1e-9);
    }
    #[test]
    fn every_aircraft_with_reviewed_bays_has_bay_travel() {
        use tore_formats::aircraft::AircraftId;
        let mut a = profile();
        a.id = AircraftId::F117;
        a.name = "F-117".into();
        a.shape = "F117.SH".into();
        let mut s = State::new(&a, [0., 15000., 0.]).unwrap();
        assert!(s.bay_available());
        s.command(PilotCommand::Toggle(Switch::Bay));
        assert!(s.bay_open);
        for _ in 0..120 {
            s.step(&PilotInput::default(), |_, _| 0.);
        }
        assert!((s.bay - 1.).abs() < 1e-9);
        // The open-bay signature term reads the same deployed fraction (the
        // RCS page, `docs/radar.md`): 1.5 times with the doors fully open.
        let open = crate::sensors::Configuration {
            bay: s.bay,
            ..crate::sensors::Configuration::CLEAN
        };
        let factor = crate::sensors::SignatureProfile::default().configuration_factor(open);
        assert!((factor - 1.5).abs() < 1e-9);
        // An exact identity with no bay rows has none (the B-2 has had rows
        // since B2-5).
        a.id = AircraftId::Tornado;
        a.name = "Tornado".into();
        a.shape = "TOR.SH".into();
        let s = State::new(&a, [0., 15000., 0.]).unwrap();
        assert!(!s.bay_available());
    }
    fn response_models() -> [crate::models::AircraftModel; 2] {
        use crate::models::{AircraftModel, f18::F18FlightModel, rafale_c::RafaleCFlightModel};
        [
            AircraftModel::F18(F18FlightModel::from_aircraft(&profile()).unwrap()),
            AircraftModel::RafaleC(RafaleCFlightModel::from_aircraft(&profile()).unwrap()),
        ]
    }
    #[test]
    fn achieved_load_and_body_rates_match_applied_motion_in_both_models_and_adapters() {
        for model in response_models() {
            for hybrid in [false, true] {
                for pitch in [-1.57, 0., 1.57, 2.5] {
                    let mut s = State::from_model(model.clone(), [0., 15000., 0.]);
                    if hybrid {
                        s.enable_research(1).unwrap();
                    }
                    s.pitch = pitch;
                    let before = Basis::new(s.yaw, s.pitch, s.bank);
                    let velocity = s.velocity;
                    s.step(
                        &PilotInput {
                            pitch: 1.,
                            roll: 0.7,
                            yaw: -0.6,
                            ..Default::default()
                        },
                        |_, _| 0.,
                    );
                    let after = Basis::new(s.yaw, s.pitch, s.bank);
                    let specific_force = std::array::from_fn(|i| {
                        (s.velocity[i] - velocity[i]) / DT / 32.174 + if i == 1 { 1. } else { 0. }
                    });
                    assert!((dot(specific_force, after.up) - s.g).abs() < 1e-10);
                    assert_eq!(s.maneuver.achieved_g, s.g);
                    assert_eq!(s.maneuver.tick, s.ticks);
                    let [roll, pitch, yaw] = s.maneuver.body_rates_rad_per_second;
                    let reconstructed = before.rotated(std::array::from_fn(|i| {
                        DT * (-roll * before.forward[i] - pitch * before.right[i]
                            + yaw * before.up[i])
                    }));
                    assert!(dot(reconstructed.forward, after.forward) > 1. - 1e-12);
                    assert!(dot(reconstructed.up, after.up) > 1. - 1e-12);
                    assert!((s.maneuver.commanded_g - s.g).abs() > 0.1);
                }
            }
        }
    }
    #[test]
    fn rudder_is_symmetric_releases_and_slip_dissipates_energy() {
        for model in response_models() {
            for hybrid in [false, true] {
                let mut left = State::from_model(model.clone(), [0., 15000., 0.]);
                left.yaw = 0.;
                left.velocity = [0., 0., left.speed];
                if hybrid {
                    left.enable_research(1).unwrap();
                }
                let mut right = left.clone();
                for tick in 0..1200 {
                    let yaw = if tick < 600 { 1. } else { 0. };
                    left.step(
                        &PilotInput {
                            yaw: -yaw,
                            ..Default::default()
                        },
                        |_, _| 0.,
                    );
                    right.step(
                        &PilotInput {
                            yaw,
                            ..Default::default()
                        },
                        |_, _| 0.,
                    );
                    assert!((left.speed - right.speed).abs() < 1e-8);
                    assert!((left.position[0] + right.position[0]).abs() < 1e-8);
                    assert!(
                        (left.maneuver.body_rates_rad_per_second[2]
                            + right.maneuver.body_rates_rad_per_second[2])
                            .abs()
                            < 1e-8
                    );
                }
                assert!(right.rudder.abs() < 1e-12);
                let mut config = model.configuration().clone();
                config.tuning.sideslip_drag = 0.;
                let mut no_drag_model = model.clone();
                no_drag_model.set_configuration(config).unwrap();
                let mut drag = State::from_model(model.clone(), [0., 15000., 0.]);
                let mut no_drag = State::from_model(no_drag_model, drag.position);
                drag.velocity[0] += 100.;
                no_drag.velocity = drag.velocity;
                drag.step(&Default::default(), |_, _| 0.);
                no_drag.step(&Default::default(), |_, _| 0.);
                assert!(drag.speed < no_drag.speed);
            }
        }
    }

    #[test]
    fn disturbance_rotation_completes_loop_without_rotating_velocity() {
        let mut state = State::new(&profile(), [0., 5000., 0.]).unwrap();
        state.yaw = 0.;
        state.pitch = 0.;
        state.bank = 0.;
        let velocity = state.velocity;
        let d = crate::turbulence::Disturbance {
            pitch: std::f64::consts::TAU / (240. * DT),
            ..Default::default()
        };
        let mut inverted = false;
        for _ in 0..240 {
            state.apply_turbulence(d);
            inverted |= Basis::new(state.yaw, state.pitch, state.bank).up[1] < -0.99;
            assert_eq!(state.velocity, velocity);
        }
        assert!(inverted);
        assert!(Basis::new(state.yaw, state.pitch, state.bank).forward[2] > 0.999999);
    }

    #[test]
    fn both_adapters_advect_once_and_air_data_remains_air_relative() {
        for hybrid in [false, true] {
            let mut calm = State::new(&profile(), [0., 5000., 0.]).unwrap();
            if hybrid {
                calm.enable_research(1).unwrap();
            }
            let mut windy = calm.clone();
            windy.velocity[0] += 40.;
            let mut surface = crate::research::Surface::terrain(0.);
            surface.wind = [40., 0., 0.];
            for _ in 0..1200 {
                calm.step_surface(&Default::default(), |_, _| {
                    crate::research::Surface::terrain(0.)
                });
                windy.step_surface(&Default::default(), |_, _| surface);
            }
            assert!((windy.position[0] - calm.position[0] - 400.).abs() < 1e-7);
            let reading = crate::telemetry::AirData::sample(
                &windy,
                crate::telemetry::EnvironmentReading {
                    terrain_msl_ft: 0.,
                    wind_world_fps: surface.wind,
                    atmosphere: crate::telemetry::Atmosphere::standard(windy.position[1]).unwrap(),
                },
            )
            .unwrap();
            assert!((reading.true_airspeed_knots * 1.6878098571 - calm.speed).abs() < 1e-7);
            assert!(reading.indicated_airspeed_knots.is_none());
        }
    }

    #[test]
    fn presentation_wraps_angles_without_changing_simulation() {
        let a = super::integration_tests::profile();
        let mut previous = State::new(&a, [0.; 3]).unwrap();
        previous.yaw = 359f64.to_radians();
        previous.bank = 179f64.to_radians();
        let mut current = previous.clone();
        current.yaw = 1f64.to_radians();
        current.bank = -179f64.to_radians();
        current.position[0] = 10.;
        current.gear_down = true;
        let before = current.clone();
        let rendered = current.presented(&previous, 0.5);
        assert!((rendered.yaw.sin()).abs() < 1e-9);
        assert!((rendered.bank.abs() - std::f64::consts::PI).abs() < 1e-9);
        assert_eq!(rendered.position[0], 5.);
        assert!(rendered.gear_down);
        assert_eq!(current, before);
        current.crashed = true;
        assert_eq!(current.presented(&previous, 0.), current);
    }
    #[test]
    fn fixed_clock_independent_of_render_rate() {
        for hz in [24, 30, 60, 144] {
            let mut c = Clock { remainder: 0. };
            let n: usize = (0..hz * 10).map(|_| c.steps(1. / hz as f64)).sum();
            assert_eq!(n, 1200);
        }
    }
}
#[cfg(test)]
pub(crate) mod integration_tests {
    use super::*;
    use std::collections::BTreeMap;
    use tore_formats::aircraft::{Envelope, Token};
    fn base_profile() -> Aircraft {
        let fields = [
            ("weight", 10000),
            ("internalFuel", 1000),
            ("thrust", 8000),
            ("aftThrust", 12000),
            ("fuelConsumption", 2),
            ("aftFuelConsumption", 10),
            ("maxTakeoffWeight", 15000),
            ("gearDrag", 23),
            ("flapsDrag", 70),
            ("flapsLift", 51),
            ("airBrakesDrag", 256),
            ("loadedElevator", 40),
            ("loadedDrag", 0),
            ("_gpullDrag", 0),
        ]
        .into_iter()
        .map(|(k, v)| {
            (
                k.into(),
                Token {
                    kind: "dword".into(),
                    value: v.to_string(),
                    scaled: false,
                },
            )
        })
        .collect();
        Aircraft {
            id: tore_formats::aircraft::AircraftId::F18,
            name: "Synthetic".into(),
            shape: "TEST.SH".into(),
            fields,
            object: BTreeMap::new(),
            hardpoints: vec![],
            sounds: BTreeMap::new(),
            ai_script: None,
            envelopes: (-2..=6)
                .map(|g| Envelope {
                    g,
                    points: vec![[200., 0.], [250., 50000.], [1300., 50000.], [1800., 0.]],
                })
                .collect(),
        }
    }
    pub(crate) fn profile() -> Aircraft {
        let mut a = base_profile();
        for prefix in ["_brv.x", "puffRot.x", "puffRot.y", "puffRot.z"] {
            for (suffix, value) in [("min", -90), ("max", 90), ("acc", 200), ("dacc", 400)] {
                a.fields.insert(
                    format!("{prefix}.{suffix}"),
                    Token {
                        kind: "word".into(),
                        value: value.to_string(),
                        scaled: false,
                    },
                );
            }
        }

        for key in [
            "turbulencePercent",
            "rudderDrag",
            "bayDrag",
            "wheelBrakesDrag",
            "stallWarningDelay",
            "stallDelay",
            "stallSeverity",
            "stallPitchDown",
            "spinEntry",
            "spinExit",
            "spinYawLow",
            "spinYawHigh",
            "spinAOALow",
            "spinAOAHigh",
            "spinBankLow",
            "spinBankHigh",
            "crashSpeedForward",
            "crashSpeedSide",
            "crashSpeedVertical",
            "crashPitch",
            "crashRoll",
            "flags",
        ] {
            a.fields.insert(
                key.into(),
                Token {
                    kind: "word".into(),
                    value: "0".into(),
                    scaled: false,
                },
            );
        }
        for key in ["gearDrag", "flapsDrag", "airBrakesDrag"] {
            a.fields.get_mut(key).unwrap().kind = "word".into();
        }
        for axis in ["x", "y", "z"] {
            for suffix in ["min", "max", "acc", "dacc"] {
                a.fields.insert(
                    format!("_bv.{axis}.{suffix}"),
                    Token {
                        kind: "word".into(),
                        value: if suffix == "min" { "-100" } else { "100" }.into(),
                        scaled: false,
                    },
                );
            }
        }
        for (key, value) in [
            ("_brv.x.max", 100),
            ("crashSpeedForward", 330),
            ("crashSpeedSide", 50),
            ("crashSpeedVertical", 30),
            ("crashPitch", 25),
            ("crashRoll", 10),
            ("spinExit", -2),
        ] {
            a.fields.insert(
                key.into(),
                Token {
                    kind: "word".into(),
                    value: value.to_string(),
                    scaled: false,
                },
            );
        }
        a
    }
    #[test]
    fn stall_alert_tracks_adapter_state_and_suppresses_ground_and_crash() {
        use tore_formats::flight_model::departure::DepartureMode::*;
        let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
        s.speed = 1.;
        assert_eq!(s.stall_alert(0.), Some(Warning));
        assert_eq!(s.stall_alert(5000.), None);
        s.enable_research(1).unwrap();
        assert_eq!(s.stall_alert(0.), None);
        for mode in [Warning, ExtendedWarning, Stalled, Spinning] {
            s.research.as_mut().unwrap().departure.mode = mode;
            assert_eq!(s.stall_alert(0.), Some(mode));
        }
        s.research.as_mut().unwrap().on_ground = true;
        assert_eq!(s.stall_alert(0.), None);
        s.research.as_mut().unwrap().on_ground = false;
        s.crashed = true;
        assert_eq!(s.stall_alert(0.), None);
    }
    #[test]
    fn a4_hybrid_roll_is_fast_proportional_and_preserves_legacy_cap() {
        use tore_formats::aircraft::{AircraftId, Token};
        let mut a = profile();
        a.id = AircraftId::A4E;
        a.name = "A-4E".into();
        a.shape = "A4.SH".into();
        for (suffix, value) in [("min", -180), ("max", 180), ("acc", 214), ("dacc", 427)] {
            a.fields.insert(
                format!("_brv.x.{suffix}"),
                Token {
                    kind: "word".into(),
                    value: value.to_string(),
                    scaled: false,
                },
            );
        }
        for hybrid in [false, true] {
            for command in [-1_f64, -0.25, 0.25, 1.] {
                let mut s = State::new(&a, [0., 15000., 0.]).unwrap();
                if hybrid {
                    s.enable_research(1).unwrap();
                }
                s.speed = 800.;
                s.velocity = Basis::new(s.yaw, s.pitch, s.bank)
                    .forward
                    .map(|v| v * s.speed);
                let mut replay = s.clone();
                let input = PilotInput {
                    roll: command,
                    ..Default::default()
                };
                for _ in 0..120 {
                    s.step(&input, |_, _| 0.);
                    replay.step(&input, |_, _| 0.);
                }
                assert_eq!(s, replay);
                let peak = if hybrid { 648. } else { 180. };
                assert!((s.roll_rate.to_degrees() - peak * command).abs() < 1e-8);
                for _ in 0..60 {
                    s.step(&PilotInput::default(), |_, _| 0.);
                }
                assert_eq!(s.roll_rate, 0.);
            }
        }
    }

    #[test]
    fn forward_stick_moves_the_nose_immediately_and_proportionally_in_spin() {
        use tore_formats::{aircraft::Token, flight_model::departure::DepartureMode};
        let mut a = profile();
        a.fields.insert(
            "spinYawHigh".into(),
            Token {
                kind: "word".into(),
                value: "180".into(),
                scaled: false,
            },
        );
        for direction in [-1., 1.] {
            let mut nose_rates = Vec::new();
            for pitch in [0., -0.001, -0.1, -0.5, -1.] {
                let mut s = State::new(&a, [0., 15000., 0.]).unwrap();
                s.enable_research(1).unwrap();
                s.pitch = 0.;
                s.yaw = 0.;
                s.bank = 0.;
                s.speed = 600.;
                s.velocity = Basis::new(0., 0., 0.).forward.map(|v| v * s.speed);
                let r = s.research.as_mut().unwrap();
                r.spinning = direction as i8;
                r.spin_rate = direction * std::f64::consts::PI;
                r.departure.mode = DepartureMode::Spinning;
                s.step(
                    &PilotInput {
                        pitch,
                        ..Default::default()
                    },
                    |_, _| 0.,
                );
                assert_eq!(
                    s.research.as_ref().unwrap().departure.mode,
                    DepartureMode::Spinning
                );
                nose_rates.push(s.maneuver.body_rates_rad_per_second[1]);
            }
            assert!(nose_rates.windows(2).all(|p| p[1] < p[0]));
            assert!((nose_rates[4] - nose_rates[0]).abs() > 0.5_f64.to_radians());
        }
    }

    #[test]
    fn added_aircraft_powered_controls_are_deterministic_and_separate_from_lift() {
        use tore_formats::aircraft::{AircraftId, Token};
        for (id, name, shape, max, acc, dec) in [
            (AircraftId::F14, "F-14", "F14.SH", 225, 286, 571),
            (AircraftId::A4E, "A-4E", "A4.SH", 180, 214, 427),
            (AircraftId::X31, "X-31", "F31.SH", 345, 498, 996),
        ] {
            let mut a = profile();
            a.id = id;
            a.name = name.into();
            a.shape = shape.into();
            for prefix in ["_brv.x", "puffRot.x", "puffRot.y", "puffRot.z"] {
                let bound = if prefix == "_brv.x" { max } else { 90 };
                for (suffix, value) in
                    [("min", -bound), ("max", bound), ("acc", acc), ("dacc", dec)]
                {
                    a.fields.insert(
                        format!("{prefix}.{suffix}"),
                        Token {
                            kind: "word".into(),
                            value: value.to_string(),
                            scaled: false,
                        },
                    );
                }
            }
            for researched in [false, true] {
                let mut s = State::new(&a, [0., 15000., 0.]).unwrap();
                if researched {
                    s.enable_research(1).unwrap();
                }
                s.speed = 110.;
                s.velocity = Basis::new(s.yaw, s.pitch, s.bank)
                    .forward
                    .map(|v| v * s.speed);
                s.throttle = 0.5;
                let input = PilotInput {
                    roll: 1.,
                    pitch: 1.,
                    yaw: 1.,
                    ..Default::default()
                };
                let mut replay = s.clone();
                s.step(&input, |_, _| 0.);
                replay.step(&input, |_, _| 0.);
                assert_eq!(s, replay);
                for rate in s.auxiliary_rates {
                    assert!((rate.to_degrees() - f64::from(acc) * 0.5 * DT).abs() < 1e-9);
                }
                assert!(s.maneuver.body_rates_rad_per_second[0] > s.roll_rate);
                let rendered = s.presented(&replay, 0.5);
                assert_eq!(rendered.auxiliary_rates, s.auxiliary_rates);
                s.fuel = 0.;
                s.step(&input, |_, _| 0.);
                assert_eq!(s.auxiliary_rates, [0.; 3]);
            }
        }
    }
    #[test]
    fn telemetry_separates_air_ground_and_altitude_datums() {
        use crate::telemetry::{AirData, Atmosphere, EnvironmentReading};
        let mut s = State::new(&profile(), [0., 10000., 0.]).unwrap();
        s.yaw = 0.;
        s.pitch = 0.;
        s.bank = 0.;
        s.velocity = [0., 10., 600.];
        let mut e = EnvironmentReading {
            terrain_msl_ft: 2500.,
            wind_world_fps: [0., 0., 100.],
            atmosphere: Atmosphere::standard(10000.).unwrap(),
        };
        let d = AirData::sample(&s, e).unwrap();
        assert_eq!(d.altitude_msl_ft, 10000.);
        assert_eq!(d.altitude_asl_ft(), 10000.);
        assert_eq!(d.altitude_agl_ft, 7500.);
        assert_eq!(d.vertical_speed_fpm, 600.);
        assert!(d.ground_speed_knots > d.true_airspeed_knots);
        assert!(d.equivalent_airspeed_knots < d.true_airspeed_knots);
        assert!(d.mach > 0.4 && d.mach < 0.6);
        assert!(d.angle_of_attack_deg.unwrap() < 0.);
        assert_eq!(d.sideslip_deg, Some(0.));
        assert!(d.indicated_airspeed_knots.is_none() && d.indicated_altitude_ft.is_none());
        e.atmosphere = Atmosphere::standard(0.).unwrap();
        let sea = AirData::sample(&s, e).unwrap();
        assert!((sea.equivalent_airspeed_knots - sea.true_airspeed_knots).abs() < 1e-9);
        s.velocity = e.wind_world_fps;
        assert!(
            AirData::sample(&s, e)
                .unwrap()
                .angle_of_attack_deg
                .is_none()
        );
        e.atmosphere.temperature_k = 0.;
        assert!(AirData::sample(&s, e).is_err());
        assert!(Atmosphere::standard(f64::NAN).is_err());
    }
    #[test]
    fn runway_start_is_supported_stationary_and_can_accelerate() {
        let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
        s.enable_research(1).unwrap();
        s.fuel = 500.;
        s.set_payload(1000.).unwrap();
        s.start_on_runway([100., 1024., 200.], std::f64::consts::FRAC_PI_2)
            .unwrap();
        let start = s.position;
        assert_eq!(s.velocity, [0.; 3]);
        assert_eq!(s.gear, 1.);
        assert!(s.gear_down && s.brake_out && s.flaps_down);
        assert!(s.engine && !s.burner && !s.crashed);
        assert_eq!(s.fuel, 500.);
        assert_eq!(s.payload_lbs, 1000.);
        assert!(s.supported_at(1024.));
        assert!(
            (s.position[1] - 1024. - s.model().configuration().equipment.ground_clearance_ft).abs()
                < 1e-9
        );
        for _ in 0..600 {
            s.step_surface(&Default::default(), |_, _| {
                crate::research::Surface::runway(1024.)
            });
        }
        assert!(!s.crashed && s.research.as_ref().unwrap().on_ground);
        assert!((s.position[0] - start[0]).abs() < 0.01 && (s.position[2] - start[2]).abs() < 0.01);
        s.brake_out = false;
        s.throttle = 1.;
        for _ in 0..1200 {
            s.step_surface(&Default::default(), |_, _| {
                crate::research::Surface::runway(1024.)
            });
        }
        assert!(!s.crashed);
        assert!(
            s.position[0] > start[0] + 100.,
            "takeoff roll must advance along runway"
        );
    }
    #[test]
    fn full_flaps_provide_low_speed_lift_and_continuous_rotation() {
        let run = |flaps: bool| {
            let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
            s.enable_research(1).unwrap();
            s.start_on_runway([0., 1024., 0.], 0.).unwrap();
            s.brake_out = false;
            s.brake = 0.;
            s.flaps_down = flaps;
            s.flaps = f64::from(flaps);
            s.throttle = 1.;
            s.burner = true;
            for tick in 0..3600 {
                s.step_surface(
                    &PilotInput {
                        pitch: 0.35,
                        ..Default::default()
                    },
                    |_, _| crate::research::Surface::runway(1024.),
                );
                if !s.research.as_ref().unwrap().on_ground {
                    return (tick + 1, s.speed, s.maneuver.commanded_g, s.pitch);
                }
            }
            panic!("aircraft did not unload its wheels");
        };
        let flapped = run(true);
        let clean = run(false);
        assert!(
            flapped.0 < clean.0,
            "flaps did not shorten takeoff: {flapped:?} vs {clean:?}"
        );
        assert!(flapped.1 < clean.1, "flaps did not lower release speed");
        assert!(flapped.2 > 1. && flapped.3 > 0. && flapped.3 < 6f64.to_radians());

        let state = State::new(&profile(), [0., 1024., 0.]).unwrap();
        let c = state.model().configuration();
        let clean_stall = c
            .aerodynamics
            .envelopes
            .iter()
            .find(|envelope| envelope.g == 1)
            .unwrap()
            .speeds(1024.)
            .unwrap()
            .0;
        let effective = clean_stall * 0.75;
        assert_eq!(
            low_speed_positive_g_ceiling(c, 1024., effective, effective, false),
            Some(1.)
        );
        let next = c
            .aerodynamics
            .envelopes
            .iter()
            .filter(|envelope| envelope.g > 1)
            .filter_map(|envelope| envelope.speeds(1024.).map(|speeds| speeds.0))
            .filter(|minimum| *minimum > effective)
            .min_by(f64::total_cmp)
            .unwrap();
        let below = low_speed_positive_g_ceiling(c, 1024., next - 1e-6, effective, false).unwrap();
        assert!(below > 1. && below < 2.);
        assert_eq!(
            low_speed_positive_g_ceiling(c, 1024., next, effective, false),
            None
        );
        assert_eq!(
            low_speed_alignment_fraction(effective, effective, clean_stall),
            Some(0.)
        );
        let alignment_end = clean_stall * 2.;
        assert!(
            (low_speed_alignment_fraction(
                (effective + alignment_end) * 0.5,
                effective,
                clean_stall,
            )
            .unwrap()
                - 0.5)
                .abs()
                < 1e-12
        );
        assert_eq!(
            low_speed_alignment_fraction(alignment_end, effective, clean_stall),
            None
        );
    }
    #[test]
    fn tire_grip_holds_stationary_aircraft_in_wind_with_or_without_brakes() {
        for brakes in [true, false] {
            let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
            s.enable_research(1).unwrap();
            s.start_on_runway([100., 1024., 200.], 0.).unwrap();
            s.brake_out = brakes;
            s.throttle = 0.;
            let start = s.position;
            let attitude = [s.yaw, s.pitch, s.bank];
            let mut surface = crate::research::Surface::runway(1024.);
            surface.wind = [40., 0., -25.];
            for _ in 0..1200 {
                s.step_surface(&Default::default(), |_, _| surface);
            }
            assert!(!s.crashed && s.research.as_ref().unwrap().on_ground);
            assert!(
                s.position[0] == start[0] && s.position[2] == start[2],
                "stationary aircraft drifted with brakes={brakes}: {:?}",
                s.position
            );
            assert_eq!([s.velocity[0], s.velocity[2]], [0., 0.]);
            assert_eq!([s.yaw, s.pitch, s.bank], attitude, "parked attitude moved");
        }

        let mut moving = State::new(&profile(), [0., 5000., 0.]).unwrap();
        moving.enable_research(1).unwrap();
        moving.start_on_runway([0., 1024., 0.], 0.).unwrap();
        moving.brake_out = false;
        moving.velocity = [0., 0., 20.];
        moving.speed = 20.;
        for _ in 0..120 {
            moving.step_surface(
                &PilotInput {
                    yaw: 1.,
                    ..Default::default()
                },
                |_, _| crate::research::Surface::runway(1024.),
            );
        }
        assert!(moving.research.as_ref().unwrap().on_ground);
        assert!(
            moving.yaw.abs() > 0.01,
            "moving rudder steering was suppressed"
        );
    }

    #[test]
    fn mtow_runway_wind_is_continuous_during_takeoff_roll() {
        let fps = |knots: f64| knots * crate::runway_wind::FEET_PER_SECOND_PER_KNOT;
        let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
        s.enable_research(1).unwrap();
        s.start_on_runway([0., 1024., 0.], 0.).unwrap();
        s.brake_out = false;
        s.throttle = 1.;
        let mut surface = crate::research::Surface::runway(1024.);
        surface.wind = [30., 0., 0.];
        let mut previous = s.position;
        let mut crossed_ten = false;
        for _ in 0..1800 {
            s.step_surface(&Default::default(), |_, _| surface);
            let displacement = (s.position[0] - previous[0]).hypot(s.position[2] - previous[2]);
            assert!(
                displacement < 5.,
                "crosswind rollout jumped {displacement} ft"
            );
            previous = s.position;
            crossed_ten |= s.velocity[0].hypot(s.velocity[2]) >= fps(10.);
        }
        assert!(crossed_ten, "takeoff roll never entered the wind ramp");
        assert!(s.position[2] > 100., "takeoff roll did not advance");
    }
    #[test]
    fn mtow_crosswind_causes_signed_rollout_drift_and_headwind_changes_airflow() {
        let fps = |knots: f64| knots * crate::runway_wind::FEET_PER_SECOND_PER_KNOT;
        let base = State::new(&profile(), [0., 5000., 0.]).unwrap();
        let maximum = base.model().configuration().mass.max_takeoff_lbs;
        let limits = crate::runway_wind::limits(maximum).unwrap();
        let run = |crosswind_knots: f64, headwind_knots: f64| {
            let mut s = base.clone();
            s.enable_research(1).unwrap();
            s.start_on_runway([0., 1024., 0.], 0.).unwrap();
            s.brake_out = false;
            s.throttle = 0.;
            s.velocity = [0., 0., fps(15.)];
            s.speed = fps(15.);
            let mut surface = crate::research::Surface::runway(1024.);
            surface.wind = [fps(crosswind_knots), 0., -fps(headwind_knots)];
            let mut maximum_lateral = 0_f64;
            for _ in 0..300 {
                s.step_surface(&Default::default(), |_, _| surface);
                maximum_lateral = maximum_lateral.max(s.position[0].abs());
            }
            assert!(!s.crashed && s.research.as_ref().unwrap().on_ground);
            (s, maximum_lateral)
        };
        let (calm, calm_drift) = run(0., 0.);
        let (_, low_drift) = run(limits.noticeable_knots - 1., 0.);
        let (_, rough_drift) = run(limits.rough_knots, 0.);
        let (limit, limit_drift) = run(limits.limit_knots, 0.);
        let (mirrored, mirrored_drift) = run(-limits.limit_knots, 0.);
        assert_eq!(calm_drift, 0.);
        assert!(low_drift > calm_drift);
        assert!(rough_drift > low_drift);
        assert!(limit_drift > rough_drift);
        assert_eq!(limit.position[0].signum(), -mirrored.position[0].signum());
        assert!((limit_drift - mirrored_drift).abs() < 1e-8);

        let (headwind, _) = run(0., limits.limit_knots * 2.);
        assert_ne!(headwind.position, calm.position);
        assert_ne!(headwind.speed, calm.speed);

        let assessment = crate::runway_wind::assessment(maximum, [fps(30.), 0., 0.], 0.).unwrap();
        let mut loaded = base.clone();
        loaded.fuel *= 0.25;
        loaded.set_payload(1000.).unwrap();
        let loaded_assessment = crate::runway_wind::assessment(
            loaded.model().configuration().mass.max_takeoff_lbs,
            [fps(30.), 0., 0.],
            0.,
        )
        .unwrap();
        assert_eq!(assessment.limits(), loaded_assessment.limits());
    }
    #[test]
    fn fitting_the_tank_to_a_payload_lowers_it_to_the_maximum_and_never_raises_it() {
        use crate::models::FlightModel;
        let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
        let mass = s.model().configuration().mass;
        let full = s.fuel;
        let payload = mass.max_takeoff_lbs - mass.empty_lbs - full + 250.5;
        // Over the maximum with the full tank: refused, tank untouched.
        assert!(s.set_payload(payload).is_err());
        assert_eq!(s.fuel, full);
        s.fit_fuel_to_payload(payload);
        assert_eq!(s.fuel, (full - 250.5).floor());
        s.set_payload(payload).unwrap();
        assert!(mass.empty_lbs + s.fuel + payload <= mass.max_takeoff_lbs);
        // A lighter load never raises it back; a bad payload is ignored.
        let lowered = s.fuel;
        s.fit_fuel_to_payload(0.);
        s.fit_fuel_to_payload(f64::NAN);
        s.fit_fuel_to_payload(-1.);
        assert_eq!(s.fuel, lowered);
        // A load the maximum cannot carry even empty leaves no fuel.
        s.fit_fuel_to_payload(mass.max_takeoff_lbs);
        assert_eq!(s.fuel, 0.);
        assert!(s.set_payload(mass.max_takeoff_lbs).is_err());
    }
    #[test]
    fn runway_start_does_not_switch_legacy_adapter() {
        let mut s = State::new(&profile(), [0., 5000., 0.]).unwrap();
        let before = s.clone();
        assert!(s.start_on_runway([0.; 3], 0.).is_err());
        assert_eq!(s, before);
    }
    #[test]
    fn hybrid_wind_is_advection_and_payload_is_bounded() {
        let a = profile();
        let mut calm = State::new(&a, [0., 5000., 0.]).unwrap();
        calm.enable_research(1).unwrap();
        let mut windy = calm.clone();
        windy.velocity[0] += 40.;
        let mut surface = crate::research::Surface::runway(0.);
        surface.wind = [40., 0., 0.];
        for _ in 0..1200 {
            calm.step_surface(&Default::default(), |_, _| {
                crate::research::Surface::runway(0.)
            });
            windy.step_surface(&Default::default(), |_, _| surface);
        }
        assert!((windy.position[0] - calm.position[0] - 400.).abs() < 1e-7);
        assert!((windy.speed - calm.speed).abs() < 1e-7);
        assert!(calm.set_payload(f64::NAN).is_err());
        assert!(calm.set_payload(-1.).is_err());
        assert!(calm.set_payload(100000.).is_err());
        calm.set_payload(1000.).unwrap();
        assert_eq!(calm.payload_lbs, 1000.);
        let mut light = State::new(&a, [0., 5000., 0.]).unwrap();
        light.enable_research(1).unwrap();
        light.throttle = 1.;
        light.burner = true;
        let mut heavy = light.clone();
        heavy.set_payload(3000.).unwrap();
        for _ in 0..600 {
            light.step(&Default::default(), |_, _| 0.);
            heavy.step(&Default::default(), |_, _| 0.);
        }
        assert!(
            heavy.speed < light.speed,
            "payload must reduce acceleration"
        );
    }
    #[test]
    fn hybrid_pause_render_rate_and_ground_replay() {
        let a = profile();
        let mut initial = State::new(&a, [0., 5000., 0.]).unwrap();
        initial.enable_research(1).unwrap();
        let mut states = Vec::new();
        for hz in [30, 60, 144] {
            let mut s = initial.clone();
            let mut c = Clock { remainder: 0. };
            for _ in 0..hz * 3 {
                for _ in 0..c.steps(1. / hz as f64) {
                    s.step(&Default::default(), |_, _| 0.);
                }
            }
            states.push(s);
        }
        assert_eq!(states[0], states[1]);
        assert_eq!(states[1], states[2]);
        let before = initial.clone();
        let _ = initial.presented(&before, 0.5);
        assert_eq!(initial, before);
        initial.position[1] = 8.;
        initial.velocity = [0., -1., 100.];
        initial.yaw = 0.;
        initial.gear = 1.;
        initial.gear_down = true;
        initial.throttle = 0.;
        for _ in 0..1200 {
            initial.step_surface(&Default::default(), |_, _| {
                crate::research::Surface::runway(0.)
            });
        }
        assert!(!initial.crashed && initial.research.as_ref().unwrap().on_ground);
        assert!(initial.velocity[2] >= 0. && initial.speed < 100.);
    }
    #[test]
    fn momentum_and_roll_response_survive_control_release() {
        let a = profile();
        let mut s = State::new(&a, [0., 15000., 0.]).unwrap();
        let keys = PilotInput {
            pitch: 1.,
            roll: 1.,
            ..Default::default()
        };
        for _ in 0..60 {
            s.step(&keys, |_, _| 0.);
        }
        let nose = Basis::new(s.yaw, s.pitch, s.bank).forward;
        assert!(dot(nose, unit(s.velocity)) < 0.99999);
        let rate = s.roll_rate;
        s.step(&Default::default(), |_, _| 0.);
        assert!(s.roll_rate > 0. && s.roll_rate < rate);
        assert_eq!(s.vertical_speed, s.velocity[1]);
        assert!(s.velocity.iter().all(|v| v.is_finite()));
    }
    #[test]
    fn sustained_pull_can_complete_a_loop() {
        let a = profile();
        let mut s = State::new(&a, [0., 15000., 0.]).unwrap();
        s.throttle = 1.;
        s.burner = true;
        let start = Basis::new(s.yaw, s.pitch, s.bank).forward;
        let keys = PilotInput {
            pitch: 1.,
            ..Default::default()
        };
        let (mut vertical, mut inverted, mut completed) = (false, false, false);
        for _ in 0..120 * 90 {
            s.step(&keys, |_, _| 0.);
            let b = Basis::new(s.yaw, s.pitch, s.bank);
            vertical |= b.forward[1] > 0.999;
            inverted |= b.up[1] < -0.9;
            if inverted && b.up[1] > 0.9 && dot(b.forward, start) > 0.98 {
                completed = true;
                break;
            }
        }
        assert!(
            vertical && inverted && completed && !s.crashed,
            "vertical={vertical} inverted={inverted} completed={completed} state={s:?}"
        );
    }
    #[test]
    fn banked_lift_does_not_create_a_climb_without_a_pull() {
        let a = profile();
        let mut s = State::new(&a, [0., 5000., 0.]).unwrap();
        s.bank = std::f64::consts::FRAC_PI_2;
        s.step(&Default::default(), |_, _| 0.);
        assert!(s.velocity[1] < 0. && s.position[1] < 5000.);
    }
    #[test]
    fn recorded_fractional_controls_and_commands_replay_across_render_rates() {
        use tore_input::recording;
        let mut bytes = format!("{}\n", recording::HEADER).into_bytes();
        for tick in 1..=360 {
            let mut input = PilotInput {
                pitch: (tick as f64 * 0.01).sin() * 0.4,
                roll: if tick < 180 { 0.25 } else { -0.25 },
                yaw: 0.13,
                ..Default::default()
            };
            if tick == 30 {
                input.commands.push(PilotCommand::Throttle(0.9));
            }
            if tick == 45 {
                input.commands.push(PilotCommand::Set(Switch::Gear, true));
            }
            if tick == 80 {
                input.commands.push(PilotCommand::Toggle(Switch::Gear));
            }
            recording::write_frame(&mut bytes, tick, &input).unwrap();
        }
        let tape = recording::read(bytes.as_slice()).unwrap();
        let start = State::new(&profile(), [0., 5000., 0.]).unwrap();
        let mut results = Vec::new();
        for hz in [30, 60, 144] {
            let mut state = start.clone();
            let mut clock = Clock { remainder: 0. };
            let mut tick = 0;
            for _ in 0..hz * 3 {
                for _ in 0..clock.steps(1. / hz as f64) {
                    state.step(&tape[tick], |_, _| 0.);
                    tick += 1;
                }
            }
            assert_eq!(tick, 360);
            assert!(!state.gear_down);
            results.push(state);
        }
        assert_eq!(results[0], results[1]);
        assert_eq!(results[1], results[2]);
    }
    #[test]
    fn simulation_is_identical_at_different_render_rates() {
        let a = profile();
        let start = State::new(&a, [0., 5000., 0.]).unwrap();
        let mut result = Vec::new();
        for hz in [30, 60, 144] {
            let mut s = start.clone();
            let mut c = Clock { remainder: 0. };
            let keys = PilotInput {
                pitch: 1.,
                roll: 1.,
                ..Default::default()
            };
            for _ in 0..hz * 3 {
                for _ in 0..c.steps(1. / hz as f64) {
                    s.step(&keys, |_, _| 0.);
                }
            }
            result.push(s);
        }
        assert_eq!(result[0], result[1]);
        assert_eq!(result[0], result[2]);
        assert_ne!(result[0].position, start.position);
    }
    #[test]
    fn depleted_fuel_stops_power_and_ground_contact_stops_flight() {
        let a = profile();
        let mut s = State::new(&a, [0., 5000., 0.]).unwrap();
        s.fuel = 0.;
        s.burner = true;
        s.step(&Default::default(), |_, _| 0.);
        assert!(!s.engine && !s.burner);
        s.position[1] = 0.;
        s.step(&Default::default(), |_, _| 0.);
        assert!(s.crashed);
        let final_state = s.clone();
        s.step(&Default::default(), |_, _| 0.);
        assert_eq!(s, final_state);
    }
    #[test]
    fn burner_consumes_more_fuel_and_actuators_reach_endpoints() {
        let a = profile();
        let mut dry = State::new(&a, [0., 5000., 0.]).unwrap();
        dry.throttle = 1.;
        let mut wet = dry.clone();
        wet.burner = true;
        wet.gear_down = true;
        for _ in 0..400 {
            dry.step(&Default::default(), |_, _| 0.);
            wet.step(&Default::default(), |_, _| 0.);
        }
        assert!(wet.fuel < dry.fuel);
        assert_eq!(wet.gear, 1.);
        wet.gear_down = false;
        for _ in 0..400 {
            wet.step(&Default::default(), |_, _| 0.);
        }
        assert_eq!(wet.gear, 0.);
    }
    #[test]
    fn animation_travel_reverses_and_presentation_interpolates() {
        let a = profile();
        let mut s = State::new(&a, [0., 5000., 0.]).unwrap();
        s.gear_down = true;
        s.flaps_down = true;
        s.brake_out = true;
        s.hook_down = true;
        for _ in 0..180 {
            s.step(&Default::default(), |_, _| 0.);
        }
        for value in [s.gear, s.flaps, s.brake, s.hook] {
            assert!((value - 0.5).abs() < 1e-8);
        }
        let previous = s.clone();
        s.gear_down = false;
        s.flaps_down = false;
        s.brake_out = false;
        s.hook_down = false;
        s.step(&Default::default(), |_, _| 0.);
        let render = s.presented(&previous, 0.5);
        assert!(s.gear < render.gear && render.gear < previous.gear);
        for _ in 0..180 {
            s.step(&Default::default(), |_, _| 0.);
        }
        assert_eq!([s.gear, s.flaps, s.brake, s.hook], [0.; 4]);
    }
    #[test]
    fn exhaust_and_controls_respond_then_settle() {
        let a = profile();
        let mut s = State::new(&a, [0., 5000., 0.]).unwrap();
        s.throttle = 1.;
        s.burner = true;
        let keys = PilotInput {
            pitch: 1.,
            roll: 1.,
            yaw: 1.,
            ..Default::default()
        };
        for _ in 0..30 {
            s.step(&keys, |_, _| 0.);
        }
        assert_eq!(s.exhaust, 1.);
        assert!(s.afterburner_active());
        assert!(s.elevator > 0.9 && s.aileron > 0.9 && s.rudder > 0.9);
        s.throttle = 0.95;
        assert!(!s.afterburner_active());
        for _ in 0..120 {
            s.step(&Default::default(), |_, _| 0.);
        }
        assert_eq!(s.exhaust, 0.);
        assert!(s.elevator.abs() < 0.001 && s.rudder.abs() < 0.001);
        s.throttle = 1.;
        s.engine = false;
        assert!(!s.afterburner_active());
        s.engine = true;
        s.fuel = 0.;
        assert!(!s.afterburner_active());
    }
    #[test]
    fn banked_pulls_retain_aoa_and_mirror_left_right() {
        let a = profile();
        let mut outputs = Vec::new();
        for bank in [-45f64, 45.] {
            let mut s = State::new(&a, [0., 15000., 0.]).unwrap();
            s.bank = bank.to_radians();
            let keys = PilotInput {
                pitch: 1.,
                ..Default::default()
            };
            for _ in 0..360 {
                s.step(&keys, |_, _| 0.);
            }
            let body = Basis::new(s.yaw, s.pitch, s.bank);
            let forward = dot(s.velocity, body.forward);
            let side = dot(s.velocity, body.right);
            let up = dot(s.velocity, body.up);
            let alpha = (-up).atan2(forward);
            let beta = side.atan2(forward.hypot(up));
            assert!(
                alpha > 2f64.to_radians() && alpha < 20f64.to_radians(),
                "alpha={alpha}"
            );
            assert!(beta.abs() < 1f64.to_radians(), "beta={beta}");
            outputs.push((alpha, beta, s.position[1], s.speed));
        }
        assert!((outputs[0].0 - outputs[1].0).abs() < 1e-9);
        assert!((outputs[0].1 + outputs[1].1).abs() < 1e-9);
        assert!((outputs[0].2 - outputs[1].2).abs() < 1e-9);
        assert!((outputs[0].3 - outputs[1].3).abs() < 1e-9);
    }
    #[test]
    fn roll_in_and_pull_preserve_lateral_flight_path_lag() {
        let a = profile();
        let mut sides = Vec::new();
        for roll in [-1., 1.] {
            let mut s = State::new(&a, [0., 15000., 0.]).unwrap();
            let keys = PilotInput {
                pitch: 1.,
                roll,
                ..Default::default()
            };
            for _ in 0..90 {
                s.step(&keys, |_, _| 0.);
            }
            let b = Basis::new(s.yaw, s.pitch, s.bank);
            sides.push(dot(s.velocity, b.right));
            assert!(dot(s.velocity, b.up) < -1.);
        }
        assert!(sides[0].abs() > 0.1, "lateral lag {sides:?}");
        assert!((sides[0] + sides[1]).abs() < 1e-9);
    }
}

/// Reproducible probes of reviewed helper translations using the imported PT.
/// Deliberately separate from the authored 120 Hz integrator.
pub fn native_report(a: &Aircraft) -> tore_formats::Result<()> {
    use tore_formats::flight_model as n;
    let word = |key: &str| -> tore_formats::Result<i16> {
        let token = a
            .fields
            .get(key)
            .ok_or_else(|| std::io::Error::other(format!("missing PT {key}")))?;
        i16::try_from(token.number()?)
            .map_err(|_| std::io::Error::other(format!("invalid word {key}")))
    };
    let coefficient = word("gpullAOA")?;
    println!(
        "native_helpers_v2 aircraft={} method=static_translation complete_model=false",
        a.name
    );
    println!(
        "gpullAOA={coefficient} lowAOASpeed={} lowAOAPitch={}",
        word("lowAOASpeed")?,
        word("lowAOAPitch")?
    );
    for g in [-3, 0, 1, 3, 6, 9] {
        let mut aoa = 0;
        for _ in 0..128 {
            aoa = n::pull_aoa(aoa, g * 256, coefficient, 2);
        }
        println!(
            "g={g} pull_offset_after_1s_deg={:.6} turn_at_750fps_deg_s={:.6}",
            aoa as f64 / 256.,
            n::g_to_turn(g * 256, 750)? as f64 / 256.
        );
    }
    let envelope = a
        .envelopes
        .iter()
        .find(|e| e.g == 1)
        .ok_or_else(|| std::io::Error::other("missing 1G envelope"))?;
    for altitude in [0, 5000, 20000, 36000, 50000] {
        let limits = n::envelope_limits(
            envelope,
            altitude * 256,
            false,
            [word("structure[0]")?, word("structure[1]")?],
        )?;
        let upper = i16::try_from(limits.maximum)
            .map_err(|_| std::io::Error::other("native upper speed overflow"))?;
        println!(
            "altitude_ft={altitude} min_fps={} max_fps={} structure_fps={} drag_percent_at_750fps={}",
            limits.minimum,
            limits.maximum,
            limits.structural,
            n::drag_percent(750 * 256, altitude * 256, upper)?
        );
    }
    for throttle in [0, 50, 100, 101] {
        println!(
            "throttle={throttle} fuel_rate_fixed8={}",
            n::fuel_rate(
                word("fuelConsumption")?,
                word("aftFuelConsumption")?,
                throttle
            )
        );
    }
    let profile = n::profile::FlightProfile::from_fields(&a.fields)?;
    println!("native_profile={profile:?}");
    let mut stall = n::departure::StallState::default();
    // A supplied below-envelope condition, not a complete simulated trajectory.
    for sample in 0..5 {
        stall.advance(
            &profile.departure,
            true,
            true,
            profile.extended_warning,
            false,
            256,
        )?;
        println!(
            "departure_condition_sample={sample} mode={:?} elapsed={} severity={}",
            stall.mode,
            stall.elapsed,
            n::departure::stall_severity(&profile.departure, stall.elapsed, 150, 200)?
        );
    }
    for direction in [-1, 1] {
        let mut state = n::departure::SpinState::entered(direction, false)?;
        let mut motion = n::departure::SpinMotion {
            speed_f8: 350 * 256,
            ..Default::default()
        };
        let input = n::departure::SpinInput {
            pitch_stick: 256,
            rudder: direction as i32 * 256,
            throttle_f8: 100 * 256,
            speed_f8: 350 * 256,
            clean_stall_fps: 200,
            thrust_vector_f8: 0,
            inhibited: false,
        };
        for _ in 0..128 {
            state.advance(&mut motion, &profile.departure, input, 2)?;
        }
        println!("spin_component_direction={direction} state={state:?} motion={motion:?}");
    }
    // FA 0x452482..0x4524d6 writes the 1G envelope maximum into cp+0x245.
    let upper = n::envelope_limits(
        envelope,
        5000 * 256,
        false,
        [word("structure[0]")?, word("structure[1]")?],
    )?
    .maximum;
    let velocity_limits =
        profile.loaded_velocity(i16::try_from(upper).map_err(std::io::Error::other)?)?;
    println!("velocity_probe_forward_limit={upper} source=reviewed_1G_envelope_update_at_5000ft");
    let velocity = n::integration::Velocity {
        forward: 100 * 256,
        side: 5 * 256,
        down: 0,
    };
    let forces = n::integration::Forces {
        drag: 100_000,
        forward: 500_000,
        side: 0,
        down: 0,
    };
    for ground in [false, true] {
        println!(
            "velocity_component_ground={ground} result={:?}",
            n::integration::velocity_step(
                velocity,
                forces,
                30_000,
                velocity_limits,
                ground,
                ground,
                2
            )?
        );
    }
    Ok(())
}

/// Imported-table probes; no executable loader or emulation involved.
pub fn native_rotation_report(
    a: &Aircraft,
    table: &tore_formats::flight_model::rotation::TrigTable,
) -> tore_formats::Result<()> {
    use tore_formats::flight_model::{forces as f, rotation as r};
    println!(
        "native_rotation_v1 table=caller_supplied_data provenance=see_extractor_manifest complete_model=false"
    );
    for pitch in [0, 45, 80, 90, -90] {
        let angle = r::degrees_to_pa(pitch * 256)?;
        let trig = table.sin_cos(angle);
        let rates = r::body_rates(table, [0, 5 * 256, 0], r::degrees_to_pa(45 * 256)?, angle)?;
        println!("pitch_deg={pitch} pa={angle} trig={trig:?} rates_f8={rates:?}");
    }
    let word = |key: &str| -> tore_formats::Result<i16> {
        a.fields
            .get(key)
            .ok_or_else(|| std::io::Error::other(format!("missing {key}")))?
            .number()
            .and_then(|v| i16::try_from(v).map_err(std::io::Error::other))
    };
    for bank in [-45, 0, 45, 180] {
        let gravity = f::gravity_force(
            30000,
            table.sin_cos(0),
            table.sin_cos(r::degrees_to_pa(-bank * 256)?),
        )?;
        let lift = f::lift_force(
            f::LiftInput {
                speed_f8: 750 * 256,
                first_envelope_speed: 200,
                stall_fps: 213,
                lift_scale_f8: 256,
                flaps_lift: word("flapsLift")?,
                drag_percent: 62,
                weight: 30000,
            },
            f::DragDevices::default(),
        )?;
        let force = f::assemble(0, [0, 0], lift, gravity);
        println!(
            "force_probe_bank={bank} supplied_weight=30000 gravity={gravity:?} lift={lift} forward={} side={} down={}",
            force.forward, force.side, force.down
        );
    }
    Ok(())
}
