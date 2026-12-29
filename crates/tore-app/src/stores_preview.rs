//! `--stores-preview OUT_DIR`: offscreen renders of the pylons and stores
//! (docs/spec/stores-on-pylons.md, B3) on several aircraft with their
//! default loads: before (nothing drawn, as before B3), loaded, half spent
//! and empty, from outside; and a release sequence, each released store shown
//! a moment after it left its pylon. A development aid: no window opens,
//! ordinary poses place stores by hand. TORE_STORES_PREVIEW_FIRE also captures
//! actual fixed-tick trigger, bay and projectile simulation.
use crate::{
    AppResult,
    camera::Camera,
    reel::{Gpu, HEIGHT, WIDTH},
    render_snapshot::CombatArt,
    scenery::Scenery,
    snapshot::{ProjectilePose, RenderSnapshot, StorePose, store_poses},
    terrain::{Overrides, Terrain},
};
mod b52_clearance;
mod pod_clearance;
mod tu160_clearance;
mod tu95_clearance;
use std::path::Path;
use tore_formats::aircraft::{Aircraft, AircraftId};
use tore_sim::{
    attitude::Basis,
    combat::{countermeasures::Devices, live},
};

/// Feet above the ground the aircraft is posed at.
const HEIGHT_FT: f64 = 4000.;

/// The aircraft drawn, with a short file name each.
const AIRCRAFT: [(AircraftId, &str); 57] = [
    (AircraftId::F18, "f18d"),
    (AircraftId::F16C, "f16c"),
    (AircraftId::F14, "f14"),
    (AircraftId::A10, "a10"),
    (AircraftId::Su25, "su25"),
    (AircraftId::Mig29, "mig29"),
    (AircraftId::Av8, "av8"),
    (AircraftId::A4E, "a4e"),
    (AircraftId::F15, "f15"),
    (AircraftId::F4J, "f4j"),
    (AircraftId::F4E, "f4e"),
    (AircraftId::Rafale, "rafale"),
    (AircraftId::F4B, "f4b"),
    (AircraftId::Yak141, "yak141"),
    (AircraftId::X31, "x31"),
    (AircraftId::Su27, "su27"),
    (AircraftId::Su35, "su35"),
    (AircraftId::F104, "f104"),
    (AircraftId::Mig21, "mig21"),
    (AircraftId::Mig23, "mig23"),
    (AircraftId::A7, "a7"),
    (AircraftId::F22, "f22"),
    (AircraftId::Mig25, "mig25"),
    (AircraftId::F16A, "f16a"),
    (AircraftId::Mig31, "mig31"),
    (AircraftId::M2000, "m2000"),
    (AircraftId::F15E, "f15e"),
    (AircraftId::Gripen, "gripen"),
    (AircraftId::F5E, "f5e"),
    (AircraftId::Tornado, "tornado"),
    (AircraftId::TornadoClean, "tornadoc"),
    (AircraftId::Mf1, "mf1"),
    (AircraftId::B52, "b52"),
    (AircraftId::B2, "b2"),
    (AircraftId::F117, "f117"),
    (AircraftId::B1b, "b1b"),
    (AircraftId::Tu160, "tu160"),
    (AircraftId::F111, "f111"),
    (AircraftId::Tu26, "tu26"),
    (AircraftId::Tu95, "tu95"),
    (AircraftId::Su34, "su34"),
    // The variants batch (VAR-1, 2026-12-18).
    (AircraftId::F15j, "f15j"),
    (AircraftId::A7v, "a7v"),
    (AircraftId::F18c, "f18c"),
    (AircraftId::F16e, "f16e"),
    (AircraftId::F16f, "f16f"),
    (AircraftId::F31e, "f31e"),
    (AircraftId::F31f, "f31f"),
    (AircraftId::F31v, "f31v"),
    (AircraftId::F5ee, "f5ee"),
    (AircraftId::F5ev, "f5ev"),
    (AircraftId::M2000e, "m2000e"),
    (AircraftId::RafaleE, "rafalee"),
    (AircraftId::RafaleF, "rafalef"),
    (AircraftId::Su35b, "su35b"),
    (AircraftId::Su27v, "su27v"),
    (AircraftId::Mig29v, "mig29v"),
];

/// Camera eye and look point, feet right, up and forward of the aircraft,
/// and the vertical field of view in degrees.
const VIEWS: [(&str, [f64; 3], [f64; 3], f64); 7] = [
    ("front-low", [-38., -16., 62.], [0., -3., 0.], 40.),
    ("below-side", [55., -40., -20.], [0., -3., -2.], 45.),
    ("rear-high", [-30., 18., -75.], [0., -2., 0.], 40.),
    // Straight up at the belly from a little ahead, as a pass overhead
    // shows it (John's F-14 picture, 2026-10-14).
    ("below", [0.5, -95., 14.], [0., -3., 6.], 50.),
    // From the left, a little ahead and below, level with the wing: the
    // pylons under the wing seen side on (John's Yak-141 reference,
    // 2026-10-14).
    ("side-front", [-75., -12., 35.], [0., -1.5, 4.], 40.),
    // Straight ahead and a little below (John's A-10 picture, 2026-10-14).
    ("ahead", [0., -6., 75.], [0., -2.5, 0.], 34.),
    ("top", [0.5, 95., 14.], [0., 0., 6.], 50.),
];

