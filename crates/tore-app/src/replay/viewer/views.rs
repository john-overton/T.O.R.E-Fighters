//! The HUD camera and the Sensor View on the selected aircraft
//! (nr-replayviews, 2026-10-16; the rules are in
//! [`crate::replay::tape_views`]). Both draw the world from a camera of
//! their own and show it through the CRT pass ([`crate::crt`]) with an
//! overlay, the way the AC-130's sensor console does in flight: the window
//! viewer hands them to the renderer's console pass, the offscreen director
//! to its console pixels.
use super::*;
use crate::replay::tape_pacing;
use crate::replay::tape_views::{self, HUD_CAMERA, SENSOR, Sight, Source};
use crate::sensor_console;
use tore_sim::combat::{gunship, sight::SightSensor};
use tore_sim::combat::{laser::LaserState, live::Readiness};

/// A taped view's frame: its camera, its overlay and how the CRT shows it.
pub(crate) struct Taped {
    pub camera: Camera,
    pub overlay: Vec<u8>,
    pub overlay_size: [u32; 2],
    pub frame: crate::crt::Frame,
}

/// What the HUD camera keeps from one frame to the next: which frames make
/// a new tape picture ([`crate::replay::tape_pacing`]), the last picture's
/// camera, and the recorder's lines.
#[derive(Default)]
pub(crate) struct TapeState {
    pacer: tape_pacing::Pacer,
    held: Option<Held>,
    pub captions: tape_views::Captions,
}

/// What a tape picture was made for: the picture's size, the aircraft taped,
/// the zoom (as bits) and whether trails and marks were drawn. A picture is
/// shown again only for the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Shape {
    pub size: [u32; 2],
    pub selected: u32,
    pub zoom: u32,
    pub options: [bool; 2],
}

/// The tape picture the renderer holds: what it was made for, its camera
/// (the interface projects labels through it) and the moment it shows: the
/// tick and the share of the next, as bits.
struct Held {
    camera: Camera,
    shape: Shape,
    moment: (u64, u64),
}

impl TapeState {
    /// The next frame makes a new picture.
    pub fn forget(&mut self) {
        self.held = None;
        self.pacer.restart();
    }

    /// Whether the frame at `now` shows the held picture again, for a view
    /// of this `shape` at this `moment`. It does when a picture is held for
    /// the same shape and either nothing has moved while `still`, or the
    /// frame falls inside the 24 a second grid's last picture. Anything
    /// else makes a new one.
    pub fn shows_again(
        &mut self,
        shape: &Shape,
        moment: (u64, f64),
        still: bool,
        now: Instant,
    ) -> bool {
        let Some(held) = self.held.as_ref().filter(|held| held.shape == *shape) else {
            // The picture made now starts the grid.
            self.forget();
            self.pacer.due(now);
            return false;
        };
        let unchanged = still && held.moment == (moment.0, moment.1.to_bits());
        unchanged || !self.pacer.due(now)
    }
}

/// The noise seed of the HUD camera's tape (any fixed number).
const TAPE_SEED: u32 = 0x007a_9e3d;

/// A sight record's own name and sensor: the first laser record of the
/// aircraft's own hardpoints, else the first FLIR (`sight::fixed_sight`'s
/// rule), with the record's display name.
pub(super) fn sight_record(
    profile: &tore_formats::aircraft::Aircraft,
    resources: &BTreeMap<String, Vec<u8>>,
) -> Option<(String, SightSensor)> {
    let mut found: Option<(String, SightSensor)> = None;
    for name in profile
        .hardpoints
        .iter()
        .filter_map(|h| h.store.as_deref())
        .filter(|n| n.to_ascii_uppercase().ends_with(".SEE"))
    {
        let Some(bytes) = resources
            .get(name)
            .or_else(|| resources.get(&name.to_ascii_uppercase()))
            .or_else(|| resources.get(&name.to_ascii_lowercase()))
        else {
            continue;
        };
        let Ok(seeker) = tore_formats::weapons::Seeker::parse(name, bytes) else {
            continue;
        };
        let equipment = tore_formats::aircraft::Equipment::parse(name, bytes).ok();
        let weight = equipment
            .as_ref()
            .and_then(|e| e.fields.get("weight"))
            .and_then(|w| w.number().ok())
            .unwrap_or(0);
        let Some(sensor) = SightSensor::from_record(&seeker, weight) else {
            continue;
        };
        let label = equipment
            .map(|e| e.name)
            .filter(|n| !n.trim().is_empty())
            .unwrap_or_else(|| name.trim_end_matches(".SEE").to_owned());
        // The F-117's turret reads IRADS, whatever its record is called, and
        // its other sight record (the FLIR) FLIR (F117-7, decision 26).
        let label = match profile.id.sensor_names() {
            Some(names) if sensor.laser => names.sight.to_owned(),
            Some(names) => names.infrared.to_owned(),
            None => label,
        };
        if found.as_ref().is_none_or(|(_, f)| sensor.laser && !f.laser) {
            found = Some((tore_formats::text::upper(&label), sensor));
        }
    }
    found
}

