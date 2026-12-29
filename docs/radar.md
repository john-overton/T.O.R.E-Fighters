# Standard aircraft radar component

> **T.O.R.E: Tasteful Opinionated Reverse Engineered.**
> The thing being reverse engineered is the *experience*, not the executable. We
> trace what a player does and what the game does back, down to the numbers they
> would notice. How the original code achieved it is history: useful evidence,
> never a blueprint. If a sentence below reads like an instruction to reproduce
> the original's internals, it is out of date.
> <!-- tore-header v2 -->

Component guide. Implementation mode, 2026-09-16. John requested an aircraft
capability survey and a standard component plan. John then proposed using PT
radar/IR signatures with our own look-down, era, notch and jamming behaviour on
2026-09-16. John also requested era-dependent jammer effectiveness, directional
scope noise based on jammer location/distance, and the orientation-sensitive RCS
panel. John's subsequent scope clarification keeps TWS/RWS and IR air-to-air,
includes history and persistent clicked selection, retains detectable destroyed
aircraft, and leaves gamified IFF in the target view. John also specified
single-target tracking only, not multi-track. Air-to-ground awaits ground weapons
and object systems. These directions are requested; the formulas, constants and
preset assignments below are agent decisions, not values requested by John, and
they are gameplay tuning rather than retail measurements. The
[retail behaviour spec](spec/radar.md) owns all recovered numbers,
[source notes](formats/radar.md) own their evidence, and
[the baseline](baselines/radar.md) records what was validated.

## Review summary and scope

Status: **implemented**, 2026-09-16. Stages 1 to 4 of the delivery table below
shipped; stage 5's tuning pass is partly done, with no side-by-side review yet.
One common radar implementation serves every imported aircraft, with
data-driven profiles and an authored detection model. It covers air targets,
ownship radar and installed IR air-to-air sensors, contact history,
self-protection RF jamming, persistent mouse selection and radar-guided missile
support in the existing manual combat environment. It creates no AI, new missions
or autonomous target selection.

| Review item | Shipped behaviour |
| --- | --- |
| Retail inputs | Exact PT equipment and target signatures; SEE range/angles; ECM capability/statistics |
| Our detection rules | Square-root signature scaling, geometric look-down, radar/jammer generation matchups, notch and directional interference |
| Controls | Automatic RWS/TWS, installed IR air-to-air, M channel cycle, Y history, hover selector, selection bars and track-status text, persistent clicked selection and bearing-only jammer noise |
| Track timing | Immediate selection; 0.5-second weapon-track acquisition; selection clears on observation loss; 1-second unselected stale plot |
| Tracking limit | One selected target and at most one acquired fire-control track across radar and IR; other returns are search observations |
| Missile support | One target for launcher illumination; fire-and-forget radar/IR missiles retain separate launch targets |
| Aircraft differences | Profile parameters, never separate aircraft-specific radar code |
| RCS panel | Shared observer-relative aircraft signature, exposure contour and passive emitter symbols |
| Contact lifetime | Destroyed aircraft remain detectable while an airborne physical object remains; HP zero does not erase a return |
| Identification | Existing gamified target-view IFF stays; no separate radar IFF system |
| Deferred | A-G, HARM, ground-weapon/object systems, scan animation, false contacts, escort jamming and detailed IR/engine modelling |

The complete [aircraft capability/signature tables](spec/radar.md) are the data
review. The numerical rules below are the tuning review. The presets, square-root
curve and immediate launcher-support loss are deliberate agent choices and can be
changed independently of the rest of the component. The shipped curve makes
signature-10 targets detectable at about one third of nominal range.

## Player contract

Every aircraft has the same understandable radar controls. Its installed
hardware changes how far and where it finds contacts, how well it sees downward,
and which contacts it can track for a missile. A player can explain why a contact
is visible but cannot be engaged. No aircraft needs a separate radar
implementation or a special rule in the scope renderer.

The scope uses the recovered range ladder and the automatic RWS/TWS rule, and
shows the current mode and range prominently. A long-range RWS contact is useful
search information, not a promise of a missile lock. Shrinking range changes
scope scale and targeting mode; it does not improve the physical radar. The
retail art and fonts are retained.

## Profile, live state and presentation

The boundary is one typed profile set and one live sensor state per aircraft, in
`crates/tore-sim/src/sensors/`. It reuses the existing dependency-free SEE reader
in tore-formats and normalizes once when the aircraft equipment suite is
imported, never during rendering. There are no aircraft-name branches: every
sensor hardpoint resolves by its parsed signature channel, a missing optional
channel is an explicit valid equipment state, and a radar or ECM record with no
reviewed assignment loads as an unreviewed profile that never enables a flying
channel (EQ-1, 2026-11-06), rather than defaulting to F18R.

| Part | Owns | Does not decide |
| --- | --- | --- |
| Imported profile | Source identity, search and track volumes, look-down coefficient, authored notch/ECCM preset, component provenance | Selected target or screen pixels |
| Radar live state | Power/failure, search observations, the single fire-control track and loss reasons | Weapon ammunition or missile flight |
| Player sensor controls | Selected channel, display range, designation request, history preference | Hidden targets or detection probability |
| Scope presentation | Projection, original glyphs, selector and contact picking | Whether a radar lock exists |
| Weapon system | Seeker compatibility, launch envelope, required radar support, missile lifecycle | A duplicate radar detection test |

Units are the existing simulation feet and radians, with explicit field units. A
volume contains independent azimuth/elevation half-angles, minimum/maximum
distance and relative altitude bounds. Search and track stay independent,
including the cases where a non-radar sensor's track distance exceeds its search
distance. Unknown source flags are preserved in source configuration without
guessing gameplay meanings.

Environmental input: ownship pose and equipment state, target identity, pose,
velocity, category and radar signature, plus the existing terrain query. The
component returns contact observations with identity, bearing, elevation,
distance and search/track eligibility. A current observation stays distinct from
a historical plot. The renderer has no authority to make a hidden target
selectable.

Visually detected, IR-detected and radar-detected contacts are never collapsed
into one boolean. A visual target can remain designated while radar support is
absent, and the weapon system asks for the appropriate channel and target ID.

## The authored detection model

Retail equipment and aircraft data are the inputs; the shared detection model is
**opinionated**. It deliberately replaces the original detection calculation and
does not wait on the remaining native caller branches. The retail findings stay
in the spec so differences remain visible. No physics fidelity claim is attached
to this gameplay tuning.

For either radar volume, effective range is:

`min(nominal_range, nominal_range * sqrt(effective_target_radar_signature / 100) * L * N * J)`

Here L, N and J are range factors for look-down, notch and jammer effects. The
appropriate nominal search or track range is used, and its angle/altitude bounds,
power/failure state and terrain visibility are enforced independently. Zero
signature gives no ordinary radar return, and invalid negative or non-finite
inputs are rejected. The nominal value is a hard maximum: a large signature can
compensate for some interference but cannot extend detection beyond the installed
volume.

For a clean nose-on target in clear, level conditions this gives signature 100 the full range, signature
50 about 71 percent, signature 10 about 32 percent and signature 80 about
89 percent. For a 90-mile search radar the shipped examples are 90 miles for
F/A-18D, 63.6 for Rafale C and 28.5 for F-22A. Its 50-mile tracking volume gives
50, 35.4 and 15.8 miles respectively. These are gameplay results, not retail
measurements or real-aircraft detection claims. A-4E's 120 signature hits the
nominal cap in clear conditions but provides more margin under interference.

IR uses the target's separate IR signature and installed signature-2 SEE device.
The IR policy is specified below. Radar RCS/aspect, Doppler notch and RF jammer
factors never apply to the IR channel.

### Look-down and equipment generations

Clutter exposure C is zero for targets at or above ownship. Otherwise:

`C = clamp(max(downward_angle_deg / 45, 1 - target_height_agl_ft / 5000), 0, 1)`

The look-down factor is `L = 1 - (look_down_coefficient / 100) * C`. It uses
terrain height at the target, not height above sea level. This is an authored
range penalty inspired by recovered geometry; retail reduces signature and has
additional branches. The source coefficients give older sets distinct behaviour
without applying a second arbitrary year-based range penalty.

The following agent-authored presets cover additional notch/ECCM differences.
They are gameplay groupings, not recovered historical classifications. They are
assigned by installed radar record, with per-field overrides available when
porting another device. A preset is never selected from aircraft year alone, and
an unreviewed radar record loads as `Preset::Unreviewed` and never enables a
flying channel, instead of borrowing a preset.

