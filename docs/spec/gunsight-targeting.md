# Gun pipper and three-dimensional target cues

> **T.O.R.E: Tasteful Opinionated Reverse Engineered.**
> The thing being reverse engineered is the *experience*, not the executable. We
> trace what a player does and what the game does back, down to the numbers they
> would notice. How the original code achieved it is history: useful evidence,
> never a blueprint. If a sentence below reads like an instruction to reproduce
> the original's internals, it is out of date.
> <!-- tore-header v2 -->

Implementation mode, 2026-09-21. John requested the manual's gun pipper and range
cue, a target square, and an edge-of-HUD chevron. This applies to every selectable
aircraft and its imported gun. Aircraft flight adapters and weapon guidance
rules remain separate.

## Manual-supported behavior

The local 1999 EA/Jane's Fighters Anthology manual, printed pages 83 and 86
(PDF pages 87 and 90), was read and visually inspected. Local PDF SHA-256:
`1a082378a8e8cd163ed6b398efcc1df80b67c2f104f6b90ac0733c88d58e26c3`.
It is available as `.local/missile-update/manual.pdf`; rendered reference pages
are local to `.local/gunsight-ground-review/`. No retail document is committed.

- Selecting guns displays ammunition and a pipper that accounts for bullet drop.
- Radar-off ranging uses a point 1,000 **feet** from the aircraft. It is not the
  1,000-meter reference found in older USNF remake notes.
- With radar on and an aircraft targeted, the pipper uses target range and
  automatically calculates lead. The pilot places it over the target to fire.
- A thick perimeter arc grows as range closes: absent outside maximum gun range,
  half a circle at half maximum range, and a full circle within 100 feet.
- The selected R/V target has a square designator. Target range uses nautical
  miles. The manual's offscreen symbol is `XX` at the screen perimeter.

The requested chevron and its position on the HUD boundary, in place of `XX`
on the screen boundary, are opinionated user choices. Exact original pixel
placement and the original ballistic computer's equations remain unknown.

## Fitted ballistic solution