impl Viewer {
    /// The sights of the recording's aircraft types and their guns, read
    /// from the import once when the viewer opens.
    pub(super) fn load_sights(&mut self, resources: &BTreeMap<String, Vec<u8>>) {
        for model in std::iter::once(&self.ownship).chain(&self.models) {
            if !self.sights.iter().any(|(id, _)| *id == model.profile.id) {
                let sight = sight_record(&model.profile, resources);
                log::info!(
                    "Replay: {} sight {:?}",
                    model.profile.id.label(),
                    sight.as_ref().map(|(name, s)| (name, s.laser))
                );
                self.sights.push((model.profile.id, sight));
            }
            if self.guns.iter().any(|(id, ..)| *id == model.profile.id) {
                continue;
            }
            let configuration =
                tore_sim::combat::live::Configuration::from_source(&model.profile, |name| {
                    resources
                        .get(name)
                        .cloned()
                        .ok_or_else(|| std::io::Error::other(format!("missing {name}")))
                });
            if let Some(station) = configuration.ok().and_then(|c| {
                c.stations
                    .iter()
                    .find(|s| tore_sim::combat::live::is_gun(&s.weapon))
                    .cloned()
            }) {
                self.guns
                    .push((model.profile.id, station.weapon.clone(), station.mount));
            }
        }
        // Types the recording names but draws with another model (an
        // air-to-ground run lists none): their sight from their own records.
        let kinds: Vec<AircraftId> = self.kinds.values().copied().collect();
        for kind in kinds {
            if self.sights.iter().any(|(id, _)| *id == kind) {
                continue;
            }
            if let Ok(loaded) = crate::aircraft_type::AircraftType::load(resources, kind) {
                self.sights
                    .push((kind, sight_record(&loaded.profile, resources)));
            }
        }
        for name in gunship::GUNS {
            self.store_weapon(name, resources);
        }
        let names: Vec<String> = self
            .recording
            .events()
            .iter()
            .filter(|event| event.event.kind == tore_replay::vocab::kind::AIRCRAFT_HUD)
            .filter_map(|event| event.event.string(tore_replay::vocab::field::WEAPON))
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect();
        for name in names {
            self.store_weapon(&name, resources);
        }
        for model in std::iter::once(&self.ownship).chain(&self.models) {
            if self
                .hud_configs
                .iter()
                .any(|(id, _)| *id == model.profile.id)
            {
                continue;
            }
            let Ok(config) =
                tore_sim::combat::live::Configuration::from_source(&model.profile, |name| {
                    resources
                        .get(name)
                        .cloned()
                        .ok_or_else(|| std::io::Error::other(format!("missing {name}")))
                })
            else {
                continue;
            };
            self.hud_configs.push((model.profile.id, config));
        }
    }

    fn store_weapon(&mut self, name: &str, resources: &BTreeMap<String, Vec<u8>>) {
        if self.hud_weapons.contains_key(name) {
            return;
        }
        let Some(bytes) = resources
            .get(name)
            .or_else(|| resources.get(&name.to_ascii_uppercase()))
            .or_else(|| resources.get(&name.to_ascii_lowercase()))
        else {
            return;
        };
        if let Ok(weapon) = tore_formats::weapons::Weapon::parse(name, bytes) {
            self.hud_weapons.insert(weapon.source.clone(), weapon);
        }
    }

    /// The aircraft's configuration with the recorded weapon on its station.
    /// `None` when the recorded weapon cannot be loaded, so the HUD camera
    /// keeps the derived picture rather than naming another store.
    fn hud_config(
        &self,
        id: u32,
        sample: &tore_replay::display::HudSample,
    ) -> Option<tore_sim::combat::live::Configuration> {
        let kind = self.type_of(id).unwrap_or(self.ownship.profile.id);
        let mut config = self
            .hud_configs
            .iter()
            .find(|(stored, _)| *stored == kind)?
            .1
            .clone();
        let index = usize::from(sample.station);
        let weapon = match self.hud_weapons.get(&sample.weapon) {
            Some(weapon) => Some(weapon),
            None if sample.weapon.is_empty() => None,
            None => {
                let carried = config.stations.get(index)?;
                if !carried.weapon.source.eq_ignore_ascii_case(&sample.weapon) {
                    return None;
                }
                None
            }
        };
        if let Some(weapon) = weapon {
            if config.stations.len() <= index
                && let Some(first) = config.stations.first().cloned()
            {
                while config.stations.len() <= index {
                    config.stations.push(first.clone());
                }
            }
            if let Some(station) = config.stations.get_mut(index) {
                station.weapon = weapon.clone();
                if sample.mount != [0.; 3] {
                    station.mount = sample.mount;
                }
            }
        }
        config.stations.get(index).is_some().then_some(config)
    }

    /// The airframe drawn for aircraft type `id`.
    fn airframe(&self, id: Option<AircraftId>) -> &Airframe {
        id.and_then(|id| {
            std::iter::once(&self.ownship)
                .chain(&self.models)
                .find(|m| m.profile.id == id)
        })
        .unwrap_or(&self.ownship)
    }

    /// The right-hand target block for a recorded sight.
    fn sight_target(
        &self,
        picture: &RenderSnapshot,
        state: &flight::State,
        tick: u64,
        sample: &tore_replay::display::SightSample,
    ) -> Option<sensor_console::TargetLine> {
        let (name, at) = if let Some(id) = sample.tracked {
            let at = self
                .display
                .hud(self.selected, tick)
                .filter(|hud| hud.target == Some(id))
                .and_then(|hud| hud.display_target.as_ref())
                .map(|t| t.position)
                .or_else(|| self.target_view(picture, id).map(|target| target.position))
                .or_else(|| self.object_at(picture, tick, id))
                .or(sample.point)?;
            let name = self
                .recording
                .surface_info(id)
                .map(|unit| unit.name.clone())
                .filter(|name| !name.is_empty())
                .or_else(|| self.info.get(&id).map(|info| info.label.clone()))
                .unwrap_or_else(|| self.object_name(Target::Ground(id)));
            (name, at)
        } else {
            ("POINT".into(), sample.point?)
        };
        Some(sensor_console::TargetLine {
            name: tore_formats::text::upper(&name),
            range_ft: feet(state.position, at),
            clock: crate::instruments::gunsight::bearing_label(
                std::array::from_fn(|i| at[i] - state.position[i]),
                state.yaw,
            ),
            bearing_deg: (at[0] - state.position[0])
                .atan2(at[2] - state.position[2])
                .to_degrees()
                .rem_euclid(360.),
        })
    }

    /// A recorded target's pose, for the HUD box and the range line.
    fn target_view(
        &self,
        picture: &RenderSnapshot,
        id: u32,
    ) -> Option<crate::replay::hud_play::TargetView> {
        let pose = if picture.player.id == id {
            &picture.player
        } else {
            picture.target(id)?
        };
        Some(crate::replay::hud_play::TargetView {
            id,
            position: pose.position,
            velocity: pose.velocity,
            aircraft: pose.aircraft,
        })
    }

    /// The type of aircraft `id`, as the recording names it.
    fn type_of(&self, id: u32) -> Option<AircraftId> {
        self.kinds.get(&id).copied()
    }

    /// The Sensor View's sight on aircraft `id`, or `None` when it has none.
    pub(crate) fn sight_of(&self, id: u32) -> Option<Sight> {
        let kind = self.type_of(id)?;
        tape_views::sight_for(
            kind,
            self.sights
                .iter()
                .find(|(id, _)| *id == kind)
                .and_then(|(_, sight)| sight.as_ref()),
            self.marks.lased(id),
        )
    }

