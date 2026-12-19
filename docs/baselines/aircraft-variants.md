# Variants batch acceptance record (M3, 2026-12-18)

> **T.O.R.E: Tasteful Opinionated Reverse Engineered.**
> The thing being reverse engineered is the *experience*, not the executable. We
> trace what a player does and what the game does back, down to the numbers they
> would notice. How the original code achieved it is history: useful evidence,
> never a blueprint. If a sentence below reads like an instruction to reproduce
> the original's internals, it is out of date.
> <!-- tore-header v2 -->

Implementation mode, acceptance record for gate F of the
[aircraft import guide](../aircraft-import.md#f-acceptance-record-and-support-status)
and the integration step (VAR-4) of the variants batch. The batch adds sixteen
retail identities to `AircraftId::ALL` (54 to 70) and `AircraftId::SELECTABLE` (56
to 72), appended at checkpoint codes 56 to 71. Every one is its own identity and
never an alias of its base (rule B6): `F18C.PT` is only `F18c`, `RAFALEE.PT` only
`RafaleE`, `RAFALEF.PT` only `RafaleF`. No retail comparison exists, so this record
claims source-reviewed, extraction-supported, headless-flight-supported and
rendered-flight-supported status, not retail parity. The slices were VAR-0 (source
review), VAR-1 (identities), VAR-2 (the three true variants), VAR-3a, VAR-3b and
VAR-3c (the skins' shapes and rigs) and VAR-4 (this integration); the dated
sections of [aircraft variety](../formats/aircraft-variety.md) hold each slice's
evidence: [VAR-1 identities](../formats/aircraft-variety.md#variants-batch-identities-var-1-2026-12-18),
[VAR-3a](../formats/aircraft-variety.md#variants-batch-shapes-and-rigs-f-16-f-5e-and-mirage-2000-siblings-var-3a-2026-12-18)
and [the VAR-3c rigs](../formats/aircraft-variety.md#update-var-3c-2026-12-18-the-su-35-forest-su-27-sibling-and-mig-29-snow-get-their-own-rigs).

## John's decisions

| Date | Decision | Where it shows |
| --- | --- | --- |
| 2026-12-18 | "lets do the varients" | The batch itself |
| 2026-12-18 | "skip the tests for items that match their counterparts" | Each variant reuses its base's tests for what matches and tests only what differs, plus one smoke run (rule V2); see the reuse table |
| 2026-12-18 | Drones and other oddities (`DRN*`, `BGUN`, `BLIMP`, `MOTH`, `QUE`) are flyable later: "we will cross that bridge later" | Not in this batch |
| 2026-12-18 | Scope: all 16, the three true variants and the thirteen desert, forest and snow siblings | Decision 4 of the plan (recorded, not quoted verbatim) |
| 2026-12-18 | The siblings inherit every correction John made to their base | Decision 5 (recorded, not quoted): they read the base's rows through `AircraftId::base()` |
| 2026-12-18 | A-7A: keep retail year 1960, gear drag 153 and brakes 10 as known template numbers, then, on the measured result that the A-7A cannot climb or hold a glide path with gear drag 153: "Use the A-7E's 23" | Gear drag only; year 1960 and wheel brakes 10 stay retail |
| 2026-12-18 | Su-35 sibling (`SU35B.PT`): keep the retail FAB-1000 and FAB-500 default load | Decision 7 (recorded, not quoted) |
| 2026-12-18 | MiG-29 snow AA-8 rows: "Spread like the MiG-29"; gun position: "Use the MiG-29's position" | `aircraft_stations.rs` `mig29v_layout` |
| 2026-12-18 | MiG-29 snow wing AA-8 missiles hang at the trailing edge: "The only one that needs adjustment is the MiG-29s the wing missiles need to be moved further forward"; then, on the measurement that the regular MiG-29 reads the same: "Yeah let's look at all MiG 29s" | `aircraft_stations.rs` `mig29_wing_forward` (both MiG-29 identities) |

## The sixteen records

The code is the checkpoint code and the place in `SELECTABLE` (the wire place); the
place in `ALL` is 54 to 69. The shape column is the extracted `.SH` the record names.
"Own shape" means the record owns its model, five damage shapes (`_A` to `_D` and the
`_S` shadow) and its `_X.PIC` skin, so the rig, the whole-surface gate and the skin are
new work; "base shape" means the record names the base's bytes and the base's rig runs
under the variant's own id.

| Id | Record | Base | Code | Shape | Faces | Class |
| --- | --- | --- | ---: | --- | ---: | --- |
| `F15j` | `F15J.PT` F-15J Eagle | F-15C (`F15`) | 56 | `f15.SH` (base shape) | 362 | True variant: year and names only |
| `A7v` | `A7V.PT` A-7A Corsair II | A-7E (`A7`) | 57 | `a7.SH` (base shape) | 261 | True variant: gun 1,000 rounds, eye point, default load, `A7V.PTS` |
| `F18c` | `F18C.PT` F/A-18C Hornet | F/A-18D (`F18`) | 58 | `f18.SH` (base shape) | 294 | True variant: single seat, default load |
| `F16e` | `F16E.PT` F-16A (Desert) | F-16A (`F16`) | 59 | `f16e.SH` (own) | 357 | Desert sibling |
| `F16f` | `F16F.PT` F-16A (Forest) | F-16A | 60 | `f16f.SH` (own) | 356 | Forest sibling |
| `F31e` | `F31E.PT` X-31 (Desert) | X-31 (`F31`) | 61 | `f31e.SH` (own) | 193 | Desert sibling |
| `F31f` | `F31F.PT` X-31 (Forest) | X-31 | 62 | `f31f.SH` (own) | 197 | Forest sibling |
| `F31v` | `F31V.PT` X-31 (Snow) | X-31 | 63 | `f31v.SH` (own) | 204 | Snow sibling |
| `F5ee` | `F5EE.PT` F-5E (Desert) | F-5E (`F5E`) | 64 | `f5ee.SH` (own) | 253 | Desert sibling |
| `F5ev` | `F5EV.PT` F-5E (Snow) | F-5E | 65 | `f5ev.SH` (own) | 253 | Snow sibling |
| `M2000e` | `M2000E.PT` Mirage 2000 (Desert) | Mirage 2000 (`M2000`) | 66 | `m20e.SH` (own) | 221 | Desert sibling |
| `RafaleE` | `RAFALEE.PT` Rafale (Desert) C | Rafale C | 67 | `rafe.SH` (own) | 209 | Desert sibling |
| `RafaleF` | `RAFALEF.PT` Rafale M | Rafale C | 68 | `raff.SH` (own) | 221 | Naval sibling: hook, carrier flags, AS-15 row |
| `Su35b` | `SU35B.PT` Su-35 (Forest) | Su-35 | 69 | `su35b.SH` (own) | 336 | Forest sibling: bomb default load |
| `Su27v` | `SU27V.PT` Su-27 (Snow) | Su-27 | 70 | `su27v.SH` (own) | 150 | Snow sibling: eye point and small flight numbers |
| `Mig29v` | `MIG29V.PT` MiG-29 (Snow) | MiG-29 | 71 | `mig2v.SH` (own) | 129 | Snow sibling: simpler model, moved stations and gun |

Face counts are the neutral faces the animation probe reports. The F-15J, A-7A and
F/A-18C share their base's shape (sha256 prefixes `9f47b31a24`, `6ca7e3d3ac` and
`d6c876d63d`) and its damage shapes and shadow byte for byte. Every desert, forest and
snow record has its own `.SH` bytes. The cockpit art, HUD, radar, jammer and visual
sensor are each record's own naming (see the identity table in the
[VAR-1 section](../formats/aircraft-variety.md#variants-batch-identities-var-1-2026-12-18)); the
two F-5E skins bind the F-5E's `F104R.SEE` as John decided for their base.

## What was reused from each base, and which base tests cover it

A variant reads its base's flight model, sensors, HUD, cockpit, stations and
corrections through `AircraftId::base()`, so no number is copied, and the base's tests
stand for them (decision 2). The rig code is shared where the shape is: the F-15J,
A-7A and F/A-18C run their base's rig; each skin runs its base's rig on its own faces,
by renaming faces to the base's addresses at load (the F-16, F-5E and Mirage 2000
skins, `variant_rebase.rs`), by a per-shape `Layout` over the base's code (the X-31
and Rafale skins) or by its own re-addressed rig module (the Su-35, Su-27 and MiG-29
skins).

| Variant | Reused from the base | Base tests that cover it |
| --- | --- | --- |
| F-15J | Everything: flight, sensors (`F15R.SEE`, `F15.ECM`), HUD, six stations, rig, probe | `flight-animation-f15`, the F-15C stores and ordnance pins, the F-15C and F-15E cockpit and HUD checks |
| A-7A | Shape, rig, sensors (`A7R.SEE`, `A7.ECM`), HUD, flight numbers except the gear drag | `flight-animation-a7`, `ai-wing-a7-attack-vehicles`, `ai-wing-a7-bomb-vehicles`, `ai-theater-apa-takeoff-a7` |
| F/A-18C | Shape, Hornet rig and nozzle tables, hook, sensors, flight model | `flight-animation-f18`, `flight-livefire-f18-*`, `flight-jettison-f18-*`, `flight-eject-f18`, `flight-eject-low-f18`, the F18 stores, sensor, quick mission and takeoff and landing scenarios |
| F-16 desert and forest | Flight, stations, sensors, HUD, cockpit, the whole F-16C rig and probe checks | `flight-animation-f16a`, `flight-animation-f16c`, `ai-f16a-quick-mission-2v2`, `flight-approach-f16a`, `menus-snap-quick-lobby-ordnance-laser-notes-f16a` |
| Mirage 2000 desert | The Mirage's one engine and real thrust, +9 G row, retired wingtip row, tank refusals, per-axis shape scale; the rig and probe checks | `flight-animation-m2000`, `flight-approach-m2000`, `menus-snap-quick-lobby-ordnance-laser-notes-m2000`, the M2K slices |
| F-5E desert and snow | The `F104R.SEE` binding, envelope fit, fuel, ceiling and flows, the emptied wing pair; the rig and probe checks | `flight-animation-f5e`, `ai-f5e-quick-mission-2v2`, `flight-approach-f5e`, `menus-snap-quick-lobby-ordnance-laser-notes-f5e` |
| X-31 skins | Flight, stations, sensors, HUD, the rig laws (canards, flaps, vector paddles, brake, gear, plume) | `flight-animation-x31`, the base `x31_animation` unit tests |
| Rafale desert and Rafale M | Flight, sensors, HUD, stations, the appended `R528.GAS` centre row, the rig laws | `flight-animation-rafale`, the base `rafale_animation` unit tests, `a2g-sarh-as15-m2000` for the AS-15 guidance path |
| Su-35 Forest | Flight, sensors, HUD, the Su-35 rig laws (morph, tail, canard, brake turn, flame) | `flight-variety-*`, `flight-animation-su35` |
| Su-27 snow | Flight (small numbers differ), sensors, HUD, the Su-27 rig laws | `flight-variety-*`, `flight-animation-su27` |
| MiG-29 snow | Flight, sensors, HUD, the appended `M396.GAS` centre row, the MiG-29 rig laws | `flight-variety-*`, `flight-animation-mig29`, `variants_batch.rs` identity tests |

All sixteen also share the batch's own identity tests: `variants_batch.rs` in
`tore-import` (five retail-reading tests that read the base and the variant records and
assert they agree except where the record differs), the checkpoint round trip at codes
56 to 71 (`the_variants_batch_round_trips_at_codes_56_to_71_and_nothing_moved`), the
`AircraftId` parse and `base()` tests, and the ordnance audit rows.

## What was tested new, by variant

| Variant | Tested new |
| --- | --- |
| F-15J | The shared-rig probe under its own id (`shared_rig_identity`, 362 faces, 0 failures); `flight-animation-f15j`; smoke runs equal the F-15C bit for bit: liftoff tick 808 at 131.8 kt and 759 ft, 562.9 kt at 5,002.6 ft after 600 ticks, and a `--free-flight` frame byte-identical to the F-15C's |
| A-7A | Probe (261 faces, 0 failures) and `flight-animation-a7v`; gun 1,000 rounds in the stores preview and in live fire (320 fired leaves 680; the A-7E 360 of 680); default load AIM-9M 2, Mk 82 2 and Mk 82 4 (the A-7E has AGM-65G 4); the camera frames equal the A-7E's except the HUD gun count (the record's eye point `viewOffset` is read by no camera); `A7V.PTS` imported; takeoff and landing after the gear drag correction |
| F/A-18C | Probe (294 faces, 0 failures) and `flight-animation-f18c`; one ejection and no second crew (`--maneuver eject` and `eject-low` print no `crew_ejection` and no `two_seater`); default load rows (centreline F150, AGM-65G x2 on row 5, AIM-120 x4 on rows 6 and 7), live fire `[570,2,4,4,2]`, takeoff 922 ft and landing rollout 1,601 ft |
| F-16 desert and forest | Own shape, damage and skins; `variant_rebase` tables; full rig on the renamed faces, whole-surface gate met; probes (357 and 356 faces, 0 failures); `flight-animation-f16e/f` and `render-f16e-skin`, `render-f16f-skin` |
| Mirage 2000 desert | As above (221 faces); the sibling's ground clearance is 13 units against the base's 12; `flight-animation-m2000e`, `render-m2000e-skin` |
| F-5E desert and snow | As above (253 faces each); the snow skin takes a per-sibling `Fit` table (`F5EV_FIT`); `flight-animation-f5ee/v`, `render-f5ee-skin`, `render-f5ev-skin` |
| X-31 skins | Per-shape `Layout`s (193, 197 and 204 faces); belly plates and bay ceilings follow the gear; 25-pose vector grid, 0 failing rows; `flight-animation-f31e/f/v` |
| Rafale desert | Layout over the base code (209 faces); 125-pose flap, pitch and roll grid; `flight-animation-rafalee` |
| Rafale M | The hook (a 4-face part hung from its hinge, stows upward 0.5029 rad, hidden stowed), `hook_available()` true when the record's flags carry hook bit 0x02 (221 faces); `the_rafale_m_alone_of_the_rafale_family_is_carrier_capable`; the AS-15 row: `--stores-preview` shows `AS15.JT` x4 on row 5 and the new scenario `a2g-sarh-as15-rafalef` (designate, CUED lock, launch, kill) |
| Su-35 Forest | Own rig module (336 faces, 0 failures); the bomb rows 5 and 6 (`FAB1000.JT`, `FAB500.JT`) show no clip and release live (slots 2 and 3); `flight-animation-su35b` |
| Su-27 snow | Own rig module (150 faces, 0 failures); `flight-animation-su27v` |
| MiG-29 snow | Own rig module (129 faces, 0 failures; the shape has no flaps, ailerons, airbrake or canards, so the probe lists flaps and brake as Unsupported and rolls and pitches through the stabilators); the corrected station layout (0.00 ft clip on all three AA-8 rows); the gun fires 128 rounds and hits; the `M396.GAS` centre tank has no clip; `flight-animation-mig29v` |

## Corrections and fits

| Item | Correction | Authority |
| --- | --- | --- |
| A-7A gear drag | `A7V.PT` gearDrag 153 becomes the A-7E's 23 (`A7E_GEAR_DRAG`, guarded by the retail value; `aircraft_corrections::apply` also takes rows keyed by the variant's own id). With 153 the drag is 19,400 lbf at the default 32,407 lb against 15,000 lbf thrust: the A-7A lifted off at 148.8 kt and never climbed past 10.4 ft. With 23 it climbs to 100 ft at tick 2,988 (A-7E 3,077) and lands at 158.3 kt, stopping 2,138 ft later (A-7E 158.4 kt, 2,139 ft) | Opinionated, John, 2026-12-18: "Use the A-7E's 23" |
| MiG-29 snow layout | The gun moves from (-5, -5, -5) to (-5, -5, 60) and the three AA-8 rows from x 50 to 20, 25 and 50, as the MiG-29's (`mig29v_layout`, applied only from the retail positions); the audit reads the pylons on the snow wing, 0.00 ft clip | Opinionated, John, 2026-12-18: "Spread like the MiG-29" and "Use the MiG-29's position" |
| MiG-29 and MiG-29 snow wing AA-8 (VAR-3d) | The two inboard AA-8 rows (x 20 and 25) move from z -5 to z 1 (two feet forward; `mig29_wing_forward`, applied only from the retail spread, to `Mig29` and `Mig29v`); the outboard row (x 50) stays. Audit: Aphid tails 1.90 ft ahead of the drawn trailing edge on the MiG-29 (retail 0.10 ft behind), 1.65 and 1.90 ft on the snow wing (retail 0.35 and 0.10 behind); pylons on the wing, 0.00 ft clip; the snow hanger tops -0.72 to -0.70 ft (the pylon follows the wing underside) | Opinionated, John, 2026-12-18: "The only one that needs adjustment is the MiG-29s the wing missiles need to be moved further forward" and "Yeah let's look at all MiG 29s" |
| Inherited base corrections | Mirage 2000 desert: one engine, 14,455 and 21,380 lbf, +9 G row, retired wingtip row, no 350 or 500 gallon belly tank, `M2000_SHAPE_SCALE`. F-5E skins: 4,400 lb fuel, 51,800 ft, fuel flows 2 and 6, the envelope fit, `F104R.SEE`, `F104.ECM`, the emptied wing pair. F-15J: the F-15C tank rows and station moves. Rafale skins: the appended `R528.GAS` row. MiG-29 snow: the appended `M396.GAS` row. F/A-18C: the Hornet rig, nozzle tables and hook. X-31, Su-27 and Su-35 skins: the dedicated models' clearance offsets (+1 ft, 0, -1/3 ft by measured low point; MiG-29 snow +4/3 ft) | Decision 5, each row John's own on the base |
| Rafale M hook | The stow angle 0.5029 rad is fitted to the F/A-18's; the stored length is the retail face | Opinionated, coordinator first pass, 2026-12-18 |

## Known retail quirks kept

- `A7V.PT` year 1960 (a template placeholder shared with `A1`, `A6V` and others) and
  wheel brakes 10; neither is read in default flight. The wheel brake drag fields
  (A-7A 10, F/A-18C 102) have an effect only under `--native-flight-tables`.
- `F5EE.PT` and `F5EV.PT` year 1974 against the F-5E's 1973.
- `SU35B.PT` default load of two bombs per pair (`FAB1000.JT`, `FAB500.JT`) where the
  Su-35 carries `AAML.JT`: the bomb records existed but were on no default load, so
  the ordnance audit gains rows.
- The X-31 skins have missing triangles in the outer upper wing skin (and the snow
  skin an extra sliver); the Rafale M's left and right flap seams differ by 1 ft; the
  Su-27 snow right flap-down pose is 1 unit off in x at one vertex and the Su-35
  Forest's right aileron tip is at x 70 against 71 on the left. None is repaired.
- The Rafale M's AS-15 row clips the fuselage 0.89 ft (the Rafale C's AGM-65G row
  clips 0.67 ft); the Su-35 Forest's wingtip AA-11B clips 0.80 ft, as the Su-35's.
