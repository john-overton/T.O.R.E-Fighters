//! Reviewed shape branches with fitted continuous device motion.
//! See docs/spec/variety-animation.md. No imported code executes.
use crate::{AppResult, flight::State};
use std::collections::{BTreeMap, BTreeSet};
use tore_formats::{
    aircraft::AircraftId as Id,
    shape::{Face, Shape},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Gear,
    Flame,
    Brake,
    Hook,
    Rudder,
}
struct Spec {
    code: usize,
    faces: usize,
    words: &'static [usize],
    branches: &'static [(usize, Part, usize)],
    scale: f32,
}
fn specification(id: Id) -> Option<Spec> {
    let (code, faces, words, branches, scale): (_, _, &[usize], &[(usize, Part, usize)], _) =
        match rig_identity(id.source()) {
            Id::C130 => (10812, 144, &[0x3a30], &[(0x3a30, Part::Gear, 6)], 2. / 3.),
            Id::Ac130 => (19666, 339, &[0x5cc0], &[(0x5cc0, Part::Gear, 8)], 2. / 3.),
            Id::E3 => (
                26794,
                296,
                &[0x7880, 0x7886, 0x7892, 0x7898, 0x789e],
                &[(0x7886, Part::Gear, 11), (0x789e, Part::Rudder, 2)],
                2. / 3.,
            ),
            Id::Il76 => (
                28644,
                309,
                &[0x7fc0, 0x7fc6, 0x7fcc, 0x7fd2],
                &[(0x7fc6, Part::Gear, 20)],
                2. / 3.,
            ),
            Id::E2 => (
                29258,
                345,
                &[0x8220, 0x8226, 0x8232, 0x8238, 0x823e],
                &[(0x8226, Part::Gear, 10), (0x8232, Part::Hook, 2)],
                2. / 3.,
            ),
            Id::Av8 => (
                18014,
                270,
                &[0x5640, 0x564c, 0x5652],
                &[(0x5640, Part::Gear, 8)],
                1. / 3.,
            ),
            Id::Yak141 => (
                21134,
                308,
                &[0x6270, 0x627c, 0x6282],
                &[(0x6270, Part::Gear, 4)],
                1. / 3.,
            ),
            Id::V22 => (
                17204,
                160,
                &[0x5310, 0x531c, 0x5322],
                &[(0x5310, Part::Gear, 12)],
                1. / 3.,
            ),
            Id::Ah64 => (20460, 370, &[], &[], 1. / 3.),
            Id::Mi24 => (
                24994,
                387,
                &[0x7190, 0x7196],
                &[(0x7196, Part::Gear, 6)],
                1. / 3.,
            ),
            Id::Ch47 => (18329, 231, &[], &[], 1. / 3.),
            Id::Mig17 => (
                20602,
                273,
                &[0x6050, 0x6056, 0x605c, 0x6068, 0x606e],
                &[
                    (0x6050, Part::Flame, 5),
                    (0x6056, Part::Brake, 10),
                    (0x605c, Part::Gear, 22),
                ],
                1. / 3.,
            ),
            Id::F4B | Id::F4J => (
                25222,
                309,
                &[0x7250, 0x7256, 0x725c, 0x7268, 0x726e, 0x7274, 0x727a],
                &[
                    (0x7250, Part::Flame, 16),
                    (0x7256, Part::Brake, 6),
                    (0x725c, Part::Gear, 22),
                    (0x7268, Part::Hook, 2),
                    (0x727a, Part::Rudder, 2),
                ],
                1. / 3.,
            ),
            Id::F4E => (
                20000,
                213,
                &[0x5df0, 0x5df6, 0x5dfc, 0x5e08, 0x5e0e, 0x5e14],
                &[
                    (0x5df0, Part::Flame, 8),
                    (0x5df6, Part::Brake, 2),
                    (0x5dfc, Part::Gear, 6),
                    (0x5e14, Part::Rudder, 2),
                ],
                1. / 3.,
            ),
            Id::F4G => (
                21456,
                233,
                &[0x63a0, 0x63a6, 0x63ac, 0x63b8, 0x63be, 0x63c4],
                &[
                    (0x63a0, Part::Flame, 8),
                    (0x63a6, Part::Brake, 2),
                    (0x63ac, Part::Gear, 6),
                    (0x63c4, Part::Rudder, 2),
                ],
                1. / 3.,
            ),
            Id::A7 => (
                23270,
                261,
                &[0x6ab0, 0x6ab6, 0x6abc, 0x6ac8, 0x6ace, 0x6ad4, 0x6ada],
                &[
                    (0x6ab0, Part::Flame, 4),
                    (0x6ab6, Part::Brake, 10),
                    (0x6abc, Part::Gear, 26),
                    (0x6ac8, Part::Hook, 2),
                    (0x6ada, Part::Rudder, 2),
                ],
                1. / 3.,
            ),
            Id::F15 => (
                30762,
                346,
                &[0x8800, 0x8806, 0x880c, 0x8818, 0x881e],
                &[
                    (0x8800, Part::Flame, 8),
                    (0x8806, Part::Brake, 4),
                    (0x880c, Part::Gear, 22),
                ],
                1. / 3.,
            ),
            Id::F16A | Id::F16C => (
                31488,
                356,
                &[0x8ad0, 0x8ad6, 0x8adc, 0x8ae8, 0x8aee, 0x8af4],
                &[
                    (0x8ad0, Part::Flame, 6),
                    (0x8ad6, Part::Brake, 8),
                    (0x8adc, Part::Gear, 25),
                    (0x8af4, Part::Rudder, 2),
                ],
                1. / 3.,
            ),
            Id::F104 => (
                28374,
                297,
                &[0x7ea0, 0x7ea6, 0x7eac, 0x7eb8, 0x7ebe, 0x7ec4, 0x7eca],
                &[
                    (0x7ea0, Part::Flame, 4),
                    (0x7ea6, Part::Brake, 8),
                    (0x7eac, Part::Gear, 24),
                    (0x7eb8, Part::Hook, 2),
                    (0x7eca, Part::Rudder, 2),
                ],
                1. / 3.,
            ),
            Id::A10 => (
                19854,
                303,
                &[0x5d70, 0x5d7c, 0x5d82],
                &[(0x5d70, Part::Gear, 20)],
                1. / 3.,
            ),
            Id::B747 => (
                31108,
                373,
                &[0x8960, 0x896c, 0x8972, 0x8978],
                &[(0x8960, Part::Gear, 36), (0x8978, Part::Rudder, 2)],
                2. / 3.,
            ),
            Id::A310 => (
                20868,
                248,
                &[0x6160, 0x616c, 0x6172, 0x6178],
                &[(0x6160, Part::Gear, 14), (0x6178, Part::Rudder, 2)],
                2. / 3.,
            ),
            // MIG25.SH: five state words. M25-4 loads it through its own
            // `mig25_animation` rig, which owns the control surfaces, the rigid
            // gear, the dorsal airbrake and the afterburner plume. Only the shape
            // scale and words are still read here (docs/formats/aircraft-variety.md,
            // "MiG-25 source review"; docs/spec/variety-animation.md).
            Id::Mig25 => (
                26154,
                320,
                &[0x7600, 0x7606, 0x760c, 0x7618, 0x761e],
                &[(0x760c, Part::Gear, 12)],
                1. / 3.,
            ),
            // MIG31.SH: six state words. M31-3 loads it through its own
            // `mig31_animation` rig, which owns the control surfaces and the
            // device words. The gear word 0x612c adds its faces and the rudder
            // word 0x6144 swaps the fin rear quads
            // (docs/formats/aircraft-variety.md, "MiG-31 source review").
            // M31-4 maps the afterburner plume (0x6120) and the airbrake
            // (0x6126) in that rig; the generic branch list only needs the gear.
            Id::Mig31 => (
                20816,
                214,
                &[0x6120, 0x6126, 0x612c, 0x6138, 0x613e, 0x6144],
                &[(0x612c, Part::Gear, 12)],
                1. / 3.,
            ),
            // M20.SH: six state words, 18,624 CODE bytes, 206 runtime faces.
            // M2K-3 and M2K-4 load it through its own `m2000_animation` rig,
            // which owns the elevons, the rudder, the three rigid gear plates
            // (word 0x589c adds 6 faces), the dorsal airbrake plate (0x5896)
            // and the plume (0x5890). The flap words (0x58a8, 0x58ae) and the
            // rudder word (0x58b4) are pinned but never set;
            // docs/formats/aircraft-variety.md, "Mirage 2000 source
            // review (2026-11-09)" and docs/spec/variety-animation.md,
            // "Mirage 2000 control fit".
            // The shape is scaled per axis at load (M2K-2, `axis_scale`): the
            // rig parses with `.scaled(axis_scale(id))` and scales any
            // shape-unit hinge point with
            // `tore_formats::aircraft::scale::scale_point`.
            Id::M2000 => (
                18624,
                206,
                &[0x5890, 0x5896, 0x589c, 0x58a8, 0x58ae, 0x58b4],
                &[(0x589c, Part::Gear, 6)],
                1. / 3.,
            ),
            // Batch 5 interim rig specs (B5-1, 2026-11-10): each shape's exact
            // CODE size, runtime face count and state words from the source
            // reviews (docs/formats/aircraft-variety.md, the five 2026-11-10
            // reviews). Only the gear word is mapped; the other words are
            // pinned and unmapped, so each aircraft loads with the shared
            // fitted gear law until its own rig slice (X-3, X-4).
            // F15E.SH: five words, gear 0x80cc adds 18 faces. F15E-4 and F15E-3
            // load it through its own `f15e_animation` rig (gear, speed brake,
            // plumes, stabilators, ailerons, flaps); this entry still gives the
            // load-time layout, the shape scale and `supported`.
            Id::F15E => (
                28906,
                350,
                &[0x80c0, 0x80c6, 0x80cc, 0x80d8, 0x80de],
                &[(0x80cc, Part::Gear, 18)],
                1. / 3.,
            ),
            // GRI.SH: six words, gear 0x808c adds 22 faces. GRI-4 loads it
            // through its own `gripen_animation` rig (canards, elevons, rudder,
            // gear, airbrakes, plume); this row only supplies the shape scale
            // and the pinned words.
            Id::Gripen => (
                28848,
                383,
                &[0x8080, 0x8086, 0x808c, 0x8098, 0x809e, 0x80a4],
                &[(0x808c, Part::Gear, 22)],
                1. / 3.,
            ),
            // F5E.SH: six words, gear 0x63cc adds 6 faces (three plates). F5E-3
            // and F5E-4 load it through its own `f5e_animation` rig (surfaces,
            // gear, speed brake, plume); this entry gives the load-time layout,
            // the scale and `supported`.
            Id::F5E => (
                21488,
                253,
                &[0x63c0, 0x63c6, 0x63cc, 0x63d8, 0x63de, 0x63e4],
                &[(0x63cc, Part::Gear, 6)],
                1. / 3.,
            ),
            // TOR.SH: six words, gear 0x7dcc adds 26 faces. The shape header
            // scale is 2, so the shape draws at 2/3 ft a unit (interim, agent
            // decision 2026-11-10, pending John, batch decision round; the
            // Tornado review measures it true size within 3 percent at 2/3).
            // Update (TOR-3, 2026-11-10): the Tornado loads through its own
            // `tornado_animation` rig (swing wing, tailerons, flap strips,
            // rudder, interim gear rise); this row only pins the layout.
            // Update (TOR-4, 2026-11-10): the same rig now owns the gear (three
            // rigid pieces), the two airbrake plates and the two plumes.
            Id::Tornado => (
                28150,
                287,
                &[0x7dc0, 0x7dc6, 0x7dcc, 0x7dd8, 0x7dde, 0x7de4],
                &[(0x7dcc, Part::Gear, 26)],
                2. / 3.,
            ),
            // MF1.SH: six words, gear 0x5adc adds 6 faces (the parked word).
            // MF1-3 and MF1-4 load it through its own `mf1_animation` rig,
            // which owns the tailplane, the two outboard trailing-edge
            // (aileron) panels, the rudder, the three rigid gear plates, the
            // dorsal airbrake plate (0x5ad6) and the plume (0x5ad0); the
            // shared groups are no longer used for it. The flap-slot words
            // (0x5ae8, 0x5aee) and the rudder word (0x5af4) are pinned but
            // never set; docs/spec/variety-animation.md, "Mirage F1 control
            // fit" and "Mirage F1 gear, airbrake and plume fit".
            Id::Mf1 => (
                19200,
                236,
                &[0x5ad0, 0x5ad6, 0x5adc, 0x5ae8, 0x5aee, 0x5af4],
                &[(0x5adc, Part::Gear, 6)],
                1. / 3.,
            ),
            // Bomber batch A interim rig specs (BMB-A1, 2026-11-15): each
            // shape's exact CODE size, runtime face count and state words
            // from the source reviews (docs/formats/aircraft-variety.md, the
            // three 2026-11-15 reviews). Only the gear word is mapped; the
            // other words are pinned and unmapped, so each aircraft loads
            // with the shared fitted gear law until its own rig slice.
            // B52.SH: five words, gear 0x7a26 adds 32 faces (four trucks and
            // two outriggers); the shape header scale is 2, so it draws at
            // 2/3 ft a unit (decision 6, John 2026-11-15). Update (B52-3 and
            // B52-4, 2026-11-15): the B-52 loads through its own
            // `b52_animation` rig (stabilizer, flap wedges, rudder, trucks and
            // outriggers; B52-5 the fitted bay and doors); this row pins the layout, the
            // scale and `supported`.
            Id::B52 => (
                27204,
                271,
                &[0x7a20, 0x7a26, 0x7a2c, 0x7a32, 0x7a38],
                &[(0x7a26, Part::Gear, 32)],
                2. / 3.,
            ),
            // B2.SH: three words, gear 0x648c adds 14 faces. It loads only
            // with the reader's signed jl/jg state guards (BMB-A1). Update
            // (B2-3 and B2-4, 2026-11-15): the B-2 loads through its own
            // `b2_animation` rig (elevons, drag rudders and speed brake, gear,
            // bay doors, B2-5); this row pins the layout, the scale and
            // `supported`.
            Id::B2 => (
                21668,
                268,
                &[0x6486, 0x648c, 0x6498],
                &[(0x648c, Part::Gear, 14)],
                1. / 3.,
            ),
            // F117.SH: two words, gear 0x4c5c adds 31 faces. F117-3 and F117-4
            // load it through its own `f117_animation` rig (the two whole
            // ruddervator assemblies, the rigid gear with its doors and the
            // interim bay-open pose, word 0x4c56); this row still gives the
            // load-time layout, the shape scale and `supported`. The elevons are
            // unrigged (no elevon faces) and no plume or airbrake word exists.
            Id::F117 => (
                15470,
                207,
                &[0x4c56, 0x4c5c],
                &[(0x4c5c, Part::Gear, 31)],
                1. / 3.,
            ),
            // Bomber batch B interim rig specs (BMB-B1, 2026-11-15): each
            // shape's exact CODE size, runtime face count and state words
            // from the source reviews (docs/formats/aircraft-variety.md, the
            // three 2026-11-15 batch B reviews). Only the gear word is
            // mapped; the other words are pinned and unmapped, so each
            // aircraft loads with the shared fitted gear law until its own
            // rig slice.
            // B1.SH: seven words (flames 0x7b10, bay walls 0x7b16, spoilers
            // 0x7b1c, gear 0x7b22, flaps 0x7b2e and 0x7b34, rudder 0x7b3a),
            // gear adds 12 faces; header exponent 10, so 4/3 ft a unit.
            // Update (B1B-3, 2026-11-15): the B-1B loads through its own
            // `b1b_animation` rig (swing wing, tailerons, rudder, spoilers,
            // gear, interim bay walls, plumes); this row pins the layout, the
            // scale and `supported`.
            Id::B1b => (
                27468,
                314,
                &[0x7b10, 0x7b16, 0x7b1c, 0x7b22, 0x7b2e, 0x7b34, 0x7b3a],
                &[(0x7b22, Part::Gear, 12)],
                4. / 3.,
            ),
            // TU160.SH: six words (flames 0x7ff0, keel plates 0x7ffc, gear
            // 0x8002, flaps 0x800e and 0x8014, rudder strip 0x801a), gear
            // adds 12 faces; header exponent 11, so 8/3 ft a unit. Update
            // (T160-3, 2026-11-15): the Tu-160 loads through its own
            // `tu160_animation` rig (swing wing, tailplane, rudder strip,
            // flap strips, keel plates, gear, plumes); this row pins the
            // layout, the scale and `supported`.
            Id::Tu160 => (
                28716,
                316,
                &[0x7ff0, 0x7ffc, 0x8002, 0x800e, 0x8014, 0x801a],
                &[(0x8002, Part::Gear, 12)],
                8. / 3.,
            ),
            // F111.SH: six words (flames 0x7240, dorsal panels 0x7246, gear
            // 0x724c, flaps 0x7258 and 0x725e, rudder 0x7264), gear adds 22
            // faces (nose 6, mains 16); header exponent 9, so 2/3 ft a unit
            // (the per-axis real-size fit applies through the shape's axis
            // scale, not here). Update (F111-3, 2026-11-15): the F-111F loads
            // through its own `f111_animation` rig (swing wing, tailerons,
            // flap strips, rudder, gear, dorsal speed brake, plumes); this row
            // pins the layout, the scale and `supported`.
            Id::F111 => (
                25206,
                254,
                &[0x7240, 0x7246, 0x724c, 0x7258, 0x725e, 0x7264],
                &[(0x724c, Part::Gear, 22)],
                2. / 3.,
            ),
            // Bomber batch C interim rig specs (BMB-C1, 2026-11-15): each
            // shape's exact CODE size, runtime face count and state words
            // from the source reviews (docs/formats/aircraft-variety.md, the
            // three 2026-11-15 batch C reviews). Only the gear word is
            // mapped; the other words are pinned and unmapped, so each
            // aircraft loads with the shared fitted gear law until its own
            // rig slice.
            // TU26.SH: six words (flames 0x7880, plates 0x788c, gear 0x7892,
            // flap strips 0x789e and 0x78a4, rudder 0x78aa), gear adds 12
            // faces; header exponent 10, so 4/3 ft a unit.
            Id::Tu26 => (
                26812,
                310,
                &[0x7880, 0x788c, 0x7892, 0x789e, 0x78a4, 0x78aa],
                &[(0x7892, Part::Gear, 12)],
                4. / 3.,
            ),
            // TU95.SH: one word (gear 0x33b0, six wheel plates; the four
            // propeller discs are not a state word); header exponent 9, so
            // 2/3 ft a unit. Update (T95-2 and T95-3, 2026-11-15): the Tu-95
            // loads through its own `tu95_animation` rig (tailplane, rudder,
            // gear); the discs spin through `variety_rotors`. This row pins the
            // layout, the scale and `supported`.
            Id::Tu95 => (9148, 155, &[0x33b0], &[(0x33b0, Part::Gear, 6)], 2. / 3.),
            // SU34.SH: five words (afterburner plume 0x67c0, airbrake 0x67c6,
            // gear 0x67cc, flaps 0x67d8 and 0x67de, the Su-35's layout), gear
            // adds 8 faces; header exponent 8, so 1/3 ft a unit. Update
            // (SU34-3, 2026-11-15): the Su-34 loads through its own
            // `su34_animation` rig (the Su-35's laws on its own faces); this
            // row pins the layout, the scale and `supported`.
            Id::Su34 => (
                22506,
                321,
                &[0x67c0, 0x67c6, 0x67cc, 0x67d8, 0x67de],
                &[(0x67cc, Part::Gear, 8)],
                1. / 3.,
            ),
            // The variants batch (VAR-1, 2026-12-18): interim rig specs for the
            // thirteen aircraft with their own shape, measured on the sixteen
            // records' shapes (`shape_inspect`, the exact CODE size, runtime
            // face count and state words), like the batch 5 and bomber rows
            // above. Only the gear word is mapped, so each loads with the
            // shared fitted gear law until its own rig slice (VAR-3). The
            // header exponent of all thirteen is 8, so the scale is 1/3 ft a
            // unit. The F-15J and A-7A share their base's shape and rig
            // (`rig_identity`), and the F/A-18C the Hornet rig.
            // Update (VAR-3a, 2026-12-18): F16E, F16F, F5EE, F5EV and M2000E now
            // load their bases' full rigs through `variant_rebase` (the same rig
            // code on the sibling's own faces); these rows keep the layout, the
            // scale and `supported`.
            // F16E.SH, F16F.SH: six words as `F16.SH` (flames, airbrake, gear,
            // flaps, rudder), gear adds 25 faces.
            Id::F16e => (
                32176,
                357,
                &[0x8d80, 0x8d86, 0x8d8c, 0x8d98, 0x8d9e, 0x8da4],
                &[(0x8d8c, Part::Gear, 25)],
                1. / 3.,
            ),
            Id::F16f => (
                30432,
                356,
                &[0x86b0, 0x86b6, 0x86bc, 0x86c8, 0x86ce, 0x86d4],
                &[(0x86bc, Part::Gear, 25)],
                1. / 3.,
            ),
            // F31E.SH, F31F.SH, F31V.SH: six words as `F31.SH`. The gear word of
            // the desert and snow shapes adds 24 faces and swaps out two (the
            // generic rig keeps those two as the closed gear's faces); the
            // forest shape's adds 22 and removes none.
            Id::F31e => (
                21702,
                193,
                &[0x6490, 0x6496, 0x64a2, 0x64ae, 0x64b4, 0x64ba],
                &[(0x64a2, Part::Gear, 24)],
                1. / 3.,
            ),
            Id::F31f => (
                20262,
                197,
                &[0x5ef0, 0x5ef6, 0x5f02, 0x5f0e, 0x5f14, 0x5f1a],
                &[(0x5f02, Part::Gear, 22)],
                1. / 3.,
            ),
            Id::F31v => (
                21670,
                204,
                &[0x6470, 0x6476, 0x6482, 0x648e, 0x6494, 0x649a],
                &[(0x6482, Part::Gear, 24)],
                1. / 3.,
            ),
            // F5EE.SH, F5EV.SH: six words as `F5E.SH`, gear adds 6 faces (three
            // plates).
            Id::F5ee => (
                21440,
                253,
                &[0x6390, 0x6396, 0x639c, 0x63a8, 0x63ae, 0x63b4],
                &[(0x639c, Part::Gear, 6)],
                1. / 3.,
            ),
            Id::F5ev => (
                20848,
                253,
                &[0x6140, 0x6146, 0x614c, 0x6158, 0x615e, 0x6164],
                &[(0x614c, Part::Gear, 6)],
                1. / 3.,
            ),
            // M20E.SH: six words as `M20.SH`, gear adds 6 faces. The Mirage
            // 2000's per-axis shape scale applies through `axis_scale`.
            Id::M2000e => (
                18768,
                221,
                &[0x5920, 0x5926, 0x592c, 0x5938, 0x593e, 0x5944],
                &[(0x592c, Part::Gear, 6)],
                1. / 3.,
            ),
            // RAFE.SH: six words as `RAF.SH`, gear 0x5e62 adds 12 faces.
            // RAFF.SH: seven words, gear 0x6092 adds 20 faces and swaps out ten
            // (the carrier gear; the closed gear's faces stay as the shared
            // closed group).
            Id::RafaleE => (
                20102,
                209,
                &[0x5e50, 0x5e56, 0x5e62, 0x5e6e, 0x5e74, 0x5e7a],
                &[(0x5e62, Part::Gear, 12)],
                1. / 3.,
            ),
            Id::RafaleF => (
                20668,
                221,
                &[0x6080, 0x6086, 0x6092, 0x609e, 0x60a4, 0x60aa, 0x60b0],
                &[(0x6092, Part::Gear, 20)],
                1. / 3.,
            ),
            // SU35B.SH: five words as `SU35.SH` (plume, airbrake, gear, two
            // flap words), gear adds 18 faces.
            // Update (VAR-3c, 2026-12-18): the three sibling rows below now only
            // pin the layout, the scale and `supported`; the rigs are
            // `su35b_animation`, `su27v_animation` and `mig29v_animation`.
            Id::Su35b => (
                27418,
                332,
                &[0x7af0, 0x7af6, 0x7afc, 0x7b08, 0x7b0e],
                &[(0x7afc, Part::Gear, 18)],
                1. / 3.,
            ),
            // SU27V.SH: six words as `SU27.SH`, gear adds 8 faces.
            Id::Su27v => (
                12800,
                146,
                &[0x41d0, 0x41d6, 0x41dc, 0x41e8, 0x41ee, 0x41f4],
                &[(0x41dc, Part::Gear, 8)],
                1. / 3.,
            ),
            // MIG2V.SH: two words only, the afterburner plume 0x38b0 (adds 16
            // faces) and the gear 0x38b6 (adds 6: the nose plate and the two
            // main plates).
            Id::Mig29v => (
                10434,
                121,
                &[0x38b0, 0x38b6],
                &[(0x38b6, Part::Gear, 6)],
                1. / 3.,
            ),
            _ => return None,
        };
    Some(Spec {
        code,
        faces,
        words,
        branches,
        scale,
    })
}