    /// Whether this frame shows the HUD camera's last picture again, and the
    /// camera it was made from: the tape makes [`tape_pacing::TAPE_FPS`]
    /// pictures a second, so the frames between them keep the picture the
    /// renderer already holds and draw only the interface, which stays at the
    /// window's own rate. A paused replay (`still`: no menu or screen open)
    /// whose moment has not changed holds its picture without making more.
    /// This is presentation only: the replay clock has already moved by the
    /// frame's real time.
    pub(crate) fn tape_held(
        &mut self,
        renderer: &mut Renderer,
        now: Instant,
        moment: (u64, f64),
        still: bool,
    ) -> Option<Camera> {
        if self.view != HUD_CAMERA || self.drone.is_some() {
            self.tape.forget();
            return None;
        }
        let shape = self.tape_shape(renderer.flight_size());
        if !self.tape.shows_again(&shape, moment, still, now) {
            return None;
        }
        // A renderer that lost its picture (a resize, new graphics settings)
        // is asked for a new one.
        if !renderer.repeat_console() {
            self.tape.forget();
            return None;
        }
        self.tape.held.as_ref().map(|held| copy(&held.camera))
    }

    /// What the tape picture made now would be made for.
    fn tape_shape(&self, size: [u32; 2]) -> Shape {
        Shape {
            size,
            selected: self.selected,
            zoom: self.zoom.to_bits(),
            options: [self.ui.trails, self.marks_drawn()],
        }
    }

    /// Whether the view is one of the taped ones, drawn through the CRT pass.
    pub fn taped(&self) -> bool {
        matches!(self.view, HUD_CAMERA | SENSOR) && self.drone.is_none()
    }

    /// The renderer is given a new tape picture made from `camera`.
    pub(crate) fn tape_made(&mut self, camera: &Camera, size: [u32; 2], moment: (u64, f64)) {
        self.tape.held = Some(Held {
            camera: copy(camera),
            shape: self.tape_shape(size),
            moment: (moment.0, moment.1.to_bits()),
        });
    }

    /// V and Shift+V, and the menus: the HUD camera or the Sensor View on
    /// the selected aircraft. The Sensor View says so and stays put on an
    /// aircraft without a sight.
    pub(crate) fn taped_view_key(&mut self, view: u8) {
        if view == SENSOR && self.sight_of(self.selected).is_none() {
            let who = self.label(self.selected);
            self.toast(format!(
                "{who} has no targeting sight: no Sensor View (a laser pod, a laser or a FLIR)"
            ));
            return;
        }
        self.show_view(view, Reference::Aircraft(self.selected));
        if view == HUD_CAMERA {
            self.zoom = 1.;
        }
    }

    /// The picture keys of the Sensor View: 1 to 4, Shift+F5 to Shift+F8,
    /// and Backslash to step through them. True when taken.
    pub(crate) fn sensor_mode_key(&mut self, name: &str, shift: bool) -> bool {
        let mode = match (name, tape_views::mode_key(name, shift)) {
            (_, Some(mode)) => mode,
            ("\\", None) if self.view == SENSOR && self.drone.is_none() => {
                self.sensor_mode.cycled()
            }
            _ => return false,
        };
        // Digits only mean a picture inside the view; Shift+F5 to F8 open it.
        if self.view != SENSOR || self.drone.is_some() {
            if !shift {
                return false;
            }
            self.sensor_mode = mode;
            self.taped_view_key(SENSOR);
        } else {
            self.sensor_mode = mode;
        }
        self.toast(format!("Sensor picture: {}", mode.label()));
        true
    }

    /// The HUD camera's or the Sensor View's frame on the selected aircraft
    /// at `tick`, for a view of `size`; `None` for the other views, a drone,
    /// or an aircraft that is not in the recording now (the caller shows it
    /// from outside).
    pub(crate) fn taped_view(
        &mut self,
        picture: &RenderSnapshot,
        tick: u64,
        alpha: f64,
        size: [u32; 2],
    ) -> Option<Taped> {
        if self.drone.is_some() || !matches!(self.view, HUD_CAMERA | SENSOR) {
            return None;
        }
        let id = self.selected;
        let pose = if id == self.player {
            Some(&picture.player)
        } else {
            picture.target(id)
        };
        let Some(pose) = pose.filter(|p| !p.crashed) else {
            self.taped_failed("That aircraft is not in the recording now");
            return None;
        };
        let model = self.airframe(pose.aircraft.or_else(|| self.type_of(id)));
        let mut state = snapshot::pose_state(&model.start(&self.world), pose);
        if let Some(now) = self.playback.aircraft(tick, id) {
            state.speed = now.airspeed;
            state.g = now.g;
            state.fuel = now.fuel_lb;
            state.vertical_speed = now.velocity[1];
            state.throttle = now.controls[3];
        }
        state.ticks = tick;
        let taped = if self.view == HUD_CAMERA {
            Some(self.hud_camera(picture, tick, size, id, &state))
        } else {
            match self.sight_of(id) {
                Some(sight) => {
                    Some(self.sensor_view(picture, tick, alpha, size, id, &state, &sight))
                }
                None => {
                    let who = self.label(id);
                    self.taped_failed(if who.is_empty() {
                        "No targeting sight on this aircraft"
                    } else {
                        "This aircraft has no targeting sight"
                    });
                    None
                }
            }
        };
        if taped.is_some() {
            self.camera_error = None;
        }
        taped
    }

    fn taped_failed(&mut self, reason: &'static str) {
        if self.camera_error != Some(reason) {
            self.camera_error = Some(reason);
            self.toast(reason);
        }
    }