pub fn run() -> AppResult<()> {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let [out] = args.as_slice() else {
        return Err("--stores-preview OUTPUT_DIRECTORY".into());
    };
    let out = Path::new(out);
    std::fs::create_dir_all(out)?;
    let assets = crate::reel::load_assets()?;
    let resources = &assets.theater_resources;
    let overrides = Overrides {
        // `TORE_STORES_PREVIEW_TIME=HH:MM` poses them at another hour (a
        // night or dusk check of the stores' lighting).
        time: Some(
            std::env::var("TORE_STORES_PREVIEW_TIME")
                .ok()
                .and_then(|t| {
                    let (h, m) = t.split_once(':')?;
                    Some([h.parse().ok()?, m.parse().ok()?])
                })
                .unwrap_or([13, 0]),
        ),
        wind: None,
        cloud_altitude: Some(0),
        redrawn_airports: crate::scenery::redrawn_airports()?,
        city_fill: crate::scenery::city_fill()?,
        city_fill_cap: crate::scenery::city_fill_cap()?,
    };
    let world = Terrain::for_mission(resources, "UKR", None, &overrides)?;
    let mut scenery = Scenery::build(resources, &world)?;
    let cpu = std::env::var_os("TORE_STORES_PREVIEW_CPU").is_some();
    let mut gpu = if cpu {
        None
    } else {
        Some(pollster::block_on(Gpu::new(&scenery))?)
    };
    // `TORE_STORES_PREVIEW_AIRCRAFT=f14,f15` draws only those.
    let only: Option<Vec<String>> = std::env::var("TORE_STORES_PREVIEW_AIRCRAFT")
        .ok()
        .map(|list| list.split(',').map(str::to_owned).collect());
    let fleet: Vec<_> = AircraftId::SELECTABLE
        .into_iter()
        .map(|id| {
            let short = AIRCRAFT.iter().find(|(known, _)| *known == id).map_or_else(
                || {
                    id.selection_key()
                        .trim_end_matches(".PT")
                        .to_ascii_lowercase()
                },
                |(_, short)| (*short).to_owned(),
            );
            (id, short)
        })
        .collect();
    for (id, short) in fleet
        .into_iter()
        .filter(|(_, short)| only.as_ref().is_none_or(|o| o.iter().any(|s| s == short)))
    {
        // Each exact identity owns its atlas, including the remodelled F-22N.
        if let Some(gpu) = &mut gpu {
            gpu.sim.clear_aircraft();
        }
        let airframe = crate::aircraft::Airframe::load(resources, id)?;
        if std::env::var_os("TORE_STORES_PREVIEW_GEOMETRY").is_some() {
            let shape = tore_formats::shape::Shape::parse(&resources[&airframe.profile.shape])?
                .scaled(tore_formats::aircraft::scale::shape_axis_scale_f32(id));
            for face in &shape.faces {
                println!(
                    "Preview face: {short} {:x} {:?} {:?}",
                    face.address, face.normal, face.positions
                );
            }
        }
        let profile =
            Aircraft::parse_as(resources.get(id.pt()).ok_or("missing aircraft record")?, id)?;
        let mut loadout = tore_sim::combat::loadout::Loadout::new(&profile, |name| {
            resources
                .get(name)
                .cloned()
                .ok_or_else(|| std::io::Error::other(format!("missing {name}")))
        })?;
        // Opt-in to the existing ordnance-screen Cheat for geometry checks
        // of real carriage that the retail compatibility masks disallow.
        loadout.cheat = std::env::var_os("TORE_STORES_PREVIEW_CHEAT").is_some();
        if std::env::var_os("TORE_STORES_PREVIEW_CATALOG").is_some() {
            for row in loadout.editable_stations() {
                if let Some(slot) = row.weapon {
                    for name in tore_sim::combat::loadout::SUPPORTED_WEAPONS {
                        let Some(bytes) = resources.get(*name) else {
                            continue;
                        };
                        let weapon = tore_formats::weapons::Weapon::parse(name, bytes)?;
                        let capacity = loadout.capacity(slot, &weapon);
                        if capacity > 0 {
                            println!(
                                "Preview choice: {short} row={} {name}:{capacity}",
                                row.hardpoint
                            );
                        }
                    }
                }
                if let Some(slot) = row.tank {
                    for (name, bytes) in resources.iter().filter(|(name, _)| name.ends_with(".GAS"))
                    {
                        let tank = live::TankStore::parse(name, bytes)?;
                        let capacity = loadout.tank_capacity(slot, &tank);
                        if capacity > 0 {
                            println!(
                                "Preview choice: {short} row={} {name}:{capacity}",
                                row.hardpoint
                            );
                        }
                    }
                }
            }
        }
        // Fill each row with its current candidate through the same capacity
        // rules as Load Ordnance. An installed tank keeps its shared row.
        if std::env::var_os("TORE_STORES_PREVIEW_FULL").is_some() {
            for row in loadout.editable_stations() {
                if let Some(tank) = row
                    .tank
                    .filter(|&t| loadout.configuration.tanks[t].quantity > 0)
                {
                    if let Some(store) = loadout.configuration.tanks[tank].store.clone() {
                        loadout.select_tank(tank, store)?;
                    }
                } else if let Some(slot) = row.weapon {
                    let weapon = loadout.configuration.stations[slot].weapon.clone();
                    if loadout.capacity(slot, &weapon) > 0 {
                        loadout.select(slot, weapon)?;
                    }
                }
            }
        }
        // Development fixtures use the ordnance screen's compatibility and
        // selection path, keyed by source row, not by weapon-slot index.
        for entry in std::env::var("TORE_STORES_PREVIEW_RECORDS")
            .unwrap_or_default()
            .split(',')
            .filter(|s| !s.is_empty())
        {
            let (row, load) = entry.split_once('=').ok_or("expected ROW=STORE:COUNT")?;
            let row = row.parse::<usize>()?;
            let (store, count) = load.split_once(':').ok_or("expected STORE:COUNT")?;
            let count = count.parse::<u16>()?;
            let bytes = resources.get(store).ok_or("missing fixture store")?;
            if store.ends_with(".GAS") {
                let slot = loadout
                    .configuration
                    .tanks
                    .iter()
                    .position(|t| t.hardpoint == row)
                    .ok_or("no tank row")?;
                loadout.select_tank(slot, live::TankStore::parse(store, bytes)?)?;
                if count > loadout.configuration.tanks[slot].quantity {
                    return Err("tank count above capacity".into());
                }
                loadout.configuration.tanks[slot].quantity = count;
                loadout.refresh_equipment()?;
            } else {
                let slot = loadout
                    .configuration
                    .hardpoint_slots
                    .get(row)
                    .copied()
                    .flatten()
                    .ok_or("no weapon row")?;
                loadout.select(slot, tore_formats::weapons::Weapon::parse(store, bytes)?)?;
                if count > loadout.quantities[slot] {
                    return Err("weapon count above capacity".into());
                }
                loadout.quantities[slot] = count;
            }
        }
        // `TORE_STORES_PREVIEW_FUEL=POUNDS` sets the internal fuel (a bomber
        // loaded with bay stores is over its maximum weight at the default
        // tank, B52-5).
        if let Some(fuel) = std::env::var("TORE_STORES_PREVIEW_FUEL")
            .ok()
            .and_then(|value| value.parse::<f64>().ok())
        {
            loadout.fuel_lbs = fuel.clamp(0., loadout.internal_capacity_lbs);
        }
        for (station, count) in loadout
            .configuration
            .stations
            .iter_mut()
            .zip(&loadout.quantities)
        {
            station.count = *count;
        }
        let mut config = loadout.configuration.clone();
        // Preview only: compare new table entries to generic placement of
        // the recorded stations. This never changes flight configuration.
        if std::env::var("TORE_STORES_PREVIEW_RECORDED_STATIONS")
            .is_ok_and(|list| list == "1" || list.split(',').any(|name| name == short))
        {
            let shape = tore_formats::shape::Shape::parse(
                resources.get(&profile.shape).ok_or("missing shape")?,
            )?
            .scaled(tore_formats::aircraft::scale::shape_axis_scale_f32(
                profile.id,
            ));
            let model = tore_sim::combat::hardpoints::Underside::of(
                &shape,
                tore_sim::combat::debris::scale(profile.id),
            );
            let axes = tore_formats::aircraft::scale::right_up_forward(profile.id);
            for (row, h) in profile.hardpoints.iter().enumerate() {
                let (mount, rack) =
                    tore_sim::combat::hardpoints::placed_scaled(h, Some(&model), axes);
                if let Some(slot) = config.hardpoint_slots[row] {
                    config.stations[slot].mount = mount;
                    config.stations[slot].rack = rack;
                }
                for tank in config.tanks.iter_mut().filter(|t| t.hardpoint == row) {
                    tank.mount = mount;
                    tank.rack = rack;
                }
            }
        }
        // Optional geometry-fit fixture: ROW=RIGHT,UP,FORWARD, feet.
        if let Ok(value) = std::env::var("TORE_STORES_PREVIEW_MOUNT") {
            let (row, point) = value
                .split_once('=')
                .ok_or("expected ROW=RIGHT,UP,FORWARD")?;
            let row = row.parse::<usize>()?;
            let point: Vec<f64> = point.split(',').map(str::parse).collect::<Result<_, _>>()?;
            let point: [f64; 3] = point
                .try_into()
                .map_err(|_| "expected three mount coordinates")?;
            if !point.iter().all(|v| v.is_finite()) {
                return Err("nonfinite preview mount".into());
            }
            let slot = config
                .hardpoint_slots
                .get(row)
                .copied()
                .flatten()
                .ok_or("missing fixture row")?;
            config.stations[slot].mount = point;
        }
        // `TORE_STORES_PREVIEW_SWEEP=DEGREES` (25 to 67) poses a swing wing
        // at that sweep: the wing is drawn swept and the swivelling wing
        // stations ride it (TOR-5, `tore_sim::combat::swing`).
        let sweep = std::env::var("TORE_STORES_PREVIEW_SWEEP")
            .ok()
            .and_then(|v| v.parse::<f64>().ok());
        // Update (F111-3, 2026-11-15): the swing wing is the aircraft's own
        // (`swing::spec`), so the F-111F is posed 16 to 72.5 degrees.
        let turn = sweep
            .zip(tore_sim::combat::swing::spec(id))
            .map_or(0., |(degrees, spec)| {
                spec.turn(spec.speed_for_sweep(degrees), 0., 0.)
            });
        config.set_wing_turn(turn);
        // `TORE_STORES_PREVIEW_COUNTS=f18d:2=8,a10:1=6` loads those
        // stations with that many stores (a rack close-up); the output
        // names carry `-n<station>x<count>` for each.
        let mut short = short.to_owned();
        for (station, count) in counts(&short) {
            if let Some(s) = config.stations.get_mut(station) {
                s.count = count;
                short = format!("{short}-n{station}x{count}");
            }
        }
        let short = short.as_str();
        // `TORE_STORES_PREVIEW_SECTIONS=FEET` prints the model's underside
        // (feet up: the lowest face from FEET up to 12 ft above it, a
        // number that does not parse reads from -12) every half foot out
        // and every two feet along: where nacelles, a tunnel and a glove
        // are when placing stations.
        if let Some(from) = std::env::var("TORE_STORES_PREVIEW_SECTIONS")
            .ok()
            .map(|v| v.parse().unwrap_or(-12.))
        {
            for forward in (-12..=14).rev().map(|k| f64::from(k) * 2.) {
                let row: Vec<String> = (0..=60)
                    .map(|k| {
                        airframe
                            .underside(f64::from(k) * 0.5, forward, from, 0)
                            .map_or("   .".into(), |h| format!("{h:5.1}"))
                    })
                    .collect();
                println!(
                    "Stores preview: {short} section fwd {forward:5.1}: {}",
                    row.join("")
                );
            }
        }
        for (index, h) in profile.hardpoints.iter().enumerate() {
            println!(
                "Stores preview: {short} hardpoint {index} at {:?} pylon top {:?}",
                (h.position, h.location, h.flags, &h.store, h.count),
                airframe.pylon_top(index)
            );
        }
        // Each loaded external station: the record, where its stores hang
        // and how deep the drawn model's underside is over each store's lugs.
        for (index, s) in config.stations.iter().enumerate() {
            if !s.rack.location().external() || live::is_gun(&s.weapon) || s.count == 0 {
                continue;
            }
            let size = s.size();
            let points: Vec<String> = (0..s.count)
                .map(|n| {
                    let p = s.release_point(u32::from(n));
                    let lugs = p[1] + size.top;
                    let depth = airframe
                        .underside(p[0], p[2], lugs, 6)
                        .map(|u| format!("{:.2}", u - lugs));
                    format!(
                        "[{:.2} {:.2} {:.2}] depth {}",
                        p[0],
                        p[1],
                        p[2],
                        depth.as_deref().unwrap_or("rail")
                    )
                })
                .collect();
            println!(
                "Stores preview: {short} station {index} {} x{} {:?} record {:.2?} over {:?}: {}",
                s.weapon.source,
                s.count,
                s.rack.location(),
                s.mount,
                s.rack.over,
                points.join("; ")
            );
        }
        println!(
            "Stores preview: {short} external fuel {:.0} lb",
            config.external_fuel_lbs.iter().sum::<f64>()
        );
        for t in &config.tanks {
            println!(
                "Stores preview: {short} tank hardpoint {} x{} record {:.2?} over {:?}",
                t.hardpoint, t.quantity, t.mount, t.rack.over
            );
        }
        let mut art = CombatArt::load(resources)?;
        art.add_weapon_shapes(&config, resources);
        let full = |index: usize| {
            config
                .stations
                .get(index)
                .map_or(0, |s| u32::from(s.count) * live::pod_rounds(&s.weapon))
        };
        let loaded = |index: usize| config.stations.get(index).is_some_and(|s| s.count > 0);
        let loads: [(&str, Vec<StorePose>); 4] = [
            ("before", Vec::new()),
            ("loaded", store_poses(&config, full, loaded)),
            (
                "half",
                store_poses(&config, |i| full(i).div_ceil(2), loaded),
            ),
            ("empty", store_poses(&config, |_| 0, loaded)),
        ];
        clip_report(short, &airframe, &art, &loads[1].1, turn);
        if std::env::var_os("TORE_STORES_PREVIEW_PODCLEAR").is_some() {
            pod_clearance::pylon_centres(short, &airframe, &loads[1].1, sweep.unwrap_or(25.));
            pod_clearance::report(
                short,
                &airframe,
                &art,
                &loads[1].1,
                sweep.unwrap_or(25.),
                airframe.start(&world),
            );
            continue;
        }
        if std::env::var_os("TORE_STORES_PREVIEW_CLEARANCE").is_some() {
            clearance_report(short, &airframe, &art, &loads[1].1);
        }
        if std::env::var_os("TORE_STORES_PREVIEW_B52CLEAR").is_some() {
            b52_clearance::report(
                short,
                id,
                &airframe,
                &art,
                &loads[1].1,
                &airframe.start(&world),
            );
            continue;
        }
        if std::env::var_os("TORE_STORES_PREVIEW_TU160CLEAR").is_some() {
            tu160_clearance::report(
                short,
                id,
                &airframe,
                &art,
                &loads[1].1,
                &airframe.start(&world),
            );
            continue;
        }
        if std::env::var_os("TORE_STORES_PREVIEW_T95CLEAR").is_some() {
            tu95_clearance::report(
                short,
                id,
                &airframe,
                &art,
                &loads[1].1,
                &airframe.start(&world),
            );
            continue;
        }
        if std::env::var_os("TORE_STORES_PREVIEW_BAYCLEAR").is_some() {
            bay_clearance(short, id, &airframe, &art, &loads[1].1);
            continue;
        }
        if std::env::var_os("TORE_STORES_PREVIEW_AUDIT").is_some() {
            audit(short, &profile, &config, &airframe, &art, &loads[1].1);
            continue;
        }
        let mut state = airframe.start(&world);
        let ground = f64::from(world.height(state.position[0] as f32, state.position[2] as f32));
        state.position[1] = ground.max(0.) + HEIGHT_FT;
        state.gear = 0.;
        // `TORE_STORES_PREVIEW_FLAPS=0..1` poses the flaps (the B-52's pylons
        // beside its drooping flap strips, B52-5); `TORE_STORES_PREVIEW_GEAR=1` the gear.
        state.flaps = std::env::var("TORE_STORES_PREVIEW_FLAPS")
            .ok()
            .and_then(|value| value.parse::<f64>().ok())
            .map_or(0., |value| value.clamp(0., 1.));
        if std::env::var_os("TORE_STORES_PREVIEW_GEAR").is_some() {
            state.gear = 1.;
        }
        if let Some((degrees, spec)) = sweep.zip(tore_sim::combat::swing::spec(id)) {
            state.speed = spec.speed_for_sweep(degrees);
        }
        state.yaw = 0.;
        state.pitch = 0.;
        state.bank = 0.;
        state.bay = std::env::var("TORE_STORES_PREVIEW_BAY")
            .ok()
            .map(|value| value.parse::<f64>())
            .transpose()?
            .unwrap_or(0.)
            .clamp(0., 1.);
        if let Ok(row) = std::env::var("TORE_STORES_PREVIEW_FIRE") {
            let row = row.parse::<usize>()?;
            loadout.configuration = config.clone();
            loadout.quantities = config.stations.iter().map(|s| s.count).collect();
            firing_frames(
                gpu.as_mut().ok_or("firing preview needs GPU rendering")?,
                &mut scenery,
                &world,
                &art,
                &airframe,
                &loadout,
                state,
                row,
                short,
                out,
            )?;
            continue;
        }
        if cpu {
            for (view, eye, look, fov) in VIEWS {
                if (["below", "side-front", "ahead", "top"].contains(&view)
                    || std::env::var_os("TORE_STORES_PREVIEW_ALL_VIEWS").is_some())
                    && preview_view(view)
                {
                    cpu_render(
                        &mut scenery,
                        &world,
                        &art,
                        &airframe,
                        &state,
                        &loads[1].1,
                        (eye, look, fov),
                        &out.join(format!("{short}-loaded-{view}.png")),
                    )?;
                }
            }
            continue;
        }
        let gpu = gpu.as_mut().expect("GPU preview initialized");
        // `TORE_STORES_PREVIEW_CAMERAS=NAME:EX,EY,EZ:LX,LY,LZ:FOV|...` draws the
        // loaded aircraft from those cameras only (eye and look point in feet
        // right, up and forward of the aircraft; the file is
        // `SHORT-camera-NAME.png`): the TOR-13 pod frames.
        if let Ok(cameras) = std::env::var("TORE_STORES_PREVIEW_CAMERAS") {
            for entry in cameras.split('|').filter(|e| !e.is_empty()) {
                let parts: Vec<&str> = entry.split(':').collect();
                let [name, eye, look, fov] = parts.as_slice() else {
                    return Err("expected NAME:EX,EY,EZ:LX,LY,LZ:FOV".into());
                };
                let point = |text: &str| -> Result<[f64; 3], Box<dyn std::error::Error>> {
                    let v: Vec<f64> = text.split(',').map(str::parse).collect::<Result<_, _>>()?;
                    v.try_into()
                        .map_err(|_| "expected three coordinates".into())
                };
                render(
                    gpu,
                    &mut scenery,
                    &world,
                    &art,
                    &airframe,
                    &state,
                    &loads[1].1,
                    &[],
                    (point(eye)?, point(look)?, fov.parse()?),
                    &out.join(format!("{short}-camera-{name}.png")),
                )?;
            }
            continue;
        }
        let close_only = std::env::var_os("TORE_STORES_PREVIEW_CLOSE").is_some();
        let loaded_only = std::env::var_os("TORE_STORES_PREVIEW_LOADED_ONLY").is_some();
        for (load, stores) in &loads {
            if loaded_only && *load != "loaded" {
                continue;
            }
            for (view, eye, look, fov) in VIEWS {
                if close_only || !preview_view(view) {
                    continue;
                }
                let name = format!("{short}-{load}-{view}.png");
                render(
                    gpu,
                    &mut scenery,
                    &world,
                    &art,
                    &airframe,
                    &state,
                    stores,
                    &[],
                    (eye, look, fov),
                    &out.join(&name),
                )?;
            }
        }
        if loaded_only {
            continue;
        }
        // Close-ups of the loaded aircraft's joins: the outermost station
        // (a wingtip rail where there is one) and the busiest wing station,
        // from below and ahead, and from behind and below.
        let external: Vec<_> = config
            .stations
            .iter()
            .filter(|s| s.rack.location().drawn() && !live::is_gun(&s.weapon) && s.count > 0)
            .collect();
        let tip = external
            .iter()
            .map(|s| s.release_point(0))
            .max_by(|a, b| a[0].abs().total_cmp(&b[0].abs()));
        let wing = external
            .iter()
            .filter(|s| {
                matches!(
                    s.rack.location(),
                    tore_sim::combat::hardpoints::Location::Wing
                        | tore_sim::combat::hardpoints::Location::Separate
                        | tore_sim::combat::hardpoints::Location::Beam
                )
            })
            .max_by_key(|s| s.count)
            .map(|s| s.release_point(0));
        let fuselage = external
            .iter()
            .filter(|s| {
                matches!(
                    s.rack.location(),
                    tore_sim::combat::hardpoints::Location::Fuselage
                        | tore_sim::combat::hardpoints::Location::Tunnel
                        | tore_sim::combat::hardpoints::Location::Centerline
                )
            })
            .max_by_key(|s| s.count)
            .map(|s| s.release_point(0));
        // The station with the most stores on one pylon (a rack).
        let rack = external
            .iter()
            .filter(|s| s.rack.location() != tore_sim::combat::hardpoints::Location::Wingtip)
            .map(|s| {
                let per_side = s.rack.sides(s.mount, s.count)[0].max(1);
                (per_side / s.rack.pylons(per_side), s)
            })
            .filter(|(on, _)| *on >= 2)
            .max_by_key(|(on, _)| *on)
            .map(|(_, s)| s.release_point(0));
        // A fitted equipment pod body (a fixed designator/FLIR/jammer pod or a
        // loaded designator pod, EQ-2): close on its drawn centre so the
        // fitted body is reviewed like any other store.
        let pod = loads[1]
            .1
            .iter()
            .filter(|s| s.look == crate::snapshot::StoreLook::Pod)
            .flat_map(crate::pylons::hung)
            .find(|h| h.held)
            .map(|h| h.centre);
        let close = [
            ("tip", tip),
            ("wing", wing),
            ("fuselage", fuselage),
            ("rack", rack),
            ("pod", pod),
        ];
        for (name, target) in close {
            let Some(t) = target else { continue };
            let t = [t[0].abs(), t[1], t[2]];
            let views = if name == "rack" {
                // Close in on the bar: straight ahead, behind and below.
                [
                    ("front", [t[0] + 2., t[1] - 4., t[2] + 18.]),
                    ("rear", [t[0] + 2.5, t[1] - 4.5, t[2] - 18.]),
                    ("ahead", [t[0] + 0.2, t[1] - 1., t[2] + 22.]),
                    ("side", [t[0] + 5., t[1] - 13., t[2] + 1.]),
                    ("behind", [t[0] + 0.3, t[1] - 1.5, t[2] - 20.]),
                ]
            } else {
                [
                    ("front", [t[0] + 7., t[1] - 6., t[2] + 22.]),
                    ("rear", [t[0] + 5., t[1] - 7., t[2] - 22.]),
                    ("ahead", [t[0] + 0.5, t[1] - 0.5, t[2] + 30.]),
                    ("side", [t[0] + 18., t[1] - 5., t[2]]),
                    // Straight along the station from behind and a little
                    // below, where a nacelle or intake hides it from ahead.
                    ("behind", [t[0] + 0.5, t[1] - 1.5, t[2] - 24.]),
                ]
            };
            for (view, eye) in views {
                render(
                    gpu,
                    &mut scenery,
                    &world,
                    &art,
                    &airframe,
                    &state,
                    &loads[1].1,
                    &[],
                    (eye, t, 34.),
                    &out.join(format!("{short}-close-{name}-{view}.png")),
                )?;
            }
        }
        // The release sequence: each release takes one store from its
        // pylon (the side the rule picks), and that store is drawn a fifth
        // of a second after it left, 0.6 ft lower.
        let mut rounds: Vec<u32> = (0..config.stations.len()).map(full).collect();
        let order: Vec<usize> = (0..config.stations.len())
            .filter(|i| {
                let s = &config.stations[*i];
                s.rack.location().drawn() && !live::is_gun(&s.weapon) && s.count > 0
            })
            .collect();
        let mut frame = 0;
        for station in order.into_iter().filter(|_| !close_only) {
            while rounds[station] > 0 && frame < 12 {
                let s = &config.stations[station];
                let debit = u32::from(s.weapon.burst.actual_rounds_per_game).max(1);
                rounds[station] = rounds[station].saturating_sub(debit);
                let units = tore_sim::combat::hardpoints::units(rounds[station], debit);
                let mount = s.release_point(units);
                let basis = Basis::new(state.yaw, state.pitch, state.bank);
                let position: [f64; 3] = std::array::from_fn(|i| {
                    state.position[i]
                        + basis.right[i] * mount[0]
                        + basis.up[i] * (mount[1] - 0.6)
                        + basis.forward[i] * mount[2]
                });
                let flying = vec![ProjectilePose {
                    id: frame as u32 + 1,
                    owner: 0,
                    weapon: s.weapon.source.clone(),
                    shape: s.weapon.shape.clone(),
                    gun: false,
                    tracer: false,
                    position,
                    previous: position,
                    direction: basis.forward,
                    target: None,
                    incoming: false,
                    speed_f8: 0,
                    powered: false,
                }];
                let stores = store_poses(&config, |i| rounds[i], loaded);
                state.bay = f64::from(s.rack.location().bay());
                let (_, eye, look, fov) = VIEWS[3];
                render(
                    gpu,
                    &mut scenery,
                    &world,
                    &art,
                    &airframe,
                    &state,
                    &stores,
                    &flying,
                    (eye, look, fov),
                    &out.join(format!("{short}-release-slot{station}-{frame:02}.png")),
                )?;
                frame += 1;
            }
        }
    }
    Ok(())
}

