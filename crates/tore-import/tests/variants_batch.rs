//! VAR-1: the sixteen variant identities read the retail records.
//! Pins, for each of the sixteen records, the identity it parses as, the
//! bindings it carries (HUD, cockpit family, radar, jammer, gun, shape and
//! parked-companion files), every field and object value in which it differs
//! from its base's record (nothing else differs), the corrections it inherits
//! from its base (decision 5: the Mirage 2000's one engine and real thrust,
//! the F-5E's fuel, ceiling and radar binding, the added tank rows of the
//! F-15C, Rafale C and MiG-29), the station rows the plan names, and the shape
//! layouts the interim rigs expect. It skips quietly without a retail install
//! and reads data only; no retail bytes are committed. Evidence:
//! docs/formats/aircraft-variety.md, "Variants batch identities (VAR-1,
//! 2026-12-18)" and `.local/m3-aircraft/PLAN-VARIANTS.md`.
use std::path::PathBuf;
use tore_formats::{
    aircraft::{Aircraft, AircraftId, stations},
    shape::Shape,
};
use tore_import::MediaSource;

fn install() -> PathBuf {
    std::env::var_os("TORE_GAME_DIR").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../gameassets/fighters-anthology"),
        PathBuf::from,
    )
}

fn fa2() -> Option<tore_formats::Archive> {
    let root = install();
    let Ok(media) = MediaSource::detect(&root) else {
        eprintln!("skipped: no retail install at {}", root.display());
        return None;
    };
    let archive = media.archive("FA_2.LIB").ok();
    if archive.is_none() {
        eprintln!("skipped: no retail FA_2.LIB");
    }
    archive
}

fn read(fa2: &tore_formats::Archive, id: AircraftId) -> Aircraft {
    Aircraft::parse(&fa2.read(id.pt()).unwrap())
        .unwrap_or_else(|error| panic!("{}: {error}", id.pt()))
        .into_identity(id)
        .unwrap()
}

fn rows(aircraft: &Aircraft) -> Vec<(String, i32)> {
    aircraft
        .hardpoints
        .iter()
        .map(|h| (h.store.clone().unwrap_or_default(), h.count))
        .collect()
}

/// Every record parses as its own identity (never its base's), and its
/// bindings are the record's own names.
#[test]
fn the_sixteen_records_parse_as_their_own_identities_with_their_bindings() {
    let Some(fa2) = fa2() else { return };
    for (id, name) in [
        (AircraftId::F15j, "F-15J"),
        (AircraftId::A7v, "A-7A"),
        (AircraftId::F18c, "F/A-18C"),
        (AircraftId::F16e, "F-16"),
        (AircraftId::F16f, "F-16"),
        (AircraftId::F31e, "X-31"),
        (AircraftId::F31f, "X-31"),
        (AircraftId::F31v, "X-31"),
        (AircraftId::F5ee, "F-5"),
        (AircraftId::F5ev, "F-5"),
        (AircraftId::M2000e, "M2000"),
        (AircraftId::RafaleE, "RAFALE"),
        (AircraftId::RafaleF, "RAFALE"),
        (AircraftId::Su35b, "Su-35"),
        (AircraftId::Su27v, "Su-27"),
        (AircraftId::Mig29v, "MiG-29"),
    ] {
        let bytes = fa2.read(id.pt()).unwrap();
        let aircraft = Aircraft::parse(&bytes).unwrap_or_else(|e| panic!("{}: {e}", id.pt()));
        assert_eq!(aircraft.id, id, "{}", id.pt());
        assert_ne!(aircraft.id, id.base());
        assert_eq!(aircraft.name, name, "{id:?}");
        assert_eq!(aircraft.shape, format!("{}.SH", id.stem()), "{id:?}");
        // The record's sensor rows hold the radar the identity binds, except
        // the F-5E skins, whose record names F18R.SEE and which fly the
        // F-5E's F104R.SEE (John, 2026-11-10; decision 5).
        let stores: Vec<_> = aircraft
            .hardpoints
            .iter()
            .filter_map(|h| h.store.as_deref())
            .collect();
        assert!(
            stores.contains(&id.radar().unwrap()),
            "{id:?} radar {:?} in {stores:?}",
            id.radar()
        );
        if matches!(id, AircraftId::F5ee | AircraftId::F5ev) {
            assert_eq!(id.radar(), Some("F104R.SEE"));
        }
    }
}

