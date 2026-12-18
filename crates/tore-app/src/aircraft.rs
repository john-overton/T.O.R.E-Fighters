//! Imported aircraft geometry, cockpit and data. Does not use reference runtime code.
use crate::{
    AppResult, aircraft_type::AircraftType, camera::Camera, flight, menu::Sprite, scenery::Scenery,
    terrain::Terrain,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Deref,
    sync::Arc,
};
use tore_formats::{Pic, font::Font, shape::Shape};
/// One aircraft type ready to draw: the simulation's [`AircraftType`] plus the
/// imported art, cockpit, HUD, animation rig and damage art. It dereferences
/// to its type, so `airframe.profile`, `airframe.sensors` and
/// `airframe.start(..)` read as before.
pub struct Airframe {
    /// The simulation half, shared with combat and the world.
    pub kind: Arc<AircraftType>,
    pub engine_material: Option<crate::engine_material::Image>,
    nozzle_bounds: [[f32; 4]; 2],
    rig: Option<crate::additional_animation::Rig>,
    /// Wing vapor attachment, from the shape's own streamer definition.
    pub streamer: Option<tore_formats::shape::StreamerDef>,
    pub atlas: Pic,
    damage_art: crate::damage_art::DamageArt,
    pub palette: [[u8; 3]; 256],
    pub cockpit_pic: Pic,
    /// Instrument window frame named by the HUD, kept as cockpit palette
    /// indices so it follows the live cockpit palette.
    pub panel: Pic,
    pub sprites: BTreeMap<String, Sprite>,
    pub font: Font,
    pub hud_font: Font,
    pub hud: tore_formats::hud::Hud,
    pub flight_menu: Vec<tore_formats::ui::MenuNode>,
    pub poses: Vec<Shape>,
    /// The clean model's surfaces where drawn pylons and wingtip rails
    /// meet it (B3, BP2), worked out the first time a store is drawn there.
    mounts: crate::pylons::MountCache,
}
impl Deref for Airframe {
    type Target = AircraftType;
    fn deref(&self) -> &AircraftType {
        &self.kind
    }
}
impl Airframe {
    pub fn load(
        data: &BTreeMap<String, Vec<u8>>,
        id: tore_formats::aircraft::AircraftId,
    ) -> AppResult<Self> {
        let get = |s: &str| {
            data.get(s)
                .ok_or_else(|| format!("aircraft cache missing {s}; re-import media"))
        };
        // The simulation half: the profile, its identity check, the flight
        // model and the sensors. The engine outlets come from the drawn model
        // below.
        let mut kind = AircraftType::load(data, id)?;
        let profile = &kind.profile;
        let shape = Shape::parse(get(&profile.shape)?)?;
        let streamer = tore_formats::shape::StreamerDef::parse(get(&profile.shape)?)?;
        // The F/A-18C shares `F18.SH` and the Hornet rig (VAR-1, 2026-12-18).
        if id.base() == tore_formats::aircraft::AircraftId::F18
            && (![0x7900, 0x790c, 0x7912, 0x791e]
                .iter()
                .all(|word| shape.state_words.contains(word))
                || tore_formats::module::code(get(&profile.shape)?)?.0.len() != 26934)
        {
            return Err("unreviewed F18.SH device layout; preserve raw import and review its rig before flying".into());
        }
        let mut atlas = Pic::parse(get(&format!("_{}.PIC", id.stem()))?)?;
        if !atlas.palette.is_empty() {
            return Err("unreviewed aircraft atlas palette override".into());
        }
        let raw = get("PALETTE.PAL")?;
        if raw.len() != 768 || raw.iter().any(|v| *v > 63) {
            return Err("invalid aircraft palette".into());
        }
        let palette = std::array::from_fn(|i| {
            std::array::from_fn(|j| ((raw[i * 3 + j] as u16 * 255 + 31) / 63) as u8)
        });
        let frame = Pic::parse(get(id.cockpit())?)?;
        if frame.palette.len() != 64 {
            return Err("unreviewed cockpit palette prefix".into());
        }
        let mut cockpit_palette = palette;
        cockpit_palette[..frame.palette.len()].copy_from_slice(&frame.palette);
        let mut sprites = BTreeMap::new();
        for name in std::iter::once(id.cockpit().to_string())
            .chain(id.cockpit_overlays().into_iter().flatten())
        {
            let p = Pic::parse(get(&name)?)?;
            sprites.insert(
                name,
                Sprite {
                    width: p.width,
                    height: p.height,
                    rgba: p.rgba(&cockpit_palette),
                    glyphs: p.glyphs,
                },
            );
        }
        let hud = tore_formats::hud::Hud::parse(get(id.hud())?)?;
        let panel_name = hud.panel_resource();
        if panel_name.as_deref() != Some(id.instrument_panel().as_str()) {
            return Err("unreviewed HUD instrument window frame reference".into());
        }
        let panel = Pic::parse(get(&id.instrument_panel())?)?;
        if (panel.width, panel.height) != (81, 80) {
            return Err("unreviewed instrument window frame dimensions".into());
        }
        let font = Font::parse(get("WIN11.FNT")?)?;
        let mut poses = Vec::new();
        let mut rig = None;
        if id.base() == tore_formats::aircraft::AircraftId::F18 {
            for mask in 0..16 {
                let words = [
                    (0x7900, i32::from(mask & 1 != 0)),
                    (0x790c, i32::from(mask & 2 != 0)),
                    (0x7912, i32::from(mask & 4 != 0)),
                    (0x791e, i32::from(mask & 8 != 0)),
                ]
                .into();
                poses.push(Shape::with_state(get(&profile.shape)?, &words)?);
            }

            use crate::aircraft_animation::{Part, part};
            for (group, expected) in [
                (Part::Flame, 8),
                (Part::Nozzle, 4),
                (Part::Brake, 2),
                (Part::Hook, 2),
                (Part::GearLeft, 6),
                (Part::GearRight, 6),
                (Part::GearNose, 6),
                (Part::DoorLeft, 2),
                (Part::DoorRight, 2),
                (Part::DoorNose, 2),
                (Part::FlapLeft, 2),
                (Part::FlapRight, 2),
                (Part::TailLeft, 4),
                (Part::TailRight, 4),
            ] {
                if poses[15]
                    .faces
                    .iter()
                    .filter(|f| part(f.address) == group)
                    .count()
                    != expected
                {
                    return Err(format!(
                    "unreviewed F18 animation group {group:?}; inspect source before applying rig"
                )
                .into());
                }
            }
        } else if id == tore_formats::aircraft::AircraftId::Rafale {
            if tore_formats::module::code(get(&profile.shape)?)?.0.len() != 19334
                || shape.state_words != [0x5b50, 0x5b56, 0x5b62, 0x5b6e, 0x5b74, 0x5b7a].into()
                || shape
                    .faces
                    .iter()
                    .any(|f| !f.texture.is_empty() && f.texture != "_RAF.PIC")
            {
                return Err("unreviewed RAF.SH layout or texture references".into());
            }
            // Keep neutral flap/rudder geometry: their nonzero branches contain
            // native arithmetic outside the bounded reader's reviewed grammar.
            for gear in [0, 1] {
                poses.push(Shape::with_state(
                    get(&profile.shape)?,
                    &[(0x5b50, 1), (0x5b56, 1), (0x5b62, gear)].into(),
                )?);
            }
            crate::rafale_animation::validate(&poses)?;
        } else {
            let (new_rig, mut pose) =
                crate::additional_animation::Rig::load(id, get(&profile.shape)?)?;
            if id == tore_formats::aircraft::AircraftId::F14 {
                let (_, donor) = crate::additional_animation::Rig::load(
                    tore_formats::aircraft::AircraftId::F22n,
                    get("F22N.SH")?,
                )?;
                crate::f14_geometry::replace_hook(&mut pose, &donor)?;
            }
            poses.push(pose);
            rig = Some(new_rig);
        }
        println!(
            "Aircraft: {}, {} exterior faces, {} G rows, {} hardpoints; atlas {}x{}, instrument font {}px",
            profile.id.label(),
            shape.faces.len(),
            profile.envelopes.len(),
            profile.hardpoints.len(),
            atlas.width,
            atlas.height,
            font.height
        );
        let mut flight_menu = tore_formats::ui::flight_menu(get("FMENUD.MNU")?)?;
        if flight_menu
            .iter()
            .map(|n| n.label.as_str())
            .collect::<Vec<_>>()
            != [
                "?", "Control", "Pref", "View", "Window", "Cheat", "Multi", "Map", "Pos",
            ]
            || flight_menu.iter().any(|n| n.children.is_empty())
        {
            return Err("unreviewed FA in-flight menu structure".into());
        }
        // John requested all map categories with no Escape-menu filters.
        flight_menu.retain(|node| node.label != "Map");
        crate::flight_ui::add_authored_rows(&mut flight_menu);
        crate::flight_ui::add_debug_tab(&mut flight_menu);

        let engine_material = if crate::engine_material::outlet_count(id) > 0 {
            crate::engine_material::Image::load()?
        } else {
            None
        };
        let nozzle_bounds = nozzle_bounds(id, &poses[0]);
        if engine_material.is_some() {
            let count = crate::engine_material::outlet_count(id);
            if nozzle_bounds[..count]
                .iter()
                .any(|b| !b.iter().all(|v| v.is_finite()) || b[1] <= b[0] || b[3] <= b[2])
            {
                return Err("unreviewed engine face projection".into());
            }
        }
        let damage_art = crate::damage_art::DamageArt::load(id, data, &mut atlas, &poses)?;
        kind.contrail_offsets = contrail_offsets(
            id,
            &poses[0],
            rig.as_ref(),
            profile.fields["engines"].number()? as usize,
        );
        Ok(Self {
            kind: Arc::new(kind),
            engine_material,
            nozzle_bounds,
            rig,
            atlas,
            damage_art,
            palette,
            cockpit_pic: frame,
            panel,
            sprites,
            font,
            hud_font: Font::parse(get("HUD11.FNT")?)?,
            hud,
            flight_menu,
            poses,
            streamer,
            mounts: Default::default(),
        })
    }
    /// The stored daytime cockpit palette, before weather, sunlight or HUD
    /// brightness. Used where no world is loaded, such as page snapshots.
    pub fn daylight_palette(&self) -> [[u8; 3]; 256] {
        let mut colors = self.palette;
        colors[..self.cockpit_pic.palette.len()].copy_from_slice(&self.cockpit_pic.palette);
        colors
    }
    /// One palette for cockpit art and HUD, retaining the original private prefix.
    pub fn cockpit_palette(
        &self,
        world: &Terrain,
        scenery: &Scenery,
        altitude: f64,
        brightness: i16,
    ) -> [[u8; 3]; 256] {
        let mut colors = scenery.palette;
        let mut source = [[0; 3]; 256];
        for (out, color) in source.iter_mut().zip(&self.cockpit_pic.palette) {
            *out = color.map(|c| ((u16::from(c) * 63 + 127) / 255) as u8);
        }
        tore_formats::weather::palette::apply_hud_brightness(&mut source, brightness)
            .expect("validated HUD brightness");
        if scenery.smooth_weather
            && let Some(sample) = world.weather.visual_sample(altitude)
        {
            return sample.palette_with_prefix(
                Some(source[..64].try_into().expect("fixed cockpit prefix")),
                scenery.weather_presentation.visual_tint,
                if scenery.glare_enabled() {
                    scenery.weather_presentation.visual_sun
                } else {
                    0.
                },
            );
        }
        tore_formats::weather::palette::apply_sun_whitening(
            &mut source,
            if scenery.glare_enabled() {
                scenery.weather_presentation.sun_whitening
            } else {
                0
            },
        )
        .expect("validated cockpit palette");
        if let Some(layer) = world.weather.sample(altitude) {
            tore_formats::weather::palette::apply_tint(
                &mut source,
                layer.tint,
                scenery.weather_presentation.tint,
            )
            .expect("validated cockpit palette");
        }
        for i in 0..64 {
            colors[i] = source[i].map(|c| ((u16::from(c) * 255 + 31) / 63) as u8);
        }
        colors
    }
    /// The two wingtip vapor attachments in world feet for one pose. Shape
    /// CE vectors are right/up/forward, unlike the mesh's right/forward/up.
    /// Both retain the host's one-third-foot model scale.
    pub fn streamer_points(&self, s: &flight::State) -> Option<[[f64; 3]; 2]> {
        let def = self.streamer.as_ref()?;
        if self.profile.id == tore_formats::aircraft::AircraftId::F14 {
            // FA CE points do not match the quantized base F14 mesh. This
            // fitted attachment uses its reviewed wing tips and rig pivots.
            let basis = tore_sim::attitude::Basis::new(s.yaw, s.pitch, s.bank);
            return Some(std::array::from_fn(|side| {
                let (tip, sign) = if side == 0 {
                    ([-23., -4., 1.], -1.)
                } else {
                    ([24., -4., 1.], 1.)
                };
                let p = crate::additional_animation::f14_wing_point(
                    tip,
                    sign,
                    crate::additional_animation::sweep(s),
                );
                let p = p.map(|v| f64::from(v) * 4. / 3.);
                std::array::from_fn(|i| {
                    s.position[i]
                        + basis.right[i] * p[0]
                        + basis.up[i] * p[2]
                        + basis.forward[i] * p[1]
                })
            }));
        }
        if self.profile.id == tore_formats::aircraft::AircraftId::Mig23 {
            let demand =
                (crate::roster_animation::sweep(s) / 40f64.to_radians() * 32767.).round() as i16;
            let points = [
                def.attachment(0, demand).ok()?,
                def.attachment(1, demand).ok()?,
            ];
            let basis = tore_sim::attitude::Basis::new(s.yaw, s.pitch, s.bank);
            return Some(points.map(|p| {
                std::array::from_fn(|i| {
                    s.position[i]
                        + (basis.right[i] * p[0] + basis.up[i] * p[1] + basis.forward[i] * p[2])
                            / 3.
                })
            }));
        }
        if self.profile.id == tore_formats::aircraft::AircraftId::F111 {
            // The F-111F's swing wing carries its vapor point with the tip
            // (F111-3), as the Tornado's.
            let turn = crate::f111_animation::sweep_turn(s);
            let basis = tore_sim::attitude::Basis::new(s.yaw, s.pitch, s.bank);
            let mut points = [[0.; 3]; 2];
            for (side, out) in points.iter_mut().enumerate() {
                let p = crate::f111_animation::streamer_point(side, turn);
                *out = std::array::from_fn(|i| {
                    s.position[i]
                        + basis.right[i] * p[0]
                        + basis.up[i] * p[1]
                        + basis.forward[i] * p[2]
                });
            }
            return Some(points);
        }
        if self.profile.id.source() == tore_formats::aircraft::AircraftId::Tornado {
            // The swing wing carries its vapor point with the tip (TOR-3).
            let turn = crate::tornado_animation::sweep_turn(s);
            let basis = tore_sim::attitude::Basis::new(s.yaw, s.pitch, s.bank);
            let mut points = [[0.; 3]; 2];
            for (side, out) in points.iter_mut().enumerate() {
                let p = crate::tornado_animation::streamer_point(def, side, turn)?;
                *out = std::array::from_fn(|i| {
                    s.position[i]
                        + basis.right[i] * p[0]
                        + basis.up[i] * p[1]
                        + basis.forward[i] * p[2]
                });
            }
            return Some(points);
        }
        if self.profile.id == tore_formats::aircraft::AircraftId::B1b {
            // The B-1B's record is a valid swing-wing streamer: the vapour
            // leaves the swept tip (B1B-2/3).
            let turn = crate::b1b_animation::sweep_turn(s);
            let basis = tore_sim::attitude::Basis::new(s.yaw, s.pitch, s.bank);
            let mut points = [[0.; 3]; 2];
            for (side, out) in points.iter_mut().enumerate() {
                let p = crate::b1b_animation::streamer_point(def, side, turn)?;
                *out = std::array::from_fn(|i| {
                    s.position[i]
                        + basis.right[i] * p[0]
                        + basis.up[i] * p[1]
                        + basis.forward[i] * p[2]
                });
            }
            return Some(points);
        }
        if self.profile.id == tore_formats::aircraft::AircraftId::Tu160 {
            // The swing wing carries its vapor point with the tip (T160-2).
            let turn = crate::tu160_animation::sweep_turn(s);
            let basis = tore_sim::attitude::Basis::new(s.yaw, s.pitch, s.bank);
            let mut points = [[0.; 3]; 2];
            for (side, out) in points.iter_mut().enumerate() {
                let p = crate::tu160_animation::streamer_point(def, side, turn)?;
                *out = std::array::from_fn(|i| {
                    s.position[i]
                        + basis.right[i] * p[0]
                        + basis.up[i] * p[1]
                        + basis.forward[i] * p[2]
                });
            }
            return Some(points);
        }
        if self.profile.id == tore_formats::aircraft::AircraftId::Tu26 {
            // The swing wing carries its vapor point with the drawn tip (T26-3).
            let turn = crate::tu26_animation::sweep_turn(s);
            let basis = tore_sim::attitude::Basis::new(s.yaw, s.pitch, s.bank);
            let mut points = [[0.; 3]; 2];
            for (side, out) in points.iter_mut().enumerate() {
                let p = crate::tu26_animation::streamer_point(def, side, turn)?;
                *out = std::array::from_fn(|i| {
                    s.position[i]
                        + basis.right[i] * p[0]
                        + basis.up[i] * p[1]
                        + basis.forward[i] * p[2]
                });
            }
            return Some(points);
        }
        streamer_world_points(
            def,
            s.position,
            [s.yaw, s.pitch, s.bank],
            tore_formats::aircraft::scale::right_up_forward(self.profile.id),
        )
    }