| Preset | Radar records | Notch half-width, ft/s | Range factor at notch centre | Reference burn-through B, nmi | Angular coupling half-width / sidelobe floor |
| --- | --- | ---: | ---: | ---: | --- |
| Basic | F4BR, MIG21R, MIG27R | Disabled | 1.0 | 5 | 3 degrees / 0.05 |
| Transitional | F14R, B52R (B52-7, 2026-11-15, fitted: the Tu-160's record renamed, a long-range bomber set; the AC-130's class), TU160R (T160-6/7, 2026-11-16, fitted: the record B52R renames, so the B-52's class), A6R (F111-7, 2026-11-16, fitted: the A-6's attack and terrain-following set, the F-111F's radar; the F-14's class), TU26R (T26-7, 2026-11-16, fitted, agent decision: the Tu-26's own record, the same class as the B-52's), TU95R (T95-7, 2026-11-16, fitted: the same record renamed again, the B-52's reading) | 100 | 0.20 | 8 | 2 degrees / 0.02 |
| Advanced | F18R, MIG29R, SU24R, SU27R (the Su-27, Su-35 and, from SU34-7 2026-11-16, the Su-34's row; no new assignment), F22R, MIG31R | 60 | 0.45 | 10 | 1 degree / 0.005 |

Basic sets are primarily vulnerable to ground clutter and carry no Doppler notch,
rather than taking a second old-aircraft punishment. The advanced set resists
jamming and has a narrower notch but is not immune. SU24R's assignment follows
the zero look-down source grouping, not a historical claim, and remains a
deliberate tuning candidate. MIG31R's Advanced assignment is John's decision of
2026-11-08: it is the `F15R.SEE` record class, kept at its own decoded 124 nmi
search range (opinionated). Device parameters are named profile fields, so
future adjustments never require changing the common component.

### Notching

Notch speed is the absolute projection of the target's **ground-relative
velocity** onto the radar-to-target line of sight. Ownship-relative closing speed
is not used; it would incorrectly notch a matching-speed tail chase.
For an enabled notch with half-width W and centre factor F:

`N = 1 - C * (1 - F) * clamp(1 - notch_speed / W, 0, 1)`

The penalty is strongest when the target crosses the beam, blends out at W,
and needs clutter exposure. A target above the radar has no notch penalty in
this first model. Radar immunity and exact historical notch widths are not
claimed. These zero-Doppler retail records do not supply these widths;
notching here is an explicit requested departure from retail data behaviour.

### Era-dependent jamming and burn-through

The **jammer equipment** carries its own profile: generation, strength,
compatible radar band group and operating state. The radar carries a separate
resistance profile. The grouping is by technology generation, not the airframe's
service year. Early, transitional and late-Cold-War are design labels; no
particular real system's classified capabilities or exact historical transition
year is asserted.

Agent-authored effectiveness multipliers:

| Jammer generation against radar | Basic radar | Transitional radar | Advanced radar |
| --- | ---: | ---: | ---: |
| Early | 1.00 | 0.60 | 0.30 |
| Transitional | 1.30 | 1.00 | 0.65 |
| Late-Cold-War | 1.60 | 1.25 | 1.00 |

A newer radar resists old jammers, and newer jammers remain effective against old
radars. None of these matchups guarantees immunity or a lost lock. These are
agent-authored gameplay coefficients, not retail or real-world measurements.

### Installed ECM inventory and generation assignment

Nine distinct ECM records are installed across the imported fleet. Every one
carries an explicit reviewable generation assignment, recorded in code and never
derived from the associated radar preset or the PT year. An unreviewed ECM record
loads as `Generation::Unreviewed` and never enables a flying channel, instead of
borrowing a generation.

| Generation | ECM records | Aircraft carrying them |
| --- | --- | --- |
| Early | F4.ECM, MIG21.ECM | A-4E; MiG-21, MiG-23 |
| Transitional | F14.ECM, MIG29.ECM, SU24.ECM, TU160.ECM (T160-6/7, 2026-11-16, fitted: `B52.ECM` and `AC130.ECM` with 16 bytes changed) | F-14D; MiG-29; Su-25; Tu-160 |
| Late-Cold-War | F18.ECM, SU27.ECM, F22.ECM, MIG31.ECM | F/A-18D, Rafale C, X-31, Mirage 2000, Gripen; Su-27, Su-35; F-22A; MiG-31 |

F4.ECM and MIG21.ECM carry no radar-deception mode flag and a zero deception
chance, so the A-4E, MiG-21 and MiG-23 emit no RF noise at all and never reach
the matchup table above. That falls out of their own records, not from a tuning
decision. MIG31.ECM is byte-equal to SU24.ECM and SU27.ECM apart from its name;
John assigned it Late-Cold-War on 2026-11-08 (opinionated), the generation of
the identical SU27.ECM. F22.ECM has deception chance 50; every other RF record
has 30, the reference strength below. The [retail record
values](spec/radar.md#installed-ecm-records) are in the spec.

Update (T26-7, 2026-11-16): the Tu-26 carries `TU26.ECM`, read as Early with no RF mode and strength 0.00
(`--sensor-summary`: `jammer TU26.ECM EARLY strength 0.00 (no RF mode)`), the class of `F4.ECM`, `F104.ECM` and
`AV8.ECM` (fitted, agent decision), so it emits no RF noise and never reaches the matchup table; the record gives
it chaff and flares (99 and 99). Its radar `TU26R.SEE` (search and track 100 nmi, 60 and 45 degree cones, look-down 0)
is `Preset::Transitional` (the presets table above), the B-52's class: before this slice the record was unreviewed and the
Tu-26 flew with no radar. A test pins both (`sensors::profile::tests::the_tu26_radar_and_jammer_records_are_reviewed`).
See [the Tu-26 section](formats/aircraft-variety.md#tu-26-backfire-c-ordnance-sensors-hud-and-cockpit-t26-67-2026-11-16).

Update (F5E-10, 2026-11-10): the F-5E carries `F104.ECM` (John's pick, round 2), read
as Early with no RF mode and strength 0.00 (F5E-7 sensor summary), so like the
A-4E and MiG-21 it emits no RF noise. The table above lists the records it
named when it was written; the F-15E's `F15.ECM` is the F-15C's record.

Update (MF1-10, 2026-11-11): the Mirage F1 carries `AV8.ECM` (its record's, kept
by John, O4), read as Early with no RF mode and strength 0.00 (MF1-7 sensor
summary), so it too emits no RF noise; its radar is `F18R.SEE`. Unlike the
Mirage 2000 it has no jammer worth a matchup row: the record gives chaff and
flares only.

Update (T160-6/7, 2026-11-16): the Tu-160's `TU160R.SEE` (150 nmi search, 60 by 60 degrees) is
reviewed Transitional and its `TU160.ECM` (RF mode, strength 0.30) Transitional, so it flies with a radar
and a jammer; both were unreviewed and never enabled. The Tu-26's and Tu-95's records stay unreviewed.

Update (F111-7, 2026-11-16): the F-111F carries `A6R.SEE` and `A6.ECM` (the A-6's records,
its template), which decoded as unreviewed, so it flew with no radar and no jammer. Both are now
reviewed, fitted agent decisions: `A6R.SEE` Transitional (search 50 nmi, track 25 nmi, 60 and 45
degree cones, look-down 0, from the record) and `A6.ECM` Transitional, strength 0.30 (RF mode, 30
chaff, 30 flares). The EA-6B's `EA6R.SEE` and `EA6.ECM` stay unreviewed. One line each in
`sensors::profile` (`Preset::for_record`, `Generation::for_record`) to revert.

Update (T95-7, 2026-11-16): the Tu-95 carries `TU95.ECM`, the Tu-160's `TU160.ECM` with
its mode flags, radar deception chance (30), infrared deception chance (40) and their
signature terms all zero; its chaff and flare counts (99 each) and dispenser angles are
unchanged. It is read as Early with no RF mode and strength 0.00, like `F104.ECM`
(`sensors::profile::Generation::for_record`, fitted, agent decision): the Bear emits no
noise and carries 99 chaff and 99 flares. Its radar `TU95R.SEE` is Transitional (table
above), so the Bear has a radar and the A-G designation its AS-16 needs.

Only installed, powered, undamaged RF jammers contribute. Jammer strength S is
`clamp(ECM.radar_deception_chance / 100, 0, 1)`, repurposed as an authored
strength input, not its original probability semantics. P is S/0.30. Band
compatibility K is a device-pair parameter, 0 or 1. Because retail records do not
establish frequency coverage, K=1 for the current fighter radar/self-protection
jammer pairs is an explicit approximation, not a claim that every jammer defeats
every radar. IR jammer fields remain separate.

For each emitter, its true position is used internally to compute distance Dj and
bearing/elevation at the radar. Terrain masking and receiver coverage gate the
received signal. The self-protection emitter is omnidirectional; an antenna
pattern remains a profile extension. There is no through-mountain or whole-world
jamming. Distances below 0.1 nmi use 0.1 for numerical stability.

Normalized received interference is `I = P * matchup * K * (20 / Dj)^2`,
with distances in nautical miles. This is noise received from the emitter,
not whether that emitter has been detected as a target. A jammer beyond the
selected display range can still interfere if its signal reaches the radar.
Emissions are not clipped at the display-range setting and require no target
lock.

For each candidate contact, the angular separation theta between its
3D line of sight and the jammer's is calculated. Coupling is
`A = floor + (1 - floor) * clamp(1 - abs(theta) / width, 0, 1)`, using the
receiving radar's width and sidelobe floor above. Received emitters are summed
in stable ID order. Nearby angular contacts share the noisy sector; other sectors
receive only the weaker sidelobe contribution. This permits incidental masking
of another aircraft without adding escort-jammer tactics or AI.

With target distance Dt, positive relative radar signature T=effective_signature/100 and
receiver reference B, compute:

`Q = sum(I * A) * Dt^4 / (20^2 * B^2 * T)`

`J = 1 - 0.60 * clamp(sqrt(Q) - 1, 0, 1)`

Q is a dimensionless gameplay interference-to-return proxy. J remains the
range factor in the main detection rule. This hybrid model is deliberately
simpler than calibrated RF simulation. At Q<=1 it adds no range penalty;
at Q>=4 it reaches the 60-percent maximum. Zero-signature targets have no ordinary
return and skip this division. Off/failed/incompatible or masked emitters give I=0.

For a target jamming from its own position, no masking, and angular coupling 1,
this reduces to an effective burn-through distance
`B_effective = B * sqrt(T / (P * matchup * K))` for positive jammer input.
At or inside that distance J=1; at twice it J=0.40. Stronger jamming or lower
signature brings burn-through closer; better receiver resistance pushes it out.
For reference strength 0.30 and effective signature 100, equal-generation matchups burn
through at B. An early jammer against an advanced radar has B_effective about
18.26 nmi; a late-Cold-War jammer against a basic radar about 3.95 nmi.
These are balance examples, not measured performance.

The broad motivation is that direct jammer energy and reflected target energy
have different distance dependence, so a closer return can overcome interference.
The distinction between received noise, target return and burn-through is
supported by the Naval Air Warfare Center's
[Electronic Warfare and Radar Systems Engineering Handbook, section 4-8](https://ausairpower.net/PDF-A/NAWCWPNS-TP8347-Rev.2-April-1999.pdf).
It supports the qualitative design, not our normalized equations or tuning.

The weapons code keeps its separate source-derived ECM deception checks, and this
radar range penalty is not applied again in the missile launch code. Receiver
interference and a seeker-deception event stay clearly distinct. Dedicated
stand-off jammers, false tracks, detailed RF waveforms and home-on-jam remain
outside this component.

### Directional scope interference

Presentation: a green noisy bearing strobe in the jammer's direction. A top-down
scope would draw a wedge from the origin through the full range axis; the shipped
scope is a bearing/range projection, so it draws a vertical band instead, as this
guide anticipated. The band does not start or stop at the jammer's actual
distance: passive noise alone provides no target range in this model. No
selectable contact, target identity or altitude is drawn from the noise
indication alone.

Brightness and density follow received I, reduced by the receiver's angular
filtering and clamped for readability. The agent-authored density is
`0.35 * I / (1 + I)` within the bearing strobe, with a lower-density sidelobe
haze using the radar's floor. The texture updates deterministically at 10 Hz from
the simulation tick and an independent display seed, and never consumes combat
RNG. Presentation fades over 0.25 seconds (30 steps) after an emission stops.
Authoritative support changes never wait on that cosmetic fade, and detection
never reads the faded copy. Text, the selection marker and valid track symbols
stay legible, and a burned-through target can appear over a still-noisy
background.

Indicated bearing is quantized to 2 degrees, with a minimum 2-degree visual
half-width, so noise does not disclose perfect angular precision. The physical
coupling width remains independent of raster readability. Multiple emitters
combine to a bounded density, so a strong emitter cannot turn every pixel
white. When own radar is off or failed, its noise indications disappear at once
rather than fading out.

One interference result serves detection and display. The renderer receives
bearing and intensity, not true emitter range or identity. Range selection
changes projection only; it does not change interference strength or reveal
jammer range. The player experience is a noisy direction, unreliable contacts
there, cleaner sectors elsewhere, and targets returning as ownship burns
through.

### Selection, weapon tracking and contact loss

**Single-track only**, requested by John. There is one optional selected ID, one
acquisition timer and one optional acquired fire-control track across radar and
IR together. A list of search contacts and stored observations is not a list of
weapon tracks. There is no background acquisition, track queue, simultaneous
radar/IR lock, automatic promotion or multi-target firing solution. TWS keeps
showing other search returns while only the selected target can acquire
tracking.

Selecting B while A is selected immediately replaces the selection, releases
A's acquired track/illumination and resets the timer for B. Re-clicking the same
current target does not reset acquisition. Switching radar/IR preserves a still
observed selected ID but releases the old channel's fire-control track and starts
new acquisition; the inactive channel cannot retain a second track. Entering RWS
releases the track and pauses acquisition, while a current selected return stays
selected. Returning to TWS starts a new acquisition timer.

Single-track limits the aircraft's fire-control support, not the number of
missiles in flight or their assigned targets. John explicitly requests preserving
fire-and-forget versus continuous-lock guidance. With a valid firing solution,
select A, fire an independently guided missile, select B, acquire a valid firing
solution and fire another. The first missile retains A and the second retains B.
Each launch snapshots its own target ID; cockpit selection changes never redirect
an earlier shot. Multiple missiles may also share the same target.

Each weapon keeps its existing guidance requirements. Fire-and-forget radar and
IR weapons continue using their own target and seeker rules after cockpit lock
or radar power is lost. A weapon requiring continuous launcher illumination loses
support when the aircraft switches targets or otherwise breaks the required lock,
and required illumination is specific to that missile's own target rather than to
whatever the cockpit has selected now. Its existing loss/reacquisition rules
decide the outcome; loss of support does not itself authorize a fabricated
instant destruction rule. IR seekers do not add another cockpit track. No
mandatory mid-course support phase or activation distance was introduced for
active weapons: exact activation behaviour remains unresolved, and this pass
preserves the existing weapon model. No multi-track aircraft support is implied
by the TWS name. The subsequent [missile plan](spec/missiles.md) proposes
an initially silent flight phase and a separate onboard activation/acquisition
transition. That proposal is not implemented and does not change the behavior
reported here.

John's requested click behaviour takes precedence over the retail target-cycle
restriction: clicking a current contact selects its stable target ID immediately,
including a search-only RWS contact. Selection persists without holding the
mouse, re-clicking or periodically re-designating. Empty clicks leave it alone;
explicit clear or clicking another current contact changes it. Selection supplies
the existing target view and its gamified identification. It is not a weapon lock.

A radar/click selection clears when the active sensor no longer has a current observation:
notch, look-down, jamming, terrain masking, range/angle exit, power/failure, crash
ending airborne existence, or removal. Loss of weapon tracking alone does not
clear a still-observed search contact. A missile-envelope failure also does not
clear selection. Reappearance creates an unselected contact; there is no hidden
sticky ID or automatic reacquisition of a lost selection.

The visual sensor is collected in parallel with the selected scope channel, keeps
the existing geometric contract with no signature scaling or interference, is not
part of the channel cycle, and never supplies radar weapon support. It does
honour its own damage state: a destroyed visual sensor removes visual contacts.
Human visual designation is independent of radar/IR: Enter cycles the visible
aircraft left to right, and Apostrophe picks nearest the forward-view centre.
Such a selection stays only while the ownship sees the aircraft, without
inventing radar support. Radar selection and AI selection retain their existing
sensor-contact rules. T uses only displayed own-radar TWS contacts and includes
friendlies. See [target selection keys](spec/radar.md#target-selection-keys).

A display zoom that moves a still-observed contact outside the plotted range does
not itself lose the sensor observation or selection. RWS/TWS changes preserve
selection while the underlying return remains current; RWS removes radar weapon
support. Channel switching preserves the ID only when the new channel has a
current observation of it. These distinctions are agent interpretations of the
requested persistence, documented explicitly for review.

The fitted host cadence is the existing fixed 120 Hz. Selection appears
immediately; opinionated weapon-track acquisition takes 0.5 seconds (60
consecutive valid steps) in TWS or the selected IR tracking volume. Radar support
and IR tracking remain separate. RWS never provides radar weapon lock, even for a
selected target. Master-arm-safe and zero-ammunition states do not erase a sensor
track.

Loss of current observation clears selection and weapon support immediately. The
final observation stays as an unselected coasting symbol for 1 second (120
steps), with no predicted motion or updated position. It is visibly stale and
non-selectable, and it belongs to the channel that produced it: changing channel
retires the old channel's plots rather than redrawing them on the new page. After it expires, only enabled history samples remain until
their independent age limit; they do not preserve an active track or target view.
A new current observation after a gap requires a fresh click and track acquisition.
No random per-render-frame rolls or autonomous target selection are introduced.

### History trails, based on the USNF manual

The USNF manual's historical mode draws a sequence of past contact positions,
enabled with Y or the scope Y button. It does not provide timing or capacity;
[source evidence](formats/radar.md#usnf-history-and-ir-functional-reference)
keeps that limit explicit. That function is reproduced with these agent-authored
values in TWS, RWS and IR air-to-air:

- History is off by default. Y and the Y button toggle the same preference.
- One actual sensor observation is recorded every 0.5 seconds (60 simulation
  steps), at most 8 past observations per target per channel, with maximum age
  4 seconds. Each sample stores a simulation timestamp and the observed world
  position, not old screen pixels.
- They draw as small progressively dimmer dots, separate from the current contact
  symbol and heading tail. Samples reproject through the current scope transform
  when ownship moves or the range/layout changes, and are never connected across
  a missing sample.
- There is no extrapolation, no point after loss, no target identity inferred
  from trails, and no selecting or firing at historical dots. The current return
  is always distinct.
- History is collected while its display is off, so enabling it shows the recent
  observations immediately. Inactive channels collect no new samples. Switching
  channels does not fuse their observations; RWS/TWS share the radar channel.
- Samples age with simulation time, freeze while paused and clear on mission
  restart or aircraft change. Bounded history for lost or destroyed contacts is
  retained until its normal expiration; no trail is fabricated for an undetected
  object.

Presentation timing is independent of rendering and independent of the 1-second
stale contact marker. Contact samples from different channels remain separate even
when they refer to the same physical ID.

### Infrared air-to-air mode

Only aircraft with the installed IR sensors listed in the
[retail equipment table](spec/radar.md#other-installed-sensor-channels) have this
channel. Carrying an IR missile does not grant the aircraft a full IRST scope. An
absent or failed IR sensor is unavailable rather than borrowed from another
aircraft.

IR effective range is
`min(nominal_IR_range, nominal_IR_range * sqrt(PT_IR_signature / 100))`.
Its own SEE search/track angles and ranges apply, plus terrain visibility.
No RF jammer/noise, radar notch, look-down coefficient or RCS aspect factors
apply to this channel. It uses the base PT IR signature; engine/throttle heat,
rear-aspect bonuses, weather attenuation and post-destruction cooling remain
explicit fitted limitations, not invented retail capability. IR operation is
passive and does not emit radar energy or confer radar missile illumination.

For sensors with search 9/track 10 nmi, new contacts require the search envelope.
An already selected acquired IR track stays current within its own tracking
envelope, even just outside search coverage. It cannot acquire an unseen target
at 10 miles. Retained tracks can be selected and displayed as observations;
the wider track range does not grant hidden world-object access.

I requests IR, which stops radar transmission without moving the radar power
switch. R returns to the radar channel when IR is selected, and otherwise toggles
radar power as before, so the power switch is not spent leaving the passive page.
M and O cycle the available radar and IR channels; radar channel RWS/TWS stays
automatic by display range. The recovered range ladder serves scope zoom in both
channels, and selecting a larger scale does not extend the IR device's physical
coverage. IR is labelled on the page and RF noise is cleared from it. With no IR
installed, M, O and I report that it is unavailable and preserve radar state. The
default-key migration is in delivery below.

IR selection drives the same target view and existing IR seeker launch checks.
It never bypasses a missile's own seeker envelope, ammunition, arming or radar
requirement. Existing radar-emission and missile lifecycle rules remain independent
of merely having an IR-selected target. The target view's gamified IFF is
unchanged; no interrogation simulation or new radar-scope friend/foe
classification is added.

### Destroyed aircraft remain sensor objects

John requested keeping dead opponents visible, an intentional departure from his
reported retail behaviour. Combat viability, physical existence and sensor
observation are separate states. HP reaching zero does not delete a radar/IR
return, selection, or its history while the aircraft is still airborne and the
active sensor can observe it. It can still be clicked as a current contact.
Identification and known damage status stay in the target view, not an omniscient
DEAD label automatically applied to every scope return.

Destroyed-aircraft combat actions stay disabled and damage/kill accounting stays
final. The existing weapon rejection of destroyed targets is preserved where
applicable, and that rejection does not erase the observation. Existing missile
retirement rules are not implicitly changed into wreck engagement. Emissions
cease when the relevant equipment is destroyed or powered off, independently of
passive radar reflection or the fitted IR signature. A radar return is not proof
of radiation.

The HP-based movement, visibility, designation and target-view filters were
audited and split. A physical airborne remnant is retained until impact: a wreck
falls ballistically at 32.174 ft/s^2 until it reaches terrain, which is the
minimal fitted fall this guide allowed, not new AI or a breakup simulation. A
grounded wreck ends the active A2A observation and selection; its existing trail
ages out normally. This does not remove the wreck from the world or implement A2G
acquisition. Detailed wreck, debris, fire and cooling behaviour belongs with
future object-system work.

## RCS instrument and shared aspect model

Page 0 (RCS) is part of this component. Its [retail contract](spec/rcs.md)
explains the player's exposure contour and surrounding emitter symbols. It keeps
the retail chrome/font and heading-relative 0/90/180/270 presentation. RCS and
active radar stay separate: turning own radar off does not disable the passive
exposure display. The outer ring is a display scale, not a radar beam boundary.

Agent-authored signature model: the unit direction from target aircraft to
observing radar is transformed into the target's body axes. With f, r and u its
forward, right and up components:

`effective_signature = (PT_radar_signature + stores) * (f*f + 2*r*r + 4*u*u) * configuration`

The configuration multiplier is
`(1 + 0.25*gear) * (1 + 0.15*flaps) * (1 + 0.50*bay_open)`, using actual deployed
fractions 0..1, not command switches. Components absent from an aircraft contribute
zero deployment. These weights are agent-authored gameplay tuning, not recovered
RCS measurements. They are profile fields with common defaults, not extra
hardcoded rules for named aircraft. The deployment term is applied on the RCS page
only so far: aircraft rows seen by other radars carry no gear, flap or bay
deployment yet, while they do carry the store term below.

Update (F117-5, 2026-11-15): the open-bay term applies to every aircraft with reviewed bays
(`State::bay_available()`, the rows of `combat::bays::STATIONS`: the F-22 family and the F-117),
no longer the F-22 alone; the F-22's values are unchanged. The path is the same one the F-22's
term reaches: `State::bay` read into `sensors::Configuration` for the RCS page (`scope.rs`).
No bay, gear or flap state was put on the combat rows other radars read (a decision John has
not made).

### External stores

John asked on 2026-10-16 that ordnance raise detectability, noting that an F-22
with tanks was no easier to find than a clean one. Stores carried outside the
aircraft add to the PT radar signature before the aspect factor:

`stores = 3 * store_count + 2 * store_lbs / 1000`

Both weights are profile fields with these common defaults (agent decision,
fitted gameplay tuning, not measured cross sections). What counts:

| Counted | Not counted |
| --- | --- |
| Selected external tanks, at full weight (shell plus fuel capacity, so burning fuel does not shrink them) | Stores in an internal bay (source location 3), whatever they are; an open bay is the existing `bay_open` term |
| Each bomb, missile or AGM a station on a centreline, fuselage, wing, wingtip, shoulder, tunnel or separate pylon still holds | Internal guns and fixed-slot equipment, which the PT value already includes |
| Rocket pods while they have a rocket left (the same count jettison drops) | A station in an unreviewed location byte, treated as internal |
| Gun pods while fitted, and designator pods | |

The count follows the live loadout: a store that is fired, dropped or jettisoned
stops counting on that tick. An aircraft flying with no external stores fitted
carries none. A zero PT signature, which is how radar is kept from seeing an
aircraft on the ground, stays zero whatever it carries.

The term is additive on purpose. Under the square-root range law a tank matters
a great deal on a signature-10 F-22 and little on a signature-100 F-15C, which is
the physically sensible direction. With a 90-nmi search radar, nose-on, in clear
air (look-down, notch and jamming factors 1), these loads give:

| Aircraft and load | Signature | Detection range | Change |
| --- | ---: | ---: | ---: |
| F-22A clean (bay stores only) | 10.0 | 28.5 nmi | |
| F-22A, two 600 gallon tanks | 33.5 | 52.1 nmi | 1.83x |
| F-22A, two 500 gallon tanks | 30.5 | 49.7 nmi | 1.75x |
| F-22A, four AIM-120 on the wing pylons | 24.8 | 44.8 nmi | 1.57x |
| F-22N, its fuselage AIM-120, AGM-65 and AIM-9X | 79.6 | 80.3 nmi (63.6 clean) | 1.26x |
| Rafale C, 2,000 litre centreline tank | 60.7 | 70.1 nmi (63.6 clean) | 1.10x |
| F-15C, three 600 gallon tanks, four AIM-120, four AIM-9 | 163.6 | 90 nmi (cap) | 1.00x |
| F-15C, the same under look-down factor 0.5 | 163.6 | 57.6 nmi (45 clean) | 1.28x |
| A-10, 8 Mk 82, 4 Mk 84, 2 LAU-61, 2 AIM-9, look-down 0.5 | 173.6 | 59.3 nmi (45 clean) | 1.32x |
| Su-25, 8 FAB-500, 2 AA-8, look-down 0.5 | 148.1 | 54.8 nmi (45 clean) | 1.22x |

A signature-100 aircraft is already at the radar's nominal cap nose-on in clear
air, so its load shows only once look-down, notch or jamming shorten the range,
or as a later burn-through against its jammer. A loaded striker low over the
ground, seen from above, is exactly that case. These are gameplay results, not
real-aircraft detection claims.

One count serves every consumer, from the simulation's shared state: AI
aircraft rows (refreshed with their pose each tick), human seats both as rows
other players' radars and missiles see and as the AI's world objects, radar
search and track for players and AI, the jammer interference comparison, radar
and active missile seekers (air-to-air and surface-launched), the air-to-ground
page's object signature, the RCS page contour and, since SAM-1 (2026-11-15), the
surface air-defence radars ([surface radars](#update-sam-1-2026-11-15-surface-air-defence-radars)),
so a clean F-22 and a loaded one are seen by a SAM site at different distances.
IR signature is out of scope (deferred to the damage-model pass).

At clean configuration, nose/tail is 1x, side is 2x, top/bottom is 4x the PT base.
A radar abeam sees the factor rise from 2x to 4x as the aircraft banks from level
to 90 degrees. A radar directly on the longitudinal axis does not receive that
same bank bonus. This ties exposure to what that observer can see rather than
making every turn globally increase signature. At 180-degree roll the clean
level-side factor returns to 2x. This applies to targets as well as ownship.
The square-root detection law, the jammer return comparison and radar missile
seekers all use this same effective signature. IR uses its own base-signature
policy above.

The contour samples this function around ownship at 5-degree bearing steps
against a documented, level reference radar: 25 nmi nominal search range,
reference signature 400, no terrain/clutter/jamming and the same range law as
active detection. Those reference detection distances are plotted on the passive
scope's range scale. Reference signature is a profile parameter: actual radar
profiles use 100 in the law above; this deliberately weaker reference set uses
400 to keep the common PT-100 contour responsive rather than saturated at every
bearing. A clean PT-100 aircraft yields 12.5/17.68/25-nmi front/side/top reference
radii. Any model reaches its nominal range cap eventually; further signature
increases improve interference margin rather than exceeding that cap.
It is an estimate of directional vulnerability to a reference set,
not an assertion of any particular emitter's knowledge, range, power or lock.
The view scales are 5/10/20/30/50 nmi, default 50, an agent-authored reuse of the
RWR's former scale list (the RWR now follows the shared radar range). The actual retail RCS +/- semantics remain unknown. Values
beyond the selected scale clip with an over-range indication rather than changing
the underlying signature. The reference-radar calibration is a reviewable knob.

Emitter symbols come from a shared passive-observation service reading the same
explicit emitter state as the rest of the component: pose, RF equipment profile,
powered/failed state and any externally supplied tracking/launch state. The
existing manual fixtures supply those states; no AI or autonomous scanning or
target decision is added. Reception is bounded by the passive instrument's 50-nmi
maximum, terrain visibility and a powered compatible emission, so an aircraft
whose ECM record carries no radar-deception mode raises no symbol at all. This is
a fitted gameplay receiver, not a claim of measured receiver sensitivity.

Known ranged contacts are plotted by position. A received emitter with bearing
but no independently available range stays at the outer bearing ring with an
unknown-range marker. The jammer-noise field's internal true position is never
converted into a ranged or identified RCS contact, and inactive hidden aircraft
are not shown merely because their world positions exist. Ground squares,
aircraft symbols and warning states are drawn only to the extent
classification/state is available; anything else uses the unknown-emitter symbol.
There is no enemy/friendly inference without data.

The manual's inside/outside contour interpretation is relative exposure feedback.
An emitter outside it can still detect us with stronger equipment; one inside may
be masked, pointed away or unable to track. No lock warning appears merely
because a symbol crosses the contour. Own radar and jammer transmissions affect
emission detectability through the emitter model, not by silently inflating
physical RCS. That distinction is a deliberate presentation choice and is
recorded here as the player guide.

Covered by tests: the same PT viewed nose/side/top gives 1/2/4 factors; abeam
bank changes exposure but nose-on roll does not; lowering gear adds 25 percent
smoothly; clearing gear/flaps/bays restores baseline; the RCS contour and the
radar/jammer calculations sample the identical signature function; bay stores
and internal guns add nothing while external tanks and rail missiles do, and
fired or jettisoned stores stop counting (F-22 clean 28.5 nmi, two tanks 52.1
nmi); an AI aircraft's row and a human seat's row carry the same live count the
RCS page draws; passive
reception works with own radar off; a jammer-only bearing leaks no ranged dot;
and an inside-contour contact implies no lock.

## Mouse designation and missiles

[Contact symbology](spec/radar.md#selected-contact-bars-and-movement-line) defines
the requested bars and motion line, including fitted raster dimensions.

Interaction: hovering a contact draws the selector corners around it, and a click
and release on the same visible contact designates its stable ID. Drawing,
hovering and picking share one projection at every window size and in both
layouts, so the selector always marks the contact a click would take. The
agent-authored tolerance is 7 instrument raster pixels, and an empty click leaves
the designation unchanged. Equal-distance ties resolve by stable target ID.
Hovering never designates by itself, and focus loss clears the hover along with
any pending press, as do layout and channel changes and window exit. The
simulation revalidates the requested target when applying the command, so a click
can never select a target it does not observe.

The page shows two vertical selection bars, a movement-direction line for each
moving current TWS contact, solid air-contact squares and an
actionable inhibit reason: radar off, failed, RWS search only, acquiring, beyond
tracking coverage, or outside the missile envelope. Terrain masking is not one of
them any more, because masking clears the observation and the selection, so the
readout reports no target instead. The scope's status text follows the channel in
use, so an infrared track reads TRACK rather than a radar power complaint; the
separate radar weapon permission is what a launch consults. These are authored
presentation messages, not recovered retail strings. The existing clear-designation action is unchanged, and
an unavailable target is rejected without silently selecting another one. Combat
replay records the target ID rather than screen coordinates.

The shared operations are one observe step, designate(target_id), clear
selection, and support(target_id). The last returns whether current radar data or
illumination supports that specific target, with a reason when unavailable.
Weapons consult that result for launch and, only when their guidance requires
it, during flight. Retargeting the cockpit does not retarget any missile already
in flight. No target selection is automated.

A clicked RWS contact stays selected for information but provides no radar weapon
lock. The player-requested persistent selection deliberately differs from retail
RWS acquisition. Changing to RWS ends radar illumination while preserving a
current observation and selection. Switching designation, losing tracking
coverage, power loss and failure end illumination; masking ends it by clearing
the observation. Selection is cleared only under the observation-loss rules
above. A selected but untracked or stale target cannot
preserve radar support. These transitions are opinionated where retail evidence
is unresolved. An already active missile retains its own target and seeker state;
active-seeker activation and flight tuning remain weapon-owned work.

## Porting an aircraft

1. Read its actual PT hardpoints and resolve all SEE records with the existing
   importer. Preserve the exact aircraft identity and equipment source hashes.
2. Convert each device to its channel profile. Validate finite units, usable
   ranges and angles; fail unsupported data explicitly instead of substituting
   another aircraft's radar. A missing optional channel is different from an
   invalid or missing referenced file.
3. Review the human-readable capability summary that
   `cargo run -q --locked -p tore-app -- --sensor-summary` prints for every
   registered aircraft. The cost of a port is reviewing its data, not writing
   another radar controller.
4. Run the common synthetic coverage, look-down, state-transition and missile
   handoff tests, then a local media audit for that aircraft's actual bindings.

## Delivery and acceptance

Milestones live in [the roadmap](ROADMAP.md#1f-sensors-and-weapons). Each stage
ended with a reviewable result.

| Stage | Work | Reviewable exit | Status |
| --- | --- | --- | --- |
| 1. Profiles | Expose PT radar/IR signatures, installed radar/IR channels and ECM inputs; review radar and jammer tuning | Every imported aircraft produces the expected capability summary; no missing sensor silently becomes F18R | **Done.** `--sensor-summary` reports every imported aircraft; an unreviewed radar or ECM record loads as an unreviewed profile that never enables a flying channel (EQ-1, 2026-11-06) |
| 2. Shared simulation | Add radar/IR detection, aspect factors, passive emitters, bounded history and persistent selection; separate death from physical contact lifetime | Numeric boundary tests and deterministic headless contact traces pass; no renderer or frame rate affects results | **Done.** The component and its acceptance tests live in `crates/tore-sim/src/sensors/` |
| 3. Player scope | Use shared contacts/interference; correct range modes; add IR air-to-air, Y history, directional noise, persistent selection, RCS contour and clear track status | Mouse picks the intended target in both layouts and after resize; RWS selection cannot supply weapon lock; history cannot be clicked; target-view IFF stays unchanged | **Done** |
| 4. Weapon integration | Replace duplicated radar checks with shared support status; preserve weapon-specific launch envelopes and active/semi-active distinctions | Correct target receives launch; each support-loss case passes; recording/replay reproduces selected target and engagement | **Done.** Radar weapons consult the shared support result; version-3 tapes carry the controls and the designated identity |
| 5. Aircraft tuning pass | Exercise synthetic same-target scenarios for each radar preset and local imported profile; run workspace and rendered checks | Side-by-side capability results and captures reviewed, known approximations recorded, guides updated | **Partly done.** Every imported aircraft produces the capability summary and passes its combat smoke, and the approximations and guides are recorded here. No side-by-side tuning review has happened |

Stage 3 migrated saved scope ranges by their old nautical-mile value to the
nearest new range, with equal-distance ties choosing the lower setting; an old
index is never reinterpreted as a different range. New profiles default to the
recovered 10-mile display. M and O select an available radar or IR channel and Y
toggles history; no HARM or A-G page was enabled. Keyboard cycling and mouse
clicks use the same current-observation eligibility, including selectable RWS
contacts.

The previous defaults used Y for the target-jammer fixture and I for an incoming
weapon fixture. The agent-authored migration shipped: Y is history, I selects
infrared, and those two development commands moved to Shift-Y and Shift-I
(the incoming fixture later moved again, to Ctrl-Shift-I, off FA's airbase
inventory key). Their
named actions, CLI commands and replay commands are unchanged, and
user-customized bindings are preserved. The existing `radar-mode` controller
action now cycles available sensor channels instead of toggling cosmetic
RWS/TWS, and three named actions joined the controls editor and custom profiles:
`sensor-channel` (an alias of `radar-mode`), `sensor-infrared` and
`sensor-history`. Default changes are recorded in [INPUT.md](INPUT.md) and
[FLIGHT-CONTROLS.md](FLIGHT-CONTROLS.md).

Stage 4 took each supported radar weapon's requirements from existing reviewed
weapon configuration. The subsequent missile update adds explicit per-weapon active activation and
seeker acquisition, documented in [the missile specification](spec/missiles.md). Deterministic replay captures radar/IR channel,
display range, power and selection changes, physical contact lifetime and target
jammer inputs: version-4 combat tapes retain sensor controls and designation identity, and
add full launch velocity and bay permission. Version 2/3 tapes explicitly
replay with compatibility weapons.

### Acceptance cases

The automated cases use source-free synthetic fixtures and live in
`crates/tore-sim/src/sensors/`, with the fifteen scenario tests in its
`acceptance` module:

- Signature law: a 90-mile radar detects signature 100 at 90, signature 50 at
  about 63.64 and signature 10 at about 28.46 miles in clear level conditions.
  Check just inside/outside each boundary and enforce the nominal maximum.
- Geometry: search and tracking half-angles are separate; a search contact
  outside tracking coverage is visible but cannot provide a radar missile lock.
- Look-down: with C=0.5, coefficients 50/30/0 produce L=0.75/0.85/1.0. Changing
  terrain elevation changes target AGL correctly; looking upward removes C.
- Notch: at C=1 and zero target radial ground speed, transitional/advanced N is
  0.20/0.45. At each preset's width, N=1. A matching-speed tail chase does not
  notch solely because relative closing speed is zero. Basic preset has no notch.
- Jamming: absent/off/failed/incompatible/masked jammer gives J=1. Reference
  strength, signature 100 and equal generation gives J=1 at B and J=0.40 at 2B.
  Check each generation pair, lower-signature burn-through and angular coupling.
  At fixed target geometry, doubling jammer distance quarters received I.
- Noise: movement changes bearing; distance and power change intensity; terrain
  hides the signal. A jammer outside the display range can still add noise.
  No range, identity or selectable target leaks from a noise-only indication.
  A burned-through target remains usable on a noisy background. Multiple emitters
  remain readable, and cosmetic randomness cannot alter detection or replay.
- Modes: Hornet 50 TWS/100 RWS, A-4E 25 TWS/50 RWS, MiG-29 25 TWS/50 RWS;
  switching display range does not modify physical coverage values.
- Selection/track lifecycle: a current RWS/TWS/IR click selects immediately and
  persists without repeat input. TWS/IR weapon tracking acquires on step 60, not
  59. Search-only selection never implies radar lock. Loss clears selection and
  firing permission immediately; reappearance stays unselected. A stale plot is
  unselected/non-selectable for at most 120 steps. Empty clicks and display zoom
  alone do not clear a still-observed target.
- Single-track limit: select A then B, re-click B, switch TWS/RWS/IR and remove
  the selected object. There are always zero or one acquired aircraft tracks;
  non-selected contacts never acquire, old illumination is released immediately,
  and no destroyed/lost target causes automatic selection of another contact.
- History: sample every 60 ticks, retain at most 8 per target/channel, expire at
  480 ticks; no samples after loss or through gaps. Pause, resize, turn, channel
  change, toggle and restart preserve the specified sample/age behaviour. Trail
  dots cannot produce selection, identity or launch permission.
- IR: unavailable without installed signature-2 SEE; passive mode disables radar
  emissions, uses PT IR values and source zones, ignores RF jammer/notch effects,
  and supports retained 9/10-nmi search/track cases without acquiring unseen targets.
- Destroyed contacts: HP zero alone does not remove an airborne observable
  contact or selection. Radar failure can silence emissions without hiding its
  reflection. Crash/removal ends A2A selection; no double kill/damage credit or
  new A2G acquisition is introduced. Existing target-view IFF remains unchanged.
- UI: two adjacent contacts, equal-distance tie, stale target between press and
  release, resize, both layouts, focus loss, empty click and no-radar aircraft.
- Weapons: failed launch consumes no ammo; launch uses the designated ID; radar
  off, radar failure, out-of-track coverage, RWS and changed designation remove
  illumination, and masking removes it by clearing the observation. Launch an independent missile at A, then acquire B and launch
  another: their stored target IDs and pursuit remain A and B respectively, with
  only one cockpit track. Repeat with IR guidance. For a continuous-lock weapon,
  switching to B removes support for A and invokes its existing guidance-loss
  rules; unrelated designation must never count as illumination of A. Radar-off
  cases preserve independent guidance while removing required launcher support.
  Lost/stale cockpit tracks cannot create a new guided launch.
- Replay: the same inputs produce the same contacts, designation, lock transitions
  and shots under different rendering rates, with no retail fixtures committed.

## Deliberate departures and known approximations

These are choices, not oversights. Each one is a place where the shipped
behaviour differs from retail data, from an earlier plan in this guide, or from
what a first reading of the code might suggest.

- All detection, notch, jamming, selection, history and RCS constants are
  agent-authored gameplay tuning, not retail measurements. They carry no physics
  fidelity claim.
- Notching is an explicit requested departure from the retail data: the nine
  inspected radar records are zero-Doppler and supply no widths.
- The visual channel keeps its existing geometric contract: no signature scaling,
  no interference and no weapon support. It is collected in parallel with the
  selected scope channel, so a close target stays selectable with the radar off,
  and it is not part of the M cycle.
- The directional noise draws as a vertical band rather than a wedge, because the
  scope is a bearing/range projection.
- Selection survives on a visual observation after the radar loses the contact,
  which is the agent resolution of two plan rules that conflict in that case.
- Terrain masking no longer produces a launch inhibit reason. It clears the
  contact and the selection instead, so the readout reports no target.
- Destroyed aircraft stay observable while airborne, which John requested as a
  departure from his reported retail behaviour. The wreck's ballistic fall is a
  minimal fitted addition.
- Persistent click selection, including of a search-only RWS contact, departs
  from the recovered retail RWS target-cycle restriction. That restriction stays
  a research fact in the [spec](spec/radar.md).
- Band compatibility K is 1 for every current fighter radar and self-protection
  jammer pair, because retail records establish no frequency coverage.
- Air to ground, HARM, escort jamming, false contacts, scan animation, detailed
  infrared modelling and any AI remain out of scope and unimplemented.

Required formatting, Clippy, Rust tests/build, Python tests, asset and document
checks were run, along with the rendered smoke test and capture inspection. No
flight adapter default changed. [The baseline](baselines/radar.md) records what
was actually validated and which gameplay pieces remain opinionated or fitted. No
retail comparison was made, none is required to validate these local contracts,
and none establishes retail parity.

Missile observations now belong to the weapon seeker and use the shared
RCS/aspect function. Cockpit designation remains independent. IR heat and passive
emission eligibility never substitute for one another. Missiles retain their
last measured intercept during loss and can reacquire their original target
until guidance expiry. [Missile rules](spec/missiles.md) define the fitted tuning.

The entire black radar screen uses a green crosshair with a central gap instead of the OS
pointer, following John's 2026-09-17 reference image. Its position follows the
mouse and uses the same scaling as contact selection. Takeover starts at the
screen edge, including margins outside the contact plot, and ends at the bezel.
It remains visible with the radar off. [Screen bounds](spec/missiles.md#radar-cursor-screen-boundary). L, or the
RELEASE LOCK button in the weapon diagnostic panel when it is shown, clears designation. [HUD rules](spec/missiles.md#weapon-hud-delivery).

With the Easy targeting cheat on, the selection itself stays set while the
target is off the scope, for as long as it flies, without weapon support.
Without it the selection and its cue drop together. The display-only cue never supplies radar gun lead or missile
guidance. L (or RELEASE LOCK, when the diagnostic panel is shown) clears both.
[Target-cue behavior](spec/gunsight-targeting.md#target-square-and-edge-chevron).

The map also observes surface entities with the existing active-channel search
and visual rules. These presentation-only observations never enter the airborne
scope, designation or weapon support. Visual observation supplies map identity;
radar/IR alone supplies an unknown marker. [Map rules](spec/flight-map.md).

## AI observation integration

AI actors consume current radar/infrared measurements from this component.
Their visual attention and lost-contact memory are defined separately in
[air-to-air awareness](spec/ai-awareness.md#visual-awareness-and-memory).
Terrain masks the AI sensor feed using the same host terrain intersection query
as player sensing. Skill does not alter imported radar capabilities. Sensor
history and stale plots never refresh AI memory or authorize firing. The
player's sensor profiles and visual channel retain their existing behavior.

Update (TOR-10, 2026-11-11): the Tornado IDS carries `MIG31.ECM` (its record's,
kept by John, decision 22), read as Late with strength 0.30 (TOR-7 sensor
summary), so it is one more aircraft on the Late-Cold-War jammer row above; its
radar is `F18R.SEE` and its Pave Spike row is fixed with no pod body
([Tornado radar rows](baselines/radar.md#tornado-radar-jammer-and-pave-spike-row-2026-11-11-tor-7)).

## Update (SAM-1, 2026-11-15): surface air-defence radars

John asked on 2026-11-15 that SAM radars "work like air to air radars that have
stealth, line of sights, etc affect it". A radar-guided surface weapon now
detects an aircraft with the aircraft radars' own functions
(`tore_sim::sensors::track::radar_ranges_ft`, called through
`tore_sim::sensors::surface::Receiver`), not a copy of them. Agent decision
unless marked.

**Who it covers.** Every surface weapon whose record is a radar seeker (source
signature 3): a SAM battery's radar and the missile it guides (SA-2, SA-3,
SA-6, HAWK, the shipboard systems), a self-contained radar missile unit
(SA-15, Roland, 2S6, Crotale), and a radar-directed gun (flag 0x4000 with a
radar seeker: ZSU-23, the KS-19 class and the ship close-in guns), including a
flak team's shared picture. Infrared SAMs (SA-7, SA-9, SA-13, SA-14, SA-16,
FIM-92), the visual guns, tank guns, small arms, the barrage zone and a blind
battery's optical backup keep seeing by their records' bands and the terrain
line of sight, as before.

**The model.** The record's search range (`zone0`) is the nominal range
against a signature-100 aircraft. For each aircraft in that range the radar
takes:

| Term | Surface radar | Air-to-air equivalent |
| --- | --- | --- |
| Effective signature | `(PT sigs[3] + stores) x aspect x configuration`, from the antenna's direction through `SignatureProfile::effective_radar` (nose 1x, side 2x, top and bottom 4x with bank; gear, flaps and open bay; external stores) | Same function |
| Range law | `nominal x sqrt(effective / 100)`, never above nominal | Same function |
| Terrain line of sight | The surface controllers' existing terrain test from the antenna (500 ft samples) | The aircraft radars' terrain query (8 samples with bisection). Both are pure terrain queries; the surface's was kept so no other surface weapon changes |
| Look-down clutter | The same `clutter_exposure` and `look_down_factor` with the weapon record's look-down coefficient. A radar below its target meets none (clutter is zero for a target at or above the radar), so an ordinary site sees no change; a radar on a ridge looking down at a low flier loses range exactly as a fighter would | Same functions |
| Doppler notch | The same `notch_factor`, with the receiver class below, which has no notch. It would also need ground clutter, which a radar below the target never meets | Per radar-record preset |
| Jamming | The same received-interference, coupling and burn-through functions, from every hostile or friendly jammer that is on, in the radar's terrain line of sight and radio-frequency compatible. The target's own jammer is fully coupled: the 40 percent range floor is reached at twice its burn-through distance | Same functions |
| Radar horizon | Not applied | The aircraft radars have none either; the terrain is the only mask |
| Chaff | Not applied to detection | Chaff acts on missile seekers only, not on detection; the surface missiles' decoy rolls are unchanged |
| Search and track volumes | All-round, with the record's range band and relative altitude band as before; the mount arcs and launch gates are unchanged | Per sensor |
| Weather attenuation | Not applied | Listed as unmodelled for the aircraft radars too |

The receiver class of every surface radar is `Preset::Basic`
(`SURFACE_PRESET`, fitted): no surface radar record has a reviewed preset, so
one class stands for them all, with no Doppler notch and the weakest jamming
resistance (burn-through 5 nmi against a same-generation jammer at signature
100, 3.95 nmi against a Late jammer, and nearer for a smaller signature). A
per-record table can replace the one knob.

**What the chain does with it.** Detection feeds the existing engagement
controller through its eligible list, so the phases are unchanged: an aircraft
the radar does not see is never chosen, prepared against, locked or fired at,
and an aircraft the radar loses while tracking drops the lock the same tick
(back to Search, as a lost line of sight does). A missile in flight keeps its
battery's support only while the radar still sees the aircraft; otherwise it
falls back to its own seeker's memory rule. The lock tone and painting follow
the controller, so a warning sounds only for a radar that can see you. Radar
emission is not detection: a site's radar still comes on for a hostile inside
its nominal range, so the RWR shows the emitter and gives no lock tone while
the site cannot see the aircraft.

**Ranges against an SA-6 radar** (80,000 ft, 13.2 nmi, clean, in clear air, no
jammer; nose-on, abeam and from above):

| Aircraft (PT radar signature) | Before | After: nose | side | top |
| --- | ---: | ---: | ---: | ---: |
| B-2 or F-117 (1) | 13.2 nmi | 1.32 nmi | 1.86 nmi | 2.63 nmi |
| F-22A (10) | 13.2 nmi | 4.16 nmi | 5.89 nmi | 8.33 nmi |
| Rafale C (50) | 13.2 nmi | 9.31 nmi | 13.2 nmi | 13.2 nmi |
| B-52 (100) | 13.2 nmi | 13.2 nmi | 13.2 nmi | 13.2 nmi |

An open bay multiplies the signature by 1.5, down gear by 1.25 and flaps by 1.15,
and each external store adds 3 plus 2 per 1,000 lb to the PT value first, so a
signature-1 aircraft with an open bay is seen by an SA-6 at 1.61 nmi nose-on,
and one hung with two 600 gallon tanks (worth 23.5) at 6.5 nmi. The other radars scale alike: at signature 1 nose-on an SA-2
(150,000 ft) sees 2.47 nmi, an SA-3 (100,000 ft) 1.65 nmi, an SA-19
(60,000 ft) 0.99 nmi. Every signature-100 aircraft is unchanged: it is at the
nominal cap at every aspect.

**Gear, flaps and bay.** The surface radar reads the same combat row every
other radar reads. That row carries the external stores today; the gear, flap
and bay deployment reaches the RCS page only, as the table above says, so a
SAM site does not yet see an open bay on a flying aircraft. When a row carries
the deployment (the bomber batch's open-bay decision), the surface radars read
it with no further change.

**Determinism.** Pure functions of the tick's positions and the aircraft rows:
no new state, no new random draw, the aircraft are read in ascending id and
the radars in ascending unit id, as before. The surface step runs on the host;
clients read its result. It changes what a host simulates, so the
simulation version needs raising together with the protocol (see the
[surface spec update](spec/surface-defenses.md#update-sam-1-2026-11-15-surface-radar-detection)).

Covered by tests: `sensors::surface` (a signature-1 aircraft is seen at a
tenth of the range nose-on; aspect raises it; open bay, gear, flaps and
stores raise it; a jammer shortens it to 40 percent until burn-through; a
radar on a ridge pays the look-down term, a radar below its target does not)
and the surface controller tests (a site does not launch at an aircraft it
cannot see and does at one it can; terrain hides an aircraft inside its echo
range; aspect and the open bay bring a faint aircraft into view; a jammer
shortens a site's view; a flak team's picture and a battery radar read the
echo too).


Update (B1B-7, 2026-11-16): the B-1B's radar row is `F18R.SEE`, already in the Advanced row of the table above, so
no preset was added and none moved; a test pins the record (`sensors::profile::tests::the_b1b_radar_row_is_the_reviewed_advanced_f18_record`).
Its RCS page reads `SIG 40` closed and `SIG 60` with the three bays open (the open-bay term of 1.5 reaches
the RCS page only, as for the F-22, F-117, B-2 and B-52). See [the B-1B section](formats/aircraft-variety.md#b-1b-lancer-ordnance-sensors-hud-and-cockpit-b1b-67-2026-11-16).

## Update (SAM-3, 2026-11-16): the AI plans against the same detection range

John asked on 2026-11-16 for "AI stealth aircraft taking advantage of stealth". The SAM-1 surface radar detects an
aircraft at `band * sqrt(effective_signature / 100)`, capped at the band; the AI's threat rings now read the same law
(agent decision, fitted). The rings, the places that read them and the numbers are in
[AI strike, update SAM-3](spec/ai-strike.md#update-sam-3-2026-11-16-stealth-against-threat-rings); the radar side is:

- **One function.** `tore_sim::sensors::surface::planned_range_ft(band, effective, jamming)` is
  `detection::effective_range_ft` with no clutter and no notch, which is what `Receiver::range_ft` gives for a radar below
  its target (the case a ring is for). A test pins it against the receiver at the worst aspect, and another pins that no
  receiver sees a signature-1 aircraft beyond it from any direction, bank or configuration.
- **The worst aspect.** `SignatureProfile::worst_effective_radar` reads `effective_radar` along the aircraft's nose, beam
  and belly and takes the greatest, so the aspect weights stay profile fields (1, 2 and 4 by default, so a signature-1
  aircraft is planned at 4, a range of 0.2 of the band). The planned configuration is clean (gear and flaps up, bays shut);
  `PlannedEcho::bay_open` is the same with the bay at 1 (the 1.5 term, a range 1.2247 times larger), for the release point of
  a store from a bay.
- **The jammer hook.** `PlannedEcho::jamming_factor` is the one function where SAM-2's live jammers shrink every threat
  ring's detection range; it returns 1 today and nothing else needs to change.
- **Unchanged:** the RCS page, the radar missile seekers and every aircraft radar. The surface receiver's behaviour is the
  one SAM-1 gave it.

## Update SAM-2 (2026-11-16): live jammers and aircraft configuration on the radar rows

John asked on 2026-11-16 for "a pass at jammers, open doors, gear, and flaps". SAM-1 left jammers dormant
in live play and the deployment on the RCS page only. Both now reach every radar. Agent decisions, fitted
gameplay tuning, unless marked.

**Gear, flaps and bay on every row.** The deployed fractions the RCS page draws (actual travel 0 to 1, never
the switches) are now on the combat row every other radar reads, through one function,
`flight::State::deployed`, and the same signature function, so the configuration multiplier
`(1 + 0.25*gear) * (1 + 0.15*flaps) * (1 + 0.50*bay_open)` is unchanged and not duplicated:

| Aircraft | Where the fractions come from |
| --- | --- |
| A human seat, single player or networked | Its flight state, through the combat launcher (`Launcher::deployed`) into its row; the host steps every seat's flight, so peers' radars see it with no wire change |
| The AI's view of a human seat | The same flight state (`AiWings::human_object`) |
| An AI aircraft or wingman | Its own flight state, written to its row with its pose each tick (`AiWings::mirror_pose_out`); the AI opens its bay for a release since BMB-AI |

Gear, flaps and bay already reach every client for the animation (the snapshot's devices) and are in the
exact flight state, so no protocol change was needed. Consumers: the aircraft radars (player, peers, AI),
the surface radars, radar missile seekers and the jammer burn-through comparison. The bay term applies only
to an aircraft with reviewed bays (`State::bay_available`).

Measured, nose-on against a 90 nmi search radar in clear air (an F-22 with only bay stores, signature 10):
clean 28.46 nmi, gear down 31.82 (1.118 times, the square root of 1.25), bay open 34.86 (1.225 times, the
square root of 1.5), gear, flaps and bay all out 41.79. Against an SA-6 (80,000 ft, `surface-sam2-b2-bay`,
a B-2 at 1,000 ft above the site): bay shut 1.35 nmi, bay open 1.64 (1.215 times; the aspect is a little
flatter at the longer distance, at one aspect it is exactly the square root of 1.5), gear down 1.50.

**The player's jammer.** Retail's key is J, "Jammer on or off" ([keyboard spec](spec/keyboard.md),
confirmed by static disassembly), and the RWR's `JAM` label is the manual's (pp. 94 and 95,
[RWR spec](spec/rwr.md)). Both already existed; the switch moved the ECM record's own missile deception but
never reached a radar, because a human seat's row carried no jammer. Now the row carries the aircraft's
jammer while it is installed, reviewed and undamaged (`Ownship::working_jammer`), on while the switch is on
and the engine runs. It radiates only with the record's radar-deception mode and a positive strength
(`live::radiates`): a record without it (the A-4E's `F4.ECM`, the Tu-95's `TU95.ECM`) still moves the switch
for its missile deception but no radar hears it. Cockpit: `JAM` on the RWR lights only while the jammer
radiates (not for a failed ECM or a record that cannot radiate), and J says `Jammer on`, `Jammer off`,
`Jammer failed` or `No radar jammer` on the HUD line (the wording is an agent decision; retail's messages
are not recovered). The live-fire diagnostic line's `ECM ON/OFF/FAIL` is unchanged.

**The AI's jammer rule** (agent-authored, first pass, `tore_sim::sensors::self_protection`, applied on the
host by `tore_world::jammers`). An AI aircraft with a working jammer (as above, engine running, airborne)
jams while any of these holds, reviewed every quarter second (30 ticks):

- a hostile radar weapon has it locked: an AI aircraft's lock with a radar store chosen, a surface radar
  tracking or firing at it, or a human's radar track (TWS);
- a radar-guided missile is guiding on it;
- it is inside a known hostile radar's detection ring: a radar that is emitting (a SAM battery's radar, a
  radar-directed unit, an aircraft with its radar on), in terrain line of sight and within the warning
  receiver's 50 nmi, that would detect it with its jammer off by the aircraft radars' own rule (its
  signature and aspect from that radar, gear, flaps, bay and stores, look-down clutter). The radar's search
  angles are not applied: the ring is all-round.

Otherwise it is off, because jamming makes the aircraft an emitter every passive receiver within 50 nmi
hears as a bearing strobe, far beyond where a radar would find it. A stealthy aircraft therefore jams only
inside the small ring its own signature allows (a B-2 against an SA-2: 2.47 nmi nose-on), a B-52 from much
farther. The decision lives on the aircraft's combat row (`Target::jammer_active`), which a checkpoint
already codes; it is a pure function of the tick's rows, so replays and restores repeat it. A human's
jammer is always the human's switch.

**What jamming does.** One row, every radar: the aircraft radars (the player's, other players', the AI's),
the surface radars, the warning receivers' emitter lists (an unknown-range emitter on the RWR and RCS
page) and the radar scopes' bearing strobes, with the existing received-interference and burn-through rules
above. Measured (`surface-sam2-b52-jammer`): an SA-6 sees a B-52 at 10,000 ft (signature 177 with its
stores) at its nominal 13.17 nmi clean, and at 10.16 nmi with the jammer on (its burn-through 5.92 nmi; the
large signature keeps the return above the noise beyond it, as the rule allows). An AI B-52 running at the
defended column from 20 nmi (`ai-strike-b52-jammer`) switches on at 13.15 nmi, the SA-6's 13.17 nmi ring.
Two enemy B-52s 20 nmi from a player's F/A-18D jam from the first review and its scope shows two strobes
(`ai-b52-jammer-strobe`); 75 nmi out they stay silent, and Tu-95s never jam.

**Who can jam.** From `--sensor-summary` on the current roster: no aircraft carries an unreviewed ECM
record. Records with no radar-deception mode (strength 0.00) cannot jam: the A-4E, F-4B and F-4J
(`F4.ECM`), MiG-21, MiG-23 and MiG-25 (`MIG21.ECM`), AV-8B and Mirage F1 (`AV8.ECM`), Yak-141
(`YAK141.ECM`), V-22 (`KA50.ECM`), A-7 (`A7.ECM`), F-104 and F-5E (`F104.ECM`), Tu-26 (`TU26.ECM`) and Tu-95
(`TU95.ECM`). The C-130, Mi-24, CH-47, MiG-17, 747, A310,
F-117 and Tornado IDS (Clean) carry no jammer. There is no EF-111 in the roster.

**Left out on purpose:** escort and stand-off jamming tactics, home-on-jam (no seeker profile has
`jammer_emissions`), false targets, AI routing around threats (SAM-3), and the hit-time ECM deception roll
for AI aircraft, which still reads the range fixture's switch (`target_jammer`) as before.

**Versions.** No wire change: the fractions and the switch were already in the exact flight state and the
snapshot. No checkpoint layout change: the row's configuration and `jammer_active` were already coded.
Outcomes change on the host, which SIMULATION_VERSION 12 and PROTOCOL_VERSION 84 (unreleased) cover. The
combat input tape (`--record-combat`) is version 9: each record adds the gear, flaps and bay; older tapes
replay retracted. Mission recordings gain the `aircraft.jammer` event (subject, `on`) whenever an aircraft's
jammer starts or stops radiating.

Covered by tests: `sensors::self_protection` (the ring is the clean detection range, an open bay widens it
by the square root of 1.5, nothing beyond 50 nmi is known), `combat::live::store_signature` (a seat's row
carries its deployment and an air-to-air radar sees gear down 1.118 times and bay open 1.225 times as far;
its jammer reaches the row and a fighter's strobes only while installed, undamaged and on, never for a
record without the RF mode), `jammers` (a B-52 jams inside an SA-2's ring and not outside or for its own
side, a lock or a radar missile switches it on anywhere, a stealthy aircraft only inside its small ring, no
power, no working jammer, the ground or terrain between means none), `world::jammer_tests` (the review
writes the row and holds between reviews) and `ai_wings` (an AI row and a human seat carry their
deployment).

Update (SAM-2, 2026-11-16) to the RCS section above ("applied on the RCS page only so far", and the F117-5,
SAM-1 and B1B-7 notes saying the open bay reaches the RCS page only): the deployment now reaches every
radar, see this section.

## Update RADAR-MERGE (2026-11-17): jammed threat rings

The radar integration round merged SAM-3 (the AI sizes its threat rings by its own signature) and SAM-2 (live
jammers), and wired the two together, as SAM-3's jammer hook asked. Agent decision, fitted.

**The rule.** An AI aircraft switches its jammer on as soon as it is inside a hostile radar's clean detection range
(SAM-2's rule above). From then on that radar sees it only where its echo beats its own jammer's noise. So the ring the
AI plans with round a radar site is now the range at which the site burns through this aircraft's jammer, not the clean
range:

- **One law, not a copy.** `sensors::surface::self_jammed_range_ft` finds the distance at which the radar's range against
  the aircraft, at that distance, equals the distance itself. The range at each distance is the live receiver's own rule:
  the jammer's received noise (`detection::received`), its full angular coupling (the noise comes from the aircraft's own
  direction) and the burn-through comparison, now one shared function (`track::ranges_against_interference_ft`, which
  `radar_ranges_ft` calls too). No clutter or notch, as before. A fixed 64-step bisection keeps it deterministic. A unit
  test pins it to `Receiver::range_ft` with the B-52's jammer on, at the worst aspect, against the SA-6 and the SA-2.
- **Who.** Only an aircraft with a working radar jammer: installed, reviewed, undamaged, with the radar-deception mode and
  a strength above 0 (`combat::live::radiates` on its combat row). Every other aircraft keeps the clean rings.
- **The echo carries the jammer.** `PlannedEcho` gains the aircraft's `JammerProfile` (or none), set from its row each step
  with the signature, and coded in the AI checkpoint (unreleased, within SIMULATION_VERSION 12 and PROTOCOL_VERSION 84). The
  planned receiver is the surface class (`SURFACE_PRESET`, radio band 0), so the site's band is all it needs.
- **Same worst aspect.** The planned signature is still the belly's (SAM-3's choice). A bigger echo pushes burn-through
  out, so the worst aspect is also the largest jammed range.

**What it does, at the worst aspect, clean (ring = the smaller of reach and detection, plus 2,000 ft):**

| Aircraft (signature, jammer) | SA-6 ring before / after | SA-2 ring before / after | SA-6, SA-2 detection jammed |
| --- | ---: | ---: | ---: |
| B-52 (100, `B52.ECM` Transitional 0.30) | 77,000 / 77,000 | 97,000 / 97,000 | 80,000, 120,000 |
| F-15E (100, `F15.ECM` Late 0.30) | 77,000 / 77,000 | 97,000 / 97,000 | 80,000, 120,000 |
| B-1B (40, `F18.ECM` Late 0.30) | 77,000 / 55,996 | 97,000 / 77,895 | 53,996, 75,895 |
| B-2 (1, `F18.ECM` Late 0.30) | 18,000 / 10,537 | 32,000 / 14,000 | 8,537, 12,000 |
| F-22A (10, `F22.ECM` Late 0.50) | 52,596 / 24,612 | 96,868 / 39,947 | 22,612, 37,947 |
| F-22N (50, `F22.ECM` Late 0.50) | 77,000 / 52,563 | 97,000 / 86,853 | 50,563, 84,853 |
| Rafale C (50, `F18.ECM` Late 0.30) | 77,000 / 62,369 | 97,000 / 86,853 | 60,369, 84,853 |
| X-31 (80, `F18.ECM` Late 0.30) | 77,000 / 77,000 | 97,000 / 97,000 | 76,362, 107,331 |

The B-52 and the F-15E do not change: at the belly (4 times 100) their echo stays above the noise out to the SA-6's whole
band, and against the SA-2 the jammed 120,000 ft is still beyond the missile's 95,000 ft reach. No aircraft with a
signature of 100 or more changes against these two sites. The F-117 carries no jammer and keeps SAM-3's rings. Stores and
an open bay only enlarge the echo, so they only enlarge the rings. The full table, with the open bay, is in
`.local/m3-aircraft/checks/radar-merge/ring-table.txt` (local).

**Where it shows.** `ai-strike-jammer-rings` (a B-1B held to 55,996 ft round the SA-6, an F-15E whole), and the B-2 of
`ai-strike-stealth-sa6` (10,537 ft instead of 18,000; it plans the same release, since 28,289 ft out is outside either).
`ai-strike-stealth-b2-bay` now starts with the B-2's ECM failed (`--ecm-failed`), so it still exercises the open-bay ring
on SAM-3's clean rings: with the jammer, no AGM-65G release can sit between the 10,537 and 12,456 ft rings with the target
covered. The strike driver prints `SITERING ... clean_ft= ring_ft= jammer=` with `--site-pass`.

**Open, for John.** Planning with the jammer assumes the AI will jam inside the ring, which SAM-2's rule does. If the rule
is tuned (fighters jamming, the first item SAM-2 left), the rings follow it automatically only while the rule still jams
inside a radar's clean range. The leg-aware aspect (SAM-3's open item) would shrink the jammed rings further.

Update (RADAR-MERGE, 2026-11-17) to "The jammer hook" in the SAM-3 update above: wired; `PlannedEcho::detection_ft` reads
`self_jammed_range_ft` for an aircraft with a working jammer, and the `jamming_factor` placeholder is gone.
