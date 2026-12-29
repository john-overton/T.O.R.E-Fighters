//! Reviewed RAF.SH parts with fitted hinges/control mixing, not native animation laws.
//!
//! Update (VAR-3b, 2026-12-18): the desert Rafale C (`RAFE.SH`) and the Rafale M
//! (`RAFF.SH`) are their own models of the same airframe, a foot or so off the
//! base's hinge points and at other addresses. They drive the same laws through
//! their own [`Layout`]. The Rafale M adds the arresting hook (word `0x609e`)
//! and swaps ten closed belly plates for gear-bay ceilings when the gear word
//! is set; the plates stand while the gear is up and the ceilings come with it.
use crate::{aircraft_animation::rotate, attitude::dot, flight::State};
use tore_formats::aircraft::AircraftId;
use tore_formats::shape::{Face, Shape};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Part {
    Body,
    Flame,
    Nozzle,
    BrakeLeft,
    BrakeRight,
    GearLeft,
    GearRight,
    GearNose,
    DoorLeft,
    DoorRight,
    DoorNose,
    FlapLeft,
    FlapRight,
    CanardLeft,
    CanardRight,
    Rudder,
    /// The Rafale M's closed belly plates (stand while the gear is up).
    Cover,
    /// The Rafale M's gear-bay ceilings (stand while the gear is down).
    Ceiling,
    Hook,
}