    /// Shared fitted instrument camera pose for fixed-tick weather and rendering.
    pub fn panel_camera(&self, state: &flight::State, page: u8) -> Camera {
        let mut camera = self.camera(state, if page == 2 { 0 } else { 3 }, Default::default());
        camera.weather_slot = usize::from(page);
        camera.view_fraction = 1.;
        camera
    }

    pub fn camera(&self, state: &flight::State, view: u8, keys: BTreeSet<String>) -> Camera {
        let mut c = Camera::new();
        c.keys = keys;
        c.position = state.position;
        c.yaw = state.yaw as f32;
        c.pitch = state.pitch as f32;
        c.roll = -state.bank as f32;
        c.view_fraction = 1.;
        if let Some(pilot) = &state.escape {
            c.position = pilot.position;
            c.yaw = pilot.heading as f32;
            c.position[0] -= pilot.heading.sin() * 60.;
            c.position[2] -= pilot.heading.cos() * 60.;
            c.position[1] += 22.;
            c.pitch = -0.34;
            c.roll = 0.;
            return c;
        }
        if matches!(view, 3 | 4) {
            let body = crate::attitude::Basis::new(state.yaw, state.pitch, state.bank);
            crate::flight_views::turn(&mut c, body, view);
            // The rear view looks over the spine and tail from the pilot's seat.
            if view == 3 {
                c.position =
                    crate::mirrors::pilot_eye_of(Some(self.profile.id), state.position, body);
            }
        } else if view != 0 {
            c.view_fraction = 1.;
            let angle = state.yaw + if view == 2 { 0.8 } else { 0. };
            let dist = if view == 2 { 130. } else { 180. };
            c.position[0] -= angle.sin() * dist;
            c.position[2] -= angle.cos() * dist;
            c.position[1] += 60.;
            c.yaw = angle as f32;
            c.pitch = -0.3;
            c.roll = 0.;
        }
        c
    }
    pub fn vertices(
        &self,
        s: &flight::State,
        camera: &Camera,
        world: &Terrain,
        scenery: &Scenery,
    ) -> Vec<f32> {
        self.visual_vertices(s, camera, world, scenery, false)
    }
    /// Largest bounding-box dimension of the clean airframe in feet. The
    /// spotting aid uses it to judge how large the aircraft appears on screen.
    pub fn visual_extent(&self) -> f32 {
        let scale = self.rig.as_ref().map_or(1. / 3., |r| r.scale());
        self.poses.first().map_or(0., |shape| {
            extent(
                shape.faces.iter().flat_map(|f| f.positions.iter().copied()),
                scale,
            )
        })
    }
    /// How far above source hardpoint `hardpoint`'s position the clean
    /// model's underside is, feet: the lowest face straight above it (or up
    /// to 3 ft inboard of it), or `None` when nothing of the model is within
    /// 12 ft above it (a wingtip rail beside the wing).
    pub fn pylon_top(&self, hardpoint: usize) -> Option<f64> {
        let h = self.profile.hardpoints.get(hardpoint)?;
        // The record's shape units, scaled with the aircraft's shape (M2K-2).
        let axes = tore_formats::aircraft::scale::right_up_forward(self.profile.id);
        let [right, up, forward] = std::array::from_fn(|i| f64::from(h.position[i]) / 3. * axes[i]);
        Some(self.underside(right, forward, up, 6)? - up)
    }
    /// The height (feet up of the reference point) of the clean model's
    /// lowest face over the point `right`, `forward` that is at most 12 ft
    /// above `from`, looking straight up and, when nothing is there, up to
    /// `inboard_steps` half feet inboard (a pod under the gap between a body
    /// and a nacelle). The model is mirror symmetric, so a left-hand point is
    /// looked up on the right.
    pub fn underside(&self, right: f64, forward: f64, from: f64, inboard_steps: u8) -> Option<f64> {
        let right = right.abs();
        let key =
            [right, forward, from, f64::from(inboard_steps)].map(|v| (v * 100.).round() as i64);
        self.mounts.underside(key, || {
            let scale = f64::from(self.animation_scale());
            let shape = self.poses.first()?;
            (0..=inboard_steps).find_map(|step| {
                let inboard = f64::from(step) * 0.5;
                underside(shape, scale, right - inboard, forward, from).map(|h| from + h)
            })
        })
    }
    /// The clean model's surface with its swing wing turned `turn` radians
    /// ([`tore_sim::combat::swing::wing_turn`]), to the nearest quarter
    /// degree; `None` for any aircraft without a swing wing or a turn of
    /// zero. The surface a swivelling wing station meets, and what the stores
    /// preview measures clearances against.
    pub fn swept_surface(
        &self,
        turn: f64,
    ) -> Option<std::sync::Arc<tore_sim::combat::hardpoints::Underside>> {
        let quarters = (turn.to_degrees() * 4.).round() as i64;
        let id = self.profile.id.source();
        if quarters == 0
            || !matches!(
                id,
                tore_formats::aircraft::AircraftId::Tornado
                    | tore_formats::aircraft::AircraftId::F111
            )
        {
            return None;
        }
        let base = self.poses.first()?;
        let scale = f64::from(self.animation_scale());
        Some(self.mounts.swept(quarters, || {
            let angle = (quarters as f64 / 4.).to_radians();
            let shape = if id == tore_formats::aircraft::AircraftId::F111 {
                crate::f111_animation::swept_shape(base, angle)
            } else {
                crate::tornado_animation::swept_shape(base, angle)
            };
            tore_sim::combat::hardpoints::Underside::of(&shape, scale)
        }))
    }
    /// [`Self::underside`] with the swing wing turned `turn` radians.
    pub fn underside_at(
        &self,
        turn: f64,
        right: f64,
        forward: f64,
        from: f64,
        inboard_steps: u8,
    ) -> Option<f64> {
        let Some(swept) = self.swept_surface(turn) else {
            return self.underside(right, forward, from, inboard_steps);
        };
        let right = right.abs();
        let quarters = (turn.to_degrees() * 4.).round() as i64;
        let key =
            [right, forward, from, f64::from(inboard_steps)].map(|v| (v * 100.).round() as i64);
        // The turned model's lookups are kept apart from the spread model's.
        let key = [key[0], key[1], key[2], key[3] + 1000 * quarters];
        self.mounts.underside(key, || {
            (0..=inboard_steps).find_map(|step| {
                let inboard = f64::from(step) * 0.5;
                swept.over(right - inboard, forward, from)
            })
        })
    }
    /// The clean model's outermost edge inboard of a wingtip store at
    /// `right`, `up`, `forward` (feet), over `half_length` feet fore and aft
    /// of it: how far out it is and its lowest and highest point there, or
    /// `None` when nothing of the model is within 4 ft inboard.
    pub fn tip_edge(
        &self,
        right: f64,
        up: f64,
        forward: f64,
        half_length: f64,
    ) -> Option<[f64; 3]> {
        let right = right.abs();
        let key = [right, up, forward, half_length].map(|v| (v * 100.).round() as i64);
        self.mounts.tip_edge(key, || {
            let scale = f64::from(self.animation_scale());
            tip_edge(
                self.poses.first()?,
                scale,
                right,
                up,
                [forward - half_length, forward + half_length],
            )
        })
    }
    pub fn fragment_vertices(
        &self,
        s: &flight::State,
        camera: &Camera,
        world: &Terrain,
        scenery: &Scenery,
    ) -> Vec<f32> {
        self.visual_vertices(s, camera, world, scenery, true)
    }
    /// Clean source-space faces after the exact transforms used for drawing.
    /// Headless surface probes use this boundary before camera culling or shading.
    pub(crate) fn animation_faces(&self, state: &flight::State) -> Vec<tore_formats::shape::Face> {
        self.transformed_faces(self.animation_shape(state), state, false)
    }
    pub(crate) fn animation_scale(&self) -> f32 {
        self.rig.as_ref().map_or(1. / 3., |rig| rig.scale())
    }
    fn animation_shape(&self, state: &flight::State) -> &Shape {
        &self.poses[if self.profile.id.base() == tore_formats::aircraft::AircraftId::F18 {
            15
        } else if self.rig.is_some() {
            0
        } else {
            usize::from(state.gear > 0.)
        }]
    }
    fn transformed_faces(
        &self,
        shape: &Shape,
        s: &flight::State,
        damaged: bool,
    ) -> Vec<tore_formats::shape::Face> {
        let hornet_rig = self.profile.id.base() == tore_formats::aircraft::AircraftId::F18;
        shape
            .faces
            .iter()
            .flat_map(|f| {
                if damaged {
                    vec![f.clone()]
                } else if hornet_rig {
                    crate::aircraft_animation::rudder_faces(f, s)
                } else if let Some(rig) = &self.rig {
                    rig.faces(f, s)
                } else {
                    vec![f.clone()]
                }
            })
            .filter_map(|source| {
                if damaged {
                    Some(source)
                } else if hornet_rig {
                    crate::aircraft_animation::animate(&source, s)
                } else if let Some(rig) = &self.rig {
                    rig.animate(&source, s)
                } else {
                    crate::rafale_animation::animate(&source, s)
                }
            })
            .collect()
    }
    fn visual_vertices(
        &self,
        s: &flight::State,
        camera: &Camera,
        world: &Terrain,
        scenery: &Scenery,
        fragment: bool,
    ) -> Vec<f32> {
        if s.wreck_gone() {
            return Vec::new();
        }
        let mut result = Vec::new();
        let (sy, cy) = (s.yaw as f32).sin_cos();
        let (sp, cp) = (s.pitch as f32).sin_cos();
        let (sb, cb) = (s.bank as f32).sin_cos();
        let orient = |p: [f32; 3]| {
            let (x, y, z) = (p[0], p[1], p[2]);
            let (x, y) = (x * cb + y * sb, -x * sb + y * cb);
            let (y, z) = (y * cp + z * sp, -y * sp + z * cp);
            [x * cy + z * sy, y, -x * sy + z * cy]
        };
        let lighting = world.weather.sample(camera.position[1]).map(|layer| {
            let direction = crate::celestial::rotate(
                [0., 0., 1.],
                tore_sim::environment::light_angles(&layer, world.weather.seconds_of_day()),
            );
            direction.map(|v| (v * 32767.).round().clamp(-32767., 32767.) as i16)
        });
        let model_scale = self.animation_scale();
        let at = scenery.local(s.position);
        let hornet_rig = self.profile.id.base() == tore_formats::aircraft::AircraftId::F18;
        let damaged = if fragment {
            crate::damage_art::DamageArt::variant(self.profile.id, s.damage_variant)
        } else {
            crate::damage_art::DamageArt::body_variant(
                self.profile.id,
                s.damage_variant,
                s.damage_fraction,
            )
        };
        if fragment && damaged.is_none() {
            return result;
        }
        let shape = if let Some(index) = damaged {
            if fragment {
                &self.damage_art.fragments[index]
            } else {
                &self.damage_art.bodies[index]
            }
        } else {
            self.animation_shape(s)
        };
        let faces = self.transformed_faces(shape, s, damaged.is_some());
        // Positive when the stored normal faces the camera.
        let facing = |f: &tore_formats::shape::Face| {
            f.normal.map_or(1., |n| {
                let normal = orient(n);
                let p = f.positions[0];
                let p = orient([p[0] * model_scale, p[2] * model_scale, p[1] * model_scale]);
                (0..3)
                    .map(|i| normal[i] * ((camera.position[i] - s.position[i]) as f32 - p[i]))
                    .sum::<f32>()
            })
        };
        // Smooth mode submits complete geometry for camera-independent shadows,
        // hiding only the rear face of each double-sided panel. The MiG-21's
        // differently divided skins are the exception handled below.
        let hidden = if scenery.smooth_weather {
            crate::aircraft_animation::hidden_twins(&faces, facing)
        } else {
            vec![false; faces.len()]
        };
        for (f, hidden) in faces.into_iter().zip(hidden) {
            if hidden {
                continue;
            }
            // Temporarily keep surviving aircraft visually intact. Regional
            // damage still drives flight penalties and component failures.
            let surfaces = if fragment || s.damage_fraction < 1. {
                vec![f]
            } else {
                self.damage_art.surfaces(&f, &s.damage_regions, model_scale)
            };
            for f in surfaces {
                // The MiG-21's upper and lower wing skins are divided into
                // different polygons, so exact twin matching cannot pair them
                // and the underside would show through the top. Its stored
                // facing normals do oppose, so smooth mode culls by them too.
                if (!scenery.smooth_weather
                    || self.profile.id == tore_formats::aircraft::AircraftId::Mig21)
                    && facing(&f) <= 0.
                {
                    continue;
                }

                // Stepped compatibility uses the imported per-normal light remapping.
                // Smooth surfaces receive continuous GPU lighting instead.
                // Animated world normals and light angles use the host float rig;
                // the following Q15 dot, row selection and remap order are translated.
                let light_row = if !scenery.smooth_weather && f.subtype & 0x20 != 0 {
                    f.normal
                        .zip(lighting)
                        .zip(scenery.celestial.as_ref())
                        .map(|((normal, light), celestial)| {
                            let normal =
                                orient(normal).map(|v| v.round().clamp(-32767., 32767.) as i16);
                            let amount = tore_formats::weather::lighting::amount(normal, light);
                            let (bank, row) = world.weather.configuration().lighting().row(amount);
                            (celestial.light_rows[bank] + row + 1) as f32
                        })
                        .unwrap_or(0.)
                } else {
                    0.
                };
                let flame = damaged.is_none()
                    && if hornet_rig {
                        crate::aircraft_animation::part(f.address)
                            == crate::aircraft_animation::Part::Flame
                    } else if let Some(rig) = &self.rig {
                        rig.flame(f.address)
                    } else {
                        crate::rafale_animation::part(f.address)
                            == crate::rafale_animation::Part::Flame
                    };
                let engine_face = damaged.is_none()
                    && self.engine_material.is_some()
                    && crate::engine_material::nozzle(self.profile.id, f.address);
                let engine_group =
                    crate::engine_material::outlet_group(self.profile.id, &f.positions);
                let canopy = damaged.is_none() && {
                    use tore_formats::aircraft::AircraftId;
                    let source = self.profile.id.source();
                    matches!(source, AircraftId::F22 | AircraftId::F22n)
                        && crate::roster_animation::canopy(source, f.address)
                };
                for i in 1..f.positions.len() - 1 {
                    for j in [0, i, i + 1] {
                        let p = f.positions[j];
                        let scale = model_scale;
                        let (x, y, z) = (p[0] * scale, p[2] * scale, p[1] * scale);
                        let (x, y) = (x * cb + y * sb, -x * sb + y * cb);
                        let (y, z) = (y * cp + z * sp, -y * sp + z * cp);
                        let pos = [x * cy + z * sy, y, -x * sy + z * cy];
                        let uv = if engine_face {
                            let b = self.nozzle_bounds[engine_group];
                            [(p[0] - b[0]) / (b[1] - b[0]), (b[3] - p[2]) / (b[3] - b[2])]
                        } else if f.uv.is_empty() {
                            [0.; 2]
                        } else {
                            let region = self
                                .damage_art
                                .regions
                                .get(&f.texture)
                                .expect("reviewed aircraft texture");
                            [
                                (f.uv[j][0] + 0.5) / self.atlas.width as f32,
                                (region[2] as f32 + region[1] as f32 - 0.5 - f.uv[j][1])
                                    / self.atlas.height as f32,
                            ]
                        };
                        let cold_nozzle = damaged.is_none()
                            && !engine_face
                            && s.exhaust <= 0.
                            && if hornet_rig {
                                crate::aircraft_animation::part(f.address)
                                    == crate::aircraft_animation::Part::Nozzle
                            } else if let Some(rig) = &self.rig {
                                rig.cold_nozzle(f.address)
                            } else {
                                crate::rafale_animation::part(f.address)
                                    == crate::rafale_animation::Part::Nozzle
                            };
                        let color = if cold_nozzle {
                            [35, 36, 38]
                        } else {
                            self.palette[f.colors[j] as usize]
                        };
                        let textured = !f.uv.is_empty() && !cold_nozzle;
                        let layer = if flame && scenery.smooth_weather {
                            if textured { -7. } else { -6. }
                        } else if engine_face {
                            -3. - crate::engine_material::heat(s)
                        } else if canopy {
                            -5.
                        } else if textured {
                            if matches!(f.subtype, 0x4c | 0x5c | 0x6c | 0x7c) {
                                -2.
                            } else {
                                0.
                            }
                        } else {
                            -1.
                        };
                        result.extend_from_slice(&[
                            pos[0] + at[0],
                            pos[1] + at[1],
                            pos[2] + at[2],
                            uv[0],
                            uv[1],
                            layer,
                            color[0] as f32 / 255.,
                            color[1] as f32 / 255.,
                            color[2] as f32 / 255.,
                            // Preserve source indices for native weather remapping.
                            // The cold-nozzle material remains an authored exception.
                            if cold_nozzle || engine_face {
                                -1.
                            } else {
                                f.colors[j] as f32 + 256. * f.fog as u8 as f32 + 1024. * light_row
                            },
                        ]);
                    }
                }
            }
        }
        result
    }
}

