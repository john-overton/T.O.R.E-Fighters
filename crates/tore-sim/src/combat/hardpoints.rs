//! Where a station's stores hang and where each one leaves from
//! (docs/spec/stores-on-pylons.md, B3, BP2 and PY2).
//!
//! A station is one source hardpoint record: one position (right, up and
//! forward of the aircraft's reference point, source units of a third of a
//! foot) and a quantity. A paired record carries its stores on both sides:
//! the record's position is the right-hand pylon and the left-hand one is its
//! mirror. Retail mirrors the lateral offset of a hardpoint with type flag 0x4
//! when the station's remaining count divided by `actualRoundsPerGame` is odd
//! (`HARDUnrotatedHardPos`, docs/formats/weapons.md#release-state), so
//! successive releases alternate sides. The same rule says how many stores
//! each side still holds, which is what the drawn pylons show.
//!
//! Every store's top hangs [`PYLON_DEPTH`] below the model's underside over
//! its pylon (John 2026-10-13: pylons about 1 ft deep, half of PY2's 2 ft),
//! not at the record's height, and leaves from exactly where it hangs
//! ([`Rack::store_point`]), so the simulation and the drawing place a store
//! at one point. Two stores on one pylon hang either side of a small bar at
//! its foot, alongside it as a wingtip missile sits on the tip
//! ([`slot_offset`]). The F-14's records hang at the real aircraft's
//! stations instead of where the records put them ([`station_move`]),
//! its AIM-9 on the glove pylon's shoulder rail ([`Location::Shoulder`]).
use super::store_sizes::StoreSize;
use crate::attitude::Vector;
use tore_formats::aircraft::{AircraftId, Hardpoint};
use tore_formats::shape::Shape;

/// Retail hardpoint type flag 0x4: the record is a left and right pair.
pub const PAIRED_FLAG: i32 = 0x4;

/// How far either side of a wing record's position its two pylons stand,
/// feet, when a wing carries two or more of its stores (John 2026-10-12:
/// four stores on one wing row hang from two pylons on each wing). 2.8 ft
/// apart clears a Maverick's 2.4 ft fins; fitted (agent decision).
pub const DUAL_PYLON_SPREAD: f64 = 1.4;

/// A wing pylon's depth, feet, from the model's underside over it to the
/// top of the stores it carries (opinionated, John 2026-10-13: "pylons need
/// to be about half the size they are now", from PY2's 2 ft).
pub const PYLON_DEPTH: f64 = 1.0;

/// How deep a fuselage or centreline station's launcher rail is, feet,
/// from the body's underside to the top of the stores: about 2 inches
/// (opinionated, John 2026-10-13: half of PY2's 4 inch rails).
pub const RAIL_DEPTH: f64 = 2. / 12.;

/// How far fore and aft of a wingtip record the tip's edge is read, feet.
pub const TIP_REACH: f64 = 2.5;

/// How deep the small bar at the foot of a pylon carrying two or more
/// stores side by side is, feet; their centre lines lie at its middle
/// (fitted, agent decision).
pub const RACK_DEPTH: f64 = 0.25;

/// How far a store hung beside a rack's bar keeps clear of the pylon,
/// feet, body to pylon side (fitted, agent decision).
pub const BAR_CLEAR: f64 = 0.1;

/// Half a pylon's thickness, feet: the drawn pylon is twice this
/// (`tore-app` `pylons`), and a store hung beside a bar clears it.
pub const PYLON_HALF_WIDTH: f64 = 0.14;

/// The clear gap between two fuselage stores one behind another, feet
/// (fitted, agent decision).
pub const TANDEM_GAP: f64 = 1.0;

/// The clear gap between the F-14's tunnel pallets one behind another,
/// feet: the rear store's nose just behind the front store's tail fins,
/// so the rear pair's tails reach less far past the tunnel's end (John
/// 2026-10-14: close up the pairs; fitted). An AIM-54 has no fins at its
/// nose, so nothing meets.
pub const PALLET_GAP: f64 = 0.25;

/// How far ahead and behind a fuselage record the model's underside is
/// sampled for its tandem pylons, feet; a tandem pylon's surface is
/// interpolated from these.
pub const TANDEM_SAMPLE: f64 = 7.0;

/// How far either side of the centreline a fuselage pair recorded on the
/// centreline hangs, feet: the F-4E's and F-4G's Sparrow wells, which
/// retail records at x 0 (fitted, agent decision).
pub const FUSELAGE_WELL: f64 = 3.0;

/// How far either side of a pylon the model is checked for a part lower
/// than the store's top (a nacelle or a body's flank beside it), feet: a
/// typical store's half width (fitted, agent decision).
pub const CLEARANCE: f64 = 0.6;

/// [`CLEARANCE`] for a wing row loaded two a wing, which hang beside a
/// twin rail's bar: about a store's half width either side of a Maverick
/// 0.85 ft out (fitted, agent decision 2026-10-14).
pub const TWIN_CLEARANCE: f64 = 1.5;

/// How far a part beside a store may reach below the store's top before
/// the store counts as cutting through it, feet (fitted, agent decision).
pub const CUT_TOLERANCE: f64 = 0.25;

/// The furthest a station is nudged sideways to clear a part beside it,
/// feet, in [`NUDGE_STEP`] steps (agent decision, 2026-10-13: John wants
/// short pylons, so a store moves aside rather than hanging deeper).
pub const MAX_NUDGE: f64 = 2.0;

/// How far ahead and behind a wing station with nothing of the model above
/// it the wing is looked for, feet ([`Underside::chord`]; fitted,
/// agent decision 2026-10-14).
pub const CHORD_REACH: f64 = 12.0;
pub const NUDGE_STEP: f64 = 0.25;

/// How far outboard of its pylon's centre line a store on that pylon's
/// shoulder rail has its centre line, feet: an AIM-9's fins (2.07 ft
/// across, at 45 degrees) clear the pylon and the fins of an AIM-120, AIM-7
/// or AIM-54 hung under the same pylon (fitted, agent decision 2026-10-14).
pub const SHOULDER_OUT: f64 = 1.25;

/// How far the body of a store on a shoulder rail clears the top of the
/// pylon's foot, feet: the rail juts off the pylon's side just above the
/// lugs of whatever store hangs under the pylon, so the shoulder store's
/// body is above that store's whole body, whatever it is (John 2026-10-14:
/// "the AIM-9 rail in real life is a jut off the main pylon slightly
/// elevated above the stores on the main wing pylon"; the gap is fitted).
pub const SHOULDER_GAP: f64 = 0.05;

/// Eagle twin shoulder rails, feet either side of the shared pylon. Fitted
/// to clear the 610 gallon tank and rolled Sidewinder fins (2026-10-15).
pub const TWIN_SHOULDER_OUT: f64 = 1.75;

/// How far above its pylon's foot a store of `size` on the shoulder rail
/// has its centre line, feet: its body's half depth and [`SHOULDER_GAP`].
pub fn shoulder_rise(size: StoreSize) -> f64 {
    size.top + SHOULDER_GAP
}

/// How far behind the wing's leading edge a wing station slid under the
/// chord sits, feet ([`Underside::chord`]): a launch rail about 4.3 ft long
/// (an AA-11's pylon) with its front at the leading edge, the missile's
/// nose ahead of it (fitted, agent decision 2026-10-14, John: "center the
/// rail to the leading edge"). A chord shorter than twice this puts it at
/// the chord's middle.
pub const BEHIND_LEADING_EDGE: f64 = 2.4;

/// Where the model's underside is sampled over a station's pylons, by index
/// into [`Rack::over`].
pub mod sample {
    /// The record's own position (a single pylon).
    pub const RECORD: usize = 0;
    /// A two-pylon wing's inboard pylon.
    pub const INBOARD: usize = 1;
    /// A two-pylon wing's outboard pylon.
    pub const OUTBOARD: usize = 2;
    /// [`super::TANDEM_SAMPLE`] ahead of the record.
    pub const FRONT: usize = 3;
    /// [`super::TANDEM_SAMPLE`] behind the record.
    pub const REAR: usize = 4;
}

/// The source location byte of a hardpoint record
/// (docs/formats/aircraft-ordnance.md).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Location {
    #[default]
    Centerline,
    Fuselage,
    InternalGun,
    InternalBay,
    Wing,
    Wingtip,
    /// T.O.R.E's own, never a source record's: a store on the shoulder rail
    /// of another station's pylon, beside it ([`station_move`], the F-14's
    /// glove pylon Sidewinder).
    Shoulder,
    /// T.O.R.E's own, never a source record's: a fuselage station on the
    /// F-14's tunnel pallets, a fuselage station whose pairs one behind
    /// another close up to [`PALLET_GAP`] ([`station_move`]).
    Tunnel,
    /// T.O.R.E's own, never a source record's: a wing row whose stores hang
    /// one to a pylon on separate pylons along a swept wing, the outboard
    /// one [`SEPARATE_SPREAD`] out and [`SEPARATE_SWEEP`] of that further
    /// back than the station, the inboard one as far the other way; a lone
    /// store a side hangs on the outboard one (the Flankers' middle and
    /// outer underwing pylons, [`station_move`]).
    Separate,
    /// Fitted Raptor bay magazines, forward store released first.
    Magazine,
    /// T.O.R.E's own, never a source record's: a wing station whose stores
    /// hang from one heavy stores adapter beam, three abreast in rows one
    /// behind another ([`beam_offset`], the B-52's underwing pylons, B52-5,
    /// 2026-11-15).
    Beam,
    /// T.O.R.E's own, never a source record's: a store on a rail on the
    /// *inboard* flank of another station's pylon, facing the fuselage,
    /// [`SHOULDER_OUT`] inboard of the pylon's centre line ([`station_move`],
    /// the Tornado's AIM-9 rail on its inboard swivelling pylons; TOR-11, John
    /// 2026-11-12). [`Location::Shoulder`] is the same rail on the outboard
    /// flank. The drawn rail is [`INBOARD_RAIL_LENGTH`] long.
    InboardRail,
    /// A byte outside the six reviewed names.
    Other(u8),
}

/// [`Location::Shoulder`]'s byte, outside the source's 0 to 5.
pub const SHOULDER_BYTE: u8 = 0x80;
/// [`Location::Tunnel`]'s byte, outside the source's 0 to 5.
pub const TUNNEL_BYTE: u8 = 0x81;
/// [`Location::Separate`]'s byte, outside the source's 0 to 5.
pub const SEPARATE_BYTE: u8 = 0x82;
/// Fitted internal magazine, retained in replay store layouts.
pub const MAGAZINE_BYTE: u8 = 0x83;
/// [`Location::InboardRail`]'s byte, outside the source's 0 to 5.
pub const INBOARD_RAIL_BYTE: u8 = 0x84;
/// [`Location::Beam`]'s byte, outside the source's 0 to 5.
pub const BEAM_BYTE: u8 = 0x85;

/// How long the Tornado's AIM-9 rail on the inboard flank of its wing pylon is
/// drawn, feet (fitted, agent decision, TOR-11, 2026-11-12, after John: "the
/// AIM-9 rail on the wing pylon is too long"). It was the F-14 shoulder arm,
/// 0.6 of the missile's length (5.6 ft on an AIM-9M); it is now 3.0 ft, a third
/// of the missile, which is the span of the launcher that grips the missile's
/// two launch shoes. The real LAU-7 Sidewinder launcher is 110 in (9.2 ft)
/// long overall (Marvin Engineering's LAU-7 data sheet, accessed 2026-11-12),
/// but that figure includes its forward housing and the missile's own length
/// again; no source gives the shoe span, so the 3.0 ft is fitted.
pub const INBOARD_RAIL_LENGTH: f64 = 3.0;

/// How far either side of a [`Location::Separate`] station its two pylons
/// stand, feet: the Su-27's and Su-35's middle and outer underwing pylons,
/// 4 ft apart (agent decision read from the models, 2026-10-14).
pub const SEPARATE_SPREAD: f64 = 2.0;
/// How far back a [`Location::Separate`] pylon sits for each foot it
/// stands out, so each keeps its rail's front at the swept leading edge
/// (the Flankers' leading edges sweep back about 0.75 ft a foot out).
pub const SEPARATE_SWEEP: f64 = 0.75;

impl Location {
    pub fn from_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Centerline,
            1 => Self::Fuselage,
            2 => Self::InternalGun,
            3 => Self::InternalBay,
            4 => Self::Wing,
            5 => Self::Wingtip,
            SHOULDER_BYTE => Self::Shoulder,
            TUNNEL_BYTE => Self::Tunnel,
            SEPARATE_BYTE => Self::Separate,
            MAGAZINE_BYTE => Self::Magazine,
            INBOARD_RAIL_BYTE => Self::InboardRail,
            BEAM_BYTE => Self::Beam,
            other => Self::Other(other),
        }
    }
    pub fn byte(self) -> u8 {
        match self {
            Self::Centerline => 0,
            Self::Fuselage => 1,
            Self::InternalGun => 2,
            Self::InternalBay => 3,
            Self::Wing => 4,
            Self::Wingtip => 5,
            Self::Shoulder => SHOULDER_BYTE,
            Self::Tunnel => TUNNEL_BYTE,
            Self::Separate => SEPARATE_BYTE,
            Self::Magazine => MAGAZINE_BYTE,
            Self::InboardRail => INBOARD_RAIL_BYTE,
            Self::Beam => BEAM_BYTE,
            Self::Other(byte) => byte,
        }
    }
    pub fn bay(self) -> bool {
        matches!(self, Self::InternalBay | Self::Magazine)
    }
    pub fn drawn(self) -> bool {
        self.external() || self == Self::Magazine
    }
    /// Stores here hang outside the aircraft, on a pylon or rail.
    pub fn external(self) -> bool {
        matches!(
            self,
            Self::Centerline
                | Self::Fuselage
                | Self::Tunnel
                | Self::Separate
                | Self::Wing
                | Self::Wingtip
                | Self::Shoulder
                | Self::InboardRail
                | Self::Beam
        )
    }
    /// How far outboard of its pylon's centre line a store on this location's
    /// rail hangs, feet: [`SHOULDER_OUT`] on the outboard flank
    /// ([`Self::Shoulder`]), minus that on the inboard flank
    /// ([`Self::InboardRail`]); zero elsewhere. Seen from the right-hand
    /// wing; the left mirrors.
    pub fn rail_out(self) -> f64 {
        match self {
            Self::Shoulder => SHOULDER_OUT,
            Self::InboardRail => -SHOULDER_OUT,
            _ => 0.,
        }
    }
    /// Whether this is a rail on the flank of another station's pylon, on
    /// either side of it.
    pub fn on_pylon_flank(self) -> bool {
        matches!(self, Self::Shoulder | Self::InboardRail)
    }
}

/// How a station's stores sit: its source location, whether the record is a
/// left and right pair, and the model's underside over its pylons.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rack {
    /// The source location byte ([`Location::from_byte`]).
    pub location: u8,
    /// Stores alternate between the record's position and its mirror.
    pub paired: bool,
    /// The height (feet up of the aircraft's reference point) of the model's
    /// underside over the station's pylons, at the [`sample`] points; `None`
    /// where nothing of the model is above (a wingtip rail), and all `None`
    /// when the model was not read. A store under a known surface hangs
    /// [`Self::depth`] below it; otherwise at the record's height.
    pub over: [Option<f32>; 5],
    /// A wingtip station's tip edge: [how far right (feet) the model's
    /// outermost edge beside the record is, the height of that edge's
    /// middle]. The store's centre line sits on it (John 2026-10-13: no
    /// rail below the tip). `None` for other stations, or when the model was
    /// not read. On a [`Location::Magazine`] the same field carries the
    /// bay's grid floor instead, [usable width, usable length] feet ([`Self::grid`]);
    /// a magazine has no tip, and the field is already carried by checkpoints,
    /// recordings and the session.
    pub tip: Option<[f32; 2]>,
    /// How far the swinging wing has turned from spread, radians, on a
    /// swivelling wing station ([`super::swing::swivels`]); zero on every
    /// other and while the wing is spread. Worked out from the aircraft's
    /// speed and flaps every tick ([`super::swing::wing_turn`]) by the host
    /// and by the drawing alike, never carried by a checkpoint or a recording:
    /// the pylon is carried to where the wing has swept it and swivels back
    /// to stay streamwise, so the store keeps its heading (TOR-5, John
    /// 2026-11-10, decision 19). The model's underside over it is read at the
    /// spread position, because the panel is rigid.
    pub turn: f32,
    /// The swing wing a swivelling station turns with, when it is not the
    /// Tornado's: the F-111F's rows 5 and 6 carry [`super::swing::F111F`]
    /// and swivel about its pivot (F111-3, 2026-11-15). `None` is the
    /// Tornado's spec ([`super::swing::TORNADO`]), which every station that
    /// is not on another aircraft's swing wing uses; set with [`Self::turn`]
    /// every tick by the host ([`super::swing::rack_spec`]) and never carried
    /// by a checkpoint or a recording.
    pub swing: Option<&'static super::swing::SwingSpec>,
}

/// One pylon of one side of a station: the point its stores hang from (feet
/// right, up and forward of the aircraft, already mirrored for the left
/// side; a lone store's origin) and the side's slots it carries, in loading
/// order.
#[derive(Clone, Debug, PartialEq)]
pub struct PylonPlace {
    pub point: Vector,
    pub slots: Vec<u16>,
}

