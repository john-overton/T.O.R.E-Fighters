# Behavior provenance and acceptance

> **T.O.R.E: Tasteful Opinionated Reverse Engineered.**
> The thing being reverse engineered is the *experience*, not the executable. We
> trace what a player does and what the game does back, down to the numbers they
> would notice. How the original code achieved it is history: useful evidence,
> never a blueprint. If a sentence below reads like an instruction to reproduce
> the original's internals, it is out of date.
> <!-- tore-header v2 -->

Provenance answers **where a behaviour came from**. It does not decide whether a
behaviour is acceptable. Acceptance is decided by the parity target in
[AGENTS.md](../AGENTS.md): does a player experience what they experience in
Fighters Anthology?

User direction, 2026-09-15: prioritize recovering and implementing features that
exist in Fighters Anthology. A plausible simulator feature is not evidence that
FA contains it. This policy applies to implementation plans, coverage summaries,
format research and acceptance reports.

## Describe origin separately from completion

| Origin | Meaning | Required documentation |
| --- | --- | --- |
| **Spec-derived** (default) | Implemented from a behaviour spec in [`spec/`](spec/) that describes what the player experiences | The spec file, the numbers tested against, and anything the spec left unknown |
| Native | A code path reconstructed from the reviewed original executable's control flow | Source build/hash or linked source identity; routine/field/caller; trigger, inputs, units, ordering and outputs; unresolved branches |
| Fitted | An implementation approximation authored because a behaviour is not yet specified, or because the host needs something the original did not have | Exact rule/constants, reason, known difference or uncertainty, and runtime scope |
| Opinionated | A deliberate design choice. Say whether John requested it (with request and date) or an agent chose it | Intended departure from original behaviour, scope/default and acceptance criteria |
| Unknown | Insufficient evidence to establish existence, meaning or behaviour | Missing evidence and next research step; keep unavailable/unimplemented where required |

**Spec-derived is the default for gameplay code.** "Native" is a label that
records where a behaviour came from. It is not a requirement, not an acceptance
gate, and not a reason to block, revert or withhold working behaviour. A
`fitted` or `opinionated` component is acceptable as shipped behaviour and does
**not** have to be replaced by a `native` one before acceptance. Replace it when
a spec shows the player would notice the difference.

“Authored” alone is ambiguous: say whether the choice is fitted or opinionated,
and for opinionated say who chose it. An implementation choice made by an agent
is **not** user-directed merely because the user requested the broader feature.
Do not retroactively attribute a fitted constant or design to the user. A user
request to investigate a feature is not permission to invent its behaviour.

A feature may contain several origins. Split the feature into components rather
than applying one label to an entire hybrid system. Native assets or PT
parameters do not make the equations consuming them native. Native Rust code
means the host technology; it does not establish original-game provenance.

## Research-mode recovery steps

These steps apply **in research mode only**, when recovering behaviour from the
original executable. They track how far a recovery has progressed. They are
**not** completion columns for a gameplay feature, a gameplay feature is
complete when it matches its spec, whatever its provenance.

1. **Source established:** identify the behaviour, conditions, producers,
   consumers and exact build. State whether evidence is static code, resource
   data or retail observation. A symbol name alone is not a behavioural
   specification.
2. **Translated and tested:** confirm the reviewed contract with explicit inputs,
   state, time and randomness. Test source-derived expected outputs and boundary
   conditions. Label diagnostic helpers as diagnostic.
3. **Specified:** write the player-visible behaviour and its numbers into
   [`spec/`](spec/). This is where research ends and implementation begins.

Two former columns are retired. **"Runtime connected"** described wiring a
translated code path into the running game; under parity by expression of
feature, implementation works from the spec instead, so it is no longer tracked
for gameplay. **"Retail compared"** remains unavailable: John confirmed on
2026-09-15 that a useful retail flight comparison cannot be run. That is a
recorded evidence limitation, not a prerequisite and not a claim of parity.

Synthetic tests can validate arithmetic and invariants. Deterministic replay can
validate repeatability. Neither establishes retail trajectory parity.

## Planning and reporting rules

- Work from specs. When a spec is missing a number, that is a research task:
  say so, choose a documented value, and label the component `fitted` or
  `opinionated`. Do not invent a *feature* Fighters Anthology does not have.
