//! SU35B.SH (the Su-35 forest skin) own rig: the Su-35's control laws on the
//! sibling shape's own faces and addresses (VAR-3c, 2026-12-18). The shape is
//! the same airframe re-built by hand, so the control words keep their order
//! (plume, airbrake, gear, left flaps, right flaps) at other addresses, the
//! right wing and flap are separate faces (the Su-35 shares one pentagon
//! between the right flap and aileron) and the right aileron tip sits at
//! x = 70 where the left one is at -71. The shared laws, helpers and flap
//! morph come from [`crate::su35_animation`].
use crate::{
    AppResult,
    additional_animation::turn,
    aircraft_animation::update_normal,
    flight::State,
    su35_animation::{
        Morph, aileron_angle, brake_turn, branch_in, canard_angle, flame_scale, one_in, roots_in,
        tail_angle,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::FRAC_PI_2,
};
use tore_formats::shape::{Face, Shape};
const NAME: &str = "SU35B.SH";
const WORDS: [usize; 5] = [0x7af0, 0x7af6, 0x7afc, 0x7b08, 0x7b0e];
const TAIL_L: [usize; 2] = [0x43d9, 0x4425];
const TAIL_R: [usize; 2] = [0x2765, 0x27e3];
const CANARD_L: [usize; 2] = [0x4377, 0x438e];
const CANARD_R: [usize; 2] = [0x26fd, 0x2710];
const FIN: [usize; 4] = [0x234f, 0x3fb4, 0x23e9, 0x2852];
const ROLL_L: [usize; 4] = [0x4236, 0x4259, 0x429d, 0x43b7];
const ROLL_R: [usize; 4] = [0x25f5, 0x263a, 0x2677, 0x2697];
const CAPS: [usize; 2] = [0x58b9, 0x57c2];
const BRACE: [usize; 2] = [0x5662, 0x5679];
const NOSE: [usize; 4] = [0x56d5, 0x56f4, 0x5713, 0x5732];
/// The first left-gear address: right gear faces sit below it.
const LEFT_GEAR: usize = 0x552b;
const FLAME: [usize; 8] = [
    0x5a53, 0x5a7a, 0x5aa1, 0x5ac8, 0x5aef, 0x5b16, 0x5b3d, 0x5b64,
];
const BRAKE: [usize; 2] = [0x59ae, 0x59d5];
const GEAR: [usize; 18] = [
    0x5414, 0x5433, 0x5452, 0x5471, 0x5490, 0x54af, 0x5662, 0x5679, 0x56d5, 0x56f4, 0x5713, 0x5732,
    0x552b, 0x554a, 0x5569, 0x5588, 0x55a7, 0x55c6,
];
pub struct Rig {
    flaps: BTreeMap<usize, Morph>,
}
fn one(shape: &Shape, address: usize) -> AppResult<&Face> {
    one_in(NAME, shape, address)
}
fn roots(shape: &Shape, addresses: &[usize], points: &[[f32; 3]]) -> AppResult<()> {
    roots_in(NAME, shape, addresses, points)
}
fn branch(
    bytes: &[u8],
    neutral: &BTreeSet<usize>,
    word: usize,
    value: i32,
    added: &[usize],
    removed: &[usize],
) -> AppResult<Shape> {
    branch_in(NAME, bytes, neutral, word, value, added, removed)
}
/// The outer aileron's hinge data: the inner x, the outer x, the pivot and
/// the hinge axis. The right tip sits one unit inboard of the left.
fn roll_spec(a: usize) -> Option<(f32, f32, [f32; 3], [f32; 3])> {
    if ROLL_L.contains(&a) {
        Some((50., 71., [-50., -15., -0.5], [-21., 2., 0.]))
    } else if ROLL_R.contains(&a) {
        Some((49., 70., [49., -15., -0.5], [21., 2., 0.]))
    } else {
        None
    }
}
fn roll_trailing(p: [f32; 3], inner: f32, outer: f32) -> bool {
    p[1] < -15. + (p[0].abs() - inner) * 2. / (outer - inner) - 1e-4
}
/// The flap word's down pose: the trailing root edge drops to y -12, z -7
/// (the Su-35's is y -13) and the tip edge to y -20, z -4.
fn flap_target(p: [f32; 3]) -> [f32; 3] {
    if p[1] == -14. {
        [p[0], -12., -7.]
    } else if p[1] == -22. {
        [p[0], -20., -4.]
    } else {
        p
    }
}
impl Rig {
    pub fn load(bytes: &[u8], mut shape: Shape) -> AppResult<(Self, Shape)> {
        if tore_formats::module::code(bytes)?.0.len() != 27418
            || shape.faces.len() != 332
            || shape.state_words != WORDS.into_iter().collect()
        {
            return Err("unreviewed SU35B.SH layout".into());
        }
        roots(
            &shape,
            &TAIL_R,
            &[[20., -25., -5.], [17., -46., -5.], [23., -58., -5.]],
        )?;
        roots(
            &shape,
            &TAIL_L,
            &[[-20., -25., -5.], [-20., -46., -5.], [-23., -58., -5.]],
        )?;
        roots(&shape, &CANARD_R, &[[19., 37., 0.], [20., 53., 0.]])?;
        roots(&shape, &CANARD_L, &[[-20., 37., 0.], [-20., 53., 0.]])?;
        for (a, x) in [(0x234f, -20.), (0x3fb4, -20.), (0x23e9, 20.), (0x2852, 20.)] {
            roots(
                &shape,
                &[a],
                &[[x, -4., 1.], [x, -40., 5.], [x, -41., 38.], [x, -30., 38.]],
            )?;
        }
        let original: BTreeSet<_> = shape.faces.iter().map(|f| f.address).collect();
        let left = branch(
            bytes,
            &original,
            0x7b08,
            -1,
            &[0x5873, 0x589a, 0x58b9],
            &[0x58f9, 0x5920],
        )?;
        branch(bytes, &original, 0x7b08, 1, &[], &[0x58f9, 0x5920])?;
        let right = branch(
            bytes,
            &original,
            0x7b0e,
            -1,
            &[0x577c, 0x57a3, 0x57c2],
            &[0x5802, 0x5829],
        )?;
        branch(bytes, &original, 0x7b0e, 1, &[], &[0x5802, 0x5829])?;
        let mut faces = Vec::new();
        for f in shape.faces {
            if FIN.contains(&f.address) {
                faces.extend(crate::aircraft_animation::split_surface(
                    &f,
                    [f.positions[0][0], -30., 0.],
                    [0., 0., 1.],
                    0.,
                    |p| p[1] + 30.,
                ));
            } else {
                faces.push(f);
            }
        }
        shape.faces = faces;
        let mut flaps = BTreeMap::new();
        for (a, b, pose) in [
            (0x58f9, 0x5873, &left),
            (0x5920, 0x589a, &left),
            (0x5802, 0x577c, &right),
            (0x5829, 0x57a3, &right),
        ] {
            let base = one(&shape, a)?.clone();
            let down = one(pose, b)?;
            let deployed: Vec<_> = base.positions.iter().copied().map(flap_target).collect();
            if base.positions.len() != 4
                || down.positions.len() != 4
                || deployed.iter().any(|p| !down.positions.contains(p))
            {
                return Err("unreviewed SU35B.SH own flap correspondence".into());
            }
            flaps.insert(
                a,
                Morph {
                    neutral: base.positions,
                    deployed,
                },
            );
        }
        for (a, pose) in [(0x58b9, &left), (0x57c2, &right)] {
            let mut cap = one(pose, a)?.clone();
            let deployed = cap.positions.clone();
            for p in &mut cap.positions {
                if p[2] == -4. {
                    p[1] = -22.;
                    p[2] = 0.;
                }
            }
            flaps.insert(
                a,
                Morph {
                    neutral: cap.positions.clone(),
                    deployed,
                },
            );
            shape.faces.push(cap);
        }
        for (word, ids) in [
            (0x7af0, &FLAME[..]),
            (0x7af6, &BRAKE[..]),
            (0x7afc, &GEAR[..]),
        ] {
            let pose = branch(bytes, &original, word, 1, ids, &[])?;
            shape
                .faces
                .extend(pose.faces.into_iter().filter(|f| ids.contains(&f.address)));
        }
        roots(
            &shape,
            &[0x5713, 0x5732],
            &[[-3., 57., -1.], [3., 57., -1.]],
        )?;
        roots(&shape, &BRACE, &[[-1., 73., -3.], [-1., 73., -7.]])?;
        Ok((Self { flaps }, shape))
    }
    pub fn animate(&self, source: &Face, state: &State) -> Option<Face> {
        let a = source.address;
        let mut result = source.clone();
        let morph = self.flaps.get(&a).filter(|m| m.neutral == source.positions);
        if let Some(m) = morph {
            if CAPS.contains(&a) && state.flaps <= 0. {
                return None;
            }
            let t = state.flaps.clamp(0., 1.) as f32;
            result.positions = m.at(t);
            update_normal(source, &mut result);
        } else if TAIL_L.contains(&a) || TAIL_R.contains(&a) {
            // All-moving stabilator: the whole flat pentagon per side, both
            // windings, turns as one rigid panel about the lateral spindle
            // through its root chord midpoint (the right root chord runs
            // [20,-25,-5]..[17,-46,-5], the left [-20,-25,-5]..[-20,-46,-5]),
            // the Su-35's pitch and differential roll law.
            let left = TAIL_L.contains(&a);
            let pivot_x: f32 = if left { -20. } else { 18.5 };
            turn(
                &mut result,
                [pivot_x, -35.5, -5.],
                [1., 0., 0.],
                tail_angle(state, left),
            );
            update_normal(source, &mut result);
        } else if CANARD_L.contains(&a) || CANARD_R.contains(&a) {
            // The canard is a whole flat panel per side turning about its own
            // lateral spindle through the root chord midpoint (right
            // [19,37,0]..[20,53,0], left [-20,37,0]..[-20,53,0]).
            let left = CANARD_L.contains(&a);
            turn(
                &mut result,
                [if left { -20. } else { 19.5 }, 45., 0.],
                [1., 0., 0.],
                canard_angle(state),
            );
            update_normal(source, &mut result);
        } else if FIN.contains(&a) {
            if source.positions.iter().all(|p| p[1] <= -30. + 1e-4) {
                turn(
                    &mut result,
                    [source.positions[0][0], -30., 0.],
                    [0., 0., 1.],
                    0.35 * state.rudder.clamp(-1., 1.),
                );
                for (p, old) in result.positions.iter_mut().zip(&source.positions) {
                    if (old[1] + 30.).abs() < 1e-4 {
                        *p = *old;
                    }
                }
                update_normal(source, &mut result);
            }
        } else if let Some((inner, outer, pivot, axis)) = roll_spec(a) {
            let mut moved = source.clone();
            turn(&mut moved, pivot, axis, aileron_angle(state));
            for ((p, q), old) in result
                .positions
                .iter_mut()
                .zip(moved.positions)
                .zip(&source.positions)
            {
                if roll_trailing(*old, inner, outer) {
                    *p = q;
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
            brake_turn(
                &mut result,
                [0., 23., 8.],
                (10f64 / 21.).atan(),
                state.brake,
            );
        } else if FLAME.contains(&a) {
            if state.exhaust <= 0. {
                return None;
            }
            flame_scale(&mut result, -59., state.exhaust);
            update_normal(source, &mut result);
        }
        Some(result)
    }
}
fn gear_positions(face: &mut Face, gear: f64, steering: f64) {
    let a = face.address;
    let closing = 1. - gear.clamp(0., 1.);
    if BRACE.contains(&a) {
        let old = face.positions.clone();
        turn(face, [0., 57., -1.], [1., 0., 0.], -FRAC_PI_2 * closing);
        for (p, q) in face.positions.iter_mut().zip(old) {
            if q[1] == 73. {
                *p = q;
            }
        }
    } else if NOSE.contains(&a) {
        turn(face, [0., 57., -1.], [0., 0., 1.], -steering);
        turn(face, [0., 57., -1.], [1., 0., 0.], -FRAC_PI_2 * closing);
    } else {
        let side = if a < LEFT_GEAR { 1. } else { -1. };
        turn(
            face,
            [side * 23., 3., -1.],
            [0., 1., 0.],
            side as f64 * FRAC_PI_2 * closing,
        );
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
            subtype: 0xed,
        }
    }
    fn rig() -> Rig {
        Rig {
            flaps: BTreeMap::new(),
        }
    }
    fn d2(a: [f32; 3], b: [f32; 3]) -> f32 {
        (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
    }
    #[test]
    fn right_tail_and_canard_turn_whole_about_their_root_midpoints() {
        let mut s = state();
        let rig = rig();
        for (address, points, corners, witness, sign) in [
            (
                0x2765,
                vec![
                    [47., -50., -5.],
                    [43., -59., -5.],
                    [23., -58., -5.],
                    [17., -46., -5.],
                    [20., -25., -5.],
                ],
                [3, 4],
                [43., -59., -5.],
                1f32,
            ),
            (
                0x26fd,
                vec![
                    [20., 53., 0.],
                    [19., 37., 0.],
                    [33., 32., 0.],
                    [33., 36., 0.],
                ],
                [0, 1],
                [33., 32., 0.],
                -1f32,
            ),
        ] {
            let source = face(address, points);
            let midpoint: [f32; 3] = std::array::from_fn(|i| {
                (source.positions[corners[0]][i] + source.positions[corners[1]][i]) * 0.5
            });
            let wi = source.positions.iter().position(|p| *p == witness).unwrap();
            for v in [-1., 0., 1.] {
                s.elevator = v;
                let out = rig.animate(&source, &s).unwrap();
                if v == 0. {
                    assert_eq!(out.positions, source.positions, "face {address:x} at zero");
                    continue;
                }
                let n = source.positions.len();
                let moved_mid: [f32; 3] = std::array::from_fn(|i| {
                    (out.positions[corners[0]][i] + out.positions[corners[1]][i]) * 0.5
                });
                // The right canard's root midpoint is [19.5,45,0]; the tail's
                // [18.5,-35.5,-5]. Both are the pivots the rig turns about.
                let pivot = if address == 0x26fd {
                    [19.5, 45., 0.]
                } else {
                    [18.5, -35.5, -5.]
                };
                for i in 0..3 {
                    assert!((moved_mid[i] - midpoint[i]).abs() < 1e-3, "midpoint moved");
                    assert!((midpoint[i] - pivot[i]).abs() < 1e-3, "pivot {address:x}");
                }
                for i in 0..n {
                    for j in i + 1..n {
                        assert!(
                            (d2(source.positions[i], source.positions[j])
                                - d2(out.positions[i], out.positions[j]))
                            .abs()
                                < 1e-3,
                            "face {address:x} panel not rigid"
                        );
                    }
                }
                let dz = out.positions[wi][2] - witness[2];
                assert!(dz * sign * v as f32 > 0., "face {address:x} pitch sign");
            }
        }
    }
    #[test]
    fn right_aileron_hinge_holds_its_leading_edge_and_the_tip_trailing_edge_turns() {
        let rig = rig();
        let mut s = state();
        s.aileron = 1.;
        // 0x263a: [49,-15] and [70,-13] on the hinge line, [70,-27] trailing.
        let source = face(
            0x263a,
            vec![[49., -15., 0.], [70., -13., 0.], [70., -27., 0.]],
        );
        let out = rig.animate(&source, &s).unwrap();
        assert_eq!(out.positions[0], source.positions[0]);
        assert!(
            d2(out.positions[1], source.positions[1]) < 1e-3,
            "tip leading corner on the hinge"
        );
        assert!(
            (out.positions[2][2] - source.positions[2][2]).abs() > 0.1,
            "tip trailing corner moved"
        );
        assert!(roll_trailing([70., -27., 0.], 49., 70.));
        assert!(!roll_trailing([70., -13., 0.], 49., 70.));
        assert!(!roll_trailing([49., -15., 0.], 49., 70.));
    }
    #[test]
    fn flap_target_is_the_sibling_down_pose() {
        assert_eq!(flap_target([19., -14., 0.]), [19., -12., -7.]);
        assert_eq!(flap_target([49., -22., 0.]), [49., -20., -4.]);
        assert_eq!(flap_target([19., -4., 0.]), [19., -4., 0.]);
    }
    #[test]
    fn the_gear_threshold_splits_the_sides() {
        assert!(GEAR.iter().all(|a| FLAME.iter().all(|f| f != a)));
    }
}
