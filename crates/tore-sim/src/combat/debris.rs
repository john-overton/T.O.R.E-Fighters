//! Fitted breakup placement and ballistic debris, using inert original geometry.
use crate::attitude::{Basis, Vector};
use tore_formats::{Result, aircraft::AircraftId, shape::Shape};
pub const MAX_PIECES: usize = 256;
pub fn variant(id: AircraftId) -> usize {
    AircraftId::ALL
        .iter()
        .position(|v| *v == id.source().base())
        .unwrap()
        % 2
}
/// Reviewed whole-body/fragment pair for a localized region. Other regions use
/// renderer-side fitted tears and must not spawn an unrelated original piece.
pub fn damage_variant(id: AircraftId, section: usize) -> Option<usize> {
    use super::live::DamageSection;
    // The F/A-18C shares `F18.SH` and its damage shapes `F18_A..D.SH` with the
    // F/A-18D (VAR-1, 2026-12-18); the F-15J and A-7A have no damage shapes
    // either way. The desert, forest and snow skins have their own shapes and
    // no reviewed damage pair, so they stay on the renderer's fitted tears.
    let id = match id {
        AircraftId::F18c => AircraftId::F18,
        other => other,
    };
    match (id, section) {
        (AircraftId::F18, x)
            if x == DamageSection::Nose as usize || x == DamageSection::Cockpit as usize =>
        {
            Some(0)
        }
        (AircraftId::F18, x) if x == DamageSection::LeftWing as usize => Some(1),
        (AircraftId::Rafale, x) if x == DamageSection::LeftWing as usize => Some(0),
        (AircraftId::Rafale, x) if x == DamageSection::Tail as usize => Some(1),
        (AircraftId::F22 | AircraftId::F22n, x) if x == DamageSection::LeftWing as usize => Some(0),
        // F-5E (F5E-2, agent decision 2026-11-10): `F5E_A.SH` is the body with
        // the nose cut away at y 35 (piece `F5E_B.SH`) and `F5E_C.SH` the body
        // with the fin cut to z 13 (piece `F5E_D.SH`, a fin plate).
        (AircraftId::F5E, x)
            if x == DamageSection::Nose as usize || x == DamageSection::Cockpit as usize =>
        {
            Some(0)
        }
        (AircraftId::F5E, x) if x == DamageSection::Tail as usize => Some(1),
        _ => None,
    }
}
pub fn scale(id: AircraftId) -> f64 {
    // The sixteen variants (VAR-1, 2026-12-18) are all shape header exponent
    // 8 (measured on the 21 shapes), so they take the default 1/3 ft a unit.
    match id.source().base() {
        // The B-1B's shape header scale is 4 (BMB-B1, 2026-11-15, B1B-0
        // review), like the F-14's; the Tu-160's is 8 (below).
        // The Tu-26's is 10, so 4/3 ft a unit too (BMB-C1, T26-0 review).
        AircraftId::F14 | AircraftId::B1b | AircraftId::Tu26 => 4. / 3.,
        AircraftId::Tu160 => 8. / 3.,
        // The Tornado's shape header scale is 2 (B5-1, 2026-11-10, TOR-0
        // review), like the MiG-23's.
        // The B-52's shape header scale is 2 too (BMB-A1, 2026-11-15; John,
        // decision 6): the B-2 and F-117 headers are exponent 8, the default.
        AircraftId::Mig23
        | AircraftId::Tornado
        | AircraftId::B52
        // The F-111F's header scale is 2 as well (BMB-B1, F111-0 review);
        // its per-axis real-size fit is `aircraft_scale::F111_SHAPE_SCALE`.
        | AircraftId::F111
        // The Tu-95's header scale is 2 (BMB-C1, T95-0 review); the Su-34's is
        // exponent 8, the default 1/3 ft a unit (SU34-0 review).
        | AircraftId::Tu95
        | AircraftId::C130
        | AircraftId::Ac130
        | AircraftId::E3
        | AircraftId::Il76
        | AircraftId::E2
        | AircraftId::B747
        | AircraftId::A310 => 2. / 3.,
        _ => 1. / 3.,
    }
}
/// Place the fragment center in the largest extent removed from the intact body.
/// This is a geometric fit, not a recovered original attachment transform.
pub fn attachment(
    id: AircraftId,
    variant: usize,
    mut read: impl FnMut(&str) -> Result<Vec<u8>>,
) -> Result<Vector> {
    let body_suffix = ["A", "C"][variant];
    let piece_suffix = ["B", "D"][variant];
    let intact = Shape::parse(&read(&format!("{}.SH", id.stem()))?)?;
    let body = Shape::parse(&read(&format!("{}_{body_suffix}.SH", id.stem()))?)?;
    let piece = Shape::parse(&read(&format!("{}_{piece_suffix}.SH", id.stem()))?)?;
    let (lo, hi) = bounds(&intact)?;
    let (damaged_lo, damaged_hi) = bounds(&body)?;
    let (piece_lo, piece_hi) = bounds(&piece)?;
    let mut largest = 0.;
    let mut center = [0.; 3];
    for i in 0..3 {
        for (gap, at) in [
            (damaged_lo[i] - lo[i], (lo[i] + damaged_lo[i]) * 0.5),
            (hi[i] - damaged_hi[i], (hi[i] + damaged_hi[i]) * 0.5),
        ] {
            if gap > largest {
                largest = gap;
                center = [0.; 3];
                center[i] = at;
            }
        }
    }
    // The shape axes (right, forward, up) carry the aircraft's per-axis shape
    // scale (M2K-2; all 1 but the Mirage 2000's).
    let axes = tore_formats::aircraft::scale::shape_axis_scale(id);
    let offset: Vector = std::array::from_fn(|i| {
        (center[i] - (piece_lo[i] + piece_hi[i]) * 0.5) * scale(id) * axes[i]
    });
    Ok([offset[0], offset[2], offset[1]])
}
fn bounds(shape: &Shape) -> Result<(Vector, Vector)> {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for p in shape.faces.iter().flat_map(|f| &f.positions) {
        for i in 0..3 {
            lo[i] = lo[i].min(f64::from(p[i]));
            hi[i] = hi[i].max(f64::from(p[i]));
        }
    }
    if !lo.iter().chain(&hi).all(|v| v.is_finite()) {
        return Err(super::invalid("empty debris shape"));
    }
    Ok((lo, hi))
}
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub owner: u32,
    pub variant: usize,
    pub position: Vector,
    pub velocity: Vector,
    pub basis: Basis,
}
impl Piece {
    pub fn new(
        owner: u32,
        variant: usize,
        position: Vector,
        velocity: Vector,
        basis: Basis,
        offset: Vector,
    ) -> Self {
        Self {
            owner,
            variant,
            position: std::array::from_fn(|i| {
                position[i]
                    + basis.right[i] * offset[0]
                    + basis.up[i] * offset[1]
                    + basis.forward[i] * offset[2]
            }),
            velocity,
            basis,
        }
    }
    /// Returns the first swept terrain contact. The caller removes the piece.
    pub fn step(&mut self, ground: &impl Fn(f64, f64) -> f64) -> Option<Vector> {
        let previous = self.position;
        self.velocity[1] -= 32.174 / 120.;
        for i in 0..3 {
            self.position[i] += self.velocity[i] / 120.;
        }
        self.basis = self.basis.rotated([0.8 / 120., 0.5 / 120., 0.2 / 120.]);
        super::live::terrain_hit(previous, self.position, ground).map(|at| {
            let mut p: Vector =
                std::array::from_fn(|i| previous[i] + (self.position[i] - previous[i]) * at);
            p[1] = ground(p[0], p[2]);
            p
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn debris_inherits_full_motion_and_hits_sloping_ground() {
        let mut p = Piece::new(
            7,
            0,
            [0., 100., 0.],
            [80., 10., 300.],
            Basis::new(0., 0., 0.),
            [0., 0., 20.],
        );
        assert_eq!(p.position, [0., 100., 20.]);
        assert_eq!(p.velocity, [80., 10., 300.]);
        let ground = |x: f64, _| x * 0.1;
        assert!(p.step(&ground).is_none());
        assert!((p.position[0] - 80. / 120.).abs() < 1e-9);
        let mut contact = None;
        for _ in 0..1200 {
            if let Some(at) = p.step(&ground) {
                contact = Some(at);
                break;
            }
        }
        let at = contact.expect("debris must fall to terrain");
        assert_eq!(at[1], ground(at[0], at[2]));
        assert!(at[2] > 20.);
    }
    /// GRI-2: the Gripen has no registered A/C body substitution (it keeps its
    /// intact skin with regional cuts), draws at the aircraft scale of one
    /// third of a foot a unit, and its breakup pair is the C body with the D
    /// fragment (roster index 41, odd).
    #[test]
    fn the_gripen_breakup_uses_the_c_and_d_pair_at_the_standard_scale() {
        use super::super::live::DamageSection;
        assert_eq!(variant(AircraftId::Gripen), 1);
        assert_eq!(scale(AircraftId::Gripen), 1. / 3.);
        for section in [
            DamageSection::Nose,
            DamageSection::Cockpit,
            DamageSection::Core,
            DamageSection::LeftWing,
            DamageSection::RightWing,
            DamageSection::Tail,
        ] {
            assert_eq!(damage_variant(AircraftId::Gripen, section as usize), None);
        }
    }

    #[test]
    fn the_f5e_pairs_its_nose_and_tail_bodies_and_leaves_the_rest_to_tears() {
        use super::super::live::DamageSection as S;
        let f5e = |s: S| damage_variant(AircraftId::F5E, s as usize);
        assert_eq!(f5e(S::Nose), Some(0));
        assert_eq!(f5e(S::Cockpit), Some(0));
        assert_eq!(f5e(S::Tail), Some(1));
        assert_eq!(f5e(S::LeftWing), None);
        assert_eq!(f5e(S::RightWing), None);
        assert_eq!(f5e(S::Core), None);
        // Other aircraft keep their own (here no) pairing.
        assert_eq!(damage_variant(AircraftId::M2000, S::Nose as usize), None);
    }

    /// TOR-2: the Tornado draws, hangs stores and breaks up at its shape
    /// header scale (2, so 2/3 ft a unit), like the MiG-23; the other four
    /// batch-5 aircraft keep the default third of a foot.
    #[test]
    fn the_tornado_is_drawn_at_its_header_scale() {
        assert_eq!(scale(AircraftId::Tornado), 2. / 3.);
        assert_eq!(scale(AircraftId::Tornado), scale(AircraftId::Mig23));
        for id in [
            AircraftId::F15E,
            AircraftId::Gripen,
            AircraftId::F5E,
            AircraftId::Mf1,
        ] {
            assert_eq!(scale(id), 1. / 3., "{id:?}");
        }
    }

    /// BMB-A1: the B-52 draws at its header scale (2/3 ft a unit) beside the
    /// Tornado and the transports; the B-2 and F-117 keep the default.
    #[test]
    fn the_b52_is_drawn_at_its_header_scale_and_the_other_bombers_are_not() {
        assert_eq!(scale(AircraftId::B52), 2. / 3.);
        assert_eq!(scale(AircraftId::B52), scale(AircraftId::Tornado));
        assert_eq!(scale(AircraftId::B2), 1. / 3.);
        assert_eq!(scale(AircraftId::F117), 1. / 3.);
    }

    /// BMB-B1: batch B draws at its shape headers: the B-1B 4/3 ft a unit (as
    /// the F-14), the Tu-160 8/3 and the F-111F 2/3.
    #[test]
    fn the_batch_b_bombers_are_drawn_at_their_header_scales() {
        assert_eq!(scale(AircraftId::B1b), 4. / 3.);
        assert_eq!(scale(AircraftId::B1b), scale(AircraftId::F14));
        assert_eq!(scale(AircraftId::Tu160), 8. / 3.);
        assert_eq!(scale(AircraftId::F111), 2. / 3.);
        assert_eq!(scale(AircraftId::F111), scale(AircraftId::Tornado));
    }

    /// BMB-C1: batch C draws at its shape headers: the Tu-26 4/3 ft a unit (as
    /// the F-14 and B-1B), the Tu-95 2/3 (as the B-52) and the Su-34 the
    /// default 1/3 (as the Su-27).
    #[test]
    fn the_batch_c_bombers_are_drawn_at_their_header_scales() {
        assert_eq!(scale(AircraftId::Tu26), 4. / 3.);
        assert_eq!(scale(AircraftId::Tu26), scale(AircraftId::B1b));
        assert_eq!(scale(AircraftId::Tu95), 2. / 3.);
        assert_eq!(scale(AircraftId::Tu95), scale(AircraftId::B52));
        assert_eq!(scale(AircraftId::Su34), 1. / 3.);
        assert_eq!(scale(AircraftId::Su34), scale(AircraftId::Su27));
    }

    /// VAR-1 (2026-12-18): every variant shape header is exponent 8 (measured
    /// on the sixteen records' shapes and their bases), so each draws and
    /// breaks up at the default third of a foot a unit; the F/A-18C shares the
    /// F/A-18D's reviewed damage pair, the desert, forest and snow skins have
    /// none and stay on the fitted tears.
    #[test]
    fn the_variants_are_drawn_at_the_default_scale_and_share_only_the_f18_pair() {
        use super::super::live::DamageSection as S;
        for id in AircraftId::ALL[54..].iter().copied() {
            assert_eq!(scale(id), 1. / 3., "{id:?}");
            assert_eq!(scale(id), scale(id.base()), "{id:?}");
            if id != AircraftId::F18c {
                for s in [S::Nose, S::Cockpit, S::Tail, S::LeftWing] {
                    assert_eq!(damage_variant(id, s as usize), None, "{id:?}");
                }
            }
        }
        for s in [S::Nose, S::Cockpit, S::LeftWing, S::Tail] {
            assert_eq!(
                damage_variant(AircraftId::F18c, s as usize),
                damage_variant(AircraftId::F18, s as usize)
            );
        }
        assert_eq!(variant(AircraftId::F18c), variant(AircraftId::F18));
    }
}

// Exact checkpoints (docs/formats/checkpoint.md).
#[path = "debris_checkpoint.rs"]
mod checkpoint;