/// `id`'s per-axis shape scale (x right, y forward, z up) as the `f32` the
/// shape vertices use ([`tore_formats::aircraft::scale`]).
pub fn axis_scale(id: Id) -> [f32; 3] {
    tore_formats::aircraft::scale::shape_axis_scale_f32(id)
}

pub fn supported(id: Id) -> bool {
    specification(id).is_some()
        || matches!(
            id,
            Id::A4E
                | Id::F14
                | Id::X31
                | Id::Mig23
                | Id::F22
                | Id::F22n
                | Id::Faxx
                | Id::Mig29
                | Id::Su25
                | Id::Su27
                | Id::Su35
                | Id::Mig21
        )
}

#[derive(Clone, Copy)]
struct Group {
    part: Part,
    min: [f32; 3],
    max: [f32; 3],
    closed: bool,
}
enum SpecificRig {
    A4E(crate::a4e_animation::Rig),
    A7(crate::a7_animation::Rig),
    A10(crate::a10_animation::Rig),
    Av8(crate::av8_animation::Rig),
    Awacs(crate::awacs_animation::Rig),
    B747(crate::b747_animation::Rig),
    Yak141(crate::yak141_animation::Rig),
    V22(crate::v22_animation::Rig),
    Il76(crate::il76_animation::Rig),
    E2(crate::e2_animation::Rig),
    Mig29(crate::mig29_animation::Rig),
    Mig21(crate::mig21_animation::Rig),
    Mig23(crate::mig23_animation::Rig),
    X31(crate::x31_animation::Rig),
    Su25(crate::su25_animation::Rig),
    Su27(crate::su27_animation::Rig),
    Su35(crate::su35_animation::Rig),
    /// VAR-3c (2026-12-18): the sibling shapes' own rigs.
    Su35b(crate::su35b_animation::Rig),
    Su27v(crate::su27v_animation::Rig),
    Mig29v(crate::mig29v_animation::Rig),
    A310(crate::a310_animation::Rig),
    C130(crate::c130_animation::Rig),
    Ac130(crate::ac130_animation::Rig),
    F4(Box<crate::f4_animation::Rig>),
    F22(crate::f22_animation::Rig),
    F14(crate::f14_animation::Rig),
    F15(crate::f15_animation::Rig),
    F16(crate::f16_animation::Rig),
    F104(crate::f104_animation::Rig),
    Mig17(crate::mig17_animation::Rig),
    Mi24(crate::mi24_animation::Rig),
    Mig25(crate::mig25_animation::Rig),
    Mig31(crate::mig31_animation::Rig),
    M2000(crate::m2000_animation::Rig),
    F15E(crate::f15e_animation::Rig),
    Gripen(crate::gripen_animation::Rig),
    /// F5E-3 and F5E-4: the control surfaces, the gear, the speed brake and
    /// the plume.
    F5E(crate::f5e_animation::Rig),
    /// MF1-3 and MF1-4: the control surfaces, the gear, the airbrake and the
    /// plume.
    Mf1(crate::mf1_animation::Rig),
    Tornado(crate::tornado_animation::Rig),
    /// B52-3 and B52-4: the stabilizer, flaps, rudder, gear and the interim bay.
    B52(crate::b52_animation::Rig),
    /// T95-2 and T95-3: the tailplane, the rudder and the gear plates (the
    /// propeller discs turn through `variety_rotors`).
    Tu95(crate::tu95_animation::Rig),
    /// B2-3 and B2-4: the elevons, the drag rudders and speed brake, the gear
    /// and the fitted bays (B2-5).
    B2(crate::b2_animation::Rig),
    /// B1B-3: the swing wing, tailerons, rudder, spoilers, gear and plumes; the
    /// three fitted bays (B1B-5).
    B1b(crate::b1b_animation::Rig),
    /// F117-3 and F117-4: the ruddervators, the gear and the interim bay pose.
    F117(crate::f117_animation::Rig),
    /// T160-3: the swing wing, the tailplane, the rudder strip, the flap
    /// strips, the keel plates, the gear and the plumes.
    Tu160(crate::tu160_animation::Rig),
    /// F111-3: the swing wing, tailerons, rudder, gear, dorsal speed brake and
    /// the plumes.
    F111(crate::f111_animation::Rig),
    /// T26-3: the swing wing, tailplane, rudder, flaps, gear, plume and the
    /// interim bay-door plates.
    Tu26(crate::tu26_animation::Rig),
    /// SU34-3: the canards, tailerons, outer ailerons, flap morph, airbrake,
    /// gear and plume (the Su-35's laws on the Su-34's own faces).
    Su34(crate::su34_animation::Rig),
    /// VAR-3b (2026-12-18): the desert Rafale C and the Rafale M (hook,
    /// gear-bay ceilings) on their own shapes' addresses.
    Rafale(crate::rafale_animation::Rig),
}
pub struct Rig {
    id: Id,
    groups: BTreeMap<usize, Group>,
    scale: f32,
    specific: Option<SpecificRig>,
}
/// The identity whose rig an aircraft drives: the Tornado IDS (Clean) drives the
/// Tornado's. Only that variant maps to its source: `Id::source` also maps the
/// Faxx to the F-22N, whose plain rig would lose the Faxx's split-leaf rudder
/// and flaps (TOR-13 regression).
///
/// The F-15J and the A-7A (VAR-1, 2026-12-18) share their base's shape, so they
/// drive the F-15C's and the A-7E's rig under their own identity (as the
/// F-16A shares the F-16C's): the rig reads only the shape's words and faces.
/// The desert, forest and snow skins have their own shapes and own the interim
/// rigs above.
fn rig_identity(id: Id) -> Id {
    match id {
        Id::TornadoClean => Id::Tornado,
        Id::F15j => Id::F15,
        Id::A7v => Id::A7,
        other => other,
    }
}

