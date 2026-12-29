//! Surface air-defence radar detection: the aircraft radar model seen from a
//! ground antenna (docs/radar.md, "Surface radars").
//!
//! A SAM battery's radar, a self-contained radar missile unit and a
//! radar-directed gun detect an aircraft with the rule the aircraft radars
//! use ([`super::track::radar_ranges_ft`]): the effective signature from the
//! antenna's own direction (aspect, gear, flaps, bay and external stores:
//! [`super::SignatureProfile::effective_radar`]), the square-root range law
//! on the record's range band (the band is the range against a signature-100
//! target), the look-down clutter and notch terms, and the received jammer
//! interference with its burn-through. Nothing here copies those rules.
//!
//! What the host adds is geometry it already owned: the record's range and
//! altitude band, the mount arcs and the terrain line of sight stay with the
//! surface controllers. There is no radar horizon term: the aircraft radars
//! have none either (the terrain is the only mask), so a flat-earth line of
//! sight is the same model.
//!
//! Deterministic by construction: pure functions of this tick's positions and
//! the aircraft rows, no state kept.
use super::{
    detection::{Sighting, angular_coupling, received},
    profile::{FEET_PER_NAUTICAL_MILE, JammerProfile, RadarProfile, SURFACE_PRESET, Volume},
    signature::{Configuration, SignatureProfile},
    track::{
        Environment, Observable, Observer, Strobe, radar_ranges_ft, ranges_against_interference_ft,
        strobes,
    },
};
use crate::attitude::{Basis, Vector};

/// One surface radar's receiver at `antenna`: its profile and the jammers it
/// hears this tick.
pub struct Receiver<'a> {
    profile: &'a RadarProfile,
    antenna: Vector,
    strobes: Vec<Strobe>,
}

impl<'a> Receiver<'a> {
    /// A receiver at `antenna`. `aircraft` is every aircraft that may carry
    /// a jammer (only those whose jammer is on are heard, as an aircraft radar
    /// hears them: terrain-masked and received-power gated by
    /// [`super::track::strobes`]).
    pub fn new(
        profile: &'a RadarProfile,
        antenna: Vector,
        aircraft: &[Observable],
        environment: &Environment<'_>,
    ) -> Self {
        let strobes = if aircraft
            .iter()
            .any(|a| a.jammer_active && a.jammer.is_some())
        {
            let observer = Observer {
                position: antenna,
                basis: level(),
                radar_powered: true,
                radar_failed: false,
                infrared_failed: false,
                visual_failed: false,
            };
            strobes(&observer, aircraft, profile, environment)
        } else {
            Vec::new()
        };
        Self {
            profile,
            antenna,
            strobes,
        }
    }

    /// The distance out to which this radar detects `target` right now, feet:
    /// the record's search range (zone 0) scaled by the target's signature,
    /// clutter and jamming. Zero when the target returns no echo or is beyond
    /// the nominal range.
    pub fn range_ft(&self, target: &Observable, ground: &dyn Fn(f64, f64) -> f64) -> f64 {
        self.range_within(target, 1., ground)
    }

    /// [`Self::range_ft`] for a target no farther than `reach` times the
    /// nominal range (the cheap rejection before the geometry).
    fn range_within(
        &self,
        target: &Observable,
        reach: f64,
        ground: &dyn Fn(f64, f64) -> f64,
    ) -> f64 {
        let distance = super::detection::sight_distance_ft(self.antenna, target.position);
        if !distance.is_finite() || distance > self.profile.search.maximum_ft.max(0.) * reach {
            return 0.;
        }
        let sighting = Sighting::new(self.antenna, &level(), target.position);
        radar_ranges_ft(
            self.profile,
            self.antenna,
            target,
            &sighting,
            ground,
            &self.strobes,
        )
        .map_or(0., |(search, _)| search)
    }

    /// Whether the radar returns an echo from `target` at its distance now,
    /// the nominal range multiplied by `reach` (1 for a radar; a flak team's
    /// shared picture reads at twice its guns', docs/spec/surface-defenses.md,
    /// "Flak teams"). Terrain line of sight is the caller's.
    pub fn detects(
        &self,
        target: &Observable,
        reach: f64,
        ground: &dyn Fn(f64, f64) -> f64,
    ) -> bool {
        let distance = super::detection::sight_distance_ft(self.antenna, target.position);
        let range = self.range_within(target, reach, ground) * reach;
        range > 0. && distance <= range
    }
}

