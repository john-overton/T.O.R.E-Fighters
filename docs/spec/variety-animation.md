# Variety aircraft device presentation

> **T.O.R.E: Tasteful Opinionated Reverse Engineered.**
> The thing being reverse engineered is the *experience*, not the executable. We
> trace what a player does and what the game does back, down to the numbers they
> would notice. How the original code achieved it is history: useful evidence,
> never a blueprint. If a sentence below reads like an instruction to reproduce
> the original's internals, it is out of date.
> <!-- tore-header v2 -->

Implementation contract, 2026-10-05. Geometry comes from each reviewed stock
shape in the [variety source inventory](../formats/aircraft-variety.md).
The measured neutral projection and individual guard branches below are
validated at load before using their face groups. Recovered import aliases
identify the gear, flame, brake, hook and rudder branches; source code is
never executed. Offsets describe data provenance, not a gameplay requirement.

## Reviewed geometry

| Shape | CODE bytes | Neutral faces | Added device faces |
| --- | ---: | ---: | --- |
| C130.SH | 10812 | 144 | gear 6 |
| AC130.SH | 19666 | 339 | gear 8 |
| AWACS.SH | 26794 | 296 | gear 11, rudder 2 |
| IL76.SH | 28644 | 309 | gear 20 |
| E2C.SH | 29258 | 345 | gear 10, hook 2 |
| AV8.SH | 18014 | 270 | gear 8 |
| Y141.SH | 21134 | 308 | gear 4 |
| V22.SH | 17204 | 160 | gear 12 |
| APA.SH | 20460 | 370 |  |
| HIND.SH | 24994 | 387 | gear 6 |
| CH47.SH | 18329 | 231 |  |
| M17.SH | 20602 | 273 | flame 5, brake 10, gear 22 |
| F4J.SH | 25222 | 309 | flame 16, brake 6, gear 22, hook 2, rudder 2 |
| F4E.SH | 20000 | 213 | flame 8, brake 2, gear 6, rudder 2 |
| F4.SH | 21456 | 233 | flame 8, brake 2, gear 6, rudder 2 |
| A7.SH | 23270 | 261 | flame 4, brake 10, gear 26, hook 2, rudder 2 |
| F15.SH | 30762 | 346 | flame 8, brake 4, gear 22 |
| F16.SH | 31488 | 356 | flame 6, brake 8, gear 25, rudder 2 |
| F104.SH | 28374 | 297 | flame 4, brake 8, gear 24, hook 2, rudder 2 |
| A10.SH | 19854 | 303 | gear 20 |
| B747.SH | 31108 | 373 | gear 36, rudder 2 |
| A310.SH | 20868 | 248 | gear 14, rudder 2 |
| MIG25.SH | 26154 | 320 | gear 12; controls fitted, no signed branch |
| MIG31.SH | 20816 | 214 | gear 12 rigid, brake 2, plume 12; rudder 4 swapped; two flap branches; controls fitted |
| M20.SH | 18624 | 206 | gear 6 interim rise; flap words 2 (never set); rudder 2 swapped (never set); elevons and rudder fitted (M2K-3) |
| F5E.SH | 21488 | 253 | gear 6 interim rise; flap words 2 (never set); rudder 2 swapped (never set); stabilators, ailerons, flaps and rudder fitted (F5E-3) |

F-4B and F-4J share F4J.SH. The same shape exponent supplies the existing host
scale rule: one-third foot per coordinate at exponent 8 and two-thirds at
exponent 9. The body, attachments and debris must use the same scale.

Y141.SH requires a bounded signed greater-than-or-equal-to-zero guard for its
flaps at CODE+0x386d and +0x3b28. The reader selects drawing records for that
reviewed guard; it does not interpret arbitrary machine instructions.

## Initial generic motion

Agent choices, explicitly fitted. All 23 variety aircraft now use individually reviewed rules below. The shared
initial device rules still apply only to explicitly retained device mappings.

- Gear uses its original deployed branch. During retraction, the group moves
  upward by its source vertical extent times the remaining travel fraction;
  fully retracted faces disappear. This is rigid travel, not recovered hinges.
- Airbrakes retain their source deployed pose at full extension and rotate
  toward their fitted forward hinge by up to 0.7 radians while closing.
  The added brake faces disappear at zero extension. Where the source has
  separate closed skins, as on the F-16, they return at zero extension and
  disappear while the open branch is active.
- Hooks retain the source deployed pose at full extension and fold toward
  their forward upper bound by up to 1.2 radians while stowing. They disappear
  at zero extension. This does not establish carrier arrestment physics.
- Identified rudder groups rotate by 0.35 radians times the live rudder signal
  about the source group's forward vertical hinge. Replaced neutral branch
  faces are removed, so both copies do not draw together.
- Flame length follows the live exhaust fraction from its forward root;
  zero exhaust hides the flame. Non-afterburning aircraft do not gain thrust
  or afterburner effects from the existence of a source flame branch.

[Propellers, rotors and tiltrotor nacelles](rotor-presentation.md) have their
own reviewed groups and fitted motion. Unlocated hook geometry, individual
rotor blade feathering and live mirror masks for new cockpit families remain
incomplete. Static parts remain original geometry;
the import does not claim every surface is animated.

## A-7 surface repair and acceptance

John reported the one-sided, detached rudder and missing pitch/roll surfaces on
2026-10-05 and requested individual headless animation checks before further
full validation. The old generic rig used an already-deflected rudder as its
neutral shape and rotated it about a bounds-derived vertical axis. It had no
pitch, roll or flap mappings. Its finite geometry was insufficient evidence of
correct articulation.

The corrected rig reads A7.SH from the user's media. The
[source review](../formats/aircraft-control-surfaces.md) records its identity,
neutral skins, attachment edges and deployed flap endpoints. The following assignments and travel laws are agent-authored fits,
2026-10-05; they are not claims of recovered retail control deflections. Source
coordinates are right, forward, up, at one-third foot per unit.

| Control | Source geometry and fitted motion |
| --- | --- |
| Yaw | Keep the reviewed neutral rudder skins. Rotate both around their shared source edge, by `0.35 * rudder` radians. Both endpoints remain fixed and zero input reproduces the source neutral geometry. |
| Pitch | Rotate the two trailing tail skins on each side around their existing diagonal seams, with axes oriented rightward, by `-0.30 * elevator` radians. Positive pitch raises both trailing controls. The assignment of those source triangles as elevators is fitted. |
| Roll | Use the separate outer-wing trailing triangles. Hold their upper/lower hinge edges and outer tip fixed, and move their shared trailing vertex through a fitted 0.20-radian centerline rotation. Positive roll lowers the left trailing point and raises the right. This constrained skin deformation keeps the two skins joined; it is not a recovered independent aileron branch. |
| Flaps | Source `_PLleftFlap`/`_PLrightFlap` state -1 supplies down geometry; +1 omits skins and is not an up endpoint. Interpolate each neutral skin vertex to its matched down vertex by the live 0..1 fraction. Preserve all four hinge-skin endpoints on each side and shared trailing vertices. Show original outboard closure triangles during deployment. |
| Brakes | Keep cavities static. Rotate the left/right panel skins about their own forward vertical source seams, closing through `atan(7/8)` radians with opposite signs. Brace roots remain anchored while outer points follow the panel. Source full-open geometry is exact; continuous travel and brace deformation are fitted. |
| Hook | Preserve both reviewed source root-edge points. Rotate distal vertices toward stow around fitted mean root `[0,-17,-12.5]`, lateral axis, by `-1.2 * (1-hook)` radians. Closing must raise the blade, not swing it farther down. Hide at zero deployment. |
| Main gear | Fitted two-stage linkage: as gear decreases 1 to 0.5, wheel centers move from X=+/-11 to +/-3 at Y=-2,Z=-22 while tilting 0.70 radians. From 0.5 to 0, centers move to X=+/-3.5,Z=-11.2, keeping the connecting panel below its hinge edge until it stows inside the body. Upper vertices with Z>=-13 remain fixed; lower vertices use weight `clamp((-13-Z)/6,0,1)` toward the common linkage transform. Wheels remain rigid; connecting skins deform. This replaces an inward hinge fit that crossed the wheels. |
| Nose gear and doors | Nose assembly folds around `[0,46,-12]`, lateral axis, through fitted -pi/2 while closing. Each door uses its own source attachment edge and fitted pi/2 travel. Hide deployed branches at zero gear. Mechanical sequencing remains fitted. |

Preserve source texture coordinates, colors and materials. Rotate normals with
rigid surfaces and recompute them for constrained skin interpolation. Never use
an already-deflected source branch as the neutral rudder.

For this aircraft, sweep negative, zero and positive control inputs and at least
three intermediate device positions, with 21 samples for gear through the same transformed faces used by
the renderer. Require pitch, roll, yaw, flaps, gear, brake and hook to move.
Require exact zero-state neutral rudder skins, fixed reviewed hinge endpoints to
within 0.0001 ft, coherent twin skins, opposite roll signs and matching pitch
signs. Require main wheels to stay separated by at least 0.70 ft with each side at
least 0.35 ft from center, preserve wheel dimensions and upper roots, and fit
stowed wheel bounds inside abs(X)<=5.5,Z=-13.6..-8.8 source units. Inspect top, side
and rear contact sheets, including intermediate gear poses. Finite/reversible geometry alone does not pass an aircraft. The
[animation audit](../baselines/aircraft-animations.md) records per-aircraft
results and remaining gaps.

Whole-surface fold check, 2026-11-09 (slice TR-10). The Pitch row above already
turns each whole trailing tail triangle about its root chord line, so no face
has vertices on both sides of a pin: 3 of 3 vertices move on both sides, and a
geometry check found 0 source-unit change on pitch. Rule 10 passes and the A-7
rig is unchanged. The surfaces are pitch only, so no aileron term is added.

## F-4 family surface repair

F-4B/J share F4J.SH; F-4E and F-4G keep their own shapes, source asymmetries and
capabilities. The [source review](../formats/aircraft-control-surfaces.md)
records identities, neutral skins and branch endpoints. These continuous laws
are agent-authored fits, 2026-10-05. They do not establish retail animation
mechanics or change the flight model's existing device timing.

| Surface | Fitted contract |
| --- | --- |
| Rudder | Start from each shape's neutral opposite skins. Rotate around its reviewed shared diagonal edge by `0.35 * rudder` radians. Zero input reproduces source neutral geometry. |
| Pitch | Keep both source tail-root boundary vertices fixed. Rotate distal vertices around a rightward lateral axis through their mean by `-0.30 * elevator` radians. J left/right pivots are [-2.5,-78,7]/[2.5,-77.5,7]; E [-2.5,-55,6]/[2.5,-55,6]; G [-2.5,-64,7]/[2.5,-64,7]. This is constrained skin motion, not a recovered stabilator shaft. |
| Flaps | Morph matched vertices from source neutral to down by the live 0..1 fraction. J retains the neutral quad topology while matching the triangulated down outline. E/G retain separate upper/lower fixed edges and original deployed end closures. |
| Roll | J splits only the reviewed crossing outer-wing skins at `y+32+0.35*(abs(x)-43)=0`. E/G use their separate trailing triangles, preserving thick hinge edges and shared trailing points. Outward axes use the same `-0.20 * aileron` angle on both sides, raising right and lowering left for positive input. Source root/tip asymmetries remain. Flaps and ailerons are independently actuated. |
| Brakes | Preserve source full-open geometry at 1 and forward root edges. J closes around [0,23,11] by `atan(10/12)*(1-brake)` radians; E around [0,27,10] by `pi/4*(1-brake)`; G around [0,21,11] by the same angle. Hide deployed branches at zero. |
| Hook, B/J | Preserve the source root-edge points; close distal points upward around fitted mean [0,-55.5,-6], lateral axis, by `-1.20*(1-hook)` radians. Hide at zero. E/G retain their source-disabled hook capability; no source hook geometry was located. |
| Main gear | Separate each side and preserve its own upper edge. Forward-direction axes pass through J [+/-29,-14.5,-8], E [22,-3,-6]/[-21,-3,-6], and G [+/-22,-8,-5]. Inward travel is +/-`1.45*(1-gear)` radians. Preserve textured wheel/leg panels as source units, without invented wheel steering groups. |
| Nose gear | Fit lateral pivots J [0,65,-8], E [0,53.5,-7], G [0,48.5,-6]. Distal points fold aft by `-pi/2*(1-gear)`, with source upper-edge vertices fixed. J wheel skins follow the same transform. |
| J doors | Inboard door pivots [+/-13,-7,-8], forward axes, opposite pi/2 closing. Nose forward door [0,68,-8], lateral axis, +pi/2; side door [2,52.5,-8], forward axis, +pi/2. Preserve source attachment edges. No added timing sequence is claimed. |