    /// The HUD camera: the pilot's eye looking along the nose, the HUD drawn
    /// as the recorded aircraft's HUD shows it (the replay's HUD as the
    /// promo director builds it: flight data, the target box and the gun
    /// pipper on an air target, the laser rows and the time to impact),
    /// with the recorder's lines, on tape.
    fn hud_camera(
        &mut self,
        picture: &RenderSnapshot,
        tick: u64,
        size: [u32; 2],
        id: u32,
        state: &flight::State,
    ) -> Taped {
        let kind = state_kind(self, picture, id);
        let model = self.airframe(Some(kind));
        let mut camera = Camera::new();
        camera.position = crate::mirrors::pilot_eye_of(
            Some(kind),
            state.position,
            Basis::new(state.yaw, state.pitch, state.bank),
        );
        camera.yaw = state.yaw as f32;
        camera.pitch = state.pitch as f32;
        camera.roll = -state.bank as f32;
        camera.hidden_target = Some(id);
        camera.zoom = tape_views::hud_camera_zoom() * self.zoom;
        let palette = model.cockpit_palette(
            &self.world,
            &self.scenery,
            camera.position[1],
            self.local_lighting.1,
        );
        let color = self.local_lighting.0.hud(
            palette[usize::from(model.hud.primary_color)],
            self.local_lighting.1,
        );
        // The HUD's own projection at the cockpit's unmagnified scale; the
        // raster is then scaled with the camera, as the cockpit pass does.
        let [w, h] = size.map(f64::from);
        let hud_zoom =
            (1. / crate::flight_canvas::HUD_SCALE) * (h / (480. * (w / 640.).min(h / 480.)));
        let mut raster = vec![0u8; 640 * 480 * 4];
        let sample = self.display.hud(id, tick).cloned();
        crate::hud::draw(
            &mut raster,
            state,
            &model.hud_font,
            f64::from(
                self.world
                    .height(state.position[0] as f32, state.position[2] as f32),
            ),
            self.world.air_data(state).ok().as_ref(),
            true,
            sample.as_ref().is_some_and(|sample| !sample.nav),
            color,
            hud_zoom as f32,
            None,
            None,
            (state.bank, 1.),
        );
        let scene = self.marks.scene(tick);
        let laser = self.laser_readout(&scene, tick, id, state.position);
        let tti = tape_views::tti(&self.marks.timeline_of(id), tick);
        if let Some(sample) = sample.as_ref()
            && let Some(config) = self.hud_config(id, sample)
        {
            let target = sample.target.and_then(|id| {
                let pose = self.target_view(picture, id);
                sample
                    .display_target
                    .as_ref()
                    .map(|target| crate::replay::hud_play::TargetView {
                        id,
                        position: target.position,
                        velocity: target.velocity,
                        aircraft: pose.and_then(|p| p.aircraft),
                    })
                    .or(pose)
                    .or_else(|| {
                        self.object_at(picture, tick, id).map(|position| {
                            crate::replay::hud_play::TargetView {
                                id,
                                position,
                                velocity: [0.; 3],
                                aircraft: None,
                            }
                        })
                    })
            });
            let aim = self
                .display
                .sight(id, tick)
                .filter(|sight| sight.gunship)
                .and_then(crate::replay::hud_play::aim_marks);
            let falling = self.marks.timeline_of(id).iter().find_map(|weapon| {
                weapon
                    .landed
                    .filter(|landed| weapon.released <= tick && *landed > tick)
                    .map(|landed| (landed - tick) as f64 / 120.)
            });
            let terrain = |x: f64, z: f64| f64::from(self.world.height(x as f32, z as f32));
            crate::replay::hud_play::draw(
                &mut raster,
                state,
                &config,
                sample,
                target,
                aim,
                &model.hud_font,
                color,
                hud_zoom,
                tick,
                falling,
                laser,
                self.world.wind(),
                &terrain,
            );
        } else {
            // An older recording, or a weapon the import does not have: the
            // derived box, the gun pipper and the laser rows.
            if let Some(target) = self
                .target_of(id, tick)
                .flatten()
                .and_then(|t| picture.target(t))
            {
                crate::weapon_hud::replay_target(
                    &mut raster,
                    state,
                    target.position,
                    color,
                    hud_zoom,
                    false,
                );
                if let Some((_, gun, mount)) =
                    self.guns.iter().find(|(k, ..)| *k == model.profile.id)
                {
                    crate::weapon_hud::replay_gunsight(
                        &mut raster,
                        state,
                        color,
                        hud_zoom,
                        gun,
                        *mount,
                        tore_sim::combat::gunsight::TargetObservation {
                            position: target.position,
                            velocity: target.velocity,
                        },
                    );
                }
            } else if let Some(at) = self.ground_target(picture, tick, id) {
                crate::weapon_hud::replay_target(&mut raster, state, at, color, hud_zoom, false);
            }
            if laser.is_some() || tti.is_some() {
                crate::weapon_hud::laser::draw_rows(
                    &mut raster,
                    state,
                    laser.as_ref(),
                    tick,
                    tti.as_deref(),
                    &model.hud_font,
                    color,
                    hud_zoom,
                );
            }
        }
        let overlay_size = tape_views::overlay_size(size);
        let mut overlay = tape_views::hud_tape_layer(&raster, overlay_size, camera.zoom);
        let kind = model.profile.id.label();
        let (lines, scale) = tape_views::recorder_lines(tick, &self.label(id), kind, overlay_size);
        let (captions, rows) = self.tape.captions.layer(overlay_size, &lines, scale);
        tape_views::over_rows(&mut overlay, captions, overlay_size[0] as usize, rows);
        Taped {
            camera,
            overlay,
            overlay_size,
            frame: {
                let mut frame = crate::crt::Frame::tape(tick, TAPE_SEED);
                // A developer switch for the smoothing's before-and-after
                // renders.
                if std::env::var_os("TORE_REPLAY_TAPE_SMOOTHING").is_some_and(|v| v == "0")
                    && let Some((tape, _)) = &mut frame.tape
                {
                    *tape = crate::crt::VHS_SHARP;
                }
                frame
            },
        }
    }

    /// The laser as the aircraft's HUD would show it, from the recording:
    /// its own laser's state and spot, and a buddy's spot its weapon follows.
    fn laser_readout(
        &self,
        scene: &ground_marks::Scene,
        tick: u64,
        id: u32,
        from: [f64; 3],
    ) -> Option<tore_world::readout::LaserReadout> {
        use tore_world::readout::{LaserReadout, SpotReadout};
        let range = |at: [f64; 3]| feet(from, at);
        let spot_of = |owner: u32, own: bool| {
            scene
                .spots
                .iter()
                .find(|s| s.owner == owner && s.lasing)
                .map(|s| SpotReadout {
                    spot: tore_sim::combat::laser::LaserSpot {
                        owner,
                        side: tore_sim::combat::live::Side(0),
                        position: s.at,
                        target: None,
                    },
                    own,
                    range_ft: range(s.at),
                })
        };
        let state = self.marks.laser_state(id, tick);
        let own = spot_of(id, true);
        let buddy = scene
            .weapons
            .iter()
            .filter(|w| w.owner == id)
            .find_map(|w| w.spot_owner.filter(|o| *o != id))
            .and_then(|owner| spot_of(owner, false));
        if state.is_none() && buddy.is_none() {
            return None;
        }
        Some(LaserReadout {
            designator: state.is_some(),
            state: match state.map(|s| s.0) {
                Some("LASE") => LaserState::Lasing,
                Some("LSR RDY") => LaserState::Ready,
                Some("MASK") => LaserState::Masked,
                _ => LaserState::Off,
            },
            mask: None,
            manual: None,
            range_ft: own.as_ref().map_or(0., |s| s.range_ft),
            limit_ft: tape_views::pave_spike().range_ft,
            spot: own.or(buddy),
            buddy: None,
        })
    }