/// One shape's addresses and measured hinge numbers (shape units).
pub struct Layout {
    code: usize,
    faces: usize,
    words: &'static [usize],
    flame: (usize, usize),
    nozzle: [usize; 4],
    brake_right: [usize; 2],
    brake_left: [usize; 2],
    gear_left: [usize; 2],
    gear_right: [usize; 2],
    gear_nose: [usize; 2],
    door_left: [usize; 2],
    door_right: [usize; 2],
    door_nose: [usize; 2],
    flap_left: [usize; 2],
    flap_right: [usize; 2],
    canard_left: [usize; 2],
    canard_right: [usize; 2],
    rudder: [usize; 2],
    covers: &'static [usize],
    ceilings: &'static [usize],
    hook: &'static [usize],
    /// The plume and nozzle plane y.
    flame_y: f32,
    /// Brake panel hinge y (the front edge), x +-2, z 4.
    brake_y: f32,
    /// Main gear hinge `[x, y]` (left then right), z -7; nose wheel hinge y, z -6.
    gear_pivot: [[f32; 2]; 2],
    nose_y: f32,
    /// The nose door's top edge pivot y (x -1, z -6, axis (0, 16, 1)).
    door_nose_y: f32,
    /// Flap seam y (left, right) and the shared pivot z (x +-10).
    seam: [f32; 2],
    flap_z: f32,
    canard_y: f32,
    rudder_pivot: [f32; 3],
    rudder_axis: [f64; 3],
    /// Reviewed attachment vertices: left and right main gear, nose door.
    roots: [[[f32; 3]; 2]; 3],
    /// Hook hinge and the angle (radians) that lays it flat when stowed.
    hook_pivot: [f32; 3],
    hook_stow: f64,
}
const BASE_WORDS: [usize; 6] = [0x5b50, 0x5b56, 0x5b62, 0x5b6e, 0x5b74, 0x5b7a];
pub const BASE: Layout = Layout {
    code: 19334,
    faces: 206,
    words: &BASE_WORDS,
    flame: (0x4265, 0x44ae),
    nozzle: [0x3032, 0x3056, 0x307a, 0x3098],
    brake_right: [0x3e1e, 0x3e35],
    brake_left: [0x3ebb, 0x3ed2],
    gear_left: [0x3c50, 0x3c6f],
    gear_right: [0x3be5, 0x3c04],
    gear_nose: [0x3cbb, 0x3cda],
    door_left: [0x3b2f, 0x3b46],
    door_right: [0x3ad4, 0x3aeb],
    door_nose: [0x3b8a, 0x3ba1],
    flap_left: [0x4190, 0x41af],
    flap_right: [0x40a9, 0x40c8],
    canard_left: [0x3d81, 0x3d98],
    canard_right: [0x3d26, 0x3d3d],
    rudder: [0x3f08, 0x3f27],
    covers: &[],
    ceilings: &[],
    hook: &[],
    flame_y: -51.,
    brake_y: -3.,
    gear_pivot: [[-4., 14.545455], [4., 14.545455]],
    nose_y: 60.,
    door_nose_y: 52.,
    seam: [-23., -23.],
    flap_z: -1.,
    canard_y: 35.,
    rudder_pivot: [0., -36., 5.],
    rudder_axis: [0., -8., 25.],
    roots: [
        [[-4., 5., -7.], [-4., 15., -7.]],
        [[4., 5., -7.], [4., 15., -7.]],
        [[-1., 52., -6.], [-1., 68., -5.]],
    ],
    hook_pivot: [0.; 3],
    hook_stow: 0.,
};
/// `RAFE.SH` (the desert Rafale C): the base's parts a foot aft on the body
/// and wing, the main gear at x -6 and 5, 209 faces.
pub const DESERT: Layout = Layout {
    code: 20102,
    faces: 209,
    words: &[0x5e50, 0x5e56, 0x5e62, 0x5e6e, 0x5e74, 0x5e7a],
    flame: (0x465c, 0x486d),
    nozzle: [0x3609, 0x362d, 0x3651, 0x366f],
    brake_right: [0x41a5, 0x41bc],
    brake_left: [0x4252, 0x4269],
    gear_left: [0x3fb7, 0x3fd6],
    gear_right: [0x3f4c, 0x3f6b],
    gear_nose: [0x4022, 0x4041],
    door_left: [0x3e96, 0x3ead],
    door_right: [0x3e3b, 0x3e52],
    door_nose: [0x3ef1, 0x3f08],
    flap_left: [0x457f, 0x45a6],
    flap_right: [0x4488, 0x44af],
    canard_left: [0x40f8, 0x411f],
    canard_right: [0x408d, 0x40b4],
    rudder: [0x42af, 0x42d6],
    covers: &[],
    ceilings: &[],
    hook: &[],
    flame_y: -52.,
    brake_y: -4.,
    gear_pivot: [[-6., 13.545455], [5., 13.545455]],
    nose_y: 59.,
    door_nose_y: 51.,
    seam: [-24., -24.],
    flap_z: -2.,
    canard_y: 34.,
    rudder_pivot: [0., -37., 5.],
    rudder_axis: [0., -8., 25.],
    roots: [
        [[-6., 4., -7.], [-6., 14., -7.]],
        [[5., 4., -7.], [5., 14., -7.]],
        [[-1., 51., -6.], [-1., 67., -5.]],
    ],
    hook_pivot: [0.; 3],
    hook_stow: 0.,
};
/// `RAFF.SH` (the Rafale M): the base's gear and control layout with the
/// hook, ten belly plates swapped for ceilings, and a left flap seam a foot
/// forward of the right, 221 faces.
pub const NAVAL: Layout = Layout {
    code: 20668,
    faces: 221,
    words: &[0x6080, 0x6086, 0x6092, 0x609e, 0x60a4, 0x60aa, 0x60b0],
    flame: (0x4857, 0x4aa0),
    nozzle: [0x359f, 0x35ca, 0x3727, 0x3752],
    brake_right: [0x43c3, 0x43da],
    brake_left: [0x4460, 0x4477],
    gear_left: [0x41f5, 0x4214],
    gear_right: [0x418a, 0x41a9],
    gear_nose: [0x4260, 0x427f],
    door_left: [0x40d4, 0x40eb],
    door_right: [0x4079, 0x4090],
    door_nose: [0x412f, 0x4146],
    flap_left: [0x4705, 0x4724],
    flap_right: [0x461e, 0x463d],
    canard_left: [0x4326, 0x433d],
    canard_right: [0x42cb, 0x42e2],
    rudder: [0x44ad, 0x44c4],
    covers: &[
        0x3d32, 0x3d51, 0x3d70, 0x3d8f, 0x3dae, 0x3dcd, 0x3de8, 0x3e03, 0x3e1e, 0x3e39,
    ],
    ceilings: &[
        0x3f38, 0x3f5f, 0x3f86, 0x3fad, 0x3fd4, 0x3ffb, 0x4016, 0x4031,
    ],
    hook: &[0x4768, 0x477f, 0x4796, 0x47ab],
    flame_y: -51.,
    brake_y: -2.,
    gear_pivot: [[-4., 14.545455], [4., 14.545455]],
    nose_y: 60.,
    door_nose_y: 53.,
    seam: [-22., -23.],
    flap_z: -1.,
    canard_y: 35.,
    rudder_pivot: [0., -36., 6.],
    rudder_axis: [0., -7., 24.],
    roots: [
        [[-4., 4., -7.], [-4., 15., -7.]],
        [[4., 4., -7.], [4., 15., -7.]],
        [[-1., 53., -6.], [-1., 69., -5.]],
    ],
    hook_pivot: [0., -18., -5.],
    hook_stow: 0.502_9,
};
fn layout(id: AircraftId) -> Option<&'static Layout> {
    match id {
        AircraftId::Rafale => Some(&BASE),
        AircraftId::RafaleE => Some(&DESERT),
        AircraftId::RafaleF => Some(&NAVAL),
        _ => None,
    }
}
/// The nozzle exit faces of a Rafale family shape (the engine material and
/// the cold nozzle tint read these).
pub fn nozzle_of(id: AircraftId, address: usize) -> bool {
    layout(id).is_some_and(|l| l.nozzle.contains(&address))
}
pub fn part(address: usize) -> Part {
    part_in(&BASE, address)
}
fn part_in(l: &Layout, address: usize) -> Part {
    use Part::*;
    let pairs = [
        (l.nozzle.as_slice(), Nozzle),
        (l.brake_right.as_slice(), BrakeRight),
        (l.brake_left.as_slice(), BrakeLeft),
        (l.gear_left.as_slice(), GearLeft),
        (l.gear_right.as_slice(), GearRight),
        (l.gear_nose.as_slice(), GearNose),
        (l.door_left.as_slice(), DoorLeft),
        (l.door_right.as_slice(), DoorRight),
        (l.door_nose.as_slice(), DoorNose),
        (l.flap_left.as_slice(), FlapLeft),
        (l.flap_right.as_slice(), FlapRight),
        (l.canard_left.as_slice(), CanardLeft),
        (l.canard_right.as_slice(), CanardRight),
        (l.rudder.as_slice(), Rudder),
        (l.covers, Cover),
        (l.ceilings, Ceiling),
        (l.hook, Hook),
    ];
    if (l.flame.0..=l.flame.1).contains(&address) {
        return Flame;
    }
    pairs
        .into_iter()
        .find(|(list, _)| list.contains(&address))
        .map_or(Body, |(_, part)| part)
}
/// Guard both gear branches before applying source-address-specific geometry rules.
pub fn validate(poses: &[Shape]) -> Result<(), String> {
    validate_in(&BASE, poses)
}
fn validate_in(l: &Layout, poses: &[Shape]) -> Result<(), String> {
    use Part::*;
    for (index, pose) in poses.iter().enumerate() {
        for (group, count) in [
            (Flame, 16),
            (Nozzle, 4),
            (BrakeLeft, 2),
            (BrakeRight, 2),
            (GearLeft, index * 2),
            (GearRight, index * 2),
            (GearNose, index * 2),
            (DoorLeft, index * 2),
            (DoorRight, index * 2),
            (DoorNose, index * 2),
            (FlapLeft, 2),
            (FlapRight, 2),
            (CanardLeft, 2),
            (CanardRight, 2),
            (Rudder, 2),
            (Cover, if index == 0 { l.covers.len() } else { 0 }),
            (Ceiling, index * l.ceilings.len()),
            (Hook, index * l.hook.len()),
        ] {
            if pose
                .faces
                .iter()
                .filter(|f| part_in(l, f.address) == group)
                .count()
                != count
            {
                return Err(format!(
                    "unreviewed RAF animation group {group:?} in gear pose {index}"
                ));
            }
        }
    }
    for face in poses.iter().flat_map(|pose| &pose.faces) {
        let roots: Vec<[f32; 3]> = match part_in(l, face.address) {
            GearLeft => l.roots[0].to_vec(),
            GearRight => l.roots[1].to_vec(),
            DoorNose => l.roots[2].to_vec(),
            FlapLeft | FlapRight => {
                let seam = if part_in(l, face.address) == FlapLeft {
                    l.seam[0]
                } else {
                    l.seam[1]
                };
                if face.positions.iter().filter(|p| p[1] == seam).count() != 2 {
                    return Err("unreviewed RAF flap attachment seams".into());
                }
                Vec::new()
            }
            _ => Vec::new(),
        };
        if !roots.iter().all(|p| face.positions.contains(p)) {
            return Err(format!("unreviewed RAF attachment {:x}", face.address));
        }
    }
    Ok(())
}