Maintain UVs, colors and materials, and recompute constrained-skin normals.
Acceptance uses exact zero/source and full-deployment endpoints, signed pitch
and roll, fixed roots, same-surface twin coherence, 21 intermediate gear samples,
and per-aircraft contact sheets. Ordinary clearance between distinct controls
is separate from a broken hinge. The audit records geometry acceptance only;
texture/GPU and original-runtime comparison are not implied.

Whole-panel stabilators, 2026-11-09 (slice TR-10). The Pitch row above pinned
both root chord points of each F-4 stabilator, so every panel folded along its
root when the outboard end turned (rule 10's fold check: two moved and two
pinned vertices per face; a geometry check changed an inter-vertex distance by
1.08 to 1.45 source units on pitch). Each whole panel, both windings, now turns
rigidly about the lateral spindle through its root chord midpoint, tilted by
that panel's own anhedral (`0.48` J, `0.46` E, `0.45` G) so the spindle lies in
the surface. The stabilators are pitch only, so no aileron term is added, unlike
the whole-panel roll fits. No root corner is pinned, so the root chord midpoint
is the invariant and the small root gap to the fuselage is accepted.

## AC-130 mounts

The three barrel groups rotate about the shared fitted source pivots in
`combat::gunship`. Rodrigues rotation aligns each original tip-to-pivot axis
with the actual combat-owned heading and elevation, using the same barrel
length as projectile emission. A synthetic numerical test compares rendered
tips and emitted muzzle positions for all three mounts at multiple angles.
Membership and mount angles are carried by local snapshots, multiplayer and
mission recordings; old recordings without those poses retain static geometry.
The [gunship contract](ac130-linked-guns.md) owns firing arcs and rates.

## Cockpits

Each aircraft uses its reviewed source HUD and cockpit choice. Shared F4, AV8
and SU33 art uses the existing glass mask for that family. New A7, F104, F16,
Y141 and M17 glass polygons are fitted from visual inspection of their imported
1280 by 490 cockpit art. The AC130 cockpit has an open windshield over a low
panel; its transparent area receives the HUD. Opaque art still covers symbols.
These aperture shapes are presentation fits, not recovered retail draw limits.
The original overlays remain imported. Live rear-camera masks are enabled
only where the family already has reviewed fill seeds, otherwise the artwork
remains static.

## Validation

Synthetic transform tests cover rotor pivots, nacelle endpoints and neutral
engine behavior. Per-aircraft load validation checks the measured shape layout
and every implemented branch count. Device captures and source-art inspection
must be recorded separately from flight and multiplayer validation. No claim
of retail animation timing or complete moving-surface parity is made.


## F-15C control and device fit

Implementation fit, agent decision, 2026-10-05. F15.SH source skins and named
flap endpoints are retained. No source animation law for pitch, roll or gear
retraction was recovered. Source coordinates use one-third foot per unit.

| Control | Fitted contract |
| --- | --- |
| Yaw | Split upper fin skins at `y=-57+(z-5)*5/38`. Rear regions rotate `0.35*rudder` radians around their diagonal seam; lower fins stay fixed. |
| Pitch | Split the two tail skins at their existing diagonal rear seams. Rotate rear regions by `-0.30*elevator` radians around rightward axes. Both trailing controls rise for positive input. |
| Roll | Split the outer trailing wing skins at abs(X)=42 and 56. Only the central strip moves through `-0.20*aileron` radians about its outward leading axis. Pin each thick leading-skin edge; retain original inner and tip strips. Positive input raises right and lowers left. |
| Flaps | Interpolate exact matched source neutral/down vertices. Upper/lower leading edges stay fixed; original end closures appear only above zero deployment. No automatic flap/roll coupling. |
| Brake | Preserve full-open source geometry and forward edge at Y=28,Z=11. Close about the lateral axis by `atan(19/27)*(1-brake)` radians; hide at zero. |
| Main gear | Keep upper attachments at Z=-11. Split rigid lower wheel sheets at Z=-18. While closing, turn the lower assembly aft through pi/2 about [+/-13,3,-18] and translate Y by -9 and Z by +12 times closing fraction. The upper connector uses a linear height weight. Doors retain their source hinges; connecting braces follow the adjoining pieces. |
| Nose gear | Fold complete wheel/strut panels aft through pi/2 around [0,64,-8], the forward painted brace attachment. Rotate the separate solid door around its own source edge at Y=52,Z=-8. Do not pin transparent rectangle corners as separate mechanical roots. All source panel dimensions remain rigid. |
| Gear visibility | Full deployment reproduces source geometry; zero deployment hides the added branch. Just before hiding, main wheel sheets fit abs(X)=9..15,Y=-15..-6,Z=-11..-1. Complete nose and door panels fit abs(X)<=2,Y=39..64,Z=-8..6. These are fitted stow envelopes, not recovered gear bays. |

Acceptance checks signed controls, fixed source attachment points, exact neutral
and deployed endpoints, coherent skins, rigid wheels and new polygon crossings.
Gear needs intermediate poses and a near-zero pose before hiding. Stowed F-15
nose panel vertices were checked against neutral body cross sections. These
checks establish bounded geometry, not original mechanical timing or GPU
texture appearance.