fn preview_view(view: &str) -> bool {
    std::env::var("TORE_STORES_PREVIEW_VIEWS")
        .map_or(true, |views| views.split(',').any(|wanted| wanted == view))
}

/// The `TORE_STORES_PREVIEW_COUNTS` entries for aircraft `short`:
/// (station index, store count).
fn counts(short: &str) -> Vec<(usize, u16)> {
    std::env::var("TORE_STORES_PREVIEW_COUNTS")
        .unwrap_or_default()
        .split(',')
        .filter_map(|entry| {
            let (aircraft, load) = entry.split_once(':')?;
            let (station, count) = load.split_once('=')?;
            (aircraft == short).then_some((station.parse().ok()?, count.parse().ok()?))
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    gpu: &mut Gpu,
    scenery: &mut Scenery,
    world: &Terrain,
    art: &CombatArt,
    airframe: &crate::aircraft::Airframe,
    state: &crate::flight::State,
    stores: &[StorePose],
    flying: &[ProjectilePose],
    (eye, look, fov): ([f64; 3], [f64; 3], f64),
    path: &Path,
) -> AppResult<()> {
    let basis = Basis::new(state.yaw, state.pitch, state.bank);
    let place = |p: [f64; 3]| -> [f64; 3] {
        std::array::from_fn(|i| {
            state.position[i] + basis.right[i] * p[0] + basis.up[i] * p[1] + basis.forward[i] * p[2]
        })
    };
    let mut camera = Camera::new();
    camera.position = place(eye);
    let target = place(look);
    let d: [f64; 3] = std::array::from_fn(|i| target[i] - camera.position[i]);
    camera.yaw = d[0].atan2(d[2]) as f32;
    camera.pitch = d[1].atan2(d[0].hypot(d[2])) as f32;
    camera.zoom = (30_f64.to_radians().tan() / (fov / 2.).to_radians().tan()) as f32;
    camera.near_clip = 1.;
    scenery.resolve_palette(world, camera.position[1]);
    scenery.set_origin(camera.position);
    let device = &gpu.device;
    let queue = &gpu.queue;
    let devices = Devices::default();
    let empty = tore_sim::combat::smoke::Smoke::default();
    gpu.sim.vapor(device, queue, &[]);
    gpu.sim
        .smoke(device, queue, &art.smoke, [&empty, &empty], &devices);
    gpu.sim.effects(device, queue, &art.effects, &[], &[]);
    let snapshot = RenderSnapshot {
        projectiles: flying.to_vec(),
        ..RenderSnapshot::default()
    };
    gpu.sim.combat(
        device,
        queue,
        &crate::render_snapshot::combat_geometry(
            &snapshot, art, airframe, state, &camera, world, scenery,
        ),
    );
    let mut vertices = airframe.vertices(state, &camera, world, scenery);
    vertices.extend(crate::pylons::for_flown(
        stores, state, airframe, art, scenery,
    ));
    gpu.sim.aircraft(device, queue, airframe, &vertices);
    let pixels = gpu.pixels(&camera, world, scenery)?;
    std::fs::write(
        path,
        crate::replay::png::encode_rgba(WIDTH, HEIGHT, &pixels)?,
    )?;
    println!("Stores preview: {}", path.display());
    Ok(())
}

/// Exercise the actual trigger, flight devices and projectile simulation.
/// TORE_STORES_PREVIEW_FIRE is a hardpoint row, with the chosen preview load.
#[allow(clippy::too_many_arguments)]
fn firing_frames(
    gpu: &mut Gpu,
    scenery: &mut Scenery,
    world: &Terrain,
    art: &CombatArt,
    airframe: &crate::aircraft::Airframe,
    load: &tore_sim::combat::loadout::Loadout,
    mut state: crate::flight::State,
    row: usize,
    short: &str,
    out: &Path,
) -> AppResult<()> {
    let slot = load
        .configuration
        .hardpoint_slots
        .get(row)
        .copied()
        .flatten()
        .ok_or("missing firing row")?;
    if load.quantities[slot] == 0 {
        return Err("firing preview row is empty".into());
    }
    let bay = load.configuration.stations[slot].rack.location().bay();
    let fire_camera = match std::env::var("TORE_STORES_PREVIEW_FIRE_CAMERA") {
        Ok(text) => {
            let parts: Vec<&str> = text.split(':').collect();
            let [eye, look, fov] = parts.as_slice() else {
                return Err("expected EX,EY,EZ:LX,LY,LZ:FOV".into());
            };
            let point = |text: &str| -> AppResult<[f64; 3]> {
                let v: Vec<f64> = text.split(',').map(str::parse).collect::<Result<_, _>>()?;
                v.try_into()
                    .map_err(|_| "expected three coordinates".into())
            };
            Some((point(eye)?, point(look)?, fov.parse::<f64>()?))
        }
        Err(_) => None,
    };
    let mut combat = crate::combat::Combat::with_loadout(airframe, load)?;
    combat.reset(&mut state)?;
    state.bay = 0.;
    state.bay_open = false;
    state.bay_auto_open = false;
    for _ in 0..=load.configuration.stations.len() {
        if combat.state.own().selected == slot && combat.state.own().armed {
            break;
        }
        combat.command(
            live::Command::NextSelection,
            crate::combat::launcher(&state),
        );
    }
    combat.command(
        live::Command::ToggleSeekerMode,
        crate::combat::launcher(&state),
    );
    let mut fired = None;
    // `TORE_STORES_PREVIEW_PRESSES=N` presses the trigger N times, one press a
    // bomb, 12 ticks apart once the first has left (a ripple through a bay
    // grid, B2-5): every release prints its station and where it left.
    let presses = std::env::var("TORE_STORES_PREVIEW_PRESSES")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1);
    let mut pressed = 0;
    let mut last_release = 0;
    for tick in 0..=400 + 12 * u64::from(presses) {
        if tick > 0 {
            let press =
                pressed < presses && (tick == 1 || fired.is_some() && tick >= last_release + 12);
            if press {
                pressed += 1;
            }
            combat.own_trigger().input.space(press, false, false);
            // The point the next store leaves, read before the release.
            let before: Vec<_> = combat
                .state
                .own()
                .configuration()
                .stations
                .iter()
                .enumerate()
                .map(|(i, s)| s.next_release_point(u32::from(combat.state.own().rounds(i))))
                .collect();
            state.step(&crate::flight::PilotInput::default(), |x, z| {
                f64::from(world.height(x as f32, z as f32))
            });
            let events = combat.step(&mut state, world)?;
            if presses > 1 {
                for event in &events {
                    if let live::Event::Fired { station, .. } = event {
                        last_release = tick;
                        fired.get_or_insert(tick);
                        println!(
                            "Stores ripple: {short} tick={tick} station={station} at [{:.2} {:.2} {:.2}] bay={:.3} remaining={}",
                            before[*station][0],
                            before[*station][1],
                            before[*station][2],
                            state.bay,
                            combat.state.own().rounds(*station)
                        );
                    }
                }
            }
            if events
                .iter()
                .any(|e| matches!(e, live::Event::Fired { station, .. } if *station == slot))
            {
                fired.get_or_insert(tick);
                println!(
                    "Stores firing: {short} row={row} tick={tick} bay={:.3} remaining={}",
                    state.bay,
                    combat.state.own().rounds(slot)
                );
                if bay && state.bay < 0.95 || !bay && state.bay > 0. {
                    return Err("firing preview door gate differs".into());
                }
            }
        }
        // `TORE_STORES_PREVIEW_FIRE_CAMERA=EX,EY,EZ:LX,LY,LZ:FOV` (feet right, up
        // and forward of the aircraft) draws the release from that camera
        // every 12 ticks through the doors' opening, the release and the
        // doors' closing (F117-5); without it the frames are the fixed few.
        let sequence =
            fire_camera.is_some() && tick % 12 == 0 && tick <= 300 + 12 * u64::from(presses);
        if tick == 0
            || tick == 60
            || tick == 400
            || sequence
            || fired.is_some_and(|first| [first, first + 3, first + 12].contains(&tick))
        {
            let own = combat.state.own();
            let stores = store_poses(
                own.configuration(),
                |i| u32::from(own.rounds(i)),
                |i| own.was_loaded(i),
            );
            let snapshot = combat.snapshot(combat.own_id(), &state, None);
            let (_, eye, look, fov) = VIEWS[3];
            render(
                gpu,
                scenery,
                world,
                art,
                airframe,
                &state,
                &stores,
                &snapshot.projectiles,
                fire_camera.unwrap_or((eye, look, fov)),
                &out.join(format!("{short}-fire-row{row}-t{tick:03}.png")),
            )?;
        }
    }
    if fired.is_none() || state.bay > 0. {
        return Err("firing preview failed to release and close".into());
    }
    println!("Stores firing: {short} row={row} PASS");
    Ok(())
}

/// `--stores-sizes`: measurement table of every weapon shape (length, body
/// width, fin span, height, and the shape's header scale) and every
/// registered aircraft's drawn length, span and height, feet, as drawn.
pub fn sizes() -> AppResult<()> {
    let assets = crate::reel::load_assets()?;
    let resources = &assets.theater_resources;
    println!("weapon\tname\tshape\texp_scale\tlength\twidth\theight\ttop\tmiddle\tbody(20..80%)");
    for (key, bytes) in resources {
        if !key.ends_with(".JT") {
            continue;
        }
        let Ok(w) = tore_formats::weapons::Weapon::parse(key, bytes) else {
            continue;
        };
        let Some(shape_name) = w.shape.as_deref() else {
            continue;
        };
        let Some(sb) = resources.get(shape_name) else {
            continue;
        };
        let Ok(shape) = tore_formats::shape::Shape::parse(sb) else {
            continue;
        };
        let exp = tore_formats::shape::object_scale(sb).unwrap_or(0.);
        if let Some(real) = crate::store_sizes::real_size(shape_name) {
            let fitted = crate::store_sizes::fitted(&shape, &real, real.span);
            let b = crate::store_sizes::body(&shape);
            let f = crate::store_sizes::body(&fitted);
            println!("fit\t{key}\t{shape_name}\tretail {b:.2?}\tfitted {f:.2?}");
        }
        println!(
            "fins\t{key}\t{shape_name}\tclock {:.1?}\troll {:.1}",
            crate::store_sizes::fin_clock(&shape),
            crate::store_sizes::carried_roll(&shape)
        );
        let [low, high] = bounds(
            shape
                .faces
                .iter()
                .filter(|f| !matches!(f.subtype, 0x4c | 0x5c | 0x6c | 0x7c)),
        );
        let body: Vec<String> = [0.2, 0.35, 0.5, 0.65, 0.8]
            .iter()
            .map(|t| {
                let c = low[1] + t * (high[1] - low[1]);
                let [w, h] = section(&shape, c);
                format!("{w:.2}x{h:.2}")
            })
            .collect();
        println!(
            "{key}\t{}\t{shape_name}\t{exp}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\t{}",
            w.name,
            high[1] - low[1],
            high[0] - low[0],
            high[2] - low[2],
            high[2],
            (high[1] + low[1]) / 2.,
            body.join(" ")
        );
    }
    println!("aircraft\tscale\tlength\tspan\theight");
    for id in AircraftId::ALL {
        let Ok(airframe) = crate::aircraft::Airframe::load(resources, id) else {
            continue;
        };
        let scale = f64::from(airframe.animation_scale());
        let Some(shape) = airframe.poses.first() else {
            continue;
        };
        let [low, high] = bounds(
            shape
                .faces
                .iter()
                .filter(|f| !matches!(f.subtype, 0x4c | 0x5c | 0x6c | 0x7c)),
        );
        let s = 3. * scale;
        println!(
            "{id:?}\t{scale:.4}\t{:.2}\t{:.2}\t{:.2}",
            (high[1] - low[1]) * s,
            (high[0] - low[0]) * s,
            (high[2] - low[2]) * s
        );
    }
    Ok(())
}

/// Lowest and highest corner of `faces`, feet at a third of a foot a unit.
fn bounds<'a>(faces: impl Iterator<Item = &'a tore_formats::shape::Face>) -> [[f64; 3]; 2] {
    let mut low = [f64::MAX; 3];
    let mut high = [f64::MIN; 3];
    for q in faces.flat_map(|f| f.positions.iter()) {
        for k in 0..3 {
            low[k] = low[k].min(f64::from(q[k]) / 3.);
            high[k] = high[k].max(f64::from(q[k]) / 3.);
        }
    }
    [low, high]
}