/// The only differences between a variant's record and its base's, as the
/// parser reads them (corrections applied). Everything not listed here is
/// equal, so the variant inherits the base's flight, fuel, thrust and
/// envelope numbers unchanged.
#[test]
fn each_variant_differs_from_its_base_only_where_the_plan_names() {
    let Some(fa2) = fa2() else { return };
    /// One variant's differences from its base: (kind, key, value).
    type Diffs = &'static [(&'static str, &'static str, &'static str)];
    let expected: [(AircraftId, Diffs); 16] = [
        (AircraftId::F15j, &[("object", "year", "1981")]),
        (
            AircraftId::A7v,
            &[
                ("field", "_gpullDrag", "20"),
                ("field", "fuelConsumption", "2"),
                // VAR-2 (John, 2026-12-18): gearDrag 153 reads as the
                // A-7E's 23, so it is no longer a difference.
                ("field", "gpullAOA", "10"),
                ("field", "wheelBrakesDrag", "10"),
                ("object", "dmgDebrisPos.x", "0"),
                ("object", "dmgDebrisPos.z", "20"),
                ("object", "dstDebrisPos.y", "10"),
                ("object", "dstDebrisPos.z", "-30"),
                ("object", "hitPoints", "88"),
                ("object", "maxVisDist", "182"),
                ("object", "viewOffset.y", "11"),
                ("object", "viewOffset.z", "56"),
                ("object", "year", "1960"),
            ],
        ),
        (
            AircraftId::F18c,
            &[
                ("field", "flags", "$53"),
                ("field", "wheelBrakesDrag", "102"),
                ("object", "flags", "$8002bf3"),
                ("object", "hudName", "hudName"),
            ],
        ),
        (AircraftId::F16e, &[("object", "flags", "$8002bf3")]),
        (AircraftId::F16f, &[("object", "flags", "$8002bf3")]),
        (
            AircraftId::F31e,
            &[
                ("field", "turbulencePercent", "144"),
                ("object", "flags", "$8006bf3"),
            ],
        ),
        (AircraftId::F31f, &[("object", "flags", "$8006bf3")]),
        (
            AircraftId::F31v,
            &[
                ("field", "turbulencePercent", "110"),
                ("object", "flags", "$8006bf3"),
            ],
        ),
        (
            AircraftId::F5ee,
            &[
                ("field", "gearDrag", "38"),
                ("object", "flags", "$8002bf3"),
                ("object", "year", "1974"),
            ],
        ),
        (
            AircraftId::F5ev,
            &[
                ("field", "gearDrag", "38"),
                ("object", "flags", "$8002bf3"),
                ("object", "year", "1974"),
            ],
        ),
        (AircraftId::M2000e, &[("object", "flags", "$8002bf3")]),
        (AircraftId::RafaleE, &[("object", "flags", "$8006bf3")]),
        (
            AircraftId::RafaleF,
            &[("field", "flags", "$53"), ("object", "flags", "$8006bf3")],
        ),
        (
            AircraftId::Su35b,
            &[
                ("object", "flags", "$8002bf3"),
                ("object", "hudName", "hudName"),
            ],
        ),
        (
            AircraftId::Su27v,
            &[
                ("field", "gearDrag", "38"),
                ("field", "gpullAOA", "20"),
                ("field", "loadedDrag", "60"),
                ("object", "dmgDebrisPos.y", "20"),
                ("object", "dmgDebrisPos.z", "-40"),
                ("object", "dstDebrisPos.x", "40"),
                ("object", "flags", "$8002bf3"),
                ("object", "viewOffset.y", "10"),
            ],
        ),
        (
            AircraftId::Mig29v,
            &[
                ("field", "_brv.x.acc", "286"),
                ("field", "_brv.x.dacc", "571"),
                ("field", "_brv.x.max", "225"),
                ("field", "_brv.x.min", "-225"),
                ("field", "gearDrag", "38"),
                ("field", "gpullAOA", "20"),
                ("field", "puffRot.x.acc", "286"),
                ("field", "puffRot.x.dacc", "571"),
                ("field", "puffRot.y.acc", "286"),
                ("field", "puffRot.y.dacc", "571"),
                ("field", "puffRot.z.acc", "286"),
                ("field", "puffRot.z.dacc", "571"),
                ("object", "dmgDebrisPos.x", "-40"),
                ("object", "dstDebrisPos.y", "10"),
                ("object", "dstDebrisPos.z", "-20"),
                ("object", "flags", "$8002bf3"),
            ],
        ),
    ];
    for (id, table) in expected {
        let a = read(&fa2, id);
        let b = read(&fa2, id.base());
        let mut found: Vec<(String, String, String)> = Vec::new();
        for (key, token) in &a.fields {
            if b.fields.get(key).map(|t| &t.value) != Some(&token.value) {
                found.push(("field".into(), key.clone(), token.value.clone()));
            }
        }
        for (key, token) in &a.object {
            if b.object.get(key).map(|t| &t.value) != Some(&token.value) {
                found.push(("object".into(), key.clone(), token.value.clone()));
            }
        }
        let found: Vec<(&str, &str, &str)> = found
            .iter()
            .map(|(a, b, c)| (a.as_str(), b.as_str(), c.as_str()))
            .collect();
        assert_eq!(found, table, "{} against {}", id.pt(), id.base().pt());
        // The envelopes (flight maxima, ceiling, G rows) are the base's.
        let envelopes = |x: &Aircraft| -> Vec<(i32, Vec<[f64; 2]>)> {
            x.envelopes
                .iter()
                .map(|e| (e.g, e.points.clone()))
                .collect()
        };
        assert_eq!(envelopes(&a), envelopes(&b), "{} envelopes", id.pt());
    }
}