    /// Where an object is now for the Sensor View: an aircraft or a ground
    /// object.
    fn object_at(&self, picture: &RenderSnapshot, tick: u64, id: u32) -> Option<[f64; 3]> {
        self.body_of(picture, tick, Target::Aircraft(id))
            .or_else(|| self.body_of(picture, tick, Target::Ground(id)))
            .map(|b| b.position())
    }

    /// The ground target of aircraft `id` at `tick`: what it designated, else
    /// the ground object its recorded target names.
    fn ground_target(&self, picture: &RenderSnapshot, tick: u64, id: u32) -> Option<[f64; 3]> {
        let scene = self.marks.scene(tick);
        scene
            .designations
            .iter()
            .find(|d| d.aircraft == id)
            .and_then(|d| {
                d.object
                    .and_then(|o| self.object_at(picture, tick, o))
                    .or(d.at)
            })
            .or_else(|| self.recorded_ground_target(picture, tick, id))
    }

    /// The ground object the recording gives as aircraft `id`'s target at
    /// `tick` (an AI's `ai.target`, or the player's view target), where it
    /// is now.
    fn recorded_ground_target(
        &self,
        picture: &RenderSnapshot,
        tick: u64,
        id: u32,
    ) -> Option<[f64; 3]> {
        self.target_of(id, tick)
            .flatten()
            .and_then(|t| self.body_of(picture, tick, Target::Ground(t)))
            .map(|b| b.position())
    }

    /// The AC-130's orbit centre at `tick` while its console's orbit runs
    /// (`player.orbit`).
    fn orbit_of(&self, id: u32, tick: u64) -> Option<([f64; 3], f64, f64)> {
        let last = self
            .recording
            .events()
            .iter()
            .take_while(|e| e.tick <= tick)
            .filter(|e| e.event.kind == vocab::kind::PLAYER_ORBIT && e.event.subject == Some(id))
            .last()?;
        let e = &last.event;
        if e.flag("on") != Some(true) {
            return None;
        }
        Some((
            [e.num("x_ft")?, e.num("y_ft")?, e.num("z_ft")?],
            e.num("radius_ft").unwrap_or(0.),
            e.num("height_ft").unwrap_or(0.),
        ))
    }