/// Width and height, feet, of `shape`'s cross-section at `forward` feet.
pub(crate) fn section(shape: &tore_formats::shape::Shape, forward: f64) -> [f64; 2] {
    let mut low = [f64::MAX; 2];
    let mut high = [f64::MIN; 2];
    for f in shape
        .faces
        .iter()
        .filter(|f| !matches!(f.subtype, 0x4c | 0x5c | 0x6c | 0x7c))
    {
        let n = f.positions.len();
        for i in 0..n {
            let a = f.positions[i].map(|v| f64::from(v) / 3.);
            let b = f.positions[(i + 1) % n].map(|v| f64::from(v) / 3.);
            if (a[1] - forward) * (b[1] - forward) > 0. || (a[1] - b[1]).abs() < 1e-9 {
                continue;
            }
            let t = (forward - a[1]) / (b[1] - a[1]);
            let p = [a[0] + t * (b[0] - a[0]), a[2] + t * (b[2] - a[2])];
            for k in 0..2 {
                low[k] = low[k].min(p[k]);
                high[k] = high[k].max(p[k]);
            }
        }
    }
    if low[0] > high[0] {
        return [0.; 2];
    }
    [high[0] - low[0], high[1] - low[1]]
}

/// `--stores-size-sheet OUT_DIR`: side and top silhouettes of every weapon
/// shape with a listed real size, retail (dark) under refitted (light), on a
/// one-foot grid with a ten-foot ruler, plus the fitted rocket pods; two
/// sheets, missiles and bombs.
pub fn size_sheet() -> AppResult<()> {
    let args: Vec<_> = std::env::args().skip(2).collect();
    let [out] = args.as_slice() else {
        return Err("--stores-size-sheet OUTPUT_DIRECTORY".into());
    };
    let out = Path::new(out);
    std::fs::create_dir_all(out)?;
    let assets = crate::reel::load_assets()?;
    let resources = &assets.theater_resources;
    let font =
        tore_formats::font::Font::parse(resources.get("WIN11.FNT").ok_or("missing WIN11.FNT")?)?;
    // Weapon names by shape, for the labels.
    let mut names: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    for (key, bytes) in resources {
        if let Some(shape) = key
            .ends_with(".JT")
            .then(|| tore_formats::weapons::Weapon::parse(key, bytes).ok())
            .flatten()
            .and_then(|w| w.shape.clone().map(|s| (s, w.name)))
        {
            let list = names.entry(shape.0.to_ascii_uppercase()).or_default();
            if !list.contains(&shape.1) {
                list.push(shape.1);
            }
        }
    }
    let split = crate::store_sizes::SIZES
        .iter()
        .position(|(name, _)| *name == "MK82.SH")
        .unwrap_or(0);
    for (sheet, rows) in [
        (
            "stores-sizes-missiles.png",
            &crate::store_sizes::SIZES[..split],
        ),
        (
            "stores-sizes-bombs.png",
            &crate::store_sizes::SIZES[split..],
        ),
    ] {
        const PX: f64 = 26.;
        let column = (22. * PX) as usize;
        let width = 40 + 2 * column + 40;
        let heights: Vec<usize> = rows
            .iter()
            .map(|(_, real)| 34 + (real.span.max(5.) * PX) as usize)
            .collect();
        let height = 70 + heights.iter().sum::<usize>();
        let mut canvas = Sheet::new(width, height);
        canvas.text(
            &font,
            "SIDE VIEW (RETAIL DARK, REAL SIZE LIGHT)",
            40,
            8,
            [240; 3],
        );
        canvas.text(&font, "TOP VIEW", 60 + column as i64, 8, [240; 3]);
        // A ten-foot ruler.
        let ruler = (10. * PX) as i64;
        canvas.rect(40, 44, ruler, 3, [250, 220, 90]);
        for foot in 0..=10 {
            canvas.rect(40 + (f64::from(foot) * PX) as i64, 38, 2, 9, [250, 220, 90]);
        }
        canvas.text(&font, "10 FT", 50 + ruler, 34, [250, 220, 90]);
        let mut y0 = 70;
        for ((name, real), h) in rows.iter().zip(&heights) {
            let Some(shape) = resources
                .get(*name)
                .and_then(|bytes| tore_formats::shape::Shape::parse(bytes).ok())
            else {
                y0 += h;
                continue;
            };
            let fitted = crate::store_sizes::fitted(&shape, real, real.span);
            let label = format!(
                "{} {}  REAL {:.1} FT LONG, {:.2} BODY, {:.1} FINS",
                name.trim_end_matches(".SH"),
                names.get(*name).map(|n| n.join("/")).unwrap_or_default(),
                real.length,
                real.diameter,
                real.span
            );
            canvas.text(&font, &label, 40, y0 as i64, [235; 3]);
            let mid = y0 as f64 + 22. + real.span.max(5.) * PX / 2.;
            // A faint one-foot grid behind.
            for foot in 0..=21 {
                for x0 in [40, 40 + column + 20] {
                    let x = x0 as i64 + (f64::from(foot) * PX) as i64;
                    canvas.rect(x, (y0 + 22) as i64, 1, (h - 30) as i64, [70, 80, 92]);
                }
            }
            for (view, x0) in [(2usize, 40.), (0usize, 40. + column as f64 + 20.)] {
                for (s, color) in [(&shape, [40, 46, 54]), (&fitted, [170, 205, 240])] {
                    let along = crate::store_sizes::body(s).map_or(0., |b| b.along[0]);
                    for face in s
                        .faces
                        .iter()
                        .filter(|f| !crate::store_sizes::texture_only(f))
                    {
                        let p: Vec<[f64; 2]> = face
                            .positions
                            .iter()
                            .map(|q| {
                                [
                                    x0 + (f64::from(q[1]) / 3. - along) * PX,
                                    mid - f64::from(q[view]) / 3. * PX,
                                ]
                            })
                            .collect();
                        for i in 1..p.len().saturating_sub(1) {
                            canvas.triangle([p[0], p[i], p[i + 1]], color);
                        }
                    }
                }
            }
            y0 += h;
        }
        let path = out.join(sheet);
        canvas.png(&path)?;
        println!("Stores size sheet: {}", path.display());
    }
    Ok(())
}

