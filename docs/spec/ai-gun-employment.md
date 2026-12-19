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
