//! Independent Mig29v (MIG2V.SH) own-source witnesses (VAR-3c, 2026-12-18): the
//! whole-plate stabilators, the fin cut at its fitted rudder hinge, the six rigid
//! gear plates and their stowed bounds. The shape draws no flap, aileron panel
//! or airbrake, so those controls are `Unsupported` and move nothing.
use super::*;
const STAB_R: [usize; 2] = [0x248e, 0x24a9];
const STAB_L: [usize; 2] = [0x22e9, 0x2304];
const FIN: [usize; 8] = [
    0x23bc, 0x240b, 0x2456, 0x2468, 0x236f, 0x238a, 0x235d, 0x23a6,
];
const GEAR: [usize; 6] = [0x253c, 0x2557, 0x2572, 0x258d, 0x25a8, 0x25c3];
/// The midpoint of every occurrence of the given source corners, followed from
/// reference to pose. The all-moving stabilator has no fixed source corner, so
/// its root chord midpoint is the invariant instead.
fn midpoint_gap(
    old: &BTreeMap<FaceKey, &Face>,
    new: &BTreeMap<FaceKey, &Face>,
    corners: &[[f32; 3]],
    scale: f32,
) -> Option<f32> {
    let mut moved = Vec::new();
    for (key, face) in old {
        for (i, p) in face.positions.iter().enumerate() {
            if corners.contains(p)
                && let Some(q) = new.get(key).and_then(|f| f.positions.get(i))
            {
                moved.push(*q);
            }
        }
    }
    if moved.is_empty() {
        return None;
    }
    let average: [f32; 3] =
        std::array::from_fn(|k| moved.iter().map(|p| p[k]).sum::<f32>() / moved.len() as f32);
    let middle: [f32; 3] =
        std::array::from_fn(|k| corners.iter().map(|p| p[k]).sum::<f32>() / corners.len() as f32);
    Some(distance(average, middle) * scale)
}
type V = [f64; 3];
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: V, b: V) -> f64 {
    a.into_iter().zip(b).map(|(a, b)| a * b).sum()
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn unit(v: V) -> Option<V> {
    let length = dot(v, v).sqrt();
    (length > 1e-8).then(|| v.map(|x| x / length))
}
fn frame(face: &Face, i: usize, j: usize) -> Option<[V; 3]> {
    let origin = face.positions.first()?.map(f64::from);
    let x = unit(sub(face.positions.get(i)?.map(f64::from), origin))?;
    let z = unit(cross(x, sub(face.positions.get(j)?.map(f64::from), origin)))?;
    Some([x, cross(z, x), z])
}
/// Infer the observed rigid orientation from independent point correspondences.
/// This does not call any animation transform or assume its rotation angle.
fn observed_frames(before: &Face, after: &Face) -> Option<([V; 3], [V; 3])> {
    for i in 1..before.positions.len() {
        for j in i + 1..before.positions.len() {
            if let Some(a) = frame(before, i, j) {
                return Some((a, frame(after, i, j)?));
            }
        }
    }
    None
}
fn map_vector(v: V, before: [V; 3], after: [V; 3]) -> V {
    std::array::from_fn(|i| {
        (0..3)
            .map(|axis| dot(v, before[axis]) * after[axis][i])
            .sum()
    })
}
fn virtual_point(before: &Face, after: &Face, p: [f32; 3]) -> Option<[f32; 3]> {
    let (a, b) = observed_frames(before, after)?;
    let offset = map_vector(
        sub(p.map(f64::from), before.positions[0].map(f64::from)),
        a,
        b,
    );
    Some(std::array::from_fn(|i| {
        (after.positions[0][i] as f64 + offset[i]) as f32
    }))
}
fn rigid(before: &Face, after: &Face, scale: f32, m: &mut Metrics) {
    if before.positions.len() != after.positions.len() {
        m.reviewed_anchor_missing = true;
        return;
    }
    for i in 0..before.positions.len() {
        for j in i + 1..before.positions.len() {
            m.reviewed_rigid_panel_error = m.reviewed_rigid_panel_error.max(
                (distance(before.positions[i], before.positions[j])
                    - distance(after.positions[i], after.positions[j]))
                .abs()
                    * scale,
            );
        }
    }
}
pub(super) fn check(
    c: Control,
    value: f64,
    geometry: (&[Face], &[Face], &[Face]),
    scale: f32,
    m: &mut Metrics,
) {
    let (raw, reference, pose) = geometry;
    if matches!(c, Control::Gear) && value == 0. {
        m.reviewed_wheel_failed = pose.iter().any(|f| GEAR.contains(&f.address));
        return;
    }
    let source = if matches!(c, Control::Gear | Control::Rudder) {
        reference
    } else {
        raw
    };
    if matches!(c, Control::Elevator | Control::Aileron) {
        // Each stabilator is one whole flat plate (both windings) turning
        // rigidly about the lateral spindle through its root chord midpoint
        // ([±16,-34.5,-2]) on pitch and on differential roll alike; no corner
        // stays put, so the anchor is the midpoint of the root chord pair.
        for (ids, corners, witness, sign) in [
            (
                &STAB_R[..],
                &[[16., -21., -2.], [16., -48., -2.]][..],
                [31., -55., -2.],
                1f32,
            ),
            (
                &STAB_L[..],
                &[[-16., -21., -2.], [-16., -48., -2.]][..],
                [-31., -55., -2.],
                -1f32,
            ),
        ] {
            let old: BTreeMap<_, _> = keyed(source)
                .into_iter()
                .filter(|(k, _)| ids.contains(&k.0))
                .collect();
            let new: BTreeMap<_, _> = keyed(pose)
                .into_iter()
                .filter(|(k, _)| ids.contains(&k.0))
                .collect();
            if let Some(g) = shared_vertex_gaps(&old, &new, scale).first() {
                m.max_reviewed_skin_gap = m.max_reviewed_skin_gap.max(g.gap);
            }
            if value == 0. {
                for (key, face) in &old {
                    match new.get(key) {
                        Some(after) if face.positions == after.positions => {}
                        _ => m.reviewed_neutral_mismatch = true,
                    }
                }
            } else {
                match midpoint_gap(&old, &new, corners, scale) {
                    Some(gap) => m.max_reviewed_anchor_gap = m.max_reviewed_anchor_gap.max(gap),
                    None => m.reviewed_anchor_missing = true,
                }
                let qs = f4::witness_positions(&old, &new, witness);
                m.reviewed_direction_failures += usize::from(qs.is_empty());
                for q in qs {
                    let delta = (q[2] - witness[2]) * scale;
                    let want = if matches!(c, Control::Aileron) {
                        sign
                    } else {
                        1.
                    };
                    m.reviewed_direction_failures +=
                        usize::from(delta * want * value.signum() as f32 <= EPSILON);
                }
            }
        }
    }
    if matches!(c, Control::Rudder) {
        let old: BTreeMap<_, _> = keyed(source)
            .into_iter()
            .filter(|(k, _)| FIN.contains(&k.0))
            .collect();
        let new: BTreeMap<_, _> = keyed(pose)
            .into_iter()
            .filter(|(k, _)| FIN.contains(&k.0))
            .collect();
        for (key, f) in &old {
            for (i, p) in f.positions.iter().enumerate() {
                if (p[1] + 33. + 0.27 * (p[2] + 2.)).abs() < 1e-4 {
                    if let Some(q) = new.get(key).and_then(|f| f.positions.get(i)) {
                        m.max_reviewed_anchor_gap =
                            m.max_reviewed_anchor_gap.max(distance(*p, *q) * scale);
                    } else {
                        m.reviewed_anchor_missing = true;
                    }
                }
            }
        }
        if let Some(g) = shared_vertex_gaps(&old, &new, scale).first() {
            m.max_reviewed_skin_gap = m.max_reviewed_skin_gap.max(g.gap);
        }
    }
    if matches!(c, Control::Gear) {
        wheels(reference, pose, value, scale, m);
    }
}
fn wheels(reference: &[Face], pose: &[Face], travel: f64, scale: f32, m: &mut Metrics) {
    let old = keyed(reference);
    let new = keyed(pose);
    let mut count = 0;
    for (key, before) in &old {
        if !GEAR.contains(&key.0) {
            continue;
        }
        let Some(after) = new.get(key) else {
            m.reviewed_wheel_failed = true;
            continue;
        };
        count += 1;
        rigid(before, after, scale, m);
        let nose = key.0 < 0x2572;
        let left = key.0 >= 0x25a8;
        let hub = if nose {
            [0., 50., -4.]
        } else {
            [if left { -13. } else { 12. }, 1., -4.]
        };
        if let Some(p) = virtual_point(before, after, hub) {
            m.max_reviewed_anchor_gap = m.max_reviewed_anchor_gap.max(distance(p, hub) * scale);
        } else {
            m.reviewed_anchor_missing = true;
        }
        if !nose {
            m.reviewed_wheel_failed |= after.positions.iter().any(|p| (p[0] - hub[0]).abs() > 1e-4);
        }
        if travel < 1e-5 {
            // Stowed: the plate lies turned about its hinge corner, a quarter
            // turn from hanging.
            let (min, max) = if nose {
                ([0., 30., -19.], [0., 50., -4.])
            } else {
                ([hub[0], -19., -17.], [hub[0], 1., -4.])
            };
            m.reviewed_wheel_failed |= after
                .positions
                .iter()
                .any(|p| (0..3).any(|i| p[i] < min[i] - 1e-3 || p[i] > max[i] + 1e-3));
        }
    }
    m.reviewed_wheel_failed |= count != 6 || m.reviewed_rigid_panel_error > EPSILON;
}
