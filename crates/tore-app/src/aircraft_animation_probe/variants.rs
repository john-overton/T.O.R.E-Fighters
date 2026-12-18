//! Independent whole-surface witnesses for the X-31 and Rafale skins (VAR-3b,
//! 2026-12-18): the desert, forest and snow X-31s and the desert Rafale C and
//! the Rafale M, each its own shape. Reads the shared drawing output; contains
//! no animation transforms. For every moving surface: the surface moves whole
//! (every distance between its vertices unchanged, the two windings of a plate
//! staying together), its hinge stays where the source puts it, and every face
//! that is not the control's own stays exactly where it was.
//! The addresses are restated here from the shape review, not read from the rig.
use super::f15e::{group, midpoint_gap, pin, whole_panel};
use super::*;

struct Spec {
    /// Whole surfaces under `Gear` (value above 0): each group moves as one.
    gear: &'static [&'static [usize]],
    /// Every face the gear word touches (the rest must stay put).
    gear_all: &'static [&'static [usize]],
    /// Whole canard or all-moving surface groups under `Elevator`.
    canards: &'static [&'static [usize]],
    /// Faces whose seam vertices (y equal to the second value) are pinned
    /// under the flap, elevator and aileron controls.
    seams: &'static [(&'static [usize], f32)],
    /// Faces that may move under each surface control (the rest stay put).
    surface_moving: &'static [&'static [usize]],
    flap_moving: &'static [&'static [usize]],
    brakes: &'static [(&'static [usize], &'static [[f32; 3]])],
    rudder: &'static [usize],
    rudder_roots: &'static [[f32; 3]],
    flame: &'static [usize],
    flame_y: f32,
    /// X-31 prototype paddles (whole, root edge fixed); empty for the Rafale.
    paddles: &'static [&'static [usize]],
    /// Nose brace faces and the two fixed top corners (midpoint held).
    brace: &'static [usize],
    brace_corners: [[f32; 3]; 2],
    hook: &'static [usize],
    hook_roots: &'static [[f32; 3]],
    /// Faces drawn only with the gear up, and only with it down.
    covers: &'static [usize],
    ceilings: &'static [usize],
}
const NONE: &[usize] = &[];

const F31E_GEAR: &[&[usize]] = &[
    &[0x3cd0, 0x3cef, 0x3d0e, 0x3d2d, 0x3d4c, 0x3d6b],
    &[0x3bb9, 0x3bd8, 0x3bf7, 0x3c16, 0x3c35, 0x3c54],
    &[0x3e22, 0x3e41],
    &[0x3ad3, 0x3aea],
    &[0x3a78, 0x3a8f],
    &[0x3b2e, 0x3b45],
];
const F31E_FLAPS: &[usize] = &[0x459a, 0x45c1, 0x44a3, 0x44ca, 0x455a, 0x4463];
const F31E_OUTER: &[usize] = &[0x320b, 0x3390, 0x36ac, 0x396c];
const F31E_CANARD: &[&[usize]] = &[&[0x4052, 0x4079], &[0x3fe7, 0x400e]];
const F31E_CANARDS: &[usize] = &[0x4052, 0x4079, 0x3fe7, 0x400e];
const F31E_PADDLES: &[&[usize]] = &[&[0x40f1, 0x4130], &[0x41b5, 0x41dd], &[0x4261, 0x427d]];
const F31E: Spec = Spec {
    gear: F31E_GEAR,
    gear_all: &[
        &[0x3cd0, 0x3cef, 0x3d0e, 0x3d2d, 0x3d4c, 0x3d6b],
        &[0x3bb9, 0x3bd8, 0x3bf7, 0x3c16, 0x3c35, 0x3c54],
        &[0x3e22, 0x3e41, 0x3db7, 0x3dd6],
        &[0x3ad3, 0x3aea, 0x3a78, 0x3a8f, 0x3b2e, 0x3b45],
        &[0x3ecf, 0x3eee, 0x3f7c, 0x3f9b],
    ],
    canards: F31E_CANARD,
    seams: &[(F31E_FLAPS, -18.), (F31E_OUTER, -18.)],
    surface_moving: &[F31E_FLAPS, F31E_OUTER, F31E_CANARDS],
    flap_moving: &[F31E_FLAPS],
    brakes: &[
        (&[0x45ff, 0x461e], &[[6., -12., -3.], [6., -12., 4.]]),
        (&[0x4654, 0x466b], &[[-6., -12., -3.], [-6., -12., 4.]]),
    ],
    rudder: &[0x42ca, 0x42f1],
    rudder_roots: &[[0., -37., 11.], [0., -40., 24.]],
    flame: &[0x46cf, 0x46f6, 0x471d, 0x4744],
    flame_y: -42.,
    paddles: F31E_PADDLES,
    brace: &[0x3db7, 0x3dd6],
    brace_corners: [[0., 23., -5.], [0., 22., -7.]],
    hook: NONE,
    hook_roots: &[],
    covers: &[0x3ecf, 0x3eee],
    ceilings: &[0x3f7c, 0x3f9b],
};

