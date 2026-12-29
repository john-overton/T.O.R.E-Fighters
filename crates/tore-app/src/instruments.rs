//! Small independent raster instruments. Layout fitted to supplied retail captures;
//! data is live, unsupported native sensors/camera modes are explicit.
mod aim_marks;
mod envelope;
pub mod front_view;
mod page_key;
pub use page_key::PageKey;
pub mod gunsight;
pub mod targeting;
use crate::{aircraft::Airframe, flight::State, menu::Sprite, scope};
use tore_formats::text::GlyphCodes;
use tore_formats::{Pic, font::Font};
/// Window raster size: the 81x80 frame picture at double size. See
/// docs/spec/instrument-bezel.md.
pub const WIDTH: usize = 162;
pub const HEIGHT: usize = 160;
/// The page screen inside the window: x, y, width, height. Page content is
/// drawn in screen coordinates, with (0, 0) at this rectangle's top-left.
pub const SCREEN: (i32, i32, i32, i32) = (12, 20, 138, 114);
/// Scope channels the M key cycles: radar, infrared and the HARM page.
pub const CHANNELS: usize = 3;
/// Left edges of the four button click areas, which share one top edge and size.
const BUTTON_X: [i32; 4] = [18, 48, 78, 108];
const BUTTON_Y: i32 = 134;
const BUTTON_SIZE: (i32, i32) = (30, 26);
/// Titles wider than this are shortened and end in "...".
const TITLE_MAX_WIDTH: i32 = 98;
const GREEN: [u8; 4] = [132, 193, 126, 255];
/// Screen background of the green-on-black pages: a faint green, so they read
/// as small CRTs. Opinionated, requested by John on 2026-09-23. Retail screen
/// pixels measure black; see docs/spec/instrument-bezel.md.
const CRT_SCREEN: [u8; 4] = [4, 18, 6, 255];
const DIM: [u8; 4] = [48, 83, 44, 255];
const BRIGHT: [u8; 4] = [206, 240, 200, 255];
/// Remote link tracks: a peach, as retail drew contacts a sentry aircraft
/// gave the player. Fitted; no retail value is recorded.
const PEACH: [u8; 4] = [236, 172, 132, 255];
pub struct Raster {
    pub pixels: Vec<u8>,
    /// Window position of drawing coordinate (0, 0).
    origin: (i32, i32),
}
impl Raster {
    /// A window raster drawn in window coordinates.
    pub fn new() -> Self {
        Self {
            pixels: vec![0; WIDTH * HEIGHT * 4],
            origin: (0, 0),
        }
    }
    /// A window raster drawn in screen coordinates.
    #[cfg(test)]
    fn screen() -> Self {
        Self {
            origin: (SCREEN.0, SCREEN.1),
            ..Self::new()
        }
    }
    /// The pixel at a drawing coordinate.
    #[cfg(test)]
    fn at(&self, x: i32, y: i32) -> [u8; 4] {
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        let i = (y as usize * WIDTH + x as usize) * 4;
        self.pixels[i..i + 4].try_into().unwrap()
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 4]) {
        let (x, y) = (x + self.origin.0, y + self.origin.1);
        for yy in y.max(0)..(y + h).min(HEIGHT as i32) {
            for xx in x.max(0)..(x + w).min(WIDTH as i32) {
                let i = (yy as usize * WIDTH + xx as usize) * 4;
                self.pixels[i..i + 4].copy_from_slice(&c);
            }
        }
    }
    fn line(&mut self, a: (i32, i32), b: (i32, i32), c: [u8; 4]) {
        let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
        for i in 0..=n {
            self.rect(
                a.0 + (b.0 - a.0) * i / n,
                a.1 + (b.1 - a.1) * i / n,
                1,
                1,
                c,
            );
        }
    }
    fn text(&mut self, font: &Font, s: &str, mut x: i32, y: i32, c: [u8; 4]) {
        for ch in s.glyph_codes() {
            let g = &font.glyphs[ch as usize];
            for &(xx, yy) in &g.pixels {
                self.rect(x + xx as i32, y + yy as i32, 1, 1, c);
            }
            x += g.advance as i32;
        }
    }
    fn circle(&mut self, cx: i32, cy: i32, r: f64, c: [u8; 4]) {
        for i in 0..360 {
            let t = i as f64 * std::f64::consts::TAU / 360.;
            self.rect(
                cx + (t.cos() * r).round() as i32,
                cy + (t.sin() * r).round() as i32,
                1,
                1,
                c,
            );
        }
    }
    fn sprite(&mut self, s: &Sprite, x: i32, y: i32, w: i32, h: i32) {
        for yy in 0..h {
            for xx in 0..w {
                let i = (yy as usize * s.height / h as usize * s.width
                    + xx as usize * s.width / w as usize)
                    * 4;
                if s.rgba[i + 3] > 0 {
                    self.rect(x + xx, y + yy, 1, 1, s.rgba[i..i + 4].try_into().unwrap());
                }
            }
        }
    }
    /// Paints the frame picture at double size over the whole window, coloured
    /// through the live cockpit palette like the cockpit art around it.
    fn frame(&mut self, panel: &Pic, palette: &[[u8; 3]; 256]) {
        for y in 0..HEIGHT.min(panel.height * 2) {
            for x in 0..WIDTH.min(panel.width * 2) {
                let source = y / 2 * panel.width + x / 2;
                if !panel.mask[source] {
                    continue;
                }
                let [r, g, b] = palette[usize::from(panel.pixels[source])];
                let i = (y * WIDTH + x) * 4;
                self.pixels[i..i + 4].copy_from_slice(&[r, g, b, 255]);
            }
        }
    }
    /// Window label text centred on `centre`: one blank pixel between glyphs.
    fn label(&mut self, font: &Font, s: &str, centre: i32, top: i32, c: [u8; 4]) {
        let mut x = centre - (label_width(font, s) - 1).max(0) / 2;
        for ch in s.glyph_codes() {
            let g = &font.glyphs[ch as usize];
            for &(xx, yy) in &g.pixels {
                self.rect(x + xx as i32, top + yy as i32, 1, 1, c);
            }
            x += g.advance as i32 + 1;
        }
    }
}
/// Envelope and the picture pages keep black; the green-symbology pages,
/// including their failed and switched-off states, get the CRT tint.
fn screen_background(id: u8) -> [u8; 4] {
    match id {
        1..=4 => [0, 0, 0, 255],
        _ => CRT_SCREEN,
    }
}
/// Width of a window label: each glyph's advance plus one, less the last gap.
fn label_width(font: &Font, s: &str) -> i32 {
    s.glyph_codes()
        .map(|ch| font.glyphs[ch as usize].advance as i32 + 1)
        .sum::<i32>()
        .saturating_sub(1)
        .max(0)
}
/// The title as shown: shortened with "..." until it fits the title bar.
fn fit_title(font: &Font, title: &str) -> String {
    if label_width(font, title) <= TITLE_MAX_WIDTH {
        return title.into();
    }
    let mut kept = title.to_string();
    while !kept.is_empty() && label_width(font, &format!("{kept}...")) > TITLE_MAX_WIDTH {
        kept.pop();
    }
    format!("{kept}...")
}
/// The button under a window raster point, if any.
fn button_at(x: f64, y: f64) -> Option<usize> {
    let top = f64::from(BUTTON_Y);
    if !(top..top + f64::from(BUTTON_SIZE.1)).contains(&y) {
        return None;
    }
    BUTTON_X.iter().position(|&left| {
        let left = f64::from(left);
        (left..left + f64::from(BUTTON_SIZE.0)).contains(&x)
    })
}
/// A window raster point in screen coordinates.
fn to_screen((x, y): (f64, f64)) -> (f64, f64) {
    (x - f64::from(SCREEN.0), y - f64::from(SCREEN.1))
}
/// Agent-proposed mouse tolerance in instrument raster pixels.
pub const PICK_TOLERANCE: f64 = 7.;
/// Readability cap on combined noise density, so text, the selector and valid
/// track symbols stay legible over a noisy background.
const MAX_NOISE_DENSITY: f64 = 0.35;
/// Scope origin and plotted extents, in screen coordinates.
const SCOPE_ORIGIN: (f64, f64) = (69., 109.);
const SCOPE_HALF_WIDTH: f64 = 55.;
const SCOPE_DEPTH: f64 = 90.;

#[derive(Clone, Copy, Debug, PartialEq)]
enum RwrPlot {
    Ranged(i32, i32),
    BearingOnly { rim: (i32, i32), inner: (i32, i32) },
    Clipped { rim: (i32, i32), inner: (i32, i32) },
}

/// The RWR scope's largest scale. The RWR shows the shared scope range up to
/// this value and holds here while the radar is set further out.
const RWR_MAX_SCALE_NMI: f64 = 50.;

fn rwr_blink_on(tick: u64) -> bool {
    tick % 120 < 60
}

fn rwr_plot(bearing: f64, distance_nmi: Option<f64>, scale_nmi: f64, radius: f64) -> RwrPlot {
    let direction = (bearing.sin(), -bearing.cos());
    let at = |r: f64| {
        (
            (69. + direction.0 * r).round() as i32,
            (55. + direction.1 * r).round() as i32,
        )
    };
    match distance_nmi {
        Some(distance) if distance.is_finite() && distance <= scale_nmi => {
            let ratio = (distance.max(0.) / scale_nmi).clamp(0., 1.);
            let (x, y) = at(radius * ratio);
            RwrPlot::Ranged(x, y)
        }
        Some(_) => RwrPlot::Clipped {
            rim: at(radius),
            inner: at(radius - 5.),
        },
        None => RwrPlot::BearingOnly {
            rim: at(radius),
            inner: at(radius - 4.),
        },
    }
}

fn draw_rwr_rim(r: &mut Raster, plot: RwrPlot, colour: [u8; 4]) -> Option<(i32, i32)> {
    match plot {
        RwrPlot::Ranged(x, y) => Some((x, y)),
        RwrPlot::BearingOnly { rim, inner } => {
            r.line(rim, inner, colour);
            None
        }
        RwrPlot::Clipped { rim, inner } => {
            // A fork distinguishes a ranged contact clipped by the selected
            // scale from a simple bearing-only tick.
            r.line(rim, inner, colour);
            let tangent = ((rim.1 - inner.1).signum(), -(rim.0 - inner.0).signum());
            r.line(
                (rim.0 - tangent.0 * 2, rim.1 - tangent.1 * 2),
                (rim.0 + tangent.0 * 2, rim.1 + tangent.1 * 2),
                colour,
            );
            None
        }
    }
}

fn draw_rwr_emitter(r: &mut Raster, plot: RwrPlot, kind: scope::EmitterKind, colour: [u8; 4]) {
    let Some((x, y)) = draw_rwr_rim(r, plot, colour) else {
        return;
    };
    match kind {
        scope::EmitterKind::Ground => r.rect(x - 2, y - 2, 5, 5, colour),
        scope::EmitterKind::FriendlyAircraft => {
            r.line((x, y - 3), (x + 3, y), colour);
            r.line((x + 3, y), (x, y + 3), colour);
            r.line((x, y + 3), (x - 3, y), colour);
            r.line((x - 3, y), (x, y - 3), colour);
        }
        scope::EmitterKind::EnemyAircraft => {
            for row in -3i32..=3 {
                let half = 3 - row.abs();
                r.rect(x - half, y + row, half * 2 + 1, 1, colour);
            }
        }
        scope::EmitterKind::Unknown => {
            r.line((x - 2, y), (x + 2, y), colour);
            r.line((x, y - 2), (x, y + 2), colour);
        }
    }
}

fn draw_rwr_missile(r: &mut Raster, plot: RwrPlot, colour: [u8; 4]) {
    if let Some((x, y)) = draw_rwr_rim(r, plot, colour) {
        r.rect(x - 1, y - 1, 3, 3, colour);
    }
}

fn draw_rwr_indicator(
    r: &mut Raster,
    font: &Font,
    label: &str,
    x: i32,
    indicator: scope::Indicator,
    blink_on: bool,
) {
    let colour = match indicator {
        scope::Indicator::Off => return,
        scope::Indicator::Detected => GREEN,
        scope::Indicator::Tracking => BRIGHT,
        scope::Indicator::Incoming if blink_on => BRIGHT,
        scope::Indicator::Incoming => return,
    };
    r.text(font, label, x, 103, colour);
}

/// One projection for drawing and picking: bearing across, distance up.
/// A contact outside the plotted range returns None and is not drawn, which
/// does not mean the sensor lost it.
pub fn project(bearing_rad: f64, distance_ft: f64, range_nmi: f64) -> Option<(f64, f64)> {
    let range = range_nmi * tore_sim::sensors::FEET_PER_NAUTICAL_MILE;
    if range <= 0. || distance_ft > range || bearing_rad.abs() > std::f64::consts::FRAC_PI_2 {
        return None;
    }
    Some((
        SCOPE_ORIGIN.0 + bearing_rad.sin() * SCOPE_HALF_WIDTH,
        SCOPE_ORIGIN.1 - distance_ft / range * SCOPE_DEPTH,
    ))
}

/// The pixel width of `text` in `font`.
fn text_width(font: &Font, text: &str) -> i32 {
    text.glyph_codes()
        .map(|ch| font.glyphs[ch as usize].advance as i32)
        .sum()
}

/// The link's numbers for a contact: up to two, then a plus.
fn link_numbers(numbers: &[u8]) -> String {
    let mut text: String = numbers.iter().take(2).map(u8::to_string).collect();
    if numbers.len() > 2 {
        text.push('+');
    }
    text
}

/// Draws the flight data link's marks around the contact square at `(x, y)`:
/// the numbers of the flightmates that locked it to its right, of the ones it
/// was assigned to to its left, and a diamond when the lead assigned it to the
/// player, blinking until the player has locked it.
fn draw_link_marks(
    r: &mut Raster,
    font: &Font,
    (x, y): (i32, i32),
    marks: &scope::LinkMarks,
    tick: u64,
    colour: [u8; 4],
) {
    let top = y - font.height as i32 / 2;
    if !marks.locked_by.is_empty() {
        r.text(font, &link_numbers(&marks.locked_by), x + 9, top, colour);
    }
    if !marks.assigned_to.is_empty() {
        let text = link_numbers(&marks.assigned_to);
        r.text(font, &text, x - 8 - text_width(font, &text), top, colour);
    }
    if let Some(acknowledged) = marks.assigned
        && (acknowledged || scope::link_blink_on(tick))
    {
        for (a, b) in [
            ((0, -5), (5, 0)),
            ((5, 0), (0, 5)),
            ((0, 5), (-5, 0)),
            ((-5, 0), (0, -5)),
        ] {
            r.line((x + a.0, y + a.1), (x + b.0, y + b.1), colour);
        }
    }
}

