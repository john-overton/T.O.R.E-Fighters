# AI takeoff, landing and return to base

> **T.O.R.E: Tasteful Opinionated Reverse Engineered.**
> The thing being reverse engineered is the *experience*, not the executable. We
> trace what a player does and what the game does back, down to the numbers they
> would notice. How the original code achieved it is history: useful evidence,
> never a blueprint. If a sentence below reads like an instruction to reproduce
> the original's internals, it is out of date.
> <!-- tore-header v2 -->

Implementation mode. AI work requested by John on 2026-09-23. This page says
what a player sees AI aircraft do on and around an airfield, with the numbers.
Retail evidence is the static trace of the takeoff and landing handlers in
[AI source notes](../formats/ai.md#airfield-takeoff-and-landing-sequences) and
the airport anchor roles in
[STRIP notes](../formats/native-strip.md#remaining-template-callback-boundaries).
Nothing here was compared against a running retail copy.

Labels: **spec-derived** (retail handler or manual page), **fitted** (agent
decision, 2026-09-23, where retail is unknown or the hybrid flight model cannot
hold the retail target; the retail value is given alongside), **opinionated**
(named requester and date). Code: `tore-sim::ai::airfield` (the sequence) and
`ai::mission` (the gates between aircraft). Every number is a named constant in
`airfield.rs`.

## Airport anchors

An airport's STRIP shape supplies taxi-out points, a takeoff spot and heading,
a landing point and heading, taxi-back points and nine parking slots. With
anchors the AI uses them exactly as below. Without anchors (a runway known only
by its centre, heading and length) the AI uses the fitted runway-only fallback
described in each section. With the redrawn airports (the default) the points
come from the airport's plan, and since slice CL-AP every runway but the dirt
strips (vertical pads, which no conventional AI uses) has them, second tiles
included. Merged pairs share one route and nine parking slots
([single-field replacements](airports.md#single-fields-replacing-paired-tiles));
legacy scenes retain both routes ([the AI's points](../formats/redrawn-airports.md#the-ais-points)).

## Short strips

Opinionated, John 2026-09-30. A runway under 2,000 ft (the 22 strips of about
1,074 ft, [short strips](airports.md#short-strips)) is nobody's home runway or
landing field, and no wing starts on one, so no AI aircraft takes off from or
lands at a short strip. A wing ordered to land at the selected airport is refused
one. An aircraft's home is the nearest runway that its side may use and that is
not a short strip.

## Sides

Requested by John, 2026-10-10 (slice AL1). Every airport takes its runway's
layout side ([allegiance](airports.md#allegiance)). An AI aircraft's home
runway, landing field and return point are its own side's or neutral, never
the other side's: Blue aircraft go home to Blue fields and Redfor aircraft to
Red ones. A side with no field in the theater (Blue in North Vietnam and the
Falklands) has no home runway there, so bingo and bug out fall back to the
start point, as for any aircraft without a usable runway. A wing ordered to
land at the selected airport is refused a field hostile to the pilot who gives
the order, and a wing never starts at an enemy field. Neutral fields serve both
sides (agent decision, AL1); no retail field is neutral.

## Quick Mission taxiway queue

John requested on 2026-09-23 that Quick Mission wingmen begin queued near the
runway. [Placement and distances](quick-mission-menu.md#player-ground-start)
use the taxi-out anchors. Queued aircraft resume their current taxi leg,
never drive back through the parking route, and always require a clear runway,
including within 475 ft of the takeoff spot. A queued aircraft taxis its legs
out even when it waits within 475 ft of the spot, never skipping them by the
shortcut below (fitted, agent decision, slice CL-AP 2026-10-11: the fourth of
a wing waits on the parallel taxiway abeam the spot and went straight to its
takeoff roll from there, on the taxiway). Their taxi and line-up occupy the
runway gate until liftoff. Parking starts retain the recovered sequence below.

## Takeoff from the ground

- **Hold** (spec-derived, retail state 1): stopped, brakes set, gear down,
  takeoff flaps down, idle. The gates below are re-tested on entry and then
  every 5 seconds.
- **Turn gate** (spec-derived, manual p.209: one at a time, leader first):
  every earlier member of the wing must be past its first taxiway leg. When a
  human leads the wing, AI wingmen also wait while the player is on the ground,
  so they stay parked until the player is airborne. A human leader who never
  takes off keeps them waiting.
- **Runway-free gate** (spec-derived): no other aircraft at the airport is on
  the ground within 125 ft of the takeoff spot, rolling for takeoff (the player
  counts as rolling from 7 ft/s), lining up, taxiing its first two legs, flying
  the approach gates or final, or rolling out. Climbing out, holding at marshal,
  taxiing clear and parked aircraft do not block. With anchors, an aircraft
  already within 475 ft of the takeoff spot needs only the turn gate.
- **No timed interval** (spec-derived): spacing comes only from the two gates
  and the 5 second re-test. An eligible wingman starts within
  5 seconds of the gates clearing. Taxi distance and other aircraft still
  occupying the runway can make liftoff gaps much longer.
- **Taxi out** (spec-derived): at 50 ft/s (30 kt) to taxi-out point 0, stopping
  there, then on to points 1, 2 and 3; a leg ends within 50 ft of the line
  through its point running back along the reversed runway heading, or within
  475 ft of the takeoff spot. Retail pivots a stopped aircraft toward the next
  point. The hybrid ground model cannot turn a stopped aircraft, so it creeps
  round at 12.5 ft/s instead (fitted). How it steers along a leg is below
  ([taxiing on the pavement](#taxiing-on-the-pavement)).
- **Line up** (spec-derived): aim at the centerline point 50 ft closer than the
  current distance to the spot, but with anchors never farther back than the
  last taxi-out point when that point stands on the centerline behind the
  spot (fitted, slice CL-AP: from the cross taxiway the old aim took a
  queued wingman across the grass behind it); 50 ft/s when within 5 degrees of that aim,
  otherwise 12.5 ft/s (retail stops and pivots at 45 degrees or more, fitted as
  above). On the centerline (within 50 ft) taxi straight to the spot and stop
  within 10 ft. More than 26,400 ft from the spot goes back to holding. Without
  anchors the spot is on the centerline 200 ft ahead of the aircraft's parking
  place (fitted), and the runway-free gate always applies.
- **Roll** (spec-derived): brakes off, full military power, runway heading,
  wings level. After reaching minimum speed it runs 5 seconds at full power,
  then raises the nose 4 degrees for 4 seconds. B44 still forbids pitching up
  below minimum speed. Fitted: an aircraft still on its wheels after that asks
  for 8 degrees of nose; an afterburning aircraft lights the burner only if it
  passes half the runway below minimum speed (retail burner use is unknown).
- **Climb-out** (spec-derived): runway heading, flight path 4 degrees, full
  military power, gear and flaps still down, until 650 ft above the terrain.
  Then gear and flaps come up and the aircraft returns to free flight; wingmen
  rejoin their leader. Fitted safety: the climb-out ends 90 seconds after
  liftoff in any case.

## Taxiing on the pavement

Fitted, agent decisions of slice CL-AP (2026-10-11) for John's "ensure AI
actually taxi on taxiways instead of grass". Probes at the redrawn airports
counted the AI's ground ticks off the drawn pavement: at 10 of 12 fields the
AI left it, and these rules took it to none at 31 probe runs
([validation](../formats/redrawn-airports.md#validation-2026-10-10-surface-data-import)).

- **Along the leg.** Taxiing out and in, the aircraft aims at the point
  120 ft ahead of it on the line from the leg's start (the previous point,
  its start position on the first leg out, the landing aim point on the first
  leg in) to the leg's point, not at the point itself. Aiming at a point
  thousands of feet away turned a steady nosewheel bias, a crosswind, into a
  drift of more than 100 ft off the runway or taxiway; along the line it is
  a few feet. The heading loop is well damped at taxi speed with 120 ft.
- **Rudder trim.** On the ground a heading error held within 15 degrees of
  the heading wanted builds a rudder trim at 0.06 per degree per second (0.02 let
  a Redfor wingman at Burevestnik creep 110 ft off the centre line), up
  to 0.6, while rolling faster than 5 ft/s; each airfield phase starts with
  none. A Vladivostok takeoff in a crosswind held a heading 7 degrees off
  and ran 158 ft off the centre line before it; a turn onto the next leg does
  not wind it up.
- **Slowing for a stop.** Approaching a point it stops at (the first point
  out, every point in), the aircraft holds the speed from which 2 ft/s per
  second stops it there, never below 12.5 ft/s. At 50 ft/s it used to stop
  about 90 ft past the point, off the end of a taxiway corner.

The takeoff roll and rollout keep their own steering; the rudder trim helps
them hold the centre line in a crosswind as well.

## Landing

Landing starts from four causes. Each ends with the aircraft parked for good:
it stays alive on the ground, never takes off again, takes no part in combat or
formation, is not an air target, and refuses wing orders.

| Cause | Trigger | Provenance |
| --- | --- | --- |
| Bingo fuel | Bingo or critical fuel (B48) with a known home runway | Spec-derived for an AI wingman of an AI leader; fitted for leaders, singletons and wingmen of a human leader |
| Bug out | The player's bug-out order (manual p.160) | Spec-derived |
| Land at selected airport | The player's order naming the tower's selected airport | Opinionated, requested by John 2026-09-23 |
| Join the leader | An AI wingman within 10,000 ft of a landing leader and 40,000 ft of its airport (B48) | Spec-derived; for a human leader the wingman's home runway is used as the leader's airport (fitted) |

Without a home runway, bingo keeps the older behaviour: the aircraft turns for
its home airport at cruise speed.

- **Route home** (spec-derived for bingo and bug out, fitted for an ordered
  landing): a private route to the airport at 5,000 plus a random 0 to 5,000 ft
  and B48 cruise speed. Within 60,000 ft of the airport the aircraft hands over
  to the marshal. This leg is free flight for missile warnings. A joining
  wingman goes straight to the marshal.
- **Marshal** (spec-derived, manual p.65: "all other aircraft will hold marshal
  while you land"): cleared when it holds a parking slot, every earlier member
  of its wing landing at the same airport is on the ground (fitted scope: other
  wing members are not waited for), and the runway is free. Otherwise it holds
  on a square with corners 52,800 ft (10 statute miles) out on each world axis
  from the landing point, flying corner to corner clockwise from above, at
  6,000 ft plus 1,000 ft per wing position (absolute; fitted floor 1,000 ft
  above the airfield) and (maximum + corner speed) / 2. The clearance and the
  corner are re-planned every 5 seconds. The human player's landing blocks the
  runway: the host reports it through `AiMission::set_priority_landing`
  ([player priority](airports.md#wing-landing-orders-and-player-priority)).
- **Approach** (spec-derived gates, opinionated path): gear down; three gates
  back along the landing heading from the landing point, 35,200, 17,600 and
  8,800 ft out. They lie on the player's ILS glide path
  (`airport::glide_path_height_ft`, 3 degrees, shared), about 1,845, 922 and
  461 ft above the landing point (opinionated, requested by John on 2026-09-29 to match a
  typical ILS; retail used a 6 degree path, +0x10d, about 3,700, 1,850 and
  925 ft, recorded in [the AI format notes](../formats/ai.md)). An aircraft
  arriving high descends toward each gate at no more than 10 degrees over at
  least 5,000 ft. Speed (maximum + corner) / 2
  to the first gate, then at most 366 ft/s (217 kt). A gate is done within
  250 ft horizontally; fitted addition: or once it is abeam or behind within
  5,000 ft, because the hybrid model's turn radius at these speeds is far wider
  than 250 ft. Fitted: flaps come down below 200 kt and the speedbrake opens
  when more than 50 ft/s fast in the marshal, approach and final.
- **Terrain clearance** (fitted, agent decision 2026-09-23): during climb-out, on the route
  home, at marshal, on the approach gates and during a go-around, sample the
  ground at seven equally spaced points along the next 12,000 ft of track.
  When terrain there is more than 300 ft above the landing point, stop
  descending within 1,000 ft of it and request at least a 20 degree climb
  within 500 ft. During either correction level the wings and hold the current
  heading, so a turn cannot consume the lift needed to clear the terrain.
  Use full military power and close the speedbrake during the climb. Resume
  the route once clear. This is a forward sampling rule, not terrain routing.
  On the approach gates (fitted, agent decision 2026-09-29) only the ground on
  the straight line to the gate being flown to counts, and the 1,000 ft rule
  stops the descent without holding the heading, so the aircraft keeps
  steering for its gate above the terrain and joins the path once past it;
  the 500 ft climb still levels the wings. On the lower 3 degree gates the
  12,000 ft sample reached hills beyond the gate, and holding the heading flew
  a pair away from its gates for 700 s at NSK 6 (now 284 s).
  Past the first gate (fitted, agent decision 2026-10-20) a fixed-wing
  aircraft flies down the extended centerline to gates on the path, and
  while its wheels are no more than 150 ft below the path both rules stand
  down, as on the final. Where ground rises toward the gates the path can
  pass only 150 to 500 ft above it (VLA Petrovka from the south); holding
  1,000 ft above that ground brought an F/A-18D to the last gate 900 ft
  above the path, and it crossed the threshold 579 ft up and went around.
- **Final** (opinionated path, fitted speed and flare): down the same 3 degree
  path to the landing point (retail 6 degrees), wings level below 50 ft. Retail flies at most 293 ft/s
  with the nose 17 degrees above the path and has no flare. The AI flies 1.1
  times its minimum speed (since 2026-09-29 the speed at which the loaded
  aircraft can hold 1 G in its flap setting, see the AI spec's speed limits),
  but never slower than the speed at which the loaded aircraft with flaps down
  still has 1.15 G of lift in hand (fitted, agent decision 2026-09-29; 1.3 G
  before the weight-scaled stall speeds, when it gave 137 kt; now 162 kt for a
  fuelled F/A-18D, against 144 kt to hold 1 G and a first final built on the
  0 G row's 94 kt that could not hold its path),
  under that 293 ft/s cap. The speedbrake stays closed while the aircraft is
  below the final path (fitted, same date). Short of the threshold, with the
  wheels less than 40 ft above the ground below, it holds level instead of
  descending (fitted, same date: at KURILE 3 and NSK 6 the ground before the
  threshold stands 65 to 71 ft above the runway, higher than the 3 degree
  path; see [ILS checks](../testing/ils.md)). It lets the hybrid model
  set its own angle of attack, and eases its descent toward height above the
  wheels divided by 4 seconds, with a minimum 1.5 degree downward path, so a
  fast final has time to flare. On the 3 degree path at 162 kt that is a
  14 ft/s sink eased to about 7 ft/s at the wheels, and the flare begins
  about 60 ft up (re-derived 2026-09-29: 6 seconds before the weight-scaled
  stall speeds; at the faster finals it floated the F/A-18D past a go-around
  point at KURILE 3's 5,532 ft runway).
  Below 60 ft it reduces the speed target to the clean minimum. The speedbrake
  stays closed during the flare. These flare constants are fitted.
- **Rollout** (spec-derived end, fitted method): brakes on, idle, flaps down,
  held on the centerline until below 1 ft/s. Retail holds the nose 8 degrees up
  at 146 ft/s for 2 seconds; on the hybrid model that lifts the aircraft off
  again, so the AI holds half nose-down elevator instead.
- **Clear and park** (spec-derived with anchors): flaps up, taxi at 50 ft/s to
  the rollout end, runway exit, return taxiway and parking entry points,
  stopping at each, then to its parking slot; the throttle closes within 200 ft
  of the slot and it stops there. The runway counts as free as soon as it starts
  taxiing clear. Retail turns to the parking heading; the hybrid ground model
  cannot turn a stopped aircraft, so the AI parks on whatever heading it arrives
  (fitted). Without anchors (fitted): it taxis on toward the far end to a spot
  400 ft before it, 250 ft further back for each higher slot, alternating 40 ft right
  and left of the centerline, never less than 150 ft ahead of where it stopped.
  Parked, it shuts its engines down (opinionated, John 2026-10-13; slice HF1).
  Before, it idled for the rest of the mission.
- **Landing end without anchors** (fitted): the end with at least a knot more
  headwind, otherwise the end facing the aircraft's arrival, unless the
  ground stands above the 3 degree path to that end within the first gate's
  35,200 ft and less so to the other end, which is then used (fitted, agent
  decision 2026-09-29: on the 3 degree path a ridge under the gates can need
  a descent steeper than the final can fly, and the aircraft went around
  without end). With anchors the airport's landing heading is always used
  (spec-derived).
- **Landing point** (opinionated, requested by John on 2026-09-29): the
  player's ILS aim point, `airport::AIM_PAST_THRESHOLD_FT` (1,000 ft) past the
  landing end's threshold on the runway plane, so the path crosses the
  threshold about 52 ft above the wheels, exactly as the player's ILS.
  Retail aimed at the airport's landing anchor (box 0x12), or without anchors
  a quarter of the way down (manual p.65-68). The marshal square and the
  go-around rules measure from this point. Heights on the path are wheel
  heights: the aircraft origin sits its ground clearance (about 8 ft for the
  Hornet) above them.
- **Parking slots** (spec-derived): nine per airport. A ground-started aircraft
  sitting on a slot holds it until its climb-out ends; a lander takes the lowest free slot
  when it leaves the marshal and keeps it. (Update 2026-12-27: a conventional lander now takes its
  slot as it stops on the runway, in landing order; see
  [parking in landing order](#parking-in-landing-order-2026-12-27).)
- **Go-around** (fitted safety; retail has none): within 6,000 ft of the landing
  point a final more than 300 ft off the centerline or 30 degrees off the
  landing heading, an aircraft still airborne 35% of the runway length past the
  landing point, a final more than 150 ft below its path while still more than
  100 ft above the runway (fitted, agent decision 2026-09-29, so a sinking
  final climbs away with height in hand), or a bounce above 15 ft during the
  rollout goes back to the marshal and flies the gates again.
  The ejection assessment also requests a go-around for a hazardous final
  steeper than 6 degrees down, including one over the runway. This fitted
  threshold is the steepest commanded final (3 degrees plus 3 degrees of
  glide correction). The aircraft uses full military power on the landing
  heading, level below minimum speed and at an 8 degree climb above it.
  Gear rises at 200 ft above the runway and flaps above 200 kt. The climb
  ends at 1,000 ft above the runway or after 60 seconds, then it tries again.

## Vertical takeoff and landing

Slice H2 of the helicopter and VTOL pass (AI work requested by John on
2026-10-12; vertical landing for all three VTOL types, John 2026-10-12). Retail
gives vertical types their own engine states (0xa..0xc for takeoff, 0x18 for
landing; [AI source notes](../formats/ai.md#airfield-takeoff-and-landing-sequences)).
Code: `ai::airfield` (`Lift`, the vertical phases), `ai::airfield::vertical`
(their transitions and commands), flown by the rotor adapter and the jet-lift
law (`docs/spec/ai.md`, rotorcraft and jet-lift control).

**Who flies what.** The aircraft's lift decides, when the sequence starts:

| Aircraft | Takeoff | Landing |
| --- | --- | --- |
| AH-64, Mi-24, CH-47, V-22 | vertical, from where it stands; no taxi | vertical at the landing point, then an air taxi to its parking slot |
| AV-8, Yak-141 that can hover | taxi to the takeoff spot, then vertical | vertical at the landing point, then a taxi in on its wheels |
| AV-8, Yak-141 too heavy to hover | taxi, then retail's short takeoff | the runway landing above |

A jet "can hover" when its engines hold its weight, stores included, at no
more than 90% throttle (fitted, agent; the manual's "fully loaded ... never be
able to fully hover"). The takeoff decides at the takeoff spot, with the stores
on; the landing when it starts. A Yak-141 on full internal fuel needs 99%, so
it makes the short takeoff; a light AV-8 (87%) hovers.

```mermaid
flowchart LR
  W[Waiting] -->|turn and runway free| H[Hold 5 s]
  W -->|jet| T[Taxi and line up] --> H
  H --> C[Climb 25 ft/s] -->|helicopter at 500 ft| F[Free flight]
  C -->|jet at 800 ft| X[Transition] --> F
  F --> I[Inbound] --> M[Marshal] --> A[Gates] --> HA[Hover approach]
  HA --> D[Vertical descent] --> S[Settle 5 s]
  S -->|helicopter| AT[Air taxi] --> D2[Descent onto the slot] --> P[Parked, shut down]
  S -->|jet| TC[Taxi in] --> P
```

**Takeoff.** Retail's turn and runway-free gates apply. The 5 s hold blocks
the runway (state 0xa); the climb does not (0xb), so the next wingman's hold
starts as the one before lifts off. A helicopter holds with its engines
governed and the collective down, climbs straight up over its spot at 25 ft/s
to 500 ft above the ground and flies on (spec-derived). A jet holds with its
nozzles vertical, climbs to 800 ft (spec-derived), then accelerates to its
minimum speed plus 73 ft/s (spec-derived): on its hover law to 60% of its
minimum speed, then wingborne at full power on a 2 degree climb with the
nozzles going aft from 60 degrees to none (fitted: the hover law holds the
nozzles at 60 degrees or more, which cannot reach wingborne speed). The short
takeoff (spec-derived states 0xd..0x10): the nozzles come down to 60 degrees
at 70% of the minimum speed on the roll (fitted; retail rolls with them
down), a 10 degree climb with 40 degrees to 250 ft, then 20 degrees until the
minimum speed plus 73 ft/s, then aft.

**Landing.** Every landing (home, the land order, bug out, bingo, damage, a
wingman joining its leader) flies it.

| Step | Numbers | Label |
| --- | --- | --- |
| Inbound (helicopters) | its own cruise (slice H3), 2,000 ft over the field, round the threat rings it knows (below) | fitted |
| Marshal (helicopters) | square 10,000 ft out (5,000 ft inner), (3 maximum + corner)/4 | spec-derived |
| Marshal height (helicopters) | 2,000 ft over the field plus 500 ft per wing position (retail's helicopter height not recovered) | fitted |
| Gates | 500 ft higher than the fixed-wing gates, a fourth 6,000 ft out | spec-derived |
| Gates flown | a helicopter only the two inside its marshal square (8,800 and 6,000 ft out); a jet all four | fitted |
| Gate speed | a helicopter at most 146 ft/s (86 kt); a jet as a fighter, its final speed for the fourth | spec-derived / fitted |
| Hover approach | to a hover over the landing point at the fourth gate's height; a helicopter on its forward law slowing at 2 ft/s² until under 35 kt or within 200 ft, then the hover law; a jet on its hover law slowing at 4 ft/s²; down at up to 20 ft/s if it arrives high | fitted |
| Start down | within 50 ft of the point, under 10 ft/s | fitted |
| Vertical descent | no faster than 20 ft/s, a twentieth of the wheel height a second, 5 ft/s at the wheels, the sink built up at 5 ft/s² | fitted (retail 50 ft/s) |
| Touchdown | below 30 ft it goes on only while the [shared touchdown rule](touchdown.md) would accept a touchdown now, at its off-field limits (10 ft/s, 20 kt; 10 kt for a jet) even on an airfield | opinionated (John's limits) / fitted |
| On the ground | 5 s, the runway still busy | spec-derived |
| Air taxi (helicopters) | straight up to 20 ft, then to its slot at up to 25 ft/s (15 kt), down within 15 ft, onto the slot on the parking heading, then shut down | opinionated (the lead's default, accepted by John 2026-10-12); numbers fitted |
| Shut down (every aircraft) | parked for good (a helicopter or V-22 on its slot after the air taxi, a fixed-wing aircraft or STOVL jet at the end of its taxi in): throttle closed and the engine switch off, so the engines stop (the engine-off state the replay and the sound show); a helicopter's collective comes down too and its rotor runs down. Until slice HF1 only the throttle (and collective) came down: jets idled and the governed rotor engines kept turning. Pads as homes are later | opinionated (John, 2026-10-13: "parked AI helicopters shut down", then "fixed-wing AI shut down when they finish too") |
| Taxi in (jets) | the runway taxi-back route, nozzles aft | fitted |

Retail's 50 ft/s descent is out of the hybrid physics' reach: at full
collective an AH-64 makes about 1.05 G and touched down at 28 ft/s from it, an
AV-8 at 26 ft/s. On the real data every type now touches down at 1.5 to 5 ft/s.
The V-22 converts to helicopter mode on the way in (the rotor adapter's nacelle
schedule at the gates' 86 kt) and lands with its nacelles at 87 degrees.

A wingman in the air taxi counts as down for the "earlier members down" gate,
so the next can come in. The vertical phases are ejection-guarded like the
runway phases (a planned hover is not a hazard), and the damage response's
hold on the ground spares them, so a damaged helicopter still parks.

**Home past threats** (slice H2, the follow-up to the
[helicopter threat awareness](ai-strike.md#helicopter-threat-awareness)): a
helicopter flying home first leaves any known threat ring it is in, straight
away from the site, then flies along the tangent of a circle 1,000 ft outside
the first ring across its way home, on the side away from that ring's centre,
and straight home once the line is clear. A ring round home itself is
ignored. Fitted (agent); a pure function of the rings and positions.

**Radio.** The tower calls reuse the runway words: the hold is "Cleared for
takeoff", the climb "Airborne", the hover approach "On final", the landing
"Landed" with the landing grade's stem, the air taxi "Air taxiing to parking".

**Unknown.** Retail's helicopter marshal height and air-taxi behaviour, how
retail treats a STOVL jet too heavy to hover (the short takeoff is retail's;
the runway landing is the agent's), and whether retail's 50 ft/s descent was
ever flown to the ground. Pads (the 22 dirt strips) are still nobody's home.

## Recovery after system damage

[Damage responses](systems-damage.md#ai-pilot-response-to-faults) use the same
landing sequence and runway/traffic gates. A damaged departure holds on the
ground. Airborne recovery keeps defensive reactions, then resumes landing;
formation/attack orders cannot cancel it, but an explicit new landing destination
is accepted. Slower recovery speed makes the restricted bank compatible with
the approach geometry. No damage response grants a nonexistent runway or repairs
jammed gear, controls or throttle. Legacy aircraft use the existing switch to
researched flight for landing; restricted native research flight retains its
existing fallback.

## Orders and warnings

- **Bug out** (spec-derived): ignored while taking off, landing (from the
  marshal on) or on the ground. Otherwise the wingman leaves the wing, drops its target and flies home
  to land. From then on it refuses every wing order (manual p.160: "wingman will
  no longer respond to commands").
- **Land at selected airport** (opinionated, requested by John 2026-09-23;
  cancel rule fitted): a later disengage or formation order cancels an ordered or join-the-leader landing while the
  aircraft is still on its route, holding at marshal or flying the gates. From
  final on it is committed. Cancellation raises gear and flaps and closes the
  speedbrake. A cancelled join remains cancelled while the leader is recovering.
  A wingman still on the ground or in its takeoff (waiting, taxiing, lining
  up, rolling or climbing out) answers unable ("N unable, still on the ground
  or taking off"), keeps its place, and after takeoff rejoins its leader;
  only airborne aircraft count as landing (opinionated, requested by John
  2026-09-29).
- **Wing abort** (spec-derived): a joining wingman on its route, at marshal or on
  the gates whose leader is neither landing nor on the ground raises gear and
  flaps and returns to free flight.
- **Missile warnings** (B47, spec-derived): ignored while taking off and from
  final on. At marshal or on the gates a warning or a defensive reaction
  abandons the approach; the aircraft defends in free flight and resumes the
  landing, from its route or the marshal, once the threat has gone (resume
  fitted). Abandoning the approach raises gear and flaps and closes the
  speedbrake. The route leg reacts like any free flight.
- **Formation** (fitted): a wingman does not formate on a human leader who is on
  the ground; it flies free until the leader is airborne. Aircraft on the ground
  are not air targets.

## Ejection during an airfield sequence

John requested on 2026-09-23 that a landing aircraft try again instead of
abandoning a recoverable aircraft. The agent also applies the guard during
takeoff roll and climb-out. Outside those phases the
[ordinary ejection assessment](ejection.md#fitted-ai-decision) is unchanged.

First the ordinary assessment must find an unrecoverable descent or destroyed
aircraft. During takeoff roll, climb-out, marshal, approach, final and rollout,
only a catastrophic assessment reaches the existing ejection chance monitor.
The fitted catastrophe thresholds, chosen by the agent on 2026-09-23, are:
structural failure, fire, wing damage, damage fraction at least 0.5, a dead
engine with the landing point farther than six times the height above ground,
a spin, bank beyond 90 degrees below 1,000 ft, or impact within one second
with no landable surface, gear below 99% deployed, or an exceeded imported
landing limit. This remains an estimate, not proof of physical inevitability.

Other assessed hazards on the approach gates request a go-around. On final
that happens if the projected touchdown is off the runway, gear is below 99%,
or the descent path is steeper than 6 degrees (9 degrees before the 3 degree
path, 2026-09-29). An ordinary low, sinking final
over the runway continues to flare and land. Takeoff continues at full power.
The existing healthy-aircraft guard above 200 ft and the once-per-second
70% ejection chance remain in effect; a catastrophic judgement does not
promise that an ejection will happen before impact.

## Validation

Synthetic integration tests in `ai::mission::airfield_integration_tests` fly
actual input-driven departures and landings, cancellation, priority, bug out,
bingo, wing joins, missile warnings, go-arounds, catastrophic ejection and a
ridge approach. The steering regression also checks a flap-down descent and
exact physical replay. Imported-aircraft runs and their limits are recorded
in the [ground-start baseline](../baselines/ground-start.md#whole-wing-ground-start-2026-09-23).
The vertical sequences are flown by `ai::mission::vertical_field_tests`
(a ground-started wing of three of each vertical type, and each type's vertical
landing to parking, on the powered-lift physics) and the battery's
`ai-heli-ground-start-wing`, `ai-heli-land-home`, `ai-v22-conversion-land` and
`ai-stovl-ground-start-wing` on the imported data
([lane AI](../testing/lane-ai.md)). Retail comparison, broad crosswind
coverage and multi-wing airport contention remain unmeasured.
Update (2026-12-21): crosswind landings are now measured for 30 aircraft in
20 and 30 ft/s crosswinds and checked by `ai-land-crosswind-f18-ukr-a2` and
`ai-land-crosswind-b52-ukr-a2` ([the landing's rudder](#the-landings-rudder-2026-12-21)).

## Heavy bombers and aircraft that cannot fly slow clean (BMB-AI, 2026-11-16)

**Fitted**, agent decisions (the coordinator's first pass of 2026-11-15, "the AI B-2 cannot land or
take off alone"). Every number below is `fitted`; nothing is retail. The numbers come from the
imported records through the flight model's weight-scaled stall speed.

**Cause, landing.** The AI plans no slower than its loaded minimum level speed, and that minimum takes
25 percent off only once the flaps are down. The flaps came down below 200 kt, but an aircraft whose
flaps-up minimum is above 200 kt can never fly slower than that minimum, so it never reached the
speed that lowers them, held its clean minimum all the way down, and landed there: the F-117 at
224 kt, the B-2 at 219 to 232 kt (80 to 100 ft up, past the runway, then a go-around into the
ground). At the 100 percent fuel of a takeoff-weight aircraft the flaps-up minimum at sea level is
218 kt (F-117), 204 kt (B-2), 229 kt (B-52), 208 kt (B-1B), 267 kt (Tu-160), 238 kt (F-104) and
199.5 kt (MiG-31); no other aircraft of the roster is over 190 kt at any weight (A-7 186, X-31 178).

**Landing rule.** The flaps come down on the approach and in a go-around below
`max(200 kt, 1.05 x the flaps-up minimum)` (`flaps_speed`; `Situation::clean_minimum_fps`). An aircraft
whose flaps-up minimum is 190 kt or less keeps the 200 kt rule exactly, so every other aircraft's finals
are as before (checked: the roster table in the BMB-AI section of the
[aircraft variety](../formats/aircraft-variety.md#ai-fixes-for-the-bombers-bmb-ai-2026-11-16)). The final
speed law (1.1 x minimum, never under the 1.15 G speed, under the 293 ft/s cap) is unchanged.

**Cause, takeoff.** After liftoff the climb-out ends at 650 ft above the ground and raises the gear and
flaps. A B-2 at 357,000 lb lifts off at 156 kt with a flapped minimum of 154 kt and a clean one of 213 kt;
it climbed at a 4 degree path with its gear down and did not accelerate (154 kt at 650 ft), raised its
flaps, and sank into the ground 10 s later. The B-52 never started: its rolling deceleration is
4.8 ft/s squared (the shared value is 0.8), which 0.4 throttle of its engines (3.6 ft/s squared) cannot
overcome, and the taxi law never asks for more, so it sat at its parking spot for 15 minutes.

**Takeoff rules.** (1) The climb-out does not end while the aircraft is slower than 1.05 x its
flaps-up minimum (`CLIMB_FLAPS_UP_MARGIN`): it flies a 1.5 degree path, raises the gear above 100 ft and
accelerates with its flaps down until it can raise them, with a 400 s safety timeout (90 s otherwise,
as before). This holds only for an aircraft whose flaps-up minimum is over 190 kt (the same test as the
landing rule); every fighter and every transport (C-130, IL-76, E-3, 747, A310, AC-130: 100 to 185 kt)
finishes at 650 ft exactly as before. (2) The
taxi throttle keeps its shared law (0.05 plus 0.02 a ft/s under the target, at most 0.4) unless the
throttle that just balances the wheels' rolling deceleration against the military thrust at this weight
(`taxi_throttle_of`) is over 0.2: then that throttle times 1.1 is added and all the throttle may be used
(the B-52: 0.53, so 0.58 added). A fighter needs about 0.05 and a B-2 about 0.13: both unchanged.

Not changed: the rotation (the roll arms at the flapped minimum, 5 s of power, 4 degrees for 4 s, then
8), the 650 ft height and the speed-hold and flare constants. Limits that the aircraft's own weight sets
and the AI does not hide: a B-2 at its full 357,000 lb needs about 7,200 ft to lift off and cannot leave a
5,532 ft field; a B-52 at full weight rolls about 5,450 ft after touchdown at 164 kt and runs about
1,000 ft off the end of a 5,532 ft runway (it lands and stops); at 80,000 lb of fuel (301,000 lb) it
touches down at 131 kt. The F-117's minimum is its lowest envelope row (the 0 G edge), which the flaps do
not lower, so it lands at 170 to 190 kt, not the 155 to 165 of the real aircraft (open).
Numbers and scenarios: the [aircraft variety](../formats/aircraft-variety.md#ai-fixes-for-the-bombers-bmb-ai-2026-11-16)
BMB-AI section.

**Update (B52-9, 2026-11-16): the B-52's final and taxi-in.** **Fitted**, agent decisions. Both rules apply
only where `Situation::taxi_throttle_floor` is above zero (the wheels need over 0.2 throttle to taxi: the
B-52 at every weight, nobody else in the roster), so every other aircraft's law is as it was, bit for bit.

| Rule | Value | Why |
| --- | --- | --- |
| The final's lateral lookahead is at least `HEAVY_FINAL_LOOKAHEAD_MIN_FT` | 3,000 ft (1,500 ft for everyone else) | The B-52 at 80,000 lb of fuel snaked down the final (190 ft right of the line at 252 s, 150 ft left of it at the touchdown) and touched down 140 ft left of the centre line, on the grass beside the runway edge, for 10 s. At 3,000 ft it touches down within 5 ft of the centre line |
| `taxi_throttle`: over the wanted taxi speed the throttle is shut and the brakes stay off (they come on 8 ft/s over, as before) | coast | The floor kept the throttle at 0.58 or more even above the target, so the B-52 ran past the anchor it stops at (3 ft at 15 ft/s), turned back for it, swung 116 degrees right and 140 degrees left at a few feet a second and ran 30 ft off the taxiway corner for 6 s. Its rolling deceleration (4.8 ft/s squared) does the slowing |

Evidence is in the [aircraft variety](../formats/aircraft-variety.md#b-52-ai-missions-multiplayer-and-replay-b52-9-2026-11-16)
B52-9 section: the full Southampton cycle is on the pavement from takeoff to parking (743 ticks off before, none
after), the 80,000 lb landing at Simferopol is on it from the touchdown (1,201 ticks off before, none after).

**Update (BMB-AI2, 2026-11-16): the heavy airfield laws follow the aircraft.** **Fitted**, agent decision. B52-9's
two laws (the final's 3,000 ft lookahead and the taxi coast) were gated on `Situation::taxi_throttle_floor` above
zero. That floor is a per-aircraft ground fit, so T26-8's rolling fit would have switched them on for the Tu-26 and a
refit could switch them off. They now ask `airfield::heavy_airfield(&Situation)`, one predicate a third law can
reuse, set from `is_heavy_airfield_aircraft(AircraftId)`:

| Aircraft | Heavy airfield laws |
| --- | --- |
| B-52, Tu-26, Tu-95 (named by id; the Tu-26 and Tu-95 arms are ahead of their branches merging) | on |
| B-1B, Tu-160, B-2, F-117, F-111F, Su-34, every transport and fighter | off (the shared laws) |

`taxi_throttle_floor` still adds its throttle to the taxi law; only the coast and the lookahead moved to the flag.
The B-52 is bit-identical (floor above zero at every weight, so the same aircraft). The B-1B and the Tu-160 are kept
out because they pass `ai-heavy-*` and `ai-merged-airfield-*` on the shared laws (B1B-9, T160-8); a later aircraft
gets the laws by an arm in `is_heavy_airfield_aircraft`, not by its ground fit.

**Update (B1B-9, 2026-11-16): the B-1B needs neither of the B-52's laws.** The gate is `taxi_throttle_floor`
above zero, and the B-1B's is zero (at 477,000 lb the throttle that balances its wheels is about 0.17, under
the 0.2 bar; the B-2 about 0.13), so the B-1B flies the shared 1,500 ft lookahead and the shared taxi throttle
and no airfield code changed. Measured on Simferopol (UKR 2, 5,532 ft), centre line x 1,107,331, the AI B-1B
sent home with 40,000, 80,000 and 100,000 lb of fuel (the probe's limit): it touches down at x 1,107,331 each
time (0 ft off the line; the final swings 112 ft right of it at 224 s and settles by 236 s, where the 80,000 lb
B-52 swung 190 ft), at 158, 168 and 169 kt, rolls out and parks with 0 ticks off the pavement in all three
(14,964 to 15,669 ground samples). The taxi throttle sits at its 0.40 ceiling or under, never at a floor. The
whole Southampton cycle (`ai-merged-airfield-b1b-wing2`) and the Athens takeoff stay on the pavement. A
B-52-style 3,000 ft lookahead is therefore not applied to the B-1B, and no baseline comparison of the other
aircraft was needed (nothing in the sim changed since B52-9). Evidence:
[aircraft variety](../formats/aircraft-variety.md#b-1b-lancer-ai-missions-multiplayer-and-replay-b1b-9-2026-11-16).

**Update (T160-9, 2026-11-16): the Tu-160 and the airfield laws.** **Fitted**, agent decisions. No airfield law
changed. The Tu-160 is outside the BMB-AI heavy class (flaps-up minimum 151 kt after T160-8), so the B-52's
final and taxi-in laws (gated on `Situation::taxi_throttle_floor` above zero) do not reach it, and it needs neither:
the Southampton cycle at 100,000 lb of fuel (takeoff at 52 s, landing at 486.7 s at 107 kt, parked at 976.4 s,
100,277 ground samples, none off the pavement) and the Athens takeoff and Simferopol landing of T160-8 are on the
pavement. **Open:** at its full takeoff weight (about 570,000 lb at the land order) the AI cannot land it: it
approaches at 228 kt and flies into the ground 10,800 ft short of the runway (the AI has no fuel shedding, BMB-AI
item 3). Evidence in the [aircraft variety](../formats/aircraft-variety.md#tu-160-ai-missions-multiplayer-and-replay-t160-9-2026-11-16)
T160-9 section.

**Update (F111-9, 2026-11-16): the F-111F needs neither law.** Its wheels do not need over 0.2 throttle to taxi
(`Situation::taxi_throttle_floor` is zero: the rolling deceleration is the default 0.8 ft/s squared, 4.8 for the B-52, so the
balance at 99,999 lb is under 0.1), so it flies the shared 1,500 ft lookahead and the old taxi throttle, and
with the merge of B52-9 nothing about it changed. The full Southampton cycle at the 99,999 lb default load
(`ai-merged-airfield-f111-wing2`: airborne at 120.7 s, touchdown 172 kt, parked at 898.6 s) and the Simferopol
landing (`ai-heavy-land-f111-ukr-a2`, 162 kt, 16,000 lb of fuel) both stay on the pavement from the takeoff roll to
the parking (0 ticks off in 108,923 ground samples). No airfield code was changed, so every other aircraft is
bit for bit what B52-9 left.

**Update (T26-9, 2026-11-16): the Tu-26 under the B-52's final law.** **Fitted**, agent decision; no airfield code
changed. The B52-9 rules above are gated on `Situation::taxi_throttle_floor` above zero. Since T26-8 fitted the Tu-26's
rolling deceleration (6.0 ft/s squared, 66,000 lbf of dry thrust) its floor is about 0.66 at 213,700 lb, so the
3,000 ft final lookahead and the taxi coast reach it, and the landing at Simferopol that flew into the ground short
(T26-8) now touches down at 166 kt on the line and parks on the pavement (`ai-heavy-land-tu26-ukr-a2`; with the
lookahead forced back to 1,500 ft the same run snakes 183 ft right and 137 ft left and flies into the ground about
2,000 ft short). The full Southampton cycle at 70,000 lb of fuel is on the pavement from takeoff to parking (0 of
84,357 ground samples, `ai-merged-airfield-tu26-wing2`). **Limit:** above about 75,000 lb of fuel (219,000 lb) the AI
final sinks short on the line (80,000 lb: 3,600 ft short), the shared heavy approach-speed limit; the law holds only
while the taxi throttle floor does, which for the Tu-26 depends on T26-8's ground fit. Evidence:
[aircraft variety](../formats/aircraft-variety.md#tu-26-backfire-c-ai-missions-multiplayer-and-replay-t26-9-2026-11-16).

**Update (T95-9, 2026-11-16): the taxi-in stop of an aircraft whose wheels need power.** **Fitted**, agent decision.
One more rule, gated on `Situation::taxi_throttle_floor > 0` like the two above (the B-52 and the Tu-95; every
other aircraft's law is as it was, bit for bit).

| Rule | Value | Why |
| --- | --- | --- |
| While `stopping` at a taxi anchor, steer along the leg's own course (the bearing from the leg's start to its anchor), not at the anchor from where it is | the leg's course | The Tu-95's brakes (1.0 ft/s squared) let it roll 20 to 30 ft past an anchor it is stopping at; steering for the anchor behind it turned it 150 degrees at 5 kt and 30 ft off the taxiway, at two corners of the Simferopol taxi-in (1,357 ticks, 11.3 s off the pavement, parked at 607.1 s). Held to the leg's course it rolls straight on and stops: 0 ticks off, parked at 599.9 s |

Evidence and the baseline comparison are in the [aircraft variety](../formats/aircraft-variety.md#tu-95-bear-h-ai-missions-multiplayer-and-replay-t95-9-2026-11-16)
T95-9 section.

**Update (SU34-9, 2026-11-16): the Su-34 needs no airfield law.** **Fitted**, agent decision (no code changed).
The Su-34's flaps-up minimum is 119.8 kt, far under the heavy class's 190.5 kt, and its wheels need no throttle
to taxi (`Situation::taxi_throttle_floor` is 0), so none of the BMB-AI or B52-9 laws engage and its takeoff,
approach and rollout are the ordinary ones. The full Southampton cycle at the default load (83,091 lb) runs from the
taxi to the parking stand on the pavement (all 114,254 ground samples; takeoff roll at 27 s, airborne 74 s, touchdown
132 kt, parked 812 s), `ai-merged-airfield-su34-wing2`; SU34-8's `ai-heavy-takeoff-su34-gre-a1` and
`ai-heavy-land-su34-ukr-a2` are the Athens takeoff and the Simferopol landing
([evidence](../formats/aircraft-variety.md#su-34-ai-missions-multiplayer-and-replay-su34-9-2026-11-16)).

## The landing's rudder (2026-12-21)

A departure from retail, which never moves the AI's pedal in flight
(opinionated, T.O.R.E, John, 2026-12-21: "Aircraft should also make use of
rudder when gunning (in air or ground strafe), landing, and in general flight
maneuvers"; the law, its gate and its numbers are fitted, agent; the law is
the AI spec's [rudder in flight](ai.md#the-rudder-in-flight-2026-12-21)).

- **Gate.** The approach and the final (`AirGuidance::landing` is set for
  them only, never for the climb-out, a go-around or the flight to the
  marshal) with the gear at least 0.99 down. It replaces the 1.2 times stall
  gate of the other uses (the bomb runs keep theirs), since the final flies
  at about 1.1 times its minimum speed, and it allows the explicit wings-level
  bank held below 50 ft. Not on the ground, below the terrain floor or while
  defending. Any other airfield flight is general flight (small heading
  corrections and the ball centred, within the 1.2 times stall gate).
- **Line-up.** The last few degrees of the line-up are flown flat on the
  rudder (the whole pedal, wings level, within 5 degrees of error); beyond
  them the bank law turns as before and the pedal keeps the ball centred.
- **Crab, then decrab.** The final keeps its crab into the wind (`correction
  = -asin(crosswind / speed)` in the heading it asks for). The decrab
  (`airfield::decrab_share`) begins 2 s before the wheels at the present sink
  (`DECRAB_START_S`) and is whole from 0.5 s (`DECRAB_FULL_S`), and only below
  the 50 ft wings-level height: the pedal moves from the line-up's turn to
  holding the nose on the track wanted, whatever slip that takes, so the
  wheels touch with the nose down the runway. The whole pedal holds about 5
  degrees of slip, so a bigger crab (a 30 ft/s crosswind at a fighter's final
  speed is 8 to 10 degrees) is only partly taken out. The side force turns
  the path toward the nose within about a second, so a decrab begun 3 s out
  let the aircraft drift 4 to 5 degrees downwind before the wheels, and one
  begun 1 to 1.5 s out left half the crab. No wing-low bank: the flight
  model's side force would need about 26 degrees of bank to hold 5 degrees
  of slip.
- **Touchdown.** On the ground the airfield's ground rudder (`Control::Ground`,
  the rollout's centre-line steer and crosswind trim) takes over as before.
- **Wind.** The airfield's flight now gives the adapter the wind at the
  aircraft, so its slip is read through the air, as the strike's is.

**Measured** (180 probe landings at Simferopol, UKR, runway course about 360,
`--probe-wing-order 600:bug-out`: 20 fighters and attack jets with 4,000 lb of
fuel and the B-52, B-1B, Tu-95, Tu-160, F-111, Su-34, Tu-26, F-117, B-2 and
C-130 at a landing weight, each in the default weather (about 8 ft/s across),
calm, and 20 and 30 ft/s straight across from the east and the west, with
`TORE_WIND`; against 4090aaa5; read at the last airborne tick, from the
probe's `WHEELS ON` line, and for the base from a measurement-only trace of
the same tick):

| Wind | Touched down | Heading off the runway, mean (worst) | Drift, track less heading | Side speed, ft/s (worst) | Centre-line offset, ft | Sink, ft/s |
| --- | --- | --- | --- | --- | --- | --- |
| All | 165 to 180 of 180 | 4.67 (11.9) to 1.10 (6.3) degrees | 5.06 to 2.54 degrees | 17.8 (30) to 8.9 (22) | 5.6 to 6.1 | 7.0 to 7.0 |
| Default weather | 30 to 30 | 1.98 to 0.13 | 2.15 to 0.92 | 7.7 to 3.4 | 2.1 to 3.5 | 7.2 to 7.2 |
| Calm | 28 to 30 | 0.00 to 0.01 | 0 to 0 | 0 to 0 | 0.1 to 0.7 | 7.1 to 7.0 |
| 20 ft/s | 51 to 60 | 5.2 to 0.65 | 5.6 to 2.35 | 20 to 8.3 | 6.0 to 7.3 | 7.0 to 7.0 |
| 30 ft/s | 56 to 60 | 8.0 to 2.6 | 8.6 to 4.8 | 30 to 16.8 | 10.0 to 9.2 | 6.8 to 6.9 |

No run went around (15 did before: heavies, calm included, 300 ft or more off
the centre line within 6,000 ft of the landing point, still banked 33 to 58
degrees in their line-up, did not land in the run). The track drifts about
2 degrees downwind in the decrab (0.4 before), so the centre-line offset at the
wheels is about as before. Every landing aircraft was alive at the end (178
before: two of the Tu-26's go-arounds, in the 20 and 30 ft/s crosswinds, began
180 ft up sinking 67 ft/s and hit the ground beside the runway). There are no AI
carrier landings to compare: the airfield code and the battery have none.

## The traffic pattern (2026-12-27)

Requested by John on 2026-12-27 after a replay in which an AI B-52 with
284,000 lb of fuel, ordered to land near Simferopol, reached the first
approach gate pointing away from the runway, rolled to 57 degrees at about
230 kt with its flaps up and sank to 131 ft: "All planes should work
themselves into a pattern based on weight, and landing speed." The reference
is the FAA's Airplane Flying Handbook, chapter 8 (airport traffic patterns).
Labels: **opinionated** (John, 2026-12-27) for the rules he asked for,
**fitted** (agent, 2026-12-27) for the numbers chosen to make them fly.

### Bank protection

**Opinionated** (John: aircraft must not bank beyond what their speed
supports); the margin is the agent's, from the FAA's stall margin in a turn.

- From the climb-out to the start of the final (the climb-out, the route
  home, the marshal, a go-around's climb and every approach or pattern leg) a
  conventional AI aircraft banks no further than leaves its speed 1.2 times
  the slowest speed that holds the turn's load factor (`1 / cos(bank)`) in
  its present flaps and weight, read from the same envelope and low-speed
  lift ramp the flight model flies (`BANK_SPEED_MARGIN`).
- Slower than 1.2 times its minimum level speed it flies wings level. Slower
  than 1.05 times the minimum level speed of the flaps as commanded it also
  adds full power until the speed is back (`POWER_SPEED_MARGIN`, fitted: at
  1.2 the full power held a clean, heavy B-52 at 267 kt, above the speed its
  flaps come down at, so it could never slow for them).
- The cap reaches the steering's own roll controller, not only its
  reference model (in the first measurement it reached only the reference,
  and a pattern leg asking for 25 degrees banked to 60).
- The cap is a per-step limit on the steering adapter
  (`ControlAdapter::set_bank_cap`), set only for these airfield phases, so
  fights, strikes and formation flying are flown exactly as before.
- Not on the final: the final flies at 1.1 times its minimum by design
  (with 1.15 G of lift in hand), so the 1.2 margin would leave it no bank at
  all. The final keeps its tuned laws (wings level below 50 ft, the
  landing's rudder, the go-around rules); the pattern hands over to it
  established on the centre line.
- Helicopters, the V-22 and hovering jets are not affected.

Measured (the replay's state, B-52 at 470,000 lb, 232 kt, flaps up, clean
minimum about 229 kt): the protection allows no bank, where the old
`acos(1 / G limit)` allowed all the lift there was. With the flaps down at
203 kt the model has the lift for about 60 degrees with the margin, so the
protection alone does not stop a heavy banking steeply; the pattern's own
25 degree bank does (below).

### The pattern (B1 to B5)

**Opinionated** (John, 2026-12-27: "All planes should work themselves into a
pattern based on weight, and landing speed", after FAA ch. 8); the numbers
are **fitted** (agent, 2026-12-27) unless marked. The pattern replaces the
three straight approach gates for every conventional landing. Helicopters,
the V-22 and hovering jets keep their gates and hover.

- **Planned once**, as the aircraft leaves the marshal (or the first tick of
  an approach without a plan), from its present weight and speeds, and kept
  in the checkpoint (`Sequence::pattern`). The phase stays `Approach`, so the
  B47 missile warning still breaks off a pattern as it broke off the gates.
- **Speed** (`pattern_speed`): 1.3 times the flaps-down minimum level speed
  at the present weight, and never under 1.2 times the approach minimum.
  Before the flaps are down it flies at the flaps' speed less 5 kt.
- **Flaps on the entry**, not abeam midfield as the FAA has it: the sim has
  one flap setting, and flown clean the entry and downwind turns were far
  faster and wider than the plan (a full B-52 turned at 300 kt on a
  17,000 ft radius). Gear down from the downwind on.
- **Bank** 30 degrees; 25 for a heavy, an aircraft of at least 300,000 lb
  maximum takeoff weight (the ICAO wake class). Every turn is flown at no
  more than this, and the bank protection still applies.
- **Size**: turn radius `(speed + wind)^2 / (g tan bank)`; downwind offset at
  least half a nautical mile and at least 2.3 radii (two turns and a 15
  percent margin); the base leg far enough out that the turn onto final ends
  on the 3 degree path at or above the stability gate's height. A full
  B-52 (about 205 kt) flies a 20,000 ft downwind offset, an F/A-18D about
  7,000 ft.
- **Height** (B2): 1,500 ft over the runway for jets and heavies (FAA: jets
  and heavies higher than the usual 1,000 ft; the 1,500 is the agent's), 1,000
  ft for an aircraft whose pattern speed is 140 kt or less (the records do not
  say which aircraft have propellers). Raised to 1,000 ft over the highest
  ground under the circuit.
- **Side** (B3): left-hand unless the ground or a threat ring the aircraft
  knows lies under the left circuit and the right one is clearer.
- **Entry** (B4): lined up within 30 degrees, outside the final fix and at or
  under the path plus 100 ft, with no traffic: straight in. More than half the
  downwind offset on the far side: over midfield 500 ft above the pattern (a
  heavy at least 2,000 ft over the field), out past the downwind, then the 45
  degree entry. On the pattern side between the base turn and midfield:
  onto the downwind (FAA ch. 8 allows it). Otherwise, the centre line
  included: the 45 degree entry to midfield downwind. (An aircraft lined up
  40,000 ft out but 2,000 ft over the path and at 450 kt could not get down
  to it before the go-around gate when it was sent straight to the line-up.)
- **Tracking** (B5): each leg is a line; the aircraft heads for it along a
  circle of the radius it turns at now (its present speed and the pattern's
  bank), from where it will be 2 s ahead, and crabs into the wind on every
  leg.
- **Profile** (B5): pattern height to abeam the threshold, then a straight
  descent by track distance to the path's height where the turn onto final
  ends, then the path. More than 150 ft off it, a leg flies to its height by
  its end, no steeper than 6 degrees. No descent below the planned height in
  a turn. The terrain rules apply to the ground on the way to the leg's end;
  on the line-up onto the final they stand down as they did on the gates
  past the first.
- **Hand-over**: to the final, unchanged (its flare, decrab, heavy
  lookahead and go-around rules), once within 150 ft of the centre line and
  15 degrees of the course after the crab, and between 75 ft below and 150
  ft above the 3 degree path. A long line-up flies level at pattern height
  until the path comes down to it, as an ILS is intercepted from below (a
  final handed over below the path was at once "path lost"; one handed
  over 1,900 ft above it floated past its touchdown). A line-up that
  reaches the go-around gate without that goes around.
- The turn onto final ends 300 ft above the stability gate on the path, so
  the line-up has settled before the gate judges it; leg changes use the
  turn radius flown now, capped at 1.5 times the plan's, so an aircraft
  still slowing from a fast arrival does not turn base from miles out.
- **Final bank**: on the final above 50 ft the bank is capped at the
  pattern's bank and at what the lift holds at the present speed with no
  margin (`FINAL_BANK_CAP_ABOVE_FT`). The final's one-second heading lead
  had asked for up to 52 degrees on a few degrees of error.

### Stability gate and go-arounds (B7)

**Opinionated** (John, 2026-12-27); limits **fitted** (agent) after the FAA's
stabilized-approach criteria. Judged once per final, as it passes 1,000 ft
(a heavy) or 500 ft over the runway: within 200 ft of the centre line (a
heavy 300), within 15 degrees of the course after the crab (a heavy 20), no
more than 20 kt over its pattern speed nor 10 kt under its final speed, and
sinking no more than 15 ft/s faster than the 3 degree path. Otherwise it
goes around. A conventional go-around now goes around into the pattern:
straight ahead climbing on full power to within 300 ft of the pattern
height and past the runway's far end, then crosswind and downwind. Wings
near level for its first 400 ft. Vertical types still go around to the
marshal.

### Traffic (B8)

**Opinionated** (John, 2026-12-27: an orderly queue, never two aircraft on
the runway); the numbers **fitted** (agent).

- **Order**: a damaged aircraft first, then the aircraft on final, then the
  soonest to land by its track distance left over its speed, then the
  lowest id.
- **Spacing**: an aircraft turns base only when it will arrive at least the
  runway occupancy after the aircraft ahead of it (40 s, a heavy 60 s), and
  that long after anything on the runway now. Otherwise it extends its
  downwind, by up to 30,000 ft, then leaves for the marshal.
- **Capacity**: four conventional landings fly one field's pattern and final
  at once; the rest hold at the marshal. A straight-in needs an empty
  pattern and runway.
- **Runway**: a departure is held off the runway by a landing on its base,
  line-up, final or roll (not, as before, by one anywhere on its approach).
  A final that finds the runway taken (a landing roll, a departure on it, a
  player rolling) inside the go-around gate goes around.
- **Wing order**: a later wing member may join the pattern once the earlier
  ones are in it or down; the order and spacing keep them apart.
- **Player priority** (docs/spec/airports.md) holds AI at the marshal as
  before, and stops AI in the pattern turning base (extend, then the
  marshal).

### Final speed (B9)

**Opinionated** (John, 2026-12-27: the 173 kt final cap is lifted only for
aircraft whose safe final is faster). The final flies 1.1 times its minimum
level speed with the approach lift margin (1.15 G in hand), as before, but
no longer capped at 293 ft/s. The cap only ever bound an aircraft whose
safe final was faster, such as a fully fuelled B-52, and held it below its
safe speed. Every other aircraft is unchanged.

### Too heavy to stop (B10)

**Opinionated** (John, 2026-12-27: "Heavies should calculate runway required
for how much fuel they have, if would cause the plane to go off the runway
they burn fuel at a medium altitude pattern until they hit the threshold to
land. (say 10-15k feet at a 20 nm distance band)"). The numbers are
**fitted** (agent) unless quoted.

- Who: a conventional landing of an aircraft of 300,000 lb maximum takeoff
  weight or more, or one of the heavy airfield types (B-52, Tu-26, Tu-95).
  It checks from the inbound on and in the marshal, once a minute.
- The distance it needs at a given fuel: the 1,000 ft aim point, 400 ft of
  float, and 1.15 times its own landing roll (revised the same day: see
  [stopping distance, measured](#stopping-distance-measured-2026-12-27)). The roll is flown by the flight
  model itself, on a fresh copy of the aircraft at that weight on a flat
  runway at the runway's elevation, flaps and gear down, brakes on, throttle
  closed, from 0.95 times the final speed at that weight. The roll is calm; wind is not counted (an
  agent decision: see the findings below).
- Its landing fuel: the most fuel at which that distance fits the runway,
  found by six halvings between the landing reserve (10 percent of internal
  capacity) and its present fuel.
- A longer runway first: if it does not fit now, it diverts to the nearest
  longer runway its side may use within 150 nm on which it fits at its
  present fuel. If it never fits its runway even at the reserve, it diverts
  to the longest such runway, or lands where it is when there is none.
- Otherwise it holds, once in the marshal, until its fuel is at or under the
  landing fuel (it does not begin one for less than 1 percent of its internal capacity). The hold is a
  clockwise 5 nm orbit 20 nm from the field, on the clearest of eight
  bearings (no known threat ring over the orbit first, then the lowest
  ground), at 12,000 ft over the field or 6,000 ft over the ground under the
  orbit if that is higher. It flies at 250 kt, or its clean pattern speed if
  faster, with the heavy pattern's 25 degree bank, gear and flaps up.
- Damage overrides it: a damaged return never holds, and a hold in progress
  ends. A missile defence breaks off the marshal as before (B47); the hold
  goes on once the climb away is over.
- Recorded: the thought tree gives "holding until N lb of fuel" and
  "diverting to the longer runway N". The probe prints `predicted_ft`,
  `runway_ft` and `hold_s` per landing, and `--probe-runway-ft` gives the AI
  a notional runway length.

Measured (2026-12-27, UKR, calm). The distance a B-52 needs, with its
16,588 lb of stores aboard: 4,934 ft with 5,000 lb of fuel, 5,335 ft at its
10 percent reserve, 6,261 ft at 80,000 lb, 7,040 ft at 200,000 lb and 7,671
ft full (284,000 lb). The landing speed falls with weight because the flight
model scales its stall speeds to the weight every step. The roll is flown on
a fresh aircraft built from the model (`flight::State::landing_roll_copy`):
its stall speeds scaled for exactly the weight asked about, its flight model
state new, so the answer depends on the weight and the runway alone. (A copy
of the flying aircraft kept its present weight's stall speeds and random
state, and said a light B-52 needed 6,800 ft: wrong.) Against the flight
model's own landings it is conservative: a B-52 landing with 39,109 lb was
predicted a 3,574 ft roll (5,510 ft with the margin) and rolled about 3,120
ft from a 112 kt touchdown; one with 191,317 lb was predicted 4,839 ft and
rolled about 4,600 ft from 147 kt (rolls measured to taxi speed).

Until B11 the hold burns the fuel off at hold speed. The plan's estimate for
100,000 lb was 1.4 to 3.4 hours; B11 replaces it.

### Marshal bank (2026-12-27)

**Fitted** (agent). A conventional marshal turns at the pattern's bank, 25
degrees for a heavy and 30 otherwise, under B6's speed limit. Speed alone let
a light B-52 bank 49 degrees in the marshal after its B10 hold.

### Fuel dump (B11)

**Opinionated** (John, 2026-12-27: "We could just add a "dump fuel" function
as well, that allows a plane to quickly dump fuel in a long distance pattern
to land safely"). A T.O.R.E change for every heavy, whatever the real aircraft
could do. It replaces B10's burn-off as the way a heavy loses weight in its
hold.

- One flight model function (`flight::State::dump_fuel`): one tick dumps
  internal fuel at the internal capacity over 1,800 s (**fitted**, coordinator:
  a full load in 30 minutes, a B-52 about 170 lb/s), never under the floor it
  is given and never on the unlimited fuel cheat. It is deterministic and
  holds no state but the fuel itself, which the checkpoint already carries.
  The AI calls it; a player command can call it later.
- An AI heavy dumps while in its B10 hold, down to its landing fuel and never
  under the landing reserve (10 percent of capacity). It dumps only at or
  above 5,000 ft over the ground, and never in a missile defence, in a
  go-around's climb away, on a damaged return or at bingo fuel or below.
- Recorded: the thought tree gives "dumping fuel to N lb" on the first tick;
  the actor trace carries the target and the total dumped every tick; the
  probe prints `dumped_lbs`.
- No player key, command or wire message in 0.2.3 (John, 2026-12-27: "save
  the player fuel dump for after 0.2.3 - add that to the roadmap"; see the
  [roadmap](../ROADMAP.md#player-fuel-dump-after-023)).

Measured (2026-12-27, UKR, calm, a full B-52 of 283,926 lb fuel and its
16,588 lb of stores). On the real 5,532 ft runway: it held and dumped for
1,394 s, 239,646 lb at about 172 lb/s, joined the pattern from 12,000 ft with
no go-around, touched down at 112 kt with 39,109 lb (predicted 5,510 ft
needed) and stopped with 1,129 ft left; parked 2,312 s after its landing
began (before B10 and B11 it touched down at 164 kt and overran by 1,172
ft). With a 7,000 ft notional runway (`--probe-runway-ft 7000`): held 510 s,
dumped 86,373 lb, touched down at 147 kt with 191,317 lb and stopped with
1,081 ft left; parked at 1,789 s.

Fuel model: the dump takes internal fuel only. External tanks are not dumped
(the plan's floor is internal), and fuel burnt meanwhile counts toward the
landing fuel as usual. No conflict was found with the fuel model.

### Runway taken (2026-12-27, revised)

**Fitted** (agent). A final now goes around for a taken runway only inside
3,000 ft of its landing point (2,000 ft before the threshold, about 160 ft up
the path), not inside the 6,000 ft go-around gate. At 6,000 ft a wingman
spaced 25 s behind its leader went round while the leader, rolling out, was
about to clear (the world checkpoint scenario "AI landing at an airport").

### Pattern speed for the bank, and the flaps-down final (2026-12-27)

**Fitted** (agent), found by the before/after landing roster at Simferopol
(5,532 ft), where the F-117, the F-111F and the Tu-26 no longer landed.

- **The pattern speed leaves the pattern bank.** The F-117's pattern speed
  (228 kt, 1.3 times a minimum its flaps do not lower) is over the speed its
  flaps come down at, so it flew its whole pattern clean, where the bank
  protection allowed no bank at all: it flew its downwind straight on, never
  turned base and flew away from the field. `pattern_speed` is now never
  under the slowest speed at which the bank protection still allows the
  pattern bank (`Situation::turn_minimum_fps`, read from the same envelope
  rows and lift ramp as the protection, the clean 1 G stall raised in 2 %
  steps): the flaps-down one when the pattern is flown with the flaps down,
  the clean one when it is flown too fast for them. A fighter, the B-52 and
  the other aircraft whose pattern already left them the bank are unchanged.
- **The final aims at its flaps-down speed.** With the 293 ft/s cap gone
  (B9) the Tu-26's final (1.1 times its clean minimum, 221 kt) was over the
  speed its flaps come down at, so it kept them up all the way down, touched
  down at 211 kt and ran 1,774 ft off the runway; the cap used to slow it
  through the flaps' speed. A conventional final now aims at its flaps-down
  final speed (1.1 times the flaps-down minimum, never under the approach
  minimum) whenever that is under the flaps' speed, so it slows through it
  and lowers them; a final whose flaps-down speed is still over the flaps'
  speed keeps its clean final as before, and once the flaps are down the law
  is the old one. The stability gate's "10 kt under the final speed" reads
  the same speed. Vertical types are unchanged.

Measured, calm, before (base 9d4ae9bf) and after: F-117 at 7,000 lb, 174 and
182 kt at touchdown, 1,822 and 1,496 ft of runway left; Tu-26 at 70,000 lb,
167 and 169 kt, 37 ft left and 110 ft past the end. The Tu-26 is a B10 heavy
that cannot stop on this runway at any fuel by the calculation (7,673 ft
now, 5,796 ft at the reserve), with no longer runway in reach, so it lands as
it is (John: "land heavies as they are").

### Final speed (B9), measured effect (2026-12-27)

**Fitted** (agent), correcting the B9 note above: "every other aircraft is
unchanged" was wrong. The cap also bound aircraft whose 1.1 times their
minimum is over 173 kt, and these now touch down faster: the F-117 (its
minimum is its lowest envelope row, which the flaps do not lower; 192 kt on
its final at 7,000 lb, 182 kt at the touchdown against 174 kt before, and
207 kt at full fuel against 195 kt) and the F-111F at full fuel (184 kt
against under 180 kt). The battery's touchdown bounds for the two at
Southampton (12,000 ft, about 7,000 ft left) are raised to 215 and 190 kt.
The fighters, the transports, the B-2, the B-52 and the Tu-95 are unchanged
or slower.

### Parking in landing order (2026-12-27)

**Fitted** (agent). A conventional landing takes its parking slot as it stops
on the runway, in landing order, not as it leaves the marshal. The slot it
reserved leaving the marshal still counts against the airport's nine, so the
marshal cannot release more aircraft than there are slots. As it stops it
takes the free slot whose leg from the taxi-in's last anchor passes no held
slot (within 100 ft), choosing among those the one that blocks the fewest
free slots, then the lowest number. Its slot is saved in the checkpoint as
before; no new state. Helicopters and hovering jets keep the slot they hold.

Why: in `ai-merged-airfield-f18-wing4` (Southampton, FRA 24) wingmen 1-3 and
1-4 left the marshal a second apart and were given slots 1 and 2; 1-4 landed
first, parked in slot 2, and 1-3 taxied to slot 1 through it (a collision at
1,397 s). Southampton's slots stand in a lane south of the apron's entry,
slot 2 nearest. The rule makes no wingmate wait for another.

`--airfield-audit` checks the rule at every airport: filling each apron in
landing order from empty, no landing's leg passes a held slot at any of the
1,028 airfields (`parking_order_blocked=0`). An apron that starts with a slot
held in the middle of its line (a ground-started aircraft sitting on it) can
still leave slots behind it reachable only past it; that count is reported
(`parking_past_held`) but not checked.

### Stopping distance, measured (2026-12-27)

**Fitted** (agent), correcting the distance in
[too heavy to stop](#too-heavy-to-stop-b10). The copy's roll ran long
against the flight model's own landings for two reasons, both fixed:

- It started at 0.95 times the final speed. The AI's flare closes the
  throttle for the minimum level speed with the flaps down, and the heavies
  touch down 0 to 5 percent above it: a B-52 at 39,000 lb at 112 kt, where
  the copy started at 117.6. The copy now starts at that minimum.
- It rolled with the elevator free, so its nose rose 1.8 degrees and its
  wheels carried less of its weight. It now holds the rollout's elevator
  (`ROLLOUT_ELEVATOR`), as the AI does.

Together these took the B-52's copy from 3,573 ft to 3,047 ft against the
3,116 ft it rolled, and the Tu-26's from about 5,000 ft (its share of the
old 7,673 ft) to 4,138 ft against 4,239 ft. What is left, measured over the
heavies of the roster in calm air (Simferopol, 5,532 ft):

| Aircraft, fuel | Touchdown | Copy's roll | Rolled | Rolled / copy | Past the threshold |
|---|---|---|---|---|---|
| B-1B, 80,000 lb | 153 kt | 1,738 ft | 1,901 ft | 1.094 | 1,305 ft |
| B-2, 60,000 lb | 132 kt | 1,339 ft | 1,380 ft | 1.031 | 1,302 ft |
| B-52, 80,000 lb | 130 kt | 3,674 ft | 3,844 ft | 1.046 | 1,338 ft |
| B-52, full, after its hold | 147 kt | 4,441 ft | 4,604 ft | 1.037 | 1,321 ft |
| Tu-160, 67,000 lb | 98 kt | 2,123 ft | 2,124 ft | 1.000 | 1,307 ft |
| Tu-26, 70,000 lb | 169 kt | 4,138 ft | 4,239 ft | 1.024 | 1,403 ft |
| Tu-95, 60,000 lb | 121 kt | 4,067 ft | 4,074 ft | 1.002 | 1,345 ft |

In the 20 ft/s crosswind every roll was the same or shorter. The distance a
landing needs is now the 1,000 ft aim point, 400 ft of float (the wheels met
the runway 302 to 409 ft past the aim), 1.05 times the copy's roll, and 300
ft kept in hand at the end (it was 1,000 + 400 + 1.15 times the roll). The
residual 0 to 9 percent is the touchdown speed above the minimum; 1.05 with
300 ft puts every heavy that holds 330 to 580 ft short of the end. (With
250 ft the full B-52 stopped 204 ft short in the battery's default wind; with 300 ft, 248 ft.)

Measured after the change (calm / 20 ft/s crosswind):

| Aircraft, fuel | Before: hold, dumped, left | After: hold, dumped, left | Parked |
|---|---|---|---|
| B-52, 284,000 lb | 1,394 s, 239,646 lb, 1,119 / 1,262 ft | 934 / 934 s, 159,916 / 160,044 lb, 332 / 471 ft | 1,958 / 1,981 s (2,347 / 2,386 before) |
| B-52, 80,000 lb | about 232 s, 37,815 lb, 1,095 ft | no hold, 350 / 469 ft | 600 / 602 s |
| B-1B, 80,000 lb | 260 s, 36,629 lb, 2,753 ft | no hold, 2,326 / 2,347 ft | 666 / 695 s |
| Tu-26, 70,000 lb | no hold, 110 / 60 ft past the end | 238 / 238 s, 13,883 / 13,882 lb, 339 / 412 ft | 1,087 / 1,105 s |
| Tu-95, 60,000 lb | no hold, 113 / 287 ft | 470 / 469 s, 37,502 / 37,558 lb, 368 / 574 ft | 1,655 / 1,661 s |
| B-2, 60,000 lb | no hold, 2,850 ft | no hold, 2,850 / 2,873 ft | 625 / 635 s |
| Tu-160, 67,000 lb | no hold, 2,101 ft | no hold, 2,101 / 2,218 ft | 714 / 716 s |

The Tu-26's final (agent decision): since B9 it flies 1.1 times its
flaps-down minimum, 184 kt at 68,500 lb, where the retail 173 kt cap held it
before; it touches down at 169 kt (167 before) and 85 ft further on, and ran
past the end. The final speed rule is kept (it is every aircraft's lift
margin on the final); with the corrected distance the Tu-26 now knows it
does not fit at 70,000 lb and dumps 13,900 lb first. The Tu-95 now holds
too: it stopped 113 ft from the end before, inside the 300 ft kept in hand.
Its roll hardly shortens with weight (5,449 ft needed even at its 10 percent
reserve), so it dumps down to about 20,700 lb.

### The way out to the hold (2026-12-27)

**Fitted** (agent). A heavy that finds on its inbound that it must hold goes
to its hold from there, not first to the marshal 60,000 ft from the field,
and on the way out it flies round the known rings it would cross, by the
way-home rule ([the way home](ai-strike.md#update-sam-check-corrections-2026-12-27-heavies-only-height-the-way-home)): out of a ring by the
shortest way, then round. The orbit was already chosen clear of every known
ring.

Measured: a Tu-160 Quick Mission wing at the Ukraine column with a lone
SA-6 48,000 ft from its home runway (`ai-strike-*` setup with the SA-6
placed 4,000 ft beyond the column, run to 3,600 s): it calls "target
defended, RTB" and leaves the ring, then holds and dumps from 314,000 to
224,000 lb and lands. Before, both aircraft flew on to the marshal and out
to the hold through the ring, 20,900 and 14,600 ft inside it; now neither
comes closer than 4,000 ft outside it until the hold ends. The way from the
hold into the pattern, and the pattern and runway themselves, lie inside
that ring here (the runway is 21,600 ft inside it); a ring round the field
is not flown round, as on the way home. One aircraft joined over the field
from the hold's far side and crossed 35,500 ft inside the ring on the way.
The strike's way home and the hold do not both steer: the way home is the
inbound's, the hold's the marshal's.