impl Rack {
    /// The rack of a source hardpoint record. Paired: retail's flag 0x4
    /// (spec-derived), and also every wing or wingtip record, so a wing
    /// record retail leaves one-sided (the Mi-24's AT-2 rails) loads both
    /// wings (agent decision, 2026-10-12). An internal gun never pairs,
    /// whatever its flags. The model's underside is not known ([`placed`]).
    pub fn from_source(h: &Hardpoint) -> Self {
        let location = Location::from_byte(h.location);
        Self {
            location: h.location,
            paired: location != Location::InternalGun
                && (h.flags & PAIRED_FLAG != 0
                    || matches!(location, Location::Wing | Location::Wingtip)),
            over: [None; 5],
            tip: None,
            turn: 0.,
            swing: None,
        }
    }
    /// The swing wing this rack's [`Self::turn`] is about (the Tornado's
    /// unless [`Self::swing`] names another).
    pub fn swing_spec(self) -> &'static super::swing::SwingSpec {
        self.swing.unwrap_or(&super::swing::TORNADO)
    }
    pub fn location(self) -> Location {
        Location::from_byte(self.location)
    }
    /// A magazine's grid floor, [usable width, usable length] feet, when its
    /// stores hang in a grid ([`super::bays::GRIDS`]); `None` is the single
    /// lane.
    pub fn grid(self) -> Option<[f64; 2]> {
        let [width, length] = self.tip.filter(|_| self.location() == Location::Magazine)?;
        (width > 0. && length > 0.).then_some([f64::from(width), f64::from(length)])
    }
    /// The ceiling over a gridded magazine's stores, feet up of the reference
    /// point (the field the model's underside over a pylon uses elsewhere).
    pub fn grid_ceiling(self) -> Option<f64> {
        self.grid()?;
        self.over[sample::RECORD].map(f64::from)
    }
    /// A paired record whose position is off the centreline: one that has
    /// two sides to alternate between.
    pub fn two_sided(self, mount: Vector) -> bool {
        self.paired && mount[0].abs() > 1e-9
    }
    /// The record's position or its mirror, whichever side the next store
    /// leaves: the mirror when the station is paired and `units_after`, the
    /// whole releases it holds once this one has gone, is odd. A two-store
    /// pair leaves left, then right.
    pub fn release_mount(self, mount: Vector, units_after: u32) -> Vector {
        if self.two_sided(mount) && units_after % 2 == 1 {
            [-mount[0], mount[1], mount[2]]
        } else {
            mount
        }
    }
    /// How many pylons one side of the station has when that side was
    /// loaded with `per_side` stores: a fuselage side with two stores, or
    /// four or more, has two one behind another (John 2026-10-13: fuselage
    /// missile pairs in tandem, as on the F-14, F-15 and F-4). A wing side
    /// with two stores hangs them on one pylon's twin-rail launcher, one
    /// each side of its bar (John 2026-10-14: "the F-18s need the dual
    /// pylons for the wings that take 4 weapons at a station", as the real
    /// F/A-18's wing pylons carry two missiles each); with four or more it
    /// has two pylons, an inboard and an outboard one, each with its rack.
    /// Three hang on one pylon's triple ejector rack, as do several stores
    /// at a centreline or wingtip station (agent decision).
    pub fn pylons(self, per_side: u16) -> u16 {
        match self.location() {
            Location::Fuselage | Location::Tunnel if per_side == 2 || per_side >= 4 => 2,
            Location::Wing if per_side >= 4 => 2,
            Location::Separate if per_side >= 2 => 2,
            _ => 1,
        }
    }
    /// The pylon of store `slot` (0 first loaded, the highest empties
    /// first) on a side loaded with `per_side` stores `length` feet long,
    /// and where that pylon is against the record's position, [outboard,
    /// forward] feet. On a two-pylon side slot 0 is on pylon 0 and slot 1 on
    /// pylon 1, further slots alternating, so pylon 1's stores leave first:
    /// a wing's pylon 1 is the outboard one, a fuselage's the front one,
    /// spaced so the stores clear by [`TANDEM_GAP`].
    pub fn pylon(self, per_side: u16, slot: u16, length: f64) -> (u16, [f64; 2]) {
        let separate = |sign: f64| {
            [
                sign * SEPARATE_SPREAD,
                -sign * SEPARATE_SPREAD * SEPARATE_SWEEP,
            ]
        };
        if self.pylons(per_side) < 2 {
            // A lone store on separate pylons takes the outboard one.
            return (
                0,
                if self.location() == Location::Separate {
                    separate(1.)
                } else {
                    [0.; 2]
                },
            );
        }
        let pylon = slot % 2;
        let sign = if pylon == 0 { -1. } else { 1. };
        let offset = if self.location() == Location::Separate {
            separate(sign)
        } else if self.location() == Location::Fuselage {
            [0., sign * (length + TANDEM_GAP) / 2.]
        } else if self.location() == Location::Tunnel {
            [0., sign * (length + PALLET_GAP) / 2.]
        } else {
            [sign * DUAL_PYLON_SPREAD, 0.]
        };
        (pylon, offset)
    }
    /// The slots of a side loaded with `per_side` stores of `length` that
    /// hang on `pylon`.
    fn slots_on(self, per_side: u16, pylon: u16, length: f64) -> Vec<u16> {
        (0..per_side)
            .filter(|s| self.pylon(per_side, *s, length).0 == pylon)
            .collect()
    }
    /// How deep the pylon or rail is from the surface over it to its
    /// stores' tops (lugs): [`RAIL_DEPTH`] at a fuselage or centreline
    /// station, [`PYLON_DEPTH`] on a wing (and the pylon a shoulder rail
    /// rides on).
    pub fn depth(self) -> f64 {
        match self.location() {
            Location::Fuselage | Location::Tunnel | Location::Centerline => RAIL_DEPTH,
            _ => PYLON_DEPTH,
        }
    }
    /// The model's underside over a pylon `offset` ([outboard, forward]
    /// feet) from the record, when it is known.
    fn surface(self, offset: [f64; 2]) -> Option<f64> {
        let at = |i: usize| self.over[i].map(f64::from);
        if offset[0] < -1e-9 {
            at(sample::INBOARD)
        } else if offset[0] > 1e-9 {
            at(sample::OUTBOARD)
        } else if offset[1].abs() > 1e-9 {
            let end = if offset[1] > 0. {
                sample::FRONT
            } else {
                sample::REAR
            };
            match (at(sample::RECORD), at(end)) {
                (Some(here), Some(there)) => {
                    Some(here + (there - here) * offset[1].abs() / TANDEM_SAMPLE)
                }
                (here, there) => here.or(there),
            }
        } else {
            at(sample::RECORD)
        }
    }
    /// The pylons of one side (0 right, 1 left) of a station at `mount`
    /// loaded with `per_side` stores of `size` on that side: where each
    /// hangs its stores and which slots it carries. A pylon under a known
    /// surface hangs its stores' tops (lugs) [`Self::depth`] below it,
    /// those beside a rack's bar included; a wingtip rail or an unknown
    /// surface keeps the record's height. Internal stations have one place,
    /// the record's.
    pub fn side_pylons(
        self,
        mount: Vector,
        side: usize,
        per_side: u16,
        size: StoreSize,
    ) -> Vec<PylonPlace> {
        let mirror = if side == 1 { -1. } else { 1. };
        (0..self.pylons(per_side))
            .map(|p| {
                let slots = self.slots_on(per_side, p, size.length);
                let offset = slots
                    .first()
                    .map_or([0.; 2], |s| self.pylon(per_side, *s, size.length).1);
                let right = if mount[0].abs() > 1e-9 {
                    (mount[0] + offset[0] * mount[0].signum()) * mirror
                } else {
                    0.
                };
                if let (Location::Wingtip, Some([edge, middle])) = (self.location(), self.tip) {
                    // On the tip's edge, centred on it: no pylon or rail.
                    let edge = if mount[0].abs() > 1e-9 {
                        f64::from(edge) * mount[0].signum() * mirror
                    } else {
                        0.
                    };
                    return PylonPlace {
                        point: [edge, f64::from(middle), mount[2] + offset[1]],
                        slots,
                    };
                }
                let up = match self.surface(offset) {
                    // On a shoulder rail: its centre line a little above
                    // the foot of the pylon beside it.
                    Some(surface) if self.location().on_pylon_flank() => {
                        surface - self.depth() + shoulder_rise(size)
                    }
                    Some(surface)
                        if self.location().external() && self.location() != Location::Wingtip =>
                    {
                        surface - self.depth() - size.top
                    }
                    _ => mount[1],
                };
                let point = [right, up, mount[2] + offset[1]];
                PylonPlace {
                    // A swivelling wing pylon is carried by the swept wing;
                    // the pylon swivels back, so nothing else about the
                    // store turns.
                    point: if self.turn == 0. {
                        point
                    } else if self.location().on_pylon_flank() {
                        // A rail on a swivelling pylon (the Tornado's AIM-9
                        // rails, TOR-6b, on the inboard flank since TOR-11):
                        // the pylon is carried by the wing, the rail stays
                        // beside it as the pylon swivels, so the sideways
                        // offset is not turned with the wing.
                        let sign = if right < 0. { -1. } else { 1. };
                        let out = sign * self.location().rail_out();
                        let pylon = [point[0] - out, point[1], point[2]];
                        let mut carried =
                            self.swing_spec()
                                .swept(sign > 0., pylon, f64::from(self.turn));
                        carried[0] += out;
                        carried
                    } else {
                        // The wing that carries the point: a left-hand pod
                        // is a lone store on the left wing (TOR-13), a
                        // paired record's left side mirrors to a negative x.
                        self.swing_spec()
                            .swept(point[0] >= 0., point, f64::from(self.turn))
                    },
                    slots,
                }
            })
            .collect()
    }
    /// Where store `slot` of side `side` (0 right, 1 left) hangs, feet right,
    /// up and forward of the aircraft, on a station at `mount` loaded with
    /// `loaded` stores of `size`: its pylon's point and its place on the
    /// pylon's rack ([`slot_offset`]). The drawing hangs it here and it
    /// leaves from here. An internal station's stores all leave from its
    /// record's position.
    pub fn store_point(
        self,
        mount: Vector,
        loaded: u16,
        side: usize,
        slot: u16,
        size: StoreSize,
    ) -> Vector {
        let per_side = self.sides(mount, loaded)[side.min(1)].max(1);
        let slot = slot.min(per_side - 1);
        let mirror = if side == 1 && self.two_sided(mount) {
            -1.
        } else {
            1.
        };
        if self.location() == Location::Magazine {
            if let Some(grid) = self.grid() {
                return grid_point(mount, per_side, slot, size, grid);
            }
            // Fitted tandem rails inside the Raptor's narrow model bays.
            // Highest slot empties first, so the forward store leaves first.
            let offset = (f64::from(slot) - f64::from(per_side - 1) / 2.) * (size.length + 0.25);
            return [
                mount[0] * mirror,
                mount[1] + size.width.max(2. * size.top) / 2. + 0.08,
                mount[2] + offset,
            ];
        }
        if !self.location().external() {
            return [mount[0] * mirror, mount[1], mount[2]];
        }
        let (pylon, _) = self.pylon(per_side, slot, size.length);
        let places = self.side_pylons(mount, side.min(1), per_side, size);
        let Some(place) = places.get(usize::from(pylon)) else {
            return [mount[0] * mirror, mount[1], mount[2]];
        };
        let k = place.slots.iter().position(|s| *s == slot).unwrap_or(0);
        let on = place.slots.len() as u16;
        let offset = self.rack_offset(mount, side.min(1), k as u16, on, size);
        std::array::from_fn(|i| place.point[i] + offset[i])
    }
    /// [`slot_offset`] on side `side` (0 right, 1 left) of a station at
    /// `mount`: mirrored on the left of a paired station, so both wings'
    /// racks are alike and their outboard stores leave first.
    pub fn rack_offset(
        self,
        mount: Vector,
        side: usize,
        k: u16,
        on: u16,
        size: StoreSize,
    ) -> Vector {
        if self.location() == Location::Beam {
            // Both wings' beams alike: the left mirrors the right.
            let mut offset = beam_offset(k, on, size);
            if side == 1 && self.two_sided(mount) {
                offset[0] = -offset[0];
            }
            return offset;
        }
        let mut offset = slot_offset(k, on, size);
        if self.location() == Location::Shoulder && on == 2 {
            offset[0] = if k == 0 {
                -TWIN_SHOULDER_OUT
            } else {
                TWIN_SHOULDER_OUT
            };
        }
        if side == 1 && self.two_sided(mount) {
            offset[0] = -offset[0];
        }
        offset
    }
    /// How far the model's underside over store `slot`'s pylon is above
    /// the store's lugs, feet ([`Self::depth`], on a rack too; a store under
    /// a rack's bar is lower by the bar and its neighbour's half body), or
    /// `None` for a store on a wingtip rail, inside the aircraft or under no
    /// known surface. The battery's release scenario reports it.
    pub fn store_depth(
        self,
        mount: Vector,
        loaded: u16,
        side: usize,
        slot: u16,
        size: StoreSize,
    ) -> Option<f64> {
        if !self.location().external() || self.location() == Location::Wingtip {
            return None;
        }
        let per_side = self.sides(mount, loaded)[side.min(1)].max(1);
        let (_, offset) = self.pylon(per_side, slot.min(per_side - 1), size.length);
        let surface = self.surface(offset)?;
        let point = self.store_point(mount, loaded, side, slot, size);
        Some(surface - (point[1] + size.top))
    }
    /// Where the next store leaves, relative to the aircraft (feet right, up
    /// and forward): where it hangs ([`Self::store_point`]) on the side
    /// [`Self::release_mount`] picks. `loaded` is the stores the station was
    /// loaded with and `slot_after` how many its leaving side still holds
    /// once this one has gone (which is that store's slot).
    pub fn release_point(
        self,
        mount: Vector,
        loaded: u16,
        units_after: u32,
        slot_after: u16,
        size: StoreSize,
    ) -> Vector {
        let left = self.release_mount(mount, units_after)[0] < 0. && self.two_sided(mount);
        self.store_point(mount, loaded, usize::from(left), slot_after, size)
    }
    /// How many of `items` stores hang on each side, [right, left]: the
    /// right side holds the odd one, because the left side empties first
    /// ([`Self::release_mount`]). An unpaired record holds them all at its
    /// own position, reported as the right side.
    pub fn sides(self, mount: Vector, items: u16) -> [u16; 2] {
        if self.two_sided(mount) {
            [items.div_ceil(2), items / 2]
        } else {
            [items, 0]
        }
    }
}

/// The widest pitch a store gets abreast or tier on tier in a bay's grid,
/// feet (B2-5, fitted): a store stands its fin span apart, but no more than
/// this, and never nearer than its body and 0.1 ft, so four Mk 82 (1.27 ft
/// fins) abreast take 5.2 ft of the B-2's 8.0 ft bay, and four of a bigger
/// store (a GBU-27's 5.4 ft fins) stand a body and 0.1 ft apart with their
/// fins overlapping rather than crossing the doors.
pub const GRID_PITCH_MAX: f64 = 1.3;
/// The clear gap between stores one behind another in a bay, feet (the
/// lane's 0.25 ft).
pub const GRID_GAP: f64 = 0.25;
/// The gap between the fin tips of two stores abreast or one above another,
/// feet, when a store has its fin span's pitch.
pub const GRID_FIN_GAP: f64 = 0.03;

/// The place of a bay grid's `n`th store to leave, its column among `abreast`,
/// outermost first on alternate sides: 0, last, 1, last but one, and so on.
fn ripple_column(n: u16, abreast: u16) -> u16 {
    if n.is_multiple_of(2) {
        n / 2
    } else {
        abreast - 1 - n / 2
    }
}

/// How many stores of `size` a bay grid of `floor` (usable width and length,
/// feet) holds abreast and along, and the pitch abreast and tier on tier.
pub fn grid_cells(size: StoreSize, [width, length]: [f64; 2]) -> ([usize; 2], f64) {
    let pitch = (size.width + GRID_FIN_GAP)
        .min(GRID_PITCH_MAX)
        .max(2. * size.top + 0.1);
    let abreast = ((width / pitch + 1e-3).floor() as usize).max(1);
    let along = ((length / (size.length + GRID_GAP) + 1e-3).floor() as usize).max(1);
    ([abreast, along], pitch)
}

/// The most stores of `size` a bay grid of `floor` holds under a ceiling
/// `room` feet over its mount: abreast times along times the tiers whose top
/// fin tips stay under it ([`grid_cells`], [`grid_point`]).
pub fn grid_capacity(size: StoreSize, floor: [f64; 2], room: f64) -> u16 {
    let ([abreast, along], pitch) = grid_cells(size, floor);
    // The top tier's highest fin tip stands `0.08 + width` over the mount
    // plus a pitch for each tier under it.
    let tall = 0.08 + size.width.max(2. * size.top);
    let tiers = (((room - tall) / pitch + 1e-3).floor().max(0.) as usize + 1).min(64);
    u16::try_from(abreast * along * tiers).unwrap_or(u16::MAX)
}

/// Where store `slot` of a bay grid of `loaded` stores hangs, feet right, up
/// and forward of the aircraft (B2-5, fitted, John's decision 21). The grid
/// fills in the order it releases, so a store's place does not move as the
/// others leave: the highest slot leaves first and release number `r` is slot
/// `loaded - 1 - r`. Release order is the bottom tier first, front to back
/// (the stores of one row abreast outermost first, alternating sides), then
/// the next tier up; a load that is not whole tiers fills the bottom tier
/// first. `mount` is the bay's centre on its floor (the height of the lowest
/// fin tip); how many stand abreast and along is what the store's size fits
/// on the bay's `floor` ([`grid_cells`]).
pub fn grid_point(
    mount: Vector,
    loaded: u16,
    slot: u16,
    size: StoreSize,
    floor: [f64; 2],
) -> Vector {
    let release = usize::from(loaded.saturating_sub(1).saturating_sub(slot));
    let ([abreast, long], pitch) = grid_cells(size, floor);
    let tier = release / (abreast * long);
    let along = release % (abreast * long) / abreast;
    let column = ripple_column((release % abreast) as u16, abreast as u16);
    [
        mount[0] + (f64::from(column) - (abreast as f64 - 1.) / 2.) * pitch,
        mount[1] + size.width.max(2. * size.top) / 2. + 0.08 + tier as f64 * pitch,
        mount[2] + ((long as f64 - 1.) / 2. - along as f64) * (size.length + GRID_GAP),
    ]
}

/// How many stores one rack group holds on a pylon carrying `on`: four hang
/// as two pairs one behind another (a multiple ejector rack), otherwise in
/// threes (a triple ejector rack: two shoulders and one below).
pub fn rack_group(on: u16) -> u16 {
    if on == 4 { 2 } else { 3 }
}

/// How far either side of its pylon a store of `size` hung beside a rack's
/// bar has its centre line, feet: its body clear of the pylon by
/// [`BAR_CLEAR`], and at least 0.36 of its width across the fins, so the
/// two stores' fins (set at 45 degrees) clear each other (fitted, agent
/// decision). The bar reaches out to it.
pub fn shoulder(size: StoreSize) -> f64 {
    (PYLON_HALF_WIDTH + BAR_CLEAR + size.top).max(0.36 * size.width)
}

/// Where the `k`th store of a pylon carrying `on` stores of `size` sits
/// against the pylon's point (where a lone store's origin is): feet right,
/// up and forward. One sits at the point. Two hang off the sides of a
/// small bar at the pylon's foot, one each side, their centre lines at the
/// bar's middle and [`shoulder`] out, as a wingtip missile sits on the tip
/// (John 2026-10-13: "the panel should be a small bar on the pylon and
/// ordnance hangs to the side"); their tops stay the pylon's depth under the
/// surface, so the bar's middle is at the point's height. Three as a triple
/// ejector rack: the two beside the bar and the third under it. More as such
/// racks ([`rack_group`]) one behind another, 1.05 lengths apart (fitted,
/// agent decision).
pub fn slot_offset(k: u16, on: u16, size: StoreSize) -> Vector {
    if on <= 1 {
        // A lone store hangs from its pylon's point, its middle ahead of it
        // by how far aft of the middle its lugs are (the Tornado's pods hang
        // from lugs toward their rear; TOR-14b, 2026-11-13).
        return [0., 0., size.lug_aft];
    }
    let per = rack_group(on);
    let groups = on.div_ceil(per);
    let group = k / per;
    let forward = (f64::from(group) - f64::from(groups - 1) / 2.) * 1.05 * size.length;
    let out = shoulder(size);
    let [right, up] = match k % per {
        0 => [-out, 0.],
        1 => [out, 0.],
        _ => [0., -(RACK_DEPTH / 2. + size.top)],
    };
    [right, up, forward]
}

/// How many stores a heavy stores adapter beam hangs abreast ([`beam_offset`]).
pub const BEAM_ABREAST: u16 = 3;

/// How far apart the centre lines of stores abreast on a beam hang, feet: a
/// store's body clear of its neighbour by 0.3 ft, and at least its fin span
/// plus 0.1 ft, so two stores' fins clear each other whichever way they are
/// set (the first 0.72-of-the-span rule, for fins at 45 degrees, let the
/// cluster bombs' crossed fins touch; fitted, B52-5, agent decision).
pub fn beam_pitch(size: StoreSize) -> f64 {
    (2. * size.top + 0.3).max(size.width + 0.1)
}

/// Where the `k`th store of a beam carrying `on` stores of `size` sits
/// against the beam's point: [`BEAM_ABREAST`] to a row (the middle, then the
/// right, then the left), the rows 1.05 lengths apart and centred on the
/// point, all at the point's height (their lugs on the beam's flat underside).
/// A partial last row is the front one's neighbour. The highest slot, the
/// front row's last, empties first. Fitted (B52-5).
pub fn beam_offset(k: u16, on: u16, size: StoreSize) -> Vector {
    if on <= 1 {
        return [0., 0., size.lug_aft];
    }
    let rows = on.div_ceil(BEAM_ABREAST);
    let row = k / BEAM_ABREAST;
    let forward = (f64::from(row) - f64::from(rows - 1) / 2.) * 1.05 * size.length;
    let pitch = beam_pitch(size);
    let right = match k % BEAM_ABREAST {
        0 => 0.,
        1 => pitch,
        _ => -pitch,
    };
    [right, 0., forward]
}

/// The position and rack of source hardpoint record `h` as the stores hang
/// (feet right, up and forward), with the model's underside over its pylons
/// read from `model` when there is one. Two records are moved to where real
/// stores hang (agent decisions, 2026-10-13): a one-sided wing record within
/// 3 ft of the centreline (the A-4E's Mk 82 row, 2.7 ft out, which retail
/// releases from one side) is a centreline rack; a paired fuselage weapon
/// record on the centreline holding two or more (the F-4E's and F-4G's
/// Sparrows) hangs [`FUSELAGE_WELL`] either side, in its wells.
pub fn placed(h: &Hardpoint, model: Option<&Underside>) -> (Vector, Rack) {
    placed_scaled(h, model, [1.; 3])
}

/// [`placed`] for an aircraft whose shape carries a per-axis scale
/// (`tore_formats::aircraft::scale`): the record's row is in shape units, so
/// it scales with the shape, `axes` in right, up, forward order. `[1, 1, 1]`
/// is [`placed`] exactly.
pub fn placed_scaled(h: &Hardpoint, model: Option<&Underside>, axes: [f64; 3]) -> (Vector, Rack) {
    let mut mount: Vector = std::array::from_fn(|i| f64::from(h.position[i]) / 3. * axes[i]);
    let mut rack = Rack::from_source(h);
    match rack.location() {
        Location::Wing if h.flags & PAIRED_FLAG == 0 && mount[0].abs() < 3. => {
            mount[0] = 0.;
            rack.location = Location::Centerline.byte();
            rack.paired = false;
        }
        Location::Fuselage
            if rack.paired
                && mount[0].abs() < 1e-9
                && h.count >= 2
                && h.store.as_deref().is_some_and(|s| s.ends_with(".JT")) =>
        {
            mount[0] = FUSELAGE_WELL;
        }
        _ => {}
    }
    if let Some(model) = model
        && rack.location() == Location::Wingtip
    {
        rack.tip = model
            .tip_edge(
                mount[0].abs(),
                mount[1],
                [mount[2] - TIP_REACH, mount[2] + TIP_REACH],
            )
            .map(|[edge, low, high]| [edge as f32, ((low + high) / 2.) as f32]);
    }
    if let Some(model) = model
        && rack.location().external()
        && rack.location() != Location::Wingtip
    {
        let depth = rack.depth();
        let from = mount[1];
        let mut right = mount[0].abs();
        // A wing station with nothing of the model above it, where the
        // wing is ahead of or behind it (the Yak-141's outer row, recorded
        // ahead of its swept wing), slides to under the wing's chord at its
        // distance out, its rail's front at the leading edge.
        if rack.location() == Location::Wing
            && right > 1e-9
            && model.height(right, mount[2], from, 6).is_none()
            && let Some([trailing, leading]) = model.chord(right, mount[2], from)
        {
            mount[2] = leading - BEHIND_LEADING_EDGE.min((leading - trailing) / 2.);
        }
        // A store beside a deeper part (a nacelle, a body's flank) moves
        // aside until it clears it; failing that it hangs under that part,
        // as PY2 hung every store.
        // A wing row loaded two a wing hangs them on a twin rail, as wide
        // as two stores side by side.
        let half = if rack.location() == Location::Wing
            && rack.sides(mount, h.count.max(0) as u16)[0] == 2
        {
            TWIN_CLEARANCE
        } else {
            CLEARANCE
        };
        let mut lowest = false;
        if right > 1e-9 && model.cuts(right, mount[2], from, depth, half) {
            match model.nudge(right, mount[2], from, depth, half) {
                Some(nudge) => {
                    right += nudge;
                    mount[0] = right * mount[0].signum();
                }
                None => lowest = true,
            }
        }
        let surface = |r: f64, f: f64| {
            if lowest {
                model.lowest(r, f, from)
            } else {
                model.height(r, f, from, 6)
            }
        };
        rack.over = sample_points(right, mount[2]).map(|(r, f)| surface(r, f).map(|h| h as f32));
    }
    (mount, rack)
}

/// Where the model's underside is read for a pylon `right` feet out and
/// `forward` feet ahead, as [right, forward] in [`sample`] order.
fn sample_points(right: f64, forward: f64) -> [(f64, f64); 5] {
    [
        (right, forward),
        ((right - DUAL_PYLON_SPREAD).max(0.), forward),
        (right + DUAL_PYLON_SPREAD, forward),
        (right, forward + TANDEM_SAMPLE),
        (right, forward - TANDEM_SAMPLE),
    ]
}

/// How a moved station's stores hang ([`station_move`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hang {
    /// As the record's location hangs them, under the surface straight
    /// above the pylon.
    AsRecorded,
    /// Read the underside from a known point below the body when the
    /// source record lies inside it (the F-15's intake ducts).
    FromBelow { up: f64 },
    /// Under the lowest surface over the store's length, `half` feet either
    /// side of the station, so a store under a part that slopes along it (an
    /// F-14 tank under its intake ramp) does not cut into it.
    Lowest { half: f64 },
    /// On the shoulder rail of the pylon [`SHOULDER_OUT`] inboard of the
    /// station ([`Location::Shoulder`]): its centre line [`shoulder_rise`]
    /// above that pylon's foot, the pylon's surface read where the pylon's
    /// own station is, `pylon_forward` feet forward, so the two share a
    /// foot.
    Shoulder { pylon_forward: f64 },
    /// As [`Self::Shoulder`], on the pylon's inboard flank
    /// ([`Location::InboardRail`]): the pylon [`SHOULDER_OUT`] *outboard* of
    /// the station.
    InboardRail { pylon_forward: f64 },
    /// As recorded, on tunnel pallets ([`Location::Tunnel`]): pairs one
    /// behind another close up to [`PALLET_GAP`].
    Pallets,
    /// [`Self::Pallets`] with the underside read from `up` feet, for a
    /// record whose own point lies above the belly (the MiG-31's AA-9 row),
    /// and its stores hung `drop` feet lower than the standard rail so a
    /// wide store's upper fins stay close to the belly (fitted).
    PalletsFromBelow { up: f64, drop: f64 },
    /// Under the wing surface above, on a standard wing pylon: a Wingtip
    /// record that sits mid-wing on the model rather than at a tip (the
    /// MiG-31's AA-8 row).
    Wing,
    /// On separate pylons along a swept wing, one store each
    /// ([`Location::Separate`]).
    Separate,
}

/// Where one aircraft type's source record hangs its stores in T.O.R.E,
/// where the real aircraft's stations are not where the record is: feet
/// right of the centreline (the right-hand side; a paired record mirrors
/// it) and forward of the reference point, and how the stores hang there.
/// The record's height, quantities and weapons are kept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StationMove {
    /// The source location the record must have; any other record keeps
    /// its own position.
    pub location: Location,
    pub right: f64,
    pub forward: f64,
    pub hang: Hang,
}

/// The F-14's glove pylon, feet out: just outboard of the intake nacelle
/// (the model's nacelle runs 3.5 to 6.5 ft out), under the glove.
const F14_GLOVE: f64 = 7.5;
/// Where the F-14's tunnel pairs are centred, feet forward: the front pair
/// 1.6 to 14.6 ft forward (where the tanks hung, its nose behind the
/// intakes), the rear pair -11.6 to 1.4 ft, its tails 0.6 ft past the
/// tunnel's end at about -11 ft.
const F14_PALLETS_FORWARD: f64 = 1.5;
/// Where the F-14's glove pylon's stores hang, feet forward: the AIM-120's
/// record (source 14 units), under the middle of the glove.
const F14_GLOVE_FORWARD: f64 = 14. / 3.;
/// Where the F-14's shoulder rail AIM-9 hangs, feet forward: its nose
/// level with the AIM-120's under the pylon (12 ft against 9.35 ft long),
/// which also keeps its tail fins clear of the glove's trailing edge.
const F14_SHOULDER_FORWARD: f64 = 6.0;

/// Source record `hardpoint`'s station on aircraft `id`, where T.O.R.E
/// moves it to the real aircraft's station (opinionated, John 2026-10-14:
/// "default tank pylons are actually under engine intake nacelles", "AIM-54s
/// grouped closer together and front missiles tucked backward where tanks
/// are", "AIM-120 default pylon tucked under wing flaring next to AIM-9";
/// the numbers are agent decisions read from the model). The F-14's real
/// stations: 1A/1B and 8A/8B the glove pylons (an AIM-9 on the shoulder
/// rail, an AIM-7, AIM-54 or AIM-120 under the pylon), 2 and 7 under the
/// intake nacelles (the tanks), 3 to 6 the tunnel pallets between the
/// nacelles (AIM-54s or AIM-7s, two ahead and two behind):
///
/// - record 4, the tunnel (AIM-54s): 1.25 ft either side of the centreline
///   (was 3.0, and 2.5 after PY3's move aside), on tunnel pallets whose
///   pairs one behind another close up to [`PALLET_GAP`] either side of
///   1.5 ft forward, so the front pair hangs about where the tanks hung and
///   the rear pair just behind it (front 1.6 to 14.6 ft, rear -11.6 to
///   1.4 ft forward);
/// - record 5, the tanks: under the nacelles, 4.75 ft out (was 3.0, in the
///   tunnel), at the record's 6.67 ft forward, their tops under the lowest
///   part of the nacelle along them;
/// - record 6, the glove pylon (AIM-120): 7.5 ft out (was 6.0, beside the
///   nacelle), at the record's 4.67 ft forward;
/// - record 7, the AIM-9: on that pylon's shoulder rail, [`SHOULDER_OUT`]
///   outboard of it (8.75 ft out, was 8.67), its nose level with the
///   AIM-120's (6.0 ft forward, was 1.67).
///
/// The Yak-141 (John 2026-10-14: "the wingtip is actually a wing pylon,
/// and both pylons are fully nestled under the wing"): its two wing rows
/// are its inner and outer underwing pylons, both well inside the swept
/// wing's chord, each rail's front at the leading edge, so the missiles'
/// noses reach a little ahead of it ([`YAK141_INNER`], [`YAK141_OUTER`]).
///
/// How far out the F-15C's wing pylon is, feet (John 2026-10-20: "the whole
/// thing needs to be moved inward, kind of like the real F-15"). The source
/// row is 16.67 ft out, at the wing's outer third; the real Eagle's pylon
/// hangs about 9 to 10 ft of its 21 ft semispan out, and the model's
/// semispan is 22.8 ft, so 11 ft lands on John's marks (fitted).
pub const F15_WING_OUT: f64 = 11.;