/// The B-1B's four engine contrails (B1B-3, 2026-11-15, **fitted**), in feet
/// as (lateral, up, aft), left outer to right outer: the centres of the four
/// nozzle exit discs of `B1.SH` at y -17 (x -8, -5, 5, 8, z -2.5), two a
/// nacelle, 2 ft behind the exit plane as the reviewed aircraft's. The
/// engine-art mapping is not used: it holds two outlets, the B-1B has four, so
/// the discs keep the retail nozzle look and the generic fallback (which would
/// spread four outlets over 0.15 of the span) is replaced by these.
fn b1b_contrail_offsets(neutral: &Shape, scale: f64) -> Vec<[f64; 3]> {
    crate::b1b_animation::NOZZLE
        .iter()
        .map(|&address| {
            let face = neutral
                .faces
                .iter()
                .find(|f| f.address == address)
                .expect("B1.SH nozzle disc");
            let n = face.positions.len() as f64;
            let centre: [f64; 3] = std::array::from_fn(|k| {
                face.positions.iter().map(|p| f64::from(p[k])).sum::<f64>() / n
            });
            [centre[0] * scale, centre[2] * scale, centre[1] * scale - 2.]
        })
        .collect()
}

/// The B-52H's eight engine contrails (B52-8, 2026-11-15, **fitted**), in
/// feet as (lateral, up, aft): two a pod, four pods. The bounds-based
/// fallback below spreads eight outlets to plus and minus 1.05 half-spans,
/// past the wing tips. Measured from the drawn pods in `B52.SH` at its
/// 2/3 ft a unit: the inner pods' centre lines sit 52.5 units (35.0 ft) out
/// and the outer pods' 87.4 units (58.2 ft); each pod's aft face is 11 units
/// (7.3 ft) wide, so its two engines sit a quarter of that either side of the
/// centre line (1.8 ft); the aft faces are at y 18 units (12.0 ft) inner and
/// -8 units (-5.3 ft) outer, so a contrail starts 2 ft behind them, as the
/// reviewed aircraft's do; heights are the aft faces' middles (-0.7 ft inner,
/// -1.7 ft outer). The real pods are about 35 ft and 58 ft out (B52-3).
fn b52_contrail_offsets() -> Vec<[f64; 3]> {
    const PODS: [(f64, f64, f64); 2] = [(35.0, -0.7, 10.0), (58.2, -1.7, -7.3)];
    const HALF_SPACING: f64 = 1.8;
    let mut offsets = Vec::with_capacity(8);
    for side in [-1., 1.] {
        for (out, up, aft) in PODS {
            for engine in [-1., 1.] {
                offsets.push([side * out + engine * HALF_SPACING, up, aft]);
            }
        }
    }
    offsets
}