const F31F_FLAPS: &[usize] = &[0x4011, 0x4030, 0x3f2a, 0x3f49, 0x3fd1, 0x3eea];
const F31F_OUTER: &[usize] = &[0x3044, 0x30be, 0x33d8, 0x2d68, 0x2e1a, 0x33bd];
const F31F_CANARDS: &[usize] = &[0x3b60, 0x3b77, 0x3b05, 0x3b1c];
const F31F: Spec = Spec {
    gear: &[
        &[0x3948, 0x3967, 0x3986, 0x39a5, 0x39c4, 0x39e3],
        &[0x3831, 0x3850, 0x386f, 0x388e, 0x38ad, 0x38cc],
        &[0x3a9a, 0x3ab9],
        &[0x374b, 0x3762],
        &[0x36f0, 0x3707],
        &[0x37a6, 0x37bd],
    ],
    gear_all: &[
        &[0x3948, 0x3967, 0x3986, 0x39a5, 0x39c4, 0x39e3],
        &[0x3831, 0x3850, 0x386f, 0x388e, 0x38ad, 0x38cc],
        &[0x3a9a, 0x3ab9, 0x3a2f, 0x3a4e],
        &[0x374b, 0x3762, 0x36f0, 0x3707, 0x37a6, 0x37bd],
    ],
    canards: &[&[0x3b60, 0x3b77], &[0x3b05, 0x3b1c]],
    seams: &[(F31F_FLAPS, -17.), (F31F_OUTER, -17.)],
    surface_moving: &[F31F_FLAPS, F31F_OUTER, F31F_CANARDS],
    flap_moving: &[F31F_FLAPS],
    brakes: &[
        (&[0x406e, 0x408d], &[[6., -12., -3.], [6., -12., 4.]]),
        (&[0x40c3, 0x40e2], &[[-6., -12., -3.], [-6., -12., 4.]]),
    ],
    rudder: &[0x3db9, 0x3dd0],
    rudder_roots: &[[0., -35., 10.], [0., -39., 23.]],
    flame: &[0x413e, 0x4165, 0x418c, 0x41b3],
    flame_y: -41.,
    paddles: &[&[0x3bda, 0x3c21], &[0x3ca4, 0x3ccc], &[0x3d50, 0x3d78]],
    brace: &[0x3a2f, 0x3a4e],
    brace_corners: [[0., 24., -6.], [0., 23., -7.]],
    hook: NONE,
    hook_roots: &[],
    covers: NONE,
    ceilings: NONE,
};