/// Deterministic display texture. It uses the simulation tick and an
/// independent display seed, never the combat RNG, so noise cannot change
/// detection or replay.
fn speckle(x: i32, y: i32, phase: u64) -> f64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64 ^ 0x5241_4441_5f4e_4f49;
    for v in [x as u64 & 0xffff, y as u64 & 0xffff, phase] {
        h = (h ^ v).wrapping_mul(0x100_0000_01b3);
        h ^= h >> 29;
    }
    f64::from((h >> 40) as u32 & 0xffff) / 65535.
}

/// Positions are in the shared 640x480 flight canvas. Small windows form
/// two groups of three across the bottom, leaving a central gutter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    Large,
    Small,
}
impl Layout {
    pub fn capacity(self) -> usize {
        if self == Self::Large { 4 } else { 6 }
    }
    /// A window's rectangle on a `size` canvas. Slot [`capacity`](Self::capacity)
    /// is the pop-up window ([`Self::rect`]).
    pub fn rect_on(self, slot: usize, size: [f64; 2]) -> (f64, f64, f64, f64) {
        let scale = (size[0] / 640.).min(size[1] / 480.);
        let (x, y, w, h) = self.rect(slot);
        let popup = slot == self.capacity();
        let right = popup
            || match self {
                Self::Large => slot >= 2,
                Self::Small => slot >= 3,
            };
        let bottom = !popup && (self == Self::Small || matches!(slot, 1 | 2));
        (
            if right {
                size[0] - (640 - x) as f64 * scale
            } else {
                x as f64 * scale
            },
            if bottom {
                size[1] - (480 - y) as f64 * scale
            } else {
                y as f64 * scale
            },
            w as f64 * scale,
            h as f64 * scale,
        )
    }
    /// A window's rectangle in the 640x480 reference canvas. The slots are
    /// the layout's windows in order; slot `capacity` is the pop-up that the
    /// seeker view opens when every window is taken
    /// (docs/spec/target-window.md, "Seeker window"):
    ///
    /// - small windows: the top right corner, eight pixels in from the
    ///   edges (the row of six sits along the bottom);
    /// - large windows: at the top, one window width and an eight pixel gap
    ///   to the left of the top-right window.
    ///
    /// Opinionated, John 2026-10-12.
    pub fn rect(self, slot: usize) -> (i32, i32, i32, i32) {
        assert!(slot <= self.capacity());
        match self {
            Self::Large => {
                let (x, y) = if slot == self.capacity() {
                    (470 - 8 - WIDTH as i32, 8)
                } else {
                    [(8, 8), (8, 312), (470, 312), (470, 8)][slot]
                };
                (x, y, WIDTH as i32, HEIGHT as i32)
            }
            Self::Small => {
                if slot == self.capacity() {
                    return (640 - 8 - 96, 8, 96, 95);
                }
                let x = [8, 110, 212, 332, 434, 536][slot];
                (x, 377, 96, 95)
            }
        }
    }
}
#[derive(Default)]
pub struct CombatReadout {
    pub weapons: Vec<(String, u32, bool)>,
    pub gun_group: Option<String>,
    pub chaff: u8,
    pub flares: u8,
    /// The aircraft has no chaff or flare dispenser at all (the Tornado IDS
    /// (Clean), TOR-13): the weapons window lists no countermeasure counts
    /// rather than `0 CHAFF` and `0 FLARE`, which would say it ran out.
    pub no_countermeasures: bool,
    /// The aircraft has no jammer record (the same Tornado version): the
    /// RWR window never lights `JAM`, whatever the jammer key last did.
    /// Update (SAM-2, 2026-11-16): nor while its jammer cannot radiate: an
    /// unreviewed record, one with no radar-deception mode (the A-4E's
    /// `F4.ECM`, the Tu-95's), or a failed ECM. `JAM` shows what other radars
    /// see.
    pub no_jammer: bool,
    /// The aircraft's own name for its targeting sight, the title of the
    /// target camera window in place of `TARGET CAM` (the F-117's IRADS,
    /// F117-7); `None` keeps the generic title.
    pub sight_title: Option<&'static str>,
    pub target: Option<crate::target_window::Readout>,
    /// The AC-130's gunsight page; `None` on every other aircraft.
    pub gunsight: Option<gunsight::Page>,
    /// The targeting page of an aircraft with a laser or FLIR sight, or the
    /// buddy form of it; `None` when the display is the plain target window.
    pub targeting: Option<targeting::Page>,
    pub scope: scope::Scope,
    pub rcs: scope::Rcs,
    pub rwr: scope::Rwr,
    pub rwr_failed: bool,
    pub envelope_target: Option<Vec<tore_formats::aircraft::Envelope>>,
    /// What the flight data link says under the target window's activity line.
    pub target_link: TargetLink,
}

/// The target window's link lines: a tag about the displayed target, and the
/// state of the displayed target when it is a flightmate.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TargetLink {
    pub tag: Option<String>,
    pub state: Vec<String>,
}
pub struct Instruments {
    pub navigation: crate::navigation::Navigation,
    pub weapon_page: usize,
    envelope_mode: envelope::Mode,
    pub weapon_controls: Vec<usize>,
    pub combat: Option<CombatReadout>,
    pub pages: Vec<u8>,
    pub selected: usize,
    pub layout: Layout,
    pub(crate) other_pages: Vec<u8>,
    pub target_preview: Option<u32>,
    pub camera_target: Option<u32>,
    pub cameras: std::collections::BTreeMap<u8, Vec<u8>>,
    /// Flight data sampled with the requested and the shown forward-view frames.
    pub front_pending: Option<front_view::Symbology>,
    pub front_shown: Option<front_view::Symbology>,
    /// The AC-130's aim-point marks for the Front View and Other View pages,
    /// projected with the requested and the shown picture's camera.
    pub aim_pending: std::collections::BTreeMap<u8, crate::aim_box::Layout>,
    pub aim_shown: std::collections::BTreeMap<u8, crate::aim_box::Layout>,
    /// The HUD's primary color, shared by the forward-view symbology.
    pub hud_color: [u8; 3],
    pub light_gain: f32,
    pub flood: f32,
    pub ambient: f32,
    /// The live cockpit palette, set by the host each frame. It colours the
    /// window frame and its labels, as it colours the cockpit art.
    pub palette: [[u8; 3]; 256],
    /// Shared scope range index into `tore_sim::sensors::RANGE_LADDER_NMI`,
    /// used by the radar scope and, capped at 50 miles, by the RWR.
    pub radar_range: usize,
    pub rcs_range: usize,
    /// Requested scope channel: 0 radar, 1 infrared, 2 the HARM page.
    pub channel: usize,
    pub history: bool,
    pub pressed: Option<(usize, usize)>,
    pressed_contact: Option<(usize, u32)>,
    /// The contact under the pointer, drawn with a selector.
    pub hovered: Option<u32>,
    pub crosshair: Option<(i32, i32)>,
    pub weapon_debug: bool,
    /// One pending designation request, drained by the host each frame.
    pub designation: Option<u32>,
    /// The AC-130 target camera's bloom from a 105 mm shot, 0 to 1
    /// ([`crate::gun_flash::BLOOM`]); the host sets it each frame.
    pub sight_bloom: f64,
    /// The target camera window (page [`TARGET_PAGE`]) is open because a
    /// seeker weapon launched, and closes when its view ends
    /// (docs/spec/target-window.md, "Seeker window"). Cleared when the
    /// player closes the window or clears the designation.
    pub seeker_opened: bool,
}
/// The target camera's page, Shift+4 (docs/FLIGHT-CONTROLS.md).
pub const TARGET_PAGE: u8 = 4;
/// The window title of the target camera page: the aircraft's own name for
/// its sight where it has one (the F-117's `IRADS`, F117-7), else
/// `TARGET CAM`. A weapon's seeker picture (and its lost feed) is the
/// weapon's view, not the sight's, so it keeps the generic title.
fn target_page_title(combat: Option<&CombatReadout>) -> &'static str {
    use targeting::Form;
    let weapon_view = combat
        .and_then(|c| c.targeting.as_ref())
        .is_some_and(|page| matches!(page.form, Form::Seeker | Form::Static));
    match combat.and_then(|c| c.sight_title) {
        Some(title) if !weapon_view => title,
        _ => "TARGET CAM",
    }
}
impl Default for Instruments {
    fn default() -> Self {
        Self {
            navigation: Default::default(),
            weapon_page: 0,
            envelope_mode: envelope::Mode::Current,
            weapon_controls: Vec::new(),
            combat: None,
            pages: vec![7, 5, 9, 4],
            selected: 0,
            layout: Layout::Large,
            other_pages: vec![7, 5, 6, 4, 9, 8],
            cameras: Default::default(),
            front_pending: None,
            front_shown: None,
            aim_pending: Default::default(),
            aim_shown: Default::default(),
            hud_color: [GREEN[0], GREEN[1], GREEN[2]],
            light_gain: 1.,
            flood: 0.,
            ambient: 1.,
            palette: [[0; 3]; 256],
            target_preview: None,
            camera_target: None,
            radar_range: tore_sim::sensors::DEFAULT_RANGE_INDEX,
            rcs_range: tore_sim::sensors::passive::DEFAULT_SCALE_INDEX,
            channel: 0,
            history: false,
            pressed: None,
            pressed_contact: None,
            hovered: None,
            crosshair: None,
            weapon_debug: false,
            designation: None,
            sight_bloom: 0.,
            seeker_opened: false,
        }
    }
}
impl Instruments {
    pub fn new(layout: Layout, page: Option<u8>) -> Self {
        let mut result = Self::default();
        if layout == Layout::Small {
            result.toggle_layout();
        }
        if let Some(page) = page {
            result.pages = vec![page];
        }
        result
    }
    /// Cancel a pending press, on focus loss or a layout change.
    pub fn cancel_press(&mut self) {
        self.pressed = None;
        self.pressed_contact = None;
        self.hovered = None;
        self.crosshair = None;
        self.designation = None;
    }
    /// Switch between the large and the small windows. A pop-up window does
    /// not carry over (it has no place in the other layout), except that a
    /// seeker view still running opens its window again in the new layout.
    pub fn toggle_layout(&mut self) {
        let seeker = self.seeker_opened;
        self.close_for_seeker();
        self.close_popup();
        self.selected = 0;
        self.pressed = None;
        self.pressed_contact = None;
        std::mem::swap(&mut self.pages, &mut self.other_pages);
        self.layout = if self.layout == Layout::Large {
            Layout::Small
        } else {
            Layout::Large
        };
        if seeker {
            self.open_for_seeker();
        }
    }