    /// The Sensor View: the world from the sight's eye along the line the
    /// recording gives, in the chosen picture, with the AC-130's console
    /// symbology or the aircraft's own.
    #[allow(clippy::too_many_arguments)]
    fn sensor_view(
        &mut self,
        picture: &RenderSnapshot,
        tick: u64,
        alpha: f64,
        size: [u32; 2],
        id: u32,
        state: &flight::State,
        sight: &Sight,
    ) -> Taped {
        let launcher = tore_world::combat::launcher(state);
        let scene = self.marks.scene(tick);
        let orbit = self.orbit_of(id, tick);
        let object = |object: u32| self.object_at(picture, tick, object);
        let line = tape_views::sight_line(&tape_views::Inputs {
            aircraft: id,
            scene: &scene,
            object: &object,
            orbit: orbit.map(|o| o.0),
            rounds: self
                .ground_impacts
                .get(&id)
                .and_then(|list| tape_views::rounds_point(list, tick)),
            target: self.recorded_ground_target(picture, tick, id),
        });
        let (eye, default_look, gimbal) = match sight {
            Sight::Console => (gunship::eye_position(launcher), gunship::DEFAULT_LOOK, None),
            Sight::Pod { sensor, .. } => (
                crate::gunsight_view::sensor_eye(&launcher, sensor.eye),
                sensor.default_look,
                Some(sensor.gimbal),
            ),
        };
        // A recorded sight (nr-replayhud) points the camera. Without one, the
        // line of sight stays the derived one, and the console says so.
        let recorded = self
            .display
            .sight(id, tick)
            .cloned()
            .filter(crate::replay::hud_play::use_look);
        let wanted = if let Some(sample) = &recorded {
            self.display
                .look(id, tick, alpha)
                .unwrap_or([sample.az, sample.el])
        } else {
            line.point.map_or(default_look, |p| {
                tore_sim::combat::sight::body_angles(
                    launcher,
                    std::array::from_fn(|i| p[i] - eye[i]),
                )
            })
        };
        let (look, mut gimbal_limit) = match gimbal {
            None => (gunship::clamp_look(wanted), gunship::beyond_gimbal(wanted)),
            Some(g) => (g.clamp(wanted), g.beyond(wanted)),
        };
        if let Some(detail) = recorded.as_ref().and_then(|s| s.detail.as_ref()) {
            gimbal_limit = detail.gimbal_limit;
        }
        // Where the line meets the ground when nothing gives a point: the
        // range and the gimbal graphic read from it.
        let terrain = |x: f64, z: f64| f64::from(self.world.height(x as f32, z as f32));
        let aim = recorded
            .as_ref()
            .and_then(|sample| sample.point.or(sample.gun_lock))
            .or(line.point)
            .or_else(|| {
                let direction = match sight {
                    Sight::Console => gunship::direction(launcher, look[0], look[1]),
                    Sight::Pod { .. } => {
                        tore_sim::combat::sight::direction(launcher, look[0], look[1])
                    }
                };
                tore_sim::combat::sight::sight_ground(eye, direction, &terrain)
            });
        let slant = aim.map(|p| feet(eye, p));
        // No recorded zoom: the sight's default step, 7.5 degrees.
        let step = recorded
            .as_ref()
            .map(|sample| sample.zoom.max(1))
            .unwrap_or(tore_sim::combat::sight::DEFAULT_ZOOM);
        let view = match sight {
            Sight::Console => crate::gunsight_view::free_view(&launcher, look, step),
            Sight::Pod { sensor, .. } => {
                crate::gunsight_view::sensor_view(&launcher, sensor.eye, look, step)
            }
        };
        let mut camera = crate::gunsight_view::camera(&view);
        camera.zoom *= self.zoom;
        camera.weather_slot = 0;
        camera.thermal = self.sensor_mode.thermal();
        camera.sensor = true;
        camera.near_clip = 1.;
        camera.hidden_target = Some(id);
        let air = self.world.air_data(state).ok();
        let ground = f64::from(
            self.world
                .height(state.position[0] as f32, state.position[2] as f32),
        );
        let agl_ft = air
            .as_ref()
            .map_or(state.position[1] - ground, |a| a.altitude_agl_ft);
        let heading_deg = air
            .as_ref()
            .map_or(state.yaw.to_degrees(), |a| a.heading_true_deg);
        let airspeed_kt = air
            .as_ref()
            .map_or(state.speed / 1.68781, |a| a.true_airspeed_knots);
        let fov_deg = tape_views::field_deg(camera.zoom);
        let los_deg = f64::from(camera.yaw).to_degrees().rem_euclid(360.);
        let seconds = tick as f64 / 120.;
        let blink = tick % 60 < 30;
        let designated = if recorded.as_ref().is_some_and(|s| s.detail.is_some()) {
            self.display
                .hud(id, tick)
                .and_then(|s| s.display_target.as_ref())
                .map(|t| t.position)
        } else {
            scene
                .designations
                .iter()
                .find(|d| d.aircraft == id)
                .and_then(|d| {
                    d.object
                        .and_then(|o| self.object_at(picture, tick, o))
                        .or(d.at)
                })
        };
        let target = scene
            .designations
            .iter()
            .find(|d| d.aircraft == id)
            .and_then(|d| {
                let at = d
                    .object
                    .and_then(|o| self.object_at(picture, tick, o))
                    .or(d.at)?;
                Some(sensor_console::TargetLine {
                    name: tore_formats::text::upper(&match d.object {
                        Some(o) => self.object_name(Target::Ground(o)),
                        None => "POINT".into(),
                    }),
                    range_ft: feet(state.position, at),
                    clock: String::new(),
                    bearing_deg: (at[0] - state.position[0])
                        .atan2(at[2] - state.position[2])
                        .to_degrees()
                        .rem_euclid(360.),
                })
            });
        let overlay_size = tape_views::overlay_size(size);
        let overlay = match sight {
            Sight::Console => {
                let recorded_guns = recorded.as_ref().filter(|sample| sample.gunship);
                let mode = recorded_guns
                    .map(crate::replay::hud_play::console_mode)
                    .unwrap_or(match line.source {
                        Source::Designated => sensor_console::Mode::Track,
                        Source::Default => sensor_console::Mode::Manual,
                        _ => sensor_console::Mode::Point,
                    });
                let (guns, lead) = recorded_guns
                    .map(crate::replay::hud_play::gun_lines)
                    .unwrap_or_else(|| {
                        let gun = |slot: usize| sensor_console::GunLine {
                            label: gunship::NAMES[slot],
                            fitted: true,
                            linked: true,
                            candidate: false,
                            rounds: None,
                            status: Readiness::Ready,
                        };
                        (std::array::from_fn(gun), None)
                    });
                let weapons = std::array::from_fn(|slot| self.hud_weapons.get(gunship::GUNS[slot]));
                let pipper = recorded_guns.and_then(|sample| {
                    crate::replay::hud_play::pipper(sample, &weapons, &launcher, tick, &terrain)
                });
                let trains = recorded_guns
                    .and_then(|sample| sample.train)
                    .unwrap_or([look; 3]);
                let gun_lock = recorded_guns.and_then(|sample| sample.gun_lock);
                let notice = if recorded_guns.is_some() {
                    None
                } else {
                    Some(line.source.notice())
                };
                let radar = recorded_guns.map_or(
                    sensor_console::Radar {
                        on: false,
                        range_nm: sensor_console::radar_range_nm(0),
                        dots: Vec::new(),
                    },
                    |sample| sensor_console::Radar {
                        on: sample.radar,
                        range_nm: sensor_console::radar_range_nm(usize::from(sample.range)),
                        dots: sample
                            .detail
                            .as_ref()
                            .map(|detail| {
                                detail
                                    .radar
                                    .iter()
                                    .map(|dot| sensor_console::RadarDot {
                                        at: sensor_console::PlanPoint::of(
                                            state.position,
                                            state.yaw,
                                            dot.position,
                                        ),
                                        symbol: match dot.symbol {
                                            1 => tore_sim::sensors::track::GroundSymbol::Cross,
                                            2 => tore_sim::sensors::track::GroundSymbol::Square,
                                            _ => tore_sim::sensors::track::GroundSymbol::Dot,
                                        },
                                        selected: dot.selected,
                                    })
                                    .filter(|dot| {
                                        dot.at.ground_ft
                                            <= sensor_console::radar_range_nm(usize::from(
                                                sample.range,
                                            )) * tore_sim::sensors::FEET_PER_NAUTICAL_MILE
                                    })
                                    .collect()
                            })
                            .unwrap_or_default(),
                    },
                );
                let target = if let Some(sample) = recorded_guns.filter(|s| s.detail.is_some()) {
                    sample
                        .tracked
                        .and_then(|_| self.sight_target(picture, state, tick, sample))
                } else {
                    recorded_guns
                        .and_then(|sample| self.sight_target(picture, state, tick, sample))
                        .or(target)
                };
                let orbit_status = orbit.map(|(centre, radius_ft, height_ft)| {
                    let across =
                        (state.position[0] - centre[0]).hypot(state.position[2] - centre[2]);
                    sensor_console::OrbitStatus {
                        settled: (across - radius_ft).abs() < radius_ft / 4.,
                        radius_ft,
                        height_ft,
                        bearing: true,
                    }
                });
                let sym = sensor_console::Symbology {
                    sensor: self.sensor_mode,
                    mode,
                    zoom: step,
                    fov_deg,
                    heading_deg,
                    agl_ft,
                    airspeed_kt,
                    look,
                    los_deg,
                    slant_ft: slant,
                    target,
                    guns,
                    lead,
                    trains,
                    gimbal_limit,
                    pipper,
                    others: recorded_guns
                        .and_then(|s| s.detail.as_ref())
                        .map(|detail| {
                            (0..3)
                                .filter(|slot| {
                                    Some(*slot) != lead && guns[*slot].linked && guns[*slot].fitted
                                })
                                .filter_map(|slot| detail.impacts[slot].map(|i| i.point))
                                .collect()
                        })
                        .unwrap_or_default(),
                    mark: if let Some(detail) = recorded_guns.and_then(|s| s.detail.as_ref()) {
                        detail
                            .mark
                            .map(|p| (p, recorded_guns.is_some_and(|s| s.mode == "track")))
                    } else {
                        recorded_guns
                            .and_then(|sample| sample.point.or(sample.gun_lock))
                            .or(line.point)
                            .map(|p| {
                                (
                                    p,
                                    recorded_guns.is_some_and(|sample| sample.mode == "track")
                                        || line.source == Source::Designated,
                                )
                            })
                    },
                    // No recorded sight: the status line says where the line
                    // of sight was derived from. A recorded sight shows the gun.
                    notice,
                    orbit: orbit_status,
                    designated,
                    radar,
                    plan: sensor_console::Plan::new(
                        launcher,
                        agl_ft,
                        look,
                        trains,
                        aim,
                        lead.or(guns.iter().position(|g| g.fitted)),
                    ),
                    autopilot: None,
                    gun_lock,
                    blink,
                };
                sensor_console::draw(&sym, &camera, overlay_size)
            }
            Sight::Pod { sensor, .. } => {
                let own_spot = scene.spots.iter().find(|s| s.owner == id);
                let laser = sensor.laser.then(|| {
                    let (state_word, mask) =
                        self.marks.laser_state(id, tick).unwrap_or(("OFF", None));
                    sensor_console::PodLaser {
                        state: state_word,
                        range_ft: own_spot.filter(|s| s.lasing).map(|s| feet(eye, s.at)),
                        mask,
                    }
                });
                let buddy = scene
                    .weapons
                    .iter()
                    .filter(|w| w.owner == id)
                    .find_map(|w| w.spot_owner.filter(|o| *o != id))
                    .map(|owner| {
                        let range = scene
                            .spots
                            .iter()
                            .find(|s| s.owner == owner)
                            .map(|s| {
                                format!(
                                    " {:.1}NM",
                                    feet(state.position, s.at)
                                        / tore_sim::sensors::FEET_PER_NAUTICAL_MILE
                                )
                            })
                            .unwrap_or_default();
                        tore_formats::text::upper(&format!("BUDDY {}{range}", self.label(owner)))
                    });
                let weapon = self.weapon_of(id, tick).map(|w| format!("WPN {w}"));
                let impact = scene
                    .impacts
                    .iter()
                    .filter(|i| i.owner == id)
                    .next_back()
                    .map(|i| i.label());
                let mut marks = Vec::new();
                for spot in &scene.spots {
                    let mine = spot.owner == id;
                    let followed = scene
                        .weapons
                        .iter()
                        .any(|w| w.owner == id && w.spot_owner == Some(spot.owner));
                    if mine || followed {
                        marks.push((spot.at, sensor_console::PodMark::Spot { own: mine }));
                    }
                }
                if let Some(at) = designated {
                    marks.push((at, sensor_console::PodMark::Designated));
                }
                for w in scene.weapons.iter().filter(|w| w.owner == id) {
                    if let Some(aim) = w.aim {
                        marks.push((aim, sensor_console::PodMark::Aim));
                    }
                }
                for i in scene.impacts.iter().filter(|i| i.owner == id) {
                    marks.push((i.at, sensor_console::PodMark::Impact));
                }
                let kind = self
                    .type_of(id)
                    .unwrap_or(self.airframe(None).profile.id)
                    .label();
                let sym = sensor_console::PodSymbology {
                    sensor: self.sensor_mode,
                    mode: recorded
                        .as_ref()
                        .map(crate::replay::hud_play::pod_mode)
                        .unwrap_or_else(|| line.source.mode()),
                    zoom: step,
                    fov_deg,
                    aircraft: tore_formats::text::upper(&format!("{}  {kind}", self.label(id))),
                    heading_deg,
                    agl_ft,
                    airspeed_kt,
                    look,
                    los_deg,
                    slant_ft: slant,
                    gimbal_limit,
                    laser,
                    buddy,
                    target: recorded
                        .as_ref()
                        .and_then(|sample| self.sight_target(picture, state, tick, sample))
                        .or(target),
                    weapon,
                    tti: tape_views::tti(&self.marks.timeline_of(id), tick),
                    impact,
                    notice: if recorded.is_some() {
                        None
                    } else {
                        Some(line.source.notice().into())
                    },
                    marks,
                    blink,
                };
                sensor_console::draw_pod(&sym, &camera, overlay_size)
            }
        };
        let night = sensor_console::night(&self.world, camera.position[1]);
        Taped {
            frame: sensor_console::crt_frame(seconds, 0., self.sensor_mode, night),
            camera,
            overlay,
            overlay_size,
        }
    }