/// A plain RGB picture for the size sheets.
struct Sheet {
    width: usize,
    height: usize,
    rgb: Vec<[u8; 3]>,
}
impl Sheet {
    fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            rgb: vec![[52, 60, 70]; width * height],
        }
    }
    fn put(&mut self, x: i64, y: i64, color: [u8; 3]) {
        if (0..self.width as i64).contains(&x) && (0..self.height as i64).contains(&y) {
            self.rgb[y as usize * self.width + x as usize] = color;
        }
    }
    fn rect(&mut self, x: i64, y: i64, w: i64, h: i64, color: [u8; 3]) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.put(xx, yy, color);
            }
        }
    }
    fn text(
        &mut self,
        font: &tore_formats::font::Font,
        text: &str,
        x: i64,
        y: i64,
        color: [u8; 3],
    ) {
        let mut pen = x;
        for byte in text.bytes() {
            let Some(glyph) = font.glyphs.get(usize::from(byte)) else {
                continue;
            };
            for &(gx, gy) in &glyph.pixels {
                self.rect(pen + 2 * gx as i64, y + 2 * gy as i64, 2, 2, color);
            }
            pen += 2 * glyph.advance as i64;
        }
    }
    fn triangle(&mut self, p: [[f64; 2]; 3], color: [u8; 3]) {
        let lo = [0, 1].map(|k| p.iter().map(|q| q[k]).fold(f64::MAX, f64::min).floor() as i64);
        let hi = [0, 1].map(|k| p.iter().map(|q| q[k]).fold(f64::MIN, f64::max).ceil() as i64);
        let edge = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
            (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
        };
        let area = edge(p[0], p[1], p[2]);
        if area.abs() < 1e-9 {
            // Edge-on: draw its outline so thin fins still show.
            for (a, b) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] {
                let n = ((b[0] - a[0]).abs().max((b[1] - a[1]).abs()).ceil() as usize).max(1);
                for i in 0..=n {
                    let t = i as f64 / n as f64;
                    self.put(
                        (a[0] + t * (b[0] - a[0])).round() as i64,
                        (a[1] + t * (b[1] - a[1])).round() as i64,
                        color,
                    );
                }
            }
            return;
        }
        for y in lo[1]..=hi[1] {
            for x in lo[0]..=hi[0] {
                let c = [x as f64 + 0.5, y as f64 + 0.5];
                let w = [
                    edge(p[1], p[2], c) / area,
                    edge(p[2], p[0], c) / area,
                    edge(p[0], p[1], c) / area,
                ];
                if w.iter().all(|v| *v >= -1e-9) {
                    self.put(x, y, color);
                }
            }
        }
    }
    fn png(&self, path: &Path) -> AppResult<()> {
        let rgba: Vec<u8> = self
            .rgb
            .iter()
            .flat_map(|c| [c[0], c[1], c[2], 255])
            .collect();
        std::fs::write(
            path,
            crate::replay::png::encode_rgba(self.width as u32, self.height as u32, &rgba)?,
        )?;
        Ok(())
    }
}

