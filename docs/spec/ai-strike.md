# AI strike behaviour

> **T.O.R.E: Tasteful Opinionated Reverse Engineered.**
> The thing being reverse engineered is the *experience*, not the executable. We
> trace what a player does and what the game does back, down to the numbers they
> would notice. How the original code achieved it is history: useful evidence,
> never a blueprint. If a sentence below reads like an instruction to reproduce
> the original's internals, it is out of date.
> <!-- tore-header v2 -->

Specification, 2026-10-11, for the AI strike round (slice ST-S). Status:
**specified, partly built**: the ground picture ([What the AI
knows](#what-the-ai-knows), and the threat inputs of [Perceived threat and
available speed](#perceived-threat-and-available-speed)) is built (ST-P), the
strike cockpit and shared release (ST-C), and the strike tactics for
fighters, attack jets and heavies (ST-T: target, store and pass choice, the
skill circle, release, exit, re-attack, defence and home; [How the AI flies a
pass](#how-the-ai-flies-a-pass)), its attack maneuvers (ST-T2: the
inverted roll-in and planned dive, gun runs, rocket pop-ups and dives, drag
bomb laydowns, the lead on moving targets, the heavies' mission height), the
helicopters' and the AC-130's
families (ST-F: [Helicopters](#helicopters), [AC-130](#ac-130)), AI lasing
and buddy lasing (ST-L: the hold on its own bomb, the lase duty a wing order
calls, a designator lasing for its wing, dropping on a buddy's spot;
[Lasing](#lasing)), the flight lead's ground orders and Quick Mission roles
(ST-O), the takeover of a human's attack (ST-K) and the helicopters' own
defence and their place as Quick Mission wingmen (ST-H: [Helicopter
defence](#helicopter-defence), [AI helicopters in Quick Mission](#ai-helicopters-in-quick-mission)). John asked for AI that attacks the ground and
authorised the work for this round (answers of 2026-10-11, folded in below). The
slices that build it are listed in [Source notes](#source-notes).

For a player: AI aircraft learn to bomb. A strike wing flies to its target,
picks a pass, drops, gets out, comes back until the target is dead or the
stores are gone, then goes home. Your wingmen strike on your orders. A pod
carrier can light the target for you or for a laser bomb carrier. If you give
your plane back mid-attack, the AI can finish the attack with your settings.
Fighters, attack jets, heavy bombers, helicopters and the AC-130 all do it,
each in a way that suits it.

The AI uses the player's weapon systems in [air-to-ground](air-to-ground.md).
[AI behaviour](ai.md#b14-surface-attack-and-egress) records what the retail
scripts establish and what remains open.

An unfinished ground assignment survives the loss of the last hostile aircraft.
The whole strike wing stays on that assignment until its strike controller
finishes, including egress. Absence of air threats is not mission completion.
Fuel, damage and explicit return orders still take priority. This implements
John's correction of 2026-10-15; no new fuel threshold is introduced.

## How to read the labels

Every rule below carries one label, as [AGENTS.md](../../AGENTS.md) defines
them.

| Label | Meaning |
| --- | --- |
| **retail** | Established from the retail scripts, records or executable ([AI behaviour](ai.md), [AI formats](../formats/ai.md)) |
| **spec-derived** | Taken from another spec in this directory |
| **fitted** | Chosen by an agent because the original's value is not known; the rule and constants are written down |
| **opinionated (John, date)** | A design John asked for or approved |
| **opinionated (agent)** | A design choice an agent made, never attributed to John |
| **unknown** | Insufficient evidence; see [Unknowns](#unknowns) |

## What retail does, and what changes

Retail FA's AI does strike, simply. A script picks one of four passes by dice
(straight run, pop-up, fast-high, dive bomb), the weapon service releases
whenever its check passes, and each AI bomb is re-aimed to land within 100 ft
of its target ([B14](ai.md#b14-surface-attack-and-egress), [B42](ai.md),
[bomb notes](../formats/weapons.md)). It has no buddy lasing and no AI lasing for
players. Its Quick Mission already sends friendly bomber-class wings at ground
targets ([Who strikes](#who-strikes)).

John's answers change the shape of it. All of these are opinionated (John,
2026-10-11):

| Retail | This spec |
| --- | --- |
| AI bombs are moved to land within 100 ft of the target | **No re-aim.** The AI flies the pass through control inputs and releases from the same delivery and guided solutions a player uses. Skill sets the release circle for unguided weapons ([Skill](#skill-and-release-precision)) |
| The pass is a random choice | **No dice.** The pass is a fixed function of perceived threat and available speed, limited by bombing class and weapon ([Pass choice](#pass-choice)) |
| A heavy bomber flies a high pass at 10,000 ft or more | Heavies bomb level from a minimum of 5,000 ft AGL, or the mission's airborne height if higher, raised by perceived threat ([Heavies](#heavy-bombers)) |
| No buddy lasing | The AI lases for its wing and for you, and drops on your spot ([Lasing](#lasing)) |
| Orders reach air targets only | Wingmen strike on the flight lead's orders, ground targets included ([Orders](#orders-from-the-flight-lead)) |

Randomness is kept as low as it can be (John, decision 13). Every choice below
is a function of the situation. The only dice left in a strike are the ones the
player's weapons already have: a bomb's up to 1.5 degree scatter in heading and
pitch ([bomb motion](air-to-ground.md#bomb-motion), half of retail's 3, John 2026-10-11), and the existing
seeded draws for hit rolls and countermeasures.

## Who strikes

| Rule | Label |
| --- | --- |
| Every AI family can strike: fighters, attack jets, heavies, helicopters and the AC-130 | opinionated (John, 2026-10-11) |
| The behaviour is side neutral. Any side's wing with the Strike role strikes | opinionated (John, 2026-10-11) |
| Quick Mission gives each wing a role, **CAP** (today's behaviour) or **Strike**. It is the wing's objective in the creator: "Strike the ground target" is a choice for friendly wings 2 and 3 (not the player's wing, not Redfor) and takes effect once a ground target is set; "Combat air patrol" and the other objectives are CAP. The default objective, "Use mission setting", gives a wing of **bomber-class** aircraft (the type's class word 0x4000, retail's own test) the Strike role when a ground target is set, and every other wing CAP (John, 2026-10-11, answering item 9). A Strike wing flies to the objective, strikes, goes home. Its loadout is the loadout page; a Strike wing with no surface stores is told so. An aircraft that carries no store that can attack a ground target never takes the role, whatever its class word or its wing's objective (slice H3, agent, for the CH-47: its wing flies CAP and is not sent home as a striker with nothing to strike with) | opinionated (John, 2026-10-11); the bomber-class default is retail's rule |
| **Retail's rule, recorded beside it** ([ST-R](../formats/ai.md#strike-maneuvers-steering-frame-and-orbit)). Retail Quick Mission has no role setting. When a ground target is set, every *friendly* bomber-class wing (A-4E, A-6, F-117, B-52, AC-130U, AH-64, Mi-24, Su-24, Tornado) is given ground classes (ship, tank, vehicle, structure) to attack and defend and fighters to evade, and attacks what it sees within about 26,400 ft. Fighter-class wings (A-10, A-7, AV-8B, Su-25 included) stay air only. No wing is ever given SAMs or AAA, so retail has no SEAD. Enemy wings never strike. How the wings reach the area is open. T.O.R.E follows the bomber-class default and adds the per-wing choice on top; the player can set any friendly wing 2 or 3 to Strike or to CAP | retail (rule), opinionated (John, 2026-10-11) for the choice |
| Redfor can strike but Quick Mission gives Redfor no air-to-ground objectives, so no Redfor wing is tasked in Quick Mission. Imported missions can task any side later | opinionated (John, 2026-10-11) |
| PvP: a Blue Strike wing goes after Redfor's protected objects ([objectives](surface-defenses.md#objectives-scoring-and-debrief)); Redfor wings stay CAP and defend | opinionated (agent) |
| The player's own wingmen follow the player and strike on orders only. They never wander off to bomb on their own, even on loose control | opinionated (John, 2026-10-11) |
| An AI lead that inherits a wing whose human was striking continues that target, then the objective, before any air search (extends [the lost human leader rule](ai.md)) | opinionated (agent) |

Reactions while striking use the Mission Creator's vocabulary (retail manual
p. 169): ground targets **attack**, aircraft **defend**, SAMs and missiles
**evade**.

| Reaction | Rule | Label |
| --- | --- | --- |
| Attack | The striker works its target until it dies or no usable store is left, then the next target, then home | retail (waypoint completion, [B48](ai.md#b48-routes-fuel-and-recovery)) and manual |
| Defend | It engages an aircraft only if that aircraft has fired at the wing or locked it, or is inside 5 nm and facing it (the [B02](ai.md) test). Otherwise it presses on | fitted |
| Evade | Existing [B47](ai.md#b47-threat-warnings-countermeasures-and-reason-priority) reactions and countermeasures, unchanged. With a ground target retail evades by climbing on the same course to at least 20,000 ft | retail |
| Out of surface stores | A wing with missiles left and loose control may take up free air engagement | opinionated (John, 2026-10-11) |

## One cockpit, two pilots

The ground-attack state a human uses is one record per aircraft, the **strike
cockpit**: the target (a ground object, a sight pin point, or none), the
selected station and armed state, the delivery mode (CCIP or LVL), the seeker
mode (CUED or BORE), the sight (track, pin, look, zoom) and the laser with its
hand setting. It holds what the kept cockpit of a given-back plane already holds, made the
single home of the state.

- A human edits it with keys, as today.
- The AI edits it from its strike controller (target, station, laser on or
  off) and leaves everything else alone.
- One release function serves every launcher, human or AI: packs, pod rounds,
  scatter, guided flights, laser spots. AI rows no longer build a plain
  projectile.
- Guided flights find their launcher by aircraft, not by "the player", so an AI
  laser bomb, JDAM or AT-2 guides exactly as a player's does.

All opinionated (John, 2026-10-11: "one cockpit, two pilots" and
[takeover](#takeover-and-handback)); the record layout is an agent design.

Built (slice ST-C): the record, the shared release and the AI's entry to it
are described in [architecture](../ARCHITECTURE.md#the-strike-cockpit). The AI
releases on the shared solution with no re-aim; when it releases, and its
skill's aim for unguided weapons, are the strike tactics' ([How the AI flies a
pass](#how-the-ai-flies-a-pass)).

## What the AI knows

| Rule | Label |
| --- | --- |
| Briefed targets (the objective's template objects, flagged for Redfor in Quick Mission) are known from the start. This is the briefing, not a sensor | fitted (retail missions name a target object) |
| Anything else must be seen. A strike actor builds the same ground lists as a player (A-G radar, FLIR, eye) at the retail 6 s rebuild, from its own aircraft | spec-derived ([air-to-ground](air-to-ground.md#ground-contacts-and-channels)), rebuild cadence retail |
| Air-to-air actors are unchanged: surface objects enter only a Strike actor's picture, so CAP wings behave as before | opinionated (agent) |
| A wing tasked as SEAD (a Wild Weasel assignment, retail manual p. 169) has the objective's air defences in its briefed set | retail manual, opinionated (agent) for the set |
| Target order: nearest first, at most two attackers on one object (the [B41](ai.md#b41-target-retention-eligibility-and-ranking) allowance) | spec-derived |
| After the briefed targets are gone, a striker with stores left attacks hostile ground objects it has seen within 10 nm of the objective, then goes home | fitted |
| The briefing is Quick Mission's destroy targets (flagged 0x80) of another side than the striker's, with their centre as the objective point. Redfor's are its own, so a Redfor striker is briefed on nothing (the capability is the same on both sides) | opinionated (John, 2026-10-11) for the sides; centre opinionated (agent) |
| A briefed or ordered object's place and whether it stands are known (retail's preferred-target test reads them directly). Its sensors decide only whether it is *perceived* | fitted |
| A SEAD striker is one carrying an anti-radiation store; its briefing adds the hostile armed units and radars within 5 nm of the objective point (the distance Quick Mission's Red defends within). Since 0.2.2 it leaves out the shoulder-fired SAM teams (below): no briefing knows where they hide | opinionated (agent), radius fitted; teams left out T.O.R.E opinionated (John, 2026-10-29) |
| An ordered ground target (a flight lead's order, a taken-over designation) is known like a briefed one and outranks the briefing; it gives even a CAP wingman a ground picture while it stands | retail (the ordered object is the only candidate) |
| The A-G radar list (radar on and working) and the FLIR list follow the player's page rules (class, listing flag, visibility distance, range box, volume, signature, weather, clear line). The AI reads both, and its eye, at once, without switching its scope | spec-derived; reading all at once opinionated (agent) |
| The eye sees a standing, listable object on the ground inside the visual sensor's volume and range, with a clear line, and no farther than its own visibility distance (`maxVisDist`) when the type gives one; at most 50, nearest first | fitted |
| **Hidden shoulder-fired teams** (since 0.2.2). A shoulder-fired SAM team (a MANPADS site: SA-7, SA-14, SA-16, FIM-92 and Mistral in the retail data) stays off the picture until the aircraft spots it. The record marks no such team; TORE takes a SAM-class unit, not a ship, with the hit points (5) and the foot pace (`_maxSpeed` 10) of men ([shoulder-fired teams](../formats/surface-units.md#shoulder-fired-teams)). No briefing names it, the A-G radar and FLIR lists leave it out, and the eye lists it only within **2,000, 3,000, 3,500 or 4,000 ft** (Novice, Average, Experienced, Ace), slant range, shortened by the weather's visual effect between them, where every other missile or gun site is listed from 19,968 ft. Once spotted it is known like any site it has seen. **A launch gives it away**: a team with a round in the air at the aircraft, or at a friendly the aircraft holds in its air picture while the team is within its own 19,968 ft listing distance, is known from the next quarter-second refresh, so its later shots come from a known site. The picture is not shared between wingmen today, so each aircraft learns of a team for itself. Vehicle SAMs (SA-9, SA-13, SA-6 and the rest) and guns are listed as before. A team that is one of the mission's targets is not hidden (the briefing names it). The player is treated the same, with the Ace's spotting distance ([hidden shoulder-fired teams](air-to-ground.md#hidden-shoulder-fired-teams)). This applies to every AI striker, helicopters and jets: a strike or SEAD run that used to plan round a team it had seen from 19,968 ft may now be ambushed by it | T.O.R.E opinionated change requested by John, 2026-10-29; the distances and the friendly's reach fitted (agent) |
| Between rebuilds, listed contacts follow their objects every quarter second, as the player's pages do | spec-derived |
| Neutral scenery never enters the picture (it would fill the 50-entry lists ahead of sided objects) | opinionated (agent) |
| A perceived object stays known at its last perceived place until it is destroyed or leaves the world | fitted |
| Every briefed target fully attacked (two others on each): the striker waits for one to free up, rather than taking a third place or an opportunity target | opinionated (agent) |

Built (ST-P): the picture is `tore_sim::ai::awareness::ground::GroundPicture`,
one per striker (`AiActor::ground_picture`), refreshed by
`AiMission::observe_ground`; the selector is
`tore_sim::ai::targeting::select_strike_target`. The bridge
(`tore_world::ai_wings::ground`) briefs strikers and describes the ground
objects. The role is `engagement::StrikeRole`, CAP by default; the Quick Mission
objective "Strike the ground target" (`GroupObjective::Strike`) and the
bomber-class default set it (`AiWings::apply_strike_roles`).

## Perceived threat and available speed

The two inputs to every tactical choice. They are read from what the AI
actually has: its sensors, its RWR and its warnings. An object it has not seen
does not count. Both are opinionated (John, 2026-10-11, "base tactics around
perceived threat and available speed"); the levels and numbers are agent
choices (opinionated, agent) unless marked.

**Perceived threat** is the highest level that applies. A defence "covers" a
point when that point lies within the defence's own maximum engagement range
(its weapon record) of it.

| Level | Name | Applies when |
| --- | --- | --- |
| 0 | Clear | None of the below |
| 1 | Air | A hostile fighter is in the picture within 30 nm, or an air-to-air warning sounded in the last 10 s |
| 2 | Guns | A known AAA site covers the target point or the planned release point |
| 3 | Missiles | A known SAM site with a working radar or seeker covers the target point or the planned release point, or a surface-to-air missile warning sounded in the last 10 s |

**Available speed (energy)** is **Good** when the aircraft's speed is at least
its corner speed at the current altitude, loaded (the corner query of
[B05](ai.md)), and **Low** otherwise. The **dive gate** is the retail dive
condition with the dice removed: altitude AGL and horizontal distance to the
target both at least max(10,000 ft, twice the turn radius) ([B14](ai.md#b14-surface-attack-and-egress),
retail).

**Retail's threat geometry**, the only one it has ([ST-R](../formats/ai.md#strike-maneuvers-steering-frame-and-orbit); it reads no threat rings or weapon ranges): a ship threat is ignored beyond 40,000 ft and any other beyond 30 statute miles; between 20,000 ft and 30 miles it is ignored unless the aircraft is within 100 degrees of the threat's nose; inside 20,000 ft it is always evaded (if its class is in the evade set). Speed enters retail's pass choice only through turn radius. These bands (20,000 ft, 30 miles, 100 degrees) are the inputs the levels above are built from, not the levels themselves: the levels stay opinionated (agent), and the Air level's 30 nm is close to retail's 30 statute miles (26 nm).

The picture is rebuilt at the 6 s cadence. Inputs are read when a pass is
chosen and again before each re-attack, never in the middle of a pass, so the
choice cannot flicker.

How the inputs are built (ST-P, `awareness::ground::ThreatPicture`):

| Input | Rule | Label |
| --- | --- | --- |
| Known defences | Every briefed defence that stands and every perceived armed unit or radar, of any side, with its missile reach (the farthest launch zone of its missiles), its gun reach (the farthest launch zone of its guns), whether it is a radar and whether it can guide (its battery's radar stands, or it guides by itself) | spec-derived; reach from the launch zones fitted |
| Covers | A point lies within the reach as a straight-line distance from the site; a missile site covers only while it can guide | spec-derived |
| Fighters | The hostile fighters of the striker's current air picture within 30 nm, nearest first, with the angle off each one's nose | spec-derived |
| Retail geometry | Each known defence and fighter answers retail's ignore-or-evade test; the angle off the nose is measured in the horizontal | retail bands; horizontal angle fitted |
| Warnings | The caller supplies whether an air-to-air or surface-to-air warning sounded in the last 10 s | spec-derived |

## Pass choice

The pass is chosen once per attack run, 10 nm from the target and again before
each re-attack. The four retail passes keep their retail shapes
([B14](ai.md#b14-surface-attack-and-egress), retail); only the choice is new.

| Pass | Shape | Label |
| --- | --- | --- |
| Straight run | Fly at the target until 2,000 ft horizontal, then exit | retail |
| Pop-up | Approach 500 ft above the target until within 10,000 ft, pull up 25 degrees, then point at the target until 1,500 ft or it is no longer ahead. Aim is the target's own position (0 to 359 ft right of it in retail, see below) | retail |
| Fast-high | Approach 5,000 ft above, straight on at maximum speed after 2,000 ft | retail |
| Dive bomb | Entry only at the dive gate. Approach at a point H = max(2R, AGL at entry) above the target at corner speed until horizontal distance is under 1.5R. Roll-in: hold the bearing to the target at that moment, level, bank 180 (inverted), corner speed, until under R. Pull to 90 degrees nose down (flown at the aircraft's `maxDive`, -80 on every fighter and attack jet) and hold until AGL is under max(2R, 2,000 ft). Roll out on the roll-in heading plus 180 at corner speed, a split-S pull-through to level. Then climb 25 degrees for 10 s, then the exit run. R is the turn radius, V squared over 43.6 G ft | retail ([ST-R](../formats/ai.md#strike-maneuvers-steering-frame-and-orbit)) |
| Level run | Straight and level at or above the release floor, with the LVL cue, for bombs dropped from altitude | opinionated (agent); the heavies' retail high pass is the model |
| Laydown | Down to a low level height (at least 500 ft, higher if the fuze's arming or the bomb's fragments need it) 8,000 ft short of the aim, then level with the LVL cue: the drag (retarded) bomb delivery | opinionated (agent, ST-T2) |
| Strafe | Approach 3,000 ft above the target, roll into a 15 degree dive at the aim, gun bursts on the cue, cease fire at 2,000 ft slant or 500 ft above the ground, exit | opinionated (agent, ST-T2) |
| Orbit | Left-hand pylon turn around the target | retail for the family, numbers [fitted](#ac-130) |

**The choice** for fighters and attack jets with unguided bombs, first row that
applies:

| Order | Condition | Pass |
| --- | --- | --- |
| 1 | Energy Low and threat Guns or Missiles | **Regain**: do not enter; fly the exit leg (climb 10 degrees at maximum speed) until energy is Good, then choose again |
| 2 | Threat Missiles | Pop-up (a low approach under the radar, a short climb, release, down) |
| 3 | The dive gate holds | Dive bomb |
| 4 | Otherwise | Straight run |

**Other weapons and a kept delivery mode**, applied before the table:

| Case | Pass |
| --- | --- |
| Seeker missiles and HARM (stand-off) | Fast-high when energy is Good, else straight run; the approach ends at the store's release range. Retail's guided release rule is the model: a guided round only inside 10,000 ft or half the weapon's maximum range, one guided round in flight at a time (retail, [weapons](../formats/weapons.md#ai-release-against-ground-targets)) |
| Rockets | The bombs' table (slice ST-T2): pop-up under threat Missiles, dive at the dive gate (from 6,000 ft, rolled in at 25 degrees), else a straight run with a shallow dive. ST-T flew rockets straight only, because the push that points the nose down after a pop was too slow; the roll and pull ([How the AI flies a pass](#how-the-ai-flies-a-pass)) fixed that |
| Guns (strafing) | Strafe (slice ST-T2); attack jets strafe after their bombs and rockets are gone; regain first, as the table's row 1 |
| Drag (retarded) bombs | Laydown (slice ST-T2): the low level pass is what a drag bomb is for; regain first, as the table's row 1. The retained launch-retard classification (under 95%, the Mk 82 Snakeye's 66%) selects a drag bomb; its actual release inherits full aircraft velocity |
| Laser bombs, JDAMs | Level run (or a shallow run) to the weapon's reach. A glide bomb the sight says cannot reach from the aircraft's height or speed (its life runs out first) is approached in a descent of 400 ft/s, never below the release floor (fitted, agent, ST-L) |
| Taken over with LVL kept | Level run whatever the table says |
| Taken over with CCIP kept | The table's pass, flown as CCIP |

**Retail quirks the pass copies and does not copy.** Retail's pop-up pull (`homeAngle 0 25 0 corner 4`, helicopter 30 degrees for 6 s) is written with the speed in an ignored slot, so it requests *minimum* speed during the pull and bleeds speed for 4 s (6 s). The final pop-up leg aims 0 to 359 ft right of the target because a bearing was used as feet. **Recommendation, opinionated (agent): do not copy either.** The pull holds corner speed, or the speed the pass choice needs, and the final leg aims at the target, because John asked that tactics follow perceived threat and available speed (decision 3), and a pass that throws away its own speed under threat Missiles contradicts that. The pass shape (offsets, angles, durations) is retail's. Say so to John if he would rather have the retail bleed (item 10).

**The steering frame** (retail, same source): a pass offset is added to the target's position (in feet, x to the target's right, z ahead, rotated by the *target's* heading; y straight up from the target's height) and the aircraft flies straight at that point. A "low approach" is therefore a straight line to the point, level only because pitch requests within 3 degrees snap to level while the point is 3,000 ft or more away. Pitch is clamped to the aircraft's climb and dive limits. The AI takes this frame for the offset passes; its pilot flies the line through control inputs ([Skill](#skill-and-release-precision)).

Release floor, a minimum altitude AGL for dive and level releases, taken from
the retail manual's advice (3,000 ft lightly defended, 5,000 ft or more
defended; advice, not enforced by retail) and made a rule here: **3,000 ft**
under threat Clear or Air, **5,000 ft** under Guns or Missiles. Opinionated
(agent). Pop-up releases are below it by design and are the Missiles answer.

The bombing class limits the choice (next section). Every pass is also
available to the headless driver by name, so a test can force each one; that
changes nothing in play.

## Bombing class

Each aircraft's class comes from its imported record, so a new aircraft needs
no code (John, 2026-10-11: "maybe we go by weight so we don't have to keep
programming it in"; thresholds accepted by John, decision 19). The test runs in
this order. Fields are in [the aircraft table](../formats/fa-aircraft.csv).

| Order | Class | Test on the record | Passes allowed |
| --- | --- | --- | --- |
| 1 | Helicopter | Lift kind helicopter or tiltrotor (retail `no_lift`) | Pop-up and stand-off fire; never dive |
| 2 | Gunship | The record gives it the linked-gun gunsight ([AC-130 guns](ac130-linked-guns.md)) | Orbit |
| 3 | Heavy | Maximum takeoff weight 150,000 lb or more, or positive G limit 3 or less | Level run only; stand-off missiles from level flight; no dive, pop-up, rockets or strafe |
| 4 | Attack | Top speed 700 kt or less | Retail fighter passes, plus strafe and rocket re-attacks after the bombs, and a lower ingress |
| 5 | Fighter | Everything else | The four retail passes and the level run |

- **Retail check.** Over the 145 retail aircraft records the rule agrees with
  retail's own AI script binding for 142. The three differences are the B-1B
  (retail binds the fighter script; the rule makes it a Heavy, as John wanted),
  the Aurora (rule: Fighter; carries no ground stores) and the Blimp (rule:
  Helicopter by lift; no stores). A test pins this census.
  Class thresholds are **opinionated (John, 2026-10-11)**, the order and the
  top-speed test **opinionated (agent)**; retail has only the script binding
  (retail: fighter, bomber, helicopter and the AC-130's own).
- **The current import.** Helicopter: AH-64, Mi-24, V-22, CH-47 (the CH-47 and the V-22 carry no surface store, so they never strike). Gunship:
  AC-130U. Heavy: C-130, E-3, Il-76, E-2C, B747, A310 (none carries ground
  stores today). Attack: A-4E, Su-25, AV-8B, A-7, A-10, MiG-17F. Fighter: every
  other imported aircraft, the F/A-18D included. The F-22 uses its bay as in
  [weapons](air-to-ground.md#weapon-classes).
- **Override.** An optional per-aircraft override, a data table keyed by PT
  resource name (`OVERRIDES`, empty for every current aircraft), for the day
  the rule is wrong for one (the F-117, which retail flies at 5,000 ft level,
  is the likely first). A new import adds nothing to it; only a wrong class
  does. Opinionated (agent).
- **The player's default.** The class sets only the **default** bomb mode: a
  Heavy selects LVL whatever its attitude (retail heavies have no CCIP); every
  other class keeps the [H1 rule](air-to-ground.md#status-word-and-mode-choice).
  Both modes stay available to the player on every aircraft. Opinionated (John,
  2026-10-11); no imported aircraft is a Heavy with bombs today. How the two
  combine:

  | Class | Bomb mode when a bomb is selected |
  | --- | --- |
  | Heavy | LVL always: with or without a designated ground target, level or diving. A Heavy also starts the mission in LVL |
  | Helicopter, Gunship, Attack, Fighter | The H1 rule: LVL if a ground target is designated and the flight path is within 10 degrees of level, else CCIP |

  Ctrl+M switches CCIP and LVL for every class after the choice, and nothing
  re-chooses until the next selection.
- **Where it lives.** `crates/tore-sim/src/models/strike_class.rs`
  (`StrikeClass`, `Record`, `OVERRIDES`, `default_delivery`). The class is read
  once from the imported record into the combat configuration
  (`combat::live::Configuration::strike_class`), so the player's selection rule
  and the AI strike controller read the same field. Tests pin the imported
  roster above, the 145-record census (the `ai_script` column of the [aircraft
  table](../formats/fa-aircraft.csv)) and the Heavy LVL default.

## Skill and release precision

**The principle (opinionated, John, 2026-10-11):** the AI flies the pass
through control inputs and releases from the shared solutions. A better pilot
puts the weapon closer to the target. John's rule is a circle around the target
that grows as skill goes down.

**The release circle (opinionated, John, 2026-10-11).** The radius `R` comes
from the aircraft's experience level ([AI experience](ai-experience.md)), 25 m
more for each level down. John tightened the circles on 2026-10-11 (they were
100, 175, 250 and 325 m): "keep the Ace accuracy within 10 m and increase by 25
m for each band".

| Level | `R` (m) | `R` (ft) |
| --- | ---: | ---: |
| Ace | 10 | 33 |
| Experienced | 35 | 115 |
| Average | 60 | 197 |
| Novice | 85 | 279 |

- **The AI releases only when the aim cue puts the predicted impact inside its
  circle**: the pipper in CCIP, the T in LVL, the rocket impact for rockets. It
  flies the cue to the aim point drawn below with its stick and rudder and
  drops when it arrives. An Ace therefore holds the pipper within 10 m of the target; a
  Novice lets it be 85 m off. (Opinionated, John, 2026-10-11.)
- **A seeded draw picks the aim offset for each pass.** The draw is a
  deterministic function of the mission seed, the aircraft id and the pass
  number (the first pass at a target is 1, each re-attack adds one), so every
  host and every replay agrees. It gives a point on the ground, an offset from
  the target, that the AI aims the cue at. In 90% of passes the offset is
  inside the circle, uniform by area (distance `R x sqrt(u)`, a uniform
  bearing); in 10% it is in the ring from `R` to `2R` (distance
  `R x sqrt(1 + 3u)`, a uniform bearing). The mean offset inside the circle is
  two thirds of `R`. The 90% and the circle are John's; the ring's extent and
  the seed inputs are an agent choice (opinionated, agent; see
  [Confirm with John](#confirm-with-john)). The AI flies the cue to the
  drawn point and releases when the cue is within the gate of it, 10% of `R` but at least 10 ft (fitted, agent; it was 5% of `R` for the 100 m Ace, and a 33 ft Ace would step over a 1.6 ft gate), so
  a ring draw releases outside the circle: that is the 10% John asked for.
  (Opinionated, agent.)
- **The weapon's scatter is on top**, as for the player: up to 1.5 degrees in
  heading and pitch for bombs (0.0262 of the range; retail's is 3 degrees,
  0.0524, and John halved it for every bomb, player and AI, on 2026-10-11,
  opinionated), the rocket and gun spreads of their records. The bomb scatter
  is the retail dice at half the angle ([bomb
  motion](air-to-ground.md#bomb-motion)).
- **Unguided weapons only.** The circle applies to unguided bombs, packs,
  rockets and gun bursts (each burst its own seeded draw, slice ST-T2; John,
  2026-10-11, later, whose rounds then walk onto the target, slice ST-G; John,
  2026-10-12). Smart weapons use the targeting and laser systems as the player
  does, which are hard to get wrong at any skill (opinionated, John,
  2026-10-11): an AI that lases holds its **laser spot** on the target, a
  JDAM's stored point is the designated target, and seeker missiles and HARM
  are judged by their lock. Skill does not move a guided weapon's aim point.
  The reach window and lock rules for release are unchanged ([guided
  reach](air-to-ground.md#guided-bomb-release-range-indicator)).
- **Wind (opinionated, T.O.R.E, John, 2026-12-22).** The player's CCIP and
  level sights and the AI's release calculation use the true wind at the
  aircraft at the instant of prediction. They hold it constant through the
  predicted [fall](air-to-ground.md#bomb-motion) of a free-fall bomb or
  dispenser. Skill and scatter still apply.
- **No retail re-aim.** Nothing steers a free-fall bomb after it leaves. The circle is
  where the pilot aims.

**Worked numbers** (arithmetic of this spec, not a measurement; the draws shown
are chosen to illustrate; the scatter is TORE's 1.5 degrees, 0.0262 of the
range, half of retail's 3):

| Case | Ace (33 ft) | Experienced (115 ft) | Average (197 ft) | Novice (279 ft) |
| --- | --- | --- | --- | --- |
| Mk 82 dive: 30 degrees, 6,000 ft slant. Scatter alone about 155 ft across the track | Aim 16 ft out for a draw `u` = 0.25; bombs land about 16 ft plus up to 155 ft scatter from the target, inside the slick's 300 ft fuze radius | Aim 57 ft out; inside the fuze radius | Aim 98 ft out; inside the fuze radius | Aim 139 ft out; still inside it, though a bad scatter on a 279 ft edge draw reaches 434 ft |
| Mk 82 level: 6,000 ft AGL, 450 kt, 19.4 s fall, 15,900 ft slant. Scatter alone about 385 ft across the track | Aim 16 ft out; scatter dominates | Aim 57 ft out; scatter dominates | Aim 98 ft out | Aim 139 ft out; scatter is still the larger part |
| The same pass with a ring draw (10%), `u` = 0.25 | `R x sqrt(1.75)` = 43 ft | 152 ft | 260 ft | 369 ft |

Every distance in the first two rows is `R x sqrt(0.25)`, half of `R`; a draw
of `u` = 1 would put the aim on the circle's edge (R). Reading: with the
tighter circles and scatter the bomb's own scatter is most of the miss at every
skill, and most of a Mk 82 dive's bombs land inside its 300 ft fuze radius even
for a Novice; a level release spreads over about 385 ft whatever the skill, so
the skill shows mostly in how often the 10% ring draw pushes the aim beyond the
fuze radius. Guided weapons are not in the table: they aim at the target at
every skill.

## Weapons and releases

| Store | Pass | Releases when | Circle |
| --- | --- | --- | --- |
| Unguided bombs, packs | Table above | CCIP mean impact, or the LVL cue, on the aim point (a pack leaves in one instant, [packs](air-to-ground.md#release-modes-and-packs)) | Cue inside `R` |
| Rockets | Straight run, shallow dive, or pop-up | Rocket impact on the aim point, at the record's cadence | Cue inside `R` |
| Guns | Strafe | Bursts opened by the gun's ground cue near the target, rounds walked in onto it (below) | Each burst opens on a point inside `R` and walks onto the target |
| Laser bombs, laser missiles | Level or shallow run; then an offset turn holding the target inside the designator's gimbal until impact (fitted) | Target inside the reach and a spot will exist (own designator, or a same-side spot); and not while the sight shows MASK, a spot hidden from the launcher by terrain (agent, 2026-10-12); with none, a laser bomb is [dropped by hand](#no-laze-support) as an unguided bomb and a laser missile goes home | none: spot on the target (by hand: the unguided circle) |
| JDAM | Level run | Target point stored, inside the reach | none: point on the target |
| Mavericks, AS-14, AS-30 | Fast-high or straight | Seeker locked on the target inside zone 1 ([lock flow](air-to-ground.md#the-seekers-and-the-lock-flow)); under a known ring, from outside it when the store reaches ([stand-off reach](#stand-off-reach)) | Lock |
| Radar AGMs (AS-7, AS-15, AGM-84A, AM-39, AS-16) | Straight run | Radar track at release, held through the flight (the AI support rule, [B45](ai.md#b45-seeker-visibility-launch-eligibility-and-ammunition)) | Lock |
| HARM | Fast-high; fire at maximum range, exit | A HARM candidate inside the zone ([HARM cue](air-to-ground.md#missiles-and-the-harm-boresight-cue)) | Lock |
| AT-2 (Mi-24) | Helicopter pop-up; hold the line until impact | Target inside the launcher's cone with a clear line | Lock |

Store choice is retail's ([B45](ai.md#b45-seeker-visibility-launch-eligibility-and-ammunition)):
bombs, rockets and ground missiles only against the surface; air-to-air
missiles only against aircraft; guns against both. Label: retail, spec-derived.
The delivery modes, solutions and guided flights are the player's, so this
spec adds none (spec-derived).

## Stand-off reach

**T.O.R.E opinionated change requested by John on 2026-10-29:** "If an attack
aircraft can hit outside of range safely of known threats AI should do that."
Retail has no such rule; before 0.2.2 a striker released where its usual rule
said, inside a known threat's reach or not. Built for the helicopters'
stand-off ([Helicopter threat awareness](#helicopter-threat-awareness), "Farther
out, to the store's reach") and the fixed-wing strikers' stand-off stores
(below).

How far a guided store can reach is the question the AI's own release gate
asks, so a plan never counts on a shot the gate would not take or that would
strike the ground. The host answers it range by range (`tore_world::ai_wings`,
the strike's shot table), for a static target on flat ground and a level launch
toward it:

- under the energy rules, a store with a motor: the energy model's exact-point
  answer, the same launch question, hit radius and kernel the prediction
  service answers for the gate, flown at once;
- a guided bomb: its glide reach from that launch (the sight's reach);
- under the other missile rules, a seeker missile: its zone 1; a guided missile
  on the sight: its zone out to the sight's release bar, where the gate lets it
  go. A helicopter gets no answers under these rules (its usual range is
  already the bar).

A plan takes a range only when the shot hits from there and from one step
nearer and one step farther: a **reliable** range. That keeps out a band where
the round strikes the ground (the AT-2 from a low hover strikes the ground from
about 1 km to 7,900 ft out, [missile energy](../baselines/missile-energy.md#contiguous-range-advice-validation))
and the last step of the reach. The answers are cached by store, launch band
and range step, so a plan asked again every step costs a lookup: the target's
height in 250 ft bands, the launch's height over it in 250 ft bands up to
2,000 ft and 1,000 ft bands above, the speed in 50 ft/s bands, and ranges on a
500 ft grid. The cache is a fixed function of the records and is never
checkpointed.

| Rule | Value | Label |
| --- | --- | --- |
| Reliable reach | The shot hits from the range and from 500 ft nearer and farther; no farther than the zone-1 maximum (slant) | rule opinionated (John, 2026-10-29); the test fitted (agent) |
| The answer's launch | Level, toward the target, no wind, no terrain between; target static on flat ground, 8 ft over it | fitted (agent) |
| Bands | Target height 250 ft; launch height 250 ft to 2,000 ft, then 1,000 ft; speed 50 ft/s; range 500 ft | fitted (agent) |

**Fixed-wing strikers** (`tore_sim::ai::strike`, the stand-off release). Before
0.2.2 a fighter, attack jet or heavy with a stand-off store released at its
usual point whatever the known rings: a seeker missile (Mavericks, AS-14,
AS-30, the radar AGMs, HARM) on its lock inside the AI's fire range (10,000 ft
or half the zone, whichever is farther), a guided bomb at its sight's bar (40%
of the reach in from its far edge). Retail's exit then flew straight on, over
the target. Under a SAM whose reach is longer than that, it pressed into the
ring every time, even with a store that could have reached from outside it.
Now, with a stand-off store selected and a known defence whose own reach covers
the target:

| Rule | Value | Label |
| --- | --- | --- |
| Rings | Its known hostile defences, as a helicopter's (the missiles of a site that can guide, the guns of a SAM or AAA site or a ship), with a missile site's launch zone as its reach, plus the 2,000 ft margin | rule opinionated (John, 2026-10-29); the margin fitted |
| When it applies | A seeker missile, a JDAM, or a laser store on a spot that is not its own (on its own spot it holds the spot after the release, slice ST-L), and a known defence whose own reach covers the target | opinionated (John, 2026-10-29) |
| Usual point clear | When its usual release point and the turn away after it stand outside every ring, that point is the plan: the release is where it was, and the exit after it turns away (below) instead of flying on over the target into the ring | opinionated (John, 2026-10-29) |
| The plan | Else, on its line to the target, the nearest reliable range past the usual point, out to the store's zone, whose release point lies outside every ring and whose turn away stays outside too: two turn radii at its speed and G limit (the input-only adapter turns more gently than the limit). Asked from its height over the target and its speed, and worked out again each step until the release, so a ring learned on the way in moves it | rule opinionated (John, 2026-10-29); the turn fitted (agent) |
| Release | At or inside the plan's range once the store reaches: a seeker's lock without the fire range, the sight's IN RNG with no advisory. The committed-to-release window times the planned release | opinionated (John, 2026-10-29) |
| Exit | After a release on a plan it turns away from the target, not straight on, and opens to the plan's range plus its turn plus 6,000 ft (at least the usual exit distance) before it turns back | fitted (agent) |
| A round still flying | Back at its plan on a new pass while its stand-off round still flies (its time of flight plus 5 s), it ends the pass there and turns away again. A pass that closes 2,000 ft inside its plan without releasing otherwise gives the plan up and is flown as before | fitted (agent) |
| As before | No known defence covering the target; no reliable range within the store's reach that stands clear; unguided bombs, rockets and guns (no stand-off); a takeover (it stands off a covered target already); a guided store with a motor under the energy rules on the sight (its gate is its exact-point answer, with no bar, so it already leaves at its far edge) | opinionated (John, 2026-10-29) |
| Update (T160-9, 2026-11-16): a seeker's lock needs the target inside its zone's look-down limit, and the AI's fire range (10,000 ft or half the zone, whichever is farther) could not satisfy both from high up: the AS-16 (zone 500 to 40,000 ft, 45 degrees, fire range 20,000 ft) never locked from 20,000 ft, so the AI overflew its target with a `no release`. From higher than 0.7 times the fire range (the limit's sine) the fire range is where the target stands 80 percent of the limit below the nose, at most 95 percent of the zone's maximum (34,000 ft slant from 20,000 ft for the AS-16). Unchanged below that height and for every store that is not a seeker | fitted (agent) |

The pass types, the line flown and the 5 s commitment are unchanged.

## Heavy bombers

| Rule | Label |
| --- | --- |
| Heavies bomb level only. They never dive, pop up, fire rockets or strafe | retail (the bomber script flies a high pass), opinionated (John, 2026-10-11) for the class test |
| Minimum release altitude: **max(5,000 ft AGL, the mission's airborne height)** | opinionated (John, 2026-10-11); retail uses max(altitude, 10,000 ft) |
| Raised by perceived threat: Clear and Air +0, Guns +5,000 ft, Missiles +10,000 ft, never above 90% of the aircraft's ceiling | opinionated (John, 2026-10-11) for "raised by threat"; the amounts are fitted |
| "The mission's airborne height" is the Quick Mission altitude setting ([Quick Mission](quick-mission-menu.md)); for an imported mission (none yet) or a striker tasked outside one, the height above the ground the striker was first tasked at. Read as AGL over the target area. Built (slice ST-T2): the host hands the setting to every striker each step | fitted; confirm with John |
| Release is the weapon record's own burst (rounds and spacing from the record), centred on the aim point as a stick. There is no ripple setting | retail (burst fields), fitted (centring) |
| Update (B2-9, 2026-11-15, the B-2, the first heavy with bombs of its own): a heavy's bombs leave as a stick of up to 8, one every record cadence (a quarter second for the Mk 82), the first on the aim and the rest walking on beyond it (not centred: centring is a checkpointed field, left for John); the pass is not ended by the cue passing the aim while the stick goes and exits after the last bomb or two seconds without the next | fitted (agent) |
| Update (B2-9): a heavy's free-falling bomb is not held to the weapon record's zone 1 maximum range (the Mk 82's 20,000 ft slant): its release from the threat floor is a longer slant (22,500 ft at 15,000 ft), so the B-2 never released. A fighter's bomb is still held to it | fitted (agent) |
| Update (B2-9): a heavy whose corner speed is under its minimum level-flight speed flies its level run and the legs round it at 1.3 times that minimum, not at the corner speed (the B-2: 316 against 378 ft/s at 5,000 ft; it wallowed and sank to the ground). A heavy whose corner speed is above its minimum (the C-130) is unchanged | fitted (agent) |
| Update (T26-6, 2026-11-16, the Tu-26, a Heavy by the rule): the same stick of eight Mk 82 from its belly bay, one every 0.25 s from the bay grid's own eight places (four abreast at 1.3 ft, 27.18 then 19.63 ft forward, 3.29 ft under the reference point), the same cells a human's trigger uses (`a2g-release-origin-tu26`); `ai-strike-tu26-stick`. An AI Tu-26 loaded only with AS-16 does not release at a ground vehicle: a surface radar missile has no ground-vehicle target (`kind=RadarAgm`), as for a Harpoon | fitted (agent) |
| Exit climbs toward 50,000 ft (never above the ceiling), then turns back | retail |
| Stand-off missiles are fired from level flight at the reach | opinionated (agent) |
| Update (B52-9, 2026-11-16, the B-52): the heavy stick works from the B-52's bay rows and its pylon row with no further rule. Nine Mk 82 in the forward bay row leave as a stick of eight from the grid's first eight places (4 abreast, outermost first, bottom tier first) after the doors open (BMB-AI); six on the wing pylons leave from the two beams, left and right alternating, with the doors untouched; a Quick Mission B-52 wing takes the Strike role and flies the same stick from the 5,000 ft heavy floor | fitted (agent) |
| Update (B52-9): two AGM-84E on the pylons go against a ship by the stand-off rule above: both leave at once from 15 nm (91,000 ft), one a wing, and sink the Krivak 29 s later (96 ft). After the kill the AI starts searching (91 s), is hurt from 107 s and is lost at about 137 s, within 8,000 ft of the fleet it was sent to: it does not leave the area after its last target, most likely the fleet's other ships (not traced) | fitted (agent), open |
| Update (B1B-9, 2026-11-16, the B-1B): the heavy stick works from all three of the B-1B's bay rows with no further rule, and the class comes from the rule: a 477,000 lb record is Heavy and flies the level run (`PROFILE level`) with no override. Twenty Mk 82 in the forward, intermediate or aft bay leave as a stick of eight from that bay's first eight places (4 abreast, outermost first, bottom tier first) after the doors open (BMB-AI), the doors read shut 1.9 s after the last; a Quick Mission B-1B wing takes the Strike role and flies the same stick from the 5,000 ft heavy floor (5,079 ft in the run). The stick walks on beyond the aim as the B-2's and B-52's do (impacts 286 to 1,203 ft from it) | fitted (agent) |
| Update (B1B-9): there is no anti-ship rule to exercise for the B-1B: its Load Ordnance page admits four unguided bombs (`B1B_BAY_REFUSED`, B1B-5), no Harpoon or other stand-off store. `--a2g-run` fits any record on a station, so the AGM-84E *can* be hung and flown against the Krivak in a driver run (it leaves the forward row and sinks the ship), but that is a store the aircraft cannot be loaded with in a game, so no scenario pins it | fitted (agent), limit |
| Update (T160-9, 2026-11-16, the Tu-160): a heavy's level run points its cue with a gain of 0.4 and three seconds of damping on the cue's lateral rate (every other class: 0.6 and one second). A heavy's heading answers slowly, and the old gains swung the cue 207 ft past an aim that had shifted 320 ft (the Tu-160's pass from 12 nm over the moving column, whose corner falls 5 s before the release; the same pass at the Quick Mission factory). The B-2 and B-52 sticks, pylon passes and Quick Mission wing still bomb | fitted (agent), a tuning of two scenarios |
| Update (T160-9): the bay doors were not the cause of T160-8's lost pass from 12 nm: they read 0.95 about 0.4 s before the estimated release (the lead of 1.5 s against 1.14 s of travel is unchanged) and no release was ever due. The AS-16 on the Tu-160's two bay rows goes against a ship by the stand-off rule below: one leaves the forward row at 27,500 ft slant, 15 nm out, and hits the Krivak (47 ft). The Tu-160 has no pylon, gun or air-to-air store: its fight is the heavy fight (nobody fires) | fitted (agent) |
| Update (F111-9, 2026-11-16, the F-111F, an Attack class by BMB-B1's override): no rule changed. The AI flies the retail passes from every station type it has, one store a pass (no stick: the stick is the Heavy's), the plain bomb before the laser bomb before the seeker by the store order: a GBU-28 from the inner pylon on its own Pave Tack and fixed laser (level pass at 5,000 ft, guiding, 4.3 ft from the tank), a Mk 82 from each of the other wing rows, two Mk 82 from the bay with the doors open before the release and shut 1.95 s after, a Maverick from the outer pair on the fast high pass, two AGM-84E at the Krivak from 15 nm. Every pylon store leaves from its cell on the wing held at 26 degrees by the default load's outer stores (the inner and the outer cell are the human's own held cells); a Quick Mission F-111F wing takes the Strike role and lays the six retarded Mk 82 of station 1 down in one pass | fitted (agent) |
| Update (F111-9), open: a laydown's height follows the target's elevation, not the ground under the route. The F-111F quick-wing strike at the Ukraine factory crosses ground that rises to 730 ft, 2,600 ft past the release, and the retarded pack's first bombs fall on it from the aircraft's own 100 ft above it: the wingman is lost at 53 s. The strike from the standard start is clean | fitted (agent), open |
| Update (T26-9, 2026-11-16, the Tu-26): six Mk 82 on the inner glove row (station 2) leave as a stick of six, 0.25 s apart, from the two gloves alternating from the left (right -11.33, 11.33, -12.02, 12.02, -10.64, 10.64 ft, forward 4.33 ft), the belly doors untouched; a Quick Mission Tu-26 wing takes the Strike role and flies the bay stick of eight at 4,949 ft, the 5,000 ft heavy floor (`ai-strike-tu26-pylon`, `-quick-wing`). Two AGM-84E on the glove row sink the Krivak from 15 nm as the B-52's do (both leave at once, one a glove, 96 ft, 29 s; `ai-strike-tu26-antiship`) | fitted (agent) |
| Update (T26-9): an AI Tu-26 loaded only with AS-16 never releases at the Krivak (flies over it at 20,000 ft to 1,089 ft and is lost to the fleet at 169 s; ends `Searching` 62,182 ft away at 5,000 ft) or at a ground vehicle, though the same code fires a Harpoon from the same place: the AS-16 record's seeker zone is not met by the radar-missile rule (`seeker_lock`). This is the Tu-160's T160-9 path (in progress on `m3-tu160`, not forked here); an `ai-strike-tu26-as16` scenario waits for it | open |
| Update (T95-9, 2026-11-16, the Tu-95): the heavy stick works from the Tu-95's one belly bay row (station 1) with no further rule. Six Mk 82 leave as a stick of six, 0.25 s apart, from the grid's six places (front row of four, outermost first, then the back pair; right -1.95, 1.95, -0.65, 0.65 ft, up -2.98, forward 16.19 then 8.64 ft: the human's own places) after the doors open (BMB-AI) and the doors shut 1.95 s after the last; a Quick Mission Tu-95 wing takes the Strike role and flies the same stick at the 5,000 ft heavy floor and kills the factory. The wing beams carry the AS-16 only (T95-5), so there is no bomb stick from them | fitted (agent), open for the AS-16 |
| Update (T95-9): **the AI Tu-95 never fires its AS-16.** It selects the Krivak with the radar missile and flies at it, but fires only inside half the zone-1 maximum (20,000 ft slant for the record's 6.58 nmi) with the target in the zone's angles and altitude band, which a heavy at 20,000 ft never meets (the slant is never under 19,993 ft), and at the heights where it would the fleet's defences (or a cargo ship's SA-6 and AAA ring) destroy the 393 hit point bomber 52 to 90 s in. Pinned by `ai-strike-tu95-antiship` and `-antiship-beams` (no release in 90 s, doors still). The B-52's AGM-84E sinks the Krivak from 15 nm because it outranges the fleet. Needs a longer AS-16 reach or a heavy that comes down to the missile's band; not changed | fitted (agent), open |
| Update (batch B and C integration, round 7, 2026-11-16): **the AI Tu-95 and the AI Tu-26 now fire the AS-16.** T160-9's shared `seeker_fire_range` (a seeker's lock needs the target inside its look-down limit, so the fire range is the farther of the usual one and the range where the target is inside it) reaches every aircraft, and the Tu-95's T95-9 limit above is gone: from 15 nm at 20,000 ft the Tu-95 fires one AS-16 at the Krivak from about 27,490 ft at 108.4 s (bay doors open for it from the belly bay, none moving for the beams), the missile hits at 124.9 s (47.7 ft miss, 150 of 500 left), and the Tu-95 is still flying at 145 s. The Tu-26's AS-16 (its intake pair, `--load AS16`) leaves from 27,480 ft at 102.3 s and hits at 118.6 s (47.4 ft, 150 of 500). The Tu-95's two scenarios are rewritten as positive runs of 135 s and `ai-strike-tu26-as16` (125 s) is new; the 90 s `no release` pin would have passed vacuously (the shot comes at 108 s) | fitted (agent) |
| Update (SU34-9, 2026-11-16, the Su-34): a fighter-bomber needs no rule of its own. Strike class Fighter by the rule, bomber class by the record's class word `0x4000`, so a friendly Su-34 wing takes the Strike role when a Quick Mission sets a ground target and flies the fighter passes (the level pass at 5,000 ft by default), **one store a pass**, from the fuselage row, the wing row and the pods: a Mk 82 leaves the cell a human's first press leaves from (row 6 (-4.50, -3.46, 6.15), row 7 (-18.00, -1.78, -3.40) ft), an AS-14 is chosen from the default load, guides on the jet's own laser spot and destroys the tank (0.5 ft), and two AGM-84E on the wing row sink the Krivak from 15 nm. There is no bay, so no door moves ([evidence](../formats/aircraft-variety.md#su-34-ai-missions-multiplayer-and-replay-su34-9-2026-11-16)) | fitted (agent) |

## Egress, re-attack and going home

After release the aircraft exits and decides again. All fitted from the retail
exit unless marked.

- **Exit** (retail, [ST-R](../formats/ai.md#strike-maneuvers-steering-frame-and-orbit)).
  Inside 10,000 ft horizontal, jink: four legs of 3 s at maximum speed, heading
  the current heading plus or minus 10 degrees, climbing 10 to 14 degrees, a
  weave of 10 degrees to one side, repeated while still inside 10,000 ft.
  Beyond 10,000 ft: hold heading, climb 10 degrees at maximum speed. At
  max(30,000 ft, twice the turn radius) away, turn back level at corner speed
  and choose again. After a stand-off release outside a known ring (T.O.R.E,
  John, 2026-10-29) the exit turns away from the target and opens past the
  release ([stand-off reach](#stand-off-reach)). Retail draws the weave's side and heading by random; T.O.R.E
  uses the existing seeded channel or a fixed side (John, decision 13).
- **Re-attack.** At the exit distance the aircraft runs the choice again with
  fresh threat and energy. Target alive and a usable store: attack. Target
  dead: the next target. No target left, or no usable store: home (the existing
  return to base, [B48](ai.md#b48-routes-fuel-and-recovery)).
- **Defend.** A missile warning or an attacking fighter hands control to the
  existing B47 reactions. The pass is abandoned, countermeasures and breaks run
  as today, and the striker resumes at ingress when the threat is gone and the
  picture says safe (below). Damage or low fuel sends it home. Inside the
  committed-to-release window (below) a new trigger waits for the release.
  A `b.BI` bomber (B-2, B-52, Tu-160, Tu-26, Tu-95) handed the flying back
  does not fight: it flies [the bomber pilot](ai.md#b21-the-bomber-pilot-2026-12-19),
  evading a fighter inside 20,000 ft and otherwise flying on, and resumes the
  strike on the same test (2026-12-19, agent decision).
- **Safe** (also used by takeover): no warning in the last 10 s, no known SAM
  covering the target, and no hostile fighter inside 15 nm. Fitted.
- **Target dies early: retarget at once** (T.O.R.E opinionated change
  requested by John on 2026-10-28). When another aircraft, for example a
  guided-store wingman, destroys the striker's target before the striker's
  pass reaches it, the striker does not fly the exit. It picks the next target
  at once, with the same target choice and the same attacker allowance as at
  the exit distance, and sets up a new pass. With that target at least half
  the exit distance away (15,000 ft, 25,000 ft for a heavy, or the turn
  radius if larger), it turns toward it at once, climbing back to the height
  it cruises at, and chooses its store and pass once it points at it (within
  15 degrees, as at the end of an exit) and is back within 300 ft of that
  height, or is inside half the exit distance: at once when it already is.
  Nearer than that, it flies the exit on its heading, but turns back at half
  the exit distance from the new target instead of the full one. The climb
  back is there because a straight run begun from the old run's low height
  flew the line to the target down to about 500 ft, where FRAG held the bomb
  (Vladivostok HQ, A-10, 2026-10-28). This holds only for a striker that has not released on its pass and is not
  past its release point (the cue beyond the aim, a dive's pull-out, or with
  no estimate the target behind it). A striker that released, or is past the
  point, keeps the normal exit, and with no target left it egresses as before
  and goes home. The half exit distance and the 300 ft are fitted (agent). Retail, and
  T.O.R.E before this change, flew the full exit straight on and chose again
  at the exit distance: in the Vladivostok HQ Quick Mission (A-10, Mk 82,
  2026-10-28) the striker's bunker was killed by its wingman while the
  striker was about 25,000 ft from it, and the striker flew some 30,000 ft on
  over the defended site, about 140 s, before it chose the HQ.
- **Committed to the release, 5 s** (T.O.R.E opinionated change requested by
  John on 2026-10-28). Once an attack run is 5 s or less from its computed
  release point, a new defence trigger (a missile or gunfire defence, or a
  fighter inside 5 nm facing it) does not break the run off: the striker
  flies on, releases, and then reacts (it defends if the threat is still
  there, else it egresses as usual). Countermeasures still go as before, and
  hits still damage or kill the aircraft as before; only the decision to
  break off waits. The time to release comes from what the pass already
  flies by: for a bomb or rocket, the cue's distance short of the aim along
  the track over the cue's measured closing speed (filtered over 0.5 s; at
  first the ground speed, as the level release T has it); for a guided bomb,
  the host's sight, its distance to the T's bar over the ground speed; for a
  seeker missile, its range less its fire range over the closing speed; for a
  stand-off release planned outside a known ring, its ground range less the
  plan's over the closing speed. It
  covers every pass with a release point: straight, level, fast-high,
  laydown, dive, pop-up (its pull too), rockets (the window holds through the
  rocket burst) and guided stores. The window opens only in the pass's final
  or a pop-up's pull, before anything has left (or during a rocket burst),
  and closes at the release, when the cue is more than 0.5 s past the aim,
  when the pass ends, or at the latest 8 s after it opened, whatever the
  estimate says. The 0.5 s, the filter and the 8 s are fitted (agent). Not
  applied to a gun run (it has no single release point, only bursts), nor to
  the helicopters and the AC-130, which fly their own families and their own
  defence (a helicopter hides, and John's rule for it is to leave always).
  Before this change an anti-aircraft burst broke a straight Mk 82 run 0.2 s
  before its release in the same Vladivostok HQ run.

```mermaid
stateDiagram-v2
    [*] --> Ingress: strike tasked
    Ingress --> PassChoice: 10 nm from the target
    PassChoice --> Regain: energy low, guns or missiles threat
    Regain --> PassChoice: energy good
    PassChoice --> Attack: pass chosen from threat and speed
    Attack --> Release: solution on the aim point
    Release --> Guide: laser or command weapon in flight
    Release --> Egress: weapon away
    Guide --> Egress: impact or weapon lost
    Attack --> Egress: pass ends with no release
    Attack --> Retarget: target dies before the release (T.O.R.E)
    Retarget --> PassChoice: next target ahead, room for a pass, at height
    Retarget --> ReAttack: turn and climb to it, or exit if too near
    Retarget --> Egress: no target left
    Egress --> ReAttack: past the exit distance
    ReAttack --> PassChoice: target alive, store left
    ReAttack --> NextTarget: target dead
    ReAttack --> Home: no usable store
    NextTarget --> Ingress: target left
    NextTarget --> Home: none left
    Ingress --> Defend: threatened
    Attack --> Defend: threatened, more than 5 s from release
    Release --> Defend: threatened in the last 5 s (T.O.R.E)
    Defend --> Ingress: threat gone, safe
    Defend --> Home: damaged or bingo
    Home --> [*]
```

## How the AI flies a pass

Built in slices ST-T and ST-T2 (`tore_sim::ai::strike`, the bridge
`tore_world::ai_wings::strike`). The AI flies every pass through the same
input-only steering adapter as every other AI maneuver (a heading, a
flight-path pitch and a speed; [AI behaviour](ai.md)). Its attack segments
alone (a dive's or a pop-up's roll-in and final, a strafe, a pull-out) ask the
adapter for two more handlings ([input-only control](ai.md#input-only-aircraft-control)):
the **roll and pull**, which rolls inverted and pulls for a big nose-down
change as retail's dive bomb does, and the **planned dive**, whose terrain
floor is its own planned pull-out. Air combat, formation, routes and every
other motion are flown as before. The retail pass shapes above are kept; the
rules below are how they are flown. All fitted (agent, 2026-10-11) unless
marked.

| Rule | Value |
| --- | --- |
| Who | An AI aircraft with a ground picture (the Strike role or an ordered ground target) of the Fighter, Attack or Heavy class. Helicopters and the gunship fly their own families ([Helicopters](#helicopters), [AC-130](#ac-130)) |
| Choice point | 10 nm from the target, or at once inside it; again at each turn back |
| Target | The ordered one; else for an anti-radiation carrier the objective's SAM radars, then AAA radars, then other radars, nearest first, two attackers at most (SEAD); else the selector's (nearest briefed, then seen opportunity targets) |
| Store | Anti-radiation at a radar first; under threat Missiles stand-off first (seeker, radar AGM, JDAM, laser, bombs, rockets, gun); otherwise bombs, JDAM, laser, seeker, radar AGM, rockets, gun. A laser store only with the aircraft's own designator, its laser on by hand while selected (other spots are the lasing slice's). A heavy carries no rockets into a pass; only an attack jet takes its gun |
| Weapons hold | Under the hold preset or a hold fire order the striker flies no pass: the rest of the controller flies (formation, CAP), and the strike starts again from its ingress when the hold lifts (opinionated, agent, ST-T2) |
| Aim | The pass's seeded draw (mission seed: the aircraft's roster seed; aircraft id; pass number), unguided only; a gun run draws again for each burst (the pass's rule keyed also on the burst number), the burst's start point, which its rounds walk off onto the target (see Gun bursts). **Lead**: a moving target is aimed at where it will be when the round lands, its tracked ground velocity times the cue's time of flight (bombs, rockets and gun bursts alike; John, 2026-10-11: "add lead for moving targets"). The driver prints it as `lead_ft` |
| Approach | Flown at the aim point. A pop-up comes down to 500 ft over the target by its pull point, 11,000 ft out for bombs (16,000 ft for rockets), then pulls 25 degrees over the line of sight at corner speed for at least 4 s and until the target is 15 degrees down. A bomb dive approaches at the dive's height (at least max(10,000 ft, 2R)) and rolls in once the aim is 45 degrees down: rolled inverted and pulled onto the line to the target, it settles in a dive of 55 to 65 degrees (retail rolls in with the target 63 degrees down and pulls to its 80 degree `maxDive`). A rocket dive starts 6,000 ft over the target and rolls in at 25 degrees. A strafe approaches 3,000 ft over the target and rolls in at 15 degrees. A laydown comes down to its height by 8,000 ft short of the aim |
| Flying the cue | **Across:** bomb runs use the shared model's actual impact cue and ground track (fitted, agent, 2026-10-15). The heading error is `atan2(cross miss, range)`, multiplied by 0.6 for a plain run, or by `4 / max(cos(dive angle), 0.25)` for a rolled dive or pop-up. Before that gain, add one second of observed cross-error rate converted to angle at the same range; this damps overshoot without altering the skill circle or gate. The correction is limited to 30 degrees. The input-only bank controller reads ground track for bomb attack runs, including their approach, so a nose/velocity offset does not leave a steady cue error. Rockets and guns keep their prior track-line trim. Bomb pop-ups start their pull 1,000 ft earlier than the previous 10,000 ft rule, allowing the velocity vector to build the launch angle. While rolling in, the wanted heading is still the aim's bearing. Bomb dives command a flight path 5 degrees above the target sight line during roll-in, allowing the low-G aircraft to roll out before its velocity-based cue stays short at the safety pull-out. The pull-out floor and skill gate are unchanged. **Along**: in a straight run, pop-up or dive the flight path is turned by three times the angle between the cue and a point short of the aim (600 ft; 1,500 ft in a dive, whose cue creeps faster), no more than 8 degrees over the line to the target, until the cue is that margin (plus 300 ft) short, then held, so the cue creeps across the aim; a cue that overshoots by the circle is flown again. While the cue is more than 3,000 ft short the pass flies its own line. A straight run's push that would ask the adapter for less than 0.3 G is flown wings level (a banked push turns the wrong way); a dive and a pop-up roll and pull instead. Level runs, laydowns, fast-high bomb runs and guided weapons hold their height and steer the cue (or the aim) across. A level run, laydown or fast-high bomb run does not use the trim: its cue lies 10,000 ft or more ahead, where the trim, learning through the adapter's lag, swung the cue 180 ft either side of the aim for a whole fast pass and met it 44 ft off at the release (nr-bombs, 2026-10-13). It points the cue instead: the track turns by 0.6 of the angle the cue's miss across subtends from the aircraft (over the range below, no more than 30 degrees), one first-order loop on the miss itself, so the drift of the wind and the pylon's offset are flown out without being learnt. In the battery's fast-high run (4 nm out at 450 kt, 57 ft off at the start) the cue is on the aim within 2 s and stays within 13 ft of it, within 2 ft from the sixth second on (fitted, agent) A gun run tracks: the flight path turns by three times the angle between the gun's ground cue and the burst's aim, the heading as above. A heavy's slow level run is held on its line the same way |
| Update (LINEUP, 2026-12-21): the range of the cue's pointing | The range the miss is divided by is the horizontal throw while the aim lies within 5,000 ft beyond the cue, and the aim's horizontal distance less 5,000 ft while it lies farther, never under 1,500 ft (`cue_point_range_ft`). The miss is the aim's offset across the track, which grows with the aim's distance: divided by the throw alone it asked a run whose cue was far short of its aim for several times the turn it needed (about three times from 12 nm at 20,000 ft, more in a climb from low, where the throw is short), and the run S-turned through the whole approach. That was John's wavy AI line-up (his B-2 replay of 2026-12-19: bank swinging 20 to 50 degrees each way on full aileron, the asked heading swinging with it). Far out the track now turns onto the aim's line in one smooth capture; within 5,000 ft of the aim the pointing is the one the release gate was fitted on, unchanged. Measured in the driver (UKR column, skill 1, level Mk 82 runs from 12 nm at 20,000 ft, offsets 0 to 30,000 ft, six runs an aircraft): bank swings across 10 degrees each way before the release fell from 15 to 5 (B-2), 18 to 5 (B-52) and 14 to 5 (Tu-95), 5 to 5 (B-1B); the C-130's run (`ai-strike-heavy-level`) from 11 to none, its bank from 32 to 2 degrees; a capture from 30,000 ft off the line settles in 6 to 9 s with under 0.1 degree of overshoot (B-2, B-52 and Tu-95: 10 to 21 s and 2 to 5 degrees before); John's climbing B-2 (`ai-strike-lineup-climb`, to its release at 10,000 ft) from 20 swings to none, and from 30 to 6 when its run height is 20,000 ft (no release in 260 s either way). Every run still releases on its first pass, and the heavies' cue passes the aim within 10 ft of where it did; the A-4E, A-7 and F-16 level runs fly as before (no swings either way), and dives, pop-ups, rockets and gun runs are unchanged to the digit (their cue is near the aim). Not changed: the input-only adapter (a two-stage capture in it, a shallow fine bank with roll-out lead, was built and measured: it made no further difference with the cue fixed and cost first-pass releases, heavies and fighters, by slowing the late correction to a moving column's lead), and the exit's jink, whose 10 degree legs repeat while inside 10,000 ft, still reads as S-turns after the release (retail's exit, above) | fitted (agent), on John's request of 2026-12-21 |
| Update (flat rudder turns, 2026-12-21): the fine corrections of a level bomb run | A committed level, laydown or fast-high run with an unguided bomb's cue makes its fine corrections as flat rudder turns, wings held level, and banks only for bigger ones (opinionated, T.O.R.E, John, 2026-12-21: real bombers made the final bomb-run corrections as small flat rudder turns rather than banking; a departure from retail, whose AI never uses the rudder in flight; the law and its numbers are fitted, agent). **What the rudder can do** (measured wings level in the driver at 20,000 ft and about 410 to 440 kt, and the same from the [lateral flight](lateral-flight.md) model's own numbers): the turn is linear in the pedal, full pedal holds about 5 degrees of slip and turns the flight path 3.7 degrees a second on the A-4E, A-7, F-16, B-2 and B-1B (weathercock 0.7 a second) and 6 degrees and 4.6 degrees a second on the B-52 and Tu-95 (0.4), building with a time constant of 0.8 to 1.0 s; the slip rolls the aircraft toward the turn about 1 degree of bank at half pedal unless the stick holds it off, and costs about 10 kt in 11 s at full pedal. **The law:** the rudder turns the path at the heading error over 0.6 s, up to full pedal, so its band, the error it turns out at full pedal, is about 2.2 degrees (2.7 for the B-52, Tu-95 and C-130). Inside the band the bank law is given no error and the stick holds the wings level, cancelling the slip's roll; between one and two bands the rudder's part fades out as the bank law's error grows to the whole error, so neither the bank nor the pedal jumps; beyond two bands the turn is the bank law's alone, as before. The pedal flies the rudder's turn less any turn the present bank makes beyond what the bank law asks (a roll-out still turning is met with opposite pedal), and drives the slip to the one that turn needs a second faster than the airframe would (slip read through the air, the wind's crab taken out). Not flown within 20% of the stall speed, below the terrain floor, while defending or gun tracking, or with an explicit bank; dives, pop-ups, rocket and gun runs, seeker and laser stores and every other AI motion, air-to-air included, keep the pedal centred. **Measured** (the LINEUP matrix: UKR column, level Mk 82 from 12 nm at 20,000 ft, offsets 0 to 30,000 ft, six runs each for the B-2, B-52, Tu-95 and B-1B, the A-4E, A-7 and F-16 level at four offsets, the C-130 and the climbs): the heavies' bank in the last 20 s before the release peaked at 20 to 25 degrees (the moving column's aim moves about 300 ft across 7 to 14 s before it) and now at 0.2 degrees; bank swings across 10 degrees each way before the release fell from 5 to none for each heavy, stick reversals from 11 to 17 an aircraft to 3, bank RMS in the last 60 s from 3.7 to 4.6 degrees to 0.03; the fighters' bank RMS in the last 10 s from about 1 degree to 0.02 to 0.12; the heading settles in 2.1 to 2.4 s (2.5 to 3.7 before); every run still releases on its first pass, and the cue passes the aim closer than before (mean across-track miss at its closest pass: B-1B 131 to 69 ft, B-2 66 to 32, B-52 70 to 56, Tu-95 61 to 34, fighters 23 to 18). The bomb misses move with each bomb's own scatter draw and are about as before (first bomb median: B-1B 391 to 254 ft, B-2 314 to 339, B-52 356 to 363, Tu-95 192 to 315, A-7 149 to 187, F-16 340 to 250). The climbing B-2 (`ai-strike-lineup-climb`) flies most of its climb slower than 1.2 times its stall speed, so it uses the rudder only in its first 8 s and otherwise keeps the bank law, unchanged. The pedal is the flight model's own rudder, so it is drawn on the aircraft's rudder and carried by snapshots, the wire and recordings as any rudder is (`ai-strike-flat-rudder`) |
| Update (light rudder, 2026-12-21): the other attack runs' fine corrections | The other attack runs make their fine corrections on the rudder too, lightly (opinionated, T.O.R.E, John, 2026-12-21: "yes lightly, and within reason"; he expects the rudder to matter only within about 5 to 8 degrees of the wanted heading; the law and its numbers are fitted, agent). **One law, a parameter set per use** (`fine_turn`, `RudderLaw`, `FineRudder` in `tore_sim::ai::steering_adapter`): the flat turn above with a share of full pedal (the band scales with it, and the pedal never passes it), a reach the rudder never acts beyond, and either wings level (inside the band the bank law gets none of the error) or trim only (the bank law, or the roll and pull, keeps the whole error and the rudder adds its turn). The level bomb run keeps its flat turns unchanged (full pedal, wings level, no reach). **Light level** (half pedal, wings level, reach 5 degrees: a band of about 1.1 degrees, 1.35 for the B-52, Tu-95 and C-130, gone by twice that): a straight bomb or rocket run's cue on the bank law, not while it pushes (a push holds the nose where it is, and the pedal with it), and a laser, JDAM or seeker store's run. **Light trim** (half pedal, trim only, reach 5 degrees): a rocket dive's or pop-up's cue once rolled in, and a gun run's tracking once rolled in, both flown by the roll and pull. Its error is the flight path's (the ground track), as the roll and pull's own is; it reads the error across the path, so a steep dive's heading band widens by the path's cosine (never past the reach); and its share fades out as the wings bank from 15 to 30 degrees, since a banked pedal also turns the path in pitch and moves the cue along the track. **Off:** a bomb's dive or pop-up (its cue's pointing already turns the track four times the miss's angle over the dive's cosine, and the rudder's added turn overshot it: at half pedal 16 of the 21 dive runs it changed missed farther, 21 ft more on the mean, at 0.3 of the pedal no change either way), every roll-in, approach, pull and pull-out, an unguided store's level run before its cue exists, and, as before, air-to-air gun tracking and every other AI motion. The flat turn's gates hold for every use (1.2 times stall, terrain floor, defence, gun tracking, an explicit bank, the ground). **Measured** against 025b0abc (254 driver runs on the UKR column: straight, pop-up and dive Mk 82 and LAU-61 runs by the A-4E, A-7 and F-16 at offsets 0 to 3,000 ft and skills 1 to 3; GAU-8, M61, GSh-30 and Mk 12 gun runs by the A-10, F-16, Su-25 and A-4E at every skill and offsets 0 to 2,000 ft; F-16 and Su-25 GBU-10, F-16 GBU-30, B-2 Paveway and A-10, F-16 and F-111 Maverick runs at offsets 0 to 5,000 ft; misses compared run by run, as each bomb's scatter draw is the pass's own): straight rockets released on the first pass in 18 of 18 runs, 8 before (from 1,500 and 3,000 ft off the line the cue never settled into the circle); their bank RMS in the last 6 s fell from 8.7 degrees to 0, the cue's miss across the track at the release from 36 to 14 ft. Straight bombs: bank RMS in the last 15 s from 0.7 degrees to 0, misses as before (2.3 ft more on the mean, 18 farther and 17 nearer). Rocket dives: the first rocket 28 ft nearer on the mean (16 of 18 nearer), the cue across the track at the release 48 to 28 ft. Rocket pop-ups: 18 of 18 on the first pass (17 before), stick reversals in the last 6 s from 21 to 0, the first rocket 8 ft nearer (13 of 17 nearer); the burst opens farther out and fires fewer rockets (36 in all, 47 before). Gun runs: from 3 s before the first burst to the last the bank weaved across 5 degrees each way 61 times, up to 16 degrees, and now not at all and within 2.5 degrees; heading error RMS 0.49 to 0.06 degrees; hits 582 to 587, kills 8 to 10. Guided and seeker runs: the same kills (laser 6 of 6, JDAM 3 of 3, Paveway 3 of 3, Mavericks 19 of 24), misses within a fifth of a foot. The pedal's share hardly mattered between 0.3 and 0.75; half keeps the slip, and the speed it costs, small. Level bomb runs, bomb dives and bomb pop-ups fly exactly as before (`ai-strike-rudder-strafe`, `ai-strike-rudder-rockets`) |
| Update (the rudder in flight, 2026-12-21): outside the attack | Since the same day the AI also uses the rudder outside the attack runs ([the rudder in flight](ai.md#the-rudder-in-flight-2026-12-21); opinionated, T.O.R.E, John, 2026-12-21; fitted, agent): air-to-air gun tracking, general flight away from a fight (coordination and heading corrections within about 1 to 2 degrees) and the landing. An attack steer keeps exactly the uses above (a bomb's dive and pop-up still centred); a striker's legs to and from the target fly the general-flight rudder like any AI aircraft. Of the 75 `ai-strike-*` scenarios on 4090aaa5 and with it, 66 are byte-identical and 9 changed where the flight to the target differs (the B-52, Tu-160 and Tu-26 Quick Mission wings, the F-111 and Tu-26 anti-ship runs, the defended and stealth SA-6 and 2S6 runs and the B-52 jammer); all 75 pass, with the same impacts in the anti-ship, defended and stealth runs and the Quick Mission wings' bombs falling as their own scatter draws do (median miss B-52 317 to 391 ft, Tu-160 125 to 145, Tu-26 464 to 457) |
| Release | When the host's shared release test passes (the cue, a bomb's mean path to the terrain in CCIP, the pipper's own point, or brought down to the aim point's ground in LVL, within the gate of the aim, 10% of R and at least 10 ft, or a guided weapon's reach), or (ST-T2) when an unguided cue that sweeps by faster than the gate can catch it has passed its closest point to the aim, that closest point lies inside John's circle around the aim, and the cue there lies inside John's circle around the led target (the ring's outer edge 2R for a ring draw), give or take the gate. The closest point is solved inside the tick (nr-cue, John's answer 12 of 2026-10-13; fitted, agent): between two ticks the cue's position against the aim is a straight line, so the time and distance of its closest approach are exact, the two tests are made at that moment rather than on the tick's samples, and the answer is the same at any tick rate and wherever the ticks fall on the cue's path (the earlier test read the sample before the closest point and flipped on one tick: 125.2 ft off on one sample, 128.3 ft on the next, with a 126 ft circle). A closest point is counted in exactly one tick, and the store leaves at the end of that tick (at most one tick, 8.3 ms or about 6.6 ft of a 470 kt cue, after the true closest point). The first sample counts as a possible closest point, so a cue that first appears inside the circle and opens is released as before. A cue that is still wandering (a dive's rockets) is released at the first closest point whose cue lies inside the ring, not as it opens again afterwards, so rockets in a dive or pop-up may leave up to a second later than before, with the cue about 4 ft nearer the target; in the pass's final or a pop-up's pull, with the cue inside the store's zone 1 range, above the floor for a bomb's dive or level release (a level run may be 200 ft under it where the ground under it rises), and not while the sight warns LOW or FRAG. One trigger call a pass (a pack leaves whole); rockets fire one at the record's cadence while the cue stays inside the circle, at most 8. Seeker missiles fire on the lock (inside zone 1 from the mount, within 10,000 ft or half the zone-1 maximum, an emitting target for a HARM, one guided round at a time) through the AI's own missile release, observed on the ground target |
| Gun bursts | The run is flown onto the target (and its lead): the flight path turns by three times the angle between the gun's ground cue (the round path of the gunsight, followed to the ground) and it. A burst opens when the cue lies within the pilot's fine-tracking reach of the target, 1 degree (at least 25 ft) at the slant range, and inside the gun's reach, and fires at the gun's own cadence for the AI gun employment's 0.5 s burst while the cue stays within that reach, then recovers 0.5 s ([AI guns](ai-gun-employment.md)). **The rounds walk in** (John, 2026-10-12: "gun bursts should lead into the target and Ace just has fewer lead time"): each burst has its seeded draw (the skill circle, 90% inside `R`, 10% in the ring to `2R`), folded to lie short of the target along the track, and its rounds leave from that start point; the aim then walks in a straight line onto the target (and its lead) over the skill's walk-in time, 0.1 s for an Ace, 0.2 s experienced, 0.3 s average and 0.4 s for a Novice, and the rest of the burst lands on the target. The gunner lays each round on that walked aim by turning the barrel's line by the angle from the cue to the target, held to the same 1 degree, plus the angle from the target to the walked aim. Rounds leave from the gun's mount as every AI gun round does; there is no air target to track. Opinionated (John for the walk-in and its dependence on skill, agent for the times, the 1 degree reach and the fold short of the target) |
| Dive pull-out (ST-T2) | A dive pulls out where its pull-out at the present speed and the AI's G limit (radius V² / (g (G - 1)), plus 1 s of sink) bottoms out 1,000 ft over the ground, never below retail's 2,000 ft; retail's max(2R, 2,000 ft) is replaced, its turn radius being far tighter than the aircraft flies (opinionated, agent). While diving, the terrain floor is that plan instead of the general one (whose glide-slope term held ST-T's dives to about 50 degrees): the planned dive exception John allowed |
| Laydown height (ST-T2) | The lowest 50 ft step from 500 ft at which a level release at the present speed clears the sight's LOW rule (the fall lasts the fuze's arming time, with 20% margin) and its FRAG rule (the aircraft, flying on level, is beyond the fragments' reach when the bomb bursts, with 10% margin). Fall time and travel use the shared [bomb flight model](air-to-ground.md#bomb-motion) with the store's body and the target's elevation. Since BMB-AI2 (2026-11-16) the height is held over the highest ground in the last 8,000 ft of the run-in to the aim, not only over the target: raised where that ground is higher than the target's, never lowered (see [BMB-AI2](#bmb-ai2-laydown-over-rising-ground-2026-11-16)). Skill offsets and release tolerances are unchanged. |
| Strafe end | Cease fire and break off at 2,000 ft slant to the target, 500 ft above the ground, the target no longer ahead, or the gun empty. A gun run's terrain floor is the planned pull-out with a 200 ft clearance (a bomb dive's is 1,000 ft), so the run can keep the gun on the target down to the break-off height (fitted, agent, ST-G) |
| Exit | Retail's: a jink of four 3 s legs at maximum speed (12 degrees up, 10 degrees to the side the draw picks) inside 10,000 ft, then 10 degrees up at maximum speed, levelling 2,000 ft over the altitude the strike began at (a dive's exit climbs back to the dive's height), turning back at max(30,000 ft, 2R) (a heavy at 50,000 ft). A target that dies before the pass releases is not followed by the exit: the next target is chosen at once ([Egress, re-attack and going home](#egress-re-attack-and-going-home); John, 2026-10-28) |
| Defend | A B47 defence (missile or gunfire) or a fighter inside 5 nm within 45 degrees of its nose hands the flying back, except inside the 5 s committed-to-release window, where it waits for the release ([Egress, re-attack and going home](#egress-re-attack-and-going-home); John, 2026-10-28). Once no warning has sounded for 10 s it resumes at ingress if [safe](#egress-re-attack-and-going-home) (the safe test as written, confirmed by John on 2026-10-11); if not, it egresses to the exit distance and resumes only if safe by then, else goes home |
| Home | No target or no usable store left: the mission's own return (a landing order with a runway, else the leader flies home) |

Known limits, each an effect of flying through the input-only adapter rather
than a rule: an Ace's 10 m circle is rarely met on a level run's first pass
(the cue must pass within 33 ft of the target; it releases on the re-attack), nor on a short straight rocket run (no release within two passes in the driver runs);
and the column's own guns can bring a striker down at a pop-up's low altitude.
(ST-T2's "level runs land 300 to 350 ft short at every skill" was not the
sight: every run's first bomb took the same scatter draw, 1.25 degrees left
and 1.31 low. Slice ST-LV gives each bomb its own draw and judges the cue at
the aim point's ground, so a release over sloping ground no longer falls
short or long by the slope.)

A gun burst used to land on its own aim draw (slice ST-LV measurement, A-10
GAU-8 on the column's 150 hit point vehicle, whose volume is 15 ft across the
centre): the rounds fell about the drawn aim point and the burst of a skill
below Ace put none of its rounds in the vehicle. John's answer (2026-10-12) is
the walk-in above: each burst opens on its start point and its rounds walk onto
the target over the skill's time. A GAU-8 round that enters the volume takes
13 hit points (80 against armour, a third for a gun, shared by the record's two
rounds a game round), so twelve hits kill the vehicle. The driver's gun run at
the column's vehicle (slice ST-G, one pass, a burst a second from about 7,300
ft out down to the break-off):

| Skill | Start offsets, ft | Bursts | Rounds | Hits | Damage | Vehicle |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| Ace | 11 to 30 | 7 | 140 | 12 | 150 | killed |
| Experienced | 38 to 106 | 7 | 140 | 11 | 143 | 7 of 150 left |
| Average | 65 to 182 | 7 | 140 | 12 | 150 | killed |
| Novice | 92 to 258 | 7 | 140 | 8 | 104 | 46 of 150 left |

The hits come in the later bursts: dispersion at 6,000 to 7,000 ft is wider
than a 15 ft vehicle, so the first three bursts hit nothing at any skill. The
run ends where it breaks off at 2,000 ft slant; a second pass finishes a
vehicle that survives (the Experienced run and the Novice run above).

## SEAD

HARM carriers in a Strike wing take the objective's radars first: SAM radars,
then AAA with radar, then the rest of the briefed set. They fly the fast-high
pass and fire at the HARM's maximum range, then exit. A HARM already flying
keeps homing while the object stays in the missile's 45 degree cone, even if
the radar shuts down ([air-to-ground edge cases](air-to-ground.md#edge-cases)).
The retail Wild Weasel idea ("attack enemy air defenses", manual p. 169) is the
source; the order of radars and the fire range are opinionated (John,
2026-10-11, decision 15) with the details agent. HARM eligibility for the AI
follows retail ([weapons](../formats/weapons.md#ai-release-against-ground-targets)):
any surface target, the lock only while it emits; T.O.R.E fires it inside
the AI's fire range (100,000 ft for the AGM-88) while the target's radar
emits.

## Helicopters

Retail gives helicopters one ground pass: a pop-up with a 1,500 ft offset, a 30
degree pull, point down until 1,500 ft, then exit to 20,000 ft
([B20](ai.md#b20-other-aircraft-families), retail). The class (above) keeps
them to it and to stand-off fire. The AH-64 fires rockets in the pop-up and
the Mi-24 fires AT-2s, holding the line to the target until impact. Rockets and
the AT-2 use the player's release and guided rules. Under threat Missiles a
helicopter stays at the weapon's release range rather than closing to 1,500
ft (fitted).

Built in slice ST-F (`tore_sim::ai::strike::helicopter`). Every choice is a
fixed function of the store and the perceived threat; nothing is drawn but the
rockets' aim offset (the [skill circle](#skill-and-release-precision)).

| Rule | Value | Label |
| --- | --- | --- |
| Store | The AT-2 (or any guided or seeker store) first, then rockets; a laser store only with its own designator. Guns are not used against the ground | fitted (agent) |
| Pass | Under threat Missiles with a guided store: the stand-off attack. Otherwise the pop-up. Either only when it stays outside every threat ring the helicopter knows ([threat awareness](#helicopter-threat-awareness)): a ring on the target turns a pop-up into a stand-off from outside it, and with neither it holds off | fitted (agent), spec rule above; rings opinionated (John, 2026-10-12) |
| Pop-up | Toward a point 1,500 ft above the target until 10,000 ft out, a pull 30 degrees over the line of sight for 6 s, then the nose on the target until 1,500 ft or the target is behind. The pull does not bleed speed: retail's operand slip asks for minimum speed there, T.O.R.E does not copy it | retail shape; no bleed opinionated (John, 2026-10-11, "maintain proper speed for defense and quick exfil") |
| Speed | Every leg, the exit, the hold-off and the break ask for the helicopter's **strike speed**: 80% of its envelope's maximum at its height, never under its minimum (`helicopter_defense::strike_speed`): at 1,500 ft over the ground in a Quick Mission probe the AH-64's maximum is 139 kt and its strike speed 111 kt, the Mi-24's and CH-47's 144 and 115 kt; the Mi-24 nearer the ground about 150 and 120 kt. Not corner: before slice H1 the fighters' adapter slowed a helicopter asked for corner speed until it sank (a Mi-24 on the pop-up went from 120 to 85 kt and into the ground). From slice H1 to slice HF1 every leg asked for the maximum, which the [rotor adapter](ai.md#rotorcraft-and-jet-lift-control) flies (about 150 kt on the Mi-24); passes came too fast for some threats' warnings | keeping speed opinionated (John, 2026-10-11); about 120 kt opinionated (John, 2026-10-13); the 80% share that scales it to each type fitted (agent) |
| Stand-off attack | Masked: toward the target, down toward 200 ft above the ground, to 60% of the weapon's zone-1 range (about where the guided T bar stands, 40% of the reach in from its far edge; 10,800 ft for the AT-2). Unmask: climb 500 ft, nose on the target, for at most 10 s while the shot comes up. Fire, hold the line, then mask again turning away from the target and run out to the weapon's range plus 6,000 ft before turning back | fitted (agent) |
| No hover | The unmask is flown at speed, not from a hover: a moving helicopter keeps its speed for defence. The rotor adapter (slice H1) can now hold a hover on request, so a hovering unmask is possible; the pass does not ask for it yet | fitted (agent) |
| The AT-2 | Leaves when the shared release test passes (the target inside the launcher's 45 degree cone with a clear line, inside the reach). The helicopter then holds its nose on the target, level, until the missile has hit or is gone (the [launcher sight rule](air-to-ground.md): command guidance needs the target in the cone every tick), and only then exits | spec-derived |
| Rockets | The cue is flown onto the pass's drawn aim point: heading at the aim, flight path at the line to the aim plus three times the angle between the aim and the cue, no steeper than 20 degrees down. The first rocket leaves when the cue is within 25% of the circle of the aim, never less than 40 ft (with John's tighter circles a quarter is 8 to 29 ft at the top skills, closer than the AH-64's cue ever came; agent, at the integration) (a fighter's gate is 5%: a helicopter's cue moves slowly and its adapter holds it only to about this), then up to eight at the record's cadence while the cue stays inside the circle | fitted (agent); the circle opinionated (John) |
| Run floor | A pop-up's final ends 500 ft above the ground whatever the cue says (the adapter cannot pull a helicopter out of a steep dive near the ground) | fitted (agent) |
| Exit | The helicopter leaves the target area, always, as if under threat whether or not one is near (John, 2026-10-13: no straight-on exit): it turns away from the target (the heading from the target to itself), round every ring it knows and the ambush ring of a threat that engaged it, and masks at 200 ft over the highest ground under and ahead of it, at its strike speed, out to max(20,000 ft, 2R); then it turns back and chooses again. Retail's exit is 5 degrees up at maximum speed straight on, levelling at the pass's height: after a pop-up that carried an AH-64 on over the Ukraine column at 1,800 ft, where a site it had not seen engaged it and shot it down 87 s into the driver's run (slice HF1) | leaving, always, opinionated (John, 2026-10-13); its shape fitted (agent); the distance retail |
| Defence | The helicopter's own break ([below](#helicopter-defence)); the fighters' break sank a helicopter | opinionated (John, 2026-10-11) |
| After a defence | Back to the ingress, where the rings it knows (and the ring it was ambushed in) decide whether it attacks or holds off ([below](#helicopter-threat-awareness)); the fighters' safe test and withdrawal are not used | opinionated (John, 2026-10-12) |
| Home | The mission's return: a landing order with a home runway, flown as the [vertical landing](ai-airfield.md#vertical-takeoff-and-landing) since slice H2, the way home routed round the threat rings it knows ([below](#helicopter-threat-awareness)); with no runway the leader flies home and holds | spec-derived (the return); the landing and the routing fitted (agent, slice H2) |

### Helicopter defence

*Built in slice ST-H (`tore_sim::ai::helicopter_defense`, the controller's
`DefenseMotion::rotorcraft`, `AiActor::update_defense`).* The fighters' reactions
to a missile or gunfire (B47 and the missile-defence rules) fly a jink or a notch
at corner speed, with a dive of up to 20 degrees when the ground allows. A
helicopter flying them loses its lift and sinks: a Mi-24 under the Ukraine
column's SAMs went into the ground 41 s into the driver's run, without a hit on
it. Retail's helicopter script answers a launch with a break of plus or minus
90 degrees ([B20](ai.md#b20-other-aircraft-families), `H.AI`); T.O.R.E builds
that, keeps the helicopter's speed and height, and adds the terrain masking
John asked for (2026-10-11).

| Rule | Value | Label |
| --- | --- | --- |
| When | From the warning on: the warning of a missile aimed at the helicopter (the B47 delay, receiver gates and countermeasures are the fighters'), or incoming gunfire. A fighter jinks at the last moment its missile-defence rules allow; a helicopter hides at once, so it breaks while any missile is tracked at it | spec-derived; timing opinionated (agent) |
| The break | Heading = the threat's compass bearing plus or minus 90 degrees, on the side that needs the smaller turn from the present heading; at an equal turn (a threat dead ahead or astern) the side the missile's id decides, so it is the same every time. With no bearing known (a hit, a warning without one) plus or minus 90 degrees from the present heading, as retail | retail (the 90 degrees); beam to the threat, opinionated (John, 2026-10-11); the side rule, John's decision 13 (no dice) |
| Not toward the threat | Retail turns toward its target when that is ahead (off-beam under 90 degrees) and breaks only when it is not. A launch warning names no target, so T.O.R.E beams the threat whichever side it is on | opinionated (agent) |
| Turn kept | A turn already begun (bank over 10 degrees) is kept when the break needs more than 45 degrees, so the helicopter does not reverse when the missile selected changes | fitted (agent) |
| Speed | The strike speed ([above](#helicopters): 80% of the maximum, about 120 kt on the Mi-24; the maximum until slice HF1), not corner. Asked for corner speed the adapter lets a helicopter slow until it sinks (the same finding as the pass's). It comes down no faster than it can hold: past its maximum speed it flies level | opinionated (John, 2026-10-11, "keep speed"; 2026-10-13, "about 120 kt"); the numbers fitted (agent) |
| Height | The flight path is held within 10 degrees of level either way: no dive and no zoom. It settles to 200 ft over the highest ground in the next 6 s at that rate | opinionated (John, 2026-10-11, "keep height" and "drop to the masking height"); the numbers fitted (agent) |
| Terrain masking | It tries the break at 90, 60 and 120 degrees off the threat's bearing, on both sides, flies each ten seconds ahead on the terrain, and takes the one that hides it from the threat's site for the most seconds, less a point for each 90 degrees of turn, a point for each 60 degrees it strays from the beam and two points for each second the ground blocks its climb. With no cover anywhere it is the plain beam | fitted (agent) |
| Where the threat sees from | The nearest hostile site the helicopter knows that reaches it (a missile site's missile reach for a missile warning, a gun site's gun reach for gunfire); else the missile itself; a helicopter with no ground picture (a CAP wing) and no missile position masks nothing | fitted (agent) |
| Between the warning and the break | While a threat is up but the controller flies no break of its own (the break has not begun, or the ten quiet seconds after it), the strike flies the course at its strike speed, down toward 200 ft over the highest ground ahead. The fighters' air logic would fly this time at corner speed | fitted (agent) |
| Damage | The engine-protection throttle cut (a quarter of the throttle) is not applied to a helicopter: its throttle is the collective, and a quarter of it is a fall. A helicopter hit in the engine keeps the throttle the AI asks for | opinionated (agent) |

Measured on the strike driver (`--a2g-run UKR QUCOL --pilot ai`, Mi-24 AT-2 and
AH-64 rockets from 4 nm at 1,500 ft, light to heavy SAMs and AAA, 16 runs at
skill 2): before, three helicopters with no damage dived into the ground (41.0,
41.0 and 79.6 s); after, none did. Under the heavy AAA the Mi-24 used to sink at
79.6 s with nothing fired; it now breaks for 38 s, fires both AT-2s, kills the
tank and lives until 108 s, when a hit that broke its flight controls (system
fault 19) put it into a spiral. Under the light SAMs of surface seed 19 it
breaks for 9 s, fires and lives; before, it crashed at 91 s. The break is
retail's 90 degrees off the threat, held at 85 to 147 knots with the flight path
within 10 degrees of level: the numbers are in the `BREAK` lines of the
[driver](../testing/lane-flight.md#ai-strike-driver).

What it does not do. The break alone does not save a helicopter that has to
cross SAMs which cover its whole approach (the column's SA-9s and SA-14
out-range the AT-2). Slice H4 stops it flying into them when it knows of them
([threat awareness](#helicopter-threat-awareness)). A hit that breaks a
helicopter's controls or engine ends in a spiral or a fall whatever the AI does.

### Helicopter threat awareness

*Built in slice H4 (`tore_sim::ai::helicopter_threat`, the helicopter family's
hold-off; John's rule, 2026-10-12).* A helicopter is slow and low: a SAM or gun
site it knows about is somewhere it does not go. What it knows decides what it
does.

```mermaid
stateDiagram-v2
    [*] --> Attack: an attack outside every ring
    [*] --> HoldOff: every attack crosses a known ring
    Attack --> HoldOff: a new ring blocks the pass before release
    HoldOff --> Attack: the ring is gone (SEAD killed the site)
    HoldOff --> Attack: 3 minutes, another target outside every ring
    HoldOff --> Home: 3 minutes, nothing outside the rings
    Attack --> Defend: engaged by a site it did not know (an ambush)
    Defend --> HoldOff: quiet 10 s, leaves the ambush ring
    HoldOff --> Attack: ambush quiet 60 s and out of its ring
```

| Rule | Value | Label |
| --- | --- | --- |
| Aware | A defence in its ground picture: briefed, seen by its sensors, or a surface radar that painted it (the radar, and for a battery's radar the launchers it guides for, become known as if seen, from the next quarter-second refresh). A radar busy with another aircraft gives nothing away. Since 0.2.2 a shoulder-fired team is hidden until spotted near or given away by its launch ([What the AI knows](#what-the-ai-knows)) | opinionated (John, 2026-10-12; hidden teams John, 2026-10-29) |
| Ring | A threat's reach for that helicopter, plus a 2,000 ft margin, measured on the ground: for its missiles while it can guide, the farthest it may launch at a helicopter; for its guns (a SAM or AAA site or a ship; a tank's gun does not count), their launch zone. **Since 0.2.2 a missile's reach is its real launch gate's** (T.O.R.E opinionated change requested by John, 2026-10-29): under the energy rules a site launches whenever the energy model says the round reaches the aircraft, which against a slow, low helicopter lies past the record's zone (SA-14 launches were seen from 15,600 to 16,600 ft with a 13,500 ft zone, SA-7 launches from 10,500 to 14,300 ft with an 8,100 ft zone, so a known site's shot from outside its ring read as an ambush). The host asks the site's own launch gate the same question, flown at once: the helicopter closing head on at 160 kt (above every AI helicopter's maximum), at 0, 1,000 and 2,500 ft above the launcher, the wind along the line either way, no terrain in the way, the launcher at the top of its 250 ft altitude band, at the site's skill. The farthest distance that still hits (to 100 ft, on the far side) is the reach, never less than the launch zone. It is worked out once per record, skill, mount pitch, altitude band and wind. With the Ukraine column's sites (skill 1, near sea level, a light wind) the rings are SA-7 18,300 ft, SA-14 19,500 ft, SA-9 18,600 ft, SA-15 43,600 ft and SA-6 80,500 ft, against 10,100, 15,500, 18,200, 34,400 and 69,500 ft from the zones. Under the other missile rules the launch zone is the gate, and the ring | rule opinionated (John, 2026-10-12; the real launch reach John, 2026-10-29); the bound's numbers and the margin fitted (agent) |
| Attack outside the rings | The pop-up needs the target, and the straight line to it, outside every ring. A line that starts inside a ring counts only when it leads straight out: it ends outside and never comes nearer the site than where it starts (since 0.2.2; before, a pop-up that ran on deeper into a known SA-14 ring and left it later counted as leaving). A guided store (the AT-2) may instead fire from a point outside the rings: tried at its usual stand-off range (60% of the zone) and just inside the AI's fire range (95% of 10,000 ft or half the zone), on bearings from the target that start at the helicopter's own and step 15 degrees either way round; the point, the line to it and the stretch it carries on toward the target while it unmasks and guides (the **advance**) must all be outside the rings. Since 0.2.2 the advance is the store's time of flight from the firing point at the helicopter's guiding speed (its strike speed plus the 10 kt the rotor adapter may stand over it) plus 1,000 ft for the unmask's climb, never less than the 2,500 ft it was before (T.O.R.E opinionated change requested by John, 2026-10-29: the energy rules' AT-2 was measured flying 16.5 to 24.3 s from 10,800 to 12,200 ft, and the Mi-24 carried on 3,700 to 5,400 ft into the SA-14 ring it had planned to stay out of). The host flies the time of flight once per record: the energy model's flight from 700 ft over flat ground at 120 kt, level, to a vehicle at 25, 50, 75 and 100% of the zone (a range it does not reach at the last reached one's pace), straight lines between; under the other rules the range at the record's top speed. For the AT-2: 7.7 s at 4,500 ft, 14.6 s at 9,000 ft, 24.7 s at 13,500 ft, so 18.6 s from the usual 10,800 ft and an advance of about 5,100 ft (about 4,500 ft from 9,500 ft). The unmask's longest climb, 10 s, can carry it about 300 ft past the advance: inside a ring's margin, never a threat's reach. Off the straight line, it flies to that point masked, turns its nose onto the target and fires only within 15 degrees of it | fitted (agent) |
| Farther out, to the store's reach | **Since 0.2.2** (T.O.R.E opinionated change requested by John on 2026-10-29: "If an attack aircraft can hit outside of range safely of known threats AI should do that"). With no firing point clear at the usual ranges, the stand-off looks farther out: the ranges on a 500 ft grid past the usual ones, nearest first, each at every bearing as above, out to the store's reliable reach. The first firing point that stands outside every ring with its way in and its advance is the plan. The AT-2 flies faster than the helicopter, so the advance's end moves out as the range grows: from 10,800 ft its end lies about 5,700 ft from the target, from 13,500 ft about 7,100 ft. A range counts only when the host says the shot hits from there and from 500 ft nearer and farther (the [stand-off reach](#stand-off-reach) answers, asked from the top of the unmask, 700 ft over the ground under the helicopter, at its strike speed). So the AT-2's ground band from a low hover and the last 500 ft of its reach are never planned, and under rings a usual range whose shot would not hit is skipped too. The nearest range is taken (a better chance and a shorter flight); it holds off only when no range within reach stands clear. With no ring at all the run is unchanged. The energy rules' AT-2 from its unmask at 120 kt hits out to 15,000 ft, so it plans to 14,500 ft. Under the other missile rules the AI lets a guided round go no farther out than the sight's bar (60% of the zone), its usual range, so nothing changes there | rule opinionated (John, 2026-10-29); the grid and the reliability test fitted (agent) |
| A moving target: the move-ahead ambush | **Since 0.2.2** (T.O.R.E opinionated change requested by John on 2026-10-29: "whatever is realistic here, seems like a move ahead ambush makes sense"). On a moving target under known rings the stand-off is planned on where the target will be, not where it is: see [Move-ahead ambush](#move-ahead-ambush) | rule opinionated (John, 2026-10-29); numbers fitted (agent) |
| This covers SAMs that out-range the weapon | A SAM whose ring covers every firing point blocks the attack: the helicopter holds off instead of flying the stand-off under it (the open ST-H question) | opinionated (John, 2026-10-12) |
| Not pressed through | A ring that appears (a new site perceived, a radar painting it) before anything has left blocks the pass in hand: the helicopter turns away to hold off. This holds even when another attack stands clear (a pop-up whose target a newly seen gun covers, while a stand-off from outside the gun's ring would do): the hold-off then chooses that attack at once, without a radio call. Before 0.2.2 the pass in hand was given up only when no attack at all stood clear, so the pop-up flew on into the gun. A pass already fired is finished (its AT-2 held to impact) | opinionated (John, 2026-10-12) |
| Hold off | It circles a point outside every ring (with room for its 3,000 ft circle), at its strike speed, 200 ft over the highest ground under and ahead of it: the nearest such point, or one slid round the nearest site by 30 or 60 degrees where the terrain hides it from the site | rule opinionated (John, 2026-10-12); numbers fitted (agent): the AI's adapter cannot hover a helicopter |
| Wait for SEAD | Up to 3 minutes. Each step it looks again; once an attack outside the rings exists (the site destroyed or no longer able to guide), it attacks | opinionated (John, 2026-10-12; 3 minutes the lead's number) |
| Then | Another target an attack outside every ring can reach (the nearest briefed, then an opportunity target near the objective); with none, home. From then on it does not wait again | opinionated (John, 2026-10-12) |
| Not aware | Engaged (a missile warning or gunfire) by a site it did not know, it breaks (the [helicopter defence](#helicopter-defence)) and marks an ambush ring of 3 nm round a point 1 nm from where it was engaged toward the threat's bearing (or round that place with no bearing), and says "Engaged, leaving the threat ring" (`threat_leave`). **Only an unknown shooter is an ambush** (T.O.R.E opinionated change requested by John, 2026-10-29; before, any engagement from outside every ring it knew was one, so a known site's long shot read as an ambush). The helicopter tells the shooter as a pilot would, from what it sees: a known site's ring whose site lies within 20 degrees of the threat's bearing and near enough to have fired (inside the ring widened by another 2,000 ft margin; within 1,000 ft of the site the bearing is not needed) is the shooter; with no bearing, the known ring it is inside. It judges this as the defence starts and again at each tick of the break that has the threat's bearing (a tick without one is no evidence of a new shooter). A shot from a known site is no ambush: inside that site's ring it leaves by the shortest way out (below), and the ring keeps it out, with no ambush ring and no `threat_leave`. **A team its own launch gave away** (since 0.2.2, T.O.R.E opinionated change requested by John, 2026-10-29): it is a known ring from the next quarter-second refresh, so the plans keep out of it at once, but the shot that gave it away still came from a site the helicopter did not know. A site known only by its own launch in the last 30 s (longer than a shoulder-fired round flies; fitted, agent) is therefore not taken as the shooter, and the break that answers that shot is an ambush; later shots from it are a known site's. What made a launch unknown before 0.2.2 is the eye's listing, measured on the strike driver (2026-10-29, `SEEN`, `SIGHT` and `SHOT` lines): a site is listed at the first 6 s rebuild in which it lies within its listing distance (`maxVisDist`, 19,968 ft for every missile and gun site), inside the eye's volume (the Mi-24's is 150 degrees either side of the nose and 120 up and down, so only a wedge of 60 degrees dead astern is blind) and on a clear line (eight probes along it). A missile site needs about 20 s of unbroken clear line to its first launch (its first preparation of 15 s at the record's value, scaled by its experience, then its tracking delay), so wherever the terrain lets it see the helicopter the helicopter lists it long before it fires: in 120 candidates on the Kuril ridge and the Ukraine mountains the site was listed at most 1.6 s after its line first opened (30 listings) and launched at least 20 s after it (7 launches, every one from a known site). The 50 nearest contacts it lists cut a site off only in a crowd of more than 50 and only late in the approach. A launch is unknown from a hidden shoulder-fired team (since 0.2.2), from a site hidden by its listing distance (the driver's `--site-sight`, kept as a tool) or from dead astern, whose missile then comes from behind and is not outflown (two hits of 25 of 103 hit points) | opinionated (John, 2026-10-12 and 2026-10-29); ring, bearing window fitted (agent) |
| Leave and stay out | Once the break's 10 quiet seconds are over it leaves the ambush ring (the hold off above) and stays out while the threat engages it. A minute with no warning or gunfire, outside the ring, and the ring is forgotten: it may resume. A threat it now knows is a ring of its own | opinionated (John, 2026-10-12); 60 s fitted (agent) |
| Exit | An exit heading that would carry it into a ring within 4,000 ft turns by 15 degree steps to the nearest heading that does not | fitted (agent) |
| No dice | Every choice is a fixed function of the threats, the positions, the store and the terrain | John's decision 13 |

**Radio and replay.** The decisions use the wingman's text line to its lead
(the "Winchester" style): "Threat on target, holding off" (once the hold-off
has lasted 5 s, so a plan that comes clear at once says nothing), "Threat
clear, resuming", "Target defended, switching targets", "Target defended, RTB"
and "Engaged, leaving the threat ring". Each is an `ai.strike` replay event with
the reason `threat_hold_off`, `threat_resume`, `threat_retarget`, `threat_home`
or `threat_leave`, like the no-laze decisions; the strike driver prints them as
`THREAT` lines ([driver](../testing/lane-flight.md#ai-strike-driver)).

Measured on the strike driver (`ai-strike-heli-defended`, Mi-24 with AT-2s from
4 nm at 1,500 ft, slice H4). Under the column's heavy AAA (skill 1) it flies to
a firing point off the straight line, outside the guns' rings, fires from
11,000 ft and hurts the tank without a shot fired at it (before, it flew the
pop-up through the guns and was lost). It guided on into the ring of the
column's ZSU-23 3,660 ft from the tank, ending 7,269 ft from the tank; since the
advance follows the AT-2's flight (2026-10-29) every firing point at its usual
ranges would carry it there, and it held off 20 s in. Since it also looks out to
the AT-2's reach (2026-10-29) it kept attacking from farther out while the
column drove on among the guns, which stand still: its plan moved out from
10,800 ft at the start to 14,500 ft at 105 s, each plan spoiled within seconds as
the column moved, and at 113 s no range within the AT-2's reach stood clear, so
it held off. Since the [move-ahead ambush](#move-ahead-ambush) (2026-10-29) it
plans on where the tank will be and fires at 86 s from outside every gun ring
it knows, hurting the tank. At the factory, with its ZSU-23 moved from 2,650
to 4,500 ft from the factory, it gives up the pop-up for a stand-off once it sees
the gun and kills the factory. Under a SAM that out-ranges the AT-2
(surface seed 19) every attack crosses a ring: it holds off for three minutes and
goes home untouched. Under an SA-14 team on the target (seed 4) it did the same
until the game hid shoulder-fired teams and the move-ahead ambush came (John,
2026-10-29). Since then neither of the seed's two SA-14 teams is known at the
start. The team 2,935 ft from the tank launches at 29 s from 15,900 ft
(`SHOT ... known=no`); the launch gives it away, the helicopter holds off its
ring and breaks the round as an ambush (`threat_leave`), the team being known
only by that launch. The column drives out from under the ring, and at 198 s,
11 s before the three minutes run out, a move-ahead shot from 14,500 ft stands
clear of it (`threat_resume`; the helicopter stays 8,800 ft or more outside the
team's reach). On the way the other hidden team, 16,500 ft off, launches at
204 s (`known=no`): it holds off again, leaves that ambush and goes home at
385 s without firing, nothing clear of the two rings. With the seed 4
sites destroyed a minute in (the driver's SEAD stand-in) it resumes at once and
hurts the tank. Under seed 15 an SA-14 it had not seen engaged it at 155 s: it broke, left the ring, held, resumed at 266 s, once the threat had been quiet a minute, and hurt the tank from outside the rings it now knew. Since slice H1 the Mi-24 flew its real 150 kt and fired before that ambush, which then came on its exit straight on over the column. Since slice HF1 it flies about 115 kt and its exit turns away from the target, and that ambush no longer came; the run moved the seed's SA-14 5,000 ft south-west of the column (the driver's `--place-site`, John 2026-10-13) and the Mi-24 held off that ring, resumed once the column had driven out of it and fired, and an SA-7 it had not seen engaged it on its way out; it broke, left that ring, held off, resumed and fired again, killing the tank. With the 0.2.2 slower AT-2 it fired late and drifted into the SA-14's ring after the resume, and that SA-14's long shot (16,438 ft against its 15,500 ft ring) read as an ambush. Under John's rules of 2026-10-29 the SA-14's ring is 19,500 ft, the column does not leave it, and that layout holds off and goes home.

**The ambush layout of 2026-10-29** (`ai-strike-heli-defended`, two runs). Terrain cannot make a launch unknown here ([Not aware](#helicopter-threat-awareness)). The runs first hid the site by its listing distance (`--site-sight 3000`, a driver stand-in); since the game hides shoulder-fired teams ([What the AI knows](#what-the-ai-knows), John 2026-10-29) they use that rule and no stand-in. On `~QUFACT` with `--defenses 0 1`, a lone SA-7 team (surface seed 7, skill 2) or SA-14 team (seed 8, skill 3) is moved to bearing 190 and 7,000 ft from the factory (`--place-site`) and destroyed 4 s after its first launch (`--sead-site`, `--sead-after-shot 4`). The Mi-24 would spot it within 3,500 ft (skill 2) or 4,000 ft (skill 3). It flies the pop-up in from 4 nm at 1,500 ft.

- The SA-7 launches at 32.5 s from 10,850 ft (the SA-14 at 20.0 s from 13,400 ft) at a helicopter that does not know it: `SHOT ... known=no`. The launch gives the team away at the next quarter-second refresh (the driver's `SEEN` line, 0.25 to 0.5 s later); the break that answers it is still an ambush, because the team was known only by that launch.
- `threat_leave` follows 1.2 to 1.7 s later. It breaks, the first round hits (78 of 103 hit points) and the ambush ring of 3 nm round a point 1 nm toward the threat lies across its way to the target. The second round, 10 s after the first, would hit as well, take it below half its hit points and send it home, which the stand-in prevents.
- It holds off outside the ring. `threat_resume` comes at 119 s (SA-14: 101 s), once the ring has been quiet a minute; it releases at 210 s (207 s) and the factory dies to that shot at 226 s (223 s).

Margins under the game's rule (2026-10-29, headless runs of the binary with the hidden teams, checker's clauses):

- **Skill and seed**: the layout report's ten seed and SAM level combinations (seeds 7, 8, 9, 10, 12 and 0, the other sites parked 200,000 ft away) at skills 1, 2 and 3: 30 of 30 pass, each the same run at every skill. The spotting distance never decides it: the first launch comes from 10,850 ft (SA-7) or 13,400 ft (SA-14), 6,850 and 9,400 ft beyond the best pilot's 4,000 ft. Across the place grid below no first launch came from nearer than 10,310 ft.
- **Site place**, at skill 3 (the longest spotting distance): bearings 140 to 230 degrees (every 15) and 5,000 to 10,000 ft (every 1,000): 39 of 42 SA-7 places and 38 of 42 SA-14 places pass. Every place at bearings 170 to 200 passes for both; the nominal 190 is at least 25 degrees from a failing bearing. The failures (SA-7 at 215 and 9,000 or 10,000 ft and at 230 and 10,000 ft; SA-14 at 140 and 155 at a few distances) come from the hold-off the launch now starts at once, which can bring the break later and lower (down to 119 ft over the ground) or the way back over a second shot; with the base binary and the old stand-in five of those seven places failed too.

What the layout did not hang on with the stand-in (headless runs, all passing the checker's clauses):

- The pilot's skill (0, 1, 2 and 3 give the same run), the start (800 to 3,000 ft, 100 to 140 kt, 3 to 5 nm out, headings 20 degrees either side) and the seed (any seed that gives a SAM site of that type, the others parked 200,000 ft away: ten seed and SAM level combinations).
- The site's place: at bearing 190 every distance from 500 to 16,000 ft passes, and at 7,000 ft every bearing from 100 to 265 degrees. All 90 positions at bearings 140 to 230 degrees (every 10) and 5,000 to 10,000 ft (every 1,000 ft) pass. The nominal place is 75 degrees from the nearer bearing edge, 90 from the other, and has no distance edge to the near side.
- The listing distance, anywhere from 256 to 11,000 ft, and the stand-in's delay, anywhere from 0 to 9.5 s after the first launch (the second round comes 10 s after it).

Where it breaks: the site short of bearing 100 or past 265 (north of the target: the ambush comes after the release and the factory is dead before the shot, or none comes at all), the site 10,500 to 12,500 ft out at bearing 210 (the shot comes at once, 20 s in, and the ring does not stop the way back: `threat_leave` without a `threat_resume`; farther out some positions pass again), and a listing distance of 12,000 ft (the Mi-24 lists the site before it fires, the shot is `known=yes`, and the checker refuses the leave). More than 700 headless runs, among them 120 on the Kuril ridge and the Ukraine mountains, found the layout and the limits of the unknown launch above.

**Leaving a ring and going home** (slice H2, fitted, agent). Inside a ring it
knows, after a break it leaves by the shortest way out, straight away from the
site, instead of holding its course deeper in, and the hold-off circle does the
same near its centre. The flight home leaves any known ring first, then flies
round the rings across the way home on a circle 1,000 ft outside each, on the
side away from its centre, and straight home once the line is clear
([home past threats](ai-airfield.md#vertical-takeoff-and-landing)). What it still
cannot do: a helicopter that starts inside a lethal ring (the driver's 4 nm start
under some SAM layouts) is often in a missile's reach before it is out, and the
ambush ring it does not know yet is not routed round.

### Move-ahead ambush

**T.O.R.E opinionated change requested by John on 2026-10-29** ("whatever is
realistic here, seems like a move ahead ambush makes sense", under his rule
that an attacker able to hit from outside every known threat does so; built in
`tore_sim::ai::helicopter_ahead`). Retail has no such rule. Before, a
helicopter planned its stand-off on a moving target's place now: a column
driving on among guns that stand still spoiled each plan within seconds, and
the Mi-24 re-planned until nothing stood clear and held off. Now, on a moving
target (5 ft/s or more) under known rings, with a guided store:

```mermaid
flowchart LR
    A[Predict the target and moving rings] --> B[Search fire time, range, bearing]
    B -->|a point outside every ring| C[Fly to the wait circle, masked]
    B -->|none| F[Stand-off on its place now, as before, or hold off]
    C -->|time to go| D[In along the firing radial, unmask]
    D -->|in range, shot clear| E[Fire, guide, exit]
    C -->|target stops or turns out of range, a ring over the plan| B
    D -->|not away 1,000 ft past the point| G[Give the pass up, choose again]
```

| Rule | Value | Label |
| --- | --- | --- |
| What it predicts with | The target's perceived ground velocity (the host's solution on it, else its listed contact), held straight. The AI is not told a column's route: its ground picture holds each contact's place and velocity, not its waypoints. A known defence its lists hold moving (a gun driving with a column) is predicted the same way and its ring moves with it; every other ring stands where the site is known. A target slower than 5 ft/s is static and is attacked as before | opinionated (agent, from what the AI may see); 5 ft/s fitted (agent) |
| How far ahead | 3 minutes (the hold-off's wait; a column's legs last six minutes or more) | fitted (agent) |
| The search | Fire times 5 s apart out to 3 minutes; at each, the firing ranges whose shot the host says hits reliably ([stand-off reach](#stand-off-reach); the usual ranges, then out to the reach, nearest first); at each, the bearings from the target's place then, starting at the helicopter's side and stepping 15 degrees either way round. A firing point is taken when the target's path comes to that range of it and the helicopter can be there while it is, nose on (by the lead-in point 3,000 ft out on the firing radial, unless it is already on the radial heading in within 30 degrees), with 2 s in hand and no longer than 2 minutes to wait. The shot's time is the later of the two. The first point found is flown: the earliest fire time, then the nearest range, then the nearest bearing | fitted (agent) |
| Outside every ring | Each ring where it will be at that time (a moving ring by its velocity): the way in; the wait, a 3,000 ft circle round the lead-in point, when it has more than 5 s to spare (else the lead-in leg); and the advance. The advance is 1,000 ft straight at the target for the unmask, then the store's flight to where it meets the moving target (two rounds of the intercept) flown at the guiding speed, followed in 1 s steps. The search keeps 500 ft more room than a plan in hand needs, so a plan made on the edge is not dropped at once. The shot must hit reliably both at the target's place at the shot and where the round meets it | fitted (agent) |
| Guiding off the nose | While it guides, the nose may be held 30 or 40 degrees either side of the target instead of on it, tried in that order after straight on: command guidance needs the target inside the launcher's 45 degree cone every tick ([air-to-ground](air-to-ground.md)), and the adapter holds a commanded heading within 2 degrees. Off the nose the advance closes on the target more slowly and slides to one side, away from a ring the straight line would run into | opinionated (agent: a pilot guiding a command missile turns within the sight's limits); angles fitted (agent) |
| Flying it | It flies to the wait circle and circles there, masked at 200 ft over the ground, at its strike speed. It leaves in time to come in along the firing radial as the target reaches the planned range (2 s in hand, counting the last 1,000 ft, where it unmasks), unmasks with its nose within 30 degrees of the target, and fires once the target is within 500 ft (one range step) of the planned range and the shot from where it is, now, hits reliably and its advance stays outside every ring (the last check; it picks the nose offset to guide with). Not away by 1,000 ft past the firing point, it gives the pass up: farther in, the advance was not judged | fitted (agent) |
| Planned again | The plan is a firing point and a range. Checked once a second after it is made: dropped when the target stops, or its path as it drives now no longer comes within 500 ft of the planned range of the point while the helicopter can be there, when the shot from there no longer hits reliably, or when a ring (new, or moving) comes over the wait or the advance. A target that turns but still drives into range is waited for. Then it chooses again: another move-ahead, the stand-off on the target's place now, or the hold-off. The full search runs at most once a second | fitted (agent) |
| None found | The stand-off planned on the target's place now, as before; while that is flown on a moving target, the move-ahead is looked for once a second and taken when one stands. With nothing at all, it holds off | fitted (agent) |

The checkpoint holds the plan in hand (firing point, lead-in point, aim point,
range, nose offset, planned tick and shot tick). Everything else is worked out
again from the picture, so a restored helicopter flies on as before.

Measured on the strike driver (`ai-strike-heli-defended`, the heavy-AAA column,
2026-10-29): every gun of the layout stands (`--defenses` places standing
sites; the column's nine tanks are its only movers). The Mi-24 plans a
move-ahead from 1 s and sets up west of the road; the column turns south-east
at about 62 s, which spoils that plan; it plans again on the new course and
fires at 86 s from 13,900 ft, its advance outside every gun ring it knows. The
AT-2 hits (120 of the T-90's 200 hit points), no gun fires at it, and its exit
turn takes it about 960 ft into the 2,000 ft margin of a ZSU-23's ring, never
into a gun's reach. Most of this layout leaves no safe shot at all: with the
target's true path known in advance and a straight advance, no firing point
stands outside every ring; with the nose held off the target a few short
windows open, the one it takes among them.

### AI helicopters in Quick Mission

*Built in slice ST-H (John, 2026-10-11, "AI helicopters as Quick Mission AI
wingmen").* The AH-64 and the Mi-24 are offered in every AI wing of the creator
(friendly wings 2 and 3, enemy wings 1 to 3) and in friendly wing 1 on an
airborne start. Since slice H3 (John, 2026-10-12) so are the CH-47, the V-22, the
AV-8 and the Yak-141 (`AircraftId::ai_flyable` is true for every aircraft). The AI
flies them on the same powered-lift physics a player uses ([AI
wingmen](variety-flight.md#ai-wingmen)).

| Rule | Value | Label |
| --- | --- | --- |
| Role | The bomber-class default applies: the AH-64 and the Mi-24 carry the class word 0x4000, like the A-4E, so a friendly wing 2 or 3 of helicopters strikes when a ground target is set (or when "Strike the ground target" is chosen) and flies CAP otherwise; the player's wing and every Redfor wing stay CAP. The CH-47 and the V-22 carry the same word and no surface store: they never strike. The CH-47 (unarmed, an AI wing choice only, John 2026-10-12) flies the mission's route, defends with the helicopter break, and answers a ground order "Winchester" (no usable surface store) | retail (the class word), opinionated (John, 2026-10-11 and 2026-10-12); the no-store rule agent (slice H3) |
| Start, AI wings | A helicopter of the AI's own wings starts 1,500 ft over the ground under it, in trimmed forward flight, not at the mission altitude and not raised to the 5,000 ft sea-level floor of the other aircraft, at the height the pop-up flies. It was a workaround (the fighters' adapter could not make a helicopter climb or descend by much); since slice H1 the AI climbs and descends on the collective, and the start is kept because John liked it (2026-10-12). A helicopter of the player's wing starts with the player | opinionated (agent; kept, John 2026-10-12) |
| Start, ground | Since slice H2 the AI takes every vertical type off the ground ([vertical takeoff](ai-airfield.md#vertical-takeoff-and-landing)): a player in a helicopter, the V-22, the AV-8 or the Yak-141 on a ground start keeps the AI wingmen of friendly wing 1 (before, it led wing 1 alone), and an enemy ground start of these types takes off. The other wings start airborne at any start | opinionated (John, 2026-10-12: ground starts with AI wingmen) |
| Fuel | A helicopter and the V-22 keep a fuel schedule of their own since slice H3, and since slice HF2 they burn by the power the rotor draws (the record's flow is no longer read; the Mi-24 flies about two hours, the AH-64 and the V-22 an hour or more at a hover, not 18 to 33 minutes). Time home is at 80 percent of the envelope's top speed (the fighters' fifth of the envelope is 55 knots for the AH-64), bingo under it plus 5 minutes (B48's, John 2026-10-13), caution plus 10, critical under 4; a home a full tank could not fly to and back from with the reserve is no home (no schedule). Bingo flies the way home at that speed and lands (slice H2). Details and why in [the AI's fuel](ai.md#rotorcraft-fuel-slices-h3-and-hf2) | fitted (agent, slices H3 and HF2); the 5 minute reserve opinionated (John) |
| Landing | Since slice H2 every landing (Land, Bug Out, bingo, the end of the mission, damage, a wingman joining its leader) flies the [vertical landing](ai-airfield.md#vertical-takeoff-and-landing): the helicopter marshal and gates, a hover over the landing point, a vertical descent under the shared touchdown rule, an air taxi to a parking slot, engines off | opinionated (John, 2026-10-12); numbers fitted (agent) |
| Air combat | Unchanged: the fighters' air logic, which in the 5 v 5 probes keeps a helicopter within 16 degrees of level at under 135 knots. The probes (`ai-fight-heli-*`) found no helicopter that dived or overspeed without a hit | spec-derived |
| Pass | The pop-up and the stand-off, defence and exit above | as above |

### Helicopters on the rotor adapter

*Slice H1 of the helicopter and VTOL AI pass (2026-10-12).* The helicopters now
fly the strike's steer requests through the [rotor
adapter](ai.md#rotorcraft-and-jet-lift-control) on their powered-lift physics, in
single player too, instead of the fighters' adapter. What changed for the pass and
the defence, measured on the strike driver:

| Rule | Value | Label |
| --- | --- | --- |
| Masking height | The B44 terrain floor's minimum height is 100 ft for a rotorcraft (the fighters' 300 ft kept a helicopter at 300 ft or more, above the 200 ft masking height), so the defence and the stand-off attack now fly at 200 ft | fitted (agent) |
| Defence speed | The defence's "no descent past the maximum speed" allows the rotor adapter 10 kt over the maximum, which it holds on the cyclic whatever the path (it levelled off every other second at 150 kt) | fitted (agent) |
| Pointing | A pop-up's pull and a rocket run's steep dive at speed are flown with the nose on the path and the speed on the collective, so the rockets leave along the path the run asks for | fitted (agent) |
| Faster | A helicopter now reaches the speed asked (the Mi-24 about 150 kt at its maximum, against 120 to 140 kt before): it reaches its firing point sooner, before some SAMs launch at it, and closes further on the target while it holds an AT-2's line. Since slice HF1 it asks for its strike speed, 80% of the maximum | consequence, see the measurements |

### Helicopters and lasing

Slice ST-L's lase duty is not flown by a helicopter, and cannot be: none that
the AI flies has a designator. The AH-64 carries a FLIR only, the Mi-24 no
sight at all, and the one rotorcraft with a built-in laser (the V-22's KA50L) is
not an AI aircraft ([air-to-ground](air-to-ground.md#the-targeting-sight)).
`AiWings::order_lase` therefore refuses them for want of a designator whether
or not the class is excluded; the exclusion in `can_lase` is kept so a helicopter
that gained a pod would not inherit a fixed-wing hold by accident. A helicopter
hold would need its own tactics, not the pod orbit: the orbit's bank limit (the
target's depression less 5 degrees) is zero for a pod at the helicopter's 1,500
ft and a 3 nm radius (4.7 degrees down), so the hold would be a close slow orbit
or a masked unmask-and-lase, which wants the hover the adapter does not have.
Not built.

## AC-130

Retail circles a target on a left pylon turn (`circle 0 4000 2000 35`, at a
speed halfway between corner and maximum, re-issued every 5 s; [B20](ai.md#b20-other-aircraft-families),
[formats](../formats/ai.md#strike-maneuvers-steering-frame-and-orbit)). Its
numbers are script constants, not derived from the guns: radius **4,000 ft**
horizontal about the moving target, **2,000 ft** above it, heading to the
centre plus 90 degrees (45 to 135 as it converges), and a requested bank of 35
degrees that the AC-130's `maxBank` of **30 degrees** caps (it banks 20 to 30).
On that orbit the target is 4,472 ft slant, 26.6 degrees down and abeam left,
about a third of the 13,000 ft gun zone, inside every mount arc (retail). The arcs ST-R
confirmed, as half-widths about the left-facing neutral: C_25 60/60, C_40 45/45,
C_105 25 in heading and 45 in pitch. John asked
that the gunship "know range and circle targets appropriately based on where
guns can hit" (opinionated, John, 2026-10-11). The orbit is therefore chosen
from the guns:

| Rule | Value | Label |
| --- | --- | --- |
| Gun reach used | The shortest range of the guns it will fire. All three installed guns have **13,000 ft** | spec-derived ([linked guns](ac130-linked-guns.md)) |
| Slant range to the target | 80% of the reach: **10,400 ft** | fitted |
| Depression angle | **35 degrees**, inside the 105 mm's elevation limit of 45 degrees and the 25 and 40 mm's | fitted on the shipped arcs |
| Orbit height and radius | `h = slant x sin 35 = 5,965 ft` above the target, `r = slant x cos 35 = 8,520 ft` | fitted |
| Minimum radius | If the aircraft's turn radius at the orbit speed and at most `maxBank` (about 6,200 ft at 200 kt and 30 degrees of bank) exceeds `r`, raise `r` to it and `h` with it, keeping 35 degrees | fitted |
| Direction | Left-hand, guns toward the target (the guns' arcs are left side only) | retail direction, spec-derived arcs |
| Bank limit | The orbit never asks for more bank than the aircraft's `maxBank` (30 degrees for the AC-130). When the radius for the planned speed and bank is larger than `r`, the radius grows (and the height with it, keeping 35 degrees); the bank does not. This replaces the 35 degree bank of the earlier draft | opinionated (agent); retail also caps bank at `maxBank` |
| Mount limits | The target stays inside the arcs above (C_25 60/60, C_40 45/45, C_105 25 heading, 45 pitch); 35 degrees of depression is inside every pitch limit | retail (arcs), fitted (orbit) |
| Retail orbit, for comparison | 4,000 ft radius, 2,000 ft high, slant 4,472 ft (34% of reach), fixed. T.O.R.E departs on purpose: John asked for the orbit from gun reach, which puts the aircraft farther out and higher | retail, opinionated (John, 2026-10-11) for the departure |
| Speed | Halfway between corner and maximum | retail |
| Firing | Gunship sight on the target; guns fire inside their arcs and the 13,000 ft range, as the player's | spec-derived |
| Threat | With a known SAM covering the target it does not ingress and holds off; under AAA it continues | opinionated (agent); confirmed by John (2026-10-11) |

How it is built (slice ST-F, `tore_sim::ai::strike::gunship`, the bridge
`tore_world::ai_wings::gunship`, the gun train in
`tore_sim::combat::live::gunship_fire`). All fitted (agent, 2026-10-11) unless
marked:

| Rule | Value |
| --- | --- |
| Planning bank | The orbit is planned at the maximum bank less 5 degrees (25 for the AC-130), leaving the bank law room to correct; the radius grows past `r` when the turn at that bank needs it |
| Speed cap | The radius grows only until the slant range is 90% of the reach (11,700 ft, a 9,584 ft radius); beyond that the speed comes down from the retail midpoint until the turn fits, never below corner. Retail's midpoint at the AC-130's limits in the driver is about 191 kt, which fits the 8,520 ft radius at about 21 degrees of bank |
| Flying the orbit | Retail's circle law for the heading (the bearing to the target plus 90 degrees, less 45 degrees per radius of distance error, held to 45 to 135), flown with an explicit bank: the heading error closed in 4 s plus the orbit's own turn rate, blended in by retail's on-orbit score, never past the maximum bank. Height held at the orbit's, at most 10 degrees of climb or dive. The orbit follows a moving target |
| On the orbit | Within 25% of the radius of it and within 30 degrees of the circle law's heading; firing only there |
| Bursts | A burst every 2 s on the orbit. The 25 mm fires in the first second of each (30 rounds); the 40 and 105 mm fire every round they are due at their own rates, 100 and 10 a minute |
| Skill for guns | Each burst opens at the target plus an offset drawn like a bomb pass's ([skill circle](#skill-and-release-precision): the same seeded draw with the burst's number, 90% inside `R`, 10% in the ring to `2R`), and the aim walks in a straight line onto the target over the skill's walk-in time, the same rule as a fighter's gun run (0.1 s for an Ace to 0.4 s for a Novice, [gun bursts](#how-the-ai-flies-a-pass)). The 25 mm's second of fire is mostly on the target; the slow guns (40 and 105 mm) fire when due, so most of their rounds leave after the walk-in (a Novice's first 0.4 s of each 2 s cycle is the only part off the target). Replaces the earlier halving per burst. Opinionated (John for the rule, agent for the times and for applying it to the slow guns as the same cycle) |
| Aim | Each gun is trained on the burst's aim with its own ballistics, as the player's gunsight trains it: led by the round's time of flight and raised by its drop; then the train is walked until the gunsight's pipper (the march of the trajectory the simulation flies) sits on the aim, as a gunner puts the pipper on the target (the lead-and-drop solution alone left the rounds 50 to 65 ft off at 10,400 ft). This replaces retail's AI aim, 20 ft above the target with no drop (about 17 ft low at 4,470 ft). A round fired along the train lands within 20 ft of its aim plus the gun's own dispersion cone, the same cone a player's rounds have (unit test, all three guns from a 330 ft/s orbit) |
| Mount arcs | A gun fires only when its train lies inside its arcs (25 mm 60/60, 40 mm 45/45, 105 mm 25 in heading and 45 in elevation, about abeam left), the aim inside its zone-1 range, its own airframe clear and the terrain line open. The AI trains its guns at once rather than slewing at 30 degrees a second: on the orbit the target moves through the arcs far slower than that |
| Hold-off | While a known hostile SAM covers the target, it circles the target outside that SAM's reach (the SAM's distance from the target plus its reach plus 2 nm) and comes in once no SAM covers it |
| Target | The ordered target, else the selector's; when it dies, the next; with none, or with no gun rounds left, home |

Measured in the driver (`ai-strike-ac130`, the moving T-90 of `~QUCOL`, 240 s
from 3 nm at 6,000 ft): on the orbit 30 s after the start, at about 191 kt,
5,965 ft over the target, 8,800 to 10,600 ft from it horizontally (the target
moves), 21 to 24 degrees of bank; the tank (200 hit points) killed at 123 to
165 s at skills 0, 2 and 3. The 25 mm does little to a tank (3 damage a round);
the 105 mm's 150 does most of the work.


## No laze support

**Opinionated (John, 2026-10-11 and 2026-10-12; the numbers are the agent's).**
A laser bomb falls on the bomb equation when it is let go with no spot to home
on ([air-to-ground](air-to-ground.md#the-laser)), so it can
be dropped like a dumb bomb. An AI that carries laser stores and nothing else
it can drop (no other bomb, rocket, seeker or gun), has no designator and no
designator in its wing, and finds no same-side spot on its target by the time
it has closed to 1.5 times the store's fire range (the spot wait above), no
longer gives the store up. It decides, once, and says what it decided:

| Its laser store | It does | It says (radio call and text) | Replay `ai.strike` reason |
| --- | --- | --- | --- |
| A laser bomb (a glide bomb: GBU-10 and its kin) | Drops it by hand as an unguided bomb on the target it would have lased for: the pass the bomb table gives, **CCIP or LVL on the ballistic solution**, the **unguided skill circle** around the aim, the **1.5 degree scatter** every dumb bomb takes and the **lead** on a moving target. The sight is the bomb sight (no laser, no guided reach test), the bomb is let go with no spot and waits for one | "No laze support, dropping manual" | `no_laze_manual` |
| A laser missile (AS-14, AS-30, AT-12) or any case the bomb equation cannot serve | Goes home: the strike ends, as for an aircraft with nothing left to drop | "No laze support, RTB" | `no_laze_rtb` |

- **A spot ends it.** If a same-side spot appears on a target (a player lases,
  another AI lases, a designator joins its wing), the next pass is guided again
  and the decision is over. A spot that appears during the fall still guides
  the falling bomb under the existing rule (a laser weapon let go with no spot
  waits and locks once on a spot inside its nose cone, never again).
- **A mixed load drops the bombs first.** With a laser bomb and a laser
  missile it drops the bombs by hand; when they are gone only the missile is
  left, and it goes home with the second call.
- **Said once, to the flight.** The call is text only (no retail recording
  says it), sent to the aircraft's flight like a launch warning, and is
  journalled with its cause (`laser stores and no laze support`). Each
  decision is also a replay event, `ai.strike`, with the decision in words, the
  fixed reason key above, the aircraft, the target, the station and the store
  (see [replays](../REPLAYS.md#reasons-for-ai-decisions)); the text export, the
  summary (`AI strike decisions: no_laze_manual x1`) and Tacview's debug events
  show it, and the viewer's timeline marks it as an order.
- **Its limits.** A laser bomb's launch retard (90%) is the glide bomb's, not a
  drag chute's, so the manual drop flies the dive, level or pop-up pass of a
  slick bomb, never the drag-bomb laydown. The Ace's 10 m circle is rarely met
  by the F-14's GBU-10 dive in the driver (two passes, the cue 55 to 85 ft off
  the aim); the other skills release on the first pass.

Driver (`ai-strike-no-laze`, an F-14 over the Ukraine column, 12,000 ft at
450 kt, 2 GBU-10 and nobody lasing, a dive onto the T-90 `QUCOL` leads): the
NOLAZE line comes at the choice, 20 s in, the bomb leaves guiding `Waiting`
with no spot owner, and the tank dies. The AS-14 run says "No laze support,
RTB" at 10 s and flies no pass.

## Lasing

Retail has no buddy lasing and its AI lasing is implicit
([lasers](../formats/missiles.md)). The buddy rules come from
[air-to-ground](air-to-ground.md#buddy-lasing) (opinionated, John,
2026-10-10); the AI follows them (opinionated, John, 2026-10-11). Built (slice
ST-L, 2026-10-11) except where a line says otherwise.

- **AI lases its own target.** An AI with a designator (built in, or a Pave
  pod) turns its laser on by hand for the pass of a laser store, with its sight
  tracking the target, so the spot is up when the bomb leaves. It is the
  player's laser, with the same gimbal (60 degrees search and 45 degrees track
  built in; hemisphere for a pod) and the same reach (10 nm).
- **It holds the spot through the fall.** A laser bomb or missile released on
  its own spot sends the aircraft from the pass into **the hold** instead of
  the exit: an offset turn about the target, the spot kept on it, until the
  weapon has landed (or the target is dead, or two minutes have passed), then
  the exit. The turn is an orbit of radius max(3 nm, 1.2 turn radii), kept
  inside 80% of the laser's reach, above the release floor, turning toward the
  side the target lies on at the release. For a **pod** the gimbal is the
  hemisphere under the wing plane, so the target must stay below the wings:
  banked toward the target by `phi`, a target `delta` below the horizon at
  azimuth `theta` from the nose is under the wings while `tan(phi) <= tan(delta) /
  sin(theta)`. The hold limits its bank to that, less 5 degrees, and flies the
  speed at which the orbit needs no more bank than the target's depression
  gives (`v^2 = g r tan(delta - 5 degrees)`, at most corner speed). A
  masked-by-gimbal laser levels the wings. For a **built-in cone** the hold
  keeps the nose on the target and ends inside 2,000 ft of it (the target
  leaves the cone), as an own-bomb hold; the bomb keeps following the spot's
  last point, as a masked laser does. Fitted (agent); the radius is the
  spec's.
- **Its spot is an ordinary spot.** Players' laser weapons can home on it, and
  the target page shows BUDDY with the AI's callsign: the wing and member the
  messages use ("Friendly 2-1"; a player's callsign in a networked game).
- **AI drops on a buddy spot.** An AI laser-bomb carrier with no designator
  chooses a laser store only when a same-side spot is on its target: a player
  lasing it, another AI's, or (below) a designator in its wing. With only laser
  stores it looks for such a spot while it closes on the target, and gives up
  at 1.5 times the store's fire range, and then [says "No laze
  support"](#no-laze-support) and drops a laser bomb by hand or goes home. With a
  non-laser store as well it takes that instead. It releases when the sight's
  range cue says so, on the nearest same-side spot, as a player does.
- **"Lase my target"** is a new wingman order on Alt+G (listed in
  [controls](../CONTROLS.md)). A wingman with a designator flies the orbit
  above the release floor and lases the target you designated, until it dies,
  the order changes or the wingman is threatened (threat Missiles): a threat
  that makes it defend ends the duty and the order, and the wingman rejoins (a
  Strike-role wingman goes back to its strike). Helicopters and the gunship do
  not lase (their families fly no hold, and of them only the V-22 carries a
  laser; the AC-130's sight is a FLIR) and answer "No designator" (agent
  decision at the integration; why a helicopter cannot, in
  [Helicopters and lasing](#helicopters-and-lasing)). Opinionated (John,
  2026-10-11); orbit numbers
  fitted. The order calls `AiWings::order_lase(id, target,
  LaseUntil::TargetDies)`; the call also takes `LaseUntil::Seconds(n)` and
  `Impact` (until every weapon guided on its spot has landed, after at least
  one was; two minutes if none ever is), beside `cancel_lase`, `can_lase` and
  `lasing_for`. A duty gives an aircraft with no ground picture the target as
  an order, cleared with the duty. A pod duty climbs until the orbit sees the
  target at least 20 degrees below (capped at 90% of the ceiling) and flies
  85% of the speed whose bank just fits the pod's cap, so the circle closes
  rather than drifting outward; beyond the laser's reach (a duty given far
  away) the turn toward the orbit is not held to the pod's bank cap. Fitted
  (agent, ST-INT): at 5,000 ft over the factory an F-16C's duty orbit at the
  speed that just fits drifted from 18,500 to 28,700 ft in 90 s; with these it
  holds 19,600 to 21,900 ft lasing throughout. A take and give-back of a lasing
  wingman keeps the order and starts the duty again.
- **A designator lases for its wing** (fitted). In a Strike wing, a designator
  aircraft with no ground store to use lets itself be the wing's light: when a
  wing mate with laser rounds and no designator has chosen its target, the
  designator flies the hold on that target until the carriers have no more
  need of a spot and no weapon is guiding on its own. Until a carrier has chosen
  it waits at the choice rather than going home. A designator with stores of
  its own strikes with them (its spot serves the carriers if the timing fits).
- **Order changes.** If the lasing wingman leaves, a laser weapon guiding on its
  spot goes blind, as for a player who stops lasing. The AI turns the laser on
  by hand and off again itself; in a cockpit a human left it turns off only
  what it turned on, and leaves a human's own setting alone (off stays off).
  In any AI-flown cockpit (one a human left, an AI striker's own) with a laser
  weapon selected and armed, the laser's automatic rule is on as a player's is,
  so the spot is up before the release and not only after it (the player's rule
  is unchanged).

## Orders from the flight lead

Actions are given by the flight lead (John, 2026-10-11): the player for the
player's wingmen, an AI lead for an AI wing. A Strike wing's AI lead gives the
same orders to its wingmen by the target rules above (nearest briefed target,
two to an object, designator carriers lase).

| Key | Order | Label |
| --- | --- | --- |
| Alt+E | Engage my target. An aircraft designation as before; else a ground designation, else the ground object nearest the sight's pin (within 1,000 ft, fitted). The wingman attacks it with its best surface store, answers "Engaging", and the lead's call is "Two, attack tank, bearing 270, 15 miles" | opinionated (John, 2026-10-11) on retail keys |
| Alt+R | Engage from formation, the same with the ground target; also sets at least medium formation | opinionated (John, 2026-10-11) |
| Alt+F | Engage the IR/laser target. Retail: the contact you picked with `/` and `\` while IR/Laser advanced targeting is on, air or ground; with no hostile contact the wingmen attack whatever they find. T.O.R.E matches this (decision 7). Taking the target from your sight track, pin or laser spot, as well as the picked contact, is an addition | retail (meaning), opinionated (John, 2026-10-11) on the key, opinionated (agent) for the sight, pin and spot sources |
| Alt+G | **Lase my target.** New; see [Lasing](#lasing). A wingman with a designator holds the lead's ground target as its lase order and flies it as slice ST-L's lase duty until the target dies, another order or a threat (wired at the integration, ST-INT). Taken: "Lasing". No designator aboard: "No designator". No ground target designated or in the sight: refused at the lead with "No target" | opinionated (John, 2026-10-11); key and lines opinionated (agent) |
| Alt+W | Engage every target of my target's class, as retail's key does ("Attack SAMs", "Attack tanks"). The class is the designated ground object's (SAM, AAA, ship, tank, vehicle, structure), taken from the designation, else the sight pin; the targets are every hostile standing object of that class within 15 nm of it, the nearest 32, and each wingman takes the nearest with two to an object. Attack SAMs gives a HARM carrier its SEAD order (the radars first). The lead's call is "Attack SAMs". A designated aircraft, or no designation, is "Attack bandits", attack on contact (what the key did until 2026-10-11) | retail (key and meaning), opinionated (John, 2026-10-11) for the ground classes; scan and cap fitted (agent) |
| (no key) | Attack on contact keeps no key of its own: it is Alt+W with no ground target designated and Alt+F with nothing in the sight, both retail's meanings | opinionated (agent): recommended by this slice, John may want it back on a key |
| Others | Unchanged. A wingman with no usable surface store (or only laser stores with no spot assured: no designator of its own or in its wing, and no same-side spot on the ordered object, so a laser-only wingman takes Alt+E/R while its lead lases the target; slice ST-L's rule, integration) refuses with the reason shown ("no usable surface store") and says "Winchester" (text only, no recording). Every bombing class takes ground orders since slice ST-F: a helicopter's AT-2 and the gunship's linked guns count as usable stores | spec-derived, line opinionated (agent) |

Explicit ground attack orders check each wingman's remaining weapons against
the ordered objects. Friendly and neutral objects are excluded for every ground
class. With no hostile ground anchor from the designation or sight pin, an
explicitly selected invalid object is refused rather than converted to an air
attack order. An anti-radiation missile alone is not a usable weapon against a truck;
the order requires a radar emission for that weapon. An unsupported order clears
an earlier ground assignment and uses the existing text-only "Winchester" reply.
A class assignment with no remaining usable target ends instead of waiting for
another attacker indefinitely. Waiting is for targets occupied by two other
wingmen, not for an incompatible or empty inventory.

For a CAP-role wingman explicitly ordered onto the ground, a suitable seeker
weapon takes priority over unguided bombs. With only slick bombs, a straight-run
choice becomes a level pass at the existing release floor. The skill circle,
release gates, bomb prediction and bomb motion are unchanged. Strike-role wings,
forced development passes and human takeovers retain their own tactics. These
are fitted agent decisions for John's A-7 wingman report of 2026-10-15: the old
straight bombing run repeatedly missed the Ace release window while carrying
unused Mavericks. They are not a claim about retail weapon preference.
Validation is in the [wingman order baseline](../baselines/ai-wing-attack-orders.md).

A wingman that took a ground order keeps it until its object (or every object of the class) is gone, then ends it and rejoins the formation; a Strike-role wing goes home instead. A later order that is not a setting (formation, spacing, stacking and wing control keep it) replaces it, and Disengage ends it. Every order is a rebindable action in the controls screen (keyboard, joystick and gamepad); the new ones are `key:Alt-f`, `key:Alt-w` (its action is unchanged, its meaning is retail's) and `key:Alt-g`.

Alt+F: the retail manual calls Alt+F "attack on contact" and the executable's
key table calls it "engage the IR/laser target" ([keyboard](keyboard.md)).
Research (ST-R) settled it: both are true. Alt+F sends the IR/laser contact you
picked, and when there is no hostile contact it sends the free order, which is
attack on contact. T.O.R.E follows it. A ground target is accepted by retail's
receiver (Alt+E, Alt+R and Alt+F alike), so ordering wingmen onto the ground
needs no new order, only the target source above. Retail Alt+W is the class
order, and T.O.R.E has it back there (item 11 below).

## Takeover and handback

When a human gives a plane back (drop, leave, away, kick), the AI takes the
strike cockpit as its own, and when the human takes it back, they find what the
AI did. All opinionated (John, 2026-10-11, decisions 10 to 12) unless marked.

- **It continues only if it thinks it is safe** (the [safe](#egress-re-attack-and-going-home)
  test). If not, it defends and egresses, then resumes at ingress when safe. The
  kept target, store, mode and laser are held meanwhile.
- **Target.** The kept ground designation, else the sight pin. A kept air
  target is as today.
- **Store.** The kept station if it is a usable surface store, else the AI's
  choice. Armed state kept.
- **Pass.** Kept LVL flies a level run; kept CCIP the [table's pass](#pass-choice).
  The AI never changes the mode.
- **Laser.** The hand setting stands: hand off stays off, the automatic rule
  runs. With a laser weapon in flight the AI holds the target inside the gimbal
  until impact. A radar AGM in flight keeps its support.
- **Pages.** The AI flies with its own pages and its radar on (the existing
  handback rule).
- **On return.** The cockpit as the AI left it: the designation follows the AI's
  current target (a dead target is replaced by the next), rounds are what is
  left, and the AI never changed the delivery mode or the laser hand setting.
- **First take of an AI striker.** The human gets the AI's target designated, its
  selected store, delivery mode and laser state.

Built in slice ST-K (`tore_sim::ai::strike::Takeover`, the bridge
`tore_world::ai_wings::takeover`, the handoff in `tore_world::world::handoff`;
[architecture](../ARCHITECTURE.md#a-ground-attack-the-ai-takes-over)). How the
rules above are met, all agent decisions (2026-10-11) unless marked:

| Rule | Value |
| --- | --- |
| When it starts | At the give-back, when the cockpit the human left holds a ground target, the aircraft carries a surface store with rounds (not the AT-2), and it is a fighter, attack jet or heavy (a helicopter's or the gunship's attack is not continued: their families do not fly the takeover rules yet; agent decision at the integration) |
| Target | The designated object when it is a standing ground object of another side; else, with the sight pinned, the standing hostile ground object nearest the pin within 1,000 ft (fitted). The AI gets an order onto it and the Strike role, so a dead target is followed by the mission's next briefed one ([What the AI knows](#what-the-ai-knows)) |
| Store | The kept station while it has rounds (a laser store only with the aircraft's own designator, decision 9), then the AI's own choice |
| Pass | Kept LVL: a level run with a bomb, a laser bomb or a JDAM. Kept CCIP, rockets and seekers: the [table](#pass-choice) |
| Safe | Checked every step from the give-back until something leaves on the pass, and at every choice. Not safe: it turns straight away from the target and stands off on a left circle about it, outside the reach of every known missile site covering the target plus 1 nm, never inside the exit distance, at corner speed holding its height, the heading blending from the tangent toward the centre by how far out it is (45 to 135 degrees off the bearing, retail's circle rule). Once safe it turns back and chooses again. Where an ordinary striker goes home after an unsafe defence, a takeover stands off instead |
| Guiding | While one of its laser weapons is in flight the exit holds a level line on its release heading at corner speed (no jink, no climb), so the target stays below the wings, inside a pod's gimbal, until impact; no second laser weapon leaves while one guides |
| Mode and laser | The bridge never sets a kept cockpit's bomb sight mode or laser hand setting. A kept sight that is not pinned tracks the AI's target, so the laser lands on it; a pin stays where the human put it. A laser left on automatic comes on at the release (the kept cockpit's automatic rule counts weapons in flight only, slice FX-J). Where the tactics want a spot (a laser pass, the hold, a lase duty) the want goes to combat on the AI side, counted beside the automatic rule and never written into the kept cockpit, so a hand off stays off and the human taking the plane back finds the setting as left (John's decision 11, integration) |
| Done | No target or store left, and neither fuel, damage nor the mission sends it home: the takeover ends and the aircraft takes up its ordinary role again (CAP, no order) instead of going home |
| On return | The kept designation follows the target the AI attacked last while it stands (the sensors take it as held by the sight's track and kept by the ground rules); everything else as left, rounds as the AI left them |
| First take | The striker's own cockpit becomes the human's: its store, armed, seeker and bomb sight modes, sight and laser, and its target designated on the A-G page (the page only with a working radar) |
| Role and orders | An aircraft's Strike role and ground orders (a target, a class order, a lase order) are kept while a human flies it and come back at the give-back, so a Strike wing's plane a human borrowed strikes again (the human's own ground target, when it left one, comes first) |

Known limit (an effect of the level run's steering, not a rule): from a line
that is not already on the aim, the level run's cue may not come inside its
release gate (5% of the skill circle) on the first pass, and the release comes
on the re-attack. Seen online in `net-ai-strike-handback`; the driver and world
tests, which hand back on the line, release on the first pass.

## Online and replays

AI strike runs on the host like all AI. Strike state and the strike cockpit go
in the checkpoints so that standby, migration and resume carry a pass in
progress, a laser spot and a guiding bomb. Clients see AI spots as buddy spots
in the readout. New order codes and the Quick Mission role in the lobby are a
protocol change, made by the multiplayer slice. Replays keep format 3 and record
AI lasing, designations and releases as events, which also records the laser of
a given-back plane that is not recorded today; the viewer draws AI spots by
side and says "guided on Blue 2-1's laser". Opinionated (John, 2026-10-11,
decisions 17); wire and event details are agent.

Single-player output stays as it is unless a mission uses the Strike role, a
strike order or a takeover of a striking plane.

## Numbers

| Figure | Value | Label |
| --- | --- | --- |
| Release circle radius (Ace, Experienced, Average, Novice) | 10 m (33 ft), 35 m (115 ft), 60 m (197 ft), 85 m (279 ft) | opinionated (John, 2026-10-11; replaces 100, 175, 250 and 325 m) |
| Aim offset draw | 90% inside the circle, uniform by area; 10% in the ring R to 2R | 90/10 opinionated (John, 2026-10-11); ring extent opinionated (agent) |
| Draw seed | mission seed, aircraft id, pass number | opinionated (agent) |
| Guided weapons | no offset: the JDAM stores the target's point, the laser spot sits on the target, seekers lock on it | opinionated (John, 2026-10-11) |
| Release on the aim point within | 10% of `R`, at least 10 ft | fitted (agent, 2026-10-11, with the tighter circles) |
| Scatter | up to 1.5 degrees in heading and pitch (273 units), as the player; retail's is 3 degrees (546 units) | opinionated (John, 2026-10-11) |
| Threat levels | Clear, Air (fighter within 30 nm), Guns, Missiles | opinionated (agent) |
| Energy | Good at or above corner speed | opinionated (agent) |
| Dive gate | altitude and distance both at least max(10,000 ft, 2 turn radii) | retail |
| Pass choice point | 10 nm from the target | fitted |
| Release floor | 3,000 ft (Clear, Air), 5,000 ft (Guns, Missiles) | retail manual advice, opinionated (agent) |
| Heavy minimum release altitude | max(5,000 ft AGL, mission airborne height), +0 / +5,000 / +10,000 ft by threat, at most 90% of ceiling | opinionated (John, 2026-10-11); raises fitted |
| Heavy exit | toward 50,000 ft | retail |
| Exit | jink inside 10,000 ft (4 legs of 3 s, 10 to 14 degrees up, 10 degree weave), then climb 10 degrees to max(30,000 ft, 2 turn radii) | retail |
| Guided release | inside 10,000 ft or half the weapon's maximum range | retail |
| Striker defends against | an aircraft that fired, locked, or is inside 5 nm facing it | fitted |
| Safe | no warning in 10 s, no SAM covering the target, no fighter inside 15 nm | fitted |
| Bombing class | helicopter by lift, gunship by gunsight, Heavy at 150,000 lb or G limit 3 or less, Attack at 700 kt or less, else Fighter | opinionated (John, 2026-10-11) |
| AC-130 orbit | 10,400 ft slant, 35 degrees, 5,965 ft high, 8,520 ft radius, bank at most the aircraft's `maxBank` (radius grows instead, planned at `maxBank` less 5, up to a 90% slant, then the speed comes down) | fitted; bank cap opinionated (agent) |
| AC-130 bursts | every 2 s on the orbit; the 25 mm for 1 s of it, the 40 and 105 mm at their rates; each burst opens on a point drawn in the skill circle and walks onto the target over 0.1 s (Ace) to 0.4 s (Novice) | fitted; circle opinionated (John), the walk-in opinionated (John, agent for the times) |
| Helicopter stand-off | masked at 200 ft AGL to 60% of the zone-1 range, unmask 500 ft for up to 10 s | fitted |
| Helicopter rocket gate | 25% of `R`, at least 40 ft | fitted |
| Helicopter break | the threat's bearing plus or minus 90 degrees (60 and 120 for cover), flight path within 10 degrees of level, 200 ft over the highest ground in 6 s, the strike speed (80% of the maximum) | retail (90), opinionated (John, 2026-10-11 and 2026-10-13), fitted |
| Helicopter start | 1,500 ft over the ground in an AI wing; fuel schedule of its own (slice H3); no airfield sequence yet | opinionated (agent) |
| Helicopter threat ring | the threat's reach plus 2,000 ft; a missile's reach its launch gate's at a helicopter closing at 160 kt, at 0, 1,000 and 2,500 ft above it, in 250 ft altitude bands, the wind either way, never less than its zone | rule opinionated (John, 2026-10-12 and 2026-10-29), margin and bound fitted |
| Helicopter hold-off | up to 3 minutes for SEAD, circling 3,000 ft at 200 ft over the ground outside every ring; then another target outside the rings, else home | opinionated (John, 2026-10-12), numbers fitted |
| Fixed-wing stand-off release | under a known ring covering the target, the usual release when it and its turn are clear, else the nearest reliable range on a 500 ft grid past the usual release, out to the zone, whose release point and turn away (two turn radii) lie outside every ring; exit away to the plan plus the turn plus 6,000 ft; a plan given up 2,000 ft inside it; a round taken to fly its time plus 5 s | rule opinionated (John, 2026-10-29); numbers fitted |
| Helicopter stand-off points | 60% of the zone or 95% of the fire range, bearings in 15 degree steps, the advance clear (the store's flight time at the strike speed plus 10 kt, plus 1,000 ft, at least 2,500 ft), nose within 15 degrees to fire; with neither clear, the 500 ft grid out to the store's reliable reach, nearest first (the AT-2: 14,500 ft) | fitted; the advance from the flight time and the search to the reach opinionated (John, 2026-10-29) |
| Helicopter ambush ring | 3 nm round a point 1 nm toward the threat, only for a site it did not know (none within 20 degrees of the threat's bearing and in reach); forgotten after 60 s quiet and outside it | fitted; unknown shooter only opinionated (John, 2026-10-29) |
| AC-130 retail orbit | 4,000 ft radius, 2,000 ft high, 4,472 ft slant, bank 20 to 30 (`maxBank` 30) | retail |
| Lase orbit | radius max(3 nm, 1.2 turn radii), at most 80% of the laser's reach | fitted |
| Lase bank limit | the target's depression below the horizon less 5 degrees, divided by the sine of its azimuth (pod hemisphere) | fitted (agent) |
| Lase hold ends | the weapon landed (not before 2 s), the target dead, or 2 minutes | fitted (agent) |
| Glide descent | 400 ft/s toward the release floor while the glide bomb cannot reach | fitted (agent) |
| Spot wait | a laser carrier with no spot closes on the target to 1.5 fire ranges, then says "No laze support" and drops a laser bomb by hand or goes home | fitted (agent), the manual drop and the call opinionated (John, 2026-10-12) |
| Gun walk-in | 0.1 s Ace, 0.2 s experienced, 0.3 s average, 0.4 s Novice; start points short of the target | opinionated (John, agent for the times) |
| Gun fine tracking | a burst opens and its rounds are laid on the walked aim while the cue is within 1 degree (at least 25 ft) of the target | fitted (agent) |
| Gun run pull-out clearance | 200 ft | fitted (agent) |
| Ground picture | rebuilt every 6 s, contacts followed every 0.25 s | retail |
| Hidden shoulder-fired team | spotted by the eye only within 2,000 / 3,000 / 3,500 / 4,000 ft (Novice to Ace) times the weather's visual effect; never on the A-G radar or FLIR list; known from its launch at the aircraft, or at a friendly in its air picture with the team within 19,968 ft | opinionated (John, 2026-10-29); distances fitted (agent) |
| Ambush by an unmasked team | a team known only by its own launch in the last 30 s is not taken as the shooter | fitted (agent) |
| SEAD briefing | hostile armed units and radars within 5 nm of the objective point, shoulder-fired teams aside | fitted; teams aside opinionated (John, 2026-10-29) |
| Attackers per object | two | spec-derived |

## Unknowns

| Unknown | Fallback | Next step |
| --- | --- | --- |
| How retail's AC-130 rounds hit from its orbit (aim 20 ft above the target, no drop; hit test `_PROJHitChance`) | T.O.R.E aims with the player's gun ballistics instead (ST-F): its rounds land on their aim | Only if John wants retail's aim back |
| A helicopter takeoff, hover and landing | A helicopter starts in the air, never lands, and a ground start leaves the player's helicopter wing to the player | A hover controller for the AI adapter |
| How retail's Quick Mission strike wings reach the target area (placement) | Strike wings fly to the objective (Who strikes) | Read the wing placement code if John wants retail parity |
| The wing message sent when an order deadline passes (20 s) | None | Low priority |
| Retail's choice of jink side and heading | Seeded channel or a fixed side | None |

Closed by ST-H, no longer unknown: a helicopter's defence against SAMs and guns
(retail breaks plus or minus 90 degrees, B20). Closed by H4: a stand-off attack
against SAMs that out-range the weapon (John's rule: the helicopter holds off
outside the ring, waits for SEAD, takes another target or goes home).

Closed by ST-R, no longer unknown: the steering frame, dive rollout, jink path,
AC-130 circle and mount arcs, how retail gives the AI a ground target, Alt+F,
Alt+E, Alt+R and Alt+W receiver behaviour, HARM and missile release gates, skill
(retail strikes ignore it), AI guided bombs with no designator (they glide at
-20 degrees below 293 ft/s) and retail's Quick Mission strike wings.
| Whether heavy burst spacing from the record gives a sensible stick on the first imported heavy | The record's spacing | Tested on the B-2 (B2-9, 2026-11-15): a quarter second a Mk 82, a stick of eight about 900 ft long at 300 kt, impacts 100 to 700 ft from the aim; there was no stick code, now there is. Whether eight is the right count, and centring, are John's |

## Confirm with John

These are agent choices that carry a decision of John's. Each has a default
and is open to change.

1. **The ring, R to 2R.** John said 90% of passes inside the circle and 10%
   outside. The spec puts the 10% in the ring from `R` to `2R`, uniform by
   area, with the same seeded draw (mission seed, aircraft id, pass number).
   Alternatives: a wider ring (3R), a miss only along the track, or no ring and
   a simple 10% chance of no release on that pass.
2. **Skill source.** The aircraft's own experience level, the same four levels
   as air combat. Alternative: the wing's or the mission's skill setting.
3. **Threat and energy levels, the release floor, and the order in the
   pass table**, especially "Missiles gives a pop-up" and "Guns gives a dive
   from above".
4. **Heavy minimum altitude.** "Mission airborne height" read as the Quick
   Mission altitude setting, as AGL, plus the threat raise of +5,000 and +10,000
   ft.
5. **AC-130 under a SAM** holds off instead of attacking, and the 35 degree,
   80%-of-reach orbit (with the bank held to `maxBank`, the radius growing
   instead).
6. **Alt+F** matches retail (the IR/laser contact, else attack on contact);
   the sight, pin and spot as extra sources are the departure. Answered (John,
   2026-10-11): yes.
7. **Safe** for takeover: no warning in 10 s, no covering SAM, no fighter
   inside 15 nm.
8. **Lase my target** orbit and key. The key is Alt+G (agent choice, next to
   Alt+F); the orbit is slice ST-L's.
9. **Default role for bomber-class wings.** Answered (John, 2026-10-11):
   a bomber-class wing defaults to Strike when a ground target is set, as
   retail does; everything else is CAP. Built that way.
10. **Pop-up speed quirk.** Retail's pop-up pull requests minimum speed by an
    operand-order mistake. The spec recommends not copying it (tactics follow
    threat and speed). Say if the retail bleed is wanted.
11. **Alt+W.** Answered (John, 2026-10-11): retail's class order is back
    ("Attack SAMs" gives wingmen a SEAD order). Attack on contact is dropped as
    a key: it is Alt+W with no ground target and Alt+F with nothing in the
    sight. Say if it should have a key of its own.

12. **Lasing details (ST-L).** A pod's hold limits its bank and slows the
    orbit so the target stays under the wings, a cone cannot hold a target it
    flies over, a designator with nothing to drop lases for its wing's laser
    carriers, and a carrier with only a laser bomb waits for a buddy's spot
    while it closes (to 1.5 fire ranges) and then goes home. Say if a carrier
    should drop on no spot at all, or hold off at a distance and wait.

13. **Helicopters (ST-H).** Agent choices carrying John's decisions of
    2026-10-11. The break beams the threat rather than turning toward it (retail
    turns toward its target when ahead); the AH-64 and Mi-24 are offered to the AI;
    AI helicopters start 1,500 ft over the ground and never land, and the AI
    cannot take one off the ground, so a player's helicopter wing needs an
    airborne start. Answered since: John (2026-10-12) offered the CH-47 as an AI
    wing choice only (unarmed, never strikes), and slice H3 gave helicopters a
    fuel schedule. Open: whether a helicopter should fly home to a pad in a
    hover (slice H2 builds the landing).

14. **Rudder on attack runs (2026-12-21).** Answered (John, 2026-12-21):
    the `ai-strike-heavy-level` stick allowance's re-baseline for the flat
    rudder turns is approved; the flat turns' 1.2 times stall gate stays; and
    the other attack runs get the rudder too, "yes lightly, and within
    reason" (the light rudder update in
    [How the AI flies a pass](#how-the-ai-flies-a-pass)). Open: a bomb's dive
    and pop-up keep the pedal centred, since at half pedal they missed farther
    and at less they gained nothing measurable. Say if they should use it
    anyway.

15. **Wind knowledge (opinionated, T.O.R.E, John, 2026-12-22).** Should
    older aircraft estimate wind less accurately? All currently use the
    [same wind information](#skill-and-release-precision). Answered (John,
    2026-12-22): older aircraft's bombing computers know the wind too, for
    now; every release computer uses the true wind at the aircraft.

## Source notes

- Retail evidence: the AI scripts and records summarised in [AI
  behaviour](ai.md) and the [AI formats](../formats/ai.md) (B14, B20, B41, B42,
  B45, B47, B48), the weapon notes in [weapons](../formats/weapons.md), the
  retail manual text (pp. 120, 159, 160, 169, 170) and the aircraft table
  ([aircraft table](../formats/fa-aircraft.csv)). Build identity FA.EXE 1.02F.
- John's request and answers (2026-10-11) are in the AI strike planning notes
  outside the repository; the design behind every opinionated row is summarised
  here, not restated elsewhere.
- Related specs: [AI behaviour](ai.md), [air-to-ground](air-to-ground.md),
  [surface defenses](surface-defenses.md), [AI experience](ai-experience.md),
  [AI guns](ai-gun-employment.md), [AC-130 guns](ac130-linked-guns.md),
  [keyboard](keyboard.md).
- Built in H3: `ai/route.rs` (`rotorcraft_cruise_speed`, `rotorcraft_fuel_state`,
  `rotorcraft_home_in_range`), `ai/mission.rs` (the time home and the full-tank range),
  `ai/controller.rs` (`OwnState::rotorcraft`), `ai_wings/ground_orders.rs` and
  `ai_wings/strike.rs` (`armed_for_ground`: no store, no Strike role),
  `AircraftId::ai_flyable`. Evidence: the `ai-fight-*-friendly-wings`,
  `ai-fight-*-enemy-wing`, `ai-fight-*-player-wing` and `ai-fight-heli-fuel-bingo-ah64`
  probes.
- Built in ST-H: `ai/helicopter_defense.rs` (the break, the masking search),
  `ai/mission.rs` (`update_defense`, the helicopter's fuel, landing and damage
  rules), `ai/family_helicopter.rs` (the run between the warning and the break),
  `ai/controller.rs` (`DefenseMotion::rotorcraft`), `tore-world/src/combat.rs`
  (the start height), `tore-formats` (`AircraftId::ai_flyable`) and the
  creator's wing rule. Evidence: the scenarios `ai-strike-heli`,
  `ai-strike-heli-defended` and `qmc-strike-heli`, and the lane-ai probes
  `ai-fight-heli-*` and `ai-rtb-heli-land-order`.
- Built in ST-L: `ai/strike_lase.rs` (the hold, the duty, the wing's lase),
  `ai_wings/strike.rs` (the cockpit's sight and laser, the order calls),
  `live/sighting.rs` (`release_ai_lasers`). Evidence: the scenarios
  `ai-strike-laser-self` and `ai-strike-laser-buddy`
  ([driver](../testing/lane-flight.md#ai-strike-driver)).
- Slices that build it: ST-R research, ST-D driver, ST-Y bombing class, ST-P
  ground picture, ST-C strike cockpit, ST-T tactics, ST-L lasing, ST-O orders
  and roles, ST-K takeover, ST-F helicopters and AC-130, ST-N multiplayer,
  ST-RA replay, ST-B baseline, ST-A acceptance. The evidence will be a baseline
  at `docs/baselines/ai-strike.md` when the round is accepted.

## Bay doors (BMB-AI, 2026-11-16)

Implementation, slice BMB-AI (agent decision on the coordinator's first pass of 2026-11-15). Until
now an AI aircraft let its bombs go out of a shut belly: the shared release reads no door state, so
an AI F-22, F-117, B-2 or B-52 released with its doors drawn shut, and its stores (which are not drawn
while the doors are shut) never showed. A player sees the same bay open before a release, hold,
and close; the AI now does the same.

| Rule | Label |
| --- | --- |
| A store that hangs in a weapon bay (`StationSpec::bay`: not internal, a bay rack location) leaves only with the doors at 0.95 or more (`combat::bays::DOORS_READY`, the human's `bay_ready`) | spec-derived (the player's rule, [stores on pylons](stores-on-pylons.md)) |
| A strike asks for the doors 1.5 s before its computed release point (`BAY_LEAD_S`, from the release estimate), while a due release waits for them, and through a stick | fitted (agent) |
| A bay missile in the weapon service (the F-22's AIM-120, AIM-9): the doors are asked for from 1.5 s (6 quarter seconds) before its tracking delay ends and while it fires; the service holds the shot a tick at a time (`Withheld`) until they are open | fitted (agent) |
| After a store leaves a bay the doors stay open 1 s (`DOORS_HOLD_TICKS`, 120 ticks) and close in the second after | spec-derived (the player's hold) |
| The doors are the aircraft's own `State::bay`, moved by the same switch a human's open-bay key sets, so the drawn doors, the snapshot's door device (every client) and a replay's recorded device follow with no new bytes | spec-derived |
| An aircraft with no bay never waits: its `OwnState::bay_doors` reads 1 | fitted (agent) |

Not changed: a pylon store is released as before (a pylon aircraft never asks for doors); the B-2
still empties one bay at a time. The open-bay radar term (`docs/radar.md`) reads `State::bay`, so it
follows the AI's doors wherever it is read (the RCS page); the combat rows other radars read still carry
no gear, flap or bay deployment, a decision John has not made, so a SAM site does not see an AI's open
bay yet.

Evidence: unit tests `a_bays_bomb_waits_for_the_doors_and_the_strike_asks_for_them` (strike) and
`a_missile_in_a_bay_waits_for_the_doors_and_the_controller_asks_for_them` (controller); every RELEASE line
of the AI strike driver now carries `bay=` and the run prints `BAY` lines when the doors open and shut
(`ai-strike-f117`, `ai-strike-b2-stick`, `ai-strike-b2-paveway`: each release at bay 0.95 or more, the
doors open before the first release and shut 1.5 to 6 s after the last); `net-a2g-stores-f117` and
`net-ai-strike-handback-f117` read the doors on a second client.

## Defensive store jettison

John requested AI defensive jettison on 2026-10-15. The shared
[jettison contract](jettison.md#replay-network-and-ai) defines tank shedding,
merge range, skill-dependent strike-load retention and inert recording behavior.
Since John's 2026-10-20 revision a fight drops only the tanks; the
air-to-ground load goes only when the pilot must save the aircraft (damaged or
short of fuel going home, or losing a close defensive fight).

## BMB-AI2: laydown over rising ground (2026-11-16)

**Fitted**, agent decision, asked for by John through the bomber program. Row for the laydown pass (a drag bomb, the
[laydown height](#numbers) row above):

| Rule | Value | Why |
| --- | --- | --- |
| The laydown's hold height is the highest ground on the last `LAYDOWN_LEAD_FT` (8,000 ft) of the line from the aircraft to the aim, read at 33 points, plus the fitted laydown height; never below the old height over the target | `strike::laydown_ground_ft`, `LAYDOWN_TERRAIN_SAMPLES` = 32 | The height was fitted over the target's own elevation, so a run in over higher ground flew nearer it than the fit allows. Flat ground, a lower run-in and a host with no terrain query keep the old height exactly. |

**The F111-9 diagnosis was not confirmed.** F111-9 (and the coordinator's note on it) read the loss of the AI F-111F
quick-wing pair at the Ukraine factory (`--a2g-run UKR QUFACT --pilot ai --aircraft f111 --quick-wing`) as a laydown
over a 730 ft rise. The ground there is flat: `--terrain-map` reads 0 ft for 12,000 ft round the target, the
striker's lowest height above the ground is 826 ft, and the sampled ground under the run-in is 0 ft. The 731 ft
in the `IMPACT` lines is the height the bombs burst at in the air, not ground. What the trace shows
(`.local/m3-aircraft/checks/BMB-AI2/`): the lead releases six retarded Mk 82 at 50.38 s at 826 ft, level, 404 kt;
the pack arms 2.8 s later (the fuze's arming time), when it has fallen only about 95 ft and is 190 ft behind the
lead; the Mk 82's proximity fuze (300 ft, plus the aircraft's 28 ft) fires on the **wingman**, 450 ft behind the lead
and 330 ft from the bombs; the blast destroys both aircraft (`HURT hp=0/125`, `LOST`). It is the shared laydown
sight rules, which clear the aircraft of the burst on the ground and not of an armed pack in the air, meeting a
two-ship trail. The single-ship pass at the same factory, and the quick wing at the column (`QUCOL`, released at
1,308 ft in a 5 degree dive, the pack 300 ft or more below the wingman at arming), are clean. **Open, for John:** a
release rule for a trailing wingman or a larger trail for a laydown pair; nothing is changed for it here, and the
F-111F quick-wing scenario at the factory is not added because it fails by design.

The F-111F also never gets down to the laydown height the rule asks for (534 ft over the factory, flown at 826 ft):
some floor on the AI's height holds it. Not traced.


## Update SAM-3 (2026-11-16): stealth against threat rings

John asked on 2026-11-16 for "AI stealth aircraft taking advantage of stealth". SAM-1 (2026-11-15) made a surface radar
detect an aircraft at the record's range times the square root of its signature over 100, and left one thing open: the
AI's threat rings were still full-size for every aircraft, so an AI B-2 or F-117 planned its attack round a ring its own
signature does not make. Every row below is an agent decision (fitted) unless marked. Nothing here is a retail value.

**What changed.** A radar-guided threat's ring is now sized for the aircraft that is planning. It is the smaller of the
site's engagement reach and the range its radar would detect that aircraft at, plus the same 2,000 ft margin as before.
Every place that sized a ring reads one function, so a ring can never drift from the radar model.

| Rule | Value | Label |
| --- | --- | --- |
| The detection range | The SAM-1 range law itself (`sensors::surface::planned_range_ft`, which calls `detection::effective_range_ft`, the function `Receiver::range_ft` reaches through `radar_ranges_ft`): the record's band (`zone0` maximum, its range against a signature-100 aircraft) times `sqrt(effective signature / 100)`, never above the band | spec-derived (SAM-1) |
| The signature | `SignatureProfile::worst_effective_radar`: the PT radar signature plus external stores (3 per store and 2 per 1,000 lb), times the **largest** aspect weight (the belly's 4), times the configuration factor. The planned configuration is clean: gear and flaps up, bays shut. Computed from the aircraft's own combat row every step (`sensors::surface::PlannedEcho::of`) | decision, agent |
| Why the worst aspect, not the planned leg's | A ring is a circle round a site, and the leg is only known for the release point. The worst aspect is the most any site can see of the aircraft from any direction at any bank, so the ring is never smaller than the real detection range. The cost is that it errs large: a signature-1 aircraft is planned against 0.2 of the band (the belly), where nose-on a site sees it at 0.1 and abeam at 0.141 | decision, agent; the leg-aware version is open (below) |
| The release point | A store that hangs in a bay is released with the doors open, so for that store the release point, the turn away after it and the cover of the target are judged by the open-bay signature (the bay term 1.5, so the range 1.2247 times larger). The doors open 1.5 s before the release, farther out along the same line, inside the 2,000 ft margin, so the doors open outside the open-bay ring. A pylon store is judged clean | decision, agent |
| The engagement envelope | The ring is `min(reach, detection)`, never larger. A radar gun that fires at 7,500 ft and sees at 60,000 keeps its 7,500 ft: stealth does not shorten a gun's reach, only what its radar sees | decision, agent |
| What does not shrink | An infrared SAM, a shoulder-fired team, a gun aimed by eye, a flak barrage and a unit with any such weapon among its radar ones (`DefenseFacts::missile_band_ft` and `gun_band_ft` are 0 unless every missile, or every gun, the unit fires is radar-directed). Stealth does nothing against what finds the aircraft by heat or by eye | decision, agent |
| A signature-100 aircraft | Exactly the rings it had. An aircraft whose worst-aspect signature is 100 or more (a PT signature of 25 or more, clean) is detected at the whole band, and a ring whose aircraft is seen at the whole band keeps its reach, even where the record's band is shorter than that reach. A zero or missing signature (a record the host has not described) is planned at full size, never as an invisible aircraft | proven by construction (`PlannedEcho::ring_reach_ft`), tested |
| Not modelled | Look-down clutter, the terrain line of sight and the record's altitude band (all only shrink a real detection, so leaving them out leaves the ring large), the radar horizon (the aircraft radars have none) and jamming. **Jamming is SAM-2's:** `PlannedEcho::jamming_factor` is the one function where a live jammer shrinks every ring's detection range (it returns 1 today) | decision, agent |

**Every place that sizes a ring.** All of them read the aircraft's own `GroundPicture::echo`, which the host sets from its
combat row before each mission step (`AiActor::set_radar_echo`, set where the strike inputs are set):

| Place | What it decides |
| --- | --- |
| `helicopter_threat::known_rings`, `rings_before_shot` | A helicopter's rings: its pop-up and stand-off attack, its hold-off, the known-shooter test of its break, and the rings it flies round. Only an aircraft with a radar signature below 25 changes, which no helicopter in the roster has: their rings are the old ones |
| `helicopter_threat::jet_rings_bay`, `strike_standoff::plan_release` | A fixed-wing striker's stand-off release (the "Stand-off reach" section above): whether a defence covers the target, whether its usual release and its turn away stand outside every ring, and how far out the plan goes. A bay store uses the open-bay ring |
| `ThreatPicture::level_for`, `GroundPicture::threat_level` | The perceived threat level (Clear, Guns, Missiles) at the target and release points. A radar site threatens a point only out to where it would see this aircraft, so the heavy's release floor and the pass choice follow it. This uses the clean signature: the store is chosen after the level |
| `Strike::safe` and `strike_takeover::begin_stand_off` | A takeover's safe test, and how far out it stands off |
| `family_gunship::hold_off_radius` | The AC-130's hold-off radius |
| `AiActor::defense_viewpoint` | Which site a helicopter takes its break from |
| `AiActor::home_detour` (`threat_route`) | A helicopter's way home round the rings: the mission's route planning |

Not changed: the helicopter's ambush ring (a fixed 3 nm, no site is known), retail's own threat geometry (20,000 ft, 30
miles, 100 degrees: those are retail's, not rings), the SEAD ranking by class, and the surface units' own rules.

**Numbers.** Ring radius with the 2,000 ft margin, by PT radar signature and site (a site's reach is its launch zone
maximum, its band is `zone0`):

| Site (reach / band, ft) | Signature 100 or 25 up | F-22A (10) | B-2, F-117 (1) | B-2, F-117 with a bay open |
| --- | ---: | ---: | ---: | ---: |
| SA-2 (95,000 / 150,000) | 97,000 | 96,868 | 32,000 | 38,742 |
| SA-6 (75,000 / 80,000) | 77,000 | 52,596 | 18,000 | 21,596 |
| SA-3 (54,000 / 100,000) | 56,000 | 56,000 | 22,000 | 26,495 |
| SA-15 (36,000 / 80,000) | 38,000 | 38,000 | 18,000 | 21,596 |
| 2S6 and SA-19 (24,000 / 60,000) | 26,000 | 26,000 | 14,000 | 16,697 |
| ZSU-23 (7,500 / 60,000) | 9,500 | 9,500 | 9,500 | 9,500 |

**Which aircraft change.** The PT radar signatures below 100 in the roster are the B-2 and F-117 (1), the F-22A (10), the
B-1B (40), the F-22N and the Rafale C (50) and the X-31 (80). With the worst aspect only the first three leave the
full-size ring (a clean signature under 25): the B-1B, F-22N, Rafale and X-31 read 160, 200, 200 and 320 at the worst
aspect, so their rings are exactly as before, even though SAM-1 shows an SA-6 the Rafale at 9.3 nm nose-on. The A-4E and
the Phantoms (120), the transports (200 to 300) and the helicopters (400) never shrink. Every other record reads 100.

**What it does in a run** (`--a2g-run UKR QUCOL --pilot ai`, one SA-6 left standing, an AGM-65G, 14 nm out, in
`ai-strike-stealth-sa6`; baseline log comparison in the SAM-3 checks):

- A B-52 and an F-15E (signature 100) see the SA-6's whole 77,000 ft ring: no release outside it exists inside the
  store's 30,000 ft zone, they plan nothing, and are shot down without a release, as before.
- An F-117 releases at the usual 29,562 ft out and flies right over the SA-6 (nearest 1,618 ft) without being hit, as
  before: SAM-1 hides it, and its fast high pass (551 kt, a wide turn away) finds no safe release inside the store's
  30,000 ft zone, so it flies as it did.
- A B-2 now plans a stand-off release, which it could not under the full ring: it releases at 28,289 ft, turns away
  instead of flying over the SA-6 (nearest 28,649 ft), and lives. Before, it released at the same range and flew over
  the SA-6 because it had no plan to turn away on.
- With the SA-6 8,000 ft short of the target (`ai-strike-stealth-b2-bay`) the B-2's usual release (28,289 ft out) is
  20,289 ft from the SA-6: outside the 18,000 ft ring its closed bay makes and inside the 21,596 ft ring its open doors
  make. It plans 32,000 ft out instead, opens the doors 28,167 ft from the SA-6, releases from 23,995 ft and lives
  (before it released from 28,289 ft and overflew the site).

**Determinism and versions.** No new random draw, no new tick order. Two fields join `DefenseFacts` and one
(`GroundPicture::echo`) joins the picture's checkpoint, so a checkpoint written before this change does not read:
`SIMULATION_VERSION` (12) and `PROTOCOL_VERSION` (84) are unreleased and cover it, and neither moved. The wire is
unchanged.

**Open, for John.**

- The aspect is the worst case, which errs on the safe side; following the planned leg (the aspect the site sees along
  it) would let a signature-1 aircraft pass nearer, and would let the B-1B, Rafale and X-31 shrink too.
  A broadside (2x) aspect would also shrink the B-1B (0.89 of the band) and leave the Rafale and the X-31 whole.
- No pass is changed beyond the ring sizes and the bay-open release point. The F-117's fast high pass finds no plan under
  an SA-6 and flies over it on SAM-1's stealth, which is fine against one site and a risk against two.

## Update SAM-2 (2026-11-16): self-protection jammers

John asked on 2026-11-16 for "a pass at jammers" (with AI work named in the same request). Every AI
aircraft, striker or fighter, now runs its jammer. The rule is agent-authored gameplay tuning, not a retail
value; the model and its numbers are in the
[radar guide](../radar.md#update-sam-2-2026-11-16-live-jammers-and-aircraft-configuration-on-the-radar-rows).

- **When.** An aircraft whose jammer works (installed, reviewed, with the radar-deception mode, undamaged,
  engine running, airborne) jams while a hostile radar weapon locks it, a radar-guided missile guides on it,
  or it is inside the clean detection ring of a hostile radar that is emitting, in its line of sight and
  within its warning receiver's 50 nmi. Otherwise off, because a jammer is a bearing strobe on every
  receiver within 50 nmi. Reviewed every quarter second on the host, after the AI's step and before the
  surface's.
- **What it means for a strike.** A B-52 running at defended targets jams from the moment it crosses a
  SAM's ring for its own signature (an SA-6's 13.2 nmi for the loaded B-52), and the sites see it only where
  its return beats the noise. A B-2 jams only inside its own small ring (2.5 nmi against an SA-2). The
  Tu-95's and Tu-26's records have no radar-deception mode and never jam, nor does the F-117, which carries
  no jammer.
- **Unchanged.** Pass choice, threat level, routing (SAM-3 sizes the rings for planning) and the defence
  phases; the AI's hit-time ECM deception roll; escort and stand-off jamming, home-on-jam and false targets
  stay out of scope.
- **Driver line.** `--a2g-run --pilot ai` prints `ai-strike: JAMMER t=.. state=on|off locked= guided=
  threat= rings=distance/ring,...` (nautical miles, nearest first) whenever the striker's jammer switches;
  `ai-strike-b52-jammer` checks the switch happens inside a ring and never off inside one.

## Update RADAR-MERGE (2026-11-17): jammed threat rings

The radar integration round wired SAM-2's live jammers into SAM-3's rings. An AI aircraft jams inside a hostile radar's
clean detection range (SAM-2's rule), so once inside its ring that radar sees it only at the range it burns through the
jammer. The ring a jamming aircraft plans with is now that jammed range (the smaller of it and the site's reach, plus the
2,000 ft margin). Agent decision, fitted; the law and its test are in the
[radar guide](../radar.md#update-radar-merge-2026-11-17-jammed-threat-rings).

| Rule | Value | Label |
| --- | --- | --- |
| Who plans jammed | An aircraft whose combat row carries a working radar jammer: installed, reviewed, undamaged, with the radar-deception mode and a strength above 0. Others keep SAM-3's clean rings | decision, agent |
| The jammed range | Where the live surface receiver's range against the aircraft, with its own jammer on, equals the distance: the same burn-through law (`sensors::surface::self_jammed_range_ft`), at the worst aspect, clean configuration (an open bay for a bay store's release point, as SAM-3) | spec-derived (SAM-2's law); decision, agent (planning with it) |
| Every ring site | Unchanged list (the SAM-3 table above): they all read `PlannedEcho::detection_ft`, which now gives the jammed range | decision, agent |

**Ring sizes, worst aspect, clean, before / after (feet):**

| Aircraft | SA-6 (75,000 / 80,000) | SA-2 (95,000 / 150,000) |
| --- | ---: | ---: |
| B-52 | 77,000 / 77,000 | 97,000 / 97,000 |
| F-15E | 77,000 / 77,000 | 97,000 / 97,000 |
| B-1B | 77,000 / 55,996 | 97,000 / 77,895 |
| B-2 | 18,000 / 10,537 | 32,000 / 14,000 |
| F-22A | 52,596 / 24,612 | 96,868 / 39,947 |
| F-22N | 77,000 / 52,563 | 97,000 / 86,853 |
| Rafale C | 77,000 / 62,369 | 97,000 / 86,853 |
| X-31 | 77,000 / 77,000 | 97,000 / 97,000 |

The B-52 and F-15E keep their rings: at the belly their echo beats the jammer's noise out to the SA-6's whole band, and the
SA-2 sees them jammed at 120,000 ft, beyond its 95,000 ft reach. The F-117 has no jammer. In the battery's seed-1 layout the
SA-6's launch reach is 67,500 ft, so a full ring there reads 69,500 ft and the B-1B's jammed one 55,996.

**What changes in flight.** The B-1B, B-2, F-22A, F-22N and Rafale plan nearer to radar SAM sites: a stand-off release, the
turn away, the threat level and a helicopter-style hold-off all use the smaller rings. The B-2 of `ai-strike-stealth-sa6`
plans with 10,537 ft and still releases its AGM-65G 28,289 ft out. `ai-strike-stealth-b2-bay` starts its B-2 with the ECM
failed (`--ecm-failed`), keeping SAM-3's clean open-bay test; `ai-strike-jammer-rings` shows the B-1B's ring held to
55,996 ft and the F-15E's whole.

Update (RADAR-MERGE, 2026-11-17) to the SAM-3 "Not modelled" row above ("Jamming is SAM-2's ... returns 1 today"): wired,
see this section. To "Which aircraft change": with a working jammer the B-1B, F-22N and Rafale now leave the full-size SA-6
ring too.

## Update SA6-ABORT (2026-12-19): defended targets

**T.O.R.E opinionated change requested by John on 2026-12-19** ("Same for the issues found against SA-6s. This should
be 0.2.3 let's go ahead and address it"), from the SAM-3 review: a B-52 or an F-15E with an AGM-65G against a target
an SA-6 stands 4,000 ft beyond planned no stand-off (the SA-6's ring for a signature-100 aircraft, 69,500 ft in the
battery layout, outreaches the store's 30,000 ft zone) and was shot down without a release. The rule below is John's
request; every detail is an agent decision (labelled).

**Retail.** Retail FA's AI reads no threat rings and plans no stand-off: its only threat geometry is the evade test
(20,000 ft, 30 miles, 100 degrees, [ST-R](../formats/ai.md#strike-maneuvers-steering-frame-and-orbit)), so a retail
striker flies its pass into an SA-6's reach. The manual's Wild Weasel mission (p. 169) is the only SAM tactic it names.
No retail evidence was found for an AI that breaks off a defended attack, so nothing here is retail. The nearest earlier
decision is John's helicopter rule of 2026-10-12: "a SAM whose ring covers every firing point blocks the attack"
([Helicopter threat awareness](#helicopter-threat-awareness)).

**What the B-52 and F-15E did before** (`ai-strike-stealth-sa6`, base f83f08a9): the B-52 has no list that shows the
SA-6 and never knew it (three `SHOT ... known=no`): it flew in, defended from 41 s, was hit twice, jettisoned its
twelve AGM-65G, turned for home and was shot down at 138 s at the ring's edge (69,431 ft from the site). The F-15E saw
the SA-6 on its A-G radar at 36 s, 53,098 ft from it and already inside the ring, made no plan, flew on, was shot at
40 and 55 s and was lost at 67 s, 25,201 ft from the site. Neither released.

**The candidates** (the coordinator's order), and why the last one:

| Candidate | Outcome |
| --- | --- |
| (a) Plan with the jammed ring, as the B-2 does | No help: both jam, but at the worst aspect their echo beats the jammer's noise out to the SA-6's whole band, so their jammed ring is the clean one ([RADAR-MERGE](#update-radar-merge-2026-11-17-jammed-threat-rings)) |
| (b) Take the SAM first (SEAD on the way in) | Neither carries a store that reaches the SA-6 from outside its ring; a HARM carrier already takes the radars first ([SEAD](#sead)) |
| (c) A low-level, terrain-masked ingress | The SA-6 sees nothing under 500 ft above it, but the planner has no low ingress for fixed-wing strikers, its rings ignore height, and heavies bomb from 5,000 ft up (John, 2026-10-11). A new pass type: a question for John, not this fix |
| (d) Abort cleanly rather than enter the ring | **Chosen.** It is the rule John set for helicopters, it needs no new pass, and it is what a player expects of a wingman who cannot reach the target safely |

**The rule.**

| Rule | Value | Label |
| --- | --- | --- |
| Defended target | A fixed-wing striker (fighter, attack, heavy) whose selected store is a stand-off store (a seeker missile, a JDAM, a laser store on another's spot), with a known land defence whose own reach covers the target, and no reliable range within the store's reach whose release point and turn away stand outside every ring ([stand-off reach](#stand-off-reach)) | opinionated (John, 2026-12-19) |
| What it does | It does not press into the ring. It takes another target that ring does not cover (the usual target choice), turning toward it; with none it flies straight away from the site, as the exit flies (climbing at maximum speed), until it is outside the ring, and then its strike is done and the mission sends it home | rule opinionated (John, 2026-12-19); the way out opinionated (agent) |
| Radio | "Target defended, switching targets" or "Target defended, RTB": the helicopters' wing lines, said once, and an `ai.strike` event (`threat_retarget`, `threat_home`); the driver prints a `THREAT` line | opinionated (agent) |
| Memory | The defence is remembered: no target its ring covers is taken again while the defence stays known; when it is destroyed or forgotten, those targets may be taken again (checkpointed with the strike) | opinionated (agent) |
| No hold-off | Unlike a helicopter, a jet does not circle outside the ring for three minutes waiting for SEAD; it decides at once | opinionated (agent); open for John |
| Not while committed | Inside the committed-to-release window (5 s) the run releases first, as for any new threat | spec-derived (John, 2026-10-28) |
| Ships do not make a target defended | Only a land site's ring counts. A target that only ships' rings cover (an anti-ship strike, whose target defends itself) is pressed as before: the Tu-95, Tu-26 and Tu-160 still fire their AS-16 at the Krivak from 27,500 ft, inside the fleet's rings, and hit | opinionated (agent): keeps the accepted anti-ship runs; open for John |
| SEAD presses | An anti-radiation store goes for the radars as before ([SEAD](#sead)), whatever ring outranges it: the Wild Weasel's job is the site itself | opinionated (agent) |
| Unchanged | Unguided bombs, rockets and guns (no stand-off: they press with the pop-up or the raised heavy floor, as before); a takeover; helicopters and the gunship (their own rules) | opinionated (John, 2026-10-29), unchanged |

**Two related fixes of the same kind** (agent decisions, fitted):

| Rule | Value | Label |
| --- | --- | --- |
| A radar that locks a striker gives itself away | A surface radar painting a fixed-wing striker (its battery locked on it, bright on the RWR) is known from the next refresh, with the launchers it guides for, as a helicopter's has been since slice H4. Before 0.2.3 a fixed-wing striker kept to its own lists and was fired on by sites it never learned of (the B-52 above). A radar searching, or busy with another aircraft, gives nothing away | fitted (agent), the H4 rule extended |
| Home round the rings | A fixed-wing striker's way home on its airfield sequence goes round the rings it knows (its own rings, as its stand-off plans them), as a helicopter's has since slice H2 ([threat route](#helicopter-threat-awareness)) | fitted (agent), the H2 rule extended |

**What it does in a run** (`ai-strike-stealth-sa6`, the same layout):

- The SA-6 locks both at 35.3 s, 5 s before its first launch. The B-52 is 68,038 ft from it (1,500 ft inside the
  ring), the F-15E 53,959 ft (it sees it on its radar at the same refresh). Both call "target defended, RTB" at once and
  turn away; neither releases or plans.
- The B-52 then defends against the launch at 40 s, is hit three times (145 of 370 hit points left) and lands at its
  airfield; it is not lost. Its defence turns carry it to 35,603 ft from the site before it leaves.
- The F-15E defends, is hit at 70 s (54 of 129 left) and turns for home; in the driver a damaged jet with no home
  airfield circles where it is (the damage recovery, unchanged), inside the ring, and a later launch kills it at 129 s.
  Before, it was lost at 67 s.
- The B-2 and F-117 runs are unchanged.

**Side effects measured in the targeted battery** (every `ai-strike-*` and `surface-sam*` scenario, the strike
determinism and the ground and A-G replays; run logs in the coordinator's checks): 93 of 93 pass, as before (72 of 72
strike and SAM scenarios, 21 of 21 determinism and replay). Five strike scenarios change:

- `ai-strike-jammer-rings` (its F-15E, the same SA-6 layout over 120 s): it calls "target defended, RTB" at 35.3 s and
  is not lost (before, lost at 67 s).
- `ai-strike-stealth-control-2s6` (an F-15E, an AGM-65G and a lone 2S6): the 2S6 now locks it at 38 s, before its
  first pass, so its stand-off plan is made then, at 696 kt: two turn radii take the release out to 41,000 ft, and the
  Maverick lands 1,485 ft from the moving tank. Before, it learned the 2S6 from its first launch, released on its third
  pass from 28,603 ft at 424 kt and killed the tank. The planner's turn away at full speed is unchanged; this is the
  stand-off rule meeting the site earlier. Open for John.
- `ai-strike-b52-jammer` (a B-52 with Mk 82, no stand-off store): the same flight until it turns for home at 169 s
  (its shots now come from a known site). On the way home it is no longer fired on by a second site (0x5000000e, three
  launches from 35,700 to 33,600 ft before): its way home differs now that it knows the SA-6 (not traced further). It
  released nothing before either.
- `ai-strike-defended`: the shot's site is now known (`known=yes`); nothing else changes.

**Determinism and versions.** No random draw and no tick order changed. Two strike fields (`defended`, `leaving`) join
the AI checkpoint, unreleased under `SIMULATION_VERSION` 12 and `PROTOCOL_VERSION` 84, which do not move. The wire is
unchanged.

**Open, for John.** A jet that learns a site only when it is locked (as here) is already inside the ring: it breaks off
but may still be hit. Letting the RWR's search warning (dim) reveal a site's place would let it turn away before the
ring, but TORE's RWR gives a bearing and no range without the aircraft's own sensors, so that is a design question. A
low-level ingress under the SA-6's 500 ft floor (candidate c), a jet hold-off for SEAD, and whether ships' rings should
count are also open.

Update (SA6-ABORT, 2026-12-19) to the SAM-3 run notes above ("A B-52 and an F-15E ... are shot down without a release,
as before") and to the "As before" row of [Stand-off reach](#stand-off-reach) ("no reliable range within the store's
reach that stands clear"): since 0.2.3 a land site's ring that leaves no such range makes the target defended, see this
section.

## Update FOLLOW-THROUGH (2026-12-27): watch the result, re-attack, winchester and the way home

**T.O.R.E opinionated change requested by John on 2026-12-27**, from his replay of 2026-12-24 (Ukraine, a Gripen
Quick Mission): a B-52 fired eleven AGM-84E at one factory in half a second and turned for home before it fell. John:
"The plane should continue its attack monitoring success, and if it is safe to continue the attacking do so. If it is
successful and doesn't have any other targets to destroy then head back to base." On winchester: "if they need to guide
the weapon they stay in target, but if the weapon is fire and forget and the plane is winchester they egress then head
home." The rules below are his; every number and every way of doing them is an agent decision (labelled). This adds
to [Egress, re-attack and going home](#egress-re-attack-and-going-home) and [Stand-off reach](#stand-off-reach); the
diagram there does not show the new `Assess` and `Egress` phases.

**Retail.** No retail evidence was found for an AI that counts its rounds in flight or watches them land: retail's
in-flight test is the per-weapon guided flag ([B45](../formats/ai.md#seeker-signature-and-store-selection-follow-through)).
Nothing here is retail.

**Why the B-52 fired eleven.** The strike's "a guided round of mine is in flight" test read the round's missile
guidance, which only the `Rules::Spec` missile model sets. New worlds fly `Rules::Energy`, where the AI's seeker rounds
carry their target and no guidance, so the test was always false. The B-52 released from 10 nm, already past a heavy's
50,000 ft exit distance, so each release went Exit, Turn back, Attack and released again two ticks later. The first
Harpoon killed the factory at 3:33.7; nine lost their target and one destroyed another factory.

**The rules.**

| Rule | Value | Label |
| --- | --- | --- |
| Who | Fixed-wing strikers flown by the AI's strike rules: fighter, attack and heavy classes. Not helicopters, the AC-130 or a human's takeover, which keep their own rules | opinionated (agent, from the brief) |
| Rounds in flight | The host counts every guided round (seeker, radar and anti-radiation missiles, laser, coordinate and command stores) of the striker's wing flying at a ground target, by the target it was released at (the round's own target or the ledger's aim). It tells the striker how many are its own and whether, all hitting, they would destroy the target: their direct-hit damage against the target's class summed against its hit points left. A wing hears its mates' launches; nothing outside the wing is counted, and no hidden knowledge is used | rule opinionated (John, 2026-12-27); the wing's rounds and the direct-hit sum opinionated (agent) |
| Only what the target needs | A guided round leaves only while the rounds already flying would not destroy the target. A pass with a fire-and-forget guided store (a seeker, a coordinate store, a laser store on another's spot) stays on after its release and fires again at the store's cadence until they would: a factory (100 hit points, an AGM-84E does 100) gets one, the Krivak (500) gets two. A target covered by rounds in flight is not chosen | opinionated (John, 2026-12-27; the cadence and the covered target agent) |
| Watch (`Assess`) | With enough rounds away and stores left it holds off the target until they land: a level left-hand circle about the target at its cruise height, at least its release range plus its turn's advance and two turn radii out, outside every known ring (inside one, the shortest way out first). It waits for its own rounds' time of flight plus 5 s at most, and at least 2 s. Another target that still needs rounds may be attacked meanwhile | rule opinionated (John, 2026-12-27); the circle, the 5 s and the 2 s fitted (agent) |
| Then | Target still standing and no round left at it: attack it again (a new pass). Target destroyed: the next target, with the usual choice. None left: home | opinionated (John, 2026-12-27) |
| Safe to go on | Before a new pass, a re-attack at the exit distance or the next target: the [safe](#egress-re-attack-and-going-home) test's no warning in 10 s and no hostile fighter inside 15 nm, and no known land missile site covering the target unless the store in hand stands off (its pass plans a release outside the rings, [stand-off reach](#stand-off-reach)). Damage and bingo fuel already send it home first. Not safe: it leaves now | rule opinionated (John, 2026-12-27); the test reused (agent) |
| Winchester, guided by itself | A laser store on its own spot (the [lasing](#lasing) hold) is guided to impact; then, with nothing left, the egress below instead of the exit and turn back | opinionated (John, 2026-12-27) |
| Winchester, fire and forget | Its last round away, it turns out at once: the egress below. Its late hits are still credited | opinionated (John, 2026-12-27) |
| Egress (`Egress`) | Inside a known threat ring it flies out by the shortest way: of 36 headings 10 degrees apart, the one whose straight line leaves every ring soonest (walked in 1,000 ft steps out to 300,000 ft, ties to the smallest turn), kept unless another is shorter by 2,000 ft, worked again every half second, at maximum speed, climbing as the exit does. Outside every ring it is home, and the mission's landing begins only then. No ring known: home at once | rule opinionated (John, 2026-12-27); the geometry fitted (agent) |
| The wing goes home together | A member that is done waits while a wing mate is still on the strike: outside the rings, a level left-hand circle at its cruise speed. When the last is done they go home on the same step | plan A6 approved by John on 2026-12-27; the waiting opinionated (agent) |

**Checkpoint.** The strike gains the watch's end tick and circle radius (`assess_until`, `assess_ft`) after `leaving`,
and the phases `Assess` 10 and `Egress` 11. Rounds in flight are not stored: the host works them out each step from
the projectiles and the ledger. No random draw and no tick order changed. `SIMULATION_VERSION` 12 and
`PROTOCOL_VERSION` 84 do not move; the wire is unchanged.

**Driver.** `--follow-through` keeps a run going until the striker's strike is over and no round of its flies;
`--sole-store` empties every other station but the guns, so the fitted store is all the aircraft has;
`--quick-wing-load` fits a Quick Mission wing mate with the striker's store; `MATE t= plane= phase=` reports a wing
mate's strike phase when it changes ([driver](../testing/lane-flight.md#ai-strike-driver)).

**What the B-52 does now** (`ai-strike-b52-quick-agm84`, the replay's Quick Mission factories with twelve AGM-84E):
one Harpoon at factory 0x50000005 at 0.02 s, a watch, one at 0x50000004 at 0.28 s (the first still flying), each
destroying its factory at 18.1 and 18.4 s. A missile warning then makes it unsafe to go on and it goes home at 0.54 s,
its wing mate (waiting, winchester) with it. Before, it fired eleven at one factory.

**Measured in the targeted battery** (every `ai-strike-*` and `surface-sam*` scenario, the strike determinism and the
ground and A-G replays, against base 9d4ae9bf): before, 98 of 98 pass. After, 95 of 102 on the first run (the 98
and four new scenarios); the seven that failed are the outcome changes below, and with their checks updated (and the
quick wings given `--quick-wing-load`) a rerun of those, the changed `ai-strike-b52-quick-wing` and the new
`ai-strike-wing-home-together` passes 9 of 9. The strike determinism and every replay scenario pass unchanged. The
scenarios whose outcome changed:

- AS-16 against the Krivak (`ai-strike-tu160-antiship`, `ai-strike-tu95-antiship`, `-antiship-beams`,
  `ai-strike-tu26-as16`): two AS-16 now leave 0.25 s apart (350 of the Krivak's 500 hit points each) and the Krivak is
  destroyed; before, one hit and left it with 150. The checks now want two and the kill.
- Two-Harpoon antiship runs (`ai-strike-b52-antiship`, `-f111-antiship`, `-tu26-antiship`, `-su34-antiship`): the same
  two releases and kill; winchester inside the fleet's rings, the striker now egresses and goes home instead of flying
  on toward the fleet (the B-52 closes to 72,941 ft, before 54,949). Checks unchanged.
- The Quick Mission heavy wings (`ai-strike-b52-quick-wing`, `-tu160-quick-wing`, `-tu95-quick-wing`): the second
  aircraft's default stand-off load now puts one round on each factory, so the Mk 82 striker found nothing left and
  released nothing. The Tu-160 then went home and was lost on its landing at 377.7 s (the landing, not this change, is
  the other half of John's request of 2026-12-27). These runs now fit the mate with the same Mk 82
  (`--quick-wing-load`) and pass unchanged; the default-load case is `ai-strike-wing-home-together`.
- A stand-off round watched rather than flown over (`ai-strike-maverick`, `-f111-maverick`, `-jdam`, `-laser-buddy`,
  `-tu160-as16-tank`, `-stealth-b2-bay`): the same release, impact and kill; the striker circles outside the target's
  reach (closest 10,000 to 25,600 ft, before 500 to 24,200) and goes home after the kill instead of turning back.
- `ai-strike-stealth-sa6`: the F-117 watches its Maverick and goes home; it no longer flies its exit over the SA-6
  (closest 21,000 ft, before 1,303). The check now wants it outside the 18,000 ft ring it plans with.
- Smaller: `ai-strike-f117` and `ai-strike-su34-quick-wing` report a different `fall_s` (the driver counts every laser
  bomb of the run guiding, the wing mate's too, and the mate now flies differently); `ai-strike-tu26-quick-wing` and
  `ai-strike-stealth-control-2s6` differ in timing and closest approach only.

**Not changed, reported.** Helicopters use the same in-flight test (the round's guidance) and so do not see their own
seeker rounds under the energy missile rules either; they were left alone (brief). The way home after the egress is the
mission's (the landing sequence is another agent's work).

## Update HELICOPTER FOLLOW-THROUGH and SAM CHECK (2026-12-27)

**John's words (2026-12-27):** "Yes lets make the same changes for helicopters as well. As far as the standoff stuff,
no lets keep the AI as is, it should preserve itself. If something can't be attacked due to SAM coverage and the bomber
is aware of it, it should try to escape at a safe distance. If it can attack outside attack range that is fine." The
rules below are his; every number and every way of doing them is an agent decision (labelled). Retail: as for the
[follow-through](#update-follow-through-2026-12-27-watch-the-result-re-attack-winchester-and-the-way-home), nothing here
is retail.

**John's decision on a striker that is not safe (2026-12-27).** A fixed-wing striker that finds it is not safe to go on
(a warning in the last 10 s, a hostile fighter inside 15 nm, or a known land missile site over the target for a store
that cannot stand off) goes home for good, as the follow-through built it: there is no pause and resume. The Quick
Mission B-52 that goes home at 0.54 s on a missile warning (`ai-strike-b52-quick-agm84`) stays. Label: opinionated (John,
2026-12-27: "no lets keep the AI as is, it should preserve itself").

This update supersedes two earlier notes: the follow-through's "Not changed, reported" note on helicopters (they now
follow through, below) and the SA6-ABORT "Unchanged" row for unguided bombs, rockets and guns (a fixed-wing striker with
them no longer presses into a known SAM's ring, below). Both earlier notes stand as the record of what was built then.

### Helicopters

Before this update a helicopter kept its own in-flight test: the host's guidance test (`guided_in_flight`), which under
`Rules::Energy` never sees an AI seeker round (it carries a target and no guidance), so a helicopter with a seeker store
could fire a second round at a target the first was about to destroy, and turned back over the target when winchester.
Module `tore_sim::ai::strike::helicopter::follow`.

| Rule | Value | Label |
| --- | --- | --- |
| Who | AI helicopters (the helicopter class), not a human's takeover. The AC-130 keeps its own rules | opinionated (John, 2026-12-27; the scope from the brief) |
| Its own rounds | A round of its own is in flight when the host's guidance test says so or the host's count of the rounds flying at the target ([rounds in flight](#update-follow-through-2026-12-27-watch-the-result-re-attack-winchester-and-the-way-home)) has one of its own: the count sees a seeker round under the energy rules | fitted (agent) |
| Only what the target needs | No guided round leaves while the rounds already flying at the target (its own and its wing mates') would destroy it if they hit, and a target so covered is not chosen. A store it guides (the AT-2's command link, a laser store on its own designator's spot) still leaves one round a pass and holds the line until it lands. A fire-and-forget store (a seeker, a radar missile, a laser store on another's spot) stays in the pass's release window after its release and fires again at the store's cadence until enough fly, then the pass ends; it no longer holds the guide segment for a round that needs nothing from it | rule opinionated (John, 2026-12-27); the split by store fitted (agent) |
| Covered on the way in | Before its first release a pass whose target becomes covered (a wing mate's rounds) chooses again at once: another target, or the watch | opinionated (agent) |
| Watch (`Assess`) | With stores left and every target it could attack covered by rounds in flight, it circles on the hold-off's circle (3,000 ft radius, masked 200 ft over the highest ground, its strike speed; the centre the hold-off's nearest point clear of every ring it knows) until they land: their time of flight from where it is (the store's table, else 1,000 ft/s) plus 5 s at most, 2 s at least. A target that needs a round is chosen at once | rule opinionated (John, 2026-12-27); the circle reused, the times fitted (agent) |
| Then | Target standing and no round left at it: the choice again (a new pass). Destroyed: the next target. None left: home | opinionated (John, 2026-12-27) |
| Safe to go on | Its own threat rules, unchanged: a warning or a threatening fighter sends it to its break and masked run, and once quiet it resumes at the ingress; a ring it knows decides the pass or the hold-off. The fighters' safe test is not added | opinionated (agent, the brief: "its existing resume after a threat stays") |
| Winchester, a round it guides | The AT-2 is held to impact (the guide segment), then its own exit (away from the target, masked, round the rings); at the exit's end it goes home without turning back over the target | opinionated (John, 2026-12-27) |
| Winchester, fire and forget | Its last round away, the pass ends at once and it flies its own exit; at the exit's end home, without turning back | opinionated (John, 2026-12-27) |
| Home (`Egress`) | Done (winchester, nothing left, everything left inside rings after the three-minute hold-off, or the fighters' safe test failing at the exit's end): inside a ring it knows, straight out of it, masked at its strike speed; then home. A wing mate still on the strike: it waits on the hold-off's circle outside the rings and goes home with the last one | rule opinionated (John, 2026-12-27; the plan's A6 for the wing); the shapes reused (agent) |

**Checkpoint.** No new field: the watch uses the strike's `assess_until` and the hold-off's centre (`heli.hold`), and
the phases `Assess` 10 and `Egress` 11, all already checkpointed. `SIMULATION_VERSION` 12 and `PROTOCOL_VERSION` 84 do
not move.

### SAM-covered targets, fixed wing (the check of 2026-12-27)

What was verified, and what was changed where a gap was found. Only the striker's own picture counts (briefed, seen by
its sensors, remembered, a radar that locked it, a launch at it or at a friendly it sees); a site it does not know
changes nothing (unit test `a_sam_it_does_not_know_changes_nothing`).

**The margins.** A ring is the site's launch reach for the aircraft that plans (held to the range its radar sees that
aircraft at, and to its jammer's burn-through), plus 2,000 ft (`RING_MARGIN_FT`). A target is covered when it lies inside
the launch reach itself (2,000 ft inside the ring's edge). Leaving a defended target it flies straight away from the
site until it is outside the ring, so 2,000 ft beyond the launch reach; the egress walks its way out in 1,000 ft steps
and is outside every ring at 2,000 to 3,000 ft beyond the reach. The way home on the airfield sequence goes round the
rings. No margin beyond the ring's edge is added after it is out. Label: fitted (agent), unchanged.

| Point | Before | Now | Label |
| --- | --- | --- | --- |
| (a) A target a known SAM covers, no release from outside: stand-off stores | Not attacked ([SA6-ABORT](#update-sa6-abort-2026-12-19-defended-targets)): another target or out of the ring | Unchanged | opinionated (John, 2026-12-19) |
| (a) The same, unguided stores (bombs, rockets, a gun) | Pressed into the ring on the first pass ([SA6-ABORT](#update-sa6-abort-2026-12-19-defended-targets), "Unchanged"); since the follow-through it went home only at the turn back | Not attacked: a known land site whose missiles reach the target makes it defended unless a level pass's release from here (the host's impact if released now: the bombs' throw ahead of it) and its turn away (two turn radii) stand outside every ring; any other pass releases over the target, inside the ring. Then the SA6-ABORT way: another target, or out of the ring, "Target defended, RTB". A gun's ring or a ship's does not count | rule opinionated (John, 2026-12-27); missiles only, ships out, the throw test opinionated (agent) |
| (a) Choosing before the ring | The pass was chosen 10 nm from the target, so a ring wider than that was flown into first | In the ingress a striker also chooses once the edge of a known land ring over its target is within two turn radii (or it is inside already), so the stand-off plan or the defended target is decided outside the ring | fitted (agent) |
| (a) Already inside when it learns the site | Straight away from the site (the shortest way out of one ring), then home | Unchanged; a defence it must fly first (a launch) still turns it, as before | opinionated (agent), unchanged |
| (b) A target it can hit from outside: the release | Planned and released outside every ring ([stand-off reach](#stand-off-reach)), then the exit away from the target | Unchanged | opinionated (John, 2026-10-29) |
| (b) Afterwards: the watch's circle | A circle about the target at the release range, which could cut into a ring that does not cover the target | The circle bends round a ring: the nearest heading (10 degree steps) whose next two turn radii stay outside every ring | fitted (agent) |
| (b) Afterwards: waiting for the wing outside the rings | A level left-hand turn where it came out, which could carry it back in at the ring's edge | The same bend round the rings | fitted (agent) |
| (c) Only its own picture | The rings come from its picture only | Unchanged | opinionated (John, 2026-10-29) |

**Open, for John.**

- Rings ignore height: a B-52 at 30,000 ft now leaves a target that a shoulder-fired team it knows covers, as the safe
  test already did at the turn back. A height band on the rings is a design question.
- Attack jets with bombs, rockets or the gun now leave SAM-covered targets too (the F/A-18D of `ai-strike-defended`):
  John's words name the bomber; the coordinator's brief names fixed wing. The pop-up chosen under threat Missiles is now
  flown only where the SAMs cover the release run but not the target.
- With no home runway the mission puts a striker that is done in formation on its leader (or a leader holds at its
  home point), and that flight does not read rings: in the B-52 Mk 82 run against the 2S6 it then flew within 4,691 ft
  of the site (`SITEHOME`). With a runway the way home goes round the rings. Formation flying is the mission's, not
  changed here.
- 2,000 ft beyond the launch reach is the whole margin after leaving.

## Update SAM CHECK CORRECTIONS (2026-12-27): heavies only, height, the way home

The coordinator's corrections of the same day to the [SAM check](#sam-covered-targets-fixed-wing-the-check-of-2026-12-27),
on John's words "keep the AI as is" and "the bomber", and "it should try to escape at a safe distance". This section
supersedes the SAM check's rows and open items it names; they stand as the record of what was built first.

**Heavies only.** The defended-target rule for unguided stores and the early choice at a known ring's edge apply to
the heavy class only. Fighters and attack aircraft choose their pass as they did before the SAM check (6cf11584): the
F/A-18D of `ai-strike-defended` flies its pop-up under the column's SAMs again. The watch and wait circles' bend round
the rings stays for all fixed wing. Label: opinionated (the coordinator, 2026-12-27, on John's words).

**Height.** A site's records give the highest above the launcher each weapon may engage: the launch zone's (`zone1`)
maximum relative altitude, and the surface launch gate holds every launch to it, under the energy rules too (they lift
only the range). Some values (spec-derived, the records): 2S6 9,500 ft (SA-19) and 9,000 ft (guns), SA-7 6,000,
SA-13 10,000, SA-9 and SA-14 15,000, SA-15 18,000, SA-6 30,000, SA-3 36,000, SA-2 50,000; ship missiles such as the
Sea Sparrow give none. The ground picture now carries, for each site it knows, its missiles' and its guns' highest
ceiling (`DefenseFacts::missile_ceiling_ft`, `gun_ceiling_ft`; none when a record gives no limit).

| Rule | Value | Label |
| --- | --- | --- |
| A heavy's unguided pass | A site whose missiles cannot be launched at the bomber's height over the site's ground, with 2,000 ft to spare, does not cover the target; a ring whose site can fire nothing that high does not block the release or the turn | rule opinionated (John, 2026-12-27: "If it can attack outside attack range that is fine"); the margin fitted (agent): the rings' own margin, for the launcher's height over its ground, the level pass's height keeping and a defence's sink |
| A heavy's safe test at the turn back | The same: a site that cannot reach its height does not stop the next pass | opinionated (agent, to match) |
| Not changed | The stand-off planner's rings, the helicopters' rings, the egress and the way home (they keep every ring), and fighters and attack aircraft | opinionated (the coordinator, 2026-12-27) |

Checked in a run (`ai-strike-b52-2s6`): a B-52 with Mk 82 at 20,000 ft over the 2S6 bombs (eight Mk 82 from
21,931 ft) and the 2S6 never fires at it; at 9,000 ft, inside the 2S6's height, it calls "target defended, RTB" and
never enters the ring. `ai-strike-b52-defended-mk82` (the SA-6, 30,000 ft, at 20,000 ft) still aborts. In `ai-strike-b52-jammer` (the
column's heavy defences) the B-52 at 20,000 ft no longer aborts at 78 s on the 2S6, which cannot reach it; it presses on
until it learns the SA-6 on its lock at 112 s, inside the SA-6's ring, and leaves then (the SA-6 fires on it from
48,267 ft at 117 s; it fired on it in the earlier builds too, after the abort).

**The way home.** A striker whose strike is over and that the mission flies by formation or its return to base, not a
landing sequence, goes round the rings it knows (`Strike::way_home`): the airfield sequence's own detour
(`threat_route::detour`, 1,000 ft outside a ring), the shortest way out first when inside one.

| Rule | Value | Label |
| --- | --- | --- |
| Who | A fixed-wing AI striker (fighter, attack, heavy) or AI helicopter whose strike is over, not a takeover or the gunship; not with a landing sequence or order (that routes round the rings itself), not with a human leading its wing, not with a human at its controls | opinionated (the coordinator, 2026-12-27) |
| Where to | A wingman: its AI leader. A leader: its home point, only while the controller flies it home (its mission complete, or bingo fuel) | opinionated (agent) |
| How | The way to it round the known rings; with the way clear, the mission flies it as before. With its leader (or home) inside a ring, it waits outside on a level left-hand circle that bends round the rings. A helicopter flies it masked at its strike speed | rule opinionated (the coordinator, 2026-12-27); the shapes reused (agent) |
| Flown | As a strike steer, below a defence; flown while it recovers too (`Order::homeward`), when the controller flies no other strike steer | fitted (agent) |
| A wingman that only had a lead's order | Keeps the order, and its picture of the rings, while its way home goes round a ring; then rejoins as before | opinionated (agent) |

**What the SITEHOME runs showed.** The 4,691 and 4,734 ft passes over the 2S6, and the B-52 shot at after aborting in
`ai-strike-b52-jammer`, are not a way home: the driver's striker leads its wing with an order the driver gives it. When
its strike ends the order is cleared, and a leader whose order ended is not sent home, so it flies on with no task
(shown "In formation", the activity a neutral aircraft with nothing to do reports). That is unchanged: sending such a
leader home would change what an AI wing does after a human's order. Open for John: whether a wing leader whose
ground order ends goes home, holds, or resumes its role.

**Checkpoint.** `DefenseFacts` gains `missile_ceiling_ft` and `gun_ceiling_ft` (optional f64), the strike gains
`homeward` (bool). Additive, same-build; `SIMULATION_VERSION` 12 and `PROTOCOL_VERSION` 84 stay.