/// What a surface radar is planned to see of one aircraft, for the AI's threat
/// rings (docs/spec/ai-strike.md, "Stealth against threat rings"): the
/// aircraft's effective radar signature at the worst aspect it can show, with
/// the bays closed and with a bay open. The host sets it from the aircraft's
/// own combat row each step; a planner never reads a signature itself.
///
/// The worst aspect (`SignatureProfile::worst_effective_radar`: the greatest
/// of the nose, beam and belly weights) is the conservative choice: a site
/// that sees the aircraft from any direction, at any bank, sees no more than
/// this. A cheaper rule than following the planned leg's own aspects, which
/// the rings (circles) cannot carry; the ring is as large as the site could
/// ever see, never smaller.
///
/// An aircraft with a working radar jammer carries it here (RADAR-MERGE,
/// 2026-11-17): the AI switches its jammer on inside a radar's clean
/// detection range (`sensors::self_protection`), so from then on that radar
/// sees it only at the range its own jammer allows
/// ([`self_jammed_range_ft`]), and that is the range the ring plans with.
#[derive(Clone, Debug, PartialEq)]
pub struct PlannedEcho {
    /// Gear and flaps up, bays closed: the planned configuration.
    pub clean: f64,
    /// The same with a bay open: the release point's, for a store from a bay.
    pub bay_open: f64,
    /// The aircraft's own jammer when it can jam a radar (installed,
    /// reviewed, undamaged, with the radar-deception mode and a positive
    /// strength: `combat::live::radiates`, which the host checks); `None`
    /// for every other aircraft, whose rings are the clean ones.
    pub jammer: Option<JammerProfile>,
}

impl PlannedEcho {
    /// A signature-100 aircraft's echo (and what an aircraft the host has not
    /// described gets): every radar sees it out to its full band, so every
    /// ring is the full-size one.
    pub const FULL: Self = Self {
        clean: 100.,
        bay_open: 100.,
        jammer: None,
    };

    /// The echo of an aircraft with `signature` carrying `configuration`'s
    /// external stores (a zero or invalid signature is [`Self::FULL`]): the planned configuration is clean (gear and flaps up,
    /// bays closed), and the bay-open one differs by the open bay alone.
    /// No jammer: [`Self::jamming`] adds one.
    pub fn of(signature: &SignatureProfile, configuration: Configuration) -> Self {
        let clean = Configuration {
            gear: 0.,
            flaps: 0.,
            bay: 0.,
            stores: configuration.stores,
        };
        let echo = Self {
            clean: signature.worst_effective_radar(clean),
            bay_open: signature.worst_effective_radar(Configuration { bay: 1., ..clean }),
            jammer: None,
        };
        // An aircraft the host has not described (no signature in its row) is
        // planned at full size, never as an invisible one.
        if echo.clean.is_finite() && echo.clean > 0. {
            echo
        } else {
            Self::FULL
        }
    }

    /// The same echo from an aircraft carrying `jammer`, its working radar
    /// jammer (`None` leaves the echo clean). The host passes only a jammer
    /// that radiates; one that cannot (no radar-deception mode, zero
    /// strength, an unreviewed record) puts no noise in the receiver anyway,
    /// so its rings stay the clean ones.
    pub fn jamming(self, jammer: Option<&JammerProfile>) -> Self {
        Self {
            jammer: jammer.cloned(),
            ..self
        }
    }

    /// The effective signature to plan with.
    pub fn effective(&self, bay_open: bool) -> f64 {
        if bay_open { self.bay_open } else { self.clean }
    }

    /// The range at which a surface radar whose record's band is `band_ft`
    /// (its range against a signature-100 aircraft) detects this aircraft,
    /// feet: [`planned_range_ft`] of the planned signature, or for an
    /// aircraft with a jammer [`self_jammed_range_ft`], the range at which
    /// the radar burns through the aircraft's own jamming (the jammer hook
    /// SAM-3 left, wired in RADAR-MERGE, 2026-11-17).
    pub fn detection_ft(&self, band_ft: f64, bay_open: bool) -> f64 {
        let effective = self.effective(bay_open);
        match &self.jammer {
            Some(jammer) => self_jammed_range_ft(&surface_radar(band_ft), effective, jammer),
            None => planned_range_ft(band_ft, effective, 1.),
        }
    }