const F31V_FLAPS: &[usize] = &[0x45c9, 0x45e8, 0x44e2, 0x4501, 0x4589, 0x44a2];
const F31V_OUTER: &[usize] = &[0x2ab8, 0x2b0d, 0x31a3, 0x3839, 0x331c, 0x33be, 0x381a];
const F31V_CANARDS: &[usize] = &[0x4118, 0x412f, 0x40bd, 0x40d4];
const F31V: Spec = Spec {
    gear: &[
        &[0x3da6, 0x3dc5, 0x3de4, 0x3e03, 0x3e22, 0x3e41],
        &[0x3c8f, 0x3cae, 0x3ccd, 0x3cec, 0x3d0b, 0x3d2a],
        &[0x3ef8, 0x3f17],
        &[0x3ba9, 0x3bc0],
        &[0x3b4e, 0x3b65],
        &[0x3c04, 0x3c1b],
    ],
    gear_all: &[
        &[0x3da6, 0x3dc5, 0x3de4, 0x3e03, 0x3e22, 0x3e41],
        &[0x3c8f, 0x3cae, 0x3ccd, 0x3cec, 0x3d0b, 0x3d2a],
        &[0x3ef8, 0x3f17, 0x3e8d, 0x3eac],
        &[0x3ba9, 0x3bc0, 0x3b4e, 0x3b65, 0x3c04, 0x3c1b],
        &[0x3fa5, 0x3fc4, 0x4052, 0x4071],
    ],
    canards: &[&[0x4118, 0x412f], &[0x40bd, 0x40d4]],
    seams: &[(F31V_FLAPS, -19.), (F31V_OUTER, -19.)],
    surface_moving: &[F31V_FLAPS, F31V_OUTER, F31V_CANARDS],
    flap_moving: &[F31V_FLAPS],
    brakes: &[
        (&[0x4626, 0x4645], &[[6., -12., -3.], [6., -12., 4.]]),
        (&[0x467b, 0x4692], &[[-6., -12., -3.], [-6., -12., 4.]]),
    ],
    rudder: &[0x4371, 0x4388],
    rudder_roots: &[[0., -37., 11.], [0., -40., 24.]],
    flame: &[0x46f6, 0x471d, 0x4744, 0x476b],
    flame_y: -42.,
    paddles: &[&[0x4192, 0x41d9], &[0x425c, 0x4284], &[0x4308, 0x4330]],
    brace: &[0x3e8d, 0x3eac],
    brace_corners: [[0., 22., -5.], [0., 22., -7.]],
    hook: NONE,
    hook_roots: &[],
    covers: &[0x3fa5, 0x3fc4],
    ceilings: &[0x4052, 0x4071],
};

const RAFE_FLAMES: &[usize] = &[
    0x465c, 0x4683, 0x46aa, 0x46d1, 0x46f8, 0x471f, 0x4746, 0x476d, 0x4794, 0x47b3, 0x47d2, 0x47f1,
    0x4810, 0x482f, 0x484e, 0x486d,
];
const RAFE_FLAPS: &[usize] = &[0x457f, 0x45a6, 0x4488, 0x44af];
const RAFE_CANARDS: &[usize] = &[0x40f8, 0x411f, 0x408d, 0x40b4];
const RAFE: Spec = Spec {
    gear: &[
        &[0x3fb7, 0x3fd6],
        &[0x3f4c, 0x3f6b],
        &[0x4022, 0x4041],
        &[0x3e96, 0x3ead],
        &[0x3e3b, 0x3e52],
        &[0x3ef1, 0x3f08],
    ],
    gear_all: &[
        &[0x3fb7, 0x3fd6, 0x3f4c, 0x3f6b, 0x4022, 0x4041],
        &[0x3e96, 0x3ead, 0x3e3b, 0x3e52, 0x3ef1, 0x3f08],
    ],
    canards: &[&[0x40f8, 0x411f], &[0x408d, 0x40b4]],
    seams: &[(&[0x457f, 0x45a6], -24.), (&[0x4488, 0x44af], -24.)],
    surface_moving: &[RAFE_FLAPS, RAFE_CANARDS],
    flap_moving: &[RAFE_FLAPS],
    brakes: &[
        (&[0x41a5, 0x41bc], &[[2., -4., 4.]]),
        (&[0x4252, 0x4269], &[[-2., -4., 4.]]),
    ],
    rudder: &[0x42af, 0x42d6],
    rudder_roots: &[[0., -37., 5.], [0., -45., 30.]],
    flame: RAFE_FLAMES,
    flame_y: -52.,
    paddles: &[],
    brace: NONE,
    brace_corners: [[0.; 3]; 2],
    hook: NONE,
    hook_roots: &[],
    covers: NONE,
    ceilings: NONE,
};

