# Aircraft animation audit

> **T.O.R.E: Tasteful Opinionated Reverse Engineered.**
> The thing being reverse engineered is the *experience*, not the executable. We
> trace what a player does and what the game does back, down to the numbers they
> would notice. How the original code achieved it is history: useful evidence,
> never a blueprint. If a sentence below reads like an instruction to reproduce
> the original's internals, it is out of date.
> <!-- tore-header v2 -->

Implementation audit, 2026-10-05. John requested aircraft-by-aircraft headless
animation checks after observing a detached A-7 rudder and missing control
surfaces. This audit uses the actual clean drawing transforms through
`Airframe::animation_faces`; it does not infer animation correctness from flight
stability, imported branch counts, or creator launch tests. The individual CPU pose review is complete for all 46 profiles (Update, 2026-11-11: the Mirage F1 joined at its acceptance and the Tornado IDS, the last, at its own, TOR-10). Broader
repository validation follows this review; results are recorded below.

## Method

`--aircraft ID --animation-probe OUTPUT_DIRECTORY --no-audio` writes geometry
metrics, actual posed OBJ data and top/side/rear CPU wireframe contact sheets
without a window. Outputs contain user-owned geometry and stay under ignored
`.local/`. Control samples are -1, -0.5, 0, 0.5, 1; device samples are 0, 0.25,
0.5, 0.75, 1. Reviewed gear uses at least 21 evenly spaced samples, with
additional near-stow and known failure positions. The probe distinguishes missing required motion, unreviewed
capabilities, and source-supported non-applicability. Existing
`--headless-flight` does not exercise the later rendered-pose override path.

Measure signed paired-surface movement, attachment invariants, coincident skin
coherence, finite/reversible poses and intermediate travel. Shared moving/fixed
vertices can legitimately separate between distinct controls, so generic gap
candidates require source review; reviewed attachment edges are acceptance
gates. New planar self-intersections fail independently of movement and hinge
metrics; hook closing must raise the blade. Reports distinguish a generic motion
survey from reviewed attachment checks. Each aircraft also needs visual inspection of its source-based pose
sheets. A moving-face count alone is not an acceptance result.

## A-7 before repair

