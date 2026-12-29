//! When an AI aircraft switches its self-protection jammer on
//! (docs/radar.md, "Update SAM-2 (2026-11-16)"). Agent-authored gameplay
//! tuning, not a retail value: retail's AI jamming rule is unrecovered.
//!
//! An aircraft whose jammer works (installed, reviewed, radio-frequency,
//! undamaged, engine running) jams while any of these holds:
//!
//! - a hostile radar weapon has it locked: an aircraft's radar track, or a
//!   surface radar tracking or firing at it;
//! - a radar-guided missile is guiding on it;
//! - it is inside a known hostile radar's detection range: a radar that is
//!   emitting, that its warning receiver hears (terrain line of sight and
//!   the receiver's 50 nmi, [`super::passive::RECEIVER_LIMIT_NMI`]) and that
//!   would detect it with its jammer off, by the aircraft radars' own rule
//!   ([`super::track::radar_ranges_ft`]: signature and aspect, gear, flaps,
//!   bay and stores, look-down clutter).
//!
//! Otherwise it stays off: jamming lights the aircraft up on every passive
//! receiver within 50 nmi as a bearing strobe, well beyond the distance a
//! radar would find it. A stealthy aircraft therefore jams only inside the
//! small ring its own signature allows, and a large one from much farther.
//!
//! Deterministic: a pure function of the tick's positions and rows, reviewed
//! every [`REVIEW_TICKS`]; the decision is kept on the aircraft's combat row
//! (`Target::jammer_active`), which a checkpoint already codes.
use super::{
    detection::{Sighting, sight_distance_ft},
    passive::RECEIVER_LIMIT_NMI,
    profile::{FEET_PER_NAUTICAL_MILE, RadarProfile},
    track::{Observable, radar_ranges_ft},
};
use crate::attitude::{Basis, Vector};

/// How often an AI aircraft reviews its jammer: every quarter second.
pub const REVIEW_TICKS: u64 = 30;

/// What an AI aircraft knows of the radars around it at a review.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cues {
    /// A hostile radar weapon holds a lock on it.
    pub locked: bool,
    /// A radar-guided missile is guiding on it.
    pub guided_on: bool,
    /// It is inside a known hostile radar's detection range
    /// ([`inside_detection`]).
    pub inside_threat: bool,
}

impl Cues {
    /// Whether the jammer is on.
    pub fn jam(self) -> bool {
        self.locked || self.guided_on || self.inside_threat
    }
}

/// Whether `radar`, emitting from `antenna`, would detect `target` now with
/// the target's jammer off, and the target's warning receiver hears it
/// within [`RECEIVER_LIMIT_NMI`]. The caller checks the terrain line of
/// sight. The radar's own search volume angles are not applied: a radar
/// can turn to the aircraft, so its detection range is a ring.
pub fn inside_detection(
    radar: &RadarProfile,
    antenna: Vector,
    target: &Observable,
    ground: &dyn Fn(f64, f64) -> f64,
) -> bool {
    let distance = sight_distance_ft(antenna, target.position);
    distance.is_finite()
        && distance <= RECEIVER_LIMIT_NMI * FEET_PER_NAUTICAL_MILE
        && distance <= clean_range_ft(radar, antenna, target, ground)
}