/// Decision 5: every sibling inherits every correction its base carries. The
/// corrected numbers are the base's (and are pinned for the two bases whose
/// corrections change the flight).
#[test]
fn the_siblings_inherit_every_correction_their_base_carries() {
    let Some(fa2) = fa2() else { return };
    let n = |a: &Aircraft, key: &str| a.number(key) as i64;
    // Mirage 2000: one engine, real thrust, the retired wingtip row (the G rows are the base's, checked above).
    for id in [AircraftId::M2000, AircraftId::M2000e] {
        let a = read(&fa2, id);
        assert_eq!(
            (n(&a, "engines"), n(&a, "thrust"), n(&a, "aftThrust")),
            (1, 14_455, 21_380),
            "{id:?}"
        );
        assert_eq!(a.hardpoints.len(), 8, "{id:?} wingtip row retired");
        assert_eq!(
            tore_formats::aircraft::scale::shape_axis_scale(id),
            tore_formats::aircraft::scale::shape_axis_scale(AircraftId::M2000)
        );
    }
    // F-5E: fuel, ceiling and the fuel flows, the radar and jammer binding
    // and the emptied wing pair.
    for id in [AircraftId::F5E, AircraftId::F5ee, AircraftId::F5ev] {
        let a = read(&fa2, id);
        assert_eq!(n(&a, "internalFuel"), 4_400, "{id:?}");
        assert_eq!(n(&a, "maxAlt"), 51_800, "{id:?}");
        assert_eq!(
            (n(&a, "fuelConsumption"), n(&a, "aftFuelConsumption")),
            (
                i64::from(tore_formats::aircraft::corrections::F5E_FUEL_LB_PER_S),
                i64::from(tore_formats::aircraft::corrections::F5E_AB_FUEL_LB_PER_S)
            ),
            "{id:?}"
        );
        assert_eq!(
            a.hardpoints[stations::F5E_RADAR].store.as_deref(),
            Some(stations::F5E_RADAR_RECORD),
            "{id:?}"
        );
        assert_eq!(
            a.hardpoints[stations::F5E_JAMMER].store.as_deref(),
            Some(stations::F5E_ECM_RECORD),
            "{id:?}"
        );
        assert_eq!(a.hardpoints[stations::F5E_WING_PAIR].store, None, "{id:?}");
    }
    // The added tank rows: the Eagle's centre and wing rows, the Rafale's and
    // the Fulcrum's centre row (the snow MiG-29's own table gains the same).
    for (id, retail_rows) in [
        (AircraftId::F15, 6),
        (AircraftId::F15j, 6),
        (AircraftId::Rafale, 9),
        (AircraftId::RafaleE, 9),
        (AircraftId::RafaleF, 9),
        (AircraftId::Mig29, 8),
        (AircraftId::Mig29v, 8),
    ] {
        let a = read(&fa2, id);
        assert!(a.hardpoints.len() > retail_rows, "{id:?} gained no row");
        assert!(
            a.hardpoints[retail_rows..]
                .iter()
                .all(|h| h.store.is_none()),
            "{id:?} added rows are empty"
        );
    }
    assert_eq!(read(&fa2, AircraftId::F15j).hardpoints.len(), 8);
    assert_eq!(read(&fa2, AircraftId::RafaleE).hardpoints.len(), 10);
    assert_eq!(read(&fa2, AircraftId::RafaleF).hardpoints.len(), 10);
    assert_eq!(read(&fa2, AircraftId::Mig29v).hardpoints.len(), 9);
    assert!(stations::tank_allowed(AircraftId::F15j, 6, "F610.GAS"));
    assert!(stations::tank_allowed(
        AircraftId::Mig29v,
        stations::MIG29_CENTER,
        "M396.GAS"
    ));
    assert!(!stations::tank_allowed(
        AircraftId::M2000e,
        stations::M2000_BELLY,
        "F350.GAS"
    ));
    // The Mirage 2000 desert flies the base's flight model (one engine).
    assert_eq!(AircraftId::M2000e.base(), AircraftId::M2000);
}

