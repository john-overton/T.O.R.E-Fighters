//! Exact F31.SH source endpoints and explicitly fitted X-31 EFM controls.
//! See docs/spec/variety-animation.md. Prototype rates are not VTOL axes.
//!
//! Update (VAR-3b, 2026-12-18): the desert, forest and snow X-31s (`F31E.SH`,
//! `F31F.SH`, `F31V.SH`) are separate models of the same airframe with the same
//! six state words and the same parts at other addresses and a foot or two
//! off the base's hinge points. They drive this rig through their own
//! [`Layout`]: the base's laws and fitted hinges, with each shape's measured
//! seam, spindle and pivot numbers. The retail desert and snow shapes swap
//! two belly closure plates for gear-bay ceilings when the gear word is set;
//! those follow the gear (closed plates up, ceilings down).
use crate::{AppResult, flight::State};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;
use tore_formats::aircraft::AircraftId;
use tore_formats::shape::{Face, Shape};
const WORDS: [usize; 6] = [0x65a0, 0x65a6, 0x65b2, 0x65be, 0x65c4, 0x65ca];
const FLAME: [usize; 4] = [0x48a0, 0x48c7, 0x48ee, 0x4915];
const BRAKE: [usize; 4] = [0x47d0, 0x47e7, 0x4825, 0x483c];
const LEFT: [usize; 6] = [0x409b, 0x40ba, 0x40d9, 0x40f8, 0x4117, 0x4136];
const RIGHT: [usize; 6] = [0x3f84, 0x3fa3, 0x3fc2, 0x3fe1, 0x4000, 0x401f];
const NOSE: [usize; 2] = [0x41ed, 0x420c];
const BRACE: [usize; 2] = [0x4182, 0x41a1];
const MAIN_PANEL: [usize; 4] = [0x3e43, 0x3e5a, 0x3e9e, 0x3eb5];
const NOSE_DOOR: [usize; 2] = [0x3ef9, 0x3f10];
const OUTER_LEFT: [usize; 3] = [0x30f2, 0x31aa, 0x3af8];
const OUTER_RIGHT: [usize; 3] = [0x3856, 0x3789, 0x3b17];
const CANARD: [usize; 4] = [0x42b3, 0x42ca, 0x4258, 0x426f];
const PADDLE: [usize; 6] = [0x4342, 0x4381, 0x4406, 0x442e, 0x44b2, 0x44da];