    /// The weapon aircraft `id` last let go of at or before `tick`: the
    /// selected weapon as far as the recording shows it.
    fn weapon_of(&self, id: u32, tick: u64) -> Option<String> {
        self.recording
            .events()
            .iter()
            .take_while(|e| e.tick <= tick)
            .filter(|e| {
                e.event.kind == vocab::kind::WEAPON_LAUNCH
                    && e.event.subject == Some(id)
                    && e.event.string(vocab::field::CLASS) != Some("gun")
            })
            .last()
            .and_then(|e| e.event.id(vocab::field::PROJECTILE))
            .and_then(|p| self.missiles.get(&p))
            .map(|(_, name)| tore_formats::text::upper(name))
    }
}

/// The type of aircraft `id` in `picture`.
fn state_kind(viewer: &Viewer, picture: &RenderSnapshot, id: u32) -> AircraftId {
    let pose = if id == viewer.player {
        Some(&picture.player)
    } else {
        picture.target(id)
    };
    pose.and_then(|p| p.aircraft)
        .or_else(|| viewer.type_of(id))
        .unwrap_or(viewer.ownship.profile.id)
}

#[cfg(test)]
mod tape_tests {
    use super::*;
    use std::time::Duration;

    fn shape() -> Shape {
        Shape {
            size: [1920, 1080],
            selected: 4,
            zoom: 1.0f32.to_bits(),
            options: [true, true],
        }
    }