/// Prints, for each loaded store, how far its drawn shape reaches into the
/// model: the deepest point of the weapon's shape (or a fitted body's
/// surface) above the model's lowest face straight below it, feet, and
/// where (aircraft frame). 0 means nothing of it is inside the airframe.
fn clip_report(
    short: &str,
    airframe: &crate::aircraft::Airframe,
    art: &CombatArt,
    stores: &[StorePose],
    turn: f64,
) {
    use crate::snapshot::StoreLook;
    for store in stores {
        let shape = store
            .shape
            .as_deref()
            .and_then(|name| art.shape(name))
            .filter(|_| store.look == StoreLook::Store);
        let points: Vec<[f64; 3]> = match shape {
            Some(shape) => shape
                .faces
                .iter()
                .filter(|f| !crate::pylons::texture_only(f))
                .flat_map(|f| f.positions.iter())
                .map(|q| [q[0], q[2], q[1]].map(|v| f64::from(v) / 3.))
                .collect(),
            None => {
                let size = store.size();
                let radius = size.top;
                (0..16)
                    .flat_map(|k| {
                        let (s, c) = (f64::from(k) * std::f64::consts::TAU / 16.).sin_cos();
                        [-0.3, 0., 0.3].map(|a| [c * radius, s * radius, a * size.length])
                    })
                    .collect()
            }
        };
        let mut worst: (f64, [f64; 3]) = (0., [0.; 3]);
        for place in crate::pylons::hung(store).iter().filter(|p| p.held) {
            for q in &points {
                let v: [f64; 3] = std::array::from_fn(|i| place.centre[i] + q[i]);
                if let Some(face) = airframe.underside_at(turn, v[0], v[2], v[1] - 12., 0)
                    && v[1] - face > worst.0
                {
                    worst = (v[1] - face, v);
                }
            }
        }
        println!(
            "Stores preview: {short} clip hardpoint {} {} {:?}: {:.2} ft at [{:.2} {:.2} {:.2}]",
            store.hardpoint,
            store.shape.as_deref().unwrap_or("body"),
            store.rack.location(),
            worst.0,
            worst.1[0],
            worst.1[1],
            worst.1[2]
        );
    }
}

/// A store's body points in its own frame, feet (a weapon shape's faces, or a
/// ring of points round a fitted body), as the clip report reads them.
fn store_points(store: &StorePose, art: &CombatArt) -> Vec<[f64; 3]> {
    use crate::snapshot::StoreLook;
    let shape = store
        .shape
        .as_deref()
        .and_then(|name| art.shape(name))
        .filter(|_| store.look == StoreLook::Store);
    match shape {
        Some(shape) => shape
            .faces
            .iter()
            .filter(|f| !crate::pylons::texture_only(f))
            .flat_map(|f| f.positions.iter())
            .map(|q| [q[0], q[2], q[1]].map(|v| f64::from(v) / 3.))
            .collect(),
        None => {
            let size = store.size();
            let radius = size.top;
            (0..16)
                .flat_map(|k| {
                    let (s, c) = (f64::from(k) * std::f64::consts::TAU / 16.).sin_cos();
                    [-0.5, -0.25, 0., 0.25, 0.5].map(|a| [c * radius, s * radius, a * size.length])
                })
                .collect()
        }
    }
}