impl Rig {
    pub fn load(id: Id, bytes: &[u8]) -> AppResult<(Self, Shape)> {
        // A variant (the Tornado IDS (Clean)) drives its source's rig.
        let id = rig_identity(id);
        // The aircraft's per-axis shape scale (M2K-2) is applied here, to the
        // parsed vertices, before any device turns them: a panel turned about
        // a hinge in scaled space stays rigid. Every aircraft but the Mirage
        // 2000 has the identity scale and gets its shape back unchanged. A
        // reviewed rig that parses the bytes itself scales what it parses
        // the same way ([`axis_scale`]).
        let axis = axis_scale(id);
        let mut shape = Shape::parse(bytes)?.scaled(axis);
        // Individually reviewed older profiles share the specific-rig registry,
        // while retaining their established source scale and simulation adapter.
        let scale = tore_sim::combat::debris::scale(id) as f32;
        match id {
            Id::A4E => {
                let (rig, shape) = crate::a4e_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(id, scale, SpecificRig::A4E(rig), shape));
            }
            Id::F14 => {
                let (rig, shape) = crate::f14_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(id, scale, SpecificRig::F14(rig), shape));
            }
            Id::Mig23 => {
                let (rig, shape) = crate::mig23_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    scale,
                    SpecificRig::Mig23(rig),
                    shape,
                ));
            }
            Id::X31 => {
                let (rig, shape) = crate::x31_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(id, scale, SpecificRig::X31(rig), shape));
            }
            Id::F22 | Id::F22n | Id::Faxx => {
                let (rig, shape) = crate::f22_animation::Rig::load(id, bytes, shape)?;
                return Ok(Self::with_specific(id, scale, SpecificRig::F22(rig), shape));
            }
            Id::Su25 => {
                let (rig, shape) = crate::su25_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    scale,
                    SpecificRig::Su25(rig),
                    shape,
                ));
            }
            Id::Mig21 => {
                let (rig, shape) = crate::mig21_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    scale,
                    SpecificRig::Mig21(rig),
                    shape,
                ));
            }
            Id::Mig29 => {
                let (rig, shape) = crate::mig29_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    scale,
                    SpecificRig::Mig29(rig),
                    shape,
                ));
            }
            Id::Su35 => {
                let (rig, shape) = crate::su35_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    scale,
                    SpecificRig::Su35(rig),
                    shape,
                ));
            }
            Id::Su27 => {
                let (rig, shape) = crate::su27_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    scale,
                    SpecificRig::Su27(rig),
                    shape,
                ));
            }
            Id::Su35b => {
                let (rig, shape) = crate::su35b_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    scale,
                    SpecificRig::Su35b(rig),
                    shape,
                ));
            }
            Id::Su27v => {
                let (rig, shape) = crate::su27v_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    scale,
                    SpecificRig::Su27v(rig),
                    shape,
                ));
            }
            Id::Mig29v => {
                let (rig, shape) = crate::mig29v_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    scale,
                    SpecificRig::Mig29v(rig),
                    shape,
                ));
            }
            _ => {}
        }
        let spec = specification(id).ok_or("unreviewed variety aircraft rig")?;
        match id {
            Id::B747 => {
                let (rig, shape) = crate::b747_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::B747(rig),
                    shape,
                ));
            }
            Id::E2 => {
                let (rig, shape) = crate::e2_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::E2(rig),
                    shape,
                ));
            }
            Id::Yak141 => {
                let (rig, shape) = crate::yak141_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Yak141(rig),
                    shape,
                ));
            }
            Id::V22 => {
                let (rig, shape) = crate::v22_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::V22(rig),
                    shape,
                ));
            }
            Id::Il76 => {
                let (rig, shape) = crate::il76_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Il76(rig),
                    shape,
                ));
            }
            Id::E3 => {
                let (rig, shape) = crate::awacs_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Awacs(rig),
                    shape,
                ));
            }
            Id::A10 => {
                let (rig, shape) = crate::a10_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::A10(rig),
                    shape,
                ));
            }
            Id::Av8 => {
                let (rig, shape) = crate::av8_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Av8(rig),
                    shape,
                ));
            }
            Id::Ac130 => {
                let (rig, shape) = crate::ac130_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Ac130(rig),
                    shape,
                ));
            }
            Id::Mi24 => {
                let (rig, shape) = crate::mi24_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Mi24(rig),
                    shape,
                ));
            }
            Id::C130 => {
                let (rig, shape) = crate::c130_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::C130(rig),
                    shape,
                ));
            }
            Id::A7 => {
                let (rig, shape) = crate::a7_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::A7(rig),
                    shape,
                ));
            }
            Id::F4B | Id::F4J | Id::F4E | Id::F4G => {
                let (rig, shape) = crate::f4_animation::Rig::load(id, bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::F4(Box::new(rig)),
                    shape,
                ));
            }
            Id::F15 => {
                let (rig, shape) = crate::f15_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::F15(rig),
                    shape,
                ));
            }
            Id::F16A | Id::F16C => {
                let (rig, shape) = crate::f16_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::F16(rig),
                    shape,
                ));
            }
            // The F-16 desert and forest siblings (VAR-3a, 2026-12-18) run the
            // F-16C's rig on their own shapes through an address translation.
            Id::F16e | Id::F16f => {
                let (rb, parts) = if id == Id::F16e {
                    (
                        &crate::variant_rebase::F16E,
                        &crate::f16_animation::F16E_PARTS,
                    )
                } else {
                    (
                        &crate::variant_rebase::F16F,
                        &crate::f16_animation::BASE_PARTS,
                    )
                };
                let (rig, shape) = crate::f16_animation::Rig::load_as(bytes, shape, rb, parts)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::F16(rig),
                    shape,
                ));
            }
            // The F-5E desert and forest siblings (VAR-3a, 2026-12-18).
            Id::F5ee | Id::F5ev => {
                let (rb, fit) = if id == Id::F5ee {
                    (
                        &crate::variant_rebase::F5EE,
                        &crate::f5e_animation::BASE_FIT,
                    )
                } else {
                    (
                        &crate::variant_rebase::F5EV,
                        &crate::f5e_animation::F5EV_FIT,
                    )
                };
                let (rig, shape) = crate::f5e_animation::Rig::load_as(bytes, shape, rb, fit)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::F5E(rig),
                    shape,
                ));
            }
            // The desert Mirage 2000 (VAR-3a, 2026-12-18).
            Id::M2000e => {
                let (rig, shape) = crate::m2000_animation::Rig::load_as(
                    bytes,
                    shape,
                    &crate::variant_rebase::M20E,
                    &crate::m2000_animation::M20E_FIT,
                )?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::M2000(rig),
                    shape,
                ));
            }
            Id::Mig17 => {
                let (rig, shape) = crate::mig17_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Mig17(rig),
                    shape,
                ));
            }
            Id::A310 => {
                let (rig, shape) = crate::a310_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::A310(rig),
                    shape,
                ));
            }
            Id::F104 => {
                let (rig, shape) = crate::f104_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::F104(rig),
                    shape,
                ));
            }
            Id::Mig25 => {
                let (rig, shape) = crate::mig25_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Mig25(rig),
                    shape,
                ));
            }
            Id::Mig31 => {
                let (rig, shape) = crate::mig31_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Mig31(rig),
                    shape,
                ));
            }
            Id::M2000 => {
                let (rig, shape) = crate::m2000_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::M2000(rig),
                    shape,
                ));
            }
            Id::F15E => {
                let (rig, shape) = crate::f15e_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::F15E(rig),
                    shape,
                ));
            }
            Id::Gripen => {
                let (rig, shape) = crate::gripen_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Gripen(rig),
                    shape,
                ));
            }
            Id::F5E => {
                let (rig, shape) = crate::f5e_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::F5E(rig),
                    shape,
                ));
            }
            Id::Mf1 => {
                let (rig, shape) = crate::mf1_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Mf1(rig),
                    shape,
                ));
            }
            Id::Tornado => {
                let (rig, shape) = crate::tornado_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Tornado(rig),
                    shape,
                ));
            }
            Id::B52 => {
                let (rig, shape) = crate::b52_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::B52(rig),
                    shape,
                ));
            }
            Id::B1b => {
                let (rig, shape) = crate::b1b_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::B1b(rig),
                    shape,
                ));
            }
            Id::B2 => {
                let (rig, shape) = crate::b2_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::B2(rig),
                    shape,
                ));
            }
            Id::Tu95 => {
                let (rig, shape) = crate::tu95_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Tu95(rig),
                    shape,
                ));
            }
            Id::Su34 => {
                let (rig, shape) = crate::su34_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Su34(rig),
                    shape,
                ));
            }
            Id::F117 => {
                let (rig, shape) = crate::f117_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::F117(rig),
                    shape,
                ));
            }
            Id::Tu160 => {
                let (rig, shape) = crate::tu160_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Tu160(rig),
                    shape,
                ));
            }
            Id::F111 => {
                let (rig, shape) = crate::f111_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::F111(rig),
                    shape,
                ));
            }
            Id::Tu26 => {
                let (rig, shape) = crate::tu26_animation::Rig::load(bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Tu26(rig),
                    shape,
                ));
            }
            // VAR-3b (2026-12-18): the desert, forest and snow X-31s drive the
            // X-31's rig on their own shapes' addresses.
            Id::F31e | Id::F31f | Id::F31v => {
                let (rig, shape) = crate::x31_animation::Rig::load_for(id, bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::X31(rig),
                    shape,
                ));
            }
            Id::RafaleE | Id::RafaleF => {
                let (rig, shape) = crate::rafale_animation::Rig::load_for(id, bytes, shape)?;
                return Ok(Self::with_specific(
                    id,
                    spec.scale,
                    SpecificRig::Rafale(rig),
                    shape,
                ));
            }
            _ => {}
        }
        if tore_formats::module::code(bytes)?.0.len() != spec.code
            || shape.faces.len() != spec.faces
            || shape.state_words != spec.words.iter().copied().collect()
        {
            return Err(format!(
                "unreviewed {} shape layout; preserve source and review rig",
                id.label()
            )
            .into());
        }
        let neutral: BTreeSet<_> = shape.faces.iter().map(|f| f.address).collect();
        let mut removed = BTreeSet::new();
        let mut added = Vec::new();
        let mut groups = BTreeMap::new();
        for &(word, part, count) in spec.branches {
            let pose = Shape::with_state(bytes, &[(word, 1)].into())?.scaled(axis);
            let active: BTreeSet<_> = pose.faces.iter().map(|f| f.address).collect();
            let faces: Vec<_> = pose
                .faces
                .into_iter()
                .filter(|f| !neutral.contains(&f.address))
                .collect();
            if faces.len() != count {
                return Err(format!("unreviewed {} device branch {word:x}", id.label()).into());
            }
            if part == Part::Rudder {
                removed.extend(neutral.difference(&active).copied());
            } else {
                // F16.SH swaps eight closed airbrake skins for eight open
                // panels. Keep the closed branch until the device moves.
                for address in neutral.difference(&active) {
                    groups.insert(
                        *address,
                        Group {
                            part,
                            min: [0.; 3],
                            max: [0.; 3],
                            closed: true,
                        },
                    );
                }
            }
            let mut min = [f32::INFINITY; 3];
            let mut max = [f32::NEG_INFINITY; 3];
            for p in faces.iter().flat_map(|f| &f.positions) {
                for axis in 0..3 {
                    min[axis] = min[axis].min(p[axis]);
                    max[axis] = max[axis].max(p[axis]);
                }
            }
            for face in faces {
                groups.insert(
                    face.address,
                    Group {
                        part,
                        min,
                        max,
                        closed: false,
                    },
                );
                added.push(face);
            }
        }
        shape.faces.retain(|f| !removed.contains(&f.address));
        shape.faces.extend(added);
        Ok((
            Self {
                id,
                groups,
                scale: spec.scale,
                specific: None,
            },
            shape,
        ))
    }
    fn with_specific(id: Id, scale: f32, rig: SpecificRig, shape: Shape) -> (Self, Shape) {
        (
            Self {
                id,
                groups: BTreeMap::new(),
                scale,
                specific: Some(rig),
            },
            shape,
        )
    }
    pub fn scale(&self) -> f32 {
        self.scale
    }
    pub fn flame(&self, address: usize) -> bool {
        if let Some(rig) = &self.specific {
            return match rig {
                SpecificRig::A7(_) => crate::a7_animation::flame(address),
                SpecificRig::A10(_) => crate::a10_animation::flame(address),
                SpecificRig::Av8(_) => crate::av8_animation::flame(address),
                SpecificRig::A4E(_)
                | SpecificRig::Awacs(_)
                | SpecificRig::Il76(_)
                | SpecificRig::E2(_)
                | SpecificRig::B747(_) => false,
                SpecificRig::Mig29(_) => crate::mig29_animation::flame(address),
                SpecificRig::Mig23(_) => crate::mig23_animation::flame(address),
                SpecificRig::X31(rig) => rig.flame(address),
                SpecificRig::Mig21(_) => crate::mig21_animation::flame(address),
                SpecificRig::Su25(_) => crate::su25_animation::flame(address),
                SpecificRig::Su27(_) => crate::su27_animation::flame(address),
                SpecificRig::Su35(_) => crate::su35_animation::flame(address),
                SpecificRig::Su35b(_) => crate::su35b_animation::flame(address),
                SpecificRig::Su27v(_) => crate::su27v_animation::flame(address),
                SpecificRig::Mig29v(_) => crate::mig29v_animation::flame(address),
                SpecificRig::Su34(_) => crate::su34_animation::flame(address),
                SpecificRig::Yak141(_) => crate::yak141_animation::flame(address),
                SpecificRig::V22(_) => crate::v22_animation::flame(address),
                SpecificRig::A310(_)
                | SpecificRig::C130(_)
                | SpecificRig::Ac130(_)
                | SpecificRig::Mi24(_) => false,
                SpecificRig::F4(rig) => rig.flame(address),
                SpecificRig::F22(rig) => rig.flame(address),
                SpecificRig::F14(_) => crate::f14_animation::flame(address),
                SpecificRig::F15(_) => crate::f15_animation::flame(address),
                SpecificRig::F16(_) => crate::f16_animation::flame(address),
                SpecificRig::F104(_) => crate::f104_animation::flame(address),
                SpecificRig::Mig17(_) => crate::mig17_animation::flame(address),
                SpecificRig::Mig25(_) => crate::mig25_animation::flame(address),
                SpecificRig::Mig31(_) => crate::mig31_animation::flame(address),
                SpecificRig::M2000(_) => crate::m2000_animation::flame(address),
                SpecificRig::F15E(_) => crate::f15e_animation::flame(address),
                SpecificRig::Gripen(_) => crate::gripen_animation::flame(address),
                SpecificRig::F5E(_) => crate::f5e_animation::flame(address),
                SpecificRig::Mf1(_) => crate::mf1_animation::flame(address),
                SpecificRig::Tornado(_) => crate::tornado_animation::flame(address),
                SpecificRig::B52(_) => crate::b52_animation::flame(address),
                SpecificRig::B2(_) => crate::b2_animation::flame(address),
                SpecificRig::B1b(_) => crate::b1b_animation::flame(address),
                SpecificRig::F117(_) => crate::f117_animation::flame(address),
                SpecificRig::Tu160(_) => crate::tu160_animation::flame(address),
                SpecificRig::F111(_) => crate::f111_animation::flame(address),
                SpecificRig::Tu26(_) => crate::tu26_animation::flame(address),
                SpecificRig::Tu95(_) => crate::tu95_animation::flame(address),
                SpecificRig::Rafale(rig) => rig.flame(address),
            };
        }
        self.groups
            .get(&address)
            .is_some_and(|g| g.part == Part::Flame)
    }
    pub fn faces(&self, source: &Face, state: &State) -> Vec<Face> {
        match &self.specific {
            Some(SpecificRig::F22(rig)) => rig.faces(source, state),
            Some(SpecificRig::F14(rig)) => rig.faces(source, state),
            Some(SpecificRig::B2(rig)) => rig.faces(source, state),
            Some(SpecificRig::B52(rig)) => rig.faces(source, state),
            Some(SpecificRig::B1b(rig)) => rig.faces(source, state),
            Some(SpecificRig::Tu26(rig)) => rig.faces(source, state),
            Some(SpecificRig::Tu95(rig)) => rig.faces(source, state),
            Some(SpecificRig::F117(rig)) => rig.faces(source, state),
            Some(SpecificRig::Tu160(rig)) => rig.faces(source, state),
            Some(SpecificRig::F111(rig)) => rig.faces(source, state),
            _ => vec![source.clone()],
        }
    }
    pub fn animate(&self, source: &Face, state: &State) -> Option<Face> {
        if !crate::variety_rotors::keep_face(self.id, source.address) {
            return None;
        }
        let mut face = self.animate_devices(source, state)?;
        // Aircraft-specific control rigs must retain the shared propeller,
        // tiltrotor and manually selected gun articulation paths.
        crate::variety_rotors::animate(self.id, &mut face, state);
        if self.id == Id::Ac130 {
            animate_gun(&mut face, state);
        }
        Some(face)
    }
    fn animate_devices(&self, source: &Face, state: &State) -> Option<Face> {
        if let Some(rig) = &self.specific {
            return match rig {
                SpecificRig::A4E(rig) => rig.animate(source, state),
                SpecificRig::A7(rig) => rig.animate(source, state),
                SpecificRig::A10(rig) => rig.animate(source, state),
                SpecificRig::Av8(rig) => rig.animate(source, state),
                SpecificRig::Awacs(rig) => rig.animate(source, state),
                SpecificRig::B747(rig) => rig.animate(source, state),
                SpecificRig::Yak141(rig) => rig.animate(source, state),
                SpecificRig::V22(rig) => rig.animate(source, state),
                SpecificRig::Il76(rig) => rig.animate(source, state),
                SpecificRig::E2(rig) => rig.animate(source, state),
                SpecificRig::Mig29(rig) => rig.animate(source, state),
                SpecificRig::Mig23(rig) => rig.animate(source, state),
                SpecificRig::X31(rig) => rig.animate(source, state),
                SpecificRig::Mig21(rig) => rig.animate(source, state),
                SpecificRig::Su25(rig) => rig.animate(source, state),
                SpecificRig::Su27(rig) => rig.animate(source, state),
                SpecificRig::Su35(rig) => rig.animate(source, state),
                SpecificRig::Su35b(rig) => rig.animate(source, state),
                SpecificRig::Su27v(rig) => rig.animate(source, state),
                SpecificRig::Mig29v(rig) => rig.animate(source, state),
                SpecificRig::Su34(rig) => rig.animate(source, state),
                SpecificRig::A310(rig) => rig.animate(source, state),
                SpecificRig::C130(rig) => rig.animate(source, state),
                SpecificRig::Ac130(rig) => rig.animate(source, state),
                SpecificRig::F4(rig) => rig.animate(source, state),
                SpecificRig::F22(rig) => rig.animate(source, state),
                SpecificRig::F14(rig) => rig.animate(source, state),
                SpecificRig::F15(rig) => rig.animate(source, state),
                SpecificRig::F16(rig) => rig.animate(source, state),
                SpecificRig::F104(rig) => rig.animate(source, state),
                SpecificRig::Mig17(rig) => rig.animate(source, state),
                SpecificRig::Mi24(rig) => rig.animate(source, state),
                SpecificRig::Mig25(rig) => rig.animate(source, state),
                SpecificRig::Mig31(rig) => rig.animate(source, state),
                SpecificRig::M2000(rig) => rig.animate(source, state),
                SpecificRig::F15E(rig) => rig.animate(source, state),
                SpecificRig::Gripen(rig) => rig.animate(source, state),
                SpecificRig::F5E(rig) => rig.animate(source, state),
                SpecificRig::Mf1(rig) => rig.animate(source, state),
                SpecificRig::Tornado(rig) => rig.animate(source, state),
                SpecificRig::B52(rig) => rig.animate(source, state),
                SpecificRig::B2(rig) => rig.animate(source, state),
                SpecificRig::B1b(rig) => rig.animate(source, state),
                SpecificRig::F117(rig) => rig.animate(source, state),
                SpecificRig::Tu160(rig) => rig.animate(source, state),
                SpecificRig::F111(rig) => rig.animate(source, state),
                SpecificRig::Tu26(rig) => rig.animate(source, state),
                SpecificRig::Tu95(rig) => rig.animate(source, state),
                SpecificRig::Rafale(rig) => rig.animate(source, state),
            };
        }
        let mut face = source.clone();
        if let Some(group) = self.groups.get(&face.address) {
            if group.closed {
                let fraction = match group.part {
                    Part::Gear => state.gear,
                    Part::Brake => state.brake,
                    Part::Hook => state.hook,
                    Part::Flame => state.exhaust,
                    Part::Rudder => 1.,
                };
                return (fraction <= 0.).then_some(face);
            }
            let center: [f32; 3] = std::array::from_fn(|i| (group.min[i] + group.max[i]) * 0.5);
            match group.part {
                Part::Gear => {
                    if state.gear <= 0. {
                        return None;
                    }
                    let rise = (group.max[2] - group.min[2]).max(1.) * (1. - state.gear as f32);
                    for p in &mut face.positions {
                        p[2] += rise;
                    }
                }
                Part::Flame => {
                    if state.exhaust <= 0. {
                        return None;
                    }
                    for p in &mut face.positions {
                        p[1] = group.max[1] + (p[1] - group.max[1]) * state.exhaust as f32;
                    }
                }
                Part::Brake => {
                    if state.brake <= 0. {
                        return None;
                    }
                    crate::additional_animation::turn(
                        &mut face,
                        [center[0], group.max[1], group.min[2]],
                        [1., 0., 0.],
                        -(1. - state.brake) * 0.7,
                    );
                }
                Part::Hook => {
                    if state.hook <= 0. {
                        return None;
                    }
                    crate::additional_animation::turn(
                        &mut face,
                        [center[0], group.max[1], group.max[2]],
                        [1., 0., 0.],
                        (1. - state.hook) * 1.2,
                    );
                }
                Part::Rudder => {
                    crate::additional_animation::turn(
                        &mut face,
                        [center[0], group.max[1], group.min[2]],
                        [0., 0., 1.],
                        state.rudder * 0.35,
                    );
                }
            }
        }
        Some(face)
    }
}