/// How far forward the F-15C's wing pylon is (row 5; row 7's tank pylon
/// 1.2 ft ahead of it, as before), feet from the reference point (John
/// 2026-10-20: "the pylons need to be moved forward, almost to the tip of
/// the front of the wing"). The model's wing at 11 ft out reaches 5.25 ft
/// forward, and the pylon's front stood 7.4 ft behind that at -5.5; 1.5
/// puts the pylon's front just behind the leading edge and the Sidewinders'
/// noses a little ahead of it, as on the real Eagle (fitted).
pub const F15_WING_FORWARD: f64 = 1.5;

/// The F-15C (John 2026-10-15: "the fuselage mounts for the missiles appear
/// under the wing instead of on the bottom of the fuselage", "the wing
/// pylons are a little too far forward"): record 4's four AIM-7/AIM-120s
/// on the lower outer corners of the intake ducts, 5 ft out, two in tandem
/// a side centred 1 ft back, their underside read from 8 ft below the
/// reference point because the record lies inside the duct
/// ([`Hang::FromBelow`]); record 5's twin-rail wing pylon 5.5 ft back, at
/// mid-chord. The F-16C's middle (row 6) and outer (row 7) underwing
/// pylons move aft under the chord (John 2026-10-15: the pylons and stores
/// stuck out ahead of the leading edge). The Mi-24's AT-2 row (agent
/// decision under the same fleet review) hangs under the stub wing, 12 ft
/// out and 5 ft back, instead of from the rotor disk above its record. The
/// numbers are agent decisions read from the models.
pub fn station_move(id: AircraftId, hardpoint: usize) -> Option<StationMove> {
    let at = |location, right, forward, hang| {
        Some(StationMove {
            location,
            right,
            forward,
            hang,
        })
    };
    // The Tornado IDS (Clean) hangs its stations exactly where the Combat
    // version does (John, 2026-11-12, TOR-13).
    // A variant hangs its stations where its base does (VAR-1, 2026-12-18,
    // John's decision 5): the F-15J's, F-16A skins', Mirage 2000 desert's,
    // Su-27 snow's and Su-35 forest's rows are the base's rows.
    let id = id.source().base();
    match (id, hardpoint) {
        // F-15C, John 2026-10-15: lower outer intake corners, two missiles
        // in tandem per side; wing dual rails a little further aft.
        (AircraftId::F15, 4) => at(Location::Fuselage, 5., -1., Hang::FromBelow { up: -8. }),
        (AircraftId::F15, 5) => at(
            Location::Wing,
            F15_WING_OUT,
            F15_WING_FORWARD,
            Hang::AsRecorded,
        ),
        (AircraftId::F15, 6) => at(Location::Centerline, 0., -3., Hang::FromBelow { up: -8. }),
        (AircraftId::F15, 7) => at(
            Location::Wing,
            F15_WING_OUT,
            F15_WING_FORWARD + 1.2,
            Hang::AsRecorded,
        ),
        (AircraftId::F22 | AircraftId::F22n | AircraftId::Faxx, 8) => {
            at(Location::Wing, 12., -6., Hang::FromBelow { up: -6. })
        }
        (AircraftId::Mig29, 8) => at(Location::Centerline, 0., -2., Hang::FromBelow { up: -8. }),
        (AircraftId::Rafale, 9) => at(Location::Centerline, 0., -4., Hang::FromBelow { up: -8. }),
        (AircraftId::F16C, 9) => at(Location::Wing, 7., -1., Hang::FromBelow { up: -6. }),
        // Mi-24's source row is ahead of the stub wing, so it sees the
        // rotor disk. Put the twin rails near the outer stub-wing ends,
        // behind the leading edge and clear of the baked-in pods.
        (AircraftId::Mi24, 2) => at(Location::Wing, 12., -5., Hang::AsRecorded),
        // MiG-31, John 2026-11-08: the four AA-9s hang in two tandem pairs
        // under the fuselage, side by side either side of the centreline,
        // front pair ahead, close under the belly like the real aircraft's
        // semi-recessed R-33s; the AA-8s hang on standard wing pylons under
        // the drawn wing, outboard of the AA-9s. The record rows, masks and
        // capacities are unchanged; only the drawn positions move.
        (AircraftId::Mig31, 4) => at(
            Location::Wing,
            MIG31_R33[0],
            MIG31_R33[1],
            Hang::PalletsFromBelow { up: -8., drop: 0.1 },
        ),
        (AircraftId::Mig31, 5) => at(Location::Wingtip, MIG31_AA8[0], MIG31_AA8[1], Hang::Wing),
        // F-16C source rows represent middle (3/7), outer (2/8) and tip
        // (1/9) stations. The wet inner pair (4/6) has no source row.
        // Origins include each mesh's forward bias: the AMRAAM body's
        // centre is 3.33 ft ahead of its origin, the Maverick's 0.34 ft.
        (AircraftId::F16C, 6) => at(Location::Wing, 32. / 3., -3., Hang::AsRecorded),
        (AircraftId::F16C, 7) => at(Location::Wing, 43. / 3., -7., Hang::AsRecorded),
        (AircraftId::F14, 4) => at(Location::Fuselage, 1.25, F14_PALLETS_FORWARD, Hang::Pallets),
        (AircraftId::F14, 5) => at(
            Location::Fuselage,
            4.75,
            20. / 3.,
            Hang::Lowest { half: 6.5 },
        ),
        (AircraftId::F14, 6) => at(
            Location::Wing,
            F14_GLOVE,
            F14_GLOVE_FORWARD,
            Hang::AsRecorded,
        ),
        (AircraftId::F14, 7) => at(
            Location::Wing,
            F14_GLOVE + SHOULDER_OUT,
            F14_SHOULDER_FORWARD,
            Hang::Shoulder {
                pylon_forward: F14_GLOVE_FORWARD,
            },
        ),
        // The Yak-141: two underwing pylons a side, both well inboard under
        // the wing's chord, their rails' fronts at the leading edge.
        (AircraftId::Yak141, 4) => at(
            Location::Wing,
            YAK141_INNER[0],
            YAK141_INNER[1],
            Hang::AsRecorded,
        ),
        (AircraftId::Yak141, 5) => at(
            Location::Wing,
            YAK141_OUTER[0],
            YAK141_OUTER[1],
            Hang::AsRecorded,
        ),
        // The Flankers: the tunnel between the engines, the intake pylons,
        // the middle and outer underwing pylons (the wingtip rails stay).
        (AircraftId::Su27 | AircraftId::Su35, 5) => at(
            Location::Centerline,
            0.,
            FLANKER_TUNNEL_FORWARD,
            Hang::Pallets,
        ),
        (AircraftId::Su27 | AircraftId::Su35, 6) => at(
            Location::Fuselage,
            FLANKER_INTAKE[0],
            FLANKER_INTAKE[1],
            Hang::Lowest { half: 6. },
        ),
        // The A-10: the twin-rail row recorded at the main gear pod moves
        // out on the wing, just outboard of the pod, and the next row out
        // halfway to the outermost pylon (John 2026-10-14).
        (AircraftId::A10, 6) => at(Location::Wing, A10_WING[0], 0., Hang::AsRecorded),
        (AircraftId::A10, 7) => at(Location::Wing, A10_WING[1], 0., Hang::AsRecorded),
        // Mirage F1, John 2026-11-11 (round 3, M1): the belly row, capped at
        // two stores by `aircraft_stations::cap_capacity`, one a side, hangs
        // out at the clean slot (fitted).
        (AircraftId::Mf1, 5) => at(Location::Wing, MF1_BELLY_OUT, 0., Hang::AsRecorded),
        // The Tornado's inner wing pair (row 7, John 2026-11-11, round 3 T1):
        // on the swinging wing panel, outboard of the sweep pivot, where the
        // real aircraft's inboard swivelling pylons are, so the swivel
        // (`swing::swivels`) carries it.
        (AircraftId::Tornado, 7) => at(
            Location::Wing,
            TORNADO_WING_INNER[0],
            TORNADO_WING_INNER[1],
            Hang::AsRecorded,
        ),
        // The Tornado's AIM-9 side rails (row 8, TOR-6b, John 2026-11-11): on
        // a rail on the same inboard swivelling pylon as row 7, as the F-14's
        // glove-pylon Sidewinder rides its pylon's shoulder. Update (TOR-11,
        // John 2026-11-12): on the pylon's inboard flank, facing the
        // fuselage, as the real aircraft's rails are, not the outboard one.
        (AircraftId::Tornado, 8) => at(
            Location::Wing,
            TORNADO_WING_INNER[0] - SHOULDER_OUT,
            TORNADO_WING_INNER[1] + TORNADO_RAIL_FORWARD,
            Hang::InboardRail {
                pylon_forward: TORNADO_WING_INNER[1],
            },
        ),
        // The Tornado IDS (Combat)'s outer wing pylons (stations 9 and 10, past
        // the nine source rows; John, 2026-11-12, TOR-13): the BOZ-107 on the
        // right wing, the Sky Shadow on the left, on the swinging panel
        // outboard of the inner pylon like rows 7 and 8, so the swivel carries
        // them and the wing's own position (TOR-12) moves them.
        (AircraftId::Tornado, 9) => at(
            Location::Wing,
            TORNADO_WING_OUTER[0],
            TORNADO_WING_OUTER[1],
            Hang::AsRecorded,
        ),
        (AircraftId::Tornado, 10) => at(
            Location::Wing,
            -TORNADO_WING_OUTER[0],
            TORNADO_WING_OUTER[1],
            Hang::AsRecorded,
        ),
        // The F-111F's inner wing pair (rows 5 and 6, the two swivelling
        // pylons a wing; F111-3, 2026-11-15): the record's span (29 and 41
        // raw units, a third of a foot each, times the size fit's x factor)
        // and the placed panel's mid-chord there ([`super::swing::F111F`]),
        // so the swivel about the F-111F's pivot ([`Rack::swing`]) carries
        // them and the pylon stands in the middle of the chord at every
        // sweep (TOR-14's rule). The outer rows 7 and 8 are fixed and stay
        // where the record puts them (F111-5 measures every station).
        (AircraftId::F111, 5 | 6) => {
            let out = F111_WING_INNER[hardpoint - 5];
            at(
                Location::Wing,
                out,
                super::swing::F111F
                    .mid_chord(out)
                    .expect("the F-111F has a panel outline"),
                Hang::AsRecorded,
            )
        }
        // The F-111F's outer wing pair (rows 7 and 8, the two fixed pylons a
        // wing; F111-5, 2026-11-16): the record's span and the panel's
        // mid-chord there, like the inner pair, so the pylon stands in the
        // middle of the chord. The wing carries them (`swing::carries`), held
        // to 26 degrees of sweep or less while they hold a store, so a store on
        // one never leaves the wing.
        (AircraftId::F111, 7 | 8) => {
            let out = F111_WING_OUTER[hardpoint - 7];
            at(
                Location::Wing,
                out,
                super::swing::F111F
                    .mid_chord(out)
                    .expect("the F-111F has a panel outline"),
                Hang::AsRecorded,
            )
        }
        // The F-111F's two AIM-9 rails (rows 10 and 11, F111-5): on the
        // outboard shoulder of the inner pair's pylons, as the F-14's glove
        // pylon (not the Tornado's inboard flank: the pylon at row 5 stands
        // 0.85 ft outboard of the sweep pivot and 0.85 ft from the wing root,
        // so a missile on its inboard flank enters the glove, 0.26 ft spread
        // and 0.38 ft at 72.5 degrees), carried and swivelled with the pylon
        // they hang from.
        (AircraftId::F111, 10 | 11) => {
            let out = F111_WING_INNER[hardpoint - 10];
            let forward = super::swing::F111F
                .mid_chord(out)
                .expect("the F-111F has a panel outline");
            at(
                Location::Wing,
                out + SHOULDER_OUT,
                forward + F111_RAIL_FORWARD,
                Hang::Shoulder {
                    pylon_forward: forward,
                },
            )
        }
        // The Su-34 (SU34-5, 2026-11-16): the Flankers' real-station table
        // again, rows 6 to 8 (no per-station source was found, opinionated):
        // the four fuselage stores two a side under the intake ducts, the wing
        // row of four on the middle and outer underwing pylons, the wingtip
        // rails unchanged. The two inner underwing pylons have no row and
        // stay unplaced.
        (AircraftId::Su34, 6) => at(
            Location::Fuselage,
            SU34_INTAKE[0],
            SU34_INTAKE[1],
            Hang::Lowest { half: 6. },
        ),
        (AircraftId::Su34, 7) => at(Location::Wing, SU34_WING[0], SU34_WING[1], Hang::Separate),
        (AircraftId::Su27, 7) => at(Location::Wing, SU27_WING[0], SU27_WING[1], Hang::Separate),
        (AircraftId::Su35, 7) => at(Location::Wing, SU35_WING[0], SU35_WING[1], Hang::Separate),
        _ => None,
    }
}

/// The A-10's wing pylons for its rows 6 and 7, feet out (John 2026-10-14,
/// on a head-on picture: "the double pylons are attached to the bottom of
/// the gear/sensor things"; the spans are read from his marks). Retail
/// records row 6 8.33 ft out, over the main gear pod (the station moved
/// aside to 7.83 since nr-yak and hung under the pod, 2 ft below the other
/// pylons), and row 7 13.33 ft out. The real A-10's stations 3 and 9 are
/// just outboard of the gear pods, 2 and 10 between them and the outermost.
/// Row 6 now hangs its twin rail 10.75 ft out, 1 ft under the wing, its
/// Mavericks clear of the pod (which runs to about 8.5 ft out); row 7 its
/// single Maverick 14.75 ft out; row 8 stays 18.33 ft out and row 5 inboard
/// of the pod.
const A10_WING: [f64; 2] = [10.75, 14.75];

/// How much lower than the standard 2 inch rail a fuselage row's stores hang,
/// feet, with the record's position kept: the Mirage 2000's belly pairs (row
/// 5) take the MiG-31's fitted 0.1 ft drop (John, 2026-11-10, opinionated;
/// the 0.1 ft is the MiG-31's agent-fitted value, [`Hang::PalletsFromBelow`]),
/// which cuts the AS-15's fin entry into the belly from 0.56 to 0.75 ft; the
/// R530 and R550 take the same drop. The F-15E's row 7 bomb pair takes the same
/// 0.1 ft (John, 2026-11-10, opinionated). Zero everywhere else.
pub fn rail_drop(id: AircraftId, hardpoint: usize) -> f64 {
    match (id.base(), hardpoint) {
        (AircraftId::M2000, 5) => M2000_BELLY_DROP,
        // John, 2026-11-10 (F15E-5, round 2, opinionated): the F-15E's
        // conformal-style bomb pair (row 7) takes the same 0.1 ft drop, which
        // cuts the aft inboard bombs' entry into the intake flank.
        (AircraftId::F15E, 7) => M2000_BELLY_DROP,
        _ => 0.,
    }
}

/// The Mirage 2000 belly rail drop, feet ([`rail_drop`]).
const M2000_BELLY_DROP: f64 = 0.1;

/// How far out the Mirage F1's capped belly row hangs, feet right of the
/// centreline (John, 2026-11-11, round 3 item M1, opinionated: "move it out to
/// the measured clean slot"; the value is fitted, an agent decision, and no
/// source gives the real lateral offset). It is where the outer tank of the
/// record's four hung, measured clean of the main gear (0.63 ft) and the belly
/// (0.86 ft). The record's own row is 2.07 ft out on the scaled shape, and a
/// tank there stands in the gear plate. The store hangs on the standard 1 ft
/// wing pylon at that spot (the `Hang::AsRecorded` rule).
const MF1_BELLY_OUT: f64 = 3.24;

/// How far a wingtip station's stores hang off the tip edge the tip rule
/// finds, [outboard, down] feet (positive down), per aircraft and record:
/// zero everywhere except the Mirage F1's row 7, whose `R550.JT` pair enters
/// the thin wingtip by 1.48 ft on the rule's own centre line (John,
/// 2026-11-11, round 3 item M2, opinionated: a fitted tip offset, outboard or
/// down, the smallest that clears the tip; the stores stay on the tip rail).
/// Guarded to the retail wingtip record (the row's own station: a Wingtip
/// row of two stores). The value is fitted, an agent decision: 1.1 ft
/// outboard is the smallest that takes the `R550.JT` fins clear of the tip
/// edge (1.0 ft still reads 1.17 and 1.44 ft; down needs 1.6 ft).
pub fn tip_offset(id: AircraftId, hardpoint: usize, h: &Hardpoint) -> [f64; 2] {
    match (id, hardpoint) {
        (AircraftId::Mf1, 7)
            if Location::from_byte(h.location) == Location::Wingtip && h.count == 2 =>
        {
            MF1_TIP_OFFSET
        }
        _ => [0.; 2],
    }
}

/// The Mirage F1's wingtip offset, feet, [outboard, down] ([`tip_offset`]).
const MF1_TIP_OFFSET: [f64; 2] = [1.1, 0.];

/// The MiG-31's four AA-9 row, [feet right of the centreline, feet forward]:
/// two stores a side on tunnel pallets, the front pair first, under the
/// fuselage about 2 ft either side of the centreline (John 2026-11-08,
/// opinionated; the position is fitted from the model). The belly is about
/// 3.7 ft below the reference there; the 2 inch rail is dropped 0.1 ft so
/// the wide upper fins enter the belly only to 0.48 ft, still close under it
/// like the real aircraft's semi-recessed R-33s. Retail records the row as
/// one Wing row 8.33 ft out at 0 ft forward with four stores; the record's
/// location, mask and capacity are unchanged.
const MIG31_R33: [f64; 2] = [2.0, 1.5];

/// The MiG-31's AA-8 row, [feet right of the centreline, feet forward]: the
/// record's 16.67 ft out and 0 ft forward, on a standard 1 ft wing pylon
/// under the drawn wing (John 2026-11-08, opinionated). The 22% wide shape
/// reaches 27 ft, so the record's Wingtip position is mid-wing; the pylon,
/// not a tip edge, carries the store. The value is the record's own lateral
/// position, not a fitted move.
const MIG31_AA8: [f64; 2] = [50. / 3., 0.];

/// Where the Flankers' tunnel stations (between the engines, on the
/// centreline) are centred, feet forward: two stores hang one behind the
/// other 0.25 ft apart ([`PALLET_GAP`]), about 1 ft and 13 ft behind the
/// intake lips; one hangs here (agent decision read from the models).
const FLANKER_TUNNEL_FORWARD: f64 = -1.0;
/// The Flankers' intake pylons, [feet out, feet forward]: under the middle
/// of each intake duct (the Su-27 model's run 2.5 to 6.5 ft out, the
/// Su-35's 3 to 6 ft), 4.5 ft out, a little behind the intake lips, under
/// the lowest part of the duct along the store (retail records the row
/// 8 ft out, beside the duct, at 2.67 ft forward).
const FLANKER_INTAKE: [f64; 2] = [4.5, 2.0];
/// The Su-27's row of four wing missiles (retail 17 ft out, 1.33 ft back,
/// on one twin rail since nr-yak), centred between its middle pylon (14 ft
/// out, 0.4 ft back) and its outer pylon (18 ft out, 3.4 ft back), both
/// rails' fronts about 1.5 ft behind the swept leading edge: the model's
/// leading edge droops 1.6 ft below the wing's underside over its front
/// 1.5 ft, and an AA-11's nose further forward runs into it. The inner
/// underwing pylon (about 10 ft out) has no retail row and is not drawn.
const SU27_WING: [f64; 2] = [16.0, -1.9];
/// The Su-34's intake pylons and wing row (SU34-5): the Flankers' own
/// ([`FLANKER_INTAKE`], [`SU27_WING`]) until the stores preview says otherwise.
const SU34_INTAKE: [f64; 2] = FLANKER_INTAKE;
const SU34_WING: [f64; 2] = SU27_WING;
/// The Su-35's (canard Su-27M) row: middle pylon 13 ft out, outer 17 ft
/// out (its wing is shorter, 24.3 ft half span against 26.3).
const SU35_WING: [f64; 2] = [15.0, -0.9];

/// The Yak-141's inner underwing pylon, [feet out, feet forward] (agent
/// decision read from the model, John 2026-10-14: "both pylons are fully
/// nestled under the wing"): 7.5 ft out, 2.3 ft outboard of the body's
/// side, where the swept leading edge is about 0.8 ft forward and the
/// trailing edge 11 ft back; its AA-10 (14.8 ft) centred 2.8 ft back puts
/// its 6.7 ft rail's front 0.25 ft behind the leading edge and its nose
/// 4.6 ft ahead of it. Retail records the row 8.33 ft out at 0 ft forward.
const YAK141_INNER: [f64; 2] = [7.5, -2.8];
/// The Tornado's inboard swivelling wing pylon (`TOR.PT` row 7), feet out and
/// forward, fitted (agent decision 2026-11-11, John's round-3 answer T1: on the
/// swinging wing panel, outboard of the 6.33 ft sweep pivot, where the real
/// aircraft's inboard swivelling pylons are; their position is not in any
/// source found, only that the pivots sit in the fixed inboard glove and that
/// each wing carries two swivelling pylons). 9.5 ft out is 3.2 ft outboard of
/// the pivot and 12.5 ft inboard of the spread tip (22 ft out); 1.5 ft forward
/// is a little ahead of the panel's mid chord there (leading edge 3.2 ft
/// forward, trailing edge 3.4 ft aft at that span), so a store about 7 ft long
/// hangs with its nose about 1.8 ft ahead of the leading edge, as underwing
/// stores do. Retail records the row 3.67 ft out and 3 ft forward, inside the
/// fuselage side. Chosen from a grid of 8.5, 9.5 and 10.5 ft out by -1, 1.5
/// and 3 ft forward as the position where the default Mk 82 and the Mk 84
/// clear the airframe at every sweep and the largest alternative (the GBU-30)
/// enters it least. The station stays under the wing surface and its store
/// streamwise from 25 to 67 degrees (docs/spec/stores-on-pylons.md).
///
/// Update (TOR-12, John 2026-11-12): the pylon stays where it was on the wing
/// panel, so it moves with the panel's new place ([`super::swing::WING_IN_FT`]
/// in, [`super::swing::WING_FORWARD_FT`] forward): 7.96 ft out, 1.7 ft forward.
/// The left side mirrors it, since the left panel now mirrors the right one.
///
/// Update (TOR-14, John 2026-11-13: "all pylons need to be centered on the
/// wing"): the span stays 7.96 ft out and the pylon's centre moves to the
/// placed panel's mid-chord there ([`super::swing::mid_chord`]), 0.38 ft aft
/// of the reference point, so the pylon stands in the middle of the chord at
/// every sweep. It was 1.70 ft forward, 2.1 ft ahead of the middle.
const TORNADO_WING_INNER: [f64; 2] = [
    9.5 - super::swing::WING_IN_FT,
    super::swing::mid_chord(9.5 - super::swing::WING_IN_FT),
];

/// The Tornado IDS (Combat)'s outer swivelling wing pylon, feet out and
/// forward (TOR-13, fitted, agent decision 2026-11-12; see
/// docs/spec/stores-on-pylons.md). Update (TOR-12, 2026-11-12): the same place
/// on the wing panel as before, so it moves with the panel's new place: 14.46
/// ft out, 1.7 ft forward.
/// Update (TOR-14, 2026-11-13): the span stays; the pylon's centre is the
/// placed panel's mid-chord there, 2.22 ft aft of the reference point (it was
/// 1.70 ft forward, 1.2 ft ahead of the leading edge when the wing is spread).
const TORNADO_WING_OUTER: [f64; 2] = [
    16. - super::swing::WING_IN_FT,
    super::swing::mid_chord(16. - super::swing::WING_IN_FT),
];

