//! Original PCM, local avionics and physically delayed spatial effects.
use crate::{AppResult, menu::Action, situation};
pub mod music;
pub mod other;
mod seeker;
mod spatial;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{Arc, Mutex},
};

struct Clip {
    samples: Vec<u8>,
    rate: f64,
}
struct Voice {
    clip: Arc<Clip>,
    position: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RadioSource {
    Wing,
    Airport,
    Ejection,
}
/// Queued recordings for composed calls. A contact report alone can be a
/// dozen recordings; wing orders keep their own limit of 16.
const SPEECH_QUEUE: usize = 48;
struct RadioVoice {
    source: RadioSource,
    voice: Voice,
}
struct Mixer {
    spatial: spatial::Scene,
    seeker: seeker::Tone,
    seeker_voice: Option<Voice>,
    seeker_cue: Option<&'static str>,
    seeker_volume: f64,
    music: music::Music,
    situation: situation::Selector,
    engine: Option<Voice>,
    engine_aircraft: Option<tore_formats::aircraft::AircraftId>,
    burner: Option<Voice>,
    stall: Option<Voice>,
    stall_cue: Option<&'static str>,
    /// The RWR warning tone sounding, if any, and its loop.
    rwr: Option<Voice>,
    rwr_tone: Option<crate::rwr_tone::Tone>,
    flight_on: bool,
    flight_paused: bool,
    ejection_warning: bool,
    engine_gain: f32,
    burner_gain: f32,
    /// The engine loop's pitch factor: a rotorcraft's rotor speed, 1 for any
    /// other aircraft (the rotor sound follows NR).
    engine_pitch: f64,
    /// Where the engine and afterburner loops are heard from: inside the
    /// cockpit, or from the aircraft in an external view.
    engine_place: spatial::Placed,
    /// The listener at the previous tick, for its velocity; a view change
    /// starts again.
    last_listener: Option<(u8, [f64; 3])>,
    voices: Vec<Voice>,
    /// Engine start and stop sounds, which follow the Engine level.
    engine_cues: Vec<Voice>,
    ui_voices: Vec<Voice>,
    radio: VecDeque<RadioVoice>,
    /// Promo reel: offline capture keeps speech on its own stem, and
    /// counts started recordings so the edit can cut between phrases.
    radio_tap: Option<f32>,
    radio_started: u64,
    volumes: Volumes,
}
/// Promo reel: one offline block of the effects mix and its speech stem.
pub struct OfflineBlock {
    /// Stereo little-endian f32 effects, engines and cockpit sounds.
    pub effects: Vec<u8>,
    /// Mono little-endian f32 radio and crew speech, at the mixer's level.
    pub speech: Vec<u8>,
    /// Sample offsets in this block where a speech recording started.
    pub speech_starts: Vec<usize>,
}
/// The Sound/Music Prefs settings as mixer levels, each relative to TORE's
/// own mix (1 at the slider's default, 0 off), and the stereo image
/// ([spec](../../../docs/spec/sound-prefs.md)).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volumes {
    pub overall: f32,
    pub engine: f32,
    pub weapon_lock: f32,
    pub rwr: f32,
    pub stall: f32,
    pub radio: f32,
    pub flight_music: f32,
    pub other_music: f32,
    /// Stereo Separation, 0 (mono) to 100; 50 leaves directions as heard.
    pub separation: u8,
    /// Left and right exchanged.
    pub swap: bool,
}
impl Volumes {
    /// Every level off, the mixer's state until the saved settings arrive.
    pub const SILENT: Self = Self {
        overall: 0.,
        engine: 0.,
        weapon_lock: 0.,
        rwr: 0.,
        stall: 0.,
        radio: 0.,
        flight_music: 0.,
        other_music: 0.,
        separation: 50,
        swap: false,
    };
    /// Every level full with the full stereo image.
    #[cfg(test)]
    pub const FULL: Self = Self {
        overall: 1.,
        engine: 1.,
        weapon_lock: 1.,
        rwr: 1.,
        stall: 1.,
        radio: 1.,
        flight_music: 1.,
        other_music: 1.,
        separation: 50,
        swap: false,
    };
}
pub struct Audio {
    _stream: Option<cpal::Stream>,
    mixer: Arc<Mutex<Mixer>>,
    clips: BTreeMap<String, Arc<Clip>>,
    radio_phrases: BTreeMap<String, String>,
}
/// One weapon launch or bomb release sound a tick asks for: the record's
/// recording, how far away it is heard and, for an aircraft other than the
/// listener's own, who fired it and from where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Launch<'a> {
    pub gun: bool,
    /// The recording, the weapon record's `fireSound`.
    pub name: &'a str,
    /// The record's `maxSndDist` in feet; 0 when it is not known, as in a
    /// replay, which does not record it (fitted default 6,000 ft).
    pub max_distance_ft: i16,
    /// `None` for the listener's own aircraft, whose launch is heard from
    /// its cockpit or from `player_position`. Another aircraft's launch is
    /// heard from where that aircraft was (docs/spec/sound.md, "Other
    /// aircraft's launches").
    pub shooter: Option<Shooter>,
}
/// A [`Launch`] that keeps its own recording name, for one that waits.
#[derive(Clone, Debug, PartialEq)]
pub struct OwnedLaunch {
    pub gun: bool,
    pub name: String,
    pub max_distance_ft: i16,
    pub shooter: Option<Shooter>,
}
impl OwnedLaunch {
    pub fn of(launch: &Launch) -> Self {
        Self {
            gun: launch.gun,
            name: launch.name.to_owned(),
            max_distance_ft: launch.max_distance_ft,
            shooter: launch.shooter,
        }
    }
    pub fn launch(&self) -> Launch<'_> {
        Launch {
            gun: self.gun,
            name: &self.name,
            max_distance_ft: self.max_distance_ft,
            shooter: self.shooter,
        }
    }
}
/// What one simulation tick of single-player flight asks of the spatial
/// sound, kept until the frame's last tick is presented: where the listener
/// was, what the tick emitted and launched, and where the player was. The
/// sources and loops are the frame's last tick's ([`Audio::spatial_frame`]).
#[derive(Clone, Debug)]
pub struct SpatialStep {
    pub listener: tore_sim::acoustics::Listener,
    pub emissions: Vec<tore_sim::acoustics::Emission>,
    pub launches: Vec<OwnedLaunch>,
    pub player_position: [f64; 3],
    pub player_velocity: [f64; 3],
}
/// An aircraft other than the listener's own that fired a weapon.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shooter {
    pub id: u32,
    pub position: [f64; 3],
}
impl<'a> Launch<'a> {
    pub fn new(name: &'a str, max_distance_ft: i16) -> Self {
        Self {
            name,
            gun: false,
            max_distance_ft,
            shooter: None,
        }
    }
    pub fn with_gun(mut self, gun: bool) -> Self {
        self.gun = gun;
        self
    }
    /// A launch whose record is not at hand.
    pub fn named(name: &'a str) -> Self {
        Self::new(name, 0)
    }
    /// Another aircraft's launch, `id` having fired it at `position`.
    pub fn by(id: u32, position: [f64; 3], name: &'a str, max_distance_ft: i16) -> Self {
        Self {
            shooter: Some(Shooter { id, position }),
            ..Self::new(name, max_distance_ft)
        }
    }
}
/// The launches that actually sound out of one tick's releases. The original
/// asks for a weapon's sound once per fire call, after the call has made all
/// its projectiles, so a 3-, 6- or 7-bomb pack is one sound however many
/// bombs leave. The simulation reports every projectile, so the same
/// recording asked for twice by the same aircraft in a tick is the same
/// call's sound and plays once (docs/spec/sound.md#weapon-launch-and-bomb-release).
/// Two aircraft dropping the same bomb in one tick are two calls and sound
/// twice.
pub fn one_sound_per_release<'a>(releases: &[Launch<'a>]) -> Vec<Launch<'a>> {
    let mut sounds: Vec<Launch<'a>> = Vec::with_capacity(releases.len());
    for launch in releases {
        let same = |l: &&mut Launch<'a>| {
            l.name == launch.name && l.shooter.map(|s| s.id) == launch.shooter.map(|s| s.id)
        };
        match sounds.iter_mut().find(same) {
            // The farther-reaching record's distance stands.
            Some(seen) => seen.max_distance_ft = seen.max_distance_ft.max(launch.max_distance_ft),
            None => sounds.push(*launch),
        }
    }
    sounds
}
/// The most other aircraft's launches one tick sounds (agent decision).
/// Anything more is a mass salvo too far off to tell apart; the nearest win.
pub const OTHER_LAUNCH_VOICES: usize = 4;
/// Rank other-shooter emissions by distance before the voice cap. Hearing
/// range applies at arrival: a moving listener may enter range in flight.
/// The listener's own launches (no shooter) are not among them.
pub fn nearest_launches<'a>(
    sounds: &[Launch<'a>],
    listener: tore_sim::acoustics::Listener,
    limit: usize,
) -> Vec<Launch<'a>> {
    let mut heard: Vec<(f64, Launch<'a>)> = sounds
        .iter()
        .filter_map(|launch| {
            let shooter = launch.shooter?;
            let d: [f64; 3] = std::array::from_fn(|i| shooter.position[i] - listener.position[i]);
            let distance = d.iter().map(|v| v * v).sum::<f64>();
            distance.is_finite().then_some((distance, *launch))
        })
        .collect();
    heard.sort_by(|a, b| a.0.total_cmp(&b.0));
    heard.truncate(limit);
    heard.into_iter().map(|(_, launch)| launch).collect()
}
/// Each weapon record's launch sound and reach, by record name
/// (`AGM65A.JT`), for the launches whose record is not at hand: a
/// multiplayer client and a replay name the weapon and nothing more.
#[derive(Clone, Debug, Default)]
pub struct LaunchSounds {
    by_record: BTreeMap<String, (String, i16)>,
    guns: std::collections::BTreeSet<String>,
}
impl LaunchSounds {
    /// Reads every weapon record in `resources`.
    pub fn of(resources: &BTreeMap<String, Vec<u8>>) -> Self {
        let mut guns = std::collections::BTreeSet::new();
        let by_record = resources
            .iter()
            .filter(|(name, _)| name.ends_with(".JT"))
            .filter_map(|(name, bytes)| {
                let weapon = tore_formats::weapons::Weapon::parse(name, bytes).ok()?;
                if tore_sim::combat::live::is_gun(&weapon) {
                    guns.insert(name.clone());
                }
                let sound = tore_sim::combat::release_sound(&weapon)?.to_owned();
                Some((name.clone(), (sound, weapon.effects.max_sound_distance)))
            })
            .collect();
        Self { by_record, guns }
    }
    /// Shared network/replay lookup, also used by device-free checks.
    pub fn heard(&self, record: &str, shooter: u32, position: [f64; 3]) -> Option<Heard> {
        let (sound, max_distance_ft) = self.get(record)?;
        Some(Heard {
            shooter,
            position,
            sound: sound.to_owned(),
            max_distance_ft,
            gun: self.is_gun(record),
        })
    }
    pub fn is_gun(&self, record: &str) -> bool {
        self.guns.contains(record)
    }
    /// A table of `(record, recording, feet)` rows, for tests.
    #[cfg(test)]
    pub fn from_rows(rows: &[(&str, &str, i16)]) -> Self {
        Self {
            guns: Default::default(),
            by_record: rows
                .iter()
                .map(|(record, sound, feet)| (record.to_string(), (sound.to_string(), *feet)))
                .collect(),
        }
    }
    #[cfg(test)]
    pub fn from_gun_rows(rows: &[(&str, &str, i16)]) -> Self {
        let mut table = Self::from_rows(rows);
        table.guns = rows
            .iter()
            .map(|(record, _, _)| record.to_string())
            .collect();
        table
    }
    /// The recording a launch of `record` plays and how far it is heard.
    pub fn get(&self, record: &str) -> Option<(&str, i16)> {
        self.by_record
            .get(record)
            .map(|(sound, feet)| (sound.as_str(), *feet))
    }
}
/// Where `shooter` is in `snapshot`, for a launch that names only who fired
/// it: its aircraft, else the projectile it just made. A surface unit's
/// launch sounds from the projectile (the launcher's mount, not the unit's
/// centre) when the picture still holds it.
pub fn shooter_position(
    snapshot: &crate::snapshot::RenderSnapshot,
    shooter: u32,
    projectile: Option<u32>,
) -> Option<[f64; 3]> {
    if snapshot.player.id == shooter {
        return Some(snapshot.player.position);
    }
    let round = || {
        let id = projectile?;
        snapshot
            .projectiles
            .iter()
            .find(|p| p.id == id)
            .map(|p| p.position)
    };
    let pose = || snapshot.target(shooter).map(|pose| pose.position);
    if crate::surface_fx::is_unit(shooter) {
        round().or_else(pose)
    } else {
        pose().or_else(round)
    }
}
/// Tells the launches new in a tick's combat state, for the sound of every
/// shooter but the listener's own: aircraft and surface units alike (John
/// 2026-10-12). The shared mixer groups gun rounds into bounded bursts.
#[derive(Clone, Debug, Default)]
pub struct LaunchWatch {
    /// The projectile ids of the last call, sorted and without repeats.
    known: Vec<u32>,
}
/// A launch the watch found: the firing aircraft, where it was, and the
/// record's recording and reach.
#[derive(Clone, Debug, PartialEq)]
pub struct Heard {
    pub gun: bool,
    pub shooter: u32,
    pub position: [f64; 3],
    pub sound: String,
    pub max_distance_ft: i16,
}
impl LaunchWatch {
    /// Clients reconstruct rounds from GunBurst/SurfaceBurst messages. Those
    /// rounds have no WireEvent::Launch, but carry the original weapon name.
    pub fn fresh_guns(
        &mut self,
        picture: &crate::snapshot::RenderSnapshot,
        own: u32,
        catalog: &LaunchSounds,
    ) -> Vec<Heard> {
        let heard = picture
            .projectiles
            .iter()
            .filter(|p| p.gun && p.owner != own && !self.knows(p.id))
            .filter_map(|p| {
                catalog.heard(
                    &p.weapon,
                    p.owner,
                    shooter_position(picture, p.owner, Some(p.id)).unwrap_or(p.previous),
                )
            })
            .collect();
        self.learn(picture.projectiles.iter().filter(|p| p.gun).map(|p| p.id));
        heard
    }
    fn knows(&self, id: u32) -> bool {
        self.known.binary_search(&id).is_ok()
    }
    /// Makes `ids` the projectiles known, in the list that was there.
    fn learn(&mut self, ids: impl Iterator<Item = u32>) {
        self.known.clear();
        self.known.extend(ids);
        self.known.sort_unstable();
        self.known.dedup();
    }
    /// The launches of the projectiles new since the last call, except those
    /// of `own`, in id order.
    pub fn fresh(&mut self, state: &tore_sim::combat::live::State, own: u32) -> Vec<Heard> {
        use tore_sim::combat::live;
        let mut fresh: Vec<&live::Projectile> = state
            .projectiles
            .iter()
            .filter(|p| !self.knows(p.id))
            .collect();
        fresh.sort_by_key(|p| p.id);
        self.learn(state.projectiles.iter().map(|p| p.id));
        fresh
            .into_iter()
            .filter(|p| p.owner != own)
            .filter_map(|p| {
                let weapon = state.weapon(p);
                Some(Heard {
                    gun: live::is_gun(weapon),
                    shooter: p.owner,
                    position: p.position,
                    sound: tore_sim::combat::release_sound(weapon)?.to_owned(),
                    max_distance_ft: weapon.effects.max_sound_distance,
                })
            })
            .collect()
    }
}
/// A looping sound heard from where it is: a burning crash site or another
/// aircraft's engine. Presentation only (docs/audio.md).
#[derive(Clone, Debug, PartialEq)]
pub struct LoopSource {
    /// Which loop this is from tick to tick: a kind and an identity.
    pub key: (u8, u64),
    pub clip: String,
    pub position: [f64; 3],
    pub velocity: [f64; 3],
    /// Level within `reference` feet; it falls with distance and is silent
    /// at `maximum`.
    pub gain: f32,
    pub reference: f64,
    pub maximum: f64,
    /// Pitch factor on the loop besides the Doppler shift: a rotorcraft's
    /// rotor speed for its engine, 1 for anything else.
    pub pitch: f64,
}
/// Lowest and highest Doppler pitch ratio (fitted).
pub const DOPPLER_LIMITS: (f64, f64) = (0.5, 2.0);
/// An aircraft engine is heard out to the 15,000 feet every FA aircraft
/// file gives its engine loop, at full level within 150 feet (fitted).
const ENGINE_REFERENCE_FT: f64 = 150.;
const ENGINE_MAXIMUM_FT: f64 = 15000.;
/// Heard from outside, an engine is this much louder than from its cockpit
/// (opinionated, John 2026-09-28: sound outside is louder).
const ENGINE_OUTSIDE: f64 = 2.;
/// A crash-site fire's loop level (fitted) and full-level distance; the
/// original's own fire loop reaches 2,000 feet.
const FIRE_LEVEL: f32 = 0.3;
const FIRE_REFERENCE_FT: f64 = 100.;
/// Another aircraft's engine plays at this throttle's level (fitted: an AI
/// throttle is not observed here).
const OTHER_THROTTLE: f64 = 0.75;