    pub fn toggle(&mut self, page: u8) {
        self.selected = 0;
        self.pressed = None;
        self.pressed_contact = None;
        if let Some(i) = self.pages.iter().position(|p| *p == page) {
            self.pages.remove(i);
            if page == TARGET_PAGE {
                self.seeker_opened = false;
            }
        } else {
            let capacity = self.layout.capacity();
            if self.pages.len() >= capacity {
                // The oldest regular window goes. A pop-up stays last, so the
                // new window goes in before it.
                let popup = self.pages.len() > capacity;
                self.pages.remove(0);
                if popup {
                    self.pages.insert(capacity - 1, page);
                } else {
                    self.pages.push(page);
                }
            } else {
                self.pages.push(page);
            }
        }
    }
    /// Whether a window sits in the pop-up place: every regular slot is
    /// taken and one more window is shown.
    pub fn popup_shown(&self) -> bool {
        self.pages.len() > self.layout.capacity()
    }
    fn close_popup(&mut self) {
        if self.popup_shown() {
            self.pages.pop();
        }
    }
    /// A seeker weapon launched: open the target camera window if it is not
    /// open (docs/spec/target-window.md, "Seeker window"). It takes the next
    /// free slot; with every slot taken it pops up beside them
    /// ([`Layout::rect`]) and no other window is closed. The window closes
    /// again with [`Self::close_for_seeker`]. Returns whether it opened.
    pub fn open_for_seeker(&mut self) -> bool {
        if self.pages.contains(&TARGET_PAGE) {
            return false;
        }
        self.pages.push(TARGET_PAGE);
        self.seeker_opened = true;
        true
    }
    /// The seeker view ended (the weapon landed): close the window a launch
    /// opened, leaving every other window as it was. A window the player
    /// opened, or kept, stays.
    pub fn close_for_seeker(&mut self) {
        if !std::mem::take(&mut self.seeker_opened) {
            return;
        }
        if let Some(i) = self.pages.iter().position(|p| *p == TARGET_PAGE) {
            self.pages.remove(i);
            self.selected = self.selected.min(self.pages.len().saturating_sub(1));
        }
    }
    /// The player sent the page back to the targeting pod (Clear
    /// designation): the window stays open, now the player's own.
    pub fn keep_seeker_window(&mut self) {
        self.seeker_opened = false;
    }
    /// `--window-layout-preview` (review captures): every slot of the layout
    /// taken without the target camera, then as `mode` says: `before` as it
    /// is, `launch` after a seeker launch opened the camera, `free` the same
    /// with only two windows open, `landed` after the weapon landed.
    pub fn preview_window_layout(&mut self, mode: &str) {
        let filler = [7u8, 5, 9, 8, 1, 6];
        self.pages = filler[..self.layout.capacity()].to_vec();
        self.selected = 0;
        match mode {
            "launch" | "landed" => {
                self.open_for_seeker();
                if mode == "landed" {
                    self.close_for_seeker();
                }
            }
            "free" => {
                self.pages.truncate(2);
                self.open_for_seeker();
            }
            _ => {}
        }
    }
    /// The windows the player chose, for the preferences file: the window a
    /// launch opened and any pop-up are not part of the choice.
    pub fn chosen_pages(&self) -> Vec<u8> {
        let mut pages = self.pages.clone();
        if self.seeker_opened {
            pages.retain(|p| *p != TARGET_PAGE);
        }
        pages.truncate(self.layout.capacity());
        pages
    }
    /// Reserve the upper-right weapon diagnostic area, when that panel is
    /// shown, without changing pointer transforms.
    pub fn screen_rect(&self, slot: usize, size: [f64; 2]) -> (f64, f64, f64, f64) {
        let (x, mut y, w, h) = self.layout.rect_on(slot, size);
        let popup = slot == self.layout.capacity();
        if self.weapon_debug && (popup || self.layout == Layout::Large && slot == 3) {
            y += 104. * (size[0] / 640.).min(size[1] / 480.);
        }
        (x, y, w, h)
    }
    /// Where the shown windows sit on a `size` canvas: x, y, width, height.
    pub fn window_rects(&self, size: [f64; 2]) -> Vec<(f64, f64, f64, f64)> {
        (0..self.pages.len())
            .map(|slot| self.screen_rect(slot, size))
            .collect()
    }
    pub fn screen_pointer(
        &mut self,
        point: Option<(f64, f64)>,
        size: [f64; 2],
        down: bool,
    ) -> bool {
        let point = self.canvas_point(point, size);
        self.pointer(point, down)
    }
    /// The contact under a flight-canvas point, if any. Drawing and picking
    /// share one projection, so this is the contact the player sees at every
    /// window size and in both layouts.
    fn contact_at(&self, p: Option<(f64, f64)>) -> Option<(usize, u32)> {
        let (x, y) = p?;
        let readout = self.combat.as_ref()?;
        self.pages.iter().enumerate().find_map(|(i, page)| {
            if *page != 9 {
                return None;
            }
            let (ox, oy, w, h) = self.layout.rect(i);
            let point = to_screen((
                (x - f64::from(ox)) * WIDTH as f64 / f64::from(w),
                (y - f64::from(oy)) * HEIGHT as f64 / f64::from(h),
            ));
            let range = readout.scope.range_nmi;
            scope::pick(
                &readout.scope.contacts,
                |c| project(c.bearing_rad, c.distance_ft, range),
                point,
                PICK_TOLERANCE,
            )
            .map(|id| (i, id))
        })
    }
    /// Hover feedback: the contact a click would designate right now.
    pub fn hover(&mut self, point: Option<(f64, f64)>, size: [f64; 2]) {
        self.crosshair = self.canvas_point(point, size).and_then(|(x, y)| {
            self.pages.iter().enumerate().find_map(|(i, page)| {
                if *page != 9 {
                    return None;
                }
                let (ox, oy, w, h) = self.layout.rect(i);
                let (px, py) = to_screen((
                    (x - f64::from(ox)) * WIDTH as f64 / f64::from(w),
                    (y - f64::from(oy)) * HEIGHT as f64 / f64::from(h),
                ));
                ((0. ..f64::from(SCREEN.2)).contains(&px)
                    && (0. ..f64::from(SCREEN.3)).contains(&py))
                .then_some((px as i32, py as i32))
            })
        });
        self.hovered = self
            .contact_at(self.canvas_point(point, size))
            .map(|(_, id)| id);
    }
    fn canvas_point(&self, point: Option<(f64, f64)>, size: [f64; 2]) -> Option<(f64, f64)> {
        let (px, py) = point?;
        (0..self.pages.len()).find_map(|i| {
            let (x, y, w, h) = self.screen_rect(i, size);
            if px < x || py < y || px >= x + w || py >= y + h {
                return None;
            }
            let (lx, ly, lw, lh) = self.layout.rect(i);
            Some((
                lx as f64 + (px - x) * lw as f64 / w,
                ly as f64 + (py - y) * lh as f64 / h,
            ))
        })
    }
    pub fn pointer(&mut self, p: Option<(f64, f64)>, down: bool) -> bool {
        let hit = p.and_then(|(x, y)| {
            self.pages.iter().enumerate().find_map(|(i, _)| {
                let (ox, oy, w, h) = self.layout.rect(i);
                // Invert the same transform used to draw the raster.
                let x = (x - ox as f64) * WIDTH as f64 / w as f64;
                let y = (y - oy as f64) * HEIGHT as f64 / h as f64;
                button_at(x, y).map(|b| (i, b))
            })
        });
        let contact = self.contact_at(p);
        if down {
            self.pressed = hit;
            self.pressed_contact = contact;
            return false;
        }
        let before = self.pressed.take();
        let contact_before = self.pressed_contact.take();
        if let Some((i, b)) = hit.filter(|h| Some(*h) == before) {
            return self.control(i, b);
        }
        // An empty click leaves the current designation alone.
        if let Some((_, id)) = contact.filter(|c| Some(*c) == contact_before) {
            self.designation = Some(id);
            return true;
        }
        false
    }
    pub fn select(&mut self, slot: usize) -> bool {
        if slot >= self.pages.len() {
            return false;
        }
        self.selected = slot;
        true
    }
    pub fn cycle_selection(&mut self, delta: i32) -> bool {
        if self.pages.is_empty() {
            return false;
        }
        self.selected = (self.selected as i32 + delta).rem_euclid(self.pages.len() as i32) as usize;
        true
    }
    /// Stock scope operations for pointer and hardware buttons. Range and
    /// channel are player controls; they never change a sensor's coverage.
    pub fn control(&mut self, slot: usize, button: usize) -> bool {
        let scales = tore_sim::sensors::passive::SCALE_LADDER_NMI.len() - 1;
        match (self.pages.get(slot), button) {
            (Some(1), 0..=2) => {
                self.envelope_mode = [
                    envelope::Mode::Current,
                    envelope::Mode::All,
                    envelope::Mode::Compare,
                ][button];
            }
            (Some(0), 0) => self.rcs_range = self.rcs_range.saturating_sub(1),
            (Some(0), 1) => self.rcs_range = (self.rcs_range + 1).min(scales),
            (Some(5 | 9), 0) => self.step_range(-1),
            (Some(5 | 9), 1) => self.step_range(1),
            (Some(8), 0..=1) => {
                if self.weapon_controls.len() < 32 {
                    self.weapon_controls.push(button);
                }
            }
            (Some(8), 2) => {
                let pages = self
                    .combat
                    .as_ref()
                    .map_or(1, |c| c.weapons.len().div_ceil(6).max(1));
                self.weapon_page = (self.weapon_page + 1) % pages;
            }
            (Some(6), 0..=2) => {
                if self.navigation.pending.len() < 32 {
                    self.navigation.pending.push(button);
                }
            }
            (Some(9), 2) => self.cycle_channel(),
            (Some(9), 3) => self.history = !self.history,
            _ => return false,
        }
        true
    }
    /// Steps the shared radar and RWR range one ladder setting, stopping at
    /// either end. The RWR and radar buttons both use this.
    pub fn step_range(&mut self, delta: i32) {
        let last = tore_sim::sensors::RANGE_LADDER_NMI.len() as i32 - 1;
        self.radar_range = (self.radar_range as i32 + delta).clamp(0, last) as usize;
    }
    /// The RWR scale in nautical miles: the shared scope range, capped at 50.
    pub fn rwr_scale_nmi(&self) -> f64 {
        tore_sim::sensors::RANGE_LADDER_NMI[self
            .radar_range
            .min(tore_sim::sensors::RANGE_LADDER_NMI.len() - 1)]
        .min(RWR_MAX_SCALE_NMI)
    }
    /// The on-screen M button cycles the radar, infrared and HARM channels.
    /// Availability is decided by the simulation, not here.
    pub fn cycle_channel(&mut self) {
        self.channel = (self.channel + 1) % CHANNELS;
        self.pressed_contact = None;
    }
    pub fn controls(&self) -> tore_sim::sensors::Controls {
        tore_sim::sensors::Controls {
            channel: match self.channel {
                0 => tore_sim::sensors::Channel::Radar,
                1 => tore_sim::sensors::Channel::Infrared,
                _ => tore_sim::sensors::Channel::Harm,
            },
            range_index: self
                .radar_range
                .min(tore_sim::sensors::RANGE_LADDER_NMI.len() - 1),
            history: self.history,
        }
    }
    pub fn rcs_scale_nmi(&self) -> f64 {
        tore_sim::sensors::passive::SCALE_LADDER_NMI[self
            .rcs_range
            .min(tore_sim::sensors::passive::SCALE_LADDER_NMI.len() - 1)]
    }
    /// The aircraft's frame with its title, number and button letters over
    /// a cleared screen, ready for page content in screen coordinates.
    fn window(&self, id: u8, panel: &Pic, f: &Font, hud: &tore_formats::hud::Hud) -> Raster {
        let mut r = Raster::new();
        r.frame(panel, &self.palette);
        self.bezel_labels(id, &mut r, f, hud, false);
        // Pages clear their own screen, including over the F/A-18's green inset.
        r.rect(
            SCREEN.0,
            SCREEN.1,
            SCREEN.2,
            SCREEN.3,
            screen_background(id),
        );
        r.origin = (SCREEN.0, SCREEN.1);
        r
    }
    /// The same generated text and pressed-button mark in either lighting pass.
    fn bezel_labels(
        &self,
        id: u8,
        r: &mut Raster,
        f: &Font,
        hud: &tore_formats::hud::Hud,
        backlit: bool,
    ) {
        let color = |index: u8| {
            let [r, g, b] = self.palette[usize::from(index)];
            if backlit {
                crate::cockpit_lighting::legend_ink(
                    [r, g, b],
                    self.ambient,
                    self.flood * 0.65,
                    self.light_gain,
                )
            } else {
                [r, g, b, 255]
            }
        };
        let title = match id {
            0 => "RCS",
            1 => "ENVELOPE",
            2 => "FRONT VIEW",
            3 => "OTHER VIEW",
            4 => target_page_title(self.combat.as_ref()),
            5 => "RWR",
            6 => "NAV INFO",
            7 => "SYSTEMS",
            8 => "WEAPONS",
            _ => "RADAR",
        };
        let title_color = color(hud.title_color);
        r.label(f, &fit_title(f, title), 81, 6, title_color);
        r.label(f, &(id % 10).to_string(), 28, 6, title_color);
        let slot = self.pages.iter().position(|p| *p == id);
        for (b, &x) in BUTTON_X.iter().enumerate() {
            let label = match (id, b) {
                (1, 0) => "U",
                (1, 1) => "A",
                (1, 2) => "C",
                (0 | 5 | 6 | 8 | 9, 0) => "-",
                (0 | 5 | 6 | 8 | 9, 1) => "+",
                (6, 2) => {
                    if self.navigation.airports_mode {
                        "2"
                    } else {
                        "1"
                    }
                }
                (8, 2) => "P",
                (9, 2) => "M",
                (9, 3) => "Y",
                _ => "",
            };
            if label.is_empty() {
                continue;
            }
            r.label(f, label, x + 16, BUTTON_Y + 8, color(hud.button_color));
            // The press square covers the letter. Fitted: it stays while the
            // button is held, where the original keeps it until a redraw.
            if slot.is_some_and(|slot| self.pressed == Some((slot, b))) {
                r.rect(x + 10, BUTTON_Y + 6, 14, 14, color(hud.press_color));
            }
        }
    }
    pub fn page(&self, id: u8, h: &Airframe, s: &State) -> Raster {
        let mut r = self.unlit_page(id, h, s);
        for (at, pixel) in r.pixels.chunks_exact_mut(4).enumerate() {
            let (x, y) = ((at % WIDTH) as i32, (at / WIDTH) as i32);
            let screen = x >= SCREEN.0
                && x < SCREEN.0 + SCREEN.2
                && y >= SCREEN.1
                && y < SCREEN.1 + SCREEN.3;
            if !screen && (self.flood > 0. || self.ambient != 1.) {
                crate::cockpit_lighting::surface_pixel(pixel, self.ambient, self.flood * 0.65);
            }
            if self.light_gain != 1. {
                for channel in &mut pixel[..3] {
                    *channel = (f32::from(*channel) * self.light_gain).min(255.) as u8;
                }
            }
        }
        if self.ambient < 1. {
            let origin = r.origin;
            r.origin = (0, 0);
            self.bezel_labels(id, &mut r, &h.font, &h.hud, true);
            r.origin = origin;
        }
        if matches!(id, 2 | 3) && self.cameras.contains_key(&id) {
            let f = &h.font;
            if id == 2
                && !s.systems.has(31)
                && let Some(symbology) = &self.front_shown
            {
                front_view::draw(&mut r, f, symbology, self.hud_color);
            }
            if let Some(layout) = self.aim_shown.get(&id) {
                aim_marks::draw(&mut r, layout, self.hud_color);
            }
        }
        r
    }
    fn unlit_page(&self, id: u8, h: &Airframe, s: &State) -> Raster {
        let f = &h.font;
        let mut r = self.window(id, &h.panel, f, &h.hud);
        let text = |r: &mut Raster, t: &str, x, y| r.text(f, t, x, y, GREEN);
        if (id == 9 && s.systems.has(32))
            || (id == 5
                && (s.systems.counts[32] > 1
                    || self
                        .combat
                        .as_ref()
                        .is_some_and(|c| c.rwr_failed || !c.rwr.operating)))
        {
            return r;
        }
        if id == 6 && s.systems.has(33) {
            text(&mut r, "NAV FAILED", 35, 52);
            return r;
        }
        match id {
            0 => {
                let (cx, cy, radius) = (69i32, 55i32, 48.);
                r.circle(cx, cy, radius, DIM);
                r.circle(cx, cy, radius / 2., DIM);
                r.line((cx, 1), (cx, 112), DIM);
                r.line((2, cy), (136, cy), DIM);
                for (label, x, y) in [
                    ("0", 66, 3),
                    ("90", 121, 51),
                    ("180", 63, 105),
                    ("270", 5, 51),
                ] {
                    text(&mut r, label, x, y);
                }
                if let Some(c) = &self.combat {
                    let scale = c.rcs.scale_nmi.max(1e-6);
                    let point = |bearing: f64, nmi: f64| {
                        let ratio = (nmi / scale).min(1.) * radius;
                        (
                            cx + (bearing.sin() * ratio).round() as i32,
                            cy - (bearing.cos() * ratio).round() as i32,
                        )
                    };
                    // The exposure contour is a reference estimate of
                    // directional vulnerability, not a detection boundary.
                    let mut over_range = false;
                    for i in 0..c.rcs.contour.len() {
                        let (ba, na) = c.rcs.contour[i];
                        let (bb, nb) = c.rcs.contour[(i + 1) % c.rcs.contour.len()];
                        over_range |= na > scale;
                        r.line(point(ba, na), point(bb, nb), GREEN);
                    }
                    for e in &c.rcs.emitters {
                        let (x, y) = match e.distance_nmi {
                            Some(nmi) => point(e.bearing_rad, nmi),
                            // Bearing without independent range stays on the
                            // outer ring with an unknown-range marker.
                            None => point(e.bearing_rad, scale),
                        };
                        match (e.symbol, e.distance_nmi) {
                            (tore_sim::sensors::passive::Symbol::Ground, _) => {
                                r.rect(x - 2, y - 2, 5, 5, GREEN)
                            }
                            (_, Some(_)) => {
                                r.line((x, y - 2), (x + 2, y), GREEN);
                                r.line((x + 2, y), (x, y + 2), GREEN);
                                r.line((x, y + 2), (x - 2, y), GREEN);
                                r.line((x - 2, y), (x, y - 2), GREEN);
                            }
                            _ => {
                                r.rect(x - 2, y - 2, 5, 1, GREEN);
                                r.rect(x - 2, y + 2, 5, 1, GREEN);
                                r.rect(x - 2, y - 2, 1, 5, GREEN);
                                r.rect(x + 2, y - 2, 1, 5, GREEN);
                            }
                        }
                    }
                    text(&mut r, &format!("{:.0}", c.rcs.scale_nmi), 115, 4);
                    if over_range {
                        text(&mut r, "OVER", 3, 4);
                    }
                    text(&mut r, &format!("SIG {:.0}", c.rcs.signature), 3, 103);
                } else {
                    // Below the 270 and 90 labels, which sit on the horizontal axis.
                    text(&mut r, "NO EXPOSURE DATA", 19, 68);
                }
            }
            7 => {
                let green = [72, 172, 55, 255];
                let amber = [235, 187, 60, 255];
                let red = [235, 70, 50, 255];
                let width = |value: &str| {
                    value
                        .glyph_codes()
                        .map(|ch| f.glyphs[ch as usize].advance as i32)
                        .sum::<i32>()
                };
                for (i, (label, value, color)) in [
                    ("THR", s.throttle * 100., green),
                    (
                        "TEMP",
                        s.systems.engine.temperature,
                        if s.systems.engine.temperature >= 75. {
                            red
                        } else if s.systems.engine.temperature > 25. {
                            amber
                        } else {
                            green
                        },
                    ),
                    (
                        "OIL",
                        s.systems.oil_pressure() * 100.,
                        if s.systems.oil_pressure() <= 0.25 {
                            red
                        } else if s.systems.oil_pressure() < 0.75 {
                            amber
                        } else {
                            green
                        },
                    ),
                    (
                        "HYD",
                        s.systems.fluids.hydraulic * 100.,
                        if s.systems.fluids.hydraulic <= 0.25 {
                            red
                        } else if s.systems.fluids.hydraulic < 0.75 {
                            amber
                        } else {
                            green
                        },
                    ),
                ]
                .into_iter()
                .enumerate()
                {
                    let y = 12 + i as i32 * 14;
                    r.text(f, label, 9, y, color);
                    let value = format!("{value:.0}%");
                    r.text(f, &value, 127 - width(&value), y, color);
                }
                r.line((9, 70), (127, 70), green);
                r.text(f, "FUEL", 9, 80, green);
                let fuel = format!("{:.0} LBS", s.fuel);
                r.text(f, &fuel, 127 - width(&fuel), 80, green);
                r.text(f, "(+ EXT", 9, 94, green);
                let fuel = format!("{:.0} LBS)", s.systems.external_lbs());
                r.text(f, &fuel, 127 - width(&fuel), 94, green);
            }
            5 => {
                let (cx, cy, radius) = (69i32, 55i32, 48.);
                r.line((2, cy), (136, cy), DIM);
                r.line((cx, 1), (cx, 112), DIM);
                r.circle(cx, cy, radius, DIM);
                r.circle(cx, cy, radius / 2., DIM);
                let scale = self.rwr_scale_nmi();
                text(&mut r, &format!("{scale:.0}"), 115, 4);
                r.rect(67, 53, 5, 1, GREEN);
                r.rect(67, 53, 1, 5, GREEN);
                r.rect(71, 53, 1, 5, GREEN);
                r.rect(67, 57, 5, 1, GREEN);
                if let Some(combat) = &self.combat {
                    let rwr = &combat.rwr;
                    let blink_on = rwr_blink_on(rwr.tick);
                    for emitter in &rwr.emitters {
                        if emitter.state == scope::EmitterState::Tracking && !blink_on {
                            continue;
                        }
                        let colour = if emitter.state == scope::EmitterState::Detected {
                            GREEN
                        } else {
                            BRIGHT
                        };
                        let plot =
                            rwr_plot(emitter.bearing_rad, emitter.distance_nmi, scale, radius);
                        draw_rwr_emitter(&mut r, plot, emitter.kind, colour);
                    }
                    for missile in &rwr.missiles {
                        if missile.known_targeting_receiver && !missile.stale && !blink_on {
                            continue;
                        }
                        let plot =
                            rwr_plot(missile.bearing_rad, missile.distance_nmi, scale, radius);
                        draw_rwr_missile(&mut r, plot, if missile.stale { DIM } else { BRIGHT });
                    }
                    draw_rwr_indicator(&mut r, f, "R", 121, rwr.radar_indicator, blink_on);
                    draw_rwr_indicator(&mut r, f, "I", 130, rwr.infrared_indicator, blink_on);
                }
                if s.jammer && s.engine && !self.combat.as_ref().is_some_and(|c| c.no_jammer) {
                    text(&mut r, "JAM", 6, 103);
                }
            }
            9 => {
                for i in 1..4 {
                    let y = i * SCREEN.3 / 4;
                    r.line((1, y), (137, y), DIM);
                    let x = i * SCREEN.2 / 4;
                    r.line((x, 1), (x, 113), DIM);
                }
                match &self.combat {
                    None => text(&mut r, "NO SENSOR DATA", 19, 52),
                    Some(c) if !c.scope.operating => {
                        let reason = match (c.scope.infrared, c.scope.unavailable) {
                            (_, Some(text)) => text,
                            (true, _) => "IR UNAVAILABLE",
                            _ => "RADAR OFF",
                        };
                        text(&mut r, reason, 29, 54);
                    }
                    Some(c) => {
                        let scope = &c.scope;
                        let range = scope.range_nmi;
                        // Received noise is drawn under the returns. On this
                        // bearing/range projection the strobe is a vertical
                        // band: passive noise supplies no target range.
                        let phase = scope.tick / 12;
                        // Indicated bearing is quantized to 2 degrees with a
                        // 2-degree minimum half width, so noise never discloses
                        // perfect angular precision.
                        let bands: Vec<(f64, f64, f64, f64)> = scope
                            .strobes
                            .iter()
                            .map(|strobe| {
                                (
                                    ((strobe.bearing_rad.to_degrees() / 2.).round() * 2.)
                                        .to_radians(),
                                    strobe.half_width_rad.max(2f64.to_radians()),
                                    strobe.density,
                                    strobe.density * strobe.sidelobe,
                                )
                            })
                            .collect();
                        if !bands.is_empty() {
                            for y in 1..113 {
                                for x in 1..138 {
                                    let bearing = ((f64::from(x) - SCOPE_ORIGIN.0)
                                        / SCOPE_HALF_WIDTH)
                                        .clamp(-1., 1.)
                                        .asin();
                                    // Emitters combine with bounded brightness:
                                    // a strong one cannot whiten every pixel.
                                    let density = bands
                                        .iter()
                                        .map(|(centre, half, inside, outside)| {
                                            if (bearing - centre).abs() <= *half {
                                                *inside
                                            } else {
                                                *outside
                                            }
                                        })
                                        .sum::<f64>()
                                        .min(MAX_NOISE_DENSITY);
                                    if density > 0. && speckle(x, y, phase) < density {
                                        r.rect(x, y, 1, 1, DIM);
                                    }
                                }
                            }
                        }
                        for contact in &scope.contacts {
                            if self.history && !contact.stale {
                                // Past observations only, never extrapolated
                                // and never connected across a missing sample.
                                for (age, (bearing, distance)) in
                                    contact.trail.iter().rev().enumerate()
                                {
                                    if let Some((x, y)) = project(*bearing, *distance, range) {
                                        let fade = 1. - age as f64 / 10.;
                                        let shade = DIM.map(|v| (f64::from(v) * fade) as u8);
                                        r.rect(
                                            x as i32,
                                            y as i32,
                                            1,
                                            1,
                                            [shade[0], shade[1], shade[2], 255],
                                        );
                                    }
                                }
                            }
                            let Some((x, y)) =
                                project(contact.bearing_rad, contact.distance_ft, range)
                            else {
                                continue;
                            };
                            let (x, y) = (x as i32, y as i32);
                            if contact.stale {
                                // Visibly stale coasting plot, not selectable.
                                r.rect(x - 1, y, 3, 1, DIM);
                                r.rect(x, y - 1, 1, 3, DIM);
                                continue;
                            }
                            let colour = if contact.selected { BRIGHT } else { GREEN };
                            match contact.symbol {
                                tore_sim::sensors::GroundSymbol::Square => {
                                    r.rect(x - 2, y - 2, 5, 5, colour)
                                }
                                tore_sim::sensors::GroundSymbol::Dot => {
                                    r.rect(x - 1, y - 1, 2, 2, colour)
                                }
                                tore_sim::sensors::GroundSymbol::Cross => {
                                    for d in -2..=2 {
                                        r.rect(x + d, y + d, 1, 1, colour);
                                        r.rect(x + d, y - d, 1, 1, colour);
                                    }
                                }
                            }
                            if let Some(marks) = scope.marks_on(contact.id) {
                                draw_link_marks(&mut r, f, (x, y), marks, scope.tick, colour);
                            }
                            if scope.mode == Some("TWS")
                                && let Some(heading) = contact.heading_rad
                            {
                                let tip = (
                                    x + (heading.sin() * 9.).round() as i32,
                                    y - (heading.cos() * 9.).round() as i32,
                                );
                                r.line((x, y), tip, colour);
                            }
                            if contact.selected && contact.wide_bars {
                                r.rect(x - 7, y - 3, 2, 7, colour);
                                r.rect(x + 6, y - 3, 2, 7, colour);
                            } else if contact.selected {
                                // Bars 10 pixels apart around a ground dot.
                                r.rect(x - 5, y - 3, 2, 7, colour);
                                r.rect(x + 4, y - 3, 2, 7, colour);
                            } else if self.hovered == Some(contact.id) {
                                for (dx, dy) in [(-4, -4), (4, -4), (-4, 4), (4, 4)] {
                                    r.rect(x + dx, y + dy, 1, 1, colour);
                                }
                            }
                        }
                        for track in &scope.remote {
                            let Some((x, y)) = project(track.bearing_rad, track.distance_ft, range)
                            else {
                                continue;
                            };
                            let (x, y) = (x as i32, y as i32);
                            // A hollow square: a track, not a return.
                            r.rect(x - 2, y - 2, 5, 1, PEACH);
                            r.rect(x - 2, y + 2, 5, 1, PEACH);
                            r.rect(x - 2, y - 1, 1, 3, PEACH);
                            r.rect(x + 2, y - 1, 1, 3, PEACH);
                            if let Some(marks) = scope.marks_on(track.id) {
                                draw_link_marks(&mut r, f, (x, y), marks, scope.tick, PEACH);
                            }
                        }
                        text(&mut r, scope.mode.unwrap_or(scope.channel), 6, 4);
                        text(&mut r, &format!("{range:.0}"), 115, 4);
                        if scope.history {
                            text(&mut r, "HIST", 6, 103);
                        }
                        if let Some(status) = scope.status {
                            let width: usize = status
                                .glyph_codes()
                                .map(|ch| f.glyphs[ch as usize].advance)
                                .sum();
                            text(&mut r, status, 136 - width as i32, 103);
                        }
                    }
                }
                if let Some((x, y)) = self.crosshair {
                    // Takeover and drawing cover the black screen, not just the contact plot.
                    let (right, bottom) = (SCREEN.2 - 1, SCREEN.3 - 1);
                    if x - 4 >= 0 {
                        r.line((0, y), (x - 4, y), GREEN);
                    }
                    if x + 4 <= right {
                        r.line((x + 4, y), (right, y), GREEN);
                    }
                    if y - 4 >= 0 {
                        r.line((x, 0), (x, y - 4), GREEN);
                    }
                    if y + 4 <= bottom {
                        r.line((x, y + 4), (x, bottom), GREEN);
                    }
                }
            }
            8 => {
                if let Some(c) = &self.combat {
                    let page = self.weapon_page % c.weapons.len().div_ceil(6).max(1);
                    for (row, (name, count, selected)) in
                        c.weapons.iter().skip(page * 6).take(6).enumerate()
                    {
                        let y = 5 + row as i32 * 14;
                        // A station that ran dry stays listed, greyed.
                        let colour = if *selected {
                            BRIGHT
                        } else if *count == 0 {
                            DIM
                        } else {
                            GREEN
                        };
                        if *selected {
                            r.text(f, ">", 5, y, colour);
                        }
                        let count = count.to_string();
                        let width: usize = count
                            .glyph_codes()
                            .map(|ch| f.glyphs[ch as usize].advance)
                            .sum();
                        r.text(f, &count, 48 - width as i32, y, colour);
                        let name = fit_width(f, name, 80);
                        r.text(f, &name, 54, y, colour);
                    }
                    if let Some(group) = &c.gun_group {
                        text(&mut r, &fit_width(f, group, 130), 4, 88);
                    }
                    if !c.no_countermeasures {
                        text(&mut r, &format!("{} CHAFF", c.chaff), 4, 101);
                        let flare = format!("{} FLARE", c.flares);
                        let width: usize = flare
                            .glyph_codes()
                            .map(|ch| f.glyphs[ch as usize].advance)
                            .sum();
                        text(&mut r, &flare, 135 - width as i32, 101);
                    }
                } else {
                    text(&mut r, "NO WEAPONS", 9, 14);
                }
            }
            6 => {
                let nav = &self.navigation;
                if let Some(selected) = nav.index() {
                    let page = selected / 3 * 3;
                    for (index, entry) in nav.entries().iter().enumerate().skip(page).take(3) {
                        let y = 4 + (index - page) as i32 * 28;
                        let colour = if index == selected { BRIGHT } else { GREEN };
                        let label = format!(
                            "{}. {}",
                            (b'A' + (index % 26) as u8) as char,
                            tore_formats::text::upper(&entry.name)
                        );
                        let mut width = 0;
                        let label: String = label
                            .chars()
                            .take_while(|ch| {
                                width += f.glyphs[usize::from(tore_formats::text::cp437_code(*ch))]
                                    .advance;
                                width <= 130
                            })
                            .collect();
                        r.text(f, &label, 4, y, colour);
                        let bearing = format!("{:03}", entry.bearing(s.position));
                        r.text(f, &bearing, 16, y + 12, colour);
                        let width: usize = bearing
                            .glyph_codes()
                            .map(|ch| f.glyphs[ch as usize].advance)
                            .sum();
                        r.circle(18 + width as i32, y + 14, 1., colour);
                        r.text(
                            f,
                            &format!(", {:.1} NM", entry.distance(s.position) / 6076.12),
                            21 + width as i32,
                            y + 12,
                            colour,
                        );
                    }
                    let speed = s.velocity[0].hypot(s.velocity[2]);
                    let eta = if speed >= 1. {
                        let seconds =
                            (nav.entries()[selected].distance(s.position) / speed).round() as u64;
                        format!("ETA {}:{:02}", seconds / 60, seconds % 60)
                    } else {
                        "ETA --:--".into()
                    };
                    text(&mut r, &eta, 41, 101);
                } else {
                    text(
                        &mut r,
                        if nav.airports_mode {
                            "NO SAFE AIRPORTS"
                        } else {
                            "NO WAYPOINTS"
                        },
                        6,
                        44,
                    );
                    text(
                        &mut r,
                        if nav.airports_mode {
                            "2 AIRPORTS"
                        } else {
                            "1 MISSION"
                        },
                        19,
                        68,
                    );
                    text(&mut r, "ETA --:--", 41, 101);
                }
            }
            // The flight model's own polygons (fitted top speeds included),
            // before weight scaling, so the window shows the limits the
            // aircraft flies to.
            1 => envelope::draw(
                &mut r,
                f,
                s.retail_envelopes(),
                s,
                self.envelope_mode,
                self.combat.as_ref(),
            ),
            4 => {
                let gunsight = self.combat.as_ref().and_then(|c| c.gunsight.as_ref());
                let targeting = self.combat.as_ref().and_then(|c| c.targeting.as_ref());
                let shown = self
                    .combat
                    .as_ref()
                    .and_then(|c| c.target.as_ref().map(|target| (target, &c.target_link)));
                if shown.is_some() || gunsight.is_some() || targeting.is_some() {
                    r.rect(0, 0, SCREEN.2, SCREEN.3, [185, 185, 185, 255]);
                    if self.camera_target == shown.map(|(target, _)| target.id)
                        && let Some(pixels) = self.cameras.get(&4)
                    {
                        let mut gray = pixels.clone();
                        crate::target_preview::monochrome(&mut gray);
                        // A 105 mm shot whites the sensor out for a moment; the
                        // overlay drawn after it stays readable.
                        crate::gun_flash::BLOOM.lift(&mut gray, 138, 114, self.sight_bloom);
                        r.sprite(
                            &Sprite {
                                width: 138,
                                height: 114,
                                rgba: gray,
                                glyphs: vec![],
                            },
                            0,
                            0,
                            SCREEN.2,
                            SCREEN.3,
                        );
                    }
                }
                if let Some(page) = gunsight {
                    gunsight::draw(&mut r, f, page, shown);
                } else if let Some(page) = targeting {
                    targeting::draw(&mut r, f, page, shown);
                } else if let Some((target, link)) = shown {
                    let ink = [20, 20, 20, 255];
                    let fit = |value: &str, limit: usize| {
                        let mut width = 0;
                        value
                            .chars()
                            .take_while(|ch| {
                                width += f.glyphs[usize::from(tore_formats::text::cp437_code(*ch))]
                                    .advance;
                                width <= limit
                            })
                            .collect::<String>()
                    };
                    let width = |value: &str| {
                        value
                            .glyph_codes()
                            .map(|ch| f.glyphs[ch as usize].advance as i32)
                            .sum::<i32>()
                    };
                    let label = fit(&tore_formats::text::upper(&target.name), 108);
                    r.text(f, &label, 1 + (119 - width(&label)) / 2, 3, ink);
                    let activity = fit(&target.activity, 119);
                    r.text(f, &activity, 1 + (119 - width(&activity)) / 2, 16, ink);
                    // The flight data link's lines sit under the activity.
                    let mut line = 28;
                    for text in link.tag.iter().chain(&link.state) {
                        let text = fit(text, 119);
                        r.text(f, &text, 1 + (119 - width(&text)) / 2, line, ink);
                        line += 11;
                    }
                    r.text(f, target.goal, 124, 3, ink);
                    if target.player_goal {
                        r.rect(124, 13, 6, 1, ink);
                    }
                    // Skill dots sit on the title bar, above the screen.
                    for dot in 0..target.skill.unwrap_or(0) {
                        r.rect(122 + i32::from(dot) * 4, -10, 2, 2, [230, 230, 230, 255]);
                    }
                    r.rect(133, 1, 4, 48, [240, 240, 240, 255]);
                    r.rect(134, 2, 2, 46, [0, 0, 0, 255]);
                    let filled = (target.damage * 46.).round() as i32;
                    r.rect(134, 48 - filled, 2, filled, [255, 255, 255, 255]);
                    let objective = match target.objective {
                        Some(crate::target_window::TargetObjective::Survive) => "Obj: Survive",
                        Some(crate::target_window::TargetObjective::Destroy) => "Obj: Destroy",
                        None => "",
                    };
                    r.text(f, objective, 1 + (134 - width(objective)) / 2, 90, ink);
                    r.text(f, &target.bearing, 1, 103, ink);
                    r.text(f, &target.metric, 136 - width(&target.metric), 103, ink);
                } else {
                    text(&mut r, "NO TARGET", 37, 52);
                }
            }
            2 | 3 => {
                if let Some(pixels) = self.cameras.get(&id) {
                    r.sprite(
                        &Sprite {
                            width: 138,
                            height: 114,
                            rgba: pixels.clone(),
                            glyphs: vec![],
                        },
                        0,
                        0,
                        SCREEN.2,
                        SCREEN.3,
                    );
                } else {
                    text(&mut r, "CAMERA LOADING", 19, 52);
                }
            }
            _ => {}
        }
        r
    }
}
/// The longest leading part of `text` that fits in `max` pixels of `font`.
/// Walks characters, not code page bytes, so accented names stay intact.
fn fit_width(font: &Font, text: &str, max: usize) -> String {
    let mut width = 0;
    text.chars()
        .take_while(|ch| {
            width += font.glyphs[usize::from(tore_formats::text::cp437_code(*ch))].advance;
            width <= max
        })
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rwr_blink_uses_fixed_simulation_ticks() {
        assert!(rwr_blink_on(0));
        assert!(rwr_blink_on(59));
        assert!(!rwr_blink_on(60));
        assert!(!rwr_blink_on(119));
        assert!(rwr_blink_on(120));
    }

    #[test]
    fn rwr_follows_the_radar_range_and_holds_at_50_miles() {
        let mut i = Instruments::default();
        // Flight start: RWR and radar both read 10 miles, and the weapon
        // envelope opens on the current-conditions (U) mode.
        assert_eq!(i.rwr_scale_nmi(), 10.);
        assert_eq!(i.controls().range_index, 1);
        assert_eq!(i.envelope_mode, envelope::Mode::Current);
        for (index, rwr) in [(0, 5.), (1, 10.), (2, 25.), (3, 50.), (4, 50.), (5, 50.)] {
            i.radar_range = index;
            assert_eq!(i.rwr_scale_nmi(), rwr);
            assert!(rwr <= tore_sim::sensors::RANGE_LADDER_NMI[index]);
        }
    }

    /// F117-7: the target camera window carries the aircraft's own sight name
    /// where it has one, `TARGET CAM` otherwise.
    #[test]
    fn the_target_page_title_is_the_aircraft_sight_name_when_it_has_one() {
        assert_eq!(target_page_title(None), "TARGET CAM");
        let mut combat = CombatReadout::default();
        assert_eq!(target_page_title(Some(&combat)), "TARGET CAM");
        combat.sight_title = tore_formats::aircraft::AircraftId::F117
            .sensor_names()
            .map(|names| names.sight);
        assert_eq!(target_page_title(Some(&combat)), "IRADS");
        // A weapon's seeker feed is the weapon's view, not the sight's.
        combat.targeting = Some(targeting::Page::lost_feed(1));
        assert_eq!(target_page_title(Some(&combat)), "TARGET CAM");
    }

    #[test]
    fn rwr_buttons_step_the_shared_range() {
        let mut i = Instruments::default();
        let rwr = i.pages.iter().position(|&p| p == 5).unwrap();
        let radar = i.pages.iter().position(|&p| p == 9).unwrap();
        assert!(i.control(rwr, 0));
        assert_eq!((i.radar_range, i.rwr_scale_nmi()), (0, 5.));
        assert!(i.control(rwr, 0));
        assert_eq!(i.radar_range, 0);
        let mut seen = vec![];
        for _ in 0..8 {
            assert!(i.control(rwr, 1));
            seen.push((i.radar_range, i.rwr_scale_nmi()));
        }
        // Past 50 the RWR buttons keep moving the radar out while the RWR
        // holds at its 50-mile maximum; the ladder stops at 150.
        assert_eq!(
            seen,
            [
                (1, 10.),
                (2, 25.),
                (3, 50.),
                (4, 50.),
                (5, 50.),
                (5, 50.),
                (5, 50.),
                (5, 50.)
            ]
        );
        assert!(i.control(rwr, 0));
        assert_eq!((i.radar_range, i.rwr_scale_nmi()), (4, 50.));
        // Radar buttons move the same setting the RWR reads.
        assert!(i.control(radar, 0));
        assert!(i.control(radar, 0));
        assert_eq!((i.radar_range, i.rwr_scale_nmi()), (2, 25.));
        i.step_range(-9);
        assert_eq!(i.radar_range, 0);
    }

    #[test]
    fn rwr_projection_distinguishes_range_quality() {
        assert_eq!(rwr_plot(0., Some(5.), 10., 48.), RwrPlot::Ranged(69, 31));
        assert_eq!(
            rwr_plot(std::f64::consts::FRAC_PI_2, None, 10., 48.),
            RwrPlot::BearingOnly {
                rim: (117, 55),
                inner: (113, 55)
            }
        );
        assert_eq!(
            rwr_plot(std::f64::consts::PI, Some(11.), 10., 48.),
            RwrPlot::Clipped {
                rim: (69, 103),
                inner: (69, 98)
            }
        );
        for scale in [5., 10., 20., 30., 50.] {
            for (bearing, expected) in [
                (0., (69, 7)),
                (std::f64::consts::FRAC_PI_2, (117, 55)),
                (std::f64::consts::PI, (69, 103)),
                (-std::f64::consts::FRAC_PI_2, (21, 55)),
            ] {
                assert_eq!(
                    rwr_plot(bearing, Some(scale), scale, 48.),
                    RwrPlot::Ranged(expected.0, expected.1)
                );
            }
        }
    }

    #[test]
    fn manual_rwr_symbols_have_distinct_synthetic_rasters() {
        fn pixels(kind: scope::EmitterKind) -> Vec<u8> {
            let mut raster = Raster::screen();
            draw_rwr_emitter(&mut raster, RwrPlot::Ranged(69, 55), kind, GREEN);
            raster.pixels
        }
        let ground = pixels(scope::EmitterKind::Ground);
        let friendly = pixels(scope::EmitterKind::FriendlyAircraft);
        let enemy = pixels(scope::EmitterKind::EnemyAircraft);
        let unknown = pixels(scope::EmitterKind::Unknown);
        assert_ne!(ground, friendly);
        assert_ne!(friendly, enemy);
        assert_ne!(enemy, unknown);
        assert_ne!(ground, unknown);
    }

    /// The centre of a button's click area, in flight-canvas coordinates.
    fn button(i: &Instruments, slot: usize, b: usize) -> (f64, f64) {
        let (x, y, w, h) = i.layout.rect(slot);
        (
            x as f64 + f64::from(BUTTON_X[b] + 15) * w as f64 / WIDTH as f64,
            y as f64 + f64::from(BUTTON_Y + 13) * h as f64 / HEIGHT as f64,
        )
    }
    #[test]
    fn nav_and_weapon_buttons_share_pointer_and_hardware_controls() {
        let mut i = Instruments::new(Layout::Large, Some(6));
        for button_id in 0..3 {
            let point = Some(button(&i, 0, button_id));
            i.pointer(point, true);
            assert!(i.pointer(point, false));
        }
        assert_eq!(i.navigation.pending, [0, 1, 2]);
        i.pages[0] = 8;
        assert!(i.control(0, 0));
        assert!(i.control(0, 1));
        assert_eq!(i.weapon_controls, [0, 1]);
        assert!(i.control(0, 2));
        assert_eq!(i.weapon_page, 0);
        i.combat = Some(CombatReadout {
            weapons: vec![("TEST".into(), 1, false); 7],
            ..Default::default()
        });
        assert!(i.control(0, 2));
        assert_eq!(i.weapon_page, 1);
        assert!(i.control(0, 2));
        assert_eq!(i.weapon_page, 0);
        assert!(!i.control(0, 3));
    }
    #[test]
    fn responsive_edges_and_right_hand_buttons_match_the_screen() {
        for size in [[640., 480.], [1920., 1080.], [2560., 1080.], [800., 1200.]] {
            for layout in [Layout::Large, Layout::Small] {
                let scale = (size[0] / 640f64).min(size[1] / 480.);
                let mut instruments = Instruments::new(layout, None);
                for slot in 0..layout.capacity() {
                    let (x, y, w, h) = layout.rect_on(slot, size);
                    assert!(x >= 8. * scale - 0.001 && y >= 8. * scale - 0.001);
                    assert!(
                        x + w <= size[0] - 8. * scale + 0.001
                            && y + h <= size[1] - 8. * scale + 0.001
                    );
                }
                let slot = if layout == Layout::Large { 2 } else { 4 };
                let (x, y, w, h) = layout.rect_on(slot, size);
                let point = Some((x + 33. * w / WIDTH as f64, y + 147. * h / HEIGHT as f64));
                instruments.screen_pointer(point, size, true);
                assert!(instruments.screen_pointer(point, size, false));
                assert_eq!(instruments.radar_range, 0);
                instruments.screen_pointer(point, size, true);
                assert!(!instruments.screen_pointer(
                    Some((size[0] - 1., size[1] - 1.)),
                    size,
                    false
                ));
            }
        }
    }
    #[test]
    fn scaled_buttons_require_matching_release_and_respect_margins() {
        for layout in [Layout::Large, Layout::Small] {
            let mut i = Instruments::new(layout, None);
            let minus = button(&i, 1, 0);
            let plus = button(&i, 1, 1);
            i.pointer(Some(minus), true);
            assert!(!i.pointer(Some(plus), false));
            assert_eq!(i.radar_range, tore_sim::sensors::DEFAULT_RANGE_INDEX);
            for _ in 0..10 {
                i.pointer(Some(minus), true);
                assert!(i.pointer(Some(minus), false));
            }
            assert_eq!(i.radar_range, 0);
            i.pointer(Some(minus), true);
            assert!(!i.pointer(Some((0., 479.)), false));
        }
    }
    #[test]
    fn layouts_stay_inside_margins_and_do_not_overlap() {
        for layout in [Layout::Large, Layout::Small] {
            for i in 0..layout.capacity() {
                let (x, y, w, h) = layout.rect(i);
                assert!(x >= 8 && y >= 8 && x + w <= 632 && y + h <= 472);
                for j in 0..i {
                    let (a, b, c, d) = layout.rect(j);
                    assert!(x >= a + c || a >= x + w || y >= b + d || b >= y + h);
                }
            }
        }
    }
    #[test]
    fn switching_preserves_each_layout_and_cancels_pending_clicks() {
        let mut i = Instruments::default();
        i.toggle(1);
        assert_eq!(i.pages, [5, 9, 4, 1]);
        let large = i.pages.clone();
        i.pressed = Some((0, 0));
        i.toggle_layout();
        assert!(i.pressed.is_none());
        assert_eq!(i.pages.len(), 6);
        i.toggle(2);
        let small = i.pages.clone();
        i.toggle_layout();
        assert_eq!(i.pages, large);
        i.toggle_layout();
        assert_eq!(i.pages, small);
        for page in 0..10 {
            i.toggle(page);
            assert!(i.pages.len() <= 6);
        }
    }

    /// A full set of windows without the target camera, in `layout`.
    fn full_without_target(layout: Layout) -> Instruments {
        let mut i = Instruments::new(layout, None);
        i.toggle(TARGET_PAGE);
        i.toggle(1);
        assert_eq!(i.pages.len(), layout.capacity());
        assert!(!i.pages.contains(&TARGET_PAGE));
        i
    }

    #[test]
    fn the_popup_sits_where_john_asked_and_clear_of_every_window() {
        // John 2026-10-12: small windows, all six active: top right; large
        // windows: to the left of the right window.
        assert_eq!(Layout::Small.rect(6), (536, 8, 96, 95));
        let (x, y, w, _) = Layout::Large.rect(4);
        let right = Layout::Large.rect(3);
        assert_eq!((x + w + 8, y), (right.0, right.1));
        for layout in [Layout::Large, Layout::Small] {
            let capacity = layout.capacity();
            let (x, y, w, h) = layout.rect(capacity);
            assert!(x >= 8 && y >= 8 && x + w <= 632 && y + h <= 472);
            for j in 0..capacity {
                let (a, b, c, d) = layout.rect(j);
                assert!(x >= a + c || a >= x + w || y >= b + d || b >= y + h);
            }
            // On any canvas it hugs the same edges the other windows do.
            for size in
                [[640., 480.], [1920., 1080.], [3440., 1440.], [1024., 768.]] as [[f64; 2]; 4]
            {
                let scale = (size[0] / 640.).min(size[1] / 480.);
                let (px, py, pw, ph) = layout.rect_on(capacity, size);
                assert!((py - 8. * scale).abs() < 1e-9 && (pw - w as f64 * scale).abs() < 1e-9);
                assert!(px + pw <= size[0] && py + ph <= size[1]);
                assert!((size[0] - (px + pw) - (640 - x - w) as f64 * scale).abs() < 1e-9);
                for j in 0..capacity {
                    let (a, b, c, d) = layout.rect_on(j, size);
                    assert!(
                        px >= a + c - 1e-9
                            || a >= px + pw - 1e-9
                            || py >= b + d - 1e-9
                            || b >= py + ph - 1e-9,
                        "{layout:?} {size:?} slot {j}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_seeker_launch_pops_the_target_camera_up_when_every_slot_is_taken() {
        for layout in [Layout::Large, Layout::Small] {
            let mut i = full_without_target(layout);
            let before = i.pages.clone();
            assert!(i.open_for_seeker());
            // Nothing was closed to make room; the window is the last slot.
            assert_eq!(i.pages.len(), layout.capacity() + 1);
            assert_eq!(i.pages[..layout.capacity()], before[..]);
            assert_eq!(i.pages.last(), Some(&TARGET_PAGE));
            assert!(i.popup_shown() && i.seeker_opened);
            assert_eq!(
                i.screen_rect(layout.capacity(), [640., 480.]),
                layout.rect_on(layout.capacity(), [640., 480.])
            );
            // The view ends: the windows are as they were.
            i.close_for_seeker();
            assert_eq!(i.pages, before);
            assert!(!i.popup_shown() && !i.seeker_opened);
        }
    }

    #[test]
    fn a_seeker_launch_takes_a_free_slot_before_it_pops_up() {
        // Agent decision: with a slot free the window goes in it.
        let mut i = Instruments::new(Layout::Large, Some(9));
        assert!(i.open_for_seeker());
        assert_eq!(i.pages, [9, TARGET_PAGE]);
        assert!(!i.popup_shown());
        i.close_for_seeker();
        assert_eq!(i.pages, [9]);
    }

    #[test]
    fn an_open_target_camera_stays_open_after_the_seeker_view() {
        let mut i = Instruments::default();
        assert!(i.pages.contains(&TARGET_PAGE));
        let before = i.pages.clone();
        assert!(!i.open_for_seeker());
        assert!(!i.seeker_opened);
        i.close_for_seeker();
        assert_eq!(i.pages, before);
    }

    #[test]
    fn the_player_can_still_close_open_and_clear_the_window() {
        let mut i = full_without_target(Layout::Large);
        let before = i.pages.clone();
        // Closed by hand during the view: it stays closed.
        i.open_for_seeker();
        i.toggle(TARGET_PAGE);
        assert_eq!(i.pages, before);
        assert!(!i.seeker_opened);
        i.close_for_seeker();
        assert_eq!(i.pages, before);
        // Clear designation keeps it as the player's own.
        i.open_for_seeker();
        i.keep_seeker_window();
        i.close_for_seeker();
        assert_eq!(i.pages.len(), 5);
        assert_eq!(i.pages.last(), Some(&TARGET_PAGE));
        // A kept pop-up is not saved in the preferences' choice.
        assert_eq!(i.chosen_pages(), before);
        // The player closes it with the key.
        i.toggle(TARGET_PAGE);
        assert_eq!(i.pages, before);
    }

    #[test]
    fn toggling_other_windows_with_the_popup_up_leaves_it_in_place() {
        let mut i = full_without_target(Layout::Large);
        i.open_for_seeker();
        let oldest = i.pages[0];
        // Opening a window the popup's layout lacks replaces the oldest
        // regular one, and the popup stays last.
        let new = (0..10).find(|p| !i.pages.contains(p)).unwrap();
        i.toggle(new);
        assert_eq!(i.pages.len(), 5);
        assert!(!i.pages.contains(&oldest));
        assert_eq!(i.pages[3], new);
        assert_eq!(i.pages.last(), Some(&TARGET_PAGE));
        // Closing a regular window frees a slot: the camera takes it.
        i.toggle(new);
        assert_eq!(i.pages.len(), 4);
        assert!(i.pages.contains(&TARGET_PAGE) && i.seeker_opened);
        i.close_for_seeker();
        assert!(!i.pages.contains(&TARGET_PAGE));
    }

    #[test]
    fn switching_layouts_during_the_view_reopens_the_window_in_the_new_one() {
        let mut i = full_without_target(Layout::Large);
        let large = i.pages.clone();
        i.other_pages = vec![7, 5, 6, 9, 8, 1];
        let small = i.other_pages.clone();
        i.open_for_seeker();
        i.toggle_layout();
        // The small layout is full too, so the camera pops up there; the
        // large choice was not disturbed.
        assert_eq!(i.layout, Layout::Small);
        assert!(i.popup_shown() && i.seeker_opened);
        assert_eq!(i.other_pages, large);
        // The view ends: the small windows are as they were.
        i.close_for_seeker();
        assert_eq!(i.pages, small);
        i.toggle_layout();
        assert_eq!(i.pages, large);
    }

    #[test]
    fn a_kept_popup_does_not_follow_a_layout_change() {
        let mut i = full_without_target(Layout::Large);
        i.open_for_seeker();
        i.keep_seeker_window();
        let large = i.chosen_pages();
        i.toggle_layout();
        assert_eq!(i.other_pages, large);
        assert!(!i.popup_shown());
    }

    #[test]
    fn the_popup_stays_below_the_weapon_diagnostic_panel() {
        let mut i = full_without_target(Layout::Large);
        i.open_for_seeker();
        let size = [640., 480.];
        let normal = i.screen_rect(4, size);
        i.weapon_debug = true;
        let moved = i.screen_rect(4, size);
        assert_eq!((moved.0, moved.1 - normal.1), (normal.0, 104.));
        // Hit testing still maps the shifted window onto its raster.
        let (x, y, w, h) = moved;
        assert_eq!(
            i.canvas_point(Some((x + w / 2., y + h / 2.)), size),
            Some((
                (Layout::Large.rect(4).0 + Layout::Large.rect(4).2 / 2) as f64,
                (Layout::Large.rect(4).1 + Layout::Large.rect(4).3 / 2) as f64
            ))
        );
    }
}

#[cfg(test)]
mod frame_tests {
    use super::*;
    use tore_formats::{font::Glyph, hud::Hud};

    /// Synthetic 81x80 frame: every pixel a different mix of indices 0..64.
    fn panel() -> Pic {
        Pic {
            width: 81,
            height: 80,
            pixels: (0..81 * 80)
                .map(|i| ((i * 7 + i / 81) % 64) as u8)
                .collect(),
            mask: vec![true; 81 * 80],
            palette: vec![],
            glyphs: vec![],
        }
    }
    /// Glyphs light only their top-left cell pixel, so label placement is exact.
    fn font(advance: impl Fn(u8) -> usize, ink: bool) -> Font {
        Font {
            height: 10,
            glyphs: (0..=255u8)
                .map(|ch| Glyph {
                    advance: advance(ch),
                    pixels: if ink { vec![(0, 0)] } else { vec![] },
                })
                .collect(),
        }
    }
    fn hud() -> Hud {
        Hud {
            primary_color: 40,
            panel: Some("~ab_p".into()),
            title_color: 39,
            button_color: 19,
            press_color: 4,
        }
    }
    fn palette(shift: u8) -> [[u8; 3]; 256] {
        std::array::from_fn(|i| {
            let i = i as u8;
            [i.wrapping_add(shift), 255 - i, i / 2]
        })
    }
    fn rgba(c: [u8; 3]) -> [u8; 4] {
        [c[0], c[1], c[2], 255]
    }
    fn inside_screen(x: i32, y: i32) -> bool {
        (SCREEN.0..SCREEN.0 + SCREEN.2).contains(&x) && (SCREEN.1..SCREEN.1 + SCREEN.3).contains(&y)
    }

    #[test]
    fn a_truncated_weapon_name_keeps_its_accented_letters() {
        let f = font(|_| 5, false);
        assert_eq!(fit_width(&f, "Berëzovka", 80), "Berëzovka");
        assert_eq!(fit_width(&f, "Berëzovka", 20), "Berë");
    }
    #[test]
    fn frame_fills_the_window_at_double_size_through_the_live_palette() {
        let panel = panel();
        let blank = font(|_| 5, false);
        for shift in [0, 90] {
            let i = Instruments {
                palette: palette(shift),
                ..Default::default()
            };
            let r = i.window(9, &panel, &blank, &hud());
            for y in 0..HEIGHT as i32 {
                for x in 0..WIDTH as i32 {
                    let expected = if inside_screen(x, y) {
                        CRT_SCREEN
                    } else {
                        let index = panel.pixels[(y / 2 * 81 + x / 2) as usize];
                        rgba(i.palette[usize::from(index)])
                    };
                    assert_eq!(r.at(x - SCREEN.0, y - SCREEN.1), expected, "{x},{y}");
                }
            }
        }
    }

    #[test]
    fn green_pages_get_the_crt_tint_and_picture_pages_stay_black() {
        let (panel, blank) = (panel(), font(|_| 5, false));
        let i = Instruments::default();
        for id in 0..10 {
            let r = i.window(id, &panel, &blank, &hud());
            let expected = if (1..=4).contains(&id) {
                [0, 0, 0, 255]
            } else {
                CRT_SCREEN
            };
            for (x, y) in [(0, 0), (137, 113), (69, 57)] {
                assert_eq!(r.at(x, y), expected, "page {id}");
            }
        }
        // Faint: dark, and green is the strongest channel.
        assert!(CRT_SCREEN[1] > CRT_SCREEN[0] && CRT_SCREEN[1] > CRT_SCREEN[2]);
        assert!(CRT_SCREEN[..3].iter().all(|c| *c < 32));
    }

    #[test]
    fn title_number_and_letters_sit_at_the_spec_positions_in_hud_colours() {
        // Advances chosen so ENVELOPE is 51 pixels wide, as in WIN11.
        let advance = |ch| match ch {
            b'N' | b'V' | b'O' | b'P' => 6,
            _ => 5,
        };
        let f = font(advance, true);
        let i = Instruments {
            palette: palette(0),
            pages: vec![1],
            ..Default::default()
        };
        let r = i.window(1, &panel(), &f, &hud());
        let at = |x, y| r.at(x - SCREEN.0, y - SCREEN.1);
        let title = rgba(i.palette[39]);
        assert_eq!(label_width(&f, "ENVELOPE"), 51);
        // Centred on x = 81 with one blank pixel between glyphs, top at y = 6.
        let mut x = 56;
        for ch in b"ENVELOPE" {
            assert_eq!(at(x, 6), title);
            x += advance(*ch) as i32 + 1;
        }
        // The page number is centred on x = 28.
        assert_eq!(at(26, 6), title);
        // U, A and C centred on each button's x + 16, top at y + 8.
        let letter = rgba(i.palette[19]);
        for left in [18, 48, 78] {
            assert_eq!(at(left + 14, 142), letter);
        }
        // The fourth Envelope button has no letter: the frame shows through.
        let index = panel().pixels[142 / 2 * 81 + 122 / 2];
        assert_eq!(at(122, 142), rgba(i.palette[usize::from(index)]));
    }

    #[test]
    fn a_held_button_shows_the_press_square_over_its_letter() {
        let f = font(|_| 5, true);
        let mut i = Instruments {
            palette: palette(0),
            pages: vec![7, 9],
            ..Default::default()
        };
        i.pressed = Some((1, 2));
        let r = i.window(9, &panel(), &f, &hud());
        let at = |x, y| r.at(x - SCREEN.0, y - SCREEN.1);
        let press = rgba(i.palette[4]);
        for y in 140..154 {
            for x in 88..102 {
                assert_eq!(at(x, y), press, "{x},{y}");
            }
        }
        for (x, y) in [(87, 140), (102, 153), (95, 139), (95, 154)] {
            let index = panel().pixels[(y / 2 * 81 + x / 2) as usize];
            assert_eq!(at(x, y), rgba(i.palette[usize::from(index)]), "{x},{y}");
        }
        // Other buttons keep their letters; another page's press shows nothing.
        assert_eq!(at(32, 142), rgba(i.palette[19]));
        let other = i.window(7, &panel(), &f, &hud());
        for (x, y) in [(88, 140), (95, 147), (101, 153)] {
            let index = panel().pixels[(y / 2 * 81 + x / 2) as usize];
            let frame = rgba(i.palette[usize::from(index)]);
            assert_eq!(other.at(x - SCREEN.0, y - SCREEN.1), frame);
        }
    }

    #[test]
    fn long_titles_are_shortened_with_an_ellipsis_to_98_pixels() {
        let f = font(|_| 10, true);
        assert_eq!(fit_title(&f, "RADAR"), "RADAR");
        let fitted = fit_title(&f, "OTHER VIEW");
        assert_eq!(fitted, "OTHER ...");
        assert!(label_width(&f, &fitted) <= TITLE_MAX_WIDTH);
        assert!(label_width(&f, "OTHER V...") > TITLE_MAX_WIDTH);
    }

    #[test]
    fn button_click_areas_are_30_by_26_along_the_bottom() {
        for (b, left) in BUTTON_X.iter().enumerate() {
            let left = f64::from(*left);
            assert_eq!(button_at(left, 134.), Some(b));
            assert_eq!(button_at(left + 29.9, 159.9), Some(b));
        }
        for (x, y) in [(17.9, 140.), (138., 140.), (30., 133.9), (30., 160.)] {
            assert_eq!(button_at(x, y), None, "{x},{y}");
        }
        // Buttons still work through the scaled window in both layouts.
        for layout in [Layout::Large, Layout::Small] {
            let mut i = Instruments::new(layout, Some(9));
            let (x, y, w, h) = layout.rect(0);
            let at = |rx: f64, ry: f64| {
                Some((
                    f64::from(x) + rx * f64::from(w) / WIDTH as f64,
                    f64::from(y) + ry * f64::from(h) / HEIGHT as f64,
                ))
            };
            i.pointer(at(110., 150.), true);
            assert!(i.pointer(at(110., 150.), false));
            assert!(i.history);
        }
    }
}

#[cfg(test)]
mod picking_tests {
    use super::*;
    fn contact(id: u32, bearing_rad: f64, distance_ft: f64) -> scope::Contact {
        scope::Contact {
            id,
            bearing_rad,
            distance_ft,
            heading_rad: Some(0.),
            track_eligible: true,
            destroyed: false,
            selected: false,
            acquired: false,
            stale: false,
            trail: vec![],
            symbol: tore_sim::sensors::GroundSymbol::Square,
            wide_bars: true,
        }
    }
    fn readout(contacts: Vec<scope::Contact>) -> CombatReadout {
        CombatReadout {
            scope: scope::Scope {
                range_nmi: 10.,
                operating: true,
                contacts,
                ..Default::default()
            },
            ..Default::default()
        }
    }
    /// Screen position of one drawn contact, through the same projection and
    /// panel rectangle the renderer uses.
    fn point(i: &Instruments, slot: usize, c: &scope::Contact, size: [f64; 2]) -> (f64, f64) {
        let (rx, ry) = project(c.bearing_rad, c.distance_ft, 10.).expect("drawn contact");
        let (x, y, w, h) = i.screen_rect(slot, size);
        let (rx, ry) = (rx + f64::from(SCREEN.0), ry + f64::from(SCREEN.1));
        (x + rx * w / WIDTH as f64, y + ry * h / HEIGHT as f64)
    }
    #[test]
    fn a_click_designates_the_drawn_contact_in_both_layouts_and_at_every_size() {
        for layout in [Layout::Large, Layout::Small] {
            let mut i = Instruments::new(layout, None);
            let slot = i.pages.iter().position(|p| *p == 9).expect("radar page");
            for size in [[640., 480.], [1920., 1080.], [2560., 1080.], [800., 1200.]] {
                i.combat = Some(readout(vec![
                    contact(4, -0.4, 20_000.),
                    contact(7, 0.4, 40_000.),
                ]));
                let target = i.combat.as_ref().expect("readout").scope.contacts[1].clone();
                let hit = point(&i, slot, &target, size);
                let p = Some(hit);
                i.screen_pointer(p, size, true);
                assert!(i.screen_pointer(p, size, false));
                assert_eq!(i.designation.take(), Some(7));
                // An empty click leaves the designation alone.
                let empty = Some((hit.0, hit.1 - 40.));
                i.screen_pointer(empty, size, true);
                i.screen_pointer(empty, size, false);
                assert_eq!(i.designation.take(), None);
                // A press that is released elsewhere selects nothing.
                i.screen_pointer(p, size, true);
                i.screen_pointer(empty, size, false);
                assert_eq!(i.designation.take(), None);
            }
        }
    }
    #[test]
    fn hover_marks_the_contact_a_click_would_designate() {
        let mut i = Instruments::new(Layout::Large, None);
        let slot = i.pages.iter().position(|p| *p == 9).expect("radar page");
        let size = [1280., 960.];
        i.combat = Some(readout(vec![contact(5, 0.3, 30_000.)]));
        let target = i.combat.as_ref().expect("readout").scope.contacts[0].clone();
        let hit = point(&i, slot, &target, size);
        i.hover(Some(hit), size);
        assert_eq!(i.hovered, Some(5));
        assert!(i.crosshair.is_some());
        i.hover(Some((hit.0, hit.1 - 40.)), size);
        assert_eq!(i.hovered, None);
        i.hover(None, size);
        assert_eq!(i.hovered, None);
        assert_eq!(i.crosshair, None);
        // Hovering never designates by itself.
        assert_eq!(i.designation, None);
        i.hover(Some(hit), size);
        i.cancel_press();
        assert_eq!(i.hovered, None);
    }
    #[test]
    fn top_right_scope_picking_follows_reserved_debug_space() {
        let mut i = Instruments {
            pages: vec![7, 5, 4, 9],
            combat: Some(readout(vec![contact(5, 0.3, 30_000.)])),
            ..Default::default()
        };
        // The diagnostic panel is hidden by default and reserves no space.
        assert!(!i.weapon_debug);
        let target = i.combat.as_ref().unwrap().scope.contacts[0].clone();
        for debug in [false, true] {
            i.weapon_debug = debug;
            for size in [[1280f64, 720.], [720., 1000.]] {
                let scale = (size[0] / 640.).min(size[1] / 480.);
                let normal = Layout::Large.rect_on(3, size);
                let shift = if debug { 104. * scale } else { 0. };
                assert_eq!(i.screen_rect(3, size).1, normal.1 + shift);
                let hit = point(&i, 3, &target, size);
                i.hover(Some(hit), size);
                assert_eq!(i.hovered, Some(5));
                assert!(i.crosshair.is_some());
                i.screen_pointer(Some(hit), size, true);
                i.screen_pointer(Some(hit), size, false);
                assert_eq!(i.designation.take(), Some(5));
            }
        }
    }
    #[test]
    fn equal_distance_ties_resolve_by_stable_identity_and_stale_plots_never_pick() {
        let mut i = Instruments::new(Layout::Large, None);
        let slot = i.pages.iter().position(|p| *p == 9).expect("radar page");
        let size = [640., 480.];
        let mut overlapping = readout(vec![contact(9, 0., 20_000.), contact(3, 0., 20_000.)]);
        let p = Some(point(
            &i,
            slot,
            &overlapping.scope.contacts[0].clone(),
            size,
        ));
        overlapping.scope.contacts[0].stale = false;
        i.combat = Some(overlapping);
        i.screen_pointer(p, size, true);
        assert!(i.screen_pointer(p, size, false));
        assert_eq!(i.designation.take(), Some(3));
        let mut stale = readout(vec![contact(3, 0., 20_000.)]);
        stale.scope.contacts[0].stale = true;
        i.combat = Some(stale);
        i.screen_pointer(p, size, true);
        assert!(!i.screen_pointer(p, size, false));
        assert_eq!(i.designation.take(), None);
    }
    #[test]
    fn a_contact_beyond_the_plotted_range_is_neither_drawn_nor_picked() {
        assert!(project(0., 10. * 6076., 10.).is_some());
        assert!(project(0., 10.1 * 6076., 10.).is_none());
        assert!(project(std::f64::consts::PI, 1000., 10.).is_none());
        assert!(project(0., 1000., 0.).is_none());
    }
}

#[cfg(test)]
mod input_selection_tests {
    use super::*;
    #[test]
    fn logical_focus_uses_existing_buttons_without_changing_pages_or_rasters() {
        let mut i = Instruments::default();
        let pages = i.pages.clone();
        assert!(i.select(1));
        assert!(i.control(i.selected, 0));
        assert_eq!(i.radar_range, 0);
        assert!(i.cycle_selection(1));
        assert!(i.control(i.selected, 2));
        assert_eq!(i.channel, 1);
        assert!(i.control(i.selected, 3));
        assert!(i.history);
        assert!(!i.control(0, 3));
        assert!(!i.select(5));
        assert_eq!(i.pages, pages);
        i.toggle_layout();
        assert!(i.select(5));
        assert!(i.cycle_selection(1));
        assert_eq!(i.selected, 0);
        i.pages.clear();
        assert!(!i.cycle_selection(1));
        assert!(!i.control(0, 0));
    }
}

/// The flight data link's cues on the radar page and the target window,
/// rendered through the page rasters (docs/DATALINK.md, "What the player
/// sees"), headless like every page raster.
#[cfg(test)]
mod link_cue_tests {
    use super::*;
    use std::collections::BTreeSet;
    use tore_formats::font::Glyph;

    fn airframe() -> Airframe {
        let mut airframe = crate::combat_view::render_hash_tests::hornet_airframe(false);
        // Every letter and digit is a solid 5x7 block with an advance of 6, so
        // where a cue draws is easy to find.
        airframe.font = Font {
            height: 7,
            glyphs: (0..256)
                .map(|character| Glyph {
                    advance: 6,
                    pixels: if character == 32 {
                        vec![]
                    } else {
                        (0..7).flat_map(|y| (0..5).map(move |x| (x, y))).collect()
                    },
                })
                .collect(),
        };
        airframe.panel = Pic {
            width: 81,
            height: 80,
            pixels: vec![0; 81 * 80],
            mask: vec![true; 81 * 80],
            palette: Vec::new(),
            glyphs: Vec::new(),
        };
        airframe
    }

    #[test]
    fn lighting_preserves_screen_colours_and_dims_the_complete_instrument() {
        let h = airframe();
        let state = h.start(&tore_world::test_support::terrain());
        let mut panels = Instruments {
            palette: [[90, 100, 110]; 256],
            ..Default::default()
        };
        let plain = panels.page(7, &h, &state);
        assert_eq!(plain.pixels, panels.unlit_page(7, &h, &state).pixels);
        let key = panels.page_key(7, &state);
        panels.flood = 0.6;
        assert_ne!(key, panels.page_key(7, &state));
        let flooded = panels.page(7, &h, &state);
        let mut changed = 0;
        for (at, (before, after)) in plain
            .pixels
            .chunks_exact(4)
            .zip(flooded.pixels.chunks_exact(4))
            .enumerate()
        {
            let (x, y) = ((at % WIDTH) as i32, (at / WIDTH) as i32);
            if x >= SCREEN.0 && x < SCREEN.0 + SCREEN.2 && y >= SCREEN.1 && y < SCREEN.1 + SCREEN.3
            {
                assert_eq!(before, after, "flood reached display at {x},{y}");
            } else if before != after {
                changed += 1;
            }
        }
        assert!(changed > 100);
        panels.flood = 0.;
        panels.ambient = 0.065;
        let ambient_key = panels.page_key(7, &state);
        let dark = panels.page(7, &h, &state);
        for (at, (before, after)) in plain
            .pixels
            .chunks_exact(4)
            .zip(dark.pixels.chunks_exact(4))
            .enumerate()
        {
            let (x, y) = ((at % WIDTH) as i32, (at / WIDTH) as i32);
            if x >= SCREEN.0 && x < SCREEN.0 + SCREEN.2 && y >= SCREEN.1 && y < SCREEN.1 + SCREEN.3
            {
                assert_eq!(before, after, "ambient reached emissive display at {x},{y}");
            } else {
                assert!(after[0] <= before[0] && after[1] <= before[1] && after[2] <= before[2]);
                assert_eq!(before[3], after[3]);
            }
        }
        assert_ne!(dark.pixels, plain.pixels);
        panels.ambient = 1.;
        assert_ne!(ambient_key, panels.page_key(7, &state));
        panels.light_gain = 0.5;
        let dim = panels.page(7, &h, &state);
        for (before, after) in plain.pixels.chunks_exact(4).zip(dim.pixels.chunks_exact(4)) {
            assert_eq!(
                after[..3],
                before[..3].iter().map(|c| c / 2).collect::<Vec<_>>()
            );
            assert_eq!(before[3], after[3]);
        }
    }

    fn marked_contact(id: u32) -> scope::Contact {
        scope::Contact {
            id,
            bearing_rad: 0.,
            distance_ft: 5. * tore_sim::sensors::FEET_PER_NAUTICAL_MILE,
            heading_rad: None,
            track_eligible: true,
            destroyed: false,
            selected: false,
            acquired: false,
            stale: false,
            trail: vec![],
            symbol: tore_sim::sensors::GroundSymbol::Square,
            wide_bars: true,
        }
    }

    /// Where a 10-mile scope draws a contact at bearing 0 and 5 miles, in
    /// window pixels.
    fn contact_point() -> (i32, i32) {
        let (x, y) = project(0., 5. * tore_sim::sensors::FEET_PER_NAUTICAL_MILE, 10.).unwrap();
        (x as i32 + SCREEN.0, y as i32 + SCREEN.1)
    }

    fn render(page: u8, combat: CombatReadout) -> Raster {
        let airframe = airframe();
        let state = airframe.start(&tore_world::test_support::terrain());
        let mut panels = Instruments::new(Layout::Large, None);
        panels.palette = airframe.palette;
        panels.combat = Some(combat);
        panels.page(page, &airframe, &state)
    }

    fn scope_with(
        tick: u64,
        contacts: Vec<scope::Contact>,
        marks: Vec<scope::LinkMarks>,
        remote: Vec<scope::RemoteTrack>,
    ) -> CombatReadout {
        CombatReadout {
            scope: scope::Scope {
                tick,
                channel: "RADAR",
                range_nmi: 10.,
                operating: true,
                contacts,
                marks,
                remote,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    /// The window pixels where `a` differs from `b`.
    fn differing(a: &Raster, b: &Raster) -> BTreeSet<(i32, i32)> {
        a.pixels
            .chunks_exact(4)
            .zip(b.pixels.chunks_exact(4))
            .enumerate()
            .filter(|(_, (x, y))| x != y)
            .map(|(i, _)| ((i % WIDTH) as i32, (i / WIDTH) as i32))
            .collect()
    }

    fn marks() -> scope::LinkMarks {
        scope::LinkMarks {
            id: 1,
            locked_by: vec![2, 3, 4],
            assigned_to: vec![2],
            assigned: Some(false),
        }
    }

    #[test]
    fn flightmates_numbers_sit_beside_the_contact_and_the_assignment_diamond_blinks() {
        let (x, y) = contact_point();
        let plain = render(9, scope_with(0, vec![marked_contact(1)], vec![], vec![]));
        let lit = |tick: u64, assigned: Option<bool>| {
            let marks = scope::LinkMarks {
                assigned,
                ..marks()
            };
            let drawn = render(
                9,
                scope_with(tick, vec![marked_contact(1)], vec![marks], vec![]),
            );
            differing(&drawn, &plain)
        };
        let on = lit(0, Some(false));
        // The numbers: "23+" to the right (two numbers, then a plus), "2" to
        // the left, each a solid block of seven rows centred on the square.
        let right: Vec<i32> = on
            .iter()
            .filter(|(px, _)| *px >= x + 9)
            .map(|(px, _)| *px)
            .collect();
        assert_eq!(
            (right.iter().min(), right.iter().max()),
            (Some(&(x + 9)), Some(&(x + 9 + 3 * 6 - 2))),
            "three glyphs"
        );
        assert!(
            on.iter()
                .filter(|(px, _)| *px >= x + 9)
                .all(|(_, py)| (y - 3..y + 4).contains(py))
        );
        let left: Vec<i32> = on
            .iter()
            .filter(|(px, _)| *px <= x - 8)
            .map(|(px, _)| *px)
            .collect();
        assert_eq!(
            (left.iter().min(), left.iter().max()),
            (Some(&(x - 14)), Some(&(x - 10))),
            "one glyph"
        );
        // The diamond is lit in the first half second and dark in the second,
        // until the assignment is acknowledged, then it is steady.
        let diamond = [(x + 5, y), (x - 5, y), (x, y - 5), (x, y + 5)];
        for tick in [0, 59, 120] {
            assert!(
                diamond.iter().all(|p| lit(tick, Some(false)).contains(p)),
                "tick {tick}"
            );
        }
        for tick in [60, 119, 180] {
            assert!(
                diamond.iter().all(|p| !lit(tick, Some(false)).contains(p)),
                "tick {tick}"
            );
        }
        for tick in [0, 60, 119] {
            assert!(
                diamond.iter().all(|p| lit(tick, Some(true)).contains(p)),
                "tick {tick}"
            );
        }
        // A target nobody assigned to the player has no diamond.
        assert!(diamond.iter().all(|p| !lit(0, None).contains(p)));
    }

    #[test]
    fn a_remote_track_is_a_hollow_peach_square_with_its_marks() {
        let (x, y) = contact_point();
        let track = scope::RemoteTrack {
            id: 9,
            bearing_rad: 0.,
            distance_ft: 5. * tore_sim::sensors::FEET_PER_NAUTICAL_MILE,
        };
        let plain = render(9, scope_with(0, vec![], vec![], vec![]));
        let bare = render(9, scope_with(0, vec![], vec![], vec![track]));
        let drawn = differing(&bare, &plain);
        let square: BTreeSet<(i32, i32)> = (-2..=2)
            .flat_map(|dx: i32| (-2..=2).map(move |dy: i32| (dx, dy)))
            .filter(|(dx, dy): &(i32, i32)| dx.abs() == 2 || dy.abs() == 2)
            .map(|(dx, dy)| (x + dx, y + dy))
            .collect();
        assert_eq!(drawn, square, "a hollow 5 by 5 square");
        for (px, py) in &square {
            assert_eq!(
                bare.pixels[(*py as usize * WIDTH + *px as usize) * 4..][..4],
                PEACH
            );
        }
        // Its marks are peach too.
        let mut with_marks = marks();
        with_marks.id = 9;
        with_marks.assigned = None;
        let marked = render(9, scope_with(0, vec![], vec![with_marks], vec![track]));
        let extra: Vec<(i32, i32)> = differing(&marked, &bare).into_iter().collect();
        assert!(!extra.is_empty());
        for (px, py) in extra {
            assert_eq!(
                marked.pixels[(py as usize * WIDTH + px as usize) * 4..][..4],
                PEACH
            );
        }
        // Past the scope's range it is not drawn.
        let far = scope::RemoteTrack {
            distance_ft: 11. * tore_sim::sensors::FEET_PER_NAUTICAL_MILE,
            ..track
        };
        let beyond = render(9, scope_with(0, vec![], vec![], vec![far]));
        assert!(differing(&beyond, &plain).is_empty());
    }

    fn window(tag: Option<&str>, state: &[&str]) -> CombatReadout {
        CombatReadout {
            target: Some(crate::target_window::Readout {
                id: 7,
                name: "F/A-18D HORNET".into(),
                damage: 0.,
                bearing: "12:00".into(),
                metric: "10.0 NM".into(),
                objective: None,
                activity: "ENGAGE".into(),
                goal: "A",
                player_goal: false,
                skill: None,
            }),
            target_link: TargetLink {
                tag: tag.map(str::to_string),
                state: state.iter().map(|line| line.to_string()).collect(),
            },
            ..Default::default()
        }
    }

    #[test]
    fn the_target_window_gets_a_tag_and_a_state_under_the_activity() {
        let plain = render(4, window(None, &[]));
        // "ASSIGNED TO 2" is 13 glyphs, 78 pixels wide, centred under the
        // activity line at row 28 of the screen.
        let tagged = differing(&render(4, window(Some("ASSIGNED TO 2"), &[])), &plain);
        let rows: BTreeSet<i32> = tagged.iter().map(|(_, y)| *y - SCREEN.1).collect();
        assert_eq!(rows, (28..35).collect());
        let columns: Vec<i32> = tagged.iter().map(|(x, _)| *x - SCREEN.0).collect();
        // The space is blank, so the first and last glyph set the extent.
        assert_eq!(*columns.iter().min().unwrap(), 1 + (119 - 78) / 2);
        // A mate's state follows, a line each, eleven pixels apart.
        let both = differing(
            &render(4, window(Some("2 LOCKED"), &["FUEL BINGO", "GUNS ONLY"])),
            &plain,
        );
        let rows: BTreeSet<i32> = both.iter().map(|(_, y)| *y - SCREEN.1).collect();
        assert_eq!(rows, (28..35).chain(39..46).chain(50..57).collect());
        // Nothing above the tag moves, and a window with no link lines is the
        // window it was.
        assert!(rows.iter().all(|row| *row >= 28));
        assert!(differing(&render(4, window(None, &[])), &plain).is_empty());
    }

    /// The readout of a scene the player's radar holds one contact of, with
    /// the link as given, through the same builder the flight screen uses.
    fn scene(radar: bool, linked: bool) -> CombatReadout {
        use tore_world::readout::{LinkAssigned, LinkMark, LinkMate, LinkReadout, LinkTrack};
        let (combat, flight) = tore_world::combat::fixtures::loaded([1, 1]);
        let mut ro = combat
            .cockpit_readout(
                combat.own_id(),
                crate::combat::launcher(&flight),
                None,
                None,
            )
            .expect("the fixture's plane has an ownship");
        ro.sensors.available = [true; 3];
        ro.sensors.operating = [true; 3];
        let ahead = [
            flight.position[0],
            flight.position[1],
            flight.position[2] + 30_000.,
        ];
        let contact = tore_sim::sensors::Contact {
            id: 1,
            channel: tore_sim::sensors::Channel::Radar,
            bearing_rad: 0.,
            elevation_rad: 0.,
            distance_ft: 30_000.,
            position: ahead,
            velocity: [0.; 3],
            track_eligible: true,
            destroyed: false,
        };
        ro.sensors.contacts = vec![contact];
        ro.targets.display = Some(tore_world::readout::TargetRow {
            id: 1,
            aircraft: None,
            position: ahead,
            velocity: [0.; 3],
            damage: tore_world::snapshot::Damage {
                hp: 100,
                initial_hp: 100,
                sections: [0; 6],
                structural: None,
            },
        });
        if linked {
            ro.link = LinkReadout {
                radar,
                assigned: Some(LinkAssigned {
                    target: 1,
                    by: 0,
                    acknowledged: false,
                }),
                tracks: vec![LinkTrack {
                    target: 2,
                    position: [ahead[0] + 5_000., ahead[1], ahead[2] + 20_000.],
                    velocity: [0.; 3],
                    source: tore_world::datalink::TrackSource::Flight,
                }],
                marks: vec![LinkMark {
                    target: 1,
                    lockers: 0b10,
                    net_lock: None,
                    assigned_to: 0,
                }],
                mates: vec![LinkMate {
                    plane: 1,
                    member: 1,
                    fuel: tore_world::datalink::Fuel::Normal,
                    weapons: tore_world::datalink::Weapons::Missiles,
                    damage: tore_world::datalink::Damage::None,
                }],
            };
        }
        crate::combat_view::readout(
            &combat,
            combat.state.own().configuration(),
            &ro,
            &flight,
            flight.sensors,
            1.,
        )
    }

    #[test]
    fn a_linked_scene_draws_its_cues_and_one_with_no_radar_has_none_on_its_scope() {
        let pages = [9, 4];
        let draw = |radar, linked| pages.map(|page| render(page, scene(radar, linked)));
        let unlinked = draw(true, false);
        let with_radar = draw(true, true);
        let without_radar = draw(false, true);
        // The radar page: a remote track and the flightmate's number. The
        // target window: the tag.
        for (page, (linked, plain)) in with_radar.iter().zip(&unlinked).enumerate() {
            assert!(
                !differing(linked, plain).is_empty(),
                "page {} shows nothing of the link",
                pages[page]
            );
        }
        // John, 2026-10-05: an aircraft with no radar has no scope marks, so
        // its radar page is the unlinked one, but its target window keeps the
        // tag, exactly as an aircraft with a radar draws it.
        assert!(
            differing(&without_radar[0], &unlinked[0]).is_empty(),
            "the radar page draws a link cue with no radar"
        );
        assert!(
            !differing(&without_radar[1], &unlinked[1]).is_empty(),
            "the target window lost its tag"
        );
        assert!(
            differing(&without_radar[1], &with_radar[1]).is_empty(),
            "the target window differs with the radar flag"
        );
        if let Some(dir) = std::env::var_os("TORE_LINK_CAPTURE_DIR") {
            // A look for the slice report: the raster of each page in each
            // state, as PPMs.
            for (name, set) in [
                ("unlinked", &unlinked),
                ("linked", &with_radar),
                ("no-radar", &without_radar),
            ] {
                for (page, raster) in pages.iter().zip(set) {
                    let mut ppm = format!("P6\n{WIDTH} {HEIGHT}\n255\n").into_bytes();
                    ppm.extend(
                        raster
                            .pixels
                            .chunks_exact(4)
                            .flat_map(|p| [p[0], p[1], p[2]]),
                    );
                    std::fs::write(
                        std::path::Path::new(&dir).join(format!("{name}-page{page}.ppm")),
                        ppm,
                    )
                    .unwrap();
                }
            }
        }
    }
}