Evidence: `.local/animation-probes/a7-before/` and
`.local/animation-audit/a7-geometry.json`. The shape identity and motion contract
are recorded in the [A-7 specification](../spec/variety-animation.md#a-7-surface-repair-and-acceptance).

- Elevator, aileron and flaps changed zero faces at all five inputs.
- The rudder used positive-deflection skins instead of neutral skins. At full
  input a reviewed attachment separated about 1.423 ft from the fixed fin.
- The hook root separated about 0.870, 0.591 and 0.299 ft at deployment 0.25,
  0.5 and 0.75 respectively.
- Gear, brakes and hook produced finite changing geometry, but the aggregate
  bounds-based motion did not establish correct hinges or coherent assemblies.

The corrected A-7 passes `.local/animation-probes/a7-checked/`. Eight
required source-geometry controls move. Reviewed neutral geometry, signed
pitch/roll, rudder/hook roots and twin skins pass. Stronger checks exposed a
previous downward-closing hook and a main connector crossing near stow; the
hook now closes upward, and the final main-wheel lift ends slightly lower and
farther apart. All 16 source wheel corners fit sampled neutral-body sections.

Across 22 gear samples, including a near-zero pose before hiding, minimum wheel
gap is 0.711565 ft. Upper attachments remain fixed, wheels stay rigid and no new
planar crossings occur. A synthetic connector regression covers 401 fractions.
Top/side/rear sheets were reviewed, including intermediate gear and hook travel.
This accepts bounded fitted geometry, not recovered mechanical timing or a
texture/GPU comparison.

## F-4 family results

Exact F4B.PT, F4J.PT, F4E.PT and F4.PT were each probed before and after repair.
Before: all four lacked pitch, roll and flap motion and used deflected rudder
skins at neutral. After: each passed required motion, reviewed attachment,
neutral, direction and twin-skin gates. Source-hook capability is enabled for
B/J and disabled for E/G. Minimum main-gear gaps over 21 samples were 11.2902 ft
for B/J, 5.17382 ft for E and 4.85290 ft for G. Source asymmetries were retained.

All three shape families' pitch, rudder, roll, flap, brake and gear sheets were
inspected, plus B/J hook closing. No detached roots, reversed closing or wheel
crossing was seen. B/J's seven rendered diagnostic PNGs are byte-identical,
consistent with their shared shape; each report retains its exact PT identity.
Evidence is under `.local/animation-probes/f4*-before` and `f4*-after`; the
independent review is `.local/animation-audit/f4-visual-review.md`.

The four F-4 identities also pass the expanded topology/hook checks and a
near-stow gear sample in `.local/animation-probes/f4*-checked/`. Their geometry
rules did not change in this second probe pass.


## F-15 and MiG-17 results

F15.PT and MIG17F.PT pass the actual drawing-path probes in
`.local/animation-probes/f15-repaired` and `mig17-repaired`. Their source-neutral
geometry, signed controls, reviewed roots and same-surface joins pass. Gear
minimum side-to-side clearance is 6 ft on each aircraft, and maximum measured
rigid-wheel distance error is below 0.000002 ft. No new planar crossings remain
in the sampled poses. All required control/device sheets were inspected.

The F-15 probe includes 22 gear positions. Its former split nose connector
crossed while retracting; the complete assembly now folds rigidly at the
source texture's forward brace root. All 24 complete nose/door panel corners
fit sampled neutral-body cross sections at stow. The MiG-17 uses 23 gear
positions, including its previous connector-crossover fraction. Its new whole
rigid fold preserves an atlas-supported painted root. All 621 inspected opaque
nose texel centers fit sampled forebody bounds at stow. Transparent panel
rectangle bounds are not treated as solid wheel or strut volume.

Update (B5-3, 2026-11-10): the F-15 nose now folds forward (see the
[F-15C update](../spec/variety-animation.md#f-15c-control-and-device-fit)). Rerun
of the F15.PT probe on the local record (`.local/m3-aircraft/checks/B5-3/f15-after`):
362 neutral faces, 0 required/check failures, 22 gear positions, the nose pieces
rigid to 2e-6 ft, no new planar crossings; `flight-animation-f15` passes. The
stowed nose stands at Y 48 to 67 and Z -8 to 8, so the 24 corner fit above is
re-based on that envelope, not the earlier aft one.

These are bounded fitted geometry results. GPU texture/culling, damage-state
motion, recovered timing and retail runtime comparison were not validated.

## F-16C, F-104N and A310 results

F16C.PT and F104.PT pass their exact source checks and all 25 combined flap/roll
poses. Evidence is `.local/animation-probes/f16c-checked` and `f104-repaired`.
The F-16 painted nose brace had crossed at gear 0.60; its distal pin now stays
rigid and attached to the wheel cut. The F-104 had crossed a main connector at
0.35; its revised corner path preserves clearance below the fixed root chord.
Neither repair changes the required independent topology gate.

A310.PT passes `.local/animation-probes/a310-repaired`. Its previous weighted
nose connector crossed because transparent image corners were treated as extra
roots. Its complete rigid nose assembly now folds around the front-view
attachment. A separate 201-position source review finds no new planar or
own-skin triangulation intersections. Complete rigid regions fit upper, lower
and side body sections; minimum clearances are 10, 0.1227 and 0.5 source units.

| Aircraft | Gear samples | Minimum wheel gap, ft | Maximum rigidity error, ft |
| --- | ---: | ---: | ---: |
| F-16C | 22 | 0.933337 | 0.000000636 |
| F-104N | 22 | 5.666669 | 0.000000318 |
| A310 | 22 | 1.333333 | 0.000003179 |

All required groups pass, with zero reviewed root/skin gaps and no new sampled
planar crossings. Every moving control/device sheet and the static channel
sheets were inspected. Gear intermediates, combined flap/roll extremes and the
F-104 upward-closing hook were reviewed. This remains bounded CPU geometry
acceptance; no broad workspace, creator, GPU or retail-runtime validation has
been run for this animation pass.

## Hercules family and helicopter results

C130.PT and AC130.PT pass their specific control/gear witnesses and complete
pose-sheet review in `.local/animation-probes/c130-first` and `ac130-first`.
Their original propeller phase filtering remains active: C-130 retains eight
cards, AC-130 retains 32, without alternate phase overlays. All four propellers
move on each aircraft. AC-130's ten barrel faces covering three mounts retain
their combat pivot radii through both aiming sweeps, within 0.000002 source unit.

| Aircraft | Gear samples | Minimum wheel gap, ft | Maximum rigid error, ft |
| --- | ---: | ---: | ---: |
| C-130 | 22 | 11.333334 | 0.000001907 |
| AC-130 | 22 | 12.000004 | 0.000000636 |
| Mi-24 | 22 | 4.498559 | 0.000000954 |

Independent 201-position source reviews confirm rigid Hercules gear. C-130 has
one unchanged transparent upper-card margin outside its source hull; its
original pixel is index 255. AC-130's final complete stow cards pass a 35 by 13
point grid against source body sections. Its source gear does not establish
fixed strut roots, so the probe tests rigid recession and stow instead of
invented hinges. **AC-130 hook visual mapping remains unknown**, while its PT
command capability stays enabled. This is not full device acceptance.

AH64.PT, MI24.PT and CH47.PT pass independent rotor attachment, rigidity,
signed cyclic and spin-plane checks in `.local/animation-probes/*-combined`.
Pitch, roll and rotor phase sheets were inspected on each, along with CH-47
differential yaw and the worst combined tandem pose. Mi-24's repaired gear
has rigid source panels, fixed roots, exact deployment and complete stow;
its intermediate gear sheets were also reviewed.

The combined sweeps contain 1,200 poses each for AH-64 and Mi-24, and 6,000 for
CH-47. Since the VTOL overhaul's moving-parts slice (P7b, 2026-10-08) they
drive the simulated disk tilt the drawing reads (full stick or pedal at the
drawn bound) and the rotors' turns, not the stick and the tick; re-run headless
against the user's import (`.local/tmp-p7b/anim/probe-*`): largest inferred
mast attachment error 0.000008070 ft, largest panel dimension error
0.000010173 ft, CH-47 minimum rear/front panel clearance 0.488486 ft across
overlapping projected footprints (0.388398 ft before, under the old stick fit
with the CH-47 rotors turning the other way). All six powered-lift aircraft
(AH64.PT, MI24.PT, CH47.PT, V22.PT, AV8.PT, YAK141.PT) report 0 required or
check failures, and each writes `moving-parts.ppm`: the V-22 nacelles at 0, 45
and 90 degrees, the AV-8 and Yak-141 nozzles at 0, 90 and 100, the
helicopters' disks level, forward and right. Original tilted Mi-24
and CH-47 panels now spin in their source planes instead of wobbling around
vertical. Collective feathering and AH-64/Mi-24 pedal blade-pitch geometry
remain unimplemented because the original art is a flat rotor image. Their
flight controls remain available; those visual limitations are not labeled
retail behavior or physical absence.

## A-10, Harrier and E-3 results

A10.PT passes `.local/animation-probes/a10-first` and eleven focused tests.
All five required groups, source flap/deployed endpoints, fixed roots and
paired skins pass. All sheets were reviewed, including retained main-wheel
stow and the neutral overlay. Gear uses 22 poses, with a minimum main gap of
13 ft and maximum whole-assembly dimension error of 0.000001272 ft. The
independent runtime atlas witness checks every opaque nose sample against
source body sections at near-zero gear. Main wheels deliberately remain visible
at zero in their documented exposed stow; this is an agent fit, not retail parity.

AV8.PT passes `.local/animation-probes/av8-reviewed`, four focused tests and all
25 nozzle pitch/yaw combinations. The four nozzle centers, exact source flap
endpoints and paired skins pass. Gear has 22 samples and includes the previously
unowned central gear, which retracts with the outriggers. All moving and static
sheets, gear intermediates and nozzle extremes were reviewed. A separate
synthetic ground-start plus 240-tick idle test confirms the complete nose wheel
rests on the runway with the corrected 7 ft contact fit.

E3.PT passes `.local/animation-probes/e3-first` and four focused tests. All
control/device sheets, 22 gear poses and 25 flap/roll combinations were reviewed.
Maximum fitted-pivot error is 0.000004779 ft and maximum rigidity error is
0.000003815 ft, with zero control hinge/skin gaps or new planar crossings.
The conservative raw-card gap is 0.326726 ft near stow; independent original
indexed-art sampling through 201 poses establishes at least 1.11098 ft between
painted lower wheel/strut regions. Complete stow cards and dense interior grids
fit source body sections. Radome motion and other unreviewed devices remain
outside this bounded acceptance.

## Older F/A-18D and Rafale repairs

Exact F18.PT passes `.local/animation-probes/f18-checked`. Its old inward
main-wheel fold crossed the centerline; the new rooted oblique folds keep
source tire assemblies rigid and separated. Thick flap fronts, separate
nose-brace attachments and door boundaries were corrected. All eight moving
sheets, static sheets, neutral overlay and all 22 gear details were reviewed.
Maximum source-root error is 0.000005185 ft, skin/brace connection error
0.000002716 ft, rigid-wheel error 0.000001907 ft and minimum sampled wheel gap
0.939457 ft. All original tire samples fit source sections at stow. Twenty-eight
upper-right strut samples remain outside the belly and are intentionally kept
visible rather than disappearing; this is an explicit fitted retained joint.

Exact RAFALE.PT passes `.local/animation-probes/rafale-checked`, including 125
mixed flap/pitch/roll poses. Main wheel cards now fold aft around the painted
forward brace point instead of crossing each other. Both thick flap fronts and
the sloped nose-door hinge stay attached. All seven moving sheets, the neutral
overlay and mixed-control extremes were reviewed. Main-card separation stays
2.666667 ft; maximum root error is 0.000003331 ft and rigid-panel error
0.000001590 ft, with zero reviewed skin gaps and new planar crossings. All
2,908 inspected opaque main samples fit sampled body sections at stow; five
of 578 raw-card grid points outside the hull are transparent margins.

These checks include retained existing controls, not just repaired gear. The
older initial presentation baselines did not establish these attachment and
separation properties. Retail mechanical timing and GPU texture/culling remain
outside this bounded CPU acceptance.

## Further transport and powered-lift results

Actual source probes `yak141-first`, `v22-first`, `il76-first`, `e2-first` and
`b747-first` under `.local/animation-probes/` all pass required controls,
attachment/skin checks, signed movement, 22 gear samples and new planar-crossing
gates. All control/device sheets, neutral overlays and gear intermediates were
reviewed. Combined sweeps cover 25 Yak nozzle poses, 25 V-22 flaperon plus
25 conversion/rotor poses, 25 Il-76 flap/roll poses, 25 E-2 flap/roll plus
25 pitch/yaw poses, and 25 Boeing flap/roll poses.

| Aircraft | Maximum gear root error, feet | Maximum rigid-assembly error, feet | Minimum main-card gap, feet |
| --- | ---: | ---: | ---: |
| Il-76 | 0.000001311 | 0.000002543 | 4.6667004 |
| E-2 | 0.000000318 | 0.000001113 | 20 |
| Boeing 747 | 0.000005087 | 0.000005087 | 2.6666667 |

All three have zero reviewed surface-root and skin gaps. Independent 201-pose
source reviews preserve whole shaft/wheel assemblies and enclosed full-stow
samples. E-2 body/nacelle sections are treated as separate intervals, not a
single solid box. Boeing coverage includes 11,016 full-stow triangle samples
and painted upper-shaft attachments throughout travel, plus exact source flap
triangle interiors and materials. Its complete deployed ground plane confirms
the existing 20-foot clearance. Yak nozzle ring/seams remain exact with outlet
rigidity error below 0.000001 feet. V-22 nacelle/prop attachment and rigidity
stay below the 0.0001-foot limit; shared rotor postprocessing remains active.

These are fitted geometry acceptances. The Yak flexible nozzle neck, V-22
blade feathering, E-2 radome movement and original mechanisms/timing retain
the limitations in their contracts. Textured GPU and retail runtime comparisons
were not performed.

## Further older-fighter results

Exact `mig29-first`, `su27-first`, `su35-checked` and `mig21-first` source probes
pass required controls, 22 gear samples and 25 flap/roll combinations each.
Every moving/static sheet, selected gear intermediate and combined-control
extreme was inspected. The MiG-21 ventral brake also received an isolated
actual-OBJ inspection. Reviewed cut points, paired skins and combined-control
roots stay coherent, with no signed-motion failures or new planar crossings.

The old MiG-29 right main gear crossed the centerline by 3.252184 source units
at gear 0.05. Its corrected aft fold retains signed X>=13. Su-27 main cards
retain X=±23. Su-35's existing inward fold was already separate, with measured
minimum signed X=2.385374, and is retained while correcting the nose brace.
MiG-21 corrects asymmetric source shafts instead of mirroring the left pivot.
Su-35 and MiG-21 retain their distinct source root asymmetries. These checks
accept specific fitted presentation, not original mechanics or flight dynamics.

Su-25 passes `su25-checked`, seven focused tests and the app build. All moving
and static sheets, intermediate/near-stow gear and 25 mixed poses were reviewed.
Its old right main crossed the centerline by 3.599803 source units at gear 0.20;
complete cards now retain source X positions. Independent witnesses preserve
fixed fin/forward wing, source UV and shade order, sixteen rigid cards and a
separately anchored nose brace. All five signed rudder samples have zero UV
correspondence error. Combined cases have zero root, skin and material errors,
new planar crossings and direction failures. No exhaust geometry is asserted.

## F-22 family results

Exact `f22-checked`, `f22n-checked` and `faxx-checked` pass required source
checks after the first runtime probes rejected a motionless rudder fit and a
separated brake center seam. The revised fin cut includes actual free trailing
vertices; joined brake deformation retains every front root and the common
rear edge. A separate applicability correction skips the nonexistent F-22 hook.
No synthetic-test pass was counted as actual-source acceptance.

All actual control/device sheets, 66 gear rows, 75 combined pitch/roll poses and
25 F/A-XX flap/yaw poses were inspected. The latter check measured leaf angles,
not just leaf counts. Maximum attachment error is 0.000001272 feet, paired-skin
gap zero and rigid-assembly error 0.000002226 feet. Minimum raw main-card gap
is 1.225935 feet. The 175-degree nose fold is confirmed from the actual near-zero
OBJ; dense source review encloses all 4,225 nose-card samples in both donors'
vertical body sections.

All fifteen before/after bay comparisons match exactly at 0, 0.25, 0.5, 0.75
and 1. Closed bays retain exactly five original belly faces and no lining;
open bay groups retain 39 faces on F-22 and 41 on F-22N/F/A-XX. The new dispatch
also has a synthetic regression for split leaves and lining preservation.
Source evidence and comparisons remain in the shared ignored audit directory.

Limitations remain explicit: original door roots have source clearances, the
F-22 nose has an incomplete side strip, and stock flap interiors follow fitted
travel rather than exact original down-branch triangulations. Vertical-section
containment is not a full watertight collision proof. Canopy/recolor and textured
GPU presentation are not newly accepted by these CPU checks. Reports now include
a separate selection key so F/A-XX cannot be mistaken for its F22N donor.

## X-31 results

Exact `x31-checked` passes required source controls and attachments, including
explicit brake/exhaust requirements. All 17 control/device sheets, 22 gear
poses and 25 full-exhaust combined prototype-vector poses were inspected.
The combined inputs use signed achieved auxiliary rates, not powered-lift
lever fields. Plume, paddle and source-nozzle witnesses agree within the fitted
envelope. Maximum combined attachment error is 0.000001274 feet, skin gap
0.000000040 feet and rigidity error 0.000003815 feet. Minimum sampled main
tire-side gap is 0.7838332 feet at gear 0.10. There are no new planar crossings.

Whole wheel cards retain their dimensions, the nose brace stays attached
without inversion, and opaque source-art stow witnesses pass before hiding.
Inner flaps reproduce source endpoints; outer flap-only panels deliberately
stay fixed. The source-based prototype sheets show both signed directions
without a visible break at the nozzle in these CPU views. Original mechanisms,
textured GPU presentation and retail handling remain outside this acceptance.

## MiG-23 results

Exact `mig23-checked` passes required source checks, including explicit brake
and exhaust requirements. Every moving/static sheet, all 22 gear poses and all
125 sweep/flap/roll combinations were reviewed, including enlarged intermediate
and extreme views. The independent sweep witness infers the observed rigid
wing transform; it does not call the production animation formula.

Maximum observed attachment error is 0.000020907 feet, below the 0.0001-foot
limit. Skin/material errors, new planar crossings and signed-direction failures
are zero. All six signed rudder/material samples, including tiny positive
input, have zero UV error and correct original correspondence. Whole main cards
retain source X positions, the separate nose brace stays attached and exact
full deployment returns to source placement. These checks accept fitted
presentation, not original gear bay volumes, timing or textured GPU appearance.

## F-14D results

Exact `f14-checked` passes 25 focused tests and the source probe. All 17
control/device sheets, 22 gear samples, six hook samples including positive
near-stow, 125 sweep/flap/roll poses and 25 pitch/roll poses were reviewed.
Initial flap/sweep failures were diagnostic-reference errors: ordinary
initialization starts at 450 knots, already swept, whereas draft witnesses
assumed fully forward wings. Isolated F-14 controls now explicitly use the
existing unswept 400-knot threshold. Combined tests cover the real coupled
behavior using observed wing frames, not production sweep formulas.

Maximum single-control attachment gap is 0.000000080 feet, paired-skin gap
0.000005087 feet and rigid-panel error 0.000002544 feet. Minimum sampled main
wheel gap is 3.095322 feet. Across coupled wing/flap/roll poses maximum root gap
is 0.000001422 feet and rigid error 0.000003815 feet. Across pitch/roll poses
maximum root gap is 0.000001273 feet. No introduced planar crossings, signed
motion failures or endpoint/material failures occur.

Direct original donor-atlas sampling against actual near-stow hook OBJ finds
282 opaque points per skin, all 564 inside reviewed body-section hulls. A raw
transparent card corner lies outside, so full-card containment is not claimed.
The body/flame reference retains the existing static F-14 geometry repair;
independent guards separately check alignment, tail correction and new motion.
The new runtime preserves source scale, existing sweep/vapor mapping and donated
hook art. Body-section hulls are not full closed-volume collision proof, and
GPU appearance and retail comparison remain unvalidated.

## A-4E results

Exact `a4e-checked` passes all seven required controls, 18 focused tests and
all 202 gear, 202 hook and 202 brake samples, plus 25 flap/roll and 25 pitch/roll
combinations. All 17 control/device sheets, 22 selected rows from each dense
device sweep and both combined sheets were reviewed by the runtime and witness
owners. All 734 OBJ/PPM outputs are byte-identical to the first reviewed
geometry. The first pitch failure was a witness role-ordering mistake: it
incorrectly treated a moving right-tail panel as fixed. Explicit role lists
and a synthetic regression correct that mistake without changing valid geometry.

Maximum single-control attachment error is 0.000000779 feet and paired-skin
gap 0.000001006 feet. Minimum full main-card separation is 1.0010751 feet.
There are no newly introduced planar crossings. Independent source review
checks 642 opaque main texel centers per side and 4,488 complete nose assembly
triangle samples. The existing 26/3-foot clearance includes the lowest nose
wheel. Actual rigid wheel/brace assemblies, separate doors, brake linkages and
original stowed/deployed hook endpoints remain coherent through the sweeps.

Known limits remain explicit: forward flap-branch strips are unlocated as
continuous devices, lower flap-front position differs from the source down
endpoint by one source unit, and camouflaged door roots retain original
clearance up to 1.18254 source units. Mechanisms/timing are fitted. This pass
does not claim textured GPU, original-runtime or combined steering acceptance.
Static unreviewed device rows do not establish original absence.

## Fixed rotorcraft gear state

The actual loaded Apache and Chinook had visible fixed wheels but started with
simulation gear retracted. The correction keeps their gear down on creation,
commands and authoritative ticks. Focused tests passed for ignored toggle/set
retraction, repairing an inconsistent old state before gentle contact, and
continued Hind retraction/extension. The six-aircraft gentle vertical landing
and departure test passes without forcibly deploying fixed rotorcraft gear.
The Apache/Chinook animation battery now checks loaded state and commands
before selecting artificial mesh poses. The rule is explicitly fitted in the
[variety flight contract](../spec/variety-flight.md).

## Final validation

All 37 `flight-animation-*` scenarios pass in
`.local/animation-battery/20261005-204805-all-thirty-seven/summary.md`.
The focused suite reached 234 animation tests at the 36-profile checkpoint;
A-4E then added eighteen focused runtime/witness tests. The completed workspace
run passed 3,181 Rust tests, with 42 ignored. All 239 Python tests passed.
Workspace formatting, Clippy with warnings denied and build passed. Source and
app/extractor binary asset checks and documentation consistency passed.

The full run initially rejected two old aircraft-vertex hashes in the synthetic
combat scene. Reviewed Hornet/Rafale gear and surface changes explain those
outputs, including retained Hornet gear art at stow. Their two reference hashes
were refreshed; combat geometry, camera and ejection hashes remain unchanged.
The targeted rendering regression and subsequent full workspace run pass.

Combined-pose gates now explicitly reject nonfinite coordinates and normals;
synthetic NaN/infinity regressions protect them. Scenario stdout requires exact
identity and literal zero failures, so ten cannot match zero. Required combined
artifacts and their complete sample counts are checked separately. Fixed Apache
and Chinook gear state is verified before the diagnostic overrides mesh poses.

A wrapped A-4E GPU smoke run with half-deployed gear/flaps/brake/hook and mixed
controls presented and captured successfully. The capture
`.local/animation-audit/a4e-gpu-smoke.ppm` was inspected. It confirms presentation
and readback for that scene, not full textured acceptance of every aircraft or
pose. The optional Vulkan validation layer was unavailable on this host.
All windowed execution used `tools/agent-run.sh` on an isolated workspace.

These results are from Linux. Physical controller, human handling, LAN sessions,
other-platform runs, full mission/creator batteries and retail-runtime comparison
were not performed in this animation pass. Body-section containment is bounded
source evidence, not a full volumetric collision test. Explicit device/source
gaps in the per-aircraft contracts remain outside this acceptance.

## Fleet coverage

The code inventory covers all 47 playable profiles (72 since the variants batch, 2026-12-18; 45 until the Tornado IDS joined, 2026-11-11; 46 until the Tornado IDS (Clean) variant, `tornadoc`, which drives the Tornado's own rig, joined, 2026-11-12) in the ignored local report
`.local/animation-audit/mapping-inventory.md`. At the start of this pass all 23
variety imports lacked pitch, roll and flap mappings. All 46 profiles have bounded geometry acceptance in the table below (45 until the Tornado IDS, 2026-11-11), with
explicit device gaps such as AC-130 hook geometry and helicopter blade feathering. Every profile has a baseline
motion survey followed by individual attachment and pose acceptance. Existing
transforms were not accepted merely because they were present.

Update (VAR-4, 2026-12-18): the reviewed list (`REVIEWED_AIRCRAFT`) now holds 72 profiles, the 70 retail identities plus the F/A-XX and the Tornado IDS (Clean); the 16 variants of the variants batch each have a `flight-animation-<id>` scenario and an `--animation-probe` with 0 required failures ([acceptance](aircraft-variants.md)).

Review order: A-7; F-4B/J/E/G; F-15/F-16/F-104/MiG-17/A-10; transports, AWACS and
airliners; VTOL/tiltrotor/helicopters; then the earlier fighter rigs. Shared shape
families may share source analysis, while each exact aircraft keeps its own
capability and result. The completed per-aircraft coverage is recorded below.

## MiG-25 results

Exact `mig25` (M25.PT) passes the source probe added in slice M25-4, together
with the M25-3 control fit, in `.local/m3-imports/scratch/m25-4/probe`. The
probe reports `reviewed-controls-and-attachments`, 320 neutral faces and zero
required or check failures. Every required control reads `moved`: pitch, roll,
yaw and flaps from M25-3, and gear, brake and exhaust from M25-4.

The five state words follow the shared base order flame, brake, gear, flap,
flap. `0x7600` is the afterburner flame (two crossed double-sided plates per
engine, rooted at the Y=-70 nozzle exit), `0x7606` the dorsal airbrake (one
double-sided panel hinged on the spine front edge), `0x760c` the gear, and
`0x7618`/`0x761e` the left and right flaps the M25-3 rig already turns. There
is no hook word.

The gear is three rigid assemblies: one strut plate and one painted wheel card
per main side, and a centre nose strut with its cross plate. Each main pair
turns as one body about its aft-top lateral hinge and the nose about its own,
tucking the wheel cards to the fuselage belly plane at stow; the nose also
steers about its vertical strut axis. The dense gear sweep covers 202 values
including a near-stow sample; maximum measured assembly rigidity error is
0.000001 ft, every hinge root stays fixed, the two main sides keep a 5.33 ft
minimum wheel gap, and no new planar crossings appear. The brake moves as one
panel about its spine hinge, and the plume shortens from its nozzle root. The
source shapes name no separate gear-door faces, so the closed belly skin is the
door; no door is animated. The fitted retraction law, the brake closing angle
and the plume scaling are presentation choices, not recovered original timing.

Frames were reviewed in `.local/m3-imports/scratch/m25-4/frames`: gear at 1.00,
0.75, 0.50, 0.25 and 0.05 from the side and below, the brake at 0 and 1 from
the side and rear, and the burner off and on from the rear. The gear stages up
to the belly, the airbrake rises from the spine, and both afterburner plumes
appear. The free-flight aircraft banks during the settle, so the flight frames
are inspection views; the probe contact sheets are the clear evidence.

## MiG-31 results

Exact `mig31` (MIG31.PT) passes the source probe added in M31-4, with the M31-3
control fit, in `.local/m3-imports/scratch/mig31/probe`. The probe reports
`reviewed-controls-and-attachments`, 214 neutral faces and zero required or
check failures. Every required control reads `moved`: pitch, roll, yaw and flaps
from M31-3, and gear, brake and exhaust from M31-4.

The six state words follow the shared base order flame, brake, gear, flap, flap,
then the rudder. `0x6120` is the afterburner plume (six crossed double-sided
plates, three per engine, rooted at the Y=-68 nozzle exit), `0x6126` the dorsal
airbrake (one double-sided panel hinged on the spine front edge), `0x612c` the
gear, `0x6138`/`0x613e` the left and right flaps the M31-3 rig already turns, and
`0x6144` the twin rudders. There is no hook word.

The gear is three rigid assemblies: one strut plate and one painted wheel card
per main side, and a centre nose strut with its cross plate. Each main pair turns
as one body about its aft-top lateral hinge and the nose about its own, tucking
the wheel cards to the fuselage belly plane at stow; the nose also steers about
its vertical strut axis. The dense gear sweep covers 202 values including a
near-stow sample; maximum measured assembly rigidity error is 0.0000032 ft, every
hinge root stays fixed, the two main sides keep an 8 ft minimum wheel gap, and
no new planar crossings appear. The brake moves as one panel about its spine
hinge, and the plume shortens from its nozzle root. The source shapes name no
separate gear-door faces, so the closed belly skin is the door; no door is
animated. The fitted retraction law, the brake closing angle and the plume
scaling are presentation choices, not recovered original timing.

Frames were reviewed in `.local/m3-imports/scratch/mig31/frames`: gear at 1.00,
0.75, 0.50, 0.25 and 0.05 from the side and below, the brake at 0 and 1 from the
side and rear, and the burner off and on from the rear. The gear stages up to
the belly, the airbrake rises from the spine, and both afterburner plumes appear.
The free-flight aircraft banks during the settle, so the flight frames are
inspection views; the probe contact sheets are the clear evidence.

## Mirage 2000 gear, airbrake and plume results (2026-11-09)

Exact `m2000` (`M2000.PT`) passes the probe with the M2K-3 control fit and the
M2K-4 devices (`TORE_DATA_DIR=.local/m3-aircraft/profile target/debug/tore-app
--aircraft m2000 --animation-probe .local/m3-aircraft/checks/M2K-4-probe`): scope
`reviewed-controls-and-attachments`, 206 neutral faces, zero required or check
failures; gear, brake and exhaust each read `required moved`. The 202-value
dense gear sweep has every row passing (anchor gap 0, skin gap 0, rigidity at
most 8e-7 ft, no new planar crossings); the seven-value airbrake sweep lays the
closed plate on the spine within 3e-6 ft; the 25 pitch/roll poses still pass.
`flight-animation-m2000` and `flight-variety-m2000` both pass in the battery.

Mains swing inward and the nose swings rearward (public text, fitted law); the
source has one flat plate per wheel and no doors, so the closed wing root and
belly skin are the doors. The one dorsal airbrake plate is all the source has;
the real aircraft's paired wing-root airbrakes are not drawn. One plume and one
nozzle glow draw on the centreline. Frames: `.local/m3-aircraft/frames/M2K-4/`
(gear down, half, near-stow and up from the side, below and behind with 3x
crops of each gear, the airbrake open, half, closed and off, the burner on and
off from behind, and the aircraft parked on a runway). The free-flight
attitude is fixed by the capture, so the views are oblique; the mains are
largely hidden under the stores from below. A contrail frame was not captured:
trails form only above the aircraft's onset altitude and the capture starts low,
so the single trail is pinned by a unit test and the offsets in the geometry
note.

## F-16A results (2026-11-08)

Exact `f16a` (`F16.PT`) shares `F16.SH`, the six state words and the whole F-16C
rig, so it passes the same source probe without a new transform. The F16A-3
probe reports `reviewed-controls-and-attachments`, 356 neutral faces and zero
required or check failures; pitch, roll, yaw, flaps, gear, brake and exhaust all
read `moved`. Every measured anchor gap, skin gap, rigidity error and direction
failure is zero across the control values and the 25 flap/roll combinations. The
gear witnesses now group all four source faces of each main and nose wheel sheet
in one `shared_vertex_gaps` set, so a half-moved wheel would report a skin gap.

The F-16A and F-16C probe directories are byte-identical for every `.obj`,
contact sheet and sweep CSV, which is the evidence that the rig is driven by the
shared shape rather than by the identity. The only record differences are the
names, two OBJECT flag bits, the year, `viewOffset.z` and the station rows, and
none of them enters `f16_animation`. The separate `F16.PT` selection key keeps
the report and the battery scenario from matching the F-16C by accident. Frames
were captured at each control and device extreme from above and below and are
indexed with the probe sheets under `.local/m3-aircraft/frames/F16A-3/`. The
per-aircraft table row and the fleet roster counts remain slice F16A-8's; this
section records the animation result only.

## Per-aircraft progress

This table records bounded geometry acceptance and its limits. It is not a
claim of complete original animation behavior or textured GPU acceptance.

| Aircraft | Measured baseline | Current status |
| --- | --- | --- |
| `a7` | Missing elevator, aileron, flaps | Focused geometry, hook direction and topology accepted; mechanics fitted |
| `f4b` | Missing elevator, aileron, flaps | Focused geometry accepted; mechanics remain fitted |
| `f4j` | Missing elevator, aileron, flaps | Focused geometry accepted; mechanics remain fitted |
| `f4e` | Missing elevator, aileron, flaps | Focused geometry accepted; mechanics remain fitted |
| `f4g` | Missing elevator, aileron, flaps | Focused geometry accepted; mechanics remain fitted |
| `f15` | Missing elevator, rudder, aileron, flaps | Focused geometry and topology checks passed; mechanics fitted |
| `f16c` | Missing elevator, aileron, flaps | Focused geometry, topology and mixed flap/roll poses accepted; mechanics fitted |
| `f104` | Missing elevator, aileron, flaps | Focused geometry, hook and mixed flap/roll poses accepted; mechanics fitted |
| `mig17f` | Missing elevator, rudder, aileron, flaps | Focused geometry and topology accepted; mechanics fitted |
| `a10` | Missing elevator, rudder, aileron, flaps | Controls and gear reviewed; exposed main-wheel stow is fitted |
| `c130` | Missing elevator, rudder, aileron, flaps | Controls, rigid gear and propeller overlay reviewed |
| `ac130` | Missing elevator, rudder, aileron, flaps, hook | Controls, gear, props and gun overlays reviewed; visual hook unresolved |
| `e3` | Missing elevator, aileron, flaps | Controls, rigid gear and 25 flap/roll combinations reviewed |
| `il76` | Missing elevator, rudder, aileron, flaps | Independent flaps/roll and five rigid gear assemblies reviewed; mechanics fitted |
| `e2` | Missing elevator, rudder, aileron, flaps | Controls, rigid gear, hook, props and 50 combined poses reviewed; mechanics fitted |
| `b747` | Missing elevator, aileron, flaps | Controls, source flap topology/materials and five rigid gear assemblies reviewed; mechanics fitted |
| `a310` | Missing elevator, aileron, flaps | Focused geometry and topology accepted; mechanics fitted |
| `av8` | Missing elevator, rudder, aileron, flaps, vector-pitch | Controls, all central/outrigger gear and 25 nozzle combinations reviewed |
| `yak141` | Missing elevator, rudder, aileron, flaps, vector-pitch | Controls, asymmetric gear and 25 nozzle combinations reviewed; mechanics fitted |
| `v22` | Missing elevator, rudder, aileron, flaps | Controls, rigid gear and 50 flaperon/conversion combinations reviewed; mechanics fitted |
| `ah64` | Motion survey captured | Cyclic and rotor geometry reviewed; blade feathering unresolved |
| `mi24` | Motion survey captured | Cyclic, rotor and rigid gear reviewed; blade feathering unresolved |
| `ch47` | Motion survey captured | Cyclic, differential yaw and tandem separation reviewed; blade feathering unresolved |
| `f18` | Motion survey captured | Controls, own attachments and gear separation reviewed; mechanics fitted |
| `rafale` | Motion survey captured; hinges unreviewed | Controls, own attachments and gear separation reviewed; mechanics fitted |
| `f14` | Wrong roll sign and detached nose brace/panel | Controls, rigid gear, opaque hook stow and 150 coupled poses reviewed |
| `a4e` | Reversed roll, detached roots and shared device pivots | Controls, dense gear/hook/brake and coupled poses reviewed; forward-strip mapping unresolved |
| `x31` | Missing upper skins, wrong roll and detached gear attachments | Controls, complete gear and 25 prototype-vector poses reviewed |
| `mig29` | Motion survey captured; hinges unreviewed | Canted rudders, independent controls and separated aft-fold gear reviewed; mechanics fitted |
| `su27` | Motion survey captured; hinges unreviewed | Flaperons/slats, canted rudders and anchored gear brace reviewed; mechanics fitted |
| `mig21` | Motion survey captured; hinges unreviewed | Asymmetric hinges, thick brake and rigid gear reviewed; mechanics fitted |
| `su25` | Crossed gear, fixed fin moved, wrong rudder materials | Controls, exact signed materials and anchored rigid gear reviewed; mechanics fitted |
| `mig23` | Crossed gear and detached fitted surface roots | Controls, materials, rigid gear and 125 sweep/flap/roll poses reviewed |
| `su35` | Motion survey captured; hinges unreviewed | Own asymmetric controls, canards and anchored gear brace reviewed; mechanics fitted |
| `f22` | Detached source roots and gear doors | Controls, own rigid gear and coupled poses reviewed; bay geometry preserved |
| `f22n` | Detached source roots and gear doors | Controls, own rigid gear and coupled poses reviewed; bay geometry preserved |
| `faxx` | Detached source roots and gear doors | Controls, own rigid gear and coupled poses reviewed; bay geometry preserved |
| `mig25` | Gear, brake and burner words unmapped | Whole rigid gear with fixed roots and near-stow, dorsal airbrake and burner plume reviewed; mechanics fitted |
| `mig31` | Gear, brake and burner words unmapped | Whole rigid gear with fixed roots and near-stow, dorsal airbrake and burner plume reviewed; mechanics fitted |
| `m2000` | Gear, brake and burner words unmapped (interim gear rise) | Whole rigid gear plates (mains inward, nose rearward), the one dorsal airbrake plate and the burner plume reviewed; mechanics fitted |
| `f15e` | Gear, brake and burner words unmapped (generic interim rig) | Whole rigid gear (legs flat and forward, doors outward, nose forward), the dorsal brake piece and two burner plumes reviewed; whole-panel stabilators with roll, ailerons about their slanted hinges and flaps reviewed (F15E-3), no rudder; mechanics fitted |
| `gripen` | Gear, brake and burner words unmapped (interim gear rise); canards, elevons and rudder not yet mapped | Whole canards (pitch plus differential roll), elevon wedges (pitch, roll, flap droop), rudder, rigid gear (legs, door pairs, nose), the two rear-fuselage airbrake plates and the burner plume reviewed (GRI-3, GRI-4); mechanics fitted |
| `f5e` | Gear, brake and burner words unmapped (interim gear rise); surfaces unmapped | Whole stabilators (pitch only), ailerons, flap strips and rudder reviewed with the 25-pose pitch/roll grid (F5E-3); whole rigid gear plates (mains inward, nose forward), the one dorsal speed brake plate and the twin burner plumes with two nozzle glows reviewed (F5E-4); mechanics fitted |
| `mf1` | None open: all six state words accounted for (gear, brake and plume set by the rig; flap-slot and rudder words pinned, never set) | Whole tailplane (pitch only), outboard-panel ailerons (roll) and rudder with the 25-pose pitch/roll grid (MF1-3); the flap lever moves nothing (no flap panel in the source); whole rigid gear plates (mains forward and inward, nose rearward, 202-value dense sweep), the one dorsal airbrake plate and the single burner plume with one nozzle glow and one contrail (MF1-4); mechanics fitted |
| `tornado` | None open: all six state words accounted for (plumes, airbrakes and gear set by the rig; flaps and rudder set by TOR-3; no hook, slat, spoiler, canopy or reverser word exists); the shape has no sweep word, so the sweep is a fitted speed schedule | Whole swing-wing panels (25 to 67 degrees, 25-pose grids at both ends and a 35-pose sweep and flap grid), whole-panel tailerons (pitch and roll), flap strips, rudder and four fixed glove plates (TOR-3, TOR-5b); whole rigid gear (mains and nose forward, 202-value dense sweep), the two airbrake plates and the two burner plumes with two glows and two contrails (TOR-4); mechanics fitted |

## F-15E gear, speed brake and plume results (2026-11-10)

Exact `f15e` (`F15E.PT`) passes the probe with the F15E-4 devices
(`TORE_DATA_DIR=.local/m3-aircraft/profile-f15e target/debug/tore-app --aircraft
f15e --animation-probe .local/m3-aircraft/checks/F15E-4-probe`): scope
`reviewed-controls-and-attachments`, 350 neutral faces, zero required or check
failures; gear, brake and exhaust each read `required moved`, and the elevator,
aileron, rudder and flap controls read `unreviewed` until F15E-3. The 202-value
dense gear sweep has every row passing (anchor gap 0, skin gap 0, rigidity at
most 2.2e-6 ft, no new planar crossings, ground contact at gear 1); the
seven-value brake sweep lays the closed piece on the dorsal ridge within 8e-6 ft.

The mains and the nose retract forward (public text, fitted law), the legs
turning flat as they fold; the doors close outward; the one dorsal brake piece
is the source's. Two plumes, two nozzle glows and two contrails draw from the
two engines. Frames: `.local/m3-aircraft/frames/F15E-4/`. Contrails form only
above their onset altitude, so the two trails are pinned by a unit test rather
than a frame. In the near-stow frame (gear 0.2) a sliver of the nose strut plate
still shows below the belly: a transit pose, since fully stowed (gear 0) nothing draws and the stow gate holds every piece inside.

## F-15E control surface results (2026-11-10)

Exact `f15e` (`F15E.PT`) passes the probe with the F15E-3 surfaces
(`TORE_DATA_DIR=.local/m3-aircraft/profile-f15e target/debug/tore-app --aircraft
f15e --animation-probe .local/m3-aircraft/checks/F15E-3-probe`): scope
`reviewed-controls-and-attachments`, 350 neutral faces, zero required or check
failures. Elevator, aileron and flaps read `required moved`; rudder reads
`not-applicable` (no rudder motion, John's decision of the day) and the probe
requires every surface to stay on its neutral faces under a rudder command. The
25 pitch and roll poses and the 21-value elevator, aileron and flap sweeps all
pass (anchor gap at most 8e-8 ft, skin gap 0, rigidity at most 2.4e-6 ft, no new
planar crossings, signed directions). Seam openings at full travel, from
`seam-opening.csv`: stabilator aft root corner 1.44 ft (pitch), 1.92 ft
(pitch plus roll at the clamp); aileron root edge 0.10 ft and outboard trailing
corner 0.46 ft; flap front edge 0.39 ft and trailing corners 1.56 ft. These are
the opening of whole rigid panels against fixed skin, reported and bounded,
not failures. Frames: `.local/m3-aircraft/frames/F15E-3/`.

## F-15E flaps at 30 degrees (F15E-5, 2026-11-10)

After John's 2026-11-10 decision the F-15E flap travel is 30 degrees (see [F-15E
control surfaces](../formats/aircraft-control-surfaces.md#f-15e-control-surfaces-f15e-3-2026-11-10)).
Probe rerun, `TORE_DATA_DIR=.local/m3-aircraft/profile-f15e target/debug/tore-app
--aircraft f15e --animation-probe`: `F15E.PT: 350 neutral faces, 0 required/check
failures`; the 21-value flap sweep passes (rigidity at most 3e-7 ft, skin gap 0,
0 crossings, direction failures 0); battery `flight-animation-f15e` and
`flight-variety-f15e` 2/2 pass. The `F15E.PT` sweep row counts (22 lines per dense
sweep) are unchanged.

## Gripen gear, airbrake and plume results (2026-11-10)

Exact `gripen` (`GRIPEN.PT`) passes the GRI-4 probe on its devices
(`TORE_DATA_DIR=.local/m3-aircraft/profile-gripen target/debug/tore-app --aircraft
gripen --animation-probe .local/m3-aircraft/checks/GRI-4/probe`): 383 neutral
faces, zero required or check failures; gear, brake and exhaust each read
`required moved`, and the elevator, rudder, aileron and flap rows read
`unreviewed` (the canards, elevons and rudder are GRI-3's), so the report's
validation scope is still `motion-survey` and the `flight-animation-gripen`
scenario is **not registered yet**: its checker demands the reviewed scope and
every primary control passing, which GRI-3 supplies. The 202-value dense gear
sweep has every row passing (anchor gap 0, skin gap 0, rigidity at most 1.4e-6
ft, no new planar crossings, lowest gear point at the 16 unit low point at gear
1, stowed pieces inside the hull); the seven-value airbrake sweep lays the closed
plates on the fuselage side line within 2e-6 ft; `flight-variety-gripen` passes
a 1,200 tick headless flight. Frames: `.local/m3-aircraft/frames/GRI-4/` (gear
down, half, near-stow and up from the side and below with 3x crops of the mains
and the nose, the airbrakes open, half and closed from behind with 3x crops, the
burner on, half and off from behind, and the aircraft parked on a runway). The
mains are hidden by stores in the default-loadout side views, so the gear frames
use `--loadout none`.


## Gripen control surface results (2026-11-10)

Exact `gripen` (`GRIPEN.PT`) passes the GRI-3 probe with the reviewed scope
(`TORE_DATA_DIR=.local/m3-aircraft/profile-gripen target/debug/tore-app --aircraft
gripen --animation-probe .local/m3-aircraft/checks/GRI-3/probe`): 383 neutral
faces, zero required or check failures, scope `reviewed-controls-and-attachments`;
elevator, aileron, rudder, flaps, gear, brake and exhaust each read `required
moved`. Per sample the anchor gap is at most 4e-8 ft, the skin gap 0, the largest
inter-vertex distance change 1.3e-6 ft, direction failures 0 and no new planar
crossings. The 25-pose pitch/roll grid has all 25 poses passing (canards and
elevons), the 202-value dense gear sweep and the airbrake sweep keep passing. A
deliberate sign flip of the canard roll law makes the probe fail (32 direction
failures on the aileron sweep and the grid), so the direction witnesses are live.
Measured openings (not gated): inboard elevon root slit 0.60 ft at full pitch, 0.99 ft
at pitch plus roll, 1.75 ft at the extreme flap, pitch and roll corner; canard
root 0.17 ft at full pitch; rudder 0.81 ft. The `flight-animation-gripen`
scenario is registered (`animation.py`, 203-line dense gear and 26-line pitch/roll
sweeps). Frames: `.local/m3-aircraft/frames/GRI-3/`.

## F-5E gear, speed brake and plume results (2026-11-10)

Exact `f5e` (`F5E.PT`) passes the probe with the F5E-3 control fit and the F5E-4
devices (`TORE_DATA_DIR=.local/m3-aircraft/profile-f5e target/debug/tore-app
--aircraft f5e --animation-probe .local/m3-aircraft/checks/F5E-4/poses`): scope
`reviewed-controls-and-attachments`, 253 neutral faces, zero required or check
failures; gear, brake and exhaust each read `required moved`. The 202-value
dense gear sweep has every row passing (anchor gap 0, skin gap 0, rigidity at
most 1.6e-6 ft, no new planar crossings, lowest gear point at the 18 unit low
point at gear 1); the seven-value brake sweep lays the closed plate's free edge
on the dorsal ridge within 3e-6 ft with rigidity at most 6.4e-7 ft and the
hinge edge fixed; the 25 pitch/roll poses still pass. Mutation check: turning
the right main the wrong way fails the gear row and every dense row. `flight-animation-f5e`
and `flight-variety-f5e` pass in the battery. The geometry, citations, fold
table and open items are in [control-surface
geometry](../formats/aircraft-control-surfaces.md#f-5e-gear-speed-brake-and-plume-f5e-4-2026-11-10).
Frames: `.local/m3-aircraft/frames/F5E-4/`.

## Tornado gear, airbrake and plume results (2026-11-10)

Exact `tornado` (`TOR.PT`) passes the probe with the TOR-4 devices
(`TORE_DATA_DIR=.local/m3-aircraft/profile-tornado target/debug/tore-app --aircraft
tornado --animation-probe .local/m3-aircraft/checks/TOR-4/probe`): scope
`reviewed-controls-and-attachments`, 287 neutral faces, zero required or check
failures; gear, brake and exhaust read `required moved`. The 202-value dense gear
sweep has every row passing (anchor gap 0, skin gap 0, rigidity at most 2.2e-6 ft,
no new planar crossings, ground contact 7.3333 ft at gear 1, near-stow overshoot
outside the neutral skin at most 0.17 ft on the left main); the seven-value brake
sweep is rigid with the hinge fixed and the closed plate flat at the hinge
height; the exhaust sweep pins root and tip. The mains and the nose retract
forward (public summary, fitted law). Two plumes, two nozzle glows and two
contrails draw from the two engines. Battery: `flight-animation-tornado` and
`flight-variety-tornado` pass. Frames: `.local/m3-aircraft/frames/TOR-4/`. In the
gear 0.2 frame a sliver of the main leg still shows at the wing root (a transit
pose; fully stowed nothing draws).

Update (VAR-3c, 2026-12-18): `su35b`, `su27v` and `mig29v` join the reviewed list. `--animation-probe` reports
0 required failures for each; the Su-35 and Su-27 siblings require elevator, rudder, aileron, gear, flaps, brake
and exhaust, the MiG-29 snow requires elevator, rudder, aileron, gear and exhaust (flaps and brake are not
applicable: the shape has none). Flap/roll (`SU35B.PT`) and flaperon (`SU27V.PT`) combination sweeps pass with every
gap 0. Scenarios: `flight-animation-su35b`, `flight-animation-su27v`, `flight-animation-mig29v`.