/// The fires and other aircraft's engines in a picture, as loops. `engines`
/// names each aircraft type's engine recordings.
pub fn loop_sources(
    snapshot: &crate::snapshot::RenderSnapshot,
    engines: &[(tore_formats::aircraft::AircraftId, EngineSounds)],
) -> Vec<LoopSource> {
    use tore_sim::combat::blast::{self, MarkKind};
    let mut out: Vec<LoopSource> = snapshot
        .marks
        .iter()
        .filter(|m| m.kind == MarkKind::Fire && m.strength > 0.)
        .map(|m| LoopSource {
            key: (0, blast::pick(m.position, 4, u16::MAX).into()),
            clip: blast::FIRE_SOUND.into(),
            position: m.position,
            velocity: [0.; 3],
            gain: FIRE_LEVEL * m.strength,
            reference: FIRE_REFERENCE_FT,
            maximum: blast::FIRE_SOUND_FT,
            pitch: 1.,
        })
        .collect();
    for pose in &snapshot.targets {
        let Some(sounds) = pose
            .aircraft
            .and_then(|id| engines.iter().find(|(known, _)| *known == id))
            .map(|(_, sounds)| sounds)
        else {
            continue;
        };
        if !pose.airborne || pose.crashed || !pose.engine.lit {
            continue;
        }
        let place = |key: u8, clip: &Option<String>, gain: f32| {
            clip.as_ref().map(|clip| LoopSource {
                key: (key, u64::from(pose.id)),
                clip: clip.clone(),
                position: pose.position,
                velocity: pose.velocity,
                gain,
                reference: ENGINE_REFERENCE_FT,
                maximum: ENGINE_MAXIMUM_FT,
                pitch: if key == 1 {
                    rotor_pitch(pose.engine.rotor, 0., 0.)
                } else {
                    1.
                },
            })
        };
        out.extend(place(1, &sounds.engine, engine_gain(OTHER_THROTTLE)));
        if pose.engine.afterburner {
            out.extend(place(2, &sounds.burner, BURNER_GAIN));
        }
    }
    out
}