/// F117-5 bay clearances in feet with the doors open
/// (`TORE_STORES_PREVIEW_BAYCLEAR`): for each bay store, the room between its
/// drawn shape and the two door planes (the recess walls above them), the
/// bay's ends, the recess roof and belly plane, the fuselage's top skin, the
/// trapeze rail and the other bay's store. Positive is clear; negative is
/// the depth by which the store reaches into the part.
fn bay_clearance(
    short: &str,
    id: AircraftId,
    airframe: &crate::aircraft::Airframe,
    art: &CombatArt,
    stores: &[StorePose],
) {
    use tore_sim::combat::bays::{RAIL_DROP, RAIL_HALF, opening};
    let Some(o) = opening(id) else {
        println!("Bay clearance: {short} has no fitted opening");
        return;
    };
    let Some(shape) = airframe.poses.first() else {
        return;
    };
    // The top skin height at a point of the plan, feet: the highest upward
    // face over it.
    let top = |x: f64, y: f64| -> Option<f64> {
        let mut best: Option<f64> = None;
        for face in shape
            .faces
            .iter()
            .filter(|f| f.normal.is_some_and(|n| n[1] > 0.))
        {
            let p: Vec<[f64; 3]> = face
                .positions
                .iter()
                .map(|q| q.map(|v| f64::from(v) / 3.))
                .collect();
            for i in 1..p.len().saturating_sub(1) {
                let (a, b, c) = (p[0], p[i], p[i + 1]);
                let d = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
                if d.abs() < 1e-12 {
                    continue;
                }
                let u = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / d;
                let v = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / d;
                if u >= -1e-9 && v >= -1e-9 && u + v <= 1. + 1e-9 {
                    let z = a[2] + u * (b[2] - a[2]) + v * (c[2] - a[2]);
                    best = Some(best.map_or(z, |h: f64| h.max(z)));
                }
            }
        }
        best
    };
    let roof = o.belly + o.depth;
    // The recess roof over a point: level, or a plane rising from the outer
    // wall to the inner one (the B-2's, B2-5).
    let roof_at = |x: f64| {
        let t = (o.outer - (x - o.centre).abs()) / (o.outer - o.inner);
        o.belly + o.depth + (o.inner_depth - o.depth) * t.clamp(0., 1.)
    };
    let leaf = (o.outer - o.inner) / 2.;
    println!(
        "Bay clearance: {short} opening x {:.2} to {:.2} ft each side of {:.2}, {:.2} to {:.2} ft forward, belly {:.3} ft, roof {:.3} ft (depth {:.2} outer, {:.2} inner), leaf {:.2} ft, hangs to {:.2} ft with the doors open",
        o.inner,
        o.outer,
        o.centre,
        o.aft,
        o.fore,
        o.belly,
        roof,
        o.depth,
        o.inner_depth,
        leaf,
        o.belly - leaf
    );
    let mut placed: Vec<(String, Vec<[f64; 3]>)> = Vec::new();
    // One line a bay: its name, the worst of the seven figures (the door
    // planes, the ends, the roof, the lowest hang, the rail) and the worst
    // reach into the top skin.
    type BayRow = (String, [f64; 7], (f64, [f64; 3]));
    let mut rows: Vec<BayRow> = Vec::new();
    for store in stores.iter().filter(|s| s.rack.location().bay()) {
        let points = store_points(store, art);
        for place in crate::pylons::hung(store).iter().filter(|p| p.held) {
            // Vertices and the midpoints of every drawn edge would be exact;
            // the shape's own vertices are the fin tips, wing tips, nose and
            // tail, which is where the extremes are.
            let moved: Vec<[f64; 3]> = points
                .iter()
                .map(|q| std::array::from_fn(|i| place.centre[i] + q[i]))
                .collect();
            let sign = if place.centre[0] < o.centre { -1. } else { 1. };
            let name = format!(
                "row{} {} {}",
                store.hardpoint,
                store.shape.as_deref().unwrap_or("body"),
                if sign < 0. { "left" } else { "right" }
            );
            let fold = |f: fn(f64, f64) -> f64, start: f64, k: &dyn Fn(&[f64; 3]) -> f64| {
                moved.iter().map(k).fold(start, f)
            };
            let inner = fold(f64::min, f64::MAX, &|p| sign * (p[0] - o.centre) - o.inner);
            let outer = fold(f64::min, f64::MAX, &|p| o.outer - sign * (p[0] - o.centre));
            let aft = fold(f64::min, f64::MAX, &|p| p[2] - o.aft);
            let fore = fold(f64::min, f64::MAX, &|p| o.fore - p[2]);
            let ceiling = fold(f64::min, f64::MAX, &|p| roof_at(p[0]) - p[1]);
            let below = fold(f64::max, f64::MIN, &|p| o.belly - p[1]);
            let mut skin = (f64::MIN, [0.; 3]);
            for p in &moved {
                if let Some(h) = top(p[0], p[2])
                    && p[1] - h > skin.0
                {
                    skin = (p[1] - h, *p);
                }
            }
            // The rail box and the store's nearest vertex to it.
            let rail = |p: &[f64; 3]| {
                if o.rail[0] == o.rail[1] {
                    return f64::MAX;
                }
                let centre = o.centre + sign * (o.inner + o.outer) / 2.;
                let d = [
                    (p[0] - centre).abs() - RAIL_HALF,
                    p[1] - roof,
                    (p[2] - (o.rail[0] + o.rail[1]) / 2.).abs() - (o.rail[1] - o.rail[0]) / 2.,
                ];
                let low = (roof - RAIL_DROP) - p[1];
                // Distance to the box: roof - drop <= up <= roof.
                let dy = if p[1] > roof {
                    d[1]
                } else if low > 0. {
                    low
                } else {
                    0.
                };
                [d[0].max(0.), dy.max(0.), d[2].max(0.)]
                    .iter()
                    .map(|v| v * v)
                    .sum::<f64>()
                    .sqrt()
            };
            let rail_gap = fold(f64::min, f64::MAX, &rail);
            // An opening with no rail reports a gap no store can lack.
            let rail_gap = if o.rail[0] == o.rail[1] {
                99.
            } else {
                rail_gap
            };
            // The stores of one bay report as one line: the worst of each
            // figure (the B-2's grid holds up to 40 a bay).
            let figures = [inner, outer, aft, fore, ceiling, below, rail_gap];
            match rows.iter_mut().find(|r| r.0 == name) {
                Some(row) => {
                    for (k, f) in figures.iter().enumerate() {
                        row.1[k] = if k == 5 {
                            row.1[k].max(*f)
                        } else {
                            row.1[k].min(*f)
                        };
                    }
                    if skin.0 > row.2.0 {
                        row.2 = skin;
                    }
                }
                None => rows.push((name.clone(), figures, skin)),
            }
            placed.push((name, moved));
        }
    }
    for (name, f, skin) in &rows {
        println!(
            "Bay clearance: {name}: inner door {:.2}, outer door {:.2}, aft end {:.2}, fore end {:.2}, roof {:.2}, hangs {:.2} below the belly plane, top skin {:.2} at [{:.2} {:.2} {:.2}], rail {:.2}",
            f[0], f[1], f[2], f[3], f[4], f[5], -skin.0, skin.1[0], skin.1[1], skin.1[2], f[6]
        );
    }
    // Every pair of stores for a few; the closest pair and how many touch for a
    // full grid.
    let mut closest: Option<(f64, usize, usize)> = None;
    let mut touching = 0;
    let boxes: Vec<([f64; 3], [f64; 3])> = placed
        .iter()
        .map(|(_, v)| {
            (
                std::array::from_fn(|i| v.iter().map(|p| p[i]).fold(f64::MAX, f64::min)),
                std::array::from_fn(|i| v.iter().map(|p| p[i]).fold(f64::MIN, f64::max)),
            )
        })
        .collect();
    for (a, one) in placed.iter().enumerate() {
        for (b, two) in placed.iter().enumerate().skip(a + 1) {
            // Boxes more than a foot apart cannot hold the closest pair.
            let apart = (0..3)
                .map(|i| (boxes[a].0[i] - boxes[b].1[i]).max(boxes[b].0[i] - boxes[a].1[i]))
                .fold(f64::MIN, f64::max);
            if placed.len() > 4 && apart > 1.0 {
                continue;
            }
            let gap = one
                .1
                .iter()
                .flat_map(|p| {
                    two.1
                        .iter()
                        .map(move |q| (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f64>().sqrt())
                })
                .fold(f64::MAX, f64::min);
            if placed.len() <= 4 {
                println!(
                    "Bay clearance: {short} {} / {}: nearest vertices {gap:.2} ft apart",
                    one.0, two.0
                );
            }
            touching += usize::from(gap < 0.02);
            if closest.is_none_or(|c| gap < c.0) {
                closest = Some((gap, a, b));
            }
        }
    }
    if placed.len() > 4
        && let Some((gap, a, b)) = closest
    {
        println!(
            "Bay clearance: {short} {} stores, closest pair {} / {}: nearest vertices {gap:.3} ft apart, {touching} pairs under 0.02 ft",
            placed.len(),
            placed[a].0,
            placed[b].0
        );
    }
}

/// TOR-5 clearances for the stores of `stores` (`TORE_STORES_PREVIEW_CLEARANCE`):
/// the gap between every pair of held stores (their bounding boxes, negative
/// when the boxes overlap), the gap from each store to the gear-down legs
/// (Tornado only: the rig's gear faces at gear 1, sampled along their edges)
/// and the store's lowest point against the gear's contact height.
fn clearance_report(
    short: &str,
    airframe: &crate::aircraft::Airframe,
    art: &CombatArt,
    stores: &[StorePose],
) {
    // Each held store's box: label, min, max.
    let mut boxes: Vec<(String, [f64; 3], [f64; 3])> = Vec::new();
    for store in stores {
        let points = store_points(store, art);
        for place in crate::pylons::hung(store).iter().filter(|p| p.held) {
            let moved: Vec<[f64; 3]> = points
                .iter()
                .map(|q| std::array::from_fn(|i| place.centre[i] + q[i]))
                .collect();
            let (mut low, mut high) = ([f64::MAX; 3], [f64::MIN; 3]);
            for v in &moved {
                for i in 0..3 {
                    low[i] = low[i].min(v[i]);
                    high[i] = high[i].max(v[i]);
                }
            }
            let side = if place.side == 0 { "R" } else { "L" };
            boxes.push((
                format!(
                    "row{} {} {side}{}",
                    store.hardpoint,
                    store.shape.as_deref().unwrap_or("body"),
                    place.slot
                ),
                low,
                high,
            ));
        }
    }
    let mut closest: Option<(f64, String)> = None;
    for (a, one) in boxes.iter().enumerate() {
        for two in &boxes[a + 1..] {
            let gap = (0..3)
                .map(|i| (one.1[i] - two.2[i]).max(two.1[i] - one.2[i]))
                .fold(f64::MIN, f64::max);
            if gap < 1.0 {
                println!(
                    "Stores preview: {short} pair {} / {}: gap {gap:.2} ft",
                    one.0, two.0
                );
            }
            if closest.as_ref().is_none_or(|c| gap < c.0) {
                closest = Some((gap, format!("{} / {}", one.0, two.0)));
            }
        }
    }
    if let Some((gap, pair)) = closest {
        println!("Stores preview: {short} closest pair {pair}: gap {gap:.2} ft");
    }
    // The gear plates of the aircraft whose stores hang close to them (the
    // Tornado's; the Su-34's, SU34-5, 2026-11-16).
    let gear_faces: &[usize] = match airframe.profile.id.source() {
        tore_formats::aircraft::AircraftId::Tornado => &crate::tornado_animation::GEAR,
        tore_formats::aircraft::AircraftId::Su34 => &crate::su34_animation::GEAR,
        _ => return,
    };
    let Some(shape) = airframe.poses.first() else {
        return;
    };
    let scale = f64::from(airframe.animation_scale());
    let mut gear: Vec<[f64; 3]> = Vec::new();
    for face in shape
        .faces
        .iter()
        .filter(|f| gear_faces.contains(&f.address))
    {
        let p: Vec<[f64; 3]> = face
            .positions
            .iter()
            .map(|q| [q[0], q[2], q[1]].map(|v| f64::from(v) * scale))
            .collect();
        for k in 0..p.len() {
            let (a, b) = (p[k], p[(k + 1) % p.len()]);
            for t in [0., 0.25, 0.5, 0.75] {
                gear.push(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t));
            }
        }
    }
    let ground = gear.iter().map(|g| g[1]).fold(f64::MAX, f64::min);
    for (label, low, high) in &boxes {
        let gap = gear
            .iter()
            .map(|g| {
                let d: [f64; 3] =
                    std::array::from_fn(|i| (low[i] - g[i]).max(g[i] - high[i]).max(0.));
                d.iter().map(|v| v * v).sum::<f64>().sqrt()
            })
            .fold(f64::MAX, f64::min);
        println!(
            "Stores preview: {short} gear {label}: gap {gap:.2} ft, lowest point {:.2} ft, {:.2} ft above the ground (gear contact {ground:.2})",
            low[1],
            low[1] - ground
        );
    }
}

