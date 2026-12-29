//! Headless geometry evidence from the same clean faces the aircraft renderer draws.
//! This is a diagnostic harness. Shared-vertex gaps are candidates for source review,
//! not a claim that every coincident moving/fixed vertex must remain attached.
use crate::{AppResult, aircraft::Airframe, flight::State};
use std::{collections::BTreeMap, fmt::Write as _, fs, path::Path};
use tore_formats::{aircraft::AircraftId, shape::Face};
mod a10;
mod a310;
mod a4e;
mod ac130;
mod av8;
mod awacs;
mod b1b;
mod b2;
mod b52;
mod b747;
mod c130;
mod e2;
mod f104;
mod f111;
mod f117;
mod f14;
mod f15;
mod f15e;
mod f16;
mod f18;
mod f22;
mod f4;
mod f5e;
mod gripen;
mod il76;
mod m2000;
mod mf1;
mod mi24;
mod mig17;
mod mig21;
mod mig23;
mod mig25;
mod mig29;
mod mig29v;
mod mig31;
mod rafale;
mod rotorcraft;
mod su25;
mod su27;
mod su27v;
mod su34;
mod su35;
mod su35b;
mod tornado;
mod tu160;
mod tu26;
mod tu95;
mod v22;
mod x31;
// VAR-3b (2026-12-18): shared whole-surface checks for the X-31 and Rafale skins.
mod variants;
mod yak141;

/// A reviewed per-aircraft witness check (VAR-3c).
type ProbeCheck = fn(Control, f64, (&[Face], &[Face], &[Face]), f32, &mut Metrics);
const EPSILON: f32 = 0.0001;
const CELL_WIDTH: usize = 256;
const CELL_HEIGHT: usize = 192;