/// Presentation-only observations for the screen of the human who flies
/// `plane`, whose flight is `player`. No aircraft or missile control is
/// changed. The plane's own source is labelled with its own id, which the
/// listener names ([`tore_sim::acoustics::Listener::own`]); no row of the
/// state stands in for it.
pub fn spatial_sources(
    combat: &tore_sim::combat::live::State,
    plane: u32,
    player: &crate::flight::State,
) -> Vec<tore_sim::acoustics::Source> {
    use tore_sim::acoustics::{Source, SourceId};
    let mut sources = vec![Source {
        id: SourceId::Aircraft(plane),
        position: player.position,
        velocity: player.velocity,
    }];
    sources.extend(
        combat
            .targets
            .iter()
            .filter(|t| t.airborne && t.id != plane)
            .map(|t| Source {
                id: SourceId::Aircraft(t.id),
                position: t.position,
                velocity: t.velocity,
            }),
    );
    sources.extend(
        combat
            .projectiles
            .iter()
            .filter(|p| tore_sim::combat::missiles::Profile::for_weapon(combat.weapon(p)).is_some())
            .map(|p| Source {
                id: SourceId::Missile(p.id),
                position: p.position,
                velocity: std::array::from_fn(|i| (p.position[i] - p.previous[i]) * 120.),
            }),
    );
    sources
}
/// [`spatial_sources`] from a drawn snapshot, for the replay viewer: the
/// player, every airborne aircraft and every missile with a reviewed
/// profile, a missile's velocity taken from its last tick of travel as
/// live flight takes it. Presentation only, like its live twin.
pub fn snapshot_sources(
    snapshot: &crate::snapshot::RenderSnapshot,
) -> Vec<tore_sim::acoustics::Source> {
    use tore_sim::acoustics::{Source, SourceId};
    let player = &snapshot.player;
    let mut sources = vec![Source {
        id: SourceId::Aircraft(player.id),
        position: player.position,
        velocity: player.velocity,
    }];
    sources.extend(
        snapshot
            .targets
            .iter()
            .filter(|t| t.airborne)
            .map(|t| Source {
                id: SourceId::Aircraft(t.id),
                position: t.position,
                velocity: t.velocity,
            }),
    );
    sources.extend(
        snapshot
            .projectiles
            .iter()
            .filter(|p| tore_sim::combat::missiles::Profile::reviewed(&p.weapon))
            .map(|p| Source {
                id: SourceId::Missile(p.id),
                position: p.position,
                velocity: std::array::from_fn(|i| (p.position[i] - p.previous[i]) * 120.),
            }),
    );
    sources
}
/// Aircraft profile keys of the engine recordings.
const ENGINE_LOOP: &str = "loopSound";
const BURNER_LOOP: &str = "secondSound";
const ENGINE_START: &str = "engineOnSound";
const ENGINE_STOP: &str = "engineOffSound";
/// Engine loop gain for a running engine at `throttle`, 0 to 1.
fn engine_gain(throttle: f64) -> f32 {
    0.08 + 0.15 * throttle as f32
}
/// The engine loop's pitch factor for a rotorcraft at rotor speed `nr` (a
/// share of the governed 100 percent; zero or none for any other aircraft,
/// which keep the recording's pitch): the rotor sound follows NR, so a
/// bleeding rotor drops and an overspeeding one rises. Buffeting (the
/// vortex ring state, retreating blade stall), 0 to 1, adds a warble at 9 Hz
/// of up to 4 percent, `seconds` into the flight. Presentation only;
/// `opinionated`, the sizes are an agent decision (VTOL overhaul slice P7).
pub(crate) fn rotor_pitch(nr: f64, buffet: f64, seconds: f64) -> f64 {
    if nr.is_nan() || nr <= 0. {
        return 1.;
    }
    nr.clamp(0.3, 1.3)
        * (1. + 0.04 * buffet.clamp(0., 1.) * (std::f64::consts::TAU * 9. * seconds).sin())
}
/// The warning tone of a rotor warning: the stall horn for LOW ROTOR, the
/// stall warning for ROTOR OVERSPEED and the V-22's GEAR SPEED, once the
/// condition has held long enough to be announced (the same quarter second
/// as its message).
pub(crate) fn rotor_cue(flight: &crate::flight::State) -> Option<&'static str> {
    const DEBOUNCE: u32 = 30;
    let held = flight.lift_controls.warnings;
    if flight.crashed {
        None
    } else if held.low_rotor >= DEBOUNCE {
        Some("&STALL.5K")
    } else if held.rotor_overspeed >= DEBOUNCE || held.gear_speed >= DEBOUNCE {
        Some("&STALLWR.5K")
    } else {
        None
    }
}
/// The player's warning tone: the stall warning, or else a rotor warning.
/// Shared with the mission recorder.
pub(crate) fn warning_cue(flight: &crate::flight::State, ground: f64) -> Option<&'static str> {
    stall_cue(flight.stall_alert(ground)).or_else(|| rotor_cue(flight))
}
/// The RWR warning tone's level at the default settings. The original plays
/// it at 200 of 255 scaled by RWR 50% and Overall 75% twice, and an ordinary
/// level-255 effect at 255 scaled by Overall once; TORE plays such an effect
/// at 0.4, so the tone keeps that ratio.
const RWR_LEVEL: f32 = 0.4 * 200. / 255. * 0.5 * 0.75;
/// Afterburner loop gain while the burner is lit.
const BURNER_GAIN: f32 = 0.15;
/// The engine recordings an aircraft profile names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EngineSounds {
    /// The engine and afterburner loops.
    pub engine: Option<String>,
    pub burner: Option<String>,
    /// Played once as the engine starts or stops.
    pub start: Option<String>,
    pub stop: Option<String>,
}
impl EngineSounds {
    pub fn of(aircraft: &tore_formats::aircraft::Aircraft) -> Self {
        let get = |key: &str| aircraft.sounds.get(key).cloned();
        Self {
            engine: get(ENGINE_LOOP),
            burner: get(BURNER_LOOP),
            start: get(ENGINE_START),
            stop: get(ENGINE_STOP),
        }
    }
}
/// The engine recordings of the aircraft types a flight loaded, found when
/// the set of types is first seen and kept while it is the same set. A type
/// is told apart by where it is loaded and by its identity, so a new mission's
/// types start the list over.
#[derive(Default)]
pub struct EngineSoundsCache {
    key: Vec<(usize, tore_formats::aircraft::AircraftId)>,
    sounds: Vec<(tore_formats::aircraft::AircraftId, EngineSounds)>,
}
impl EngineSoundsCache {
    /// `(id, sounds)` for each of `models`, in their order.
    pub fn of<'a>(
        &mut self,
        models: impl Iterator<Item = &'a tore_world::aircraft_type::AircraftType> + Clone,
    ) -> &[(tore_formats::aircraft::AircraftId, EngineSounds)] {
        let key = |model: &tore_world::aircraft_type::AircraftType| {
            (std::ptr::from_ref(model) as usize, model.profile.id)
        };
        if self.key.len() != models.clone().count()
            || !self.key.iter().copied().eq(models.clone().map(key))
        {
            self.key = models.clone().map(key).collect();
            self.sounds = models
                .map(|model| (model.profile.id, EngineSounds::of(&model.profile)))
                .collect();
        }
        &self.sounds
    }
}
/// The engine of the aircraft a replay is watching, for
/// [`Audio::replay_loops`].
#[derive(Clone, Debug, PartialEq)]
pub struct EngineLoops {
    /// The aircraft type; a change of type swaps the loops.
    pub aircraft: tore_formats::aircraft::AircraftId,
    pub sounds: EngineSounds,
    /// The engine runs with the pilot aboard.
    pub running: bool,
    /// Throttle, 0 to 1.
    pub throttle: f64,
    /// The afterburner is lit.
    pub afterburner: bool,
    /// Rotor speed, a share of the governed 100 percent, when the aircraft
    /// is a rotorcraft that recorded one: the rotor sound follows it.
    pub rotor_speed: Option<f64>,
}
fn cue(action: Action) -> Option<&'static str> {
    match action {
        Action::Click
        | Action::QuickMission
        | Action::FreeFlight
        | Action::LeaveFeedback
        | Action::OpenUpdate
        | Action::ToggleUpdates
        | Action::Replays
        | Action::Back => Some("&BUTTON.11K"),
        Action::Toggle => Some("&SWITCH.11K"),
        Action::RockerUp => Some("&ROCKUP.11K"),
        Action::RockerDown => Some("&ROCKDN.11K"),
        Action::OrdnanceWeapon => Some("&ARMWPN.5K"),
        Action::OrdnanceAmmunition => Some("&ARMBLLT.5K"),
        Action::OrdnanceFuel => Some("&ARMDRIP.11K"),
        // Mouse hover and keyboard focus changes never play a sound.
        _ => None,
    }
}
impl Voice {
    fn finished(&self) -> bool {
        self.position >= self.clip.samples.len() as f64
    }
    fn next(&mut self, rate: f64, looping: bool) -> f32 {
        if self.position >= self.clip.samples.len() as f64 {
            if looping {
                self.position %= self.clip.samples.len() as f64;
            } else {
                return 0.0;
            }
        }
        let at = self.position as usize;
        let next = if at + 1 < self.clip.samples.len() {
            at + 1
        } else if looping {
            0
        } else {
            at
        };
        let t = (self.position - at as f64) as f32;
        let value = ((self.clip.samples[at] as f32 - 128.) * (1.0 - t)
            + (self.clip.samples[next] as f32 - 128.) * t)
            / 128.;
        self.position += self.clip.rate / rate;
        value
    }
}
impl Audio {
    pub fn new(
        sounds: BTreeMap<String, Vec<u8>>,
        scripts: &BTreeMap<String, Vec<u8>>,
        resources: &BTreeMap<String, Vec<u8>>,
    ) -> AppResult<Self> {
        Self::create(sounds, scripts, resources, false)
    }
    /// Reel-only, deterministic mixer with no sound device or wall clock.
    pub fn offline(
        sounds: BTreeMap<String, Vec<u8>>,
        scripts: &BTreeMap<String, Vec<u8>>,
        resources: &BTreeMap<String, Vec<u8>>,
    ) -> AppResult<Self> {
        Self::create(sounds, scripts, resources, true)
    }
    pub fn offline_radio_active(&self) -> bool {
        !self
            .mixer
            .lock()
            .expect("offline audio mutex")
            .radio
            .is_empty()
    }
    pub fn offline_samples(&self, frames: usize) -> OfflineBlock {
        let mut mixer = self.mixer.lock().expect("offline audio mutex");
        let mut block = OfflineBlock {
            effects: Vec::with_capacity(frames * 8),
            speech: Vec::with_capacity(frames * 4),
            speech_starts: Vec::new(),
        };
        for index in 0..frames {
            let started = mixer.radio_started;
            mixer.radio_tap = Some(0.);
            for sample in mixer.frame(48_000.) {
                block.effects.extend_from_slice(&sample.to_le_bytes());
            }
            let speech = mixer.radio_tap.unwrap_or_default().clamp(-1., 1.);
            block.speech.extend_from_slice(&speech.to_le_bytes());
            if mixer.radio_started != started {
                block.speech_starts.push(index);
            }
        }
        mixer.voices.retain(|v| !v.finished());
        mixer.engine_cues.retain(|v| !v.finished());
        mixer.ui_voices.retain(|v| !v.finished());
        block
    }
    /// A flight score from its start, with the sample offset and source file
    /// of each phrase the phrase player chose.
    pub fn offline_music(&self, score: usize, frames: usize) -> (Vec<u8>, Vec<(usize, String)>) {
        let mut mixer = self.mixer.lock().expect("offline audio mutex");
        mixer.music.start(score);
        let mut bytes = Vec::with_capacity(frames * 8);
        let mut cues = Vec::new();
        for index in 0..frames {
            let phrases = mixer.music.phrases;
            let sample = mixer.music.next(48_000.);
            if mixer.music.phrases != phrases {
                cues.push((index, mixer.music.phrase_name.clone().unwrap_or_default()));
            }
            bytes.extend_from_slice(&sample.to_le_bytes());
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        (bytes, cues)
    }
    /// One imported recording, resampled to 48 kHz mono f32 as the mixer plays it.
    pub fn offline_clip(&self, name: &str) -> Option<Vec<u8>> {
        let clip = self.clips.get(name)?.clone();
        let mut voice = Voice { clip, position: 0. };
        let mut bytes = Vec::new();
        while !voice.finished() {
            bytes.extend_from_slice(&voice.next(48_000., false).to_le_bytes());
        }
        Some(bytes)
    }
    fn create(
        sounds: BTreeMap<String, Vec<u8>>,
        scripts: &BTreeMap<String, Vec<u8>>,
        resources: &BTreeMap<String, Vec<u8>>,
        offline: bool,
    ) -> AppResult<Self> {
        let clips = sounds
            .into_iter()
            .map(|(name, bytes)| {
                let pcm = tore_formats::pcm::Pcm::parse(&name, &bytes)?;
                let rate = pcm.rate as f64;
                let samples = if pcm.samples.len() == bytes.len() {
                    bytes
                } else {
                    pcm.samples.to_vec()
                };
                Ok((name, Arc::new(Clip { samples, rate })))
            })
            .collect::<tore_formats::Result<BTreeMap<_, _>>>()?;
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .subsec_nanos();
        let music = music::Music::new(&clips, scripts, if offline { 1 } else { seed });
        let seeker_volume = std::env::var("TORE_SEEKER_VOLUME")
            .ok()
            .map(|v| v.parse::<f64>())
            .transpose()?
            .unwrap_or(0.30);
        if !seeker_volume.is_finite() || !(0. ..=1.).contains(&seeker_volume) {
            return Err("TORE_SEEKER_VOLUME requires 0..1".into());
        }
        let mixer = Arc::new(Mutex::new(Mixer {
            spatial: spatial::Scene::default(),
            seeker: seeker::Tone::default(),
            seeker_voice: None,
            seeker_cue: None,
            seeker_volume,
            music,
            situation: situation::Selector::default(),
            engine: None,
            engine_aircraft: None,
            burner: None,
            stall: None,
            stall_cue: None,
            rwr: None,
            rwr_tone: None,
            flight_on: false,
            flight_paused: false,
            ejection_warning: false,
            engine_gain: 0.,
            engine_pitch: 1.,
            burner_gain: 0.,
            engine_place: spatial::Placed::inside(),
            last_listener: None,
            voices: Vec::with_capacity(8),
            engine_cues: Vec::new(),
            ui_voices: Vec::with_capacity(8),
            radio: VecDeque::new(),
            radio_tap: offline.then_some(0.),
            radio_started: 0,
            // Stay silent until the app has restored the user's saved preferences.
            volumes: Volumes::SILENT,
        }));
        let stream = if offline {
            None
        } else {
            let device = cpal::default_host()
                .default_output_device()
                .ok_or("no default audio output device")?;
            let supported = device.default_output_config()?;
            let config = supported.config();
            let stream = match supported.sample_format() {
                cpal::SampleFormat::F32 => build::<f32>(&device, &config, mixer.clone())?,
                cpal::SampleFormat::I16 => build::<i16>(&device, &config, mixer.clone())?,
                cpal::SampleFormat::U16 => build::<u16>(&device, &config, mixer.clone())?,
                _ => return Err("unsupported audio device sample format".into()),
            };
            stream.play()?;
            log::info!(
                "Audio: {} ({} Hz, {} channels)",
                device.name()?,
                config.sample_rate.0,
                config.channels
            );
            Some(stream)
        };
        let radio_phrases: BTreeMap<_, _> = tore_formats::radio::STEMS
            .iter()
            .filter_map(|(stem, _)| {
                let bytes = resources.get(&format!("TORE_RADIO_{stem}"))?;
                if bytes.is_empty()
                    || bytes.len() > 127
                    || !bytes.iter().all(|b| (32..127).contains(b))
                {
                    return None;
                }
                Some((stem.to_string(), String::from_utf8(bytes.clone()).ok()?))
            })
            .collect();
        let missing_ejection: Vec<_> = [
            "^EJECTX3.5K",
            "^EJECTNG.5K",
            "^PUNCH.5K",
            "&EJECT.5K",
            "&CHUTE.5K",
        ]
        .into_iter()
        .filter(|name| !clips.contains_key(*name))
        .collect();
        if !missing_ejection.is_empty() {
            log::warn!(
                "Optional ejection audio unavailable: {}. Reimport retail media; pilot simulation remains available.",
                missing_ejection.join(", ")
            );
        }
        let missing = missing_airport_audio(&clips, &radio_phrases);
        if !missing.is_empty() {
            log::warn!(
                "Optional airport radio unavailable for {}. Reimport retail media to refresh the cache; tower text remains available.",
                missing.join(", ")
            );
        }
        Ok(Self {
            _stream: stream,
            mixer,
            clips,
            radio_phrases,
        })
    }
    /// A new order supersedes pending radio, never flight execution.
    pub fn radio(&self, stems: &[&str], interrupt: bool) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.enqueue_radio(
                &self.clips,
                &self.radio_phrases,
                stems,
                RadioSource::Wing,
                interrupt,
            );
        }
    }

    /// Transition-owned cockpit/seat audio. Speaker assignment is fitted, see the spec.
    pub fn ejection(
        &self,
        before: &crate::flight::State,
        after: &crate::flight::State,
        danger: bool,
    ) {
        use tore_sim::ejection::Phase;
        if let Ok(mut mixer) = self.mixer.lock() {
            if mixer.flight_paused {
                return;
            }
            if danger
                && !mixer.ejection_warning
                && after.escape.is_none()
                && !after.systems.pilot.dead
            {
                mixer.escape_voice(&self.clips, "^EJECTX3.5K", true);
            }
            mixer.ejection_warning = danger;
            if before.escape.is_none() && after.escape.is_some() {
                mixer.escape_voice(&self.clips, "^EJECTNG.5K", true);
                mixer.escape_effect(&self.clips, "&EJECT.5K");
            }
            if after
                .escape
                .as_ref()
                .is_some_and(|p| p.phase == Phase::Inflating)
                && before
                    .escape
                    .as_ref()
                    .is_none_or(|p| p.phase != Phase::Inflating)
            {
                mixer.escape_effect(&self.clips, "&CHUTE.5K");
            }
        }
    }
    /// One delivered radio or crew line from [`crate::comms`]. Recordings play
    /// in order after anything already queued; missing recordings are skipped.
    /// A line that would not fit the queue is dropped whole, never truncated.
    pub fn speech(&self, stems: &[String]) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.enqueue_speech(&self.clips, stems);
        }
    }
    pub fn airport_speech(&self, stems: &[String]) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.enqueue_speech_from(&self.clips, stems, RadioSource::Airport);
        }
    }
    /// A recording played directly rather than over the radio, such as the
    /// player's death scream.
    pub fn direct_voice(&self, stem: &str) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.escape_effect(&self.clips, &format!("{stem}.5K"));
        }
    }
    pub fn wingman_ejected(&self) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.escape_voice(&self.clips, "^PUNCH.5K", false);
        }
    }
    /// One recording played once in the cockpit, such as a gear, flap or
    /// engine start sound, for the replay viewer. Sound effects off or a
    /// pause drop it, as they drop the live cues.
    pub fn effect(&self, name: &str) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.escape_effect(&self.clips, name);
        }
    }
    /// One recorded ejection cue, for the replay viewer, played the way
    /// [`Audio::ejection`] plays it.
    pub fn ejection_cue(&self, sound: &str) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.ejection_cue(&self.clips, sound);
        }
    }
    /// The replay viewer's steady sounds for one frame, its stand-in for
    /// [`Audio::flight`]: the engine and afterburner loops of the aircraft
    /// being watched, if any, and the stall warning the player heard.
    /// Watching another aircraft swaps the loops without touching queued
    /// speech, and no engine start or stop sound plays here.
    pub fn replay_loops(&self, engine: Option<&EngineLoops>, stall: Option<&'static str>) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.replay_loops(&self.clips, engine, stall);
        }
    }
    /// Airport speech supersedes stale airport speech without cancelling wing radio.
    pub fn airport_radio(&self, stems: &[&str]) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.enqueue_radio(
                &self.clips,
                &self.radio_phrases,
                stems,
                RadioSource::Airport,
                true,
            );
        }
    }

    pub fn cancel_airport_radio(&self) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.cancel_radio(RadioSource::Airport);
        }
    }

    /// This tick's RWR warning tone. A new tone starts its recording from
    /// the beginning; the same tone keeps looping.
    pub fn rwr(&self, tone: Option<crate::rwr_tone::Tone>) {
        if let Ok(mut m) = self.mixer.lock()
            && m.rwr_tone != tone
        {
            m.rwr_tone = tone;
            m.rwr = tone
                .and_then(|t| self.clips.get(t.recording()))
                .map(|clip| Voice {
                    clip: clip.clone(),
                    position: 0.,
                });
            if tone.is_some() {
                // The player's own seeker tone is silent under a warning and
                // starts again from the beginning after it.
                m.seeker_cue = None;
                m.seeker_voice = None;
            }
        }
    }
    pub fn seeker(&self, state: Option<tore_sim::combat::live::SeekerTone>) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.set_seeker(&self.clips, state);
        }
    }
    /// Exactly one simulation tick, independent of rendering and the device clock.
    /// `engine` is where the engine loops' aircraft is and how fast it
    /// moves; `loops` are this tick's fires and other engines.
    #[allow(clippy::too_many_arguments)]
    pub fn spatial_tick(
        &self,
        listener: tore_sim::acoustics::Listener,
        sources: &[tore_sim::acoustics::Source],
        emissions: &[tore_sim::acoustics::Emission],
        releases: &[Launch],
        player_position: [f64; 3],
        engine: Option<([f64; 3], [f64; 3])>,
        loops: &[LoopSource],
    ) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.spatial_tick(
                &self.clips,
                listener,
                sources,
                emissions,
                releases,
                player_position,
                engine,
                loops,
            );
        }
    }
    /// The ticks of one frame of single-player flight, each stepped as
    /// [`Self::spatial_tick`] steps one, on the sources and loops of the
    /// frame's last tick. The mixer is locked once and the loops are heard
    /// once for all of them.
    pub fn spatial_frame(
        &self,
        steps: &[SpatialStep],
        sources: &[tore_sim::acoustics::Source],
        loops: &[LoopSource],
    ) {
        if steps.is_empty() {
            return;
        }
        // The launches each tick sounds, laid out before the lock is taken.
        let launches: Vec<Vec<Launch>> = steps
            .iter()
            .map(|step| step.launches.iter().map(OwnedLaunch::launch).collect())
            .collect();
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.spatial_steps(&self.clips, steps, &launches, sources, loops);
        }
    }
    pub fn controls(&self, before: &crate::flight::State, after: &crate::flight::State) {
        if let Ok(mut m) = self.mixer.lock()
            && m.effects_on()
            && !m.flight_paused
        {
            for name in actuator_cues(before, after).into_iter().flatten() {
                if m.voices.len() < 8
                    && let Some(clip) = self.clips.get(name)
                {
                    m.voices.push(Voice {
                        clip: clip.clone(),
                        position: 0.,
                    });
                }
            }
        }
    }
    pub fn scene(&self, scene: music::Scene) {
        if let Ok(mut m) = self.mixer.lock() {
            m.music.scene(scene);
        }
    }
    pub fn restart_flight(&self) {
        if let Ok(mut m) = self.mixer.lock() {
            // Silent until the first fixed step chooses the situation score.
            m.situation.new_flight();
            m.music.stop();
            m.spatial.clear();
            m.seeker = seeker::Tone::default();
            m.seeker_voice = None;
            m.seeker_cue = None;
            m.stall = None;
            m.stall_cue = None;
            m.rwr = None;
            m.rwr_tone = None;
            m.engine = None;
            m.burner = None;
            m.engine_gain = 0.;
            m.burner_gain = 0.;
            m.voices.clear();
            m.engine_cues.clear();
            m.radio.clear();
            m.engine_place = spatial::Placed::inside();
            m.last_listener = None;
            m.flight_paused = false;
            m.ejection_warning = false;
        }
    }
    /// One fixed flight step of situation music, in game seconds since the
    /// flight started. Called only while the simulation advances, so a paused
    /// flight chooses nothing. Audio never feeds back into the simulation.
    pub fn situation(&self, inputs: &situation::Inputs, now: f64) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.situation(inputs, now);
        }
    }
    /// Ctrl+V: toggles the Valkyries score for the session and stops the
    /// current score. Returns the new state.
    pub fn toggle_valkyries(&self) -> Option<bool> {
        let mut m = self.mixer.lock().ok()?;
        let on = m.situation.toggle_valkyries();
        m.music.stop();
        Some(on)
    }
    pub fn pause_flight(&self, paused: bool) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.flight_paused = paused;
        }
    }
    pub fn flight(
        &self,
        state: Option<(
            &tore_formats::aircraft::Aircraft,
            &crate::flight::State,
            f64,
        )>,
    ) {
        if let Ok(mut m) = self.mixer.lock() {
            if state.is_none() && m.flight_on {
                m.spatial.clear();
                m.seeker = seeker::Tone::default();
                m.seeker_voice = None;
                m.seeker_cue = None;
                m.stall = None;
                m.stall_cue = None;
                m.rwr = None;
                m.rwr_tone = None;
                m.engine = None;
                m.burner = None;
                m.engine_gain = 0.;
                m.burner_gain = 0.;
                m.voices.clear();
                m.engine_cues.clear();
                m.radio.clear();
            }
            m.flight_on = state.is_some();
            if let Some(fault) = m.music.new_fault() {
                eprintln!("Music stopped: {fault:?}; see import-report.txt for missing resources");
            }
            if let Some((a, s, ground)) = state {
                if m.engine_aircraft != Some(a.id) {
                    m.stall = None;
                    m.stall_cue = None;
                    m.engine = None;
                    m.burner = None;
                    m.engine_gain = 0.;
                    m.burner_gain = 0.;
                    m.voices.clear();
                    m.engine_cues.clear();
                    m.radio.clear();
                    m.engine_aircraft = Some(a.id);
                }
                let alert = warning_cue(s, ground);
                if m.stall_cue != alert {
                    m.stall = alert
                        .and_then(|name| self.clips.get(name))
                        .map(|clip| Voice {
                            clip: clip.clone(),
                            position: 0.,
                        });
                    m.stall_cue = alert;
                }
                if m.engine.is_none() {
                    m.engine = a
                        .sounds
                        .get(ENGINE_LOOP)
                        .and_then(|n| self.clips.get(n))
                        .map(|clip| Voice {
                            clip: clip.clone(),
                            position: 0.,
                        });
                    m.burner = a
                        .sounds
                        .get(BURNER_LOOP)
                        .and_then(|n| self.clips.get(n))
                        .map(|clip| Voice {
                            clip: clip.clone(),
                            position: 0.,
                        });
                }
                if s.escape.is_none()
                    && (m.engine_gain > 0.) != s.engine
                    && m.effects_on()
                    && m.engine_cues.len() < 8
                    && let Some(clip) = a
                        .sounds
                        .get(if s.engine { ENGINE_START } else { ENGINE_STOP })
                        .and_then(|n| self.clips.get(n))
                {
                    m.engine_cues.push(Voice {
                        clip: clip.clone(),
                        position: 0.,
                    });
                }
                m.engine_gain = if s.engine && s.escape.is_none() {
                    engine_gain(s.throttle)
                } else {
                    0.
                };
                m.engine_pitch = rotor_pitch(
                    s.rotor_speed_percent().map_or(0., |nr| nr / 100.),
                    s.rotor_buffet(),
                    s.ticks as f64 * crate::flight::DT,
                );
                m.burner_gain = if s.afterburner_active() && s.escape.is_none() {
                    BURNER_GAIN
                } else {
                    0.
                };
            }
        }
    }
    /// The Sound/Music Prefs levels, applied at once. Turning Overall off
    /// drops pending and playing effects, as the old Effects switch did.
    pub fn set_volumes(&self, volumes: Volumes) {
        if let Ok(mut mixer) = self.mixer.lock() {
            mixer.volumes = volumes;
            mixer.spatial.stereo = spatial::Stereo {
                separation: volumes.separation,
                swap: volumes.swap,
            };
            if !mixer.effects_on() {
                mixer.spatial.clear();
                mixer.voices.clear();
                mixer.engine_cues.clear();
                mixer.radio.clear();
                mixer.ui_voices.clear();
            }
        }
    }
    pub fn action(&self, action: Action) {
        let Ok(mut mixer) = self.mixer.lock() else {
            return;
        };
        let name = cue(action.clone());
        if let Some(clip) = name.and_then(|n| self.clips.get(n)) {
            mixer.play_ui(clip, action == Action::OrdnanceFuel);
        }
    }
}
impl Mixer {
    fn set_seeker(
        &mut self,
        clips: &BTreeMap<String, Arc<Clip>>,
        state: Option<tore_sim::combat::live::SeekerTone>,
    ) {
        let state = state.filter(|_| self.rwr_tone.is_none());
        self.seeker.target =
            state.map_or(0., |cue| cue.strength.clamp(0., 1.)) * self.seeker_volume;
        self.seeker.ground = state.is_some_and(|cue| cue.ground);
        self.seeker.radar = state.is_some_and(|cue| cue.radar);
        self.seeker.locked = state.is_some_and(|cue| cue.locked);
        if let Some(state) = state {
            let cue = match (state.radar || state.ground, state.locked) {
                (false, _) => "&IR1.11K",
                (true, false) => "&RDRTRY.5K",
                (true, true) => "&RDRLOCK.5K",
            };
            if self.seeker_cue != Some(cue) {
                self.seeker_cue = Some(cue);
                self.seeker_voice = clips.get(cue).map(|clip| Voice {
                    clip: clip.clone(),
                    position: 0.,
                });
            }
        }
    }
}
impl Mixer {
    /// Sound effects play at all: Overall is above off.
    fn effects_on(&self) -> bool {
        self.volumes.overall > 0.
    }
    fn situation(&mut self, inputs: &situation::Inputs, now: f64) {
        if self.volumes.flight_music <= 0. {
            self.situation.silence();
            self.music.set_hold(false);
            return;
        }
        if self.situation.due(now) {
            let playback = self.music.playback();
            if let Some(rank) = self.situation.update(now, inputs, playback) {
                self.music.start(rank.score());
            }
        }
        self.music.set_hold(self.situation.waiting(inputs));
    }
    fn play_ui(&mut self, clip: &Arc<Clip>, reuse_active: bool) {
        if self.effects_on()
            && self.ui_voices.len() < 8
            && !(reuse_active
                && self
                    .ui_voices
                    .iter()
                    .any(|voice| Arc::ptr_eq(&voice.clip, clip) && !voice.finished()))
        {
            self.ui_voices.push(Voice {
                clip: clip.clone(),
                position: 0.,
            });
        }
    }
}
fn missing_airport_audio(
    clips: &BTreeMap<String, Arc<Clip>>,
    phrases: &BTreeMap<String, String>,
) -> Vec<&'static str> {
    [
        tore_formats::radio::AIRPORT_CLEAR_TO_LAND,
        tore_formats::radio::AIRPORT_WELCOME_HOME,
    ]
    .into_iter()
    .filter(|stem| !phrases.contains_key(*stem) || !clips.contains_key(&format!("{stem}.5K")))
    .collect()
}
/// Gear, flaps, hook and brake sounds for one tick's switch changes. Shared
/// with the mission recorder, which logs them with or without a sound device.
pub(crate) fn actuator_cues(
    before: &crate::flight::State,
    after: &crate::flight::State,
) -> [Option<&'static str>; 4] {
    [
        (before.gear_down != after.gear_down).then_some(if after.gear_down {
            "&GEARDWN.5K"
        } else {
            "&GEARUP.5K"
        }),
        (before.flaps_down != after.flaps_down).then_some(if after.flaps_down {
            "&FLAPOPN.5K"
        } else {
            "&FLAPCLS.5K"
        }),
        (before.hook_down != after.hook_down).then_some("&HOOK.5K"),
        (before.brake_out != after.brake_out).then_some(brake_cue(
            after.brake_out,
            after.research.as_ref().is_some_and(|r| r.on_ground),
        )),
    ]
}
fn brake_cue(deployed: bool, on_ground: bool) -> &'static str {
    if !deployed {
        "&FLAPCLS.5K"
    } else if on_ground {
        "&SQUEAL.5K"
    } else {
        "&FLAPOPN.5K"
    }
}
/// The stall warning sound for a departure mode, if any. Shared with the
/// mission recorder.
pub(crate) fn stall_cue(
    mode: Option<tore_formats::flight_model::departure::DepartureMode>,
) -> Option<&'static str> {
    use tore_formats::flight_model::departure::DepartureMode::*;
    match mode {
        Some(Warning | ExtendedWarning) => Some("&STALLWR.5K"),
        Some(Stalled | Spinning) => Some("&STALL.5K"),
        _ => None,
    }
}
impl Mixer {
    fn escape_voice(&mut self, clips: &BTreeMap<String, Arc<Clip>>, name: &str, urgent: bool) {
        if !self.effects_on() || self.flight_paused {
            return;
        }
        if urgent {
            self.cancel_radio(RadioSource::Ejection);
        }
        if self.radio.len() < 16
            && let Some(clip) = clips.get(name)
        {
            let voice = RadioVoice {
                source: RadioSource::Ejection,
                voice: Voice {
                    clip: clip.clone(),
                    position: 0.,
                },
            };
            if urgent {
                self.radio.push_front(voice);
            } else {
                self.radio.push_back(voice);
            }
        }
    }
    fn escape_effect(&mut self, clips: &BTreeMap<String, Arc<Clip>>, name: &str) {
        if self.effects_on()
            && !self.flight_paused
            && self.voices.len() < 8
            && let Some(clip) = clips.get(name)
        {
            self.voices.push(Voice {
                clip: clip.clone(),
                position: 0.,
            });
        }
    }
    /// A spoken seat warning (`^`) jumps the radio queue as an urgent
    /// escape voice; the seat and parachute sounds play at once.
    fn ejection_cue(&mut self, clips: &BTreeMap<String, Arc<Clip>>, sound: &str) {
        if sound.starts_with('^') {
            self.escape_voice(clips, sound, true);
        } else {
            self.escape_effect(clips, sound);
        }
    }
    fn replay_loops(
        &mut self,
        clips: &BTreeMap<String, Arc<Clip>>,
        engine: Option<&EngineLoops>,
        stall: Option<&'static str>,
    ) {
        self.flight_on = true;
        if self.stall_cue != stall {
            self.stall = stall.and_then(|name| clips.get(name)).map(|clip| Voice {
                clip: clip.clone(),
                position: 0.,
            });
            self.stall_cue = stall;
        }
        let Some(engine) = engine else {
            self.engine_gain = 0.;
            self.burner_gain = 0.;
            self.engine_pitch = 1.;
            return;
        };
        self.engine_pitch = rotor_pitch(engine.rotor_speed.unwrap_or(0.), 0., 0.);
        // A reset leaves the aircraft type but drops the loops.
        if self.engine_aircraft != Some(engine.aircraft)
            || (self.engine.is_none() && self.burner.is_none())
        {
            let voice = |name: &Option<String>| {
                name.as_ref()
                    .and_then(|name| clips.get(name))
                    .map(|clip| Voice {
                        clip: clip.clone(),
                        position: 0.,
                    })
            };
            self.engine = voice(&engine.sounds.engine);
            self.burner = voice(&engine.sounds.burner);
            self.engine_aircraft = Some(engine.aircraft);
        }
        self.engine_gain = if engine.running {
            engine_gain(engine.throttle)
        } else {
            0.
        };
        self.burner_gain = if engine.running && engine.afterburner {
            BURNER_GAIN
        } else {
            0.
        };
    }
    fn enqueue_radio(
        &mut self,
        clips: &BTreeMap<String, Arc<Clip>>,
        phrases: &BTreeMap<String, String>,
        stems: &[&str],
        source: RadioSource,
        interrupt: bool,
    ) {
        if interrupt {
            self.cancel_radio(source);
        }
        if !self.effects_on() || self.flight_paused {
            return;
        }
        for stem in stems {
            if self.radio.len() >= 16 {
                break;
            }
            if phrases.contains_key(*stem)
                && let Some(clip) = clips.get(&format!("{stem}.5K"))
            {
                self.radio.push_back(RadioVoice {
                    source,
                    voice: Voice {
                        clip: clip.clone(),
                        position: 0.,
                    },
                });
            }
        }
    }
    fn enqueue_speech(&mut self, clips: &BTreeMap<String, Arc<Clip>>, stems: &[String]) {
        self.enqueue_speech_from(clips, stems, RadioSource::Wing);
    }
    fn enqueue_speech_from(
        &mut self,
        clips: &BTreeMap<String, Arc<Clip>>,
        stems: &[String],
        source: RadioSource,
    ) {
        if !self.effects_on() || self.flight_paused {
            return;
        }
        let voices: Vec<_> = stems
            .iter()
            .filter_map(|stem| clips.get(&format!("{stem}.5K")))
            .map(|clip| RadioVoice {
                source,
                voice: Voice {
                    clip: clip.clone(),
                    position: 0.,
                },
            })
            .collect();
        if self.radio.len() + voices.len() <= SPEECH_QUEUE {
            self.radio.extend(voices);
        }
    }
    /// The ticks of [`Audio::spatial_frame`].
    fn spatial_steps(
        &mut self,
        clips: &BTreeMap<String, Arc<Clip>>,
        steps: &[SpatialStep],
        launches: &[Vec<Launch>],
        sources: &[tore_sim::acoustics::Source],
        loops: &[LoopSource],
    ) {
        if self.flight_paused {
            return;
        }
        for (step, launches) in steps.iter().zip(launches) {
            self.spatial_step(
                clips,
                step.listener,
                sources,
                &step.emissions,
                launches,
                step.player_position,
                Some((step.player_position, step.player_velocity)),
                loops,
            );
        }
    }
    /// One simulation tick of traveling sound, loops and the engine's place
    /// ([`Audio::spatial_tick`]).
    #[allow(clippy::too_many_arguments)]
    fn spatial_tick(
        &mut self,
        clips: &BTreeMap<String, Arc<Clip>>,
        listener: tore_sim::acoustics::Listener,
        sources: &[tore_sim::acoustics::Source],
        emissions: &[tore_sim::acoustics::Emission],
        releases: &[Launch],
        player_position: [f64; 3],
        engine: Option<([f64; 3], [f64; 3])>,
        loops: &[LoopSource],
    ) {
        if self.flight_paused {
            return;
        }
        self.spatial_step(
            clips,
            listener,
            sources,
            emissions,
            releases,
            player_position,
            engine,
            loops,
        );
    }
    /// One tick of [`Self::spatial_tick`], for a caller stepping several
    /// ticks on one set of loops and sources.
    #[allow(clippy::too_many_arguments)]
    fn spatial_step(
        &mut self,
        clips: &BTreeMap<String, Arc<Clip>>,
        listener: tore_sim::acoustics::Listener,
        sources: &[tore_sim::acoustics::Source],
        emissions: &[tore_sim::acoustics::Emission],
        releases: &[Launch],
        player_position: [f64; 3],
        engine: Option<([f64; 3], [f64; 3])>,
        loops: &[LoopSource],
    ) {
        if self.flight_paused {
            return;
        }
        let enabled = self.effects_on();
        let velocity = match self.last_listener {
            Some((view, last)) if view == listener.view => {
                std::array::from_fn(|i| (listener.position[i] - last[i]) * 120.)
            }
            _ => [0.; 3],
        };
        self.last_listener = Some((listener.view, listener.position));
        match engine.filter(|_| listener.external) {
            Some((position, moving)) => {
                let mix = tore_sim::acoustics::loop_mix(
                    position,
                    listener,
                    ENGINE_REFERENCE_FT,
                    ENGINE_MAXIMUM_FT,
                    ENGINE_OUTSIDE,
                );
                let pitch = tore_sim::acoustics::doppler(
                    position,
                    moving,
                    listener.position,
                    velocity,
                    DOPPLER_LIMITS,
                );
                self.engine_place.aim(Some(mix), pitch, self.spatial.stereo);
            }
            None => self.engine_place.aim(None, 1., self.spatial.stereo),
        }
        self.spatial.loops(
            clips,
            listener,
            velocity,
            loops,
            self.volumes.engine,
            enabled,
        );
        if enabled {
            let sounds = one_sound_per_release(releases);
            for launch in sounds.iter().filter(|l| l.shooter.is_none()) {
                if let Some(clip) = clips
                    .get(launch.name)
                    .or_else(|| clips.get(&launch.name.to_ascii_uppercase()))
                {
                    if listener.external {
                        self.spatial.weapon(
                            clip.clone(),
                            launch.max_distance_ft,
                            player_position,
                            listener,
                        );
                    } else if self.voices.len() < 8 {
                        self.voices.push(Voice {
                            clip: clip.clone(),
                            position: 0.,
                        });
                    }
                }
            }
            // Other aircraft's launches are heard from where they were,
            // inside a cockpit through the canopy: the nearest few.
            self.spatial.other_weapons(clips, listener, &sounds);
        }
        self.spatial
            .tick(clips, listener, sources, emissions, enabled);
    }
    fn cancel_radio(&mut self, source: RadioSource) {
        self.radio.retain(|voice| voice.source != source);
    }
    fn frame(&mut self, rate: f64) -> [f32; 2] {
        let local = self.sample(rate);
        let live = self.effects_on() && self.flight_on && !self.flight_paused;
        let overall = self.volumes.overall;
        let mut spatial = if live {
            self.spatial.sample(rate).map(|v| v * overall)
        } else {
            [0.; 2]
        };
        if live {
            // The engine and afterburner, from the cockpit or the aircraft.
            let pitch = self.engine_place.pitch();
            let mut engine = 0.;
            if let Some(v) = &mut self.engine {
                engine += v.next(rate / (pitch * self.engine_pitch), true) * self.engine_gain;
            }
            if let Some(v) = &mut self.burner {
                engine += v.next(rate / pitch, true) * self.burner_gain;
            }
            let level = overall * self.volumes.engine;
            let [left, right] = self.engine_place.apply(engine * level, rate);
            spatial[0] += left;
            spatial[1] += right;
        }
        [
            (local + spatial[0]).clamp(-1., 1.),
            (local + spatial[1]).clamp(-1., 1.),
        ]
    }
    /// The centred part of the mix: cockpit sounds, speech and music.
    fn sample(&mut self, rate: f64) -> f32 {
        let v = self.volumes;
        let live = self.flight_on && !self.flight_paused && self.effects_on();
        // Overall scales the tone channels twice, as retail does.
        let tones = v.overall * v.overall;
        let mut value = self.seeker.sample(rate, live) * tones * v.weapon_lock;
        if let Some(voice) = &mut self.seeker_voice {
            value = if live {
                voice.next(rate, true) * self.seeker.gain as f32 * tones * v.weapon_lock
            } else {
                0.
            };
        }
        if live && let Some(voice) = &mut self.rwr {
            value += voice.next(rate, true) * RWR_LEVEL * tones * v.rwr;
        }
        if !(self.flight_on && self.flight_paused) {
            let level = if self.flight_on {
                v.flight_music
            } else {
                v.other_music
            };
            if level > 0. {
                value += self.music.next(rate) * 0.16 * level * v.overall;
            }
        }
        if live && let Some(voice) = &mut self.stall {
            value += voice.next(rate, true) * 0.4 * v.overall * v.stall;
        }
        if self.effects_on() && !(self.flight_on && self.flight_paused) {
            for voice in &mut self.voices {
                value += voice.next(rate, false) * 0.4 * v.overall;
            }
            for voice in &mut self.engine_cues {
                value += voice.next(rate, false) * 0.4 * v.overall * v.engine;
            }
            if let Some(voice) = self.radio.front_mut() {
                if voice.voice.position == 0. {
                    self.radio_started += 1;
                }
                let speech = voice.voice.next(rate, false) * 0.4 * v.overall * v.radio;
                match &mut self.radio_tap {
                    Some(tap) => *tap += speech,
                    None => value += speech,
                }
                if voice.voice.finished() {
                    self.radio.pop_front();
                }
            }
        }
        if self.effects_on() {
            for voice in &mut self.ui_voices {
                value += voice.next(rate, false) * 0.4 * v.overall;
            }
        }
        value.clamp(-1., 1.)
    }
}
fn build<T: cpal::SizedSample + cpal::FromSample<f32>>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    mixer: Arc<Mutex<Mixer>>,
) -> AppResult<cpal::Stream> {
    let (channels, rate) = (config.channels as usize, config.sample_rate.0 as f64);
    Ok(device.build_output_stream(
        config,
        move |output: &mut [T], _: &cpal::OutputCallbackInfo| {
            let Ok(mut mixer) = mixer.try_lock() else {
                output.fill(T::from_sample(0.0));
                return;
            };
            for frame in output.chunks_mut(channels) {
                let stereo = mixer.frame(rate);
                frame.fill(T::from_sample((stereo[0] + stereo[1]) * 0.5));
                if frame.len() >= 2 {
                    frame[0] = T::from_sample(stereo[0]);
                    frame[1] = T::from_sample(stereo[1]);
                }
            }
            mixer.voices.retain(|v| !v.finished());
            mixer.engine_cues.retain(|v| !v.finished());
            mixer.ui_voices.retain(|v| !v.finished());
        },
        |error| eprintln!("Audio stream error: {error}"),
        None,
    )?)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spatial_mixer_pause_preserves_pcm_without_catch_up() {
        use tore_sim::acoustics::{Emission, Kind, Listener};
        let clips = BTreeMap::from([(
            "&EXPL12.5K".into(),
            Arc::new(Clip {
                samples: vec![192; 8000],
                rate: 8000.,
            }),
        )]);
        let mut paused = test_mixer();
        let mut reference = test_mixer();
        for m in [&mut paused, &mut reference] {
            m.stall = None;
            m.spatial.tick(
                &clips,
                Listener {
                    position: [0.; 3],
                    right: [1., 0., 0.],
                    view: 0,
                    external: false,
                    own: None,
                },
                &[],
                &[Emission {
                    kind: Kind::Explosion,
                    position: [1., 0., 0.],
                    arrived: false,
                    own: false,
                }],
                true,
            );
        }
        for _ in 0..80 {
            assert_eq!(paused.frame(8000.), reference.frame(8000.));
        }
        paused.flight_paused = true;
        for _ in 0..8000 {
            assert_eq!(paused.frame(8000.), [0.; 2]);
        }
        paused.flight_paused = false;
        for _ in 0..80 {
            assert_eq!(paused.frame(8000.), reference.frame(8000.));
        }
    }
    #[test]
    fn the_engine_leaves_the_cockpit_in_external_views_louder_panned_and_doppler_shifted() {
        use tore_sim::acoustics::Listener;
        let flat = |value: u8| {
            Arc::new(Clip {
                samples: vec![value; 8000],
                rate: 8000.,
            })
        };
        let listener = |external| Listener {
            position: [0.; 3],
            right: [1., 0., 0.],
            view: if external { 1 } else { 0 },
            external,
            own: None,
        };
        let settled = |m: &mut Mixer| {
            let mut out = [0.; 2];
            for _ in 0..8000 {
                out = m.frame(8000.);
            }
            out
        };
        let clips = BTreeMap::new();
        let mut m = test_mixer();
        m.stall = None;
        m.engine = Some(Voice {
            clip: flat(192),
            position: 0.,
        });
        m.engine_gain = 0.2;
        // In the cockpit: centered at the engine's own level, wherever the
        // aircraft is.
        let aircraft = ([100., 0., 0.], [0.; 3]);
        m.spatial_tick(
            &clips,
            listener(false),
            &[],
            &[],
            &[],
            [0.; 3],
            Some(aircraft),
            &[],
        );
        let inside = settled(&mut m);
        assert!((inside[0] - 0.1).abs() < 1e-4 && (inside[1] - 0.1).abs() < 1e-4);
        // Outside, 100 feet to the right: louder, and all in the right ear.
        m.spatial_tick(
            &clips,
            listener(true),
            &[],
            &[],
            &[],
            [0.; 3],
            Some(aircraft),
            &[],
        );
        let outside = settled(&mut m);
        assert!(outside[0].abs() < 1e-4, "{outside:?}");
        assert!(outside[1] > inside[1] * 1.9, "{outside:?}");
        // Flying past a still camera: higher approaching, lower leaving.
        let tick = |m: &mut Mixer, x: f64| {
            m.spatial_tick(
                &clips,
                listener(true),
                &[],
                &[],
                &[],
                [0.; 3],
                Some(([x, 0., 50.], [600., 0., 0.])),
                &[],
            );
            for _ in 0..2400 {
                m.frame(8000.);
            }
            m.engine_place.pitch()
        };
        assert!(tick(&mut m, -2000.) > 1.3);
        assert!(tick(&mut m, 2000.) < 0.8);
    }

    #[test]
    fn explosion_types_play_their_own_recordings_quieter_from_the_cockpit() {
        use tore_sim::acoustics::{Emission, Kind, Listener};
        let clips: BTreeMap<String, Arc<Clip>> = tore_sim::combat::blast::recordings()
            .map(|name| {
                (
                    name.to_string(),
                    Arc::new(Clip {
                        samples: vec![192; 8000],
                        rate: 8000.,
                    }),
                )
            })
            .collect();
        let heard = |external| {
            let mut m = test_mixer();
            m.stall = None;
            m.spatial_tick(
                &clips,
                Listener {
                    position: [0.; 3],
                    right: [1., 0., 0.],
                    view: 0,
                    external,
                    own: None,
                },
                &[],
                &[Emission {
                    kind: Kind::Blast(30),
                    position: [0., 0., 10.],
                    arrived: true,
                    own: false,
                }],
                &[],
                [0.; 3],
                None,
                &[],
            );
            let mut out = [0.; 2];
            for _ in 0..400 {
                out = m.frame(8000.);
            }
            out[0]
        };
        let (outside, inside) = (heard(true), heard(false));
        assert!(outside > 0.1, "{outside}");
        assert!((inside / outside - tore_sim::acoustics::COCKPIT_GAIN).abs() < 0.02);
    }

    #[test]
    fn a_pack_release_is_one_sound_and_other_weapons_keep_their_own() {
        let bomb2 = Launch::new("&BOMB2.11K", 6000);
        let bomb = Launch::new("&BOMB.11K", 7000);
        // A seven-bomb pack reports seven projectiles in one tick: one sound.
        assert_eq!(one_sound_per_release(&[bomb2; 7]), [bomb2]);
        // Different recordings in the same tick each sound, in order.
        assert_eq!(
            one_sound_per_release(&[bomb2, bomb, bomb2, bomb]),
            [bomb2, bomb]
        );
        // The same recording from records with different reach plays once
        // at the longer reach.
        let far = Launch::new("&BOMB2.11K", 7000);
        assert_eq!(one_sound_per_release(&[bomb2, far]), [far]);
        assert!(one_sound_per_release(&[]).is_empty());
    }

    #[test]
    fn two_aircraft_with_the_same_bomb_are_two_sounds_but_one_aircrafts_pack_is_one() {
        let at = [0., 0., 500.];
        let a = Launch::by(3, at, "&BOMB2.11K", 6000);
        let b = Launch::by(4, at, "&BOMB2.11K", 6000);
        let own = Launch::new("&BOMB2.11K", 6000);
        assert_eq!(one_sound_per_release(&[a; 7]), [a]);
        assert_eq!(one_sound_per_release(&[a, b, a, b]), [a, b]);
        // The listener's own release is not another aircraft's.
        assert_eq!(one_sound_per_release(&[own, a, own]), [own, a]);
    }

    #[test]
    fn the_nearest_launches_win_when_more_are_asked_than_voices_allow() {
        use tore_sim::acoustics::Listener;
        let listener = Listener {
            position: [0.; 3],
            right: [1., 0., 0.],
            view: 1,
            external: true,
            own: None,
        };
        // Eight aircraft at 1,000 to 8,000 ft, farthest first; a record
        // that reaches 7,000 ft hears none past that, and the listener's
        // own release is not one of these.
        let launches: Vec<Launch> = (1..=8)
            .rev()
            .map(|n| Launch::by(n, [f64::from(n) * 1000., 0., 0.], "&ASHVMIS.11K", 7000))
            .chain([Launch::new("&ASHVMIS.11K", 7000)])
            .collect();
        let heard = nearest_launches(&launches, listener, 4);
        let ids: Vec<u32> = heard.iter().map(|l| l.shooter.unwrap().id).collect();
        assert_eq!(ids, [1, 2, 3, 4]);
        let all = nearest_launches(&launches, listener, 99);
        assert_eq!(all.len(), 8, "range is evaluated after travel");
    }

    #[test]
    fn another_aircrafts_launch_is_heard_within_its_reach_and_silent_beyond() {
        use tore_sim::acoustics::Listener;
        let clips: BTreeMap<String, Arc<Clip>> =
            [("&ASHVMIS.11K".to_string(), flat_clip(192))].into();
        let play = |at: f64, external: bool, count: u32| {
            let mut m = test_mixer();
            m.stall = None;
            let launches: Vec<Launch> = (0..count)
                .map(|n| Launch::by(10 + n, [at + f64::from(n), 0., 0.], "&ASHVMIS.11K", 7000))
                .collect();
            m.spatial_tick(
                &clips,
                Listener {
                    position: [0.; 3],
                    right: [1., 0., 0.],
                    view: 0,
                    external,
                    own: None,
                },
                &[],
                &[],
                &launches,
                [0., 0., 150.],
                None,
                &[],
            );
            assert_eq!(m.spatial.voice_count(), 0, "report must travel first");
            for _ in 0..1000 {
                m.spatial.other_weapons(
                    &clips,
                    Listener {
                        position: [0.; 3],
                        right: [1., 0., 0.],
                        view: 0,
                        external,
                        own: None,
                    },
                    &[],
                );
            }
            m
        };
        // From an external view and from a cockpit alike, an AI launch
        // inside the record's reach takes a placed voice, never one of the
        // cockpit's own.
        for external in [true, false] {
            let near = play(500., external, 1);
            assert_eq!(near.spatial.voice_count(), 1, "external {external}");
            assert!(near.voices.is_empty());
            assert_eq!(play(6_900., external, 1).spatial.voice_count(), 1);
            assert_eq!(
                play(7_000., external, 1).spatial.voice_count(),
                0,
                "silent at the record's distance"
            );
            assert_eq!(play(9_000., external, 1).spatial.voice_count(), 0);
        }
        // A salvo of ten takes the voice limit, not all of them.
        assert_eq!(
            play(500., true, 10).spatial.voice_count(),
            OTHER_LAUNCH_VOICES
        );
    }

    #[test]
    fn engine_sounds_are_found_once_for_a_set_of_types_and_again_for_another() {
        use tore_formats::aircraft::AircraftId;
        use tore_world::aircraft_type::AircraftType;
        let mut types: Vec<AircraftType> = [AircraftId::F18, AircraftId::Rafale]
            .into_iter()
            .map(|id| AircraftType::synthetic(id, Vec::new()))
            .collect();
        for (n, kind) in types.iter_mut().enumerate() {
            kind.profile
                .sounds
                .insert(ENGINE_LOOP.to_owned(), format!("&ENGINE{n}.5K"));
        }
        let direct = |types: &[AircraftType]| -> Vec<(AircraftId, EngineSounds)> {
            types
                .iter()
                .map(|kind| (kind.profile.id, EngineSounds::of(&kind.profile)))
                .collect()
        };
        let mut cache = EngineSoundsCache::default();
        assert_eq!(cache.of(types.iter()), direct(&types));
        let first = cache.sounds.as_ptr();
        // The same types again: the same list, not found again.
        assert_eq!(cache.of(types.iter()), direct(&types));
        assert_eq!(cache.sounds.as_ptr(), first);
        // Fewer types, or the same ones elsewhere, start it over.
        assert_eq!(cache.of(types[..1].iter()), direct(&types[..1]));
        let moved: Vec<AircraftType> = types
            .into_iter()
            .map(|kind| AircraftType::synthetic(kind.profile.id, Vec::new()))
            .collect();
        assert_eq!(cache.of(moved.iter()), direct(&moved));
        assert_eq!(cache.sounds.len(), 2);
    }

    #[test]
    fn a_frame_of_steps_sounds_as_the_same_ticks_one_at_a_time() {
        use tore_sim::acoustics::{Emission, Kind, Listener};
        let clips: BTreeMap<String, Arc<Clip>> = [
            ("&EXPL12.5K".to_string(), flat_clip(210)),
            ("&ASHVMIS.11K".to_string(), flat_clip(190)),
            ("LOOP".to_string(), flat_clip(170)),
        ]
        .into();
        let loops = [
            LoopSource {
                key: (1, 7),
                clip: "LOOP".into(),
                position: [700., 40., 900.],
                velocity: [0., 0., 300.],
                gain: 0.5,
                reference: ENGINE_REFERENCE_FT,
                maximum: ENGINE_MAXIMUM_FT,
                pitch: 1.,
            },
            LoopSource {
                key: (0, 3),
                clip: "LOOP".into(),
                position: [-200., 0., 400.],
                velocity: [0.; 3],
                gain: 0.8,
                reference: ENGINE_REFERENCE_FT,
                maximum: ENGINE_MAXIMUM_FT,
                pitch: 1.,
            },
        ];
        let steps: Vec<SpatialStep> = (0..5)
            .map(|tick| SpatialStep {
                listener: Listener {
                    position: [f64::from(tick) * 2.5, 100., f64::from(tick) * 3.],
                    right: [1., 0., 0.],
                    view: 1,
                    external: tick != 3,
                    own: Some(0),
                },
                emissions: if tick == 1 {
                    vec![Emission {
                        kind: Kind::Explosion,
                        position: [1500., 0., 2000.],
                        arrived: false,
                        own: false,
                    }]
                } else {
                    Vec::new()
                },
                launches: if tick == 2 {
                    vec![
                        OwnedLaunch::of(&Launch::by(9, [900., 50., 300.], "&ASHVMIS.11K", 7000)),
                        OwnedLaunch::of(&Launch::new("&ASHVMIS.11K", 7000)),
                    ]
                } else {
                    Vec::new()
                },
                player_position: [f64::from(tick) * 2.5, 100., f64::from(tick) * 3.],
                player_velocity: [300., 0., 360.],
            })
            .collect();
        let mut one_by_one = test_mixer();
        let mut together = test_mixer();
        for step in &steps {
            let launches: Vec<Launch> = step.launches.iter().map(OwnedLaunch::launch).collect();
            one_by_one.spatial_tick(
                &clips,
                step.listener,
                &[],
                &step.emissions,
                &launches,
                step.player_position,
                Some((step.player_position, step.player_velocity)),
                &loops,
            );
        }
        let launches: Vec<Vec<Launch>> = steps
            .iter()
            .map(|step| step.launches.iter().map(OwnedLaunch::launch).collect())
            .collect();
        together.spatial_steps(&clips, &steps, &launches, &[], &loops);
        let mut heard = false;
        for sample in 0..6000 {
            let (a, b) = (one_by_one.frame(8000.), together.frame(8000.));
            assert_eq!(a, b, "sample {sample}");
            heard |= a != [0.; 2];
        }
        assert!(heard, "the ticks made some sound");
        assert_eq!(
            one_by_one.spatial.voice_count(),
            together.spatial.voice_count()
        );
    }

    /// A looping or one-shot recording of a wave, so that filters and
    /// pitch have something to do.
    fn wave_clip(period: f64, length: usize, rate: f64) -> Arc<Clip> {
        Arc::new(Clip {
            samples: (0..length)
                .map(|i| {
                    let t = i as f64 / period * std::f64::consts::TAU;
                    (128. + 90. * t.sin() + 30. * (t * 3.7).sin()) as u8
                })
                .collect(),
            rate,
        })
    }

    /// Renders a scripted scene for `seconds` at 48 kHz, the way a reel's
    /// offline capture does (a mixer, no device), one simulation tick of
    /// spatial sound for every 400 frames: a listener that flies and changes
    /// views, engines and fires near and far that come and go, an explosion,
    /// weapon launches (the player's and another aircraft's), a fly-by, the
    /// engine and afterburner placed from outside, and the seeker tone
    /// ramping, locking and stopping.
    fn render_scripted_scene(seconds: usize) -> Vec<[f32; 2]> {
        use tore_sim::acoustics::{Emission, Kind, Listener, Source, SourceId};
        let clips: BTreeMap<String, Arc<Clip>> = [
            ("&EXPL12.5K".to_string(), wave_clip(90., 24_000, 11_025.)),
            ("&EXPL3.5K".to_string(), wave_clip(70., 9_000, 11_025.)),
            ("&ASHVMIS.11K".to_string(), wave_clip(55., 30_000, 11_025.)),
            ("&AIRPASS.11K".to_string(), wave_clip(40., 30_000, 11_025.)),
            ("&MPASS.5K".to_string(), wave_clip(33., 20_000, 5_512.)),
            ("FIRE".to_string(), wave_clip(61., 4_000, 11_025.)),
            ("JET".to_string(), wave_clip(47., 6_000, 22_050.)),
        ]
        .into();
        let mut mixer = test_mixer();
        mixer.engine = Some(Voice {
            clip: clips["JET"].clone(),
            position: 0.,
        });
        mixer.burner = Some(Voice {
            clip: clips["FIRE"].clone(),
            position: 17.,
        });
        mixer.engine_gain = 0.7;
        mixer.burner_gain = 0.4;
        mixer.volumes.engine = 0.8;
        let ticks = seconds * 120;
        let mut out = Vec::with_capacity(ticks * 400);
        for tick in 0..ticks {
            let t = tick as f64;
            let me = [t * 2.2, 3_000. + (t * 0.01).sin() * 400., t * 1.3];
            let view = (tick / 90 % 4) as u8;
            // Inside the cockpit in view 0, outside in the others.
            let listener = Listener {
                position: me,
                right: [1., 0., 0.],
                view,
                external: view != 0,
                own: Some(0),
            };
            // Fires and other aircraft's engines, closing and drawing off.
            let loops: Vec<LoopSource> = (0..14u64)
                .filter(|i| (tick as u64 + i * 37) % 700 > 90)
                .map(|i| {
                    let a = i as f64 * 0.9 + t * 0.002 * (1. + i as f64 * 0.1);
                    let range = 300. + (i as f64) * 1_300. + (t * 0.8).sin() * 900.;
                    LoopSource {
                        key: (if i % 3 == 0 { 0 } else { 1 + (i % 2) as u8 }, i),
                        clip: if i % 3 == 0 { "FIRE" } else { "JET" }.into(),
                        position: [
                            me[0] + a.cos() * range,
                            me[1] - 200.,
                            me[2] + a.sin() * range,
                        ],
                        velocity: [a.sin() * 400., 0., a.cos() * 400.],
                        gain: 0.3 + 0.05 * i as f32,
                        reference: ENGINE_REFERENCE_FT,
                        maximum: ENGINE_MAXIMUM_FT,
                        pitch: 1. + (i % 4) as f64 * 0.05,
                    }
                })
                .collect();
            let sources = [
                Source {
                    id: SourceId::Aircraft(3),
                    position: [me[0] + 2_000. - t * 5., me[1], me[2] + 300.],
                    velocity: [-600., 0., 0.],
                },
                Source {
                    id: SourceId::Missile(4),
                    position: [me[0] - 9_000. + t * 9., me[1] + 100., me[2] - 500.],
                    velocity: [1_100., 0., 0.],
                },
            ];
            let emissions = if tick == 150 || tick == 400 {
                vec![Emission {
                    kind: if tick == 150 {
                        Kind::Explosion
                    } else {
                        Kind::Impact
                    },
                    position: [me[0] + 1_800., 0., me[2] + 900.],
                    arrived: false,
                    own: false,
                }]
            } else {
                Vec::new()
            };
            let launches = match tick {
                200 => vec![Launch::new("&ASHVMIS.11K", 7_000)],
                260 => vec![Launch::by(
                    9,
                    [me[0] + 700., me[1], me[2] + 400.],
                    "&ASHVMIS.11K",
                    7_000,
                )],
                _ => Vec::new(),
            };
            // The seeker tone: ramps up, locks, drops, changes kind.
            match tick {
                60 => mixer.seeker.target = 1.,
                180 => mixer.seeker.locked = true,
                240 => mixer.seeker.radar = true,
                300 => mixer.seeker.target = 0.,
                380 => {
                    mixer.seeker.locked = false;
                    mixer.seeker.radar = false;
                    mixer.seeker.ground = true;
                    mixer.seeker.target = 0.5;
                }
                _ => {}
            }
            mixer.spatial_tick(
                &clips,
                listener,
                &sources,
                &emissions,
                &launches,
                me,
                Some((me, [300., 0., 180.])),
                &loops,
            );
            for _ in 0..400 {
                out.push(mixer.frame(48_000.));
            }
        }
        out
    }

    /// The offline mix of a scripted scene is the same, sample for sample,
    /// whether the smoothing coefficients are cached per rate or worked out
    /// at every sample as they were before, and the silent seeker tone
    /// skips its waves.
    #[test]
    fn cached_smoothing_and_a_silent_seeker_render_the_pcm_the_uncached_math_did() {
        spatial::REFERENCE_MATH.set(true);
        let reference = render_scripted_scene(6);
        spatial::REFERENCE_MATH.set(false);
        let cached = render_scripted_scene(6);
        assert_eq!(reference.len(), cached.len());
        let heard = reference.iter().filter(|s| **s != [0.; 2]).count();
        assert!(
            heard > reference.len() / 2,
            "{heard} of {} samples",
            reference.len()
        );
        for (index, (a, b)) in reference.iter().zip(&cached).enumerate() {
            // Equal as numbers: a tone at zero gain is +0.0 where its
            // wave's sign once made it -0.0.
            assert_eq!(a, b, "sample {index}");
            for side in 0..2 {
                if a[side] != 0. {
                    assert_eq!(a[side].to_bits(), b[side].to_bits(), "sample {index}");
                }
            }
        }
    }

    #[test]
    fn the_watch_finds_other_aircraft_and_surface_guns_and_launches() {
        use tore_sim::combat::{FallState, live::Projectile};
        let mut state = tore_world::test_support::combat_fixture(true);
        let mut weapon = state.ownships()[0].configuration().stations[0]
            .weapon
            .clone();
        weapon.fire_sound = Some("&ASHVMIS.11K".into());
        weapon.effects.max_sound_distance = 7000;
        let round = |id: u32, owner: u32, weapon: &tore_formats::weapons::Weapon| Projectile {
            id,
            owner,
            weapon: Some(weapon.clone()),
            guidance: None,
            motion: None,
            guidance_ticks: None,
            age: 0,
            incoming: None,
            station: 0,
            position: [f64::from(id), 0., 0.],
            previous: [0.; 3],
            direction: [0., 0., 1.],
            speed_f8: 0,
            launched_t: 0,
            target: None,
            fall: FallState::default(),
            gun_round: None,
            tracer: false,
        };
        // A gun record: grouped into bursts by the shared mixer.
        let mut gun = weapon.clone();
        gun.source = "M61.JT".into();
        gun.fire_sound = Some("&GUN.11K".into());
        // Surface guns and missiles both reach the shared mixer.
        state.projectiles = vec![
            round(1, 40, &weapon),
            round(2, 40, &weapon),
            round(3, 7, &weapon),
            round(4, 41, &gun),
            round(6, 0x4000_0002, &weapon),
            round(8, 0x4000_0002, &gun),
        ];
        // Every store uses its own sound, including rockets and bombs.
        for (id, record, sound) in [
            (10, "ZUNI.JT", "rocket"),
            (11, "MK82.JT", "bomb"),
            (
                12,
                tore_formats::aircraft::AircraftId::Ah64.guns()[0],
                "&GUN.11K",
            ),
            (
                13,
                tore_formats::aircraft::AircraftId::Ac130.guns()[0],
                "cannon",
            ),
        ] {
            let mut store = weapon.clone();
            store.source = record.into();
            store.fire_sound = Some(sound.into());
            state.projectiles.push(round(id, id + 100, &store));
        }
        let mut watch = LaunchWatch::default();
        let heard = watch.fresh(&state, 7);
        let heard_by: Vec<(u32, &str)> = heard
            .iter()
            .map(|h| (h.shooter, h.sound.as_str()))
            .collect();
        assert!(heard_by.contains(&(40, "&ASHVMIS.11K")));
        assert!(
            heard_by.contains(&(0x4000_0002, "&ASHVMIS.11K")),
            "a unit's"
        );
        assert!(
            heard.iter().any(|h| h.position == [8., 0., 0.] && h.gun),
            "unit gun"
        );
        assert!(heard.iter().all(|h| h.shooter != 7), "not the listener's");
        assert_eq!(heard.iter().filter(|h| h.gun).count(), 4);
        for sound in ["rocket", "bomb", "&GUN.11K", "cannon"] {
            assert!(heard.iter().any(|h| h.sound == sound));
        }
        // A network client/replay resolves the same record names to the
        // same plain-data inputs, before the shared burst policy.
        let mut catalog = LaunchSounds::default();
        for projectile in &state.projectiles {
            let weapon = state.weapon(projectile);
            catalog.by_record.insert(
                weapon.source.clone(),
                (
                    weapon.fire_sound.clone().unwrap(),
                    weapon.effects.max_sound_distance,
                ),
            );
            if tore_sim::combat::live::is_gun(weapon) {
                catalog.guns.insert(weapon.source.clone());
            }
        }
        for h in &heard {
            let projectile = state
                .projectiles
                .iter()
                .find(|p| p.position == h.position)
                .unwrap();
            let weapon = state.weapon(projectile);
            assert_eq!(
                catalog.get(&weapon.source),
                Some((h.sound.as_str(), h.max_distance_ft))
            );
            assert_eq!(
                catalog
                    .heard(&weapon.source, h.shooter, h.position)
                    .as_ref(),
                Some(h)
            );
        }
        let picture = crate::snapshot::RenderSnapshot {
            projectiles: state
                .projectiles
                .iter()
                .map(|p| {
                    let weapon = state.weapon(p);
                    crate::snapshot::ProjectilePose {
                        id: p.id,
                        owner: p.owner,
                        weapon: weapon.source.clone(),
                        shape: None,
                        gun: tore_sim::combat::live::is_gun(weapon),
                        tracer: false,
                        powered: false,
                        position: p.position,
                        previous: p.previous,
                        direction: p.direction,
                        target: None,
                        incoming: false,
                        speed_f8: 0,
                    }
                })
                .collect(),
            ..Default::default()
        };
        let mut client = LaunchWatch::default();
        let network = client.fresh_guns(&picture, 7, &catalog);
        assert_eq!(
            network,
            heard.iter().filter(|h| h.gun).cloned().collect::<Vec<_>>()
        );
        assert!(client.fresh_guns(&picture, 7, &catalog).is_empty());
        assert_eq!(heard.iter().filter(|h| h.shooter == 40).count(), 2);
        assert!(heard.iter().all(|h| h.max_distance_ft == 7000));
        // Nothing new the next tick; a new round sounds once.
        assert!(watch.fresh(&state, 7).is_empty());
        state.projectiles.push(round(5, 42, &weapon));
        let next = watch.fresh(&state, 7);
        assert_eq!(next.len(), 1);
        assert_eq!(next[0].shooter, 42);
        assert_eq!(next[0].position, [5., 0., 0.]);
    }

    #[test]
    fn launches_are_found_in_a_picture_by_their_shooter() {
        let mut snapshot = crate::snapshot::RenderSnapshot::default();
        snapshot.player.id = 5;
        snapshot.player.position = [1., 2., 3.];
        let mut other = snapshot.player.clone();
        other.id = 9;
        other.position = [10., 20., 30.];
        snapshot.targets.push(other);
        assert_eq!(shooter_position(&snapshot, 5, None), Some([1., 2., 3.]));
        assert_eq!(shooter_position(&snapshot, 9, None), Some([10., 20., 30.]));
        assert_eq!(shooter_position(&snapshot, 77, Some(1)), None);
        // A surface unit's launch is placed at its round, the mount.
        snapshot
            .projectiles
            .push(tore_world::snapshot::ProjectilePose {
                id: 3,
                owner: 0x4000_0004,
                weapon: "SA2A.JT".into(),
                shape: None,
                gun: false,
                tracer: false,
                powered: true,
                position: [100., 5., 200.],
                previous: [100., 5., 200.],
                direction: [0., 1., 0.],
                target: None,
                incoming: false,
                speed_f8: 0,
            });
        let mut unit = snapshot.player.clone();
        unit.id = 0x4000_0004;
        unit.position = [90., 0., 190.];
        snapshot.targets.push(unit);
        assert_eq!(
            shooter_position(&snapshot, 0x4000_0004, Some(3)),
            Some([100., 5., 200.])
        );
        assert_eq!(
            shooter_position(&snapshot, 0x4000_0004, None),
            Some([90., 0., 190.])
        );
    }

    #[test]
    fn virtual_store_catalog_preserves_donor_sounds() {
        #[allow(dead_code)]
        mod schema {
            include!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../tore-formats/src/aircraft_schema.rs"
            ));
        }
        use tore_world::test_support::resources::{add_a2g_stores, loadable_missile};
        let mut resources = BTreeMap::new();
        add_a2g_stores(&mut resources);
        let bomb = resources["GBU10.JT"].clone();
        resources.insert("PAVEWAY.JT".into(), bomb.clone());
        resources.insert("GBU29.JT".into(), bomb);
        let bytes = loadable_missile("AA10.JT");
        let text = String::from_utf8(bytes).unwrap();
        let mut lines: Vec<_> = text.lines().map(str::to_owned).collect();
        let field = schema::PROJECTILE
            .iter()
            .position(|(_, name)| *name == "fireSound")
            .unwrap();
        lines[1 + schema::OBJECT.len() + field] = "ptr fire_clip".into();
        assert_eq!(lines.pop().as_deref(), Some("end"));
        let text = lines.join("\n") + "\n:fire_clip\nstring \"&hvymiss.11k\"\nend\n";
        resources.insert("AA10.JT".into(), text.into_bytes());
        tore_formats::weapons::corrections::extend_resources(&mut resources);
        let catalog = LaunchSounds::of(&resources);
        for record in tore_formats::weapons::corrections::R27_DERIVED
            .into_iter()
            .chain(tore_formats::weapons::corrections::SMALL_BOMBS.map(|b| b.0))
        {
            let (sound, _) = catalog.get(record).expect(record);
            assert_eq!(
                sound,
                if record.starts_with("GBU") {
                    "&BOMB.11K"
                } else {
                    "&HVYMISS.11K"
                }
            );
            let weapon = tore_formats::weapons::Weapon::parse(record, &resources[record]).unwrap();
            assert_eq!(Some(sound), tore_sim::combat::release_sound(&weapon));
            assert_eq!(
                catalog.heard(record, 1, [3000., 0., 0.]).unwrap().sound,
                sound
            );
        }
    }

    #[test]
    fn derived_store_release_names_resolve_to_pcm_and_own_cockpit_is_immediate() {
        let state = tore_world::test_support::combat_fixture(true);
        let template = state.ownships()[0].configuration().stations[0]
            .weapon
            .clone();
        for (record, bomb) in [
            ("GBU12.JT", true),
            ("GBU16.JT", true),
            ("GBU38.JT", true),
            ("R27ER.JT", false),
            ("R27T.JT", false),
            ("R27ET.JT", false),
        ] {
            let mut weapon = template.clone();
            weapon.source = record.into();
            weapon.flags = if bomb { 0x2a043 } else { 0x1234f };
            weapon.seeker.signature = if bomb { 0 } else { 3 };
            if bomb {
                weapon.movement.fuel_t = 0;
                weapon.movement.ignite_t = 0;
            }
            weapon.fire_sound = Some("&HVYMISS.11K".into());
            let sound = tore_sim::combat::release_sound(&weapon).unwrap();
            assert_eq!(sound, if bomb { "&BOMB.11K" } else { "&HVYMISS.11K" });
            let clips = BTreeMap::from([(sound.to_owned(), flat_clip(192))]);
            let mut mixer = test_mixer();
            mixer.voices.clear();
            let listener = tore_sim::acoustics::Listener {
                position: [0.; 3],
                right: [1., 0., 0.],
                external: false,
                view: 0,
                own: Some(0),
            };
            mixer.spatial_tick(
                &clips,
                listener,
                &[],
                &[],
                &[Launch::new(sound, 6000)],
                [3000., 0., 0.],
                None,
                &[],
            );
            assert_eq!(mixer.voices.len(), 1, "{record} cockpit immediate");
            // Old recordings contain the erroneous lowercase bomb name.
            if bomb {
                mixer.voices.clear();
                mixer.spatial_tick(
                    &clips,
                    listener,
                    &[],
                    &[],
                    &[Launch::named("&bomb.11k")],
                    [0.; 3],
                    None,
                    &[],
                );
                assert_eq!(mixer.voices.len(), 1);
            }
        }
    }

    #[test]
    fn a_seven_bomb_pack_takes_one_voice_not_the_cockpit_cap() {
        use tore_sim::acoustics::Listener;
        let clips: BTreeMap<String, Arc<Clip>> = [
            ("&BOMB2.11K".to_string(), flat_clip(192)),
            ("&ASHVMIS.11K".to_string(), flat_clip(192)),
        ]
        .into();
        let play = |releases: &[Launch], external: bool| {
            let mut m = test_mixer();
            m.stall = None;
            m.spatial_tick(
                &clips,
                Listener {
                    position: [0.; 3],
                    right: [1., 0., 0.],
                    view: 0,
                    external,
                    own: None,
                },
                &[],
                &[],
                releases,
                [0., 0., 150.],
                None,
                &[],
            );
            m
        };
        let pack = [Launch::new("&BOMB2.11K", 6000); 7];
        let m = play(&pack, false);
        assert_eq!(m.voices.len(), 1, "one release, one voice");
        // A held-down Maverick press after the pack still has room.
        let mut both = pack.to_vec();
        both.push(Launch::new("&ASHVMIS.11K", 7000));
        assert_eq!(play(&both, false).voices.len(), 2);
        // Heard from outside it is one voice too, placed 150 ft away and
        // started at once.
        let outside = play(&pack, true);
        assert!(outside.voices.is_empty());
        assert_eq!(outside.spatial.voice_count(), 1);
    }

    #[test]
    fn the_cockpit_hears_the_launch_at_full_level_centered() {
        use tore_sim::acoustics::Listener;
        let clips: BTreeMap<String, Arc<Clip>> =
            [("&ASHVMIS.11K".to_string(), flat_clip(255))].into();
        let mut m = test_mixer();
        m.stall = None;
        m.spatial_tick(
            &clips,
            Listener {
                position: [0.; 3],
                right: [1., 0., 0.],
                view: 0,
                external: false,
                own: None,
            },
            &[],
            &[],
            &[Launch::new("&ASHVMIS.11K", 7000)],
            [0., 0., 3000.],
            None,
            &[],
        );
        let mut out = [0.; 2];
        for _ in 0..200 {
            out = m.frame(8000.);
        }
        // Level 255 of the original's mixer is 0.4 of a full-scale sample;
        // the clip is a full-scale constant, so the sound is that level at
        // both ears however far away the aircraft is.
        assert!((out[0] - 0.4 * 0.99).abs() < 0.02, "{out:?}");
        assert_eq!(out[0], out[1]);
    }

    #[test]
    fn ir_recording_keeps_playhead_on_lock_and_volume_tracks_hud_percent() {
        use tore_sim::combat::live::SeekerTone;
        let clips = ["&IR1.11K", "&RDRTRY.5K", "&RDRLOCK.5K"]
            .into_iter()
            .map(|name| {
                (
                    name.to_string(),
                    Arc::new(Clip {
                        samples: vec![192; 8000],
                        rate: 8000.,
                    }),
                )
            })
            .collect();
        let mut m = test_mixer();
        m.stall = None;
        for (percent, expected) in [(0, 0.075), (50, 0.2875), (100, 0.5)] {
            let state = SeekerTone {
                strength: SeekerTone::ir_strength(percent, false),
                ground: false,
                radar: false,
                locked: false,
            };
            assert!((state.strength - expected).abs() < 1e-9);
            m.set_seeker(&clips, Some(state));
            assert_eq!(m.seeker_cue, Some("&IR1.11K"));
            for _ in 0..800 {
                m.sample(8000.);
            }
            assert!((m.seeker.gain - expected * 0.30).abs() < 1e-9);
            let position = m.seeker_voice.as_ref().unwrap().position;
            m.set_seeker(
                &clips,
                Some(SeekerTone {
                    strength: SeekerTone::ir_strength(percent, true),
                    locked: true,
                    ..state
                }),
            );
            assert_eq!(m.seeker_voice.as_ref().unwrap().position, position);
            for _ in 0..800 {
                m.sample(8000.);
            }
            assert!((m.seeker.gain - expected * 2. * 0.30).abs() < 1e-9);
        }
        m.set_seeker(
            &clips,
            Some(SeekerTone {
                strength: 1.,
                ground: true,
                radar: false,
                locked: true,
            }),
        );
        assert_eq!(m.seeker_cue, Some("&RDRLOCK.5K"));
        m.set_seeker(&clips, None);
        for _ in 0..800 {
            m.sample(8000.);
        }
        assert_eq!(m.seeker.gain, 0.);
    }
    #[test]
    fn ejection_audio_is_optional_serial_and_pause_aware() {
        let mut mixer = test_mixer();
        mixer.volumes.overall = 1.;
        mixer.flight_on = true;
        let clip = Arc::new(Clip {
            samples: vec![150; 80],
            rate: 8000.,
        });
        let clips = BTreeMap::from([("voice".into(), clip.clone()), ("seat".into(), clip)]);
        mixer.escape_voice(&clips, "missing", true);
        assert!(mixer.radio.is_empty());
        mixer.escape_voice(&clips, "voice", false);
        mixer.escape_voice(&clips, "voice", true);
        assert_eq!(
            mixer.radio.len(),
            1,
            "urgent cockpit speech replaces stale ejection speech"
        );
        mixer.escape_effect(&clips, "seat");
        assert_eq!(mixer.voices.len(), 1);
        mixer.flight_paused = true;
        mixer.escape_voice(&clips, "voice", false);
        mixer.escape_effect(&clips, "seat");
        assert_eq!(mixer.radio.len(), 1);
        assert_eq!(mixer.voices.len(), 1);
        let before = mixer.radio.front().unwrap().voice.position;
        mixer.sample(8000.);
        assert_eq!(mixer.radio.front().unwrap().voice.position, before);
    }
    #[test]
    fn rwr_tone_loops_centred_scaled_by_rwr_and_overall_twice() {
        let mut m = test_mixer();
        m.stall = None;
        m.stall_cue = None;
        m.volumes.overall = 0.5;
        m.volumes.rwr = 0.5;
        m.rwr_tone = Some(crate::rwr_tone::Tone::RadarLock);
        m.rwr = Some(Voice {
            clip: Arc::new(Clip {
                samples: vec![255, 255],
                rate: 4.,
            }),
            position: 0.,
        });
        let full = 127. / 128. * RWR_LEVEL;
        for _ in 0..4 {
            let [left, right] = m.frame(4.);
            assert!((left - full * 0.125).abs() < 1e-6, "{left}");
            assert_eq!(left, right, "centred");
        }
        // Stereo width and swap never move a centred tone.
        m.volumes.separation = 0;
        m.volumes.swap = true;
        let [left, right] = m.frame(4.);
        assert_eq!(left, right);
        // A warning silences the player's own seeker tone.
        let clips = BTreeMap::new();
        m.set_seeker(
            &clips,
            Some(tore_sim::combat::live::SeekerTone {
                strength: 1.,
                ground: false,
                radar: false,
                locked: true,
            }),
        );
        assert_eq!(m.seeker.target, 0.);
        m.flight_paused = true;
        assert_eq!(m.frame(4.), [0.; 2], "pause mutes it");
    }
    #[test]
    fn stereo_separation_follows_the_original_angle_law() {
        let pan = |separation, swap, degrees: f32| {
            spatial::Stereo { separation, swap }.pan(degrees.to_radians().sin())
        };
        let close = |a: f32, b: f32| (a - b).abs() < 1e-5;
        assert!(
            close(pan(50, false, 20.), 20f32.to_radians().sin()),
            "50 is as heard"
        );
        assert_eq!(pan(0, false, 60.), 0., "MIN is mono");
        assert!(close(pan(25, false, 60.), 30f32.to_radians().sin()));
        // The default 80 widens 2.875 times: hard over from about 32 degrees.
        assert!(close(pan(80, false, 20.), 57.5f32.to_radians().sin()));
        assert_eq!(pan(80, false, 32.), 1.);
        assert_eq!(pan(100, false, 22.), 1.);
        assert!(
            close(pan(80, true, -20.), 57.5f32.to_radians().sin()),
            "swap"
        );
        assert_eq!(pan(100, true, 0.), 0.);
    }
    fn flat_clip(value: u8) -> Arc<Clip> {
        Arc::new(Clip {
            samples: vec![value; 8000],
            rate: 8000.,
        })
    }
    fn test_mixer() -> Mixer {
        Mixer {
            spatial: spatial::Scene::default(),
            seeker: seeker::Tone::default(),
            seeker_voice: None,
            seeker_cue: None,
            seeker_volume: 0.30,
            music: music::Music::new(&BTreeMap::new(), &BTreeMap::new(), 1),
            situation: situation::Selector::default(),
            engine: None,
            engine_aircraft: None,
            burner: None,
            stall: Some(Voice {
                clip: Arc::new(Clip {
                    samples: vec![192; 4],
                    rate: 4.,
                }),
                position: 0.,
            }),
            stall_cue: Some("&STALL.5K"),
            rwr: None,
            rwr_tone: None,
            flight_on: true,
            flight_paused: false,
            ejection_warning: false,
            engine_gain: 0.,
            engine_pitch: 1.,
            burner_gain: 0.,
            engine_place: spatial::Placed::inside(),
            last_listener: None,
            voices: Vec::new(),
            engine_cues: Vec::new(),
            ui_voices: Vec::new(),
            radio: VecDeque::new(),
            radio_tap: None,
            radio_started: 0,
            volumes: Volumes {
                flight_music: 0.,
                other_music: 0.,
                ..Volumes::FULL
            },
        }
    }

    #[test]
    fn offline_tap_keeps_speech_off_the_effects_mix() {
        let clip = |value| {
            Arc::new(Clip {
                samples: vec![value; 4],
                rate: 4.,
            })
        };
        let prepare = |tap: Option<f32>| {
            let mut m = test_mixer();
            m.stall = None;
            m.radio_tap = tap;
            m.voices.push(Voice {
                clip: clip(160),
                position: 0.,
            });
            m.radio.push_back(RadioVoice {
                source: RadioSource::Wing,
                voice: Voice {
                    clip: clip(192),
                    position: 0.,
                },
            });
            m
        };
        let mut live = prepare(None);
        let both = live.frame(4.);
        let mut offline = prepare(Some(0.));
        let effects = offline.frame(4.);
        let speech = offline.radio_tap.unwrap();
        assert!((both[0] - 0.3).abs() < 1e-6, "{both:?}");
        assert!((effects[0] - 0.1).abs() < 1e-6, "{effects:?}");
        assert!((speech - 0.2).abs() < 1e-6, "{speech}");
        assert_eq!((live.radio_started, offline.radio_started), (1, 1));
    }

    #[test]
    fn the_rotor_sound_follows_rotor_speed_and_the_rotor_warnings_have_tones() {
        // Pitch: the rotor's speed, so a bleeding rotor drops and an
        // overspeeding one rises; no rotor leaves the recording's pitch.
        assert_eq!(rotor_pitch(0., 0., 0.), 1.);
        assert_eq!(rotor_pitch(1., 0., 5.), 1.);
        assert!((rotor_pitch(0.84, 0., 5.) - 0.84).abs() < 1e-12);
        assert!(rotor_pitch(0.6, 0., 0.) < rotor_pitch(1., 0., 0.));
        assert!(rotor_pitch(1.08, 0., 0.) > rotor_pitch(1., 0., 0.));
        assert_eq!(rotor_pitch(5., 0., 0.), 1.3);
        assert_eq!(rotor_pitch(0.01, 0., 0.), 0.3);
        // Buffeting warbles it a little, never far.
        let warble = (0..400)
            .map(|i| rotor_pitch(1., 1., i as f64 * 0.003))
            .fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
        assert!(warble.0 < 0.97 && warble.1 > 1.03 && warble.0 > 0.95 && warble.1 < 1.05);
        // Tones: the stall horn for LOW ROTOR, the warning for the others,
        // after the same quarter second as the message.
        let mut s = crate::flight::State::new(
            &tore_world::test_support::powered_profile(tore_formats::aircraft::AircraftId::Ah64),
            [0., 3_000., 0.],
        )
        .unwrap();
        assert_eq!(rotor_cue(&s), None);
        s.lift_controls.warnings.low_rotor = 29;
        assert_eq!(rotor_cue(&s), None);
        s.lift_controls.warnings.low_rotor = 30;
        assert_eq!(rotor_cue(&s), Some("&STALL.5K"));
        s.lift_controls.warnings = Default::default();
        s.lift_controls.warnings.rotor_overspeed = 30;
        assert_eq!(rotor_cue(&s), Some("&STALLWR.5K"));
        s.lift_controls.warnings = Default::default();
        s.lift_controls.warnings.gear_speed = 100;
        assert_eq!(rotor_cue(&s), Some("&STALLWR.5K"));
        s.crashed = true;
        assert_eq!(rotor_cue(&s), None);
        // The player's warning tone is the stall warning first, else the rotor's.
        s.crashed = false;
        s.lift_controls.warnings.low_rotor = 50;
        assert_eq!(warning_cue(&s, f64::MIN), Some("&STALL.5K"));
    }

    #[test]
    fn another_rotorcrafts_engine_loop_follows_its_rotor_speed() {
        use tore_formats::aircraft::AircraftId;
        let mut pose = crate::snapshot::AircraftPose {
            id: 7,
            aircraft: Some(AircraftId::Ah64),
            draw: crate::snapshot::Draw::Model(AircraftId::Ah64),
            position: [0.; 3],
            attitude: [0.; 3],
            velocity: [0.; 3],
            devices: None,
            engine: crate::snapshot::Engine {
                lit: true,
                rotor: 0.82,
                ..Default::default()
            },
            damage: Default::default(),
            airborne: true,
            wreck: None,
            crashed: false,
            stores: Vec::new(),
        };
        let engines = [(
            AircraftId::Ah64,
            EngineSounds {
                engine: Some("AH64LOOP".into()),
                ..Default::default()
            },
        )];
        let pitch = |pose: &crate::snapshot::AircraftPose| {
            let snapshot = crate::snapshot::RenderSnapshot {
                targets: vec![pose.clone()],
                ..Default::default()
            };
            loop_sources(&snapshot, &engines)
                .iter()
                .find(|l| l.key.0 == 1)
                .unwrap()
                .pitch
        };
        assert!((pitch(&pose) - 0.82).abs() < 1e-12);
        pose.engine.rotor = 0.;
        assert_eq!(pitch(&pose), 1.);
    }

    #[test]
    fn stall_cues_and_pause_mute_use_a_dedicated_loop() {
        use tore_formats::flight_model::departure::DepartureMode::*;
        assert_eq!(stall_cue(Some(Warning)), Some("&STALLWR.5K"));
        assert_eq!(stall_cue(Some(ExtendedWarning)), Some("&STALLWR.5K"));
        assert_eq!(stall_cue(Some(Stalled)), Some("&STALL.5K"));
        assert_eq!(stall_cue(Some(Spinning)), Some("&STALL.5K"));
        assert_eq!(stall_cue(Some(Normal)), None);
        let mut m = test_mixer();
        for _ in 0..12 {
            assert!((m.sample(4.) - 0.2).abs() < 1e-6);
        }
        m.flight_paused = true;
        let position = m.stall.as_ref().unwrap().position;
        assert_eq!(m.sample(4.), 0.);
        assert_eq!(m.stall.as_ref().unwrap().position, position);
        m.flight_paused = false;
        m.volumes.overall = 0.;
        assert_eq!(m.sample(4.), 0.);
        m.volumes.overall = 1.;
        m.stall = None;
        assert_eq!(m.sample(4.), 0.);
        // Recorded seeker PCM replaces the oscillator, loops and freezes on pause.
        m.seeker.target = 0.5;
        m.seeker_voice = Some(Voice {
            clip: Arc::new(Clip {
                samples: vec![192; 4],
                rate: 4.,
            }),
            position: 0.,
        });
        for _ in 0..12 {
            assert!((m.sample(4.) - 0.25).abs() < 1e-6);
        }
        m.flight_paused = true;
        let position = m.seeker_voice.as_ref().unwrap().position;
        assert_eq!(m.sample(4.), 0.);
        assert_eq!(m.seeker_voice.as_ref().unwrap().position, position);
        m.flight_paused = false;
        m.volumes.overall = 0.;
        assert_eq!(m.sample(4.), 0.);
        m.volumes.overall = 1.;
        m.seeker.target = 0.;
        assert_eq!(m.sample(4.), 0.);
    }
    #[test]
    fn both_aircraft_emit_brake_cues_only_on_actual_state_changes() {
        use tore_formats::aircraft::AircraftId;
        use tore_input::{PilotCommand, PilotInput, Switch};
        for id in AircraftId::ALL {
            let mut profile = tore_world::test_support::profile();
            profile.id = id;
            profile.name = match id {
                AircraftId::F18 => "F/A-18D",
                AircraftId::F18c => "F/A-18C",
                AircraftId::RafaleE | AircraftId::RafaleF => "RAFALE",
                AircraftId::F31e | AircraftId::F31f | AircraftId::F31v => "X-31",
                AircraftId::Mig29v => "MiG-29",
                AircraftId::Su27v => "Su-27",
                AircraftId::Su35b => "Su-35",
                AircraftId::Rafale => "RAFALE",
                AircraftId::F14 => "F-14",
                AircraftId::A4E => "A-4E",
                AircraftId::X31 => "X-31",
                AircraftId::Mig29 => "MiG-29",
                AircraftId::Su27 => "Su-27",
                AircraftId::Mig21 => "MiG-21",
                AircraftId::Su25 => "Su-25",
                AircraftId::Mig23 => "MiG-23",
                AircraftId::Su35 => "Su-35",
                AircraftId::F22 | AircraftId::F22n | AircraftId::Faxx => "F-22",
                _ => {
                    tore_sim::models::variety::VarietyFlightModel::identity(id)
                        .unwrap()
                        .0
                }
            }
            .into();
            profile.shape = format!("{}.SH", id.stem());
            let mut state = crate::flight::State::new(&profile, [0., 10000., 0.]).unwrap();
            let before = state.clone();
            let mut input = PilotInput::default();
            input
                .commands
                .push(PilotCommand::Set(Switch::Airbrake, true));
            state.step(&input, |_, _| 0.);
            assert_eq!(
                actuator_cues(&before, &state),
                [None, None, None, Some("&FLAPOPN.5K")]
            );
            let before = state.clone();
            state.step(&input, |_, _| 0.);
            assert_eq!(actuator_cues(&before, &state), [None; 4]);
            input.commands = vec![PilotCommand::Set(Switch::Burner, true)];
            let before = state.clone();
            state.step(&input, |_, _| 0.);
            assert_eq!(actuator_cues(&before, &state), [None; 4]);
            input.commands = vec![PilotCommand::Set(Switch::Airbrake, false)];
            let before = state.clone();
            state.step(&input, |_, _| 0.);
            assert_eq!(
                actuator_cues(&before, &state),
                [None, None, None, Some("&FLAPCLS.5K")]
            );
        }
        assert_eq!(brake_cue(true, true), "&SQUEAL.5K");
    }
    #[test]
    fn hover_is_silent_and_activation_has_one_cue() {
        assert_eq!(cue(Action::Hover), None);
        assert_eq!(cue(Action::None), None);
        assert_eq!(cue(Action::Click), Some("&BUTTON.11K"));
        assert_eq!(cue(Action::QuickMission), Some("&BUTTON.11K"));
    }
    #[test]
    fn ordnance_cues_use_imported_samples_and_fuel_does_not_stack() {
        assert_eq!(cue(Action::OrdnanceWeapon), Some("&ARMWPN.5K"));
        assert_eq!(cue(Action::OrdnanceAmmunition), Some("&ARMBLLT.5K"));
        assert_eq!(cue(Action::OrdnanceFuel), Some("&ARMDRIP.11K"));
        let clip = Arc::new(Clip {
            samples: vec![160; 4],
            rate: 5512.,
        });
        let mut mixer = test_mixer();
        mixer.play_ui(&clip, true);
        mixer.ui_voices[0].position = 2.;
        mixer.play_ui(&clip, true);
        assert_eq!(mixer.ui_voices.len(), 1);
        assert_eq!(mixer.ui_voices[0].position, 2.);
        mixer.ui_voices[0].position = 4.;
        mixer.play_ui(&clip, true);
        assert_eq!(mixer.ui_voices.len(), 2);
        mixer.volumes.overall = 0.;
        mixer.ui_voices.clear();
        mixer.play_ui(&clip, false);
        assert!(mixer.ui_voices.is_empty());
    }
    #[test]
    fn pcm_resampling_and_loop_boundaries() {
        let clip = Arc::new(Clip {
            samples: vec![128, 192],
            rate: 2.0,
        });
        let mut v = Voice {
            clip,
            position: 0.0,
        };
        assert_eq!(
            [v.next(4.0, false), v.next(4.0, false), v.next(4.0, false)],
            [0.0, 0.25, 0.5]
        );
        v.position = 2.0;
        assert_eq!(v.next(4.0, false), 0.0);
        assert_eq!(v.next(4.0, true), 0.0);
    }
    #[test]
    fn speech_skips_missing_recordings_and_drops_whole_lines_when_full() {
        let mut m = test_mixer();
        let clips = BTreeMap::from([(
            "^CLOCK02.5K".into(),
            Arc::new(Clip {
                samples: vec![192; 2],
                rate: 4.,
            }),
        )]);
        let line = |n: usize| vec!["^CLOCK02".to_string(); n];
        m.enqueue_speech(&clips, &["^YOUR".into(), "^CLOCK02".into()]);
        assert_eq!(m.radio.len(), 1, "text-only stems play nothing");
        m.enqueue_speech(&clips, &line(SPEECH_QUEUE));
        assert_eq!(
            m.radio.len(),
            1,
            "a line that does not fit is not truncated"
        );
        m.enqueue_speech(&clips, &line(SPEECH_QUEUE - 1));
        assert_eq!(m.radio.len(), SPEECH_QUEUE);
        m.radio.clear();
        m.flight_paused = true;
        m.enqueue_speech(&clips, &line(1));
        assert!(
            m.radio.is_empty(),
            "pause drops new speech like other radio"
        );
    }
    #[test]
    fn radio_is_serial_pauses_and_interrupts_without_effects_overlap() {
        let mut m = test_mixer();
        m.stall = None;
        let clips = BTreeMap::from([
            (
                "^FIRST.5K".into(),
                Arc::new(Clip {
                    samples: vec![192; 2],
                    rate: 4.,
                }),
            ),
            (
                "^SECOND.5K".into(),
                Arc::new(Clip {
                    samples: vec![64; 2],
                    rate: 4.,
                }),
            ),
        ]);
        let phrases = BTreeMap::from([
            ("^FIRST".into(), "First".into()),
            ("^SECOND".into(), "Second".into()),
            ("^MISSING".into(), "Missing".into()),
        ]);
        m.enqueue_radio(
            &clips,
            &phrases,
            &["^FIRST", "^MISSING", "^SECOND"],
            RadioSource::Wing,
            true,
        );
        assert_eq!(m.radio.len(), 2);
        assert!((m.sample(4.) - 0.2).abs() < 1e-6);
        m.flight_paused = true;
        assert_eq!(m.sample(4.), 0.);
        assert_eq!(m.radio.front().unwrap().voice.position, 1.);
        m.flight_paused = false;
        assert!((m.sample(4.) - 0.2).abs() < 1e-6);
        assert!((m.sample(4.) + 0.2).abs() < 1e-6);
        m.enqueue_radio(&clips, &phrases, &["^FIRST"], RadioSource::Wing, true);
        assert_eq!(m.radio.len(), 1);
        assert!((m.sample(4.) - 0.2).abs() < 1e-6);
        m.enqueue_radio(
            &clips,
            &BTreeMap::new(),
            &["^FIRST"],
            RadioSource::Wing,
            true,
        );
        assert!(m.radio.is_empty());
        m.enqueue_radio(&clips, &phrases, &["^FIRST"; 20], RadioSource::Wing, true);
        assert_eq!(m.radio.len(), 16);
        m.volumes.overall = 0.;
        m.enqueue_radio(&clips, &phrases, &["^SECOND"], RadioSource::Wing, true);
        assert!(m.radio.is_empty());
    }

    #[test]
    fn airport_radio_replaces_only_airport_speech() {
        let mut m = test_mixer();
        m.stall = None;
        let clip = Arc::new(Clip {
            samples: vec![192; 2],
            rate: 4.,
        });
        let clips = BTreeMap::from([
            ("^WING.5K".into(), clip.clone()),
            ("^TOWER.5K".into(), clip),
        ]);
        let phrases = BTreeMap::from([
            ("^WING".into(), "Wing".into()),
            ("^TOWER".into(), "Tower".into()),
        ]);
        m.enqueue_radio(&clips, &phrases, &["^WING"], RadioSource::Wing, false);
        m.enqueue_radio(&clips, &phrases, &["^TOWER"], RadioSource::Airport, true);
        m.enqueue_radio(&clips, &phrases, &["^TOWER"], RadioSource::Airport, true);
        assert_eq!(m.radio.len(), 2);
        assert_eq!(m.radio.front().unwrap().source, RadioSource::Wing);
        m.cancel_radio(RadioSource::Airport);
        assert_eq!(m.radio.len(), 1);
        assert_eq!(m.radio.front().unwrap().source, RadioSource::Wing);
    }

    #[test]
    fn airport_playback_is_serial_and_cancellation_keeps_wing_progress() {
        let mut m = test_mixer();
        m.stall = None;
        let clips = BTreeMap::from([
            (
                "^WING.5K".into(),
                Arc::new(Clip {
                    samples: vec![192; 2],
                    rate: 4.,
                }),
            ),
            (
                "^TOWER.5K".into(),
                Arc::new(Clip {
                    samples: vec![64; 2],
                    rate: 4.,
                }),
            ),
        ]);
        let phrases = BTreeMap::from([
            ("^WING".into(), "Wing".into()),
            ("^TOWER".into(), "Tower".into()),
        ]);
        m.enqueue_radio(&clips, &phrases, &["^WING"], RadioSource::Wing, false);
        assert!((m.sample(4.) - 0.2).abs() < 1e-6);
        m.enqueue_radio(&clips, &phrases, &["^TOWER"], RadioSource::Airport, true);
        assert_eq!(m.radio.front().unwrap().voice.position, 1.);
        assert!((m.sample(4.) - 0.2).abs() < 1e-6);
        m.flight_paused = true;
        assert_eq!(m.sample(4.), 0.);
        assert_eq!(m.radio.front().unwrap().voice.position, 0.);
        m.flight_paused = false;
        assert!((m.sample(4.) + 0.2).abs() < 1e-6);
        m.cancel_radio(RadioSource::Airport);
        assert_eq!(m.sample(4.), 0.);
        assert!(m.radio.is_empty());
        m.volumes.overall = 0.;
        m.enqueue_radio(&clips, &phrases, &["^TOWER"], RadioSource::Airport, true);
        assert!(m.radio.is_empty());
    }
    #[test]
    fn old_cache_reports_optional_airport_audio_as_missing() {
        assert_eq!(
            missing_airport_audio(&BTreeMap::new(), &BTreeMap::new()),
            vec!["^CLRLAND", "^WELHOME"]
        );
    }

    #[test]
    fn replay_sources_match_live_sources_for_the_same_tick() {
        use crate::combat_view::render_hash_tests as fixture;
        use tore_sim::acoustics::SourceId;
        let player = fixture::player();
        let mut combat = fixture::combat(Vec::new(), Vec::new());
        let scene = fixture::scene(combat.state.own().configuration());
        // Leaves the scene's current tick in combat, then one shot becomes
        // a reviewed missile so the missile rule is exercised too.
        fixture::snapshots(&mut combat, &scene, true, &player);
        let mut missile = combat.state.own().configuration().stations[1]
            .weapon
            .clone();
        missile.source = "AIM9M.JT".into();
        missile.flags |= 1;
        missile.seeker.signature = 2;
        combat.state.projectiles[0].weapon = Some(missile);
        let live = spatial_sources(&combat.state, combat.own_id(), &player);
        let replay = snapshot_sources(&combat.snapshot(combat.own_id(), &player, None));
        assert_eq!(live.len(), replay.len());
        for (live, replay) in live.iter().zip(&replay) {
            assert_eq!(live.id, replay.id);
            assert_eq!(live.position, replay.position);
            assert_eq!(live.velocity, replay.velocity);
        }
        assert!(replay.iter().any(|s| matches!(s.id, SourceId::Missile(_))));
        assert!(
            combat.state.targets.iter().any(|t| !t.airborne),
            "grounded aircraft are left out"
        );
    }

    #[test]
    fn replay_loops_swap_engines_without_touching_speech() {
        use tore_formats::aircraft::AircraftId;
        let clip = |value| {
            Arc::new(Clip {
                samples: vec![value; 8],
                rate: 4.,
            })
        };
        let clips = BTreeMap::from([
            ("F18LOOP".into(), clip(192)),
            ("F18AB".into(), clip(160)),
            ("MIGLOOP".into(), clip(64)),
            ("&STALL.5K".into(), clip(200)),
            ("^WING.5K".into(), clip(100)),
        ]);
        let loops = |aircraft, engine: &str, burner: Option<&str>| EngineLoops {
            aircraft,
            sounds: EngineSounds {
                engine: Some(engine.into()),
                burner: burner.map(Into::into),
                ..Default::default()
            },
            running: true,
            throttle: 0.4,
            afterburner: true,
            rotor_speed: None,
        };
        let mut m = test_mixer();
        m.stall = None;
        m.stall_cue = None;
        m.flight_on = false;
        m.enqueue_speech(&clips, &["^WING".into()]);
        let hornet = loops(AircraftId::F18, "F18LOOP", Some("F18AB"));
        m.replay_loops(&clips, Some(&hornet), None);
        assert!(m.flight_on);
        assert!(Arc::ptr_eq(
            &m.engine.as_ref().unwrap().clip,
            &clips["F18LOOP"]
        ));
        assert!((m.engine_gain - engine_gain(0.4)).abs() < 1e-6);
        assert_eq!(m.burner_gain, BURNER_GAIN);
        // The loop keeps its place from frame to frame.
        m.engine.as_mut().unwrap().position = 3.;
        m.replay_loops(&clips, Some(&hornet), Some("&STALL.5K"));
        assert_eq!(m.engine.as_ref().unwrap().position, 3.);
        assert_eq!(m.stall_cue, Some("&STALL.5K"));
        assert!(m.stall.is_some());
        // Watching a MiG swaps the loops; queued speech and the stall
        // warning stay.
        let mig = loops(AircraftId::Mig29, "MIGLOOP", None);
        m.replay_loops(&clips, Some(&mig), Some("&STALL.5K"));
        assert!(Arc::ptr_eq(
            &m.engine.as_ref().unwrap().clip,
            &clips["MIGLOOP"]
        ));
        assert!(m.burner.is_none());
        assert_eq!(m.radio.len(), 1);
        assert!(m.stall.is_some());
        // A stopped engine, or no aircraft at all, is silent.
        let stopped = EngineLoops {
            running: false,
            ..hornet.clone()
        };
        m.replay_loops(&clips, Some(&stopped), None);
        assert_eq!((m.engine_gain, m.burner_gain), (0., 0.));
        assert!(m.stall.is_none());
        m.replay_loops(&clips, Some(&hornet), None);
        m.replay_loops(&clips, None, None);
        assert_eq!((m.engine_gain, m.burner_gain), (0., 0.));
        // A reset drops the loops but not the type; they come back.
        m.engine = None;
        m.burner = None;
        m.replay_loops(&clips, Some(&hornet), None);
        assert!(m.engine.is_some() && m.burner.is_some());
    }

    #[test]
    fn replay_ejection_cues_play_as_live_ejection_plays_them() {
        let clip = Arc::new(Clip {
            samples: vec![150; 80],
            rate: 8000.,
        });
        let clips = BTreeMap::from([
            ("^EJECTNG.5K".into(), clip.clone()),
            ("&EJECT.5K".into(), clip.clone()),
            ("^WING.5K".into(), clip),
        ]);
        let mut m = test_mixer();
        m.enqueue_speech(&clips, &["^WING".into()]);
        m.ejection_cue(&clips, "^EJECTNG.5K");
        assert_eq!(m.radio.len(), 2);
        assert_eq!(
            m.radio.front().unwrap().source,
            RadioSource::Ejection,
            "the spoken warning jumps the queue"
        );
        m.ejection_cue(&clips, "&EJECT.5K");
        assert_eq!(m.voices.len(), 1);
        m.flight_paused = true;
        m.ejection_cue(&clips, "&EJECT.5K");
        m.ejection_cue(&clips, "^EJECTNG.5K");
        assert_eq!((m.radio.len(), m.voices.len()), (2, 1));
    }
}