/// Fitted attachment behind reviewed nozzle bounds, with a bounds-based
/// fallback for aircraft whose outlet faces have not been reviewed.
fn contrail_offsets(
    id: tore_formats::aircraft::AircraftId,
    neutral: &Shape,
    rig: Option<&crate::additional_animation::Rig>,
    count: usize,
) -> Vec<[f64; 3]> {
    if id.source() == tore_formats::aircraft::AircraftId::B52 && count == 8 {
        return b52_contrail_offsets();
    }
    let scale = f64::from(rig.map_or(1. / 3., |r| r.scale()));
    if id == tore_formats::aircraft::AircraftId::B1b && count == 4 {
        return b1b_contrail_offsets(neutral, scale);
    }
    (0..count)
        .map(|group| {
            let positions: Vec<_> = neutral
                .faces
                .iter()
                .filter(|f| {
                    crate::engine_material::nozzle(id, f.address)
                        && crate::engine_material::outlet_group(id, &f.positions) == group
                })
                .flat_map(|f| f.positions.iter())
                .collect();
            if !positions.is_empty() {
                let min: [f64; 3] = std::array::from_fn(|i| {
                    positions
                        .iter()
                        .map(|p| f64::from(p[i]))
                        .fold(f64::INFINITY, f64::min)
                });
                let max: [f64; 3] = std::array::from_fn(|i| {
                    positions
                        .iter()
                        .map(|p| f64::from(p[i]))
                        .fold(f64::NEG_INFINITY, f64::max)
                });
                [
                    (min[0] + max[0]) * 0.5 * scale,
                    (min[2] + max[2]) * 0.5 * scale,
                    min[1] * scale - 2.,
                ]
            } else {
                let positions = neutral.faces.iter().flat_map(|f| &f.positions);
                let mut aft = 0_f64;
                let mut span = 0_f64;
                for p in positions {
                    aft = aft.min(f64::from(p[1]) * scale);
                    span = span.max(f64::from(p[0]).abs() * scale);
                }
                let lateral = if count == 1 {
                    0.
                } else {
                    span * 0.15 * (2. * group as f64 - (count - 1) as f64)
                };
                [lateral, 0., aft - 2.]
            }
        })
        .collect()
}