#[derive(Clone, Copy, Debug)]
enum Control {
    Elevator,
    Rudder,
    Aileron,
    Gear,
    Flaps,
    Brake,
    Hook,
    Bay,
    VectorPitch,
    VectorYaw,
    Conversion,
    Collective,
    Rotor,
    Sweep,
    GunHeading,
    GunElevation,
    Exhaust,
}
impl Control {
    const ALL: [Self; 17] = [
        Self::Elevator,
        Self::Rudder,
        Self::Aileron,
        Self::Gear,
        Self::Flaps,
        Self::Brake,
        Self::Hook,
        Self::Bay,
        Self::VectorPitch,
        Self::VectorYaw,
        Self::Conversion,
        Self::Collective,
        Self::Rotor,
        Self::Sweep,
        Self::GunHeading,
        Self::GunElevation,
        Self::Exhaust,
    ];
    fn name(self) -> &'static str {
        match self {
            Self::Elevator => "elevator",
            Self::Rudder => "rudder",
            Self::Aileron => "aileron",
            Self::Gear => "gear",
            Self::Flaps => "flaps",
            Self::Brake => "brake",
            Self::Hook => "hook",
            Self::Bay => "bay",
            Self::VectorPitch => "vector-pitch",
            Self::VectorYaw => "vector-yaw",
            Self::Conversion => "conversion",
            Self::Collective => "collective",
            Self::Rotor => "rotor",
            Self::Sweep => "wing-sweep",
            Self::GunHeading => "gun-heading",
            Self::GunElevation => "gun-elevation",
            Self::Exhaust => "exhaust",
        }
    }
    fn values(self) -> Vec<f64> {
        if matches!(self, Self::Gear) {
            return (0..=20).map(|step| f64::from(step) / 20.).collect();
        }
        if matches!(
            self,
            Self::Elevator
                | Self::Rudder
                | Self::Aileron
                | Self::VectorYaw
                | Self::GunHeading
                | Self::GunElevation
        ) {
            vec![-1., -0.5, 0., 0.5, 1.]
        } else {
            vec![0., 0.25, 0.5, 0.75, 1.]
        }
    }
    fn apply(self, state: &mut State, value: f64) {
        match self {
            Self::Elevator => {
                state.elevator = value;
                cyclic(state);
            }
            Self::Rudder => {
                state.rudder = value;
                cyclic(state);
            }
            Self::Aileron => {
                state.aileron = value;
                cyclic(state);
            }
            Self::Gear => state.gear = value,
            Self::Flaps => state.flaps = value,
            Self::Brake => state.brake = value,
            Self::Hook => state.hook = value,
            Self::Bay => state.bay = value,
            Self::VectorPitch => state.lift_controls.vector_pitch_actual = value,
            Self::VectorYaw => state.lift_controls.vector_yaw_actual = value,
            Self::Conversion => state.lift_controls.conversion_actual = value,
            Self::Collective => state.lift_controls.collective_actual = value,
            Self::Rotor => {
                state.engine = true;
                state.throttle = 0.5;
                // Short sub-revolution samples of the runtime's fixed-tick
                // phase, and of a rotorcraft's turned rotor.
                state.ticks = (value * 8.).round() as u64;
                state.lift_controls.drive.rotor_turns = state.ticks as f64 * tore_sim::flight::DT;
            }
            Self::Sweep => state.speed = 400. + value * 1600.,
            Self::GunHeading => state
                .gun_aim
                .iter_mut()
                .for_each(|aim| aim[0] = -0.5 + value * 0.1),
            Self::GunElevation => state
                .gun_aim
                .iter_mut()
                .for_each(|aim| aim[1] = value * 0.2),
            Self::Exhaust => state.exhaust = value,
        }
    }
    fn expectation(self, id: AircraftId, state: &State) -> Expectation {
        use AircraftId as Id;
        let helicopter = matches!(id, Id::Ah64 | Id::Mi24 | Id::Ch47);
        match self {
            Self::Rudder if id == Id::Ch47 => Expectation::Required,
            Self::Rudder | Self::Flaps if helicopter => Expectation::Unknown,
            // F15E-3 (2026-11-10): the F-15E has no rudder motion (John's
            // decision of the same day; the source has no rudder geometry and
            // the fin is one fixed plate), so the pedals must not move anything.
            // Its stabilators, ailerons and flaps are `Required` below.
            Self::Rudder if id == Id::F15E => Expectation::Unsupported,
            // SU34-3 (coordinator decision 2026-11-15, the F-15E's precedent):
            // the Su-34's fins are one plate a side with no rudder face and no
            // state word, so the pedals must not move anything. Its canards,
            // tailerons, outer ailerons and flaps are `Required` below.
            Self::Rudder if id == Id::Su34 => Expectation::Unsupported,
            // MF1-3: the Mirage F1's source has no flap panel (its one
            // trailing-edge panel per wing is the aileron), so the flap lever
            // moves nothing and the probe requires that it stays that way.
            Self::Flaps if id == Id::Mf1 => Expectation::Unsupported,
            // B52-3 (decision 11, John 2026-11-15): no drawn roll surface (the
            // real jet rolls with spoilerons the shape does not draw), so the
            // aileron moves nothing and the probe requires that it stays that
            // way. The stabilizer is the elevator, the rudder and the two inboard
            // flap wedges are `Required` below.
            Self::Aileron if id == Id::B52 => Expectation::Unsupported,
            // T95-3 (coordinator decision, 2026-11-15): the Tu-95 shape has no
            // whole aileron or flap surface (the wing is one large facet a
            // side), so those levers move nothing and the probe requires that
            // they stay that way, as for the B-52's roll. The whole tailplane
            // is the elevator and the rudder strip is the rudder, both
            // `Required` below.
            Self::Aileron | Self::Flaps if id == Id::Tu95 => Expectation::Unsupported,
            // B2-3: the flying wing has no flap panel (its elevons are the
            // pitch and roll surfaces and the drag rudders the yaw and speed
            // brake), so the flap lever moves nothing and the probe requires
            // that it stays that way. The elevator and aileron are the
            // elevons and the rudder is the drag rudders, all `Required`.
            Self::Flaps if id == Id::B2 => Expectation::Unsupported,
            // B1B-3: the B-1B's flap strips droop (words 7b2e and 7b34's drooped
            // poses), its tailerons are the elevator and (with the spoilers)
            // the aileron, its rudder quad the rudder: all `Required` below.
            // F117-3 (decision 27, John 2026-11-15): the F-117's source has no
            // elevon, flap or aileron faces (the trailing edge is the aft edge
            // of whole wing facets), so those levers draw nothing and the probe
            // requires that they stay that way. Its elevator and rudder move the
            // two ruddervators (collective and differential), the gear and the
            // interim bay pose are `Required` below. It has no afterburner and no
            // airbrake word (brake and exhaust below).
            Self::Aileron | Self::Flaps if id == Id::F117 => Expectation::Unsupported,
            // VAR-3c (2026-12-18): MIG2V.SH draws no flap panel (each wing is one
            // facet) and no airbrake word, so the flap lever and the brake move
            // nothing and the probe requires that they stay that way. Its
            // stabilators are the elevator and, with the fitted differential,
            // the aileron; the fin's fitted rudder and the plume are `Required`.
            Self::Flaps if id == Id::Mig29v => Expectation::Unsupported,
            Self::Brake if id == Id::Mig29v => Expectation::Unsupported,
            Self::Elevator | Self::Rudder | Self::Aileron | Self::Flaps => Expectation::Required,
            Self::Gear if matches!(id, Id::Ah64 | Id::Ch47) => Expectation::Unsupported,
            Self::Gear => Expectation::Required,
            // PT enables the command, but whole-source review has not located
            // corresponding AC130 hook geometry. Keep that gap explicit.
            Self::Hook if id == Id::Ac130 => Expectation::Unknown,
            Self::Hook if state.hook_available() => Expectation::Required,
            Self::Hook => Expectation::Unsupported,
            // B52-4: the B-52 draws no airbrake (the real jet brakes with its
            // spoilers, which the shape does not draw), no afterburner and no
            // flame word, so brake and exhaust move nothing and must stay so.
            Self::Brake | Self::Exhaust if id == Id::B52 => Expectation::Unsupported,
            // T95-3: the Tu-95 draws no airbrake, no afterburner and no flame
            // word (the shape has one state word, the gear).
            Self::Brake | Self::Exhaust if id == Id::Tu95 => Expectation::Unsupported,
            Self::Brake | Self::Exhaust if id == Id::F117 => Expectation::Unsupported,
            // B1B-3: the spoilers (word 7b1c) are the speed brake and the roll
            // spoilers; the four plumes (word 7b10) are the afterburner.
            Self::Brake | Self::Exhaust if id == Id::B1b => Expectation::Required,
            // T26-3 (decision 5): the Tu-26's two belly plates are the bay
            // doors, not an airbrake, so the brake moves nothing; its plumes
            // (word 7880) are the exhaust below.
            Self::Brake if id == Id::Tu26 => Expectation::Unsupported,
            Self::Exhaust if id == Id::Tu26 => Expectation::Required,
            Self::Brake | Self::Exhaust
                if matches!(
                    id,
                    Id::F14
                        | Id::X31
                        // VAR-3b (2026-12-18): the X-31 and Rafale skins.
                        | Id::F31e
                        | Id::F31f
                        | Id::F31v
                        | Id::RafaleE
                        | Id::RafaleF
                        | Id::Mig23
                        | Id::F22
                        | Id::F22n
                        | Id::Faxx
                        | Id::F18
                        | Id::Rafale
                        | Id::Mig29
                        | Id::Su27
                        | Id::Su35
                        | Id::Su34
                        | Id::Mig21
                        | Id::Su35b
                        | Id::Su27v
                        | Id::Mig29v
                ) =>
            {
                Expectation::Required
            }
            Self::Brake
                if matches!(
                    id,
                    Id::A4E
                        | Id::Su25
                        | Id::A7
                        | Id::F4B
                        | Id::F4J
                        | Id::F4E
                        | Id::F4G
                        | Id::F15
                        | Id::F16C
                        | Id::F16A
                        | Id::F16e
                        | Id::F16f
                        | Id::Mig17
                        | Id::F104
                        | Id::Mig25
                        | Id::Mig31
                        | Id::M2000
                        | Id::M2000e
                        | Id::F15E
                        | Id::Gripen
                        | Id::F5E
                        | Id::F5ee
                        | Id::F5ev
                        | Id::Mf1
                        | Id::Tornado
                        | Id::TornadoClean
                        | Id::B2
                        // T160-3: the Tu-160's keel plates (word 7ffc) are drawn
                        // plates the brake lever drops, not an airbrake.
                        | Id::Tu160
                        | Id::F111
                ) =>
            {
                Expectation::Required
            }
            Self::Brake => Expectation::Unknown,
            // B52-3: the interim open-bay plates (word 7a20) were drawn at the
            // bay fraction; B52-5 (2026-11-15) replaced them with the fitted
            // bay: the belly cut into two doors and a lined recess.
            // B2-3: the same for the B-2's interim bay plates (word 6486).
            // Update (B2-5, 2026-11-15): the B-2's are real bay doors, cut from
            // its belly polygon and door panels, with a lined recess.
            Self::Bay
                if matches!(
                    id,
                    Id::F22
                        | Id::F22n
                        | Id::Faxx
                        | Id::F117
                        | Id::B2
                        | Id::B52
                        | Id::B1b
                        | Id::Tu26
                        // T160-5: the Tu-160's two fitted bays, cut from the
                        // belly skin with a lined recess.
                        | Id::Tu160
                        // F111-5: the F-111F's fitted bay doors and lining.
                        | Id::F111
                        // T95-3: the Tu-95 shape has no bay word; T95-5 (2026-11-16)
                        // adds the fitted belly bay and its doors.
                        | Id::Tu95
                ) =>
            {
                Expectation::Required
            }
            Self::Bay => Expectation::Unknown,
            Self::VectorPitch if matches!(id, Id::Av8 | Id::Yak141) => Expectation::Required,
            Self::VectorPitch | Self::VectorYaw
                if matches!(id, Id::X31 | Id::F31e | Id::F31f | Id::F31v) =>
            {
                Expectation::Required
            }
            Self::VectorPitch | Self::VectorYaw => Expectation::Unsupported,
            Self::Conversion if id == Id::V22 => Expectation::Required,
            Self::Conversion => Expectation::Unsupported,
            Self::Collective if matches!(id, Id::V22 | Id::Ah64 | Id::Mi24 | Id::Ch47) => {
                Expectation::Unknown
            }
            Self::Collective => Expectation::Unsupported,
            Self::Rotor
                if matches!(
                    id,
                    Id::C130
                        | Id::Ac130
                        | Id::E2
                        | Id::Tu95
                        | Id::V22
                        | Id::Ah64
                        | Id::Mi24
                        | Id::Ch47
                ) =>
            {
                Expectation::Required
            }
            Self::Rotor => Expectation::Unknown,
            Self::Sweep
                if matches!(
                    id,
                    Id::F14
                        | Id::Mig23
                        | Id::Tornado
                        | Id::TornadoClean
                        | Id::B1b
                        | Id::Tu160
                        | Id::F111
                        | Id::Tu26
                ) =>
            {
                Expectation::Required
            }
            Self::Sweep => Expectation::Unknown,
            Self::GunHeading | Self::GunElevation if id == Id::Ac130 => Expectation::Required,
            Self::GunHeading | Self::GunElevation => Expectation::Unsupported,
            Self::Exhaust
                if matches!(
                    id,
                    Id::A7
                        | Id::F4B
                        | Id::F4J
                        | Id::F4E
                        | Id::F4G
                        | Id::F15
                        | Id::F16C
                        | Id::F16A
                        | Id::F16e
                        | Id::F16f
                        | Id::F104
                        | Id::Mig17
                        | Id::Mig25
                        | Id::Mig31
                        | Id::M2000
                        | Id::M2000e
                        | Id::F15E
                        | Id::Gripen
                        | Id::F5E
                        | Id::F5ee
                        | Id::F5ev
                        | Id::Mf1
                        | Id::Tornado
                        | Id::TornadoClean
                        | Id::Tu160
                        | Id::F111
                ) =>
            {
                Expectation::Required
            }
            // B2-3: the B-2 has no afterburner and no flame word.
            Self::Exhaust if id == Id::B2 => Expectation::Unsupported,
            Self::Exhaust => Expectation::Unknown,
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
enum Expectation {
    Required,
    Unsupported,
    Unknown,
}
impl Expectation {
    fn name(self) -> &'static str {
        match self {
            Self::Required => "required",
            Self::Unsupported => "not-applicable",
            Self::Unknown => "unreviewed",
        }
    }
}

/// A helicopter's disks tilt as its rotors fly the stick (slice P7b): the
/// probe sweeps the drawn tilt range with the pilot's stick and pedals,
/// full travel reaching the drawing's bound. Aft stick tilts the disks aft,
/// right stick right; the CH-47's pedals tilt its front disk right and its
/// rear left for a right yaw. The V-22's proprotors keep their shafts here.
pub(crate) fn cyclic(state: &mut State) {
    use crate::variety_rotors::{
        SINGLE_ROTOR_TILT_LIMIT, TANDEM_DIFFERENTIAL_TILT_LIMIT, TANDEM_TILT_LIMIT,
    };
    use tore_sim::models::variety::{LiftKind, RotorLayout};
    let Some(lift) = state.model().powered_lift() else {
        return;
    };
    let (Some(rotor), LiftKind::Helicopter) = (lift.rotor, lift.kind) else {
        return;
    };
    let (pitch, roll, yaw) = (
        state.elevator.clamp(-1., 1.),
        state.aileron.clamp(-1., 1.),
        state.rudder.clamp(-1., 1.),
    );
    if matches!(rotor.layout, RotorLayout::Tandem { .. }) {
        let [long, lat] = TANDEM_TILT_LIMIT;
        let opposite = TANDEM_DIFFERENTIAL_TILT_LIMIT[1];
        for (k, side) in [1., -1.].into_iter().enumerate() {
            state.lift_controls.rotors[k].tilt =
                [-pitch * long, roll * lat + side * yaw * opposite];
        }
    } else {
        let [long, lat] = SINGLE_ROTOR_TILT_LIMIT;
        state.lift_controls.rotors[0].tilt = [-pitch * long, roll * lat];
    }
}

/// The moving parts at the physical angles a reviewer checks (VTOL overhaul
/// slice P7b), one contact sheet row each in `moving-parts.ppm`, named in
/// `moving-parts.txt`: the V-22's nacelles at 0, 45 and 90 degrees, the
/// AV-8's and Yak-141's nozzles at 0, 90 and 100, and a helicopter's disks
/// level, tilted forward and tilted right by the drawing's bound. Nothing for
/// other aircraft.
fn moving_parts(airframe: &Airframe, neutral: &State, out: &Path) -> AppResult<()> {
    use crate::variety_rotors::{SINGLE_ROTOR_TILT_LIMIT, TANDEM_TILT_LIMIT};
    let id = airframe.profile.id;
    let poses: Vec<(String, State)> = match id {
        AircraftId::V22 => [0., 45., 90.]
            .map(|degrees| {
                let mut s = neutral.clone();
                s.lift_controls.conversion_actual = degrees
                    / s.nacelle_range_degrees()
                        .unwrap_or(tore_sim::models::variety::V22_NACELLE_RANGE_DEGREES);
                (format!("nacelles {:.1} degrees", s.nacelle_degrees()), s)
            })
            .into(),
        AircraftId::Av8 | AircraftId::Yak141 => [0., 90., 100.]
            .map(|degrees| {
                let mut s = neutral.clone();
                // The nozzles' full travel (the PT's stop, 100 degrees).
                s.lift_controls.vector_pitch_actual = 1.;
                let range = s.nozzle_degrees().max(1.);
                s.lift_controls.vector_pitch_actual = degrees / range;
                (format!("nozzles {:.1} degrees", s.nozzle_degrees()), s)
            })
            .into(),
        AircraftId::Ah64 | AircraftId::Mi24 | AircraftId::Ch47 => {
            let limit = if id == AircraftId::Ch47 {
                TANDEM_TILT_LIMIT
            } else {
                SINGLE_ROTOR_TILT_LIMIT
            };
            [
                ("level", [0., 0.]),
                ("forward", [limit[0], 0.]),
                ("right", [0., limit[1]]),
            ]
            .map(|(name, tilt)| {
                let mut s = neutral.clone();
                s.lift_controls.rotors = [tore_sim::flight::powered::state::Rotor {
                    tilt,
                    ..Default::default()
                }; 2];
                (
                    format!("disks {name}, tilt {:.2} / {:.2} rad", tilt[0], tilt[1]),
                    s,
                )
            })
            .into()
        }
        _ => return Ok(()),
    };
    let original = airframe.animation_faces(neutral);
    let faces: Vec<Vec<Face>> = poses
        .iter()
        .map(|(_, s)| airframe.animation_faces(s))
        .collect();
    contact_sheet(&out.join("moving-parts.ppm"), &original, &faces)?;
    let names: Vec<&str> = poses.iter().map(|(name, _)| name.as_str()).collect();
    fs::write(
        out.join("moving-parts.txt"),
        format!(
            "Rows of moving-parts.ppm (columns: top, side, front):\n{}\n",
            names.join("\n")
        ),
    )?;
    Ok(())
}

/// Write an aircraft's sweep evidence without constructing a window or renderer.
/// Missing required movement fails after writing the report and contact sheets.
/// The aircraft whose reviewed probe checks a variant with the same shape runs
/// (VAR-2, 2026-12-18): the F-15J the F-15C's, the A-7A the A-7E's and the
/// F/A-18C the F/A-18D's. Every other aircraft runs its own.
fn shared_rig_identity(id: AircraftId) -> AircraftId {
    match id {
        AircraftId::F15j => AircraftId::F15,
        AircraftId::A7v => AircraftId::A7,
        AircraftId::F18c => AircraftId::F18,
        other => other,
    }
}

pub(crate) fn run(data: &BTreeMap<String, Vec<u8>>, id: AircraftId, out: &Path) -> AppResult<()> {
    fs::create_dir_all(out)?;
    let airframe = Airframe::load(data, id)?;
    // VAR-2 (2026-12-18): the F-15J, the A-7A and the F/A-18C share their
    // base's shape and rig, so they run the base's reviewed sweeps and checks
    // under their own identity; the report names the variant ([`reported`]).
    let reported = id;
    let id = shared_rig_identity(id);
    let mut neutral = State::new(&airframe.profile, [0.; 3])?;
    // Inspect the actual loaded aircraft state before selecting mesh poses.
    // Fixed visible wheels must also be down for authoritative contact.
    if matches!(id, AircraftId::Ah64 | AircraftId::Ch47) {
        let mut fixed = neutral.clone();
        let initial_down = fixed.gear_down && fixed.gear == 1.;
        fixed.command(tore_sim::flight::PilotCommand::Toggle(
            tore_sim::flight::Switch::Gear,
        ));
        fixed.command(tore_sim::flight::PilotCommand::Set(
            tore_sim::flight::Switch::Gear,
            false,
        ));
        if !initial_down || !fixed.gear_down || fixed.gear != 1. {
            return Err("fixed rotorcraft gear is inconsistent with the visible wheels".into());
        }
    }
    // Isolate F14 controls at the existing unswept threshold. Its ordinary
    // 450-knot start is already swept, and flap demand also changes that sweep.
    // The separate coupled sweep/flap grid covers that interaction explicitly.
    if id == AircraftId::F14 {
        neutral.speed = 400. * 1.68781;
    }
    // The Tornado's wing sweeps with speed (TOR-3), so its controls are isolated
    // below the 250 knot sweep threshold; the sweep schedule and the coupled
    // sweep/flap grid cover that interaction explicitly.
    if id.source() == AircraftId::Tornado || id == AircraftId::F111 || id == AircraftId::Tu26 {
        neutral.speed = 200. * 1.68781;
    }
    // The Tu-26's wing sweeps from 300 knots (T26-3), so its controls are
    // isolated at 200 knots too (with the F-111F's, F111-3).
    // The B-1B's wing sweeps with speed from 280 knots (B1B-3) and the
    // Tu-160's too (T160-3, the 250 knot detent), so their controls are
    // isolated below that; the sweep grids cover the interaction.
    if matches!(id, AircraftId::B1b | AircraftId::Tu160) {
        neutral.speed = 200. * 1.68781;
    }
    neutral.engine = false;
    neutral.exhaust = 0.;
    neutral.gear = 0.;
    neutral.flaps = 0.;
    neutral.brake = 0.;
    neutral.hook = 0.;
    neutral.bay = 0.;
    neutral.elevator = 0.;
    neutral.rudder = 0.;
    neutral.aileron = 0.;
    neutral.lift_controls.vector_pitch_actual = 0.;
    neutral.lift_controls.vector_yaw_actual = 0.;
    neutral.lift_controls.conversion_actual = 0.;
    neutral.gun_aim = [[-0.5, 0.]; 3];
    neutral.ticks = 0;
    let base = airframe.animation_faces(&neutral);
    let scale = airframe.animation_scale();
    let source_bytes = data
        .get(&airframe.profile.shape)
        .ok_or_else(|| format!("missing {}", airframe.profile.shape))?;
    let raw = tore_formats::shape::Shape::parse(source_bytes)?;
    // A sibling's faces are named by its base rig's addresses (VAR-3a).
    let raw = match crate::variant_rebase::for_id(id) {
        Some(rb) => rb.shape(raw),
        None => raw,
    };
    let a4e_sources = if id == AircraftId::A4E {
        Some(a4e::Sources::load(
            source_bytes,
            data.get("_A4.PIC").ok_or("missing A4E atlas")?,
        )?)
    } else {
        None
    };
    let f14_sources = if id == AircraftId::F14 {
        Some(f14::Sources::load(
            source_bytes,
            data.get("_F14.PIC").ok_or("missing F14 atlas")?,
        )?)
    } else {
        None
    };
    let mig23_sources = if id == AircraftId::Mig23 {
        Some(mig23::Sources::load(source_bytes)?)
    } else {
        None
    };
    let x31_sources = if id == AircraftId::X31 {
        Some(x31::Sources::load(
            source_bytes,
            data.get("_F31.PIC").ok_or("missing X31 atlas")?,
        )?)
    } else {
        None
    };
    let f22_sources = if matches!(id, AircraftId::F22 | AircraftId::F22n | AircraftId::Faxx) {
        Some(f22::Sources::load(id, source_bytes)?)
    } else {
        None
    };
    let su25_sources = if id == AircraftId::Su25 {
        Some(su25::Sources::load(source_bytes)?)
    } else {
        None
    };
    let b747_sources = if id == AircraftId::B747 {
        Some(b747::Sources::load(source_bytes)?)
    } else {
        None
    };
    let e2_sources = if id == AircraftId::E2 {
        Some(e2::Sources::load(source_bytes)?)
    } else {
        None
    };
    let rafale_sources = if id == AircraftId::Rafale {
        Some(rafale::Sources::load(source_bytes)?)
    } else {
        None
    };
    let f18_sources = if id == AircraftId::F18 {
        Some(f18::Sources::load(
            source_bytes,
            data.get("_F18.PIC").ok_or("missing F18 source atlas")?,
        )?)
    } else {
        None
    };
    let il76_sources = if id == AircraftId::Il76 {
        Some(il76::Sources::load(source_bytes)?)
    } else {
        None
    };
    let awacs_sources = if id == AircraftId::E3 {
        Some(awacs::Sources::load(source_bytes)?)
    } else {
        None
    };
    let a10_sources = if id == AircraftId::A10 {
        Some(a10::Sources::load(
            source_bytes,
            data.get("_A10.PIC").ok_or("missing A10 source atlas")?,
        )?)
    } else {
        None
    };
    let ac130_sources = if id == AircraftId::Ac130 {
        Some(ac130::Sources::load(source_bytes)?)
    } else {
        None
    };
    let mi24_sources = if id == AircraftId::Mi24 {
        Some(mi24::Sources::load(source_bytes)?)
    } else {
        None
    };
    let c130_sources = if id == AircraftId::C130 {
        Some(c130::Sources::load(source_bytes)?)
    } else {
        None
    };
    let a310_sources = if id == AircraftId::A310 {
        Some(a310::Sources::load(source_bytes)?)
    } else {
        None
    };
    let f15_sources = if id == AircraftId::F15 {
        Some(f15::Sources::load(source_bytes)?)
    } else {
        None
    };
    let mig17_sources = if id == AircraftId::Mig17 {
        Some(mig17::Sources::load(source_bytes)?)
    } else {
        None
    };
    write_obj(&out.join("source-neutral.obj"), &raw.faces)?;
    write_obj(&out.join("runtime-neutral.obj"), &base)?;
    contact_sheet(
        &out.join("neutral-vs-source.ppm"),
        &raw.faces,
        std::slice::from_ref(&base),
    )?;
    let scope = if matches!(
        id,
        AircraftId::A4E
            | AircraftId::A7
            | AircraftId::Av8
            | AircraftId::A10
            | AircraftId::A310
            | AircraftId::C130
            | AircraftId::Ac130
            | AircraftId::E3
            | AircraftId::F18
            | AircraftId::F14
            | AircraftId::X31
            | AircraftId::Mig23
            | AircraftId::F22
            | AircraftId::F22n
            | AircraftId::Faxx
            | AircraftId::Rafale
            | AircraftId::Yak141
            | AircraftId::V22
            | AircraftId::Il76
            | AircraftId::E2
            | AircraftId::B747
            | AircraftId::Mig29
            | AircraftId::Mig21
            | AircraftId::Su25
            | AircraftId::Su27
            | AircraftId::Su35
            | AircraftId::Ah64
            | AircraftId::Mi24
            | AircraftId::Ch47
            | AircraftId::F4B
            | AircraftId::F4J
            | AircraftId::F4E
            | AircraftId::F4G
            | AircraftId::F15
            | AircraftId::F16C
            | AircraftId::F16A
            | AircraftId::F16e
            | AircraftId::F16f
            | AircraftId::F104
            | AircraftId::Mig17
            | AircraftId::Mig25
            | AircraftId::Mig31
            | AircraftId::M2000
            | AircraftId::M2000e
            | AircraftId::F15E
            | AircraftId::Gripen
            | AircraftId::F5E
            | AircraftId::F5ee
            | AircraftId::F5ev
            | AircraftId::Mf1
            | AircraftId::Tornado
            | AircraftId::TornadoClean
            | AircraftId::B52
            | AircraftId::B2
            | AircraftId::B1b
            | AircraftId::F117
            | AircraftId::Tu160
            | AircraftId::F111
            | AircraftId::Tu26
            | AircraftId::Tu95
            | AircraftId::Su34
            // VAR-3b (2026-12-18): the X-31 and Rafale skins.
            | AircraftId::F31e
            | AircraftId::F31f
            | AircraftId::F31v
            | AircraftId::RafaleE
            | AircraftId::RafaleF
            // VAR-3c (2026-12-18): the Su-35, Su-27 and MiG-29 siblings.
            | AircraftId::Su35b
            | AircraftId::Su27v
            | AircraftId::Mig29v
    ) {
        "reviewed-controls-and-attachments"
    } else {
        "motion-survey"
    };
    let mut report = format!(
        "{{\"selection_key\":\"{}\",\"aircraft\":\"{}\",\"shape\":\"{}\",\"source_units_to_feet\":{scale},\"validation_scope\":\"{scope}\",\"neutral_faces\":{},\"controls\":[",
        reported.selection_key(),
        reported.pt(),
        airframe.profile.shape,
        base.len()
    );
    let mut notes = format!(
        "{} headless animation sweep\nActual Airframe::animation_faces output; no camera, texture shading or renderer.\nRows: sample values in ascending order. Columns: top (X,Y), side (Y,Z), rear (X,Z).\nGrey: unchanged. Orange: moved or newly visible. Pale blue: reference outline.\nCandidate seam gaps are measured only among vertices coincident in the reference pose.\nThey include intentional moving/fixed boundaries and require source review.\nAll geometry distances in JSON are feet. OBJ vertices retain source coordinates.\n\ncontrol expectation status reversible intermediate_unique\n",
        reported.selection_key()
    );
    writeln!(
        notes,
        "Validation scope: {scope}. A motion survey does not accept unreviewed articulation."
    )?;
    let mut failures = Vec::new();
    notes.push_str("Exhaust sweeps the source flame geometry demand directly. It does not test or grant afterburner capability.\n");
    if id == AircraftId::A7 {
        notes.push_str("A7 is non-afterburning. Its fixed fin end strips and flap-adjacent fixed fairings retain their source positions. Their reviewed non-hinge control clearances are reported separately from unresolved seam candidates.\n");
    }
    notes.push('\n');
    for (index, control) in Control::ALL.into_iter().enumerate() {
        let expectation = control.expectation(id, &neutral);
        let mut values = control.values();
        if is_x31_family(id) && matches!(control, Control::VectorPitch | Control::VectorYaw) {
            values = vec![-1., -0.5, 0., 0.5, 1.];
        }
        if (scope == "reviewed-controls-and-attachments" && matches!(control, Control::Gear))
            || (matches!(id, AircraftId::F14 | AircraftId::A4E) && matches!(control, Control::Hook))
        {
            values.insert(1, 1e-6);
        }
        if id == AircraftId::Mig17 && matches!(control, Control::Gear) {
            // Retain the former connector crossover as a regression sample.
            values.push(1. - 2. / 8.8);
            values.sort_by(f64::total_cmp);
        }
        let poses: Vec<_> = values
            .iter()
            .map(|value| {
                let mut state = neutral.clone();
                if is_x31_family(id) && matches!(control, Control::VectorPitch | Control::VectorYaw)
                {
                    // Prototype assistance uses signed angular-rate demand,
                    // independently of powered-lift lever controls.
                    state.auxiliary_rates[1] = if matches!(control, Control::VectorPitch) {
                        value * std::f64::consts::FRAC_PI_2
                    } else {
                        0.
                    };
                    state.auxiliary_rates[2] = if matches!(control, Control::VectorYaw) {
                        value * std::f64::consts::FRAC_PI_2
                    } else {
                        0.
                    };
                } else {
                    control.apply(&mut state, *value);
                }
                airframe.animation_faces(&state)
            })
            .collect();
        // A visible endpoint gives hidden/retracted devices their own stable vertex map.
        let reference = if matches!(
            control,
            Control::Gear | Control::Brake | Control::Hook | Control::Bay | Control::Exhaust
        ) {
            &poses[poses.len() - 1]
        } else {
            &base
        };
        let mut metrics: Vec<_> = poses
            .iter()
            .map(|pose| measure(reference, pose, scale))
            .collect();
        if id == AircraftId::A7 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                a7_reviewed_checks(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if matches!(
            id,
            AircraftId::F4B | AircraftId::F4J | AircraftId::F4E | AircraftId::F4G
        ) {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                f4::check(
                    id,
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Yak141 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                yak141::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::V22 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                v22::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Mig21 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                mig21::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Mig29 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                mig29::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Su35 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                su35::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        for (own, check) in [
            (AircraftId::Su35b, su35b::check as ProbeCheck),
            (AircraftId::Su27v, su27v::check as ProbeCheck),
            (AircraftId::Mig29v, mig29v::check as ProbeCheck),
        ] {
            if id == own {
                for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                    check(
                        control,
                        *value,
                        (&raw.faces, reference, pose),
                        scale,
                        metric,
                    );
                }
            }
        }
        if id == AircraftId::Su34 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                su34::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Su27 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                su27::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if let Some(source) = &a4e_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                a4e::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &f14_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                f14::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &x31_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                x31::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &mig23_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                mig23::check(
                    source,
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if let Some(source) = &f22_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                f22::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &su25_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                su25::check(
                    source,
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if let Some(source) = &b747_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                b747::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &e2_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                e2::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &rafale_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                rafale::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &f18_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                f18::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &il76_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                il76::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &awacs_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                awacs::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &a10_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                a10::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &ac130_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                ac130::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &mi24_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                mi24::check(control, *value, pose, scale, source, metric);
            }
        }
        if let Some(source) = &c130_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                c130::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &a310_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                a310::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if let Some(source) = &f15_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                f15::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if id == AircraftId::Av8 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                av8::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if matches!(
            id,
            AircraftId::F16C | AircraftId::F16A | AircraftId::F16e | AircraftId::F16f
        ) {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                f16::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if let Some(source) = &mig17_sources {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                mig17::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    source,
                    metric,
                );
            }
        }
        if id == AircraftId::F104 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                f104::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Mig25 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                mig25::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if matches!(id, AircraftId::M2000 | AircraftId::M2000e) {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                m2000::check(
                    id,
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::F117 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                f117::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::F15E {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                f15e::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Gripen {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                gripen::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if matches!(id, AircraftId::F5E | AircraftId::F5ee | AircraftId::F5ev) {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                f5e::check(
                    id,
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Mf1 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                mf1::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id.source() == AircraftId::Tornado {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                tornado::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::F111 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                f111::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::B52 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                b52::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::B1b {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                b1b::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::B2 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                b2::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Tu160 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                tu160::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Tu26 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                tu26::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Tu95 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                tu95::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if variants::covers(id) {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                variants::check(
                    id,
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        if id == AircraftId::Mig31 {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                mig31::check(
                    control,
                    *value,
                    (&raw.faces, reference, pose),
                    scale,
                    metric,
                );
            }
        }
        for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
            rotorcraft::check(id, control, *value, reference, pose, scale, metric);
        }
        if matches!(control, Control::Hook) {
            for ((value, pose), metric) in values.iter().zip(&poses).zip(&mut metrics) {
                hook_stow_direction(*value, reference, pose, scale, metric);
            }
        }
        let moved = poses
            .iter()
            .any(|pose| geometry_hash(pose) != geometry_hash(&base));
        let all_finite = metrics.iter().all(|metric| metric.finite);
        let reversible = geometry_hash(&base) == geometry_hash(&airframe.animation_faces(&neutral));
        let unique = poses
            .iter()
            .map(|pose| geometry_hash(pose))
            .collect::<std::collections::BTreeSet<_>>()
            .len();
        let status = match (moved, expectation) {
            (true, Expectation::Unsupported) => "unexpected-motion",
            (true, _) => "moved",
            (false, Expectation::Required) => "missing",
            (false, Expectation::Unsupported) => "not-applicable",
            (false, Expectation::Unknown) => "unreviewed",
        };
        let failed = !all_finite
            || !reversible
            || (expectation == Expectation::Unsupported && moved)
            || (expectation == Expectation::Required && (!moved || unique < 3))
            || metrics.iter().any(|metric| {
                metric.reviewed_anchor_missing
                    || metric.max_reviewed_anchor_gap > EPSILON
                    || metric.max_reviewed_skin_gap > EPSILON
                    || metric.reviewed_direction_failures != 0
                    || metric.reviewed_neutral_mismatch
                    || metric.reviewed_wheel_failed
                    || metric.reviewed_rigid_panel_error > EPSILON
                    || !metric.new_planar_crossings.is_empty()
            });
        if failed {
            failures.push(format!("{}: status={status}, finite={all_finite}, reversible={reversible}, unique={unique}, anchor_missing={}, anchor_gap_ft={}, skin_gap_ft={}, direction_failures={}, neutral_mismatch={}, wheel_failed={}, new_planar_crossings={}, rigid_panel_error_ft={}", control.name(), metrics.iter().any(|m| m.reviewed_anchor_missing), metrics.iter().map(|m| m.max_reviewed_anchor_gap).fold(0_f32, f32::max), metrics.iter().map(|m| m.max_reviewed_skin_gap).fold(0_f32, f32::max), metrics.iter().map(|m| m.reviewed_direction_failures).sum::<usize>(), metrics.iter().any(|m| m.reviewed_neutral_mismatch), metrics.iter().any(|m| m.reviewed_wheel_failed), metrics.iter().map(|m| m.new_planar_crossings.len()).sum::<usize>(), metrics.iter().map(|m| m.reviewed_rigid_panel_error).fold(0_f32, f32::max)));
        }
        writeln!(
            notes,
            "{} {} {status} {reversible} {unique}",
            control.name(),
            expectation.name()
        )?;
        if index != 0 {
            report.push(',');
        }
        write!(
            report,
            "{{\"control\":\"{}\",\"expectation\":\"{}\",\"status\":\"{status}\",\"checks_passed\":{},\"reversible\":{reversible},\"distinct_poses\":{unique},\"samples\":[",
            control.name(),
            expectation.name(),
            !failed
        )?;
        for (sample, ((value, pose), metric)) in values.iter().zip(&poses).zip(&metrics).enumerate()
        {
            if sample != 0 {
                report.push(',');
            }
            write!(report, "{{\"value\":{value},")?;
            metric.json(&mut report)?;
            report.push('}');
            if metric.finite {
                write_obj(&out.join(format!("{}-{sample}.obj", control.name())), pose)?;
            }
        }
        report.push_str("]}");
        contact_sheet(
            &out.join(format!("{}.ppm", control.name())),
            reference,
            &poses,
        )?;
    }
    if id == AircraftId::Yak141 {
        failures.extend(yak141::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::V22 {
        failures.extend(v22::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Mig21 {
        failures.extend(mig21::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Mig29 {
        failures.extend(mig29::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Su35 {
        failures.extend(su35::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Su27 {
        failures.extend(su27::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Su34 {
        failures.extend(su34::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Su35b {
        failures.extend(su35b::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Su27v {
        failures.extend(su27v::combinations(&airframe, &neutral, out)?);
    }
    if let Some(source) = &a4e_sources {
        failures.extend(a4e::combinations(source, &airframe, &neutral, out)?);
    }
    if let Some(source) = &f14_sources {
        failures.extend(f14::combinations(source, &airframe, &neutral, out)?);
    }
    if id == AircraftId::Ac130 {
        failures.extend(ac130::sight_poses(&airframe, &neutral, out)?);
    }
    if let Some(source) = &x31_sources {
        failures.extend(x31_combinations(
            &airframe, &neutral, &raw.faces, out, source,
        )?);
    }
    // VAR-3b (2026-12-18): the X-31 and Rafale skins' own combined grids.
    failures.extend(variants::combinations(id, &airframe, &neutral, out)?);
    if let Some(source) = &mig23_sources {
        failures.extend(mig23::combinations(source, &airframe, &neutral, out)?);
    }
    if let Some(source) = &f22_sources {
        failures.extend(f22::combinations(&airframe, &neutral, out, source)?);
    }
    if let Some(source) = &su25_sources {
        failures.extend(su25::combinations(source, &airframe, &neutral, out)?);
    }
    if let Some(source) = &b747_sources {
        failures.extend(b747::combinations(&airframe, &neutral, out, source)?);
    }
    if let Some(source) = &e2_sources {
        failures.extend(e2::combinations(&airframe, &neutral, out, source)?);
    }
    if let Some(source) = &rafale_sources {
        failures.extend(rafale::combinations(&airframe, &neutral, out, source)?);
    }
    if let Some(source) = &il76_sources {
        failures.extend(il76::combinations(&airframe, &neutral, out, source)?);
    }
    if let Some(source) = &awacs_sources {
        failures.extend(awacs::combinations(&airframe, &neutral, out, source)?);
    }
    if id == AircraftId::Av8 {
        failures.extend(av8::combinations(&airframe, &neutral, out)?);
    }
    if matches!(
        id,
        AircraftId::F16C | AircraftId::F16A | AircraftId::F16e | AircraftId::F16f
    ) {
        failures.extend(f16::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::F104 {
        failures.extend(f104::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Mig25 {
        failures.extend(mig25::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::B52 {
        failures.extend(b52::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Tu95 {
        failures.extend(tu95::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Mig31 {
        failures.extend(mig31::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::F117 {
        failures.extend(f117::combinations(&airframe, &neutral, out)?);
    }
    if matches!(id, AircraftId::M2000 | AircraftId::M2000e) {
        failures.extend(m2000::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::F15E {
        failures.extend(f15e::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Gripen {
        failures.extend(gripen::combinations(&airframe, &neutral, out)?);
    }
    if matches!(id, AircraftId::F5E | AircraftId::F5ee | AircraftId::F5ev) {
        failures.extend(f5e::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Mf1 {
        failures.extend(mf1::combinations(&airframe, &neutral, out)?);
    }
    if id.source() == AircraftId::Tornado {
        failures.extend(tornado::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::B2 {
        failures.extend(b2::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::B1b {
        failures.extend(b1b::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Tu160 {
        failures.extend(tu160::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::F111 {
        failures.extend(f111::combinations(&airframe, &neutral, out)?);
    }
    if id == AircraftId::Tu26 {
        failures.extend(tu26::combinations(&airframe, &neutral, out)?);
    }
    failures.extend(rotorcraft::combinations(&airframe, &neutral, out)?);
    moving_parts(&airframe, &neutral, out)?;
    report.push_str("]}\n");
    fs::write(out.join("report.json"), report)?;
    fs::write(out.join("index.txt"), notes)?;
    println!(
        "animation probe {}: {} neutral faces, {} required/check failures; {}",
        reported.selection_key(),
        base.len(),
        failures.len(),
        out.display()
    );
    if !failures.is_empty() {
        return Err(format!("animation probe failures: {}", failures.join("; ")).into());
    }
    Ok(())
}

type FaceKey = (usize, usize);
fn keyed(faces: &[Face]) -> BTreeMap<FaceKey, &Face> {
    let mut occurrences = BTreeMap::new();
    faces
        .iter()
        .map(|face| {
            let ordinal = occurrences.entry(face.address).or_insert(0);
            let key = (face.address, *ordinal);
            *ordinal += 1;
            (key, face)
        })
        .collect()
}
fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
}
fn finite(faces: &[Face]) -> bool {
    faces.iter().all(|face| {
        face.positions.iter().flatten().all(|v| v.is_finite())
            && face.normal.is_none_or(|n| n.iter().all(|v| v.is_finite()))
    })
}
fn geometry_hash(faces: &[Face]) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for face in faces {
        for value in std::iter::once(face.address as u64)
            .chain(std::iter::once(face.positions.len() as u64))
            .chain(
                face.positions
                    .iter()
                    .flatten()
                    .map(|v| u64::from(v.to_bits())),
            )
        {
            hash = (hash ^ value).wrapping_mul(0x100000001b3);
        }
    }
    hash
}
#[derive(Default)]
struct Metrics {
    finite: bool,
    new_planar_crossings: Vec<FaceKey>,
    changed: Vec<FaceKey>,
    added: usize,
    removed: usize,
    topology_changes: usize,
    moved_vertices: usize,
    sides: [usize; 3],
    hook_lift: Option<f32>,
    max_displacement: f32,
    max_edge_change: f32,
    max_coincident_skin_gap: f32,
    max_reviewed_skin_gap: f32,
    max_reviewed_anchor_gap: f32,
    reviewed_anchor_missing: bool,
    reviewed_direction_failures: usize,
    reviewed_neutral_mismatch: bool,
    reviewed_control_z_delta: [f32; 2],
    reviewed_min_wheel_gap: Option<f32>,
    reviewed_wheel_rigidity_error: f32,
    reviewed_rigid_panel_error: f32,
    reviewed_wheel_failed: bool,
    seams: Vec<Seam>,
}
struct Seam {
    point: [f32; 3],
    gap: f32,
    addresses: Vec<usize>,
    reviewed_boundary: bool,
}
fn measure(reference: &[Face], pose: &[Face], scale: f32) -> Metrics {
    let before = keyed(reference);
    let after = keyed(pose);
    let mut metric = Metrics {
        finite: finite(pose),
        ..Metrics::default()
    };
    metric.removed = before.keys().filter(|key| !after.contains_key(key)).count();
    for (key, face) in &after {
        if planar_crossing(face, scale)
            && before
                .get(key)
                .is_none_or(|old| !planar_crossing(old, scale))
        {
            metric.new_planar_crossings.push(*key);
        }
        let Some(old) = before.get(key) else {
            metric.added += 1;
            continue;
        };
        if old.positions.len() != face.positions.len() {
            metric.topology_changes += 1;
            continue;
        }
        let mut changed = false;
        for (&a, &b) in old.positions.iter().zip(&face.positions) {
            let d = distance(a, b) * scale;
            metric.max_displacement = metric.max_displacement.max(d);
            if d > EPSILON {
                changed = true;
                metric.moved_vertices += 1;
            }
        }
        if changed {
            metric.changed.push(*key);
            let x = old.positions.iter().map(|point| point[0]).sum::<f32>()
                / old.positions.len() as f32;
            metric.sides[if x < -EPSILON {
                0
            } else if x > EPSILON {
                2
            } else {
                1
            }] += 1;
        }
        // Rigidity evidence is per polygon, including its diagonals, not just boundary edges.
        for i in 0..face.positions.len() {
            for j in i + 1..face.positions.len() {
                metric.max_edge_change = metric.max_edge_change.max(
                    (distance(face.positions[i], face.positions[j])
                        - distance(old.positions[i], old.positions[j]))
                    .abs()
                        * scale,
                );
            }
        }
    }
    if metric.finite && finite(reference) {
        metric.seams = shared_vertex_gaps(&before, &after, scale);
        metric.max_coincident_skin_gap = coincident_skin_gap(&before, &after, scale);
    }
    metric
}
/// A hook closing from its source deployed pose must raise its lowest moving
/// point. Attachment checks alone would accept a blade swinging farther down.
fn hook_stow_direction(
    value: f64,
    reference: &[Face],
    pose: &[Face],
    scale: f32,
    metric: &mut Metrics,
) {
    if !(0. ..1.).contains(&value) || value == 0. || metric.changed.is_empty() {
        return;
    }
    let before = keyed(reference);
    let after = keyed(pose);
    let lowest = |faces: &BTreeMap<FaceKey, &Face>| {
        metric
            .changed
            .iter()
            .filter_map(|key| faces.get(key))
            .flat_map(|face| face.positions.iter())
            .map(|p| p[2])
            .reduce(f32::min)
    };
    if let (Some(a), Some(b)) = (lowest(&before), lowest(&after)) {
        let lift = (b - a) * scale;
        metric.hook_lift = Some(lift);
        if lift <= EPSILON {
            metric.reviewed_direction_failures += 1;
        }
    }
}
/// Proper edge crossings in a planar polygon, measured independently of its
/// stored normal (a bowtie can have a zero Newell normal). Non-planar surfaces
/// remain a separate diagnostic; an orthographic overlap alone is not a 3D crossing.
pub(crate) fn planar_crossing(face: &Face, scale: f32) -> bool {
    let points = &face.positions;
    if points.len() < 4 || !points.iter().flatten().all(|x| x.is_finite()) {
        return false;
    }
    let origin = points[0].map(f64::from);
    let mut normal = None;
    for i in 1..points.len() - 1 {
        let a: [f64; 3] = std::array::from_fn(|k| f64::from(points[i][k]) - origin[k]);
        let b: [f64; 3] = std::array::from_fn(|k| f64::from(points[i + 1][k]) - origin[k]);
        let n = [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ];
        let length = n.iter().map(|v| v * v).sum::<f64>().sqrt();
        if length > 1e-10 {
            normal = Some(n.map(|v| v / length));
            break;
        }
    }
    let Some(normal) = normal else {
        return false;
    };
    if points.iter().any(|p| {
        (0..3)
            .map(|i| (f64::from(p[i]) - origin[i]) * normal[i])
            .sum::<f64>()
            .abs()
            * f64::from(scale)
            > f64::from(EPSILON)
    }) {
        return false;
    }
    let axis = (0..3)
        .max_by(|a, b| normal[*a].abs().total_cmp(&normal[*b].abs()))
        .unwrap();
    let project = |p: [f32; 3]| [f64::from(p[(axis + 1) % 3]), f64::from(p[(axis + 2) % 3])];
    let side = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    let opposed = |a: f64, b: f64| (a > 1e-9 && b < -1e-9) || (b > 1e-9 && a < -1e-9);
    for i in 0..points.len() {
        let ni = (i + 1) % points.len();
        for j in i + 1..points.len() {
            let nj = (j + 1) % points.len();
            if ni == j || nj == i {
                continue;
            }
            let (a, b, c, d) = (
                project(points[i]),
                project(points[ni]),
                project(points[j]),
                project(points[nj]),
            );
            if opposed(side(a, b, c), side(a, b, d)) && opposed(side(c, d, a), side(c, d, b)) {
                return true;
            }
        }
    }
    false
}
// Opposite skins with the same source vertices must map every vertex together,
// even when their windings differ. This separates skin faults from joint gaps.
fn coincident_skin_gap(
    before: &BTreeMap<FaceKey, &Face>,
    after: &BTreeMap<FaceKey, &Face>,
    scale: f32,
) -> f32 {
    let mut panels: BTreeMap<Vec<[i64; 3]>, Vec<FaceKey>> = BTreeMap::new();
    for (key, face) in before {
        let mut points: Vec<_> = face.positions.iter().map(|p| quantized(*p)).collect();
        points.sort();
        panels.entry(points).or_default().push(*key);
    }
    let mut gap = 0_f32;
    for keys in panels.values().filter(|keys| keys.len() > 1) {
        let mut points: BTreeMap<[i64; 3], Vec<[f32; 3]>> = BTreeMap::new();
        for key in keys {
            let old = before[key];
            let Some(new) = after.get(key) else {
                continue;
            };
            if old.positions.len() != new.positions.len() {
                continue;
            }
            for (a, b) in old.positions.iter().zip(&new.positions) {
                points.entry(quantized(*a)).or_default().push(*b);
            }
        }
        for vertices in points.values() {
            for (i, a) in vertices.iter().enumerate() {
                for b in &vertices[i + 1..] {
                    gap = gap.max(distance(*a, *b) * scale);
                }
            }
        }
    }
    gap
}
fn quantized(point: [f32; 3]) -> [i64; 3] {
    point.map(|v| (f64::from(v) * 1000.).round() as i64)
}
fn wheel_separation(
    reference: &[Face],
    pose: &[Face],
    scale: f32,
    travel: f64,
    metric: &mut Metrics,
    groups: (&[usize], &[usize]),
    minimum_gap: f32,
) {
    let right: Vec<_> = pose
        .iter()
        .filter(|f| groups.0.contains(&f.address))
        .collect();
    let left: Vec<_> = pose
        .iter()
        .filter(|f| groups.1.contains(&f.address))
        .collect();
    if travel == 0. {
        metric.reviewed_wheel_failed = !right.is_empty() || !left.is_empty();
        return;
    }
    if right.len() != 2 || left.len() != 2 {
        metric.reviewed_wheel_failed = true;
        return;
    }
    let right_min = right
        .iter()
        .flat_map(|f| &f.positions)
        .map(|p| p[0] * scale)
        .fold(f32::INFINITY, f32::min);
    let left_max = left
        .iter()
        .flat_map(|f| &f.positions)
        .map(|p| p[0] * scale)
        .fold(f32::NEG_INFINITY, f32::max);
    let gap = right_min - left_max;
    metric.reviewed_min_wheel_gap = Some(gap);
    let wheels: Vec<_> = right
        .iter()
        .chain(&left)
        .map(|face| (**face).clone())
        .collect();
    let original: Vec<_> = reference
        .iter()
        .filter(|f| groups.0.contains(&f.address) || groups.1.contains(&f.address))
        .cloned()
        .collect();
    metric.reviewed_wheel_rigidity_error = measure(&original, &wheels, scale).max_edge_change;
    metric.reviewed_wheel_failed = gap < minimum_gap
        || right_min < minimum_gap / 2.
        || left_max > -minimum_gap / 2.
        || metric.reviewed_wheel_rigidity_error > EPSILON;
}
// These attachment coordinates and skin identities are reviewed A7.SH data,
// not a second implementation of its fitted rotation or morph algorithms.
fn a7_reviewed_checks(
    control: Control,
    value: f64,
    geometry: (&[Face], &[Face], &[Face]),
    scale: f32,
    metric: &mut Metrics,
) {
    let (raw, reference, pose) = geometry;
    if matches!(control, Control::Gear) {
        wheel_separation(
            reference,
            pose,
            scale,
            value,
            metric,
            (&[0x4ceb, 0x4d0a], &[0x4e6c, 0x4e8b]),
            0.70,
        );
    }
    for seam in &mut metric.seams {
        seam.reviewed_boundary = match control {
            Control::Rudder => [[0., -63., 9.], [0., -70., 38.]].contains(&seam.point),
            Control::Flaps => [
                [-7., -18., 8.],
                [7., -19., 8.],
                [-33., -25., 5.],
                [34., -25., 5.],
            ]
            .contains(&seam.point),
            Control::Aileron => [[-33., -25., 5.], [34., -25., 5.]].contains(&seam.point),
            _ => false,
        };
    }
    let (addresses, anchors): (&[usize], &[[f32; 3]]) = match control {
        Control::Rudder => (&[0x4674, 0x4693], &[[0., -65., 38.], [0., -53., 9.]]),
        Control::Hook if value > 0. => (&[0x5057, 0x5076], &[[0., -16., -14.], [0., -18., -11.]]),
        _ => (&[], &[]),
    };
    for address in addresses {
        let Some(actual) = pose.iter().find(|f| f.address == *address) else {
            metric.reviewed_anchor_missing = true;
            continue;
        };
        // The hook only exists in the deployed reference; rudder neutral must
        // come from the raw source, never an already-deflected replacement.
        let original = raw.iter().chain(reference).find(|f| f.address == *address);
        let Some(original) = original else {
            metric.reviewed_anchor_missing = true;
            continue;
        };
        for anchor in anchors {
            let Some(i) = original.positions.iter().position(|p| p == anchor) else {
                metric.reviewed_anchor_missing = true;
                continue;
            };
            if let Some(position) = actual.positions.get(i) {
                metric.max_reviewed_anchor_gap = metric
                    .max_reviewed_anchor_gap
                    .max(distance(*anchor, *position) * scale);
            } else {
                metric.reviewed_anchor_missing = true;
            }
        }
    }
    let pairs: &[(usize, usize)] = match control {
        Control::Rudder => &[(0x4674, 0x4693)],
        Control::Elevator => &[(0x2be6, 0x2c59), (0x1f3a, 0x3506)],
        Control::Aileron => &[(0x4280, 0x42a1), (0x1cf9, 0x1d17)],
        Control::Flaps => &[(0x4a6a, 0x4a91), (0x4963, 0x498a)],
        Control::Hook if value > 0. => &[(0x5057, 0x5076)],
        _ => &[],
    };
    for (a, b) in pairs {
        let selected: Vec<_> = reference
            .iter()
            .filter(|f| f.address == *a || f.address == *b)
            .cloned()
            .collect();
        let actual: Vec<_> = pose
            .iter()
            .filter(|f| f.address == *a || f.address == *b)
            .cloned()
            .collect();
        let gaps = shared_vertex_gaps(&keyed(&selected), &keyed(&actual), scale);
        if let Some(gap) = gaps.first() {
            metric.max_reviewed_skin_gap = metric.max_reviewed_skin_gap.max(gap.gap);
        }
    }
    let trailing: &[([usize; 2], [f32; 3], f32)] = match control {
        Control::Elevator => &[
            ([0x2be6, 0x2c59], [-5., -64., 0.], 1.),
            ([0x1f3a, 0x3506], [5., -64., 0.], 1.),
        ],
        Control::Aileron => &[
            ([0x4280, 0x42a1], [-33., -25., 5.], -1.),
            ([0x1cf9, 0x1d17], [34., -25., 5.], 1.),
        ],
        _ => &[],
    };
    for (side, (addresses, point, positive_sign)) in trailing.iter().enumerate() {
        for address in addresses {
            let original = raw.iter().find(|face| face.address == *address);
            let actual = pose.iter().find(|face| face.address == *address);
            let Some((original, actual)) = original.zip(actual) else {
                metric.reviewed_direction_failures += 1;
                continue;
            };
            if value == 0. {
                metric.reviewed_neutral_mismatch |= original.positions != actual.positions;
                continue;
            }
            let moved = original
                .positions
                .iter()
                .position(|p| p == point)
                .and_then(|i| actual.positions.get(i));
            if let Some(moved) = moved {
                let delta = (moved[2] - point[2]) * scale;
                metric.reviewed_control_z_delta[side] = delta;
                if delta * *positive_sign * value.signum() as f32 <= EPSILON {
                    metric.reviewed_direction_failures += 1;
                }
            } else {
                metric.reviewed_direction_failures += 1;
            }
        }
    }
}
fn shared_vertex_gaps(
    before: &BTreeMap<FaceKey, &Face>,
    after: &BTreeMap<FaceKey, &Face>,
    scale: f32,
) -> Vec<Seam> {
    let mut groups: BTreeMap<[i64; 3], Vec<(FaceKey, [f32; 3])>> = BTreeMap::new();
    for (key, face) in before {
        let Some(moved) = after.get(key) else {
            continue;
        };
        if face.positions.len() != moved.positions.len() {
            continue;
        }
        for (a, b) in face.positions.iter().zip(&moved.positions) {
            groups.entry(quantized(*a)).or_default().push((*key, *b));
        }
    }
    let mut seams = Vec::new();
    for (point, vertices) in groups {
        let mut gap = 0_f32;
        for (i, (key, a)) in vertices.iter().enumerate() {
            for (other, b) in &vertices[i + 1..] {
                if key != other {
                    gap = gap.max(distance(*a, *b) * scale);
                }
            }
        }
        if gap > EPSILON {
            seams.push(Seam {
                point: point.map(|v| v as f32 / 1000.),
                gap,
                reviewed_boundary: false,
                addresses: vertices
                    .iter()
                    .map(|(key, _)| key.0)
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .collect(),
            });
        }
    }
    seams.sort_by(|a, b| b.gap.total_cmp(&a.gap));
    seams
}
impl Metrics {
    fn json(&self, out: &mut String) -> std::fmt::Result {
        write!(
            out,
            "\"reviewed_rigid_panel_error_ft\":{},",
            self.reviewed_rigid_panel_error
        )?;
        write!(
            out,
            "\"hook_lowest_point_lift_ft\":{},",
            self.hook_lift
                .map_or_else(|| "null".into(), |v| v.to_string())
        )?;

        write!(out, "\"new_planar_self_intersections\":[")?;
        for (index, key) in self.new_planar_crossings.iter().enumerate() {
            if index > 0 {
                out.push(',');
            }
            write!(out, "\"{:x}:{}\"", key.0, key.1)?;
        }
        out.push_str("],");

        write!(
            out,
            "\"reviewed_wheel_failed\":{},\"reviewed_wheel_rigidity_error_ft\":{},\"reviewed_min_wheel_gap_ft\":{},",
            self.reviewed_wheel_failed,
            self.reviewed_wheel_rigidity_error,
            self.reviewed_min_wheel_gap
                .map_or_else(|| "null".into(), |value| value.to_string())
        )?;
        write!(
            out,
            "\"reviewed_moving_fixed_boundary_count\":{},",
            self.seams
                .iter()
                .filter(|seam| seam.reviewed_boundary)
                .count()
        )?;
        write!(
            out,
            "\"reviewed_direction_failures\":{},\"reviewed_neutral_mismatch\":{},\"reviewed_control_point_z_delta_left_right_ft\":{:?},",
            self.reviewed_direction_failures,
            self.reviewed_neutral_mismatch,
            self.reviewed_control_z_delta
        )?;
        write!(
            out,
            "\"reviewed_anchor_missing\":{},\"max_reviewed_anchor_gap_ft\":{},\"max_reviewed_skin_gap_ft\":{},",
            self.reviewed_anchor_missing, self.max_reviewed_anchor_gap, self.max_reviewed_skin_gap
        )?;
        write!(
            out,
            "\"finite\":{},\"faces\":{{\"changed\":{},\"added\":{},\"removed\":{},\"topology_changes\":{}}},\"moved_vertices\":{},\"moved_faces_left_center_right\":{:?},\"max_displacement_ft\":{},\"max_polygon_distance_change_ft\":{},\"max_coincident_skin_gap_ft\":{},\"candidate_seam_count\":{},\"changed_addresses\":[",
            self.finite,
            self.changed.len(),
            self.added,
            self.removed,
            self.topology_changes,
            self.moved_vertices,
            self.sides,
            self.max_displacement,
            self.max_edge_change,
            self.max_coincident_skin_gap,
            self.seams
                .iter()
                .filter(|seam| !seam.reviewed_boundary)
                .count()
        )?;
        for (i, key) in self.changed.iter().enumerate() {
            if i != 0 {
                out.push(',');
            }
            write!(out, "\"{:x}:{}\"", key.0, key.1)?;
        }
        out.push_str("],\"largest_candidate_seams\":[");
        for (i, seam) in self.seams.iter().take(20).enumerate() {
            if i != 0 {
                out.push(',');
            }
            write!(
                out,
                "{{\"reference_point_source\":{:?},\"gap_ft\":{},\"addresses\":{:?},\"reviewed_moving_fixed_boundary\":{}}}",
                seam.point, seam.gap, seam.addresses, seam.reviewed_boundary
            )?;
        }
        out.push(']');
        Ok(())
    }
}
/// The X-31 and its three skins share the prototype vectoring probe.
fn is_x31_family(id: AircraftId) -> bool {
    matches!(
        id,
        AircraftId::X31 | AircraftId::F31e | AircraftId::F31f | AircraftId::F31v
    )
}
fn x31_combinations(
    airframe: &Airframe,
    neutral: &State,
    raw: &[Face],
    out: &Path,
    source: &x31::Sources,
) -> AppResult<Vec<String>> {
    let mut reference_state = neutral.clone();
    reference_state.exhaust = 1.;
    let reference = airframe.animation_faces(&reference_state);
    let scale = airframe.animation_scale();
    let mut failures = Vec::new();
    let mut poses = Vec::new();
    let mut rows =
        String::from("pitch,yaw,anchor_gap_ft,skin_gap_ft,rigid_error_ft,checks_passed\n");
    for pitch in [-1., -0.5, 0., 0.5, 1.] {
        for yaw in [-1., -0.5, 0., 0.5, 1.] {
            let mut state = reference_state.clone();
            state.auxiliary_rates[1] = pitch * std::f64::consts::FRAC_PI_2;
            state.auxiliary_rates[2] = yaw * std::f64::consts::FRAC_PI_2;
            let pose = airframe.animation_faces(&state);
            let mut metric = measure(&reference, &pose, scale);
            x31::check_vector_combo((raw, &pose), scale, source, &mut metric);
            let passed = metric.finite
                && !metric.reviewed_anchor_missing
                && metric.max_reviewed_anchor_gap <= EPSILON
                && metric.max_reviewed_skin_gap <= EPSILON
                && metric.reviewed_rigid_panel_error <= EPSILON
                && metric.reviewed_direction_failures == 0
                && !metric.reviewed_neutral_mismatch
                && metric.new_planar_crossings.is_empty();
            writeln!(
                rows,
                "{pitch},{yaw},{},{},{},{passed}",
                metric.max_reviewed_anchor_gap,
                metric.max_reviewed_skin_gap,
                metric.reviewed_rigid_panel_error
            )?;
            if !passed {
                failures.push(format!(
                    "X31 combined prototype pitch{pitch}/yaw{yaw} attachments or plume aperture"
                ));
            }
            write_obj(
                &out.join(format!("prototype-vectors-{}.obj", poses.len())),
                &pose,
            )?;
            poses.push(pose);
        }
    }
    fs::write(out.join("prototype-vector-combinations.csv"), rows)?;
    contact_sheet(
        &out.join("prototype-vector-combinations.ppm"),
        &reference,
        &poses,
    )?;
    Ok(failures)
}

fn write_obj(path: &Path, faces: &[Face]) -> AppResult<()> {
    let mut text = String::from("# Actual clean Airframe animation faces, source coordinates\n");
    let mut index = 1;
    for face in faces {
        writeln!(text, "g source_{:x}", face.address)?;
        for p in &face.positions {
            writeln!(text, "v {} {} {}", p[0], p[1], p[2])?;
        }
        text.push('f');
        for i in 0..face.positions.len() {
            write!(text, " {}", index + i)?;
        }
        text.push('\n');
        index += face.positions.len();
    }
    fs::write(path, text)?;
    Ok(())
}

/// Orthographic diagnostic outlines, not the game's texture/shading renderer.
/// Animation geometry comes only from the shared Airframe boundary above.
fn contact_sheet(path: &Path, reference: &[Face], poses: &[Vec<Face>]) -> AppResult<()> {
    let width = CELL_WIDTH * 3;
    let height = CELL_HEIGHT * poses.len();
    let mut pixels = vec![18_u8; width * height * 3];
    let before = keyed(reference);
    for (column, axes) in [[0, 1], [1, 2], [0, 2]].into_iter().enumerate() {
        let mut min = [f32::INFINITY; 2];
        let mut max = [f32::NEG_INFINITY; 2];
        for point in reference
            .iter()
            .chain(poses.iter().flatten())
            .flat_map(|f| &f.positions)
        {
            if !point.iter().all(|v| v.is_finite()) {
                continue;
            }
            for i in 0..2 {
                min[i] = min[i].min(point[axes[i]]);
                max[i] = max[i].max(point[axes[i]]);
            }
        }
        let factor = ((CELL_WIDTH - 24) as f32 / (max[0] - min[0]).max(1.))
            .min((CELL_HEIGHT - 24) as f32 / (max[1] - min[1]).max(1.));
        let center = std::array::from_fn::<_, 2, _>(|i| (max[i] + min[i]) * 0.5);
        for (row, pose) in poses.iter().enumerate() {
            let project = |p: [f32; 3]| -> [i32; 2] {
                [
                    column as i32 * CELL_WIDTH as i32
                        + CELL_WIDTH as i32 / 2
                        + ((p[axes[0]] - center[0]) * factor) as i32,
                    row as i32 * CELL_HEIGHT as i32 + CELL_HEIGHT as i32 / 2
                        - ((p[axes[1]] - center[1]) * factor) as i32,
                ]
            };
            for face in reference {
                outline(&mut pixels, width, height, face, &project, [38, 60, 78]);
            }
            for (key, face) in keyed(pose) {
                let changed = before
                    .get(&key)
                    .is_none_or(|old| old.positions != face.positions);
                outline(
                    &mut pixels,
                    width,
                    height,
                    face,
                    &project,
                    if changed {
                        [255, 157, 65]
                    } else {
                        [153, 158, 165]
                    },
                );
            }
        }
    }
    let mut bytes = format!("P6\n{width} {height}\n255\n").into_bytes();
    bytes.extend(pixels);
    fs::write(path, bytes)?;
    Ok(())
}
fn outline(
    pixels: &mut [u8],
    width: usize,
    height: usize,
    face: &Face,
    project: &impl Fn([f32; 3]) -> [i32; 2],
    color: [u8; 3],
) {
    if face.positions.iter().flatten().any(|v| !v.is_finite()) {
        return;
    }
    for i in 0..face.positions.len() {
        let a = project(face.positions[i]);
        let b = project(face.positions[(i + 1) % face.positions.len()]);
        let steps = (a[0] - b[0]).abs().max((a[1] - b[1]).abs()).max(1);
        for step in 0..=steps {
            let x = a[0] + (b[0] - a[0]) * step / steps;
            let y = a[1] + (b[1] - a[1]) * step / steps;
            if x >= 0 && y >= 0 && (x as usize) < width && (y as usize) < height {
                let index = (y as usize * width + x as usize) * 3;
                pixels[index..index + 3].copy_from_slice(&color);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// VAR-2: only the three same-shape variants run their base's probe checks;
    /// every other aircraft (the desert, forest and snow skins included, which
    /// own their shapes) runs its own.
    #[test]
    fn only_the_three_same_shape_variants_share_a_base_probe() {
        assert_eq!(shared_rig_identity(AircraftId::F15j), AircraftId::F15);
        assert_eq!(shared_rig_identity(AircraftId::A7v), AircraftId::A7);
        assert_eq!(shared_rig_identity(AircraftId::F18c), AircraftId::F18);
        for id in AircraftId::ALL {
            if !matches!(id, AircraftId::F15j | AircraftId::A7v | AircraftId::F18c) {
                assert_eq!(shared_rig_identity(id), id, "{id:?}");
            }
        }
    }
    pub(super) fn face(address: usize, positions: Vec<[f32; 3]>) -> Face {
        Face {
            address,
            colors: vec![1; positions.len()],
            uv: vec![[0.; 2]; positions.len()],
            positions,
            normal: None,
            texture: String::new(),
            subtype: 0,
            fog: tore_formats::shape::FogMode::Enabled,
        }
    }
    #[test]
    fn coincident_opposite_skins_keep_one_seam_when_one_skin_tears() {
        let a = face(1, vec![[0., 0., 0.], [2., 0., 0.], [0., 3., 0.]]);
        let b = face(2, vec![[0., 3., 0.], [2., 0., 0.], [0., 0., 0.]]);
        let before = vec![a, b];
        let mut after = before.clone();
        after[1].positions[0][2] = 6.;
        let result = measure(&before, &after, 1. / 3.);
        assert_eq!(result.changed, [(2, 0)]);
        assert_eq!(result.seams.len(), 1);
        assert_eq!(result.seams[0].addresses, [1, 2]);
        assert_eq!(result.seams[0].gap, 2.);
        assert_eq!(result.max_coincident_skin_gap, 2.);
        assert!(result.max_edge_change > 0.);
    }
    #[test]
    fn shared_rigid_motion_and_split_face_occurrences_do_not_invent_tears() {
        let before = vec![
            face(7, vec![[0., 0., 0.], [1., 0., 0.], [0., 1., 0.]]),
            face(7, vec![[1., 0., 0.], [1., 1., 0.], [0., 1., 0.]]),
        ];
        let mut after = before.clone();
        for face in &mut after {
            for point in &mut face.positions {
                point[2] += 3.;
            }
        }
        let result = measure(&before, &after, 1. / 3.);
        assert_eq!(result.changed, [(7, 0), (7, 1)]);
        assert!(result.seams.is_empty());
        assert_eq!(result.max_edge_change, 0.);
        assert_eq!(result.max_displacement, 1.);
        assert_ne!(geometry_hash(&before), geometry_hash(&after));
        assert_eq!(geometry_hash(&before), geometry_hash(&before.clone()));
    }
    #[test]
    fn hidden_faces_topology_and_nonfinite_are_not_counted_as_zero_motion() {
        let before = vec![face(1, vec![[0.; 3]; 3])];
        let after = vec![face(2, vec![[0.; 3]; 3])];
        let metric = measure(&before, &after, 1.);
        assert_eq!((metric.added, metric.removed), (1, 1));
        let topology = measure(&before, &[face(1, vec![[0.; 3]; 4])], 1.);
        assert_eq!(topology.topology_changes, 1);
        assert!(!measure(&before, &[face(1, vec![[f32::NAN; 3]; 3])], 1.).finite);
    }
    #[test]
    fn reviewed_a7_hinges_gate_motion_and_missing_replacement_skins() {
        let raw = vec![
            face(
                0x4674,
                vec![[0., -65., 38.], [0., -53., 9.], [0., -80., 15.]],
            ),
            face(
                0x4693,
                vec![[0., -80., 15.], [0., -53., 9.], [0., -65., 38.]],
            ),
        ];
        let mut correct = raw.clone();
        correct[0].positions[2][0] = 3.;
        correct[1].positions[0][0] = 3.;
        let mut metric = measure(&raw, &correct, 1. / 3.);
        a7_reviewed_checks(
            Control::Rudder,
            1.,
            (&raw, &raw, &correct),
            1. / 3.,
            &mut metric,
        );
        assert!(!metric.reviewed_anchor_missing);
        assert_eq!(metric.max_reviewed_anchor_gap, 0.);
        assert_eq!(metric.max_reviewed_skin_gap, 0.);
        correct[1].positions[2][0] += 3.;
        let mut torn = measure(&raw, &correct, 1. / 3.);
        a7_reviewed_checks(
            Control::Rudder,
            1.,
            (&raw, &raw, &correct),
            1. / 3.,
            &mut torn,
        );
        assert_eq!(torn.max_reviewed_anchor_gap, 1.);
        assert_eq!(torn.max_reviewed_skin_gap, 1.);
        let mut missing = Metrics::default();
        a7_reviewed_checks(
            Control::Rudder,
            0.,
            (&raw, &raw, &[]),
            1. / 3.,
            &mut missing,
        );
        assert!(missing.reviewed_anchor_missing);
    }
    #[test]
    fn reviewed_roll_direction_rejects_two_wings_moving_together() {
        let raw = vec![
            face(
                0x4280,
                vec![[-33., -19., 4.], [-57., -31., 3.], [-33., -25., 5.]],
            ),
            face(
                0x42a1,
                vec![[-33., -19., 6.], [-33., -25., 5.], [-57., -31., 3.]],
            ),
            face(
                0x1cf9,
                vec![[34., -19., 4.], [34., -25., 5.], [57., -31., 3.]],
            ),
            face(
                0x1d17,
                vec![[34., -19., 6.], [57., -31., 3.], [34., -25., 5.]],
            ),
        ];
        for demand in [-1., -0.5, 0.5, 1.] {
            let mut actual = raw.clone();
            for face in &mut actual {
                for point in &mut face.positions {
                    if point[1] == -25. {
                        point[2] += demand as f32 * if point[0] < 0. { -1. } else { 1. };
                    }
                }
            }
            let mut metric = Metrics::default();
            a7_reviewed_checks(
                Control::Aileron,
                demand,
                (&raw, &raw, &actual),
                1. / 3.,
                &mut metric,
            );
            assert_eq!(metric.reviewed_direction_failures, 0);
            assert_eq!(metric.max_reviewed_skin_gap, 0.);
        }
        let mut wrong = raw.clone();
        for face in &mut wrong {
            for point in &mut face.positions {
                if point[1] == -25. {
                    point[2] += 1.;
                }
            }
        }
        let mut metric = Metrics::default();
        a7_reviewed_checks(
            Control::Aileron,
            1.,
            (&raw, &raw, &wrong),
            1. / 3.,
            &mut metric,
        );
        assert_eq!(metric.reviewed_direction_failures, 2);
        let mut zero = Metrics::default();
        a7_reviewed_checks(
            Control::Aileron,
            0.,
            (&raw, &raw, &wrong),
            1. / 3.,
            &mut zero,
        );
        assert!(zero.reviewed_neutral_mismatch);
    }
    #[test]
    fn wheel_bounds_reject_crossing_and_dimension_changes_at_dense_gear_samples() {
        let source = vec![
            face(1, vec![[2., 0., 0.], [3., 0., 0.], [2., 1., 0.]]),
            face(2, vec![[2., 0., 0.], [2., 1., 0.], [3., 0., 0.]]),
            face(3, vec![[-2., 0., 0.], [-3., 0., 0.], [-2., 1., 0.]]),
            face(4, vec![[-2., 0., 0.], [-2., 1., 0.], [-3., 0., 0.]]),
        ];
        assert_eq!(Control::Gear.values().len(), 21);
        for travel in Control::Gear
            .values()
            .into_iter()
            .filter(|travel| *travel > 0.)
        {
            let mut metric = Metrics::default();
            wheel_separation(
                &source,
                &source,
                1.,
                travel,
                &mut metric,
                (&[1, 2], &[3, 4]),
                0.70,
            );
            assert!(!metric.reviewed_wheel_failed);
            assert_eq!(metric.reviewed_min_wheel_gap, Some(4.));
        }
        let mut crossed = source.clone();
        crossed[0].positions[0][0] = -3.;
        let mut metric = Metrics::default();
        wheel_separation(
            &source,
            &crossed,
            1.,
            0.5,
            &mut metric,
            (&[1, 2], &[3, 4]),
            0.70,
        );
        assert!(metric.reviewed_wheel_failed);
        assert!(metric.reviewed_wheel_rigidity_error > 0.);
    }
    #[test]
    fn newly_crossed_planar_connector_is_detected_even_with_zero_area_normal() {
        let source = face(
            900,
            vec![[0., 0., 0.], [0., 3., 0.], [0., 3., -2.], [0., 0., -2.]],
        );
        let crossed = face(
            900,
            vec![[0., 0., 0.], [0., 3., -2.], [0., 3., 0.], [0., 0., -2.]],
        );
        assert!(!planar_crossing(&source, 1.));
        assert!(planar_crossing(&crossed, 1.));
        assert_eq!(
            measure(&[source], std::slice::from_ref(&crossed), 1.).new_planar_crossings,
            [(900, 0)]
        );
        assert!(
            measure(
                std::slice::from_ref(&crossed),
                std::slice::from_ref(&crossed),
                1.
            )
            .new_planar_crossings
            .is_empty()
        );
    }
    #[test]
    fn projected_overlap_does_not_claim_a_nonplanar_3d_intersection() {
        let overpass = face(
            901,
            vec![[0., 0., 0.], [0., 3., -2.], [1., 3., 0.], [1., 0., -2.]],
        );
        assert!(!planar_crossing(&overpass, 1.));
    }
    #[test]
    fn attached_hook_swinging_down_on_stow_fails_direction_check() {
        let source = face(902, vec![[0., 0., 0.], [0., -3., -2.], [0., -2., -3.]]);
        let mut wrong = source.clone();
        wrong.positions[1][2] -= 1.;
        wrong.positions[2][2] -= 1.;
        let original = vec![source];
        let posed = vec![wrong];
        let mut metric = measure(&original, &posed, 1.);
        hook_stow_direction(0.5, &original, &posed, 1., &mut metric);
        assert_eq!(metric.reviewed_direction_failures, 1);
        assert_eq!(metric.hook_lift, Some(-1.));
    }
}