pub fn animate(face: &Face, s: &State) -> Option<Face> {
    animate_in(&BASE, face, s)
}
fn animate_in(l: &Layout, face: &Face, s: &State) -> Option<Face> {
    use Part::*;
    let group = part_in(l, face.address);
    if (group == Flame && s.exhaust <= 0.)
        || (matches!(group, BrakeLeft | BrakeRight) && s.brake <= 0.)
        || (group == Hook && s.hook <= 0.)
        || (group == Ceiling && s.gear <= 0.)
        || (group == Cover && s.gear > 0.)
        || (matches!(
            group,
            GearLeft | GearRight | GearNose | DoorLeft | DoorRight | DoorNose
        ) && s.gear <= 0.)
    {
        return None;
    }
    let mut f = face.clone();
    if group == Flame {
        for p in &mut f.positions {
            p[1] = l.flame_y + (p[1] - l.flame_y) * s.exhaust as f32;
        }
        return Some(f);
    }
    let x = [1., 0., 0.];
    let y = [0., 1., 0.];
    let door = 1. - (s.gear * 4.).min(1.);
    let flap_pivot = |side: usize| [if side == 0 { -10. } else { 10. }, l.seam[side], l.flap_z];
    let (pivot, axis, angle) = match group {
        BrakeRight => ([2., l.brake_y, 4.], [6., 0., -2.], 0.85 * (1. - s.brake)),
        BrakeLeft => ([-2., l.brake_y, 4.], [6., 0., 2.], 0.85 * (1. - s.brake)),
        GearLeft => (
            [l.gear_pivot[0][0], l.gear_pivot[0][1], -7.],
            x,
            -std::f64::consts::FRAC_PI_2 * (1. - s.gear),
        ),
        GearRight => (
            [l.gear_pivot[1][0], l.gear_pivot[1][1], -7.],
            x,
            -std::f64::consts::FRAC_PI_2 * (1. - s.gear),
        ),
        GearNose => ([0., l.nose_y, -6.], x, -1.57 * (1. - s.gear)),
        DoorLeft => ([-2., 7., -7.], y, 1.57 * door),
        DoorRight => ([2., 7., -7.], y, -1.57 * door),
        DoorNose => ([-1., l.door_nose_y, -6.], [0., 16., 1.], -1.57 * door),
        FlapLeft => (
            flap_pivot(0),
            x,
            s.flaps * 0.40 - s.elevator * 0.30 + s.aileron * 0.20,
        ),
        FlapRight => (
            flap_pivot(1),
            x,
            s.flaps * 0.40 - s.elevator * 0.30 - s.aileron * 0.20,
        ),
        CanardLeft => ([-10., l.canard_y, 1.], x, s.elevator * 0.35),
        CanardRight => ([10., l.canard_y, 1.], x, s.elevator * 0.35),
        Rudder => (l.rudder_pivot, l.rudder_axis, s.rudder * 0.35),
        Hook => (l.hook_pivot, x, -l.hook_stow * (1. - s.hook)),
        _ => ([0.; 3], x, 0.),
    };
    if angle != 0. {
        let length = dot(axis, axis).sqrt();
        let axis = axis.map(|v| v / length);
        for p in &mut f.positions {
            let v = rotate(std::array::from_fn(|i| p[i] - pivot[i]), axis, angle);
            *p = std::array::from_fn(|i| pivot[i] + v[i]);
        }
        if let Some(n) = f.normal {
            let n = rotate([n[0], n[2], n[1]], axis, angle);
            f.normal = Some([n[0], n[2], n[1]]);
        }
    }
    if angle != 0. && matches!(group, FlapLeft | FlapRight) {
        let seam = l.seam[usize::from(group == FlapRight)];
        for (original, moved) in face.positions.iter().zip(&mut f.positions) {
            if original[1] == seam {
                *moved = *original;
            }
        }
        crate::aircraft_animation::update_normal(face, &mut f);
    }
    if group == GearNose {
        crate::additional_animation::turn(
            &mut f,
            [0., l.nose_y, -6.],
            [0., 0., 1.],
            -s.nosewheel_angle(),
        );
    }
    Some(f)
}