Update (B5-3, 2026-11-10, opinionated, John's decision round 2, item E3): the
Nose gear row above is superseded. The real F-15's nosewheel retracts forward
(aircraftinformation.info, McDonnell F-15 Eagle, airframe and flight control
systems, accessed 2026-11-10). All six nose plates, the door included, now fold
forward through pi/2 as one rigid piece about the lateral line Y=48, Z=-8 (the
smallest Y of the assembly, level with its top edge); no vertex is fixed, gear 1
is the source pose and still grounded at its lowest point (z -27), and the stow
envelope is abs(X)<=2, Y=48..67, Z=-8..8 (it was Y=39..64, Z=-8..6). The probe
no longer holds the old brace-root anchors and instead checks that the lowest
vertices never swing aft, nothing goes behind Y=48, the pose at 1 is the source
and the stow fits the envelope. The main gear and doors are unchanged. Agent
decision on the fold line (the real hinge is not recovered).


## MiG-17F control and device fit

Agent-authored fit, 2026-10-05, using exact MIG17F.PT/M17.SH. Source skins,
materials and deployed device geometry are retained. Surface roles, continuous
angles and gear mechanisms are fitted, not recovered original laws.

| Control | Fitted contract |
| --- | --- |
| Yaw | Keep each thick rudder skin's distinct forward/root vertices fixed. Rotate common trailing/cap points together by `0.35*rudder` about [0,-41,4] to [0,-57,23]. Forward fin and underside regions stay static. |
| Pitch | Pin tail roots [0,-43,15] and [0,-55,15]. Rotate distal vertices `-0.30*elevator` about the rightward axis through [0,-49,15]. |
| Roll | Keep each thick outer trailing skin's forward edges fixed. Move shared trailing points through `-0.20*aileron` about outward axes, left [-28,-12.5,-1] to [-42,-23,-2.5], right [28,-13,-1] to [42,-23,-2.5]. Positive input raises right and lowers left. Tip and flap controls stay separate. |
| Flaps | Preserve neutral front seams. Interpolate trailing vertices [+/-13,-7,-1] to [+/-13,-7,-4] and [+/-28,-21,-1] to [+/-28,-20,-5]. The additive source down branch moves front coordinates by 1..2 units; this fit deliberately keeps the neutral attachments instead of matching those moved front coordinates. |
| Brakes | Keep cavities fixed. Close panels about their own diagonal source root edges by opposite `atan(6.5/6)*(1-brake)` angles, right negative, left positive. Brace roots remain fixed and distal points follow the panel. Full-open geometry is exact; hide at zero. |
| Main gear | Rotate complete wheel/strut panels inward by pi/2 about forward axes through [+/-20,3.5,-2]. Stowed panels fit abs(X)=9..20,Y=0..7,Z=-2. Preserve dimensions and original upper edges. |
| Main doors | Inner pairs pivot through [+/-7,6,-2], closing outward by pi/2; outer pairs pivot through [+/-21,5,-2], closing inward by pi/2. Well faces stay static while the branch is active. |
| Nose doors | Use each source upper edge [+/-2,32,-6] to [+/-2,40,-5]. Close inward through 0.70 radians, stopping short of crossing the center. Residual stow clearance and disappearance at zero are fitted. |
| Nose gear | Rotate the complete wheel/strut rigidly aft by `-100 degrees*(1-gear)` about [0,34.2973,-6], lateral axis. This is the front endpoint of the painted attachment band. A collinear UV marker makes it directly testable without changing the source outline. Transparent rectangle corners move with the assembly. |
| Exhaust | Scale the reviewed source flame branch from its own forward root with live exhaust; hide at zero. |

At full stow, all 621 sampled opaque nose texel centers fit inspected neutral
forebody slices, with Y=27.452..34.560 and Z=-6.726..0.028. The wider rectangle
inspection bounds Y=26..36,Z=-8..1 include transparent margins and do not claim
solid-volume coverage. Require fixed painted root, rigid complete panels,
neutral/deployed endpoints, coherent skins, signed controls and no new polygon
crossings throughout the sampled poses. A prior weighted connector was rejected
because it collapsed or crossed during retraction. Mechanical timing and
texture/GPU comparison remain unvalidated.

Whole-panel stabilators with differential roll, 2026-11-09 (slice TR-6, John's
request). The 2026-10-05 Pitch line above is superseded. That rig rotated only
the vertices forward of a swept span axis and held the root edge, so part of each
five-corner stabilator stayed while the rest turned; rule 10's fold check finds
one moved, two seam and two pinned vertices on every tail face. The whole flat
panel per side, both windings (`55df`/`560c` left, `51a4`/`51d1` right), now
turns rigidly about a lateral spindle through its root chord midpoint
(`[-22,-53.5,-1]` left, `[21,-53.5,-1]` right, root chord `Y=-39..-68` at
`X=±22/21`) and takes a fitted `0.10*aileron` differential roll (agent decision
under John's 2026-11-08 request). A positive aileron raises the right trailing
edge and lowers the left, the aileron sense; the pitch term `-0.30*elevator` and
the roll term are summed and clamped to 0.40 rad. The panel lies at a constant
`Z=-1`, so it has no anhedral and the spindle stays lateral. No root corner is
pinned, so the root chord midpoint is the invariant and a small root gap to the
fuselage is accepted. See the
[control-surface source notes](../formats/aircraft-control-surfaces.md).


## F-16C and F-104N control fits

Agent-authored continuous motion, 2026-10-05. Each exact aircraft retains its
own neutral skins, deployed branches and asymmetries from the
[source review](../formats/aircraft-control-surfaces.md#f-16c-and-f-104n-source-additions).
Coordinates use one-third foot per unit.

| Component | F-16C | F-104N |
| --- | --- | --- |
| Rudder | Neutral skins around the diagonal source hinge, `0.35*rudder` radians | Same angle about its own source hinge |
| Pitch | The all-moving stabilators `5606/564b` and `52cd/52e6` turn as one whole five-corner panel per side about a lateral pivot spindle (tilted by the anhedral) through the root chord midpoint [+/-10,-45.5,1]; `-0.30*elevator` raises both trailing edges, plus a fitted `0.10*aileron` differential (right trailing edge up, left down), total clamped to 0.40 rad | Pin the centerline root chord; rotate distal high-tail vertices by the same angle around [0,-61,21] |
| Flaps | Morph all eight original skins to exact source down poses | Morph exact source down poses; retain the original left-only closure |
| Fitted flaperons | After flap morph, rotate shared trailing points `-0.20*aileron` around outward axes [+/-26,-3,0] through [+/-14,-12,1]; pin forward edges | Same angle, outward axes [+/-21,0,-2] through [+/-9,-15,-1.5]; pin forward edges |
| Brakes | Original eight closed faces at zero, eight open faces at one; interpolate the source footprint. Retain the source's one-unit root quantization | Keep Y=24 roots fixed; close distal open skins about [0,24,7] through `atan(2/3)` radians; hide at zero |
| Hook | Source capability/branch not present; none added | Pin both source near-edge points; close distal blade upward by `-1.05*(1-hook)` around [0,-33.5,-6], lateral axis |
| Exhaust geometry | Source flame scales from Y=-59 with live exhaust | Source flame scales from Y=-61 |

Flaperon mixing is an explicit fit. Full flap with zero roll remains the source
down endpoint. Check all 25 combinations of five flap and five roll positions;
require coherent shared skins, fixed forward edges and signed differential
movement. Flame geometry does not grant an afterburner capability.

The F-16A (`F16.PT`) names the same `F16.SH` and the same six state words, so it
uses this whole fit unchanged. Its record differs from `F16C.PT` only in the
identity names, two OBJECT flag bits, the year, `viewOffset.z` and its station
rows, and none of those drives a rig transform. The F-16A probe therefore
produces byte-identical control, gear, brake, exhaust and flap/roll geometry to
the F-16C (agent verification, 2026-11-08); `flight-animation-f16a` requires the
same reviewed scope and 25-pose sweep under the `F16.PT` selection key.

Whole-panel stabilators and differential roll, 2026-11-08 (slice F16A-9, John's
request). Before this the F-16 rig pinned the two root corners of each
stabilator and turned only the distal vertices about a lateral axis, so the
panel folded along a diagonal and moved on pitch alone. Now the whole
five-corner panel, both windings, turns rigidly about a lateral pivot spindle through the
root chord midpoint. No root corner is pinned, so a small root gap to the
fuselage is accepted and recorded, as on the MiG-25 and MiG-31. The stabilator
also takes a fitted differential roll, 0.10 rad (agent decision under John's
2026-11-08 request), which raises the right trailing edge and lowers the left
for a positive aileron, the flaperon sense; the pitch and roll terms are summed
and clamped to 0.40 rad. The probe's Elevator anchor is now the root chord
midpoint, and the stabilators join the Aileron direction witnesses, opposite per
side. The F-16C and F-16A share this unchanged.

Whole-panel high tail, 2026-11-09 (slice TR-10). The F-104 Pitch cell above
pinned the centerline root chord, so each stabilator half folded along X=0 when
the outboard end turned (rule 10's fold check: two moved and two pinned vertices
per face; a geometry check changed an inter-vertex distance by 0.09 source units
on pitch). Both halves now turn rigidly about the lateral spindle through the
root chord midpoint `[0,-61,21]`, keeping the same `-0.30*elevator` law and sign.
The high tail lies at a constant Z=21, so it has no anhedral to tilt the spindle
by, and no center chord is pinned. It is a stabilator, so no aileron term is
added.

F-16 main wheels split at Z=-14. Rigid lower pieces rise 10 units during the
first half of closing and another 8 during the second half; then X shifts +2.5
on the left and -2.7 on the right. Upper roots stay fixed. Main stow bounds are
left X=-9.5..-1.5, right X=1.3..10.3, Y=-9..0,Z=-3..4. The nose base track
rises 8 units in each half and moves aft 10 units in the second half. Its painted
brace's distal one-unit pin edge rotates as a rigid edge through -pi/2 in the
first 0.30 closing fraction, around [0,32,-13.5]. The actual distal Z=-14 pin
sets the wheel-cut translation, adding Y=-0.5*sin(angle), Z=0.5*(1-cos(angle)).
The upper brace pins remain fixed. Nose stow bounds are X=-2..2,Y=19.5..25.5,
Z=-4.5..2.5. Doors wait until halfway closed, then rotate left main -3*pi/4,
right main pi-atan(4/5), and nose pi/2 around their source upper edges.

F-104 main wheel skins rotate around their own centers, right [13,-21,-10],
left [-13,-21.5,-10]. They rise 2 units in the first half of closing and 6 in
the second half. During the second half they move inward 1.5 units and turn
pi/2 around forward axes, with opposite signs. Right stow bounds are
X=8.5..14.5,Y=-24..-18,Z=-2; left X=-14.5..-8.5,Y=-24..-19,Z=-2. Connecting
skins keep source upper roots and axle/brace junctions attached. Their inner
source corner at abs(X)=3,Z=-13 stays at or below Z=-5.25, leaving 0.25 unit
clearance below its root chord and preventing a crossing. Nose sheets split at
Z=-9, rise 4 units in each half and move aft 7 in the second half. Upper roots
stay fixed; nose stow bounds are X=-2..2,Y=28..33,Z=-5..-1.

These gear paths and interior clearances are fitted. Require rigid wheels,
exact deployment, near-stow inspection, intact roots and no introduced polygon
crossings. A moving, finite panel alone does not pass.

## A310 control and gear fit

Agent-authored continuous motion, 2026-10-05, over A310.SH at two-thirds foot per
unit. Keep the neutral rudder and rotate it `0.35*rudder` about its diagonal
source edge. Split a trailing elevator strip at
`Y+112+0.5*(abs(X)-7)=0`, Z=11, and rotate it `-0.30*elevator`, retaining the
cut and tail-root endpoints. Outer trailing roll triangles are independent of
flaps: keep their thick forward edges fixed and move the shared trailing point
through `-0.20*aileron` around the mean outward hinge. Morph flaps to their own
exact source down poses.

Main rigid wheel regions begin below Z=-12. They move 16 units aft before
rising 19 units. Source roots at Z>=-9 stay fixed; the connecting region deforms
between those roots and the rigid cut. The painted upper strut becomes an
attached diagonal under this approximation. Main wheels stow at abs(X)<=11,
Y=-45..-33,Z=-2..7. The entire nose wheel/shaft/brace folds rigidly aft through
186 degrees around its front-view source attachment line at Y=63,Z=-8. Its
transparent side-quad margins move with it, rather than acting as extra hinges.

The complete rigid nose fits abs(X)<=2,Y=59..71,Z=-10..6 and stays above the
source belly `Z=-10+0.25*(Y-59)`. Both upper and lower body-section containment
were checked separately. Hide added gear at zero. All travel, sequencing and
control-role assignments remain fitted; unlocated device articulation and
original mechanical timing remain unknown.


## Mi-24 gear fit

Agent-authored retraction, 2026-10-05. HIND.SH supplies three opposite pairs
of complete wheel/strut texture panels. Rotate each main assembly rigidly
outward and up by 160 degrees during closing, around its source upper edge at
X=+/-7,Z=-17, parallel to Y. The nose assembly folds rigidly aft by 90 degrees
around its forward upper source corner [0,43,-17], parallel to X. Hide added
gear at zero. These folds preserve the source deployed endpoint and panel
sizes; actual mechanical axes and timing remain unknown.

Complete stowed main panels fit abs(X)=6.7..7.1,Y=-23..-13,Z=-17..-3. The
nose fits X=0,Y=30..43,Z=-17..-9. All 24 original panel corners fit sampled
neutral-body cross sections at stow. Check independent source roots, wheel
rigidity, side separation and a near-zero pose before hiding. Rotor cyclic
motion remains in the [rotor contract](rotor-presentation.md).


## C-130 and AC-130 control fits

Agent-authored partitions and motion, 2026-10-05. Both exact source shapes only
name a gear branch; the control assignments below are fitted. Preserve each
shape's own asymmetries, original artwork, nacelle corridors and common
propeller overlay. AC-130 barrel aiming remains a separate shared overlay.
Coordinates use two-thirds foot per unit.

| Component | C-130 | AC-130 |
| --- | --- | --- |
| Rudder | Split aft fin at the diagonal through [0,-67,11] and [0,-61,52]; rotate rear strip `0.35*rudder` | Split aft fin behind Y=-80; rotate rear strip `0.35*rudder` about its fixed vertical cut |
| Pitch | Tail cut `Y+64+0.1*(abs(X)-8)=0`, axis Z=9, angle `-0.30*elevator`; preserve aft root points | Tail cut `Y+78+0.05*(abs(X)-10)=0`, axis Z=4.5, same angle; preserve roots [+/-4,-90,5] and quantized hinge points |
| Wing hinge | `Y=-8+(abs(X)-28)*9/70` | `Y=-16+(abs(X)-26)*10/71`, Z=6 |
| Flaps | Independent trailing strips at abs(X)=14..21 and 33..46, down 0.45 radians | Independent strips at abs(X)=13..20 and 34..45, down 0.45 radians |
| Roll | Separate strips at abs(X)=60..92, opposed 0.20-radian travel | Separate strips at abs(X)=62..90, opposed 0.20-radian travel |

C-130 gear artwork contains three complete wheel/strut assemblies. Rotate the
main panels rigidly outward through 150 degrees about their own upper edges;
rotate the nose aft through 90 degrees about [0,49,-13]. Preserve roots and
hide at zero. One unchanged right upper image-margin corner lies 0.1042 unit
outside the source body hull; its original pixel is transparent index 255.
Do not distort the painted assembly to force that margin into the hull.

AC-130 mains are two-wheel/fairing cards, and the nose has isolated wheel cards
without separate strut meshes or reviewed body attachment vertices. Recess
complete cards rigidly: left displacement [2,0,10], right [-3,0,10], nose
[0,0,8], each multiplied by closing fraction. Mains stow at X=+/-9,
Y=-9..8,Z=-10..-4; nose at X=-2/+1,Y=40..44,Z=-12..-8. Hide at zero. This
is fitted recession into the source body, not a claim of pinned mechanical
hinges. Do not fabricate a strut or use image margins as joints.

AC-130 hook command capability remains enabled by its PT data. Whole decoded
shape review has not located supported visual hook geometry. That mapping is
explicitly unknown, not absent or complete. Next research is review of bounded
unselected drawing records and the exact PT hook consumer. These fits do not
alter gun selection, tracking, firing, AI, or flight-force behavior.


## A-10 control and exposed-gear fit

Agent-authored fit, 2026-10-05. Keep exact A10.PT/A10.SH identities. The
separate aft tail skins rotate `-0.30*elevator` about their source span seams at
Y=-66,Z=1. Inner trailing roll skins retain their distinct Y=-6 forward edges;
shared trailing points follow `-0.20*aileron` around outward mean seams, right
[24,-6,-3.5] to [47,-6,-1.5], left [-25,-6,-3.5] to [-48,-6,-1.5]. Outer
flaps remain independent and morph to their exact source down endpoints,
including both original end closures. A neutral thick closure is a boundary
wedge, not necessarily a collapsed triangle.

Split all solid and cutout fin skins at Y=-63. Keep forward pieces fixed and
move aft points in X by `tan(0.35*rudder)*(-63-Y)`, retaining Y/Z. This fitted
shear preserves registration of thick skins and original cutout art; it is not
a recovered rigid rudder mechanism.

Complete crossed wheel/strut images fold forward around painted roots, mains
[-23,-1,-8] and [21,-1,-8] through 90 degrees, nose [0,38,-4] through 100
degrees. Collinear UV markers expose those roots without changing the outline.
**Retain original main wheel cutouts at zero gear**, an agent choice because
the tested rigid footprint does not fit completely inside the source fairings.
Do not shrink tires or hide remaining painted pixels. The fitted exposed stow
has at most 2.76 source units, 0.92 ft, of painted lower exposure; this is not
claimed as recovered retail behavior. Main bounds are Y=-1..13,Z=-12..-4,
left X=-26..-20, right X=19..24. The rigid nose hides after stowing; all 1,794
opaque source samples must fit inspected neutral-body sections at near-zero.

Independent main doors keep their source upper edges at Y=-5,Z=-9 and close
through pi-atan(5). The nose front panel uses Y=35,Z=-4 and pi-atan(11).
The nose side door uses X=3,Z=-4 and pi/2 about Y. Nose and doors hide at zero.
Visual brake articulation remains unknown. No hook or afterburner is added.

## AV-8B control, nozzle and gear fit

Agent-authored continuous motion, 2026-10-05. Source facts and the complete
central-gear ground-contact correction are in the
[Harrier evidence](../formats/aircraft-control-surfaces.md#harrier-central-landing-gear-evidence).
Tail roots stay fixed while distal skins rotate `-0.30*elevator`. Split the
fin at `Y=-73-0.20*(Z-5)` and rotate the trailing region `0.35*rudder` about
[0,-73,5], direction [0,-4,20]. Flaps morph to exact source down endpoints,
independently of outer roll. Outer roll uses its own diagonal source hinges,
left [-27,-33,0] to [-49,-30,-3], right [28,-33,1] to [49,-30,-3], through
`-0.20*aileron` on outward axes. Preserve inner outrigger strips.

Rotate each original nozzle card about its own center: rear [+/-8,-14.5,-3.5],
front [+/-11,3,-2.5], about X by the simulated nozzle angle: 0 aft, 90
vertical, 100 at the braking stop (the PT's `vtLimitDown`, VTOL overhaul
slice P4, 2026-10-08). The drawn angle is the flight model's actual nozzle
angle in degrees. There is no yaw term: neither jet vectors sideways. All
four centers and card sizes remain fixed, including shared vertices of the
split left rear card. This expresses the force direction without adding a
new nozzle mesh. Check 0, 25, 50, 75, 90 and 100 degrees, each with the old
vector yaw at 0 and at full travel (it must not move the cards).

Own all sixteen gear pieces, including the eight always-present central pieces.
Outrigger wheels rise 14 units and move inward 3 units in the second half of
closing; their upper legs keep source roots fixed. Central main wheel cards
rise 14 and move aft 4 in the second half, while the brace's lower edge follows
as one rigid two-unit edge. Nose cards split at Z=-13 above the painted tire;
rigid lower pieces rise 15 and move aft 8 in the second half, with original
upper roots fixed. Hide all sixteen at zero; deployment reproduces the complete
source geometry. The corresponding contact fit is 7 ft, including the central
nose wheel. Source mechanical timing and unlocated brake presentation remain
unknown; no compatibility adapter or flight-force law changes here.


## E-3 control and gear fit

Agent-authored motion, 2026-10-05, using exact E3.PT/AWACS.SH. Keep neutral
rudder skins and rotate them `0.35*rudder` around their diagonal source edge.
Pitch uses a trailing tail cut `Y+107+0.30*(abs(X)-7)=0`, at Z=9, with
`-0.30*elevator` around rightward axes and fixed actual roots. Preserve original
left/right asymmetries.

Morph flap skins to exact source down endpoints, then move shared trailing
vertices through `-0.20*aileron` around the outward mean hinge axes. Keep both
thick leading-skin edges fixed. Original closures follow the same endpoint
correspondence and appear when either flap or roll is nonzero. This differential
flaperon assignment is fitted; test all 25 flap/roll combinations.

Fold complete crossed gear assemblies rigidly around fitted pivots: right
[4.525,-26,-3.65] and left [-4.22,-26,-3.94], forward axes with outward
half-turns; nose [0,72,-7], lateral axis with an aft half-turn. The main pivots
are fitted near the upper strut region, not recovered shafts or source vertices.
Do not independently pin transparent rectangle margins. Hide gear at zero.

Full stow boxes are right X=0.05..6.05,Y=-34..-18,Z=-6.3..10.7; left
X=-6.44..-0.44,Y=-34..-18,Z=-5.88..10.12; nose X=-2..2,Y=67..75,Z=-7..5.
Source-body section tests include complete cards and their interior grids.
The closest raw card margins are transparent; report their conservative gap
separately from the indexed-art wheel/strut clearance. The source afterburner
alias adds no flame, so it is not connected to exhaust demand. The rotodome
turns at a fitted 6 rpm while an engine is lit (John, 2026-10-12; rig in
[airborne radar domes](../formats/objects-and-shapes.md#airborne-radar-domes-fitted-2026-10-12)).
Original radome timing remains unknown: retail has no routine for it.

## Yak-141 controls and nozzle

Agent fits, 2026-10-05. Preserve the asymmetric source tail roots. Distal tail
points use -0.30 radians times elevator around the lateral mid-root line.
Twin rudders use rear cuts `Y=-74-(5/21)*(Z-6)` and rotate 0.35 radians times
rudder around each actual diagonal cut. Outer roll strips begin at X=-29/+30,
with outward axes [-25,-6,0]/[25,-6,0] at Y=-28.5,Z=3; rotate -0.20 radians
times aileron while retaining the cut. Inboard flaps morph to their own exact
down endpoints independently of roll.

Whole-panel stabilators, 2026-11-09 (slice TR-7). The 2026-10-05 fit held each
tail face's root edge while the outboard end turned, which folded all five tail
faces (rule 10's fold check). Each whole panel now turns rigidly about the
lateral spindle through its root chord midpoint (`[14,-69.5,-1]` right,
`[-12.5,-69.5,-1]` left) by the same -0.30 radians times elevator. The panels
lie at Z=-1, so they have no anhedral and the spindle stays lateral. These tails
are pitch-only: no available source states that the real Yak-141 deflects them
differentially for roll, so no aileron term is added.

The nozzle's front ring at Y=-47 remains fixed. Its eight-point outlet moves
rigidly around [0.5,-47,-3], pitching around X by the simulated nozzle angle
in degrees: 0 aft, 90 vertical, 100 at the braking stop (VTOL overhaul slice
P4, 2026-10-08). There is no yaw term: the Yak-141 does not vector sideways.
Original shell faces connect that moving outlet to the fixed ring. This is a
flexible-neck fit, not recovered mechanics. No lift-fan or door art is invented:
the reviewed shape has no separate lift-engine intake or exhaust door faces.

Keep painted wheel circles rigid. Split right main, left main and nose cards
at Z=-13,-12,-14 respectively. The main lower pieces lift 16 units, moving
inward 2 units during the second half of retraction; nose lower pieces lift
15 units and move aft 6 units during that half. Upper attachment edges remain
fixed while their lower boundaries follow the wheels. The always-present nose
cards retract too. Hide all gear only at zero; deployment preserves source
geometry. These deformable upper connectors and stow paths are authored fits.

## V-22 controls and gear

Agent fits, 2026-10-05. Pitch moves tail strips aft of Y=-123 by -0.30 radians
times elevator. Rudders use `Y=-128-(4/29)*(Z-1)` and rotate 0.35 radians times
rudder around their own diagonal cuts. Fixed fins and all cut points remain
unchanged. Flaperons first morph to their own source flap endpoints, then move
only their joined trailing vertices by -0.20 radians times aileron around
outward mean axes [±75,9,0], rooted at [-20,-4,10.5]/[19,-4,10.5]. Keep both
thick forward edges fixed. Original wingtip closures follow the same trailing
point; do not overlap them with duplicate source down-cap triangles.

All twelve shaft/wheel cards stay rigid. Mains close through opposite half-turns
around source Y at their painted shaft centers [±23,-4,-29]. Nose gear closes
aft 90 degrees around [0,82,-28]. Fully deployed positions are exact; gear zero
hides all twelve cards. Nacelles and selected propeller cards retain the
[shared rotor rules](rotor-presentation.md), including conversion around
[±102,0,12] and propeller hubs [±102,51,16]. Blade feathering remains unknown.

## Il-76 controls and gear

Agent fits, 2026-10-05. Rudder rotates 0.35 radians times yaw around the source
trailing-fin edge. Pitch moves aft of `Y=-113-0.30*(abs(X)-2)` through -0.30
radians times elevator around rightward axes at Z=58, retaining actual roots.
Separate outer trailing triangles carry -0.20 radians times aileron, with both
thick forward edges and wingtip fixed. Inner flaps and their caps morph to
exact source endpoints independently of roll; their source control clearance
must not be mistaken for a torn shared skin.

All five crossed strut/wheel assemblies stay rigid. Each main closes outward
180 degrees about the forward axis at X=±7.5,Z=-17, retaining fore/aft spacing.
Nose gear folds aft 180 degrees around [0,45,-15]. Hide only at zero deployment.
These are authored attachment and stow fits, not measured original mechanisms.

## E-2 controls, hook and gear

Agent fits, 2026-10-05. Four rudder strips aft of Y=-42 turn 0.35 radians times
yaw, retaining each canted cut edge. Pitch strips aft of
`Y=-40-0.05*abs(X)` move -0.30 radians times elevator only in span corridors
abs(X)=2..9 and 13..19, leaving body and fin attachments fixed. Flaperons morph
to asymmetric source endpoints and add -0.20 radians times aileron around
own outward mean hinges. Source closures appear when either demand is nonzero.
Do not thicken the source-degenerate left cap to resemble the right.

Main leg/wheel assemblies fold forward 115 degrees around left [-16,0,-7]
and right [16,0,-6], preserving their one-unit leg/wheel lateral offset.
Nose gear folds aft 90 degrees around [0,30,-7]. Hook folds aft 90 degrees
around [0,-13,-8], lifting into its stowed envelope. Gear and hook disappear
only at zero. Retain the shared phase-selected propeller overlay.

## Boeing 747 controls and gear

Agent fits, 2026-10-05. Rudder rotates 0.35 radians times yaw around its source
edge [0,-155,15] to [0,-186,58]; the adjacent upper fin remains fixed. Pitch
strips lie aft of `Y=-166-0.5*(abs(X)-8)`, moving -0.30 radians times elevator
about rising rightward axes [1,-side*0.5,side*4/43] through [side*8,-166,12].
Retain actual body roots and cut edges. Independent roll strips occupy
abs(X)=118..145 aft of `Y=-57-(abs(X)-113)*23/41`. Their outward mean axes
[side*41,-23,4.5] pass through [side*113,-57,4.5]; travel is -0.20 radians
times aileron. Engine attachment corridors and wingtips remain fixed.

Flaps preserve their exact neutral and down surfaces, including triangle
interiors. The right lower panel needs a four-triangle common subdivision to
preserve both different source diagonals. Interpolate its center and corners.
Use original neutral material at zero and original down material for positive
flap, avoiding an interpolation across unrelated atlas regions. This material
switch and continuous geometry are fitted timing choices.

All 36 gear faces form five rigid assemblies. Main bogies close outward
180 degrees around forward axes at X=±6.5,Z=-12.5, retaining fore/aft spacing.
Nose gear closes aft 165 degrees around [0,100.5,-16], on its painted upper
shaft. All source deployment positions remain exact; hide only at zero.
Complete deployed gear retains the existing 20-foot ground clearance.

## MiG-25 control fit

Agent-authored whole-panel motion, 2026-11-07, over `MIG25.SH` at one-third
foot per unit. The shape names only its five state words and no signed pitch,
roll, yaw or flap branch, so every control role is a fitted geometric assignment
over exact reviewed source panels. The source groups are recorded in
[control-surface geometry](../formats/aircraft-control-surfaces.md#mig-25-source-additions).
Each moving surface is one group: upper and lower skins and both triangles of
any diagonal split stay together, and the panel turns about one hinge line.

| Control | Source panel and fitted motion |
| --- | --- |
| Pitch | The all-moving stabilators `3daa/3e4a` and `434c/43a2` turn as one flat plate per side about a lateral spindle through the root chord midpoint `[±18,-57,-1]`. The plate lies at a constant Z, so it has no anhedral to tilt the spindle by. `-0.30*elevator` raises both trailing edges, plus a fitted `0.10*aileron` differential (right trailing edge up, left down), total clamped to 0.40 rad. |
| Yaw | The rear fin panels `320f/3237` and `2c1f/2cb2` turn `0.35*rudder` radians about the source split line from `[±16,-40,7]` to `[±23,-63,38]`. A positive rudder swings both trailing edges right. The forward fin panels stay fixed. |
| Flaps | The inboard trailing panels `5020/5047` and `5127/514e` turn `0.40*flaps` radians about their source upper hinge edge, from `[18,-25,8]` to `[39,-29,5]` (left mirrored), lowering the trailing edge. These are the two faces the source words `0x7618` and `0x761e` remove. |
| Roll | The outboard trailing panels `3c96/3ea3/3cb9/3ce2` and `41d1/43fb/421d/42b1` turn `-0.20*aileron` radians about their source hinge edge, from `[39,-29,5]` to `[70,-22,2]` (left mirrored). A positive aileron raises the right trailing edge and lowers the left. The forward triangle and aft quad of each skin share the group, so the diagonal seam never moves alone. |
| Gear | The twelve `0x760c` cards form three rigid assemblies: right main `4d69/4d88/4da7/4dc6`, left main `4e2a/4e49/4e68/4e87`, nose `4eeb/4f0a/4f29/4f48`. Each main assembly turns as one body about the aft-top lateral hinge `[0,-19,-10]` by `+90°*(1-gear)`, and the nose about `[0,45,-9]`; the wheel cards never bend, the painted hinge root corners stay fixed, and near-stow tucks the group to the belly plane `Z=-10`. The nose also steers `-nosewheel_angle()` about its vertical strut axis `[0,50,-9]`. |
| Brake | The dorsal panel `5367/5386` hinges on the spine front edge `[0,3,9]`; the source-raised pose is the open endpoint and `0.72*(1-brake)` radians lays it flat along the spine. Hidden at zero. |
| Exhaust | The afterburner flame, two crossed double-sided plates per engine `51dc/5203/522a/5251` and `5278/529f/52c6/52ed`, scales aft from the `Y=-70` nozzle exit by the exhaust fraction, tracing the source plume at the open endpoint. Hidden at zero. |

The stabilator is all-moving, so no single root corner stays put: the invariant
is its root chord midpoint, and the small gap to the tail boom at the root is a
reviewed moving/fixed boundary. Every other hinge line is the exact source edge
the fixed panel shares, so those corners do not move. The five state words are
the shared base order flame, brake, gear, flap, flap: `0x7600` the plume,
`0x7606` the airbrake, `0x760c` the gear, and `0x7618`/`0x761e` the left and
right flap pairs M25-3 turns. There is no hook word because the PLANE flag 0x02
is clear. M25-3 fitted the four control surfaces (John accepted the probe sheets
on 2026-11-07); M25-4 added the gear, brake and burner mapping, also 2026-11-07.
The gear retraction and steering, the brake closing angle and the plume scaling
are fitted presentation over exact source panels; the word roles are decoded.

Acceptance: the probe reports `reviewed-controls-and-attachments` with
`anchor_missing=false`, `anchor_gap_ft=0`, `skin_gap_ft=0` and no direction
failures for pitch, roll, yaw, flaps, gear, brake and exhaust, plus the 25
flap/roll combinations and the 202-step dense gear sweep with a near-stow
sample. A moving, finite panel alone does not pass; the whole-surface gate
requires all 25 combinations to keep every shared skin and diagonal triangle
joined, the gear assemblies to stay rigid and attached, and the brake and plume
to move as one panel.

John reviewed the probe sheets on 2026-11-07 and accepted both diagonal
cases: the twin rudders are each fin's whole rear source panel, hinged on the
source split from mid-root to the tip, and the ailerons are each wing's whole
outboard source section (forward triangle and aft quad), so the outer wing
tilts as one piece. Both stay whole source panels; neither animates part of a
panel.

Whole-panel stabilators with differential roll, 2026-11-08 (slice TR-1, John's
request). The all-moving stabilators now also take a fitted differential roll,
0.10 rad (agent decision under John's 2026-11-08 request), which raises the right
trailing edge and lowers the left for a positive aileron, the outboard-aileron
sense. The pitch term (`-0.30*elevator`) and the roll term are summed and
clamped to 0.40 rad. The plate lies at a constant Z, so it has no anhedral and
the spindle stays the lateral `[1,0,0]` axis through the unchanged root chord
midpoint `[±18,-57,-1]`, not a swept span axis. No root corner is pinned, so the
small root gap to the tail boom stays the reviewed moving/fixed boundary. The
probe now checks the stabilators as Aileron direction witnesses, opposite per
side, with the root chord midpoint still their anchor on pitch and roll alike.

## MiG-31 control fit

Agent-authored whole-panel motion, 2026-11-08, over `MIG31.SH` at one-third foot
per unit. The shape names a rudder branch (`0x6144`) and the two flap pairs but
no signed pitch or flap-travel branch, so pitch and roll are fitted geometric
assignments over exact reviewed source panels, while yaw and the flap pairs are
pinned by the source words. The source groups are recorded in
[control-surface geometry](../formats/aircraft-control-surfaces.md#mig-31-source-additions).
Every moving surface is one whole source panel, a flat double-sided quad, so no
surface is split on a diagonal and no half-panel can be left behind its hinge.
No strip had to stay fixed as a mapping gap.

| Control | Source panel and fitted motion |
| --- | --- |
| Pitch | The all-moving stabilators `3d69/3db1` and `39f6/3a3e` turn as one flat plate per side about a lateral spindle through the root chord midpoint `[±17,-40,-3]`. The plate lies at a constant Z=-3, so it has no anhedral to tilt the spindle by. `-0.30*elevator` raises both trailing edges, plus a fitted `0.10*aileron` differential (right trailing edge up, left down), total clamped to 0.40 rad. |
| Yaw | The rear-lower fin quads `448e/44ad` and `44eb/450a` turn `0.35*rudder` radians about the source hinge edge from `[±13,-42,8]` to `[±16,-51,31]` (left mirrored). A positive rudder swings both trailing edges in +X. These are the faces the source word `0x6144` replaces, and 0.35 radians reproduces the source deflection to within about half a source unit. The fin leading quad and tip quad stay fixed. |
| Flaps | The inboard trailing quads `41a6/41c5` and `4260/427f` turn `0.40*flaps` radians about their source hinge edge, from `[17,-5,4]` to `[45,-16,2]` (left mirrored), lowering the trailing edge. These are the pairs the source words `0x613e` (right) and `0x6138` (left) remove. |
| Roll | The outboard trailing quads `3ae3/3c64` and `3893/3925` turn `-0.20*aileron` radians about their source hinge edge, from `[45,-16,2]` to `[81,-9,-1]` (left mirrored). A positive aileron raises the right trailing edge and lowers the left. |
| Gear | The twelve `0x612c` cards are three rigid assemblies: one strut plate and its painted wheel card per main side, and the nose strut plate with its cross plate. Right main `3eda/3ef1/3f35/3f5c`, left main `3fe4/3ffb/403f/4066`, nose `40ee/4105/4149/4168`. Each main assembly turns `+90*(1-gear)` degrees about its aft-top lateral hinge `[0,7,-10]`; the nose turns about `[0,77,-10]` and steers `-nosewheel_angle()` about its vertical strut axis `[0,87.5,-10]`. The whole card stays rigid and the wheel tucks to the belly plane at stow. The source names no separate gear-door faces, so the closed belly skin is the door. |
| Brake | The two `0x6126` faces are the opposite skins of one raised dorsal quad. It turns `0.72*(1-brake)` radians about the spine hinge edge `(0,50,8)`; at `brake=1` the source raised pose is open, and at `brake=0` the panel is flat and hidden. The source geometry is the brake word; the encyclopedia's under-intake text is not used for the rig. |
| Afterburner | The twelve `0x6120` faces are six double-sided plates, three per engine (one horizontal at x=3..14 and x=-14..-3, and two vertical at x=±9 split at y=-90), trailing from the Y=-68 nozzle exit to Y=-129. They scale from that root with `exhaust`, so the tip pulls forward as the demand falls and the nozzle edge stays put; at `exhaust=0` the plume is hidden. |

The stabilator is all-moving, so no single root corner stays put: the invariant
is its root chord midpoint, and the small gap to the tail boom at the root is a
reviewed moving/fixed boundary. Every other hinge line is the exact source edge
the fixed panel shares, so those corners do not move. The six state words are the
shared base order flame, brake, gear, flap, flap, then the rudder: `0x6120` the
plume, `0x6126` the airbrake, `0x612c` the gear, `0x6138`/`0x613e` the left and
right flap pairs and `0x6144` the twin rudders. There is no hook word because the
PLANE flag 0x02 is clear. M31-3 fitted the four control surfaces; M31-4 replaced
the interim gear rise with the rigid assemblies and mapped the airbrake and
burner.

Acceptance: the probe reports `reviewed-controls-and-attachments` with
`anchor_missing=false`, `anchor_gap_ft=0`, `skin_gap_ft=0` and no direction
failures for pitch, roll, yaw and flaps, plus the 25 flap/roll combinations and
the 202-value dense gear sweep with a near-stow sample. A moving, finite panel
alone does not pass; the whole-surface gate requires all 25 combinations to keep
every panel's shared vertices joined. The gear, brake and burner each pass their
own checks: rigid assembly, fixed hinge root, near-stow belly, brake hinge and
closing direction, and the plume root and tip direction.

Whole-panel stabilators with differential roll, 2026-11-08 (slice TR-2, John's
request). The all-moving stabilators now also take a fitted differential roll,
0.10 rad (agent decision under John's 2026-11-08 request), which raises the right
trailing edge and lowers the left for a positive aileron, the outboard-aileron
sense. The pitch term (`-0.30*elevator`) and the roll term are summed and
clamped to 0.40 rad. The plate lies at a constant Z=-3, so it has no anhedral and
the spindle stays the lateral `[1,0,0]` axis through the unchanged root chord
midpoint `[±17,-40,-3]`, not a swept span axis. No root corner is pinned, so the
small root gap to the tail boom stays the reviewed moving/fixed boundary. The
probe now checks the stabilators as Aileron direction witnesses, opposite per
side, with the root chord midpoint still their anchor on pitch and roll alike.

## Mirage 2000 control fit

Agent-authored whole-panel motion, 2026-11-09 (slice M2K-3), over `M20.SH` after
the per-axis shape scale of M2K-2 (hinge points are scaled with
`aircraft::scale::scale_point`). The shape names a rudder word (`0x58b4`), two
flap words (`0x58a8`, `0x58ae`) and no signed pitch or roll branch, so the
elevons and the rudder are fitted assignments over exact reviewed source faces.
Every moving surface is whole: each side's six elevon faces turn as one rigid
wedge, the rudder's four faces as one rigid panel. The source groups, the rule
11 fold table, the seam measurements and the flap-word and shared-vertex
decisions are in [control-surface
geometry](../formats/aircraft-control-surfaces.md#mirage-2000-control-surfaces-m2k-3-2026-11-09).

| Control | Fitted motion |
| --- | --- |
| Pitch | Both elevons on both sides, inboard and outboard strip together, `-0.30*elevator` radians about the mid axis y -29, z -3 along X (positive elevator raises the trailing edges). |
| Roll | The same wedge, `-0.20*aileron` on the right and `+0.20*aileron` on the left (positive aileron raises the right trailing edge and lowers the left). Pitch plus roll is clamped to 0.50 rad, the sum of the two maxima. |
| Flaps | `+0.40*flaps` lowers all four strips together after the clamp. The source flap words delete the inboard strips and are never set, so the inboard elevon never vanishes. |
| Yaw | The rudder quad and its two tip triangles turn `0.35*rudder` radians about the fin trailing edge from (0,-35,4) toward (0,-40,19); positive swings the trailing edge to +X. The fin cap and root plates stay fixed. |
| Gear | The six `0x589c` plates keep the interim rise until M2K-4. |

Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments` with
`anchor_missing=false`, `anchor_gap_ft=0`, `skin_gap_ft=0`, no direction
failures and a largest inter-vertex distance change of about 1e-6 ft for pitch,
roll, yaw and flap sweeps, plus the 25-pose pitch/roll grid
(`pitch-roll-combinations.csv`). The measured moving/fixed seam openings
(`seam-opening.csv`) are reported, not gated.

## Mirage 2000 gear, airbrake and plume fit

Agent-authored whole-piece motion, 2026-11-09 (slice M2K-4), over `M20.SH` after
the per-axis shape scale (hinge points scaled with `scale_point`). It replaces
the interim gear rise of the [control fit](#mirage-2000-control-fit). The source
faces, the fold table and the provenance are in [control-surface
geometry](../formats/aircraft-control-surfaces.md#mirage-2000-gear-airbrake-and-plume-m2k-4-2026-11-09).

| Control | Fitted motion |
| --- | --- |
| Gear | Each main plate turns whole about its own top edge (a line along Y at z -3) by `90 degrees * (1 - gear)`, swinging inward into the wing root; the nose plate turns whole about a lateral axis through its forward top corner, swinging rearward, and steers about a vertical axis. Hidden at 0, the source pose at 1. The real aircraft's mains retract inward and its nose rearward (public text, cited in the geometry note); the law is fitted. No gear doors: the source has none. |
| Airbrake | The one source dorsal plate turns whole about its forward edge (y 24, z 5) by `0.766 rad * (1 - brake)`: brake 1 is the source raised pose, small values lie on the spine, 0 hides it. The real aircraft's paired airbrakes above and below each wing root are not in the source and are not drawn. |
| Afterburner | The eight plume plates scale along Y from the nozzle exit plane (y -44) by the afterburner fraction, hidden at 0. One nozzle glow on the single disc and one contrail at x 0, from the engine count of 1. |

Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments`, gear,
brake and exhaust `required moved`, a 202-value dense gear sweep with every row
passing (rigidity about 1e-6 ft, anchor gap 0, skin gap 0, lowest gear point at
the scaled low point at gear 1), and the closed airbrake within 3e-6 ft of the
spine line. Not a claim of original retraction timing.

## F-15E gear, speed brake and plume fit

Agent-authored whole-piece motion, 2026-11-10 (slice F15E-4), over `F15E.SH` at
its own size (`aircraft_scale` identity until John decides). The source faces,
the flap-word finding, the fold table and the provenance are in [control-surface
geometry](../formats/aircraft-control-surfaces.md#f-15e-gear-speed-brake-and-plume-f15e-4-2026-11-10).
The control surfaces are not in this fit yet (F15E-3).

| Control | Fitted motion |
| --- | --- |
| Gear | Each main leg (wheel sheet and cross plate) is one rigid body: `90 degrees * (1 - gear)` about a vertical line through the wheel centre (lays it flat), then the same about a lateral line behind and above it (folds it forward) into the bay under the wing root. Each inboard door turns about its own top edge and closes outward. The six nose plates are one rigid body that folds forward about a lateral line behind and above them and steers about a vertical line through the strut. Hidden at 0, the source pose at 1. The real F-15's mains retract forward turning 90 degrees and its nose retracts forward (public text, cited in the geometry note); the law is fitted. |
| Speed brake | The four source faces turn as one piece about the line y 25, z 11 by `0.774 rad * (1 - brake)`: brake 1 is the source raised pose, small values lie on the dorsal ridge, 0 hides it. |
| Afterburner | The eight plume plates scale along Y from the nozzle exit plane (y -61) by the afterburner fraction, hidden at 0. Two nozzle glows and two contrails, from the engine count of 2. |
| Flaps | The two flap words are pinned and never set (value 1 deletes the inboard wedge, value -1 swaps in a lowered copy); the wedge stays drawn. The droop is F15E-3's. |

Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments`, gear,
brake and exhaust `required moved`, a 202-value dense gear sweep with every row
passing (rigidity at most 2.2e-6 ft, anchor gap 0, skin gap 0, lowest gear point
at the scaled low point at gear 1) and the closed brake within 8e-6 ft of the
ridge. Not a claim of original retraction timing.

## F-15E control surfaces

Agent-authored whole-panel motion, 2026-11-10 (slice F15E-3), over `F15E.SH` at
its own size. Faces, hinge choices, fold table, measured gaps and provenance are
in [control-surface
geometry](../formats/aircraft-control-surfaces.md#f-15e-control-surfaces-f15e-3-2026-11-10).
Magnitudes are fitted, not recovered laws.

| Control | Fitted motion |
| --- | --- |
| Pitch and roll (stabilators) | Each whole five-face panel turns about a lateral spindle through its root chord midpoint by `(-0.30 * elevator - side * 0.10 * aileron)` radians, clamped to 0.40 (the F-15C's law). A pull raises both trailing edges; a positive aileron raises the right and lowers the left. |
| Roll (ailerons) | Each two-face wedge turns whole about its slanted front edge, the line from the root pair's mid point to the tip vertex, by `-aileron * 0.20` radians about the outward axis: positive raises the right trailing edge and lowers the left. Root gap 0.10 ft at full travel. |
| Flaps | Each inboard wedge turns whole, trailing edge down, about the lateral line through its front edge's mid height by `0.80 * flaps` radians (46 degrees), the rigid turn nearest the source's lowered branch; the branch's end triangle draws while the flap is down. |
| Rudder | None. The fins are fixed (John, 2026-11-10: the source has no rudder geometry). |

Acceptance: `--animation-probe` reports elevator, aileron and flaps `required
moved` and rudder `not-applicable`; every pose is a rigid whole panel (rigidity
at most 3e-6 ft) with anchors held, skin gap 0 and the signed direction, over
the 25 pitch and roll poses and 21-value elevator, aileron and flap sweeps. Not a
claim of original control timing or deflection limits.

**Update (F15E-5, 2026-11-10).** The F-15E flap row above now reads 30 degrees
(0.5236 rad) at full flaps, not `0.80 * flaps` (46 degrees): John's decision of
2026-11-10 (opinionated), the real F-15's flap travel (NASA Dryden, NTRS
19950005778). Everything else in that row is unchanged; details in
[F-15E control surfaces](../formats/aircraft-control-surfaces.md#f-15e-control-surfaces-f15e-3-2026-11-10).

## Gripen gear, airbrake and plume fit

Agent-authored whole-piece motion, 2026-11-10 (slice GRI-4), over `GRI.SH` (no
shape scale). The canards, elevons and rudder are GRI-3's and are still drawn at
their source pose. The source faces, the fold table and the provenance are in
[control-surface
geometry](../formats/aircraft-control-surfaces.md#gripen-gear-airbrakes-and-plume-gri-4-2026-11-10).

| Control | Fitted motion |
| --- | --- |
| Gear | Each main leg (strut plus wheel plate) turns whole about a horizontal hinge through (4, -16, 0) at 35 degrees to the X axis, by `71.5 degrees * (1 - gear)`, folding forward and inboard into the fuselage. Each door pair is two whole plates: the root plate turns a half turn about its inboard edge, the wall folds back onto it by 125.8 degrees. The nose group turns whole about a lateral axis through its forward top corner by `100 degrees * (1 - gear)`, folding rearward, and steers about a vertical axis. Hidden at 0, the source pose at 1. Public text gives a forward main leg and a rearward nose leg (secondary source, cited in the geometry note); the law is fitted. |
| Airbrake | Each of the two rear-fuselage plates turns whole about its forward vertical edge (x +-9, y -38) by `52.7 degrees * (1 - brake)`: brake 1 is the source open pose, small values lie along the fuselage side, 0 hides them. |
| Afterburner | The four plume plates scale along Y from the nozzle exit plane (y -61) by the afterburner fraction, hidden at 0. One nozzle glow on the one exit disc (two faces) and one contrail, from the engine count of 1. |

Acceptance (GRI-4): `--animation-probe` reports gear, brake and exhaust
`required moved`, a 202-value dense gear sweep with every row passing (rigidity
about 1e-6 ft, anchor gap 0, skin gap 0, lowest gear point at the 16 unit low
point at gear 1) and the closed airbrake on the side line within 2e-6 ft. The
elevator, rudder, aileron and flap rows read `unreviewed` until GRI-3. Not a
claim of original retraction timing.

## Gripen control fit

Agent-authored whole-panel motion, 2026-11-10 (slice GRI-3), over `GRI.SH` at its
own size. The shape has no canard word, two flap words (`0x8098`, `0x809e`) and a
positive-only rudder word (`0x80a4`), so the canards, the elevons and the rudder
are fitted assignments over exact reviewed faces. Every moving surface is whole:
each canard (plate plus root filler, four faces) turns as one rigid panel, each
side's six elevon faces as one rigid wedge, the rudder quad as one panel. The
source groups, the rule 11 fold table, the seam measurements and the flap-word
decision are in [control-surface
geometry](../formats/aircraft-control-surfaces.md#gripen-control-surfaces-gri-3-2026-11-10).

| Control | Fitted motion |
| --- | --- |
| Pitch | Both canards `+0.25*elevator` radians about a lateral spindle through each root chord midpoint, tilted only by the plate's own dihedral (positive raises the leading edge). Both elevon wedges, inboard and outboard strip together, `-0.30*elevator` about the line y -27, z -1.5 along X (positive elevator raises the trailing edges). |
| Roll | Canards differential, `-0.15*aileron` on the right and `+0.15*aileron` on the left (positive aileron lowers the right leading edge and raises the left); sum with pitch clamped to 0.35. Elevons `-0.20*aileron` right, `+0.20*aileron` left, sum with pitch clamped to 0.50. John, 2026-11-10: the canards take roll. |
| Flaps | `+0.40*flaps` lowers all four elevon strips after the clamp; the canards do not move. The flap words delete both strips of a side and are never set. |
| Yaw | The rudder quad (both windings) turns `0.35*rudder` radians about its vertical leading edge (0,-43); positive swings the trailing edge to +X. |

Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments` with
`anchor_missing=false`, `anchor_gap_ft=0`, `skin_gap_ft=0`, no direction
failures and a largest inter-vertex distance change of about 1e-6 ft for the
pitch, roll, yaw and flap sweeps, plus the 25-pose pitch/roll grid
(`pitch-roll-combinations.csv`, both canards and both elevons). The measured
moving/fixed seam openings (`seam-opening.csv`) are reported, not gated; the
inboard elevon root slit reaches 0.60 ft at full pitch.

## F-5E control fit

Agent-authored whole-panel motion, 2026-11-10 (slice F5E-3), over `F5E.SH`
(identity scale, size 1:1, John 2026-11-10). The shape names a rudder word
(`0x63e4`), two flap words (`0x63d8`, `0x63de`) and no signed pitch or roll
branch; the stabilators and ailerons have no state word, so every role is a
fitted assignment over exact reviewed source faces. Every moving surface is
whole: each stabilator, aileron and flap turns as one rigid panel (both layers
together) and the rudder as one rigid quad. The source groups, the rule 11 fold
table and the measured seam openings are in [control-surface
geometry](../formats/aircraft-control-surfaces.md#f-5e-control-surfaces-f5e-3-2026-11-10).

| Control | Fitted motion |
| --- | --- |
| Pitch | Both stabilators, `-0.30*elevator` radians about a lateral spindle through the root chord midpoint (+/-5,-30,-4); pitch only, no roll term (John, 2026-11-10). Positive elevator raises the trailing edges. |
| Roll | The ailerons turn `-0.20*aileron` (right) and `+0.20*aileron` (left) radians about the line y -5, z -3.5; positive aileron raises the right trailing edge and lowers the left. No pitch and no flap term. |
| Flaps | `+0.40*flaps` lowers both flap strips about the line (7,-4,-3.5) to (31,-5,-3.5) (mirrored). The flap words delete the strips and are never set, so a flap never vanishes. |
| Yaw | The rudder quad turns `0.35*rudder` radians about the fin trailing edge from (0,-31,4) toward (0,-29,22); positive swings the trailing edge to +X. The fin cap stays fixed. |
| Gear, speed brake, plume | Not mapped by this slice: the gear keeps the interim rise, the brake and plume words stay unmapped until F5E-4. Update (F5E-4, 2026-11-10): mapped, see [F-5E gear, speed brake and plume fit](#f-5e-gear-speed-brake-and-plume-fit). |

Provenance: fitted magnitudes and the flap-strip and rudder-quad decisions are
agent decisions (2026-11-10); the pitch-only stabilators are opinionated, John
2026-11-10. Acceptance: `--animation-probe` reports
`reviewed-controls-and-attachments` with `anchor_missing=false`,
`anchor_gap_ft=0`, `skin_gap_ft=0`, no direction failures and a largest
inter-vertex distance change of about 6e-7 ft for pitch, roll, yaw and flap
sweeps, plus the 25-pose pitch/roll grid (`pitch-roll-combinations.csv`); the
stabilators and ailerons are also checked to stay put under every other
control.

## F-5E gear, speed brake and plume fit

Agent-authored whole-piece motion, 2026-11-10 (slice F5E-4), over `F5E.SH` at
its own size (identity scale, size 1:1, John 2026-11-10). The source faces, the
citations, the fold table and the provenance are in [control-surface
geometry](../formats/aircraft-control-surfaces.md#f-5e-gear-speed-brake-and-plume-f5e-4-2026-11-10).

| Control | Fitted motion |
| --- | --- |
| Gear | Each main plate (both windings) is one rigid body that turns `90 degrees * (1 - gear)` about the line along Y at its own top edge (z -4, on its own x, +14 and -15) and swings inward under the fuselage, lying flat at the wing root at gear 0. The nose plate turns the same angle about a lateral line through its aft top corner (y 53, z -5), swinging forward and up into the nose, and steers about a vertical line through its centre. Hidden at 0, the source pose at 1. The source has no doors, struts or wheels beyond these plates. |
| Speed brake | The one dorsal plate (both windings) turns as one piece about its forward edge (y 29, z 10) by `0.866 rad * (1 - brake)`: brake 1 is the source raised pose, small values lie along the dorsal ridge, 0 hides it. |
| Afterburner | The eight plume plates (two crossed pairs, one per engine) scale along Y from the nozzle exit plane (y -48) by the afterburner fraction, hidden at 0. Two nozzle glows and two contrails, from the engine count of 2 and the two nozzle octagons. |
| Flaps | Unchanged from the control fit above. |

Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments`, gear,
brake and exhaust `required moved`, a 202-value dense gear sweep with every row
passing (rigidity at most 1.6e-6 ft, anchor gap 0, skin gap 0, lowest gear point
at the 18 unit low point at gear 1) and the closed brake within 3e-6 ft of the
ridge. Not a claim of original retraction timing.

## Mirage F1 control fit

Agent-authored whole-panel motion, 2026-11-10 (slice MF1-3), over `MF1.SH` after
the per-axis shape scale of MF1-2 (hinge points and axes are scaled with
`aircraft::scale::scale_point`). The shape names a rudder word (`0x5af4`), two
flap-slot words (`0x5ae8`, `0x5aee`) and no signed pitch or roll branch, so the
tailplane, the ailerons and the rudder are fitted assignments over exact reviewed
source faces. Every moving surface is whole: each tailplane (two windings), each
aileron (four faces) and the rudder (two windings) turns as one rigid panel. The
source groups, the rule 11 fold table, the seam measurements and the flap-word
decision are in [control-surface
geometry](../formats/aircraft-control-surfaces.md#mirage-f1-control-surfaces-mf1-3-2026-11-10).

| Control | Fitted motion |
| --- | --- |
| Pitch | Both tailplane panels, `-0.30 * elevator` radians about a lateral spindle through the root chord midpoint (+-5.5, -31.5, -1) along X (positive elevator raises the trailing edges). Pitch only: no roll term (John, 2026-11-10). |
| Roll | The outboard trailing-edge panels as ailerons, `-0.20 * aileron` on the right and `+0.20 * aileron` on the left (positive aileron raises the right trailing edge and lowers the left), about the wedge's leading edge line (23,-6,1) to (35,-11,1.5). No pitch term, no flap term. |
| Flaps | Nothing moves: the source has no flap panel and the one trailing-edge panel is the aileron. The probe records the control as not applicable and fails if the lever moves geometry. |
| Yaw | The rudder quad (both windings) turns `0.35 * rudder` radians about the fin line (0,-30,3) to (0,-39,22); positive swings the trailing edge to +X. |
| Gear, airbrake, plume | Not owned yet: the six gear plates keep the shared interim rise until MF1-4; the airbrake and plume words are pinned and unmapped. |

Update (MF1-4, 2026-11-10): the gear, airbrake and plume are now owned by the rig, see [Mirage F1 gear, airbrake and plume fit](#mirage-f1-gear-airbrake-and-plume-fit).

Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments` with
`anchor_missing=false`, `anchor_gap_ft` about 2e-7, `skin_gap_ft=0`, no direction
failures and a largest inter-vertex distance change of about 1e-6 ft for pitch,
roll and yaw sweeps, plus the 25-pose pitch/roll grid
(`pitch-roll-combinations.csv`). The `flight-animation-mf1` battery scenario
checks the report and the 26-line grid file.

## Mirage F1 gear, airbrake and plume fit

Agent-authored whole-piece motion, 2026-11-10 (slice MF1-4), over `MF1.SH` after
the per-axis scale of MF1-2. Hinge points and axes are scaled with
`aircraft::scale::scale_point`. Every piece is whole: the geometry, the six-word
accounting and the rule 11 fold table (no face folds) are in [control-surface
geometry](../formats/aircraft-control-surfaces.md#mirage-f1-gear-airbrake-and-plume-mf1-4-2026-11-10).

| Control | Fitted motion |
| --- | --- |
| Gear | Each main plate turns whole `95 degrees * (1 - gear)` about its own top edge (the point 1 unit forward of its rear corner, an axis 15 degrees off lateral), swinging forward and inward into the fuselage side; the nose plate turns whole `110 degrees * (1 - gear)` about a lateral axis through its forward top corner, swinging rearward, and steers about a vertical axis through its centre. Hidden at 0, the source pose at 1, where the lowest point is the scaled gear low point (5.98 ft). The real F1's main gear retracts forward and its nose gear rearward (public text, cited in the geometry note); the law is fitted. No gear doors: the source has none. |
| Airbrake | The one source dorsal plate turns whole about its forward edge (y 29, z 5) by `0.707 rad * (1 - brake)`: brake 1 is the source raised pose, small values lie along the dorsal ridge, 0 hides it. The real aircraft's paired airbrakes under the intakes are not in the source and are not drawn. |
| Afterburner | The eight plume plates scale along Y from the nozzle exit plane (y -42) by the afterburner fraction, hidden at 0. One nozzle glow on the single exit disc and one contrail at x 0, from the engine count of 1. |

Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments`, gear,
brake and exhaust `required moved`, a 202-value dense gear sweep with every row
passing (rigidity about 1e-6 ft, anchor gap about 2e-7 ft, skin gap 0, lowest
gear point at the scaled low point at gear 1, stowed mains inside the fuselage
section), and the closed airbrake within 4e-6 ft of the ridge line. Not a claim
of original retraction timing.

## Tornado control fit

Agent-authored whole-panel motion, 2026-11-10 (slice TOR-3), over `TOR.SH`
(header scale 2, 2/3 ft a unit). The shape has no sweep word and a fixed spread
wing; it names two flap words (`0x7dd8`, `0x7dde`) that delete the trailing strips
and a rudder word (`0x7de4`) that skews the lower fin block, so the sweep, the
tailerons, the strips and the rudder are fitted assignments over exact reviewed
source faces. Every moving piece turns whole. The source groups, the pivot choice
and seam measurements, the rule 11 fold table and the provenance are in
[control-surface
geometry](../formats/aircraft-control-surfaces.md#tornado-control-rig-tor-3-2026-11-10).

| Control | Fitted motion |
| --- | --- |
| Sweep | Each wing panel (13 faces a side, the trailing strip included) turns as one rigid piece about a vertical axis through (+9.5, -1.5) on the right and (-10.5, -1.5) on the left, tip aft, 0 to 42 degrees (leading-edge sweep 25 to 67 degrees, the real range). Speed schedule: spread to 304 knots (350 mph, John 2026-11-12, TOR-11; it was a fitted 250), linear to fully swept at 600 knots. Flaps hold the wing out (the turn times `1 - flaps`). Draws only; no flight law depends on it. |
| Pitch | Both tailerons, whole panels, `-0.20*elevator` radians about the lateral spindle through the root chord midpoint (6, -22.5, -2) (mirrored on the left); positive elevator raises the trailing edges. |
| Roll | The same panels, `-0.08*aileron` on the right and `+0.08*aileron` on the left. Pitch plus roll is clamped to 0.25 rad, below the fleet's 0.40 (John, 2026-11-10); the forward corner (7,-8,-2) swings 2.41 ft at the clamp. |
| Flaps | The trailing strips droop `0.40*flaps` about their leading edge and ride with the sweep. The source flap words delete the strips and are never set. |
| Yaw | The lower fin block turns whole, `0.35*rudder` radians about its leading edge from (0,-21,4) to (0,-26,12); positive swings the trailing edge to +X. The source rudder word is never set. |
| Gear | The 26 `0x7dcc` plates keep the interim rise until TOR-4; the burner (`0x7dc0`) and airbrake (`0x7dc6`) plates stay unmapped (checked at load). |
| Wing stations | `tornado_animation::wing_station` gives a station's place on the swept wing and the pylon's swivel, so a store keeps its heading along the fuselage as the real swivelling pylons do (John, 2026-11-10, decision 19). An interface for TOR-5; the stores drawing does not use it yet. |

Acceptance: `--aircraft tornado --animation-probe` reports
`reviewed-controls-and-attachments`, elevator, aileron, rudder, flaps, wing-sweep
and gear `required moved`, with `anchor_gap_ft=0`, `skin_gap_ft=0`, no direction
failures, no fold, no fixed face moved and a largest inter-vertex distance change of
about 1e-6 ft; the 25-pose pitch/roll grid at 25 and at 67 degrees
(`pitch-roll-combinations-25deg.csv`, `-67deg.csv`); the sweep, flap and speed grid
(`sweep-flap-combinations.csv`); the glove seam at each sweep angle
(`sweep-seam.csv`, at most 1.22 ft at 67 degrees; Update (TOR-12, 2026-11-12): the
file now measures the five root vertices' travel about John's new pivot, at most
2.03 ft at 67 degrees, that they stay inside the fuselage, and that the wings are exact
mirrors, see [the wing placement](../formats/aircraft-control-surfaces.md#tornado-wing-placement-tor-12-2026-11-12)); the taileron corner swings and
the strip and rudder seam openings (`taileron-corner-swing.csv`,
`seam-opening.csv`, both reported, not gated); and the station witnesses
(`pylon-poses.csv`). The probe isolates the controls at 200 knots, below the sweep
threshold. Not a claim of the original's sweep law (it has none) or surface travel.

## Tornado gear, airbrake and plume fit

Agent-authored whole-piece motion, 2026-11-10 (slice TOR-4), over `TOR.SH` at its
header scale (2/3 ft a unit). Faces, the airbrake count correction, the fold
table and provenance: [control-surface
geometry](../formats/aircraft-control-surfaces.md#tornado-gear-airbrake-and-burner-rig-tor-4-2026-11-10).
It adds to the [Tornado control fit](#tornado-control-fit) above, which is
unchanged.

| Control | Fitted motion |
| --- | --- |
| Gear | The right main leg, the left main leg and the nose (10, 10 and 6 faces) are each one rigid body: `90 degrees * (1 - gear)` forward about a lateral line at the leg's rear edge, which lays it flat inside the fuselage side or nose. The nose steers first about a vertical line through its cross. Hidden at 0, the source pose at 1, grounded at 7.33 ft. The real undercarriage retracts forward (cited); the law is fitted. |
| Airbrakes | One plate a side (two windings each) turns about its forward edge by `0.588 rad * (1 - brake)`: brake 1 is the source raised pose, small values lie flat at the hinge height, 0 hides them. |
| Afterburner | Each nozzle's crossed plate pair (eight faces in all) scales along Y from the nozzle exit plane (y -24) by the afterburner fraction, hidden at 0. Two nozzle glows and two contrails, from the engine count of 2. |

Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments`, gear,
brake and exhaust `required moved`, a 202-value dense gear sweep with every row
passing (rigidity at most 2.2e-6 ft, anchor gap 0, skin gap 0, ground contact at
gear 1, near-stow overshoot at most 0.17 ft) and the closed brake flat within
2e-6 units. Not a claim of original retraction timing.

## F-117 rig fit

Agent-authored whole-piece motion, 2026-11-15 (slices F117-3 and F117-4), over
`F117.SH` drawn at its real size per axis. Faces, hinges, the fold table, the root
seam measurements and provenance: [F-117 rig](../formats/aircraft-variety.md#f-117-rig-f117-3-2026-11-15).
Every number is fitted; the real ruddervator limit and the real gear retraction
directions were not found.

| Control | Fitted motion |
| --- | --- |
| Elevator | both ruddervator assemblies (10 faces a side) turn whole about their lateral cant axis through the root chord midpoint; a pull raises both trailing edges, 0.12 rad at full stick |
| Rudder | the same panels differentially: a right pedal lowers the right panel's trailing edge and raises the left's, 0.08 rad at full pedal; the sum on one panel is clamped to the 0.15 rad limit |
| Aileron, flaps | not rigged (the shape has no elevon or flap faces); the lever moves nothing |
| Gear | three rigid legs (mains inward, nose forward), three door plates and the door skins; legs stow by gear 0.30, doors close from 0.30 to 0; hidden at 0, the source pose at 1 |
| Bay (interim) | `state.bay` above 0 draws the shape's open pose: the swapped belly triangle and two wall plates that swing from flat to the source pose about their top edges; F117-5 replaces it. Update (F117-5, 2026-11-15): replaced by the fitted belly bays, [F-117 weapon bays](stores-on-pylons.md#f-117-weapon-bays-f117-5-2026-11-15) |
| Brake, burner | none (no airbrake or plume word; the jet has no afterburner) |

Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments`,
elevator, rudder, gear and bay `required moved`, aileron, flaps, brake, hook and
exhaust `not-applicable`, a 25-pose pitch/yaw grid, a 202-value dense gear sweep
(grounded at 6.21 ft at gear 1, stow overshoot at most 0.24 ft) and an 8-value bay
sweep, every row passing. Not a claim of original control travel or retraction timing.

## F-111F rig fit

Agent-authored whole-piece motion, 2026-11-15 (slice F111-3), over `F111.SH` drawn at its
real size per axis (x 0.859, y 1.0, z 0.827). Faces, hinges, the fold table, the measured
seam, span and taileron clearance and provenance: [F-111F shape and
rig](../formats/aircraft-variety.md#f-111f-shape-and-rig-f111-23-2026-11-15). The real
control travels and the real gear retraction were not found; every number below is fitted
except the sweep range (16 to 72.5 degrees, cited from `F111.INF`).

| Control | Fitted motion |
| --- | --- |
| Wing sweep | both wing panels (13 and 14 faces, the flap strips included) turn whole about the vertical axis through the shape point (13, 2.5): the sweep is 16 degrees up to 250 knots and 72.5 at 650, linear between, held spread by the flaps ([`swing::F111F`](../formats/aircraft-variety.md#update-swing-1-2026-11-15-the-shared-swing-wing-spec)). Four fixed glove plates (fitted geometry) fill the wedge the root edge opens |
| Elevator, aileron | both tailerons (six faces a side) turn whole about a lateral spindle through their root chord midpoint (10, -26): a pull raises both trailing edges (0.20 rad), roll differs (0.10 rad), the sum clamped to 0.25 rad |
| Flaps | each trailing flap strip droops about its front edge, 0.40 rad at full flaps, and rides with the wing's sweep |
| Rudder | the rudder panel turns about its leading edge, 0.50 rad at full pedal, trailing edge to the pedal's side |
| Brake | the four dorsal plates turn about their front edge (y 0, z 4): brake 1 is the source's raised pose, smaller values lie them down, flat at the hinge height, 0 hides them |
| Gear | the main assembly (16 faces, both legs and the six wheel plates) folds 150 degrees forward and up about a lateral line at its rear top edge; the nose leg folds 90 degrees forward about a lateral line at the belly and steers about the vertical line through its wheel plates. Hidden at 0, the source pose at 1, grounded at 6.07 ft. No door (the source has none) |
| Afterburner | each nozzle's crossed plate pair (eight faces in all) scales along Y from the exit plane (y -36) by the afterburner fraction, hidden at 0; two nozzle glows from the engine count of 2 |

Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments`; elevator,
rudder, aileron, flaps, gear, brake, wing sweep and exhaust `required moved`; the hook
`not-applicable` (the record has no hook); two 25-pose pitch/roll grids (spread and fully
swept), a 40-pose sweep against speed and flaps (measured turn equals the schedule to
0.01 degree), the root seam, swept span and taileron clearance at nine sweep angles, a
202-value dense gear sweep (stow overshoot at most 0.65 ft) and dense brake and plume
sweeps, every row passing. Not a claim of original control travel or retraction timing.

Update (F111-5, 2026-11-16): three changes to the table above, details in [F-111F stations,
bays and pylons](../formats/aircraft-variety.md#f-111f-stations-bays-and-pylons-f111-5-2026-11-16).
The wing sweep is held to 26 degrees (a 10 degree turn) while a store hangs on a fixed outer
pylon (rows 7 and 8): `f111_animation::sweep_turn` reads the display-only `State::wing_hold` and
turns by `F111F.turn_carrying`, so the drawn wing and the stations on it agree with the simulation.
A bay is cut into the forward belly plate `3132`: two doors hinged on the outer edges swing 90
degrees down with `State::bay` about hinge lines in the plate (`cut_doors_sloped`), and a lined
recess with a cradle rail and two posts draws only while the doors are off their seat
(`Rig::faces`; `--animation-probe f111` reports the bay `required moved`). The four glove plates
take the wing's own top skin, with texture coordinates fitted to its mapping, in place of one
texel of the fillet. Everything is fitted; the real bay size was not found.

## Su-34 rig fit

Agent-authored whole-piece motion, 2026-11-15 (slices SU34-2 and SU34-3), over `SU34.SH`
drawn at 1:1 (1/3 ft a unit). The shape has the Su-35's five state words at the same
offsets and none for canards, tailerons, ailerons or rudders, so the rig reuses the Su-35's
laws on the Su-34's own faces. Faces, hinges, the fold table, the probe evidence and the
accepted findings: [Su-34 shape and rig](../formats/aircraft-variety.md#su-34-shape-and-rig-su34-23-2026-11-15).
Every number is fitted; the real control travel and the real gear retraction were not found.

| Control | Fitted motion |
| --- | --- |
| Elevator | both canard plates turn whole by 0.25 x the stick (pitch only); both taileron panels (quad and root triangle) turn whole by -0.30 x the stick |
| Aileron | the taileron panels differentially, -side x 0.10 x the stick (sum clamped to 0.40 rad); the outer trailing quads turn about their leading hinge by 0.20 rad at full stick, right trailing edge up for a right roll |
| Rudder | nothing (the fins are one plate a side, no rudder face) |
| Flaps | the two neutral flap quads morph to the shape's lowered pose by the flap fraction; no up pose |
| Airbrake | the raised plate turns about its forward edge down onto the dorsal ridge (45.5 degrees) as the brake falls from 1; hidden at 0 |
| Gear | two main plates fold inward and the nose plates forward, 90 degrees x (1 - gear) about fitted hinges; hidden at 0, the source pose at 1 |
| Afterburner | the sixteen plume faces scale along y from the nozzle exit plane (y -78) by the fraction; hidden at 0 |

Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments`, elevator,
aileron, flaps, gear, brake and exhaust `required moved`, rudder `not-applicable`, a
25-pose pitch/roll grid, a 25-pose flap/roll grid, dense elevator, aileron and flap sweeps, a
7-value brake sweep and a 202-value gear sweep (grounded at 8.67 ft at gear 1, stow overshoot
at most 0.17 ft), every row passing. Not a claim of original control travel or retraction timing.

## X-31 and Rafale skins (VAR-3b)

Update (VAR-3b, 2026-12-18, fitted): F31E (Desert), F31F (Forest), F31V (Snow),
RAFALEE (Desert) and RAFALEF (Rafale M) replace their interim gear-only rigs with the full rig
of their base, `x31_animation` and `rafale_animation`. Each skin is its own re-modelled
shape, not the base's faces with another texture, so each has its own layout table (face
addresses, seam and hinge coordinates) and shares the base's code. The state-word roles are
the base's (plume, brake, gear, flap, second flap, rudder; RAFF adds the hook word `0x609e`).

| Skin | Shape | Faces | Notes |
| --- | --- | --- | --- |
| X-31 Desert | `F31E.SH` | 193 | belly plates swapped for bay ceilings with the gear; three paddle pairs, canards, rudder, brake, plume as the X-31 |
| X-31 Forest | `F31F.SH` | 197 | no belly plate swap |
| X-31 Snow | `F31V.SH` | 204 | as Desert |
| Rafale C Desert | `RAFE.SH` | 209 | as the Rafale C |
| Rafale M | `RAFF.SH` | 221 | adds the arresting hook (four faces, hidden stowed, hinged under the tail, stows upward to 0.5029 rad as the F/A-18's hook does) and ten belly plates swapped for eight bay ceilings with the gear; the left and right flap seams sit at y -22 and -23 as the retail shape draws them |

The animated surfaces move whole: gear legs and doors, brake plates, canards, paddles and the
hook as rigid panels about their hinges, flaps and the outer wing flaperons pinned along their
own seam. Retail quirks kept, not repaired: the three X-31 shapes have holes in the outer
upper wing skin (missing triangles on each side), the Rafale M's two flap seams differ by one
foot. `RafaleF.hook_available()` follows the PLANE flags hook bit (0x02, set in 0x53); the
Rafale C family has no hook. No arrested-landing mechanics exist in the simulation for any
aircraft: hook-equipped means the Hook switch works, the hook animates and the replay records it.
Acceptance: `--animation-probe` reports `reviewed-controls-and-attachments`, 0 required/check
failures for each, the X-31 skins with the 25-pose vector grid, the Rafale skins with the
125-pose flap/pitch/roll grid. Not a claim of original control travel.