/// Source-space X and Z bounds of each engine outlet's nozzle faces, which
/// the engine material spans.
fn nozzle_bounds(id: tore_formats::aircraft::AircraftId, shape: &Shape) -> [[f32; 4]; 2] {
    let mut bounds = [[
        f32::INFINITY,
        f32::NEG_INFINITY,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ]; 2];
    for face in &shape.faces {
        if crate::engine_material::nozzle(id, face.address) {
            let group = crate::engine_material::outlet_group(id, &face.positions);
            for p in &face.positions {
                let b = &mut bounds[group];
                b[0] = b[0].min(p[0]);
                b[1] = b[1].max(p[0]);
                b[2] = b[2].min(p[2]);
                b[3] = b[3].max(p[2]);
            }
        }
    }
    bounds
}

#[cfg(test)]
impl Airframe {
    /// A drawable airframe built from synthetic geometry, so drawing tests run
    /// without retail media. The flight model is the synthetic F/A-18D one;
    /// `id` selects the drawing rules (rig, damage variants, engine outlets).
    pub(crate) fn synthetic(
        id: tore_formats::aircraft::AircraftId,
        poses: Vec<Shape>,
        rig: Option<crate::additional_animation::Rig>,
        damage_art: crate::damage_art::DamageArt,
        engine_material: Option<crate::engine_material::Image>,
    ) -> Self {
        let pic = |size: usize| Pic {
            width: size,
            height: size,
            pixels: (0..size * size).map(|i| (i % 251) as u8).collect(),
            mask: vec![true; size * size],
            palette: Vec::new(),
            glyphs: Vec::new(),
        };
        let font = || Font {
            height: 1,
            glyphs: Vec::new(),
        };
        let engines = match id {
            tore_formats::aircraft::AircraftId::A4E
            | tore_formats::aircraft::AircraftId::X31
            | tore_formats::aircraft::AircraftId::Mig21
            | tore_formats::aircraft::AircraftId::Mig23 => 1,
            _ => 2,
        };
        let contrail_offsets = contrail_offsets(id, &poses[0], rig.as_ref(), engines);
        Self {
            mounts: Default::default(),
            kind: Arc::new(AircraftType::synthetic(id, contrail_offsets)),
            nozzle_bounds: nozzle_bounds(id, &poses[0]),
            engine_material,
            rig,
            streamer: None,
            atlas: pic(16),
            damage_art,
            palette: std::array::from_fn(|i| [i as u8, 255 - i as u8, (i * 37 % 256) as u8]),
            cockpit_pic: pic(1),
            panel: pic(1),
            sprites: BTreeMap::new(),
            font: font(),
            hud_font: font(),
            hud: tore_formats::hud::Hud {
                primary_color: 0,
                panel: None,
                title_color: 0,
                button_color: 0,
                press_color: 0,
            },
            flight_menu: Vec::new(),
            poses,
        }
    }
}