- Existing fitted behaviour stays explicitly identified. Do not silently remove
  it or expand it, and do not relabel it `native` without the evidence, but it
  needs no replacement to be acceptable.
- Research-mode labels and implementation status are tracked separately. A
  fitted substitute does not close a *research* item; it can perfectly well close
  a gameplay one.
- Use [`formats/`](formats/) for recovered source facts, [`spec/`](spec/) for
  player-visible behaviour, [`baselines/`](baselines/) for methods and measured
  evidence, and [`parity-plan.md`](parity-plan.md) for sequence. Link between
  them rather than duplicating specifications.
- Correct stale status claims in place. Historical measurements remain valid as
  measurements, but supersede misleading completion/acceptance descriptions.
- Scope “parity”: name the feature and the remaining mismatch a player would
  notice. Separate missing implementation from missing original-game comparison.
  Exact legacy clock artifacts and cross-platform bit identity are not product
  requirements; document numerical differences that affect behaviour.

## Current flight examples

Labels describe origin only. None of these is a blocker.

| Component | Origin | Notes |
| --- | --- | --- |
| Ejection control, seat capability and separate pilot object | Spec-derived | [Manual and reviewed source](formats/ejection.md) |
| Seat impulse, descent, survival and recovery estimate | Fitted, agent decisions 2026-09-23 | [Ejection rules](spec/ejection.md) |
| 70% automatic-ejection chance each qualifying second | Opinionated, requested by John 2026-09-23 | Independent deterministic stream per pilot; manual escape is unaffected |
| No automatic ejection for an undamaged aircraft above 200 AGL | Opinionated, requested by John 2026-09-23 | Hard guard before recovery assessment |
| Warning/stall timers, spin entry/recovery predicates | Native | Translated and tested; initial stall classification is fitted |
| Stall control/lift attenuation | Native arithmetic | Connected in hybrid; clean-envelope reference speed and later force integration are fitted |
| Timed warning-transition rotation (“tumble”) and stalled movement fall | Native | Tested with both PTs and imported tables; legacy/hybrid unchanged |
| Loaded normal controls, rudder/auxiliary rates, departure→force→movement | Native translations with authored driver | Tested for both PTs; turbulence bypass and host clock/device/fuel producers are fitted |
| Overspeed shake from 95% of top speed and timed loss above the limit | Shake numbers are fitted agent decisions from 2026-09-29; failure timing and odds are opinionated, requested by John 2026-10-01 | [Overspeed](spec/overspeed.md); `flight::check_overspeed`, `g_effects::overspeed_shake`. Shake is a view offset only |
| World edge: warning at 100 nm, loss at 105 nm past the map rectangle; AI lost without a kill | Opinionated, requested by John 2026-09-29; distances and the nearest-point measure are agent decisions | [World edge](spec/world-edge.md); `terrain::edge_distance_nm`, `Ledger::lose_without_credit` |
| The gear cannot be raised with weight on the wheels | Spec-derived from John's observation of the retail game, 2026-09-30 (retail itself not traced) | [Gear on the ground](spec/gear-on-the-ground.md); `State::command`, `State::weight_on_wheels` |
| Message `Ground sensor preventing gear retraction` on each refused gear press | Opinionated, requested by John 2026-09-30 | Retail shows nothing; a seat-addressed cue like every cockpit message |
| Weight-scaled stall speed: slow edges of the 0 to 2 G envelope rows grow with the square root of the weight over a reference weight (empty weight times a fraction fitted for each aircraft), fading out by the 4 G row | Opinionated, requested by John 2026-09-29; the rule is an agent decision, and the per-aircraft reference fractions are fitted (agent decision, 2026-09-30) to John's unsourced liftoff and approach ranges | Departs from the retail polygon data on purpose; hybrid adapter only, `--retail-stall-speeds` restores it. [Rules](spec/takeoff-ground-contact.md#weight-scaled-stall-speed), [results](testing/lane-flight.md#weight-scaled-stall-speed-2026-09-29) |
| Ground, terrain and object contact | **Opinionated** | Reclassified 2026-09-15. Contact behaviour is authored to match what a player experiences on a runway and deck; it is no longer waiting on a recovered native producer |
| Off-airfield touchdown of helicopters, the V-22 in helicopter mode and hovering AV-8/Yak-141: sink at most 10 ft/s, ground speed at most 20 kt (10 kt for the jets), slope under 10 degrees, not water, any flat object top; any excess is a crash. On airfields, for every aircraft, over the landing limits but inside a hard-landing band damages the gear and survives | Opinionated, requested by John 2026-10-12 | The band (sink and side speed 2 times the limit, forward speed, roll and pitch 1.5 times), the V-22 nacelle threshold (75 degrees), the jet nozzle threshold (60 degrees), the 16 ft minimum roof and the 8 ft airfield-roof rise are fitted agent decisions. [Rule](spec/touchdown.md) |
| Clean-envelope stall-entry gate | Fitted | Runtime behaviour; acceptable as shipped |
| Response filters, trim/alignment, continuous spin coupling | Fitted | Runtime behaviour; acceptable as shipped |
| `sideslip_drag=0.5` in both aircraft models | Fitted | Chosen by the implementation, not requested by John and not extracted from FA |
| Achieved G/applied-rate diagnostic snapshot | Diagnostic instrumentation | Measures our adapter; does not prove retail exposes equivalent channels |
| Sustained controller rumble | Opinionated, requested by John | Mapping still to be designed |
| AI decision, timing, pursuit, targeting, weapon-service, wing, threat and route components | Spec-derived | `tore-sim::ai`, from [the AI spec](spec/ai.md) |
| Per-actor AI controller sequencing those components | Spec-derived | `ai::controller`; the sequence is the spec's proposed host API, the rules stay in the components |
| Per-actor AI runtime: own sensors, own stores, own flight model, ammunition debited before a launch event | Spec-derived | `ai::mission`; missile physics are not duplicated, the host's existing combat code realises each launch |
| Skill-scaled AI visual awareness, frozen aircraft memory and search activity | Spec-derived implementation of opinionated requirements and agent-authored defaults | `ai::awareness`, `ai::mission`, `ai::controller`; [component provenance and rules](spec/ai-awareness.md#component-provenance) |
| AI bomber pilot (B-2, B-52, Tu-160, Tu-26, Tu-95, chosen from the record's `b.BI` script): never attacks aircraft, skill-based go-straight, extend beyond 30,000 ft, jink inside it, 90-degree missile break with the wing, hits ignored | Native: the retail `B.AI` script's rules and numbers (retail-backed), with the 20,000 ft evade start opinionated (agent proposal accepted by the coordinator, 2026-12-19), the hold-on rule native threat perception, and the break end and strike hand-off fitted agent decisions | [B21](spec/ai.md#b21-the-bomber-pilot-2026-12-19); `ai::bomber`, `ai::controller` |
| AI search approach and orbit through the aircraft flight model | Fitted, agent-authored | [Search geometry and timing](spec/ai-awareness.md#searching-and-player-visible-activity); no imported original orbit claim |
| AI lookout, contact-permitted leader release, incoming tracer/hit defense and threat arbitration | Spec-derived implementation of opinionated agent rules | [Visual contact and incoming fire](spec/visual-awareness-under-fire.md); no F-22 radar-signature change or private shooter identity |
| Anonymous close-pass cue and controlled air/ground gun probes | Fitted, agent-authored | [Cue thresholds](spec/visual-awareness-under-fire.md#perceiving-incoming-fire), [fixture constants](DEVELOPMENT.md#visual-contact-and-incoming-fire-probes); no claim of modeled cockpit acoustics or autonomous ground firing |
| AI visibility without cloud/night attenuation | Fitted clear-air assumption | Terrain is queried; weather visibility is not yet supplied to AI perception. [Integration limits](spec/ai-awareness.md#integration-baseline) |
| Shared missile awareness and AI defensive decisions | Spec-derived implementation of opinionated rules | [Warning eligibility, time assessment and device rules](spec/ai-awareness.md#missile-awareness-and-defense); `combat::threats`, `ai::defense` |
| Active seeker notch and defensive maneuver-time estimate | Fitted, agent-authored | Shared Advanced radar notch and conservative loaded-flight estimates, documented in [missile defense](spec/ai-awareness.md#skill-time-available-and-returning-to-the-fight) |
| RWR missile/emitter presentation | Manual-derived symbols with opinionated timing and incomplete-measurement markers | [RWR contract](spec/rwr.md) |
| Mission engagement, group objectives and Shift-4 objective stamps | Spec-derived implementation of opinionated requirements | [Assignment and perception rules](spec/ai-awareness.md#mission-roles-and-rules-of-engagement); no hidden target acquisition through mission metadata |
| Supporting-radar and visible-launch source association, report expiry, CAP/escort limits and objective layout | Fitted/opinionated agent defaults | [Numbers and scope](spec/ai-awareness.md#assignment-delivery-and-observed-attack-reports), [target layout](spec/target-window.md) |
| Quick Mission launch payload carrying side, wing, member, type and resolved experience | Spec-derived | `ai::launch`; every member of a wing carries the wing's menu level, with no jitter |
| AI steering curve shapes: linear roll-in below 7/8 maximum bank, cosine pitch authority, opposing-bank suppression, ceiling-before-terrain ordering | Fitted | The spec gives thresholds and floors, not curves; labeled in `ai::steering` |
| AI pursuit offset sign convention (lateral right, longitudinal ahead) and chased-displacement sign draw | Fitted | Signs unresolved in the source; labeled in `ai::pursuit` and `ai::tactics` |
| AI weapon-service half-second gate scope, 15 s window handling, blocked-path outcome | Fitted | Spec silent on the consequence; labeled in `ai::weapon_service` |
| Atomic allocate-then-debit release option | Opinionated, agent choice 2026-09-17 | Default off; the original debits before allocation |
| AI engagement pitch: half the relative altitude closed over the horizontal distance, bounded to plus or minus 30 degrees, zero when B04 refuses a climb | Fitted, agent choice 2026-09-17 | The evaluator is known not to be the line-of-sight pitch; `ai::fitted` |
| AI base pitch rate equal to the B44 turn rate for the same loaded G limit and speed | Fitted, agent choice 2026-09-17 | The spec gives no separate pitch rate; `ai::fitted`, `ai::steering::pitch_rate_deg_per_s` still reports it unresolved |
| AI zero-duration completion axis: the axis whose remaining difference over its rate is largest, heading winning ties | Fitted, agent choice 2026-09-17 | The spec names the inputs, not the selection function; `ai::fitted` |
| AI last-ditch candidate suitability: a split S needs 1.375 turn radii of altitude, a loop needs that and 100 ft/s above minimum speed, otherwise an equal draw | Fitted, agent choice 2026-09-17 | The spec records "some candidates redraw" without the conditions; `ai::fitted` |
| AI random-tactic menu: an equal draw among straight climb, straight dive, break left, break right and turnaround | Fitted, agent choice 2026-09-17 | Menu contents unrecovered; the five B13 maneuvers needing no target geometry; `ai::fitted` |
| AI remaining tactics after the best-attack and random draws both fail: pursuit | Fitted, agent choice 2026-09-17 | The spec says best attack ordinarily selects pursuit; `ai::fitted` |
| AI lead prediction: the target flies its own heading and pitch at its scalar speed for range divided by store speed | Fitted, agent choice 2026-09-17 | The B44 speed estimator and prediction time are open; the recovered 20000 ft bypass and 1600 ft ramp still apply; `ai::fitted` |
| AI pilot response to Realistic faults | Fitted, agent decisions; implementation requested by John 2026-09-28 | [Response rules and constants](spec/systems-damage.md#ai-pilot-response-to-faults); existing health thresholds and dummy exception retained |
| AI expiry retry and live-gun burst/recovery | Opinionated, agent choice 2026-09-28 | [Gun employment](spec/ai-gun-employment.md); implementation requested by John, constants chosen by the agent |
| AI fixed-barrel lead, collision-volume release gate and tracking controls | Fitted, agent-authored | [Rules and constants](spec/ai-gun-employment.md#physical-bursts-and-aiming); original policy unknown |
| AI missile burst and reload pacing after a shot: the weapon service restarts from search with the aircraft's own search delay | Fitted, agent choice 2026-09-17 | B42 leaves the consequence open; `ai::fitted` |
| AI store hit chance: fifty points scaled by how far inside its employment angular limit the store points | Fitted, agent choice 2026-09-17 | The original routine is opaque; `ai::fitted` |
| AI leader and singleton return to base: the private landing route a wingman flies, then the airfield landing | Fitted, agent choice 2026-09-17, landing added 2026-09-23 | B48 closes this for a wingman with an AI leader only; `ai::fitted`, [AI airfield sequences](spec/ai-airfield.md#landing) |
| AI mission of opportunity after a lost human leader: free engagement for the wing, a search of the wing's last known enemy positions (nearest first, 60 s within 2 nm of each), return to base when none is left or after 10 minutes without contact; a wing under weapons hold or self-defense goes home at once | Opinionated, requested by John 2026-09-30; numbers and edges fitted, agent decisions | `ai::opportunity`, [mission of opportunity](spec/ai.md#mission-of-opportunity-after-a-lost-human-leader) |
| AI takeoff and landing sequences, gates, marshal, parking and bug out | Spec-derived from the retail handler trace | `ai::airfield`, `ai::mission`; [rules and numbers](spec/ai-airfield.md) |
| AI airfield substitutes for the hybrid model: creeping turn for the stopped pivot, late-rotation nose, final speed 1.1 times minimum under the 293 ft/s cap, speed-aware flare, terrain clearance, catastrophe-only landing ejection guard, nose-down rollout, gate abeam rule, speedbrake, go-around, runway-only fallback layout and landing end, cancellable ordered landing, no formating on a grounded human leader; 2026-09-29: final speed floor at a 1.3 G lift margin, speedbrake closed below the path, go-around 150 ft below the path above 100 ft, AI positive G limit never below the hybrid model's own 1 G and low-speed ceiling | Fitted, agent choice 2026-09-23 and 2026-09-29 | Retail values alongside in [AI airfield sequences](spec/ai-airfield.md) |
| Quick Mission taxiway queue and runway-start takeoff clearance | Opinionated, requested by John 2026-09-23; spacing and cue scheduling fitted | [Placement](spec/quick-mission-menu.md#player-ground-start), [airfield radio](spec/airfield-radio.md) |
| AI wingman airport speech, display devices and runway depth correction | Fitted host integration of reviewed recordings and authoritative aircraft state | [Audio evidence and rendering regression](baselines/airfield-radio.md) |
| AI wingmen land at the player's selected airport | Opinionated, requested by John 2026-09-23 | [Orders](spec/ai-airfield.md#orders-and-warnings) |
| AI tactical re-evaluation cadence of 8, 6, 5 and 4 quarter seconds by level | Fitted, agent choice 2026-09-17 | The spec forbids a per-tick reroll but does not give the cadence; `ai::fitted` |
| AI host maneuver state numbers 19 and 20 | Opinionated, agent choice 2026-09-17 | B46 accepts 19 and 20 and rejects the rest; the original's state names are unknown, so the host only ever produces accepted numbers; `ai::fitted` |
| AI bank, lift and throttle feedback | Fitted, agent choice 2026-09-18 | [Input mapping](spec/ai.md#input-only-aircraft-control); B44 is a request reference, never an achieved-motion override |
| AI loaded speed limits and G limit read from the flight model's own envelope block | Fitted, agent choice 2026-09-17 | The spec names "loaded envelope limits" without the query; `ai::mission` |
| Quick Mission AI enabled by default and separate delta formations per wing | Opinionated, requested by John 2026-09-17 | Player leads friendly wing 1; five other independent leaders. Compatibility remains under `--fixture-wings`; [mission wings](spec/quick-mission-menu.md#mission-wings) |
| Quick Mission wing placement and formation steering projection | Fitted, agent choice 2026-09-17 | 512 ft slot spacing, 4096 ft between wing leader offsets, level stacking and a three-second leader-velocity projection. Exact rule and missing research in [mission wings](spec/quick-mission-menu.md#mission-wings) |
| Physical departure and controlled rejoin | Opinionated, requested by John 2026-09-18; thresholds fitted by agent | Separate trailing/breakout/intercept/stabilization/capture phases, coordinated approach priority and input-only motion. Public military procedures inform design, not retail provenance; [procedure and constants](spec/ai.md#physical-departure-and-rejoin) |
| Formation overshoot correction, turn coordination and shared render timing | Fitted, agent choice 2026-09-18 | Signed along-track regulation, bank-driven heading and matched camera/aircraft interpolation; [B43 host rules](spec/ai.md#b43-wing-commands-and-formation-variation) |
| Gun rounds carry the launcher's velocity: launcher velocity plus muzzle velocity along the barrel, for every gun on a moving aircraft, ship or vehicle (added 2026-12-22) | Opinionated, requested by John 2026-12-22 ("Bullets should carry momentum of the aircraft moving"); a departure from retail. The muzzle speed (the record's initial speed, retail's aircraft-speed share not added again), the spread about the composed line and the moving-frame lead are agent decisions | [Launch law and sight](spec/gunsight-targeting.md#rounds-carry-the-aircrafts-velocity-2026-12-22), [the AI](spec/ai-gun-employment.md#rounds-carry-the-aircrafts-velocity-2026-12-22) |
| AI stays inside its envelope: planned top speed 4 percent under the loaded 1.2 G edge and at most 95 percent of the overspeed speed; at or past an edge (98 percent of overspeed, or under 1 G past the fast edge) idle, airbrake, wings level, 5 degrees nose up and full aft stick until back under the planned top speed (added 2026-12-23) | Opinionated, requested by John 2026-12-23 ("the AI should not intentionally fly a plane outside its envelope or dangerously hit the edge of it's envelope, all the AI had to was cut throttle and add brakes and recover"); a departure from retail. The margins, the triggers and the recovery law are agent decisions; the flight model is unchanged and only queried | [Rule, law and priorities](spec/ai.md#staying-inside-the-envelope-2026-12-23), [measurements](testing/lane-ai.md#staying-inside-the-envelope-2026-12-23) |

Diagnostic tooling is not a new gameplay feature. Document its purpose and limits
without pretending it is recovered retail behavior or a user-chosen flight law.

AI runtime boundary details have one home in
[the live integration rules](spec/ai.md#live-integration-and-authored-boundaries).

| Component | Provenance | Rule and limitation |
| --- | --- | --- |
| AI geometric completion tolerance | Fitted, agent choice | One degree; original B13 equality is stricter |
| AI attack-state producer for warning delay | Fitted, agent choice | Current target equals launcher; original state producers remain unknown |
| AI preparation readiness | Fitted, agent choice | Selected store's required emission/support gates replace the former universal radar-off flag |
| AI default inventory | Opinionated, agent choice 2026-09-17 | Import each aircraft's PT default loadout; the universal four-missile/500-round fit is synthetic only |
| AI weapon identity and launch envelopes | Spec-derived | Actor-owned record, imported range/angle/altitude/class/support fields; host geometric projection is fitted |
| AI representative projectile count | Fitted, agent choice 2026-09-17 | One projectile per imported release, separate from imported actual-round debit |
| AI compatibility missile steering | Fitted | Owned weapon movement and actor emission; no full AI seeker activation or pitbull |
| AI device timing and decoy rolls | Spec-derived | Individual quarter-second releases and independent susceptibility-times-effectiveness rolls |
| AI decoy presentation and aftermath | Fitted, agent choice 2026-09-17 | Glint and unguided coasting, with constants in the live integration rules |
| AI movement exclusively through aircraft inputs | Opinionated, requested by John 2026-09-18 | No post-step pose or velocity overrides; [input-only contract and fitted controller](spec/ai.md#input-only-aircraft-control). Health restricts requested G and roll; physics owns achieved motion |
| Quick Mission home airport | Fitted, agent choice | Spawn point until the mission supplies an airport |
| Player wing keyboard shortcuts | Opinionated, agent choice 2026-09-17 | Documented in the input guide; recipient scope is friendly wing 1 |
| Wing command/reply phrase mappings and recordings | Spec-derived | Bounded original phrase-table import and PCM playback; [source evidence](formats/radio.md) |
| Radio queue, command interruption, individual addressing and formation status reports | Opinionated, agent choice 2026-09-18 | [Delivery and report rules](spec/ai.md#live-wing-command-and-radio-integration); no unverified voice substitutions |
| Target approach point and protect-me target resolution | Fitted, agent choice 2026-09-18 | Moving target point, tapered approach offsets and one-time observed-attacker assignment; original displacement and persistent policy remain unknown |
| Balanced line abreast | Opinionated, requested by John 2026-09-18 | Alternating right/left slots preserve echelon lateral positions; vertical stacking remains unchanged. [Geometry](spec/ai.md#b43-wing-commands-and-formation-variation) |
| Smooth close-formation wandering and routine slot transitions | Opinionated, requested by John 2026-09-18; parameters fitted by agent | [Variation limits, staged routes, shared intentions and emergency fallback](spec/ai.md#normal-formation-variation-and-transitions) |