const RAFF_FLAPS: &[usize] = &[0x4705, 0x4724, 0x461e, 0x463d];
const RAFF_CANARDS: &[usize] = &[0x4326, 0x433d, 0x42cb, 0x42e2];
const RAFF_FLAMES: &[usize] = &[
    0x4857, 0x487e, 0x48a5, 0x48cc, 0x48f3, 0x491a, 0x4941, 0x4968, 0x498f, 0x49b6, 0x49dd, 0x4a04,
    0x4a2b, 0x4a52, 0x4a79, 0x4aa0,
];
const RAFF_COVERS: &[usize] = &[
    0x3d32, 0x3d51, 0x3d70, 0x3d8f, 0x3dae, 0x3dcd, 0x3de8, 0x3e03, 0x3e1e, 0x3e39,
];
const RAFF_CEILINGS: &[usize] = &[
    0x3f38, 0x3f5f, 0x3f86, 0x3fad, 0x3fd4, 0x3ffb, 0x4016, 0x4031,
];
const RAFF: Spec = Spec {
    gear: &[
        &[0x41f5, 0x4214],
        &[0x418a, 0x41a9],
        &[0x4260, 0x427f],
        &[0x40d4, 0x40eb],
        &[0x4079, 0x4090],
        &[0x412f, 0x4146],
    ],
    gear_all: &[
        &[0x41f5, 0x4214, 0x418a, 0x41a9, 0x4260, 0x427f],
        &[0x40d4, 0x40eb, 0x4079, 0x4090, 0x412f, 0x4146],
        RAFF_COVERS,
        RAFF_CEILINGS,
    ],
    canards: &[&[0x4326, 0x433d], &[0x42cb, 0x42e2]],
    seams: &[(&[0x4705, 0x4724], -22.), (&[0x461e, 0x463d], -23.)],
    surface_moving: &[RAFF_FLAPS, RAFF_CANARDS],
    flap_moving: &[RAFF_FLAPS],
    brakes: &[
        (&[0x43c3, 0x43da], &[[2., -2., 4.]]),
        (&[0x4460, 0x4477], &[[-2., -2., 4.]]),
    ],
    rudder: &[0x44ad, 0x44c4],
    rudder_roots: &[[0., -36., 6.], [0., -43., 30.]],
    flame: RAFF_FLAMES,
    flame_y: -51.,
    paddles: &[],
    brace: NONE,
    brace_corners: [[0.; 3]; 2],
    hook: &[0x4768, 0x477f, 0x4796, 0x47ab],
    hook_roots: &[[0., -18., -5.], [-1., -18., -5.]],
    covers: RAFF_COVERS,
    ceilings: RAFF_CEILINGS,
};

fn spec(id: AircraftId) -> Option<&'static Spec> {
    match id {
        AircraftId::F31e => Some(&F31E),
        AircraftId::F31f => Some(&F31F),
        AircraftId::F31v => Some(&F31V),
        AircraftId::RafaleE => Some(&RAFE),
        AircraftId::RafaleF => Some(&RAFF),
        _ => None,
    }
}
pub(super) fn covers(id: AircraftId) -> bool {
    spec(id).is_some()
}

/// Faces outside `moving` are exactly as in the reference.
fn rest_unchanged(reference: &[Face], pose: &[Face], moving: &[&[usize]], m: &mut Metrics) {
    let skip = |a: usize| moving.iter().any(|ids| ids.contains(&a));
    let before: Vec<_> = reference.iter().filter(|f| !skip(f.address)).collect();
    let after: Vec<_> = pose.iter().filter(|f| !skip(f.address)).collect();
    if before.len() != after.len()
        || before
            .iter()
            .zip(&after)
            .any(|(a, b)| a.address != b.address || a.positions != b.positions)
    {
        m.reviewed_neutral_mismatch = true;
    }
}
/// Every vertex of the listed faces whose y equals `y` (the pinned seam)
/// stays exactly where it was.
fn seam_pin(reference: &[Face], pose: &[Face], ids: &[usize], y: f32, scale: f32, m: &mut Metrics) {
    let after = keyed(pose);
    for (key, face) in keyed(reference)
        .into_iter()
        .filter(|(k, _)| ids.contains(&k.0))
    {
        let Some(now) = after.get(&key) else {
            m.reviewed_anchor_missing = true;
            continue;
        };
        if now.positions.len() != face.positions.len() {
            m.reviewed_anchor_missing = true;
            continue;
        }
        for (a, b) in face.positions.iter().zip(&now.positions) {
            if a[1] == y {
                m.max_reviewed_anchor_gap = m.max_reviewed_anchor_gap.max(distance(*a, *b) * scale);
            }
        }
    }
}
/// The vertices of the group at its largest y (a paddle's root edge) stay.
fn root_pin(reference: &[Face], pose: &[Face], ids: &[usize], scale: f32, m: &mut Metrics) {
    let root = reference
        .iter()
        .filter(|f| ids.contains(&f.address))
        .flat_map(|f| f.positions.iter())
        .map(|p| p[1])
        .fold(f32::NEG_INFINITY, f32::max);
    seam_pin(reference, pose, ids, root, scale, m);
}

