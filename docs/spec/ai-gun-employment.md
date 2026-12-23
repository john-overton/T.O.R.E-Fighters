# AI gun employment and weapon-service recovery

> **T.O.R.E: Tasteful Opinionated Reverse Engineered.**
> The thing being reverse engineered is the *experience*, not the executable. We
> trace what a player does and what the game does back, down to the numbers they
> would notice. How the original code achieved it is history: useful evidence,
> never a blueprint. If a sentence below reads like an instruction to reproduce
> the original's internals, it is out of date.
> <!-- tore-header v2 -->

## Status and provenance

Implementation mode, 2026-09-28. Implemented at John's request on the existing
AI-awareness branch. The [investigation](../baselines/ai-gun-employment.md)
records the original host faults; the
[implementation checks](../baselines/ai-gun-implementation.md) record results.

Recovery and burst policy are **opinionated agent decisions**. Lead prediction,
collision-volume gating and tracking controls are **fitted agent decisions**.
The implementation is spec-derived from the rules below. Imported weapon
envelopes and the shared physical bullet model retain their existing provenance.
Original expiry recovery, gun-specific preparation, burst duty cycle and lead
policy are **unknown**. The next research step, if original parity is needed,
is a bounded behavior contract for those specific decisions using the build
identity in the [AI research baseline](../baselines/ai-research.md). Missing
retail comparison is not a reason to preserve a permanent inability to fire.

## Recovery and readiness

A living aircraft with a current target and ammunition must remain capable of
firing after a previous attempt expired. Expiry must not require forgetting its
target, losing sight, changing aircraft or restarting the mission.

For the shared weapon service, replace permanent
expiry with the existing bounded no-station retry, **2 seconds plus the existing
optional 0.5-second delay**. Re-evaluate current eligibility after that delay.
Keep target identity, observations, ammunition, orders and missile-support state.
An expired attempt cannot authorize a shot while its firing conditions fail.
Missile-specific preparation, acquisition and support remain distinct.

A loaded gun has its own ready/burst/recovery state. Once a permitted live gun
solution exists and its recovery is complete, evaluate release at the next
120 Hz tick. Do not run an entire missile-style search/preparation/tracking
sequence for every gun group. Losing the solution interrupts fire but does not
make the gun permanently unavailable or require a target-memory reset.

## Physical bursts and aiming

Authored burst policy: **0.5 seconds of permitted fire followed by
0.5 seconds of recovery**, while a valid solution persists. This gives 16 bullets
per complete burst for the reviewed guns at the existing fitted 32 bullets/s.
Other profiles use their own imported cadence. These values define a starting
development policy, not original-game timing or real cannon rates.