/// Largest axis-aligned dimension of a point cloud, scaled.
fn extent(points: impl Iterator<Item = [f32; 3]>, scale: f32) -> f32 {
    let mut low = [f32::INFINITY; 3];
    let mut high = [f32::NEG_INFINITY; 3];
    for p in points {
        for i in 0..3 {
            low[i] = low[i].min(p[i]);
            high[i] = high[i].max(p[i]);
        }
    }
    (0..3)
        .map(|i| high[i] - low[i])
        .filter(|d| d.is_finite())
        .fold(0., f32::max)
        * scale
}

fn streamer_world_points(
    def: &tore_formats::shape::StreamerDef,
    position: [f64; 3],
    attitude: [f64; 3],
    axes: [f64; 3],
) -> Option<[[f64; 3]; 2]> {
    let basis = tore_sim::attitude::Basis::new(attitude[0], attitude[1], attitude[2]);
    let mut points = [[0.; 3]; 2];
    for (side, out) in points.iter_mut().enumerate() {
        // Non-swing-wing aircraft use the source CE neutral hinge.
        let p = def.attachment(side, 0).ok()?;
        // `axes` is the aircraft's per-axis shape scale in right, up,
        // forward order (all 1 but the Mirage 2000's).
        let (x, up, forward) = (
            p[0] / 3. * axes[0],
            p[1] / 3. * axes[1],
            p[2] / 3. * axes[2],
        );
        *out = std::array::from_fn(|k| {
            position[k] + basis.right[k] * x + basis.up[k] * up + basis.forward[k] * forward
        });
    }
    Some(points)
}

/// The height above `from` (feet up) of the lowest face of `shape` straight
/// above the point `right` and `forward` feet from the reference point, up
/// to 12 ft above it ([`tore_sim::combat::hardpoints::Underside`], the same
/// surface the simulation hangs stores from).
fn underside(shape: &Shape, scale: f64, right: f64, forward: f64, from: f64) -> Option<f64> {
    tore_sim::combat::hardpoints::Underside::of(shape, scale)
        .over(right, forward, from)
        .map(|h| h - from)
}