    /// A radar's ring against this aircraft: `reach_ft`, the farthest its
    /// weapon is launched, held to [`Self::detection_ft`] of its `band_ft`.
    /// `band_ft` 0 is a weapon that does not guide by radar (infrared,
    /// visual): stealth does nothing against it and the reach is kept. An
    /// aircraft the radar sees out to its whole band (signature 100 at the
    /// worst aspect or more) keeps the reach whole, whatever the band: no
    /// ring ever grows, and a signature-100 aircraft's rings are exactly the
    /// full-size ones.
    pub fn ring_reach_ft(&self, reach_ft: f64, band_ft: f64, bay_open: bool) -> f64 {
        if band_ft <= 0. || reach_ft <= 0. {
            return reach_ft;
        }
        let detected = self.detection_ft(band_ft, bay_open);
        if detected >= band_ft {
            reach_ft
        } else {
            reach_ft.min(detected)
        }
    }
}

impl Default for PlannedEcho {
    fn default() -> Self {
        Self::FULL
    }
}

/// The receiver a surface radar of band `band_ft` plans as: every surface
/// radar is [`SURFACE_PRESET`] on radio band 0 ([`RadarProfile::for_surface`]),
/// so the band is all that differs from site to site. All-round, no
/// look-down loss (a radar below its target meets no clutter).
fn surface_radar(band_ft: f64) -> RadarProfile {
    let volume = Volume {
        azimuth_rad: std::f64::consts::PI,
        elevation_rad: std::f64::consts::PI,
        minimum_ft: 0.,
        maximum_ft: band_ft.max(0.),
        minimum_relative_ft: f64::NEG_INFINITY,
        maximum_relative_ft: f64::INFINITY,
    };
    RadarProfile {
        record: String::new(),
        search: volume,
        track: volume,
        look_down: 0.,
        preset: SURFACE_PRESET,
        notch: SURFACE_PRESET.notch(),
        resistance: SURFACE_PRESET.resistance(),
        band: 0,
        source_flags: [0; 2],
        source_doppler: [0; 3],
    }
}

/// The distance out to which `radar` detects an aircraft showing `effective`
/// signature while that aircraft's own `jammer` is on, feet: where the
/// radar's range against it, at that distance, reaches the distance itself
/// (the burn-through edge). The range at each distance is the live
/// receiver's own law ([`Receiver::range_ft`]: the jammer's received noise
/// [`received`], its full angular coupling, since the noise comes from the
/// aircraft's own direction, and [`ranges_against_interference_ft`]), with no
/// clutter or notch, as for a radar below its target. The range only falls
/// as the distance grows (the noise's share grows as the echo fades), so a
/// fixed 64-step bisection finds the edge, deterministically. A jammer that
/// puts no noise into this radar leaves the clean range.
pub fn self_jammed_range_ft(radar: &RadarProfile, effective: f64, jammer: &JammerProfile) -> f64 {
    let relative = effective / 100.;
    let range_at = |distance_ft: f64| {
        let nmi = distance_ft / FEET_PER_NAUTICAL_MILE;
        let coupled = received(jammer, radar, nmi) * angular_coupling(&radar.resistance, 0.);
        ranges_against_interference_ft(radar, relative, 1., 1., coupled, nmi).0
    };
    let clean = range_at(0.);
    if clean <= 0. || range_at(clean) >= clean {
        return clean.max(0.);
    }
    let (mut seen, mut unseen) = (0., clean);
    for _ in 0..64 {
        let mid = 0.5 * (seen + unseen);
        if range_at(mid) >= mid {
            seen = mid;
        } else {
            unseen = mid;
        }
    }
    seen
}

/// The range at which a radar whose record's band is `band_ft` detects an
/// aircraft showing `effective` signature: the very range law the surface
/// radars and the aircraft radars share ([`super::detection::effective_range_ft`]),
/// with the look-down clutter and the Doppler notch left out (a radar below
/// its target meets no clutter, and the surface receiver has no notch, so
/// this is what [`Receiver::range_ft`] gives for such a target) and
/// `jamming` a range factor (1 for a clean aircraft; a jamming one is
/// [`self_jammed_range_ft`]). Zero for an aircraft that returns no echo.
pub fn planned_range_ft(band_ft: f64, effective: f64, jamming: f64) -> f64 {
    super::detection::effective_range_ft(band_ft, effective / 100., 1., 1., jamming)
}

/// The antenna looks from a level frame: its angles never gate (the volume
/// is all-round), and only the world-frame clutter geometry is read.
fn level() -> Basis {
    Basis::new(0., 0., 0.)
}

#[cfg(test)]
mod tests {
    use super::super::{
        detection::burn_through_nmi,
        profile::{FEET_PER_NAUTICAL_MILE, Generation, JammerProfile, Preset, Volume},
        signature::{Configuration, SignatureProfile, Stores},
    };
    use super::*;