/// The rig of a Rafale family shape (the Rafale itself keeps its established
/// path in `aircraft.rs`; the desert Rafale C and the Rafale M load here).
pub struct Rig {
    layout: &'static Layout,
}
impl Rig {
    pub fn load_for(
        id: AircraftId,
        bytes: &[u8],
        mut neutral: Shape,
    ) -> crate::AppResult<(Self, Shape)> {
        let l = layout(id).ok_or("unreviewed RAF animation identity")?;
        if tore_formats::module::code(bytes)?.0.len() != l.code
            || neutral.faces.len() != l.faces
            || neutral.state_words != l.words.iter().copied().collect()
        {
            return Err("unreviewed RAF family shape layout".into());
        }
        // Neutral flap/rudder geometry stays: their nonzero branches carry
        // native arithmetic outside the reviewed grammar (as the Rafale C's).
        let mut poses = Vec::new();
        for gear in [0, 1] {
            let mut words = vec![(l.words[0], 1), (l.words[1], 1), (l.words[2], gear)];
            if !l.hook.is_empty() {
                words.push((l.words[3], gear));
            }
            poses.push(Shape::with_state(bytes, &words.into_iter().collect())?);
        }
        validate_in(l, &poses)?;
        let known: std::collections::BTreeSet<_> =
            neutral.faces.iter().map(|f| f.address).collect();
        for face in poses.remove(1).faces {
            if !known.contains(&face.address) {
                neutral.faces.push(face);
            }
        }
        Ok((Self { layout: l }, neutral))
    }
    pub fn flame(&self, address: usize) -> bool {
        part_in(self.layout, address) == Part::Flame
    }
    pub fn animate(&self, source: &Face, s: &State) -> Option<Face> {
        animate_in(self.layout, source, s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn face(address: usize, positions: Vec<[f32; 3]>) -> Face {
        let n = positions.len();
        Face {
            address,
            positions,
            colors: vec![12; n],
            uv: vec![],
            texture: String::new(),
            subtype: 0,
            normal: Some([0., 1., 0.]),
            fog: Default::default(),
        }
    }
    #[test]
    fn main_cards_keep_their_side_and_painted_fore_attachment() {
        let mut s = State::new(&tore_world::test_support::profile(), [0.; 3]).unwrap();
        for (address, x) in [(0x3c50, -4.), (0x3be5, 4.)] {
            let source = face(
                address,
                vec![
                    [x, 14.545455, -7.],
                    [x, 7., -7.],
                    [x, 7., -16.],
                    [x, 14.545455, -16.],
                ],
            );
            for step in 1..=400 {
                s.gear = step as f64 / 400.;
                let moved = animate(&source, &s).unwrap();
                assert_eq!(moved.positions[0], source.positions[0]);
                assert!(moved.positions.iter().all(|p| p[0] == x));
                assert!(!crate::aircraft_animation_probe::planar_crossing(
                    &moved, 1.
                ));
            }
        }
    }
    #[test]
    fn thick_flap_fronts_stay_fixed_through_all_mixed_commands() {
        let source = face(
            0x40a9,
            vec![
                [11., -23., 0.],
                [51., -23., -1.],
                [51., -29., -2.],
                [11., -30., -2.],
            ],
        );
        let mut s = State::new(&tore_world::test_support::profile(), [0.; 3]).unwrap();
        for flap in [0., 0.5, 1.] {
            for pitch in [-1., 0., 1.] {
                for roll in [-1., 0., 1.] {
                    s.flaps = flap;
                    s.elevator = pitch;
                    s.aileron = roll;
                    let moved = animate(&source, &s).unwrap();
                    assert_eq!(&moved.positions[..2], &source.positions[..2]);
                    assert!(!crate::aircraft_animation_probe::planar_crossing(
                        &moved, 1.
                    ));
                    assert!(moved.normal.unwrap().iter().all(|v| v.is_finite()));
                }
            }
        }
    }
    /// VAR-3b (2026-12-18): the three layouts name the same parts, once each.
    #[test]
    fn every_layout_names_the_same_parts_once() {
        for (id, l) in [
            (AircraftId::Rafale, &BASE),
            (AircraftId::RafaleE, &DESERT),
            (AircraftId::RafaleF, &NAVAL),
        ] {
            assert_eq!(layout(id).unwrap().code, l.code, "{id:?}");
            let mut all: Vec<usize> = [
                &l.nozzle[..],
                &l.brake_right,
                &l.brake_left,
                &l.gear_left,
                &l.gear_right,
                &l.gear_nose,
                &l.door_left,
                &l.door_right,
                &l.door_nose,
                &l.flap_left,
                &l.flap_right,
                &l.canard_left,
                &l.canard_right,
                &l.rudder,
                l.covers,
                l.ceilings,
                l.hook,
            ]
            .concat();
            let total = all.len();
            all.sort_unstable();
            all.dedup();
            assert_eq!(all.len(), total, "{id:?} repeats an address");
            assert_eq!(l.words.len(), if l.hook.is_empty() { 6 } else { 7 });
            assert!(nozzle_of(id, l.nozzle[0]) && !nozzle_of(id, 0));
        }
        // Only the Rafale M has a hook and swaps its belly plates.
        assert!(BASE.hook.is_empty() && DESERT.hook.is_empty() && !NAVAL.hook.is_empty());
        assert_eq!((NAVAL.covers.len(), NAVAL.ceilings.len()), (10, 8));
    }
    #[test]
    fn the_hook_hangs_from_its_hinge_stows_upward_and_is_hidden_when_stowed() {
        let hook = face(
            NAVAL.hook[0],
            vec![
                [0., -18., -5.],
                [-1., -18., -5.],
                [-1., -38., -16.],
                [0., -38., -16.],
            ],
        );
        let mut s = State::new(&tore_world::test_support::profile(), [0.; 3]).unwrap();
        s.hook = 0.;
        assert!(animate_in(&NAVAL, &hook, &s).is_none());
        s.hook = 1.;
        assert_eq!(
            animate_in(&NAVAL, &hook, &s).unwrap().positions,
            hook.positions
        );
        let mut lowest = f32::NEG_INFINITY;
        for step in (1..100).rev() {
            s.hook = f64::from(step) / 100.;
            let moved = animate_in(&NAVAL, &hook, &s).unwrap();
            // Hinge fixed, rigid, and rising as it stows.
            assert_eq!(moved.positions[0], hook.positions[0]);
            assert!((moved.positions[2][1] - moved.positions[0][1]).is_finite());
            let low = moved
                .positions
                .iter()
                .map(|p| p[2])
                .fold(f32::INFINITY, f32::min);
            assert!(low >= lowest - 1e-4 || lowest == f32::NEG_INFINITY || step == 99);
            lowest = lowest.max(low);
            let d = |a: [f32; 3], b: [f32; 3]| {
                (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt()
            };
            for i in 0..4 {
                for j in i + 1..4 {
                    assert!(
                        (d(moved.positions[i], moved.positions[j])
                            - d(hook.positions[i], hook.positions[j]))
                        .abs()
                            < 1e-3
                    );
                }
            }
        }
        s.hook = 0.01;
        let flat = animate_in(&NAVAL, &hook, &s).unwrap();
        assert!(flat.positions[2][2] > hook.positions[2][2] + 8.);
    }
    #[test]
    fn belly_plates_stand_only_while_the_gear_is_up_and_ceilings_while_it_is_down() {
        let plate = face(
            NAVAL.covers[0],
            vec![[-9., 8., -6.], [-4., 8., -7.], [-4., 33., -7.]],
        );
        let ceiling = face(NAVAL.ceilings[0], plate.positions.clone());
        let mut s = State::new(&tore_world::test_support::profile(), [0.; 3]).unwrap();
        for gear in [0., 0.001, 1.] {
            s.gear = gear;
            assert_eq!(animate_in(&NAVAL, &plate, &s).is_some(), gear == 0.);
            assert_eq!(animate_in(&NAVAL, &ceiling, &s).is_some(), gear > 0.);
        }
    }
    #[test]
    fn the_rafale_m_pins_each_flap_seam_at_its_own_y() {
        let mut s = State::new(&tore_world::test_support::profile(), [0.; 3]).unwrap();
        s.flaps = 1.;
        s.elevator = 0.5;
        for (address, x, seam) in [
            (NAVAL.flap_left[0], -10., -22.),
            (NAVAL.flap_right[0], 10., -23.),
        ] {
            let source = face(
                address,
                vec![
                    [x, seam, 0.],
                    [x * 5., seam, -1.],
                    [x * 5., seam - 6., -2.],
                    [x, seam - 8., -2.],
                ],
            );
            let moved = animate_in(&NAVAL, &source, &s).unwrap();
            assert_eq!(&moved.positions[..2], &source.positions[..2]);
            assert_ne!(moved.positions[3], source.positions[3]);
        }
        // The desert shape's plume pivots at its own plane.
        let plume = face(
            DESERT.flame.0,
            vec![[0., -52., 0.], [0., -83., 0.], [1., -83., 0.]],
        );
        s.exhaust = 0.5;
        let moved = animate_in(&DESERT, &plume, &s).unwrap();
        assert_eq!(moved.positions[0][1], -52.);
        assert_eq!(moved.positions[1][1], -67.5);
    }
}