/// How far ahead of the inboard swivelling pylon's own store the Tornado's
/// AIM-9 side rail hangs its missile, feet (TOR-6b, fitted, agent decision
/// 2026-11-11; see docs/spec/stores-on-pylons.md).
const TORNADO_RAIL_FORWARD: f64 = 0.0;

/// The F-111F's two swivelling inner pylons' spans, feet out (F111-3,
/// 2026-11-15): the record's raw x (29 and 41) over three, times the x factor
/// of the size fit ([`tore_formats::aircraft::scale::F111_SHAPE_SCALE`]), so
/// 8.30 and 11.74 ft: the same place the record puts them on the scaled
/// shape, only the forward coordinate moves (to the mid-chord).
const F111_WING_INNER: [f64; 2] = [
    29. / 3. * tore_formats::aircraft::scale::F111_SHAPE_SCALE[0],
    41. / 3. * tore_formats::aircraft::scale::F111_SHAPE_SCALE[0],
];

/// The F-111F's two fixed outer pylons' spans, feet out (F111-5, 2026-11-16):
/// the record's raw x (54 and 65) over three, times the size fit's x factor,
/// 15.46 and 18.62 ft, where the record already puts them; only the forward
/// coordinate moves, to the panel's mid-chord.
const F111_WING_OUTER: [f64; 2] = [
    54. / 3. * tore_formats::aircraft::scale::F111_SHAPE_SCALE[0],
    65. / 3. * tore_formats::aircraft::scale::F111_SHAPE_SCALE[0],
];

/// How far ahead of the inner pylon's own store the F-111F's AIM-9 rail hangs
/// its missile, feet (F111-5, fitted, the Tornado's [`TORNADO_RAIL_FORWARD`]).
const F111_RAIL_FORWARD: f64 = 0.0;

/// The Yak-141's outer underwing pylon (retail's row 16.67 ft out, which
/// is past two thirds of the model's 18.5 ft half span, by the tip): 11 ft
/// out, where the leading edge is about 2 ft back; its AA-11 (9.5 ft)
/// centred 4.4 ft back puts its 4.3 ft rail's front 0.25 ft behind the
/// leading edge, its nose 2.35 ft ahead of it and its tail 1.8 ft ahead
/// of the trailing edge.
const YAK141_OUTER: [f64; 2] = [11.0, -4.4];

/// [`placed`] for source record `hardpoint` of aircraft `id`: at the real
/// station where [`station_move`] moves it (no move aside there: the
/// station is placed by hand), otherwise where [`placed`] puts it.
pub fn placed_on(
    id: AircraftId,
    hardpoint: usize,
    h: &Hardpoint,
    model: Option<&Underside>,
) -> (Vector, Rack) {
    if h.location == Location::InternalBay.byte()
        && let Some(mount) = super::bays::station(id, hardpoint)
    {
        // A reviewed bay station (`bays::STATIONS`): the F-22's three bays,
        // fitted inside the Raptor's belly and intake skins, and the F-117's
        // two, fitted under its belly. Coordinates and tandem fit:
        // docs/spec/stores-on-pylons.md, "F-22 naval stores" and "F-117
        // weapon bays".
        return (
            mount,
            Rack {
                location: MAGAZINE_BYTE,
                // A bay that hangs its stores in a grid carries it
                // ([`Rack::grid`], B2-5).
                tip: super::bays::grid(id, hardpoint).map(|[w, l, _]| [w as f32, l as f32]),
                // The ceiling over the stores, where the model's underside is
                // read for a pylon ([`Rack::grid_ceiling`]).
                over: [
                    super::bays::grid(id, hardpoint).map(|[_, _, c]| c as f32),
                    None,
                    None,
                    None,
                    None,
                ],
                ..Rack::from_source(h)
            },
        );
    }
    let axes = tore_formats::aircraft::scale::right_up_forward(id);
    if h.location == Location::Wing.byte()
        && matches!(
            (id.source(), hardpoint),
            (
                AircraftId::B52,
                tore_formats::aircraft::stations::B52_PYLONS
            ) | (
                AircraftId::Tu95,
                tore_formats::aircraft::stations::TU95_WING_PYLONS
            )
        )
    {
        // The B-52's underwing pylon pair (B52-5) and the Tu-95's (T95-5): a
        // wing station placed as the record says, its stores hung from one
        // adapter beam (the 3 ft span missiles cross fins on the generic rack).
        let (mount, mut rack) = placed_scaled(h, model, axes);
        rack.location = BEAM_BYTE;
        return (mount, rack);
    }
    let Some(moved) =
        station_move(id, hardpoint).filter(|m| m.location == Location::from_byte(h.location))
    else {
        let (mount, mut rack) = placed_scaled(h, model, axes);
        let drop = rail_drop(id, hardpoint);
        if drop > 0. && rack.location() == Location::Fuselage {
            for over in &mut rack.over {
                *over = over.map(|h| h - drop as f32);
            }
        }
        let [out, down] = tip_offset(id, hardpoint, h);
        if rack.location() == Location::Wingtip
            && let Some(tip) = &mut rack.tip
        {
            tip[0] += out as f32;
            tip[1] -= down as f32;
        }
        return (mount, rack);
    };
    let mut mount: Vector = std::array::from_fn(|i| f64::from(h.position[i]) / 3. * axes[i]);
    mount[0] = moved.right;
    mount[2] = moved.forward;
    let mut rack = Rack::from_source(h);
    // The Eagle's two Sidewinder rails sit on the sides of the wing pylon,
    // above the independent tank's lugs (fitted; requested 2026-10-15).
    if id.base() == AircraftId::F15 && hardpoint == 5 {
        rack.location = SHOULDER_BYTE;
    }
    let (pylon, forward) = match moved.hang {
        Hang::Shoulder { pylon_forward } => {
            rack.location = SHOULDER_BYTE;
            (moved.right - SHOULDER_OUT, pylon_forward)
        }
        Hang::InboardRail { pylon_forward } => {
            rack.location = INBOARD_RAIL_BYTE;
            (moved.right + SHOULDER_OUT, pylon_forward)
        }
        Hang::Pallets | Hang::PalletsFromBelow { .. } => {
            rack.location = TUNNEL_BYTE;
            (moved.right, mount[2])
        }
        Hang::Wing => {
            rack.location = Location::Wing.byte();
            (moved.right, mount[2])
        }
        Hang::Separate => {
            rack.location = SEPARATE_BYTE;
            (moved.right, mount[2])
        }
        _ => (moved.right, mount[2]),
    };
    if let Some(model) = model {
        let from = match moved.hang {
            Hang::FromBelow { up } | Hang::PalletsFromBelow { up, .. } => up,
            _ => mount[1],
        };
        // TOR-14 (2026-11-13): the simulation reads the retail wing, which
        // lies 1.54 ft further out and 0.20 ft further aft than the placed
        // panel the swivelling stations are placed on (TOR-12), so a placed
        // point is read at its retail place.
        // SWING-1: the placement is the aircraft's swing spec's.
        let swing = super::swing::spec(id).filter(|spec| spec.swivels(hardpoint));
        let (read_right, read_forward) = match swing {
            Some(spec) => (
                pylon + pylon.signum() * spec.placement.in_ft,
                forward - spec.placement.forward_ft,
            ),
            None => (pylon, forward),
        };
        rack.over = sample_points(read_right, read_forward)
            .map(|(r, f)| model.height(r, f, from, 6).map(|h| h as f32));
        if let Hang::PalletsFromBelow { drop, .. } = moved.hang {
            for over in &mut rack.over {
                *over = over.map(|h| h - drop as f32);
            }
        }
        if moved.hang == Hang::Separate {
            // Each pylon's own surface, where it stands.
            for (index, sign) in [(sample::INBOARD, -1.), (sample::OUTBOARD, 1.)] {
                let r = pylon + sign * SEPARATE_SPREAD;
                let f = forward - sign * SEPARATE_SPREAD * SEPARATE_SWEEP;
                rack.over[index] = model.height(r, f, from, 6).map(|h| h as f32);
            }
        }
        // TOR-12 (John 2026-11-12): the Tornado's wing panel stands 0.1167 ft
        // higher than the retail wing this model is read from (the drawing
        // rig places the panel, `tornado_animation::wing_point`; the
        // simulation reads the retail shape), so the surface a swivelling
        // pylon hangs from is that much higher, and the pylon stays at the
        // same place on the panel (1.0 ft deep, not 1.12).
        if let Some(spec) = swing {
            for over in &mut rack.over {
                *over = over.map(|h| h + spec.placement.up_ft as f32);
            }
        }
        if let Hang::Lowest { half } = moved.hang {
            let steps = (half / 0.5).round() as i32;
            rack.over[sample::RECORD] = (-steps..=steps)
                .filter_map(|k| model.height(pylon, mount[2] + f64::from(k) * 0.5, from, 6))
                .reduce(f64::min)
                .map(|h| h as f32);
        }
    }
    (mount, rack)
}

/// The hardpoint records an aircraft's default load is built from: the
/// source records, except the A-4E's, whose default load is the real
/// aircraft's three tanks (John 2026-10-13: "A-4E: the real three tanks
/// (centreline + inner wings)"). Retail loads four 150 gallon tanks on the
/// inner wing row (5.7 ft out) and four Mk 82s on a one-sided row by the
/// fuselage, which [`placed`] hangs on the centreline. Here the inner row
/// holds two (one a wing, the most it can then take, as the real inner
/// pylons do) and the centreline row one tank in place of the Mk 82s, which
/// stay loadable there. About 1,000 lb less fuel than retail's four.
///
/// The Tornado's tank row starts with one tank, not its pair (John
/// 2026-11-11, [`tore_formats::aircraft::stations::default_counts`]).
pub fn default_records(a: &tore_formats::aircraft::Aircraft) -> Vec<Hardpoint> {
    let mut records = a.hardpoints.clone();
    // The Tornado's one centreline tank (John, 2026-11-11), guarded to the
    // retail row inside the rule.
    tore_formats::aircraft::stations::default_counts(a.id, &mut records);
    if a.id == tore_formats::aircraft::AircraftId::A4E {
        let tank = records
            .iter()
            .find(|h| h.store.as_deref().is_some_and(|s| s.ends_with(".GAS")))
            .and_then(|h| h.store.clone());
        for h in &mut records {
            let x = (f64::from(h.position[0]) / 3.).abs();
            match (h.location, h.store.as_deref()) {
                // The inner wing row's tanks: one a wing.
                (4, Some(s)) if s.ends_with(".GAS") => h.count = 2,
                // The one-sided row by the fuselage (the centreline station):
                // a tank instead of its Mk 82s.
                (4, Some(s)) if s.ends_with(".JT") && h.flags & PAIRED_FLAG == 0 && x < 3. => {
                    if let Some(tank) = &tank {
                        h.store = Some(tank.clone());
                        h.count = 1;
                    }
                }
                _ => {}
            }
        }
    }
    records
}

/// An aircraft model's faces in feet, for finding its underside over a
/// pylon: the clean shape, right, forward and up.
#[derive(Clone, Debug, Default)]
pub struct Underside {
    triangles: Vec<[[f64; 3]; 3]>,
}

impl Underside {
    /// `shape`'s faces, scaled to feet by `scale`.
    pub fn of(shape: &Shape, scale: f64) -> Self {
        let mut triangles = Vec::new();
        for face in &shape.faces {
            let p: Vec<[f64; 3]> = face
                .positions
                .iter()
                .map(|q| q.map(|v| f64::from(v) * scale))
                .collect();
            for i in 1..p.len().saturating_sub(1) {
                triangles.push([p[0], p[i], p[i + 1]]);
            }
        }
        Self { triangles }
    }
    /// The height (feet up) of the lowest face straight over the point
    /// `right`, `forward` (feet) that is at most 12 ft above `from`, or
    /// `None` where there is none.
    pub fn over(&self, right: f64, forward: f64, from: f64) -> Option<f64> {
        let mut lowest: Option<f64> = None;
        for [a, b, c] in &self.triangles {
            // Barycentric weights of the point in the triangle's plan view.
            let d = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1]);
            if d.abs() < 1e-9 {
                continue;
            }
            let u = ((b[1] - c[1]) * (right - c[0]) + (c[0] - b[0]) * (forward - c[1])) / d;
            let v = ((c[1] - a[1]) * (right - c[0]) + (a[0] - c[0]) * (forward - c[1])) / d;
            let w = 1. - u - v;
            if u < 0. || v < 0. || w < 0. {
                continue;
            }
            let height = u * a[2] + v * b[2] + w * c[2] - from;
            if (0. ..=12.).contains(&height) && lowest.is_none_or(|l| height < l) {
                lowest = Some(height);
            }
        }
        lowest.map(|h| from + h)
    }
    /// The model's outermost point on the right at most 0.3 ft outboard of
    /// `right` and 4 ft inboard of it, between `forward[0]` and `forward[1]`
    /// and within 3 ft of `up`: [how far right, lowest, highest] of the model
    /// within 0.3 ft of that edge, feet; `None` when nothing is there.
    pub fn tip_edge(&self, right: f64, up: f64, forward: [f64; 2]) -> Option<[f64; 3]> {
        let mut points = Vec::new();
        for triangle in &self.triangles {
            for i in 0..3 {
                let [mut a, mut b] = [triangle[i], triangle[(i + 1) % 3]];
                if a[1] > b[1] {
                    std::mem::swap(&mut a, &mut b);
                }
                if b[1] < forward[0] || a[1] > forward[1] {
                    continue;
                }
                let at = |t: f64| -> [f64; 3] { std::array::from_fn(|k| a[k] + t * (b[k] - a[k])) };
                let span = b[1] - a[1];
                let [t0, t1] = if span < 1e-9 {
                    [0., 1.]
                } else {
                    [
                        ((forward[0] - a[1]) / span).max(0.),
                        ((forward[1] - a[1]) / span).min(1.),
                    ]
                };
                points.extend([at(t0), at(t1)]);
            }
        }
        let near =
            |q: &[f64; 3]| q[0] <= right + 0.3 && q[0] >= right - 4. && (q[2] - up).abs() <= 3.;
        let edge = points
            .iter()
            .filter(|q| near(q))
            .map(|q| q[0])
            .fold(f64::MIN, f64::max);
        if edge == f64::MIN {
            return None;
        }
        let (low, high) = points
            .iter()
            .filter(|q| near(q) && q[0] >= edge - 0.3)
            .fold((f64::MAX, f64::MIN), |(l, h), q| (l.min(q[2]), h.max(q[2])));
        Some([edge, low, high])
    }
    /// Whether a store hung `depth` under the surface over `right`,
    /// `forward` would cut through a part of the model beside it: some face
    /// within `half` either side ([`CLEARANCE`] for one store, [`TWIN_CLEARANCE`]
    /// for a twin rail) reaches more than [`CUT_TOLERANCE`] below the
    /// store's top.
    pub fn cuts(&self, right: f64, forward: f64, from: f64, depth: f64, half: f64) -> bool {
        let Some(surface) = self.height(right, forward, from, 6) else {
            return false;
        };
        let top = surface - depth;
        [-1., -0.5, 0.5, 1.].iter().any(|k| {
            let r = right + k * half;
            r >= 0.
                && self
                    .over(r, forward, from)
                    .is_some_and(|h| h < top - CUT_TOLERANCE)
        })
    }
    /// The smallest sideways move, feet (outboard positive, outboard first
    /// at equal distance), up to [`MAX_NUDGE`] that keeps a store at
    /// `right`, `forward` hung `depth` under the surface over it from
    /// cutting through the model ([`Self::cuts`]), or `None`.
    pub fn nudge(&self, right: f64, forward: f64, from: f64, depth: f64, half: f64) -> Option<f64> {
        let steps = (MAX_NUDGE / NUDGE_STEP).round() as i32;
        (1..=steps)
            .flat_map(|n| [f64::from(n) * NUDGE_STEP, -f64::from(n) * NUDGE_STEP])
            .find(|d| {
                let r = right + d;
                r > half
                    && self.height(r, forward, from, 0).is_some()
                    && !self.cuts(r, forward, from, depth, half)
            })
    }
    /// The stretch of the model straight above `right` (within 12 ft above
    /// `from`) nearest `forward`, [its back, its front] feet forward,
    /// looked for up to [`CHORD_REACH`] ahead and behind in 0.25 ft steps;
    /// `None` when there is none.
    pub fn chord(&self, right: f64, forward: f64, from: f64) -> Option<[f64; 2]> {
        let steps = (CHORD_REACH / 0.25).round() as i32;
        let covered = |k: i32| {
            self.over(right, forward + f64::from(k) * 0.25, from)
                .is_some()
        };
        let near = (0..=steps).flat_map(|k| [k, -k]).find(|k| covered(*k))?;
        let toward = if near >= 0 { 1 } else { -1 };
        let mut far = near;
        while (far + toward).abs() <= steps && covered(far + toward) {
            far += toward;
        }
        let [back, front] = [near.min(far), near.max(far)].map(|k| forward + f64::from(k) * 0.25);
        Some([back, front])
    }
    /// The lowest underside across a store's body, [`CLEARANCE`] either
    /// side of `right`: where a store that cannot move aside hangs from.
    pub fn lowest(&self, right: f64, forward: f64, from: f64) -> Option<f64> {
        [-CLEARANCE, 0., CLEARANCE]
            .iter()
            .filter_map(|o| self.height((right + o).max(0.), forward, from, 6))
            .reduce(f64::min)
    }
    /// [`Self::over`] at `right` (the model is mirror symmetric, so a
    /// left-hand point is looked up on the right) and, when nothing is
    /// straight over it, up to `inboard_steps` half feet inboard (a pod
    /// under the gap between a body and a nacelle).
    pub fn height(&self, right: f64, forward: f64, from: f64, inboard_steps: u8) -> Option<f64> {
        let right = right.abs();
        (0..=inboard_steps).find_map(|step| self.over(right - f64::from(step) * 0.5, forward, from))
    }
}