/// CPU geometry review using the flight airframe and pylon triangles. Solid
/// face colours and depth only: textures, weather and GPU lighting need the
/// offscreen GPU preview. This path never creates an adapter or a window.
#[allow(clippy::too_many_arguments)]
fn cpu_render(
    scenery: &mut Scenery,
    world: &Terrain,
    art: &CombatArt,
    airframe: &crate::aircraft::Airframe,
    state: &crate::flight::State,
    stores: &[StorePose],
    (eye, look, fov): ([f64; 3], [f64; 3], f64),
    path: &Path,
) -> AppResult<()> {
    let mut camera = Camera::new();
    camera.position = std::array::from_fn(|i| state.position[i] + eye[i]);
    let d: [f64; 3] = std::array::from_fn(|i| look[i] - eye[i]);
    camera.yaw = d[0].atan2(d[2]) as f32;
    camera.pitch = d[1].atan2(d[0].hypot(d[2])) as f32;
    scenery.resolve_palette(world, camera.position[1]);
    scenery.set_origin(camera.position);
    let mut vertices = airframe.vertices(state, &camera, world, scenery);
    vertices.extend(crate::pylons::for_flown(
        stores, state, airframe, art, scenery,
    ));
    let basis = Basis::new(f64::from(camera.yaw), f64::from(camera.pitch), 0.);
    let eye_relative = scenery.relative(camera.position);
    let (width, height) = (1600usize, 900usize);
    let focal = height as f64 / (2. * (fov / 2.).to_radians().tan());
    let mut rgba = [88, 98, 110, 255].repeat(width * height);
    let mut depth = vec![f64::INFINITY; width * height];
    for triangle in vertices.chunks_exact(30) {
        let a = std::array::from_fn(|k| f64::from(triangle[10 + k] - triangle[k]));
        let b = std::array::from_fn(|k| f64::from(triangle[20 + k] - triangle[k]));
        let normal = tore_sim::attitude::unit(tore_sim::attitude::cross(a, b));
        let light = tore_sim::attitude::unit([-0.45, -0.8, 0.35]);
        let lit = 0.5 + 0.5 * tore_sim::attitude::dot(normal, light).abs();
        let p: [[f64; 3]; 3] = std::array::from_fn(|i| {
            let v = &triangle[i * 10..];
            let dot = |axis: [f64; 3]| {
                (0..3)
                    .map(|k| (f64::from(v[k]) - eye_relative[k]) * axis[k])
                    .sum::<f64>()
            };
            let z = dot(basis.forward);
            [
                width as f64 / 2. + focal * dot(basis.right) / z,
                height as f64 / 2. - focal * dot(basis.up) / z,
                z,
            ]
        });
        if p.iter().any(|q| q[2] <= 1.) {
            continue;
        }
        let edge = |a: [f64; 3], b: [f64; 3], x: f64, y: f64| {
            (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])
        };
        let area = edge(p[0], p[1], p[2][0], p[2][1]);
        if area.abs() < 1e-8 {
            continue;
        }
        let limits = |axis: usize, max: usize| {
            let low = p
                .iter()
                .map(|q| q[axis])
                .fold(f64::INFINITY, f64::min)
                .floor()
                .max(0.) as usize;
            let high = p
                .iter()
                .map(|q| q[axis])
                .fold(f64::NEG_INFINITY, f64::max)
                .ceil()
                .max(0.) as usize;
            (low.min(max), high.min(max))
        };
        let (x0, x1) = limits(0, width - 1);
        let (y0, y1) = limits(1, height - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let weights = [
                    edge(p[1], p[2], x as f64 + 0.5, y as f64 + 0.5) / area,
                    edge(p[2], p[0], x as f64 + 0.5, y as f64 + 0.5) / area,
                    edge(p[0], p[1], x as f64 + 0.5, y as f64 + 0.5) / area,
                ];
                if weights.iter().any(|w| *w < 0.) {
                    continue;
                }
                let z = 1. / (0..3).map(|i| weights[i] / p[i][2]).sum::<f64>();
                let at = y * width + x;
                if z >= depth[at] {
                    continue;
                }
                depth[at] = z;
                for k in 0..3 {
                    let c = (0..3)
                        .map(|i| weights[i] * f64::from(triangle[i * 10 + 6 + k]))
                        .sum::<f64>();
                    rgba[at * 4 + k] = (c.clamp(0., 1.).sqrt() * lit * 255.) as u8;
                }
            }
        }
    }
    std::fs::write(
        path,
        crate::replay::png::encode_rgba(width as u32, height as u32, &rgba)?,
    )?;
    println!("Stores CPU preview: {}", path.display());
    Ok(())
}

/// Geometry screening, not a claim of real-aircraft certification. Chords
/// are sampled every quarter foot, at the pylon span, from the nearest
/// continuous model surface. Separate tails/canards do not lengthen a wing.
fn audit(
    short: &str,
    profile: &Aircraft,
    config: &live::Configuration,
    airframe: &crate::aircraft::Airframe,
    art: &CombatArt,
    stores: &[StorePose],
) {
    use tore_sim::combat::hardpoints::{Location, placed_on};
    let surface = |x: f64, z: f64, ceiling: f64| {
        [-20., -8., 4.]
            .into_iter()
            .filter_map(|from| airframe.underside(x, z, from, 0))
            .filter(|up| *up <= ceiling)
            .reduce(f64::min)
    };
    for (row, h) in profile.hardpoints.iter().enumerate() {
        let location = Location::from_byte(h.location);
        let gun = config
            .hardpoint_slots
            .get(row)
            .copied()
            .flatten()
            .and_then(|slot| config.stations.get(slot))
            .is_some_and(|s| live::is_gun(&s.weapon));
        let equipment = h
            .store
            .as_deref()
            .is_some_and(|name| name.ends_with(".SEE") || name.ends_with(".ECM"));
        // Some real external weapon rows carry flag 8 too (Mi-24 AT-2).
        if !location.external() || gun || equipment {
            println!("Audit row: {short} {row} internal/equipment");
            continue;
        }
        let (mount, rack) = placed_on(profile.id, row, h, None);
        let active: Vec<_> = stores
            .iter()
            .filter(|s| usize::from(s.hardpoint) == row)
            .collect();
        println!(
            "Audit row: {short} {row} {:?} source={:?} table={mount:.2?} loaded={}",
            rack.location(),
            h.position,
            active.iter().map(|s| s.items).sum::<u16>()
        );
        // Empty optional rows use their configured candidate weapon, labelled
        // loaded=0 above. This does not change or simulate the loadout.
        let candidate_count = u16::try_from(h.count).unwrap_or(1).max(1);
        let fallback = config
            .hardpoint_slots
            .get(row)
            .copied()
            .flatten()
            .and_then(|slot| config.stations.get(slot))
            .map(|s| StorePose {
                hardpoint: row as u8,
                mount: s.mount,
                rack: s.rack,
                shape: s.weapon.shape.clone(),
                look: crate::snapshot::StoreLook::Store,
                items: candidate_count,
                loaded: candidate_count,
                body: [0.; 2],
            });
        let mut candidates = active;
        if candidates.is_empty()
            && let Some(ref pose) = fallback
        {
            candidates.push(pose);
        }
        if candidates.is_empty() {
            println!(
                "Audit empty: {short} row={row} no configured weapon; position={mount:.2?}, needs a compatible load to measure hanger"
            );
        }
        for store in candidates {
            let mut hangers = Vec::new();
            let empty = StorePose {
                items: 0,
                ..store.clone()
            };
            crate::pylons::vertices(
                &mut hangers,
                &[empty],
                [0.; 3],
                [0.; 3],
                Some(airframe),
                art,
                &[[128; 3]; 256],
            );
            let low = hangers.chunks_exact(10).map(|v| v[1]).reduce(f32::min);
            let high = hangers.chunks_exact(10).map(|v| v[1]).reduce(f32::max);
            if let (Some(low), Some(high)) = (low, high) {
                println!("Audit hanger: {short} row={row} bottom={low:.3} top={high:.3}");
            }
            for place in crate::pylons::hung(store)
                .into_iter()
                .filter(|p| p.held && p.side == 0)
            {
                let [x, up, z] = place.pylon.point;
                // Do not mistake a helicopter rotor disk for a stub wing.
                let ceiling = if profile.id.is_helicopter() {
                    (up + store.size().top + 4.).min(2.)
                } else {
                    up + store.size().top + 4.
                };
                let spans: Vec<_> = (-640..=640)
                    .filter_map(|k| {
                        let f = f64::from(k) * 0.25;
                        surface(x, f, ceiling).map(|_| f)
                    })
                    .collect();
                let nearest = spans
                    .iter()
                    .copied()
                    .min_by(|a, b| (a - z).abs().total_cmp(&(b - z).abs()));
                let chord = nearest.map(|near| {
                    let mut ends = [near; 2];
                    for (i, sign) in [(0, -1.), (1, 1.)] {
                        for step in 1..=1280 {
                            let f = near + sign * f64::from(step) * 0.25;
                            if surface(x, f, ceiling).is_none() {
                                break;
                            }
                            ends[i] = f;
                        }
                    }
                    ends
                });
                let front = hangers
                    .chunks_exact(10)
                    .filter(|v| (f64::from(v[0]) - x).abs() < 1.5)
                    .map(|v| f64::from(v[2]))
                    .reduce(f64::max);
                // Retail mesh origins need not be the longitudinal centre.
                // AMRAM.SH's nose is 9.33 ft ahead of its release origin,
                // not half its 12 ft length. Measure the drawn mesh.
                let nose_offset = store
                    .shape
                    .as_deref()
                    .and_then(|name| art.shape(name))
                    .and_then(crate::store_sizes::body)
                    .map_or(store.size().length / 2., |b| b.along[1]);
                let nose = place.centre[2] + nose_offset;
                let tail_offset = store
                    .shape
                    .as_deref()
                    .and_then(|name| art.shape(name))
                    .and_then(crate::store_sizes::body)
                    .map_or(-store.size().length / 2., |b| b.along[0]);
                let tail = place.centre[2] + tail_offset;
                let behind =
                    chord.map_or_else(|| "unknown".to_owned(), |c| format!("{:.2}", tail - c[0]));
                let ahead =
                    chord.map_or_else(|| "unknown".to_owned(), |c| format!("{:.2}", nose - c[1]));
                println!(
                    "Audit pylon: {short} row={row} shape={} centre={:.2?} pylon={:.2?} chord={chord:.2?} hanger_front={front:.2?} store_front={nose:.2} ahead={ahead} store_tail={tail:.2} tail_ahead_of_trailing={behind}",
                    store.shape.as_deref().unwrap_or("body"),
                    place.centre,
                    place.pylon.point,
                );
            }
        }
    }
}