/// The distance out to which `radar` at `antenna` detects `target` with
/// the target's jammer off, feet: the aircraft radars' rule
/// ([`radar_ranges_ft`]) on the search volume's range, from a level antenna.
/// Zero when the target returns no echo.
pub fn clean_range_ft(
    radar: &RadarProfile,
    antenna: Vector,
    target: &Observable,
    ground: &dyn Fn(f64, f64) -> f64,
) -> f64 {
    let clean = Observable {
        jammer_active: false,
        ..target.clone()
    };
    let level = Basis::new(0., 0., 0.);
    let sighting = Sighting::new(antenna, &level, target.position);
    radar_ranges_ft(radar, antenna, &clean, &sighting, ground, &[])
        .map_or(0., |(search, _)| search.max(0.))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sensors::{
        Configuration, Deployed, JammerProfile, Preset, SignatureProfile, Stores,
        profile::{Generation, Volume},
    };

    const NMI: f64 = FEET_PER_NAUTICAL_MILE;

    /// A surface-class radar of `nominal_nmi` against a signature-100
    /// aircraft, with no look-down loss.
    fn radar(nominal_nmi: f64) -> RadarProfile {
        let volume = Volume {
            azimuth_rad: std::f64::consts::PI,
            elevation_rad: std::f64::consts::PI,
            minimum_ft: 0.,
            maximum_ft: nominal_nmi * NMI,
            minimum_relative_ft: f64::NEG_INFINITY,
            maximum_relative_ft: f64::INFINITY,
        };
        RadarProfile {
            record: "TEST.JT".into(),
            search: volume,
            track: volume,
            look_down: 0.,
            preset: Preset::Basic,
            notch: Preset::Basic.notch(),
            resistance: Preset::Basic.resistance(),
            band: 0,
            source_flags: [0; 2],
            source_doppler: [0; 3],
        }
    }

    /// A level aircraft of PT signature `radar` at `x` feet east of the
    /// antenna, 10,000 ft up, flying straight at it.
    fn aircraft(signature: f64, x: f64, configuration: Configuration) -> Observable {
        Observable {
            id: 7,
            position: [x, 10_000., 0.],
            velocity: [-800., 0., 0.],
            basis: Basis::new(-std::f64::consts::FRAC_PI_2, 0., 0.),
            configuration,
            signature: SignatureProfile {
                radar: signature,
                ..SignatureProfile::default()
            },
            jammer: Some(JammerProfile {
                record: "B52.ECM".into(),
                generation: Generation::Transitional,
                strength: 0.30,
                band: 0,
                radio_frequency: true,
            }),
            jammer_active: true,
            radar_emitting: false,
            airborne: true,
            destroyed: false,
        }
    }

    const FLAT: fn(f64, f64) -> f64 = |_, _| 0.;

    #[test]
    fn any_cue_switches_the_jammer_on_and_none_leaves_it_off() {
        assert!(!Cues::default().jam());
        for cues in [
            Cues {
                locked: true,
                ..Cues::default()
            },
            Cues {
                guided_on: true,
                ..Cues::default()
            },
            Cues {
                inside_threat: true,
                ..Cues::default()
            },
        ] {
            assert!(cues.jam());
        }
    }

    #[test]
    fn the_ring_is_the_clean_detection_range_whatever_the_jammer() {
        // A 20 nmi radar sees a signature-100 aircraft nose-on at 20 nmi and
        // a signature-1 one at 2 nmi; the aircraft's own jammer being on
        // does not shrink the ring it reasons with.
        let r = radar(20.);
        let antenna = [0., 10_000., 0.];
        let clean = Configuration::CLEAN;
        assert!(inside_detection(
            &r,
            antenna,
            &aircraft(100., 19.9 * NMI, clean),
            &FLAT
        ));
        assert!(!inside_detection(
            &r,
            antenna,
            &aircraft(100., 20.1 * NMI, clean),
            &FLAT
        ));
        assert!(inside_detection(
            &r,
            antenna,
            &aircraft(1., 1.99 * NMI, clean),
            &FLAT
        ));
        assert!(!inside_detection(
            &r,
            antenna,
            &aircraft(1., 2.01 * NMI, clean),
            &FLAT
        ));
    }

    #[test]
    fn an_open_bay_widens_the_ring_by_the_square_root_of_one_and_a_half() {
        let r = radar(20.);
        let antenna = [0., 10_000., 0.];
        let open = Deployed {
            bay: 1.,
            ..Deployed::RETRACTED
        }
        .carrying(Stores::NONE);
        let ring = 2. * 1.5f64.sqrt();
        assert!(inside_detection(
            &r,
            antenna,
            &aircraft(1., (ring - 0.01) * NMI, open),
            &FLAT
        ));
        assert!(!inside_detection(
            &r,
            antenna,
            &aircraft(1., (ring + 0.01) * NMI, open),
            &FLAT
        ));
    }

    #[test]
    fn a_radar_beyond_the_warning_receiver_is_not_known() {
        // A 150 nmi radar would see a signature-100 aircraft at 60 nmi, but
        // the aircraft's receiver hears nothing beyond 50 nmi.
        let r = radar(150.);
        let antenna = [0., 10_000., 0.];
        let clean = Configuration::CLEAN;
        assert!(inside_detection(
            &r,
            antenna,
            &aircraft(100., 49.9 * NMI, clean),
            &FLAT
        ));
        assert!(!inside_detection(
            &r,
            antenna,
            &aircraft(100., 60. * NMI, clean),
            &FLAT
        ));
    }
}