/// The outermost point of `shape` (scaled to feet by `scale`) beside a
/// store ([`tore_sim::combat::hardpoints::Underside::tip_edge`], the same
/// edge the simulation sits wingtip stores on).
fn tip_edge(shape: &Shape, scale: f64, right: f64, up: f64, forward: [f64; 2]) -> Option<[f64; 3]> {
    tore_sim::combat::hardpoints::Underside::of(shape, scale).tip_edge(right, up, forward)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extent_is_the_largest_scaled_dimension() {
        let points = [[-60., 0., 10.], [60., 5., -150.], [0., -3., 18.]];
        assert_eq!(extent(points.into_iter(), 1. / 3.), 56.);
        assert_eq!(extent(std::iter::empty(), 1. / 3.), 0.);
    }
    #[test]
    fn ce_uses_up_then_forward_and_follows_body_axes() {
        let def = tore_formats::shape::StreamerDef {
            pivot: [0; 3],
            hinge_scale: 0,
            points: [[12 * 256, 6 * 256, -15 * 256]; 2],
        };
        let q = std::f64::consts::FRAC_PI_2;
        for (attitude, expected) in [
            ([0.; 3], [4., 2., -5.]),
            ([q, 0., 0.], [-5., 2., -4.]),
            ([0., q, 0.], [4., -5., -2.]),
            ([0., 0., q], [2., -4., -5.]),
        ] {
            let actual = streamer_world_points(&def, [100.; 3], attitude, [1.; 3]).unwrap()[1];
            for i in 0..3 {
                assert!((actual[i] - 100. - expected[i]).abs() < 1e-10);
            }
        }
        assert_eq!(
            streamer_world_points(&def, [0.; 3], [0.; 3], [1.; 3]).unwrap()[0],
            [-4., 2., -5.]
        );
        // The Mirage 2000's per-axis scale moves the attachment with its wing.
        assert_eq!(
            streamer_world_points(&def, [0.; 3], [0.; 3], [2., 3., 4.]).unwrap()[1],
            [8., 6., -20.]
        );
    }
    /// The Gripen has one engine (one RM12) and one exit disc made of two
    /// faces (the octagon `0x49a6` and the hexagon `0x49d5` at y -61): one
    /// trail on the centreline of the disc, 2 ft behind its exit plane (GRI-4).
    #[test]
    fn the_b52_draws_eight_contrails_two_behind_each_pod_inside_the_wing_tips() {
        let offsets = b52_contrail_offsets();
        assert_eq!(offsets.len(), 8);
        // The wing tip is 92.7 ft out (185.3 ft span, B52-2).
        assert!(offsets.iter().all(|o| o[0].abs() < 92.7));
        for side in [-1., 1.] {
            let mut out: Vec<f64> = offsets
                .iter()
                .filter(|o| o[0] * side > 0.)
                .map(|o| (o[0] * side).round())
                .collect();
            out.sort_by(f64::total_cmp);
            // Two engines each at the inner pod (about 35 ft) and the outer (about 58 ft).
            assert_eq!(out, [33., 37., 56., 60.]);
        }
    }
    #[test]
    fn the_gripen_draws_one_contrail_behind_its_one_two_face_nozzle() {
        use tore_formats::aircraft::AircraftId;
        let id = AircraftId::Gripen;
        assert_eq!(crate::engine_material::outlet_count(id), 1);
        let face = |address: usize, points: &[[f32; 3]]| tore_formats::shape::Face {
            address,
            colors: vec![31; points.len()],
            uv: vec![],
            positions: points.to_vec(),
            texture: "SYNTHETIC".into(),
            subtype: 0x64,
            normal: None,
            fog: tore_formats::shape::FogMode::Enabled,
        };
        let octagon = [
            [-1., -61., 1.],
            [1., -61., 1.],
            [2., -61., 1.],
            [3., -61., -1.],
            [3., -61., -3.],
            [-2., -61., -3.],
            [-2., -61., -1.],
            [-2., -61., 1.],
        ];
        let hexagon = [
            [-2., -61., -3.],
            [3., -61., -3.],
            [2., -61., -4.],
            [1., -61., -4.],
            [-1., -61., -4.],
            [-2., -61., -4.],
        ];
        let neutral = Shape {
            lines: vec![],
            faces: vec![
                face(0x49a6, &octagon),
                face(0x49d5, &hexagon),
                face(0x1c64, &[[-3., 26., -6.], [0., 14., -6.], [2., 26., -6.]]),
            ],
            billboards: vec![],
            state_words: Default::default(),
        };
        let offsets = contrail_offsets(id, &neutral, None, 1);
        assert_eq!(offsets.len(), 1);
        let want = [0.5 / 3., -1.5 / 3., -61. / 3. - 2.];
        for k in 0..3 {
            assert!((offsets[0][k] - want[k]).abs() < 1e-6, "axis {k}");
        }
        assert_eq!(nozzle_bounds(id, &neutral)[0], [-2., 3., -4., 1.]);
    }
    /// The Mirage 2000 has one engine and one nozzle disc (face 0x3794, the
    /// hexagon at y -44): one trail on the centreline, at the scaled disc
    /// centre, 2 ft behind its exit plane (M2K-4).
    #[test]
    fn the_mirage_2000_draws_one_contrail_on_the_centreline_behind_its_one_nozzle() {
        use tore_formats::aircraft::{AircraftId, scale::scale_point};
        let id = AircraftId::M2000;
        assert_eq!(crate::engine_material::outlet_count(id), 1);
        let hexagon = [
            [0., -44., 2.],
            [2., -44., 0.],
            [2., -44., -3.],
            [0., -44., -4.],
            [-2., -44., -3.],
            [-2., -44., 0.],
        ];
        let face = |address: usize, points: &[[f32; 3]]| tore_formats::shape::Face {
            address,
            colors: vec![31; points.len()],
            uv: vec![],
            positions: points.iter().map(|&p| scale_point(id, p)).collect(),
            texture: "SYNTHETIC".into(),
            subtype: 0x64,
            normal: None,
            fog: tore_formats::shape::FogMode::Enabled,
        };
        let neutral = Shape {
            lines: vec![],
            faces: vec![
                face(0x3794, &hexagon),
                // Another face farther forward, to show only the nozzle disc
                // places the trail.
                face(0x1c64, &[[-3., 26., -6.], [0., 14., -6.], [2., 26., -6.]]),
            ],
            billboards: vec![],
            state_words: Default::default(),
        };
        let offsets = contrail_offsets(id, &neutral, None, 1);
        assert_eq!(offsets.len(), 1);
        let centre = scale_point(id, [0., -44., -1.]);
        let want = [
            0.,
            f64::from(centre[2]) / 3.,
            f64::from(centre[1]) / 3. - 2.,
        ];
        assert_eq!(offsets[0][0], 0.);
        for k in 0..3 {
            assert!((offsets[0][k] - want[k]).abs() < 1e-6, "axis {k}");
        }
        // The bounds the engine material spans are the disc's own x and z.
        let bounds = nozzle_bounds(id, &neutral);
        assert_eq!(
            bounds[0],
            [-2. * 1.3616, 2. * 1.3616, -4. * 1.5053, 2. * 1.5053]
        );
    }
    /// The F-15E has two engines and four nozzle faces at y -61 (an octagon with
    /// a top cap per side): two trails, one behind each nozzle's centre, 2 ft
    /// behind the exit plane (F15E-4).
    #[test]
    fn the_f15e_draws_two_contrails_one_behind_each_nozzle() {
        use tore_formats::aircraft::{AircraftId, scale::scale_point};
        let id = AircraftId::F15E;
        assert_eq!(crate::engine_material::outlet_count(id), 2);
        let face = |address: usize, points: &[[f32; 3]]| tore_formats::shape::Face {
            address,
            colors: vec![31; points.len()],
            uv: vec![],
            positions: points.iter().map(|&p| scale_point(id, p)).collect(),
            texture: "SYNTHETIC".into(),
            subtype: 0x64,
            normal: None,
            fog: tore_formats::shape::FogMode::Enabled,
        };
        let neutral = Shape {
            lines: vec![],
            faces: vec![
                face(
                    0x3d2e,
                    &[
                        [10., -61., -7.],
                        [7., -61., -7.],
                        [5., -61., -5.],
                        [4., -61., -1.],
                        [5., -61., 2.],
                        [12., -61., 2.],
                        [13., -61., -1.],
                        [12., -61., -5.],
                    ],
                ),
                face(0x3d94, &[[12., -61., 2.], [5., -61., 2.], [8., -61., 4.]]),
                face(
                    0x3d55,
                    &[
                        [-4., -61., -1.],
                        [-5., -61., -5.],
                        [-12., -61., -5.],
                        [-13., -61., -1.],
                        [-12., -61., 2.],
                        [-9., -61., 4.],
                        [-5., -61., 2.],
                    ],
                ),
                face(
                    0x3d79,
                    &[
                        [-7., -61., -7.],
                        [-10., -61., -7.],
                        [-12., -61., -5.],
                        [-5., -61., -5.],
                    ],
                ),
                // A face farther forward: only the nozzle faces place a trail.
                face(0x1c64, &[[-3., 26., -6.], [0., 14., -6.], [2., 26., -6.]]),
            ],
            billboards: vec![],
            state_words: Default::default(),
        };
        let offsets = contrail_offsets(id, &neutral, None, 2);
        assert_eq!(offsets.len(), 2);
        // Group 0 is the left nozzle (x -13 to -4), group 1 the right (4 to 13);
        // both span z -7 to 4 and their exit plane is y -61.
        for (group, x) in [(0usize, -8.5f32), (1, 8.5)] {
            let centre = scale_point(id, [x, -61., -1.5]);
            let want = [
                f64::from(centre[0]) / 3.,
                f64::from(centre[2]) / 3.,
                f64::from(centre[1]) / 3. - 2.,
            ];
            for k in 0..3 {
                assert!(
                    (offsets[group][k] - want[k]).abs() < 1e-6,
                    "{group} axis {k}"
                );
            }
        }
        // The two trails are mirror images across the centreline.
        assert!((offsets[0][0] + offsets[1][0]).abs() < 1e-9);
        // The bounds the engine material spans are each nozzle's own x and z.
        let bounds = nozzle_bounds(id, &neutral);
        assert_eq!(bounds[0], [-13., -4., -7., 4.]);
        assert_eq!(bounds[1], [4., 13., -7., 4.]);
    }

    /// The F-5E has two engines and two nozzle octagons at y -48: two trails,
    /// one behind each nozzle's centre, 2 ft behind its exit plane (F5E-4).
    #[test]
    fn the_f5e_draws_two_contrails_one_behind_each_nozzle() {
        use tore_formats::aircraft::{AircraftId, scale::scale_point};
        let id = AircraftId::F5E;
        assert_eq!(crate::engine_material::outlet_count(id), 2);
        let face = |address: usize, points: &[[f32; 3]]| tore_formats::shape::Face {
            address,
            colors: vec![31; points.len()],
            uv: vec![],
            positions: points.iter().map(|&p| scale_point(id, p)).collect(),
            texture: "SYNTHETIC".into(),
            subtype: 0x6c,
            normal: None,
            fog: tore_formats::shape::FogMode::Enabled,
        };
        let left = [
            [-2., -48., -3.],
            [-4., -48., -3.],
            [-5., -48., -1.],
            [-5., -48., 0.],
            [-4., -48., 1.],
            [-2., -48., 1.],
            [-1., -48., 0.],
            [-1., -48., -1.],
        ];
        let right = [
            [4., -48., -3.],
            [2., -48., -3.],
            [1., -48., -1.],
            [1., -48., 0.],
            [2., -48., 1.],
            [4., -48., 1.],
            [5., -48., 0.],
            [5., -48., -1.],
        ];
        let neutral = Shape {
            lines: vec![],
            faces: vec![
                face(0x42a6, &left),
                face(0x4454, &right),
                // A face farther forward: only the nozzle faces place a trail.
                face(0x1c64, &[[-3., 26., -6.], [0., 14., -6.], [2., 26., -6.]]),
            ],
            billboards: vec![],
            state_words: Default::default(),
        };
        let offsets = contrail_offsets(id, &neutral, None, 2);
        assert_eq!(offsets.len(), 2);
        // Group 0 is the left nozzle (x -5 to -1), group 1 the right (1 to 5);
        // both span z -3 to 1 and their exit plane is y -48.
        for (group, x) in [(0usize, -3f32), (1, 3.)] {
            let centre = scale_point(id, [x, -48., -1.]);
            let want = [
                f64::from(centre[0]) / 3.,
                f64::from(centre[2]) / 3.,
                f64::from(centre[1]) / 3. - 2.,
            ];
            for k in 0..3 {
                assert!(
                    (offsets[group][k] - want[k]).abs() < 1e-6,
                    "{group} axis {k}"
                );
            }
        }
        // The two trails are mirror images across the centreline.
        assert!((offsets[0][0] + offsets[1][0]).abs() < 1e-9);
        // The bounds the engine material spans are each nozzle's own x and z.
        let bounds = nozzle_bounds(id, &neutral);
        assert_eq!(bounds[0], [-5., -1., -3., 1.]);
        assert_eq!(bounds[1], [1., 5., -3., 1.]);
    }

    /// The Mirage F1 has one engine and one nozzle disc (two half discs at y
    /// -42 either side of x = 0, faces 0x2e92 and 0x2eb3): one trail on the
    /// centreline at the scaled disc centre, 2 ft behind its exit plane, and
    /// one glow whose bounds span both halves (MF1-4).
    #[test]
    fn the_mirage_f1_draws_one_contrail_on_the_centreline_behind_its_one_nozzle() {
        use tore_formats::aircraft::{AircraftId, scale::scale_point};
        let id = AircraftId::Mf1;
        assert_eq!(crate::engine_material::outlet_count(id), 1);
        let right = [
            [4., -42., 0.],
            [4., -42., -3.],
            [3., -42., -5.],
            [0., -42., -6.],
            [0., -42., 3.],
            [3., -42., 2.],
        ];
        let left = [
            [-4., -42., -3.],
            [-4., -42., 0.],
            [-3., -42., 2.],
            [0., -42., 3.],
            [0., -42., -6.],
            [-3., -42., -5.],
        ];
        let face = |address: usize, points: &[[f32; 3]]| tore_formats::shape::Face {
            address,
            colors: vec![31; points.len()],
            uv: vec![],
            positions: points.iter().map(|&p| scale_point(id, p)).collect(),
            texture: "SYNTHETIC".into(),
            subtype: 0x64,
            normal: None,
            fog: tore_formats::shape::FogMode::Enabled,
        };
        let neutral = Shape {
            lines: vec![],
            faces: vec![
                face(0x2e92, &right),
                face(0x2eb3, &left),
                // The barrel plate forward of the disc is not the disc.
                face(
                    0x1ed6,
                    &[
                        [3., -39., 2.],
                        [3., -42., 2.],
                        [0., -42., 3.],
                        [0., -39., 3.],
                    ],
                ),
            ],
            billboards: vec![],
            state_words: Default::default(),
        };
        assert!(crate::engine_material::nozzle(id, 0x2e92));
        assert!(crate::engine_material::nozzle(id, 0x2eb3));
        assert!(!crate::engine_material::nozzle(id, 0x1ed6));
        let offsets = contrail_offsets(id, &neutral, None, 1);
        assert_eq!(offsets.len(), 1);
        let centre = scale_point(id, [0., -42., -1.5]);
        let want = [
            0.,
            f64::from(centre[2]) / 3.,
            f64::from(centre[1]) / 3. - 2.,
        ];
        for k in 0..3 {
            assert!((offsets[0][k] - want[k]).abs() < 1e-6, "axis {k}");
        }
        // The material spans both halves: the disc's own x and z.
        let bounds = nozzle_bounds(id, &neutral);
        assert_eq!(
            bounds[0],
            [
                scale_point(id, [-4., 0., 0.])[0],
                scale_point(id, [4., 0., 0.])[0],
                scale_point(id, [0., 0., -6.])[2],
                scale_point(id, [0., 0., 3.])[2]
            ]
        );
    }

    /// The Tornado has two engines and two nozzle exit octagons at y -24 (faces
    /// 0x3e90 left and 0x3eb7 right): two trails, one behind each octagon's
    /// centre, 2 ft behind the exit plane (TOR-4). This test passes no rig, so
    /// the offsets use the 1/3 ft default; the loaded Tornado rig multiplies the
    /// shape units by its 2/3 ft header scale instead (`Rig::scale`).
    #[test]
    fn the_tornado_draws_two_contrails_one_behind_each_nozzle() {
        use tore_formats::aircraft::AircraftId;
        let id = AircraftId::Tornado;
        assert_eq!(crate::engine_material::outlet_count(id), 2);
        let face = |address: usize, points: &[[f32; 3]]| tore_formats::shape::Face {
            address,
            colors: vec![31; points.len()],
            uv: vec![],
            positions: points.to_vec(),
            texture: "SYNTHETIC".into(),
            subtype: 0x64,
            normal: None,
            fog: tore_formats::shape::FogMode::Enabled,
        };
        let octagon = |side: f32| {
            [
                [3., 1.],
                [4., 1.],
                [5., -1.],
                [5., -2.],
                [4., -3.],
                [3., -3.],
                [2., -2.],
                [2., -1.],
            ]
            .map(|[x, z]| [side * x, -24., z])
        };
        let neutral = Shape {
            lines: vec![],
            faces: vec![
                face(0x3eb7, &octagon(1.)),
                face(0x3e90, &octagon(-1.)),
                // A face farther forward: only the nozzle faces place a trail.
                face(0x1c64, &[[-3., 26., -6.], [0., 14., -6.], [2., 26., -6.]]),
            ],
            billboards: vec![],
            state_words: Default::default(),
        };
        let offsets = contrail_offsets(id, &neutral, None, 2);
        assert_eq!(offsets.len(), 2);
        // Group 0 is the left nozzle (x -5 to -2), group 1 the right (2 to 5);
        // both span z -3 to 1 and their exit plane is y -24.
        for (group, x) in [(0usize, -3.5f64), (1, 3.5)] {
            let want = [x / 3., -1. / 3., -24. / 3. - 2.];
            for k in 0..3 {
                assert!(
                    (offsets[group][k] - want[k]).abs() < 1e-6,
                    "{group} axis {k}"
                );
            }
        }
        assert!((offsets[0][0] + offsets[1][0]).abs() < 1e-9);
        let bounds = nozzle_bounds(id, &neutral);
        assert_eq!(bounds[0], [-5., -2., -3., 1.]);
        assert_eq!(bounds[1], [2., 5., -3., 1.]);
    }
}
