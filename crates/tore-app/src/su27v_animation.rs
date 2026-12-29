//! SU27V.SH (the Su-27 snow skin) own rig: the Su-27 rig's laws on the sibling
//! shape's own addresses and coordinates (VAR-3c, 2026-12-18). The sibling is the
//! same airframe modelled five units further forward (y) and one higher on the
//! wing, with the Su-27's seven words in six: the slat word follows the flap
//! words and there is no spare word.
use crate::{
    AppResult, additional_animation::turn, aircraft_animation::update_normal, flight::State,
};
use std::{collections::BTreeSet, f64::consts::FRAC_PI_2};
use tore_formats::shape::{Face, Shape};
const WORDS: [usize; 6] = [0x41d0, 0x41d6, 0x41dc, 0x41e8, 0x41ee, 0x41f4];
const TAIL_L: [usize; 2] = [0x1737, 0x1771];
const TAIL_R: [usize; 2] = [0x1945, 0x19db];
const FIN_L: [usize; 2] = [0x18ac, 0x18e5];
const FIN_R: [usize; 2] = [0x1b02, 0x1b16];
const FLAPS_L: [usize; 2] = [0x2e14, 0x2e27];
const FLAPS_R: [usize; 2] = [0x2d45, 0x2d58];
const BRACE: [usize; 2] = [0x2bbe, 0x2bd9];
pub struct Rig;
const FLAME: [usize; 16] = [
    0x2f6b, 0x2f86, 0x2fa1, 0x2fbc, 0x2fd7, 0x2ff2, 0x300d, 0x3028, 0x3043, 0x305e, 0x3079, 0x3094,
    0x30af, 0x30ca, 0x30e5, 0x3100,
];
const BRAKE: [usize; 2] = [0x2eae, 0x2ec1];
const GEAR: [usize; 8] = [
    0x2b06, 0x2b21, 0x2bbe, 0x2bd9, 0x2c21, 0x2c3c, 0x2b69, 0x2b84,
];
const SLATS: [usize; 4] = [0x2cbb, 0x2cce, 0x2c76, 0x2c89];
fn one(shape: &Shape, address: usize) -> AppResult<&Face> {
    let mut found = shape.faces.iter().filter(|f| f.address == address);
    let result = found
        .next()
        .ok_or_else(|| format!("SU27V.SH missing face{address:x}"))?;
    if found.next().is_some() {
        return Err(format!("SU27V.SH duplicate reviewed face{address:x}").into());
    }
    Ok(result)
}
fn roots(shape: &Shape, addresses: &[usize], points: &[[f32; 3]]) -> AppResult<()> {
    for &address in addresses {
        if !points
            .iter()
            .all(|p| one(shape, address).is_ok_and(|f| f.positions.contains(p)))
        {
            return Err(format!("unreviewed SU27V.SH root{address:x}").into());
        }
    }
    Ok(())
}
fn branch(
    bytes: &[u8],
    neutral: &BTreeSet<usize>,
    word: usize,
    value: i32,
    added: &[usize],
    removed: &[usize],
) -> AppResult<Shape> {
    let pose = Shape::with_state(bytes, &[(word, value)].into())?;
    let active: BTreeSet<_> = pose.faces.iter().map(|f| f.address).collect();
    if active.difference(neutral).copied().collect::<BTreeSet<_>>()
        != added.iter().copied().collect()
        || neutral
            .difference(&active)
            .copied()
            .collect::<BTreeSet<_>>()
            != removed.iter().copied().collect()
    {
        return Err(format!("unreviewed SU27V.SH branch{word:x}={value}").into());
    }
    Ok(pose)
}
fn fin_distance(p: [f32; 3]) -> f32 {
    p[1] + 38. + 0.25 * (p[2] + 5.)
}
fn fin_hinge(left: bool) -> ([f32; 3], [f32; 3]) {
    // Where `fin_distance` is zero on the fin's bottom edge (-21,-50,-5) to
    // (-20,-14,0) and on its top edge (-21,-53,37) to (-21,-46,42), the
    // Su-27's construction shifted five units forward.
    let lower = [
        if left { -21. } else { 22. } + 12. / 37.25,
        -50. + 36. * 12. / 37.25,
        -5. + 5. * 12. / 37.25,
    ];
    let upper = [
        if left { -21. } else { 22. },
        -53. + 7. * 4.5 / 8.25,
        37. + 5. * 4.5 / 8.25,
    ];
    (lower, std::array::from_fn(|i| upper[i] - lower[i]))
}
fn trail(p: [f32; 3], left: bool) -> bool {
    p[1] < -5. - (p[0].abs() - 21.) * 16. / if left { 57. } else { 58. } - 1e-4
}
/// A slat's drooped vertex (z -5) folds back to its wing-surface partner at
/// z 0: the inboard root corner (23, 33) right and (-22, 33) left, or three
/// units aft along the tip chord.
fn slat_upper(p: [f32; 3]) -> [f32; 3] {
    if p[0].abs() < 30. {
        [if p[0] > 0. { 23. } else { -22. }, 33., 0.]
    } else {
        [p[0], p[1] - 3., 0.]
    }
}
impl Rig {
    pub fn load(bytes: &[u8], mut shape: Shape) -> AppResult<(Self, Shape)> {
        if tore_formats::module::code(bytes)?.0.len() != 12800
            || shape.faces.len() != 146
            || shape.state_words != WORDS.into_iter().collect()
        {
            return Err("unreviewed SU27V.SH layout".into());
        }
        roots(&shape, &TAIL_L, &[[-21., -21., -6.], [-21., -51., -6.]])?;
        roots(&shape, &TAIL_R, &[[21., -21., -6.], [21., -51., -6.]])?;
        roots(
            &shape,
            &FIN_L,
            &[
                [-21., -50., -5.],
                [-21., -53., 37.],
                [-21., -46., 42.],
                [-20., -14., 0.],
            ],
        )?;
        roots(
            &shape,
            &FIN_R,
            &[
                [22., -50., -5.],
                [22., -53., 37.],
                [22., -46., 42.],
                [23., -14., 0.],
            ],
        )?;
        let original: BTreeSet<_> = shape.faces.iter().map(|f| f.address).collect();
        for (word, ids, down, up) in [
            (0x41e8, FLAPS_L, [0x2dcf, 0x2de2], [0x2e59, 0x2e6c]),
            (0x41ee, FLAPS_R, [0x2d00, 0x2d13], [0x2d8a, 0x2d9d]),
        ] {
            for (value, added, z) in [(-1, down, -4.), (1, up, 4.)] {
                let pose = branch(bytes, &original, word, value, &added, &ids)?;
                for a in ids {
                    let base = one(&shape, a)?;
                    if base.positions.len() != 4 {
                        return Err("unreviewed SU27V.SH flap topology".into());
                    }
                    let expected: Vec<_> = base
                        .positions
                        .iter()
                        .map(|p| {
                            if trail(*p, word == 0x41e8) {
                                [p[0], p[1], z]
                            } else {
                                *p
                            }
                        })
                        .collect();
                    if !added.iter().any(|b| {
                        one(&pose, *b).is_ok_and(|f| {
                            // The right flap's drooped inboard corner sits one
                            // unit outboard (x 24) of its neutral one (x 23) in
                            // the source; the rig moves z only.
                            f.positions.len() == 4
                                && expected.iter().all(|p| {
                                    f.positions.iter().any(|q| {
                                        q[1] == p[1] && q[2] == p[2] && (q[0] - p[0]).abs() <= 1.
                                    })
                                })
                        })
                    }) {
                        return Err("unreviewed SU27V.SH signed flap endpoints".into());
                    }
                }
            }
        }
        for (word, ids) in [
            (0x41d0, &FLAME[..]),
            (0x41d6, &BRAKE[..]),
            (0x41dc, &GEAR[..]),
            (0x41f4, &SLATS[..]),
        ] {
            let pose = branch(bytes, &original, word, 1, ids, &[])?;
            shape
                .faces
                .extend(pose.faces.into_iter().filter(|f| ids.contains(&f.address)));
        }
        branch(bytes, &original, 0x41dc, -1, &BRACE, &[])?;
        roots(&shape, &[0x2b06, 0x2b21], &[[24., 0., 0.], [24., -8., 0.]])?;
        roots(
            &shape,
            &[0x2b69, 0x2b84],
            &[[-23., 0., 0.], [-23., -8., 0.]],
        )?;
        roots(&shape, &BRACE, &[[-1., 79., -3.], [-1., 79., -6.]])?;
        let mut faces = Vec::new();
        for f in shape.faces {
            if FIN_L.contains(&f.address) || FIN_R.contains(&f.address) {
                let (pivot, axis) = fin_hinge(FIN_L.contains(&f.address));
                faces.extend(crate::aircraft_animation::split_surface(
                    &f,
                    pivot,
                    axis.map(f64::from),
                    0.,
                    fin_distance,
                ));
            } else {
                faces.push(f);
            }
        }
        shape.faces = faces;
        Ok((Self, shape))
    }
    pub fn animate(&self, source: &Face, state: &State) -> Option<Face> {
        let a = source.address;
        let mut result = source.clone();
        if TAIL_L.contains(&a) || TAIL_R.contains(&a) {
            // All-moving stabilator: the whole flat quad per side, both windings,
            // turns as one rigid panel about the lateral spindle through its root
            // chord midpoint [±21,-36,-6]. The old rig turned only the vertices
            // past |x|=21 and held the root edge, so part of the panel stayed
            // while the rest turned; the fold check (rule 10) turns the whole
            // panel instead. The plate lies at a constant Z=-6, so it has no
            // anhedral to tilt the spindle by. No root corner is pinned, so a
            // small root gap to the tail boom is accepted, as on the MiG-25,
            // MiG-31 and MiG-29. The fitted pitch term keeps its -0.30 sign; the
            // fitted differential roll raises the right trailing edge and lowers
            // the left for a positive aileron, the flaperon sense, so the same
            // angle moves the two panels oppositely. The two terms are summed
            // and clamped to the pitch plus roll maximum.
            let side = if TAIL_L.contains(&a) { -1. } else { 1. };
            let angle = (-0.30 * state.elevator.clamp(-1., 1.)
                - f64::from(side) * 0.10 * state.aileron.clamp(-1., 1.))
            .clamp(-0.40, 0.40);
            turn(&mut result, [side * 21., -36., -6.], [1., 0., 0.], angle);
            update_normal(source, &mut result);
        } else if FIN_L.contains(&a) || FIN_R.contains(&a) {
            if source.positions.iter().all(|p| fin_distance(*p) <= 1e-4) {
                let (pivot, axis) = fin_hinge(FIN_L.contains(&a));
                turn(&mut result, pivot, axis, 0.35 * state.rudder.clamp(-1., 1.));
                for (p, old) in result.positions.iter_mut().zip(&source.positions) {
                    if fin_distance(*old).abs() < 1e-4 {
                        *p = *old;
                    }
                }
                update_normal(source, &mut result);
            }
        } else if FLAPS_L.contains(&a) || FLAPS_R.contains(&a) {
            let left = FLAPS_L.contains(&a);
            let side = if left { -1. } else { 1. };
            for p in &mut result.positions {
                if trail(*p, left) {
                    p[2] = -4. * state.flaps.clamp(0., 1.) as f32
                        + 4. * side * state.aileron.clamp(-1., 1.) as f32;
                }
            }
            update_normal(source, &mut result);
        } else if SLATS.contains(&a) {
            if state.flaps <= 0. {
                return None;
            }
            let t = state.flaps.clamp(0., 1.) as f32;
            for (p, old) in result.positions.iter_mut().zip(&source.positions) {
                if old[2] == -5. {
                    let q = slat_upper(*old);
                    *p = std::array::from_fn(|i| q[i] + (old[i] - q[i]) * t);
                }
            }
            update_normal(source, &mut result);
        } else if GEAR.contains(&a) {
            if state.gear <= 0. {
                return None;
            }
            gear_positions(
                &mut result,
                state.gear,
                if BRACE.contains(&a) {
                    0.
                } else {
                    state.nosewheel_angle()
                },
            );
            update_normal(source, &mut result);
        } else if BRAKE.contains(&a) {
            if state.brake <= 0. {
                return None;
            }
            turn(
                &mut result,
                [0., 45., 12.],
                [1., 0., 0.],
                (14f64 / 21.).atan() * (1. - state.brake.clamp(0., 1.)),
            );
        } else if FLAME.contains(&a) {
            if state.exhaust <= 0. {
                return None;
            }
            for p in &mut result.positions {
                p[1] = -55. + (p[1] + 55.) * state.exhaust.clamp(0., 1.) as f32;
            }
            update_normal(source, &mut result);
        }
        Some(result)
    }
}
fn gear_positions(face: &mut Face, gear: f64, steering: f64) {
    let a = face.address;
    let angle = -FRAC_PI_2 * (1. - gear.clamp(0., 1.));
    if [0x2b06, 0x2b21, 0x2b69, 0x2b84].contains(&a) {
        let side = if a < 0x2b69 { 1. } else { -1. };
        turn(face, [side * 23., -4., 0.], [1., 0., 0.], angle);
    } else if BRACE.contains(&a) {
        let old = face.positions.clone();
        turn(face, [0., 65., -3.], [1., 0., 0.], angle);
        for (p, q) in face.positions.iter_mut().zip(old) {
            if q[1] == 79. {
                *p = q;
            }
        }
    } else {
        turn(face, [0., 65., -3.], [0., 0., 1.], -steering);
        turn(face, [0., 65., -3.], [1., 0., 0.], angle);
    }
}
pub(crate) fn flame(a: usize) -> bool {
    FLAME.contains(&a)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        State::new(&tore_world::test_support::profile(), [0.; 3]).unwrap()
    }
    fn face(address: usize, positions: Vec<[f32; 3]>) -> Face {
        Face {
            address,
            colors: vec![17; positions.len()],
            uv: vec![[0.1, 0.9]; positions.len()],
            positions,
            texture: "SYNTHETIC".into(),
            normal: Some([0., 1., 0.]),
            fog: tore_formats::shape::FogMode::Enabled,
            subtype: 0x61,
        }
    }
    #[test]
    fn tail_turns_whole_about_its_root_chord_midpoint() {
        let mut s = state();
        let source = face(
            0x1945,
            vec![
                [21., -51., -6.],
                [45., -54., -6.],
                [50., -46., -6.],
                [21., -21., -6.],
            ],
        );
        s.elevator = 1.;
        let out = Rig.animate(&source, &s).unwrap();
        let mid = |f: &Face| (f.positions[0][1] + f.positions[3][1]) * 0.5;
        assert!((mid(&out) - -36.).abs() < 1e-4);
        assert!((out.positions[1][2] - -6.).abs() > 0.1, "tip turned");
        for i in 0..4 {
            for j in i + 1..4 {
                let d = |f: &Face| {
                    (0..3)
                        .map(|k| (f.positions[i][k] - f.positions[j][k]).powi(2))
                        .sum::<f32>()
                };
                assert!((d(&source) - d(&out)).abs() < 1e-2, "rigid");
            }
        }
    }
    #[test]
    fn flap_trailing_edge_follows_the_flap_and_aileron_levers() {
        let mut s = state();
        let source = face(
            0x2e14,
            vec![
                [-78., -21., 0.],
                [-78., -26., 0.],
                [-22., -14., 0.],
                [-21., -5., 0.],
            ],
        );
        s.flaps = 1.;
        let out = Rig.animate(&source, &s).unwrap();
        assert_eq!(out.positions[0], source.positions[0]);
        assert_eq!(out.positions[3], source.positions[3]);
        assert_eq!(out.positions[1][2], -4.);
        assert_eq!(out.positions[2][2], -4.);
    }
    #[test]
    fn fin_hinge_lies_on_the_fin_distance_plane() {
        for left in [true, false] {
            let (lower, axis) = fin_hinge(left);
            let upper: [f32; 3] = std::array::from_fn(|i| lower[i] + axis[i]);
            assert!(fin_distance(lower).abs() < 0.05, "{lower:?}");
            assert!(fin_distance(upper).abs() < 0.05, "{upper:?}");
        }
    }
    #[test]
    fn slats_fold_back_to_their_wing_partners() {
        assert_eq!(slat_upper([24., 37., -5.]), [23., 33., 0.]);
        assert_eq!(slat_upper([-22., 37., -5.]), [-22., 33., 0.]);
        assert_eq!(slat_upper([79., -6., -5.]), [79., -9., 0.]);
        assert_eq!(slat_upper([-78., -6., -5.]), [-78., -9., 0.]);
    }
}
