//! The AI aircraft's self-protection jammers (docs/radar.md, "Update SAM-2
//! (2026-11-16)"): which AI aircraft have their jammer on, decided on the
//! host each quarter second from what the tick's rows and surface show. The
//! rule itself is [`tore_sim::sensors::self_protection`]; this gathers its
//! inputs. A human's jammer is the human's switch (`J`), never this rule.
//!
//! The decision is written to the aircraft's combat row
//! (`Target::jammer_active`), which every radar reads: the aircraft radars
//! (the player's, other players', the AI's), the surface radars, the
//! warning receivers' emitter lists and the radar scopes' bearing strobes.
//! Agent decision, fitted gameplay tuning.
use crate::{
    surface::fire::{self, Arms},
    world::World,
};
use std::collections::BTreeSet;
use tore_sim::{
    attitude::Vector,
    combat::live::{self, NO_SIDE, Side},
    sensors::{
        Mode, RadarProfile,
        self_protection::{Cues, REVIEW_TICKS, inside_detection},
    },
};

/// A radar that can find an aircraft: where it looks from, whose it is and
/// how it detects.
pub(crate) struct Threat<'a> {
    pub side: Side,
    pub antenna: Vector,
    pub profile: &'a RadarProfile,
}

/// What one review knows: the hostile radar locks, the radar-guided missiles
/// in flight by target, and the radars on the air.
#[derive(Default)]
pub(crate) struct Review<'a> {
    pub locked: BTreeSet<u32>,
    pub guided: BTreeSet<u32>,
    pub threats: Vec<Threat<'a>>,
}

impl Review<'_> {
    /// The cues of the AI aircraft `row`, whose engine runs when `powered`.
    /// An aircraft whose jammer cannot radiate (none, unreviewed, no
    /// radio-frequency mode, failed: the row then has none), or that is
    /// down, dead or without power, has none.
    pub fn cues(
        &self,
        row: &live::Target,
        powered: bool,
        ground: &dyn Fn(f64, f64) -> f64,
    ) -> Cues {
        let works = powered
            && row.hp > 0
            && row.airborne
            && !row.on_ground
            && row.wreck.is_none()
            && row.jammer.as_ref().is_some_and(live::radiates);
        if !works {
            return Cues::default();
        }
        let seen = live::observable_of(row);
        Cues {
            locked: self.locked.contains(&row.id),
            guided_on: self.guided.contains(&row.id),
            // The cheap range test first; the terrain samples only for a
            // radar close enough to matter.
            inside_threat: self.threats.iter().any(|threat| {
                hostile(threat.side, row.side)
                    && inside_detection(threat.profile, threat.antenna, &seen, ground)
                    && fire::line_of_sight(threat.antenna, row.position, ground)
            }),
        }
    }
}

/// Two sides that fight each other: both named and different.
fn hostile(a: Side, b: Side) -> bool {
    a != NO_SIDE && b != NO_SIDE && a != b
}

/// The longest-reaching radar a unit's radar-directed weapons see with.
fn unit_radar(arms: &Arms) -> Option<&RadarProfile> {
    arms.weapons
        .iter()
        .filter_map(|w| w.radar.as_ref())
        .max_by(|a, b| a.search.maximum_ft.total_cmp(&b.search.maximum_ft))
}

