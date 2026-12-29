# Battery lane: AI

> **T.O.R.E: Tasteful Opinionated Reverse Engineered.**
> The thing being reverse engineered is the *experience*, not the executable. We
> trace what a player does and what the game does back, down to the numbers they
> would notice. How the original code achieved it is history: useful evidence,
> never a blueprint. If a sentence below reads like an instruction to reproduce
> the original's internals, it is out of date.
> <!-- tore-header v2 -->

This lane flies AI fights, wings and airfield traffic headlessly, hundreds at a
time, and looks for things that cannot happen: aircraft alive at zero hit
points, under the ground or outside the world, dead aircraft firing, ammunition
appearing, labels that disagree with the state, stuck or spinning aircraft,
orders that are never answered, and runs that are not repeatable. It does not
judge whether the AI flies well; the behaviour it checks against is the one in
[the AI spec](../spec/ai.md), [awareness](../spec/ai-awareness.md),
[airfield sequences](../spec/ai-airfield.md) and the
[AI baselines](../baselines/ai-research.md).

## How to run it

```sh
cargo build --locked -p tore-app
python3 tools/battery.py --lane ai --jobs 6 --tag ai
python3 tools/battery.py --scenario 'ai-regress-*'
```

About 588 scenarios, each one `--ai-probe-ticks` run (plus the roster probe and
the probe matrices: the 3,744-case fighter matrix and the 252-case bomber and
support sets since 2026-12-19, see [below](#probe-matrices-by-aircraft-group-2026-12-19)).
With the other lanes running on the same Ryzen 9
7900X, the whole lane took 26 minutes at `--jobs 5` (final run 2026-09-28:
444 of 445 passed, the one failure is the known failure below). The probe
matrix alone is about 16 minutes and the six 30-minute runs 1 to 5 minutes
each; without them the lane takes about 12 minutes. The 138 theater and
takeoff scenarios added in the second round take about 10 minutes more. A 15 v 15 probe holds
about 400 MB and its tick rate rises as aircraft are lost, so 30 simulated
minutes cost about 4 minutes.

## What it covers

| Group | Scenarios | What varies |
| --- | --- | --- |
| Fight sizes | `ai-fight-*` | 1 v 1 up to 15 v 15, and lopsided (1 v 15, 15 v 1, 5 v 10, 3 v 12, 6 v 2...), with and without the scripted leader attacking |
| Every pair | `ai-pair-*` | all 14 aircraft as friendly against all 14 as enemy, two a side, skills rotated |
| Big fights | `ai-big-*` | each aircraft as the enemy in 6 v 6, researched adapter |
| Skill and geometry | `ai-skill-*` | 4 skills x head/side/rear x legacy/researched, 1 v 1 and 3 v 3 |
| Missions | `ai-mission-*` | free, CAP, intercept, escort, self-defense, hold at 1 v 1, 4 v 4, 10 v 10 |
| Separations | `ai-separation-*` | 1 to 100 nm |
| Guns | `ai-guns-*` | guns-only player and AI |
| Faults and threats | `ai-fault-00..44`, `ai-threat-*` | every system fault index, hit, gun and AAA threats, 64 hits in a row |
| Wing orders | `ai-order-*` | bug out, land at selected airport, attack on contact, engage my target, wings of 2 and 5; `ai-order-sort-wing4` (stage G3c) has the lead of four sort its three wingmen onto the two enemy aircraft 20 nm out and requires an assignment with the order Sort for each wingman, the first two on different bandits and no bandit with more than two |
| Data link | `ai-datalink-*` | the flight data link's picture (stage G): `ai-datalink-picture` prints every plane's radar flag once, the player's designation becoming a lock, AI locks and unlocks in pairs, and a wing order to one wingman (`@1`); `ai-datalink-player-lock` and `ai-datalink-player-lock-mirror` (stage G2) have the player lock one of two bandits 20 nm out and require the wingman, ordered to attack later, to lock the other one in both directions; `ai-datalink-assign` prints the `assign`, `acknowledge` and `clear` lines of an Engage my target to the first wingman and the Attack on contact that clears it; `ai-datalink-order-link` (stage G3b) blinds the first wingman (`--probe-blind-wing`), has the player lock the bandit 50 nm out and orders Engage my target, and requires the order to be taken, the wingman to end acquiring, and no lock or shot from it (Update RADAR-MERGE, 2026-11-17: 20 nm out over 1,400 ticks, since SAM-2's jamming bandit is locked only inside about 36 nm); `ai-datalink-lead-sort` (stage G4) flies ten against ten at 20 nm for 9,000 ticks and requires the AI leads' assignments (never the player's, never to another wing, never at a friendly aircraft) to be shares of at most one wingman a tick or sorts with no bandit on more than two wingmen and no lead sorting twice inside 3,600 ticks, and at least one sort that dealt two wingmen a bandit each |
| Ground starts | `ai-ground-*` | takeoff with wings of 1 to 5, landing and bug-out orders, a fight after takeoff, an idle wing |
| Long runs | `ai-long-*` | 30 simulated minutes (216,000 ticks) of 1 v 1, 5 v 5, 15 v 15, hold, guns and a ground landing |
| Recordings | `ai-record-*` | `--record-mission --verify-render` must say PASS |
| Determinism | `ai-determinism-*` | the same arguments run twice on fresh profile copies give identical output; `ai-determinism-recordings` records a 5 v 5 twice and `--recording-diff` must say they match |
| Regressions | `ai-regress-*` | one per defect fixed below, checked strictly; `ai-regress-missile-inert-end` requires active defense to end on the exact tick of post-burn defeat and decoy passage; two deterministic IR seeds retain a decoy-passage event with the two-second burst cadence |
| Acceptance probes | `ai-roster-probe`, `ai-probe-matrix`, `ai-probe-bombers`, `ai-probe-support` | the fixed roster; the F-22A, F-22N and F/A-XX against every fighter and attack aircraft (3,744 encounters of 3 s), and fighters intercepting each bomber and each support type (252 encounters of 10 s each; [probe matrices](#probe-matrices-by-aircraft-group-2026-12-19)) |
| Other theaters | `ai-theater-*` | all 16 base theaters: a 4 v 4 fight, an 8 v 8 without the leader attacking, wing-of-3 takeoffs at airports 1 and 3, and a pair ordered to land at airport 1 |
| Every aircraft's takeoff | `ai-takeoff-*` | all 14 aircraft as a ground-started pair at Zaporizhzhya (UKR 1), Ras Al Khaimah (PGU 2), Chateaudun (FRA 3) and Nuchon Ni (NSK 5) |
| Corrected aircraft records | `ai-records-land-*` | the Su-25 and the C-130, whose records the game corrects ([aircraft records](../spec/aircraft-records.md)), as a ground-started pair at Odesa (UKR 9): takeoff, 150 s of flight, a land order, landing and parking |
| Long runs elsewhere | `ai-long-15v15-pgu`, `ai-long-15v15-vla` | 30 minutes of 15 v 15 in the Persian Gulf and Vladivostok |
| Helicopters (slice ST-H) | `ai-fight-heli-wings-vs-jets`, `ai-fight-heli-vs-heli`, `ai-fight-heli-player-wing`, `ai-rtb-heli-land-order` | Mi-24 and AH-64 as the AI's wings: friendly wings 2 and 3 against two Su-27s, AH-64s against Mi-24s, a player in an AH-64 with two AI AH-64 wingmen on an airborne start, and a Mi-24 wing told to land at the selected airport, which an airborne probe has none of, so the order is refused. The probe's own checks apply: no anomaly, no dead aircraft with a live activity, no open ground hazard |
| Vertical takeoff and landing (slice H2) | `ai-heli-ground-start-wing`, `ai-heli-land-home`, `ai-v22-conversion-land`, `ai-stovl-ground-start-wing` | Ground-started wings of three at Simferopol (the player on the probe's rotor script) of the AH-64, Mi-24, CH-47 and V-22: each AI wingman holds 5 s, climbs straight up, flies out, is told to land at 50 s and goes through the hover approach, the vertical descent, 5 s on the ground, the air taxi and parking, never a taxi or a takeoff roll, and touches down exactly twice (landing point and slot) within the shared touchdown rule (10 ft/s, 20 kt) without gear damage. Airborne Mi-24 and AH-64 wings bug out and do the same at home. A V-22 cruising in aeroplane mode (nacelles 30 degrees or less when the landing begins) lands in helicopter mode (75 or more). AV-8 and Yak-141 wings: a light AV-8 (guns only) takes off and lands vertically and taxis in; a Yak-141 on full fuel and a loaded AV-8 make the short takeoff, the Yak-141 lands on the runway. The probe prints `VERTICAL LANDING` when a vertical type's landing begins and `TOUCHDOWN` for each touchdown, and does not count a planned hover as hanging or frozen, nor a slow helicopter or V-22 as hanging (a slow rotorcraft is not a stall) |
| AI V-22 free flight (slice HF1) | `ai-v22-quick-mission` | Two Quick Mission probes with V-22s in every AI wing and no shot fired: airborne (the player's F/A-18D wing on the ground at Odesa, airport 9; friendly wing 2 and the enemy pair of V-22s in the air, the enemy 50 nm north heading into rising ground) for 300 s, and from the ground (the player's V-22 wing of three at Odesa, the enemy pair parked at Kharkiv, `--enemy-ground-start 6`) for 400 s. The probes' own checks, and every AI V-22 alive at the end. Before the fix the airborne enemy V-22 flew into a hill at 22 s and the ground-started one about 100 s in. `--probe-rotor-trace SECONDS` prints one `AI rotor:` line per AI helicopter or V-22 (height, speed, climb, attitude, nacelles, collective, rotor speed, the adapter's regime and command, the terrain floor and the envelope maximum) |
| CH-47, V-22, AV-8, Yak-141 and fuel (slice H3) | `ai-fight-{ch47,v22,av8,yak141}-{friendly-wings,enemy-wing,player-wing}`, `ai-fight-{mi24,ah64}-friendly-wings`, `ai-fight-heli-fuel-bingo-ah64`, `ai-fight-v22-fuel-bingo`, `ai-fight-ch47-formation-descent` | the four newly AI-flyable aircraft as a friendly wing 2 (with the player's five F/A-18Ds against two Su-27s), as the enemy pair, and as the player's own AI wingmen, airborne starts: the probes' own checks apply. The rotorcraft friendly-wing runs add the `--probe-fuel-trace` fuel lines: no rotorcraft is bingo or critical at the start (the Mi-24 pair included), each has a time home, and each plans at least its minimum endurance at its level cruise flow (slices HF2 and HF3: AH-64 55 minutes, Mi-24 100 minutes, CH-47, with the CH-47F's 7,340 lb, 130 minutes, V-22, with the MV-22B's 11,700 lb, two hours). `ai-fight-heli-fuel-bingo-ah64` gives the AI 250 lb (`--probe-fuel`, about 9 minutes): the AH-64 wingmen start on caution, turn bingo under the time home plus the five minute reserve within a minute and head home (`ReturningToBase`); `ai-fight-v22-fuel-bingo` does the same for the player's AI V-22 wingmen with 700 lb (slice HF3). `ai-fight-ch47-formation-descent` flies the CH-47 enemy wing with `--probe-rotor-trace 0.25` and fails any `Formation` line whose commanded climb is more than 1,000 ft/min down and more than the leader's own sink at that tick (slice HF3, John 2026-10-13); without the limit the wingman is asked for up to 80 ft/s down |
| MiG-25 in a mission (slice M25-9) | `ai-mig25-quick-mission-2v2` | every wing the MiG-25, the player's own included, 2 v 2 with the fight script: the new M25.PT identity (MIG27R.SEE radar, AA-6 and AA-2 default load, six stations) shoots and is shot at; the roster probe above already flies it against itself at every skill. The probes' own checks apply |
| F-16A in a mission (slice F16A-7) | `ai-f16a-quick-mission-2v2` | every wing the F-16A, the player's own included, 2 v 2 with the fight script: the new F16.PT identity (F18R.SEE radar, M61, F150 tank, AGM-65G, AIM-120 and AIM-9M default load, nine source rows) shoots and is shot at; it shares F16.SH, F16C.HUD and the F18R.SEE radar with the F-16C but is never aliased to it. The roster probe above already flies it against itself at every skill. The probes' own checks apply |
| MiG-31 in a mission (slice M31-9) | `ai-mig31-quick-mission-2v2` | every wing the MiG-31, the player's own included, 2 v 2 with the fight script: the new MIG31.PT identity (reviewed MIG31R.SEE radar, reviewed MIG31.ECM jammer, the Yak-141 HUD and cockpit, AA-9 and AA-8 default load on the opinionated tunnel and wing station table) shoots and is shot at; it is never aliased to another MiG. The roster probe above already flies it against itself at every skill. The probes' own checks apply |
| Mirage 2000 in a mission (slice M2K-9) | `ai-m2000-quick-mission-2v2` | every wing the Mirage 2000, the player's own included, 2 v 2 with the fight script: the M2000.PT identity (one M53-P2 engine by TORE's override of the retail two, F18R.SEE radar, F18.ECM jammer, the Rafale HUD and cockpit by name, DEFA gun, Super 530D, Magic 2 and AS-15 default load) shoots and is shot at; it is never aliased to the Rafale or to M2000E.PT. The roster probe above already flies it against itself at every skill. The probes' own checks apply |
| F-15E in a mission (slice F15E-9, 2026-11-10) | `ai-f15e-quick-mission-2v2` | every wing the F-15E, the player's own included, 2 v 2 with the fight script: the F15E.PT identity (two engines, F15R.SEE radar, F15.ECM jammer, the AV8IR.SEE and PAVESPK.SEE sensor rows, the Harrier HUD by name, M61, Mk 82 and AIM-120 default load) shoots and is shot at; it is never aliased to the F-15C. The roster probe above already flies it against itself at every skill. The Quick Mission default gives it the CAP role (fighter strike class), so it drops nothing unless the player orders it onto the ground: `--a2g-run UKR QUCOL --pilot ai --aircraft f15e --load MK82 --order engage-my-target --order-at 3` takes the order, flies a level pass, releases a Mk 82 and egresses. The probes' own checks apply |
| Gripen in a mission (slice GRI-9, 2026-11-10) | `ai-gripen-quick-mission-2v2` | every wing the Saab Gripen, the player's own included, 2 v 2 with the fight script: the GRIPEN.PT identity (one RM12 engine, F18R.SEE radar, F18.ECM jammer, AAS38.SEE infrared sensor, its own GRIPEN.HUD and cockpit, BK 27 gun, AIM-120, AIM-9M and AGM-65G default load) shoots and is shot at; it is never aliased to another fighter. The roster probe above already flies it against itself at every skill. The probes' own checks apply |
| F-5E in a mission (slice F5E-9, 2026-11-10) | `ai-f5e-quick-mission-2v2` | every wing the F-5E Tiger, the player's own included, 2 v 2 with the fight script: the F5E.PT identity (two J85 engines, F104R.SEE radar stand-in, F104.ECM dispenser, the X-29 HUD and cockpit by name, M61 gun, F150 tank and wingtip AIM-9B default load with the wing pair empty) shoots and is shot at; it is never aliased to F5EE.PT or F5EV.PT, which stay parked targets. The roster probe above already flies it against itself at every skill (`models=2`, `stores=3`). The probes' own checks apply. The F-5E has no infrared sensor row, so its AIM-9B waits in ACQUIRING and the fight ends on the gun (no kill in this run, nothing dropped, no anomalies) |
| Mirage F1 in a mission (slice MF1-9, 2026-11-11) | `ai-mf1-quick-mission-2v2` | every wing the Mirage F1, the player's own included, 2 v 2 with the fight script: the MF1.PT identity (one Atar 9K-50 at the corrected real thrust, F18R.SEE radar, AV8.ECM jammer, the Rafale HUD and cockpit by name, DEFA gun, four R550 Magic and four F250 belly tanks as the record's default load, which waits on John's open stations decision) shoots and is shot at; it is never aliased to the Mirage 2000 or the Rafale. The roster probe above already flies it against itself at every skill (`models=2`, `stores=5`, `radar=true ir=false`, all four PASS). In the run the AI Mirage F1 fires its R550 on radar (two launches, one kill by the player, nothing dropped, no anomalies); the engaged wings end with their tanks jettisoned. The probes' own checks apply |
| Tornado IDS in a mission (slice TOR-9, 2026-11-11) | `ai-tornado-quick-mission-2v2` | every wing the Tornado IDS, the player's own included, 2 v 2 with the fight script: the TOR.PT identity (two RB199 engines, F18R.SEE radar, MIG31.ECM jammer, the Eurofighter HUD and cockpit by name, BK27 gun, tank and laser-bomb default load, no AIM-9) flies the fight; it is never aliased to the parked Su-24. Its two bomb stations are "not air to air", so the AI fights with the gun (32 rounds, no hit in this run). The roster probe above already flies it against itself at every skill. The probes' own checks apply |
| Tornado IDS (Clean) in a mission (slice TOR-13, 2026-11-12) | `ai-tornadoc-quick-mission-2v2`, `ai-tornadoc-vs-tornado-quick-mission-2v2` | every wing the Clean version (the `tornadoc` key: the TOR.PT record with no jammer, chaff, flares or outer pods), then the Clean version against the Combat one, 2 v 2 with the fight script; the standard probe checks. The roster probe above flies the Clean version too. |
| F-117A in a mission (slice F117-9, 2026-11-15) | `ai-f117-quick-mission-2v2`, `ai-f117-vs-f16c-2v2`, `ai-merged-airfield-f117-wing2` | the F117.PT identity (two F404, no radar, no gun, two GBU-27 in the bays, nothing for an aircraft): every wing the F-117 in a 2 v 2 fight with the fight script (no shot, all three still hold both bombs), then against F-16Cs (the F-16Cs fire; the F-117s fire nothing and keep both bombs whether or not they are shot down), and a wing of two from Southampton (FRA 14: takeoff, land order, landing, parking on the pavement; it touches down at 205 kt or slower since BMB-AI, 224 kt before, where an F/A-18D does 142). The `ai-f117-*` checks add `rounds=2` for every F-117 and, for the all-F-117 fight, `shots=0` to the standard probe checks |
| Heavy bombers (BMB-AI, 2026-11-16) | `ai-merged-airfield-{b2,b52}-wing2`, `ai-heavy-takeoff-{b2,b52}-gre-a1`, `ai-heavy-takeoff-f117-gre-a2`, `ai-heavy-land-{b2,b52,f117}-ukr-a2` | the AI B-2, B-52 and F-117 at the lengths retail missions use: the full cycle from Southampton at full weight (touchdown 175 kt or slower, on the pavement all the way; B52-9, 2026-11-16, closed the B-52's taxi-in corner and touchdown, [fix](../spec/ai-airfield.md#heavy-bombers-and-aircraft-that-cannot-fly-slow-clean-bmb-ai-2026-11-16)), a takeoff and climb-out (B-2 and B-52 from Athens, 12,000 ft; F-117 from Mikonos, 7,246 ft), and an airborne aircraft sent home to Simferopol (5,532 ft) at a landing weight (`--probe-fuel`: 60,000, 80,000 and 7,000 lb) touching down at 150, 145 and 190 kt or slower. They need the flaps law, the climb-out wait and the taxi throttle of [the airfield spec](../spec/ai-airfield.md) |
| B-1B in the heavy-bomber probes (slice B1B-8, 2026-11-16) | `ai-merged-airfield-b1b-wing2`, `ai-heavy-takeoff-b1b-gre-a1`, `ai-heavy-land-b1b-ukr-a2` | the AI B-1B (flaps-up minimum 209 kt at full fuel, so the BMB-AI laws apply) from Southampton at the default load (airborne at 211 s, touchdown 168 kt, parked on the pavement), a takeoff and climb-out from Athens (airborne at 206 s) and an airborne aircraft sent home to Simferopol with 80,000 lb of fuel (touchdown 168 kt, parked on the pavement); 175 kt is the bound |
| Heavy bombers, Tu-160 (T160-8, 2026-11-16) | `ai-heavy-takeoff-tu160-gre-a1`, `ai-heavy-land-tu160-ukr-a2` | the AI Tu-160 from Athens at its full 600,532 lb (takeoff, climb-out to Airborne, flies on) and sent home to Simferopol (5,532 ft) with 67,000 lb of fuel (its 341,710 lb maximum landing weight) touching down at 125 kt or slower, rolling out, clearing and parking on the pavement. Its flaps-up minimum is 151 kt after T160-8 (the stall fit), so the BMB-AI heavy flaps law does not apply to it |
| Heavy bombers (BMB-AI, 2026-11-16) | `ai-merged-airfield-{b2,b52}-wing2`, `ai-heavy-takeoff-{b2,b52}-gre-a1`, `ai-heavy-takeoff-f117-gre-a2`, `ai-heavy-takeoff-tu26-gre-a1` (T26-8, 2026-11-16: the AI Tu-26 at its 253,971 lb default load from Athens, airborne at 196 s), `ai-heavy-land-{b2,b52,f117}-ukr-a2` | the AI B-2, B-52 and F-117 at the lengths retail missions use: the full cycle from Southampton at full weight (touchdown 175 kt or slower, on the pavement all the way; B52-9, 2026-11-16, closed the B-52's taxi-in corner and touchdown, [fix](../spec/ai-airfield.md#heavy-bombers-and-aircraft-that-cannot-fly-slow-clean-bmb-ai-2026-11-16)), a takeoff and climb-out (B-2 and B-52 from Athens, 12,000 ft; F-117 from Mikonos, 7,246 ft), and an airborne aircraft sent home to Simferopol (5,532 ft) at a landing weight (`--probe-fuel`: 60,000, 80,000 and 7,000 lb) touching down at 150, 145 and 190 kt or slower. They need the flaps law, the climb-out wait and the taxi throttle of [the airfield spec](../spec/ai-airfield.md) |
| B-52 in a mission (slice B52-9, 2026-11-16) | `ai-b52-quick-mission-2v2`, `ai-b52-vs-su27-2v2` | every wing the B-52 (the Heavy strike class, the slewed tail gun, 12 Harpoons on the pylons, an empty bay) 2 v 2: the probe's usual checks hold, every B-52 still holds all twelve Harpoons (a surface missile is refused against an aircraft) and the tail guns shot (251 shots in the recorded run; `b52_gun_fight_problems`); and a B-52 wing against two Su-27s, where the probe's usual checks hold whoever wins and the tail gunners fire at the Su-27s inside their arcs (`tail_guns_fired_problems`, 2026-12-19: 61 rounds). The strike scenarios are `ai-strike-b52-*` in lane-flight |
| B-1B in a mission (slice B1B-9, 2026-11-16) | `ai-b1b-quick-mission-2v2`, `ai-b1b-vs-su27-2v2` | every wing the B-1B (the Heavy strike class by the rule, no gun, no air-to-air store, the default load's three bay rows of Mk 82 seven-packs, 12 store rounds each) 2 v 2: the probe's usual checks hold, every B-1B still holds its three rows of `MK-82AIR7` and no shot is fired in the all-B-1B fight (`b1b_no_air_to_air_checker`); and a B-1B wing against two Su-27s, where the B-1Bs fire nothing (the Su-27s' 8 shots in the recorded run are theirs). The strike scenarios are `ai-strike-b1b-*` in lane-flight |
| Tu-160 in a mission (slice T160-9, 2026-11-16) | `ai-tu160-quick-mission-2v2`, `ai-tu160-vs-su27-2v2`, `ai-merged-airfield-tu160-wing2` | every wing the Tu-160 (the Heavy strike class, no gun, no air-to-air store, twelve AS-16 in two bay rows) in a 2 v 2: nobody fires (the AS-16 is refused against an aircraft) and the probe's usual checks hold, against itself and against Su-27s; the Southampton cycle with 100,000 lb of fuel and the land order at 167 s: takeoff, climb-out, landing at 125 kt or slower, taxi and park, all on the pavement. At the full takeoff weight the landing crashes (open, [aircraft variety](../formats/aircraft-variety.md#tu-160-ai-missions-multiplayer-and-replay-t160-9-2026-11-16)) |
| F-111F in a mission (slice F111-9, 2026-11-16) | `ai-f111-quick-mission-2v2`, `ai-f111-vs-su27-2v2`, `ai-merged-airfield-f111-wing2` | the F111.PT identity (two engines, the swing wing held at 26 degrees by the outer stores, no gun, no air-to-air store: the AIM-9M rails start empty) in a 2 v 2 with the fight script: no shot in an all-F-111F fight, and against two Su-27s (which fire three missiles) the F-111F wingman fires nothing and keeps the standard load (`f111_unarmed_problems`); and a wing of two from Southampton at the 99,999 lb default load (takeoff, land order, landing at 172 kt (180 or slower), parking, all on the pavement: 0 of 108,923 samples off it). No airfield law was changed for it. The strike scenarios are `ai-strike-f111-*` in lane-flight |
| Tu-26 in a mission (slice T26-9, 2026-11-16) | `ai-tu26-quick-mission-2v2`, `ai-tu26-vs-su27-2v2` | every wing the Tu-26 (the Heavy strike class, the slewed tail gun, six AS-16 on the pylons, an empty bay) 2 v 2: the probe's usual checks hold, every Tu-26 still holds all three rows of two AS-16 (a surface radar missile is refused against an aircraft), and the tail guns shot and hit (189 shots, one hit, 56, 53 and 80 rounds spent in the recorded run; `tu26_gun_fight_problems`); and a Tu-26 wing against two Su-27s, where the probe's usual checks hold whoever wins (the leader jettisons its AS-16 defending) and the tail gunners fire at the Su-27s inside their arcs (`tail_guns_fired_problems`, 2026-12-19: 64 rounds). The strike scenarios are `ai-strike-tu26-*` in lane-flight |
| Tu-26 airfield (slice T26-9, 2026-11-16) | `ai-merged-airfield-tu26-wing2`, `ai-heavy-land-tu26-ukr-a2` | the full Southampton cycle at 70,000 lb of fuel (takeoff, climb-out, land order, approach, final, rollout, taxi, park, touchdown 175 kt or slower, all on the pavement) and the Simferopol landing at 70,000 lb of fuel (touchdown 166 kt, parked at 514 s). Both pass through the B52-9 final law (the Tu-26's taxi throttle floor passes its gate since T26-8's ground fit); the AI cannot land it above about 75,000 lb of fuel (limit, [airfield spec](../spec/ai-airfield.md)) |
| Tu-95 in a mission (slice T95-9, 2026-11-16) | `ai-tu95-quick-mission-2v2`, `ai-tu95-vs-su27-2v2`, `ai-merged-airfield-tu95-wing2` | every wing the Tu-95 (the Heavy strike class, the slewed tail turret, 6 AS-16 in the bay and 10 on the beams) 2 v 2: the probe's usual checks hold, every Tu-95 still holds all sixteen AS-16 and the tail guns shot (263 shots in the recorded run, 230 by 4,800 ticks; `tu95_gun_fight_problems`); a Tu-95 wing against two Su-27s (the probe's usual checks hold whoever wins, and the turret gunners fire at the Su-27s inside their arcs: `tail_guns_fired_problems`, 2026-12-19, 189 rounds); and the full Southampton cycle at full weight (airborne 237.9 s, land order at 300 s, touchdown 175 kt or slower, 0 of 95,848 ground ticks off the pavement, parked at 1,151 s). `ai-heavy-land-tu95-ukr-a2` now demands the pavement too (T95-9's taxi-in stop law: 1,357 ticks off before, none after; parked at 599.9 s, still 90,000 ticks for margin). The strike scenarios are `ai-strike-tu95-*` in lane-flight |
| Su-34 in a mission and at an airfield (slice SU34-9, 2026-11-16) | `ai-su34-quick-mission-2v2`, `ai-su34-vs-su27-2v2`, `ai-merged-airfield-su34-wing2` | every wing the Su-34 (a Fighter-class fighter-bomber: the GSh-301, two AA-11 on the tips, AS-14 and AT-12 that are not air to air) 2 v 2: the probe's usual checks hold, 182 shots in the recorded run, an AA-11 left a tip rail and no actor holds more than four AS-14 or four AT-12 (`su34_air_fight_problems`); then two Su-34s against two Su-27s, where the probe's usual checks hold whoever wins; and the full cycle at Southampton at the default load (83,091 lb: takeoff at 27 s, climb-out, land order, touchdown 132 kt against a 140 kt bound, rollout, taxi, park at 812 s) with all 114,254 ground samples on the pavement. No heavy-class law engages (flaps-up minimum 119.8 kt, `taxi_throttle_floor` 0). The strike scenarios are `ai-strike-su34-*` in lane-flight |
| B-2 Spirit in a mission (slice B2-9, 2026-11-15) | `ai-b2-quick-mission-2v2`, `ai-b2-vs-su27-2v2` | every wing the B-2 (the Heavy strike class, no gun, no air-to-air store, a bay Mk 82 default load) 2 v 2; and a B-2 wing against two Su-27s, where the B-2s hold no gun rounds and nothing but Mk 82 and GBU-27 on their stations and the player's B-2 fires no missile or gun burst (`b2_no_air_to_air_checker`). The AI B-2's landing and ground takeoff are not registered: both crash (docs/formats/aircraft-variety.md, "B-2 ordnance, missions, multiplayer and replay"). The strike scenarios are `ai-strike-b2-*` in lane-flight |
| Random configurations | `ai-fuzz-NNNN` | seeded whole configurations from `tools/battery_scenarios/_ai_fuzz.py` (theater and layout variant, sizes, three aircraft types, skill, mission, separation, geometry, adapter, ground start, orders, threats and faults at random ticks, attack script, 1 to 5 minutes); the first 60 of 400 fixed seeds by default, `TORE_AI_FUZZ=all` for all; `python3 tools/_ai_fuzz_cmd.py SEED` prints a seed's command |
| Creator objectives | `ai-objective-*` | ten group setups (`--probe-group GROUP:CHOICE[:survive]`: free, CAP, targets, protection, self-defense, hold, required survival on either side) at four fight sizes; the debrief's targets, protected aircraft and SUCCESS or FAILURE must match the aircraft left alive ([debrief rules](../spec/debrief.md)) |
| Order drills | `ai-orders-cycle-*` | the four player wing orders cycled twelve times through a fight, in the air and after a ground start; every order must be answered |
| Damaged aircraft | `ai-damaged-*` | twelve recovery faults, each with hits or gunfire and a second fault, for 20 minutes under weapons hold |
| Surface units | `surface-*` | `surface-resolve-all` runs `--surface-dump --all`: all 124 offered ground target templates at every defense level with three seeds, each base layout and each template in its scene at heavy defenses. Template objects, `<sam>` and `<aaa>` slots, targets at heavy and at none, and base-layout SAM and AAA by side must equal the retail survey; light and moderate must man 25 and 60 percent of the slots within 3 points; a second run must repeat every digest ([surface defenses](../spec/surface-defenses.md)). Until the import keeps the templates, the dump reads them from the retail media (`TORE_GAME_DIR`, the remembered source or the `gameassets` link). `surface-class-sweep` runs `--surface-dump --classes`: every moved unit, added truck and added radar of every template (20 seeds) and base layout stands on land (ships on water). `surface-relocate-sweep` runs `--surface-dump --sweep`: every offered template placed at heavy defenses with seeds 1 to 20; every placement passes the site rules, the anchored templates are exactly the expected 34 and never move, at least 60 percent of the others relocate, batteries keep their caps and every manned slot and template battery has a truck 200 to 400 ft away, each base layout forms its expected SA-2, SA-3, SA-6 and HAWK batteries, and a second run repeats the digests. `surface-area-sweep` runs `--surface-dump --area-sweep --seeds 2` (B23): the enemy area defenses of a mission with no ground target in all 16 theaters at light, moderate and heavy; every unit keeps the area rules (Red's side, level land off the sea, 2,000 ft from layout objects, 1 nm from runways), every theater but the Kurils stands every site of its rolled counts (ten slots a kind at 25, 60 or 100 percent, nr-b23b), and a second run repeats the digests. `surface-area-engage` flies `--surface-trace UKR --area --defenses 3 3 --surface-seed 1 --unit 0x5f000000` past the first area site at 4,000 ft and expects it to launch. `surface-area-resupply` (nr-b23b) drains the first area SAM unit (`--defenses 0 3 --drain`) with the aircraft out of reach: its supply truck rearms it within the run, and with the truck killed at the start (`--kill-truck-at 0`) it does not ([area defenses](../spec/surface-defenses.md#area-defenses)). `surface-start-placement` runs `--surface-dump --starts`: per theater with a 50 nm enemy distance, Red starts within 5 nm of the target, Blue 50 nm from Red toward its side and heading at the target, both on the map. `surface-ucol-moving` and `surface-cargo-sailing` run `--surface-drive THEATER STEM [--at SECONDS,...] [--kill ORDINAL@SECONDS] [--surface-only]`, which builds the mission and steps the world (or just the surface movement) and prints where each routed unit is: the nine `~QUCOL` tanks within 450 ft of their route at 60 and 600 s at 50 ft/s, standing exactly on the last point by 1,300 s, one tank destroyed at 100 s stopped where it died; the three `~QTCARGO` cargo ships at 16 ft/s heading 225 degrees on the water, all on the common end point by 6,500 s ([movement](../spec/surface-defenses.md#movement)) `surface-parked-aircraft` runs `--surface-parked THEATER STEM [--strike ORDINAL:bomb\|maverick\|gun]`, which lists every parked aircraft and puts the player's rounds on chosen ones (the bomb released from the same 45 degree dive pass): on `~QLFFAIR` the nine aircraft stand gear down as surface-role targets on the ground, the five Super Etendards are the targets, a Maverick's seeker locks one, and a Mk 82, a Maverick and a gun burst each destroy one with damage by section, an aircraft explosion, a scorch, a 15 minute fire, no fragment (the aircraft stays a burnt hulk, which `--art` shows the scenery drawing: a destroyed parked aircraft never draws nothing, nr-fx2) and a Fighter-row kill, none of them inside another object's weapon contact (the airfield meets weapons at its pavement); on `~QUSTRIP` the parked MiG-29 does the same unsheltered and a MiG-25 takes left-wing damage; the eight `~QFFLT` aircraft stand on the Clemenceau's deck at 89 ft and the four `~QBFLT` Yak-141s stay out ([parked aircraft](../spec/surface-defenses.md#parked-aircraft)). `surface-objective-destroy` and `surface-objective-protect` run `--surface-objective THEATER STEM [--redfor] [--kill-friendly]`: a scripted pass at the target's defenses with the player invulnerable, then Mk 82s released onto every target as a 45 degree dive at 450 kt would release them 1,000 ft above it (on the bomb equation, aimed ahead of a moving target). On `~QUCOL` the three flagged tanks read "Destroyed 0 of 3 targets" and then "Destroyed the 3 targets" (SUCCESS), the debrief's SAM and AAA rows count the column's fire and the Tank row the three kills; on `~QLFFAIR` the five parked Super Etendards are targets and count in the Fighter row; on `~QIRRETR` one friendly unit that is not a target is destroyed too, so every target is down yet the mission fails with one friendly-fire kill; the protect run seats the human in the first enemy plane of a multiplayer mission, where the same tanks are "Protected the 3 friendly objectives" (not shot at) and fall to "Protected 0 of 3" when a Blue plane destroys them ([objectives](../spec/surface-defenses.md#objectives-scoring-and-debrief)). `surface-runway-stays` runs `--surface-objective UKR QUSTRIP --runway-art`, redrawn and with `--retail-airfields`: the Mk 82s on the airstrip's buildings bring the template's 750 hit point `STRIP.OT` down with their splash, and the runway is still drawn, the redrawn one (B14) and the retail shape (B15). `surface-city-fires` runs `--city-fires UKR X,Z,RADIUS` (nr-fx2): the fill's buildings within 6,000 ft of Town 1's centre knocked flat, and then all of Town 1's: every flattened building burns (no cap), a frame draws at most the nearest 1,024 fire sprites and 32 smoke columns of 38 puffs, and its CPU time stays under 20 ms in a debug build; the fires' look is [here](../spec/surface-defenses.md#city-fill-buildings). `surface-wrecks-burn` also checks that a building's or fixed object's fire is a whole-mission one and a vehicle's 15 minutes. `surface-grounding` runs `--surface-dump --grounding`, the grounding audit: every OT, NT and PT stood on flat ground and drawn through the scenery's own code (faces, hit box, a man's sprites or cards at 300 ft and boosted at 6,000 ft) stands on the bottom of its shape within 0.05 ft, no problem lines (FACTD lifted 42.7 ft, HANGR 26.7 ft, FACT1 162.7 ft, the airfield squad TROOPS 3.3 ft, the GCI radar 18.7 ft, including its antenna frame), that bottom agrees with its F2 ground offset within 3 ft, and bridges, roads and ships are not lifted (B13 and slice GROUND, [grounding](../formats/objects-and-shapes.md#grounding-every-object-stands-on-the-bottom-of-its-shape)). `surface-battle-survey` runs `--surface-battle --survey`: every base layout and offered template at heavy defenses, seed 1, built without the Quick Mission front line, must stand no opposing pair within a weapon's reach (retail never does). `surface-flak-team` (nr-flak2) runs `--flak-pass TVIET QTSTRG --defenses 3 0 --solo-team`, which flies a flight of two or four on a scripted line over the storage template's four-gun flak team or a lone gun: a four-ship heading in is engaged (heading-in), every member draws fire with the lead under 40 percent of the shells and alive, each gun's opening barrage is 8 shells 0.75 s apart and spread round the flight, and every flak knock a quarter of a 100-point warhead's; eight aircraft (`--second 4`) grazing the team 48,300 ft to the side with one in reach draw none, and 46,000 ft to the side with two in reach (a quarter) are engaged; a four-ship 45,500 ft to the side with one member in reach (a quarter, under the minimum of two) draws none; two players in seats both draw fire; a lone KS-19 fires ([flak teams](../spec/surface-defenses.md#flak-teams), [measurements](../baselines/flak-teams.md)). `surface-battle-column` and `surface-battle-fleet` run `--surface-battle THEATER STEM --blue ORDINALS --no-front --twice`, test missions that hand template units to Blue with the player parked: four `~QUCOL` tanks against the other five and the template's Red sites (both sides engage, halt, hit and kill, only tanks' guns and the land AAA guns aim at the ground, a Blue tank also fires at a Red site, and an AAA gun fires at a Blue tank), and the `~QBFLT` Kiev and a Krivak against the Saranchas (only SS-N-9s fire, only at the two ships, and sink them); every shot is between the sides and both runs must end in the same state ([surface against surface](../spec/surface-defenses.md#surface-against-surface)). `surface-battle-front` runs `--surface-battle UKR QUCOL --twice`, the Quick Mission as the game builds it: the front line's four Blue and four Red units engage, hit and kill, an AAA gun fires at the ground, every shot is between front units (nothing of the template's reaches them), and both runs end alike. `surface-battle-front-survey` runs `--surface-battle --front-survey --seeds 1`: each offered target with its front line stands four and four, 8 or more pairs in sight and reach, the nearest pair within 3,600 ft, the front 3.5 nm or more from the targets, in at least 80 percent of the targets ([the front line](../spec/surface-defenses.md#the-front-line)) |
| Air-to-ground pages | `a2g-*` | `a2g-ag-radar` and `a2g-flir` run `--a2g-radar THEATER STEM [--aircraft ID] [--page ag\|ir\|harm] [--designate next\|previous\|visual\|nearest] [--airfield ID\|nearest-ai] [--look-at-ai] [--render OUT.png]`, a scripted level pass at a ground target that selects the page through the player's own controls and prints the page's list and the selection. Over `~QUCOL` an F/A-18D's A-G page shows the moving tanks as dots with the air radar off, T designates the nearest tank and the target window names it, a fighter in free flight never shows and one in an airfield sequence shows as a square, and over the defended column SAM and AAA units are the X. An AV-8B's IR page lists all nine tanks within 4.97 nmi, T designates the nearest, and fog cuts the infrared range to a tenth ([air-to-ground](../spec/air-to-ground.md#the-air-to-ground-radar)) |
| Crosswind landings (2026-12-21) | `ai-land-crosswind-{f18,b52}-ukr-a2` | an F/A-18 and a B-52 sent home to Simferopol across a 20 ft/s crosswind (`TORE_WIND=90,20`): no go-around, and the probe's `WHEELS ON` line (the last airborne tick) within 2 degrees of the runway's course and 12 ft/s sideways, the landing's rudder having taken the crab out ([the landing's rudder](../spec/ai-airfield.md#the-landings-rudder-2026-12-21)) |

## What is checked

Every tick of every probe, `crates/tore-app/src/probe_invariants.rs` reads the
mission (it never writes to it, so the probe's output and checksum are
unchanged) and prints an `AI probe anomaly:` line the first time an aircraft:

- is alive with zero hit points, or alive and more than 20 ft under the ground;
- is outside the terrain, faster than about 2,400 kt or above 120,000 ft;
- is labelled Destroyed while alive, or anything else two ticks after dying;
- is a settled (grounded or burst) wreck that still moves;
- fires, spends ammunition or releases decoys after it died;
- gains ammunition or decoys;
- hangs in the air below 30 kt for 10 s, is frozen for 2 s, or turns faster
  than 40 degrees a second for 30 s;
- flips its activity 30 times, or its pitch stick 60 times, in 3 seconds;
- dies within 60 ft of another aircraft (a mid-air collision);
- fires a round from a slewed gun (the B-52's, Tu-26's and Tu-95's turrets)
  more than 4 degrees outside the mount's arcs, or at a target more than
  25 degrees outside them (`tail gun fired out of arc`, 2026-12-19; the target
  is the turret gunner's, and its lead point, not the target, is what must be
  in the arcs). A probe in
  which a tail gun fired closes with `AI probe slewed guns: rounds=N
  with_target=N out_of_arc=N`.

It closes with `AI probe invariants:` and the peak heading rate, bank rate,
speed and altitude. The lane's `check=` functions (`tools/battery_scenarios/ai.py`,
tested by `tools/test_battery_ai.py`) then fail a run on any anomaly, and also
when: the final actor list disagrees with the destroyed and ejection events;
the debrief credits the player with fewer kills than the combat counted; a free
mission's objective count differs from the enemies lost; any launch is dropped;
an aircraft flew into the ground with no weapon hit, ejection or fault; a
ground start leaves a hazard open, a wingman never takes off or (for the pair)
never lands; or the same radio line repeats three times in five seconds.

The scripted player leads the wing, and a probe that orders the wing to land
(`ai-ground-land-selected-*`, `ai-ils-terrain-*`) requires a living leader: the
order must be accepted, the pair must land, and a scripted player that has
crashed is reported, never excused (a crashed leader would hand the wing to its
next member and get "you are not leading your wing"). The probes with no enemy
near (`ai-takeoff-*`, the bug-out and land-pair probes) also require the player
to end alive. The player cruises on along the runway heading, so a land-pair
probe ends before that heading reaches the theater's own enemy defenses: from
Kimpo (`ai-theater-nsk-land-pair`) a Redfor SA-6 and ZSU-23 stand 71 nm north,
so that probe runs 540 s, not 900 s (`LAND_PAIR_TICKS` in
`tools/battery_scenarios/ai.py`).

A probe that needs a lost player (`lost-lead-*`) loses it on purpose with
`--probe-lose-player TICK`, which crashes the scripted player's aircraft at that
tick (test harness only). Then lead succession applies: the order is refused with
"you are not leading your wing", and the AI that takes the lead flies a
[mission of opportunity](../spec/ai.md#mission-of-opportunity-after-a-lost-human-leader)
(John, 2026-09-30). With no enemy and no route the new lead must print
`mission of opportunity: ... returning to base (no enemy position known)` and
land at its home runway, and the landing checks apply as for a living player
(no aircraft may leave the map). In any ground start, a wingman still waiting
to take off when its wing goes home stays parked, and the takeoff check excuses
it.

**The scripted pilot** (`ProbePilot` in `crates/tore-app/src/main.rs`, a `fitted`
test harness, agent decision 2026-09-23 and 2026-09-30) flies the takeoff and
climb-out the way the AI's own departure does, so every aircraft from every
ground start reaches a safe cruise. Rolling, it holds the runway line (rudder
only if it is more than 2 degrees off the runway heading or 15 ft off the line,
so a roll that stays true is untouched). At 50 ft it raises the gear, and the
flaps once the speed is 1.05 times the clean wing's 1 G minimum (the A-4E and
Su-25 hold them a couple of seconds). In the climb it holds 10 degrees nose-up
but eases toward level flight as its speed falls from 1.12 to 1.02 times the
aircraft's own 1 G minimum for its current flaps (`State::minimum_level_speed`),
and raises the nose, up to 25 degrees, to clear the highest ground within 45 s
ahead by 500 ft. It levels off (autopilot on) at 3,000 ft above the ground once
it is 1,000 ft over that ground, and in the cruise it hands back to the climb,
at full power, if the ground ahead rises to within 600 ft of its altitude. What
went wrong before, by cause:

| Symptom | Cause |
| --- | --- |
| The player flew into a hill 40 to 60 s after takeoff (UKR 6 and 12, the home probe) or 18 minutes into a long cruise (the full landing probe) | The pilot held 10 degrees and then the autopilot's altitude and never looked at the terrain; the hills ahead rise more than it climbs |
| The player left the runway and hit high ground at the end of the runway 11 s after starting (KURILE 3) | The roll had no rudder and the mission's wind turned it 20 degrees off the runway, 350 ft off the line, before it was airborne (with `TORE_WIND=0,0` it holds the runway) |
| Every scripted takeoff at Simferopol flew about 8 degrees off the runway heading before P5 | The same wind on the same unsteered roll, where nothing was in the way; the leader now flies the runway heading |

The Simferopol crash of the older record (16.8 s after takeoff, 85 ft) does not
happen on this base: the fitted stall speeds (P1) removed it. Turbulence was not
the cause (`TORE_TURBULENCE=0` changed nothing).

## Bugs found and fixed

| Symptom | Cause | Fix |
| --- | --- | --- |
| A mission stopped with "invalid AI input: decoy percentages exceed 100" when an AI aircraft dropped a flare at certain missiles (Su-25 or F-22N against MiG-21s) | The imported chaff/flare chance of some missiles is above 100; the AI decoy roll rejected it, and the error ended the mission. The player's own dispensers already treated it as 100 | `d7143e3`: the AI path clamps to 100 too |
| An enemy wingman left a fight for good, following its damaged leader in to land, and kept landing after the leader ejected | The wing-abort rule counted a missing (dead) leader as "still landing" | `21a1d5d`: a destroyed leader is neither landing nor on the ground, so the wingman returns to free flight |
| Undamaged AI aircraft flew into the ground at full G while still turning toward a target (about one run in forty) | The input-only controller kept asking for up to 75 degrees of bank while the terrain floor asked for a climb, so almost no lift went into climbing | `c147085`: below the terrain floor the wings come level (fitted) |
| An undamaged AI fighter eased into a rising hillside at 2 G | The pitch loop closed the terrain floor's demand over 3 seconds | `2a4cc9b`: below the floor the pitch error closes over 1 second (fitted) |
| A wingman under missile attack switched between missile defense and formation flying on every tick for seconds (68 stick reversals in 2 s) and did neither | A seen missile's "incoming" judgment (closest approach within 1,000 ft) had no memory; the aircraft's own reaction moved the answer across the limit each tick | `8c46b58`: once incoming, a missile still in sight stays incoming for the existing 2-second grace (fitted). The RWR shares this and no longer flickers |

| Two wingmen breaking out of formation at the same time turned into each other and collided (`ai-mission-hold-10v10`, `ai-mission-self-defense-10v10`) | Each scored its escape assuming the other would fly straight on; and for two aircraft already 50 ft apart every heading away scored the same, so straight ahead won | `b43c9b3`: a lower-ID aircraft that is itself breaking out is predicted along its chosen escape (repositioning aircraft already yield to lower IDs this way), and an aircraft already within 220 ft is scored on clearance from 2 s ahead (both fitted, in the AI spec). The formation diving-reversal test still passes |
| The in-flight activity line kept saying "Friendly 1-2: Defending" for an aircraft destroyed a moment later | Changes inside the line's 2-second interval were dropped, including "Destroyed" | `04b0657`: a later change of the aircraft the line already names is posted as soon as the interval allows |

| A wingman flipped from missile defense to its previous task and straight back when a radar warning lapsed and it could see the missile | The first visual sample cannot judge a missile's motion, so the threat vanished for one tick; and round one's sticky "was aimed at us" memory made a passing missile a stale threat again the moment it left sight | `1c5f013`: a missile warned of as aimed at the aircraft last tick counts as incoming at the switch to eyesight, and seen missiles are judged afresh (fitted) |
| A fighter at the edge of its missile's zone swapped between the missile tactic and gun tracking every few ticks for seconds (30 activity changes in 3 s) | Its own stick input moved the body-relative zone test each time; the motion ignored B42's two-second "no suitable station" retry that the weapon service already honours | `6e81213`: once no store resolves, gun tracking holds until the retry ends (spec-derived from B42, recorded in the AI spec; `ai-regress-envelope-edge-flap`) |

| Shooting down an enemy group whose own side required it to survive failed the player's mission (Destroy 5 of 5, Protect 0 of 5, FAILURE) | The debrief counted every "must survive" group as the player's friendly objective, enemy groups included | `e146788`: only the player's side becomes friendly objectives, as the debrief spec says |

### Sixth round: John's decisions (bb2, 2026-09-29)

John answered the decision list. Each change below is a new behaviour he
requested on 2026-09-29, recorded as opinionated in the spec; the numbers are
agent decisions (see "Agent decisions to review" below).

| Decision | Change | Commit |
| --- | --- | --- |
| 12, spawns inside terrain | Airborne Quick Mission groups start at the higher of 5,000 ft MSL and 1,000 ft above their own ground ([Quick Mission](../spec/quick-mission-menu.md)). A scan of all 16 base theaters, airborne and ground starts at airports 1 to 3, and separations 5, 20, 50 and 100 nm (256 starts, 15 v 15) found no aircraft starting under the ground | `219f981` |
| 10, land order on the ground | A wingman still parked or taking off answers unable and stays in its departure; "Land at Simferopol: N landing" counts only airborne aircraft ("M unable, still on the ground or taking off"). After takeoff it joins the formation as usual ([AI airfield](../spec/ai-airfield.md)) | `042662f` |
| 7 and 14, terrain look-ahead | B44 looks six seconds of travel ahead (never less than 1,000 ft) at up to twelve points and asks for the climb that clears that ground; six seconds is derived in the [AI spec](../spec/ai.md#b44-steering-execution-and-pursuit-lead) from the worst case met. The intercept rule (decision 14) is unchanged: with the longer look-ahead the far-behind wingman at Krasnodar climbs over the hills | `92c6a5a` |
| 4, leaderless wingmen | The next wingman in order leads and the others close up on it; a wingman following the lost leader in to land stops. No radio call: the retail call needs a living previous leader ([leader succession](../spec/ai.md#leader-succession)) | `7366700` |
| 9, deconfliction | Aircraft flying on their own (not in a formation procedure, not defending, not in an airfield sequence) predict closest approach against every airborne aircraft and hold a heading 30 degrees away, right when head-on, until 3 s after the conflict ([traffic avoidance](../spec/ai.md#traffic-avoidance)). Mid-air collisions over the 126 fight, mission, big-fight and objective scenarios: 15 before, 2 after; no activity-flapping anomaly; a 15 v 15 probe runs in the same time (26 s either way) | `39e7590` |
| 5 in part, after the fight | Once a side has seen hostile aircraft and none is alive, its AI wings land at their home runway, or the leader flies back to its launch point and holds there when there is none ([return to base](../spec/ai.md#return-to-base-when-the-mission-is-over)); scenario `ai-rtb-after-win` | `475cafc` |
| 8, decoyed missile still kills | Unchanged by decision: the kill credit stays as the debrief spec says | none |

| Symptom | Cause | Fix |
| --- | --- | --- |
| Returning to base, fuelled F/A-18Ds sank at 75 ft/s at idle with the speedbrake out (a 17 degree descent against the 7 degrees commanded) and touched down on grass 2,500 ft short of Simferopol (`ai-long-1v1`, `ai-long-5v5`) | Inside the 1 G envelope the AI's positive G limit was 1 G divided by the loading, 0.77 G, although the hybrid model keeps 1 G there and ramps higher, so no pitch request could hold the path; and the final speed, 1.1 times the minimum (94 kt), left no lift in hand. The go-around came at 199 ft, too late | `06b8017`: the AI G limit is never below the model's own; the final flies no slower than the speed with 1.3 G of loaded lift (137 kt here), the speedbrake stays closed below the path, and a final 150 ft below its path above 100 ft goes around (all fitted, in the airfield spec). The same F/A-18D now tracks the path within 30 ft and lands. A damaged MiG-21 (`ai-damaged-fault21-*`) that used to go around 16 times in 20 minutes now lands at 1,000 s and is taxiing in at the end, which the scenario check now accepts |
| Four MiG-21s firing long bursts threw away 29 of their 624 cannon rounds as dropped launches (`ai-fuzz-0317`) | No more than 256 rounds could be in flight at once, and one AI gun's queued rounds were held to the same number | `b055a871`: the cap is 5,000 (John, 2026-10-09); `ai-guns-mig21-pack` flies the same fight ([baseline](../baselines/projectile-cap-2026-10-09.md)) |

Supporting commit: `17144d1` adds the per-tick checks and the lane's scenarios.

### Golden fingerprints

The terrain and incoming-missile fixes change behaviour, so three golden
fingerprints (compared on Apple silicon only) will fail there until their
values are updated from the macOS CI log: `ai/mission-engagement`,
`combat/guided-missiles` and `combat/player-countermeasures`. On Linux, after
the merge with the menus lane (whose stores fix also moves
`combat/guided-missiles`) and the third round's threat and weapon-retry fixes,
the totals are `0xfc8ffd6c7bdf65e9`, `0x614fbe4f273d1e9b` and
`0x7bdb41a533c2ec1b` (macOS values may differ in the last bits). The
formation and activity-line fixes move none. They were not
edited here.

### Recording summary churn flags (third round, 2026-09-29)

The replay lane's recording summaries flagged `ai_flipping` 89 times,
`track_lost_early` 69 times (48 on its first count) and `control_oscillation`
6 times on its recordings. Classified on the lane's own fight recordings:

- **`track_lost_early`: every one was a missile decoyed by chaff or flares**
  within 2 s of launch, an intended outcome (the decoy rule in
  [countermeasures](../spec/countermeasures.md)) already shown in the shot
  table. The summary rule was wrong; `0ba94aa` stops counting decoys.
- **`ai_flipping`: about two thirds were a dogfight's ordinary progression**
  (pursue, fire with a one-tick Attacking, defend, resume): six changes in
  5 to 10 s. The rest were real: decisions swapping every few ticks (the two
  AI fixes above). `0ba94aa` narrows the window from 10 s to 2 s, which still
  catches every real case (six changes in 0.1 to 1.6 s).
- **`control_oscillation`** came with the defense flips and mostly went with
  them.

Re-recording the replay lane's 84 recording scenarios with all fixes and the
new rule: `ai_flipping` 1 (a furball with three missiles in two seconds,
reasonable transitions), `track_lost_early` 0, `control_oscillation` 2 (one
aircraft pulling at its G limit in pursuit, both recordings of the same run).
The rule alone, on the old recordings, gives 20, 0 and 6.

Still open: a fighter whose chosen store alternates between its gun and a
missile (not "no store") can still swap maneuvers every few ticks
(`ai-pair-a4e-vs-mig29`, Enemy 1-2 at 48 s). B42 gives a retry only for "no
suitable station", so a hold here would be a new rule.

## Found, not fixed

**Aircraft spawned inside mountains (fourth round).** Fixed in the sixth
round (`219f981`, see above). In a ground start at Jixian (Vladivostok,
airport 2) or Bahawalpur (South Asia, airport 2) with the enemy 50 nm away,
the enemy group started at the chosen 5,000 ft over ground up to 6,856 ft high
and was destroyed at 0.0 s (fuzz seed 100). The probe still reports `AI probe
UNDERGROUND start` should it happen again.

**AI aircraft collide in the air.** Before the sixth round, 15 of 126 fight,
mission, big-fight and objective scenarios showed a mid-air collision, all
between aircraft that fly no formation (two searching leaders on converging
courses in `ai-fight-1v15-noattack`, leaderless wingmen meeting at the same
last-seen point in `ai-fight-1v5-default`). With traffic avoidance two remain:

- `ai-fight-15v15-noattack`: Enemy 2-5 and Enemy 3-4 at 35.7 s (two wings in
  a furball).
- `ai-fight-3v3-default`: Enemy 1-1 and its wingman Enemy 1-3 at 22.9 s.
  Both had been released to engage (neither is in the formation trace) and
  both had been defending against missiles since 5.7 and 8.0 s (32 decoys
  used); avoidance never overrides missile defense, which is the likely
  reason. Not confirmed tick by tick.

The lane reports these as `mid-air collision` anomalies but does not fail on
them (see `KNOWN_ANOMALIES` in the scenario file).

## Known failures

The sixth round's six-second terrain look-ahead ended the supersonic
low-level class: `ai-big-a4e-vs-f22n-researched`, `ai-big-x31-vs-faxx-researched`,
`ai-long-15v15`, `ai-takeoff-nsk-a5-f22`, `-f22n` and `-faxx`,
`ai-known-f22-leader-wingman-ukr3`, fuzz seeds 14, 32 and 53 and
`ai-damaged-fault04-hit` and `-gun` now pass, and their markers are gone.

- `ai-theater-cub-takeoff-a1` (Key West, near the north edge): the airborne
  friendly wing starts on the runway heading, north, has no route and leaves
  the map after 163 s while the enemy is still alive (item 5 below).
- `ai-theater-vla-takeoff-a6` (Spassk Dalniy, near the north edge; the first
  Blue field in Vladivostok since slice AL1, when the Redfor airports 1 to 5
  left the Blue ground starts): the same, the airborne friendly wing 2 leaves
  the map after 156 s (item 5 below).
- Activity flapping and pitch-stick oscillation at a weapon's envelope edge,
  and mid-air collisions, are reported but allowed (see above and below);
  regression scenarios check strictly.
- `ai-probe-bombers` (2026-12-19): in the rear cases of the B-52, Tu-26 and
  Tu-95 (36 of the 252), the tail-gunning bomber switches between Attacking
  and Acquiring every few ticks from about 1.1 s on (`activity flapping`, 30
  changes in 3 s). It waits on the tail-gun AI work; the scenario allows it
  through `KNOWN_MATRIX_ANOMALIES` in `tools/battery_scenarios/ai.py` and
  fails once no case shows it, so the entry is removed then.
  Update B21 (2026-12-19): the bomber pilot (retail B.AI, [AI spec B21](../spec/ai.md))
  ended it (114 flapping cases to 0), so the entry is removed and the group has
  no known anomaly.

## Needs a decision

Behaviour the specs do not define, with the evidence. John answered items 4,
5 (in part), 7, 8, 9, 10, 12 and 14 on 2026-09-29; they are listed here for the
record with what changed (see "Sixth round" above).

1. **Dithering between gun and missile.** Fixed in the fifth round from B13
   (timed motions run to their deadline); left here for the record.
2. **Notch side on a head-on shot.** Resolved by the fitted
   [missile defense policy](../spec/ai.md#missile-defense-flown-by-ai): the side
   stays committed unless terrain makes it unsafe and the other side safe.
3. **Missile defense that dives and turns at once.** Resolved by positive-G
   defensive steering with a shallow descent and terrain recovery. The headless
   `ai-regress-missile-positive-g-standard` and `-hybrid` scenarios fly an
   AIM-9M tail shot against an Ace and check positive G, at least 20 degrees of
   heading change, stable beam requests and no wrong-class devices.
   `ai-regress-missile-head-on-break` also checks that a missile directly ahead
   produces a hard crossing break instead of a straightening command. The
   `ai-regress-missile-bank-low-{standard,hybrid}` cases check bank at 3,000 ft;
   `ai-regress-missile-chaff-{novice,average}` requires chaff during the notch,
   before the break. `ai-regress-missile-pull-*` requires useful G within 1.25 s
   of turn entry at every skill. `ai-regress-missile-radar-memory-*` checks AIM-7
   break continuity and zero flares across ranges and aspects.
   These checks use traces and release timing, not hit rates:
   the current study repeats its fixed decoy stream across seeds. The unit
   tests cover skill limits, the 1.3x Ace/Novice turn requirement, phase sequencing,
   terrain, opening-range confirmation, classification across gaps, the second
   missile reserve and return to ordinary control. A missing motion estimate
   alone is not passage. Missile flight and decoy outcomes are separate.
4. **Leaderless wingmen after a fight.** Changed (John, 2026-09-29): leader
   succession (`7366700`), and after the fight the wing returns to base
   (`475cafc`). Later (John, 2026-09-29): in the multiplayer work this succession was replaced by
   multiplayer's lead succession ([lead succession](../ARCHITECTURE.md#lead-succession)).
5. **Aircraft with no route leave the map.** Changed in part (John,
   2026-09-29): once no hostile aircraft remains, wings go home and land, or
   fly back to their launch point and hold (`475cafc`). While hostile aircraft
   remain, an aircraft with no route still holds its heading (B48): the hold
   mission (`ai-long-hold-4v4`, about 16 minutes) and the friendly wing on a
   Key West ground start (163 s) still leave the map. A map-edge rule for AI
   is still open.
6. **Landing over hills.** A wing ordered to land at Simferopol flies the
   approach gates south of the field over rising ground. The fitted terrain
   correction holds the current heading, so an aircraft that just passed a gate
   flies on away from the field for about a minute; each approach takes about
   400 s, taxiing to parking another 330 s, and a wing of four needs more than
   30 minutes. Meanwhile a ground-started wingman still waiting cannot take off,
   because the runway gate stays closed while anyone flies the gates.
   Since 2026-09-29 AI approaches fly the player's 3 degree ILS path (John's
   decision): over the 16 theaters' landing pairs the time from approach to
   touchdown barely moved (median 300 s before, 296 s after), because the
   gates keep their distances and the track length dominates.
7. **Fast low flight and the terrain look-ahead.** Changed (John,
   2026-09-29): a six-second speed-scaled look-ahead (`92c6a5a`).
8. **A decoyed missile still kills.** Unchanged by decision (John,
   2026-09-29): the kill credit follows the [debrief spec](../spec/debrief.md).
9. **Deconfliction outside formation.** Changed (John, 2026-09-29): traffic
   avoidance (`39e7590`).
10. **"Land at selected airport" for an aircraft still on the ground.**
    Changed (John, 2026-09-29): it answers unable and stays in its departure
    (`042662f`).
11. **Short strips.** Changed (John, 2026-09-30): the 22 airstrips of about
    1,074 ft are no ground start and leave the in-flight airport list (see
    "Short strips" below). The two theater takeoffs that started on one
    (`ai-theater-apa-takeoff-a3`, `ai-theater-lfa-takeoff-a3`) now start on the
    next airport that is not (`-a7`, `-a4`), and the eight fuzz seeds that
    started on one (89, 149, 180, 296, 309, 316, 338, 399) start on that
    airport too, so their known-failure markers are gone.
12. **Airborne starts inside the terrain.** Changed (John, 2026-09-29): raised
    to at least 5,000 ft MSL and 1,000 ft above the ground (`219f981`).
13. **Slow damaged approaches.** A damaged Rafale recovering at 158 kt spent
    12 minutes flying the approach over the hills south of Simferopol, went
    around once and was still approaching after 20 minutes (`ai-damaged-*`,
    fuel leak and control faults); same cause as item 6.
14. **A wingman far behind and below its leader.** Answered by item 7 (John,
    2026-09-29): the intercept rule is unchanged; the longer look-ahead keeps
    the wingman over the hills.

### Agent decisions to review (sixth round)

The numbers and edges of John's new behaviours are agent decisions, recorded
as such in the specs:

- **Look-ahead:** six seconds of travel, twelve samples at most, 1,000 ft
  apart at least; the derivation is in the AI spec.
- **Traffic avoidance:** 6 s horizon, 300 ft plus half a second of closing
  speed, 150 ft against the aircraft it is attacking, a fixed 30 degree
  heading change, head-on within 20 degrees, held 3 s after the conflict and only while the
  aircraft that set it is still a conflict (B4b, 2026-10-06).
  Formation wingmen are left to their slots, and missile defense always wins,
  so two aircraft defending at once can still collide (likely the 3 v 3 case
  above).
- **Return to base:** triggered by hostile aircraft only, because the AI's
  objectives (patrol, intercept, escort) are air objectives and the AI mission
  sees no ground targets. A wing led by the player never goes home on its own,
  since the player's ground objectives may still be open. A mission with no
  hostile aircraft at all never ends this way. Without a home runway the
  leader "holds" by flying the return-to-base heading back over its launch
  point every few miles (a figure-of-eight rather than a racetrack); no
  scenario in the lane has a wing without a home runway, so this is covered
  by a unit test only.
- **Leader succession:** a wingman following the lost leader in to land in
  the early approach stops, as the wing abort does.
- **Land order on the ground:** "taking off" counts as on the ground until the
  departure sequence ends.

## Needs a human eye or ear

- The in-flight AI activity line and target-window activity during the
  envelope-edge dithering above, and after deaths (now fixed to catch up).
- Radio chatter volume in 10 v 10 and larger fights (the probe prints only the
  first 40 lines heard; none repeated, none spoken by a dead pilot).
- How the formation and missile-defense changes look in the cockpit view.
- Every aircraft that lands at Simferopol and taxis clear leaves the pavement
  for about 25 seconds at the same runway-exit corner (x 1,106,135, z 593,076),
  creeping at 3 kt while it turns (the fitted creep turn that replaces the
  retail stopped pivot), then rejoins the taxiway. The probe reports and then
  clears an "off landable surface" hazard there; worth a look in the viewer.

## What was not run

Windowed captures (this lane is headless only), theater layout variants
(the `~` maps; only the 16 base theaters), Windows and macOS, and a retail
comparison.

### Short strips (aircraft pass, 2026-09-30)

John decided that the 22 airstrips of about 1,074 ft are no ground start and
leave the in-flight airport list ([rule](../spec/airports.md#short-strips), item
11 above). What the lane does about it:

- `tools/battery_scenarios/_strips.py` lists each theater's short strips (from
  `TORE_AIRPORT_PROBE=1 tore-app --quick-mission --snapshot X.ppm --theater CODE`,
  which prints `airport runway: ... short_strip=` for every runway) and
  `ground_airport(theater, n)` moves a ground start to the next airport that is
  not one. The AI probe's `--ground-start N` refused a short strip until
  2026-10-11; since John's STOL decision ([STOL runways](../spec/airports.md#stol-runways))
  it starts there, but a conventional AI wing cannot take off from 1,074 ft,
  so a scenario or fuzz seed still must not name one.
- `ai-theater-apa-takeoff-a3` and `ai-theater-lfa-takeoff-a3` are now
  `ai-theater-apa-takeoff-a7` (Chitre, 7,246 ft) and
  `ai-theater-lfa-takeoff-a4` (Walker Creek, 7,246 ft). Their known-failure markers are gone.
- The fuzz seeds that drew a ground start on a strip (89, 113, 149, 180, 296, 309,
  316, 338, 399; all in Panama or the Falklands) keep every other draw and start
  on the next long airport. The eight marked as known failures now pass and are
  unmarked; 113 passed before and still does.
- A unit test (`tools/test_battery_ai.py`, `ShortStripTests`) checks that no AI
  scenario and none of the 400 fuzz seeds starts on a short strip.

### AI on the pavement (redrawn airports, 2026-10-11)

John asked that the AI taxi on taxiways, not grass (slice CL-AP). Every AI
probe now counts an AI aircraft on its wheels in an airfield phase at a
redrawn airport and off its drawn pavement as an `off the pavement`
anomaly, which fails the scenario like any other (it is not a known
anomaly). `--probe-pavement` adds the closing count line
`AI probe pavement: ground_samples=N off_pavement=M` and `--probe-track FILE`
the tracks `--airfield-audit --track` draws
([audit](../formats/redrawn-airports.md#audit)).

The `ai-airfield-taxi-*` scenarios fly a ground start, takeoff, land order
and taxi to parking with `--probe-pavement` and require 0 off-pavement
ticks, a nonzero ground count and every landing AI aircraft `Parked`: a
wing of four at L'viv (UKR 8, the STRIP plan, land order at 200 s so all
three wingmen land), the paired tiles Southampton1 (FRA 24, the joined
STRIP5A runway), El-Nakab1 (EGY 22, STRIP3A) and Runway 18 (NSK 18, the
joined STRIP6A runway, F-16Cs), and the lone tiles `~VLAF` 1 (STRIP6A) and
`~BALF` 1 (STRIP7A). Before the slice the AI left the pavement at 10 of 12
probed fields; the measurements are in
[redrawn airports](../formats/redrawn-airports.md#validation-2026-10-10-surface-data-import).

### Enemy fields (airport allegiance, 2026-10-10)

Since slice AL1 every airport takes its runway's layout side and the player's
Blue wing starts only at a Blue or neutral field
([rule](../spec/airports.md#allegiance)); the creator's `--ground-start N`
refuses an enemy field as it refuses a short strip. What changed in the lanes:

- `_strips.py` also lists each base theater's Redfor fields (the
  `allegiance=Some(Hostile)` rows of `TORE_AIRPORT_PROBE=1`), and
  `ground_airport` skips them too; it returns nothing for the Falklands and
  North Vietnam, which have no Blue field, so their theater takeoff and land
  scenarios and their wing-of-five climb-out are gone, and a fuzz seed that
  drew a ground start there flies airborne.
- Creator-path starts at UKR airport 1 (Zaporizhzhya, Redfor) moved to airport
  2 (Simferopol, the lane's `GROUND_AIRPORT`); the replay recording and live
  ground starts use Simferopol, Odesa (9) and Kherson (11), and the restart
  setups also L'viv (8) and Ivano Frankivs'k (12).
- `ai-takeoff-{ukr-a1,fra-a3,nsk-a5}-*` are now `-ukr-a9`, `-fra-a4` and
  `-nsk-a9` (Odesa, Florennes, Kimpo); `ai-lost-lead-route-ukr-a6` is
  `-ukr-a9`; `ai-known-f22-leader-wingman-ukr3` is `-ukr12`;
  `flight-climbout-*` leaves Kherson instead of Krasnodar.
- The ILS-terrain land orders kept only the two Blue fields (UKR 8 and 12)
  from AL1 until slice CL-R: Amiens, Burevestnik, Hyon Ni, Donets'k and Kharkiv
  are Redfor fields where the Blue wing neither starts nor is sent, and no Blue
  field can stand in (`--validate-ils` at 51b2d613 lists only those seven
  runway ends whose 3 degree path meets terrain in the last 5 nm, checked in
  slice A1). **Restored by the Redfor seat (slice CL-R, 2026-10-11):**
  `--probe-redfor` (with `--probe-wing-only` and `--ground-start` at a Redfor
  field) turns the probe's wing into Enemy Wing 1 of an open mission with an
  enemy ground start at that field, and the probe's seat takes the parked
  lead by the handoff a networked Redfor player uses; a one-aircraft Blue wing
  holds its weapons at the mission's start point and the Redfor wing holds its
  own, so only the script moves it. The same tick loop and checks then fly
  `ai-ils-terrain-{fra-a9,kurile-a3,nsk-a6,ukr-a5,ukr-a6}` again; the wing's
  lines read `Enemy 1-2`. The Redfor seat refuses the attack, fight, threat,
  route, blind-wing, group, lock and aircraft options and `--record-mission`.
- `ShortStripTests` also checks that no AI scenario or fuzz seed starts at an
  enemy field, except a `--probe-redfor` scenario, which must start at a
  Redfor field, and that every `--enemy-ground-start` names a Redfor field.
- `ai-enemy-ground-start-ukr-a6` (slice CL-R) parks Enemy Wing 1 at Kharkiv
  with `--enemy-ground-start 6` while the player's wing leaves Odesa: both
  enemy aircraft must start parked and be flying at the end.

Run of the lane's theater, takeoff, ground, ILS-terrain, long-ground, record,
determinism and all 400 fuzz scenarios (`TORE_AI_FUZZ=all`, `--jobs 6
--windows 1`): 557 of 558 passed. The one failure is `ai-fuzz-0163`
(`~IRAF`, an airborne 15 against 10 on the legacy model): the radio repeats
"Get this guy off me" 3 times in 5 s. It is not from the strip change: the
multiplayer branch's tip before this change (a31d66a) prints the same lines, and
this build's output for that seed is identical to it apart from timestamps
(`~IRAF` has no short strip). It passed on the main-based builds of 2026-09-29, so
it began with the multiplayer branch's radio changes; it is not marked here
because the lead owns that branch's known failures.

### Aircraft pass: the new lead after a lost human (2026-09-30, branch `mp/air-lead`)

John's decision 6 of the aircraft pass
([mission of opportunity](../spec/ai.md#mission-of-opportunity-after-a-lost-human-leader)).
Whole lane at `--jobs 8`: 727 of 727 passed in 51 minutes, the known failures
caught as such. The player is lost in 142 scenarios: in 24 the new lead knew
of no enemy and went home (every ground start at Simferopol and the ILS
terrain pairs among them), in 10 its wing flew under weapons hold or
self-defense and went home, and in 112 it searched and fought. None of the
112 ran long enough, or kept a wing alive long enough, to end a search by
itself; the unit tests cover the end of the search. The first run failed four
ground starts at Simferopol (wings of four and five): the waiting wingmen,
held by the lead's landing traffic, never took off. They now stay parked when
the wing goes home, and the takeoff check excuses them.

Then (John, 2026-09-30) the new lead flies the wing's remaining waypoints
before going home. No mission has waypoints yet, so every scenario above goes
home as before; `ai-lost-lead-route-ukr-a6` gives the player's wing two
waypoints with `--probe-wing-route`, and after the player is lost 60 s after
takeoff at Kharkiv the new lead flies both (the first reached at 213 s, the
second at 364 s), returns to base and lands. The scripted pilot no longer
crashes there (the aircraft pass's pilot work), so the player is lost on purpose
with `--probe-lose-player 7200`; `ai-lost-lead-land-order-wing2` and `-wing4` keep
the land-order branch the same way, at Simferopol, 20 s after takeoff.

### Sixth round (2026-09-29, John's decisions)

Whole lane on the sixth-round build before the last fix: 713 of 716 passed in
58 minutes at `--jobs 6` (alongside two other lanes). Besides the known
failures listed above it failed `ai-ground-fight-wing4`: once the enemy was
gone the airborne second wing went home to the same runway, and its landing
traffic kept the player's fourth wingman from ever taking off. `51dd2c1` holds
a side's return to base while any of its aircraft still departs; the ground
scenarios and `ai-rtb-after-win` then passed (13 of 13). The remaining two new
failures, `ai-long-1v1` and `ai-long-5v5`, were winners landing short of
Simferopol; `06b8017` fixed the final approach (see the second table under
"Sixth round"), and both now pass. After that fix: the landing, ground-start,
return-to-base, damaged-aircraft and regression scenarios passed 62 of 66 on
the first run; the other four were those two runs, now passing (markers
removed), and the damaged MiG-21 that now lands and taxis in (check
corrected). John then asked for the AI to fly the player's 3 degree ILS
path (`2eb77ba`, see "3 degree approach" below). The mid-air collision comparison is in the sixth-round table
above; over the whole lane 27 collisions were reported (allowed, not
failing). The spawn scan used `--probe-fight 15:15` for 2 ticks per start.

### 3 degree approach (2026-09-29)

John asked for AI approaches to follow the player's 3 degree ILS angle.
`2eb77ba` flies the gates and final on the shared `airport::glide_path_height_ft`
path to the ILS aim point 1,000 ft past the threshold (the path crosses it
about 52 ft above the wheels; retail flew 6 degrees to the landing anchor).
The probe now prints each final's wheel height over the threshold and the
lane fails one below 10 ft (short) or above 300 ft (long). New scenarios
`ai-rtb-after-win-2v15-ukr`, `-pgu`, `-fra` and `-vla` land fifteen winners
each. A follow-up holds a final level short of the threshold when the wheels
come within 40 ft of the ground (KURILE 3 skimmed 15 ft over the ground
before the threshold, which stands higher than the path there).

Results with the 3 degree path: the landing, ground-start, return-to-base,
damaged, regression, takeoff and theater scenarios passed 190 of 190 (the
three known failures caught as expected). Threshold crossings over the
landing scenarios: 42, with the wheels 57 to 77 ft up (median 65; the
path is 52 ft), none short or long. After the terrain hold (`65afc67`) the 62 landing, ground-start,
return-to-base and damaged scenarios passed 62 of 62, and KURILE 3 crosses
its threshold 119 ft up and lands. In each 2 v 15 return to base, 20 minutes
after the start 2 to 5 of the 15 winners have landed and the rest hold at
marshal: one runway, one approach at a time, about five minutes each.
A pair landing at NSK 6 (Hyon Ni) then flew its approach gates for 700 s
before reaching final: the approach terrain rule saw hills beyond the lower
3 degree gates and held the heading, flying away from the gate. `5ecce00`
counts only the ground on the way to the gate being flown to and stops the
descent without holding the heading (fitted); Hyon Ni reaches final in
284 s. The same commit lands a runway without anchors from its clear side
when the ground stands above the 3 degree path to the arrival side.

**Runway ends with terrain above the 3 degree path.** The ILS survey
(`--validate-ils`, [ILS checks](ils.md)) lists seven: Amiens (FRA 9, far
end), KURILE 3 and NSK 6 (near ends, ground 12 to 19 ft above the path at
the threshold) and the far ends of Donets'k, Kharkiv, L'viv and
Ivano-Frankivs'k (UKR 5, 6, 8, 12; hills about 1,900 to 2,000 ft above the
path 13,000 to 28,000 ft out). `ai-ils-terrain-*` orders a pair to land at
each and fails a crash, a threshold crossing below 10 ft or above 300 ft,
or more than 540 s on the gates. The scripted player is a living leader for all seven (its pilot clears the hills
after UKR 6 and 12 and the high ground at KURILE 3), so each landing order is
accepted and the landing is checked. (Before the pilot work the player flew into
a hill 60 s after takeoff at Kharkiv and 40 s at Ivano-Frankivs'k, the wing's
next member led, and the order was refused; with the mission of opportunity that
lead returned to base and landed, 64 ft over the threshold, parked about 650 s
after the start. That branch is still tested, with a deliberately lost player,
by `land_order_checker(player_lost=True)`.) All seven pass: every one lands on the
near end, which the airports' landing anchors choose (spec-derived), so the
AI never flies the UKR and Amiens far ends; threshold crossings 64 to 119 ft
(KURILE 3 holds level over its high ground), 240 to 284 s from the first
gate to final.

### Whole lane and all fuzz seeds on the merged tree (2026-09-29, af5ffd4)

The whole lane with all 400 fuzz seeds (`TORE_AI_FUZZ=all`) on a frozen copy
of the merged build (bb2-ai, bb2-menus, bb3-ils and the flight agent's
overspeed, world-edge and belly rules): 1,051 of 1,060 passed in 61 minutes
at `--jobs 12`; the four known failures were caught as such. Outside the
fuzz seeds nothing failed. The nine fuzz failures fall in two classes, now
marked as known failures:

- Seven ground starts on the 1,074 ft strips at Goose Green, Santiago and
  Santa Fe (seeds 149, 180, 296, 309, 316, 338, 399; item 11): a wingman's
  takeoff roll runs off the strip and leaves the probe's hazard open.
- Two undamaged fighters flying straight at full power at 1,095 and
  1,133 kt (seeds 183, an FA-XX, and 266, an F-22 on the legacy model) sank
  steadily from about 2,800 ft into flat ground in 15 s, never pulling up.
  They are airborne AI starts, which fly the legacy flight model, and at
  that speed only the 1 G envelope row covers them; the legacy model divides
  that 1 G by the loading (1 + fuel and stores over empty weight times the
  loaded-elevator percentage), so a loaded aircraft has less than 1 G and
  cannot hold level flight, let alone climb over the terrain floor. The
  hybrid model keeps 1 G there (the flight agent's rule, 2026-09-29), the
  legacy model deliberately does not. This is the remaining supersonic
  low-level class of item 7, and it is not the look-ahead: the ground was
  flat. Fixing it means either the same 1 G rule for the legacy model
  (flight model, not this lane) or an AI top speed where the loaded
  aircraft still has 1 G (a broad change to every fight); neither was made.

Mid-air collisions outside the fuzz seeds: 11 (10 on the build before the
landing work). The 400 fuzz seeds show 79, with no earlier all-seed count to
compare.

### Weight-scaled stall speeds (2026-09-29, 1d135fb)

The flight agent's weight-scaled stall speeds raised every aircraft's slow
edges, and 12 AI scenarios failed (six landing pairs, the ground landing,
`ai-rtb-after-win`, `ai-long-guns-3v3`, `ai-long-15v15`, fuzz seeds 28 and
43). `4e47944`:

- The AI minimum speed was the slowest edge of any envelope row, the 0 G row
  included: 114 kt for a fuelled F/A-18D that needs about 144 kt to hold 1 G,
  so finals built on it sank. It is now never below
  `flight::State::minimum_level_speed` in the current flap setting (the flight
  agent's idea, applied with the current flaps rather than full flaps).
- The AI maximum is now never above the fastest envelope row that still
  leaves 1.2 G after the loading. Near the top speed only the 1 G row holds
  and the legacy flight model (airborne AI starts) divides it by the
  loading, so a loaded fighter at full power sank into flat ground at about
  1,100 kt (seed 43 after the stall change, and the all-seed seeds 183 and
  266 before it). All three now pass.
- The final's lift margin drops from 1.3 to 1.15 G (1.3 now asked for more
  than the 174 kt final cap) and the flare horizon from 6 to 4 s (the faster
  final floated a high F/A-18D past KURILE 3's go-around point). The F/A-18D
  now flies its final at 162 kt; threshold crossings over the whole lane
  were 56 to 114 ft (median 62) at 122 to 169 kt (median 163).

Whole lane with all 400 fuzz seeds on a frozen copy of that build: 1,063 of
1,067 passed in 41 minutes at `--jobs 12`. The four failures: fuzz seeds 28,
183 and 266 now pass (markers removed), and seed 89 is a new 1,074 ft strip
case (an FA-XX at San Carlos no longer lifts off within the strip; marked).
All 12 scenarios above pass. Mid-air collisions: 11 outside the fuzz seeds,
84 in them.

Short strips: with the heavier liftoff speeds more aircraft roll off the
1,074 ft strips (Santa Fe, San Carlos, Goose Green, Santiago) before lifting
off. AI wingmen are still placed there and roll off the end, leaving the
probe's hazard open; the markers cover the lane's cases (two theater
takeoffs, eight fuzz seeds). Whether Quick Mission should refuse a ground
start on a strip too short for the aircraft, or the AI should hold its
wingmen parked there, is still decision 11. World edge and overspeed: the
Key West friendly wing still leaves the map by 163 s (its known failure);
no AI aircraft in the lane was destroyed by the new overspeed rule, and the
new top-speed limit keeps AI fighters below the 1 G row's edge.

### Fifth round (2026-09-29, review follow-ups)

- A review found that round two's breakout fix scored every heading from 2 s
  ahead when within 220 ft, hiding conflicts inside the first 2 s (the winning
  escape in its own test passed 26 ft away at 0.12 s). `b4f1d85` scores a
  heading that still closes on its true closest approach and uses the 2 s
  distance only for a heading that already opens. The unit test now asserts
  the chosen escape's predicted separation; the diving-reversal minimum is
  265 ft. On the same 132 fight, mission, objective and regression scenarios
  the collision counter is unchanged (30 flags before and after), all between
  wing leaders, different wings or opponents, none between formation
  wingmen; `ai-pair-f18-vs-rafale` (a leader and wingman both released to
  fight) collides identically on the previous build.
- The gun and missile alternation (item 1 under decisions) is fixed by B13's
  timed-motion rule: gun lead tracking is a 1-second motion and now runs to
  its deadline (`3142392`, regression scenarios `ai-regress-gun-missile-flap-su35`
  and `-a4e`, including the flight lane's `flight-attack-su35` case).
- Final subset on the merged branch: 321 of 321 passed (fights, pairs,
  missions, objectives, regressions, determinism), gates green.

### Fourth round (2026-09-29, all four lanes merged)

The merged branch passed the lane with only the known failures. All 400 fuzz
seeds ran (about 45 minutes at `--jobs 6`): 385 passed. The 15 failures are
known classes: 12 are F-22-family aircraft (and one X-31) flying at 890 to
1,140 kt low over rising ground (item 7; several are the player's wingmen
chasing the test harness leader, which cruises an F-22 at about 890 kt),
seven are ground starts on 1,074 ft strips (item 11; a crash also leaves the
probe's ground hazard open), and seed 100 is the spawn inside a mountain. In
the default 60, seeds 14, 28, 32 and 53 fail this way. Creator objectives:
all 40 scenarios agree with the debrief after the fix. Order drills: every
order answered, refusals with the documented messages (no airport selected,
no hostile designated, wingmen bugged out). Damaged aircraft: no impossible
states; every damaged aircraft either died, ejected, landed or was still
flying its approach; the only other failures were the known supersonic class
and aircraft with no route leaving the map (now allowed there). The replay lane's list of 29 flagged scenarios
(`.local/battery/ai-churn-flags.txt`, recorded before the third-round fixes)
was re-run: of its 26 probe commands, 24 now carry no churn flag, and the two
left are the furball and the G-limited pursuit described in the third round.
After the
player dies the player's wingmen keep "In formation" with no leader, which
only matters if a flight continued without the player. No friendly-fire kill
by a wingman was seen in any run, so that counter was not exercised.

Fourth-round final run of the whole lane: 697 of 712 passed in 45 minutes at
`--jobs 6`; the 15 failures are the Known failures above. After merging the
flight lane's round two (the envelope 1 G floor and ceiling lift), the gates
passed and a 33-scenario post-merge subset (regressions, objectives, fuzz
seeds 1 to 9, determinism, order drills) passed.

### Third round (2026-09-29, after the merge with the replay lane)

Second read of the specs for the two round-two items: the airborne friendly
wings in a ground start "keep the airborne launch" ([Quick
Mission](../spec/quick-mission-menu.md#player-ground-start)), which places
them relative to the player's heading, here the runway heading; with no route
they hold it (B48), so leaving the map from Key West is what the specs say and
stays a decision (item 5). The 1,074 ft strips are the documented runway
fallback fields, whose placement is specified but whose usable length for a
given aircraft is not (item 11). Neither was changed.

### Second round (2026-09-28, after the merge with the menus lane)

The merged branch passed 445 of 446 (the known F-22N failure). Investigated
against the specs without a change: the defence dive-and-turn push (item 3:
the fitted pitch law does exactly what the spec formula says), the approach
over the hills (item 6: the fitted terrain correction is specified to hold
heading), the terrain look-ahead (item 7: executable-confirmed 1,000 ft) and
the land order on the ground (item 10: undefined). All 16 theaters' landing
pairs parked (in 618 to 816 s), both 30-minute 15 v 15 runs abroad were clean,
and the 138 new scenarios passed except the known failures above. Final run
of the whole lane on the merged branch: 577 of 584 passed in 29 minutes at
`--jobs 6`; the 7 failures are exactly the Known failures listed above.
Third-round final run (with the replay and menus merges and the round-three
fixes): 576 of 585 passed in 28 minutes; the 9 failures are the Known failures above (the
terrain look-ahead class, the two short strips and Key West).

The `surface-grounding-sites` scenario audits authored theater and campaign
placements and every offered Quick Mission template on real terrain, at the
authored site and relocated seed 1, with 0.05 ft clearance tolerance. Its
per-theater rows separate unavailable shapes and authored footing exceptions.
`surface-grounding-radar-render` draws the Cuba radar installation (QCLST, GCI) offscreen.
See [grounding](../formats/objects-and-shapes.md#grounding-every-object-stands-on-the-bottom-of-its-shape).

## CAP orders and unfinished strikes
`ai-objective-cap-orders-station` flies friendly F-15 and enemy Su-27 CAP
leaders 150 nm apart. Each stays within 13 nm of its own 10 nm station,
allowing a turn outside the boundary. `ai-objective-cap-orders-engage` starts
5 nm apart and requires both CAP leaders to select a target and fire.
`ai-objective-cap-intruder-friendly` and `ai-objective-cap-intruder-enemy`
start a transport 50 nm away and require the patroller to acquire and fire
when it enters the station. Both fail with zero shots before the fix.
`AI probe CAP` reports first target tick, launch requests and maximum station
distance for each patroller. These are observations, never inputs to the AI.
`qmc-strike-a10-clear-air` uses the Vladivostok command HQ and an A-10 strike
wing. The driver's `--quick-wing --clear-air-at 10` gives the wing an explicit
strike order and removes its one enemy aircraft at ten seconds through combat
health. The wing must still release, impact and egress.
`qmc-strike-a10-maverick-clear-air` repeats it with a Maverick and lets the AI
choose its store. The fixture does not
alter AI decisions or expectation thresholds to keep an early return passing.
## Merged-airfield regression flights
`ai-merged-airfield-{f18,c130}-wing{2,4}` flies a two- or four-ship group.
The F/A-18D uses Southampton (FRA 14 or old half 24); the C-130 uses Spassk
Dalniy (VLA 6 or old half 22). One scripted leader takes off, then the AI
members depart, receive a landing order and must return and park without a
ground tick off the pavement. The Hornet orders arrive at 100 or 200 seconds;
the C-130 order arrives at 300 seconds. Southampton leaves room for the
scripted jet leader's straight departure. Spassk's northern map edge is too
close for that long jet departure. The 264,000-tick run leaves time for the
last aircraft to taxi back from the far end of a 12,000 ft runway. The
existing taxi/landing checker requires every AI member to park.

## Missile prediction admission and launch counts

`ai-missile-launch-regression` uses the natural fight mode of the release
`missile_energy_cost` example. Build it with
`cargo build --locked --release -p tore-world --example missile_energy_cost`.
It reads the battery's isolated imported pack. Four F-16C 4v4 worlds run for
120 seconds. John's Phase 2.6 decision compares guided launch counts within
30% of the reviewed Phase 2.5 counts: 13 in each theater and 26 in the 60-second
23-AI fight. A separate one-sided floor retains at least 70% of the independent
review's pre-overhaul Spec counts: UKR 11, BAL/SPA/GRE 12 and the large fight 24.
An increase over Spec is allowed within the Phase 2.5 band. These are regression
bounds, not assertions of identical combat outcomes. Synthetic driver tests
cover both bounds, the historical floor and failed admission.
Every fight must have zero refused prediction requests and
zero clients waiting over ten simulated seconds for admission. The example
also prints cost percentiles and maximums; use a sequential release run for
performance acceptance, since concurrent battery jobs can perturb wall time.

`ai-missile-player-cue` measures the actual launcher-view HUD consumer in the
opening 20 seconds of natural 4v4 and 23-AI fights. It requires answered hit or
miss forecasts on 75% of all ticks and 90% of ticks with a sensor observation.
`ai-missile-turning-cue` prescribes level player circles at 3 and 10 degrees/s
in the same big fight, with at least 31 prediction clients, 600 observed ticks
and 90% answers on observed ticks. The aircraft pose is scripted; enemy flying
and sensor observations remain the normal world simulation. Missing tracks
are reported separately from prediction latency. Use `--player-turn=3` or
`--player-turn=10` with the example's `--natural --big` flags to repeat it.

`surface-moving-hit-sa2a-*`, `surface-moving-hit-sa3-*` and
`surface-moving-hit-sa6-*` require hits on straight, vulnerable jets at
10,000 and 20,000 ft. They complement `surface-battery-sa2`, which checks
battery coordination with invulnerability enabled.

`ai-missile-envelope-gaps` runs the release cost example with `--gap-witness` against the isolated imported pack. It verifies R27ER hit/miss/hit points at 25/35/45 km: 25 km is in the first region (maximum between 26 and 27 km) and IN RNG, the 35 km gap advises the first region without IN RNG, and the 45 km hit advises the far region and is IN RNG; it also checks bounded queue work and completion without starvation. Synthetic combat and employment tests verify that the failed exact point cannot authorize an AI launch.

## B5-AI: the F-5E's AIM-9B, the F-15E's role and the AI Tornado's racks (2026-11-11)

An AI pass over the three batch-5 findings (slice B5-AI, `m3-aircraft`).
Evidence logs are local, under `.local/m3-aircraft/checks/B5-AI/`; the prints
used were temporary and are reverted (`git diff` shows only the swivel fix and
its test).

**The F-5E's AI does fire its AIM-9B; the missing infrared sensor row is not
the cause.** The AI never consults a sensor row to launch an infrared missile
(and neither does a human's mounted seeker): the store choice
(`StationView::verdict`) asks the missile record's own envelope, and its
infrared fit (`infrared_fit`, `seeker::infrared_quality`) reads the missile's
aspect flag. `AIM9B.JT` and `AA2.JT` are the two rear-aspect infrared records
(`weapon_corrections::infrared_aspect`, the reviewed aspect field); the
`AIM9M.JT`, `R550.JT` and the rest are all-aspect. Same 2 v 2 head-on 5 nm fight
(`--ai-probe-ticks N --probe-fight 2:2 ... --separation 5`, every wing the
named aircraft), first infrared launches by the AI:

| Aircraft, missile | Aspect | First AI launches (tick, seconds) | Station verdict at 60 s |
| --- | --- | --- | --- |
| Mirage F1, `R550.JT` | all | 1,561 and 1,621 (13.0, 13.5 s) | usable from tick 120 (28,544 ft, 0.7 degrees) |
| Tornado, `AIM9M.JT` (side rail, row 8) | all | 1,561 and 1,621, then 4,681 and 21,781 | usable from tick 120 (28,434 ft) |
| F-5E, `AIM9B.JT` (tip pair, station 1) | rear only | 16,201 and 17,161 (actor 2), 18,361 and 19,442 (actor 3): 135 to 162 s | `OutsideEnvelope`, `outside_zone` (IR fit false head-on) until the AI is behind the target at tick 15,660 (13,391 ft, 1.5 degrees) |
| MiG-21, `AA2.JT` (the other rear-aspect record) | rear only | 22,801, 23,821, 24,781 (190 s on) | same shape |

So the battery's 7,200 tick (60 s) F-5E fight ends before any shot: the head-on
pass gives the AIM-9B no usable envelope, and the AI shoots only after the
merge and the turn. The F-5E's AIM-9Bs are the tip pair (station 1, x2) and an
empty wing pair (station 2, x0): the station and slot order is not a factor,
and the gun stays usable throughout. In a 36,000 tick fight both enemy F-5Es
fire both missiles (`enemy_aam=2/2` on the player, and 0/2 on the wingman).
Counterfactual (a temporary change making `AIM9B.JT` and `AA2.JT` all-aspect,
reverted): the same fight launches at ticks 1,561 and 1,621, to the tick the
Mirage F1 and the Tornado do. The human path agrees: `--probe-attack 600:10` on
a head-on F-5E prints `no AIM-9B shot (ACQUIRING), changes to the gun` at
14.6 s (the mounted seeker's lock needs the same heat quality), and fires at
tick 631 with the counterfactual, as the Mirage F1's R550 does at 631 with its
real record. `ACQUIRING` there was the seeker's aspect, not a missing sensor.
The Mirage F1 and Tornado fire "without an IR row" because no infrared missile
needs one; nothing is radar-driven. The IR sensor row only gives a human the
infrared scope channel (the I key).

Whether the AI should turn toward the rear hemisphere sooner when its best
store is rear-aspect only is AI behaviour, and fleet-wide (every AIM-9B and AA-2
carrier, the MiG-21 above included): left as John's call
([F-5E baseline, open finding 2](../baselines/aircraft-f5e.md#open-findings-for-john)).

**The F-15E flies CAP because of its record's class word, not a bug.**
`AiWings::apply_strike_roles` gives a friendly wing 2 or 3 the Strike role with
a ground target set when the objective is Strike, or when it is "Use mission
setting" and the record's class word has the bomber bit (`0x4000`, retail's own
test, [AI strike](../spec/ai-strike.md#who-strikes)). `F15E.PT` carries
`0x8000` (fighter), the Tornado `0x4000`. A temporary print in that function,
`--a2g-run UKR QUFACT --pilot ai --aircraft f15e --load MK82 --quick-wing
--seconds 300`: `class_word=0x8000 objective=Inherit ground_target=true
armed=true`, `ROLE role=cap`, releases 0, 12 Mk 82 left; the Tornado
(`--load MK82P3`): `class_word=0x4000`, `ROLE role=strike`, releases 3,
impacts 3, kills 1, egress. The creator's "Strike the ground target" objective
for a friendly wing 2 or 3 gives any armed aircraft the role, so an F-15E can be
sent. Changing the F-15E's default is a record-class decision (a corrections
row) and, as a rule, fleet-wide (the spec records retail's fighter-class bomb
carriers, the A-10, A-7, AV-8B and Su-25 among them, as air only by default, and
the F-16's quick-mission strike wing also flew CAP). Not changed.

**Fixed: the AI-flown Tornado's racks now carry the sweep turn.** The host gave
`Rack::turn` to a human's ownship only (`step_all_rewound`); `AiWings` never gave
its configurations a turn, so an AI Tornado's bombs and rail missiles left from
the spread pylon while the renderer drew the swept one. `AiWings::step` now
calls `carry_swing_wings` first: every AI configuration gets
`swing::wing_turn(speed, flaps)` of its own aircraft, each tick, from the same
pure function (nothing checkpointed or recorded: the checkpoint skips `turn`
and the next step recomputes it before anything reads it; an aircraft with no
swivelling row is untouched). Test:
`ai_wings::tests::an_ai_tornados_swivelling_stations_follow_its_speed_and_flaps_each_step`
(fails without the call). Measured with the TOR-10 command, `--a2g-run UKR
QUFACT --pilot ai --aircraft tornado --load MK82P3 --quick-wing --seconds 120`,
a temporary print in `release_strike` at the first release (tick 5,592, 457.1
kt, the schedule's turn 0.4337 rad):

Update (TOR-11, 2026-11-12): the wing now starts to sweep at 304 kt (John), so at 457.1 kt the
turn is 0.3791 rad (a 46.7 degree sweep), not 0.4337 rad; the table below is the 2026-11-11
measurement. The AI's rail missiles (row 8) leave from the pylon's inboard flank, 1.25 ft inboard
of the pack at every sweep (`swing::swivels` lists row 8; `Rack::side_pylons` adds the signed offset).

| | Before | After |
| --- | --- | --- |
| `Rack::turn` on the AI's row 7 | 0.0000 | 0.4338 |
| Release point (right, up, forward, ft) | (-9.50, -1.45, 1.50) | (-10.32, -1.45, 0.22) |
| Run | 3 releases, 3 impacts, 1 kill, egress | the same (closest approach 1,143 ft against 1,144) |

That is 0.82 ft further out and 1.28 ft further aft on the left pylon (the
TOR-10 right pylon figures: 0.76 and 1.56 ft). The AI's bomb sight
(`next_release_point`) now predicts from the swept point too.

Checks (2026-11-11): the whole lane at `--windows 1 --jobs 1` (run `20261111-145547`).
Four `ai-missile-*` scenarios fail at 0.0 s because the release `missile_energy_cost`
example is not built. The harness stopped reporting at `ai-determinism-1v1` (its check
copies the profile named by `TORE_BATTERY_PROFILE`, default `.local/bugbash-data`, and
the copy of a large profile into `/tmp` can exceed the quota: set both
`TORE_BATTERY_PROFILE` and `TMPDIR` for the determinism scenarios) while the remaining
scenarios kept running; re-judged from their logs, all pass except the two marked known
failures and three that fail identically without the swivel call
(`ai-regress-visual-incoming-flap`, `ai-regress-envelope-edge-flap`,
`ai-ils-terrain-fra-a9`), which are not this change's and are left open. The five
`ai-determinism-*` scenarios rerun properly all pass.

## Probe matrices by aircraft group (2026-12-19)

The probe matrix had grown with the AI's list: once the bombers, airliners,
transports, AWACS and the AC-130 joined it, `ai-probe-matrix` flew the F-22A,
F-22N and F/A-XX against 66 opponents, 4,752 cases in 48 minutes (31
opponents, 2,232 cases and 21 minutes before), and failed only because the
tail-gun bombers flapped in the rear cases. A fighter matrix is not the test a
bomber needs, so the matrix is now split by aircraft group (John, 2026-12-19:
"Bombers should definitely get their own tests"; the split, the groups and the
checks below are agent decisions).

**The groups** are `AircraftId::probe_group` in
`crates/tore-formats/src/aircraft.rs`, a reviewed test grouping that no game
rule reads. The retail class word cannot give it: its non-fighter bit (`0x4000`)
is set on the A-4E, the Tornado, the Su-34 and the helicopters as well as on
the bombers and transports
([AI strike](../spec/ai-strike.md#who-strikes)).

| Group | Aircraft |
| --- | --- |
| Fighter | 52: every fighter, fighter-bomber and attack jet (the A-10, Su-25, A-7, F-111F, Tornado and Su-34 among them), the variants with their bases |
| Bomber | 7: B-52, B-2, F-117, B-1B, Tu-160, Tu-26, Tu-95 |
| Support | 7: C-130, AC-130, E-3, Il-76, E-2, 747, A310 |
| Powered lift | 6: AH-64, Mi-24, CH-47, V-22, AV-8, Yak-141 (their own `fight-heli-*` and `fight-vtol-*` probes, as before) |

`--probe-matrix` takes the fighter group by default;
`--probe-matrix-opponents bombers|support|ID,...` and `--probe-matrix-skills`
choose others ([headless development](../DEVELOPMENT.md#headless-development)).

| Scenario | Cases | Run | Checks | Wall time |
| --- | --- | --- | --- | --- |
| `ai-probe-matrix` | 3 players x 52 x 4 skills x 3 geometries x 2 adapters = 3,744 | 360 ticks (3 s) from 1 nm | every case ran; no anomaly of any kind | 2,370 s |
| `ai-probe-bombers` | 3 x 7 x novice and ace x 3 x 2 = 252 | 1,200 ticks (10 s) from 1 nm | every case finished with the lane's usual checks; no anomaly in the first 3 s but the known one; the lane's allowances after that; no bomber lost in the first 3 s; the B-52, Tu-26 and Tu-95 tail guns each fired, never out of their arcs | 336 s |
| `ai-probe-support` | 3 x 7 x novice and ace x 3 x 2 = 252 | 1,200 ticks from 1 nm | the same, without the tail guns | 297 s |

All three passed on 2026-12-19 (debug build, `--jobs 4`, the other agents' builds
sharing the machine; run `20261219-015745`): the fighter matrix ran its 3,744
cases with no anomaly. Together they take 3,003 s of one core (50 minutes)
against the old matrix's 48 minutes, and since they run side by side the
longest, the fighter matrix, sets the wall time: 40 minutes.

**Tail-gun arcs.** Every probe now checks each round a slewed gun fires (see
[What is checked](#what-is-checked)): the round must leave within 12 degrees of
the mount's arcs (the gunner's lag at the barrel's top swing rate, the most the
aim error and scatter add, a tick of turn), and the gunner's target must be
within 5 degrees of them. In the bomber set the tail guns fired 10,242 rounds,
every one with a placed target, none out of arc; in the existing fights
(`ai-b52-`, `ai-tu26-` and `ai-tu95-quick-mission-2v2`, `flight-b52-`,
`flight-tu26-` and `flight-tu95-tail-gun`) 189 to 301 rounds each, none out of
arc. In the `*-vs-su27-2v2` fights the tail guns fired no round at all.

Update (bomber gunners, 2026-12-19, [AI gun employment](../spec/ai-gun-employment.md#bomber-gunners-2026-12-19)):
each turret has its own gunner, whose barrel never leaves the arcs, so the round
margin is 4 degrees (a round's own scatter, the shared dispersion and a tick of
turn); the target is the gunner's, and the target margin is 25 degrees, since
the gunner fires while its lead point is in the arcs (the Tu-95's upper and
lower turrets, back since the same day, have 5 degree pitch arcs: the farthest
target was 20.0 degrees past the upper turret's arc, one round a case in the
Ace side cases). On the final build the bomber set's turrets fired 15,600
rounds (B-52 4,869, Tu-26 5,067, Tu-95 5,664 with its three turrets), every one
with a target; the quick-mission fights 128 to 167 rounds, the
`flight-*-tail-gun` probes 505 to 651; and the `*-vs-su27-2v2` fights now fire
(61, 64 and 189 rounds) and check it (`tail_guns_fired_problems`): the damaged
wingman flying home had held its gunner and skipped its turrets.

**Known.** The tail gunners' Attacking/Acquiring flap in the 36 rear cases of
the B-52, Tu-26 and Tu-95 (see [Known failures](#known-failures)), from 1.1 s
on, waits on the tail-gun AI work. It is the only anomaly in any case's first
3 s. Update (2026-12-19): gone, first with the bomber pilot (B21), and the
gunner's bursts no longer touch the pilot's label.

**Found, not fixed** (AI behaviour; reported for whoever owns it, allowed by
the lane's usual `KNOWN_ANOMALIES` after the first 3 s):

- The player's AI wingman (Friendly 2-1) flaps in Pursuing at 4.2 to 4.3 s in
  every side and rear case against every bomber and every support type (12 of
  12 cases each), tail gun or none.
- The tail gunners also flap in Pursuing in head and side cases, from 5.0 to
  9.2 s, and the Tu-95's second aircraft in its rear cases.
- Support pairs collide with each other about 9.1 to 9.2 s into a rear
  intercept: all 12 C-130 and all 12 E-2 rear cases and 6 of 12 747 rear cases,
  and both aircraft are lost (a free mission's debrief then counts them as
  destroyed). In head cases an AI fighter rams the bomber or support aircraft
  at 9.2 to 9.8 s (3 Tu-95, 4 E-2, 3 747 cases).

**Bomber coverage that remains elsewhere or is missing.** Each bomber has a
2 v 2 against itself and against Su-27s, heavy takeoff and landing scenarios,
and strike runs in `ai_strike.py` (`ai-strike-b52-*`, `-b2-*`, `-b1b-*`,
`-tu160-*`, `-tu26-*`, `-tu95-*`, `ai-strike-f117`); none of those is
duplicated here. Not covered: a bomber intercepted on its strike run (the
probe's enemy bombers fly free engagement; only friendly wings 2 and 3 strike);
any defence by the bombers without a tail gun (the B-2, B-1B, Tu-160, F-117) is
checked only for impossible states, not for decoys or a break; no B-2, F-117 or
Tu-95 quick-wing or second-row strike beyond those listed; the tail gun on a
network client (`tore-bot` has no gun role).

## The AI's rudder in flight (2026-12-21)

Air-to-air gun tracking, general flight away from a fight and the landing now
use the rudder (opinionated, T.O.R.E, John, 2026-12-21; laws and numbers
fitted, agent; [the rudder in flight](../spec/ai.md#the-rudder-in-flight-2026-12-21),
[the landing's rudder](../spec/ai-airfield.md#the-landings-rudder-2026-12-21)).
New: `ai-land-crosswind-f18-ukr-a2` and `ai-land-crosswind-b52-ukr-a2` (the
row above), with the probe's `WHEELS ON` line for every conventional landing.

**Lane comparison.** The whole AI lane ran on 4090aaa5 and on the change with
the same settings (`--lane ai --jobs 7`, the same imported profile in RAM,
`--keep-failed-data`): 894 of 901 passed on the base, 896 of 903 with it (the
two new scenarios pass). No scenario changed its outcome. The seven failures are
the same on both and none is the rudder's:

- `ai-missile-envelope-gaps`, `ai-missile-launch-regression`,
  `ai-missile-turning-cue` and `ai-missile-player-cue` need the release
  `missile_energy_cost` example and the imported menu pack, which the run's
  environment does not have (0 s, not run).
- `ai-regress-envelope-edge-flap` and `ai-regress-visual-incoming-flap` fail on
  4090aaa5 already with activity-flapping anomalies (8 and 1); with the
  change the same eight and one anomalies occur, two of them a few ticks
  apart. Not loosened, not added to a known list; left for whoever owns the
  flapping regression.
- `ai-ils-terrain-fra-a9` exits at once on both: "Separation 200 nm does not
  fit this setup" (the scenario's setup, not the AI).

No baseline was re-baselined and `KNOWN_MATRIX_ANOMALIES` stays empty.

**Golden fingerprints.** Two AI fingerprints move, as they must with the
pedal in use: `ai/airfield` (the landing) and `ai/mission-engagement` (general
flight and gun tracking). On Linux their totals go from `0xc96bd9925ec672b4` to
`0x3ec783ab6e10c885` and from `0x4efb60e3faa6fef4` to `0x04f3626ccd256ab1`;
the others are unchanged. The recorded values are compared on Apple silicon
only, so those two will fail there until they are refreshed from the macOS CI
log; they were not edited here.

**Strike scenarios (lane-flight).** Of the 75 `ai-strike-*` scenarios, 66 are
byte-identical (attack steers keep their own rudder uses) and 9 changed where
the flight to the target differs; all 75 pass on both
([the strike spec's update](../spec/ai-strike.md#how-the-ai-flies-a-pass)).

## The AI's rudder in fights (2026-12-22)

Update (2026-12-22, later): superseded. John took the ball-centring in
fights out again the same day, because pilots do not fly to the ball in a
manoeuvring fight ([below](#the-rudder-in-fights-taken-out-and-the-firing-moment-2026-12-22)).
The section is kept as the record of the try and of the noise method.

The AI now keeps the ball centred in a fight as well, missile defence
included, but not while its nose is within a few degrees of the heading it
wants (opinionated, T.O.R.E, John, 2026-12-22: "Should the AI keep the ball
centred in fights anyway? Yes."; the law and its numbers fitted, agent;
[the fights row](../spec/ai.md#the-rudder-in-flight-2026-12-21)). No
scenario was added: the change is measured on the fight sample below and
held by the lane.

**How it was measured.** The fight sample is every `ai-fight-*`, `ai-pair-*`,
`ai-skill-*`, `ai-mission-*`, `ai-objective-*`, `ai-separation-*` and
`ai-fuzz-*` scenario: 446 runs today (455 on 2026-12-21), 394 of them distinct
fights (52 repeat another exactly, most of them `ai-objective-*` variants
that fly the same fight). A local probe tally, not committed, read the
ledger and every AI aircraft's flight each tick (kills by shooter and by the
last hit's weapon, shots and hits, losses by side, slip, speed, load, turn
rate and pedal by activity); with it off the binaries are the committed
ones, and all 446 runs of each binary gave the same checksums with and
without it. Both binaries ran the sample with the same settings (`--jobs 8`,
the same imported profile in RAM, `--keep-failed-data`). Two further runs put
a constant 0.001 pedal on every fight: a pedal too small to fly anything, so
their spread is the noise of a fight that merely diverges. On the distinct
fights the noise moves kills by up to 9 from the base's, friendly losses by
up to 18 and enemy losses by up to 4, and gun hits and kills by a fifth or
more; the full sample's
totals move more, since a repeated fight counts each time.

**What was found.** Coordinating everywhere in a fight, as tried on
2026-12-21, cuts enemy losses by about 8% (480 to 445 on the distinct fights),
in 22 fights against 3, whatever its pedal does at high G and whether or not
it flies in the attack only. Leaving it out within 3 degrees of the heading
wanted removes the cost entirely (485); a stronger gain brings it back. The
cause and the numbers are in [the spec's row](../spec/ai.md#the-rudder-in-flight-2026-12-21).

**Lane comparison.** The whole AI lane and the 75 `ai-strike-*` scenarios ran
on 79b94718 and on the change with the same settings. AI lane: 896 of 903
passed on both, and no scenario changed its outcome; 261 runs were
byte-identical (by their checksums), 569 differ, 73 print none. The seven
failures are the 2026-12-21 seven, none of them the rudder's:

- `ai-missile-envelope-gaps`, `ai-missile-launch-regression`,
  `ai-missile-turning-cue` and `ai-missile-player-cue` need the release
  `missile_energy_cost` example and the imported menu pack (0 s, not run).
- `ai-ils-terrain-fra-a9` exits at once: "Separation 200 nm does not fit
  this setup".
- `ai-regress-envelope-edge-flap` (eight activity-flapping anomalies on both,
  the same aircraft, seven of them within 25 ticks of the base's and one,
  Enemy 1-4, at 16.0 s instead of 36.0 s) and `ai-regress-visual-incoming-flap`
  (one on both, 2 ticks apart). Not loosened, not added to a known list.

`ai-probe-matrix`, `ai-probe-bombers` and `ai-probe-support` pass on both, with
every case run and no anomaly.

The probes changed only in their flying: in `ai-probe-matrix` all 3,744 cases
end as before (debriefs identical; the peaks of heading and bank rate moved
in 1,092 of them, the largest heading rate 20.8 to 21.1 degrees a second and
bank rate 45.3 to 45.6); in `ai-probe-bombers` the 252 debriefs keep their
outcomes, 42 of them with other damage (the player's summed damage 555% to
528%); in `ai-probe-support` 27 of 252 still succeed and the debriefs keep
their outcomes (8 differ in detail, the summed damage 1,200% on both).

**The fight sample's own outcomes.** Counting the full sample, the change
left 369 fights with the same losses, 25 better for the friendly side, 45
worse and 7 mixed; the two noise runs gave 24 better and 35 worse, and 31
better and 24 worse. On the 394 distinct fights it is 17 better, 25 worse, 5
mixed and 347 the same (noise: 15, 16, 3; 20, 11, 5). No single scenario
family carries the change (distinct fights better, worse, mixed):
`ai-fight-*` 5, 6, 1; `ai-fuzz-*` 4, 2, 0; `ai-mission-*` 1, 3, 0;
`ai-objective-*` 3, 6, 2; `ai-pair-*` 2, 3, 0; `ai-separation-*` 0, 1, 0;
`ai-skill-*` 1, 3, 0. These are `ai-*` fight scenarios that pass on both binaries;
none changed its pass or fail.

**Strike scenarios.** All 75 `ai-strike-*` pass on both; 65 logs are
identical and 10 differ (`ai-strike-b52-jammer`, `-b52-quick-wing`,
`-commit-aaa`, `-defended`, `-jammer-rings`, `-stealth-control-2s6`,
`-stealth-sa6`, `-tu160-antiship`, `-tu160-quick-wing`, `-tu26-quick-wing`),
in each from the striker's first defending (against a SAM, a fighter or AAA),
which is a fight activity and now centres the ball. Their summaries (releases,
impacts, kills, egress, losses, target damage) are the same on both.

**Golden fingerprints (Linux).** Only `ai/mission-engagement` moved:
0x04f3626ccd256ab1 to 0xd9dccdb5023a9c70. Every other total, `ai/airfield`,
`ai/controllers`, `ai/decision-functions`, `combat/*` and `flight/*`, is
unchanged. The macOS constants were not edited; they are compared on macOS
only and need refreshing there.

## The rudder in fights taken out, and the firing moment (2026-12-22)

John decided later on 2026-12-22 to take the ball-centring out of fights,
missile defence included, because pilots do not fly to the ball in a
manoeuvring fight (opinionated, T.O.R.E, John, 2026-12-22; [the spec's
row](../spec/ai.md#the-rudder-in-flight-2026-12-21)). A fight away from gun
tracking keeps the pedal centred again. He also asked for the ball to be
centred at the moment of firing the gun; that was tried and is not shipped,
because a round in T.O.R.E does not carry the aircraft's velocity, so slip
does not move it off the pipper ([how a round
leaves](../spec/ai-gun-employment.md#physical-bursts-and-aiming)). No
scenario was added: the change is measured on the samples below and held by
the lane.

**How it was measured.** The same local probe tally as the section above,
not committed (kills by shooter and by the last hit's weapon, missile and gun
shots and hits, losses by side, and per AI aircraft each tick: slip through
the air, pedal, speed and load by activity, and while the gun's trigger is
down the slip and the pipper's error from the lead point, the solution's
miss over its range). Every binary ran each sample with the same settings
(`--jobs 10`, the same imported profile in RAM, `--keep-failed-data`). The
noise runs put a constant 0.001 or -0.001 pedal on every step the rudder is
otherwise centred.

- **The fight sample**: every `ai-fight-*`, `ai-pair-*`, `ai-skill-*`,
  `ai-mission-*`, `ai-objective-*`, `ai-separation-*` and `ai-fuzz-*`
  scenario, 446 runs, 395 of them distinct fights on the base.
- **The gun-tracking sample** (320 runs, a local scenario file, not
  committed; the 2026-12-21 sample's exact settings were not recorded, so
  this rebuilds it from its description): ten pairs (F/A-18 v MiG-21, A-4E v
  Su-25, F-14 v MiG-23, X-31 v Rafale, Su-35 v F-22N, F-16C v MiG-29, MiG-29 v
  F-15, F-22 v Su-27, MiG-21 v F-4E, Rafale v F/A-18), the enemy at each of
  the four skills, guns only (`--probe-guns --probe-ai-guns-only
  --probe-attack 600:10`); per pair and skill a 1v1 (`--probe-fight 1:1`) from
  head-on, astern and the side at 1 nm for 100 s on the default and on the
  researched flight model, and a 2v2 and a 4v4 at 2 nm for 120 s on the
  default model with the wing ordered to attack on contact at 1 s. Most gun
  kills come from the 4v4s (22 of the 35 without the rule); the 1v1s fire
  most head-on (3,198 rounds, against 1,117 astern and 888 from the side).

**Fights (base ff40df85 against the change).** Full sample, distinct fights
in brackets, the two noise runs after them:

| | Base | Change | Noise |
| --- | --- | --- | --- |
| Kills | 1,145 (718) | 1,124 (715) | 1,092, 1,109 (714, 711) |
| Friendly losses, player included | 696 (450) | 707 (451) | 718, 684 (451, 430) |
| Enemy losses | 756 (489) | 751 (488) | 740, 767 (494, 495) |
| Missiles fired, hit | 3,254, 2,544 | 3,207, 2,494 | 3,199, 2,497; 3,201, 2,506 |
| Missile kills | 821 (524) | 788 (514) | 796, 777 (523, 519) |
| Gun rounds, hits | 3,784, 896 (603) | 4,153, 1,018 (687) | 5,006, 833 (520); 3,500, 782 (561) |
| Gun kills | 26 (17) | 64 (33) | 33, 74 (24, 30) |
| Pipper error while firing, RMS | 0.47 degrees | 0.68 | 0.42, 0.70 |
| Slip while firing, RMS | 0.65 degrees | 0.65 | 0.54, 0.59 |
| Slip in a fight, RMS, over 2 degrees | 0.87, 3.4% | 0.90, 4.4% | 0.90, 4.6%; 0.91, 4.6% |
| Slip in the missile defence, RMS, over 2 degrees | 1.28, 7.5% | 1.36, 11.5% | 1.34, 11.4%; 1.37, 11.8% |

The gun numbers swing with the noise (gun kills 33 and 74 in the two noise
runs), so the change's 64 is not a gain. Distinct fights against the base:
347 ended with the same losses, 25 better for the friendly side, 17 worse, 6
mixed; the noise runs 341, 29, 20 and 5, and 341, 32, 19 and 3. By family
(better, worse, mixed): `ai-fight-*` 6, 6, 1; `ai-fuzz-*` 1, 3, 2;
`ai-mission-*` 3, 2, 0; `ai-objective-*` 6, 3, 3; `ai-pair-*` 4, 2, 0;
`ai-separation-*` 1, 0, 0; `ai-skill-*` 4, 1, 0. These are the numbers the
2026-12-22 try's base gave, and the reverse of its change. All 446 pass on
every binary.

**The firing moment (the change against the change plus the rule, each with
its two noise runs).**

| | Without the rule | With it |
| --- | --- | --- |
| Slip while firing, RMS | 0.34 (0.35, 0.35) | 0.32 (0.32, 0.31) |
| Time firing, ticks | 50,506 (53,859, 48,855) | 39,766 (46,964, 41,132) |
| Rounds | 10,444 (10,518, 10,052) | 9,418 (9,600, 8,952) |
| Hits | 2,813 (2,983, 2,714) | 2,839 (2,828, 2,729) |
| Gun kills | 35 (35, 27) | 46 (35, 37) |
| Pipper error while firing, RMS | 0.35 (0.30, 0.20) | 0.34 (0.26, 0.28) |
| Runs better, worse, mixed for the friendly side | noise 10, 10, 8 and 10, 10, 4 | 9, 11, 2 (noise 8, 11, 6 and 13, 16, 6) |

The base (ff40df85) gave 11,081 rounds, 3,008 hits, 37 gun kills, a pipper
error of 0.18 degrees and a slip of 0.33 degrees while firing on this sample.
The 1v1 runs, which the noise hardly moves, show the rule's effect on its
own: rounds 5,203 to 4,629, hits 1,464 to 1,429, gun kills 4 and 4. On the
fight sample 385 of 446 runs were identical with the rule and the rest within
the noise (gun rounds 4,153 to 3,841, hits 1,018 to 897, gun kills 64 to 59).
The slip while firing is already a third of a degree; the rule takes off a
tenth of that, and only shortens the bursts. Not shipped; the trial patch is
kept outside the repository for John's decision.

**Lane comparison.** The whole AI lane and the 76 `ai-strike-*` scenarios
ran on ff40df85 and on the change with the same settings (`--jobs 10` and
`--jobs 8`, the same imported profile in RAM, `--keep-failed-data`). AI lane:
896 of 903 passed on both, and no scenario changed its outcome; 313 logs are
identical, 261 runs print the same checksums, 590 differ. The seven failures
are the 2026-12-21 seven, none of them the rudder's: the four
`ai-missile-*` drivers that need the release `missile_energy_cost` example and
the imported menu pack (0 s, not run), `ai-ils-terrain-fra-a9` ("Separation
200 nm does not fit this setup"), and `ai-regress-envelope-edge-flap` (eight
activity-flapping anomalies on both, the same aircraft, within 25 ticks of
each other except Enemy 1-4, at 16.0 s on the base and 36.0 s with the
change, the reverse of the try's move) and `ai-regress-visual-incoming-flap`
(one on both, 2 ticks apart). Not loosened, not added to a known list.
`ai-probe-matrix`, `ai-probe-bombers` and `ai-probe-support` pass on both:
in the matrix all 3,744 debriefs are identical and the invariant peaks moved
in 1,092 cases; in the bomber set 42 of 252 debriefs and in the support set 8
of 252 differ in detail, none in outcome.

**Strike scenarios.** All 76 `ai-strike-*` pass on both; 66 logs are
identical and 10 differ, the same ten the try changed (`ai-strike-b52-jammer`,
`-b52-quick-wing`, `-commit-aaa`, `-defended`, `-jammer-rings`,
`-stealth-control-2s6`, `-stealth-sa6`, `-tu160-antiship`,
`-tu160-quick-wing`, `-tu26-quick-wing`), from the striker's first
defending. Their summaries keep their releases, impacts, kills, egress,
losses and target damage; only the closest approach, lowest height and reach
margin move by a few feet.

**Golden fingerprints (Linux).** Only `ai/mission-engagement` moved:
0xd9dccdb5023a9c70 to 0x04f3626ccd256ab1, its value before the try. Every
other total is unchanged. The trial rule left every total as it is. The macOS
constants were not edited; they are compared on macOS only and need
refreshing there.

## Gun rounds carry the aircraft's velocity (2026-12-22)

John decided on 2026-12-22 that "Bullets should carry momentum of the
aircraft moving" (opinionated, T.O.R.E, John, 2026-12-22; a departure from
retail): a round leaves at the launcher's velocity plus the muzzle velocity
along the barrel, for every gun, the player's included ([the rule and the
sight](../spec/gunsight-targeting.md#rounds-carry-the-aircrafts-velocity-2026-12-22),
[the AI](../spec/ai-gun-employment.md#rounds-carry-the-aircrafts-velocity-2026-12-22)).
No scenario was added: the change is measured on the samples below and held
by the lane and the unit tests.

**How it was measured.** The same local probe tally and the same two samples
as the sections above (not committed), with one addition: the mean range to
the target on the ticks a round was asked for. Base caebdcf1 and the change
ran with the same settings (the same imported profile in RAM,
`--keep-failed-data`; `--jobs 8` for the base and 6 for the change, the two
sharing the machine). The noise runs put a constant 0.001 or -0.001 pedal on
the base's every step the rudder is otherwise centred. The base's lane ran
before the range was added, so the fight sample's base range is the noise
runs'. Measured on 2026-12-22.

**Gun-tracking sample (320 runs).** Base, change, then the two noise runs:

| | Base | Change | Noise |
| --- | --- | --- | --- |
| Gun rounds | 10,444 | 10,949 | 10,518; 10,052 |
| Gun hits, share of rounds | 2,813, 26.9% | 3,153, 28.8% | 2,983, 28.4%; 2,714, 27.0% |
| Gun kills | 35 | 66 | 35; 27 |
| Friendly losses (the probe's side, player included), enemy losses | 112, 23 | 147, 22 | 111, 22; 108, 20 |
| Pipper error while firing, RMS | 0.35 degrees | 0.32 | 0.30; 0.20 |
| Mean range to the target when firing | 5,068 ft | 6,173 ft | 4,889; 6,021 |

By the enemy's skill (gun hits, gun kills): Novice 531, 6 to 703, 15 (noise
503, 5; 584, 5); Average 626, 9 to 655, 14 (729, 13; 621, 8); Experienced
890, 10 to 877, 18 (865, 9; 742, 6); Ace 766, 10 to 918, 19 (886, 8; 767,
8). Gun kills rose at every skill beyond the noise; hits rose for Novice and
Ace and stayed in the noise for the other two.

By the start (1v1 runs; rounds, hits, mean range):

- **Head-on**: 3,198 rounds, 621 hits, 7,860 ft to 865, 219, 5,464 ft (noise
  3,200, 625, 7,860; 3,186, 622, 7,866). Friendly losses 46 to 72 (noise 46,
  46). The round now closes at its muzzle speed plus the shooter's own speed,
  so the opening burst of three or four rounds hits in 26 more cases; one hit
  leaves the probe's unflown aircraft to crash later (the base shows the same
  in the cases its first burst hit), so the fight ends after the first pass
  and fewer rounds are fired. These losses count as crashes, not gun kills.
- **Astern (tail chase)**: 1,117, 541, 2,319 ft to 1,061, 584, 3,778 ft
  (noise 1,116, 546, 2,343; 1,112, 547, 3,617). Hits per round 48% to 55%,
  beyond the noise (49%).
- **From the side**: 888, 302, 4,421 ft to 1,019, 399, 4,786 ft (noise 896,
  302; 884, 295). Hits per round 34% to 39%.

The 2v2 and 4v4 runs: gun hits 673 and 676 to 926 and 1,025 (noise 598 and
912; 644 and 606), gun kills 9 and 22 to 22 and 40 (noise 7 and 24; 5 and
18).

**Time of flight, worked.** A fighter at 800 ft/s firing an M61 (2,933 ft/s)
at a target 2,000 ft ahead flying 500 ft/s: in a tail chase the rounds took
0.82 s and now take 0.62 s; head-on 0.58 s and now 0.47 s. A forward gun's
rounds close at the muzzle speed plus the shooter's speed along the line of
fire either way; only a tail gun's rounds close more slowly (a fighter on a
B-52's course and speed is now closed at 2,933 ft/s, not 3,683). The gun's
range for the sight and the AI is unchanged (7,500 ft for the M61).

**Fight sample (446 runs).** Base, change, noise:

| | Base | Change | Noise |
| --- | --- | --- | --- |
| Kills | 1,124 | 1,122 | 1,092; 1,109 |
| Friendly losses, player included; enemy losses | 707; 751 | 710; 760 | 718, 740; 684, 767 |
| Gun rounds, hits | 4,153, 1,018 | 4,353, 841 | 5,006, 833; 3,500, 782 |
| Gun kills | 64 | 51 | 33; 74 |
| Pipper error while firing, RMS | 0.68 degrees | 0.63 | 0.42; 0.70 |
| Mean range when firing | (not recorded) | 5,026 ft | 4,933; 4,057 |

Everything is inside the noise; no fight changed its pass or fail, and 102
runs are byte-identical (they fire no gun). The base reproduced the earlier
2026-12-22 section's figures exactly.

**Turret gunners.** The retail calibration probe
(`tail_gun_tests::print_the_tail_gunners_hit_shares`, the retail B-52 and
Tu-95 guns, the fighter 1,250 ft dead astern on the bomber's course and speed)
now gives Ace to Novice 62%, 47%, 33% and 22% of rounds hitting, where it gave
74%, 60%, 45% and 30% (John's 75, 60, 45 and 30). So
`a_tail_gunner_hits_with_johns_share_of_its_rounds_at_the_reference_geometry`,
which runs only with a retail install, fails for Novice (22% against 25 to
35%). The rounds now close on the fighter at the muzzle speed instead of the
muzzle speed plus the bomber's, so they fly 0.43 s instead of 0.34 s; the
mean miss is unchanged (1 to 3 ft) and the scatter grows by about 13% (RMS
miss 38 to 44 ft at Ace). Scaling `AIM_ERROR_DEG` by 0.8, to 0.80, 0.58,
0.42 and 0.30 degrees, restores 72%, 58%, 44% and 29%, inside the test's 5
points. **Answered (John, 2026-12-22): keep it as is**: no refit; the test
now expects 62%, 47%, 33% and 22% (`gunner::REFERENCE_HIT_SHARE`). In the six
bomber fights (`ai-*-vs-su27-2v2`, `ai-*-quick-mission-2v2`) the turrets
fired 711 rounds for 16 hits on the base and 846 for 15 on the change, too
few to tell apart.

**Lane comparison.** The whole AI lane, the 76 `ai-strike-*` scenarios and the
other lanes' gun scenarios (`flight-b52-tail-gun`, `flight-tu26-tail-gun`,
`flight-tu95-tail-gun`, `flight-ac130-*`, `a2g-gun-key`, `replay-rec-guns`,
`replay-rec-other-weapon-sound-guns`, `replay-rec-threat-gun`,
`replay-rec-threat-hit`, `net-server-hunt`, `net-server-pvp`,
`net-convert-capture`, `net-server-smoke-pvp`, `net-server-fight`) ran on
both.

- AI lane: 896 of 903 passed on the base. The change first failed four more,
  `ai-b52-quick-mission-2v2`, `ai-tu95-quick-mission-2v2`,
  `ai-tu95-vs-su27-2v2` and `ai-probe-bombers`, all on the probe's check
  "tail gun fired out of arc": it measured the round's flight line, which
  for a tail gun lies farther off the tail than the barrel (a barrel 25
  degrees off inside a 30 degree arc sends its rounds 34 degrees off). The
  check now measures the barrel (`combat::gun_barrel_for`), and all four
  pass. The other seven failures are the known seven of the sections above.
  379 runs are byte-identical, 451 differ, 73 print no checksum.
- Strike: all 76 pass on both, and every summary (releases, impacts, kills,
  egress, losses, target damage) is the same except `ai-strike-strafe`'s
  Novice case, which hits 10 of 10 but leaves its target at 7 of 150 hit
  points instead of killing it; the base gives the same with the 0.001 pedal,
  so it is noise. The AC-130's orbit kills its target with 1,554 rounds
  (1,555 before).
- Gun scenarios: 101 of 102 on both. `net-server-smoke-pvp` fails on both
  ("the observer never drew frames with aircraft in them"), alone on a quiet
  machine as well, so it predates the change.

**Golden fingerprints (Linux).** Only `combat/guns-and-damage` moved:
0xa4006556d72efc12 to 0x2ceec2bbba685776. The other 26 totals are unchanged.
The macOS constants were not edited; they are compared on macOS only and
need refreshing there.

**Not run.** The windowed `flight-livefire-*` scenarios (they open a game
window) and the full battery.

## Staying inside the envelope (2026-12-23)

John's rule (opinionated, T.O.R.E, John, 2026-12-23): "the AI should not
intentionally fly a plane outside its envelope or dangerously hit the edge of
it's envelope, all the AI had to was cut throttle and add brakes and recover".
The margins and the recovery law are agent decisions
([the rule, the law and the priorities](../spec/ai.md#staying-inside-the-envelope-2026-12-23)).
Base 393fe306; the "base" of the envelope scenarios and the roster flights is
the change with its three parts switched off (the planned top speed cap, the
recovery and the full-aft stick), since the base has no `--ai-envelope-probe`.
Measured on 2026-12-23 with the imported profile in RAM.

**Scenarios** (`tools/battery_scenarios/ai_envelope.py`, lane `ai`): each is
one `--ai-envelope-probe` run of a lone AI aircraft with its default stores
and a full tank, or several as `then` steps.

| Scenario | What it checks | Base | Change |
| --- | --- | --- | --- |
| `ai-envelope-b52-full-power-12k` | John's replay: the B-52 at 405 kt at 12,000 ft, straight flight at its planned top speed for 180 s; no recovery, never under a 1 G limit, under 0.96 of overspeed | broke up at 42.2 s | passes: 391 kt, 0.945 of overspeed at most, no recovery |
| `ai-envelope-b52-recover-past-edge` | from 430 kt (past the G edge, at the overspeed speed): a recovery from the first second, over within 20 s, above 11,000 ft, ending inside its margins | broke up at 22.7 s | passes: recovers in 3.7 s, lowest 11,878 ft |
| `ai-envelope-b52-recover-dive` | from 420 kt and 20 degrees nose down: the same, above 7,000 ft | broke up at 8.0 s | passes: recovers in 5.6 s, lowest 8,352 ft |
| `ai-envelope-roster-recover` | the hybrid B-52 from 430 kt, and the B-2 (455 kt), Tu-95 (420), C-130 (330), F-4 (880) at 12,000 ft and the F-22 (1,130) at 5,000 ft | B-2 broke up at 29.7 s, Tu-95 at 48.6 s; the C-130 spent 61.5 s under a 1 G limit | passes: each recovers within 6 s (the hybrid B-52 in 2.5 s, losing 1 ft) and ends inside its margins |

**Roster flights.** Every fixed-wing AI aircraft (66 records)
at 5,000, 12,000, 25,000 and 35,000 ft, started at its new planned top speed
and left to fly straight with no target for 180 s, 256 flights on each binary.
Base: five lost (the B-52 at all four altitudes, 46 to 56 s, each past 1.03 of
overspeed, and the E-2 at 5,000 ft at 148 s), 33 flights with time under a
1 G limit (the B-52, B-2, C-130, AC-130, E-2, Tu-95, F-117 and A310 among
them, up to 113 s). Change: none lost and only three flights under a 1 G
limit, for 5 to 7 s, the A-7, A-7 (V) and F-117 at 35,000 ft: they start
above their loaded ceiling, where no speed gives 1 G, sink back into their
envelope as before, and on the way pass a 1 G edge for about a second, which
a short recovery takes care of. No other flight needs a recovery.

**Roster scan** (`--ai-envelope-scan`, which holds level flight at full power
with a plain pitch law from the planned top speed for up to 240 s, with the
AI's default stores and full fuel, and with no stores). The table lists every
aircraft that passes an edge on the legacy adapter, and the heavies and
transports asked about; "below 1 G" is past the fast G edge. On the hybrid
adapter no aircraft passes an edge (its fast-side hold keeps the G, and its
drag holds the speed under overspeed). The Su-25 and A-10 are above their
ceiling at 25,000 and 35,000 ft, the C-130, AC-130, E-2 and E-3 at 35,000 ft.

| Aircraft | Airbrake | Divisor (stores, no stores) | At 12,000 ft: G edge, overspeed, planned top (kt) | Full power from the planned top speed, legacy |
| --- | --- | --- | --- | --- |
| F14 | yes | 1.21, 1.14 | 837, 871, 804 | below 1 G: 35k (no stores) |
| A4E | yes | 1.30, 1.16 | 571, 589, 548 | below 1 G, overspeed, broke up: 35k (no stores) |
| F31 | yes | 1.31, 1.25 | 1352, 1479, 1297 | below 1 G: 35k, 5k (no stores), 12k (no stores), 35k (no stores) |
| MIG29 | yes | 1.29, 1.27 | 809, 869, 777 | below 1 G: 35k, 35k (no stores) |
| MIG21 | yes | 1.12, 1.10 | 831, 875, 797 | below 1 G, overspeed, broke up: 25k, 35k, 12k (no stores), 25k (no stores), 35k (no stores) |
| MIG23 | yes | 1.26, 1.19 | 891, 936, 855 | below 1 G, overspeed, broke up: 25k (no stores), 35k (no stores) |
| F22 | yes | 1.35, 1.32 | 1094, 1165, 1050 | below 1 G, overspeed, broke up: 5k, 12k, 25k, 35k, 5k (no stores), 12k (no stores), 25k (no stores), 35k (no stores) |
| F22N | yes | 1.35, 1.32 | 1094, 1165, 1050 | below 1 G, overspeed, broke up: 5k, 12k, 25k, 35k, 5k (no stores), 12k (no stores), 25k (no stores), 35k (no stores) |
| C130 | yes | 1.22, 1.22 | 300, 335, 288 | below 1 G, overspeed, broke up: 5k, 12k, 25k, 5k (no stores), 12k (no stores), 25k (no stores) |
| AC130 | yes | 1.22, 1.22 | 231, 259, 222 | below 1 G, overspeed, broke up: 5k, 12k, 25k, 5k (no stores), 12k (no stores), 25k (no stores) |
| E3 | yes | 1.34, 1.34 | 429, 446, 412 | below 1 G, overspeed, broke up: 25k, 25k (no stores) |
| IL76 | yes | 1.34, 1.34 | 450, 462, 432 | stays inside |
| E2 | yes | 1.06, 1.06 | 302, 319, 290 | below 1 G, overspeed, broke up: 5k, 12k, 25k, 5k (no stores), 12k (no stores), 25k (no stores) |
| YAK141 | yes | 1.13, 1.11 | 703, 774, 675 | below 1 G, overspeed, broke up: 5k, 12k, 25k, 35k, 5k (no stores), 12k (no stores), 25k (no stores), 35k (no stores) |
| F4B | yes | 1.29, 1.16 | 831, 889, 797 | below 1 G: 35k, 35k (no stores); below 1 G, overspeed: 5k (no stores); below 1 G, overspeed, broke up: 12k (no stores), 25k (no stores) |
| F4J | yes | 1.28, 1.16 | 831, 889, 797 | below 1 G: 35k, 35k (no stores); below 1 G, overspeed: 5k (no stores); below 1 G, overspeed, broke up: 12k (no stores), 25k (no stores) |
| F4E | yes | 1.23, 1.15 | 831, 889, 797 | below 1 G: 35k, 35k (no stores); below 1 G, overspeed, broke up: 5k (no stores), 12k (no stores), 25k (no stores) |
| F4 | yes | 1.22, 1.14 | 831, 889, 797 | below 1 G: 35k; below 1 G, overspeed, broke up: 5k (no stores), 12k (no stores), 25k (no stores), 35k (no stores) |
| A7 | yes | 1.30, 1.21 | 553, 591, 531 | below 1 G: 35k; below 1 G, overspeed, broke up: 25k (no stores), 35k (no stores) |
| F16C | yes | 1.32, 1.19 | 809, 879, 777 | below 1 G: 12k (no stores), 25k (no stores), 35k (no stores) |
| F104 | yes | 1.35, 1.13 | 767, 849, 736 | below 1 G, overspeed: 35k, 25k (no stores); below 1 G: 12k (no stores); below 1 G, overspeed, broke up: 35k (no stores) |
| B747 | no | 1.35, 1.35 | 436, 442, 419 | stays inside |
| A310 | yes | 1.23, 1.23 | 419, 424, 403 | below 1 G, overspeed, broke up: 35k, 35k (no stores) |
| M25 | yes | 1.33, 1.29 | 917, 976, 881 | below 1 G: 35k, 35k (no stores) |
| F16 | yes | 1.30, 1.19 | 809, 879, 777 | below 1 G: 12k (no stores), 25k (no stores), 35k (no stores) |
| MIG31 | yes | 1.26, 1.23 | 958, 1015, 920 | below 1 G, overspeed: 35k, 35k (no stores) |
| M2000 | yes | 1.23, 1.15 | 833, 851, 799 | below 1 G, overspeed, broke up: 35k (no stores) |
| F5E | yes | 1.24, 1.18 | 757, 758, 720 | below 1 G: 35k, 35k (no stores) |
| TOR | yes | 1.33, 1.14 | 918, 993, 882 | below 1 G, overspeed, broke up: 12k, 25k, 35k, 5k (no stores), 12k (no stores), 25k (no stores), 35k (no stores) |
| MF1 | yes | 1.27, 1.16 | 858, 879, 824 | below 1 G, overspeed, broke up: 35k, 25k (no stores), 35k (no stores) |
| B52 | yes | 1.64, 1.60 | 407, 429, 391 | below 1 G, overspeed, broke up: 5k, 12k, 25k, 35k, 5k (no stores), 12k (no stores), 25k (no stores), 35k (no stores) |
| B2 | yes | 1.50, 1.42 | 439, 462, 422 | below 1 G, overspeed, broke up: 5k, 12k, 25k, 35k, 5k (no stores), 12k (no stores), 25k (no stores), 35k (no stores) |
| F117 | no | 1.31, 1.25 | 563, 571, 541 | below 1 G, overspeed, broke up: 5k, 12k, 25k, 5k (no stores), 12k (no stores), 25k (no stores); below 1 G: 35k, 35k (no stores) |
| B1 | yes | 1.59, 1.51 | 645, 645, 612 | below 1 G, overspeed, broke up: 35k, 35k (no stores) |
| TU160 | yes | 1.74, 1.67 | 686, 684, 650 | below 1 G, overspeed, broke up: 35k; below 1 G: 35k (no stores) |
| F111 | yes | 1.45, 1.25 | 933, 1003, 896 | stays inside |
| TU26 | yes | 1.44, 1.39 | 739, 759, 710 | stays inside |
| TU95 | yes | 1.25, 1.19 | 377, 424, 362 | below 1 G, overspeed, broke up: 12k, 25k, 35k, 12k (no stores), 25k (no stores), 35k (no stores) |
| SU34 | yes | 1.20, 1.16 | 888, 931, 852 | stays inside |
| A7V | yes | 1.28, 1.21 | 553, 591, 531 | below 1 G, overspeed, broke up: 35k, 25k (no stores), 35k (no stores) |
| F16E | yes | 1.30, 1.19 | 809, 879, 777 | below 1 G: 12k (no stores), 25k (no stores), 35k (no stores) |
| F16F | yes | 1.30, 1.19 | 809, 879, 777 | below 1 G: 12k (no stores), 25k (no stores), 35k (no stores) |
| F31E | yes | 1.31, 1.25 | 1352, 1479, 1297 | below 1 G: 35k, 5k (no stores), 12k (no stores), 35k (no stores) |
| F31F | yes | 1.31, 1.25 | 1352, 1479, 1297 | below 1 G: 35k, 5k (no stores), 12k (no stores), 35k (no stores) |
| F31V | yes | 1.31, 1.25 | 1352, 1479, 1297 | below 1 G: 35k, 5k (no stores), 12k (no stores), 35k (no stores) |
| F5EE | yes | 1.24, 1.18 | 757, 758, 720 | below 1 G: 35k, 35k (no stores) |
| F5EV | yes | 1.24, 1.18 | 757, 758, 720 | below 1 G: 35k, 35k (no stores) |
| M2000E | yes | 1.23, 1.15 | 833, 851, 799 | below 1 G, overspeed, broke up: 35k (no stores) |
| MIG29V | yes | 1.29, 1.27 | 809, 869, 777 | below 1 G: 35k, 35k (no stores) |

So the B-52's case is general: 44 of 66 records pass their G edge at full
power somewhere and 28 break up there, and for the B-52, B-2, F-22, F-22N and
Yak-141 at every altitude scanned. The AI never holds full power past its
planned top speed (the throttle law targets it), so the planned top speed's
margins are what keep it inside; the recovery is for dives and starts past
an edge.

**Battery, base against the change** (the whole `ai` lane, 907 scenarios,
and `ai-strike-*`, 76 in the flight lane; `--jobs 6 --timeout-scale 2`, each
binary with its own data root). `ai-strike-*`: 76 of 76 pass on both. `ai`
lane: 896 of 907 pass on the base and 900 on the change. The four new
`ai-envelope-*` scenarios are the difference (the base has no
`--ai-envelope-probe`; the same four fail on the change with its parts
switched off, as the table above says). The same seven fail on both, for
the same reasons, none of them this change's: the four missile-prediction
regressions need a release build of the `missile_energy_cost` example and an
imported menu pack, `ai-regress-visual-incoming-flap` and
`ai-regress-envelope-edge-flap` report activity flapping, and
`ai-ils-terrain-fra-a9` never gives its land order. No threshold moved.

Of the 830 probe runs, 246 end in a different state (positions, speeds,
rounds) and 3 with different losses:

- `ai-b52-quick-mission-2v2`: John's case in the lane. On the base both enemy
  B-52s broke up past overspeed (their pilots ejected at 47.5 and 50.8 s)
  and the friendly AI B-52 was lost at 48.5 s, which the mission debrief
  counted as a win; on the change all three fly on.
- `ai-fuzz-0028`: the friendly F-14 wing is lost on both, a few seconds
  earlier on the change; two enemy A-4Es the base lost at 189.7 s are not.
- `ai-rtb-after-win-2v15-pgu`: two enemy F/A-18s on their way home collide at
  790 s at 8,000 ft (a mid-air collision, an anomaly the probe tolerates)
  where on the base they were already holding at marshal. Their asked speed
  home is lower now; the collision is one of 247 mid-air collision lines in
  the lane against 245 on the base.

Across the fight sample (`ai-fight-*` and `ai-pair-*`, 252 runs) every run
ends with the same losses: 92 friendly and 164 enemy aircraft on both. Across
the lane 534 friendly and 630 enemy aircraft were lost on the base, 534 and
632 on the change. No AI aircraft ends with `cause=overspeed` on the change
(two on the base, both in the B-52 quick mission).

**Golden fingerprints** (Linux; `TORE_GOLDEN_VERBOSE=1`, the base built from
393fe306): of 428 recorded parts only the 41 of `ai/airfield landing`
(seconds 10 to 400) move. Its Rafale flies to the airfield and marshal at the
airfield sequence's speeds, which are built from the planned top speed
(marshal at (maximum + corner) / 2). The decision functions, controllers,
mission engagement and the airfield departure keep their values. The macOS
constants in `crates/tore-sim/src/golden_tests/ai.rs` were not touched; the
`AIRFIELD` one will need re-recording on macOS.

**Cost.** A 15 v 15 probe of 3,600 ticks (debug build, the machine shared
with the battery): 13.6 s of CPU on the base and 14.6 s on the change, the
mean of six runs each (the spread of one binary is 2 to 3 s). Reading the G
edge every tick, before the rounding of
[the rule](../spec/ai.md#staying-inside-the-envelope-2026-12-23), cost
about 30 percent.