/// Decision 6 and the plan's default loads: the kept retail values and rows.
#[test]
fn the_kept_retail_values_and_default_loads_are_the_records() {
    let Some(fa2) = fa2() else { return };
    let n = |a: &Aircraft, key: &str| a.number(key) as i64;
    // A-7A: year 1960 and brakes 10 stay; its gear drag 153 reads as the
    // A-7E's 23 (VAR-2, John, 2026-12-18, "Use the A-7E's 23"); its default
    // load is row 6 Mk 82 (four), row 5 Mk 82 (two), row 4 AIM-9M.
    let a7 = read(&fa2, AircraftId::A7v);
    assert_eq!(n(&a7, "year"), 1960);
    let a7e = read(&fa2, AircraftId::A7);
    assert_eq!(
        n(&a7e, "gearDrag"),
        i64::from(tore_formats::aircraft::corrections::A7E_GEAR_DRAG)
    );
    assert_eq!(n(&a7, "gearDrag"), n(&a7e, "gearDrag"));
    assert_eq!(n(&a7, "wheelBrakesDrag"), 10);
    assert_eq!(
        rows(&a7)[3..],
        [
            ("M61.JT".to_string(), 1000),
            ("AIM9M.JT".to_string(), 2),
            ("MK82.JT".to_string(), 2),
            ("MK82.JT".to_string(), 4),
        ]
    );
    // F/A-18C: single seat (PLANE flags 0x53, no seat bit), rows 4 to 7 its
    // own: the centreline tank, the Maverick pair and two AIM-120 rows.
    let f18c = read(&fa2, AircraftId::F18c);
    assert_eq!(f18c.fields["flags"].number().unwrap(), 0x53);
    assert_eq!(f18c.fields["flags"].number().unwrap() & 0x4, 0);
    assert_eq!(
        rows(&f18c)[4..],
        [
            ("F150.GAS".to_string(), 1),
            ("AGM65G.JT".to_string(), 2),
            ("AIM120.JT".to_string(), 4),
            ("AIM120.JT".to_string(), 4),
            ("AIM9M.JT".to_string(), 2),
        ]
    );
    assert_eq!(
        read(&fa2, AircraftId::F18).fields["flags"]
            .number()
            .unwrap(),
        0x57
    );
    // Rafale M: the carrier flags and the AS-15 on row 5.
    let rafale_f = read(&fa2, AircraftId::RafaleF);
    assert_eq!(rafale_f.fields["flags"].number().unwrap(), 0x53);
    assert_eq!(rows(&rafale_f)[5], ("AS15.JT".to_string(), 4));
    // Su-35 (Forest): the FAB-1000 and FAB-500 rows (decision 7).
    let su35b = read(&fa2, AircraftId::Su35b);
    assert_eq!(rows(&su35b)[5], ("FAB1000.JT".to_string(), 1));
    assert_eq!(rows(&su35b)[6], ("FAB500.JT".to_string(), 2));
    // The snow MiG-29: retail has the gun at z -5 and the three AA-8 rows at
    // one place; VAR-3c (John, 2026-12-18) gives it the MiG-29's gun position
    // and station spread; VAR-3d (John, 2026-12-18: "Yeah let's look at all
    // MiG 29s") moves the two inboard rows' z from -5 to 1 so the missile
    // tails hang ahead of the trailing edge, on the MiG-29 as well.
    let mig29v = read(&fa2, AircraftId::Mig29v);
    assert_eq!(mig29v.hardpoints[4].position, [-5, -5, 60]);
    for (h, (x, z)) in mig29v.hardpoints[5..8]
        .iter()
        .zip([(20, 1), (25, 1), (50, -5)])
    {
        assert_eq!(
            (h.store.as_deref(), h.position),
            (Some("AA8.JT"), [x, -10, z])
        );
    }
    let mig29 = read(&fa2, AircraftId::Mig29);
    for (h, (x, z)) in mig29.hardpoints[5..8]
        .iter()
        .zip([(20, 1), (25, 1), (50, -5)])
    {
        assert_eq!(
            (h.store.as_deref(), h.position),
            (Some("AA8.JT"), [x, -10, z])
        );
    }
}