    /// What the viewer does after `shows_again` said no: keeps the picture.
    fn made(tape: &mut TapeState, shape: Shape, moment: (u64, f64)) {
        tape.held = Some(Held {
            camera: Camera::new(),
            shape,
            moment: (moment.0, moment.1.to_bits()),
        });
    }

    /// A first frame at `now`, which makes the picture held after it.
    fn first(tape: &mut TapeState, shape: Shape, moment: (u64, f64), now: Instant) {
        assert!(!tape.shows_again(&shape, moment, false, now));
        made(tape, shape, moment);
    }

    #[test]
    fn nothing_is_held_until_a_picture_is_made() {
        let mut tape = TapeState::default();
        assert!(!tape.shows_again(&shape(), (10, 0.), true, Instant::now()));
    }

    #[test]
    fn a_paused_unchanged_moment_shows_its_picture_for_as_long_as_it_stays() {
        let t0 = Instant::now();
        let mut tape = TapeState::default();
        first(&mut tape, shape(), (600, 0.25), t0);
        for n in 1..200 {
            let now = t0 + Duration::from_millis(n * 17);
            assert!(tape.shows_again(&shape(), (600, 0.25), true, now), "{n}");
        }
        // Not still (a menu is open): the 24 a second grid decides.
        let later = t0 + Duration::from_secs(10);
        assert!(!tape.shows_again(&shape(), (600, 0.25), false, later));
    }

    #[test]
    fn playing_makes_twenty_four_pictures_a_second() {
        let t0 = Instant::now();
        let mut tape = TapeState::default();
        first(&mut tape, shape(), (1000, 0.), t0);
        let mut pictures = 1;
        // Sixty frames a second for ten seconds, the replay moving on.
        for n in 1..600u64 {
            let now = t0 + Duration::from_nanos(n * 1_000_000_000 / 60);
            let moment = (1000 + n * 2, 0.5);
            if !tape.shows_again(&shape(), moment, false, now) {
                made(&mut tape, shape(), moment);
                pictures += 1;
            }
        }
        assert_eq!(pictures, 240);
    }

    #[test]
    fn a_new_aircraft_zoom_size_or_option_makes_a_new_picture() {
        let t0 = Instant::now();
        let mut tape = TapeState::default();
        first(&mut tape, shape(), (600, 0.), t0);
        let now = t0 + Duration::from_millis(1);
        assert!(tape.shows_again(&shape(), (600, 0.), true, now));
        for changed in [
            Shape {
                selected: 5,
                ..shape()
            },
            Shape {
                size: [1280, 720],
                ..shape()
            },
            Shape {
                zoom: 2.0f32.to_bits(),
                ..shape()
            },
            Shape {
                options: [false, true],
                ..shape()
            },
        ] {
            made(&mut tape, shape(), (600, 0.));
            assert!(
                !tape.shows_again(&changed, (600, 0.), true, now),
                "{changed:?}"
            );
            assert!(tape.held.is_none(), "forgotten");
        }
    }

    #[test]
    fn a_moved_replay_waits_for_the_next_picture() {
        let t0 = Instant::now();
        let mut tape = TapeState::default();
        first(&mut tape, shape(), (600, 0.), t0);
        // Seeked while paused, 10 ms later: held until the grid's next slot.
        let soon = t0 + Duration::from_millis(10);
        assert!(tape.shows_again(&shape(), (6000, 0.), true, soon));
        let next = t0 + Duration::from_millis(43);
        assert!(!tape.shows_again(&shape(), (6000, 0.), true, next));
    }
}

/// F117-9 (2026-11-15): the replay's Sensor View names the F-117's own sights
/// from its record, the way the live cockpit does (F117-7, decision 26): the
/// laser row (`PAVESPK.SEE`) is the IRADS turret, the other sight row
/// (`AV8IR.SEE`) the FLIR. Another aircraft keeps its record's own name.
/// Reads the user's install and skips quietly without one.
#[cfg(test)]
mod sight_label_tests {
    use super::*;
    use tore_formats::aircraft::{Aircraft, AircraftId};

    fn resources(id: AircraftId) -> Option<(Aircraft, BTreeMap<String, Vec<u8>>)> {
        let root = std::env::var_os("TORE_GAME_DIR").map_or_else(
            || {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("../../gameassets/fighters-anthology")
            },
            std::path::PathBuf::from,
        );
        let media = tore_import::MediaSource::detect(&root).ok()?;
        let libraries: Vec<_> = ["FA_1.LIB", "FA_2.LIB", "FA_4B.LIB", "FA_4D.LIB"]
            .iter()
            .filter_map(|name| media.archive(name).ok())
            .collect();
        let read = |name: &str| libraries.iter().find_map(|l| l.read(name).ok());
        let aircraft = Aircraft::parse_as(&read(id.pt())?, id).ok()?;
        let mut map = BTreeMap::new();
        for store in aircraft
            .hardpoints
            .iter()
            .filter_map(|h| h.store.as_deref())
        {
            if let Some(bytes) = read(store) {
                map.insert(store.to_owned(), bytes);
            }
        }
        Some((aircraft, map))
    }

    #[test]
    fn the_sensor_view_names_the_f117s_turret_irads_and_another_aircrafts_sight_by_its_record() {
        let Some((f117, map)) = resources(AircraftId::F117) else {
            eprintln!("skipped: no retail install");
            return;
        };
        let (label, sensor) = sight_record(&f117, &map).expect("the F-117's turret");
        assert_eq!(label, "IRADS");
        assert!(sensor.laser, "the turret lases");
        let (f16, map) = resources(AircraftId::F16C).expect("the F-16C");
        let (label, sensor) = sight_record(&f16, &map).expect("the F-16C's pod");
        assert!(sensor.laser);
        assert_ne!(label, "IRADS", "{label}");
        assert!(!label.is_empty());
    }

    /// F111-7: the F-111F's laser reads PAVE TACK in the Sensor View.
    #[test]
    fn the_sensor_view_names_the_f111s_laser_pave_tack() {
        let Some((f111, map)) = resources(AircraftId::F111) else {
            eprintln!("skipped: no retail install");
            return;
        };
        let (label, sensor) = sight_record(&f111, &map).expect("the F-111F's laser");
        assert_eq!(label, "PAVE TACK");
        assert!(sensor.laser, "the Pave Tack lases");
    }
}