pub(super) fn check(
    id: AircraftId,
    control: Control,
    value: f64,
    geometry: (&[Face], &[Face], &[Face]),
    scale: f32,
    m: &mut Metrics,
) {
    let Some(s) = spec(id) else { return };
    let (_, reference, pose) = geometry;
    let hidden = value == 0.
        && matches!(
            control,
            Control::Gear | Control::Brake | Control::Hook | Control::Exhaust
        );
    match control {
        Control::Gear if !hidden => {
            for ids in s.gear {
                whole_panel(reference, pose, ids, scale, m);
            }
            if !s.brace.is_empty() {
                let old = group(reference, s.brace);
                let new = group(pose, s.brace);
                match midpoint_gap(&old, &new, s.brace_corners, scale) {
                    Some(gap) => m.max_reviewed_anchor_gap = m.max_reviewed_anchor_gap.max(gap),
                    None => m.reviewed_anchor_missing = true,
                }
            }
            // Gear up shows the closed plates, gear down the bay ceilings.
            let showing = |ids: &[usize]| pose.iter().filter(|f| ids.contains(&f.address)).count();
            if showing(s.covers) != 0 || showing(s.ceilings) != s.ceilings.len() {
                m.reviewed_neutral_mismatch = true;
            }
            rest_unchanged(reference, pose, s.gear_all, m);
        }
        Control::Gear => {
            let showing = |ids: &[usize]| pose.iter().filter(|f| ids.contains(&f.address)).count();
            if showing(s.covers) != s.covers.len() || showing(s.ceilings) != 0 {
                m.reviewed_neutral_mismatch = true;
            }
        }
        Control::Elevator => {
            for ids in s.canards {
                whole_panel(reference, pose, ids, scale, m);
            }
            for (ids, y) in s.seams {
                seam_pin(reference, pose, ids, *y, scale, m);
            }
            rest_unchanged(reference, pose, s.surface_moving, m);
        }
        Control::Aileron => {
            for (ids, y) in s.seams {
                seam_pin(reference, pose, ids, *y, scale, m);
            }
            rest_unchanged(reference, pose, s.surface_moving, m);
        }
        Control::Flaps => {
            for (ids, y) in s.seams {
                seam_pin(reference, pose, ids, *y, scale, m);
            }
            rest_unchanged(reference, pose, s.flap_moving, m);
        }
        Control::Rudder => {
            whole_rudder(reference, pose, s, scale, m);
            rest_unchanged(reference, pose, &[s.rudder], m);
        }
        Control::Brake if !hidden => {
            for (ids, points) in s.brakes {
                whole_panel(reference, pose, ids, scale, m);
                pin(reference, pose, ids, points, scale, m);
            }
            rest_unchanged(reference, pose, &[s.brakes[0].0, s.brakes[1].0], m);
        }
        Control::Hook if !hidden && !s.hook.is_empty() => {
            whole_panel(reference, pose, s.hook, scale, m);
            pin(reference, pose, s.hook, s.hook_roots, scale, m);
            rest_unchanged(reference, pose, &[s.hook], m);
        }
        Control::VectorPitch | Control::VectorYaw => {
            for ids in s.paddles {
                whole_panel(reference, pose, ids, scale, m);
                root_pin(reference, pose, ids, scale, m);
            }
            let paddle_ids = s.paddles.concat();
            rest_unchanged(reference, pose, &[paddle_ids.as_slice(), s.flame], m);
        }
        Control::Exhaust if !hidden => {
            seam_pin(reference, pose, s.flame, s.flame_y, scale, m);
            rest_unchanged(reference, pose, &[s.flame], m);
        }
        _ => {}
    }
}
/// The rudder is one whole surface: rigid or, for the X-31's morph, hinged
/// along its two root corners, which stay fixed.
fn whole_rudder(reference: &[Face], pose: &[Face], s: &Spec, scale: f32, m: &mut Metrics) {
    pin(reference, pose, s.rudder, s.rudder_roots, scale, m);
    if s.paddles.is_empty() {
        whole_panel(reference, pose, s.rudder, scale, m);
    }
}