    /// A radar of the SA-6 class: 80,000 ft against a signature-100 target.
    const NOMINAL_FT: f64 = 80_000.;

    fn profile(look_down: f64) -> RadarProfile {
        let volume = Volume {
            azimuth_rad: std::f64::consts::PI,
            elevation_rad: std::f64::consts::PI,
            minimum_ft: 0.,
            maximum_ft: NOMINAL_FT,
            minimum_relative_ft: f64::NEG_INFINITY,
            maximum_relative_ft: f64::INFINITY,
        };
        RadarProfile {
            record: "TEST.JT".into(),
            search: volume,
            track: volume,
            look_down,
            preset: Preset::Basic,
            notch: Preset::Basic.notch(),
            resistance: Preset::Basic.resistance(),
            band: 0,
            source_flags: [0; 2],
            source_doppler: [0; 3],
        }
    }

    fn jammer(strength: f64) -> JammerProfile {
        JammerProfile {
            record: "TEST.ECM".into(),
            generation: Generation::Transitional,
            strength,
            band: 0,
            radio_frequency: true,
        }
    }

    /// An aircraft at `position`, level, heading +z, with PT radar signature
    /// `radar`.
    fn aircraft(radar: f64, position: Vector) -> Observable {
        Observable {
            id: 7,
            position,
            velocity: [0.; 3],
            basis: Basis::new(0., 0., 0.),
            configuration: Configuration::CLEAN,
            signature: SignatureProfile {
                radar,
                ..SignatureProfile::default()
            },
            jammer: None,
            jammer_active: false,
            radar_emitting: false,
            airborne: true,
            destroyed: false,
        }
    }

    fn flat(_: f64, _: f64) -> f64 {
        0.
    }

    fn range(target: &Observable) -> f64 {
        let p = profile(0.);
        let env = Environment {
            ground: &flat,
            obscured: &|_, _| false,
        };
        Receiver::new(&p, [0., 10., 0.], std::slice::from_ref(target), &env).range_ft(target, &flat)
    }

    /// Nose-on from a radar at the origin: the aircraft's nose points at it.
    const AHEAD: Vector = [0., 10., 40_000.];

    fn nose_on(radar: f64) -> Observable {
        let mut a = aircraft(radar, AHEAD);
        // Facing the radar: forward is -z.
        a.basis = Basis::new(std::f64::consts::PI, 0., 0.);
        a
    }

    #[test]
    fn a_signature_one_aircraft_is_seen_at_a_tenth_of_the_range() {
        // The record's band is the range against signature 100.
        let plain = range(&nose_on(100.));
        let stealth = range(&nose_on(1.));
        assert!((plain - NOMINAL_FT).abs() < 1e-6);
        assert!((stealth - NOMINAL_FT * 0.1).abs() < 1.0);
        // A signature-10 F-22 class aircraft: sqrt(0.1) of it.
        assert!((range(&nose_on(10.)) - NOMINAL_FT * 0.1_f64.sqrt()).abs() < 1.0);
        // Zero signature (an aircraft on the ground) returns nothing.
        assert_eq!(range(&nose_on(0.)), 0.);
    }

    #[test]
    fn aspect_raises_the_range_from_nose_to_side_to_top() {
        let nose = range(&nose_on(1.));
        let mut side = nose_on(1.);
        side.basis = Basis::new(std::f64::consts::FRAC_PI_2, 0., 0.);
        let mut top = nose_on(1.);
        // A radar nearly overhead sees the top.
        top.position = [0., 40_000., 100.];
        top.basis = Basis::new(0., 0., 0.);
        let side = range(&side);
        let top = range(&top);
        assert!(side > nose * 1.4 && (side - nose * 2f64.sqrt()).abs() < 1.0);
        assert!(top > side && (top - nose * 2.).abs() < 100.);
    }

