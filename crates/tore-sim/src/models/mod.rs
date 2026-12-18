//! Aircraft-owned flight laws and editable, validated tuning. No renderer types.
pub mod a4e;
pub mod config;
pub mod f14d;
pub mod f18;
pub mod f22;
pub(crate) mod handling;
pub mod mig21;
pub mod mig23;
pub mod mig29;
pub mod rafale_c;
pub mod strike_class;
pub mod su25;
pub mod su27;
pub mod su35;
pub mod variety;
pub mod x31;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tuning {
    pub legacy_roll_limit_rad_per_second: f64,
    pub roll_response_seconds: f64,
    pub pitch_response_seconds: f64,
    pub alignment_rate: f64,
    pub rudder_rate: f64,
    /// Fitted drag/weight per squared lateral airspeed fraction.
    pub sideslip_drag: f64,
    /// Fitted lateral slip damping, per second.
    pub sideslip_force: f64,
    /// Fitted roll rate per lateral airspeed fraction.
    pub sideslip_roll: f64,
    pub trim_degrees: f64,
    pub pull_aoa_degrees_per_g: f64,
    pub thrust_lapse_feet: f64,
    pub tire_scrub_rate: f64,
    pub rolling_deceleration: f64,
    pub brake_deceleration: f64,
}
impl Tuning {
    pub fn validate(self) -> tore_formats::Result<Self> {
        let positive = [
            self.legacy_roll_limit_rad_per_second,
            self.roll_response_seconds,
            self.pitch_response_seconds,
            self.thrust_lapse_feet,
        ];
        let nonnegative = [
            self.alignment_rate,
            self.rudder_rate,
            self.sideslip_drag,
            self.sideslip_force,
            self.sideslip_roll,
            self.trim_degrees,
            self.pull_aoa_degrees_per_g,
            self.tire_scrub_rate,
            self.rolling_deceleration,
            self.brake_deceleration,
        ];
        if positive.iter().any(|v| !v.is_finite() || *v < 1. / 120.)
            || nonnegative.iter().any(|v| !v.is_finite() || *v < 0.)
        {
            return Err(std::io::Error::other("invalid aircraft tuning"));
        }
        Ok(self)
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Conditions {
    pub altitude_msl_ft: f64,
    pub tas_fps: f64,
    pub load_factor: f64,
}
#[derive(Clone, Copy, Debug)]
pub struct Response {
    pub trim_aoa_rad: f64,
    pub thrust_lapse: f64,
}
pub trait FlightModel {
    fn configuration(&self) -> &config::Configuration;
    fn response(&self, input: Conditions) -> Response;
    fn tuning(&self) -> Tuning;
}
#[derive(Clone, Debug, PartialEq)]
pub enum AircraftModel {
    F18(f18::F18FlightModel),
    RafaleC(rafale_c::RafaleCFlightModel),
    F14D(f14d::F14DFlightModel),
    A4E(a4e::A4EFlightModel),
    X31(x31::X31FlightModel),
    Mig29(mig29::Mig29FlightModel),
    Su27(su27::Su27FlightModel),
    Mig21(mig21::Mig21FlightModel),
    Su25(su25::Su25FlightModel),
    Mig23(mig23::Mig23FlightModel),
    Su35(su35::Su35FlightModel),
    F22(f22::F22FlightModel),
    Variety(variety::VarietyFlightModel),
}
/// Stall reference fractions, one per aircraft (see
/// [`AircraftModel::stall_reference_fraction`]). `fitted`: an agent decision
/// (2026-09-30) fitted to John's unsourced liftoff and approach ranges, not a
/// real weight. The reference weight is the empty weight times the fraction, so
/// a lower fraction means higher liftoff and approach speeds and a longer roll.
/// The F-22, F-22N and F/A-XX share one model and so one value. Each value sits
/// at least 0.02 clear of the liftoff jumps the model's G rows make at larger
/// scales (docs/spec/takeoff-ground-contact.md). The X-31 has no figure from
/// John and keeps 1.00. The Su-25's was refit from 0.55 to 0.51 when its record
/// was corrected (2026-10-13, docs/spec/aircraft-records.md): the same stall
/// scale at its default takeoff load, on the corrected empty weight.
pub const STALL_REFERENCE_FRACTIONS: [(&str, f64); 12] = [
    ("F/A-18D", 1.33),
    ("Rafale C", 1.38),
    ("F-14D", 0.85),
    ("A-4E", 1.20),
    ("X-31", 1.00),
    ("MiG-29", 1.20),
    ("Su-27", 0.86),
    ("MiG-21", 0.73),
    ("Su-25", 0.51),
    ("MiG-23", 0.78),
    ("Su-35", 0.95),
    ("F-22 family", 0.42),
];
/// How far a variant's deployed-gear low point lies below its base's, feet
/// (VAR-1, 2026-12-18; John's decision 5, "they fly exactly like the corrected
/// base", but the contact plane is read from each shape). Measured with the
/// gear word set on the shapes, in shape units of 1/3 ft (`z` of the lowest
/// vertex): the X-31 desert, forest and snow skins -19 against `F31.SH` -16
/// (3 units, 1.0 ft); `SU35B.SH` -21 against `SU35.SH` -22 (-1/3 ft);
/// `MIG2V.SH` -24 against `MIG29.SH` -20 (4/3 ft). The Su-27 snow and the
/// Rafale desert and M skins share their base's low point (-23, -18), so
/// their offset is zero. Applied by the dedicated models that carry a
/// variant; the variety model's own table holds the same measurements.
pub(super) fn gear_low_offset_ft(id: tore_formats::aircraft::AircraftId) -> f64 {
    use tore_formats::aircraft::AircraftId::*;
    match id {
        F31e | F31f | F31v => 1.,
        Su35b => -1. / 3.,
        Mig29v => 4. / 3.,
        _ => 0.,
    }
}
impl AircraftModel {
    /// The fitted stall reference fraction for this aircraft: its reference
    /// weight for the weight-scaled stall speed is its empty weight times this.
    /// Keyed by the aircraft's own model (its exact identity), never by weight,
    /// and read the same for the player and every AI aircraft.
    pub fn stall_reference_fraction(&self) -> f64 {
        if let Self::Variety(m) = self {
            // 1 for every variety aircraft but the B-52 (B52-8) and the Tu-160 (T160-8).
            return variety::stall_reference_fraction(m.id);
        }
        STALL_REFERENCE_FRACTIONS[match self {
            Self::F18(_) => 0,
            Self::RafaleC(_) => 1,
            Self::F14D(_) => 2,
            Self::A4E(_) => 3,
            Self::X31(_) => 4,
            Self::Mig29(_) => 5,
            Self::Su27(_) => 6,
            Self::Mig21(_) => 7,
            Self::Su25(_) => 8,
            Self::Mig23(_) => 9,
            Self::Su35(_) => 10,
            Self::F22(_) => 11,
            Self::Variety(_) => unreachable!(),
        }]
        .1
    }
    /// Authored fixed-gear behavior for the reviewed always-present rotorcraft gear.
    pub fn fixed_gear(&self) -> bool {
        matches!(self, Self::Variety(m) if matches!(m.id,
            tore_formats::aircraft::AircraftId::Ah64 | tore_formats::aircraft::AircraftId::Ch47))
    }
    /// A rotorcraft's level cruise power at full internal fuel, ft·lbf/s
    /// (the AI's fuel planning figure, slice HF3).
    pub fn rotor_cruise_power(&self) -> Option<f64> {
        match self {
            Self::Variety(m) => m.cruise_power,
            _ => None,
        }
    }
    pub fn powered_lift(&self) -> Option<variety::PoweredLift> {
        match self {
            Self::Variety(m) => m.lift.as_deref().copied(),
            _ => None,
        }
    }
    pub fn for_aircraft(a: &tore_formats::aircraft::Aircraft) -> tore_formats::Result<Self> {
        if variety::VarietyFlightModel::identity(a.id).is_some() {
            return Ok(Self::Variety(variety::VarietyFlightModel::from_aircraft(
                a,
            )?));
        }
        match (a.name.as_str(), a.shape.as_str()) {
            ("F/A-18D" | "F/A-18C", "F18.SH") => {
                Ok(Self::F18(f18::F18FlightModel::from_aircraft(a)?))
            }
            ("RAFALE", "RAF.SH" | "RAFE.SH" | "RAFF.SH") => Ok(Self::RafaleC(
                rafale_c::RafaleCFlightModel::from_aircraft(a)?,
            )),
            ("F-14", "F14.SH") => Ok(Self::F14D(f14d::F14DFlightModel::from_aircraft(a)?)),
            ("A-4E", "A4.SH") => Ok(Self::A4E(a4e::A4EFlightModel::from_aircraft(a)?)),
            ("X-31", "F31.SH" | "F31E.SH" | "F31F.SH" | "F31V.SH") => {
                Ok(Self::X31(x31::X31FlightModel::from_aircraft(a)?))
            }
            ("MiG-29", "MIG29.SH" | "MIG2V.SH") => {
                Ok(Self::Mig29(mig29::Mig29FlightModel::from_aircraft(a)?))
            }
            ("Su-27", "SU27.SH" | "SU27V.SH") => {
                Ok(Self::Su27(su27::Su27FlightModel::from_aircraft(a)?))
            }
            ("MiG-21", "MIG21.SH") => Ok(Self::Mig21(mig21::Mig21FlightModel::from_aircraft(a)?)),
            ("Su-25", "SU25.SH") => Ok(Self::Su25(su25::Su25FlightModel::from_aircraft(a)?)),
            ("MiG-23", "MIG23.SH") => Ok(Self::Mig23(mig23::Mig23FlightModel::from_aircraft(a)?)),
            ("Su-35", "SU35.SH" | "SU35B.SH") => {
                Ok(Self::Su35(su35::Su35FlightModel::from_aircraft(a)?))
            }
            ("F-22", "F22.SH") => Ok(Self::F22(f22::F22FlightModel::from_aircraft(a)?)),
            ("F-22", "F22N.SH") => Ok(Self::F22(f22::F22FlightModel::from_aircraft(a)?)),
            #[cfg(test)]
            ("Synthetic", "TEST.SH") => Ok(Self::F18(f18::F18FlightModel::from_aircraft(a)?)),
            _ => Err(std::io::Error::other(
                "aircraft has no registered flight model",
            )),
        }
    }
    pub fn set_tuning(&mut self, tuning: Tuning) -> tore_formats::Result<()> {
        let mut c = self.configuration().clone();
        c.tuning = tuning;
        self.set_configuration(c)
    }
    /// The configuration's shared allocation. A configuration is never
    /// changed in place ([`Self::set_configuration`] installs a new one), so
    /// while one is held its allocation is that configuration.
    pub fn configuration_arc(&self) -> &std::sync::Arc<config::Configuration> {
        match self {
            Self::F18(m) => &m.configuration,
            Self::RafaleC(m) => &m.configuration,
            Self::F14D(m) => &m.configuration,
            Self::A4E(m) => &m.configuration,
            Self::X31(m) => &m.configuration,
            Self::Mig29(m) => &m.configuration,
            Self::Su27(m) => &m.configuration,
            Self::Mig21(m) => &m.configuration,
            Self::Su25(m) => &m.configuration,
            Self::Mig23(m) => &m.configuration,
            Self::Su35(m) => &m.configuration,
            Self::F22(m) => &m.configuration,
            Self::Variety(m) => &m.configuration,
        }
    }
    /// Validate before replacing; clones and other aircraft retain their configuration.
    pub fn set_configuration(
        &mut self,
        configuration: config::Configuration,
    ) -> tore_formats::Result<()> {
        configuration.validate()?;
        let configuration = std::sync::Arc::new(configuration);
        match self {
            Self::F18(m) => m.configuration = configuration,
            Self::RafaleC(m) => m.configuration = configuration,
            Self::F14D(m) => m.configuration = configuration,
            Self::A4E(m) => m.configuration = configuration,
            Self::X31(m) => m.configuration = configuration,
            Self::Mig29(m) => m.configuration = configuration,
            Self::Su27(m) => m.configuration = configuration,
            Self::Mig21(m) => m.configuration = configuration,
            Self::Su25(m) => m.configuration = configuration,
            Self::Mig23(m) => m.configuration = configuration,
            Self::Su35(m) => m.configuration = configuration,
            Self::F22(m) => m.configuration = configuration,
            Self::Variety(m) => m.configuration = configuration,
        }
        Ok(())
    }
}
impl FlightModel for AircraftModel {
    fn configuration(&self) -> &config::Configuration {
        match self {
            Self::F18(m) => m.configuration(),
            Self::RafaleC(m) => m.configuration(),
            Self::F14D(m) => m.configuration(),
            Self::A4E(m) => m.configuration(),
            Self::X31(m) => m.configuration(),
            Self::Mig29(m) => m.configuration(),
            Self::Su27(m) => m.configuration(),
            Self::Mig21(m) => m.configuration(),
            Self::Su25(m) => m.configuration(),
            Self::Mig23(m) => m.configuration(),
            Self::Su35(m) => m.configuration(),
            Self::F22(m) => m.configuration(),
            Self::Variety(m) => m.configuration(),
        }
    }
    fn response(&self, c: Conditions) -> Response {
        match self {
            Self::F18(m) => m.response(c),
            Self::RafaleC(m) => m.response(c),
            Self::F14D(m) => m.response(c),
            Self::A4E(m) => m.response(c),
            Self::X31(m) => m.response(c),
            Self::Mig29(m) => m.response(c),
            Self::Su27(m) => m.response(c),
            Self::Mig21(m) => m.response(c),
            Self::Su25(m) => m.response(c),
            Self::Mig23(m) => m.response(c),
            Self::Su35(m) => m.response(c),
            Self::F22(m) => m.response(c),
            Self::Variety(m) => m.response(c),
        }
    }
    fn tuning(&self) -> Tuning {
        match self {
            Self::F18(m) => m.tuning(),
            Self::RafaleC(m) => m.tuning(),
            Self::F14D(m) => m.tuning(),
            Self::A4E(m) => m.tuning(),
            Self::X31(m) => m.tuning(),
            Self::Mig29(m) => m.tuning(),
            Self::Su27(m) => m.tuning(),
            Self::Mig21(m) => m.tuning(),
            Self::Su25(m) => m.tuning(),
            Self::Mig23(m) => m.tuning(),
            Self::Su35(m) => m.tuning(),
            Self::F22(m) => m.tuning(),
            Self::Variety(m) => m.tuning(),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn model() -> AircraftModel {
        AircraftModel::for_aircraft(&crate::flight::integration_tests::profile()).unwrap()
    }
    #[test]
    fn configuration_rejects_missing_fields_and_invalid_mods_atomically() {
        let mut source = crate::flight::integration_tests::profile();
        source.fields.remove("thrust");
        assert!(AircraftModel::for_aircraft(&source).is_err());
        let mut source = crate::flight::integration_tests::profile();
        source.fields.remove("turbulencePercent");
        assert!(AircraftModel::for_aircraft(&source).is_err());
        let mut model = model();
        let original = model.clone();
        for change in 0..6 {
            let mut c = model.configuration().clone();
            match change {
                0 => c.mass.empty_lbs = f64::NAN,
                1 => c.mass.max_takeoff_lbs = c.mass.empty_lbs,
                2 => c.aerodynamics.envelopes.retain(|e| e.g != 1),
                3 => c.equipment.control_seconds = 0.,
                4 => c.native.landing.descent_fps = -1,
                _ => c.turbulence_percent = -1,
            }
            assert!(model.set_configuration(c).is_err());
            assert_eq!(model, original);
        }
    }
    #[test]
    fn model_configuration_drives_mass_propulsion_fuel_and_devices() {
        use crate::flight::State;
        let original = model();
        let mut modified = original.clone();
        let mut c = modified.configuration().clone();
        c.mass.internal_fuel_lbs = 500.;
        c.mass.max_takeoff_lbs = 12000.;
        c.propulsion.military_thrust_lbf *= 2.;
        c.propulsion.military_fuel_lbs_per_second = 4.;
        c.equipment.deployment_seconds = 1.;
        modified.set_configuration(c).unwrap();
        assert_eq!(original.configuration().mass.internal_fuel_lbs, 1000.);
        for researched in [false, true] {
            let mut base = State::from_model(original.clone(), [0., 15000., 0.]);
            let mut tuned = State::from_model(modified.clone(), base.position);
            assert_eq!(tuned.fuel, 500.);
            assert!(tuned.set_payload(1501.).is_err());
            assert!(tuned.set_payload(1500.).is_ok());
            tuned.set_payload(0.).unwrap();
            base.gear_down = true;
            tuned.gear_down = true;
            if researched {
                base.enable_research(1).unwrap();
                tuned.enable_research(1).unwrap();
            }
            for _ in 0..120 {
                base.step(&Default::default(), |_, _| 0.);
                tuned.step(&Default::default(), |_, _| 0.);
            }
            assert!(tuned.speed > base.speed);
            assert!((tuned.fuel - 497.2).abs() < 1e-8);
            assert!(tuned.gear > 0.99 && base.gear < 0.34);
        }
    }
    #[test]
    fn configured_contact_limits_reach_research_state() {
        use crate::{flight::State, research::Surface};
        let original = model();
        let mut modified = original.clone();
        let mut c = modified.configuration().clone();
        c.native.landing.descent_fps = 1;
        modified.set_configuration(c).unwrap();
        let mut safe = State::from_model(original, [0., 8.01, 0.]);
        let mut unsafe_landing = State::from_model(modified, safe.position);
        for s in [&mut safe, &mut unsafe_landing] {
            s.enable_research(1).unwrap();
            s.gear = 1.;
            s.gear_down = true;
            s.yaw = 0.;
            s.velocity = [0., -5., 280.];
            s.speed = 280.;
            s.step_surface(&Default::default(), |_, _| Surface::runway(0.));
        }
        assert!(!safe.crashed);
        assert!(unsafe_landing.crashed);
    }
    #[test]
    fn models_can_be_tuned_independently() {
        let mut hornet = AircraftModel::F18(
            f18::F18FlightModel::from_aircraft(&crate::flight::integration_tests::profile())
                .unwrap(),
        );
        let rafale = AircraftModel::RafaleC(
            rafale_c::RafaleCFlightModel::from_aircraft(
                &crate::flight::integration_tests::profile(),
            )
            .unwrap(),
        );
        let c = Conditions {
            altitude_msl_ft: 10000.,
            tas_fps: 700.,
            load_factor: 3.,
        };
        let before = rafale.response(c).trim_aoa_rad;
        let mut t = hornet.tuning();
        t.pull_aoa_degrees_per_g = 2.5;
        hornet.set_tuning(t).unwrap();
        assert_ne!(hornet.response(c).trim_aoa_rad, before);
        assert_eq!(rafale.response(c).trim_aoa_rad, before);
        t.pitch_response_seconds = 0.;
        assert!(hornet.set_tuning(t).is_err());
    }
}

#[cfg(test)]
mod additional_tests {
    use super::*;
    use crate::flight::{PilotCommand, State, Switch};
    use tore_formats::aircraft::AircraftId;
    #[test]
    fn stall_reference_fraction_is_fitted_per_aircraft_identity() {
        // The fitted values (`fitted`, 2026-09-30, see the takeoff spec), read
        // from the model itself, so the player and every AI aircraft get them.
        let mut seen = Vec::new();
        for (id, name, shape, want) in [
            (AircraftId::F18, "F/A-18D", "F18.SH", 1.33),
            (AircraftId::Rafale, "RAFALE", "RAF.SH", 1.38),
            (AircraftId::F14, "F-14", "F14.SH", 0.85),
            (AircraftId::A4E, "A-4E", "A4.SH", 1.20),
            (AircraftId::X31, "X-31", "F31.SH", 1.00),
            (AircraftId::Mig29, "MiG-29", "MIG29.SH", 1.20),
            (AircraftId::Su27, "Su-27", "SU27.SH", 0.86),
            (AircraftId::Mig21, "MiG-21", "MIG21.SH", 0.73),
            (AircraftId::Su25, "Su-25", "SU25.SH", 0.51),
            (AircraftId::Mig23, "MiG-23", "MIG23.SH", 0.78),
            (AircraftId::Su35, "Su-35", "SU35.SH", 0.95),
            (AircraftId::F22, "F-22", "F22.SH", 0.42),
            (AircraftId::F22n, "F-22", "F22N.SH", 0.42),
        ] {
            let mut a = crate::flight::integration_tests::profile();
            a.id = id;
            a.name = name.into();
            a.shape = shape.into();
            let model = AircraftModel::for_aircraft(&a).unwrap();
            assert_eq!(model.stall_reference_fraction(), want, "{name} {shape}");
            // The bare aircraft (no fuel, no stores) is at 1 / sqrt(fraction).
            let mut state = State::from_model(model, [0., 10000., 0.]);
            state.enable_research(1).unwrap();
            state.fuel = 0.;
            state.payload_lbs = 0.;
            let scale = state.target_stall_scale();
            assert!(
                (scale - 1. / f64::sqrt(want)).abs() < 1e-9,
                "{name} {scale}"
            );
            seen.push(want);
        }
        // Twelve rows in the table, thirteen models (the F-22 family shares one).
        assert_eq!(STALL_REFERENCE_FRACTIONS.len(), 12);
        assert_eq!(seen.len(), 13);
        assert!(STALL_REFERENCE_FRACTIONS.iter().all(|(_, f)| *f > 0.));
    }
    /// VAR-3b (2026-12-18): the Rafale M (`RAFALEF.PT`, PLANE flags 0x53) alone
    /// of the Rafale family carries an arresting hook; the Rafale C and its
    /// desert skin (flags 0x11) do not, and the Rafale M's hook follows its
    /// record's hook bit.
    #[test]
    fn the_rafale_m_alone_of_the_rafale_family_is_carrier_capable() {
        for (id, shape, flags, want) in [
            (AircraftId::Rafale, "RAF.SH", 0x11, false),
            (AircraftId::RafaleE, "RAFE.SH", 0x11, false),
            (AircraftId::RafaleF, "RAFF.SH", 0x53, true),
            (AircraftId::RafaleF, "RAFF.SH", 0x11, false),
        ] {
            let mut a = crate::flight::integration_tests::profile();
            a.id = id;
            a.name = "RAFALE".into();
            a.shape = shape.into();
            a.fields.get_mut("flags").unwrap().value = flags.to_string();
            let model = AircraftModel::for_aircraft(&a).unwrap();
            let mut state = State::from_model(model, [0., 10000., 0.]);
            assert_eq!(state.hook_available(), want, "{id:?} flags {flags:#x}");
            state.command(PilotCommand::Set(Switch::Hook, true));
            assert_eq!(state.hook_down, want, "{id:?} flags {flags:#x}");
        }
    }
    #[test]
    fn independent_models_preserve_identity_and_nonburning_aircraft_controls() {
        for (id, name, has_hook, ab) in [
            (AircraftId::F14, "F-14", true, 400.),
            (AircraftId::A4E, "A-4E", true, 0.),
            (AircraftId::X31, "X-31", false, 500.),
            (AircraftId::Mig29, "MiG-29", false, 500.),
            (AircraftId::Su27, "Su-27", false, 500.),
            (AircraftId::Mig21, "MiG-21", false, 500.),
            (AircraftId::Su25, "Su-25", false, 0.),
            (AircraftId::Mig23, "MiG-23", false, 500.),
            (AircraftId::Su35, "Su-35", false, 500.),
            (AircraftId::F22, "F-22", false, 500.),
            (AircraftId::F22n, "F-22", true, 500.),
        ] {
            let mut a = crate::flight::integration_tests::profile();
            a.id = id;
            a.name = name.into();
            a.shape = format!("{}.SH", id.stem());
            a.fields.get_mut("aftThrust").unwrap().value = ab.to_string();
            let model = AircraftModel::for_aircraft(&a).unwrap();
            let original = model.clone();
            let mut tuned = model.clone();
            let mut tuning = tuned.tuning();
            tuning.rudder_rate = 0.2;
            tuned.set_tuning(tuning).unwrap();
            assert_eq!(model, original);
            assert_ne!(tuned, original);
            let mut state = State::from_model(model, [0., 10000., 0.]);
            state.throttle = 1.;
            state.command(PilotCommand::Set(Switch::Burner, true));
            assert_eq!(state.afterburner_active(), ab > 0.);
            assert_eq!(state.burner, ab > 0.);
            assert_eq!(state.hook_available(), has_hook);
            state.command(PilotCommand::Set(Switch::Hook, true));
            assert_eq!(state.hook_down, has_hook);
            a.id = AircraftId::F18;
            assert!(AircraftModel::for_aircraft(&a).is_err());
        }
    }
}