/// Whole releases a station holds: its rounds over the rounds one release
/// debits (`actualRoundsPerGame`, at least one).
pub fn units(rounds: u32, debit: u32) -> u32 {
    rounds / debit.max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hardpoint(location: u8, flags: i32) -> Hardpoint {
        Hardpoint {
            location,
            flags,
            position: [30, -6, -3],
            store: None,
            count: 2,
            weight_class: 0,
            slew: [0; 4],
        }
    }

    #[test]
    fn a_per_axis_shape_scale_moves_the_record_row_with_the_shape_and_identity_changes_nothing() {
        let h = hardpoint(Location::Wing.byte(), 0);
        let (plain, _) = placed(&h, None);
        assert_eq!(plain, [10., -2., -1.]);
        let axes = tore_formats::aircraft::scale::right_up_forward(AircraftId::M2000);
        let (scaled, _) = placed_scaled(&h, None, axes);
        assert_eq!(scaled, [10. * axes[0], -2. * axes[1], -axes[2]]);
        // The exact aircraft decides: the Mirage 2000 scales, no other does.
        assert_eq!(placed_on(AircraftId::M2000, 0, &h, None).0, scaled);
        assert_eq!(placed_on(AircraftId::F16C, 0, &h, None).0, plain);
        assert_eq!(placed_scaled(&h, None, [1.; 3]).0, plain);
    }

    #[test]
    fn the_mirage_f1_record_row_scales_with_its_shape_too() {
        let h = hardpoint(Location::Wing.byte(), 0);
        let (plain, _) = placed(&h, None);
        let axes = tore_formats::aircraft::scale::right_up_forward(AircraftId::Mf1);
        assert_eq!(axes, [1.0335, 1.0546, 1.1804]);
        assert_eq!(
            placed_on(AircraftId::Mf1, 0, &h, None).0,
            [10. * axes[0], -2. * axes[1], -axes[2]]
        );
        assert_ne!(placed_on(AircraftId::Mf1, 0, &h, None).0, plain);
    }

    #[test]
    fn the_mirage_2000_belly_pairs_hang_a_tenth_of_a_foot_lower_at_the_decoded_positions() {
        let face = |x0, x1, z0, z1, up| tore_formats::shape::Face {
            positions: vec![[x0, z0, up], [x1, z0, up], [x1, z1, up], [x0, z1, up]],
            colors: vec![1; 4],
            fog: Default::default(),
            uv: Vec::new(),
            texture: String::new(),
            subtype: 0x20,
            normal: None,
            address: 0,
        };
        let shape = Shape {
            faces: vec![face(-18., 18., -60., 60., -6.)],
            lines: Vec::new(),
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        let model = Underside::of(&shape, 1. / 3.);
        let row = Hardpoint {
            location: Location::Fuselage.byte(),
            position: [4, -20, 0],
            flags: 0x07e5,
            count: 4,
            store: Some("AS15.JT".into()),
            weight_class: 46,
            slew: [0; 4],
        };
        let axes = tore_formats::aircraft::scale::right_up_forward(AircraftId::M2000);
        let (plain_mount, plain) = placed_scaled(&row, Some(&model), axes);
        let (mount, dropped) = placed_on(AircraftId::M2000, 5, &row, Some(&model));
        // The decoded position is kept; only the surface the rails read drops.
        assert_eq!(mount, plain_mount);
        assert_eq!(dropped.location(), plain.location());
        for (a, b) in plain.over.iter().zip(&dropped.over) {
            let (a, b) = (
                a.expect("belly over the row"),
                b.expect("belly over the row"),
            );
            assert!((a - b - 0.1).abs() < 1e-5);
        }
        // Another row of the Mirage, and the Rafale's same row, are untouched.
        assert_eq!(
            placed_on(AircraftId::M2000, 6, &row, Some(&model)).1.over,
            plain.over
        );
        let (rafale_mount, rafale) = placed_on(AircraftId::Rafale, 5, &row, Some(&model));
        assert_eq!(rafale_mount, [4. / 3., -20. / 3., 0.]);
        assert_eq!(
            rafale.over,
            placed_scaled(&row, Some(&model), [1.; 3]).1.over
        );
        assert_eq!(rail_drop(AircraftId::M2000, 5), 0.1);
        assert_eq!(rail_drop(AircraftId::Mig31, 5), 0.);
    }

    /// John, 2026-11-10 (F15E-5, opinionated): the F-15E's row 7 bomb pair takes
    /// the Mirage's 0.1 ft rail drop, the decoded position kept; no other F-15E
    /// row, and no other aircraft's row 7, moves.
    #[test]
    fn the_f15e_bomb_pair_hangs_a_tenth_of_a_foot_lower_at_the_decoded_position() {
        let face = |x0, x1, z0, z1, up| tore_formats::shape::Face {
            positions: vec![[x0, z0, up], [x1, z0, up], [x1, z1, up], [x0, z1, up]],
            colors: vec![1; 4],
            fog: Default::default(),
            uv: Vec::new(),
            texture: String::new(),
            subtype: 0x20,
            normal: None,
            address: 0,
        };
        let shape = Shape {
            faces: vec![face(-30., 30., -90., 90., -6.)],
            lines: Vec::new(),
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        let model = Underside::of(&shape, 1. / 3.);
        let row = Hardpoint {
            location: Location::Fuselage.byte(),
            position: [19, -26, -5],
            flags: 0x0505,
            count: 12,
            store: Some("MK82.JT".into()),
            weight_class: 80,
            slew: [0; 4],
        };
        let axes = tore_formats::aircraft::scale::right_up_forward(AircraftId::F15E);
        let (plain_mount, plain) = placed_scaled(&row, Some(&model), axes);
        let (mount, dropped) = placed_on(AircraftId::F15E, 7, &row, Some(&model));
        assert_eq!(mount, plain_mount);
        assert_eq!(dropped.location(), plain.location());
        let mut seen = 0;
        for (a, b) in plain.over.iter().zip(&dropped.over) {
            if let (Some(a), Some(b)) = (a, b) {
                assert!((a - b - 0.1).abs() < 1e-5);
                seen += 1;
            }
        }
        assert!(seen > 0, "the belly is over the row");
        assert_eq!(rail_drop(AircraftId::F15E, 7), 0.1);
        for (id, row) in [
            (AircraftId::F15E, 6),
            (AircraftId::F15E, 8),
            (AircraftId::F15, 7),
        ] {
            assert_eq!(rail_drop(id, row), 0., "{id:?} row {row}");
        }
    }

    fn rack(location: u8) -> Rack {
        Rack {
            location,
            paired: true,
            ..Default::default()
        }
    }

    /// A store 10 ft long, 1 ft across its body and 2 ft across its fins.
    const SIZE: StoreSize = StoreSize {
        length: 10.,
        top: 0.5,
        width: 2.,
        lug_aft: 0.,
    };

    #[test]
    fn raptor_magazines_fit_inside_the_bays_and_empty_from_the_front() {
        for id in [AircraftId::F22, AircraftId::F22n] {
            for (row, x, floor, count, flags, shape) in [
                (5, -5. / 3., -3., 2, 0x5e0, "AMRAM.SH"),
                (6, 1.5, -3., 2, 0x5e0, "MAVRK.SH"),
                (7, 3.9, -1.2, 4, 0x5e4, "AM9X.SH"),
            ] {
                let floor = if row == 7 && id == AircraftId::F22n {
                    -1.05
                } else {
                    floor
                };
                let mut h = hardpoint(3, flags);
                h.count = count;
                let (mount, rack) = placed_on(id, row, &h, None);
                assert_eq!(mount, [x, floor, if row == 7 { 1.7 } else { 1.4 }]);
                assert_eq!(rack.location(), Location::Magazine);
                assert!(!rack.location().external());
                assert!(rack.location().drawn() && rack.location().bay());
                let size = StoreSize::of_shape(Some(shape));
                let first = rack.release_point(mount, count as u16, count as u32 - 1, 1, size);
                let last = rack.release_point(mount, count as u16, 0, 0, size);
                assert!(first[2] > last[2]);
                assert_eq!(first[1], last[1]);
                let radius = size.width / 2.;
                assert!(first[1] - radius > floor);
                assert!(
                    last[1] + radius
                        < if row == 7 {
                            if id == AircraftId::F22n { 0.6 } else { 0.4 }
                        } else {
                            -0.5
                        }
                );
                if row == 7 {
                    assert!(first[0] < 0. && last[0] > 0.);
                }
            }
        }
    }

    #[test]
    fn the_b2_bays_hang_their_stores_in_a_grid_and_ripple_bottom_tier_first() {
        let o = super::super::bays::opening(AircraftId::B2).unwrap();
        let mk82 = StoreSize::of_shape(Some("MK82.SH"));
        let mut h = hardpoint(3, 0x1100);
        h.count = 32;
        let (mount, rack) = placed_on(AircraftId::B2, 5, &h, None);
        assert_eq!(rack.location(), Location::Magazine);
        assert_eq!(grid_cells(mk82, rack.grid().unwrap()).0, [4, 2]);
        assert!(!rack.two_sided(mount), "a row is one bay, not a pair");
        // The 32 stores of a full bay, in the order they leave.
        let gbu = grid_cells(StoreSize::of_shape(Some("GB27.SH")), rack.grid().unwrap());
        assert_eq!(gbu.0, [4, 1]);
        let order: Vec<Vector> = (0..32u16)
            .rev()
            .map(|after| rack.release_point(mount, 32, u32::from(after), after, mk82))
            .collect();
        let distinct = |k: usize| {
            let mut v: Vec<i64> = order
                .iter()
                .map(|p| (p[k] * 1000.).round() as i64)
                .collect();
            v.sort_unstable();
            v.dedup();
            v.len()
        };
        // 4 abreast, 4 tiers, 2 long: 32 places, none twice.
        assert_eq!((distinct(0), distinct(1), distinct(2)), (4, 4, 2));
        let mut places: Vec<_> = order
            .iter()
            .map(|p| p.map(|v| (v * 1000.).round() as i64))
            .collect();
        places.sort_unstable();
        places.dedup();
        assert_eq!(places.len(), 32);
        // The bottom tier leaves first (eight, then the next tier up), the
        // front store of a tier before the one behind it.
        for tier in 0..4 {
            let ys: Vec<f64> = order[tier * 8..tier * 8 + 8].iter().map(|p| p[1]).collect();
            assert!(ys.iter().all(|y| (y - ys[0]).abs() < 1e-9), "tier {tier}");
            if tier > 0 {
                assert!(ys[0] > order[tier * 8 - 1][1] + 1.2);
            }
            let front: Vec<f64> = order[tier * 8..tier * 8 + 4].iter().map(|p| p[2]).collect();
            let back: Vec<f64> = order[tier * 8 + 4..tier * 8 + 8]
                .iter()
                .map(|p| p[2])
                .collect();
            assert!(front.iter().all(|f| back.iter().all(|b| f > b)));
        }
        // A row abreast goes outermost first, alternating sides.
        let xs: Vec<f64> = order[..4].iter().map(|p| p[0] - mount[0]).collect();
        assert!(xs[0] < xs[2] && xs[2] < 0. && xs[1] > xs[3] && xs[3] > 0.);
        assert!((xs[0] + xs[1]).abs() < 1e-9 && (xs[2] + xs[3]).abs() < 1e-9);
        // Every store sits inside its opening, between the floor and the roof.
        let half = mk82.width / 2.;
        for p in &order {
            assert!(p[0] - half > o.centre - o.outer && p[0] + half < o.centre - o.inner);
            assert!(p[2] - 3.65 > o.aft && p[2] + 3.65 < o.fore);
            assert!(p[1] - half >= mount[1] - 1e-9 && p[1] + half < o.belly + o.inner_depth);
        }
        // A part load fills the bottom tier first and its places do not move
        // as the others leave.
        let first: Vec<Vector> = (0..8u16)
            .rev()
            .map(|after| rack.release_point(mount, 10, u32::from(after) + 2, after + 2, mk82))
            .collect();
        assert!(first.iter().all(|p| (p[1] - order[0][1]).abs() < 1e-9));
        // What fits under the roof: 32 Mk 82 (four tiers, not the real 80's
        // five), and one tier of four Paveway III on their lower trapeze.
        let ceiling = rack.grid_ceiling().unwrap();
        assert_eq!(
            grid_capacity(mk82, rack.grid().unwrap(), ceiling - mount[1]),
            32
        );
        let (low, paveway) = placed_on(AircraftId::B2, 7, &h, None);
        let gb27 = StoreSize::of_shape(Some("GB27.SH"));
        assert_eq!(
            grid_capacity(
                gb27,
                paveway.grid().unwrap(),
                paveway.grid_ceiling().unwrap() - low[1]
            ),
            4
        );
        // A lane with no grid is the F-22's, unchanged.
        let lane = Rack {
            location: MAGAZINE_BYTE,
            ..Rack::default()
        };
        assert_eq!(lane.grid(), None);
    }

    #[test]
    fn the_f117_bays_hang_a_gbu27_each_inside_their_openings_and_release_from_there() {
        let o = super::super::bays::opening(AircraftId::F117).unwrap();
        let size = StoreSize::of_shape(Some("GB27.SH"));
        let mut h = hardpoint(3, 0x1100);
        h.count = 1;
        for (row, sign) in [(4, -1.), (5, 1.)] {
            let (mount, rack) = placed_on(AircraftId::F117, row, &h, None);
            assert_eq!(rack.location(), Location::Magazine);
            assert!(rack.location().drawn() && rack.location().bay());
            assert_eq!(mount[0], sign * 3.0);
            // The one store leaves from where it hangs, its axis between the
            // belly plane and the recess roof, its 5.4 ft fin span between
            // the door planes and its length between the bay's ends.
            let at = rack.release_point(mount, 1, 0, 0, size);
            assert_eq!(at, rack.store_point(mount, 1, 0, 0, size));
            assert!(at[1] > o.belly && at[1] < o.belly + o.depth);
            let reach = size.width / 2.;
            assert!(sign * at[0] - reach > o.inner && o.outer > sign * at[0] + reach);
            assert!(at[2] - 7.94 > o.aft && at[2] + 5.96 < o.fore);
        }
        // A row that is not a bay station stays where the record puts it.
        assert_ne!(
            placed_on(AircraftId::F117, 3, &hardpoint(1, 0x1008), None)
                .1
                .location(),
            Location::Magazine
        );
    }

    #[test]
    fn the_b52_bay_rows_hang_nine_mk82_in_a_grid_and_release_bottom_first() {
        use super::super::bays::{B52_BELLY, B52_ORIGIN_AHEAD, B52_SLAB, opening};
        let o = opening(AircraftId::B52).unwrap();
        let size = StoreSize::of_shape(Some("MK82.SH"));
        let mut h = hardpoint(3, 0x1100);
        h.count = 9;
        let mut first_forward = f64::MAX;
        for row in [3, 5, 6] {
            let (mount, rack) = placed_on(AircraftId::B52, row, &h, None);
            assert_eq!(rack.location(), Location::Magazine);
            assert!(rack.location().drawn() && rack.location().bay());
            assert_eq!((mount[0], mount[1]), (0., B52_BELLY));
            // The bay's row slab holds the 7.3 ft store between its ends.
            assert!(mount[2] - size.length / 2. > mount[2] - B52_SLAB / 2.);
            let middle = mount[2] - B52_ORIGIN_AHEAD;
            assert!(
                middle - B52_SLAB / 2. >= o.aft - 1e-9 && middle + B52_SLAB / 2. <= o.fore + 1e-9
            );
            first_forward = first_forward.min(mount[2]);
            // Nine stores, nine distinct places (four abreast, one long, three
            // tiers on the shared grid), every one inside the bay.
            let mut places = Vec::new();
            for slot in 0..9 {
                let at = rack.store_point(mount, 9, 0, slot, size);
                assert_eq!(
                    at,
                    rack.release_point(mount, 9, u32::from(slot), slot, size)
                );
                assert!(at[0].abs() + size.width / 2. < o.outer, "{at:?}");
                assert!(
                    at[1] - size.width / 2. > o.belly
                        && at[1] + size.width / 2. < o.belly + o.depth
                );
                assert_eq!(at[2], mount[2]);
                places.push(at);
            }
            places.sort_by(|a, b| a.partial_cmp(b).unwrap());
            places.dedup();
            assert_eq!(places.len(), 9);
            // The first to leave (the highest slot) is the bottom tier's
            // outermost column (the shared grid's ripple, B2-5); each later one
            // is no lower, so nothing falls through another store.
            let order: Vec<_> = (0..9)
                .rev()
                .map(|slot| rack.release_point(mount, 9, u32::from(slot), slot, size))
                .collect();
            assert!(order[0][0] < 0. && order[1][0] > 0. && order[0][0] == -order[1][0]);
            assert!(order.windows(2).all(|w| w[1][1] >= w[0][1] - 1e-9));
            assert!(order[8][1] > order[0][1] + 2. * size.width);
        }
        // Row 3 is the forward row, 13 ft ahead of the reference point (its slab's
        // middle).
        assert!(
            (13. + B52_ORIGIN_AHEAD - placed_on(AircraftId::B52, 3, &h, None).0[2]).abs() < 1e-9
        );
        assert!(first_forward < 0.);
        // The gun is not a bay station.
        assert_ne!(
            placed_on(AircraftId::B52, 4, &hardpoint(1, 0x180a), None)
                .1
                .location(),
            Location::Magazine
        );
    }

    /// T26-5: the Tu-26's one bay row (record row 5, 8 stores at class 120) is a
    /// magazine on the shared grid, on the belly plane and the centre line,
    /// with the Kh-15 centred between the end walls; its glove and intake rows
    /// are not (they hang as the record places them) and none of them rides
    /// the swing wing.
    #[test]
    fn the_tu26_bay_row_is_a_grid_magazine_and_no_external_row_swings() {
        use super::super::bays::{T26_BELLY, opening};
        let o = opening(AircraftId::Tu26).unwrap();
        let mut h = hardpoint(Location::InternalBay.byte(), 0x1120);
        h.position = [0, -40, 72];
        h.count = 8;
        let (mount, rack) = placed_on(AircraftId::Tu26, 5, &h, None);
        assert_eq!(rack.location(), Location::Magazine);
        assert!(rack.location().drawn() && rack.location().bay());
        assert_eq!((mount[0], mount[1]), (0., T26_BELLY));
        assert_eq!(rack.tip, Some([5.9, 22.97]));
        // Four Kh-15 (the class 120 holds four of the 2,640 lb): three abreast
        // at the missile's 1.59 ft pitch and one on a second tier, the first to
        // leave the bottom tier's outermost column, each inside the end walls.
        let size = StoreSize::of_shape(Some("KIKBK.SH"));
        let places: Vec<_> = (0..4)
            .map(|slot| rack.store_point(mount, 4, 0, slot, size))
            .collect();
        assert!(places.iter().all(|p| p[2] == mount[2]));
        assert_eq!(
            places.iter().filter(|p| p[1] > places[1][1] + 1.).count(),
            1
        );
        assert!(mount[2] - 3.47 > o.aft && mount[2] + 12.23 < o.fore);
        let order: Vec<_> = (0..4)
            .rev()
            .map(|slot| rack.release_point(mount, 4, u32::from(slot), slot, size))
            .collect();
        assert!(order[0][0] < 0. && order[1][0] > 0.);
        assert!(order.windows(2).all(|w| w[1][1] >= w[0][1] - 1e-9));
        // The glove and intake rows keep the record's places (no bay, no swing).
        let wing = hardpoint(Location::Wing.byte(), 0x1185);
        for row in [6, 7, 8] {
            assert!(!crate::combat::swing::swivels(AircraftId::Tu26, row));
            assert_ne!(
                placed_on(AircraftId::Tu26, row, &wing, None).1.location(),
                Location::Magazine
            );
        }
    }

    #[test]
    fn the_tu160_bay_rows_hang_six_kh15_in_a_grid_each_and_release_bottom_first() {
        use super::super::bays::{TU160_BELLY, openings};
        let size = StoreSize::of_shape(Some("KIKBK.SH"));
        let mut h = hardpoint(3, 0x1180);
        h.count = 6;
        for (k, (row, o)) in [
            (4, openings(AircraftId::Tu160)[0]),
            (5, openings(AircraftId::Tu160)[1]),
        ]
        .into_iter()
        .enumerate()
        {
            let (mount, rack) = placed_on(AircraftId::Tu160, row, &h, None);
            assert_eq!(rack.location(), Location::Magazine);
            assert!(rack.location().drawn() && rack.location().bay());
            assert_eq!((mount[0], mount[1]), (0., TU160_BELLY[k]));
            // 3 abreast and 2 long on one tier at the grid's pitch; the 12 of two
            // tiers also fit under the roof, the record's six are the cap.
            let floor = rack.grid().unwrap();
            let ([abreast, along], pitch) = grid_cells(size, floor);
            assert_eq!((abreast, along), (3, 2));
            assert_eq!(
                grid_capacity(size, floor, rack.grid_ceiling().unwrap() - mount[1]),
                12
            );
            let mut places = Vec::new();
            for slot in 0..6 {
                let at = rack.store_point(mount, 6, 0, slot, size);
                assert_eq!(
                    at,
                    rack.release_point(mount, 6, u32::from(slot), slot, size)
                );
                // Inside the opening: its walls, ends, roof and belly plane.
                assert!(at[0].abs() + size.width / 2. < o.outer + 1e-9, "{at:?}");
                assert!(
                    at[1] - size.width / 2. > o.belly
                        && at[1] + size.width / 2. < o.belly + o.depth
                );
                assert!(
                    at[2] - size.length / 2. > o.aft && at[2] + size.length / 2. < o.fore,
                    "{at:?}"
                );
                places.push(at);
            }
            places.sort_by(|a, b| a.partial_cmp(b).unwrap());
            places.dedup();
            assert_eq!(places.len(), 6);
            // One tier: all at one height, the columns a pitch apart.
            assert!(places.iter().all(|p| p[1] == places[0][1]));
            let mut columns: Vec<f64> = places.iter().map(|p| p[0]).collect();
            columns.sort_by(|a, b| a.partial_cmp(b).unwrap());
            columns.dedup();
            assert_eq!(columns.len(), 3);
            assert!((columns[1] - columns[0] - pitch).abs() < 1e-9);
            // The first to leave (the highest slot) is the front outer column.
            let first = rack.release_point(mount, 6, 0, 5, size);
            assert!(first[0] < 0. && first[2] > mount[2]);
        }
    }

    #[test]
    fn the_tu95_bay_row_hangs_six_as16_three_abreast_in_two_tiers_inside_its_opening() {
        use super::super::bays::{T95_BELLY, opening};
        let o = opening(AircraftId::Tu95).unwrap();
        let size = StoreSize::of_shape(Some("KIKBK.SH"));
        let mut h = hardpoint(3, 0x1180);
        h.count = 6;
        let (mount, rack) = placed_on(AircraftId::Tu95, 7, &h, None);
        assert_eq!(rack.location(), Location::Magazine);
        assert!(rack.location().drawn() && rack.location().bay());
        assert_eq!(rack.grid(), Some([5.5, 26.]));
        assert_eq!((mount[0], mount[1]), (0., T95_BELLY));
        let places: Vec<_> = (0..6)
            .map(|k| rack.store_point(mount, 6, 0, k, size))
            .collect();
        for (slot, at) in places.iter().enumerate() {
            assert_eq!(
                *at,
                rack.release_point(mount, 6, slot as u32, slot as u16, size)
            );
            assert_eq!(at[2], mount[2]);
            assert!(at[0].abs() + size.width / 2. * 0.71 < o.outer, "{at:?}");
        }
        // Three lanes in each of two tiers; the first to leave is the bottom
        // tier's outermost lane, and nothing leaves from above a store left
        // under it.
        let mut lanes: Vec<f64> = places.iter().map(|p| p[0]).collect();
        lanes.sort_by(|a, b| a.partial_cmp(b).unwrap());
        lanes.dedup();
        assert_eq!(lanes.len(), 3);
        let order: Vec<_> = (0..6)
            .rev()
            .map(|slot| rack.release_point(mount, 6, u32::from(5 - slot), slot, size))
            .collect();
        assert!(order[0][0] < 0. && order[1][0] > 0. && order[0][0] == -order[1][0]);
        assert!(order.windows(2).all(|w| w[1][1] >= w[0][1] - 1e-9));
        assert!(order[5][1] > order[0][1] + 1.5);
        // Row 8 is not a bay; the gun row is not either.
        assert_ne!(
            placed_on(AircraftId::Tu95, 3, &hardpoint(1, 0x180a), None)
                .1
                .location(),
            Location::Magazine
        );
    }

    #[test]
    fn the_tu95_wing_row_hangs_five_as16_a_wing_from_one_beam_clear_of_each_other() {
        let row = Hardpoint {
            location: Location::Wing.byte(),
            flags: 0x1025,
            position: [36, -6, 27],
            store: None,
            count: 10,
            weight_class: 0,
            slew: [0; 4],
        };
        let (mount, rack) = placed_on(AircraftId::Tu95, 8, &row, None);
        assert_eq!(rack.location(), Location::Beam);
        assert!((mount[0] - 12.).abs() < 1e-9 && (mount[2] - 9.).abs() < 1e-9);
        let size = StoreSize::of_shape(Some("KIKBK.SH"));
        // Ten stores, five a wing: one beam, three abreast in a rear row and
        // two in the front row.
        assert_eq!(rack.sides(mount, 10), [5, 5]);
        assert_eq!(rack.pylons(5), 1);
        let at: Vec<_> = (0..5)
            .map(|k| rack.store_point(mount, 10, 0, k, size))
            .collect();
        let pitch = beam_pitch(size);
        assert!((pitch - 3.1).abs() < 1e-9, "{pitch}");
        assert!(at.iter().all(|p| (p[1] - at[0][1]).abs() < 1e-9));
        assert!(((at[0][2] - at[3][2]).abs() - 1.05 * size.length).abs() < 1e-9);
        // The missiles' fins (3 ft span) clear the next lane's by the 0.1 ft
        // of the beam's pitch, and the rows are 1.05 lengths apart.
        assert!((at[1][0] - at[0][0]).abs() >= size.width);
        // The front row's nose (12.2 ft ahead of the AS-16's origin) stops short
        // of the inboard propeller disc plane, 31.7 ft forward.
        let nose = at[3][2] + 12.2;
        assert!(nose < 31.7 - 2., "{nose}");
        // The outermost fin tip stays inside the inboard disc's inner edge
        // (16 ft out) or ahead of nothing: the lanes span 8.9 to 15.1 ft.
        assert!(at.iter().all(|p| p[0] > 8.0 && p[0] < 16.0));
        // The left wing mirrors it and empties first.
        let left = rack.store_point(mount, 10, 1, 0, size);
        assert!((left[0] + at[0][0]).abs() < 1e-9 && left[2] == at[0][2]);
        let first = rack.release_point(mount, 10, 9, 4, size);
        assert_eq!(first, rack.store_point(mount, 10, 1, 4, size));
    }

    #[test]
    fn the_b52_pylon_pair_stands_where_measured_and_hangs_its_stores_from_one_beam() {
        // The wing's underside 3.8 ft above the reference point, flat over the
        // pair (the measured wing, B52-0): 11.4 units at 1/3 ft a unit.
        let wing = Shape {
            lines: Vec::new(),
            faces: vec![tore_formats::shape::Face {
                positions: vec![
                    [0., -200., 11.4],
                    [200., -200., 11.4],
                    [200., 200., 11.4],
                    [0., 200., 11.4],
                ],
                colors: vec![1; 4],
                fog: Default::default(),
                uv: Vec::new(),
                texture: String::new(),
                subtype: 0x20,
                normal: None,
                address: 0,
            }],
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        let model = Underside::of(&wing, 1. / 3.);
        let row = Hardpoint {
            location: Location::Wing.byte(),
            flags: 0x1105,
            position: [52, 8, 31],
            store: Some("AGM84E.JT".into()),
            count: 18,
            weight_class: 170,
            slew: [0; 4],
        };
        let (mount, rack) = placed_on(AircraftId::B52, 7, &row, Some(&model));
        // 17.3 ft out, 10.3 ft forward, the record's 2.7 ft up kept as the axis
        // under the wing; the underside read at the record is 3.8 ft.
        assert!((mount[0] - 52. / 3.).abs() < 1e-9 && (mount[2] - 31. / 3.).abs() < 1e-9);
        assert_eq!(rack.location(), Location::Beam);
        assert!(rack.location().external() && rack.paired);
        assert!((f64::from(rack.over[sample::RECORD].unwrap()) - 3.8).abs() < 1e-4);
        // Twelve Harpoons, six a wing: one beam, three abreast in two rows,
        // each store's lugs the pylon depth under the wing.
        let size = StoreSize::of_shape(Some("HARPN.SH"));
        assert_eq!(rack.sides(mount, 12), [6, 6]);
        assert_eq!(rack.pylons(6), 1);
        let places = rack.side_pylons(mount, 0, 6, size);
        assert_eq!(places.len(), 1);
        assert_eq!(places[0].slots, [0, 1, 2, 3, 4, 5]);
        let at: Vec<_> = (0..6)
            .map(|k| rack.store_point(mount, 12, 0, k, size))
            .collect();
        let pitch = beam_pitch(size);
        assert!((pitch - 3.1).abs() < 1e-9, "{pitch}");
        for k in 0..6 {
            assert!((at[k][1] - at[0][1]).abs() < 1e-9, "level under the beam");
            assert!(
                (rack.store_depth(mount, 12, 0, k as u16, size).unwrap() - PYLON_DEPTH).abs()
                    < 1e-9
            );
        }
        // Two rows 1.05 lengths apart, the same three lanes each, the stores
        // abreast further apart than their fins reach (their span).
        assert!(((at[0][2] - at[3][2]).abs() - 1.05 * size.length).abs() < 1e-9);
        assert_eq!(
            [at[0][0], at[1][0], at[2][0]],
            [at[3][0], at[4][0], at[5][0]]
        );
        assert!((at[1][0] - at[0][0]).abs() >= size.width);
        // The rows are centred on the pylon's point and the right-hand
        // pair's mirror hangs the left wing's.
        assert!((at[0][2] + at[3][2] - 2. * mount[2]).abs() < 1e-9);
        let left: Vec<_> = (0..6)
            .map(|k| rack.store_point(mount, 12, 1, k, size))
            .collect();
        assert!((left[0][0] + at[0][0]).abs() < 1e-9 && left[0][2] == at[0][2]);
        // The beam's ripple order: the highest slot, the front row's last,
        // leaves first.
        let first = rack.release_point(mount, 12, 11, 5, size);
        assert_eq!(first, left[5], "the left wing's beam empties first");
        assert!((first[0] + at[5][0]).abs() < 1e-9 && first[2] == at[5][2]);
    }

    #[test]
    fn retail_flag_and_wing_rows_pair_and_guns_never_do() {
        assert!(Rack::from_source(&hardpoint(1, 0x0085)).paired);
        assert!(!Rack::from_source(&hardpoint(3, 0x05e0)).paired, "F-22 bay");
        assert!(Rack::from_source(&hardpoint(4, 0x1781)).paired, "A-4E wing");
        assert!(
            Rack::from_source(&hardpoint(4, 0x0188)).paired,
            "Mi-24 rail"
        );
        assert!(!Rack::from_source(&hardpoint(2, 0x000c)).paired, "A-7 gun");
        assert!(!Rack::from_source(&hardpoint(0, 0x0681)).paired);
    }

    #[test]
    fn a_pair_leaves_left_then_right_and_the_sides_follow() {
        let rack = rack(4);
        let mount = [10., -2., -1.];
        // Four stores: after each release 3, 2, 1, 0 remain.
        let sides: Vec<f64> = (0..4)
            .rev()
            .map(|after| rack.release_mount(mount, after)[0])
            .collect();
        assert_eq!(sides, [-10., 10., -10., 10.]);
        assert_eq!(rack.sides(mount, 4), [2, 2]);
        assert_eq!(rack.sides(mount, 3), [2, 1]);
        assert_eq!(rack.sides(mount, 1), [1, 0]);
        // The side a store leaves from is the side that loses one.
        for items in 1..8u16 {
            let before = rack.sides(mount, items);
            let after = rack.sides(mount, items - 1);
            let left = rack.release_mount(mount, u32::from(items - 1))[0] < 0.;
            assert_eq!(before[usize::from(left)] - 1, after[usize::from(left)]);
        }
    }

    #[test]
    fn centreline_and_unpaired_records_keep_their_position() {
        let pair = rack(0);
        assert_eq!(pair.release_mount([0., -5., 0.], 1), [0., -5., 0.]);
        assert_eq!(pair.sides([0., -5., 0.], 3), [3, 0]);
        let bay = Rack {
            location: 3,
            ..Default::default()
        };
        assert_eq!(bay.release_mount([-3., -8., 0.], 1), [-3., -8., 0.]);
        assert_eq!(
            bay.release_point([-3., -8., 0.], 2, 1, 1, SIZE),
            [-3., -8., 0.]
        );
        assert_eq!(units(38, 1), 38);
        assert_eq!(units(4, 2), 2);
        assert_eq!(units(4, 0), 4);
    }

    /// The order a station of `loaded` stores lets them go: where each
    /// leaves, as the release picks its side and slot.
    fn order(rack: Rack, mount: Vector, loaded: u16) -> Vec<Vector> {
        (0..u32::from(loaded))
            .rev()
            .map(|after| {
                let side = usize::from(rack.release_mount(mount, after)[0] < 0.);
                let slot = rack.sides(mount, after as u16)[side];
                rack.release_point(mount, loaded, after, slot, SIZE)
            })
            .collect()
    }

    #[test]
    fn a_wing_pair_hangs_on_one_twin_rail_and_leaves_outboard_first() {
        let wing = rack(4);
        let mount = [10., -2., -1.];
        let o = shoulder(SIZE);
        // Four loaded, two a wing on one pylon's twin rail (John
        // 2026-10-14): left out, right out, left in, right in, the racks
        // mirrored so both wings' outboard stores leave first.
        let xs: Vec<f64> = order(wing, mount, 4).iter().map(|p| p[0]).collect();
        let want = [-(10. + o), 10. + o, -(10. - o), 10. - o];
        assert!(
            xs.iter().zip(want).all(|(x, w)| (x - w).abs() < 1e-9),
            "{xs:?}"
        );
        assert_eq!(wing.pylons(2), 1);
        // Two loaded (one a wing) keep the record's point.
        assert_eq!(wing.release_point(mount, 2, 1, 0, SIZE)[0], -10.);
        assert_eq!(wing.pylons(3), 1);
        // Four or more a wing: an inboard and an outboard pylon.
        let s = DUAL_PYLON_SPREAD;
        assert_eq!(wing.pylons(4), 2);
        assert_eq!(wing.pylon(6, 5, 10.), (1, [s, 0.]));
    }

    #[test]
    fn a_store_hangs_a_foot_below_the_surface_over_its_pylon() {
        // The surface over the record is 1 ft up, 1.5 ft inboard and 0.5 ft
        // outboard of it (a wing's dihedral).
        let wing = Rack {
            over: [Some(1.), Some(1.5), Some(0.5), None, None],
            ..rack(4)
        };
        let mount = [10., -6., 0.];
        // One a side: the store's top (its lugs) 1 ft under the record's
        // surface, whatever the record's own height.
        let one = wing.store_point(mount, 2, 0, 0, SIZE);
        assert!((one[1] + SIZE.top - (1. - PYLON_DEPTH)).abs() < 1e-9);
        // Four a side: two pylons, each under its own surface.
        let inboard = wing.store_point(mount, 8, 1, 0, SIZE);
        let outboard = wing.store_point(mount, 8, 1, 1, SIZE);
        assert!((inboard[1] + SIZE.top - (1.5 - PYLON_DEPTH)).abs() < 1e-9);
        assert!((outboard[1] + SIZE.top - (0.5 - PYLON_DEPTH)).abs() < 1e-9);
        assert!(inboard[0] < 0. && outboard[0] < inboard[0], "left side");
        // Three on one pylon: the two beside the bar keep their tops 1 ft
        // under the surface, either side of the pylon; the third hangs
        // under the bar.
        let three: Vec<Vector> = (0..3)
            .map(|k| wing.store_point(mount, 6, 0, k, SIZE))
            .collect();
        for side in &three[..2] {
            assert!((side[1] + SIZE.top - (1. - PYLON_DEPTH)).abs() < 1e-9);
        }
        assert!((three[0][0] - (10. - shoulder(SIZE))).abs() < 1e-9);
        assert!((three[1][0] - (10. + shoulder(SIZE))).abs() < 1e-9);
        assert!((three[2][1] - (three[0][1] - RACK_DEPTH / 2. - SIZE.top)).abs() < 1e-9);
        assert!((three[2][0] - 10.).abs() < 1e-9);
        // A wingtip rail, or no surface found, keeps the record's height.
        let tip = Rack {
            location: 5,
            ..wing
        };
        assert_eq!(tip.store_point(mount, 2, 0, 0, SIZE), mount);
        assert_eq!(rack(4).store_point(mount, 2, 0, 0, SIZE), mount);
        // A wingtip store's centre line sits on the tip's edge, either side.
        let on_tip = Rack {
            tip: Some([9.5, 0.25]),
            ..tip
        };
        assert_eq!(on_tip.store_point(mount, 2, 0, 0, SIZE), [9.5, 0.25, 0.]);
        assert_eq!(on_tip.store_point(mount, 2, 1, 0, SIZE), [-9.5, 0.25, 0.]);
        assert_eq!(on_tip.store_depth(mount, 2, 0, 0, SIZE), None);
        // A centreline or fuselage store hangs on a 2 inch rail.
        let belly = Rack {
            location: 0,
            paired: false,
            ..wing
        };
        let under = belly.store_point([0., -6., 0.], 1, 0, 0, SIZE);
        assert!((under[1] + SIZE.top - (1. - RAIL_DEPTH)).abs() < 1e-9);
        assert!((RAIL_DEPTH - 1. / 6.).abs() < 1e-12, "2 inches");
        assert!((PYLON_DEPTH - 1.).abs() < 1e-12, "a foot");
    }

    #[test]
    fn fuselage_pairs_hang_one_behind_another_and_the_front_ones_leave_first() {
        let fuselage = Rack {
            over: [Some(-3.), None, None, Some(-2.), Some(-4.)],
            ..rack(1)
        };
        let mount = [3., -8., 5.];
        let half = (SIZE.length + TANDEM_GAP) / 2.;
        assert_eq!(fuselage.pylons(2), 2);
        assert_eq!(fuselage.pylons(1), 1);
        let points = order(fuselage, mount, 4);
        // Left front, right front, left rear, right rear.
        let expect = [
            [-3., 5. + half],
            [3., 5. + half],
            [-3., 5. - half],
            [3., 5. - half],
        ];
        for (point, [right, forward]) in points.iter().zip(expect) {
            assert!((point[0] - right).abs() < 1e-9 && (point[2] - forward).abs() < 1e-9);
        }
        // Spaced by the store's length and the gap: they do not touch.
        assert!((points[0][2] - points[2][2]).abs() - SIZE.length >= TANDEM_GAP - 1e-9);
        // Each hangs on a 2 inch rail under the surface over it,
        // interpolated between the samples 7 ft ahead and behind.
        let surface = |forward_of_record: f64| -3. + forward_of_record / TANDEM_SAMPLE;
        for point in &points {
            let lugs = point[1] + SIZE.top;
            assert!((lugs - (surface(point[2] - 5.) - RAIL_DEPTH)).abs() < 1e-9);
        }
    }

    #[test]
    fn a_centreline_rack_of_four_is_two_pairs_one_behind_another() {
        let size = StoreSize {
            length: 8.,
            top: 0.45,
            width: 1.27,
            lug_aft: 0.,
        };
        let offsets: Vec<Vector> = (0..4).map(|k| slot_offset(k, 4, size)).collect();
        assert!(offsets[0][0] < 0. && offsets[1][0] > 0. && offsets[0][2] < 0.);
        assert!(offsets[2][0] < 0. && offsets[3][0] > 0. && offsets[2][2] > 0.);
        assert!(offsets.iter().all(|o| o[1] == 0.));
        // Three: a triple rack, the third under the bar.
        assert!((slot_offset(2, 3, size)[1] + RACK_DEPTH / 2. + size.top).abs() < 1e-9);
        // Six: two triple racks, one ahead of the other.
        assert!(slot_offset(0, 6, size)[2] < 0. && slot_offset(3, 6, size)[2] > 0.);
    }

    #[test]
    fn two_on_one_pylon_hang_beside_its_bar_like_a_wingtip_missile() {
        // A pair of AIM-9s: each body clears the pylon and the two sets of
        // fins (at 45 degrees) clear each other.
        let aim9 = StoreSize {
            length: 9.35,
            top: 0.21,
            width: 2.07,
            lug_aft: 0.,
        };
        let [left, right] = [0, 1].map(|k| slot_offset(k, 2, aim9));
        assert_eq!(left[0], -right[0]);
        assert_eq!(
            [left[1], right[1]],
            [0., 0.],
            "centre lines level with the bar"
        );
        assert!(right[0] - aim9.top >= PYLON_HALF_WIDTH + BAR_CLEAR - 1e-9);
        assert!(2. * right[0] >= 0.72 * aim9.width - 1e-9);
        // Mk 82s, fat for their fins: spaced by their bodies.
        let mk82 = StoreSize {
            length: 7.3,
            top: 0.45,
            width: 1.27,
            lug_aft: 0.,
        };
        assert!((shoulder(mk82) - (PYLON_HALF_WIDTH + BAR_CLEAR + 0.45)).abs() < 1e-9);
        // On a centreline rail their tops stay 2 inches under the belly.
        let belly = Rack {
            location: 0,
            paired: false,
            over: [Some(-2.); 5],
            tip: None,
            turn: 0.,
            swing: None,
        };
        for slot in 0..2 {
            let p = belly.store_point([0., -6., 0.], 2, 0, slot, mk82);
            assert!((p[1] + mk82.top - (-2. - RAIL_DEPTH)).abs() < 1e-9);
            let depth = belly.store_depth([0., -6., 0.], 2, 0, slot, mk82).unwrap();
            assert!((depth - RAIL_DEPTH).abs() < 1e-9);
        }
    }

    #[test]
    fn records_move_to_real_stations_and_read_the_model_over_them() {
        // The A-4E's one-sided Mk 82 row 2.7 ft out: a centreline rack.
        let a4e = Hardpoint {
            location: 4,
            flags: 0x1781,
            position: [8, -16, -6],
            store: Some("MK82.JT".into()),
            count: 4,
            weight_class: 0,
            slew: [0; 4],
        };
        let (mount, rack) = placed(&a4e, None);
        assert_eq!(mount[0], 0.);
        assert_eq!(rack.location(), Location::Centerline);
        assert!(!rack.paired);
        // The F-4E's Sparrows, recorded on the centreline: in their wells.
        let f4e = Hardpoint {
            location: 1,
            flags: 0x00c5,
            position: [0, -20, 0],
            store: Some("AIM7.JT".into()),
            count: 4,
            weight_class: 0,
            slew: [0; 4],
        };
        let (mount, rack) = placed(&f4e, None);
        assert_eq!(mount[0], FUSELAGE_WELL);
        assert!(rack.two_sided(mount));
        // A centreline tank stays.
        let tank = Hardpoint {
            store: Some("F150.GAS".into()),
            count: 1,
            ..f4e.clone()
        };
        assert_eq!(placed(&tank, None).0[0], 0.);
        // A flat underside 1 ft below the reference, 20 ft either side and
        // 20 ft fore and aft: every sample reads it.
        let flat = Shape {
            lines: Vec::new(),
            faces: vec![tore_formats::shape::Face {
                positions: vec![
                    [0., -60., -3.],
                    [60., -60., -3.],
                    [60., 60., -3.],
                    [0., 60., -3.],
                ],
                colors: vec![1; 4],
                fog: Default::default(),
                uv: Vec::new(),
                texture: String::new(),
                subtype: 0x20,
                normal: None,
                address: 0,
            }],
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        let model = Underside::of(&flat, 1. / 3.);
        let (_, rack) = placed(&f4e, Some(&model));
        assert_eq!(rack.over, [Some(-1.); 5]);
        // A wingtip missile recorded 0.67 ft past the 20 ft tip, level with
        // it, reads no underside: its centre line sits on the tip's edge.
        let tip = Hardpoint {
            location: 5,
            position: [62, -3, 0],
            ..f4e
        };
        let (_, tip) = placed(&tip, Some(&model));
        assert_eq!(tip.over, [None; 5]);
        assert_eq!(tip.tip, Some([20., -1.]), "a wingtip reads the tip's edge");
    }

    #[test]
    fn the_mirage_f1_belly_pair_hangs_out_at_the_clean_slot_and_its_tip_pair_stands_off_the_tip() {
        let flat = Shape {
            lines: Vec::new(),
            faces: vec![tore_formats::shape::Face {
                positions: vec![
                    [0., -60., -3.],
                    [60., -60., -3.],
                    [60., 60., -3.],
                    [0., 60., -3.],
                ],
                colors: vec![1; 4],
                fog: Default::default(),
                uv: Vec::new(),
                texture: String::new(),
                subtype: 0x20,
                normal: None,
                address: 0,
            }],
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        let model = Underside::of(&flat, 1. / 3.);
        // Row 5 (Wing, paired, capped at two): out at 3.24 ft, forward 0, the
        // record's height kept; another aircraft with the row keeps its own.
        let belly = Hardpoint {
            location: Location::Wing.byte(),
            flags: 0x7e5,
            position: [6, -17, 0],
            store: Some("F250.GAS".into()),
            count: 2,
            weight_class: 46,
            slew: [0; 4],
        };
        let (mount, rack) = placed_on(AircraftId::Mf1, 5, &belly, Some(&model));
        assert_eq!(mount[0], MF1_BELLY_OUT);
        assert_eq!(mount[2], 0.);
        assert_eq!(rack.location(), Location::Wing);
        assert!(rack.paired);
        assert_eq!(rack.sides(mount, 2), [1, 1], "one store a side");
        assert_ne!(
            placed_on(AircraftId::M2000, 5, &belly, Some(&model)).0[0],
            mount[0]
        );
        // Row 7 (Wingtip, two Magics): the tip rule's edge, 1.1 ft further out,
        // the same height; the record's other rows and other aircraft are
        // untouched, as is an edited (four store) tip row.
        let tip = Hardpoint {
            location: Location::Wingtip.byte(),
            flags: 0x85,
            position: [58, -3, 0],
            store: Some("R550.JT".into()),
            count: 2,
            weight_class: 4,
            slew: [0; 4],
        };
        let plain = placed_scaled(
            &tip,
            Some(&model),
            tore_formats::aircraft::scale::right_up_forward(AircraftId::Mf1),
        )
        .1
        .tip
        .expect("the tip edge");
        let moved = placed_on(AircraftId::Mf1, 7, &tip, Some(&model))
            .1
            .tip
            .expect("the tip edge");
        assert_eq!(moved[0], plain[0] + MF1_TIP_OFFSET[0] as f32);
        assert_eq!(moved[1], plain[1] - MF1_TIP_OFFSET[1] as f32);
        assert_eq!(tip_offset(AircraftId::Mf1, 7, &tip), MF1_TIP_OFFSET);
        assert_eq!(MF1_TIP_OFFSET, [1.1, 0.]);
        let four = Hardpoint {
            count: 4,
            ..tip.clone()
        };
        assert_eq!(tip_offset(AircraftId::Mf1, 7, &four), [0.; 2]);
        assert_eq!(tip_offset(AircraftId::Mf1, 6, &tip), [0.; 2]);
        assert_eq!(tip_offset(AircraftId::M2000, 7, &tip), [0.; 2]);
        assert_eq!(tip_offset(AircraftId::Rafale, 8, &tip), [0.; 2]);
    }

    #[test]
    fn the_a4e_defaults_to_its_real_three_tanks() {
        let row = |flags, x, store: &str, count| Hardpoint {
            location: 4,
            flags,
            position: [x, -16, -6],
            store: Some(store.into()),
            count,
            weight_class: 32,
            slew: [0; 4],
        };
        let aircraft = |id| tore_formats::aircraft::Aircraft {
            id,
            name: String::new(),
            shape: String::new(),
            fields: Default::default(),
            object: Default::default(),
            hardpoints: vec![
                row(0x1781, 8, "MK82.JT", 4),
                row(0x1785, 17, "F150.GAS", 4),
                row(0x1585, 26, "LAU61.JT", 2),
            ],
            envelopes: Vec::new(),
            sounds: Default::default(),
            ai_script: None,
        };
        let a4e = default_records(&aircraft(tore_formats::aircraft::AircraftId::A4E));
        // A tank on the centreline row instead of the Mk 82s, one a wing on
        // the inner row, the rockets as retail.
        assert_eq!(a4e[0].store.as_deref(), Some("F150.GAS"));
        assert_eq!(a4e[0].count, 1);
        assert_eq!(a4e[1].count, 2);
        assert_eq!(a4e[2].store.as_deref(), Some("LAU61.JT"));
        assert_eq!(a4e[2].count, 2);
        // Every other aircraft keeps its records.
        let other = aircraft(tore_formats::aircraft::AircraftId::F4B);
        let kept = default_records(&other);
        assert!(
            kept.iter()
                .zip(&other.hardpoints)
                .all(|(a, b)| a.store == b.store && a.count == b.count)
        );
    }

    #[test]
    fn the_tornado_defaults_to_one_centreline_tank() {
        // John, 2026-11-11 (T3): the default load's tank row holds one tank
        // at x 0, the capacity (two) and every other row as retail.
        let row = |location, flags, position, store: &str, count, weight_class| Hardpoint {
            location,
            flags,
            position,
            store: Some(store.into()),
            count,
            weight_class,
            slew: [0; 4],
        };
        let aircraft = |id| tore_formats::aircraft::Aircraft {
            id,
            name: String::new(),
            shape: String::new(),
            fields: Default::default(),
            object: Default::default(),
            hardpoints: vec![
                row(4, 0x205, [0, -25, 17], "F250.GAS", 2, 40),
                row(1, 0x7e5, [6, -25, 14], "PAVEWAY.JT", 4, 80),
            ],
            envelopes: Vec::new(),
            sounds: Default::default(),
            ai_script: None,
        };
        // The fixture's row 5 is the Tornado's row; build one with it there.
        let mut tornado = aircraft(tore_formats::aircraft::AircraftId::Tornado);
        let filler = row(1, 8, [0, 0, 0], "VIS240.SEE", 1, 0);
        let mut rows = vec![filler; 5];
        rows.extend(tornado.hardpoints.clone());
        tornado.hardpoints = rows;
        let records = default_records(&tornado);
        assert_eq!(records[5].store.as_deref(), Some("F250.GAS"));
        assert_eq!(records[5].count, 1);
        assert_eq!(tornado.hardpoints[5].count, 2, "the capacity stays");
        assert_eq!(records[6].count, 4);
        let mut other = aircraft(tore_formats::aircraft::AircraftId::Mig23);
        other.hardpoints = tornado.hardpoints.clone();
        assert_eq!(default_records(&other)[5].count, 2);
    }

    /// A model of a flat wing 1 ft below the reference out to 20 ft, with a
    /// nacelle hanging 3 ft below it from 3 to 5 ft out.
    fn nacelle_wing() -> Underside {
        let quad = |x0: f32, x1: f32, z: f32| tore_formats::shape::Face {
            positions: vec![
                [x0 * 3., -60., z * 3.],
                [x1 * 3., -60., z * 3.],
                [x1 * 3., 60., z * 3.],
                [x0 * 3., 60., z * 3.],
            ],
            colors: vec![1; 4],
            fog: Default::default(),
            uv: Vec::new(),
            texture: String::new(),
            subtype: 0x20,
            normal: None,
            address: 0,
        };
        let shape = Shape {
            lines: Vec::new(),
            faces: vec![quad(0., 20., -1.), quad(3., 5., -4.)],
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        Underside::of(&shape, 1. / 3.)
    }

    #[test]
    fn a_store_beside_a_nacelle_moves_aside_rather_than_hanging_deeper() {
        let model = nacelle_wing();
        let wing = |x: i32| Hardpoint {
            location: 4,
            flags: 0x4,
            position: [x, -15, 0],
            store: Some("AGM65G.JT".into()),
            count: 2,
            weight_class: 0,
            slew: [0; 4],
        };
        // 5.5 ft out, half a foot past the nacelle's edge: the store's
        // inboard side would cut into it, so the station moves out until
        // the nacelle is beyond its body, and hangs a foot under the wing.
        assert!(model.cuts(5.5, 0., -5., PYLON_DEPTH, CLEARANCE));
        let (mount, rack) = placed(&wing(16), Some(&model));
        assert!(mount[0] > 5.5 && mount[0] <= 5.5 + MAX_NUDGE, "{mount:?}");
        assert!(!model.cuts(mount[0], 0., -5., PYLON_DEPTH, CLEARANCE));
        assert_eq!(rack.over[sample::RECORD], Some(-1.));
        // Clear of it already: not moved.
        let (mount, _) = placed(&wing(30), Some(&model));
        assert_eq!(mount[0], 10.);
        // Under the nacelle itself: nothing cuts, it hangs under it.
        let (mount, rack) = placed(&wing(12), Some(&model));
        assert_eq!(mount[0], 4.);
        assert_eq!(rack.over[sample::RECORD], Some(-4.));
    }

    /// A model shaped like the F-14's underside, feet: the tunnel ceiling
    /// 2.7 ft down out to 3 ft, an intake nacelle from 3.5 to 6 ft out whose
    /// bottom ramps from 2.7 ft down at 13 ft forward to 4 ft down at 0 and
    /// behind, and the glove 0.6 ft up from 6.5 to 12 ft out.
    fn f14_like() -> Underside {
        let face = |positions: Vec<[f32; 3]>| tore_formats::shape::Face {
            positions: positions.into_iter().map(|p| p.map(|v| v * 3.)).collect(),
            colors: vec![1; 4],
            fog: Default::default(),
            uv: Vec::new(),
            texture: String::new(),
            subtype: 0x20,
            normal: None,
            address: 0,
        };
        let flat = |x0: f32, x1: f32, up: f32| {
            face(vec![
                [x0, -20., up],
                [x1, -20., up],
                [x1, 30., up],
                [x0, 30., up],
            ])
        };
        let shape = Shape {
            lines: Vec::new(),
            faces: vec![
                flat(0., 3., -2.7),
                flat(6.5, 12., 0.6),
                // The nacelle: flat behind, then the intake ramp.
                face(vec![
                    [3.5, -20., -4.],
                    [6., -20., -4.],
                    [6., 0., -4.],
                    [3.5, 0., -4.],
                ]),
                face(vec![
                    [3.5, 0., -4.],
                    [6., 0., -4.],
                    [6., 13., -2.7],
                    [3.5, 13., -2.7],
                ]),
            ],
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        Underside::of(&shape, 1. / 3.)
    }

    /// The F-14's weapon and tank records, as F14.PT has them
    /// (docs/formats/aircraft-ordnance.md).
    fn f14_record(index: usize) -> Hardpoint {
        let (location, flags, position, store, count) = match index {
            4 => (1, 0x0155, [9, -23, 24], "AIM54C.JT", 4),
            5 => (1, 0x0605, [9, -23, 20], "F250.GAS", 2),
            6 => (4, 0x07f5, [18, -20, 14], "AIM120.JT", 2),
            _ => (4, 0x0485, [26, -16, 5], "AIM9M.JT", 2),
        };
        Hardpoint {
            location,
            flags,
            position,
            store: Some(store.into()),
            count,
            weight_class: 0,
            slew: [0; 4],
        }
    }

    #[test]
    fn optional_carriers_place_bombs_rails_and_tanks_at_the_release_origin() {
        let model = Underside::of(
            &Shape {
                faces: vec![tore_formats::shape::Face {
                    positions: vec![
                        [-90., -90., 0.],
                        [90., -90., 0.],
                        [90., 90., 0.],
                        [-90., 90., 0.],
                    ],
                    colors: vec![1; 4],
                    fog: Default::default(),
                    uv: Vec::new(),
                    texture: String::new(),
                    subtype: 0x20,
                    normal: None,
                    address: 0,
                }],
                lines: Vec::new(),
                billboards: Vec::new(),
                state_words: Default::default(),
            },
            1. / 3.,
        );
        for (id, row, location, flags, count, right, forward) in [
            (AircraftId::F15, 6, 0, 0x3c1, 3, 0., -3.),
            (AircraftId::F22, 8, 4, 0x2a5, 4, 12., -6.),
            (AircraftId::Mig29, 8, 0, 0x201, 1, 0., -2.),
            (AircraftId::Rafale, 9, 0, 0x201, 1, 0., -4.),
        ] {
            let h = Hardpoint {
                location,
                flags,
                position: [0, -24, 0],
                store: None,
                count,
                weight_class: 90,
                slew: [0; 4],
            };
            let (mount, rack) = placed_on(id, row, &h, Some(&model));
            assert_eq!([mount[0], mount[2]], [right, forward]);
            let size = StoreSize::of_shape(Some(if id == AircraftId::F22 {
                "AMRAM.SH"
            } else {
                "MK82.SH"
            }));
            let counts = rack.sides(mount, count as u16);
            assert_eq!(
                counts,
                if id == AircraftId::F22 {
                    [2, 2]
                } else {
                    [count as u16, 0]
                }
            );
            for (side, on) in counts.into_iter().enumerate() {
                for slot in 0..on {
                    let point = rack.store_point(mount, count as u16, side, slot, size);
                    assert_eq!(point[2], forward);
                    assert!(point[1] + size.top < 0.);
                }
            }
            if id == AircraftId::F22 {
                assert_eq!(rack.pylons(2), 1);
                let pair = [0, 1].map(|slot| rack.store_point(mount, 4, 0, slot, size));
                assert!(pair[0][0] < right && pair[1][0] > right);
            }
        }
    }

    /// TOR-5b, John 2026-11-11 (T1): the Tornado's inner wing pair hangs on the
    /// swinging wing panel, outboard of the sweep pivot, and rides the swivel
    /// to the swept wing; the fuselage rows keep the record's places.
    #[test]
    fn the_tornado_inner_wing_pair_hangs_on_the_swinging_panel() {
        use crate::combat::swing;
        let row = Hardpoint {
            location: 4,
            position: [11, -25, 9],
            flags: 0x505,
            count: 2,
            store: Some("MK82P3.JT".into()),
            weight_class: 30,
            slew: [0; 4],
        };
        let moved = station_move(AircraftId::Tornado, 7).expect("row 7 is moved");
        assert_eq!(moved.location, Location::Wing);
        let pivot = swing::pivot_feet(true);
        assert!(
            moved.right > pivot[0] + 2.,
            "outboard of the sweep pivot ({} ft)",
            pivot[0]
        );
        // The tank row (5) and the shoulder Paveways (6) keep the record.
        assert_eq!(station_move(AircraftId::Tornado, 5), None);
        assert_eq!(station_move(AircraftId::Tornado, 6), None);
        // Only the Tornado's Wing record moves; another location keeps its place.
        assert_eq!(station_move(AircraftId::Mig23, 7), None);
        let (mount, rack) = placed_on(AircraftId::Tornado, 7, &row, None);
        assert_eq!([mount[0], mount[2]], [moved.right, moved.forward]);
        assert_eq!(rack.location(), Location::Wing);
        assert!(swing::swivels(AircraftId::Tornado, 7));
        // The swivel carries it with the wing: at full sweep it stays outboard
        // of the pivot's fuselage side and the left station mirrors it within
        // the source's one-unit glove offset. Update (TOR-12, 2026-11-12): the
        // wings are exact mirrors now, so the left station is the right one
        // mirrored at every sweep.
        let turn = (swing::SWEEP_MAX - swing::SWEEP_MIN).to_radians();
        let right = swing::swept(true, mount, turn);
        let left = swing::swept(false, [-mount[0], mount[1], mount[2]], turn);
        assert!(right[0] > pivot[0], "{right:?}");
        assert!(left[0] < -pivot[0], "{left:?}");
        assert!((right[0] + left[0]).abs() < 1e-9, "{right:?} {left:?}");
        assert!((right[2] - left[2]).abs() < 1e-9, "{right:?} {left:?}");
        // John's wing placement: 9.5 ft out on the retail panel is 7.96 ft
        // out on the placed one. Update (TOR-14, 2026-11-13): and the pylon
        // stands at the panel's mid-chord there, 0.38 ft aft of the reference
        // point (it was 1.7 ft forward).
        assert!((moved.right - 7.96).abs() < 1e-9);
        assert_eq!(moved.forward, swing::mid_chord(7.96));
        assert!((moved.forward + 0.381_5).abs() < 1e-3, "{}", moved.forward);
        assert_eq!(right[1], mount[1], "the height does not change");
    }

    /// TOR-6b, John 2026-11-11: the Tornado's AIM-9 side rail (row 8) rides
    /// the flank of row 7's swivelling pylon at every sweep, on both wings.
    /// TOR-11, John 2026-11-12: the inboard flank (facing the fuselage),
    /// SHOULDER_OUT inboard of the pylon, where it was outboard.
    #[test]
    fn the_tornado_side_rail_stays_beside_the_swivelling_pylon_at_every_sweep() {
        use crate::combat::swing;
        let pylon_row = Hardpoint {
            location: 4,
            position: [11, -25, 9],
            flags: 0x505,
            count: 2,
            store: Some("MK82P3.JT".into()),
            weight_class: 30,
            slew: [0; 4],
        };
        let rail_row = Hardpoint {
            flags: 0x85,
            store: Some("AIM9M.JT".into()),
            weight_class: 5,
            ..pylon_row.clone()
        };
        let moved = station_move(AircraftId::Tornado, 8).expect("row 8 is moved");
        let inner = station_move(AircraftId::Tornado, 7).expect("row 7 is moved");
        assert_eq!(moved.location, Location::Wing);
        assert_eq!(moved.right, inner.right - SHOULDER_OUT);
        assert_eq!(moved.forward, inner.forward);
        assert!(swing::swivels(AircraftId::Tornado, 8));
        assert!(!swing::swivels(AircraftId::Tornado, 6));
        // Only the Tornado, only that row.
        assert_eq!(station_move(AircraftId::Mig23, 8), None);
        let (mount, mut rack) = placed_on(AircraftId::Tornado, 8, &rail_row, None);
        let (pylon_mount, mut pylon_rack) = placed_on(AircraftId::Tornado, 7, &pylon_row, None);
        assert_eq!(rack.location(), Location::InboardRail);
        assert_eq!(rack.location().rail_out(), -SHOULDER_OUT);
        assert_eq!(Location::Shoulder.rail_out(), SHOULDER_OUT);
        assert_eq!(pylon_rack.location(), Location::Wing);
        // The F-14's glove pylon Sidewinder keeps its outboard shoulder.
        let f14 = station_move(AircraftId::F14, 7).expect("the F-14's AIM-9 rail");
        assert!(matches!(f14.hang, Hang::Shoulder { .. }));
        let aim9 = StoreSize::of_shape(Some("SIDEM.SH"));
        let bomb = StoreSize::of_shape(Some("MK82.SH"));
        for degrees in [25., 35., 46., 60., 67.] {
            let turn = swing::wing_turn(swing::speed_for_sweep(degrees), 0.) as f32;
            rack.turn = turn;
            pylon_rack.turn = turn;
            for side in [0, 1] {
                let rail = rack.store_point(mount, 2, side, 0, aim9);
                let held = pylon_rack.store_point(pylon_mount, 2, side, 0, bomb);
                let sign = if side == 0 { 1. } else { -1. };
                // Beside the pylon's store, inboard by the shoulder offset
                // (toward the fuselage), at the same place fore and aft,
                // whatever the sweep.
                assert!(
                    (sign * (rail[0] - held[0]) + SHOULDER_OUT).abs() < 1e-9,
                    "{degrees} degrees, side {side}: {rail:?} against {held:?}"
                );
                assert!((rail[2] - held[2]).abs() < 1e-9, "{degrees} degrees");
            }
        }
    }

    /// TOR-13, John 2026-11-12: the Combat Tornado's outer wing pylons (stations
    /// 9 and 10, no source rows) hang on the swinging panel outboard of the
    /// inner pylon, one lone store a wing, and ride the swivel on their own
    /// wing; the Clean version's stations are the same.
    #[test]
    fn the_tornados_outer_pod_pylons_ride_their_own_wing_at_every_sweep() {
        use crate::combat::swing;
        use tore_formats::aircraft::stations::{BOZ_107, SKY_SHADOW};
        let row = |pod: &tore_formats::aircraft::stations::AuthoredPod| {
            let h = Hardpoint {
                location: Location::Wing.byte(),
                flags: 8,
                position: [0, -25, 0],
                store: None,
                count: 1,
                weight_class: 0,
                slew: [0; 4],
            };
            let (mount, mut rack) = placed_on(AircraftId::Tornado, pod.row, &h, None);
            rack.paired = false;
            (mount, rack)
        };
        let inner = station_move(AircraftId::Tornado, 7).expect("row 7 is moved");
        let (right_mount, right) = row(&BOZ_107);
        let (left_mount, left) = row(&SKY_SHADOW);
        // Outboard of the inner pylon, level with it or ahead, each on its
        // own side: the BOZ-107 on the right wing, the Sky Shadow on the left.
        assert!(right_mount[0] > inner.right + 3.);
        assert_eq!(left_mount[0], -right_mount[0]);
        assert_eq!(right_mount[2], left_mount[2]);
        for rack in [right, left] {
            assert_eq!(rack.location(), Location::Wing);
            assert!(!rack.paired, "a lone pod, not a pair");
        }
        for id in [AircraftId::Tornado, AircraftId::TornadoClean] {
            assert!(swing::swivels(id, BOZ_107.row) && swing::swivels(id, SKY_SHADOW.row));
        }
        let size = StoreSize::body([BOZ_107.length, BOZ_107.diameter]);
        let pivot_r = swing::pivot_feet(true);
        let pivot_l = swing::pivot_feet(false);
        let mut previous = 0.;
        for degrees in [25., 35., 46., 60., 67.] {
            let turn = swing::wing_turn(swing::speed_for_sweep(degrees), 0.) as f32;
            let (mut r, mut l) = (right, left);
            r.turn = turn;
            l.turn = turn;
            let at =
                |rack: Rack, mount: Vector| rack.side_pylons(mount, 0, 1, size).remove(0).point;
            let (pr, pl) = (at(r, right_mount), at(l, left_mount));
            // Each stays on its own side of the aircraft, carried about its
            // own wing's pivot at the same radius.
            assert!(pr[0] > 0. && pl[0] < 0., "{degrees}: {pr:?} {pl:?}");
            let radius = |p: Vector, pivot: [f64; 3]| (p[0] - pivot[0]).hypot(p[2] - pivot[2]);
            let spread_r = at(right, right_mount);
            let spread_l = at(left, left_mount);
            assert!((radius(pr, pivot_r) - radius(spread_r, pivot_r)).abs() < 1e-6);
            assert!((radius(pl, pivot_l) - radius(spread_l, pivot_l)).abs() < 1e-6);
            // Aft with the sweep, the same on both wings, never forward.
            assert!(pr[2] <= spread_r[2] + 1e-9 && pl[2] <= spread_l[2] + 1e-9);
            assert!(spread_r[2] - pr[2] >= previous - 1e-9, "{degrees}");
            previous = spread_r[2] - pr[2];
            // (The left glove sat a unit further out, so the two wings' aft
            // travel differed by a little; since TOR-12, 2026-11-12, the wings
            // mirror and the travel is the same.)
            assert!(((spread_r[2] - pr[2]) - (spread_l[2] - pl[2])).abs() < 1e-9);
            assert!((pr[0] + pl[0]).abs() < 1e-9, "{degrees}: {pr:?} {pl:?}");
        }
        // The Clean version places them where the Combat does (it carries none).
        assert_eq!(
            station_move(AircraftId::TornadoClean, BOZ_107.row),
            station_move(AircraftId::Tornado, BOZ_107.row)
        );
    }

    /// TOR-14, John 2026-11-13: "all pylons need to be centered on the wing
    /// always point forward but have center position locked on the wing as it
    /// sweeps back". Every swivelling pylon's centre is the same point of the
    /// wing panel at every sweep (carried by the wing about the pivot, so
    /// carrying it back to the spread pose lands on the same place), that
    /// point is the panel's mid-chord at its span, and the pylon turns back by
    /// exactly the wing's turn (heading zero against the aircraft), the same
    /// on both wings.
    #[test]
    fn the_tornado_pylon_centres_stay_on_the_wing_and_point_forward_at_every_sweep() {
        use crate::combat::swing;
        use tore_formats::aircraft::stations::{BOZ_107, SKY_SHADOW};
        let wing_row = |flags| Hardpoint {
            location: 4,
            position: [11, -25, 9],
            flags,
            count: 2,
            store: Some("MK82P3.JT".into()),
            weight_class: 30,
            slew: [0; 4],
        };
        let pod_row = Hardpoint {
            location: Location::Wing.byte(),
            flags: 8,
            position: [0, -25, 0],
            store: None,
            count: 1,
            weight_class: 0,
            slew: [0; 4],
        };
        let size = StoreSize::of_shape(Some("MK82.SH"));
        let pod = StoreSize::body([BOZ_107.length, BOZ_107.diameter]);
        // Row, its record, the side it hangs from, and
        // the span of the pylon's centre line (the rail's pylon is row 7's).
        let cases = [
            (7, wing_row(0x505), 0, 9.5 - swing::WING_IN_FT, size),
            (8, wing_row(0x85), 0, 9.5 - swing::WING_IN_FT, size),
            (7, wing_row(0x505), 1, 9.5 - swing::WING_IN_FT, size),
            (8, wing_row(0x85), 1, 9.5 - swing::WING_IN_FT, size),
            (
                BOZ_107.row,
                pod_row.clone(),
                0,
                16. - swing::WING_IN_FT,
                pod,
            ),
            (SKY_SHADOW.row, pod_row, 0, 16. - swing::WING_IN_FT, pod),
        ];
        for (row, record, side, span, size) in cases {
            let (mount, mut rack) = placed_on(AircraftId::Tornado, row, &record, None);
            rack.paired = row <= 8;
            // The Sky Shadow's record is already on the left; rows 7 and 8
            // mirror to the left with the side index.
            let right = side == 0 && mount[0] >= 0.;
            let side_sign = if right { 1. } else { -1. };
            let out = rack.location().rail_out();
            let pylon_of = |rack: Rack| rack.side_pylons(mount, side, 1, size)[0].point;
            let spread = pylon_of(rack);
            // The pylon's own centre: the rail's store hangs `out` beside it.
            let centre = |p: Vector| [p[0] - side_sign * out, p[1], p[2]];
            let at_rest = centre(spread);
            assert!(
                (at_rest[0].abs() - span).abs() < 1e-9,
                "row {row}: {at_rest:?} is {span} ft out"
            );
            // The panel's mid-chord at that span, not wherever the store is.
            assert!(
                (at_rest[2] - swing::mid_chord(span)).abs() < 1e-9,
                "row {row}: {at_rest:?} is on the mid-chord {}",
                swing::mid_chord(span)
            );
            for degrees in [25., 30., 35., 45., 55., 60., 67.] {
                let turn = swing::wing_turn(swing::speed_for_sweep(degrees), 0.);
                let mut turned = rack;
                turned.turn = turn as f32;
                let now = centre(pylon_of(turned));
                // Locked to the wing: carried back to the spread pose, it is
                // the same point of the panel (the height never changes).
                let back = swing::unswept(right, now, f64::from(turned.turn));
                for i in 0..3 {
                    assert!(
                        (back[i] - at_rest[i]).abs() < 1e-6,
                        "row {row} at {degrees} degrees: {now:?} is {back:?} on the panel, not {at_rest:?}"
                    );
                }
                // Pointing forward: the wing's turn and the pylon's swivel
                // cancel, so the pylon's heading is the aircraft's.
                let heading = swing::pylon_swivel(right, f64::from(turned.turn))
                    + side_sign * f64::from(turned.turn);
                assert!(heading.abs() < 1e-12, "row {row} at {degrees}: {heading}");
                // The wing's turn moves the centre aft and in, about the
                // pivot at the same radius.
                let pivot = swing::pivot_feet(right);
                let radius = |p: Vector| (p[0] - pivot[0]).hypot(p[2] - pivot[2]);
                assert!((radius(now) - radius(at_rest)).abs() < 1e-6);
            }
        }
        // The fixed pylon length is one number for all four rows and fits the
        // panel's chord at the outer pylons (5.46 ft) with room to spare.
        for row in 7..=10 {
            assert_eq!(
                swing::pylon_length(AircraftId::Tornado, row),
                Some(swing::PYLON_LENGTH_FT)
            );
        }
        assert_eq!(swing::pylon_length(AircraftId::Tornado, 6), None);
        assert_eq!(swing::pylon_length(AircraftId::Mig23, 7), None);
        let chord = |span: f64| {
            let edge = |e: [[f64; 2]; 2]| {
                e[0][1] + (span - e[0][0]) / (e[1][0] - e[0][0]) * (e[1][1] - e[0][1])
            };
            edge(swing::WING_LEADING) - edge(swing::WING_TRAILING)
        };
        assert!((chord(16. - swing::WING_IN_FT) - 5.46).abs() < 0.01);
        assert!(swing::PYLON_LENGTH_FT + 1.0 < chord(16. - swing::WING_IN_FT));
    }

    /// F111-3, 2026-11-15: the F-111F's inner rows (5 and 6) swivel about the
    /// F-111F's own pivot and stand on its panel's mid-chord; the outer rows
    /// stay fixed; a Tornado rack, which names no spec, still turns about the
    /// Tornado's pivot.
    #[test]
    fn the_f111_inner_pylons_swivel_about_the_f111_pivot_and_the_tornados_stay_put() {
        use crate::combat::swing::{self, F111F, TORNADO};
        let record = |x| Hardpoint {
            location: 4,
            position: [x, -12, -4],
            flags: 0x3e5,
            count: 2,
            store: Some("MK82P.JT".into()),
            weight_class: 50,
            slew: [0; 4],
        };
        let size = StoreSize::of_shape(Some("MK82.SH"));
        let pivot = F111F.pivot_feet(true);
        for (row, x) in [(5, 29), (6, 41)] {
            let moved = station_move(AircraftId::F111, row).expect("rows 5 and 6 are moved");
            assert_eq!(moved.location, Location::Wing);
            assert!((moved.right - f64::from(x) / 3. * 0.859).abs() < 1e-9);
            assert_eq!(moved.forward, F111F.mid_chord(moved.right).unwrap());
            let (mount, mut rack) = placed_on(AircraftId::F111, row, &record(x), None);
            rack.paired = true;
            assert!(swing::swivels(AircraftId::F111, row));
            let spread = rack.side_pylons(mount, 0, 1, size)[0].point;
            for degrees in [16., 30., 45., 60., 72.5] {
                let turn = F111F.turn(F111F.speed_for_sweep(degrees), 0., 0.);
                // The racks the host turns carry the F-111F's spec.
                let mut turned = rack;
                turned.turn = turn as f32;
                turned.swing = swing::rack_spec(AircraftId::F111);
                let now = turned.side_pylons(mount, 0, 1, size)[0].point;
                let expect = F111F.swept(true, spread, f64::from(turned.turn));
                for i in 0..3 {
                    assert!(
                        (now[i] - expect[i]).abs() < 1e-9,
                        "row {row} {degrees}: {now:?}"
                    );
                }
                // About the F-111F's pivot, not the Tornado's: the distance
                // to it never changes, and the Tornado's would change it.
                let radius = |p: Vector, c: [f64; 3]| (p[0] - c[0]).hypot(p[2] - c[2]);
                let at = pivot;
                assert!((radius(now, at) - radius(spread, at)).abs() < 1e-6);
                if degrees >= 45. {
                    let own = TORNADO.pivot_feet(true);
                    assert!((radius(now, own) - radius(spread, own)).abs() > 0.1);
                }
            }
            // A rack with no spec turns about the Tornado's pivot, as before.
            let mut tornado = rack;
            tornado.turn = 0.5;
            let was = tornado.side_pylons(mount, 0, 1, size)[0].point;
            let carried = TORNADO.swept(true, spread, 0.5);
            for i in 0..3 {
                assert!((was[i] - carried[i]).abs() < 1e-9);
            }
        }
        // The outer pair is fixed: it does not swivel (F111-5 places it on the
        // panel's mid-chord, and the wing carries it).
        assert!(!swing::swivels(AircraftId::F111, 7) && !swing::swivels(AircraftId::F111, 8));
    }

    /// F111-5 (2026-11-16): the F-111F's outer pair stands on the panel's
    /// mid-chord at the record's span, carried by the wing without swivelling;
    /// its two AIM-9 rails hang on the outboard shoulder of the inner pylons
    /// and ride them; the bay is the shared magazine at its table mount.
    #[test]
    fn the_f111_outer_pylons_rails_and_bay_are_placed_where_the_table_says() {
        use crate::combat::swing::{self, F111F};
        let record = |location, flags, x| Hardpoint {
            location,
            position: [x, -12, -4],
            flags,
            count: 2,
            store: Some("MK82.JT".into()),
            weight_class: 50,
            slew: [0; 4],
        };
        for (row, x) in [(7, 54), (8, 65)] {
            let moved = station_move(AircraftId::F111, row).expect("rows 7 and 8 are placed");
            assert_eq!(moved.location, Location::Wing);
            assert!((moved.right - f64::from(x) / 3. * 0.859).abs() < 1e-9);
            assert_eq!(moved.forward, F111F.mid_chord(moved.right).unwrap());
            assert!(
                swing::carries(AircraftId::F111, row) && !swing::swivels(AircraftId::F111, row)
            );
            assert!(swing::holds_sweep(AircraftId::F111, row));
            let (mount, rack) = placed_on(AircraftId::F111, row, &record(4, 0x3e5, x), None);
            assert_eq!(rack.location(), Location::Wing);
            assert_eq!((mount[0], mount[2]), (moved.right, moved.forward));
        }
        // The mid-chord is aft of the leading edge and ahead of the trailing
        // edge at both spans.
        for out in [8.3, 11.74, 15.46, 18.62] {
            let mid = F111F.mid_chord(out).unwrap();
            // The drawn panel is -3.33 ft (trailing edge) to 8.0 at the inner
            // pylons and 5.0 at the outer: the middle is 0.8 to 2.4.
            assert!(mid > 0.5 && mid < 2.6, "{out}: {mid}");
        }
        // The rails: on the inner pylons' inboard flank, SHOULDER_OUT inboard of
        // the pylon, at the pylon's forward, the Tornado's InboardRail hang.
        for (row, pylon) in [(10, 5), (11, 6)] {
            let rail = station_move(AircraftId::F111, row).expect("the rails are placed");
            let beside = station_move(AircraftId::F111, pylon).unwrap();
            assert!((rail.right - (beside.right + SHOULDER_OUT)).abs() < 1e-9);
            assert_eq!(rail.forward, beside.forward + F111_RAIL_FORWARD);
            assert!(
                matches!(rail.hang, Hang::Shoulder { pylon_forward } if pylon_forward == beside.forward)
            );
            assert!(swing::swivels(AircraftId::F111, row));
            let (_, rack) = placed_on(AircraftId::F111, row, &record(4, 0x85, 29), None);
            assert_eq!(rack.location(), Location::Shoulder);
        }
        // The bay: the shared magazine at the table's mount, with the grid.
        let bay = Hardpoint {
            location: 3,
            position: [0, -10, 47],
            flags: 0x1500,
            count: 2,
            store: Some("MK82.JT".into()),
            weight_class: 12,
            slew: [0; 4],
        };
        let (mount, rack) = placed_on(AircraftId::F111, 9, &bay, None);
        assert_eq!(rack.location(), Location::Magazine);
        assert_eq!(
            Some(mount),
            super::super::bays::station(AircraftId::F111, 9)
        );
        assert_eq!(rack.grid(), Some([3.0, 12.0]));
    }

    #[test]
    fn the_mig31_hangs_its_aa9s_in_tunnel_pairs_and_aa8s_on_wing_pylons() {
        let face = |x0, x1, z0, z1, up| tore_formats::shape::Face {
            positions: vec![[x0, z0, up], [x1, z0, up], [x1, z1, up], [x0, z1, up]],
            colors: vec![1; 4],
            fog: Default::default(),
            uv: Vec::new(),
            texture: String::new(),
            subtype: 0x20,
            normal: None,
            address: 0,
        };
        let shape = Shape {
            faces: vec![
                face(-18., 18., -60., 60., -11.1),
                face(24., 60., -30., 30., 1.35),
            ],
            lines: Vec::new(),
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        let model = Underside::of(&shape, 1. / 3.);
        let row = |location, position| Hardpoint {
            location,
            position,
            flags: 0x07e5,
            count: 4,
            store: Some("AA9.JT".into()),
            weight_class: 0,
            slew: [0; 4],
        };
        let (mount, rack) = placed_on(AircraftId::Mig31, 4, &row(4, [25, -10, 0]), Some(&model));
        assert_eq!(
            [mount[0], mount[1], mount[2]],
            [MIG31_R33[0], -10. / 3., MIG31_R33[1]]
        );
        assert_eq!(rack.location(), Location::Tunnel);
        assert_eq!(rack.sides(mount, 4), [2, 2]);
        assert_eq!(rack.pylons(2), 2);
        let size = StoreSize::of_shape(Some("AMOS.SH"));
        let pair = |side| [0, 1].map(|slot| rack.store_point(mount, 4, side, slot, size));
        let right = pair(0);
        let left = pair(1);
        for (side, points) in [right, left].into_iter().enumerate() {
            let sign = if side == 0 { 1. } else { -1. };
            assert!((points[0][0] - sign * MIG31_R33[0]).abs() < 1e-9);
            assert!((points[1][0] - sign * MIG31_R33[0]).abs() < 1e-9);
            // The front pair is pylon 1 and leaves first.
            assert!(points[1][2] > points[0][2]);
            assert!((points[1][2] - points[0][2] - size.length - PALLET_GAP).abs() < 1e-9);
            assert!(
                points
                    .iter()
                    .all(|p| (p[1] + size.top + 3.8 + RAIL_DEPTH).abs() < 1e-5)
            );
        }
        let aa8 = Hardpoint {
            location: 5,
            position: [50, -10, 0],
            flags: 0x0085,
            count: 2,
            store: Some("AA8.JT".into()),
            weight_class: 8,
            slew: [0; 4],
        };
        let (mount, rack) = placed_on(AircraftId::Mig31, 5, &aa8, Some(&model));
        assert_eq!([mount[0], mount[2]], [50. / 3., 0.]);
        assert_eq!(rack.location(), Location::Wing);
        assert_eq!(rack.depth(), PYLON_DEPTH);
        assert_eq!(rack.sides(mount, 2), [1, 1]);
        let size = StoreSize::of_shape(Some("APHID.SH"));
        for side in 0..2 {
            let point = rack.store_point(mount, 2, side, 0, size);
            assert!((point[0].abs() - 50. / 3.).abs() < 1e-9);
            assert!((point[1] + size.top + PYLON_DEPTH - 0.45).abs() < 1e-5);
        }
        assert_eq!(station_move(AircraftId::Mig31, 3), None);
    }

    #[test]
    fn the_f15_uses_the_lower_intake_corners_and_aft_wing_pylons() {
        // A duct belly below the source record, and a wing above it.
        // A search starting at the old -3.33 ft height misses the belly.
        let face = |x0, x1, up| tore_formats::shape::Face {
            positions: vec![[x0, -60., up], [x1, -60., up], [x1, 60., up], [x0, 60., up]],
            colors: vec![1; 4],
            fog: Default::default(),
            uv: Vec::new(),
            texture: String::new(),
            subtype: 0x20,
            normal: None,
            address: 0,
        };
        let shape = Shape {
            faces: vec![face(6., 15.3, -12.6), face(0., 66., 3.)],
            lines: Vec::new(),
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        let model = Underside::of(&shape, 1. / 3.);
        let row = |location, position| Hardpoint {
            location,
            position,
            flags: 0x07e5,
            count: 4,
            store: Some("AIM120.JT".into()),
            weight_class: 0,
            slew: [0; 4],
        };
        let source = row(1, [25, -10, 0]);
        let (mount, rack) = placed_on(AircraftId::F15, 4, &source, Some(&model));
        assert_eq!([mount[0], mount[2]], [5., -1.]);
        for name in ["AMRAM.SH", "SPAR.SH"] {
            let size = StoreSize::of_shape(Some(name));
            let points: Vec<_> = (0..4)
                .map(|slot: u16| rack.store_point(mount, 4, usize::from(slot % 2), slot / 2, size))
                .collect();
            for p in &points {
                assert_eq!(p[0].abs(), 5.);
                assert!((p[1] + size.top + 4.2 + RAIL_DEPTH).abs() < 1e-5);
            }
            assert!((points[2][2] - points[0][2] - size.length - TANDEM_GAP).abs() < 1e-9);
            assert!((points[2][2] + points[0][2] + 2.).abs() < 1e-9);
        }
        let (mount, rack) = placed_on(AircraftId::F15, 5, &row(4, [50, -20, 0]), Some(&model));
        assert_eq!([mount[0], mount[2]], [F15_WING_OUT, F15_WING_FORWARD]);
        let size = StoreSize::of_shape(Some("SIDEM.SH"));
        assert_eq!(rack.pylons(2), 1, "one twin-rail pylon per wing");
        for side in 0..2 {
            let pair = [0, 1].map(|slot| rack.store_point(mount, 4, side, slot, size));
            assert!((pair[0][0].abs() + pair[1][0].abs() - 2. * F15_WING_OUT).abs() < 1e-9);
            assert!(
                pair.iter()
                    .all(|p| p[2] == F15_WING_FORWARD && (p[1] - shoulder_rise(size)).abs() < 1e-6)
            );
        }
        for (index, x, forward) in [(6, 32, -3.), (7, 43, -7.)] {
            let (mount, rack) =
                placed_on(AircraftId::F16C, index, &row(4, [x, -10, 0]), Some(&model));
            assert_eq!([mount[0], mount[2]], [f64::from(x) / 3., forward]);
            assert_eq!(rack.location(), Location::Wing);
        }
        let tip = row(5, [54, 2, -14]);
        assert_eq!(
            placed_on(AircraftId::F16C, 8, &tip, Some(&model)),
            placed(&tip, Some(&model))
        );
        // Edited records with a different location and other aircraft keep
        // the generic placement. No F-15 offset leaks into the F-14.
        let edited = row(4, [25, -10, 0]);
        assert_eq!(
            placed_on(AircraftId::F15, 4, &edited, Some(&model)),
            placed(&edited, Some(&model))
        );
        assert_eq!(station_move(AircraftId::F15, 3), None);
    }

    #[test]
    fn the_hind_hangs_missiles_under_the_stub_wing_not_the_rotor() {
        let face = |positions| tore_formats::shape::Face {
            positions,
            colors: vec![1; 4],
            fog: Default::default(),
            uv: Vec::new(),
            texture: String::new(),
            subtype: 0x20,
            normal: None,
            address: 0,
        };
        let shape = Shape {
            faces: vec![
                face(vec![
                    [30., -21., -3.75],
                    [42., -21., -3.75],
                    [42., -9., -3.75],
                    [30., -9., -3.75],
                ]),
                face(vec![
                    [0., -60., 24.],
                    [60., -60., 24.],
                    [60., 60., 24.],
                    [0., 60., 24.],
                ]),
            ],
            lines: Vec::new(),
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        let model = Underside::of(&shape, 1. / 3.);
        let source = Hardpoint {
            location: 4,
            flags: 392,
            position: [25, -10, 0],
            store: Some("AT2.JT".into()),
            count: 4,
            weight_class: 0,
            slew: [0; 4],
        };
        let size = StoreSize::of_shape(Some("SWATR.SH"));
        let (old_mount, old_rack) = placed(&source, Some(&model));
        assert!(old_rack.store_point(old_mount, 4, 0, 0, size)[1] > 6.);
        let (mount, rack) = placed_on(AircraftId::Mi24, 2, &source, Some(&model));
        assert_eq!([mount[0], mount[2]], [12., -5.]);
        for side in 0..2 {
            for slot in 0..2 {
                let point = rack.store_point(mount, 4, side, slot, size);
                assert!((point[1] + size.top + 1.25 + PYLON_DEPTH).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn the_f14_hangs_its_stores_at_its_real_stations() {
        let model = f14_like();
        let f14 = |index| placed_on(AircraftId::F14, index, &f14_record(index), Some(&model));
        let phoenix = StoreSize::of_shape(Some("PHENX.SH"));
        let tank = StoreSize::body(super::super::store_sizes::tank_body(1_675.));
        // The tunnel: the Phoenixes 1.25 ft either side of the centreline,
        // close enough that their fins (3 ft across, at 45 degrees) just
        // clear, two ahead and two behind; the front pair hangs where the
        // tanks hung (6.67 ft forward), the rear pair behind it.
        let (mount, tunnel) = f14(4);
        assert_eq!([mount[0], mount[2]], [1.25, 1.5]);
        assert_eq!(tunnel.location(), Location::Tunnel);
        let points: Vec<Vector> = (0..4)
            .map(|slot: u16| tunnel.store_point(mount, 4, usize::from(slot % 2), slot / 2, phoenix))
            .collect();
        let front = points.iter().map(|p| p[2]).fold(f64::MIN, f64::max);
        let rear = points.iter().map(|p| p[2]).fold(f64::MAX, f64::min);
        assert!((front - 1.5 - (phoenix.length + PALLET_GAP) / 2.).abs() < 1e-9);
        assert!(
            (front - rear) - phoenix.length >= PALLET_GAP - 1e-9,
            "nose behind tail"
        );
        assert!(front - phoenix.length / 2. > 0. && (front - 20. / 3.).abs() < 1.5);
        // The rear pair's tails end about 0.6 ft past the tunnel (-11 ft).
        assert!((rear - phoenix.length / 2. + 11.6).abs() < 0.05);
        let fin = std::f64::consts::FRAC_1_SQRT_2 * phoenix.width / 2.;
        assert!(
            2. * 1.25 - 2. * fin > 0.25,
            "the pairs' fins clear each other"
        );
        for p in &points {
            assert!((p[1] + phoenix.top - (-2.7 - RAIL_DEPTH)).abs() < 1e-4);
        }
        // The tanks: under the nacelles, at the record's distance forward,
        // their tops under the lowest part of the intake ramp above them.
        let (mount, nacelle) = f14(5);
        assert_eq!([mount[0], mount[2]], [4.75, 20. / 3.]);
        for side in 0..2 {
            let p = nacelle.store_point(mount, 2, side, 0, tank);
            assert!((p[0].abs() - 4.75).abs() < 1e-9);
            // The ramp's lowest point read: 6.5 ft behind the record.
            let lowest = -4. + (20. / 3. - 6.5) * 1.3 / 13.;
            assert!(
                (p[1] + tank.top - (lowest - RAIL_DEPTH)).abs() < 1e-4,
                "{p:?}"
            );
        }
        // The glove pylon: 7.5 ft out, its AIM-120 1 ft under the glove.
        let amraam = StoreSize::of_shape(Some("AMRAM.SH"));
        let (mount, glove) = f14(6);
        assert_eq!([mount[0], mount[2]], [7.5, 14. / 3.]);
        assert_eq!(glove.location(), Location::Wing);
        let under = glove.store_point(mount, 2, 0, 0, amraam);
        assert!((under[1] + amraam.top - (0.6 - PYLON_DEPTH)).abs() < 1e-4);
        // The AIM-9 on that pylon's shoulder rail: outboard of it, a little
        // above its foot (the AIM-120's lugs), its nose level with the
        // AIM-120's.
        let aim9 = StoreSize::of_shape(Some("SIDEM.SH"));
        let (mount, rail) = f14(7);
        assert_eq!(rail.location(), Location::Shoulder);
        assert!(rail.two_sided(mount));
        let beside = rail.store_point(mount, 2, 1, 0, aim9);
        assert!((beside[0] + 7.5 + SHOULDER_OUT).abs() < 1e-9, "left side");
        assert!((beside[1] - (0.6 - PYLON_DEPTH + aim9.top + SHOULDER_GAP)).abs() < 1e-4);
        // Its body is above the lugs of whatever hangs under the pylon.
        assert!(beside[1] - aim9.top > under[1] + amraam.top);
        assert!(((beside[2] + aim9.length / 2.) - (under[2] + amraam.length / 2.)).abs() < 0.05);
        assert_eq!(rail.release_point(mount, 2, 1, 0, aim9), beside);
        // Every other aircraft, and an F-14 record not where F14.PT has it,
        // hang where the general rule puts them.
        let f18 = f14_record(6);
        assert_eq!(
            placed_on(AircraftId::F18, 6, &f18, Some(&model)),
            placed(&f18, Some(&model))
        );
        let elsewhere = Hardpoint {
            location: 0,
            ..f14_record(6)
        };
        assert_eq!(
            placed_on(AircraftId::F14, 6, &elsewhere, Some(&model)),
            placed(&elsewhere, Some(&model))
        );
    }

    /// A store on the shoulder rail clears the pylon, and its fins clear
    /// those of the missiles the F-14's glove pylon carries under it, all
    /// with fins at 45 degrees: no fin of one reaches across a fin of the
    /// other, wherever along their lengths the fins are.
    #[test]
    fn a_shoulder_rail_sidewinder_clears_the_missile_under_its_pylon() {
        let root2 = std::f64::consts::SQRT_2;
        for upper in ["SIDEM.SH", "SIDEB.SH", "AM9X.SH"] {
            let upper = StoreSize::of_shape(Some(upper));
            let reach = upper.width / 2.;
            // Its inner fins clear the pylon's side.
            assert!(SHOULDER_OUT - reach / root2 > PYLON_HALF_WIDTH, "{upper:?}");
            for lower in ["AMRAM.SH", "SPAR.SH", "PHENX.SH"] {
                let lower = StoreSize::of_shape(Some(lower));
                // The lower store's centre is its body's half depth under
                // the foot; the upper's shoulder_rise above it. The facing
                // fins (the upper's down and in, the lower's down and out)
                // meet only if both reach the crossing point.
                let drop = shoulder_rise(upper) + lower.top;
                let to_crossing_upper = (SHOULDER_OUT + drop) / root2;
                let to_crossing_lower = (SHOULDER_OUT - drop) / root2;
                assert!(
                    to_crossing_upper > reach || to_crossing_lower > lower.width / 2.,
                    "{upper:?} over {lower:?}"
                );
                // Bodies apart.
                assert!(SHOULDER_OUT.hypot(drop) > upper.top + lower.top);
            }
        }
    }

    #[test]
    fn a_wing_station_ahead_of_a_swept_wing_slides_under_its_chord() {
        // A wing 1 ft up swept back: its leading edge from 4 ft forward at
        // the root to 7 ft back at 18 ft out, its trailing edge from 6 ft
        // back to 11 ft back. At 16.67 ft out (the Yak-141's outer row,
        // recorded at 0 ft forward) the chord runs from about -6 to -10.6 ft.
        let wing = tore_formats::shape::Face {
            positions: vec![
                [0., 12., 3.],
                [54., -21., 3.],
                [54., -33., 3.],
                [0., -18., 3.],
            ],
            colors: vec![1; 4],
            fog: Default::default(),
            uv: Vec::new(),
            texture: String::new(),
            subtype: 0x20,
            normal: None,
            address: 0,
        };
        let shape = Shape {
            lines: Vec::new(),
            faces: vec![wing],
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        let model = Underside::of(&shape, 1. / 3.);
        let outer = Hardpoint {
            location: 4,
            flags: 0x07e5,
            position: [50, -10, 0],
            store: Some("AA11.JT".into()),
            count: 2,
            weight_class: 0,
            slew: [0; 4],
        };
        let (mount, rack) = placed(&outer, Some(&model));
        let lead = 4. - 11. * 16.67 / 18.;
        let trail = -6. - 5. * 16.67 / 18.;
        assert!((mount[2] - (lead + trail) / 2.).abs() < 0.2, "{mount:?}");
        assert_eq!(mount[0], 50. / 3.);
        assert!((rack.over[sample::RECORD].unwrap() - 1.).abs() < 1e-6);
        // Under the wing already: not moved.
        let inner = Hardpoint {
            position: [25, -10, 0],
            ..outer.clone()
        };
        assert_eq!(placed(&inner, Some(&model)).0[2], 0.);
        // The Yak-141's own rows hang at its two underwing pylons instead,
        // both under the swept wing, so nothing needs to slide.
        for (index, record, [right, forward]) in
            [(4, inner, YAK141_INNER), (5, outer, YAK141_OUTER)]
        {
            let (mount, rack) = placed_on(AircraftId::Yak141, index, &record, Some(&model));
            assert_eq!([mount[0], mount[2]], [right, forward]);
            assert_eq!(rack.location(), Location::Wing);
            assert!((rack.over[sample::RECORD].unwrap() - 1.).abs() < 1e-6);
            let lead = 4. - 11. * right / 18.;
            let trail = -6. - 5. * right / 18.;
            assert!(
                forward < lead && forward > trail,
                "under the chord at {right}"
            );
        }
        const { assert!(YAK141_OUTER[0] - YAK141_INNER[0] >= 3.) };
    }

    #[test]
    fn the_flankers_hang_one_missile_a_pylon_at_their_real_stations() {
        // A flat underside 1 ft below the reference, everywhere.
        let flat = Shape {
            lines: Vec::new(),
            faces: vec![tore_formats::shape::Face {
                positions: vec![
                    [0., -90., -3.],
                    [90., -90., -3.],
                    [90., 90., -3.],
                    [0., 90., -3.],
                ],
                colors: vec![1; 4],
                fog: Default::default(),
                uv: Vec::new(),
                texture: String::new(),
                subtype: 0x20,
                normal: None,
                address: 0,
            }],
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        let model = Underside::of(&flat, 1. / 3.);
        let row = |location, position, count| Hardpoint {
            location,
            flags: 0x07e5,
            position,
            store: Some("AA11.JT".into()),
            count,
            weight_class: 0,
            slew: [0; 4],
        };
        let aa11 = StoreSize::of_shape(Some("ARCHR.SH"));
        for (id, [right, forward]) in [(AircraftId::Su27, SU27_WING), (AircraftId::Su35, SU35_WING)]
        {
            // The wing row of four: one missile on each of the middle and
            // outer pylons a wing, no twin rail; the outer ones leave first.
            let (mount, wing) = placed_on(id, 7, &row(4, [51, -18, -4], 4), Some(&model));
            assert_eq!(wing.location(), Location::Separate);
            assert_eq!([mount[0], mount[2]], [right, forward]);
            let order: Vec<Vector> = (0..4u32)
                .rev()
                .map(|after| {
                    let side = usize::from(wing.release_mount(mount, after)[0] < 0.);
                    let slot = wing.sides(mount, after as u16)[side];
                    wing.release_point(mount, 4, after, slot, aa11)
                })
                .collect();
            let (s, back) = (SEPARATE_SPREAD, SEPARATE_SPREAD * SEPARATE_SWEEP);
            let want = [
                [-(right + s), forward - back],
                [right + s, forward - back],
                [-(right - s), forward + back],
                [right - s, forward + back],
            ];
            for (p, [x, z]) in order.iter().zip(want) {
                assert!(
                    (p[0] - x).abs() < 1e-9 && (p[2] - z).abs() < 1e-9,
                    "{id:?} {p:?}"
                );
                assert!((p[1] + aa11.top - (-1. - PYLON_DEPTH)).abs() < 1e-4);
            }
            // One a wing: on the outer pylon.
            let (mount, wing) = placed_on(id, 7, &row(4, [51, -18, -4], 2), Some(&model));
            assert!((wing.store_point(mount, 2, 0, 0, aa11)[0] - (right + s)).abs() < 1e-9);
            // The intake pylons under the ducts, the tunnel on the centreline.
            let (mount, _) = placed_on(id, 6, &row(1, [24, -25, 8], 2), Some(&model));
            assert_eq!([mount[0], mount[2]], FLANKER_INTAKE);
            let (mount, tunnel) = placed_on(id, 5, &row(0, [0, -25, 12], 2), Some(&model));
            assert_eq!(tunnel.location(), Location::Tunnel);
            assert_eq!([mount[0], mount[2]], [0., FLANKER_TUNNEL_FORWARD]);
            let pair = [0, 1].map(|slot| tunnel.store_point(mount, 2, 0, slot, aa11));
            assert!(
                pair.iter().all(|p| p[0] == 0.) && (pair[0][2] - pair[1][2]).abs() > aa11.length
            );
        }
    }

    /// SU34-5: the Su-34 reuses the Flankers' real-station table for its rows
    /// 6 and 7 (intake pylons, middle and outer underwing pylons) and leaves
    /// the wingtip rails and the gun to their records.
    #[test]
    fn the_su34_hangs_its_rows_at_the_flankers_real_stations() {
        let flat = Shape {
            lines: Vec::new(),
            faces: vec![tore_formats::shape::Face {
                positions: vec![
                    [0., -90., -3.],
                    [90., -90., -3.],
                    [90., 90., -3.],
                    [0., 90., -3.],
                ],
                colors: vec![1; 4],
                fog: Default::default(),
                uv: Vec::new(),
                texture: String::new(),
                subtype: 0x20,
                normal: None,
                address: 0,
            }],
            billboards: Vec::new(),
            state_words: Default::default(),
        };
        let model = Underside::of(&flat, 1. / 3.);
        let row = |location, position, count| Hardpoint {
            location,
            flags: 0x03e5,
            position,
            store: Some("AS14.JT".into()),
            count,
            weight_class: 80,
            slew: [0; 4],
        };
        assert_eq!(SU34_INTAKE, FLANKER_INTAKE);
        assert_eq!(SU34_WING, SU27_WING);
        let (mount, _) = placed_on(
            AircraftId::Su34,
            6,
            &row(1, [24, -18, -13], 4),
            Some(&model),
        );
        assert_eq!([mount[0], mount[2]], SU34_INTAKE);
        let (mount, wing) = placed_on(
            AircraftId::Su34,
            7,
            &row(4, [50, -15, -23], 4),
            Some(&model),
        );
        assert_eq!(wing.location(), Location::Separate);
        assert_eq!([mount[0], mount[2]], SU34_WING);
        // The wingtip rails keep the tip's edge, not a table station.
        assert!(station_move(AircraftId::Su34, 8).is_none());
        assert!(station_move(AircraftId::Su34, 5).is_none());
        // The Su-27's own tunnel row is not the Su-34's row 5 (its gun).
        assert!(
            station_move(AircraftId::Su34, 5).is_none()
                && station_move(AircraftId::Su27, 5).is_some()
        );
    }

    #[test]
    fn the_a10s_pylons_hang_from_the_wing_not_the_gear_pods() {
        // Rows 6 and 7 move out on the wing; the others keep their records.
        let row = |x| Hardpoint {
            location: 4,
            flags: 0x0585,
            position: [x, -10, 0],
            store: Some("AGM65G.JT".into()),
            count: 4,
            weight_class: 0,
            slew: [0; 4],
        };
        let at = |index, x| placed_on(AircraftId::A10, index, &row(x), None).0;
        assert_eq!(at(6, 25)[0], A10_WING[0]);
        assert_eq!(at(7, 40)[0], A10_WING[1]);
        assert_eq!(at(8, 55)[0], 55. / 3.);
        assert!(station_move(AircraftId::A10, 5).is_none());
        // Ordered out along the wing with room between: the twin rail
        // (Mavericks 0.85 ft either side of its bar, fins 1.2 ft) clear of
        // the single Maverick outboard of it.
        const { assert!(A10_WING[1] - A10_WING[0] > 0.85 + 2.4 && 55. / 3. - A10_WING[1] > 2.4) };
    }
}