    #[test]
    fn open_bay_gear_flaps_and_stores_raise_it() {
        let clean = range(&nose_on(1.));
        let with = |c: Configuration| {
            let mut a = nose_on(1.);
            a.configuration = c;
            range(&a)
        };
        let bay = with(Configuration {
            bay: 1.,
            ..Configuration::CLEAN
        });
        let gear = with(Configuration {
            gear: 1.,
            ..Configuration::CLEAN
        });
        let flaps = with(Configuration {
            flaps: 1.,
            ..Configuration::CLEAN
        });
        // The configuration multiplies the signature: 1.5, 1.25 and 1.15.
        assert!((bay - clean * 1.5_f64.sqrt()).abs() < 1.0);
        assert!((gear - clean * 1.25_f64.sqrt()).abs() < 1.0);
        assert!((flaps - clean * 1.15_f64.sqrt()).abs() < 1.0);
        // Stores add to the PT value before the factors: 3 per store and 2
        // per thousand pounds, hugely more on a signature-1 airframe.
        let stores = with(Configuration::carrying(Stores {
            count: 2.,
            lbs: 2_000.,
        }));
        assert!((stores - NOMINAL_FT * 0.11_f64.sqrt()).abs() < 1.0);
        assert!(stores > clean * 3.);
    }

    #[test]
    fn a_jammer_shortens_detection_until_burn_through() {
        let mut target = nose_on(100.);
        target.jammer = Some(jammer(0.30));
        let p = profile(0.);
        let env = Environment {
            ground: &flat,
            obscured: &|_, _| false,
        };
        let at = |z: f64, on: bool| {
            let mut t = target.clone();
            t.position = [0., 10., z];
            t.jammer_active = on;
            let r = Receiver::new(&p, [0., 10., 0.], std::slice::from_ref(&t), &env);
            (r.range_ft(&t, &flat), t)
        };
        // Quiet: the full nominal range.
        assert!((at(40_000., false).0 - NOMINAL_FT).abs() < 1e-6);
        // Jammed, well outside burn-through: 40 percent of it.
        let (far, _) = at(70_000., true);
        assert!((far - NOMINAL_FT * 0.4).abs() < 1.0);
        // Inside burn-through the jammer has no effect.
        let burn = burn_through_nmi(&jammer(0.30), &p, 1.).unwrap() * FEET_PER_NAUTICAL_MILE;
        let (near, t) = at(burn * 0.9, true);
        assert!((near - NOMINAL_FT).abs() < 1e-6, "burn {burn} range {near}");
        let r = Receiver::new(&p, [0., 10., 0.], std::slice::from_ref(&t), &env);
        assert!(r.detects(&t, 1., &flat));
        // Past the jammed range the radar does not detect.
        let (_, t) = at(NOMINAL_FT * 0.75, true);
        let r = Receiver::new(&p, [0., 10., 0.], std::slice::from_ref(&t), &env);
        assert!(!r.detects(&t, 1., &flat));
    }

    #[test]
    fn a_radar_on_a_ridge_loses_a_low_flier_by_its_look_down_coefficient() {
        // Looking down from 5,000 ft at a target 100 ft over the ground, the
        // record's look-down 50 costs it the same range it costs a fighter.
        let ground = |_: f64, _: f64| 0.;
        let mut low = nose_on(100.);
        low.position = [0., 100., 40_000.];
        let p = profile(50.);
        let env = Environment {
            ground: &ground,
            obscured: &|_, _| false,
        };
        let hill = Receiver::new(&p, [0., 5_000., 0.], std::slice::from_ref(&low), &env);
        let flat_site = Receiver::new(&p, [0., 10., 0.], std::slice::from_ref(&low), &env);
        assert!(hill.range_ft(&low, &ground) < NOMINAL_FT * 0.6);
        // A radar below its target never meets the clutter term.
        assert!((flat_site.range_ft(&low, &ground) - NOMINAL_FT).abs() < 1e-6);
    }

    /// A clean aircraft of PT signature `radar` as the host describes it to
    /// the planner.
    fn echo_of(radar: f64) -> PlannedEcho {
        PlannedEcho::of(
            &SignatureProfile {
                radar,
                ..SignatureProfile::default()
            },
            Configuration::CLEAN,
        )
    }

    #[test]
    fn the_planned_range_is_the_receivers_range_at_the_worst_aspect() {
        // A signature-1 aircraft with a radar overhead: the belly, 4 times
        // the nose-on signature, is the receiver's own answer, and the
        // planned range is that answer (the same law, not a copy).
        let mut top = nose_on(1.);
        top.position = [0., 40_000., 100.];
        top.basis = Basis::new(0., 0., 0.);
        let seen = range(&top);
        let planned = echo_of(1.).detection_ft(NOMINAL_FT, false);
        assert!((planned - NOMINAL_FT * 0.2).abs() < 1e-6, "{planned}");
        assert!((planned - seen).abs() < 100., "{planned} {seen}");
        // The jamming hook leaves the planned range whole today.
        assert_eq!(planned, planned_range_ft(NOMINAL_FT, 4., 1.));
    }

