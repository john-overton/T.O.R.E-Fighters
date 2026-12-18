//! MIG2V.SH (the MiG-29 snow skin) own rig (VAR-3c, 2026-12-18). The shape is a
//! much simpler model than the MiG-29's (121 faces against 328) with two state
//! words: the afterburner plume (0x38b0, 16 faces) and the gear (0x38b6, six
//! plates). It draws no flap or aileron panel (each wing is one facet), no
//! airbrake, no canard and no separate rudder, so those controls move nothing
//! here. What it does draw is mapped as the MiG-29's rig maps it: whole
//! all-moving stabilators (pitch plus the fitted differential roll), the fin
//! split at a fitted hinge into a fixed front and a whole rudder, rigid gear
//! plates and the plume length.
use crate::{
    AppResult, additional_animation::turn, aircraft_animation::update_normal, flight::State,
};
use std::{collections::BTreeSet, f64::consts::FRAC_PI_2};
use tore_formats::shape::{Face, Shape};
const WORDS: [usize; 2] = [0x38b0, 0x38b6];
/// The all-moving stabilator: one flat plate per side at z = -2, both windings.
const STAB_R: [usize; 2] = [0x248e, 0x24a9];
const STAB_L: [usize; 2] = [0x22e9, 0x2304];
/// The fin plate (both windings) and its top cap triangle (both windings).
const FIN_R: [usize; 4] = [0x23bc, 0x240b, 0x2456, 0x2468];
const FIN_L: [usize; 4] = [0x236f, 0x238a, 0x235d, 0x23a6];
const FLAME: [usize; 16] = [
    0x2675, 0x2690, 0x26ab, 0x26c6, 0x26e1, 0x26fc, 0x2717, 0x2732, 0x274d, 0x2768, 0x2783, 0x279e,
    0x27b9, 0x27d4, 0x27ef, 0x280a,
];
const GEAR: [usize; 6] = [0x253c, 0x2557, 0x2572, 0x258d, 0x25a8, 0x25c3];
pub struct Rig;
fn one(shape: &Shape, address: usize) -> AppResult<&Face> {
    let mut found = shape.faces.iter().filter(|f| f.address == address);
    let result = found
        .next()
        .ok_or_else(|| format!("MIG2V.SH missing face{address:x}"))?;
    if found.next().is_some() {
        return Err(format!("MIG2V.SH duplicate reviewed face{address:x}").into());
    }
    Ok(result)
}
fn roots(shape: &Shape, addresses: &[usize], points: &[[f32; 3]]) -> AppResult<()> {
    for &address in addresses {
        if !points
            .iter()
            .all(|p| one(shape, address).is_ok_and(|f| f.positions.contains(p)))
        {
            return Err(format!("unreviewed MIG2V.SH root{address:x}").into());
        }
    }
    Ok(())
}
fn branch(bytes: &[u8], neutral: &BTreeSet<usize>, word: usize, ids: &[usize]) -> AppResult<Shape> {
    let pose = Shape::with_state(bytes, &[(word, 1)].into())?;
    let active: BTreeSet<_> = pose.faces.iter().map(|f| f.address).collect();
    if active.difference(neutral).copied().collect::<BTreeSet<_>>() != ids.iter().copied().collect()
        || !neutral.is_subset(&active)
    {
        return Err(format!("unreviewed MIG2V.SH branch{word:x}=1").into());
    }
    Ok(pose)
}
/// Signed distance behind the rudder hinge plane (negative is the rudder).
/// Fitted: about 8.5 units of chord at the fin root, 2 at the top.
fn fin_distance(p: [f32; 3]) -> f32 {
    p[1] + 33. + 0.27 * (p[2] + 2.)
}
/// The rudder hinge: the plane's crossing of the fin's bottom edge and of its
/// top edge, and the axis between them.
fn fin_hinge(left: bool) -> ([f32; 3], [f32; 3]) {
    let (lower, upper): ([f32; 3], [f32; 3]) = if left {
        ([-16., -33.53, -0.03], [-20., -41.1, 28.])
    } else {
        ([16.28, -33.53, -0.03], [20., -40.88, 27.16])
    };
    (lower, std::array::from_fn(|i| upper[i] - lower[i]))
}
impl Rig {
    pub fn load(bytes: &[u8], mut shape: Shape) -> AppResult<(Self, Shape)> {
        if tore_formats::module::code(bytes)?.0.len() != 10434
            || shape.faces.len() != 121
            || shape.state_words != WORDS.into_iter().collect()
        {
            return Err("unreviewed MIG2V.SH layout".into());
        }
        roots(&shape, &STAB_R, &[[16., -21., -2.], [16., -48., -2.]])?;
        roots(&shape, &STAB_L, &[[-16., -21., -2.], [-16., -48., -2.]])?;
        roots(
            &shape,
            &FIN_R[..2],
            &[[16., -42., -2.], [17., -12., 5.], [20., -30., 28.]],
        )?;
        roots(
            &shape,
            &FIN_L[..2],
            &[[-16., -42., -2.], [-16., -12., 5.], [-20., -30., 28.]],
        )?;
        let original: BTreeSet<_> = shape.faces.iter().map(|f| f.address).collect();
        for (word, ids) in [(0x38b0, &FLAME[..]), (0x38b6, &GEAR[..])] {
            let pose = branch(bytes, &original, word, ids)?;
            shape
                .faces
                .extend(pose.faces.into_iter().filter(|f| ids.contains(&f.address)));
        }
        roots(
            &shape,
            &[0x2572, 0x258d],
            &[[12., 1., -4.], [12., 14., -4.]],
        )?;
        roots(
            &shape,
            &[0x25a8, 0x25c3],
            &[[-13., 1., -4.], [-13., 14., -4.]],
        )?;
        roots(&shape, &[0x253c, 0x2557], &[[0., 50., -4.], [0., 65., -4.]])?;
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
        let side = if STAB_R.contains(&a) {
            Some(1.)
        } else if STAB_L.contains(&a) {
            Some(-1.)
        } else {
            None
        };
        if let Some(side) = side {
            // All-moving stabilator: the whole flat plate per side, both
            // windings, turns as one rigid panel about the lateral spindle
            // through its root chord midpoint [±16,-34.5,-2] (the plate lies at
            // a constant z, so no anhedral tilts the spindle), the MiG-29's
            // fitted pitch term and differential roll term, summed and clamped.
            let angle = (-0.30 * state.elevator.clamp(-1., 1.)
                - f64::from(side) * 0.10 * state.aileron.clamp(-1., 1.))
            .clamp(-0.40, 0.40);
            turn(&mut result, [side * 16., -34.5, -2.], [1., 0., 0.], angle);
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
        } else if GEAR.contains(&a) {
            if state.gear <= 0. {
                return None;
            }
            let nose = a < 0x2572;
            let pivot = if nose {
                [0., 50., -4.]
            } else {
                [if a < 0x25a8 { 12. } else { -13. }, 1., -4.]
            };
            if nose {
                turn(&mut result, pivot, [0., 0., 1.], -state.nosewheel_angle());
            }
            turn(
                &mut result,
                pivot,
                [1., 0., 0.],
                -FRAC_PI_2 * (1. - state.gear.clamp(0., 1.)),
            );
            update_normal(source, &mut result);
        } else if FLAME.contains(&a) {
            if state.exhaust <= 0. {
                return None;
            }
            for p in &mut result.positions {
                p[1] = -43. + (p[1] + 43.) * state.exhaust.clamp(0., 1.) as f32;
            }
            update_normal(source, &mut result);
        }
        Some(result)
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
    #[test]
    fn stabilator_keeps_its_root_midpoint_and_stays_rigid() {
        let mut s = state();
        let source = face(
            0x248e,
            vec![
                [16., -21., -2.],
                [33., -46., -2.],
                [31., -55., -2.],
                [16., -48., -2.],
            ],
        );
        for (elevator, aileron) in [(1., 0.), (-1., 0.), (0., 1.), (0.5, -0.5)] {
            s.elevator = elevator;
            s.aileron = aileron;
            let out = Rig.animate(&source, &s).unwrap();
            let mid: Vec<f32> = (0..3)
                .map(|k| (out.positions[0][k] + out.positions[3][k]) * 0.5)
                .collect();
            assert!((mid[1] - -34.5).abs() < 1e-3 && (mid[2] - -2.).abs() < 1e-3);
            for i in 0..4 {
                for j in i + 1..4 {
                    let d = |f: &Face| {
                        (0..3)
                            .map(|k| (f.positions[i][k] - f.positions[j][k]).powi(2))
                            .sum::<f32>()
                    };
                    assert!((d(&source) - d(&out)).abs() < 1e-2);
                }
            }
        }
        s.elevator = 0.;
        s.aileron = 0.;
        assert_eq!(
            Rig.animate(&source, &s).unwrap().positions,
            source.positions
        );
    }
    #[test]
    fn fin_hinge_lies_on_the_fin_distance_plane() {
        for left in [true, false] {
            let (lower, axis) = fin_hinge(left);
            let upper: [f32; 3] = std::array::from_fn(|i| lower[i] + axis[i]);
            assert!(fin_distance(lower).abs() < 0.05, "{lower:?}");
            assert!(fin_distance(upper).abs() < 0.15, "{upper:?}");
        }
    }
    #[test]
    fn plume_collapses_to_the_nozzle_plane() {
        let mut s = state();
        let source = face(0x2675, vec![[8., -56., -7.], [8., -81., -7.]]);
        s.exhaust = 0.;
        assert!(Rig.animate(&source, &s).is_none());
        s.exhaust = 0.5;
        let out = Rig.animate(&source, &s).unwrap();
        assert_eq!(out.positions[0][1], -49.5);
        assert_eq!(out.positions[1][1], -62.);
    }
}