/// Aim the original barrel axis at the same direction used for shot emission.
fn animate_gun(face: &mut Face, state: &State) {
    let groups: [&[usize]; 3] = [
        &[0x2850, 0x286b, 0x2886, 0x28a1],
        &[0x2439, 0x24e7, 0x2502, 0x2542],
        &[0x255d, 0x2578],
    ];
    let Some(slot) = groups
        .iter()
        .position(|group| group.contains(&face.address))
    else {
        return;
    };
    let [heading, elevation] = state.gun_aim[slot];
    // Old recordings and a plain headless flight have no combat mount pose.
    if heading == 0. && elevation == 0. {
        return;
    }
    use std::f64::consts::{FRAC_PI_2, PI};
    use tore_sim::combat::gunship::{PIVOTS_SOURCE, TIPS_SOURCE};
    let pivot = PIVOTS_SOURCE[slot];
    let from = tore_sim::attitude::unit(std::array::from_fn(|i| TIPS_SOURCE[slot][i] - pivot[i]));
    let (h, e) = (heading * PI, elevation * FRAC_PI_2);
    let to = [h.sin() * e.cos(), h.cos() * e.cos(), e.sin()];
    let axis = [
        from[1] * to[2] - from[2] * to[1],
        from[2] * to[0] - from[0] * to[2],
        from[0] * to[1] - from[1] * to[0],
    ];
    let length = tore_sim::attitude::dot(axis, axis).sqrt();
    if length > 1e-9 {
        crate::additional_animation::turn(
            face,
            pivot.map(|v| v as f32),
            axis.map(|v| (v / length) as f32),
            tore_sim::attitude::dot(from, to).clamp(-1., 1.).acos(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The Faxx keeps its own identity in `Rig::load`, so the F-22 rig's
    /// `Id::Faxx` branches (split-leaf rudder and flaps) run; only the Tornado
    /// IDS (Clean) drives its source's rig.
    #[test]
    fn faxx_keeps_its_own_rig_identity_and_only_the_clean_tornado_maps_to_its_source() {
        assert_eq!(rig_identity(Id::Faxx), Id::Faxx);
        assert_ne!(Id::Faxx.source(), Id::Faxx, "source() maps the Faxx away");
        assert_eq!(rig_identity(Id::F22n), Id::F22n);
        assert_eq!(rig_identity(Id::TornadoClean), Id::Tornado);
        assert_eq!(rig_identity(Id::F15j), Id::F15);
        assert_eq!(rig_identity(Id::A7v), Id::A7);
        for id in Id::ALL {
            if !matches!(id, Id::TornadoClean | Id::F15j | Id::A7v) {
                assert_eq!(rig_identity(id), id, "{id:?}");
            }
        }
    }
    /// TOR-2: a generic rig draws at the scale the simulation measures the
    /// same aircraft at (stores, breakup pieces, gear), and the Tornado's
    /// is its header scale, 2/3 ft a unit.
    #[test]
    fn generic_rig_scales_match_the_simulation_scale() {
        for id in Id::ALL {
            if let Some(spec) = specification(id) {
                assert_eq!(
                    spec.scale,
                    tore_sim::combat::debris::scale(id) as f32,
                    "{id:?}"
                );
            }
        }
        assert_eq!(specification(Id::Tornado).unwrap().scale, 2. / 3.);
        // B52-2: the B-52 draws at its header scale too (true size).
        assert_eq!(specification(Id::B52).unwrap().scale, 2. / 3.);
        // B1B-2: the B-1B draws at its header scale too (true size).
        assert_eq!(specification(Id::B1b).unwrap().scale, 4. / 3.);
        // T160-2: the Tu-160 draws at its header scale, 8/3 ft a unit (eight
        // times the 1/3 ft default).
        assert_eq!(specification(Id::Tu160).unwrap().scale, 8. / 3.);
        assert_eq!(specification(Id::Tu95).unwrap().scale, 2. / 3.);
    }
    fn spread(a: &[[f32; 3]], b: &[[f32; 3]]) -> f32 {
        let d =
            |p: [f32; 3], q: [f32; 3]| (0..3).map(|k| (p[k] - q[k]).powi(2)).sum::<f32>().sqrt();
        let mut worst = 0f32;
        for i in 0..a.len() {
            for j in i + 1..a.len() {
                worst = worst.max((d(a[i], a[j]) - d(b[i], b[j])).abs());
            }
        }
        worst
    }
    #[test]
    fn a_panel_turned_in_the_scaled_shape_stays_rigid_and_scaling_after_the_turn_would_not() {
        // An elevon-like strip hinged along a line leaning away from every
        // axis, turned about its hinge (shape units x, y, z).
        let panel = Face {
            positions: vec![
                [10., -29., -3.],
                [24., -29., -3.],
                [24., -30., -3.5],
                [10., -30., -3.5],
            ],
            colors: vec![1; 4],
            fog: Default::default(),
            uv: vec![],
            texture: String::new(),
            subtype: 0,
            normal: Some([0.2, 0.9, -0.3]),
            address: 1,
        };
        let hinge = ([10., -29., -3.], [14., -0.5, -0.2]);
        // The shape is scaled first; the hinge point is scaled with the same
        // function, and the axis direction keeps its meaning by scaling too.
        let scale = tore_formats::aircraft::scale::shape_axis_scale_f32(Id::M2000);
        let scaled = panel.scaled(scale);
        let point = tore_formats::aircraft::scale::scale_point(Id::M2000, hinge.0);
        let axis = tore_formats::aircraft::scale::scale_point(Id::M2000, hinge.1);
        for angle in [-0.6, -0.2, 0.3, 0.9] {
            let mut turned = scaled.clone();
            crate::additional_animation::turn(&mut turned, point, axis, angle);
            let change = spread(&scaled.positions, &turned.positions);
            assert!(change < 1e-4, "angle {angle}: {change}");
            // A vertex on the hinge does not move.
            let mut hinged = scaled.clone();
            hinged.positions[0] = point;
            crate::additional_animation::turn(&mut hinged, point, axis, angle);
            assert_eq!(hinged.positions[0], point);
        }
        // The wrong order: turn in shape units, then scale the result.
        let mut late = panel.clone();
        crate::additional_animation::turn(&mut late, hinge.0, hinge.1, 0.9);
        let late = late.scaled(scale);
        let mut early = scaled.clone();
        crate::additional_animation::turn(&mut early, point, axis, 0.9);
        let shear = spread(&late.positions, &early.positions);
        assert!(shear > 0.05, "{shear}");
        let shear = spread(&scaled.positions, &late.positions);
        assert!(shear > 0.05, "late scaling shears the panel: {shear}");
    }
    #[test]
    fn closed_airbrake_skin_returns_when_the_open_panel_stows() {
        let mut state = State::new(&tore_world::test_support::profile(), [0.; 3]).unwrap();
        let rig = Rig {
            id: Id::F16C,
            scale: 1. / 3.,
            specific: None,
            groups: [
                (
                    1,
                    Group {
                        part: Part::Brake,
                        min: [0.; 3],
                        max: [1.; 3],
                        closed: true,
                    },
                ),
                (
                    2,
                    Group {
                        part: Part::Brake,
                        min: [0.; 3],
                        max: [1.; 3],
                        closed: false,
                    },
                ),
            ]
            .into(),
        };
        let mut face = Face {
            positions: vec![[0.; 3], [1., 0., 0.], [0., 1., 0.]],
            colors: vec![0; 3],
            fog: Default::default(),
            uv: vec![],
            texture: String::new(),
            subtype: 0,
            normal: None,
            address: 1,
        };
        for fraction in [0., 0.5, 1., 0.] {
            state.brake = fraction;
            face.address = 1;
            assert_eq!(rig.animate(&face, &state).is_some(), fraction == 0.);
            face.address = 2;
            assert_eq!(rig.animate(&face, &state).is_some(), fraction > 0.);
        }
    }
    #[test]
    fn animated_barrel_tip_matches_the_simulated_muzzle() {
        use tore_sim::combat::gunship::{PIVOTS_SOURCE, SOURCE_SCALE, TIPS_SOURCE};
        let mut state = State::new(&tore_world::test_support::profile(), [0.; 3]).unwrap();
        for (slot, address) in [0x2850, 0x2439, 0x255d].into_iter().enumerate() {
            for (heading, elevation) in [(-0.5, 0.), (-0.6, 0.15), (-0.4, -0.2)] {
                state.gun_aim[slot] = [heading, elevation];
                let mut face = Face {
                    positions: vec![
                        PIVOTS_SOURCE[slot].map(|v| v as f32),
                        TIPS_SOURCE[slot].map(|v| v as f32),
                    ],
                    colors: vec![],
                    fog: Default::default(),
                    uv: vec![],
                    texture: String::new(),
                    subtype: 0,
                    normal: None,
                    address,
                };
                let rig = Rig {
                    id: Id::Ac130,
                    scale: SOURCE_SCALE as f32,
                    specific: None,
                    groups: BTreeMap::new(),
                };
                face = rig.animate(&face, &state).unwrap();
                let actual = [
                    f64::from(face.positions[1][0]),
                    f64::from(face.positions[1][2]),
                    f64::from(face.positions[1][1]),
                ]
                .map(|v| v * SOURCE_SCALE);
                let expected = tore_sim::combat::gunship::muzzle(
                    slot,
                    tore_world::combat::launcher(&state),
                    heading * std::f64::consts::PI,
                    elevation * std::f64::consts::FRAC_PI_2,
                );
                // The synthetic state has an arbitrary initial heading; compare
                // in its body frame using the same launcher transform.
                let basis = crate::attitude::Basis::new(state.yaw, state.pitch, state.bank);
                let offset = std::array::from_fn(|i| expected[i] - state.position[i]);
                let expected_local = [basis.right, basis.up, basis.forward]
                    .map(|axis| tore_sim::attitude::dot(axis, offset));
                for axis in 0..3 {
                    assert!(
                        (actual[axis] - expected_local[axis]).abs() < 1e-4,
                        "slot {slot}, axis {axis}: {actual:?} {expected_local:?}"
                    );
                }
            }
        }
    }
}