    #[test]
    fn no_receiver_sees_a_stealth_aircraft_beyond_its_planned_range() {
        // Every direction and bank the SA-6 class radar can see a signature-1
        // aircraft from, clean and with the bay open and gear down: never
        // beyond the range the planner draws its ring at.
        let planned = [
            (
                Configuration::CLEAN,
                echo_of(1.).detection_ft(NOMINAL_FT, false),
            ),
            (
                Configuration {
                    bay: 1.,
                    ..Configuration::CLEAN
                },
                echo_of(1.).detection_ft(NOMINAL_FT, true),
            ),
        ];
        for (configuration, ring) in planned {
            for azimuth in (0..360).step_by(15) {
                for bank in [-1.5, -0.7, 0., 0.7, 1.5] {
                    for height in [10., 5_000., 20_000., 40_000.] {
                        let a = (azimuth as f64).to_radians();
                        let mut target =
                            aircraft(1., [30_000. * a.sin(), height, 30_000. * a.cos()]);
                        target.configuration = configuration;
                        target.basis = Basis::new(a * 0.5, 0., bank);
                        let seen = range(&target);
                        assert!(
                            seen <= ring + 1e-6,
                            "{seen} beyond {ring} at {azimuth} {bank}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn an_open_bay_widens_the_planned_range_by_the_root_of_one_and_a_half() {
        let echo = echo_of(1.);
        let closed = echo.detection_ft(NOMINAL_FT, false);
        let open = echo.detection_ft(NOMINAL_FT, true);
        assert!((open / closed - 1.5_f64.sqrt()).abs() < 1e-9);
        // Gear and flaps are not part of the planned configuration.
        let down = PlannedEcho::of(
            &SignatureProfile {
                radar: 1.,
                ..SignatureProfile::default()
            },
            Configuration {
                gear: 1.,
                flaps: 1.,
                ..Configuration::CLEAN
            },
        );
        assert_eq!(down, echo);
    }

    #[test]
    fn a_ring_is_the_smaller_of_the_detection_range_and_the_reach() {
        let echo = echo_of(1.);
        let detected = echo.detection_ft(NOMINAL_FT, false);
        // A missile that reaches 75,000 ft of an 80,000 ft radar: held to
        // what the radar sees.
        assert_eq!(echo.ring_reach_ft(75_000., NOMINAL_FT, false), detected);
        // A weapon with less reach than the radar sees keeps it.
        assert_eq!(echo.ring_reach_ft(9_000., NOMINAL_FT, false), 9_000.);
        // Never larger, whatever the inputs.
        for reach in [0., 1., 9_000., 16_000., 75_000.] {
            for radar in [0.5, 1., 10., 24., 25., 50., 100., 400.] {
                for bay in [false, true] {
                    let ring = echo_of(radar).ring_reach_ft(reach, NOMINAL_FT, bay);
                    assert!(ring <= reach, "{ring} {reach}");
                }
            }
        }
        // No radar band (infrared, visual): stealth does nothing.
        assert_eq!(echo.ring_reach_ft(15_000., 0., false), 15_000.);
    }

    #[test]
    fn a_signature_100_aircraft_keeps_every_ring_exactly() {
        // The record's band is the range against signature 100, so even a
        // weapon whose reach is beyond its radar band (the energy rules'
        // reach at a helicopter) keeps it for an aircraft the radar sees at
        // the whole band, from signature 25 up (4 times that is 100).
        for radar in [25., 50., 100., 120., 400.] {
            for bay in [false, true] {
                let echo = echo_of(radar);
                for (reach, band) in [(95_000., 150_000.), (60_000., 50_000.), (7_500., 60_000.)] {
                    assert_eq!(echo.ring_reach_ft(reach, band, bay), reach, "{radar}");
                }
            }
        }
        assert_eq!(
            PlannedEcho::FULL.ring_reach_ft(75_000., 80_000., true),
            75_000.
        );
        assert_eq!(PlannedEcho::default(), PlannedEcho::FULL);
        // A stealth aircraft is held in.
        assert!(echo_of(10.).ring_reach_ft(75_000., NOMINAL_FT, false) < 75_000.);
    }

    #[test]
    fn stores_widen_the_planned_range() {
        let signature = SignatureProfile {
            radar: 1.,
            ..SignatureProfile::default()
        };
        let clean = PlannedEcho::of(&signature, Configuration::CLEAN);
        let tanks = PlannedEcho::of(
            &signature,
            Configuration::carrying(Stores {
                count: 2.,
                lbs: 2_000.,
            }),
        );
        // 3 per store and 2 per thousand pounds: 10 on top of 1, then 4 for
        // the belly: 44 against 4.
        assert!((tanks.clean - 44.).abs() < 1e-9 && (clean.clean - 4.).abs() < 1e-9);
        assert!(tanks.detection_ft(NOMINAL_FT, false) > clean.detection_ft(NOMINAL_FT, false) * 3.);
    }

    #[test]
    fn an_aircraft_with_no_signature_is_planned_at_full_size() {
        let none = SignatureProfile {
            radar: 0.,
            ..SignatureProfile::default()
        };
        assert_eq!(
            PlannedEcho::of(&none, Configuration::CLEAN),
            PlannedEcho::FULL
        );
        let nan = SignatureProfile {
            radar: f64::NAN,
            ..SignatureProfile::default()
        };
        assert_eq!(
            PlannedEcho::of(&nan, Configuration::CLEAN),
            PlannedEcho::FULL
        );
    }

    /// The B-52's `B52.ECM`: Transitional, strength 0.30, with the
    /// radar-deception mode.
    fn b52_ecm() -> JammerProfile {
        JammerProfile {
            record: "B52.ECM".into(),
            ..jammer(0.30)
        }
    }

    /// A surface radar of band `band_ft` as the live surface model builds it
    /// (the Basic receiver, radio band 0), on its own, not through
    /// [`surface_radar`].
    fn live_radar(band_ft: f64) -> RadarProfile {
        let mut p = profile(0.);
        p.search.maximum_ft = band_ft;
        p.track.maximum_ft = band_ft;
        p
    }

    /// The live receiver's detection edge against a jamming aircraft: the
    /// farthest distance at which [`Receiver::range_ft`], with the
    /// aircraft's own jammer on and heard, still reaches the aircraft.
    /// `at(d)` places the aircraft `d` feet from the antenna at the origin.
    fn live_edge(band_ft: f64, at: &dyn Fn(f64) -> Observable) -> f64 {
        let radar = live_radar(band_ft);
        let env = Environment {
            ground: &flat,
            obscured: &|_, _| false,
        };
        let seen = |d: f64| {
            let target = at(d);
            let receiver = Receiver::new(&radar, [0., 0., 0.], std::slice::from_ref(&target), &env);
            receiver.range_ft(&target, &flat) >= d
        };
        let (mut inside, mut outside) = (1., band_ft + 1.);
        assert!(seen(inside));
        for _ in 0..80 {
            let mid = 0.5 * (inside + outside);
            if seen(mid) {
                inside = mid;
            } else {
                outside = mid;
            }
        }
        inside
    }

    /// A B-52 (PT signature 100) carrying `stores`, its jammer on, level and
    /// heading +z: `overhead` puts it straight above the antenna (the belly,
    /// the worst aspect), else nose-on to it along -z.
    fn jamming_b52(stores: Stores, overhead: bool) -> impl Fn(f64) -> Observable {
        move |d: f64| {
            let mut a = aircraft(100., [0., 0., 0.]);
            a.configuration = Configuration::carrying(stores);
            a.jammer = Some(b52_ecm());
            a.jammer_active = true;
            if overhead {
                a.position = [0., d, 0.];
            } else {
                a.position = [0., 0., d];
                a.basis = Basis::new(std::f64::consts::PI, 0., 0.);
            }
            a
        }
    }

    #[test]
    fn a_jamming_b52s_planned_range_is_the_live_receivers_at_the_worst_aspect() {
        // RADAR-MERGE (2026-11-17): the AI's ring for a jamming aircraft is
        // the live receiver's own burn-through edge, not a copy of it. Pinned
        // for a B-52 against the SA-6 (80,000 ft) and the SA-2 class
        // (150,000 ft), clean and with stores, at the worst aspect (the
        // belly, straight overhead) the planner uses.
        let none = Stores::default();
        let loaded = Stores {
            count: 2.,
            lbs: 2_000.,
        };
        for band in [NOMINAL_FT, 150_000.] {
            for stores in [none, loaded] {
                let echo = PlannedEcho::of(
                    &SignatureProfile {
                        radar: 100.,
                        ..SignatureProfile::default()
                    },
                    Configuration::carrying(stores),
                )
                .jamming(Some(&b52_ecm()));
                let planned = echo.detection_ft(band, false);
                let live = live_edge(band, &jamming_b52(stores, true));
                assert!(
                    (planned - live).abs() < 1.,
                    "{band} {stores:?}: planned {planned} live {live}"
                );
                // A ring never grows: the jammed range is at most the clean one.
                assert!(planned <= planned_range_ft(band, echo.clean, 1.) + 1e-9);
            }
        }
        // The B-52's belly (4 times 100) keeps its echo above the noise out
        // to the SA-6's whole band, so its SA-6 ring is unchanged; against
        // the SA-2 class the jammer brings the clean B-52 in from 150,000 ft
        // to 120,000 ft (0.4 of twice the band, the jammer's full loss).
        let clean = PlannedEcho::of(
            &SignatureProfile {
                radar: 100.,
                ..SignatureProfile::default()
            },
            Configuration::CLEAN,
        )
        .jamming(Some(&b52_ecm()));
        assert!((clean.detection_ft(NOMINAL_FT, false) - NOMINAL_FT).abs() < 1e-6);
        assert!(
            (clean.detection_ft(150_000., false) - 120_000.).abs() < 1.,
            "{}",
            clean.detection_ft(150_000., false)
        );
    }

    #[test]
    fn the_jammed_range_follows_the_live_receiver_from_any_side() {
        // The same law nose-on, where the B-52's jammer does shrink the
        // SA-6's range (its nose, 100 against the belly's 400): the planner's
        // [`self_jammed_range_ft`] of the nose's signature is the receiver's
        // edge there too.
        let stores = Stores {
            count: 2.,
            lbs: 2_000.,
        };
        let nose = jamming_b52(stores, false)(10_000.);
        let effective =
            nose.signature
                .effective_radar(&nose.basis, [0., 0., -1.], nose.configuration);
        let planned = self_jammed_range_ft(&surface_radar(NOMINAL_FT), effective, &b52_ecm());
        let live = live_edge(NOMINAL_FT, &jamming_b52(stores, false));
        assert!((planned - live).abs() < 1., "planned {planned} live {live}");
        assert!(planned < NOMINAL_FT * 0.9, "{planned}");
    }

    #[test]
    fn the_planned_receiver_is_the_surface_one() {
        let planned = surface_radar(NOMINAL_FT);
        let live = live_radar(NOMINAL_FT);
        assert_eq!(planned.preset, live.preset);
        assert_eq!(planned.resistance, live.resistance);
        assert_eq!(planned.band, live.band);
        assert_eq!(planned.search.maximum_ft, live.search.maximum_ft);
        assert_eq!(planned.preset, SURFACE_PRESET);
    }

    #[test]
    fn a_jammer_shrinks_a_stealth_ring_and_one_that_cannot_radiate_does_not() {
        // A signature-1 aircraft (the B-2's) with a Late-Cold-War jammer of
        // strength 0.30 (`F18.ECM`): the SA-6 sees its belly at 16,000 ft
        // clean. With the jammer on, its burn-through is 4,804 ft (5 nmi
        // times the root of 0.04 over 1.6) and the range at distance d is
        // 16,000 (1 - 0.6 (d / 4,804 - 1)), which reaches d at 8,538 ft.
        let late = JammerProfile {
            record: "F18.ECM".into(),
            generation: Generation::LateColdWar,
            ..jammer(0.30)
        };
        let echo = echo_of(1.);
        let clean = echo.detection_ft(NOMINAL_FT, false);
        let jammed = echo
            .clone()
            .jamming(Some(&late))
            .detection_ft(NOMINAL_FT, false);
        assert!((clean - 16_000.).abs() < 1e-6, "{clean}");
        assert!((jammed - 8_538.).abs() < 1., "{jammed}");
        let ring = echo
            .clone()
            .jamming(Some(&late))
            .ring_reach_ft(75_000., NOMINAL_FT, false);
        assert!((ring - jammed).abs() < 1e-9);
        // No radar-deception mode, no strength or an unreviewed record: no
        // noise in the receiver, so the clean range.
        for quiet in [
            JammerProfile {
                radio_frequency: false,
                ..late.clone()
            },
            JammerProfile {
                strength: 0.,
                ..late.clone()
            },
            JammerProfile {
                generation: Generation::Unreviewed,
                ..late.clone()
            },
        ] {
            let range = echo
                .clone()
                .jamming(Some(&quiet))
                .detection_ft(NOMINAL_FT, false);
            assert_eq!(range, clean, "{quiet:?}");
        }
        // And `None` is the clean echo itself.
        assert_eq!(echo.clone().jamming(None), echo);
    }
}