/// One flap word: its state word, the two morphing faces' (neutral, lowered,
/// vertex order) triples and the shared closure face.
type FlapSide = (usize, [(usize, usize, [usize; 4]); 2], usize);
/// One rudder face's (neutral, negative, positive, negative order, positive order).
type RudderSide = (usize, usize, usize, [usize; 4], [usize; 4]);
/// One shape's addresses and measured hinge numbers (feet, shape units).
pub struct Layout {
    code: usize,
    faces: usize,
    words: [usize; 6],
    flame: &'static [usize],
    brake: &'static [usize],
    left: &'static [usize],
    right: &'static [usize],
    nose: &'static [usize],
    brace: &'static [usize],
    main_panel: &'static [usize],
    nose_door: &'static [usize],
    /// Belly plates the gear word swaps out, and their gear-bay replacements.
    covers: &'static [usize],
    ceilings: &'static [usize],
    outer_left: &'static [usize],
    outer_right: &'static [usize],
    canard: &'static [usize],
    paddle: &'static [usize],
    /// `(word, [(neutral face, down face, order)], closure face)` per side.
    flaps: [FlapSide; 2],
    /// `(neutral, negative, positive, negative order, positive order)`.
    rudder: [RudderSide; 2],
    rudder_roots: [[f32; 3]; 2],
    /// The flap and outer panel leading seam (the y every pinned vertex has).
    seam: f32,
    /// Flap pivot z (x 0, y seam) and outer panel pivot z (x +-20, y seam).
    flap_z: f32,
    /// Main leg hinge (y, z), nose wheel hinge (y, z), door and panel top z.
    leg: [f32; 2],
    nose_pivot: [f32; 2],
    panel_z: f32,
    door_z: f32,
    /// Plume and paddle root y, and the canard spindle (y, z).
    flame_y: f32,
    canard_pivot: [f32; 2],
    /// Reviewed attachment edges: `(faces, [point, point])`.
    edges: &'static [(&'static [usize], [[f32; 3]; 2])],
}
const BASE: Layout = Layout {
    code: 21974,
    faces: 225,
    words: WORDS,
    flame: &FLAME,
    brake: &BRAKE,
    left: &LEFT,
    right: &RIGHT,
    nose: &NOSE,
    brace: &BRACE,
    main_panel: &MAIN_PANEL,
    nose_door: &NOSE_DOOR,
    covers: &[],
    ceilings: &[],
    outer_left: &OUTER_LEFT,
    outer_right: &OUTER_RIGHT,
    canard: &CANARD,
    paddle: &PADDLE,
    flaps: [
        (
            0x65be,
            [
                (0x4773, 0x46f5, [0, 1, 2, 3]),
                (0x4792, 0x4714, [1, 2, 3, 0]),
            ],
            0x4733,
        ),
        (
            0x65c4,
            [
                (0x468c, 0x460e, [0, 1, 2, 3]),
                (0x46ab, 0x462d, [3, 0, 1, 2]),
            ],
            0x464c,
        ),
    ],
    rudder: [
        (0x451b, 0x45b5, 0x4568, [3, 0, 1, 2], [2, 1, 0, 3]),
        (0x4532, 0x45cc, 0x457f, [1, 2, 3, 0], [0, 3, 2, 1]),
    ],
    rudder_roots: [[0., -35., 8.], [0., -39., 19.]],
    seam: -17.,
    flap_z: -5.5,
    leg: [-12., -5.],
    nose_pivot: [33., -5.],
    panel_z: -5.,
    door_z: -5.,
    flame_y: -41.,
    canard_pivot: [54., 1.],
    edges: &[
        (&[0x47d0, 0x47e7], [[6., -12., -2.], [6., -12., 4.]]),
        (&[0x4825, 0x483c], [[-6., -12., -2.], [-6., -12., 4.]]),
        (&[0x3e43, 0x3e5a], [[1., -14., -5.], [1., -1., -5.]]),
        (&[0x3e9e, 0x3eb5], [[0., -14., -5.], [0., -1., -5.]]),
        (&[0x3ef9, 0x3f10], [[-2., 24., -5.], [-2., 36., -5.]]),
    ],
};
/// `F31E.SH` (the desert X-31): the base's parts a foot lower and aft on the
/// wing, a belly closure swap, 193 faces.
const DESERT: Layout = Layout {
    code: 21702,
    faces: 193,
    words: [0x6490, 0x6496, 0x64a2, 0x64ae, 0x64b4, 0x64ba],
    flame: &[0x46cf, 0x46f6, 0x471d, 0x4744],
    brake: &[0x45ff, 0x461e, 0x4654, 0x466b],
    left: &[0x3cd0, 0x3cef, 0x3d0e, 0x3d2d, 0x3d4c, 0x3d6b],
    right: &[0x3bb9, 0x3bd8, 0x3bf7, 0x3c16, 0x3c35, 0x3c54],
    nose: &[0x3e22, 0x3e41],
    brace: &[0x3db7, 0x3dd6],
    main_panel: &[0x3ad3, 0x3aea, 0x3a78, 0x3a8f],
    nose_door: &[0x3b2e, 0x3b45],
    covers: &[0x3ecf, 0x3eee],
    ceilings: &[0x3f7c, 0x3f9b],
    outer_left: &[0x320b, 0x3390],
    outer_right: &[0x36ac, 0x396c],
    canard: &[0x4052, 0x4079, 0x3fe7, 0x400e],
    paddle: &[0x40f1, 0x4130, 0x41b5, 0x41dd, 0x4261, 0x427d],
    flaps: [
        (
            0x64ae,
            [
                (0x459a, 0x4514, [0, 1, 2, 3]),
                (0x45c1, 0x453b, [1, 2, 3, 0]),
            ],
            0x455a,
        ),
        (
            0x64b4,
            [
                (0x44a3, 0x441d, [0, 1, 2, 3]),
                (0x44ca, 0x4444, [3, 0, 1, 2]),
            ],
            0x4463,
        ),
    ],
    rudder: [
        (0x42ca, 0x43a4, 0x4337, [2, 1, 0, 3], [3, 0, 1, 2]),
        (0x42f1, 0x43cb, 0x435e, [0, 3, 2, 1], [1, 2, 3, 0]),
    ],
    rudder_roots: [[0., -37., 11.], [0., -40., 24.]],
    seam: -18.,
    flap_z: -6.5,
    leg: [-13., -5.],
    nose_pivot: [32., -6.],
    panel_z: -6.,
    door_z: -6.,
    flame_y: -42.,
    canard_pivot: [52., 2.],
    edges: &[
        (&[0x45ff, 0x461e], [[6., -12., -3.], [6., -12., 4.]]),
        (&[0x4654, 0x466b], [[-6., -12., -3.], [-6., -12., 4.]]),
        (
            &[0x3ad3, 0x3aea, 0x3a78, 0x3a8f],
            [[0., -15., -6.], [0., -1., -6.]],
        ),
        (&[0x3b2e, 0x3b45], [[-2., 22., -6.], [-2., 34., -6.]]),
    ],
};
/// `F31F.SH` (the forest X-31): the base shifted down a foot on the gear,
/// no belly swap, 197 faces.
const FOREST: Layout = Layout {
    code: 20262,
    faces: 197,
    words: [0x5ef0, 0x5ef6, 0x5f02, 0x5f0e, 0x5f14, 0x5f1a],
    flame: &[0x413e, 0x4165, 0x418c, 0x41b3],
    brake: &[0x406e, 0x408d, 0x40c3, 0x40e2],
    left: &[0x3948, 0x3967, 0x3986, 0x39a5, 0x39c4, 0x39e3],
    right: &[0x3831, 0x3850, 0x386f, 0x388e, 0x38ad, 0x38cc],
    nose: &[0x3a9a, 0x3ab9],
    brace: &[0x3a2f, 0x3a4e],
    main_panel: &[0x374b, 0x3762, 0x36f0, 0x3707],
    nose_door: &[0x37a6, 0x37bd],
    covers: &[],
    ceilings: &[],
    outer_left: &[0x3044, 0x30be, 0x33d8],
    outer_right: &[0x2d68, 0x2e1a, 0x33bd],
    canard: &[0x3b60, 0x3b77, 0x3b05, 0x3b1c],
    paddle: &[0x3bda, 0x3c21, 0x3ca4, 0x3ccc, 0x3d50, 0x3d78],
    flaps: [
        (
            0x5f0e,
            [
                (0x4011, 0x3f93, [0, 1, 2, 3]),
                (0x4030, 0x3fb2, [1, 2, 3, 0]),
            ],
            0x3fd1,
        ),
        (
            0x5f14,
            [
                (0x3f2a, 0x3eac, [0, 1, 2, 3]),
                (0x3f49, 0x3ecb, [3, 0, 1, 2]),
            ],
            0x3eea,
        ),
    ],
    rudder: [
        (0x3db9, 0x3e53, 0x3e06, [2, 1, 0, 3], [0, 3, 2, 1]),
        (0x3dd0, 0x3e6a, 0x3e1d, [0, 3, 2, 1], [2, 1, 0, 3]),
    ],
    rudder_roots: [[0., -35., 10.], [0., -39., 23.]],
    seam: -17.,
    flap_z: -6.5,
    leg: [-12., -6.],
    nose_pivot: [33., -7.],
    panel_z: -7.,
    door_z: -7.,
    flame_y: -41.,
    canard_pivot: [54., 1.],
    edges: &[
        (&[0x406e, 0x408d], [[6., -12., -3.], [6., -12., 4.]]),
        (&[0x40c3, 0x40e2], [[-6., -12., -3.], [-6., -12., 4.]]),
        (
            &[0x374b, 0x3762, 0x36f0, 0x3707],
            [[0., -13., -7.], [0., 0., -7.]],
        ),
        (&[0x37a6, 0x37bd], [[-2., 24., -7.], [-2., 36., -7.]]),
    ],
};
/// `F31V.SH` (the snow X-31): the desert shape's layout with the wing seam a
/// foot further aft, a belly swap, 204 faces.
const SNOW: Layout = Layout {
    code: 21670,
    faces: 204,
    words: [0x6470, 0x6476, 0x6482, 0x648e, 0x6494, 0x649a],
    flame: &[0x46f6, 0x471d, 0x4744, 0x476b],
    brake: &[0x4626, 0x4645, 0x467b, 0x4692],
    left: &[0x3da6, 0x3dc5, 0x3de4, 0x3e03, 0x3e22, 0x3e41],
    right: &[0x3c8f, 0x3cae, 0x3ccd, 0x3cec, 0x3d0b, 0x3d2a],
    nose: &[0x3ef8, 0x3f17],
    brace: &[0x3e8d, 0x3eac],
    main_panel: &[0x3ba9, 0x3bc0, 0x3b4e, 0x3b65],
    nose_door: &[0x3c04, 0x3c1b],
    covers: &[0x3fa5, 0x3fc4],
    ceilings: &[0x4052, 0x4071],
    outer_left: &[0x2ab8, 0x2b0d, 0x31a3, 0x3839],
    outer_right: &[0x331c, 0x33be, 0x381a],
    canard: &[0x4118, 0x412f, 0x40bd, 0x40d4],
    paddle: &[0x4192, 0x41d9, 0x425c, 0x4284, 0x4308, 0x4330],
    flaps: [
        (
            0x648e,
            [
                (0x45c9, 0x454b, [0, 1, 2, 3]),
                (0x45e8, 0x456a, [1, 2, 3, 0]),
            ],
            0x4589,
        ),
        (
            0x6494,
            [
                (0x44e2, 0x4464, [0, 1, 2, 3]),
                (0x4501, 0x4483, [3, 0, 1, 2]),
            ],
            0x44a2,
        ),
    ],
    rudder: [
        (0x4371, 0x440b, 0x43be, [2, 3, 0, 1], [1, 2, 3, 0]),
        (0x4388, 0x4422, 0x43d5, [2, 3, 0, 1], [3, 0, 1, 2]),
    ],
    rudder_roots: [[0., -37., 11.], [0., -40., 24.]],
    seam: -19.,
    flap_z: -6.5,
    leg: [-13., -5.],
    nose_pivot: [31.5, -6.],
    panel_z: -6.,
    door_z: -6.,
    flame_y: -42.,
    canard_pivot: [52., 2.],
    edges: &[
        (&[0x4626, 0x4645], [[6., -12., -3.], [6., -12., 4.]]),
        (&[0x467b, 0x4692], [[-6., -12., -3.], [-6., -12., 4.]]),
        (
            &[0x3ba9, 0x3bc0, 0x3b4e, 0x3b65],
            [[0., -15., -6.], [0., -1., -6.]],
        ),
        (&[0x3c04, 0x3c1b], [[-2., 22., -6.], [-2., 34., -6.]]),
    ],
};
fn layout(id: AircraftId) -> Option<&'static Layout> {
    match id {
        AircraftId::X31 => Some(&BASE),
        AircraftId::F31e => Some(&DESERT),
        AircraftId::F31f => Some(&FOREST),
        AircraftId::F31v => Some(&SNOW),
        _ => None,
    }
}
struct Morph {
    neutral: Vec<[f32; 3]>,
    target: Vec<[f32; 3]>,
    closure: bool,
}
struct SignedMorph {
    neutral: Vec<[f32; 3]>,
    negative: Vec<[f32; 3]>,
    positive: Vec<[f32; 3]>,
}
pub struct Rig {
    layout: &'static Layout,
    flaps: BTreeMap<usize, Morph>,
    rudder: BTreeMap<usize, SignedMorph>,
}
fn face(s: &Shape, a: usize) -> AppResult<&Face> {
    s.faces
        .iter()
        .find(|f| f.address == a)
        .ok_or_else(|| format!("F31.SH lacks reviewed face {a:x}").into())
}
fn edge(s: &Shape, ids: &[usize], points: [[f32; 3]; 2]) -> AppResult<()> {
    for &a in ids {
        if !points
            .iter()
            .all(|p| face(s, a).is_ok_and(|f| f.positions.contains(p)))
        {
            return Err(format!("unreviewed F31.SH root {a:x}").into());
        }
    }
    Ok(())
}
impl Rig {
    pub fn load(bytes: &[u8], neutral: Shape) -> AppResult<(Self, Shape)> {
        Self::load_for(AircraftId::X31, bytes, neutral)
    }
    /// The rig for `id`'s own shape: the X-31 or one of its three skins.
    pub fn load_for(id: AircraftId, bytes: &[u8], mut neutral: Shape) -> AppResult<(Self, Shape)> {
        let l = layout(id).ok_or("unreviewed F31 animation identity")?;
        if tore_formats::module::code(bytes)?.0.len() != l.code
            || neutral.faces.len() != l.faces
            || neutral.state_words != l.words.into_iter().collect()
        {
            return Err("unreviewed F31.SH animation layout".into());
        }
        let original: BTreeSet<_> = neutral.faces.iter().map(|f| f.address).collect();
        let gear: Vec<_> = l
            .left
            .iter()
            .chain(l.right)
            .chain(l.nose)
            .chain(l.brace)
            .chain(l.main_panel)
            .chain(l.nose_door)
            .chain(l.ceilings)
            .copied()
            .collect();
        let covers: BTreeSet<_> = l.covers.iter().copied().collect();
        for (word, ids, removed) in [
            (l.words[0], l.flame, BTreeSet::new()),
            (l.words[1], l.brake, BTreeSet::new()),
            (l.words[2], gear.as_slice(), covers.clone()),
        ] {
            let branch = Shape::with_state(bytes, &[(word, 1)].into())?;
            let active: BTreeSet<_> = branch.faces.iter().map(|f| f.address).collect();
            if original
                .difference(&active)
                .copied()
                .collect::<BTreeSet<_>>()
                != removed
                || active
                    .difference(&original)
                    .copied()
                    .collect::<BTreeSet<_>>()
                    != ids.iter().copied().collect()
            {
                return Err("unreviewed F31.SH device branch".into());
            }
            neutral.faces.extend(
                branch
                    .faces
                    .into_iter()
                    .filter(|f| ids.contains(&f.address)),
            );
        }
        let mut flaps = BTreeMap::new();
        for (word, bindings, closure) in l.flaps {
            let down = Shape::with_state(bytes, &[(word, -1)].into())?;
            let active: BTreeSet<_> = down.faces.iter().map(|f| f.address).collect();
            if original
                .difference(&active)
                .copied()
                .collect::<BTreeSet<_>>()
                != bindings.iter().map(|b| b.0).collect()
                || active
                    .difference(&original)
                    .copied()
                    .collect::<BTreeSet<_>>()
                    != bindings.iter().map(|b| b.1).chain([closure]).collect()
            {
                return Err("unreviewed F31.SH down flap branch".into());
            }
            for (a, target, order) in bindings {
                let base = face(&neutral, a)?;
                let target = face(&down, target)?;
                if base.positions.len() != 4 || target.positions.len() != 4 {
                    return Err("unreviewed F31.SH flap topology".into());
                }
                let target: Vec<_> = order.map(|i| target.positions[i]).into();
                if base.positions.iter().filter(|p| p[1] == l.seam).count() != 2
                    || base
                        .positions
                        .iter()
                        .zip(&target)
                        .any(|(a, b)| a[1] == l.seam && a != b)
                {
                    return Err("unreviewed F31.SH flap leading seams".into());
                }
                flaps.insert(
                    a,
                    Morph {
                        neutral: base.positions.clone(),
                        target,
                        closure: false,
                    },
                );
            }
            let a = &flaps[&bindings[0].0];
            let b = &flaps[&bindings[1].0];
            for (p, q) in a.neutral.iter().zip(&a.target) {
                if let Some(i) = b.neutral.iter().position(|v| v == p)
                    && b.target[i] != *q
                {
                    return Err("unreviewed F31.SH flap twin seam".into());
                }
            }
            let closed = face(&down, closure)?.clone();
            let positions = closed
                .positions
                .iter()
                .map(|p| {
                    a.target
                        .iter()
                        .position(|q| q == p)
                        .map(|i| a.neutral[i])
                        .or_else(|| b.target.iter().position(|q| q == p).map(|i| b.neutral[i]))
                        .ok_or("unreviewed F31.SH flap closure")
                })
                .collect::<Result<Vec<_>, _>>()?;
            flaps.insert(
                closure,
                Morph {
                    neutral: positions,
                    target: closed.positions.clone(),
                    closure: true,
                },
            );
            neutral.faces.push(closed);
        }
        let word = l.words[5];
        let negative = Shape::with_state(bytes, &[(word, -1)].into())?;
        let positive = Shape::with_state(bytes, &[(word, 1)].into())?;
        let mut rudder = BTreeMap::new();
        for (a, n, p, norder, porder) in l.rudder {
            let base = face(&neutral, a)?;
            let n = face(&negative, n)?;
            let p = face(&positive, p)?;
            if base.positions.len() != 4 || n.positions.len() != 4 || p.positions.len() != 4 {
                return Err("unreviewed F31.SH signed rudder topology".into());
            }
            let n: Vec<_> = norder.map(|i| n.positions[i]).into();
            let p: Vec<_> = porder.map(|i| p.positions[i]).into();
            for root in l.rudder_roots {
                let i = base
                    .positions
                    .iter()
                    .position(|p| *p == root)
                    .ok_or("F31.SH rudder root missing")?;
                if n[i] != root || p[i] != root {
                    return Err("unreviewed F31.SH signed rudder root".into());
                }
            }
            rudder.insert(
                a,
                SignedMorph {
                    neutral: base.positions.clone(),
                    negative: n,
                    positive: p,
                },
            );
        }
        for &a in l
            .outer_left
            .iter()
            .chain(l.outer_right)
            .chain(l.canard)
            .chain(l.paddle)
            .chain(l.covers)
        {
            face(&neutral, a)?;
        }
        for (ids, points) in l.edges {
            edge(&neutral, ids, *points)?;
        }
        Ok((
            Self {
                layout: l,
                flaps,
                rudder,
            },
            neutral,
        ))
    }
    /// Whether `address` is one of this shape's plume faces.
    pub fn flame(&self, address: usize) -> bool {
        self.layout.flame.contains(&address)
    }
    pub fn animate(&self, source: &Face, s: &State) -> Option<Face> {
        let l = self.layout;
        let mut f = source.clone();
        let a = f.address;
        if let Some(m) = self.flaps.get(&a) {
            let travel = s.flaps.clamp(0., 1.) as f32;
            if m.closure && travel == 0. {
                return None;
            }
            f.positions = m
                .neutral
                .iter()
                .zip(&m.target)
                .map(|(a, b)| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * travel))
                .collect();
            let side = if f.positions[0][0] < 0. { -1. } else { 1. };
            let source_positions = f.positions.clone();
            turn(
                &mut f,
                [0., l.seam, l.flap_z],
                [1., 0., 0.],
                -0.3 * s.elevator.clamp(-1., 1.) - side * 0.2 * s.aileron.clamp(-1., 1.),
            );
            for (p, q) in source_positions.iter().zip(&mut f.positions) {
                if p[1] == l.seam {
                    *q = *p;
                }
            }
            if travel != 0. || s.elevator != 0. || s.aileron != 0. {
                crate::aircraft_animation::update_normal(source, &mut f);
            }
        } else if let Some(m) = self.rudder.get(&a) {
            let demand = s.rudder.clamp(-1., 1.);
            let target = if demand < 0. {
                &m.negative
            } else {
                &m.positive
            };
            let travel = demand.abs() as f32;
            f.positions = m
                .neutral
                .iter()
                .zip(target)
                .map(|(a, b)| std::array::from_fn(|i| a[i] + (b[i] - a[i]) * travel))
                .collect();
            if travel != 0. {
                crate::aircraft_animation::update_normal(source, &mut f);
            }
        } else if l.outer_left.contains(&a) || l.outer_right.contains(&a) {
            let side = if l.outer_left.contains(&a) { -1. } else { 1. };
            let axis = [side * 11., 0., -0.5];
            turn(
                &mut f,
                [side * 20., l.seam, l.flap_z],
                axis,
                -f64::from(side) * 0.3 * s.elevator.clamp(-1., 1.) - 0.2 * s.aileron.clamp(-1., 1.),
            );
            for (p, q) in source.positions.iter().zip(&mut f.positions) {
                if p[1] == l.seam {
                    *q = *p;
                }
            }
            if s.elevator != 0. || s.aileron != 0. {
                crate::aircraft_animation::update_normal(source, &mut f);
            }
        } else if l.canard.contains(&a) {
            turn(
                &mut f,
                [0., l.canard_pivot[0], l.canard_pivot[1]],
                [1., 0., 0.],
                0.35 * s.elevator.clamp(-1., 1.),
            );
        } else if l.paddle.contains(&a) {
            let root_y = source
                .positions
                .iter()
                .map(|p| p[1])
                .fold(f32::NEG_INFINITY, f32::max);
            let roots: Vec<_> = source
                .positions
                .iter()
                .filter(|p| p[1] == root_y)
                .copied()
                .collect();
            if roots.len() == 2 {
                let pivot = std::array::from_fn(|i| (roots[0][i] + roots[1][i]) * 0.5);
                let mut axis: [f32; 3] = std::array::from_fn(|i| roots[1][i] - roots[0][i]);
                if axis[2] < 0. || (axis[2] == 0. && axis[0] < 0.) {
                    axis = axis.map(|v| -v);
                }
                let length = (axis[0] * axis[0] + axis[2] * axis[2]).sqrt();
                let [pitch, yaw] = vector_angles(s);
                let angle = ((f64::from(axis[0]) * pitch - f64::from(axis[2]) * yaw)
                    / f64::from(length))
                .clamp(-15f64.to_radians(), 15f64.to_radians());
                turn(&mut f, pivot, axis, angle);
            }
        } else if l.brake.contains(&a) {
            let travel = s.brake.clamp(0., 1.);
            if travel == 0. {
                return None;
            }
            let side = if source.positions[0][0] > 0. { 1. } else { -1. };
            turn(
                &mut f,
                [side * 6., -12., 1.],
                [0., 0., 1.],
                -f64::from(side) * 1.05 * (1. - travel),
            );
        } else if l.left.contains(&a) || l.right.contains(&a) {
            let travel = s.gear.clamp(0., 1.);
            if travel == 0. {
                return None;
            }
            let side = if l.left.contains(&a) { -1. } else { 1. };
            turn(
                &mut f,
                [side * 4., l.leg[0], l.leg[1]],
                [1., side * 0.55, 0.],
                130f64.to_radians() * (1. - travel),
            );
        } else if l.nose.contains(&a) {
            let travel = s.gear.clamp(0., 1.);
            if travel == 0. {
                return None;
            }
            let pivot = [0., l.nose_pivot[0], l.nose_pivot[1]];
            turn(
                &mut f,
                pivot,
                [1., 0., 0.],
                130f64.to_radians() * (1. - travel),
            );
            crate::additional_animation::turn(&mut f, pivot, [0., 0., 1.], -s.nosewheel_angle());
        } else if l.brace.contains(&a) {
            let travel = s.gear.clamp(0., 1.);
            if travel == 0. {
                return None;
            }
            brace(source, &mut f, l.nose_pivot, 1. - travel);
        } else if l.main_panel.contains(&a) || l.nose_door.contains(&a) {
            let travel = s.gear.clamp(0., 1.);
            if travel == 0. {
                return None;
            }
            let (pivot, angle) = if l.nose_door.contains(&a) {
                ([-2., 24., l.door_z], -FRAC_PI_2)
            } else {
                // The first pair swings out to the right, the second to the
                // left; both hang from their own top edge.
                let first = l.main_panel[..2].contains(&a);
                (
                    [source.positions[0][0], -14., l.panel_z],
                    if first { -FRAC_PI_2 } else { FRAC_PI_2 },
                )
            };
            turn(&mut f, pivot, [0., 1., 0.], angle * (1. - travel));
        } else if l.covers.contains(&a) {
            // The closed belly plates stand only until the gear moves.
            if s.gear > 0. {
                return None;
            }
        } else if l.ceilings.contains(&a) {
            if s.gear <= 0. {
                return None;
            }
        } else if self.flame(a) {
            let travel = s.exhaust.max(0.) as f32;
            if travel == 0. {
                return None;
            }
            for p in &mut f.positions {
                p[1] = l.flame_y + (p[1] - l.flame_y) * travel;
            }
            let [pitch, yaw] = vector_angles(s);
            turn(&mut f, [0., l.flame_y, 0.], [1., 0., 0.], pitch);
            turn(&mut f, [0., l.flame_y, 0.], [0., 0., 1.], -yaw);
        }
        Some(f)
    }
}
fn vector_angles(s: &State) -> [f64; 2] {
    [1, 2].map(|i| (s.auxiliary_rates[i] / FRAC_PI_2).clamp(-1., 1.) * 15f64.to_radians())
}
/// Closes the nose brace as the wheel folds: its top end stays where the
/// source puts it and its lower end follows the wheel joint, both read from
/// the source face (the upper pair of vertices and the lower pair).
fn brace(source: &Face, result: &mut Face, pivot: [f32; 2], closing: f64) {
    if closing == 0. {
        return;
    }
    let mut by_y: Vec<_> = source.positions.iter().map(|p| [p[1], p[2]]).collect();
    by_y.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let mid = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
    let root = mid(by_y[0], by_y[1]);
    let joint = mid(by_y[by_y.len() - 2], by_y[by_y.len() - 1]);
    let offset = crate::aircraft_animation::rotate(
        [0., joint[0] - pivot[0], joint[1] - pivot[1]],
        [1., 0., 0.],
        130f64.to_radians() * closing,
    );
    let destination = [
        pivot[0] + offset[1] - root[0],
        pivot[1] + offset[2] - root[1],
    ];
    let original = [joint[0] - root[0], joint[1] - root[1]];
    let length = original.iter().map(|v| v * v).sum::<f32>().sqrt();
    let new_length = destination.iter().map(|v| v * v).sum::<f32>().sqrt();
    let axis = original.map(|v| v / length);
    let actual = destination.map(|v| v / new_length);
    for p in &mut result.positions {
        let delta = [p[1] - root[0], p[2] - root[1]];
        let along = (delta[0] * axis[0] + delta[1] * axis[1]) * new_length / length;
        let across = -delta[0] * axis[1] + delta[1] * axis[0];
        p[1] = root[0] + along * actual[0] - across * actual[1];
        p[2] = root[1] + along * actual[1] + across * actual[0];
    }
    crate::aircraft_animation::update_normal(source, result);
}
fn turn(face: &mut Face, pivot: [f32; 3], axis: [f32; 3], angle: f64) {
    crate::additional_animation::turn(face, pivot, axis, angle);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rig() -> Rig {
        Rig {
            layout: &BASE,
            flaps: BTreeMap::new(),
            rudder: BTreeMap::new(),
        }
    }
    fn state() -> State {
        State::new(&tore_world::test_support::profile(), [0., 5000., 0.]).unwrap()
    }
    fn synthetic(a: usize, positions: Vec<[f32; 3]>) -> Face {
        let n = positions.len();
        Face {
            address: a,
            positions,
            colors: vec![22; n],
            fog: Default::default(),
            uv: vec![[0.25, 0.75]; n],
            texture: "SYNTHETIC".into(),
            subtype: 0xed,
            normal: Some([1., 0., 0.]),
        }
    }
    fn distance(a: [f32; 3], b: [f32; 3]) -> f32 {
        a.iter()
            .zip(b)
            .map(|(a, b)| (a - b).powi(2))
            .sum::<f32>()
            .sqrt()
    }
    fn material(a: &Face, b: &Face) {
        assert_eq!(a.uv, b.uv);
        assert_eq!(a.colors, b.colors);
        assert_eq!(a.texture, b.texture);
        assert_eq!(a.subtype, b.subtype);
        assert!(b.positions.iter().flatten().all(|v| v.is_finite()));
    }
    #[test]
    fn omitted_left_upper_is_now_coherent_with_lower_and_roll_is_opposed() {
        let r = rig();
        let mut s = state();
        for v in [-1., 0., 1.] {
            s.aileron = v;
            for (upper, lower, x, sign) in [(0x30f2, 0x3af8, -25., -1.), (0x3856, 0x3b17, 25., 1.)]
            {
                let a = synthetic(
                    upper,
                    vec![
                        [x, -17., -5.75],
                        [x + 2., -17., -6.],
                        [x + 2., -20., -6.],
                        [x, -20., -6.],
                    ],
                );
                let b = synthetic(
                    lower,
                    vec![
                        [x, -17., -6.],
                        [x + 2., -17., -6.],
                        [x + 2., -20., -6.],
                        [x, -20., -6.],
                    ],
                );
                let p = r.animate(&a, &s).unwrap();
                let q = r.animate(&b, &s).unwrap();
                for i in 0..2 {
                    assert_eq!(p.positions[i], a.positions[i]);
                    assert_eq!(q.positions[i], b.positions[i]);
                }
                for i in 2..4 {
                    assert_eq!(p.positions[i], q.positions[i]);
                }
                if v != 0. {
                    assert!((p.positions[2][2] + 6.) * sign * (v as f32) > 0.);
                }
                material(&a, &p);
                material(&b, &q);
            }
        }
    }
    #[test]
    fn source_flap_morph_pins_distinct_fronts_and_shares_closure_during_pitch_roll() {
        let a = 0xf001;
        let b = 0xf002;
        let c = 0xf003;
        let upper = synthetic(
            a,
            vec![
                [-7., -17., -5.],
                [-16., -17., -5.],
                [-16., -20., -6.],
                [-7., -20., -6.],
            ],
        );
        let lower = synthetic(
            b,
            vec![
                [-7., -17., -6.],
                [-16., -17., -6.],
                upper.positions[2],
                upper.positions[3],
            ],
        );
        let target = vec![
            upper.positions[0],
            upper.positions[1],
            [-16., -19., -8.],
            [-7., -19., -8.],
        ];
        let lower_target = vec![lower.positions[0], lower.positions[1], target[2], target[3]];
        let closing = synthetic(c, vec![target[2], lower.positions[1], upper.positions[1]]);
        let r = Rig {
            layout: &BASE,
            flaps: [
                (
                    a,
                    Morph {
                        neutral: upper.positions.clone(),
                        target: target.clone(),
                        closure: false,
                    },
                ),
                (
                    b,
                    Morph {
                        neutral: lower.positions.clone(),
                        target: lower_target,
                        closure: false,
                    },
                ),
                (
                    c,
                    Morph {
                        neutral: vec![upper.positions[2], lower.positions[1], upper.positions[1]],
                        target: closing.positions.clone(),
                        closure: true,
                    },
                ),
            ]
            .into(),
            rudder: BTreeMap::new(),
        };
        let mut s = state();
        for v in [0., 0.25, 0.5, 1.] {
            s.flaps = v;
            for controls in [[0., 0.], [-1., 0.5], [1., -0.5]] {
                s.elevator = controls[0];
                s.aileron = controls[1];
                let p = r.animate(&upper, &s).unwrap();
                let q = r.animate(&lower, &s).unwrap();
                for i in 0..2 {
                    assert_eq!(p.positions[i], upper.positions[i]);
                    assert_eq!(q.positions[i], lower.positions[i]);
                }
                for i in 2..4 {
                    assert_eq!(p.positions[i], q.positions[i]);
                }
                if v == 0. {
                    assert!(r.animate(&closing, &s).is_none());
                } else {
                    let side = r.animate(&closing, &s).unwrap();
                    assert_eq!(side.positions[0], p.positions[2]);
                }
                if v == 1. && controls == [0., 0.] {
                    assert_eq!(p.positions, target);
                }
            }
        }
    }
    #[test]
    fn rudder_signed_endpoints_keep_forward_edge_and_material() {
        let f = synthetic(
            0xf004,
            vec![[0., 2., 1.], [0., 4., 1.], [0., 4., 6.], [0., 2., 6.]],
        );
        let negative = vec![f.positions[0], [-3., 3., 1.], [-2., 3., 6.], f.positions[3]];
        let positive = negative
            .iter()
            .map(|p| [-p[0], p[1], p[2]])
            .collect::<Vec<_>>();
        let r = Rig {
            layout: &BASE,
            flaps: BTreeMap::new(),
            rudder: [(
                f.address,
                SignedMorph {
                    neutral: f.positions.clone(),
                    negative: negative.clone(),
                    positive: positive.clone(),
                },
            )]
            .into(),
        };
        let mut s = state();
        for v in [-1., -0.5, 0., 0.5, 1.] {
            s.rudder = v;
            let g = r.animate(&f, &s).unwrap();
            assert_eq!(g.positions[0], f.positions[0]);
            assert_eq!(g.positions[3], f.positions[3]);
            if v == -1. {
                assert_eq!(g.positions, negative);
            }
            if v == 1. {
                assert_eq!(g.positions, positive);
            }
            if v == 0. {
                assert_eq!(g.positions, f.positions);
            }
            material(&f, &g);
        }
    }
    #[test]
    fn whole_wheels_hold_root_and_rigidity_for_401_positions() {
        let r = rig();
        let mut s = state();
        for (a, pivot, x) in [
            (LEFT[0], [-4., -12., -5.], -8.),
            (RIGHT[0], [4., -12., -5.], 8.),
            (NOSE[0], [0., 33., -5.], 0.),
        ] {
            let f = synthetic(
                a,
                vec![
                    pivot,
                    [x, pivot[1] - 1., pivot[2] - 3.],
                    [x, pivot[1] - 1., pivot[2] - 7.],
                    [x, pivot[1] + 2., pivot[2] - 7.],
                ],
            );
            for i in 1..=401 {
                s.gear = f64::from(i) / 401.;
                let g = r.animate(&f, &s).unwrap();
                assert_eq!(g.positions[0], pivot);
                for j in 0..4 {
                    for k in j + 1..4 {
                        assert!(
                            (distance(f.positions[j], f.positions[k])
                                - distance(g.positions[j], g.positions[k]))
                            .abs()
                                < 1e-4
                        );
                    }
                }
                if i == 401 {
                    assert_eq!(g.positions, f.positions);
                }
                material(&f, &g);
            }
        }
    }
    #[test]
    fn nose_brace_keeps_painted_top_center_and_tracks_actual_wheel_joint_without_flip() {
        let r = rig();
        let mut s = state();
        let f = synthetic(
            BRACE[0],
            vec![
                [0., 23.75, -4.5],
                [0., 32.75, -9.25],
                [0., 32.25, -9.75],
                [0., 23.25, -5.5],
            ],
        );
        let wheel = synthetic(
            NOSE[0],
            vec![
                [0., 32.5, -9.5],
                [0., 33., -5.],
                [0., 35., -5.],
                [0., 35., -12.],
            ],
        );
        let area = |f: &Face| {
            f.positions
                .iter()
                .zip(f.positions.iter().cycle().skip(1))
                .take(f.positions.len())
                .map(|(a, b)| a[1] * b[2] - b[1] * a[2])
                .sum::<f32>()
        };
        let original = area(&f);
        for i in 1..=401 {
            s.gear = f64::from(i) / 401.;
            let g = r.animate(&f, &s).unwrap();
            let w = r.animate(&wheel, &s).unwrap();
            let midpoint = |a: [f32; 3], b: [f32; 3]| std::array::from_fn(|k| (a[k] + b[k]) * 0.5);
            assert!(distance(midpoint(g.positions[0], g.positions[3]), [0., 23.5, -5.]) < 1e-4);
            assert!(distance(midpoint(g.positions[1], g.positions[2]), w.positions[0]) < 1e-4);
            assert!(area(&g) * original > 0.);
            assert!(area(&g).abs() >= original.abs() - 1e-3);
            material(&f, &g);
        }
    }
    #[test]
    fn prototype_paddles_use_real_rate_fields_without_vtol_axes_or_burner() {
        let r = rig();
        let mut s = state();
        s.exhaust = 0.;
        let f = synthetic(
            PADDLE[4],
            vec![
                [-1., -41., 5.],
                [2., -41., 5.],
                [2., -45., 5.],
                [-1., -45., 5.],
            ],
        );
        s.lift_controls.vector_pitch_actual = 1.;
        assert_eq!(r.animate(&f, &s).unwrap().positions, f.positions);
        for v in [-1., -0.5, 0., 0.5, 1.] {
            s.auxiliary_rates[1] = v * FRAC_PI_2;
            let g = r.animate(&f, &s).unwrap();
            assert_eq!(g.positions[0], f.positions[0]);
            assert_eq!(g.positions[1], f.positions[1]);
            if v != 0. {
                assert!((g.positions[2][2] - 5.) * (v as f32) < 0.);
            }
            material(&f, &g);
        }
    }
    #[test]
    fn separate_panel_upper_edges_stay_fixed_and_hidden_devices_stay_hidden_at_zero() {
        let r = rig();
        let mut s = state();
        let f = synthetic(
            MAIN_PANEL[0],
            vec![
                [1., -9., -5.],
                [1., -3., -5.],
                [1., -3., -9.],
                [1., -9., -9.],
            ],
        );
        for v in [0.000001, 0.25, 0.5, 1.] {
            s.gear = v;
            let g = r.animate(&f, &s).unwrap();
            assert_eq!(g.positions[0], f.positions[0]);
            assert_eq!(g.positions[1], f.positions[1]);
            material(&f, &g);
        }
        s.gear = 0.;
        s.brake = 0.;
        s.exhaust = 0.;
        for a in LEFT
            .into_iter()
            .chain(RIGHT)
            .chain(NOSE)
            .chain(BRACE)
            .chain(MAIN_PANEL)
            .chain(NOSE_DOOR)
            .chain(BRAKE)
            .chain(FLAME)
        {
            assert!(r.animate(&synthetic(a, f.positions.clone()), &s).is_none());
        }
    }
    #[test]
    fn unrelated_body_and_outer_panels_remain_static_under_flap_only() {
        let r = rig();
        let mut s = state();
        s.flaps = 1.;
        let f = synthetic(0xf006, vec![[2., 3., 4.], [5., 3., 4.], [5., 7., 4.]]);
        assert_eq!(r.animate(&f, &s).unwrap().positions, f.positions);
        let g = synthetic(OUTER_LEFT[0], f.positions);
        assert_eq!(r.animate(&g, &s).unwrap().positions, g.positions);
    }
    #[test]
    fn combined_prototype_grid_keeps_paddle_roots_and_full_plume_rigid() {
        let r = rig();
        let paddle = synthetic(
            PADDLE[0],
            vec![
                [5., -41., -1.],
                [6., -41., 1.],
                [6., -45., 1.],
                [5., -45., -1.],
            ],
        );
        // Invented plume dimensions, with a vertex at the common root.
        let plume = synthetic(
            FLAME[0],
            vec![
                [0., -41., 0.],
                [2., -41., 0.],
                [0., -64., 0.],
                [-2., -41., 0.],
            ],
        );
        let mut s = state();
        s.exhaust = 1.;
        for pitch in [-1., -0.5, 0., 0.5, 1.] {
            for yaw in [-1., -0.5, 0., 0.5, 1.] {
                s.auxiliary_rates[1] = pitch * FRAC_PI_2;
                s.auxiliary_rates[2] = yaw * FRAC_PI_2;
                let a = r.animate(&paddle, &s).unwrap();
                let b = r.animate(&plume, &s).unwrap();
                assert!(distance(a.positions[0], paddle.positions[0]) < 1e-4);
                assert!(distance(a.positions[1], paddle.positions[1]) < 1e-4);
                assert!(distance(b.positions[0], plume.positions[0]) < 1e-4);
                for (source, pose) in [(&paddle, &a), (&plume, &b)] {
                    for i in 0..source.positions.len() {
                        for j in i + 1..source.positions.len() {
                            assert!(
                                (distance(source.positions[i], source.positions[j])
                                    - distance(pose.positions[i], pose.positions[j]))
                                .abs()
                                    < 1e-4
                            );
                        }
                    }
                    material(source, pose);
                }
            }
        }
    }
    /// VAR-3b (2026-12-18): every layout names the same parts as the base's
    /// (four plume and brake faces, six faces a main wheel, two a nose wheel
    /// and brace, four panels, two door faces, four canard faces, six paddle
    /// faces), with no address used twice.
    #[test]
    fn every_layout_names_the_same_parts_once() {
        for (id, l) in [
            (AircraftId::X31, &BASE),
            (AircraftId::F31e, &DESERT),
            (AircraftId::F31f, &FOREST),
            (AircraftId::F31v, &SNOW),
        ] {
            assert_eq!(layout(id).unwrap().code, l.code, "{id:?}");
            let counts = [
                (l.flame.len(), 4),
                (l.brake.len(), 4),
                (l.left.len(), 6),
                (l.right.len(), 6),
                (l.nose.len(), 2),
                (l.brace.len(), 2),
                (l.main_panel.len(), 4),
                (l.nose_door.len(), 2),
                (l.canard.len(), 4),
                (l.paddle.len(), 6),
                (l.ceilings.len(), l.covers.len()),
            ];
            for (got, want) in counts {
                assert_eq!(got, want, "{id:?}");
            }
            let mut all: Vec<usize> = [
                l.flame,
                l.brake,
                l.left,
                l.right,
                l.nose,
                l.brace,
                l.main_panel,
                l.nose_door,
                l.covers,
                l.ceilings,
                l.outer_left,
                l.outer_right,
                l.canard,
                l.paddle,
            ]
            .concat();
            for (_, pairs, closure) in l.flaps {
                all.extend(pairs.iter().map(|p| p.0));
                all.push(closure);
            }
            all.extend(l.rudder.iter().map(|r| r.0));
            let total = all.len();
            all.sort_unstable();
            all.dedup();
            assert_eq!(all.len(), total, "{id:?} repeats an address");
            assert!(l.rudder_roots.iter().all(|r| r[0] == 0.));
        }
        assert!(layout(AircraftId::F5E).is_none());
    }
    #[test]
    fn belly_plates_stand_only_while_the_gear_is_up_and_bay_ceilings_only_while_it_is_down() {
        for l in [&DESERT, &SNOW] {
            let r = Rig {
                layout: l,
                flaps: BTreeMap::new(),
                rudder: BTreeMap::new(),
            };
            let mut s = state();
            let plate = synthetic(
                l.covers[0],
                vec![[-5., -16., -7.], [5., -16., -7.], [5., -2., -7.]],
            );
            let ceiling = synthetic(l.ceilings[0], plate.positions.clone());
            for gear in [0., 0.000001, 0.5, 1.] {
                s.gear = gear;
                let plate_up = r.animate(&plate, &s).is_some();
                let ceiling_up = r.animate(&ceiling, &s).is_some();
                assert_eq!(plate_up, gear == 0.);
                assert_eq!(ceiling_up, gear > 0.);
            }
        }
        // The forest shape swaps nothing.
        assert!(FOREST.covers.is_empty() && FOREST.ceilings.is_empty());
    }
    #[test]
    fn skin_main_panels_hang_from_their_top_edge_and_swing_opposite_ways() {
        for l in [&DESERT, &FOREST, &SNOW] {
            let r = Rig {
                layout: l,
                flaps: BTreeMap::new(),
                rudder: BTreeMap::new(),
            };
            let mut s = state();
            let top = l.panel_z;
            let panel = |a| {
                synthetic(
                    a,
                    vec![
                        [0., -14., top - 5.],
                        [0., -1., top - 5.],
                        [0., -1., top],
                        [0., -14., top],
                    ],
                )
            };
            s.gear = 0.5;
            let first = r.animate(&panel(l.main_panel[0]), &s).unwrap();
            let second = r.animate(&panel(l.main_panel[2]), &s).unwrap();
            // The top edge is the hinge: it stays; the lower edge swings out
            // to opposite sides.
            for f in [&first, &second] {
                assert_eq!(f.positions[2], [0., -1., top]);
                assert_eq!(f.positions[3], [0., -14., top]);
            }
            assert!(first.positions[0][0] > 0.);
            assert!(second.positions[0][0] < 0.);
            s.gear = 1.;
            assert_eq!(
                r.animate(&panel(l.main_panel[0]), &s).unwrap().positions,
                panel(0).positions
            );
        }
    }
    #[test]
    fn skin_flaps_and_outer_panels_pin_their_own_seam() {
        for l in [&DESERT, &FOREST, &SNOW] {
            let r = Rig {
                layout: l,
                flaps: BTreeMap::new(),
                rudder: BTreeMap::new(),
            };
            let mut s = state();
            s.elevator = 1.;
            s.aileron = 0.5;
            let z = l.flap_z;
            let panel = synthetic(
                l.outer_right[0],
                vec![
                    [20., l.seam, z],
                    [31., l.seam, z - 1.],
                    [31., l.seam - 4., z - 1.],
                    [20., l.seam - 4., z - 1.],
                ],
            );
            let moved = r.animate(&panel, &s).unwrap();
            assert_eq!(moved.positions[0], panel.positions[0]);
            assert_eq!(moved.positions[1], panel.positions[1]);
            assert_ne!(moved.positions[2], panel.positions[2]);
        }
    }
}