Use the existing [individual-round contract](damage-smoke.md#individual-cannon-rounds)
for spacing, tracer ordinals, finite ammunition and per-bullet damage. Debit
actual emitted rounds consistently. Preserve cadence across interruptions, and
stop pending fire on accepted hold/recall, target loss, lost firing solution,
death or empty ammunition. Do not refund or consume ammunition twice across the
controller/host boundary. Full accounting must be tested before replacing the
older prepaid representative-group policy.

The barrel is fixed to the aircraft's gun mount. Steer toward a predicted
interception point using only current observed target motion and the shared
projectile model. A broad store acquisition/employment envelope alone is not a
barrel-alignment test. Authorize fire only when the predicted physical gun path
intersects the target's collision volume under the normal terrain/range checks;
emit along the actual barrel direction with the shared gun dispersion rule.
Bullets remain unguided. Frozen memory and a hidden target position cannot supply
a firing solution. Do not compensate for poor alignment by rotating each bullet
directly toward the target or weakening F-22 stealth.

The nominal trajectory must cross the existing aircraft collision volume. The
shared collision query uses the predicted impact and the local relative path
through that volume, with a 56-foot half-segment around the predicted impact.
This is fitted and assumes constant observed target velocity. Maneuvering after
release and the ordinary quarter-degree dispersion can still cause a miss.
Collision checks exclude the shooter but include other aircraft and the player,
regardless of which aircraft the release originally intended to hit.

Tracking commands the aircraft through its existing flight adapter. It preserves
terrain, bank, roll-rate and G limits, defensive motion and explicit orders.
Heading error uses a 0.6-second response horizon, pitch error 0.8 seconds. Both
include the predicted lead direction's angular rate, including changing intercept
time and gravity compensation. The existing roll response remains 0.7 seconds.
Target speed plus `(range_ft - 1500) / 10` feet/second sets desired speed, clamped
to 1.25 times minimum speed through maximum speed. These are fitted agent choices,
not researched retail timings. Hard turning engagements can still defeat nose
tracking; a poor solution withholds fire instead of redirecting the bullets.

Replay explanations show the predicted miss before dispersion, flight time,
burst/recovery deadline and ammunition before that tick's release. Actual launch
and hit events remain the evidence of physical fire, not the activity label.
Original alignment tolerance, skill-dependent gun accuracy and tracking policy
remain unknown. Next research would recover bounded contracts for those behaviors.

Update (2026-12-21): tracking also trims the pipper on the rudder
(opinionated, T.O.R.E, John, 2026-12-21: "make use of rudder when gunning";
a departure from retail, whose AI never moves the pedal in flight; fitted,
agent). The bank and pull still fly the turn; the rudder adds half the pedal
at most, within 5 degrees of the lead point, reading its error in the bank
law's own frame (the 0.6 s lead and the aim's heading rate), whole with the
wings within 30 degrees of level and gone by 60. Across 320 probe fights gun
hits rose from 1,219 to 1,784 and the pipper's error while firing fell from
0.32 to 0.24 degrees RMS ([the rudder in flight](ai.md#the-rudder-in-flight-2026-12-21)).

Update (2026-12-22): how a round leaves with slip, and the firing moment.
A gun round, the AI's or a human's, leaves along the barrel (the nose, or a
slewed mount's rest direction, plus its quarter degree of spread) at its
launch speed: the larger of the record's initial speed and its share of the
aircraft's speed, a number, never the aircraft's velocity as a vector
(`gun_round::Round::release`, `cockpit::release_round`, `combat::launch_speed`).
The pipper and the AI's lead are worked out the same way
(`gunsight::solve_observed`: the round's path runs along the launcher's
forward; `gunnery::solve_mounted`: "Rounds do not carry the aircraft's
velocity"). So in T.O.R.E slip makes no difference to where the rounds go
relative to the AI's aim: a slipping aircraft's rounds still leave where the
pipper says. That is a simplification against a real gun, whose rounds carry
the aircraft's sideways velocity, and it is why a real pilot centres the ball
to fire. John asked on 2026-12-22 for the ball to be centred at the moment of
firing (opinionated, T.O.R.E, John, 2026-12-22). It was tried and measured
and is **not shipped**, as an agent recommendation pending John's decision:
with the trigger down (the burst's cycle in `Phase::Fire`) the pedal stopped
trimming the pipper and drove the slip toward zero at 2 a second inside the
tracking's 5 degree band (fitted, agent). The slip while firing was already
small (0.34 degrees RMS) and fell only to 0.31; the bursts grew shorter, as
the nose drifted off the lead point without the trim, so firing time fell by
about 15% and rounds by 10% while hits stayed within the noise. The numbers
are in [the AI lane's record](../testing/lane-ai.md#the-rudder-in-fights-taken-out-and-the-firing-moment-2026-12-22).
For the rule to matter, rounds would have to carry the aircraft's velocity,
a change to every gun, the player's included.

Update (later on 2026-12-22): rounds now carry the aircraft's velocity
(opinionated, T.O.R.E, John, 2026-12-22: "Bullets should carry momentum of the
aircraft moving"). The paragraph above describes the model before it; how the
AI aims now is in [the next section](#rounds-carry-the-aircrafts-velocity-2026-12-22).

## Rounds carry the aircraft's velocity (2026-12-22)

Implementation mode. **Opinionated, T.O.R.E, John, 2026-12-22**: "Bullets should carry momentum of the aircraft
moving." A departure from retail. The launch law, the sight and the examples are in
[the gunsight's section](gunsight-targeting.md#rounds-carry-the-aircrafts-velocity-2026-12-22); this section is the
AI's side. How it is applied is an agent decision.

- **Forward guns** (`gunnery::solve_mounted` through `gunsight::solve_observed`): the lead is solved in the aircraft's
  moving frame. The round leaves along the barrel at its muzzle speed and the target moves at its velocity less the
  aircraft's, so the lead point, the miss, the in-range test and the firing decision all allow for the aircraft's speed
  and slip. The burst cycle, the 1 degree firing gate, the tracking and the rudder trim are unchanged.
- **Turret gunners** (`ai::gunner`) and the **AC-130's trained guns** (`gunship`, `gunship_fire`) lay the barrel on the
  same moving-frame lead (`gunsight::lead_line`): the target's position plus its velocity less the aircraft's over the
  time of flight, plus the drop. A tail gun leads a chasing fighter only by its motion relative to the bomber (a
  fighter on the bomber's course and speed needs none; before, the gun led it by its whole velocity), and a side gun
  lays off aft. The aim error, lag, rate aid and firing tolerance by skill are unchanged.
- **Strafing** (`ai_wings::strike`): the round leaves along the law's line, and the skill circle's turn is applied to
  that line (`combat::gun_barrel_for` turns it back into a barrel), so the circle is drawn where rounds go.
- **Surface guns** (`surface::fire`): a moving ship's or vehicle's gun leads by the target's velocity less its own; its
  flak burst point is laid off by its own motion. A gun at rest aims and fires exactly as before.
- **The AI bot client** (`tore-session` `bot.rs`, the test client that fires through the server): its fixed 2,700 ft/s
  lead subtracts its own velocity over the time of flight.

**Slip and the firing moment.** With rounds carrying the aircraft's velocity, a 90 ft/s slip at 600 ft/s moves the
rounds 1.5 degrees off the nose, and the pipper moves with them, so the AI's rounds still go where its pipper says. The
firing-moment ball-centring rule tried earlier on 2026-12-22 (above) was not re-tried here: the pipper and the lead
already allow for slip, so centring the ball would still only change where the nose must point, not whether the rounds
meet the target. Whether to try it again is John's decision.

## Strafing

An AI striker's gun run against a ground target (AI strike round, slice
ST-T2) keeps this section's burst policy (0.5 s of fire, 0.5 s of recovery,
the gun's own cadence, rounds along the barrel from the mount), but aims the
gun's ground cue at a seeded point in John's skill circle per burst instead of
tracking an aircraft: [how the AI flies a pass](ai-strike.md#how-the-ai-flies-a-pass).

## Acceptance

- Restore valid station/lock/path after expiry without losing the target; repeat
  across all 14 profiles and with a different still-visible target. Firing must
  resume. Also verify no shot while range, terrain, orders or ammunition forbid it.
- Measure complete bursts, exact physical cadence, reload timing, tracer
  continuity, finite stores and interruption/accounting boundaries at 120 Hz.
- Prove fixed-barrel launch and lead on head-on, tail-chase and crossing targets.
  Compare predicted and flown projectile paths instead of accepting an activity
  label or a nominal store score as evidence of a gun solution.
- Run sustained close fights beyond the old timeout at all four skills, using
  exact aircraft identities, an F-22 and a non-stealth control, and both flight
  adapters. Preserve missile selection/support and all compatibility modes.
- Expose gun readiness, solution failure, burst/recovery timing and ammunition
  in replay explanations. A permanently expired service must not say merely
  "not yet". Repeat seeds and validate actual bullet releases and damage.

## Slewed guns: the B-52's tail gun (B52-6, 2026-11-15)

**Fitted**, an agent decision (the coordinator's first pass of 2026-11-15). The record's
slew words and the fire direction of a slewed mount are in
[gun pipper and cues](gunsight-targeting.md#slewed-gun-mounts-the-b-52s-tail-gun-b52-6-2026-11-15).
This section is the AI's use of such a gun. Every forward gun keeps the rules above, unchanged.

- **Defensive only.** An AI aircraft engages with a slewed gun only a target **inside the
  mount's arcs** (30 degrees either side of astern for the B-52, measured as the heading and
  pitch of the lead point from the rest direction), within the weapon's range and zone, with
  the ordinary permissions (target order, terrain, ammunition). Nothing ahead or abeam is engaged. A
  slewed gun is no strafing gun: it is left out of an AI striker's stores.
- **The barrel swings, the aircraft does not turn.** Where a forward gun is laid by flying the
  nose at the lead point, the AI's tail gun swings its barrel to the lead point inside
  the arcs (until BMB-AI instantly and exactly; now with a swing rate, a lag and an aim error,
[below](#tail-gun-aim-error-and-swing-rate-bmb-ai-2026-11-16)). So the controller does not hold the gun-tracking
  motion for it, and its flight is not changed by firing. Every round of a burst leaves along the swung barrel
  (one direction, as a fixed barrel's rounds do, then the quarter-degree dispersion):
  no round is turned toward the target after leaving. This is the one place the AI's barrel is
  not the aircraft's nose.
- **Cadence, ammunition and accounting** are the forward gun's: the 0.5 s burst and 0.5 s recovery, the
  imported rate, physical rounds debited when emitted.
- **Known limits.** A networked client draws the AI's tail-gun rounds along the mount's rest direction,
  not the swung barrel (the wire carries no barrel angle for these guns); the host's rounds, hits and
  kills are the simulation's. The human fires only along the rest direction.

Tests: `tore-world` `ai_wings::tail_gun_tests` (a fighter astern is engaged, ahead or
40 degrees off is not, a forward gun with a fighter behind is not; the controller path; the retail record).


## Tail-gun aim error and swing rate (BMB-AI, 2026-11-16)

**Fitted**, an agent decision (the coordinator's first pass of 2026-11-15: "AI tail gun is too lethal"). With
the instant, exact swing above, an AI B-52 hit a closing F-22 with 89 of 128 rounds
(`flight-b52-tail-gun`). A slewed mount's barrel is now laid by a gunner who lags the lead, misses a
little and has a limit on how fast the barrel swings. Forward guns are untouched: they are laid by
flying the nose and fire as before.

| Rule | Value (fitted) |
| --- | --- |
| Swing rate: the lead point may sweep the mount no faster than this, or the gun holds fire (`aligned` is false) | 30 degrees a second (`BARREL_SLEW_DEG_PER_S`) |
| Tracking lag: the barrel trails the lead by this much of the lead's angular rate | 0.2 s (`BARREL_LAG_S`) |
| Aim error, one standard deviation on each of two axes, redrawn every half second (the burst length) | 1.0 degree (`AIM_ERROR_DEG`) |
| Extra scatter of each round | 0.35 degree (`ROUND_SCATTER_DEG`) |

The draws are a pure function of the actor, the station, the half second and the round (a sum of four
uniforms from splitmix64, no transcendental call), so a run repeats exactly and the host is
the only place it matters. A fighter in the rear arc then takes hits on 10 to 25 percent of the rounds
at 2,000 to 3,000 ft (the M61's range is 7,500 ft), over 90 percent at 500 ft and under 6 percent at
5,000 ft (`a_tail_gunner_is_dangerous_up_close_and_not_a_laser`, `combat::slew`). The lag alone leaves a
fighter that sweeps the mount at 20 degrees a second untouched at 2,500 ft.

Evidence and the scenario: see [aircraft variety](../formats/aircraft-variety.md#ai-fixes-for-the-bombers-bmb-ai-2026-11-16).

## Update (T26-6, 2026-11-16): the Tu-26's tail turret

The Tu-26's `T23_1.JT` (2,000 rounds, `slewH` 180 degrees, 30 degree arcs) reads as the same slewed mount: an AI Tu-26 engages a fighter inside its
rear arcs with the rules and the aim error above, and no rule was added. The mount hangs on the nozzle exit plane (T26-5), so the muzzle is the drawn
tail. `flight-tu26-tail-gun` (`--aircraft f22 --probe-enemy-aircraft tu26 --probe-geometry rear --separation 1 --probe-guns`): the AI Tu-26 fired 253
rounds at the closing F-22 and 4 hit (1.6 percent; the B-52's run is 2 of 176). See [the Tu-26
section](../formats/aircraft-variety.md#tu-26-backfire-c-ordnance-sensors-hud-and-cockpit-t26-67-2026-11-16).

## Update (2026-12-19): the tail-gun label holds through a burst

**Fitted**, an agent decision (John asked on 2026-12-19 for the bombers' guns to be done right in 0.2.3). A slewed gun never
runs the forward gun's tracking motion, so its burst used to read `Attacking` only on the ticks a round left and the
pilot's label (`Pursuing` or `Acquiring`) in between: about 30 label changes in a 0.5 s burst, which Show Target Info
showed as a flicker and the AI probe flagged as `activity flapping`. While a slewed gun's burst runs the label now holds
`Attacking`, as a forward gun's does, so a burst is two changes. Forward guns are untouched (bit for bit: a fighter-only
probe set gives the same output). Test: `ai_wings::tail_gun_tests::a_tail_gun_burst_holds_one_activity_label` (23
changes in 3 s before, at most 8 now).

## Bomber gunners (2026-12-19)

John asked on 2026-12-19 for the bombers' guns to be done right in 0.2.3, the first release with bombers:
"Turrets should pick their own targets", and "We should use opinionated numbers. Bullets in TORE are more
realistic than retail, this should vary by aircraft skill. Start with 75% accuracy to start at highest skill and
scale down 15% per level." This section replaces the BMB-AI aim error and swing rate above for slewed mounts, and
the Step 0 label hold of the section before it (the pilot no longer sees a turret, so there is nothing to hold).
Forward guns are untouched.

**What is retail-backed.** Retail runs an AI aircraft's weapons apart from its pilot's script, and a gun row whose
record carries slew limits turns toward its led target inside its arcs (the B52-6 section above; the research is in
the m3-aircraft tail-gun report). Retail's per-weapon hit-chance bytes are not used: TORE's rounds are physical.
Everything else below is opinionated or fitted.

**One gunner per turret** (`tore_sim::ai::gunner`; agent decision on the structure). Every slewed gun station of an
AI aircraft (`slewH`/`slewP` not both zero) has its own gunner: the B-52's tail gun, the Tu-26's tail turret, the
Tu-95's tail turret and its dorsal and ventral turrets (rows 5 and 6, restored by John on 2026-12-19: "Restore the TU-95
turrets"). Several gunners fire at once, each on its own target. The pilot neither sees nor fires a turret: the pilot's gun and store views leave turret stations
out, so a bomber pilot's behaviour is its own (a B-52's pilot no longer counts the tail gun as an air-to-air store).
The AC-130's side guns are not turrets: their slew is the gunship's own default, worked by the gunship gunner of
`docs/spec/gunsight-targeting.md`, and nothing here touches them.

| Rule | Value | Provenance |
| --- | --- | --- |
| Target: the closest hostile aircraft the aircraft's own sensors hold whose lead point is inside the turret's arcs and range; a contact up to 10 degrees outside the arcs is tracked (the barrel waits at the arc's edge) but never fired on | `ENTRY_MARGIN_DEG` 10 | Opinionated (John: own targets; the rule is the agent's) |
| Keep the target unless it left the arcs while another is in them, or another in the arcs is closer than 0.6 of its range; ties go to the lower id | `SWITCH_RANGE_SHARE` 0.6 | Opinionated (agent) |
| Reaction: the first burst at a new target waits, Novice, Average, Experienced, Ace | 1.5, 1.0, 0.6, 0.3 s (`REACTION_S`) | Opinionated (agent) |
| Barrel swing rate, the most it moves | 30 degrees a second (`BARREL_SLEW_DEG_PER_S`, BMB-AI's) | Fitted (agent) |
| Tracking lag: the time constant with which the barrel closes on the aim point, Novice to Ace | 0.30, 0.20, 0.14, 0.10 s (`BARREL_LAG_S`) | Fitted (agent) |
| Rate aid: the share of the lead's own angular rate (from the target's observed motion) the gunner swings with, Novice to Ace | 0.60, 0.75, 0.85, 0.92 (`RATE_AID`) | Fitted (agent) |
| Aim error: one standard deviation on each of two axes, redrawn every burst, Novice to Ace | 1.00, 0.72, 0.52, 0.38 degrees (`AIM_ERROR_DEG`) | Fitted (agent), calibrated to John's numbers below |
| Each round's own scatter about the barrel, on top of the gun's shared dispersion | 0.15 degree (`ROUND_SCATTER_DEG`) | Fitted (agent) |
| Fire while the barrel is this close to the aim point (and the lead is in the arcs and range, nothing is in the way, weapons are free, rounds remain) | 2 degrees (`FIRE_TOLERANCE_DEG`) | Fitted (agent) |
| Bursts and recovery | the forward gun's: 0.5 s of fire, 0.5 s of recovery (`gunnery::Cycle`) | As above |
| Weapons free: the gunner holds on the WeaponsHold stance or a hold fire order, but not on the hold a damaged pilot puts on itself going home (`damage_return`), and it stands its post while the pilot flies a takeoff or landing in the air; on the ground it holds | self-defence | Opinionated (agent, 2026-12-19: before, the damaged wingman's hold and its landing pattern silenced the gunner, and in the `*-vs-su27-2v2` fights no tail gun fired) |

**John's numbers and how they were met.** The reference geometry is a fighter flying the bomber's course and speed
(750 ft/s) steady 1,250 ft dead astern of the gun (the middle of John's 1,000 to 1,500 ft). The aim error was fitted
with real rounds: the retail B-52 M61 (and the Tu-95's tail gun) from the user's install, fired by the AI bridge
through combat at the player, counting every round that struck (`ai_wings::tail_gun_tests`, 60 s a case, about 950
rounds). Share of rounds that struck:

| Skill | 500 ft | 1,000 ft | 1,250 ft (reference) | 1,500 ft | 2,000 ft | 3,000 ft | 4,500 ft | 1,250 ft, 10 deg off the tail | 1,250 ft, 20 deg off |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Novice | 0.83 | 0.43 | **0.30** | 0.23 | 0.16 | 0.07 | 0.03 | 0.34 | 0.36 |
| Average | 0.93 | 0.60 | **0.45** | 0.35 | 0.21 | 0.11 | 0.05 | 0.48 | 0.49 |
| Experienced | 0.99 | 0.73 | **0.60** | 0.48 | 0.33 | 0.18 | 0.09 | 0.65 | 0.66 |
| Ace | 1.00 | 0.86 | **0.74** | 0.63 | 0.45 | 0.23 | 0.12 | 0.79 | 0.78 |

The Tu-95's tail gun gives the same table to within a point. A fighter off the tail shows a slightly larger target
(more of its planform), so the share rises a little. For a fighter crossing the mount, the kinematic model of
`ai::gunner::tests` (the same gunner; the angular miss against the measured aircraft volume, with no gravity or
round flight, so its steady shares run lower than the table above: 0.20, 0.30, 0.46, 0.63) gives at 1,250 ft, as a
share of the rounds fired:

| Skill | steady | 5 deg/s | 10 deg/s | 20 deg/s | 40 deg/s |
| --- | --- | --- | --- | --- | --- |
| Novice | 0.20 | 0.16 | 0.15 | 0.13 | 0.00 |
| Average | 0.30 | 0.33 | 0.20 | 0.16 | 0.00 |
| Experienced | 0.46 | 0.52 | 0.41 | 0.26 | 0.34 |
| Ace | 0.63 | 0.70 | 0.63 | 0.50 | 0.35 |

The rate aid lets a gunner stay with a steady crosser, so crossing costs a better gunner little up to 10 degrees a
second; past the barrel's 30 degrees a second only the better gunners keep a share, on the stretches where the lead
moves slower than the line of sight. The crossing harness restarts the fighter 25 degrees off the other side each
time it leaves, so its numbers carry some noise from the restarts. Run `print_the_tail_gunners_hit_shares` (with
`TORE_GAME_DIR`) and `print_the_hit_share_table` for the current tables.

**Determinism.** Every draw is a pure function of the actor, the station and the gunner's burst count (the aim
error) or the round's ordinal (its scatter). The gunner's whole state (target, barrel, reaction deadline, burst
cycle, burst count, rounds, phase, last tick) is in the AI checkpoint (`gunner_checkpoint.rs`). Checkpoints never
cross builds, so no container version changes.

**What the player and the tests see.** The gunner reports its own read-out (target, phase: idle, acquiring,
tracking, firing, recovery; barrel angles; bursts and rounds), apart from the pilot's activity. The AI probe prints an
`AI probe gunner:` line for every aircraft with a turret (fighter probes print nothing new). The pilot's activity
label no longer flickers with the gun: the burst is the gunner's.

**Multiplayer** (John, 2026-12-19: "have angle sent in MP"). The host sends each AI turret's barrel in the entity's
gun-mount angles (`Devices::gun_aim`, heading over pi and pitch over pi/2 in 1/32,767 steps; slot k is the k-th
turret, at most three), the channel the AC-130's guns use (no other aircraft used it). A client draws another
aircraft's turret rounds along that barrel (`net::guns`, blended at the release tick as an AC-130's train is), not
along the rest direction. No layout changed: protocol 84 and simulation version 12 (both unreleased) stand. Test:
`net::guns::tests::a_turrets_round_leaves_along_the_barrel_its_pose_carries`.

Tests: `ai::gunner::tests` (barrel rate and arcs, a fighter entering the arcs, reaction by skill, hold fire, the
target rule, two gunners on two targets, determinism and a checkpoint taken mid-burst) and
`ai_wings::tail_gun_tests` (the reference shares through the whole path, a tail gunner firing with no pilot target,
the pilot's label through bursts, a damaged bomber's gunner still firing on the way home).

Update (2026-12-22): since rounds carry the aircraft's velocity
([above](#rounds-carry-the-aircrafts-velocity-2026-12-22)), a tail gun's rounds
close on a fighter astern at the muzzle speed instead of the muzzle speed plus
the bomber's, and fly 0.43 s instead of 0.34 s at the reference geometry. The
calibration probe now gives Ace to Novice 62%, 47%, 33% and 22% of rounds
hitting (74%, 60%, 45% and 30% before), so John's numbers are no longer met and
the calibration test fails for Novice with a retail install. The mean miss is
unchanged; the scatter grows. Scaling the aim error by 0.8 (0.80, 0.58, 0.42,
0.30 degrees) restores 72%, 58%, 44% and 29%. **Answered (John, 2026-12-22):**
"Keep it as is". The aim error is not refitted; the lower shares are the more
realistic result, and the calibration test now expects 62%, 47%, 33% and 22%
(`gunner::REFERENCE_HIT_SHARE`, each within 5 points). The numbers are in
[the AI lane's record](../testing/lane-ai.md#gun-rounds-carry-the-aircrafts-velocity-2026-12-22).