- The MiG-29 snow shape has no flaps, ailerons, airbrake or canards; the rudder is a
  fitted split of its single fin plate; the gun port is not modelled in the shape.
- The records' `viewOffset` (A-7A 0, 11, 56; Su-27 snow 0, 10, 60) is read by no
  camera for any aircraft.
- The OBJECT flag high bits (0x8000000, 0x800000) that distinguish every desert,
  forest, snow and Rafale M record from its base are unexplained; no player-visible
  behaviour is known and nothing reads them.
- No arrested-landing mechanics exist for any aircraft; "hook-equipped" for the
  F/A-18C and the Rafale M means `hook_available()`, the Hook switch, the animated
  hook, the flight watch and the replay record.

## Pins

`--validate-ordnance` on the integrated head, profile `profile-var` refreshed
first: aircraft 70 (54 before), recovered weapon stations 29 (22), weapon placements
7,540 (5,228), tank placements 351 (257), designator pod placements 121 (81),
Cheat-only placements 396 (284). The sixteen records add 2,312 weapon placements:
F-15J 137, A-7A 109, F/A-18C 170, F-16 desert and forest 133 each, X-31 skins 140 each,
F-5E desert and snow 71 each, Mirage 2000 desert 174, Rafale desert 177, Rafale M 177,
Su-35 Forest 185, Su-27 snow 182 and MiG-29 snow 173. `SIMULATION_VERSION` (12) and
`PROTOCOL_VERSION` (84) did not move: the wire carries nine identity bits since
protocol 83, so appending sixteen identities changed neither. See the
[ordnance availability baseline](ordnance-availability.md#the-variants-batch-pins-var-1-2026-12-18).

## Integration, VAR-4 (2026-12-18)

The three slice branches were merged in order onto VAR-2 (`m3-variants` at `79e43c5b`):
`m3-var3a` (`f2018e86`), `m3-var3b` (`d3178594`) and `m3-var3c` (`b0da969e`), each
`git merge --no-ff`, one commit each, with `cargo check --workspace --all-targets` after
each. Every conflict was an append-only shared list (`REVIEWED_AIRCRAFT` in
`tools/battery_scenarios/animation.py`, the reviewed-scope id list in
`aircraft_animation_probe.rs`, and the dated sections of
[aircraft variety](../formats/aircraft-variety.md)); both sides were kept in VAR order and no
logic conflicted. Every command ran through `.local/m3-imports/light3.sh` with profile
`.local/m3-aircraft/profile-var` and `TORE_BATTERY_PROFILE` set.

| Command | Result |
| --- | --- |
| `cargo fmt --all -- --check` | Passing |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passing |
| `cargo test --locked --workspace --no-fail-fast` | 8,023 passed, 0 failed, 108 ignored across 101 test binaries (`tore-app` 2,614) |
| `python3 -m unittest discover -s tools -p 'test_*.py'` | 645 tests, OK, 5 skipped |
| `python3 tools/check_docs.py` | Passing |
| `tore-app --import gameassets/fighters-anthology --import-only --no-audio` | Profile refreshed |
| `--validate-ordnance` | 70 aircraft, 29 recovered weapon stations, 7540 weapon placements, 351 tank placements, 82 weapon and 9 tank records; 1 designator pod, 121 pod placements; 2 novelty records, 396 Cheat-only placements; passed. The pins did not move from VAR-1 |
| `--aircraft <id> --animation-probe` for the 16 variants and `f15`, `a7`, `f18`, `f16a`, `f16c`, `f5e`, `m2000`, `x31`, `rafale`, `su35`, `su27`, `mig29` | 28 of 28: `reviewed-controls-and-attachments`, 0 required or check failures. Neutral faces: F-15 and F-15J 362, A-7 and A-7A 261, F/A-18 and F/A-18C 294, F16 and F16C 356, F16E 357, F16F 356, F5E, F5EE and F5EV 253, M2000 206 and M2000E 221, RAFALE 206, RAFALEE 209 and RAFALEF 221, X-31 225 and F31E, F31F, F31V 193, 197, 204, SU35 334 and SU35B 336, SU27 and SU27V 150, MIG29 332 and MIG29V 129 |
| Battery by name: `flight-animation-*`, `render-*-skin`, `a2g-sarh-as15-rafalef`, `menus-ordnance-availability`, `a2g-catalog` (`--jobs 4 --windows 1`) | 99 of 99 passed |
| `battery.py --changed m3-aircraft --plan --budget 300`, run by name minus `ai-probe-matrix` and the four `ai-missile-*` scenarios | 229 selected, 227 passed; `net-window-host` and `net-window-away-watch` failed and failed again alone (below) |
| `--headless-flight 600 --no-audio` for each of the 16 | exit 0, `crashed=false`, `non_finite=0` for all 16 |

The two failing scenarios are both pre-existing. `net-window-host` fails with the same six
problems (the bot never joins; "No answer from the server") in the base batteries kept under
`.local/m3-aircraft/checks/` (SAM-2 base and new, SAM-3 base and new, radar-merge full: 5 of 5 runs) and
`net-window-away-watch` failed in two of the three logged base runs (SAM-2 base and the radar-merge
full battery; it passed in SAM-2's new run). Both were rerun alone after rebuilding
`tore-server` and `tore-bot` (the net lane uses them; they had been stale) with the same result.
Neither touches an aircraft's data. They were not rerun on a base build (the main worktree's build is
not current).

Note, 2026-12-19: `net-window-host` was a test timing fault, not a game fault. The hosting
window's script flew 20 seconds and quit; the joining bot, started after the search, spent 10 to
25 seconds of a debug build loading its content first, so it asked to join a game that had already
ended. The v0.2.2 `main` build fails the same way. The host now flies a minute
(`HOST_SCRIPT` in `tools/battery_scenarios/net.py`) and the scenario passes.
`net-window-away-watch` was not looked at.

Not run: `ai-probe-matrix` and the four `ai-missile-*` scenarios (the release build they need and
the matrix's size; excluded by instruction), the 326 further candidates the budget left out of the
plan, a full battery, `--native-flight-tables`, and any `SIMULATION_VERSION` or replay baseline
(none changed). `menus-validate-creator` was not in the budget's selection; it is a known
pre-existing failure (B-2 `MK82.JT` slots). The windowed scenarios ran through
`tools/agent-run.sh` under the battery. No human flight, audible review, controller or HOTAS
check and no retail comparison was possible.

## Open questions for John

1. The Rafale M's AS-15 row clips the fuselage 0.89 ft; kept, as the Rafale C's AGM-65G row clips 0.67 ft.
2. The Rafale M's hook stow angle is fitted to the F/A-18's and is opinionated; confirm.
3. The A-7A's `viewOffset` and the Su-27 snow's are read by no camera; nothing was done.
4. The weapon timing table for the AI covers twelve base records only; the variants take the default 5 s.
5. Should carrier recovery ever be built, the F/A-18C and the Rafale M are already hook-flagged.