impl World {
    /// What a review knows this tick ([`Review`]), from the AI's locks, the
    /// surface's last tick, the missiles in flight and every emitting radar.
    fn jammer_scene(&self) -> Review<'_> {
        let state = &self.combat.state;
        let mut review = Review::default();
        // Hostile radar locks: the AI's own, the surface's radar locks (as
        // the last surface tick left them) and a human's radar track.
        if let Some(wings) = self.ai_wings.as_ref() {
            review.locked = wings.radar_locks();
        }
        review.locked.extend(
            self.combat
                .surface
                .locks
                .iter()
                .filter(|(_, class)| *class == 3)
                .map(|(target, _)| *target),
        );
        for cockpit in &self.cockpits {
            let Some(own) = state.ownship(cockpit.plane.0) else {
                continue;
            };
            if crate::combat::launcher(&cockpit.flight).radar
                && own.sensors.mode() == Some(Mode::Tws)
                && let Some(id) = own.sensors.acquired()
            {
                review.locked.insert(id);
            }
        }
        // Radar-guided missiles in flight, by target.
        review.guided = state
            .projectiles
            .iter()
            .filter(|p| p.guidance.is_some() && state.weapon(p).seeker.signature == 3)
            .filter_map(|p| p.target)
            .collect();
        // The radars on the air: the surface's (a battery's radar, or a unit
        // seeing for its own radar-directed weapons), then each aircraft's.
        let arsenal = &self.terrain.surface.arsenal;
        let surface = &self.combat.surface;
        let radar_on = |unit| surface.unit(unit).is_some_and(|u| u.radar.on);
        for battery in &arsenal.batteries {
            if let (Some(arms), Some(profile)) =
                (arsenal.arms(battery.radar), battery.weapon.radar.as_ref())
                && radar_on(battery.radar)
            {
                review.threats.push(Threat {
                    side: battery.side,
                    antenna: surface.place(arms).eye,
                    profile,
                });
            }
        }
        for arms in arsenal.units.iter().filter(|a| a.battery.is_none()) {
            if let Some(profile) = unit_radar(arms)
                && radar_on(arms.unit)
            {
                review.threats.push(Threat {
                    side: arms.side,
                    antenna: surface.place(arms).eye,
                    profile,
                });
            }
        }
        if let Some(wings) = self.ai_wings.as_ref() {
            for slot in wings.slots() {
                if let Some(row) = state.targets.iter().find(|t| t.id == slot.id)
                    && row.hp > 0
                    && row.radar_emitting
                    && row.airborne
                    && let Some(profile) = wings
                        .configuration(slot.id)
                        .and_then(|c| c.sensors.radar.as_ref())
                {
                    review.threats.push(Threat {
                        side: row.side,
                        antenna: row.position,
                        profile,
                    });
                }
            }
        }
        for cockpit in &self.cockpits {
            if let Some(own) = state.ownship(cockpit.plane.0)
                && own.hp > 0
                && !own.radar_failed
                && crate::combat::launcher(&cockpit.flight).radar
                && let Some(profile) = own.configuration().sensors.radar.as_ref()
            {
                review.threats.push(Threat {
                    side: own.side,
                    antenna: cockpit.flight.position,
                    profile,
                });
            }
        }
        review
    }

    /// Each AI aircraft's jammer, reviewed every [`REVIEW_TICKS`] after the
    /// AI's step (so its rows stand where the AI flew them) and before the
    /// surface's (so a site sees this tick's jamming). Nothing changes
    /// between reviews.
    pub(crate) fn step_ai_jammers(&mut self) {
        let Some(wings) = self.ai_wings.as_ref() else {
            return;
        };
        let state = &self.combat.state;
        if !state.tick().is_multiple_of(REVIEW_TICKS) {
            return;
        }
        let review = self.jammer_scene();
        // Each AI aircraft's decision, in roster order.
        let terrain = &self.terrain;
        let ground = |x: f64, z: f64| f64::from(terrain.height(x as f32, z as f32));
        let decisions: Vec<(u32, Cues)> = wings
            .slots()
            .iter()
            .filter_map(|slot| {
                let row = state.targets.iter().find(|t| t.id == slot.id)?;
                let actor = wings.mission().actor(slot.id)?;
                let powered = actor.alive() && actor.flight().engine;
                Some((slot.id, review.cues(row, powered, &ground)))
            })
            .collect();
        for (id, cues) in &decisions {
            if let Some(row) = self.combat.state.targets.iter_mut().find(|t| t.id == *id) {
                row.jammer_active = cues.jam();
            }
        }
        self.jammer_review = decisions;
    }

    /// Diagnostics for the drivers (`--a2g-run`): for aircraft row `id`,
    /// each hostile radar on the air in its line of sight, as (distance,
    /// the radar's clean detection range against it now), nautical miles,
    /// nearest first. The ring a jammer review tests is the second number,
    /// capped at the warning receiver's 50 nmi.
    pub fn jammer_rings(&self, id: u32) -> Vec<(f64, f64)> {
        use tore_sim::sensors::{
            FEET_PER_NAUTICAL_MILE as NMI, detection::sight_distance_ft,
            self_protection::clean_range_ft,
        };
        let Some(row) = self.combat.state.targets.iter().find(|t| t.id == id) else {
            return Vec::new();
        };
        let review = self.jammer_scene();
        let terrain = &self.terrain;
        let ground = |x: f64, z: f64| f64::from(terrain.height(x as f32, z as f32));
        let seen = live::observable_of(row);
        let mut rings: Vec<(f64, f64)> = review
            .threats
            .iter()
            .filter(|threat| {
                hostile(threat.side, row.side)
                    && fire::line_of_sight(threat.antenna, row.position, &ground)
            })
            .map(|threat| {
                (
                    sight_distance_ft(threat.antenna, row.position) / NMI,
                    clean_range_ft(threat.profile, threat.antenna, &seen, &ground) / NMI,
                )
            })
            .collect();
        rings.sort_by(|a, b| a.0.total_cmp(&b.0));
        rings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_wings::{ENEMY_SIDE, FRIENDLY_SIDE};
    use crate::test_support::target;
    use tore_sim::sensors::{
        FEET_PER_NAUTICAL_MILE as NMI, Generation, JammerProfile, Preset, SignatureProfile, Volume,
    };

    /// An SA-2 class surface radar: 150,000 ft against a signature-100
    /// aircraft, all round, no look-down loss.
    fn sa2() -> RadarProfile {
        let volume = Volume {
            azimuth_rad: std::f64::consts::PI,
            elevation_rad: std::f64::consts::PI,
            minimum_ft: 0.,
            maximum_ft: 150_000.,
            minimum_relative_ft: f64::NEG_INFINITY,
            maximum_relative_ft: f64::INFINITY,
        };
        RadarProfile {
            record: "SA2A.JT".into(),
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

    /// The B-52's `B52.ECM`: Transitional, strength 0.30, radio-frequency.
    fn b52_ecm() -> JammerProfile {
        JammerProfile {
            record: "B52.ECM".into(),
            generation: Generation::Transitional,
            strength: 0.30,
            band: 0,
            radio_frequency: true,
        }
    }

    /// An enemy aircraft of PT radar signature `radar` with `jammer`,
    /// `nmi` north of the radar at `height` ft, flying straight at it.
    fn bomber(radar: f64, jammer: Option<JammerProfile>, nmi: f64, height: f64) -> live::Target {
        let mut row = target(9, [0., height, nmi * NMI], std::f64::consts::PI);
        row.signature = SignatureProfile {
            radar,
            ..SignatureProfile::default()
        };
        row.jammer = jammer;
        row.side = ENEMY_SIDE;
        row
    }

    fn flat(_: f64, _: f64) -> f64 {
        0.
    }

    fn site(profile: &RadarProfile, side: Side) -> Review<'_> {
        Review {
            threats: vec![Threat {
                side,
                antenna: [0., 10., 0.],
                profile,
            }],
            ..Review::default()
        }
    }

    #[test]
    fn a_b52_jams_inside_a_sites_ring_and_not_outside_it() {
        let radar = sa2();
        let review = site(&radar, FRIENDLY_SIDE);
        // Signature 100 is at the SA-2's nominal 24.7 nmi at any aspect.
        let inside = review.cues(&bomber(100., Some(b52_ecm()), 20., 20_000.), true, &flat);
        assert!(inside.inside_threat && inside.jam());
        let outside = review.cues(&bomber(100., Some(b52_ecm()), 26., 20_000.), true, &flat);
        assert_eq!(outside, Cues::default());
        // Its own side's radar is no threat.
        let own = site(&radar, ENEMY_SIDE);
        assert!(
            !own.cues(&bomber(100., Some(b52_ecm()), 20., 20_000.), true, &flat)
                .jam()
        );
    }

    #[test]
    fn a_lock_or_a_radar_missile_switches_it_on_anywhere() {
        let radar = sa2();
        let row = bomber(100., Some(b52_ecm()), 40., 20_000.);
        let mut review = site(&radar, FRIENDLY_SIDE);
        assert!(!review.cues(&row, true, &flat).jam());
        review.locked.insert(row.id);
        assert!(review.cues(&row, true, &flat).locked);
        review.locked.clear();
        review.guided.insert(row.id);
        assert!(review.cues(&row, true, &flat).guided_on);
    }

    #[test]
    fn a_stealthy_aircraft_jams_only_inside_its_own_small_ring() {
        // Signature 1 nose-on: a tenth of the SA-2's range, 2.47 nmi.
        let radar = sa2();
        let review = site(&radar, FRIENDLY_SIDE);
        let ring = 150_000. / NMI * 0.1;
        let near = bomber(1., Some(b52_ecm()), ring - 0.05, 10.);
        let far = bomber(1., Some(b52_ecm()), ring + 0.05, 10.);
        assert!(review.cues(&near, true, &flat).inside_threat);
        assert!(!review.cues(&far, true, &flat).jam());
        // An open bay widens the ring by the square root of 1.5.
        let mut open = bomber(1., Some(b52_ecm()), ring * 1.5f64.sqrt() - 0.05, 10.);
        open.configuration.bay = 1.;
        assert!(review.cues(&open, true, &flat).inside_threat);
    }

    #[test]
    fn no_power_no_working_jammer_or_no_air_means_no_jamming() {
        let radar = sa2();
        let mut review = site(&radar, FRIENDLY_SIDE);
        let row = bomber(100., Some(b52_ecm()), 20., 20_000.);
        review.locked.insert(row.id);
        assert!(review.cues(&row, true, &flat).jam());
        assert!(!review.cues(&row, false, &flat).jam(), "engine off");
        let failed = live::Target {
            jammer: None,
            ..row.clone()
        };
        assert!(
            !review.cues(&failed, true, &flat).jam(),
            "no jammer, or a failed one"
        );
        // The Tu-95's `TU95.ECM`: no radio-frequency mode, strength 0.
        let silent = live::Target {
            jammer: Some(JammerProfile {
                record: "TU95.ECM".into(),
                generation: Generation::Early,
                strength: 0.,
                radio_frequency: false,
                ..b52_ecm()
            }),
            ..row.clone()
        };
        assert!(
            !review.cues(&silent, true, &flat).jam(),
            "a record that cannot radiate"
        );
        let unreviewed = live::Target {
            jammer: Some(JammerProfile {
                generation: Generation::Unreviewed,
                ..b52_ecm()
            }),
            ..row.clone()
        };
        assert!(
            !review.cues(&unreviewed, true, &flat).jam(),
            "an unreviewed record"
        );
        let parked = live::Target {
            on_ground: true,
            ..row.clone()
        };
        assert!(!review.cues(&parked, true, &flat).jam(), "on the ground");
        let dead = live::Target { hp: 0, ..row };
        assert!(!review.cues(&dead, true, &flat).jam(), "destroyed");
    }

    #[test]
    fn terrain_between_hides_the_radar() {
        let radar = sa2();
        let review = site(&radar, FRIENDLY_SIDE);
        // A 30,000 ft ridge 10 nmi north, across the line.
        let ridge = |_: f64, z: f64| {
            if (z - 10. * NMI).abs() < 2_000. {
                30_000.
            } else {
                0.
            }
        };
        let row = bomber(100., Some(b52_ecm()), 20., 20_000.);
        assert!(review.cues(&row, true, &flat).inside_threat);
        assert!(!review.cues(&row, true, &ridge).inside_threat);
    }
}