/// Combined-control grids for the skins, with the base's file names and row
/// counts: the X-31 skins sweep the prototype vector pitch against yaw (25
/// poses), the Rafale skins the flap, pitch and roll (125 poses). Every pose
/// must keep each moving surface whole, its hinge or seam in place and
/// everything else at the neutral faces.
pub(super) fn combinations(
    id: AircraftId,
    airframe: &Airframe,
    neutral: &State,
    out: &Path,
) -> AppResult<Vec<String>> {
    let Some(_) = spec(id) else {
        return Ok(Vec::new());
    };
    let scale = airframe.animation_scale();
    let mut failures = Vec::new();
    let mut run = |state: &State,
                   reference: &[Face],
                   control: Control,
                   label: String,
                   row: &mut String|
     -> AppResult<Vec<Face>> {
        let pose = airframe.animation_faces(state);
        let mut m = measure(reference, &pose, scale);
        check(
            id,
            control,
            1.,
            (reference, reference, &pose),
            scale,
            &mut m,
        );
        let passed = m.finite
            && !m.reviewed_anchor_missing
            && m.max_reviewed_anchor_gap <= EPSILON
            && m.max_reviewed_skin_gap <= EPSILON
            && m.reviewed_rigid_panel_error <= EPSILON
            && !m.reviewed_neutral_mismatch
            && m.new_planar_crossings.is_empty();
        writeln!(
            row,
            "{label},{},{},{},{passed}",
            m.max_reviewed_anchor_gap, m.max_reviewed_skin_gap, m.reviewed_rigid_panel_error
        )?;
        if !passed {
            failures.push(format!("{id:?} combined {label} attachments or topology"));
        }
        Ok(pose)
    };
    if matches!(id, AircraftId::F31e | AircraftId::F31f | AircraftId::F31v) {
        let mut reference_state = neutral.clone();
        reference_state.exhaust = 1.;
        let reference = airframe.animation_faces(&reference_state);
        let mut rows =
            String::from("pitch,yaw,anchor_gap_ft,skin_gap_ft,rigid_error_ft,checks_passed\n");
        let mut poses = Vec::new();
        for pitch in [-1., -0.5, 0., 0.5, 1.] {
            for yaw in [-1., -0.5, 0., 0.5, 1.] {
                let mut state = reference_state.clone();
                state.auxiliary_rates[1] = pitch * std::f64::consts::FRAC_PI_2;
                state.auxiliary_rates[2] = yaw * std::f64::consts::FRAC_PI_2;
                let mut row = String::new();
                let pose = run(
                    &state,
                    &reference,
                    Control::VectorPitch,
                    format!("{pitch},{yaw}"),
                    &mut row,
                )?;
                rows.push_str(&row);
                poses.push(pose);
            }
        }
        fs::write(out.join("prototype-vector-combinations.csv"), rows)?;
        contact_sheet(
            &out.join("prototype-vector-combinations.ppm"),
            &reference,
            &poses,
        )?;
    } else {
        let reference = airframe.animation_faces(neutral);
        let mut rows = String::from(
            "flap,pitch,roll,anchor_gap_ft,skin_gap_ft,rigid_error_ft,checks_passed\n",
        );
        let mut poses = Vec::new();
        for flap in [0., 0.25, 0.5, 0.75, 1.] {
            for pitch in [-1., -0.5, 0., 0.5, 1.] {
                for roll in [-1., -0.5, 0., 0.5, 1.] {
                    let mut state = neutral.clone();
                    state.flaps = flap;
                    state.elevator = pitch;
                    state.aileron = roll;
                    let mut row = String::new();
                    let pose = run(
                        &state,
                        &reference,
                        Control::Elevator,
                        format!("{flap},{pitch},{roll}"),
                        &mut row,
                    )?;
                    rows.push_str(&row);
                    if [0., 1.].contains(&flap)
                        && [-1., 1.].contains(&pitch)
                        && [-1., 1.].contains(&roll)
                    {
                        poses.push(pose);
                    }
                }
            }
        }
        fs::write(out.join("flap-pitch-roll-combinations.csv"), rows)?;
        contact_sheet(
            &out.join("flap-pitch-roll-extremes.ppm"),
            &reference,
            &poses,
        )?;
    }
    Ok(failures)
}