/// The shapes load with the layouts the interim rigs pin (CODE size, runtime
/// faces, state words and the gear word's added faces), and every shape's
/// header exponent is 8 (the default 1/3 ft a unit).
#[test]
fn the_variant_shapes_load_with_their_reviewed_layouts() {
    let Some(fa2) = fa2() else { return };
    /// (id, shape, CODE bytes, runtime faces, state words, gear word, faces the gear adds).
    type Layout = (
        AircraftId,
        &'static str,
        usize,
        usize,
        &'static [usize],
        usize,
        usize,
    );
    let table: [Layout; 13] = [
        (
            AircraftId::F16e,
            "F16E.SH",
            32176,
            357,
            &[0x8d80, 0x8d86, 0x8d8c, 0x8d98, 0x8d9e, 0x8da4],
            0x8d8c,
            25,
        ),
        (
            AircraftId::F16f,
            "F16F.SH",
            30432,
            356,
            &[0x86b0, 0x86b6, 0x86bc, 0x86c8, 0x86ce, 0x86d4],
            0x86bc,
            25,
        ),
        (
            AircraftId::F31e,
            "F31E.SH",
            21702,
            193,
            &[0x6490, 0x6496, 0x64a2, 0x64ae, 0x64b4, 0x64ba],
            0x64a2,
            24,
        ),
        (
            AircraftId::F31f,
            "F31F.SH",
            20262,
            197,
            &[0x5ef0, 0x5ef6, 0x5f02, 0x5f0e, 0x5f14, 0x5f1a],
            0x5f02,
            22,
        ),
        (
            AircraftId::F31v,
            "F31V.SH",
            21670,
            204,
            &[0x6470, 0x6476, 0x6482, 0x648e, 0x6494, 0x649a],
            0x6482,
            24,
        ),
        (
            AircraftId::F5ee,
            "F5EE.SH",
            21440,
            253,
            &[0x6390, 0x6396, 0x639c, 0x63a8, 0x63ae, 0x63b4],
            0x639c,
            6,
        ),
        (
            AircraftId::F5ev,
            "F5EV.SH",
            20848,
            253,
            &[0x6140, 0x6146, 0x614c, 0x6158, 0x615e, 0x6164],
            0x614c,
            6,
        ),
        (
            AircraftId::M2000e,
            "M20E.SH",
            18768,
            221,
            &[0x5920, 0x5926, 0x592c, 0x5938, 0x593e, 0x5944],
            0x592c,
            6,
        ),
        (
            AircraftId::RafaleE,
            "RAFE.SH",
            20102,
            209,
            &[0x5e50, 0x5e56, 0x5e62, 0x5e6e, 0x5e74, 0x5e7a],
            0x5e62,
            12,
        ),
        (
            AircraftId::RafaleF,
            "RAFF.SH",
            20668,
            221,
            &[0x6080, 0x6086, 0x6092, 0x609e, 0x60a4, 0x60aa, 0x60b0],
            0x6092,
            20,
        ),
        (
            AircraftId::Su35b,
            "SU35B.SH",
            27418,
            332,
            &[0x7af0, 0x7af6, 0x7afc, 0x7b08, 0x7b0e],
            0x7afc,
            18,
        ),
        (
            AircraftId::Su27v,
            "SU27V.SH",
            12800,
            146,
            &[0x41d0, 0x41d6, 0x41dc, 0x41e8, 0x41ee, 0x41f4],
            0x41dc,
            8,
        ),
        (
            AircraftId::Mig29v,
            "MIG2V.SH",
            10434,
            121,
            &[0x38b0, 0x38b6],
            0x38b6,
            6,
        ),
    ];
    for (id, name, code, faces, words, gear, plates) in table {
        assert_eq!(id.stem().to_string() + ".SH", name);
        let bytes = fa2.read(name).unwrap();
        assert_eq!(
            tore_formats::module::code(&bytes).unwrap().0.len(),
            code,
            "{name} CODE"
        );
        let shape = Shape::parse(&bytes).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(shape.faces.len(), faces, "{name}");
        assert_eq!(
            shape.state_words.iter().copied().collect::<Vec<_>>(),
            words.to_vec(),
            "{name}"
        );
        // The gear word adds `plates` faces by address (what the rig reads) and
        // the desert and snow X-31 shapes and the Rafale M's swap some out.
        let neutral: std::collections::BTreeSet<_> =
            shape.faces.iter().map(|f| f.address).collect();
        let down = Shape::with_state(&bytes, &[(gear, 1)].into()).unwrap();
        let down_addresses: std::collections::BTreeSet<_> =
            down.faces.iter().map(|f| f.address).collect();
        let removed = match id {
            AircraftId::F31e | AircraftId::F31v => 2,
            AircraftId::RafaleF => 10,
            _ => 0,
        };
        assert_eq!(
            down_addresses.difference(&neutral).count(),
            plates,
            "{name} gear faces added"
        );
        assert_eq!(
            neutral.difference(&down_addresses).count(),
            removed,
            "{name} gear faces swapped out"
        );
        assert_eq!(down.faces.len(), faces + plates - removed, "{name} gear");
    }
    // The F-15J, A-7A and F/A-18C share their base's shape.
    for id in [AircraftId::F15j, AircraftId::A7v, AircraftId::F18c] {
        assert_eq!(id.stem(), id.base().stem());
        assert_eq!(read(&fa2, id).shape, read(&fa2, id.base()).shape);
    }
}