The gun solution uses the imported gun's muzzle mount, its muzzle speed (the
record's initial speed), axial acceleration/deceleration, gravity flag and
fall-speed cap. A bounded 120 Hz predictor shares those projectile helpers.
Ownship attitude sets the barrel axis. Since 2026-12-22 a round carries the
aircraft's velocity, and the solution does too
([below](#rounds-carry-the-aircrafts-velocity-2026-12-22)).
Random gun dispersion is excluded: the pipper represents the center of the cone.

Without a usable radar observation, solve the dropped round's point at 1,000
feet. With a current radar observation of the selected aircraft, solve the first
constant-velocity intercept within the lesser of the gun lifetime and ten
seconds. The displayed pipper is the current barrel's predicted bullet point
minus target displacement over that time. Thus placing the pipper on the current
target gives the computed lead and drop correction. Future target maneuvers and
future ownship control changes cannot be predicted. No reachable solution means
no aimpoint, with `NO SOL` shown rather than a fabricated hit guarantee.

Maximum range comes from the imported gun launch zone. The range-arc fit
interpolates through (maximum, 0), (half maximum, 0.5), and (100 feet, 1), with
clamping outside those endpoints. The thin circle remains when the thick arc is
absent. Start the clockwise arc at twelve o'clock, following the manual diagram.
The fitted circle radius is nine HUD source pixels and the arc is three pixels
thick. A center dot marks the precise aimpoint. A numeric target range in nmi is
shown when a current radar or visual observation supplies it. Base mode is
explicitly labeled `1000 FT`. SAFE, empty or failed guns do not show a firing
pipper. The target designator itself is independent of arm and weapon selection.

## Target square and edge chevron

Project the selected target through the aircraft's complete yaw, pitch and roll
into the same angular HUD space as the existing flight and missile symbology.
A 14-pixel square follows an in-bounds target. John requested a centered X for
friendly forces on 2026-09-21, using his supplied retail screenshot as the visual
reference. Known friendly contacts use two diagonal strokes spanning six source
pixels (center minus/plus three), an agent-selected fitted size. Use the same HUD
color and transform as the square. Enemy, neutral and unknown contacts have no X.
Use explicit mission-side metadata, or known airport allegiance for runway
contacts; never infer allegiance from aircraft type or proximity. Off-HUD
chevrons remain unchanged. This is presentation only and changes no targeting,
guidance, firing permission or autonomous behavior.

Once its center leaves the inset
HUD rectangle x=184..456, y=106..380, replace the square with a chevron at that
rectangle's edge. The arrow points along the three-dimensional bearing and
elevation, including targets behind the aircraft. An exactly rearward target
uses the right edge as a deterministic tie-break. Return to a square as soon as
the target re-enters. No selected target produces no square or arrow.

The square and arrow follow the sensor selection only. When the scope loses
the target it drops, and so does its cue ([target selection keys](radar.md#target-selection-keys)).
With the [Easy targeting cheat](cheats.md) on, the selection stays set while
the target is off the scope, and outside the HUD the square floats over the
target at the HUD's own size and brightness instead of switching to the arrow;
the arrow remains for a target behind the view. It never grants radar observation, lock,
missile support or radar-gun lead. The gun solver consumes
current observations only. A provisional boresight seeker diamond never becomes
a selected target square by itself.

The expanded lower bound and startup modes follow the [HUD layout](hud-layout.md).
The cue uses the existing aircraft-forward HUD plane, including its fitted
head-look translation and fade. It is not a helmet-mounted display. Projection
and clipping must remain finite during full bank, steep pitch, rearward targets,
zoom and wide or tall windows. Off-HUD pippers are hidden, never clamped into a
false aimpoint; the edge chevron belongs to the target, not the computed pipper.

## Slewed gun mounts: the B-52's tail gun (B52-6, 2026-11-15)

Implementation mode, **fitted**, an agent decision (the coordinator's first pass of
2026-11-15 on the bomber batch: "a tail gun firing forward is a bug"). The record
parts are spec-derived from the retail aircraft records; the split between forward and
slewed mounts, the centre-line fire for a human and the HUD cue are fitted.

**What the record says.** An aircraft's gun row carries four angle words, 182 units a
degree: `slewH` and `slewP` (where the mount points at rest) and `slewLimitH` and
`slewLimitP` (the half-arc either side). The B-52's M61 reads heading 32,760 (180
degrees, astern), pitch 0 and 5,460 (30 degrees) each way. The Tu-26's `T23_1.JT`
turret reads heading 32,760 with 30 degree arcs, and the Tu-95's three turrets read heading 32,760, pitches 0, +3,640 (20 degrees up, the
dorsal turret) and -3,640 (20 degrees down, the ventral one), arcs 45 degrees in heading and 45, 5 and 5 degrees in pitch. Before this
change nothing read these words: every aircraft gun fired along the nose, so the B-52's
tail gun fired forward from the tail cone, 92 ft behind the reference point, through its own airframe.

**The rule (every reader follows it, `tore_sim::combat::slew`).**

- A mount whose heading word is zero is a **forward gun**. It fires along the nose,
  exactly as before, whatever its pitch word says. (The helicopters' chain guns read a 20 degree
  depression that has never been applied and still is not: honouring it would move every
  helicopter's sight and hits.)
- A mount with a heading is **slewed**. Its fire direction is the mount's rest
  direction in the aircraft's frame: the nose turned by the heading (clockwise seen from
  above, positive right) and then by the pitch (positive up). It turns, rolls and pitches
  with the aircraft. The muzzle is still the record's mount point.
- A gun station carries the slew only when it is an aircraft gun and the aircraft is not
  the AC-130 (whose trained mounts have their own rules, [AC-130 linked guns](ac130-linked-guns.md)).
  Every store, every pod and every forward gun carries the default, which is the nose line.

**Who reads the direction.**

| Reader | What it does with a slewed gun |
| --- | --- |
| The round (`State::release_round`: a human's trigger and an AI's alike) | leaves the muzzle along the rest direction; the shared dispersion cone is taken around it |
| The hit model, live fire, rewind | nothing to change: they read the round's own position and direction |
| The human's gunsight (HUD, the gunnery probe, the Load Ordnance gun check) | the 1,000 ft pipper and the radar lead are solved along the rest direction from the same muzzle (`Station::gun_view`); a forward gun gets its launcher back unchanged |
| The HUD (`weapon_hud::draw_gun`) | reads `<rounds> M61` and `TAIL` where a forward gun reads `LCOS` (`SAFE` while unarmed). No pipper: the line is behind the glass |
| A networked client's drawn rounds (`net::guns::gun_line`) | start at the mount and leave along the rest direction, as the host's do; an AI turret's rounds leave along the barrel its gunner laid, sent in the entity's gun-mount angles (2026-12-19, [AI gun employment](ai-gun-employment.md#bomber-gunners-2026-12-19)) |
| A recorded mission (replay) | the projectiles are the simulation's own, so they replay as fired |
| The AI | see [AI gun employment](ai-gun-employment.md#slewed-guns-the-b-52s-tail-gun-b52-6-2026-11-15) |

**Aiming (fitted, simple).** A human fires the tail gun along the mount's centre line, astern
(the 30 degree arcs are not used by the human, no manual swing). There is no rear-view
reticle in the game's rear views (F2 Back has no HUD), so the cue is the `TAIL` text and the tracers
(every third round) going aft. Since 2026-12-22 the rounds carry the aircraft's velocity, as every gun's do, so a
tail gun's rounds leave astern slower than its muzzle speed by the aircraft's speed
([below](#rounds-carry-the-aircrafts-velocity-2026-12-22)).

**Tests.** `tore-sim`: `combat::slew::tests` (the record words, the forward mount's pitch ignored, the
aft mount, the Tu-95 dorsal tilt, the arcs, the muzzle point in the mount's frame) and
`combat::live::pair_tests` (`a_slewed_gun_fires_astern_and_a_forward_gun_does_not`,
`a_forward_gun_keeps_the_nose_line_and_its_sight_view`,
`a_slewed_guns_sight_view_points_astern_from_the_same_muzzle`). `tore-world`: `ai_wings::tail_gun_tests`.


## Update (T26-6, 2026-11-16): the Tu-26's tail gun

The Tu-26's `T23_1.JT` row carries the same slew words as the B-52's (heading 32,760, arcs 30 degrees), so it is a slewed mount with no new code: the round, the
human's sight, the networked client and the AI follow it (`ai_wings::tail_gun_tests::the_retail_tu26_and_tu95_gun_rows_are_slewed_tail_guns_that_fire_astern`). The
HUD reads `TAIL 2000 23MMX1`; the muzzle is the nozzle exit plane (T26-5). A human's rounds leave astern (frame `tail-gun-external` shows the tracers going
aft from the tail). `flight-livefire-tu26-slot1` fires it. See [the Tu-26 section](../formats/aircraft-variety.md#tu-26-backfire-c-ordnance-sensors-hud-and-cockpit-t26-67-2026-11-16).

## Update (T95-6, 2026-11-16): the Tu-95's tail turret

The Tu-95's `T23_1.JT` tail turret (row 3, moved to the cone's point by T95-5) reads the same slew words and fires
astern with the same `TAIL` cue and the same BMB-AI aim model as the B-52's: `flight-tu95-tail-gun` has an AI Tu-95
hit 5 of 180 rounds on an F-22 closing from astern. No code changed; the mount follows its record.

## Rounds carry the aircraft's velocity (2026-12-22)

Implementation mode. **Opinionated, T.O.R.E, John, 2026-12-22**: "Bullets should carry momentum of the aircraft
moving." A departure from retail, whose rounds leave with a speed and no direction of their own beyond the barrel
(`PROJSpeed`, [weapons](../formats/weapons.md)). It applies to every gun fired from a moving platform, the player's
included. How the law is applied, and the AI's side of it, are agent decisions recorded here and in
[AI gun employment](ai-gun-employment.md#rounds-carry-the-aircrafts-velocity-2026-12-22).

**The launch law** (`tore_sim::combat::gun_launch`). A round's velocity is the launcher's velocity plus the muzzle
velocity along the barrel. The muzzle speed is the record's initial speed inside its speed limits (2,933 ft/s for every
retail aircraft gun). Retail's other term, the record's share of the aircraft's speed (`launchRetard`), was its crude
stand-in for inheritance, so it is not added again: the aircraft's speed counts once, through the vector. (Every retail
gun record has its initial speed at its maximum, so that share never raised a gun round's speed.) The sum is not
clamped to the record's maximum speed. A round is still stored as a direction and a speed, so nothing new is kept or
sent: the direction is the sum's, and the speed its length. The quarter degree spread is drawn around that line on
the round's first step, as before. After launch the round flies as it always did from there: its speed decays toward
the record's final speed at the record's rate (7 ft/s a second for the M61), it falls, and its life and reach are the
record's.

| Example (M61, 2,933 ft/s) | Before | Now |
| --- | --- | --- |
| Fighter at 600 ft/s, nose and velocity aligned | 2,933 ft/s along the nose | 3,533 ft/s along the nose |
| The same, slipping 90 ft/s to the right | 2,933 ft/s along the nose | 3,534 ft/s, 1.46 degrees right of the nose |
| B-52 tail gun at 800 ft/s | 2,933 ft/s astern | 2,133 ft/s astern |
| AC-130 at 330 ft/s, 40 mm trained abeam and 35 degrees down | along the barrel | about 8 degrees forward of the barrel in heading, so the trained barrel lays off aft by that much |
| A surface gun at rest | along the barrel | exactly as before |

**Who fires.** Fixed aircraft guns and gun pods, slewed mounts (the B-52, Tu-26 and Tu-95 tail guns, a human's fire
along the rest direction and the AI gunners' laid barrels), the AC-130's three trained guns, helicopter guns, the AI's
strafing rounds, and surface guns fired by a moving ship or vehicle (the same `fire_surface` path). A surface gun at
rest is unchanged by construction. Missiles, rockets and bombs are out of scope; bombs already carried the aircraft's
velocity.

**The sight.** The pipper still says where a round goes:

- The 1,000 ft visual pipper is solved in the world: the round flies the law's line and speed to 1,000 ft, which is
  where it meets something at rest there. Slip moves the pipper off the nose line toward the slip (a 90 ft/s slip at
  600 ft/s moves it about 25 ft right at 1,000 ft); angle of attack moves it toward the flight path.
- A radar lead is solved in the aircraft's moving frame (`gunsight::moving_frame`): the round leaves along the barrel
  at its muzzle speed and the target moves at its velocity less the aircraft's. That is the same flight, except that
  the slow speed decay is taken along the barrel instead of the flight line, a fraction of a foot at gun ranges. So the
  pipper allows for the aircraft's speed and slip through the target's relative motion.
- The strafing cue (`gunsight::ground_cue`) and the AC-130's pipper (`gunship_impact::impact`) fly the round in the
  world from the law's line, onto ground that is at rest.

**Time of flight and range.** A forward gun's round now closes on any target at its muzzle speed plus the shooter's own
speed along the line of fire, whichever way the target flies; before, it closed at the muzzle speed alone. With a
fighter at 800 ft/s and a target 2,000 ft ahead at 500 ft/s, the time of flight falls from 0.82 s to 0.62 s in a tail
chase and from 0.58 s to 0.47 s head-on, so a target in a tail chase is the one that gains most. The lead shrinks to
match, and the round drops less. A tail gun's rounds close more slowly on a fighter behind by the bomber's speed. The
gun's range for the sight and the AI (the record's launch zone, 7,500 ft for the M61) is unchanged; its rounds, which
live ten seconds, reach farther than that in any case.

**Tests.** `tore-sim`: `combat::tests::a_gun_round_leaves_with_the_launchers_velocity_plus_the_muzzle_velocity`,
`gunsight::tests::a_slipping_aircrafts_round_meets_a_target_where_the_radar_pipper_says` (the round passes within
1.5 ft of a target put under the pipper, from an aircraft slipping 90 ft/s; without the aircraft's velocity the same
round would pass tens of feet off), `a_slipping_aircrafts_round_passes_through_the_visual_pipper`,
`the_strafing_cue_is_where_a_slipping_aircrafts_rounds_meet_the_ground`,
`the_lead_is_solved_in_the_launchers_moving_frame`, `ai::gunner::tests::a_turret_round_laid_on_the_lead_meets_its_target_with_the_bombers_velocity`
and `a_forward_gun_on_its_lead_meets_the_target_from_a_slipping_aircraft`, and the AC-130's
`gunship_impact::tests::trained_guns_put_the_air_pipper_on_the_target_and_agree_with_the_lead_rule`, now with the
aircraft moving. Measured results are in [the AI lane's record](../testing/lane-ai.md#gun-rounds-carry-the-aircrafts-velocity-2026-12-22).
