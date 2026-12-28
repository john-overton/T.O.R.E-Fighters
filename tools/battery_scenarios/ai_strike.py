"""Lane: flight. The AI strike driver (AI strike round, slice ST-D;
`.local/ai-a2g/plan.md`, docs/testing/lane-flight.md "AI strike driver").

`--a2g-run THEATER STEM --pilot ai` lets the AI fly the striker and prints
`ai-strike:` lines (PROFILE, RELEASE, IMPACT miss_ft, KILL, EGRESS, LOST) from
what the simulation reports. Two kinds of scenario use it:

* Driver scenarios, which pass today and keep passing as the strike behaviour
  lands: they check that the driver runs, that its report is consistent with
  itself (the summary counts the lines, a release comes before its impact),
  that a human-flown run is handed to the AI, and that a wing order goes out.
  `ai-strike-driver`, `ai-strike-handback`, `ai-strike-order`; the order scenarios `ai-wing-ground-order`
  and `ai-wing-lase` (slice ST-O).
* Takeover (slice ST-K): `ai-strike-takeover`, a human's laser bomb pass in LVL continued by the AI
  after a handback and taken back afterwards.
* Behaviour scenarios, one per weapon class (slice ST-T, the strike tactics):
  `ai-strike-bombs`, `ai-strike-rockets`, `ai-strike-maverick`,
  `ai-strike-jdam`, `ai-sead-harm`, `ai-strike-defended`. Each run names the
  pass it flew, releases, and ends the round within its skill's limits; the
  unguided ones also print the pass's drawn aim offset on the RELEASE line,
  which must lie inside the release circle when the draw says so and in the
  ring R to 2R otherwise.

* Lasing scenarios (slice ST-L, docs/spec/ai-strike.md "Lasing"): `ai-strike-laser-self` (an F-16C's
  Pave Spike lases its own GBU-10 through the whole fall in an offset turn, then exits; an Su-25's
  built-in cone holds its nose on the target instead) and `ai-strike-laser-buddy` (an AI lases for
  a player's GBU-10; an AI F-14 with only a GBU-10 and no designator drops on a player's spot; the
  same F-14 with nobody lasing does not choose the bomb). The runs print `PHASE`, `HOLD` and
  `LASER` lines for them.
* The committed-to-release window (John, 2026-10-28): `ai-strike-commit-aaa`, gunfire inside the
  last 5 s of a straight Mk 82 pass waits for the release (`COMMIT ... held_defence=yes`), and the
  same pass with a gun moved out under the run line breaks into Defend before the window opens.

`parse_runs` reads the output; the check functions are tested in
tools/test_battery_ai_strike.py.
"""
from __future__ import annotations

import dataclasses
import math
import re
from collections.abc import Callable
from statistics import median

from battery import Drive, Scenario, Step
from battery_scenarios.a2g_guided import IMPACT as A2G_IMPACT, KILL as A2G_KILL, RELEASE as A2G_RELEASE, SIGHT as A2G_SIGHT, TARGET as A2G_TARGET
from battery_scenarios.a2g_missiles import STRAIGHT_FLUSH

LINE = re.compile(r"^ai-strike: (\S+)(?: (.*))?$", re.M)
FIELD = re.compile(r'(\w+)=("[^"]*"|\S+)')

# John's release circle (2026-10-11, docs/spec/ai-strike.md#skill-and-release-precision), by skill
# 0 (Novice), 1 (Average), 2 (Experienced), 3 (Ace): 85, 60, 35 and 10 m, in feet (279, 197, 115
# and 33).
CIRCLE_M = {0: 85.0, 1: 60.0, 2: 35.0, 3: 10.0}
CIRCLE_FT = {skill: metres / 0.3048 for skill, metres in CIRCLE_M.items()}
# The release gate (`strike.rs` GATE_SHARE and GATE_FLOOR_FT): the cue may be this far from the aim
# point at the release, so the bomb's mean impact may sit this far outside the drawn aim.
GATE_FT = {skill: max(0.1 * r, 10.0) for skill, r in CIRCLE_FT.items()}
# The bomb's own scatter, on top of the aim offset: half what it was at 3 degrees (800 ft), as John
# halved the scatter to 1.5 degrees. The worst of the specced cases is the level Mk 82 (about 385
# ft across the track); the dive is about 155 ft.
SCATTER_FT = 400.0
# Horizontal miss, in feet, a bomb pass may end within. The seeded aim offset is inside the circle
# 90% of passes and inside the ring R to 2R on the other 10%: a run whose RELEASE lines all say
# `inside=yes` is held to the circle plus the gate plus the scatter, any other to the ring's outer
# edge plus them.
MISS_FT_MAX = {skill: 2 * r + GATE_FT[skill] + SCATTER_FT for skill, r in CIRCLE_FT.items()}
MISS_FT_INSIDE = {skill: r + GATE_FT[skill] + SCATTER_FT for skill, r in CIRCLE_FT.items()}
# The release floor under threat Clear (`strike.rs` FLOOR_CLEAR_FT).
FLOOR_CLEAR_FT = 3000.0
# The driver rounds the aim offset to whole feet.
AIM_SLACK_FT = 1.0
# A rocket or a guided weapon is judged by the target, not a miss distance.
SKILLS = (0, 1, 2, 3)
EVENT_KINDS = ("RELEASE", "IMPACT", "KILL", "EGRESS", "LOST")
# LINEUP (2026-12-21): the most bank swings across 10 degrees each way a line-up may make before its
# release: John's climbing B-2 (20 before LINEUP, none after) and a B-52's level
# capture from 30,000 ft off the line (6 before, 1 after).
LINEUP_CLIMB_SWINGS = 4
LINEUP_LEVEL_SWINGS = 2
# Flat rudder turns (2026-12-21): the most bank a level bomb run may hold in the last
# 20 s before its release (a B-52's late correction banked 25 degrees before, a quarter
# of a degree with the rudder), and the least pedal it must have used there.
FLAT_TURN_LAST_S = 20.0
FLAT_TURN_MAX_BANK_DEG = 3.0
FLAT_TURN_MIN_PEDAL = 0.05
# Light rudder (2026-12-21): the other attack runs' fine corrections use half the pedal. A gun run's
# bank from three seconds before its first burst to its last (an A-10's weaved across 5 degrees each
# way three times, up to 15 degrees, before; within 1 with the rudder), a straight rocket run's bank
# in the last six seconds before its release (within half a degree with the rudder), and the least
# pedal each must have used.
LIGHT_RUDDER_GUN_MAX_BANK_DEG = 5.0
LIGHT_RUDDER_ROCKET_MAX_BANK_DEG = 3.0
LIGHT_RUDDER_LEAD_S = 3.0
LIGHT_RUDDER_LAST_S = 6.0
LIGHT_RUDDER_MIN_PEDAL = 0.02


@dataclasses.dataclass
class Run:
    """The `ai-strike:` lines of one driver run, in order, as (kind, fields)."""

    lines: list[tuple[str, dict[str, str]]]

    def of(self, kind: str) -> list[dict[str, str]]:
        return [f for k, f in self.lines if k == kind]

    def first(self, kind: str) -> dict[str, str] | None:
        found = self.of(kind)
        return found[0] if found else None

    @property
    def setup(self) -> dict[str, str]:
        return self.first("setup") or {}

    @property
    def summary(self) -> dict[str, str]:
        return self.first("summary") or {}

    @property
    def skill(self) -> int:
        return int(self.setup.get("skill", "-1"))

    def times(self, kind: str) -> list[float]:
        return [float(f["t"]) for f in self.of(kind) if "t" in f]


def parse_line(kind: str, rest: str | None) -> dict[str, str]:
    """`key=value` fields; a quoted value keeps its spaces and loses its quotes."""
    fields = {}
    for key, value in FIELD.findall(rest or ""):
        fields[key] = value[1:-1] if value.startswith('"') else value
    return fields


def parse_runs(output: str) -> list[Run]:
    """The runs in `output`: each ends at its `ai-strike: done`."""
    runs: list[Run] = []
    current: list[tuple[str, dict[str, str]]] = []
    for m in LINE.finditer(output):
        kind, rest = m.group(1), m.group(2)
        if kind == "done":
            runs.append(Run(current))
            current = []
        elif kind == "no":
            current.append(("no-release", {}))
        else:
            current.append((kind, parse_line(kind, rest)))
    if current:
        runs.append(Run(current))
    return runs


def number(value: str | None) -> float:
    try:
        return float(value) if value is not None else math.nan
    except ValueError:
        return math.nan


def consistency_problems(run: Run, label: str) -> list[str]:
    """What must hold of any run, whatever the AI does."""
    problems: list[str] = []
    kinds = [k for k, _ in run.lines]
    for once in ("setup", "start", "summary"):
        if kinds.count(once) != 1:
            problems.append(f"{label}: {kinds.count(once)} {once} lines, want 1")
    if "setup" in kinds and "PROFILE" not in kinds:
        problems.append(f"{label}: no PROFILE line")
    s = run.summary
    if not s:
        return problems
    counts = {
        "releases": len(run.of("RELEASE")),
        "impacts": len(run.of("IMPACT")),
        "kills": len(run.of("KILL")),
    }
    for key, count in counts.items():
        if s.get(key) != str(count):
            problems.append(f"{label}: summary says {key}={s.get(key)}, the lines show {count}")
    for key, kind in (("egress", "EGRESS"), ("lost", "LOST")):
        want = "yes" if run.of(kind) else "no"
        if s.get(key) != want:
            problems.append(f"{label}: summary says {key}={s.get(key)}, the lines show {want}")
    if counts["releases"] == 0 and "no-release" not in kinds:
        problems.append(f"{label}: no release, but the run does not say so")
    if counts["releases"] and "no-release" in kinds:
        problems.append(f"{label}: released, yet says no release")
    if counts["impacts"] > counts["releases"]:
        problems.append(f"{label}: {counts['impacts']} impacts for {counts['releases']} releases")
    releases, impacts = run.times("RELEASE"), run.times("IMPACT")
    if impacts and (not releases or min(impacts) < min(releases)):
        problems.append(f"{label}: an impact before the first release")
    egress = run.times("EGRESS")
    if egress and (not releases or min(egress) < min(releases)):
        problems.append(f"{label}: egress before the first release")
    if len(run.of("LOST")) > 1:
        problems.append(f"{label}: lost more than once")
    stamps = [float(f["t"]) for k, f in run.lines if k in EVENT_KINDS and "t" in f]
    if stamps != sorted(stamps):
        problems.append(f"{label}: events out of order in time: {stamps}")
    return problems


def driver_problems(output: str, want: int, forced: list[str | None]) -> list[str]:
    """`ai-strike-driver`: `want` runs, each consistent, each echoing the profile it was asked
    to fly and a PROFILE line that is either the forced one or an honest `none`."""
    runs = parse_runs(output)
    if len(runs) != want:
        return [f"{len(runs)} runs finished, want {want}"]
    problems: list[str] = []
    for i, (run, profile) in enumerate(zip(runs, forced)):
        label = f"run {i + 1}"
        problems += consistency_problems(run, label)
        if run.setup.get("profile") != (profile or "none"):
            problems.append(f"{label}: setup says profile={run.setup.get('profile')}, asked {profile}")
        named = run.first("PROFILE") or {}
        if named.get("requested") != (profile or "none"):
            problems.append(f"{label}: PROFILE requested={named.get('requested')}, asked {profile}")
        if named.get("name") not in ("none", profile):
            problems.append(f"{label}: PROFILE name={named.get('name')}, want {profile} or none")
        if run.setup.get("hp", "0") == "0":
            problems.append(f"{label}: the target has no hit points")
    return problems


def handback_problems(output: str) -> list[str]:
    """`ai-strike-handback`: run 1 holds the trigger in LVL, so a bomb leaves the human before the
    handoff; run 2 hands back with the bomb selected and nothing released."""
    runs = parse_runs(output)
    if len(runs) != 2:
        return [f"{len(runs)} runs finished, want 2"]
    problems: list[str] = []
    for i, run in enumerate(runs):
        label = f"run {i + 1}"
        problems += consistency_problems(run, label)
        back = run.first("HANDBACK")
        if back is None:
            problems.append(f"{label}: no HANDBACK line")
            continue
        if back.get("mode") != "LVL":
            problems.append(f"{label}: handed back in {back.get('mode')}, asked LVL")
        if back.get("selected") in (None, "0"):
            problems.append(f"{label}: handed back with station {back.get('selected')} selected, want the bomb's")
        if run.of("DESIGNATE") == [] or run.first("DESIGNATE").get("target") == "none":
            problems.append(f"{label}: the human designated nothing")
        after = [t for t in run.times("ACTIVITY") if t >= float(back["t"])]
        if not after:
            problems.append(f"{label}: no AI activity at or after the handback")
    first = runs[0]
    released = first.times("RELEASE")
    back = first.first("HANDBACK")
    if not released:
        problems.append("run 1: the human released nothing before the handback")
    elif back and released[0] >= float(back["t"]):
        problems.append("run 1: the first release came after the handback")
    for impact in first.of("IMPACT")[:1]:
        miss = number(impact.get("miss_ft"))
        if not miss <= 1500:
            problems.append(f"run 1: the human's bomb ended {impact.get('miss_ft')} ft from the target")
    if runs[1].of("RELEASE") and runs[1].times("RELEASE")[0] < float(runs[1].first("HANDBACK")["t"]):
        problems.append("run 2: the human released, but the trigger was never pressed")
    return problems


# A laser bomb the AI guides on the human's laser ends this close to the target, feet.
TAKEOVER_MISS_FT = 500.0


def takeover_problems(output: str) -> list[str]:
    """`ai-strike-takeover` (slice ST-K, docs/spec/ai-strike.md "Takeover and handback"): a human sets
    up a laser bomb pass in LVL with the laser on by hand and gives the aircraft back mid-pass; the AI
    continues the same pass on the same target with the same store, in LVL with the laser on, and the
    bomb guides home; the human takes the aircraft back and finds its cockpit as left, one bomb fewer."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"{len(runs)} runs finished, want 1"]
    run = runs[0]
    problems = consistency_problems(run, "run 1")
    back = run.first("HANDBACK")
    over = run.first("TAKEOVER")
    if back is None or over is None:
        return problems + ["no HANDBACK or TAKEOVER line"]
    t_back = number(back.get("t"))
    if back.get("mode") != "LVL" or back.get("laser") != "hand-on":
        problems.append(f"handed back in {back.get('mode')} with the laser {back.get('laser')}, asked LVL hand-on")
    if back.get("designated") in (None, "none"):
        problems.append("the human designated nothing")
    if (over.get("target"), over.get("station"), over.get("mode")) != (
        back.get("designated"), back.get("selected"), "LVL"
    ):
        problems.append(
            f"the AI took over target={over.get('target')} station={over.get('station')} mode={over.get('mode')}, "
            f"the human left {back.get('designated')} station {back.get('selected')} LVL"
        )
    passes = [f.get("name") for f in run.of("PROFILE") if number(f.get("t")) >= t_back]
    if passes[:1] != ["level"]:
        problems.append(f"the AI flew {passes[:1] or 'nothing'}, want a level run")
    releases = [t for t in run.times("RELEASE") if t >= t_back]
    if not releases:
        problems.append("the AI released nothing after the handback")
    impacts = run.of("IMPACT")
    first_impact = number(impacts[0].get("t")) if impacts else math.inf
    if not impacts:
        problems.append("the bomb never ended")
    elif not number(impacts[0].get("miss_ft")) <= TAKEOVER_MISS_FT:
        problems.append(f"the laser bomb ended {impacts[0].get('miss_ft')} ft from the target")
    kept = run.of("KEPT")
    if not kept:
        problems.append("no KEPT line: the AI flew without the human's cockpit")
    for line in kept:
        if line.get("mode") != "LVL" or line.get("laser") != "hand-on" or line.get("selected") != back.get("selected"):
            problems.append(f"the AI changed the human's cockpit: {line}")
            break
        if line.get("lasing") != "yes" and number(line.get("t")) < first_impact:
            problems.append(f"the laser stopped at t={line.get('t')}, before the bomb ended")
            break
    take = run.first("TAKEBACK")
    if take is None:
        return problems + ["no TAKEBACK line"]
    if (take.get("mode"), take.get("laser"), take.get("selected")) != ("LVL", "hand-on", back.get("selected")):
        problems.append(f"the human found mode={take.get('mode')} laser={take.get('laser')} station={take.get('selected')}")
    want = number(run.setup.get("rounds")) - len(run.of("RELEASE"))
    if number(take.get("rounds")) != want:
        problems.append(f"the human found {take.get('rounds')} rounds, want {want:.0f}")
    return problems


def order_problems(output: str) -> list[str]:
    """`ai-strike-order`: the seat designates, gives the order, and the world answers it."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"{len(runs)} runs finished, want 1"]
    run = runs[0]
    problems = consistency_problems(run, "run 1")
    order = run.first("ORDER")
    if order is None:
        return problems + ["no ORDER line"]
    if order.get("designated") in (None, "none"):
        problems.append("the order went out with nothing designated")
    reply = run.first("ORDER-REPLY")
    if reply is None:
        problems.append("the world gave no reply to the order")
    elif reply.get("result") not in ("given", "refused", "failed"):
        problems.append(f"order reply {reply.get('result')}")
    elif not reply.get("message"):
        problems.append("the order's reply has no words")
    if run.setup.get("order") in (None, "none"):
        problems.append("setup does not name the order")
    return problems


def ground_order_problems(output: str, runs_wanted: list[dict]) -> list[str]:
    """The wing orders onto the ground (slice ST-O). Each wanted run has a `label` and a `kind`:
    `strike` (Alt+E, Alt+R, Alt+F: the wingman holds the object as its order and releases),
    `class` (Alt+W: it holds a class order and releases), `lase` (it holds the lase order),
    `refused` (no usable surface store: the order is refused, nothing is held, nothing released)
    or `free` (attack on contact: taken, nothing held)."""
    runs = parse_runs(output)
    if len(runs) != len(runs_wanted):
        return [f"{len(runs)} runs finished, want {len(runs_wanted)}"]
    problems: list[str] = []
    for run, want in zip(runs, runs_wanted):
        label, kind = want["label"], want["kind"]
        problems += consistency_problems(run, label)
        order, reply, state = run.first("ORDER"), run.first("ORDER-REPLY"), run.first("ORDER-STATE")
        if order is None or reply is None or state is None:
            problems.append(f"{label}: missing ORDER, ORDER-REPLY or ORDER-STATE line")
            continue
        if order.get("designated") in (None, "none"):
            problems.append(f"{label}: the order went out with nothing designated")
        message = reply.get("message", "")
        held = {k: state.get(k, "none") for k in ("strike_order", "lase_order")}
        classes = int(state.get("class_order", "0"))
        if kind == "refused":
            if "no usable surface store" not in message:
                problems.append(f"{label}: reply {message!r}, want the no usable surface store refusal")
            if held["strike_order"] != "none" or held["lase_order"] != "none" or classes:
                problems.append(f"{label}: a refused order left an order standing: {state}")
            if run.of("RELEASE"):
                problems.append(f"{label}: the refusing wingman released")
            continue
        if reply.get("result") != "given" or "1 applied" not in message:
            problems.append(f"{label}: reply {reply.get('result')} {message!r}, want 1 applied")
        if kind == "strike":
            if held["strike_order"] == "none" or classes or held["lase_order"] != "none":
                problems.append(f"{label}: want one strike order held, got {state}")
        elif kind == "class":
            if classes < 1 or held["strike_order"] != "none":
                problems.append(f"{label}: want a class order held, got {state}")
        elif kind == "lase":
            # The lase duty (slice ST-L, wired at ST-INT) orders the wingman onto the target it
            # lases, so a strike order on that same object may stand beside the lase order.
            if held["lase_order"] == "none" or held["strike_order"] not in ("none", held["lase_order"]) or classes:
                problems.append(f"{label}: want the lase order held, got {state}")
            if want.get("flies", False):
                problems += lase_flown_problems(run, label, float(order.get("t", "nan")))
        elif kind == "free":
            if held["strike_order"] != "none" or held["lase_order"] != "none" or classes:
                problems.append(f"{label}: attack on contact holds no ground order, got {state}")
        if kind in ("strike", "class") and want.get("release", True) and not run.of("RELEASE"):
            problems.append(f"{label}: the wingman never released")
    return problems


def lase_flown_problems(run: Run, label: str, ordered_at: float) -> list[str]:
    """Lase my target flown (ST-INT): the wingman enters the lase hold within 2 s of the order,
    its laser comes up Lasing and stays so, it flies at least two HOLD lines inside the laser's
    reach and outside 2 nm (the orbit is 3 nm), and it drops nothing."""
    problems: list[str] = []
    plane = (run.first("start") or {}).get("plane")
    lase_at = [float(p["t"]) for p in run.of("PHASE") if p.get("name") == "Lase" and "t" in p]
    if not lase_at:
        problems.append(f"{label}: the wingman never entered the lase hold")
    elif not lase_at[0] - ordered_at <= 2.0:
        problems.append(f"{label}: the lase hold began {lase_at[0] - ordered_at:.1f} s after the order, want 2 s")
    lasers = [x for x in run.of("LASER") if x.get("plane") == plane and number(x.get("t")) >= ordered_at]
    if not any(x.get("state") == "Lasing" for x in lasers):
        problems.append(f"{label}: the wingman's laser never came up after the order")
    elif lasers[-1].get("state") != "Lasing":
        problems.append(f"{label}: the wingman's spot was lost ({lasers[-1].get('state')} {lasers[-1].get('mask')})")
    holds = run.of("HOLD")
    if len(holds) < 2:
        problems.append(f"{label}: {len(holds)} HOLD lines, want at least two")
    for h in holds[1:]:
        r = number(h.get("range_ft"))
        if not 2 * 6076.0 <= r < LASER_REACH_FT:
            problems.append(f"{label}: the hold at t={h.get('t')} was {r:.0f} ft out, want 2 nm to the laser's reach")
    if run.of("RELEASE"):
        problems.append(f"{label}: the lasing wingman released")
    return problems


def clear_air_strike_problems(output: str, kill: bool = True) -> list[str]:
    """`kill=False` (the Mk 82 run) asks for a bomb on its target instead of a building kill: one
    Mk 82 rarely destroys a 500 hp HQ building, and the Maverick wingman often kills the striker's
    bunker first, so a kill there depended on which target a long pass happened to pick."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems = consistency_problems(run, "HQ strike")
    if not any(number(r.get("t")) > 10 for r in run.of("RELEASE")):
        problems.append("no release after the air threat was removed")
    if kill and not any(k.get("victim", "").startswith("0x500000") for k in run.of("KILL")):
        problems.append("the strike did not destroy a building at the HQ site")
    limit = MISS_FT_MAX.get(run.skill)
    if not kill and limit is not None and not any(
        number(i.get("miss_ft")) <= limit for i in run.of("IMPACT")
    ):
        problems.append(f"no bomb landed within {limit:.0f} ft of its target")
    if not run.of("EGRESS"):
        problems.append("the strike did not egress")
    return problems


def quick_wing_problems(output: str) -> list[str]:
    """`qmc-strike-wing`: a Quick Mission's friendly wing 2 with a ground target set. Run 1 is
    bombers (an A-4E, bomber class): the mission gives them the Strike role and they release.
    Run 2 is fighters (an F-16C): they keep CAP and release nothing."""
    runs = parse_runs(output)
    if len(runs) != 2:
        return [f"{len(runs)} runs finished, want 2"]
    problems: list[str] = []
    for run, role, label in zip(runs, ("strike", "cap"), ("bombers", "fighters")):
        problems += consistency_problems(run, label)
        found = run.first("ROLE")
        if found is None:
            problems.append(f"{label}: no ROLE line")
        elif found.get("role") != role:
            problems.append(f"{label}: the wing was given role {found.get('role')}, want {role}")
        released = bool(run.of("RELEASE"))
        if role == "strike" and not released:
            problems.append(f"{label}: the Strike wing never released")
        # The wing picks its own target; the driver measures to the one it struck (nr-cue: it used to
        # measure to the driver's, 1,830 ft away, and the bomb looked 1,800 ft off).
        limit = MISS_FT_MAX.get(run.skill)
        for impact in run.of("IMPACT") if role == "strike" and limit is not None else []:
            if not number(impact.get("miss_ft")) <= limit:
                problems.append(f"{label}: impact {impact.get('miss_ft')} ft from its target, want at most {limit:.0f}")
        if role == "cap" and released:
            problems.append(f"{label}: the CAP wing released on the ground")
    return problems


# The helicopter break (docs/spec/ai-strike.md, "Helicopter defence"): the offsets the search may take
# off the threat's bearing, the slowest it flies a break, the steepest flight path it asks for, the
# lowest the helicopter may be in a run it lives through.
BREAK_OFFSETS = (60.0, 90.0, 120.0)
BREAK_KT_MIN = 75.0
BREAK_PITCH_MAX_DEG = 10.0
HELI_AGL_MIN_FT = 150.0


def leave_problems(run: Run, label: str, unknown_shooter: bool) -> list[str]:
    """The ambush rule (John, 2026-10-29): `threat_leave` is the answer to a shot from a site the
    helicopter did not know, so each `threat_leave` follows a `SHOT ... known=no` fired since the
    previous `threat_leave` (or the start). A leave that follows only shots from sites it knew
    (`known=yes`, or `none` for no picture) is a fault in every run; with `unknown_shooter` wanted,
    a leave with no shot at all before it is one too (a gun's ambush has no SHOT line, so only the
    run that lays out a missile ambush asks for this)."""
    problems: list[str] = []
    shots = [(float(f["t"]), f.get("known", "none")) for f in run.of("SHOT") if "t" in f]
    previous = float("-inf")
    for leave in (f for f in run.of("THREAT") if f.get("decision") == "threat_leave"):
        at = float(leave.get("t", "nan"))
        since = [known for t, known in shots if previous < t <= at]
        if since and "no" not in since:
            problems.append(f"{label}: threat_leave at t={at:.1f} after only shots from sites it knew ({since})")
        elif unknown_shooter and not since:
            problems.append(f"{label}: threat_leave at t={at:.1f} with no SHOT from an unknown site before it")
        previous = at
    if unknown_shooter and not any(f.get("known") == "no" for f in run.of("SHOT")):
        problems.append(f"{label}: no SHOT with known=no, the ambush was not by a site it did not know")
    return problems


def heli_defense_problems(output: str, runs_wanted: list[dict]) -> list[str]:
    """`ai-strike-heli-defended`: for each run (`label`, `profile` or None for any, `breaks` BREAK
    lines at least, `release` wanted, `no_release`, `hurt`, `kill`, `egress`, `decisions` the THREAT reasons
    wanted in this order, `no_decisions` none made, `sead` the SEAD stand-in fired, `unknown_shooter` every
    `threat_leave` follows a SHOT from a site it did not know, `ahead` a move-ahead plan made,
    `outside_reach` never inside the reach of a defence it knew, the summary's `reach_margin_ft`), the AI
    named its pass, flew the helicopter
    break (each BREAK at an offset of 60, 90 or 120 degrees, at 75 knots or more, no steeper than 10
    degrees, never blocked by the ground), made its threat decisions (slice H4: hold off outside a
    known ring, resume, switch targets, go home, leave an ambush's ring), released as wanted, was not
    lost and did not fly lower than 150 ft above the ground."""
    runs = parse_runs(output)
    if len(runs) != len(runs_wanted):
        return [f"{len(runs)} runs finished, want {len(runs_wanted)}"]
    problems: list[str] = []
    for run, want in zip(runs, runs_wanted):
        label = want["label"]
        problems += consistency_problems(run, label)
        named = (run.of("PROFILE") or [{}])[-1]
        if want.get("profile") and named.get("name") != want["profile"]:
            problems.append(f"{label}: flew PROFILE {named.get('name')}, want {want['profile']}")
        breaks = run.of("BREAK")
        if len(breaks) < want.get("breaks", 0):
            problems.append(f"{label}: {len(breaks)} BREAK lines, want at least {want['breaks']}")
        for line in breaks:
            at = f"{label}: BREAK at t={line.get('t')}"
            if number(line.get("offset")) not in BREAK_OFFSETS:
                problems.append(f"{at} is {line.get('offset')} degrees off the bearing, want one of {BREAK_OFFSETS}")
            if not number(line.get("speed_kt")) >= BREAK_KT_MIN:
                problems.append(f"{at} at {line.get('speed_kt')} kt, want {BREAK_KT_MIN:.0f} or more")
            if not abs(number(line.get("pitch"))) <= BREAK_PITCH_MAX_DEG:
                problems.append(f"{at} asks for a flight path of {line.get('pitch')} degrees")
            if number(line.get("blocked_s")) != 0:
                problems.append(f"{at} is blocked by the ground for {line.get('blocked_s')} s")
        made = [line.get("decision") for line in run.of("THREAT")]
        wanted = [f"threat_{d}" for d in want.get("decisions", [])]
        rest = iter(made)
        if not all(any(d == m for m in rest) for d in wanted):
            problems.append(f"{label}: threat decisions {made}, want {wanted} in that order")
        if want.get("no_decisions") and made:
            problems.append(f"{label}: threat decisions {made}, want none")
        if want.get("ahead") and not run.of("AHEAD"):
            problems.append(f"{label}: no move-ahead plan (AHEAD line)")
        if want.get("outside_reach") and not number(run.summary.get("reach_margin_ft")) >= 0:
            problems.append(f"{label}: came {run.summary.get('reach_margin_ft')} ft inside the reach of a "
                            "defence it knew")
        problems += leave_problems(run, label, want.get("unknown_shooter", False))
        if want.get("sead") and not run.of("SEAD"):
            problems.append(f"{label}: the SEAD stand-in never fired")
        if want.get("release") and not (run.of("RELEASE") and run.of("IMPACT")):
            problems.append(f"{label}: no release and impact")
        if want.get("egress") and not run.of("EGRESS"):
            problems.append(f"{label}: never egressed")
        if want.get("no_release") and run.of("RELEASE"):
            problems.append(f"{label}: released into a ring it knew ({run.first('RELEASE')})")
        if want.get("hurt") and not _target_hurt(run):
            problems.append(f"{label}: the target is unhurt ({run.summary.get('target_hp')})")
        if want.get("kill") and not any(k.get("target") == "yes" for k in run.of("KILL")):
            problems.append(f"{label}: the target was not killed ({run.summary.get('target_hp')})")
        if run.of("LOST"):
            problems.append(f"{label}: the helicopter was lost ({run.first('LOST')})")
        low = number(run.summary.get("min_agl_ft"))
        if not low >= HELI_AGL_MIN_FT:
            problems.append(f"{label}: flew down to {run.summary.get('min_agl_ft')} ft above the ground")
    return problems


def quick_heli_problems(output: str) -> list[str]:
    """`qmc-strike-heli`: a Quick Mission's friendly wing 2 of two helicopters with a ground target
    set (an Mi-24 pair, then an AH-64 pair): the mission gave them the Strike role, started them at
    1,500 ft over the ground, and they released. A loss to the target's defences is allowed."""
    runs = parse_runs(output)
    if len(runs) != 2:
        return [f"{len(runs)} runs finished, want 2"]
    problems: list[str] = []
    for run, label in zip(runs, ("mi24 pair", "ah64 pair")):
        problems += consistency_problems(run, label)
        found = run.first("ROLE")
        if found is None:
            problems.append(f"{label}: no ROLE line")
        elif found.get("role") != "strike":
            problems.append(f"{label}: the wing was given role {found.get('role')}, want strike")
        height = number((run.first("start") or {}).get("alt_ft"))
        if not abs(height - 1500.0) <= 100.0:
            problems.append(f"{label}: started {height:.0f} ft over the ground, want 1,500")
        if not run.of("RELEASE"):
            problems.append(f"{label}: the Strike wing never released")
    return problems


def strike_problems(output: str, runs_wanted: list[dict]) -> list[str]:
    """The behaviour scenarios: for each run (a dict with `label`, `profile`, `skill`, and
    optional `miss` (bomb miss limit) or `weapon_hit`), the AI named the pass it flew, released,
    ended the round near the target, left, and was not lost."""
    runs = parse_runs(output)
    if len(runs) != len(runs_wanted):
        return [f"{len(runs)} runs finished, want {len(runs_wanted)}"]
    problems: list[str] = []
    for run, want in zip(runs, runs_wanted):
        label = want["label"]
        problems += consistency_problems(run, label)
        # The pass the AI reports flying: the last PROFILE line (the first is the driver's echo).
        named = (run.of("PROFILE") or [{}])[-1]
        profile = want.get("profile")
        if profile and named.get("name") != profile:
            problems.append(f"{label}: flew PROFILE {named.get('name')}, asked {profile}")
        if not run.of("RELEASE"):
            problems.append(f"{label}: no RELEASE")
        if not run.of("IMPACT"):
            problems.append(f"{label}: no IMPACT")
        limit = want.get("miss")
        if limit is not None and want.get("skill") in CIRCLE_FT:
            problems += aim_problems(run, label, want["skill"])
            if run.of("RELEASE") and all(r.get("inside") == "yes" for r in run.of("RELEASE")):
                limit = min(limit, MISS_FT_INSIDE[want["skill"]])
            # A rocket's or gun's own spread in place of the bomb's scatter.
            limit += want.get("spread", SCATTER_FT) - SCATTER_FT
        # A stick (`stick=True`, 2026-12-21): each later bomb may land as much farther on as the
        # aircraft flew between the first release and its own. The C-130's eight-bomb stick is about
        # 450 ft long, so its last bomb passed or failed on its scatter draw alone.
        flown = {}
        if want.get("stick") and run.of("RELEASE"):
            first_range = number(run.of("RELEASE")[0].get("range_ft"))
            flown = {r.get("n"): max(first_range - number(r.get("range_ft")), 0.0) for r in run.of("RELEASE")}
        for impact in run.of("IMPACT") if limit is not None else []:
            miss = number(impact.get("miss_ft"))
            allowed = limit + flown.get(impact.get("n"), 0.0)
            if not miss <= allowed:
                problems.append(f"{label}: impact {impact.get('miss_ft')} ft from the target, want at most {allowed:.0f}")
        problems += maneuver_problems(run, label, want)
        lost_allowed = run.of("LOST") and want.get("may_lose")
        # A helicopter leaves too slowly for the driver's one-mile EGRESS inside its settle time.
        egress_wanted = want.get("egress", True) and not want.get("no_egress")
        if limit is not None and egress_wanted and run.of("RELEASE") and not run.of("EGRESS") and not lost_allowed:
            problems.append(f"{label}: no EGRESS after the release")
        if run.of("LOST") and not want.get("may_lose"):
            problems.append(f"{label}: the striker was lost ({run.first('LOST')})")
        if want.get("defends") and not any(a.get("name") == "Defending" for a in run.of("ACTIVITY")):
            problems.append(f"{label}: never defended against the defences")
        if want.get("hit") and not _target_hurt(run):
            problems.append(f"{label}: the target is unhurt ({run.summary.get('target_hp')})")
    return problems


# The committed-to-release window (docs/spec/ai-strike.md, John 2026-10-28): it opens 5 s or less
# from the release (the driver prints the estimate to 0.01 s), and the striker answers a held defence
# on the tick after the release (1/120 s); half a second is room for the controller's hand-over.
COMMIT_WINDOW_S = 5.0
COMMIT_REACT_S = 0.5


def _phase_at(run: Run, t: float) -> str | None:
    """The strike phase the last PHASE line before `t` named."""
    phase = None
    for p in run.of("PHASE"):
        if number(p.get("t")) < t:
            phase = p.get("name")
    return phase


def commit_held_problems(run: Run, label: str) -> list[str]:
    """`ai-strike-commit-aaa`, a held run: a COMMIT window opens at most 5 s from the release; gunfire
    reaches the striker while it is open (`held_defence=yes`, `held_at` inside the window); the run is
    not broken (no Defend between the opening and the release); the bomb leaves inside the window; and
    the striker defends right after the release."""
    problems: list[str] = []
    commits = run.of("COMMIT")
    opened = next((c for c in commits if c.get("open") == "yes"), None)
    if opened is None:
        return [f"{label}: the committed-to-release window never opened"]
    t_open = number(opened.get("t"))
    release_s = number(opened.get("release_s"))
    if not 0.0 <= release_s <= COMMIT_WINDOW_S:
        problems.append(f"{label}: the window opened {opened.get('release_s')} s from the release, want 0 to 5")
    closed = next((c for c in commits if c.get("open") == "no" and number(c.get("t")) >= t_open), None)
    if closed is None:
        return problems + [f"{label}: the window opened at t={t_open:.3f} and never closed"]
    t_close = number(closed.get("t"))
    held_at = number(closed.get("held_at"))
    if closed.get("held_defence") != "yes":
        problems.append(f"{label}: no defence came while the window was open (held_defence={closed.get('held_defence')})")
    elif not t_open <= held_at <= t_close:
        problems.append(f"{label}: the held defence at t={closed.get('held_at')} lies outside the window "
                        f"{t_open:.3f} to {t_close:.3f}")
    inside = [t for t in run.times("RELEASE") if t_open <= t <= t_close]
    if not inside:
        problems.append(f"{label}: no RELEASE inside the window {t_open:.3f} to {t_close:.3f} "
                        f"(releases at {run.times('RELEASE')})")
        return problems
    released = inside[0]
    if held_at > released:
        problems.append(f"{label}: the defence at t={held_at:.3f} came after the release at t={released:.3f}")
    broke = [number(p.get("t")) for p in run.of("PHASE")
             if p.get("name") == "Defend" and t_open <= number(p.get("t")) < released]
    if broke:
        problems.append(f"{label}: the run broke into Defend at t={broke[0]:.3f}, inside the window")
    defended = [number(p.get("t")) for p in run.of("PHASE")
                if p.get("name") == "Defend" and released <= number(p.get("t")) <= released + COMMIT_REACT_S]
    if not defended:
        problems.append(f"{label}: no Defend within {COMMIT_REACT_S} s after the release at t={released:.3f}")
    return problems


def commit_breaks_problems(run: Run, label: str) -> list[str]:
    """`ai-strike-commit-aaa`, the control: the same guns reach the striker before the window opens,
    so the attack breaks into Defend as before, with no window open and nothing released before it."""
    problems: list[str] = []
    defends = [number(p.get("t")) for p in run.of("PHASE") if p.get("name") == "Defend"]
    if not defends:
        return [f"{label}: the striker never defended"]
    t_defend = defends[0]
    if _phase_at(run, t_defend) != "Attack":
        problems.append(f"{label}: the first Defend at t={t_defend:.3f} came in {_phase_at(run, t_defend)}, "
                        "want it to break an attack run")
    early = [number(c.get("t")) for c in run.of("COMMIT") if c.get("open") == "yes" and number(c.get("t")) <= t_defend]
    if early:
        problems.append(f"{label}: the window opened at t={early[0]:.3f}, before the Defend at t={t_defend:.3f}; "
                        "the control must break outside it")
    if any(t <= t_defend for t in run.times("RELEASE")):
        problems.append(f"{label}: released before the Defend at t={t_defend:.3f}")
    return problems


def commit_problems(output: str, runs_wanted: list[dict]) -> list[str]:
    """`ai-strike-commit-aaa`: each wanted run is `held` (gunfire inside the window waits for the
    release) or `breaks` (gunfire before it breaks the run)."""
    runs = parse_runs(output)
    if len(runs) != len(runs_wanted):
        return [f"{len(runs)} runs finished, want {len(runs_wanted)}"]
    problems: list[str] = []
    for run, want in zip(runs, runs_wanted):
        label = want["label"]
        problems += consistency_problems(run, label)
        if want["kind"] == "held":
            problems += commit_held_problems(run, label)
        else:
            problems += commit_breaks_problems(run, label)
    return problems


# The AC-130's orbit from its guns' reach (docs/spec/ai-strike.md#ac-130): the slant range is planned
# at 80% of the 13,000 ft reach (90% at most when the bank cap grows the radius); a moving target
# stretches it a little either way. The bank never passes the AC-130's 30 degrees.
GUN_REACH_FT = 13000.0
ORBIT_SLANT_FT = (8000.0, GUN_REACH_FT)
ORBIT_BANK_MAX_DEG = 30.5
# Bursts the orbit takes to settle before its geometry is held to the limits.
ORBIT_SETTLE_BURSTS = 5


def gunship_problems(output: str, runs_wanted: list[dict]) -> list[str]:
    """`ai-strike-ac130`: for each run (a dict with `label` and `skill`), the AC-130 flew its orbit,
    fired its guns in bursts whose walked-in aim lies inside the skill circle (the ring R to 2R for a
    ring draw), kept the target inside its guns' reach and its bank under 30 degrees once settled,
    killed the target, and was not lost."""
    runs = parse_runs(output)
    if len(runs) != len(runs_wanted):
        return [f"{len(runs)} runs finished, want {len(runs_wanted)}"]
    problems: list[str] = []
    for run, want in zip(runs, runs_wanted):
        label = want["label"]
        problems += consistency_problems(run, label)
        named = (run.of("PROFILE") or [{}])[-1]
        if named.get("name") != "orbit":
            problems.append(f"{label}: flew PROFILE {named.get('name')}, want orbit")
        bursts = run.of("BURST")
        if not bursts:
            problems.append(f"{label}: no BURST")
            continue
        r = CIRCLE_FT[want["skill"]]
        for burst in bursts:
            aim = number(burst.get("aim_ft"))
            edge = r if burst.get("inside") == "yes" else 2 * r
            if not aim <= edge + AIM_SLACK_FT:
                problems.append(f"{label}: burst {burst.get('n')} aimed {burst.get('aim_ft')} ft out, beyond {edge:.0f}")
        for burst in bursts[ORBIT_SETTLE_BURSTS:]:
            slant = number(burst.get("slant_ft"))
            if not ORBIT_SLANT_FT[0] <= slant <= ORBIT_SLANT_FT[1]:
                problems.append(f"{label}: burst {burst.get('n')} from {burst.get('slant_ft')} ft slant, outside the guns' reach")
            if not abs(number(burst.get("bank_deg"))) <= ORBIT_BANK_MAX_DEG:
                problems.append(f"{label}: burst {burst.get('n')} at {burst.get('bank_deg')} degrees of bank")
        if not number(run.summary.get("gun_rounds")) > 0:
            problems.append(f"{label}: no gun rounds")
        if not any(k.get("target") == "yes" for k in run.of("KILL")):
            problems.append(f"{label}: the target was not killed ({run.summary.get('target_hp')})")
        if run.of("LOST"):
            problems.append(f"{label}: the gunship was lost ({run.first('LOST')})")
    return problems


def maneuver_problems(run: Run, label: str, want: dict) -> list[str]:
    """The ST-T2 maneuver checks a run may ask for: `min_dive` (every RELEASE in a dive at least
    this steep, degrees), `max_alt` / `min_alt` (every RELEASE's height above the ground),
    `first_pass` (the first RELEASE on pass 1), `moving` (True: the RELEASE lays a lead on the
    target; False: none) and `bursts` (at least this many gun bursts)."""
    problems: list[str] = []
    releases = run.of("RELEASE")
    for release in releases:
        dive, alt = number(release.get("dive_deg")), number(release.get("alt_ft"))
        if "min_dive" in want and not dive >= want["min_dive"]:
            problems.append(f"{label}: released in a {release.get('dive_deg')} degree dive, want at least {want['min_dive']}")
        if "max_alt" in want and not alt <= want["max_alt"]:
            problems.append(f"{label}: released at {release.get('alt_ft')} ft, want at most {want['max_alt']}")
        if "min_alt" in want and not alt >= want["min_alt"]:
            problems.append(f"{label}: released at {release.get('alt_ft')} ft, want at least {want['min_alt']}")
        lead = number(release.get("lead_ft"))
        if want.get("moving") is True and not lead > 0:
            problems.append(f"{label}: no lead on the moving target ({release.get('lead_ft')})")
        if want.get("moving") is False and not lead == 0:
            problems.append(f"{label}: a lead of {release.get('lead_ft')} ft on a standing target")
    if want.get("first_pass") and releases and releases[0].get("pass") != "1":
        problems.append(f"{label}: first release on pass {releases[0].get('pass')}, want pass 1")
    if "bursts" in want and len([r for r in releases if "burst" in r]) < want["bursts"]:
        problems.append(f"{label}: {len(releases)} gun bursts, want at least {want['bursts']}")
    if want.get("damaged"):
        # A gun run walks its rounds onto the target (ST-G): some hit, and it is hurt.
        hits = sum(int(i.get("hits", "0")) for i in run.of("IMPACT"))
        damage = sum(int(i.get("damage", "0")) for i in run.of("IMPACT"))
        if not hits > 0 or not damage > 0:
            problems.append(f"{label}: the bursts hit {hits} times for {damage} hit points")
        if not _target_hurt(run):
            problems.append(f"{label}: the target is unhurt ({run.summary.get('target_hp')})")
    return problems


def aim_problems(run: Run, label: str, skill: int) -> list[str]:
    """Each RELEASE's drawn aim offset against the skill's circle R: inside R when the draw says
    `inside=yes`, in the ring R to 2R when it says `no` (docs/spec/ai-strike.md)."""
    problems: list[str] = []
    r = CIRCLE_FT[skill]
    for release in run.of("RELEASE"):
        aim = number(release.get("aim_ft"))
        inside = release.get("inside")
        if inside == "yes" and not aim <= r + AIM_SLACK_FT:
            problems.append(f"{label}: aim {release.get('aim_ft')} ft is outside the {r:.0f} ft circle it was drawn in")
        elif inside == "no" and not r - AIM_SLACK_FT <= aim <= 2 * r + AIM_SLACK_FT:
            problems.append(f"{label}: aim {release.get('aim_ft')} ft is outside the ring {r:.0f} to {2 * r:.0f} ft")
        elif inside not in ("yes", "no"):
            problems.append(f"{label}: a RELEASE without its aim draw")
    return problems


def _target_hurt(run: Run) -> bool:
    now, _, start = run.summary.get("target_hp", "").partition("/")
    return now == "gone" or (now.lstrip("-").isdigit() and start.isdigit() and int(now) < int(start))


# A guided bomb lands on its spot: the aim is the target itself.
GUIDED_MISS_FT = 150.0
# Seconds a guided weapon may fly with the spot it follows not lasing (rounding of the ticks around
# the release and the impact).
BLIND_S_MAX = 1.0
# Seconds a laser bomb must have fallen for the hold to have mattered: an exit instead of the hold
# loses the spot long before this.
FALL_S_MIN = 20.0
# The longest a designator pod's laser can reach, feet (10 nm).
LASER_REACH_FT = 60760.0


def _phases(run: Run) -> list[tuple[float, str]]:
    return [(float(f["t"]), f["name"]) for k, f in run.lines if k == "PHASE"]


def _lasers(run: Run, plane: str) -> list[tuple[float, str, str]]:
    return [(float(f["t"]), f["state"], f.get("mask", "none")) for k, f in run.lines
            if k == "LASER" and f.get("plane") == plane]


def laser_self_run_problems(run: Run, label: str, *, cone: bool) -> list[str]:
    """One AI laser strike on its own designator: the hold from the release to the landing, the spot
    kept (a pod), the target destroyed, then the exit."""
    problems = consistency_problems(run, label)
    release, impact = run.first("RELEASE"), run.first("IMPACT")
    plane = (run.first("start") or {}).get("plane", "0")
    if release is None or impact is None:
        return problems + [f"{label}: no release or no impact"]
    if not release.get("weapon", "").startswith("GBU10"):
        problems.append(f"{label}: released {release.get('weapon')}, want a GBU-10")
    if release.get("guided") != "Guiding" or release.get("spot_owner") != plane:
        problems.append(f"{label}: the bomb was {release.get('guided')} on aircraft "
                        f"{release.get('spot_owner')}'s spot, want guiding on its own ({plane})")
    t_release, t_impact = float(release["t"]), float(impact["t"])
    phases = _phases(run)
    names = [n for _, n in phases]
    if "Lase" not in names:
        problems.append(f"{label}: never held the spot (phases {names})")
    else:
        t_lase = next(t for t, n in phases if n == "Lase")
        if abs(t_lase - t_release) > 1.0:
            problems.append(f"{label}: the hold began at {t_lase}, the release was at {t_release}")
        exits = [t for t, n in phases if n == "Exit" and t >= t_lase]
        if not exits:
            problems.append(f"{label}: never exited after the hold")
        elif not cone and exits[0] < t_impact - 1.0:
            # A cone cannot follow a target it is flying over (its hold ends inside 2,000 ft): the
            # bomb keeps following the spot's last point, as a masked laser does.
            problems.append(f"{label}: left the hold at {exits[0]}, {t_impact - exits[0]:.1f} s before the bomb landed")
    holds = [f for k, f in run.lines if k == "HOLD"]
    if not cone:
        if len(holds) < 2:
            problems.append(f"{label}: fewer than two hold readings")
        if not any(abs(number(h.get("bank_deg"))) > 10 for h in holds):
            problems.append(f"{label}: the hold was not a turn: {[h.get('bank_deg') for h in holds]}")
        far = [h for h in holds if not number(h.get("range_ft")) < LASER_REACH_FT]
        if far:
            problems.append(f"{label}: held out of the laser's reach: {far[0]}")
        lost = [(t, state, mask) for t, state, mask in _lasers(run, plane)
                if t_release <= t <= t_impact and state != "Lasing"]
        if lost:
            problems.append(f"{label}: the spot was lost in the fall: {lost[0]}")
        if not number(run.summary.get("blind_s")) <= BLIND_S_MAX:
            problems.append(f"{label}: the bomb flew {run.summary.get('blind_s')} s with no spot")
    if not number(run.summary.get("fall_s")) >= FALL_S_MIN:
        problems.append(f"{label}: the bomb fell only {run.summary.get('fall_s')} s")
    if not number(impact.get("miss_ft")) <= GUIDED_MISS_FT:
        problems.append(f"{label}: landed {impact.get('miss_ft')} ft from the target, want at most {GUIDED_MISS_FT:.0f}")
    if not _target_hurt(run):
        problems.append(f"{label}: the target is unhurt ({run.summary.get('target_hp')})")
    if not run.of("EGRESS"):
        problems.append(f"{label}: no EGRESS")
    if run.of("LOST"):
        problems.append(f"{label}: the striker was lost")
    return problems


def laser_self_problems(output: str) -> list[str]:
    """`ai-strike-laser-self`: an F-16C's Pave Spike (a hemisphere pod) and an Su-25's built-in
    designator (a cone), each on a GBU-10 of its own."""
    runs = parse_runs(output)
    if len(runs) != 2:
        return [f"{len(runs)} runs finished, want 2"]
    return (laser_self_run_problems(runs[0], "F-16C Pave Spike", cone=False)
            + laser_self_run_problems(runs[1], "Su-25 built-in designator", cone=True))


# F117-9 (2026-11-15): the AI F-117A flies the retail strike pass (decision 28: the level pass
# at 5,000 ft, no `strike_class` override; its class is Attack), lases with its own IRADS turret,
# releases a GBU-27 from its bay and goes home. The release altitude window around the 5,000 ft
# pass (the pass settles within a few hundred feet).
F117_PASS_FT = (4500.0, 5500.0)


def f117_strike_problems(output: str) -> list[str]:
    """`ai-strike-f117`: two runs. (1) An AI F-117 on a GBU-27 from its left bay station, against
    the Ukraine armored column: the level pass (no pop-up, no dive), lased from its own IRADS (the
    spot is its own), released from the bay, the tank destroyed, egress, not lost. (2) A Quick
    Mission with the factory as the ground target: the wingman F-117 takes the Strike role, and
    lases and releases on its own spot, then egresses."""
    runs = parse_runs(output)
    if len(runs) != 2:
        return [f"{len(runs)} runs finished, want 2"]
    problems: list[str] = []
    for index, (run, label) in enumerate(zip(runs, ("own pass", "quick wing"))):
        problems += consistency_problems(run, label)
        problems += bay_door_problems(run, label)
        if run.setup.get("aircraft") != "F117" or run.setup.get("load") != "PAVEWA3.JT":
            problems.append(f"{label}: flew {run.setup.get('aircraft')} with {run.setup.get('load')}, want an F117 with PAVEWA3.JT")
        plane = (run.first("start") or {}).get("plane", "0")
        named = [f.get("name") for k, f in run.lines if k == "PROFILE"]
        if "level" not in named or any(n in ("dive", "popup") for n in named):
            problems.append(f"{label}: profiles {named}, want the level pass only")
        release, impact = run.first("RELEASE"), run.first("IMPACT")
        if release is None or impact is None:
            problems.append(f"{label}: no release or no impact")
            continue
        if release.get("weapon") != "PAVEWA3.JT":
            problems.append(f"{label}: released {release.get('weapon')}, want a GBU-27 (PAVEWA3.JT)")
        if release.get("guided") != "Guiding" or release.get("spot_owner") != plane:
            problems.append(f"{label}: the bomb was {release.get('guided')} on aircraft "
                            f"{release.get('spot_owner')}'s spot, want guiding on its own IRADS spot ({plane})")
        altitude = number(release.get("alt_ft"))
        if not F117_PASS_FT[0] <= altitude <= F117_PASS_FT[1]:
            problems.append(f"{label}: released at {release.get('alt_ft')} ft, want the 5,000 ft level pass")
        if not run.of("EGRESS"):
            problems.append(f"{label}: no EGRESS")
        if run.of("LOST"):
            problems.append(f"{label}: the striker was lost")
        if index == 0:
            if not number(impact.get("miss_ft")) <= GUIDED_MISS_FT:
                problems.append(f"{label}: landed {impact.get('miss_ft')} ft from the target, want at most {GUIDED_MISS_FT:.0f}")
            if not _target_hurt(run):
                problems.append(f"{label}: the target is unhurt ({run.summary.get('target_hp')})")
        else:
            role = (run.first("ROLE") or {}).get("role")
            if role != "strike":
                problems.append(f"{label}: the wing was given role {role}, want strike")
    return problems


def laser_buddy_problems(output: str) -> list[str]:
    """`ai-strike-laser-buddy`: three runs. (1) An AI F-16C lases for a player's F/A-18D (the driver
    gives the order the wing order "Lase my target" gives), which drops a GBU-10 on its spot; the
    target page would name the F-16C by its callsign. (2) A player's F-16C lases by hand and an AI
    F-14 with only a GBU-10 and no designator chooses the bomb and drops it on that spot. (3) The
    same F-14 with nobody lasing does not choose the bomb."""
    head, sep, rest = output.partition("a2g-run: done")
    if not sep:
        return ["the player's run did not finish"]
    problems: list[str] = []
    label = "AI F-16C lases for a player's GBU-10"
    release, sight = A2G_RELEASE.search(head), A2G_SIGHT.search(head)
    impact, target = A2G_IMPACT.search(head), A2G_TARGET.search(head)
    ordered = re.search(r"^a2g-run: buddy-ai-ordered t=\S+ plane=(\d+) ok=(\w+)", head, re.M)
    lasing = re.search(r'^a2g-run: buddy-lasing t=\S+ range \d+ callsign "([^"]*)"', head, re.M)
    if ordered is None or ordered.group(2) != "true":
        problems.append(f"{label}: the AI was not ordered to lase ({ordered and ordered.group(0)})")
    if lasing is None:
        problems.append(f"{label}: the AI never lased")
    elif lasing.group(1) != "Friendly 2-1":
        problems.append(f"{label}: the target page would name the lasing pilot {lasing.group(1)!r}, want 'Friendly 2-1'")
    if release is None:
        problems.append(f"{label}: nothing released")
    elif (release.group(3), release.group(4)) != ("Guiding", "1"):
        problems.append(f"{label}: released {release.group(0)}, want guiding on aircraft 1's spot")
    if sight is None or (sight.group(4), sight.group(6), sight.group(7)) != ("yes", "yes", "Off"):
        problems.append(f"{label}: at release the sight said {sight and sight.group(0)}, want IN RNG on a buddy's spot with no laser of its own")
    if impact is None or float(impact.group(3)) > 40:
        problems.append(f"{label}: the bomb came down {impact and impact.group(3)} ft from the tank")
    if target is None or int(target.group(1)) != 0 or not A2G_KILL.search(head):
        problems.append(f"{label}: the tank was not destroyed")

    runs = parse_runs(rest)
    if len(runs) != 2:
        return problems + [f"{len(runs)} AI runs finished, want 2"]
    drop, none = runs
    label = "AI F-14 drops on a player's spot"
    problems += consistency_problems(drop, label)
    release, impact = drop.first("RELEASE"), drop.first("IMPACT")
    buddy = (drop.first("DESIGNATE") or {}).get("buddy")
    if buddy is None:
        problems.append(f"{label}: the player designated nothing")
    if release is None or impact is None:
        return problems + [f"{label}: no release or no impact"]
    if not release.get("weapon", "").startswith("GBU10"):
        problems.append(f"{label}: released {release.get('weapon')}, want a GBU-10")
    if release.get("guided") != "Guiding" or release.get("spot_owner") != buddy:
        problems.append(f"{label}: the bomb was {release.get('guided')} on aircraft {release.get('spot_owner')}'s spot, want the player's ({buddy})")
    t_release = float(release["t"])
    lased = [t for t, state, _ in _lasers(drop, buddy or "") if state == "Lasing"]
    if not lased or lased[0] > t_release:
        problems.append(f"{label}: the player's spot was not up before the release")
    if any(state == "Lasing" for _, state, _ in _lasers(drop, "0")):
        problems.append(f"{label}: the F-14 has no designator, yet its laser lased")
    if "Lase" in [n for _, n in _phases(drop)]:
        problems.append(f"{label}: a carrier with no designator held a spot")
    if not number(impact.get("miss_ft")) <= GUIDED_MISS_FT:
        problems.append(f"{label}: landed {impact.get('miss_ft')} ft from the target")
    if not _target_hurt(drop):
        problems.append(f"{label}: the target is unhurt")
    if not number(drop.summary.get("blind_s")) <= BLIND_S_MAX:
        problems.append(f"{label}: the bomb flew {drop.summary.get('blind_s')} s with no spot")

    label = "AI F-14 with nobody lasing"
    problems += consistency_problems(none, label)
    # No laze support (ST-G, John 2026-10-12): it says so and drops the laser bomb by hand as an
    # unguided bomb, which waits for a spot it never gets.
    problems += no_laze_manual_problems(none, label)
    return problems


def no_laze_manual_problems(run: Run, label: str) -> list[str]:
    """A laser bomb carrier with no designator and no spot: it announces "No laze support, dropping
    manual" (once, in the NOLAZE line the radio call and the replay event mirror) and drops the bomb
    on the target as an unguided bomb: CCIP/LVL on the ballistic solution, the unguided skill
    circle and scatter, the fall waiting for a spot that never comes."""
    problems: list[str] = []
    calls = run.of("NOLAZE")
    if len(calls) != 1:
        return [f"{label}: {len(calls)} NOLAZE lines, want one"]
    call = calls[0]
    if (call.get("decision"), call.get("reason")) != ("manual", "no_laze_manual"):
        problems.append(f"{label}: decided {call.get('decision')} / {call.get('reason')}, want manual")
    if call.get("words") != "No laze support, dropping manual":
        problems.append(f"{label}: said {call.get('words')!r}")
    if not str(call.get("weapon", "")).startswith("GBU"):
        problems.append(f"{label}: the store is {call.get('weapon')}, want a GBU")
    releases, impacts = run.of("RELEASE"), run.of("IMPACT")
    if not releases or not impacts:
        return problems + [f"{label}: no manual drop ({len(releases)} releases, {len(impacts)} impacts)"]
    release = releases[0]
    if release.get("guided") != "Waiting" or release.get("spot_owner") != "none":
        problems.append(f"{label}: released {release.get('guided')} on {release.get('spot_owner')}, want waiting with no spot")
    if "aim_ft" not in release or "lead_ft" not in release:
        problems.append(f"{label}: the release carries no skill aim ({release})")
    named = (run.of("PROFILE") or [{}])[-1].get("name")
    if named in (None, "none", "laydown"):
        problems.append(f"{label}: flew PROFILE {named}, want a bomb pass")
    miss = number(impacts[0].get("miss_ft"))
    limit = MISS_FT_MAX[run.skill] + 150.0
    if not miss <= limit:
        problems.append(f"{label}: the bomb landed {miss} ft from the target, want at most {limit:.0f}")
    if "Lase" in [n for _, n in _phases(run)]:
        problems.append(f"{label}: a carrier with no designator held a spot")
    return problems


def no_laze_rtb_problems(run: Run, label: str) -> list[str]:
    """A laser store that cannot fall unguided and no spot: "No laze support, RTB", no release."""
    problems: list[str] = []
    calls = run.of("NOLAZE")
    if len(calls) != 1:
        return [f"{label}: {len(calls)} NOLAZE lines, want one"]
    call = calls[0]
    if (call.get("decision"), call.get("reason")) != ("rtb", "no_laze_rtb"):
        problems.append(f"{label}: decided {call.get('decision')} / {call.get('reason')}, want rtb")
    if call.get("words") != "No laze support, RTB":
        problems.append(f"{label}: said {call.get('words')!r}")
    if run.of("RELEASE"):
        problems.append(f"{label}: released after deciding to go home")
    names = [n for _, n in _phases(run)]
    if "Home" not in names:
        problems.append(f"{label}: never went home ({names})")
    if "Attack" in names:
        problems.append(f"{label}: flew a pass with a laser missile and no spot ({names})")
    return problems


def no_laze_problems(output: str) -> list[str]:
    """`ai-strike-no-laze`: an AI F-14 with a GBU-10 and nobody lasing drops it by hand and kills the
    tank at three skills; an AI F-14 with an AS-14 laser missile says so and goes home."""
    runs = parse_runs(output)
    if len(runs) != 4:
        return [f"{len(runs)} runs finished, want 4"]
    problems: list[str] = []
    for run, skill in zip(runs[:3], (0, 1, 2)):
        label = f"F-14 GBU-10 skill {skill}"
        problems += consistency_problems(run, label)
        problems += no_laze_manual_problems(run, label)
        if run.skill != skill:
            problems.append(f"{label}: ran at skill {run.skill}")
    label = "F-14 AS-14"
    problems += consistency_problems(runs[3], label)
    problems += no_laze_rtb_problems(runs[3], label)
    return problems


# The B-2's bay grids (B2-5, B2-9: `combat::bays::GRIDS`, `hardpoints::grid_point`): the left bay's
# centre x -5.333 ft, the right's +4.667; a 4 abreast row outermost first alternating sides, the Mk 82s
# 4 abreast, 2 long (forward 10.44 then 2.89 ft), bottom tier first (up -2.95 ft), the Paveway III
# 4 abreast, 1 long (forward 6.67 ft, up -1.79 ft). The openings run -3.0 to +16.33 ft forward.
B2_COLUMNS = (-1.95, 1.95, -0.65, 0.65)
B2_BAY_X = {"left": -5.333, "right": 4.667}
B2_OPENING_FORWARD = (-3.0, 16.33)
ORIGIN_LINE = re.compile(r"^ai-strike: ORIGIN t=(\S+) n=(\d+) station=(\d+) right=(\S+) up=(\S+) forward=(\S+)$", re.M)


# BMB-AI (2026-11-16): an AI release from a bay waits for the doors, as a human's does. The doors
# read open from 0.95 and shut again at 0.05; a bay release holds them open a second and they
# take a second to close, so they read shut about 1.9 s after the last bomb (a little earlier or
# later by the tick the check samples).
BAY_READY = 0.95
BAY_SHUT_AFTER_S = (1.5, 6.0)


def bay_door_problems(run: Run, label: str) -> list[str]:
    """Every RELEASE line of a bay aircraft says `bay=` at least [`BAY_READY`], the doors opened
    (a BAY open line) before the first release, and read shut again 1.5 to 6 s after the last."""
    problems: list[str] = []
    releases = run.of("RELEASE")
    if not releases:
        return problems
    for r in releases:
        if not number(r.get("bay")) >= BAY_READY:
            problems.append(f"{label}: released with the bay doors at {r.get('bay')}, want {BAY_READY} or more")
    opens = [float(f["t"]) for f in run.of("BAY") if f.get("state") == "open"]
    shuts = [float(f["t"]) for f in run.of("BAY") if f.get("state") == "shut"]
    first, last = run.times("RELEASE")[0], run.times("RELEASE")[-1]
    if not opens:
        problems.append(f"{label}: the bay doors never opened")
    elif opens[0] > first:
        problems.append(f"{label}: the doors opened at {opens[0]:.2f} s, after the first release at {first:.2f} s")
    after = [t for t in shuts if t >= last]
    if not after:
        problems.append(f"{label}: the bay doors never closed after the last release")
    elif not BAY_SHUT_AFTER_S[0] <= after[0] - last <= BAY_SHUT_AFTER_S[1]:
        problems.append(f"{label}: the doors shut {after[0] - last:.1f} s after the last release, want {BAY_SHUT_AFTER_S[0]} to {BAY_SHUT_AFTER_S[1]} s")
    return problems


def b2_mk82_cells(bay: str, count: int) -> list[tuple[float, float, float]]:
    """The first `count` Mk 82 places of a B-2 bay: (right, up, forward) feet."""
    x = B2_BAY_X[bay]
    cells = []
    for tier in range(4):
        for row in (10.44, 2.89):
            for column in B2_COLUMNS:
                cells.append((x + column, -2.95 + 1.3 * tier, row))
    return cells[:count]


def b2_stick_problems(output: str) -> list[str]:
    """`ai-strike-b2-stick`: an AI B-2 at 20,000 ft drops a stick of eight Mk 82 from its left bay grid
    (B2-9): one every 0.25 s from the grid's own first eight places, egress after the last."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems = consistency_problems(run, "B-2 stick")
    problems += bay_door_problems(run, "B-2 stick")
    releases = run.of("RELEASE")
    if len(releases) != 8:
        problems.append(f"{len(releases)} releases, want a stick of 8")
    times = run.times("RELEASE")
    if any(abs((b - a) - 0.25) > 0.02 for a, b in zip(times, times[1:])):
        problems.append(f"the stick is not 0.25 s apart: {times}")
    origins = [(float(r["right"]), float(r["up"]), float(r["forward"]))
               for r in (dict(zip(("t", "n", "station", "right", "up", "forward"), m)) for m in ORIGIN_LINE.findall(output))]
    if len(origins) != len(releases):
        problems.append(f"{len(origins)} origin lines for {len(releases)} releases")
    for n, (origin, want) in enumerate(zip(origins, b2_mk82_cells("left", 8))):
        if abs(origin[0] - want[0]) > 0.1 or abs(origin[1] - want[1]) > 0.1 or abs(origin[2] - want[2]) > 1.0:
            problems.append(f"bomb {n + 1} left from {origin}, the grid's place is {want}")
        lo, hi = B2_OPENING_FORWARD
        if not lo < origin[2] < hi or not -9.333 < origin[0] < -1.333:
            problems.append(f"bomb {n + 1} left from {origin}, outside the left opening")
    if len(set(origins)) != len(origins):
        problems.append("two bombs left from one place")
    if any(number(r.get("alt_ft")) < 15000 for r in releases):
        problems.append("released below the 15,000 ft this run's threat floor")
    if not run.of("IMPACT"):
        problems.append("no bomb landed")
    if not run.of("EGRESS"):
        problems.append("no EGRESS after the stick")
    if run.of("LOST"):
        problems.append("the B-2 was lost")
    if run.setup.get("aircraft") != "B2":
        problems.append(f"flew {run.setup.get('aircraft')}, want B2")
    return problems


# B1B-6 (2026-11-16): the B-1B's three bays, one centre line each (B1B-5): 4 abreast, 1 long, the bottom
# tier 0.62 ft under the reference and 1.3 ft a tier; the forward bay's mount is 35.30 ft ahead, the
# intermediate's 19.97 and the aft bay's -13.03 ft. The opening of each is 8 ft wide.
B1B_BAYS = {0: (35.30, 29.33, 42.67), 1: (19.97, 13.33, 28.00), 2: (-13.03, -19.83, -4.83)}


def b1b_origins(output: str) -> list[tuple[float, float, float]]:
    return [(float(m[3]), float(m[4]), float(m[5])) for m in ORIGIN_LINE.findall(output)]


def b1b_bay_stick_problems(run: Run, output: str, label: str, bay: int = 0) -> list[str]:
    """A B-1B bay stick: eight Mk 82 from the first eight places of bay row `bay`'s grid (4 abreast, outermost
    first, bottom tier then the next), 0.25 s apart, the doors open before the first and shut after the last,
    impacts, egress, not lost, the Heavy class's level profile (B1B-9)."""
    problems = consistency_problems(run, label)
    problems += bay_door_problems(run, label)
    releases = run.of("RELEASE")
    if len(releases) != 8:
        problems.append(f"{label}: {len(releases)} releases, want a stick of 8")
    times = run.times("RELEASE")
    if any(abs((b - a) - 0.25) > 0.02 for a, b in zip(times, times[1:])):
        problems.append(f"{label}: the stick is not 0.25 s apart: {times}")
    origins = b1b_origins(output)
    if len(origins) != len(releases):
        problems.append(f"{label}: {len(origins)} origin lines for {len(releases)} releases")
    forward, lo, hi = B1B_BAYS[bay]
    for n, origin in enumerate(origins[:8]):
        want = (B2_COLUMNS[n % 4], -0.62 + 1.3 * (n // 4), forward)
        if abs(origin[0] - want[0]) > 0.1 or abs(origin[1] - want[1]) > 0.1 or abs(origin[2] - want[2]) > 1.0:
            problems.append(f"{label}: bomb {n + 1} left from {origin}, the grid's place is {want}")
        if not lo < origin[2] < hi or not -4.0 < origin[0] < 4.0:
            problems.append(f"{label}: bomb {n + 1} left from {origin}, outside bay {bay}'s opening")
    if len(set(origins)) != len(origins):
        problems.append(f"{label}: two bombs left from one place")
    if any(r.get("station") != str(bay) for r in releases):
        problems.append(f"{label}: released from stations {sorted({r.get('station') for r in releases})}, want bay row {bay}")
    if not run.of("IMPACT"):
        problems.append(f"{label}: no bomb landed")
    if not run.of("EGRESS"):
        problems.append(f"{label}: no EGRESS after the stick")
    if run.of("LOST"):
        problems.append(f"{label}: the B-1B was lost")
    if run.setup.get("aircraft") != "B1b":
        problems.append(f"{label}: flew {run.setup.get('aircraft')}, want B1b")
    # The strike class is the rule's (maximum takeoff 477,000 lb: Heavy), and a Heavy flies the level run.
    chosen = {p.get("name") for p in run.of("PROFILE") if p.get("name") not in (None, "none")}
    if chosen and chosen != {"level"}:
        problems.append(f"{label}: flew the {sorted(chosen)} profile, the Heavy class's is level")
    return problems


def b1b_stick_problems(output: str) -> list[str]:
    """`ai-strike-b1b-stick`: an AI B-1B at 20,000 ft drops a stick of eight Mk 82 from its forward bay's
    grid, one every 0.25 s from the grid's own first eight places (B1B-6): the cells a human's press
    leaves from (`a2g-release-origin-b1b`)."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    return b1b_bay_stick_problems(runs[0], output, "B-1B stick", 0)


def b1b_bay_row_problems(bay: int, label: str) -> Callable[[str], list[str]]:
    """`ai-strike-b1b-mid` and `-aft` (B1B-9): the same stick from the intermediate (row 1) or aft (row 2) bay."""
    def check(output: str) -> list[str]:
        runs = parse_runs(output)
        if len(runs) != 1:
            return [f"expected one strike run, got {len(runs)}"]
        return b1b_bay_stick_problems(runs[0], output, label, bay)
    return check


def b1b_quick_wing_problems(output: str) -> list[str]:
    """`ai-strike-b1b-quick-wing`: a Quick Mission with the Ukraine factory as the ground target: the B-1B
    wing takes the Strike role (the Heavy class's default) and flies the same stick from its forward bay
    at the 5,000 ft heavy floor."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    problems = b1b_bay_stick_problems(runs[0], output, "B-1B quick wing", 0)
    role = (runs[0].first("ROLE") or {}).get("role")
    if role != "strike":
        problems.append(f"B-1B quick wing: the wing was given role {role}, want strike")
    return problems


def b1b_pack_problems(output: str) -> list[str]:
    """`ai-strike-b1b-pack`: the default load's seven-packs leave the forward bay a pack at a time, the
    first bomb of each pack from the grid's own place (columns -1.95, +1.95, -0.65, +0.65 ft)."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems = consistency_problems(run, "B-1B pack")
    problems += bay_door_problems(run, "B-1B pack")
    origins = b1b_origins(output)
    if len(origins) % 7 or len(origins) < 28:
        problems.append(f"{len(origins)} bombs, want whole packs of seven, four packs")
    forward = B1B_BAYS[0][0]
    for pack in range(len(origins) // 7):
        first = origins[pack * 7]
        want = (B2_COLUMNS[pack % 4], -0.62, forward)
        if abs(first[0] - want[0]) > 0.1 or abs(first[1] - want[1]) > 0.1 or abs(first[2] - want[2]) > 1.0:
            problems.append(f"pack {pack + 1} left from {first}, the row's place is {want}")
    if not run.of("IMPACT"):
        problems.append("no bomb landed")
    if run.of("LOST"):
        problems.append("the B-1B was lost")
    return problems


def tu160_stick_problems(output: str) -> list[str]:
    """`ai-strike-tu160-stick` (T160-6): an AI Tu-160 at 20,000 ft drops the six Mk 82 of its forward bay from
    the grid's own places (four abreast, outermost first, the forward row then the back one), the same cells
    `a2g-release-origin-tu160` reads off a human's release; doors open for it, the bombs fall and it leaves."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems = consistency_problems(run, "Tu-160 stick")
    problems += bay_door_problems(run, "Tu-160 stick")
    releases = run.of("RELEASE")
    if len(releases) != 6:
        problems.append(f"{len(releases)} releases, want the bay's six")
    origins = [(float(r), float(u), float(f), st) for _, _, st, r, u, f in ORIGIN_LINE.findall(output)]
    if len(origins) != len(releases):
        problems.append(f"{len(origins)} origin lines for {len(releases)} releases")
    columns = (-1.95, 1.95, -0.65, 0.65)
    rows = (45.73, 38.18)
    for n, (right, up, forward, station) in enumerate(origins):
        want = (columns[n % 4], -1.95, rows[(n // 4) % 2])
        if abs(right - want[0]) > 0.1 or abs(up - want[1]) > 0.1 or abs(forward - want[2]) > 0.5:
            problems.append(f"bomb {n + 1} left from {right} {up} {forward}, the grid's place is {want}")
        if station != "0":
            problems.append(f"bomb {n + 1} left station {station}, want the forward bay's row 0")
    if len(set(origins)) != len(origins):
        problems.append("two bombs left from one place")
    if not run.of("IMPACT"):
        problems.append("no bomb landed")
    if not run.of("EGRESS"):
        problems.append("no EGRESS after the stick")
    if run.of("LOST"):
        problems.append("the Tu-160 was lost")
    if run.setup.get("aircraft") != "Tu160":
        problems.append(f"flew {run.setup.get('aircraft')}, want Tu160")
    return problems


# The Tu-160's aft bay row (station 1, T160-9): Mk 82 four abreast, 0.72 ft up (the flat belly; the forward row
# stands on the keel skin at -1.95), the back row 5.60 ft and the next 13.15 ft aft of the mount.
TU160_AFT_COLUMNS = (-1.95, 1.95, -0.65, 0.65)
TU160_AFT_ROWS = (-5.60, -13.15)


def tu160_aft_problems(output: str) -> list[str]:
    """`ai-strike-tu160-aft` (T160-9): the six Mk 82 of the aft bay row (station 1) leave from the grid's own
    places, four abreast then two, doors open for the release, and the pass leaves."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "Tu-160 aft bay"
    problems = consistency_problems(run, label)
    problems += bay_door_problems(run, label)
    releases = run.of("RELEASE")
    if len(releases) != 6:
        problems.append(f"{label}: {len(releases)} releases, want the row's six")
    origins = [(float(r), float(u), float(f), st) for _, _, st, r, u, f in ORIGIN_LINE.findall(output)]
    if len(origins) != len(releases):
        problems.append(f"{label}: {len(origins)} origin lines for {len(releases)} releases")
    for n, (right, up, forward, station) in enumerate(origins):
        want = (TU160_AFT_COLUMNS[n % 4], 0.72, TU160_AFT_ROWS[(n // 4) % 2])
        if abs(right - want[0]) > 0.1 or abs(up - want[1]) > 0.1 or abs(forward - want[2]) > 0.5:
            problems.append(f"{label}: bomb {n + 1} left from {right} {up} {forward}, the grid's place is {want}")
        if station != "1":
            problems.append(f"{label}: bomb {n + 1} left station {station}, want the aft bay's row 1")
    if not run.of("IMPACT"):
        problems.append(f"{label}: no bomb landed")
    if not run.of("EGRESS"):
        problems.append(f"{label}: no EGRESS after the stick")
    if run.of("LOST"):
        problems.append(f"{label}: the Tu-160 was lost")
    return problems


def tu160_quick_wing_problems(output: str) -> list[str]:
    """`ai-strike-tu160-quick-wing` (T160-9): a Quick Mission with the Ukraine factory as the ground target: the
    Tu-160 wing takes the Strike role (the mission's bomber-class default) and flies the forward bay's stick."""
    problems = tu160_stick_problems(output)
    runs = parse_runs(output)
    role = (runs[0].first("ROLE") or {}).get("role") if len(runs) == 1 else None
    if role != "strike":
        problems.append(f"Tu-160 quick wing: the wing was given role {role}, want strike")
    return problems


def tu160_as16_problems(output: str, target: str, label: str, kill: bool, rounds: int = 1) -> list[str]:
    """An AI Tu-160's AS-16 (T160-9): it leaves the forward bay row's first place (three abreast, -1.59 ft), the
    doors open for it, it hits its target (a ship: the missile's own radar; or a tank), and the pass leaves.
    Before T160-9 the AI never fired it: a high flier's seeker could not lock inside its fire range."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems = consistency_problems(run, label)
    problems += bay_door_problems(run, label)
    releases = run.of("RELEASE")
    if len(releases) != rounds or any(r.get("weapon") != "AS16.JT" or r.get("station") != "0" for r in releases):
        problems.append(f"{label}: releases {[(r.get('weapon'), r.get('station')) for r in releases]}, want {rounds} AS16.JT from station 0")
    origins = [(float(r), float(u), float(f)) for _, _, _, r, u, f in ORIGIN_LINE.findall(output)]
    if origins and (abs(origins[0][0] + 1.59) > 0.1 or abs(origins[0][2] - 38.61) > 0.5):
        problems.append(f"{label}: the AS-16 left from {origins[0]}, the grid's first place is (-1.59, -1.09, 38.61)")
    if releases and not number(releases[0].get("range_ft")) >= 20_000:
        problems.append(f"{label}: released at {releases[0].get('range_ft')} ft, want a stand-off shot")
    if len(run.of("IMPACT")) != rounds:
        problems.append(f"{label}: {len(run.of('IMPACT'))} impacts, want {rounds}")
    now, _, start = run.summary.get("target_hp", "").partition("/")
    if not now or not start or int(now) >= int(start):
        problems.append(f"{label}: the target is unhurt ({run.summary.get('target_hp')})")
    if kill and not any(k.get("victim") == target for k in run.of("KILL")):
        problems.append(f"{label}: the target ({target}) was not destroyed")
    if run.setup.get("target") != target:
        problems.append(f"{label}: aimed at {run.setup.get('target')}, want {target}")
    if run.setup.get("aircraft") != "Tu160":
        problems.append(f"{label}: flew {run.setup.get('aircraft')}, want Tu160")
    return problems


def tu160_antiship_problems(output: str) -> list[str]:
    """`ai-strike-tu160-antiship`: an AI Tu-160 with its AS-16 loaded fires one at the Krivak of the Ukraine
    surface fleet from the forward bay (T160-9; the AS-16 is an active radar surface missile, so it wants a
    ship). The run stops at 115 s: the missile hits at 109 s (the ship left with 150 of 500) and the fleet
    shoots the Tu-160 down at about 119 s.

    Update FOLLOW-THROUGH (0.2.3, John 2026-12-27): two AS-16 leave 0.25 s apart (what the Krivak needs), both hit
    at 109 s and the Krivak is destroyed."""
    return tu160_as16_problems(output, KRIVAK_ID, "Tu-160 AS-16 at the Krivak", kill=True, rounds=KRIVAK_AS16_ROUNDS)


def tu160_as16_tank_problems(output: str) -> list[str]:
    """`ai-strike-tu160-as16-tank`: the same AS-16 against the T-90 of the column kills it."""
    return tu160_as16_problems(output, "0x50000001", "Tu-160 AS-16 at the T-90", kill=True)


# The Tu-26's bay (T26-6, 2026-11-16; T26-5's grid): the Mk 82s hang four abreast at 1.3 ft (outermost left,
# right, then the inner pair), the first row 27.18 ft forward, the second 19.63 ft, 3.29 ft under the
# reference point; the release-origin scenario `a2g-release-origin-tu26` shows the human's trigger leaves from
# the same cells.
TU26_MK82_CELLS = [(x, -3.29, f) for f in (27.18, 19.63) for x in (-1.95, 1.95, -0.65, 0.65)]
TU26_OPENING_FORWARD = (12.5, 35.5)


def tu26_stick_problems(output: str) -> list[str]:
    """`ai-strike-tu26-stick`: an AI Tu-26 (a Heavy) at 20,000 ft drops a stick of eight Mk 82 from its belly bay
    grid (T26-6): one every 0.25 s from the grid's own eight places, the doors opened for the release and shut
    after, egress after the last; each place is the one the human's trigger uses."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems = consistency_problems(run, "Tu-26 stick")
    problems += bay_door_problems(run, "Tu-26 stick")
    releases = run.of("RELEASE")
    if len(releases) != 8:
        problems.append(f"{len(releases)} releases, want a stick of 8")
    times = run.times("RELEASE")
    if any(abs((b - a) - 0.25) > 0.02 for a, b in zip(times, times[1:])):
        problems.append(f"the stick is not 0.25 s apart: {times}")
    origins = [(float(r), float(u), float(f)) for _, _, _, r, u, f in ORIGIN_LINE.findall(output)]
    if len(origins) != len(releases):
        problems.append(f"{len(origins)} origin lines for {len(releases)} releases")
    for n, (origin, want) in enumerate(zip(origins, TU26_MK82_CELLS)):
        if abs(origin[0] - want[0]) > 0.1 or abs(origin[1] - want[1]) > 0.1 or abs(origin[2] - want[2]) > 1.0:
            problems.append(f"bomb {n + 1} left from {origin}, the grid's place is {want}")
        lo, hi = TU26_OPENING_FORWARD
        if not lo < origin[2] < hi or not abs(origin[0]) < 2.95:
            problems.append(f"bomb {n + 1} left from {origin}, outside the opening")
    if len(set(origins)) != len(origins):
        problems.append("two bombs left from one place")
    if not run.of("IMPACT"):
        problems.append("no bomb landed")
    if not run.of("EGRESS"):
        problems.append("no EGRESS after the stick")
    if run.of("LOST"):
        problems.append("the Tu-26 was lost")
    if run.setup.get("aircraft") != "Tu26":
        problems.append(f"flew {run.setup.get('aircraft')}, want Tu26")
    return problems


# The Tu-26's glove pylons (T26-9; T26-5's rows 7 and 8, stations 2 and 3 of the run): a store hangs 10.6 to
# 12.0 ft out of the centre line, 4.33 ft forward of the reference point, 4.1 to 4.7 ft under it (the Mk 82s
# in a 3 abreast beam, the Harpoon at the outermost place of the same row); the left and the right glove
# alternate, the left first. The belly doors do not move for a pylon release.
TU26_GLOVE_OUT_FT = (10.5, 12.1)
TU26_GLOVE_FORWARD = 4.33
TU26_GLOVE_UP_FT = (-4.8, -4.0)


def tu26_glove_problems(run: Run, output: str, label: str, count: int, weapon: str | None = None) -> list[str]:
    """The release cells of `count` stores from a glove row: forward 4.33 ft, 10.5 to 12.1 ft out, the sides
    alternating from the left, the belly doors untouched."""
    problems: list[str] = []
    releases = run.of("RELEASE")
    if len(releases) != count:
        problems.append(f"{label}: {len(releases)} releases, want {count}")
    if weapon and any(r.get("weapon") != weapon for r in releases):
        problems.append(f"{label}: released {sorted({r.get('weapon') for r in releases})}, want {weapon}")
    origins = [(float(r), float(u), float(f)) for _, _, _, r, u, f in ORIGIN_LINE.findall(output)]
    if len(origins) != len(releases):
        problems.append(f"{label}: {len(origins)} origin lines for {len(releases)} releases")
    for n, (right, up, forward) in enumerate(origins):
        side = -1.0 if n % 2 == 0 else 1.0
        if right * side <= 0 or not TU26_GLOVE_OUT_FT[0] <= abs(right) <= TU26_GLOVE_OUT_FT[1]:
            problems.append(f"{label}: store {n + 1} left {right} ft out, want {'left' if side < 0 else 'right'}, "
                            f"{TU26_GLOVE_OUT_FT[0]} to {TU26_GLOVE_OUT_FT[1]} ft")
        if abs(forward - TU26_GLOVE_FORWARD) > 0.5 or not TU26_GLOVE_UP_FT[0] <= up <= TU26_GLOVE_UP_FT[1]:
            problems.append(f"{label}: store {n + 1} left from up {up}, forward {forward}, the glove's place is forward "
                            f"{TU26_GLOVE_FORWARD}, up {TU26_GLOVE_UP_FT}")
    if any(r.get("station") != "2" for r in releases):
        problems.append(f"{label}: released from stations {sorted({r.get('station') for r in releases})}, want the glove row (2)")
    if any(number(r.get("bay")) > 0.05 for r in releases) or run.of("BAY"):
        problems.append(f"{label}: the bay doors moved for a glove release")
    if run.of("LOST"):
        problems.append(f"{label}: the Tu-26 was lost")
    if run.setup.get("aircraft") != "Tu26":
        problems.append(f"{label}: flew {run.setup.get('aircraft')}, want Tu26")
    return problems


def tu26_pylon_problems(output: str) -> list[str]:
    """`ai-strike-tu26-pylon`: six Mk 82 on the inner glove row (station 2) leave one every 0.25 s from the two
    gloves, left and right alternating, with the belly doors untouched, then impact and egress."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "Tu-26 pylon"
    problems = consistency_problems(run, label) + tu26_glove_problems(run, output, label, 6, "MK82.JT")
    times = run.times("RELEASE")
    if any(abs((b - a) - 0.25) > 0.02 for a, b in zip(times, times[1:])):
        problems.append(f"{label}: the stick is not 0.25 s apart: {times}")
    if not run.of("IMPACT"):
        problems.append(f"{label}: no bomb landed")
    if not run.of("EGRESS"):
        problems.append(f"{label}: no EGRESS")
    return problems


def tu26_quick_wing_problems(output: str) -> list[str]:
    """`ai-strike-tu26-quick-wing`: a Quick Mission with the Ukraine factory as the ground target: the Tu-26
    wing takes the Strike role (the mission's bomber-class default) and flies the same stick from its belly bay
    as the plain run does, doors and all."""
    problems = tu26_stick_problems(output)
    runs = parse_runs(output)
    if len(runs) == 1:
        role = (runs[0].first("ROLE") or {}).get("role")
        if role != "strike":
            problems.append(f"Tu-26 quick wing: the wing was given role {role}, want strike")
    return problems


def tu26_antiship_problems(output: str) -> list[str]:
    """`ai-strike-tu26-antiship`: an AI Tu-26 with two AGM-84E on its inner glove row sinks the Krivak of the
    Ukraine surface fleet from 15 nm: one Harpoon leaves each glove, the doors stay shut, both hit and the ship
    is destroyed. (The Tu-26's own AS-16 is not flown by the AI at a ship or a ground vehicle: the radar missile
    path of T160-9, docs/formats/aircraft-variety.md, T26-9.)"""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "Tu-26 Harpoon"
    problems = consistency_problems(run, label) + tu26_glove_problems(run, output, label, 2, "AGM84E.JT")
    if len(run.of("IMPACT")) != 2:
        problems.append(f"{label}: {len(run.of('IMPACT'))} impacts, want 2")
    if not any(k.get("victim") == KRIVAK_ID for k in run.of("KILL")):
        problems.append(f"{label}: the Krivak ({KRIVAK_ID}) was not destroyed")
    if run.setup.get("target") != KRIVAK_ID:
        problems.append(f"{label}: aimed at {run.setup.get('target')}, want the Krivak")
    return problems


# The Su-34's first cells (SU34-6, 2026-11-16): where a human's first press leaves each row's store
# (`a2g-release-origin-su34`), (right, up, forward) feet at the SU34-5 station positions. The AI's
# release takes the same cells (`tore_world::ai_wings::release`).
SU34_CELLS = {
    "AS14.JT": (1, (-4.50, -2.05, 8.90)),
    "AT12.JT": (2, (-18.00, -1.78, -3.40)),
    "LAU61.JT": (2, (-18.00, -2.02, -3.40)),
}


def su34_origin_problems(output: str) -> list[str]:
    """`ai-strike-su34-origin`: an AI Su-34 on the Ukraine column with an AS-14 (fuselage row), an
    AT-12 and a LAU-61 pod (wing row): each release leaves from the cell a human's first press
    leaves from, the missiles guide onto their own laser spot, the rocket lands, and it egresses."""
    runs = parse_runs(output)
    if len(runs) != len(SU34_CELLS):
        return [f"{len(runs)} runs finished, want {len(SU34_CELLS)}"]
    problems: list[str] = []
    for run, (weapon, (station, want)) in zip(runs, SU34_CELLS.items()):
        label = f"Su-34 {weapon}"
        problems += consistency_problems(run, label)
        if run.setup.get("aircraft") != "Su34" or run.setup.get("load") != weapon:
            problems.append(f"{label}: flew {run.setup.get('aircraft')} with {run.setup.get('load')}")
        release, impact = run.first("RELEASE"), run.first("IMPACT")
        if release is None or impact is None:
            problems.append(f"{label}: no release or no impact")
            continue
        if release.get("weapon") != weapon or release.get("station") != str(station):
            problems.append(f"{label}: released {release.get('weapon')} from station {release.get('station')}")
        origin = run.first("ORIGIN")
        if origin is None:
            problems.append(f"{label}: no ORIGIN line")
            continue
        right, up, forward = origin.get("right"), origin.get("up"), origin.get("forward")
        for name, got, expect, tol in zip(("right", "up", "forward"), (right, up, forward), want, (0.05, 0.05, 0.5)):
            if abs(float(got) - expect) > tol:
                problems.append(f"{label}: left {name} {got}, a human's first press leaves from {expect}")
        if weapon != "LAU61.JT":
            if release.get("guided") != "Guiding" or release.get("spot_owner") != (run.first("start") or {}).get("plane", "0"):
                problems.append(f"{label}: {release.get('guided')} on aircraft {release.get('spot_owner')}'s spot, want guiding on its own")
            if not number(impact.get("miss_ft")) <= GUIDED_MISS_FT:
                problems.append(f"{label}: landed {impact.get('miss_ft')} ft from the target")
        if weapon == "AS14.JT" and not run.of("KILL"):
            problems.append(f"{label}: no KILL")
        if not run.of("EGRESS"):
            problems.append(f"{label}: no EGRESS")
        if run.of("LOST"):
            problems.append(f"{label}: the Su-34 was lost")
    return problems


# SU34-9 (2026-11-16): the cells an AI Su-34's Mk 82 leaves from, one a station row: the cells a human's first
# press of the same store leaves from (`a2g-release-origin` run by hand on the SU34-5 station positions: row 6
# the fuselage pair under the intake duct, row 7 the outer wing pylon). (right, up, forward) in feet.
SU34_MK82_CELLS = {1: (-4.50, -3.46, 6.15), 2: (-18.00, -1.78, -3.40)}
# The cell an AGM-84E leaves the outer wing pylon from (a missile hangs 0.11 ft lower than the bomb).
SU34_HARPOON_CELL = (-18.00, -1.89, -3.40)


def su34_bombs_problems(output: str) -> list[str]:
    """`ai-strike-su34-bombs`: an AI Su-34 (strike class Fighter: the fighter passes, one bomb a pass) drops a Mk 82
    from each of its two bomb rows, the fuselage row (station 1, under the intake ducts) and the wing row
    (station 2, the outer pylon): a level pass at 5,000 ft, the bomb leaving the cell a human's first press
    leaves from, the bay doors untouched (no bay), a landing inside the skill's circle and gate, an egress."""
    runs = parse_runs(output)
    wanted = [
        dict(label=f"Su-34 Mk 82 row {station}", profile="level", skill=1, miss=MISS_FT_MAX[1],
             min_alt=4500.0, max_alt=5500.0)
        for station in SU34_MK82_CELLS
    ]
    problems = strike_problems(output, wanted)
    if len(runs) != len(wanted):
        return problems
    for run, (station, want) in zip(runs, SU34_MK82_CELLS.items()):
        label = f"Su-34 Mk 82 row {station}"
        if run.setup.get("aircraft") != "Su34" or run.setup.get("load") != "MK82.JT":
            problems.append(f"{label}: flew {run.setup.get('aircraft')} with {run.setup.get('load')}")
        release, origin = run.first("RELEASE"), run.first("ORIGIN")
        if release is None or origin is None:
            continue
        if release.get("station") != str(station):
            problems.append(f"{label}: released from station {release.get('station')}")
        if number(release.get("bay")) > 0.05 or run.of("BAY"):
            problems.append(f"{label}: a bay door moved on a jet with no bay")
        got = tuple(float(origin[k]) for k in ("right", "up", "forward"))
        for name, g, w, tol in zip(("right", "up", "forward"), got, want, (0.05, 0.05, 0.5)):
            if abs(g - w) > tol:
                problems.append(f"{label}: left {name} {g}, a human's first press leaves from {w}")
        if not run.of("EGRESS"):
            problems.append(f"{label}: no EGRESS")
    return problems


def su34_default_problems(output: str) -> list[str]:
    """`ai-strike-su34-default`: an AI Su-34 on the default load picks its own store (`--choose-store`): a laser
    store it can guide (the AS-14 or the AT-12, never the AA-11 or the gun), releases it guided on its own spot,
    lands it within the guided limit, destroys the tank and egresses."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"{len(runs)} runs finished, want 1"]
    run, label = runs[0], "Su-34 default load"
    problems = consistency_problems(run, label)
    if run.setup.get("aircraft") != "Su34":
        problems.append(f"{label}: flew {run.setup.get('aircraft')}")
    plane = (run.first("start") or {}).get("plane", "0")
    release, impact = run.first("RELEASE"), run.first("IMPACT")
    if release is None or impact is None:
        return problems + [f"{label}: no release or no impact"]
    if release.get("weapon") not in ("AS14.JT", "AT12.JT"):
        problems.append(f"{label}: released {release.get('weapon')}, want an AS-14 or an AT-12 of the default load")
    selected = run.first("SELECTION") or {}
    if selected.get("kind") != "Laser":
        problems.append(f"{label}: selected a {selected.get('kind')} store, want a laser one")
    if release.get("guided") != "Guiding" or release.get("spot_owner") != plane:
        problems.append(f"{label}: {release.get('guided')} on aircraft {release.get('spot_owner')}'s spot, want guiding on its own ({plane})")
    if not number(impact.get("miss_ft")) <= GUIDED_MISS_FT:
        problems.append(f"{label}: landed {impact.get('miss_ft')} ft from the target, want at most {GUIDED_MISS_FT:.0f}")
    if not _target_hurt(run):
        problems.append(f"{label}: the target is unhurt ({run.summary.get('target_hp')})")
    if not run.of("EGRESS"):
        problems.append(f"{label}: no EGRESS")
    if run.of("LOST"):
        problems.append(f"{label}: the Su-34 was lost")
    return problems


def su34_quick_wing_problems(output: str) -> list[str]:
    """`ai-strike-su34-quick-wing`: a Quick Mission with the Ukraine factory as the ground target: a Su-34 wing is
    bomber class (the record's class word 0x4000), takes the Strike role, flies the strike from the default
    load's AS-14 row on its own laser spot, lands the missile within the guided limit and egresses."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "Su-34 quick wing"
    problems = consistency_problems(run, label)
    role = run.first("ROLE") or {}
    if role.get("role") != "strike":
        problems.append(f"{label}: the wing was given role {role.get('role')}, want strike")
    if run.setup.get("aircraft") != "Su34" or run.setup.get("load") != "AS14.JT":
        problems.append(f"{label}: flew {run.setup.get('aircraft')} with {run.setup.get('load')}, want the default AS-14")
    release, impact = run.first("RELEASE"), run.first("IMPACT")
    if release is None or impact is None:
        return problems + [f"{label}: no release or no impact"]
    if release.get("weapon") != "AS14.JT" or release.get("station") != "1":
        problems.append(f"{label}: released {release.get('weapon')} from station {release.get('station')}")
    if release.get("guided") != "Guiding" or release.get("spot_owner") != role.get("plane"):
        problems.append(f"{label}: {release.get('guided')} on aircraft {release.get('spot_owner')}'s spot, want guiding on the wing's own ({role.get('plane')})")
    if not number(impact.get("miss_ft")) <= GUIDED_MISS_FT:
        problems.append(f"{label}: landed {impact.get('miss_ft')} ft from the target, want at most {GUIDED_MISS_FT:.0f}")
    if not run.of("KILL"):
        problems.append(f"{label}: the missile destroyed nothing")
    if not run.of("EGRESS"):
        problems.append(f"{label}: no EGRESS")
    if run.of("LOST"):
        problems.append(f"{label}: the Su-34 was lost")
    return problems


def su34_antiship_problems(output: str) -> list[str]:
    """`ai-strike-su34-antiship`: an AI Su-34 with two AGM-84E on its outer wing pylons (row 7) sinks the Krivak of
    the Ukraine surface fleet from 15 nm: one Harpoon leaves each wing, both hit and the ship is destroyed. The
    run stops at 40 s: after the kill the AI flies on towards the fleet and is shot down at about 52 s, a known
    limit (the B-52's run has the same, docs/formats/aircraft-variety.md, SU34-9)."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "Su-34 Harpoon"
    problems = consistency_problems(run, label)
    releases = run.of("RELEASE")
    if len(releases) != 2 or any(r.get("weapon") != "AGM84E.JT" or r.get("station") != "2" for r in releases):
        problems.append(f"{label}: releases {[(r.get('weapon'), r.get('station')) for r in releases]}, want two AGM84E.JT from station 2")
    rights = sorted(float(o.get("right", "nan")) for o in run.of("ORIGIN"))
    if rights != [-18.0, 18.0]:
        problems.append(f"{label}: the Harpoons left from {rights} ft out, want one a wing at 18 ft")
    for origin in run.of("ORIGIN"):
        for name, want in zip(("up", "forward"), SU34_HARPOON_CELL[1:]):
            if abs(float(origin.get(name, "nan")) - want) > 0.1:
                problems.append(f"{label}: a Harpoon left {name} {origin.get(name)}, the pylon's cell is {want}")
    if any(number(r.get("bay")) > 0.05 for r in releases) or run.of("BAY"):
        problems.append(f"{label}: a bay door moved on a jet with no bay")
    if len(run.of("IMPACT")) != 2:
        problems.append(f"{label}: {len(run.of('IMPACT'))} impacts, want 2")
    if not any(k.get("victim") == KRIVAK_ID for k in run.of("KILL")):
        problems.append(f"{label}: the Krivak ({KRIVAK_ID}) was not destroyed")
    if run.of("LOST"):
        problems.append(f"{label}: the Su-34 was lost inside the 40 s window")
    if run.setup.get("target") != KRIVAK_ID:
        problems.append(f"{label}: aimed at {run.setup.get('target')}, want the Krivak")
    return problems


def b2_climb_problems(output: str) -> list[str]:
    """`ai-strike-b2-climb`: from 5,000 ft 30 nm out an AI B-2 climbs to its release floor (10,000 ft
    or more) before it bombs, then bombs and gets out; it never gets low."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems = consistency_problems(run, "B-2 climb")
    releases = run.of("RELEASE")
    if not releases:
        return problems + ["no release from 5,000 ft over 30 nm"]
    if any(number(r.get("alt_ft")) < 9000 for r in releases):
        problems.append(f"released at {releases[0].get('alt_ft')} ft, under its floor")
    if number(run.summary.get("min_agl_ft")) < 4000:
        problems.append(f"flew down to {run.summary.get('min_agl_ft')} ft above the ground")
    if not run.of("IMPACT"):
        problems.append("no bomb landed")
    if not run.of("EGRESS"):
        problems.append("no EGRESS after the stick")
    if run.of("LOST"):
        problems.append("the B-2 was lost")
    return problems


def b2_paveway_problems(output: str) -> list[str]:
    """`ai-strike-b2-paveway`: an AI B-2's Paveway III leaves the first place of its left bay's grid
    (4 abreast, outermost first) and kills the tank on its laser spot (B2-9)."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems = consistency_problems(run, "B-2 Paveway")
    problems += bay_door_problems(run, "B-2 Paveway")
    origins = ORIGIN_LINE.findall(output)
    if len(origins) != 1:
        return problems + [f"{len(origins)} origin lines, want 1"]
    _, _, station, right, up, forward = origins[0]
    for name, got, want, tol in (("right", right, -7.28, 0.1), ("up", up, -1.79, 0.1), ("forward", forward, 6.67, 1.0)):
        if abs(float(got) - want) > tol:
            problems.append(f"Paveway left {name} {got}, the grid's first place is {want}")
    if station != "2":
        problems.append(f"released from station {station}, want the left bay's Paveway row 2")
    if not run.of("KILL"):
        problems.append("the laser bomb did not kill its target")
    if not run.of("EGRESS"):
        problems.append("no EGRESS")
    return problems


# The B-52's bay and pylon places (B52-5 and B52-9; `combat::bays::GRIDS`, `Location::Beam`). Bay row 3 is
# station 2 of the run, at 13.87 ft forward: a 4 abreast row (outermost first, alternating sides), three
# tiers (up -5.29 ft for the bottom one, 1.31 ft between tiers). Pylon row 7 is station 1: a beam three
# abreast on each wing (17.33 ft out, 1.37 ft between stores), 10.33 ft forward, 2.43 ft up for a Mk 82,
# the left and the right wing alternating; a Harpoon hangs 2.32 ft up.
B52_COLUMNS = (-1.95, 1.95, -0.65, 0.65)
B52_ROW3_FORWARD = 13.87
B52_ROW3_BOTTOM_UP = -5.29
B52_TIER_UP_FT = 1.31
B52_BEAM_OUT_FT = (15.96, 18.70, 17.33)
B52_PYLON_FORWARD = 10.33


def b52_row3_cells(count: int) -> list[tuple[float, float, float]]:
    """The first `count` Mk 82 places of the B-52's forward bay row: (right, up, forward) feet."""
    cells = [(column, B52_ROW3_BOTTOM_UP + B52_TIER_UP_FT * tier, B52_ROW3_FORWARD)
             for tier in range(3) for column in B52_COLUMNS]
    return cells[:count]


def b52_origins(output: str) -> list[tuple[float, float, float]]:
    return [(float(m[3]), float(m[4]), float(m[5])) for m in ORIGIN_LINE.findall(output)]


def b52_bay_stick_problems(run: Run, output: str, label: str) -> list[str]:
    """A B-52 bay stick: eight Mk 82 from the forward row's first eight places, 0.25 s apart, the doors
    open before the first and shut after the last, impacts, egress, not lost."""
    problems = consistency_problems(run, label)
    problems += bay_door_problems(run, label)
    releases = run.of("RELEASE")
    if len(releases) != 8:
        problems.append(f"{label}: {len(releases)} releases, want a stick of 8")
    times = run.times("RELEASE")
    if any(abs((b - a) - 0.25) > 0.02 for a, b in zip(times, times[1:])):
        problems.append(f"{label}: the stick is not 0.25 s apart: {times}")
    origins = b52_origins(output)
    if len(origins) != len(releases):
        problems.append(f"{label}: {len(origins)} origin lines for {len(releases)} releases")
    for n, (origin, want) in enumerate(zip(origins, b52_row3_cells(8))):
        if abs(origin[0] - want[0]) > 0.1 or abs(origin[1] - want[1]) > 0.1 or abs(origin[2] - want[2]) > 0.5:
            problems.append(f"{label}: bomb {n + 1} left from {origin}, the row's place is {want}")
    if len(set(origins)) != len(origins):
        problems.append(f"{label}: two bombs left from one place")
    if any(r.get("station") != "2" for r in releases):
        problems.append(f"{label}: released from stations {sorted({r.get('station') for r in releases})}, want the forward bay row (2)")
    if not run.of("IMPACT"):
        problems.append(f"{label}: no bomb landed")
    if not run.of("EGRESS"):
        problems.append(f"{label}: no EGRESS after the stick")
    if run.of("LOST"):
        problems.append(f"{label}: the B-52 was lost")
    if run.setup.get("aircraft") != "B52":
        problems.append(f"{label}: flew {run.setup.get('aircraft')}, want B52")
    return problems


def b52_stick_problems(output: str) -> list[str]:
    """`ai-strike-b52-stick`: an AI B-52 at 20,000 ft drops a stick of eight Mk 82 from its forward bay
    row's grid (B52-9): the doors open for it (BMB-AI), one bomb every 0.25 s from the first eight
    places, egress after the last."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    problems = b52_bay_stick_problems(runs[0], output, "B-52 stick")
    if any(number(r.get("alt_ft")) < 15000 for r in runs[0].of("RELEASE")):
        problems.append("released below the 15,000 ft this run's threat floor")
    return problems


def b52_quick_wing_problems(output: str) -> list[str]:
    """`ai-strike-b52-quick-wing`: a Quick Mission with the Ukraine factory as the ground target: the B-52
    wing takes the Strike role (the mission's bomber-class default) and flies the same stick from its bay."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    problems = b52_bay_stick_problems(runs[0], output, "B-52 quick wing")
    role = (runs[0].first("ROLE") or {}).get("role")
    if role != "strike":
        problems.append(f"B-52 quick wing: the wing was given role {role}, want strike")
    return problems


def b52_pylon_problems(output: str) -> list[str]:
    """`ai-strike-b52-pylon`: six Mk 82 from the wing pylons (row 7, station 1) leave one every 0.25 s from
    the beams, left and right alternating, three abreast a wing, with the bay doors untouched."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return ["expected one strike run, got %d" % len(runs)]
    run, label = runs[0], "B-52 pylon"
    problems = consistency_problems(run, label)
    releases = run.of("RELEASE")
    if len(releases) != 6:
        problems.append(f"{label}: {len(releases)} releases, want a stick of 6")
    times = run.times("RELEASE")
    if any(abs((b - a) - 0.25) > 0.02 for a, b in zip(times, times[1:])):
        problems.append(f"{label}: the stick is not 0.25 s apart: {times}")
    origins = b52_origins(output)
    if len(origins) != len(releases):
        problems.append(f"{label}: {len(origins)} origin lines for {len(releases)} releases")
    for n, origin in enumerate(origins):
        side = -1.0 if n % 2 == 0 else 1.0
        want = (side * B52_BEAM_OUT_FT[n // 2 % 3], None, B52_PYLON_FORWARD)
        if abs(origin[0] - want[0]) > 0.1 or abs(origin[2] - want[2]) > 0.5 or not 2.0 <= origin[1] <= 3.0:
            problems.append(f"{label}: bomb {n + 1} left from {origin}, the beam's place is right {want[0]} forward {want[2]}")
    if any(r.get("station") != "1" for r in releases):
        problems.append(f"{label}: released from stations {sorted({r.get('station') for r in releases})}, want the pylon row (1)")
    if any(number(r.get("bay")) > 0.05 for r in releases) or run.of("BAY"):
        problems.append(f"{label}: the bay doors moved for a pylon release")
    if not run.of("IMPACT"):
        problems.append(f"{label}: no bomb landed")
    if not run.of("EGRESS"):
        problems.append(f"{label}: no EGRESS")
    if run.of("LOST"):
        problems.append(f"{label}: the B-52 was lost")
    return problems


KRIVAK_ID = "0x50000003"
# FOLLOW-THROUGH (0.2.3, John 2026-12-27): the AS-16s the Krivak needs, 350 of its 500 hit points each.
KRIVAK_AS16_ROUNDS = 2


def b52_antiship_problems(output: str) -> list[str]:
    """`ai-strike-b52-antiship`: an AI B-52 with two AGM-84E on its pylons sinks the Krivak of the Ukraine
    surface fleet: both Harpoons leave the wing pylons (one a wing), the doors stay shut, both hit and the
    ship is destroyed. The run stops at 60 s: after the kill the AI goes on searching and is lost within
    8,000 ft of the fleet (about 137 s), a known limit (docs/formats/aircraft-variety.md, B52-9)."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "B-52 Harpoon"
    problems = consistency_problems(run, label)
    releases = run.of("RELEASE")
    if len(releases) != 2 or any(r.get("weapon") != "AGM84E.JT" or r.get("station") != "1" for r in releases):
        problems.append(f"{label}: releases {[(r.get('weapon'), r.get('station')) for r in releases]}, want two AGM84E.JT from station 1")
    origins = b52_origins(output)
    if sorted(round(o[0], 1) for o in origins) != [-17.3, 17.3] or any(abs(o[2] - B52_PYLON_FORWARD) > 0.5 for o in origins):
        problems.append(f"{label}: the Harpoons left from {origins}, want one a wing at 17.33 ft out, 10.33 ft forward")
    if any(number(r.get("bay")) > 0.05 for r in releases) or run.of("BAY"):
        problems.append(f"{label}: the bay doors moved for a pylon release")
    if len(run.of("IMPACT")) != 2:
        problems.append(f"{label}: {len(run.of('IMPACT'))} impacts, want 2")
    if not any(k.get("victim") == KRIVAK_ID for k in run.of("KILL")):
        problems.append(f"{label}: the Krivak ({KRIVAK_ID}) was not destroyed")
    if run.of("LOST"):
        problems.append(f"{label}: the B-52 was lost")
    if run.setup.get("target") != KRIVAK_ID:
        problems.append(f"{label}: aimed at {run.setup.get('target')}, want the Krivak")
    return problems



# FOLLOW-THROUGH (0.2.3, John 2026-12-27; docs/spec/ai-strike.md "Update FOLLOW-THROUGH"): a fixed-wing striker
# fires only what a target needs, watches its guided rounds land, attacks again after a miss or takes the next
# target while that is safe, and goes home when none is left; winchester, it stays only to guide a round that needs
# it, otherwise it leaves the known rings at once and goes home; a wing goes home together. `--follow-through` keeps
# a run going until the striker's strike is over and no round of its flies.
FOLLOW_CADENCE_S = 0.2
# A finished strike: the striker's last phase is Home, or the mission has taken its strike back (the run's last
# activity is a way home or the formation the mission sends it to). The driver's `name=` field is read to its first
# space: "Returning to base", "Landing", "In formation".
HOME_ACTIVITIES = ("Returning", "Landing", "In")


def _released_at(run: Run) -> list[tuple[float, str | None]]:
    """Each release's time and the target the striker held then (its latest `TARGET`)."""
    out, target = [], None
    for kind, f in run.lines:
        if kind == "TARGET":
            target = f.get("target")
        elif kind == "RELEASE":
            out.append((number(f.get("t")), target))
    return out


def _home_at(run: Run) -> float | None:
    """When the striker's strike ended: its `PHASE name=Home`, else its first way-home activity after its last
    release."""
    home = [t for t, name in _phases(run) if name == "Home"]
    if home:
        return home[0]
    last = max(run.times("RELEASE"), default=0.0)
    ways = [number(f.get("t")) for f in run.of("ACTIVITY")
            if f.get("name") in HOME_ACTIVITIES and number(f.get("t")) >= last]
    return ways[0] if ways else None


def follow_quick_problems(output: str) -> list[str]:
    """`ai-strike-b52-quick-agm84`: John's replay of 2026-12-24 (a B-52 fired eleven AGM-84E at one factory in
    0.5 s). A Quick Mission B-52 wing with twelve AGM-84E on the Ukraine factories: one round a factory (100 hit
    points, an AGM-84E does 100), each at a different factory, at the store's cadence; every round destroys its
    factory; the striker is home after its last release and releases nothing after; its wing mate goes home with
    it."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "B-52 quick AGM-84E"
    problems = consistency_problems(run, label)
    released = _released_at(run)
    if len(released) < 2:
        problems.append(f"{label}: {len(released)} releases, want one at each of at least two factories")
    targets = [target for _, target in released]
    if len(set(targets)) != len(targets):
        problems.append(f"{label}: more than one round at one factory: {targets}")
    times = [t for t, _ in released]
    if any(b - a < FOLLOW_CADENCE_S for a, b in zip(times, times[1:])):
        problems.append(f"{label}: releases closer than the store's cadence (the salvo): {times}")
    if len(run.of("KILL")) != len(released):
        problems.append(f"{label}: {len(run.of('KILL'))} kills for {len(released)} rounds, want each to destroy its factory")
    home = _home_at(run)
    if home is None:
        problems.append(f"{label}: never went home")
    elif any(t > home for t in times):
        problems.append(f"{label}: released after it went home at {home}")
    mates = [number(f.get("t")) for f in run.of("MATE") if f.get("phase") == "Home"]
    if home is not None and mates and abs(mates[0] - home) > 0.1:
        problems.append(f"{label}: its wing mate went home at {mates[0]}, it at {home}: not together")
    if run.of("LOST"):
        problems.append(f"{label}: the B-52 was lost")
    return problems


def follow_miss_problems(output: str) -> list[str]:
    """`ai-strike-follow-miss`: an F-15E with four AGM-65G against the Ukraine column's lead tank, a lone 2S6 that
    the driver's SEAD destroys at 45 s: it releases one Maverick (one kills a tank), watches it (`Assess`) without
    a second release, the Maverick misses, it turns back at once for a second pass, the second Maverick kills the
    tank, and it goes home with two rounds left."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "F-15E miss then second shot"
    problems = consistency_problems(run, label)
    releases = run.of("RELEASE")
    impacts = run.of("IMPACT")
    if len(releases) != 2 or len(impacts) != 2:
        return problems + [f"{label}: {len(releases)} releases and {len(impacts)} impacts, want two of each"]
    first_impact = number(impacts[0].get("t"))
    if number(impacts[0].get("miss_ft")) < 100:
        problems.append(f"{label}: the first Maverick hit ({impacts[0].get('miss_ft')} ft): no miss to follow")
    if number(releases[1].get("t")) <= first_impact:
        problems.append(f"{label}: the second Maverick left before the first landed")
    if releases[1].get("pass") != "2":
        problems.append(f"{label}: the second Maverick left on pass {releases[1].get('pass')}, want a second pass")
    phases = _phases(run)
    watched = [name for t, name in phases if number(releases[0].get("t")) < t < first_impact]
    if watched[:1] != ["Assess"]:
        problems.append(f"{label}: after its first release it flew {watched}, want the watch (Assess)")
    if not any(name == "TurnBack" and abs(t - first_impact) < 0.1 for t, name in phases):
        problems.append(f"{label}: no turn back at the miss ({first_impact})")
    if not any(k.get("victim") == run.setup.get("target") for k in run.of("KILL")):
        problems.append(f"{label}: the tank was not destroyed")
    if _home_at(run) is None:
        problems.append(f"{label}: never went home")
    if run.of("LOST"):
        problems.append(f"{label}: the F-15E was lost")
    return problems


def follow_winchester_problems(output: str) -> list[str]:
    """`ai-strike-winchester-ff`: winchester on fire-and-forget rounds. A B-52 with one AGM-84E at the Ukraine
    factory, no ring known: home within a second of its release, no egress, and the late kill still counted. A B-52
    with two AGM-84E at the Ukraine fleet's Krivak, inside the fleet's known rings: the egress (out of the rings by
    the shortest way) within a second of its last release, then home, and the kill counted."""
    runs = parse_runs(output)
    if len(runs) != 2:
        return [f"expected two strike runs, got {len(runs)}"]
    problems = []
    for run, label, ring in ((runs[0], "winchester, no ring", False), (runs[1], "winchester, the Krivak's rings", True)):
        problems += consistency_problems(run, label)
        last = max(run.times("RELEASE"), default=None)
        if last is None:
            problems.append(f"{label}: no release")
            continue
        phases = [(t, name) for t, name in _phases(run) if t > last]
        egress = [t for t, name in phases if name == "Egress"]
        if ring and not (egress and egress[0] - last <= 1.0):
            problems.append(f"{label}: no egress within a second of its last release: {phases}")
        if not ring and egress:
            problems.append(f"{label}: an egress with no ring known: {phases}")
        if any(name in ("Exit", "TurnBack", "Attack", "Assess") for _, name in phases):
            problems.append(f"{label}: stayed on the strike winchester: {phases}")
        home = _home_at(run)
        if home is None or (not ring and home - last > 1.0):
            problems.append(f"{label}: home at {home}, its last release at {last}")
        if not run.of("KILL"):
            problems.append(f"{label}: the late kill was not counted")
        if run.of("LOST"):
            problems.append(f"{label}: the B-52 was lost")
    return problems


def follow_laser_problems(output: str) -> list[str]:
    """`ai-strike-winchester-laser`: an F-16C with one GBU-10 and nothing else lases its own spot to the impact
    (`Lase` throughout the bomb's fall) and then, winchester, goes home: no exit and no turn back."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "F-16C own laser, winchester"
    problems = consistency_problems(run, label)
    releases, impacts = run.times("RELEASE"), run.times("IMPACT")
    if len(releases) != 1 or len(impacts) != 1:
        return problems + [f"{label}: {len(releases)} releases and {len(impacts)} impacts, want one of each"]
    phases = _phases(run)
    falling = [name for t, name in phases if releases[0] < t < impacts[0]]
    lasing = [name for t, name in phases if t <= releases[0]]
    if lasing[-1:] != ["Lase"] or falling:
        problems.append(f"{label}: phases {phases}, want Lase from the release to the impact")
    after = [name for t, name in phases if t >= impacts[0]]
    if any(name in ("Exit", "TurnBack", "Attack") for name in after):
        problems.append(f"{label}: after the impact it flew {after}, want home")
    home = _home_at(run)
    if home is None or home - impacts[0] > 1.0:
        problems.append(f"{label}: home at {home}, the impact at {impacts[0]}")
    if not run.of("KILL"):
        problems.append(f"{label}: the tank was not destroyed")
    return problems


def heli_follow_problems(output: str) -> list[str]:
    """`ai-strike-heli-follow` (HELICOPTER FOLLOW-THROUGH, John 2026-12-27: "Yes lets make the same changes for
    helicopters as well"): a Mi-24 with one AT-2 and nothing else guides it to the impact (its exit starts only
    then) and, winchester, goes home from its exit's end without turning back over the column; a Mi-24 with two
    AGM-65G, fire and forget, fires the one the T-90 needs, leaves within a second (no guiding hold), and with the
    tank destroyed goes home with its second round. Neither is lost."""
    runs = parse_runs(output)
    if len(runs) != 2:
        return [f"expected two strike runs, got {len(runs)}"]
    at2, mav = runs
    problems = consistency_problems(at2, "Mi-24 AT-2") + consistency_problems(mav, "Mi-24 AGM-65G")
    releases, impacts = at2.times("RELEASE"), at2.times("IMPACT")
    if len(releases) != 1 or len(impacts) != 1:
        problems.append(f"Mi-24 AT-2: {len(releases)} releases and {len(impacts)} impacts, want one of each")
    else:
        phases = [(t, name) for t, name in _phases(at2) if t > releases[0]]
        exits = [t for t, name in phases if name == "Exit"]
        if not exits or exits[0] < impacts[0] - 0.1:
            problems.append(f"Mi-24 AT-2: exit at {exits[:1]} before the AT-2's impact at {impacts[0]}: not guided")
        if any(name in ("TurnBack", "Attack") for _, name in phases):
            problems.append(f"Mi-24 AT-2: turned back winchester: {phases}")
        if _home_at(at2) is None:
            problems.append("Mi-24 AT-2: never went home")
    releases = mav.times("RELEASE")
    if len(releases) != 1:
        problems.append(f"Mi-24 AGM-65G: {len(releases)} releases, want the one the T-90 needs")
    else:
        exits = [t for t, name in _phases(mav) if name == "Exit" and t >= releases[0]]
        if not exits or exits[0] - releases[0] > 1.0:
            problems.append(f"Mi-24 AGM-65G: exit at {exits[:1]}, its release at {releases[0]}: held a fire-and-forget round")
        if not mav.of("KILL"):
            problems.append("Mi-24 AGM-65G: the T-90 was not destroyed")
        if _home_at(mav) is None:
            problems.append("Mi-24 AGM-65G: never went home")
    for label, run in (("Mi-24 AT-2", at2), ("Mi-24 AGM-65G", mav)):
        if run.of("LOST"):
            problems.append(f"{label}: lost")
    return problems


def b52_defended_mk82_problems(output: str) -> list[str]:
    """`ai-strike-b52-defended-mk82` (SAM check, John 2026-12-27: "If something can't be attacked due to SAM
    coverage and the bomber is aware of it, it should try to escape at a safe distance"): a B-52 with nine Mk 82
    at the Ukraine column from 20 nm, the lone SA-6 4,000 ft beyond it. It learns the SA-6 when the site locks it,
    already inside the ring; its bombs cannot be released outside the ring, so it says "target defended, RTB" on
    the SA-6 before the site's first launch, releases nothing, and is not lost. Before, it pressed on and was shot
    at from 62,617 ft."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems = consistency_problems(run, "B-52 Mk 82")
    if run.of("RELEASE"):
        problems.append("B-52 Mk 82: released under the SA-6")
    sa6 = next((f.get("id") for f in run.of("SITE") if f.get("name") == "SA-6"), None)
    shots = [number(f.get("t")) for f in run.of("SHOT") if f.get("site") == sa6]
    calls = run.of("THREAT")
    if not calls:
        problems.append("B-52 Mk 82: no threat call, want 'target defended, RTB' on the SA-6")
    elif calls[0].get("decision") != "threat_home" or calls[0].get("ring") != sa6:
        problems.append(f"B-52 Mk 82: first threat call {calls[0]}, want threat_home on the SA-6 ({sa6})")
    elif shots and not number(calls[0].get("t")) <= shots[0]:
        problems.append(f"B-52 Mk 82: called the abort at {calls[0].get('t')} s, after the first launch at {shots[0]} s")
    if run.of("LOST"):
        problems.append("B-52 Mk 82: lost")
    return problems


B52_2S6_RING_FT = 23_600


def b52_2s6_problems(output: str) -> list[str]:
    """`ai-strike-b52-2s6` (SAM check, John 2026-12-27: "If something can't be attacked due to SAM coverage and
    the bomber is aware of it, it should try to escape at a safe distance. If it can attack outside attack range
    that is fine"): a B-52 from 14 nm at the column a lone 2S6 covers (surface seed 8), its ring 23,600 ft for the
    B-52; the 2S6's SA-19 launches no higher than 9,500 ft over it and its guns fire no higher than 9,000 ft (the
    records' launch zones). It sees the 2S6 on its way in, about 46,600 ft from it.
    - AGM-65G at 20,000 ft: plans and releases from outside the ring, kills the tank, never inside the ring.
    - Mk 82 at 20,000 ft: above everything the 2S6 has, so it bombs (8 Mk 82, from 21,931 ft) and the 2S6 never
      fires at it, as before 0.2.3.
    - Mk 82 at 9,000 ft: inside the 2S6's height, so the target is defended: "target defended, RTB" on the 2S6,
      no release, and never inside the ring on its strike."""
    runs = parse_runs(output)
    if len(runs) != 3:
        return [f"expected three strike runs, got {len(runs)}"]
    mav, high, low = runs
    problems = (consistency_problems(mav, "B-52 AGM-65G") + consistency_problems(high, "B-52 Mk 82 high")
                + consistency_problems(low, "B-52 Mk 82 low"))
    sa19 = next((f.get("id") for f in low.of("SITE") if f.get("name") == "2S6"), None)
    plans = mav.of("PLAN")
    if not plans or not min(number(f.get("range_ft")) for f in plans) >= B52_2S6_RING_FT:
        problems.append(f"B-52 AGM-65G: plans {[f.get('range_ft') for f in plans]}, want all outside the 2S6's ring")
    releases = mav.of("RELEASE")
    if not releases or not min(number(f.get("range_ft")) for f in releases) >= B52_2S6_RING_FT:
        problems.append(f"B-52 AGM-65G: releases {[f.get('range_ft') for f in releases]}, want all outside the ring")
    if not mav.of("KILL"):
        problems.append("B-52 AGM-65G: the tank was not destroyed")
    if not high.of("RELEASE"):
        problems.append("B-52 Mk 82 high: no release above the 2S6's reach")
    if any(f.get("decision") == "threat_home" for f in high.of("THREAT")):
        problems.append("B-52 Mk 82 high: called the target defended though the 2S6 cannot reach 20,000 ft")
    shots = [f for f in high.of("SHOT") if f.get("site") == sa19]
    if shots:
        problems.append(f"B-52 Mk 82 high: the 2S6 fired at it {len(shots)} times, want never (above its reach)")
    if low.of("RELEASE"):
        problems.append("B-52 Mk 82 low: released under the 2S6")
    calls = low.of("THREAT")
    if not calls or calls[0].get("decision") != "threat_home" or calls[0].get("ring") != sa19:
        problems.append(f"B-52 Mk 82 low: first threat call {calls[:1]}, want threat_home on the 2S6 ({sa19})")
    for label, run in (("B-52 AGM-65G", mav), ("B-52 Mk 82 low", low)):
        near = site_pass(run, "2S6")
        if not near >= B52_2S6_RING_FT:
            problems.append(f"{label}: came {near} ft from the 2S6 on its strike, inside its {B52_2S6_RING_FT} ft ring")
    for label, run in (("B-52 AGM-65G", mav), ("B-52 Mk 82 high", high), ("B-52 Mk 82 low", low)):
        if run.of("LOST"):
            problems.append(f"{label}: lost")
    return problems


def follow_wing_problems(output: str) -> list[str]:
    """`ai-strike-wing-home-together` (FOLLOW-THROUGH): a Quick Mission B-52 wing on the Ukraine factories, the
    driver's B-52 with Mk 82 in its bay, its wing mate with its default AGM-84E. The mate fires one Harpoon a
    factory; the Mk 82 B-52 takes no factory those rounds will destroy and, with every factory covered, has nothing
    left to bomb. The mate, winchester, waits outside the rings (`Egress`) while the other is still on the strike,
    and the two go home together."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "B-52 quick wing"
    problems = consistency_problems(run, label)
    role = (run.first("ROLE") or {}).get("role")
    if role != "strike":
        problems.append(f"{label}: the wing was given role {role}, want strike")
    mate = [(number(f.get("t")), f.get("phase")) for f in run.of("MATE")]
    waits = [t for t, phase in mate if phase == "Egress"]
    mate_home = [t for t, phase in mate if phase == "Home"]
    home = _home_at(run)
    if not waits or not mate_home or home is None:
        return problems + [f"{label}: the mate {mate}, the striker home at {home}: want the mate to wait, then both home"]
    striking = _phase_at(run, waits[-1]) not in (None, "Home")
    if mate_home[0] - waits[-1] < 1.0 or not striking:
        problems.append(f"{label}: the mate waited {waits[-1]} to {mate_home[0]} with the striker {_phases(run)}")
    if abs(mate_home[0] - home) > 0.1:
        problems.append(f"{label}: the mate went home at {mate_home[0]}, the striker at {home}: not together")
    if run.of("RELEASE") and any(number(t) > home for t in (f.get("t") for f in run.of("RELEASE"))):
        problems.append(f"{label}: released after going home")
    if run.of("LOST"):
        problems.append(f"{label}: a B-52 was lost")
    return problems


# F111-9 (2026-11-16): the AI flies the F-111F (an Attack class by BMB-B1's override, not a Heavy: one release a
# pass, no stick) from every kind of station it has. The cells are where a store leaves (`ORIGIN`: right, up and
# forward feet of the reference point) with the wing HELD at 26 degrees by the default load's stores on the outer
# pylons: the inner pylons (rows 5 and 6, swivelling) and the outer ones (rows 7 and 8, carried) have swept to it,
# and the first two are the human's own held cells at 650 knots (`a2g-release-origin-f111`: -8.41 / -0.50 / 2.22 and
# -15.28 / -0.35 / -0.08), so the AI's racks are swept as the human's. A free wing at the pass's 393 knots would sit
# at 36 degrees and every forward figure would be about 1 ft more aft. The bay row's first place is the shared grid's
# (B-2 and B-52 grids, F111-5).
F111_CELLS = {
    # station: (store, right, up, forward) on the left (the first release is the left side's)
    0: ("GBU28.JT", -8.41, -0.50, 2.22),
    1: ("MK82.JT", -11.71, -0.35, 1.11),
    2: ("MK82.JT", -15.28, -0.35, -0.08),
    3: ("MK82.JT", -18.30, -0.35, -1.09),
    4: ("MK82.JT", -0.65, -2.59, 16.54),
}
F111_PASS_FT = (4500.0, 5500.0)


def f111_cell_problems(run: Run, label: str, station: int) -> list[str]:
    """The first RELEASE left its station, from the cell the held wing puts it at (`F111_CELLS`)."""
    weapon, right, up, forward = F111_CELLS[station]
    problems: list[str] = []
    releases = run.of("RELEASE")
    if not releases:
        return [f"{label}: nothing was released"]
    first = releases[0]
    if first.get("station") != str(station) or first.get("weapon") != weapon:
        problems.append(f"{label}: released {first.get('weapon')} from station {first.get('station')}, "
                        f"want {weapon} from {station}")
    origins = [o for o in run.of("ORIGIN") if o.get("n") == "1"]
    if not origins:
        return problems + [f"{label}: no ORIGIN line for the first release"]
    got = tuple(number(origins[0].get(k)) for k in ("right", "up", "forward"))
    if (abs(got[0] - right) > 0.15 or abs(got[1] - up) > 0.15 or abs(got[2] - forward) > 0.3):
        problems.append(f"{label}: the store left from {got}, the held wing's cell is ({right}, {up}, {forward})")
    return problems


def f111_run_problems(run: Run, label: str, station: int, *, bay: bool, guided: bool = False) -> list[str]:
    """A level F-111F pass at the Ukraine column: one release (the Attack class's one a pass) from the station's
    cell, the doors shut for a pylon and open for the bay, the target hit, egress, not lost."""
    problems = consistency_problems(run, label)
    problems += f111_cell_problems(run, label, station)
    if run.setup.get("aircraft") != "F111":
        problems.append(f"{label}: flew {run.setup.get('aircraft')}, want F111")
    named = [f.get("name") for k, f in run.lines if k == "PROFILE"]
    if "level" not in named:
        problems.append(f"{label}: profiles {named}, want the level pass")
    releases = run.of("RELEASE")
    if len(releases) != 1:
        problems.append(f"{label}: {len(releases)} releases, want the Attack class's one a pass")
    elif not F111_PASS_FT[0] <= number(releases[0].get("alt_ft")) <= F111_PASS_FT[1]:
        problems.append(f"{label}: released at {releases[0].get('alt_ft')} ft, want the 5,000 ft level pass")
    if bay:
        problems += bay_door_problems(run, label)
    elif any(number(r.get("bay")) > 0.05 for r in releases) or run.of("BAY"):
        problems.append(f"{label}: the bay doors moved for a pylon release")
    if guided:
        release = releases[0] if releases else {}
        if release.get("guided") != "Guiding" or release.get("spot_owner") != (run.first("start") or {}).get("plane", "0"):
            problems.append(f"{label}: the bomb was {release.get('guided')} on aircraft {release.get('spot_owner')}'s "
                            "spot, want guiding on the F-111F's own spot")
        if not any(f.get("state") == "Lasing" for f in run.of("LASER")):
            problems.append(f"{label}: the F-111F never lased")
        if not run.of("KILL"):
            problems.append(f"{label}: the laser bomb killed nothing")
    if not run.of("IMPACT"):
        problems.append(f"{label}: no bomb landed")
    if not run.of("EGRESS"):
        problems.append(f"{label}: no EGRESS")
    if run.of("LOST"):
        problems.append(f"{label}: the F-111F was lost")
    return problems


def f111_laser_problems(output: str) -> list[str]:
    """`ai-strike-f111-laser`: an AI F-111F's GBU-28 from the inner wing pylon (row 5, station 0) on its own spot:
    the Pave Tack pod (the bay's, with the doors shut) and the fixed laser light the tank, the bomb guides, the
    tank dies, the doors never move."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    return f111_run_problems(runs[0], "F-111F GBU-28", 0, bay=False, guided=True)


def f111_pylon_problems(output: str) -> list[str]:
    """`ai-strike-f111-pylon`: an AI F-111F's Mk 82 from the three other wing rows in three runs, each from its
    own held-wing cell: the inner pylon that swivels (row 6, station 1) and the two outer pylons the wing carries
    (rows 7 and 8, stations 2 and 3)."""
    runs = parse_runs(output)
    if len(runs) != 3:
        return [f"{len(runs)} runs finished, want 3"]
    problems: list[str] = []
    for run, station in zip(runs, (1, 2, 3)):
        problems += f111_run_problems(run, f"F-111F Mk 82 station {station}", station, bay=False)
    return problems


def f111_bay_problems(output: str) -> list[str]:
    """`ai-strike-f111-bay`: an AI F-111F's Mk 82 from the bay row (station 4; the Pave Tack gives way to them):
    the doors open before the release, the bomb leaves the grid's first place, the doors shut after."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    return f111_run_problems(runs[0], "F-111F bay Mk 82", 4, bay=True)


def f111_maverick_problems(output: str) -> list[str]:
    """`ai-strike-f111-maverick`: the default load's four AGM-65G on the outer pylon pair (row 7, station 2) fly
    the fast high pass: the missile leaves the held wing's cell and kills the tank, the doors stay shut."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "F-111F Maverick"
    problems = consistency_problems(run, label)
    releases = run.of("RELEASE")
    if len(releases) != 1 or releases[0].get("weapon") != "AGM65G.JT" or releases[0].get("station") != "2":
        problems.append(f"{label}: releases {[(r.get('weapon'), r.get('station')) for r in releases]}, "
                        "want one AGM65G.JT from station 2")
    origins = b52_origins(output)
    if len(origins) != 1 or abs(origins[0][0] + 16.13) > 0.15 or abs(origins[0][2] + 0.08) > 0.3:
        problems.append(f"{label}: the missile left from {origins}, want the outer pylon's held cell (-16.13, -0.40, -0.08)")
    if not any(k.get("target") == "yes" for k in run.of("KILL")):
        problems.append(f"{label}: the tank was not destroyed")
    if any(number(r.get("bay")) > 0.05 for r in releases) or run.of("BAY"):
        problems.append(f"{label}: the bay doors moved for a pylon release")
    if run.of("LOST"):
        problems.append(f"{label}: the F-111F was lost")
    return problems


def f111_antiship_problems(output: str) -> list[str]:
    """`ai-strike-f111-antiship`: an AI F-111F with two AGM-84E on its outer pylon pair sinks the Krivak of the
    Ukraine surface fleet from 15 nm: one Harpoon a wing from the held wing's cells, doors shut, both hit and the
    ship is destroyed."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "F-111F Harpoon"
    problems = consistency_problems(run, label)
    releases = run.of("RELEASE")
    if len(releases) != 2 or any(r.get("weapon") != "AGM84E.JT" or r.get("station") != "2" for r in releases):
        problems.append(f"{label}: releases {[(r.get('weapon'), r.get('station')) for r in releases]}, "
                        "want two AGM84E.JT from station 2")
    origins = b52_origins(output)
    if (sorted(round(o[0], 1) for o in origins) != [-15.3, 15.3]
            or any(abs(o[2] + 0.08) > 0.3 for o in origins)):
        problems.append(f"{label}: the Harpoons left from {origins}, want one a wing at 15.28 ft out, 0.08 ft aft "
                        "(the outer pylons carried to the held wing)")
    if any(number(r.get("bay")) > 0.05 for r in releases) or run.of("BAY"):
        problems.append(f"{label}: the bay doors moved for a pylon release")
    if len(run.of("IMPACT")) != 2:
        problems.append(f"{label}: {len(run.of('IMPACT'))} impacts, want 2")
    if not any(k.get("victim") == KRIVAK_ID for k in run.of("KILL")):
        problems.append(f"{label}: the Krivak ({KRIVAK_ID}) was not destroyed")
    if run.of("LOST"):
        problems.append(f"{label}: the F-111F was lost")
    if run.setup.get("target") != KRIVAK_ID:
        problems.append(f"{label}: aimed at {run.setup.get('target')}, want the Krivak")
    return problems


def f111_quick_wing_problems(output: str) -> list[str]:
    """`ai-strike-f111-quick-wing`: a Quick Mission with the Ukraine armored column as the ground target: the
    F-111F wingman takes the Strike role from the mission's bomber-class default and, with the wing's standard
    load, picks the plain bomb first (the laser GBU-28 and the Mavericks come after it in the store order): the
    retarded Mk 82 pack of the second inner row (station 1), laid down low, all six at once from one pass."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run, label = runs[0], "F-111F quick wing"
    problems = consistency_problems(run, label)
    role = (run.first("ROLE") or {}).get("role")
    if role != "strike":
        problems.append(f"{label}: the wing was given role {role}, want strike")
    releases = run.of("RELEASE")
    if len(releases) != 6 or any(r.get("weapon") != "MK82P.JT" or r.get("station") != "1" for r in releases):
        problems.append(f"{label}: releases {[(r.get('weapon'), r.get('station')) for r in releases]}, "
                        "want the six MK82P.JT of station 1")
    named = [f.get("name") for k, f in run.lines if k == "PROFILE"]
    if "laydown" not in named:
        problems.append(f"{label}: profiles {named}, want the retarded bombs' laydown")
    if len(run.of("IMPACT")) != 6:
        problems.append(f"{label}: {len(run.of('IMPACT'))} impacts, want 6")
    if not any(k.get("target") == "yes" for k in run.of("KILL")):
        problems.append(f"{label}: the target was not destroyed")
    if not run.of("EGRESS"):
        problems.append(f"{label}: no EGRESS")
    if run.of("LOST"):
        problems.append(f"{label}: the F-111F wingman was lost")
    return problems


# The Tu-95's bay (T95-5 and T95-9; `combat::bays::GRIDS`, row 7 = station 1) lays Mk 82 four abreast, 1.3 ft
# apart (the outer pair 1.95 ft out, the inner 0.65 ft), the first row 16.19 ft ahead of the reference
# point and the second 8.64 ft ahead, all 2.98 ft under it; the human's own run leaves from the same places
# (`a2g-run --station 1 --load MK82`, checked once by hand in T95-9). The wing beams (row 8, station 2) take
# the AS-16 only, so there is no bomb stick from them.
TU95_BAY_COLUMNS = (-1.95, 1.95, -0.65, 0.65)
TU95_BAY_ROWS_FORWARD = (16.19, 8.64)
TU95_BAY_UP = -2.98


def tu95_bay_cells(count: int) -> list[tuple[float, float, float]]:
    """The first `count` Mk 82 places of the Tu-95's bay row: (right, up, forward) feet."""
    cells = [(column, TU95_BAY_UP, forward) for forward in TU95_BAY_ROWS_FORWARD for column in TU95_BAY_COLUMNS]
    return cells[:count]


def tu95_bay_stick_problems(run: Run, output: str, label: str) -> list[str]:
    """A Tu-95 bay stick: all six Mk 82 of the bay row leave 0.25 s apart from the row's own places, the
    doors open before the first and shut after the last, impacts, egress, not lost."""
    problems = consistency_problems(run, label)
    problems += bay_door_problems(run, label)
    releases = run.of("RELEASE")
    if len(releases) != 6:
        problems.append(f"{label}: {len(releases)} releases, want a stick of 6")
    times = run.times("RELEASE")
    if any(abs((b - a) - 0.25) > 0.02 for a, b in zip(times, times[1:])):
        problems.append(f"{label}: the stick is not 0.25 s apart: {times}")
    origins = b52_origins(output)
    if len(origins) != len(releases):
        problems.append(f"{label}: {len(origins)} origin lines for {len(releases)} releases")
    for n, (origin, want) in enumerate(zip(origins, tu95_bay_cells(6))):
        if abs(origin[0] - want[0]) > 0.1 or abs(origin[1] - want[1]) > 0.1 or abs(origin[2] - want[2]) > 0.5:
            problems.append(f"{label}: bomb {n + 1} left from {origin}, the row's place is {want}")
    if len(set(origins)) != len(origins):
        problems.append(f"{label}: two bombs left from one place")
    # The bay is station 3 since the upper and lower turrets (stations 1 and 2) came back (2026-12-19).
    if any(r.get("station") != "3" for r in releases):
        problems.append(f"{label}: released from stations {sorted({r.get('station') for r in releases})}, want the bay row (3)")
    if not run.of("IMPACT"):
        problems.append(f"{label}: no bomb landed")
    if not run.of("EGRESS"):
        problems.append(f"{label}: no EGRESS after the stick")
    if run.of("LOST"):
        problems.append(f"{label}: the Tu-95 was lost")
    if run.setup.get("aircraft") != "Tu95":
        problems.append(f"{label}: flew {run.setup.get('aircraft')}, want Tu95")
    return problems


def tu95_stick_problems(output: str) -> list[str]:
    """`ai-strike-tu95-stick`: an AI Tu-95 at 20,000 ft drops the six Mk 82 of its belly bay (T95-9): the
    doors open for it (BMB-AI), one bomb every 0.25 s from the row's six places (front row first, outermost
    first), the doors shut after the last, egress."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    problems = tu95_bay_stick_problems(runs[0], output, "Tu-95 stick")
    if any(number(r.get("alt_ft")) < 15000 for r in runs[0].of("RELEASE")):
        problems.append("released below the 15,000 ft this run's threat floor")
    return problems


def tu95_quick_wing_problems(output: str) -> list[str]:
    """`ai-strike-tu95-quick-wing`: a Quick Mission with the Ukraine factory as the ground target: the Tu-95
    wing takes the Strike role (the mission's bomber-class default) and flies the same stick from its bay."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    problems = tu95_bay_stick_problems(runs[0], output, "Tu-95 quick wing")
    role = (runs[0].first("ROLE") or {}).get("role")
    if role != "strike":
        problems.append(f"Tu-95 quick wing: the wing was given role {role}, want strike")
    return problems


def as16_antiship_problems(output: str, aircraft: str, label: str, station: str, cell: tuple, doors: bool) -> list[str]:
    """An AI bomber's AS-16 at the Krivak of the Ukraine surface fleet (round 7, 2026-11-16): the AI picks the radar
    missile, flies at the ship and fires one from stand-off range (at least 20,000 ft) out of `station`'s cell
    `cell` (right, up, forward feet), with the bay doors open for it on a bay row (`doors`) and no door moving on
    a row with no bay; it hits (the ship is hurt) and the bomber is not lost. Before T160-9 the shared fire range
    could not be met from a bomber's height and no AS-16 was ever released.

    Update FOLLOW-THROUGH (0.2.3, John 2026-12-27): it fires the rounds the ship needs, not one: an AS-16 does 350
    of the Krivak's 500 hit points, so two leave at the store's cadence (0.25 s apart), both hit and the Krivak is
    destroyed (before, one hit and left it with 150)."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems = consistency_problems(run, label)
    selections = run.of("SELECTION")
    if not selections or selections[0].get("kind") != "RadarAgm" or selections[0].get("station") != station:
        problems.append(f"{label}: selected {[(f.get('kind'), f.get('station')) for f in selections[:1]]}, want a RadarAgm from station {station}")
    releases = run.of("RELEASE")
    if len(releases) != KRIVAK_AS16_ROUNDS or any(r.get("weapon") != "AS16.JT" or r.get("station") != station for r in releases):
        problems.append(f"{label}: releases {[(r.get('weapon'), r.get('station')) for r in releases]}, want {KRIVAK_AS16_ROUNDS} AS16.JT from station {station}")
    if doors:
        problems += bay_door_problems(run, label)
    elif any(number(r.get("bay")) > 0.05 for r in releases) or run.of("BAY"):
        problems.append(f"{label}: a bay door moved on a row with no bay")
    origins = [(float(r), float(u), float(f)) for _, _, _, r, u, f in ORIGIN_LINE.findall(output)]
    if origins and any(abs(a - b) > tol for a, b, tol in zip(origins[0], cell, (0.1, 0.1, 0.5))):
        problems.append(f"{label}: the AS-16 left from {origins[0]}, the row's cell is {cell}")
    if releases and not number(releases[0].get("range_ft")) >= 20_000:
        problems.append(f"{label}: released at {releases[0].get('range_ft')} ft, want a stand-off shot")
    if len(run.of("IMPACT")) != KRIVAK_AS16_ROUNDS:
        problems.append(f"{label}: {len(run.of('IMPACT'))} impacts, want {KRIVAK_AS16_ROUNDS}")
    now, _, start = run.summary.get("target_hp", "").partition("/")
    if not now or not start or int(now) >= int(start):
        problems.append(f"{label}: the target is unhurt ({run.summary.get('target_hp')})")
    if not any(k.get("victim") == KRIVAK_ID for k in run.of("KILL")):
        problems.append(f"{label}: the Krivak was not destroyed ({run.summary.get('target_hp')})")
    if run.of("LOST"):
        problems.append(f"{label}: the {aircraft} was lost inside the window")
    if run.setup.get("target") != KRIVAK_ID:
        problems.append(f"{label}: aimed at {run.setup.get('target')}, want the Krivak")
    if run.setup.get("aircraft") != aircraft or run.setup.get("load") != "AS16.JT":
        problems.append(f"{label}: flew {run.setup.get('aircraft')} with {run.setup.get('load')}, want {aircraft} with AS16.JT")
    return problems


# Where a Tu-95's AS-16 leaves (round 7 measured, T95-6's rows): the bay row's first place and the beam row's.
# The bay row is station 3 and the beams station 4 since the turrets came back (2026-12-19; 1 and 2 before).
TU95_AS16_CELLS = {"3": (-1.59, -2.12, 8.64), "4": (-12.00, -0.58, 9.00)}


def tu95_antiship_problems(station: str):
    """`ai-strike-tu95-antiship` and `-antiship-beams` (T95-9, rewritten in round 7, 2026-11-16): an AI Tu-95 with
    two AS-16 on the bay row (station 3, the doors open for the shot) or the wing beams (station 4, no door
    moves) fires one at the Krivak from about 27,500 ft at 108 s and hits it (150 of 500 left), and is still
    flying when the run stops at 135 s. T95-9 pinned "no release in 90 s" (the AI could not fire the missile
    from a bomber's height); T160-9's `seeker_fire_range` lifted that for every aircraft, and the Tu-95, slower
    than the Tu-160, reaches the fire range 6 s later than the Tu-26's 102 s."""

    def check(output: str) -> list[str]:
        return as16_antiship_problems(
            output, "Tu95", f"Tu-95 AS-16 station {station}", station, TU95_AS16_CELLS[station], doors=station == "3"
        )

    return check


# The Tu-26's AS-16 on its intake row (round 7 measured): the first place, no bay.
TU26_AS16_CELL = (-6.33, -4.91, 9.67)


def tu26_as16_problems(output: str) -> list[str]:
    """`ai-strike-tu26-as16` (round 7, 2026-11-16): an AI Tu-26 with only the AS-16 loaded (the default load's
    intake pair, station 1) fires one at the Krivak from 27,480 ft at 102 s, hits it at 118.6 s (150 of 500 left)
    with no door moving, and is still flying when the run stops at 125 s. The AI could not fire it before
    T160-9's `seeker_fire_range` (T26-9 recorded the Tu-26's AS-16 as waiting on it)."""
    return as16_antiship_problems(output, "Tu26", "Tu-26 AS-16", "1", TU26_AS16_CELL, doors=False)


# SAM-3 (2026-11-16): stealth against threat rings (docs/spec/ai-strike.md, "Stealth against threat
# rings"). An SA-6 radar band is 80,000 ft; a PT signature-1 aircraft at the worst aspect (4 times) is
# detected at 0.2 of it, 16,000 ft, so its ring is 18,000 ft with the 2,000 ft margin, and 1.5 times the
# signature with a bay open (the root, 1.2247, on the range) makes it 19,596 + 2,000 = 21,596 ft.
STEALTH_RING_FT = 18_000.0
STEALTH_BAY_RING_FT = 21_596.0
# A signature-100 aircraft's SA-6 ring is its whole 75,000 ft launch reach plus the margin.
SA6_FULL_RING_FT = 77_000.0
# The 2S6's (SA-19 record) 24,000 ft reach plus the margin.
SA19_FULL_RING_FT = 26_000.0


def site_pass(run: Run, name: str) -> float:
    """The nearest the striker came to the hostile site `name` (a SITEPASS line), feet; nan if none."""
    for f in run.of("SITEPASS"):
        if f.get("name") == name:
            return number(f.get("closest_ft"))
    return math.nan


def stealth_sa6_problems(output: str) -> list[str]:
    """`ai-strike-stealth-sa6`: four runs on `~QUCOL` with one SA-6 left standing 4,000 ft beyond the
    target and an AGM-65G (a bay store on the B-2 and F-117, a pylon one on the others), 14 nm out: a
    B-2, an F-117, a B-52 and an F-15E. The two stealth aircraft release and are not lost, and the
    B-2, which plans a stand-off release (a PLAN line) from outside the ring its own signature makes
    (18,000 ft, 21,596 with the doors open), stays outside it. The B-52 and the F-15E, signature 100,
    see the SA-6's whole 77,000 ft ring: no stand-off release is possible and no PLAN is made.

    Update SA6-ABORT (0.2.3, John 2026-12-19): the B-52 and the F-15E no longer fly on into the ring
    and die without a release. Each learns the SA-6 when it locks them (the F-15E sees it on its A-G
    radar at the same moment), finds the target defended (no release of the AGM-65G outside the ring)
    and says "target defended, RTB" (a THREAT line naming the SA-6) before the SA-6's first launch,
    then turns out of the ring and goes home with no release. The B-52 comes home; the F-15E, hit
    while it defends inside the ring, is not required to (in this harness a damaged jet with no home
    airfield circles where it was hit)."""
    runs = parse_runs(output)
    if len(runs) != 4:
        return [f"expected four strike runs, got {len(runs)}"]
    b2, f117, b52, f15e = runs
    problems: list[str] = []
    for label, run in (("B-2", b2), ("F-117", f117)):
        if not run.of("RELEASE"):
            problems.append(f"{label}: no release")
        if run.of("LOST"):
            problems.append(f"{label}: lost to the SA-6")
        if not run.of("KILL"):
            problems.append(f"{label}: did not destroy its target")
    if not b2.of("PLAN"):
        problems.append("B-2: made no stand-off plan against a ring its signature shrinks")
    # Update RADAR-MERGE (2026-11-17): the B-2 runs its jammer inside the SA-6's ring, so it plans with the
    # jammed ring (10,537 ft; 12,456 with the doors open), and says so; the F-117 has no jammer.
    for label, run, want in (("B-2", b2, (STEALTH_RING_FT, B2_JAMMED_RING_FT, "yes")),
                             ("F-117", f117, (STEALTH_RING_FT, STEALTH_RING_FT, "no"))):
        rings = site_rings(run, "SA-6")
        if not rings:
            problems.append(f"{label}: no SITERING line for the SA-6")
        elif abs(rings[0][0] - want[0]) > 1 or abs(rings[0][1] - want[1]) > 50 or rings[0][2] != want[2]:
            problems.append(f"{label}: SA-6 ring {rings[0]}, want {want}")
    near = site_pass(b2, "SA-6")
    if not near >= B2_JAMMED_RING_FT:
        problems.append(f"B-2: came {near} ft from the SA-6, inside the {B2_JAMMED_RING_FT:.0f} ft ring it plans with")
    for f in b2.of("BAY"):
        if f.get("state") == "open" and not number(f.get("sam_ft")) >= B2_JAMMED_BAY_RING_FT:
            problems.append(f"B-2: opened its doors {f.get('sam_ft')} ft from the SA-6, inside {B2_JAMMED_BAY_RING_FT:.0f} ft")
    # Update FOLLOW-THROUGH (0.2.3, John 2026-12-27): the F-117 no longer flies its exit straight on over the target
    # and the site (1,303 ft from it before); it watches its Maverick land from a circle outside the ring it plans
    # with and then goes home. It must still not be lost (above).
    if not site_pass(f117, "SA-6") >= STEALTH_RING_FT:
        problems.append(f"F-117: came {site_pass(f117, 'SA-6')} ft from the SA-6, inside the {STEALTH_RING_FT:.0f} ft ring it plans with")
    for label, run in (("B-52", b52), ("F-15E", f15e)):
        if run.of("PLAN"):
            problems.append(f"{label}: made a stand-off plan under a full-size SA-6 ring")
        if run.of("RELEASE"):
            problems.append(f"{label}: released inside the SA-6's ring")
        if not site_pass(run, "SA-6") >= 20_000:
            problems.append(f"{label}: came {site_pass(run, 'SA-6')} ft from the SA-6, want 20,000 or more")
        # SA6-ABORT: the target is defended, said on the radio before the SA-6's first launch.
        sa6 = next((f.get("id") for f in run.of("SITE") if f.get("name") == "SA-6"), None)
        shots = [number(f.get("t")) for f in run.of("SHOT") if f.get("site") == sa6]
        calls = run.of("THREAT")
        if not calls:
            problems.append(f"{label}: no threat call, want 'target defended, RTB' on the SA-6")
        elif calls[0].get("decision") != "threat_home" or calls[0].get("ring") != sa6:
            problems.append(f"{label}: first threat call {calls[0]}, want threat_home on the SA-6 ({sa6})")
        elif shots and not number(calls[0].get("t")) <= shots[0]:
            problems.append(f"{label}: called the abort at {calls[0].get('t')} s, after the SA-6's first launch "
                            f"at {shots[0]} s")
    if b52.of("LOST"):
        problems.append("B-52: lost after it aborted")
    return problems


def stealth_bay_problems(output: str) -> list[str]:
    """`ai-strike-stealth-b2-bay`: an AI B-2 with an AGM-65G in its bay, an SA-6 8,000 ft short of the
    target on its line in. Its usual release (28,289 ft out) is 20,289 ft from the SA-6: outside the
    18,000 ft ring its closed bay makes and inside the 21,596 ft ring its open doors make. It plans its
    release farther out, and opens the doors outside the open-bay ring (a BAY line with `sam_ft`), then
    releases from outside it too, and is not lost.

    Update RADAR-MERGE (2026-11-17): a B-2 with a working jammer now plans with the jammed rings (10,537 ft
    closed, 12,456 open), which no AGM-65G release (28,289 ft out) can sit between with the target covered.
    This run therefore starts with the B-2's ECM failed (`--ecm-failed`, as damage leaves it): no jammer,
    so the clean SAM-3 rings, which its SITERING line shows."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems: list[str] = []
    rings = site_rings(run, "SA-6")
    if not run.of("ECM") or not rings or rings[0] != (STEALTH_RING_FT, STEALTH_RING_FT, "no"):
        problems.append(f"want the ECM failed and the clean 18,000 ft SA-6 ring, got {rings[:1]}")
    plans = run.of("PLAN")
    if not plans:
        problems.append("no stand-off plan")
    elif not max(number(f.get("range_ft")) for f in plans) > 29_500:
        problems.append(f"plans only to {max(number(f.get('range_ft')) for f in plans)} ft: the open-bay ring should push it past 29,500")
    opens = [f for f in run.of("BAY") if f.get("state") == "open"]
    if not opens:
        problems.append("the doors never opened")
    for f in opens:
        if not number(f.get("sam_ft")) >= STEALTH_BAY_RING_FT:
            problems.append(f"the doors opened {f.get('sam_ft')} ft from the SA-6, inside the {STEALTH_BAY_RING_FT:.0f} ft open-bay ring")
    if not run.of("RELEASE"):
        problems.append("no release")
    if run.of("LOST"):
        problems.append("lost to the SA-6")
    if not run.of("KILL"):
        problems.append("did not destroy its target")
    near = site_pass(run, "SA-6")
    if not near >= STEALTH_RING_FT:
        problems.append(f"came {near} ft from the SA-6, inside its {STEALTH_RING_FT:.0f} ft ring")
    return problems


def stealth_control_problems(output: str) -> list[str]:
    """`ai-strike-stealth-control-2s6`: an F-15E (signature 100) with an AGM-65G against a target a
    lone 2S6 covers (24,000 ft reach, a 26,000 ft ring) stands off as before: a plan outside the full
    ring, the release from outside it, never nearer the site than its reach, and is not lost."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems: list[str] = []
    plans = run.of("PLAN")
    if not plans:
        problems.append("no stand-off plan")
    elif not min(number(f.get("range_ft")) for f in plans) >= SA19_FULL_RING_FT:
        problems.append(f"planned a release at {min(number(f.get('range_ft')) for f in plans)} ft, inside the 2S6's full-size ring")
    releases = run.of("RELEASE")
    if not releases:
        problems.append("no release")
    elif not number(releases[0].get("range_ft")) >= SA19_FULL_RING_FT:
        problems.append(f"released {releases[0].get('range_ft')} ft out, inside the 2S6's full-size ring")
    if run.of("LOST"):
        problems.append("lost")
    near = site_pass(run, "2S6")
    if not near >= SA19_FULL_RING_FT - 2_000:
        problems.append(f"came {near} ft from the 2S6, inside its 24,000 ft reach")
    return problems


# RADAR-MERGE (2026-11-17): a jamming aircraft plans each radar's ring at the range that radar burns through its
# own jammer (docs/spec/ai-strike.md, "Update RADAR-MERGE (2026-11-17)"). Against the SA-6 (80,000 ft band,
# 75,000 ft reach) at the worst aspect: the B-52 (signature 100, B52.ECM) and the F-15E (100, F15.ECM) stay
# above the noise out to the whole band, so their ring stays 77,000 ft; the B-1B (40, F18.ECM) is seen only
# to 53,996 ft, a 55,996 ft ring; the B-2 (1, F18.ECM) to 8,537 ft, a 10,537 ft ring (18,000 clean).
JAMMED_RING_FT = {"B-52": 77_000.0, "B-1B": 55_996.0, "F-15E": 77_000.0}
B2_JAMMED_RING_FT = 10_537.0
# The B-2's open-bay ring, jammed: 10,456 + 2,000 (19,596 clean).
B2_JAMMED_BAY_RING_FT = 12_456.0


def site_rings(run: Run, name: str) -> list[tuple[float, float, str]]:
    """The SITERING lines of the run for the site `name`: (clean_ft, ring_ft, jammer)."""
    return [(number(f.get("clean_ft")), number(f.get("ring_ft")), f.get("jammer", ""))
            for f in run.of("SITERING") if f.get("name") == name]


def jammer_ring_problems(output: str) -> list[str]:
    """`ai-strike-jammer-rings`: a B-1B and an F-15E, each with its working jammer, 14 nm from the Ukraine
    column with one SA-6 beyond it. Each reports the SA-6 ring it plans with and the ring it would plan with
    its jammer off (SITERING). The F-15E's echo stays above its jammer's noise out to the SA-6's whole band,
    so its ring is the clean one; the B-1B's is held to the 53,996 ft the SA-6 burns through its jammer at,
    a 55,996 ft ring, well inside the clean one. (The B-52 would keep its ring too, but in this geometry it
    never learns of the SA-6 before it is shot down; a unit test pins its numbers.)"""
    runs = parse_runs(output)
    if len(runs) != 2:
        return [f"expected two strike runs, got {len(runs)}"]
    problems: list[str] = []
    for label, run in zip(("B-1B", "F-15E"), runs):
        rings = site_rings(run, "SA-6")
        if not rings:
            problems.append(f"{label}: no SITERING line for the SA-6")
            continue
        clean, ring, jammer = rings[0]
        if jammer != "yes":
            problems.append(f"{label}: planned without its jammer ({rings[0]})")
        if label == "F-15E" and abs(ring - clean) > 1:
            problems.append(f"F-15E: jammed SA-6 ring {ring:.0f} ft, want the clean {clean:.0f}")
        if label == "B-1B" and not (abs(ring - JAMMED_RING_FT["B-1B"]) <= 50 and ring < clean - 5_000):
            problems.append(f"B-1B: SA-6 ring {ring:.0f} ft (clean {clean:.0f}), want {JAMMED_RING_FT['B-1B']:.0f}")
    return problems


def _runs(skills_and_profiles, miss=True, **extra) -> list[dict]:
    wanted = []
    for skill, profile in skills_and_profiles:
        wanted.append(
            dict(label=f"skill {skill} {profile or 'free'}", profile=profile, skill=skill,
                 miss=MISS_FT_MAX[skill] if miss else None, **extra)
        )
    return wanted


# The plan's bomb coverage: each pass forced once at the middle skill, and every skill on the dive.
BOMB_RUNS = [(2, p) for p in ("straight", "popup", "fasthigh", "dive", "level")] + [(s, "dive") for s in (0, 1, 3)]


# The runs of `ai-wing-ground-order`, in the order they are given.
ORDER_RUNS = [
    dict(label="Alt+E", kind="strike"),
    dict(label="Alt+R", kind="strike"),
    dict(label="Alt+F", kind="strike"),
    dict(label="Alt+W", kind="class", release=False),
    dict(label="refused", kind="refused"),
]

# ST-T2: a rocket's spread and a gun burst's (the middle of the rounds that reach the ground) on
# top of the aim, in place of the bomb's scatter: fitted from the driver runs (rockets 90 to 125 ft
# from a 90 ft aim at skill 2; bursts 85 to 120 ft from 85 to 102 ft aims).
ROCKET_SPREAD_FT = 250.0
GUN_SPREAD_FT = 150.0
# The A-10's strafing target: the column's lighter vehicle (150 hit points; the tanks have 200).
STRAFE_UNIT = "0x50000003"
# Static and moving targets for the lead comparison: the Ukraine column (moving, about 50 ft/s)
# and the Ukraine factory (standing).
LEAD_STEMS = (("QUCOL", True), ("QUFACT", False))


# SAM-2 (2026-11-16, docs/radar.md "Update SAM-2 (2026-11-16)"): an AI aircraft's jammer is on while a hostile
# radar locks it, a radar missile guides on it, or it is inside a hostile radar's clean detection ring
# (`JAMMER ... rings=distance/ring,...`, nautical miles, nearest first), and off otherwise. The review runs
# every quarter second and the rings are read after the tick's surface step, so a switch may lie this far
# past a ring's edge.
JAMMER_RING_SLACK_NM = 0.15


def _rings(line: dict[str, str]) -> list[tuple[float, float]]:
    text = line.get("rings", "none")
    if text == "none":
        return []
    return [(float(d), float(r)) for d, r in (pair.split("/") for pair in text.split(","))]


def b52_jammer_problems(output: str) -> list[str]:
    """`ai-strike-b52-jammer`: an AI B-52 starts outside every SAM ring with its jammer off, switches it on
    only inside a ring (or under a lock or a radar missile), and any switch off happens outside every ring."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    problems = consistency_problems(run, "B-52 jammer")
    lines = run.of("JAMMER")
    if not lines:
        return problems + ["the B-52's jammer never came on"]
    if lines[0].get("state") != "on" or number(lines[0].get("t")) < 1.0:
        problems.append(f"the first JAMMER line is {lines[0]}, want the jammer coming on after the start")
    for line in lines:
        rings = _rings(line)
        inside = any(d <= r + JAMMER_RING_SLACK_NM for d, r in rings)
        outside = all(d > r - JAMMER_RING_SLACK_NM for d, r in rings)
        cued = line.get("locked") == "yes" or line.get("guided") == "yes"
        if line.get("state") == "on" and line.get("threat") == "yes" and not inside:
            problems.append(f"t={line.get('t')}: on for a threat ring with none reached ({line.get('rings')})")
        if line.get("state") == "on" and line.get("threat") != "yes" and not cued:
            problems.append(f"t={line.get('t')}: on with no cue")
        if line.get("state") == "off" and not outside:
            problems.append(f"t={line.get('t')}: off inside a ring ({line.get('rings')})")
    return problems


def bank_swings(steers: list[dict[str, str]], beyond: float = 10.0) -> int:
    """How often the bank swung from beyond `beyond` degrees one way to beyond it the other: one
    S-turn leg each."""
    swings, side = 0, 0
    for steer in steers:
        bank = number(steer.get("bank"))
        now = 1 if bank > beyond else -1 if bank < -beyond else 0
        if now and side and now != side:
            swings += 1
        if now:
            side = now
    return swings


def lineup_check(max_swings: int, release: bool) -> Callable[[str], list[str]]:
    """LINEUP (2026-12-21): the run's `--steer-trace` before its first release (all of it when it
    has none) swings its bank across from beyond 10 degrees one way to beyond 10 the other at most
    `max_swings` times; with `release`, it releases on its first pass."""

    def check(output: str) -> list[str]:
        runs = parse_runs(output)
        if len(runs) != 1:
            return [f"expected one strike run, got {len(runs)}"]
        run = runs[0]
        first = run.first("RELEASE")
        until = number(first.get("t")) if first else math.inf
        steers = [s for s in run.of("STEER") if s.get("activity") == "Attacking" and number(s.get("t")) < until]
        problems = []
        if not steers:
            problems.append("no steering trace before the release")
        swings = bank_swings(steers)
        if swings > max_swings:
            problems.append(f"the line-up swung its bank across {swings} times, want at most {max_swings}")
        if release and (first is None or first.get("pass") != "1"):
            problems.append(f"no release on the first pass ({first.get('pass') if first else 'none'})")
        return problems

    return check


def flat_turn_problems(output: str) -> list[str]:
    """Flat rudder turns (T.O.R.E, John, 2026-12-21): a level bomb run's last
    FLAT_TURN_LAST_S seconds before its first release, released on the first pass, hold the bank
    within FLAT_TURN_MAX_BANK_DEG and steer on the pedal (at least FLAT_TURN_MIN_PEDAL)."""
    runs = parse_runs(output)
    if len(runs) != 1:
        return [f"expected one strike run, got {len(runs)}"]
    run = runs[0]
    first = run.first("RELEASE")
    if first is None or first.get("pass") != "1":
        return [f"no release on the first pass ({first.get('pass') if first else 'none'})"]
    until = number(first.get("t"))
    steers = [s for s in run.of("STEER")
              if s.get("activity") == "Attacking" and until - FLAT_TURN_LAST_S <= number(s.get("t")) < until]
    if not steers:
        return ["no steering trace before the release"]
    problems = []
    bank = max(abs(number(s.get("bank"))) for s in steers)
    if bank > FLAT_TURN_MAX_BANK_DEG:
        problems.append(f"banked {bank:.1f} degrees in the last {FLAT_TURN_LAST_S:.0f} s, want at most "
                        f"{FLAT_TURN_MAX_BANK_DEG}")
    pedal = max(abs(number(s.get("yaw", "0"))) for s in steers)
    if pedal < FLAT_TURN_MIN_PEDAL:
        problems.append(f"the most pedal in the last {FLAT_TURN_LAST_S:.0f} s was {pedal:.3f}, want at least "
                        f"{FLAT_TURN_MIN_PEDAL}")
    return problems


def light_rudder_problems(gun: bool) -> Callable[[str], list[str]]:
    """Light rudder (T.O.R.E, John, 2026-12-21): the run releases on its first pass and steers on the
    pedal (at least LIGHT_RUDDER_MIN_PEDAL). A gun run (`gun`) from LIGHT_RUDDER_LEAD_S seconds before
    its first burst to its last: its bank stays within LIGHT_RUDDER_GUN_MAX_BANK_DEG, never swinging
    across 5 degrees each way, and the target is hurt. Otherwise the pedal is read on the attack
    before the first release and the bank in the last LIGHT_RUDDER_LAST_S seconds before it stays
    within LIGHT_RUDDER_ROCKET_MAX_BANK_DEG."""

    def check(output: str) -> list[str]:
        runs = parse_runs(output)
        if len(runs) != 1:
            return [f"expected one strike run, got {len(runs)}"]
        run = runs[0]
        releases = run.times("RELEASE")
        first = run.first("RELEASE")
        if first is None or first.get("pass") != "1":
            return [f"no release on the first pass ({first.get('pass') if first else 'none'})"]
        attack = [st for st in run.of("STEER") if st.get("activity") == "Attacking"]
        if gun:
            pedalled = held = [st for st in attack
                               if releases[0] - LIGHT_RUDDER_LEAD_S <= number(st.get("t")) < releases[-1]]
            most_bank = LIGHT_RUDDER_GUN_MAX_BANK_DEG
        else:
            pedalled = [st for st in attack if number(st.get("t")) < releases[0]]
            held = [st for st in pedalled if number(st.get("t")) >= releases[0] - LIGHT_RUDDER_LAST_S]
            most_bank = LIGHT_RUDDER_ROCKET_MAX_BANK_DEG
        if not held:
            return ["no steering trace before the release"]
        problems = []
        pedal = max(abs(number(st.get("yaw", "0"))) for st in pedalled)
        if pedal < LIGHT_RUDDER_MIN_PEDAL:
            problems.append(f"the most pedal was {pedal:.3f}, want at least {LIGHT_RUDDER_MIN_PEDAL}")
        bank = max(abs(number(st.get("bank"))) for st in held)
        if bank > most_bank:
            problems.append(f"banked {bank:.1f} degrees, want at most {most_bank}")
        if gun:
            swings = bank_swings(held, 5.0)
            if swings:
                problems.append(f"the bank swung across 5 degrees each way {swings} times while tracking")
            if not _target_hurt(run):
                problems.append(f"the target is unhurt ({run.summary.get('target_hp')})")
        return problems

    return check


def level_wind_problems(calm: str, windy: str) -> list[str]:
    """Compare the same eight-store level pass with and without a crosswind."""
    medians = []
    for label, output, east in (("calm", calm, 0), ("wind", windy, 20)):
        runs = parse_runs(output)
        if len(runs) != 1:
            return [f"{label}: want one level run, got {len(runs)}"]
        run = runs[0]
        wind = run.first("WIND") or {}
        if number(wind.get("east_fps")) != east:
            return [f"{label}: expected {east} ft/s eastward wind, got {wind}"]
        if (run.first("PROFILE") is None or run.of("PROFILE")[-1].get("name") != "level"
                or len(run.of("RELEASE")) != 8 or run.of("LOST")):
            return [f"{label}: expected a surviving level pass with eight releases"]
        misses = [number(i.get("miss_ft")) for i in run.of("IMPACT")]
        if len(misses) != 8 or not all(math.isfinite(m) and m >= 0 for m in misses):
            return [f"{label}: expected eight measured impacts, got {misses}"]
        medians.append(median(misses))
    # Allow one Experienced aim radius for the different release ticks and scatter draws.
    if abs(medians[1] - medians[0]) > CIRCLE_FT[2]:
        return [f"median miss changed from {medians[0]:.1f} ft in calm to {medians[1]:.1f} ft in wind"]
    return []


def drive_level_wind(d: Drive) -> None:
    def fly(label: str, speed: int) -> str:
        d.env["TORE_WIND"] = f"90,{speed}"
        return d.run(label, [d.app, *d.scenario.args], timeout=450).text()

    for problem in level_wind_problems(fly("calm", 0), fly("wind", 20)):
        d.problem(problem)


def pilot_run(theater: str, stem: str, *rest: str) -> list[str]:
    return ["--a2g-run", theater, stem, "--pilot", "ai", *rest]


def scenarios() -> list[Scenario]:
    qucol = ["--aircraft", "a4e", "--load", "MK82", "--seconds", "60"]
    smoke = pilot_run("UKR", "QUCOL", *qucol)
    hand = ["--aircraft", "a4e", "--load", "MK82", "--handback", "30", "--mode", "lvl", "--altitude", "5000",
            "--seconds", "80"]
    bombs = ["--aircraft", "a4e", "--load", "MK82", "--seconds", "120"]

    def forced(skill: int, profile: str, *rest: str, theater: str = "UKR", stem: str = "QUCOL") -> list[str]:
        return pilot_run(theater, stem, *rest, "--skill", str(skill), "--profile", profile)

    # The column, not the TVIET truck park: the park's radar-laid guns (26,200 and 44,250 ft
    # reach) shoot an A-4E down within 25 s at 5,000 ft whatever it flies.
    bomb_args = [forced(s, p, *bombs) for s, p in BOMB_RUNS]
    # The straight rocket run at two skills (the pop-up and dive have their own ST-T2 scenarios).
    # Not the Ace: on a short straight run its 10 m circle is rarely met before the run ends.
    rocket_runs = [(1, "straight"), (2, "straight")]
    rockets = ["--aircraft", "a4e", "--load", "LAU61", "--seconds", "120"]
    maverick = ["--aircraft", "a10", "--load", "AGM65G", "--seconds", "120"]
    # Helicopters (slice ST-F) start 4 nm out at 1,500 ft and 120 kt. The AT-2 is judged by the
    # target; the rockets by their miss, like a fighter's. The stand-off attack (flown under SAMs) is
    # forced on a quiet column: the column's SAMs bring a helicopter down before it can show it.
    heli = ["--altitude", "1500", "--speed", "120", "--seconds", "150"]
    at2 = ["--aircraft", "mi24", "--load", "AT2", *heli]
    heli_rockets = ["--aircraft", "ah64", "--load", "LAU61", *heli]
    heli_rockets_out = [*heli_rockets, "--seconds", "300", "--follow-egress"]
    # Light SAMs with the layout of surface seed 16 (an SA-14 team 12,100 ft from the Mi-24's start):
    # ai-strike-heli-defended, "mi24 ambushed by the SA-14 it starts inside". Seed 19, ST-H's layout,
    # holds a SAM that out-ranges the AT-2: since slice H4 the helicopter holds off there
    # (ai-strike-heli-defended).
    sams16 = ["--defenses", "0", "1", "--surface-seed", "16"]
    sams19 = ["--defenses", "0", "1", "--surface-seed", "19"]
    heli_runs = [
        (pilot_run("UKR", "QUCOL", *at2, "--skill", "2"),
         dict(label="mi24 at2 popup", profile="popup", skill=2, miss=None, hit=True)),
        # The rocket runs follow the helicopter out (slice HF1): it turns away from the column and
        # masks low; before, it flew on over the column and a site it had not seen shot it down 2 s
        # after the old run end.
        (pilot_run("UKR", "QUCOL", *heli_rockets_out, "--skill", "2"),
         dict(label="ah64 rockets skill 2", profile="popup", skill=2, miss=MISS_FT_MAX[2])),
        (pilot_run("UKR", "QUCOL", *heli_rockets_out, "--skill", "3"),
         dict(label="ah64 rockets skill 3", profile="popup", skill=3, miss=MISS_FT_MAX[3])),
    ]
    # The committed-to-release window (John, 2026-10-28; docs/spec/ai-strike.md "Committed to the
    # release, 5 s"): an A-4E's forced straight Mk 82 pass on the column under medium AAA, surface
    # seed 1. The window opens at t=23.1 to 23.4 and the release follows 4.5 s later; a gun's rounds
    # reach the striker at t=26.6, about 1.1 s before the release, at every skill. Before the window
    # that broke the run 0.2 s before its release (Vladivostok HQ). The control moves the column's
    # nearest ZSU-23 (0x5000000a, 3,660 ft from the target) 14,000 ft south, under the run line: it
    # fires at t=21.7, 1.5 s before the window would open and 6 s before the release, and the run
    # breaks into Defend as it did before the change.
    commit = ["--aircraft", "a4e", "--load", "MK82", "--profile", "straight", "--defenses", "2", "0",
              "--surface-seed", "1"]
    commit_runs = [
        *((pilot_run("UKR", "QUCOL", *commit, "--skill", str(k), "--seconds", "35"),
           dict(label=f"a4e held skill {k}", kind="held")) for k in (2, 0, 3)),
        (pilot_run("UKR", "QUCOL", *commit, "--skill", "2", "--seconds", "30",
                   "--place-site", "0x5000000a,180,14000"),
         dict(label="a4e breaks before the window", kind="breaks")),
    ]
    # The helicopter's defence (slice ST-H) and threat awareness (slice H4, John's rule of
    # 2026-10-12): the AI picks its own pass; a known SAM or gun ring it does not fly into (it attacks
    # from outside every ring, or holds off up to 3 minutes for SEAD, then switches targets or goes
    # home); a threat it did not know gets the break, then it leaves that ring and resumes once the
    # threat is quiet. Every run lives. The switch to another target outside the rings is the unit
    # tests' (no driver layout has a second target outside every ring).
    sams = ["--defenses", "0", "1"]

    def ambush_site(site: str) -> list[str]:
        """The ambusher's layout (2026-10-29): the shoulder-fired team `site` 7,000 ft south-south-west
        of the target (bearing 190), destroyed 4 s after its first launch. The game hides the team: the
        helicopter spots it only within 3,000 to 4,000 ft by its skill, or once it launches."""
        return ["--place-site", f"{site},190,7000", "--sead-site", site, "--sead-after-shot", "4"]

    defended_runs = [
        # Heavy AAA on the column (before H4 the Mi-24 flew the pop-up through it and was lost). Until
        # 2026-10-29 it fired from a point off the straight line and guided its AT-2 on into the 9,500 ft
        # ring of the column's ZSU-23 3,660 ft from the tank. Since the stand-off's advance is the AT-2's
        # flight at its speed and its range search reaches the AT-2's reliable 14,500 ft (John,
        # 2026-10-29), every firing point planned on the tank's place was spoiled within seconds as the
        # column drove on among the guns, which stand still (it does not drive with them: every gun of
        # `--defenses` stands; the column's nine tanks are its only movers), and it held off at 113 s.
        # Since the move-ahead ambush (John, 2026-10-29) it plans on where the tank will be: from 1 s it
        # sets up west of the road; the column turns south-east at about 62 s, which spoils that plan;
        # it plans again on the new course and fires at about 86 s from 13,900 ft, its advance outside
        # every gun ring it knows, and the AT-2 hurts the tank (120 of 200). Its exit turn takes it up to
        # about 960 ft into the 2,000 ft margin of a ZSU-23's ring, never into a gun's reach. No hold-off
        # is called.
        (pilot_run("UKR", "QUCOL", *at2, "--skill", "1", "--defenses", "3", "0"),
         dict(label="mi24 under heavy AAA", profile="standoff", no_decisions=True, ahead=True, release=True,
              hurt=True, outside_reach=True)),
        # Light AAA at the factory: it sets out on the pop-up, learns of a ZSU-23 near the factory 20 s
        # in and, its ring covering the factory, gives the pop-up up for a stand-off from outside the
        # ring ("not pressed through"). Until 0.2.2 it flew the pop-up on into the guns and was lost
        # guiding the energy rules' slower AT-2; the faster one had hidden it. The gun stood 2,650 ft
        # from the factory; since the stand-off's advance is the AT-2's flight (John, 2026-10-29) no
        # firing point leaves room for it outside that ring, so the run moves the gun 4,500 ft north of
        # the factory, where the stand-off still clears it.
        (pilot_run("UKR", "QUFACT", *at2, "--skill", "1", "--defenses", "1", "0",
                   "--place-site", "0x5000000c,0,4500"),
         dict(label="mi24 under light AAA at the factory", profile="standoff", release=True, kill=True)),
        # A SAM that out-ranges the AT-2 (the open ST-H question): hold off, then home.
        (pilot_run("UKR", "QUCOL", *at2, "--skill", "2", *sams19, "--seconds", "240"),
         dict(label="mi24 under a SAM that out-ranges the AT-2", decisions=["hold_off", "home"],
              no_release=True)),
        # An SA-14 on the target (0x50000009, 2,935 ft from the tank): hold off, then home, no release.
        # Since the game hides shoulder-fired teams and the move-ahead ambush (John, 2026-10-29) both
        # SA-14 teams of the seed are hidden, so the way there is an ambush and an attack: the team on
        # the target launches at 29 s from 15,900 ft (`SHOT ... known=no`), its launch gives it away, the
        # helicopter holds off its ring (`threat_hold_off`) and breaks the round (`threat_leave`, the
        # team known only by that launch) and takes one hit. The column drives out from under that
        # ring, and at 198 s, 11 s before the three minutes run out, a move-ahead shot from 14,500 ft
        # stands clear of it (`threat_resume`, an AHEAD line, 8,800 ft or more outside the team's
        # reach). On the way the seed's other hidden SA-14 team (0x5000000d), 16,500 ft off, launches
        # at 204 s (`known=no`): it holds off again, leaves that ambush and, with nothing clear of the
        # two rings when that hold's three minutes run out, goes home at 385 s without firing.
        (pilot_run("UKR", "QUCOL", *at2, "--skill", "2", *sams, "--surface-seed", "4", "--seconds", "400"),
         dict(label="mi24 holds off then goes home",
              decisions=["hold_off", "leave", "resume", "hold_off", "leave", "home"], ahead=True,
              no_release=True, unknown_shooter=True)),
        # The same with SEAD killing the sites a minute in: it resumes and fires.
        (pilot_run("UKR", "QUCOL", *at2, "--skill", "2", *sams, "--surface-seed", "4", "--seconds", "240",
                   "--sead-at", "60"),
         dict(label="mi24 resumes after SEAD", decisions=["hold_off", "resume"], sead=True, release=True,
              hurt=True)),
        # An ambush by a site it had not seen (slice H4's rule; restored in slice HF1, John
        # 2026-10-13; a new layout for John's rules of 2026-10-29, when `threat_leave` came to mean a
        # shot from an unknown site). A lone SA-7 of seed 7 (an SA-14 of seed 8, at skill 3, in the
        # second run) stands 7,000 ft south-south-west of the factory. Since 2026-10-29 the game hides a
        # shoulder-fired team (John): the helicopter's eye spots it only within 3,500 ft (skill 2;
        # 4,000 ft at skill 3), not 19,968 ft, and its launch gives it away. Before, the runs needed the
        # driver's `--site-sight` stand-in: terrain cannot hide a site here, because a site needs about
        # 20 s of clear line before its first launch and the eye lists it within 6 s of the line
        # opening. The site launches at the helicopter 10,900 ft away on its way in (`SHOT ... known=no`),
        # it breaks (`threat_leave`), takes the first round's hit, leaves the ambush ring, holds off and
        # resumes once the ring has been quiet a minute; the factory dies to the shot after the resume.
        # The SEAD stand-in destroys the site 4 s after its first launch (`--sead-after-shot`): its
        # second round, 10 s later, would hit too, take the helicopter below half its hit points and
        # send it home. The margins are in docs/spec/ai-strike.md, "The ambush layout of 2026-10-29".
        (pilot_run("UKR", "QUFACT", *at2, "--skill", "2", *sams, "--surface-seed", "7", "--seconds", "400",
                   "--follow-threat", *ambush_site("0x5000000f")),
         dict(label="mi24 ambushed by an SA-7", decisions=["leave", "resume"], breaks=2, release=True, kill=True,
              unknown_shooter=True)),
        (pilot_run("UKR", "QUFACT", *at2, "--skill", "3", *sams, "--surface-seed", "8", "--seconds", "400",
                   "--follow-threat", *ambush_site("0x5000000e")),
         dict(label="mi24 ambushed by an SA-14", decisions=["leave", "resume"], breaks=2, release=True, kill=True,
              unknown_shooter=True)),
        # From 4 nm at 200 ft on seed 1 the AI once chose the stand-off under the SAMs and turned
        # away at once; since a line out of a ring must lead straight out it holds off from the
        # start (no pass is named), with the same decisions.
        (pilot_run("UKR", "QUCOL", "--aircraft", "mi24", "--load", "AT2", "--altitude", "200", "--from", "4",
                   "--speed", "120", "--seconds", "200", "--skill", "2", *sams, "--surface-seed", "1"),
         dict(label="mi24 holds off the SAMs it would stand off under",
              decisions=["hold_off", "home"], no_release=True)),
        # Surface seed 16: the Mi-24 starts 12,100 ft from an SA-14 team, inside its ring. Until 0.2.2 it
        # flew the pop-up through the warnings and broke (slice ST-H); then, knowing the SA-14 from the
        # start, it flew the stand-off from outside the ring and hurt the tank (ai-strike-heli, "mi24 at2
        # under SAMs it starts inside"). Since the game hides shoulder-fired teams (John, 2026-10-29) it
        # does not know the team: the team launches 20 s in (`SHOT ... known=no`), the helicopter
        # breaks and leaves (`threat_leave`), the launch gives the team away, its second round 10 s
        # later is a known site's shot (`known=yes`), both rounds hit and it goes home without firing.
        # The line out of a ring it knows is the unit tests' (helicopter_threat_tests).
        (pilot_run("UKR", "QUCOL", *at2, "--skill", "2", *sams16),
         dict(label="mi24 ambushed by the SA-14 it starts inside", decisions=["leave"], breaks=2,
              no_release=True, unknown_shooter=True)),
    ]
    # The AC-130 (slice ST-F) on the moving armoured column: the TVIET truck park's radar-laid guns
    # (26,200 and 44,250 ft reach) shoot it down on its way in, so the quiet column it is.
    gunship_skills = (0, 2, 3)
    gunship = ["--aircraft", "ac130", "--load", "C_25.JT", "--altitude", "6000", "--speed", "220",
               "--from", "3", "--seconds", "240"]
    gunship_args = [pilot_run("UKR", "QUCOL", *gunship, "--skill", str(k)) for k in gunship_skills]
    jdam = ["--aircraft", "f16c", "--load", "GBU30", "--station", "2", "--count", "2", "--seconds", "120"]
    column = ["--aircraft", "a4e", "--load", "MK82", "--order-at", "3", "--seconds", "90"]
    order_args = {
        "engage-my-target": pilot_run("UKR", "QUCOL", *column, "--order", "engage-my-target"),
        "engage-from-formation": pilot_run("UKR", "QUCOL", *column, "--order", "engage-from-formation"),
        "engage-ir-laser": pilot_run("UKR", "QUFACT", "--aircraft", "f16c", "--load", "GBU30", "--station", "2",
                                     "--count", "2", "--order-at", "3", "--seconds", "90",
                                     "--order", "engage-ir-laser"),
        # The heavily defended column: the lead designates a SAM (the nearest one its radar lists), and the
        # wingman is given every one of its class. The defences may bring the wingman down.
        "engage-class": pilot_run("UKR", "QUCOL", "--defenses", "3", "3", "--aircraft", "a4e", "--load", "MK82",
                                  "--order-at", "3", "--seconds", "60", "--order", "engage-class"),
        "refused": pilot_run("UKR", "QUCOL", "--aircraft", "f14", "--station", "0", "--load", "AIM9M",
                             "--order-at", "3", "--seconds", "30", "--order", "engage-my-target"),
    }
    lase_args = pilot_run("UKR", "QUFACT", "--aircraft", "f16c", "--load", "GBU30", "--station", "2",
                          "--count", "2", "--order-at", "3", "--seconds", "60", "--order", "lase-my-target")
    # The lasing runs: a GBU-10 from 15,000 ft at 480 kt for the pod (an F-16C's Pave Spike), from
    # 8,000 ft at 400 kt for the cone (an Su-25's built-in designator).
    gbu10 = ["--load", "GBU10", "--station", "2", "--count", "2"]
    laser_pod = pilot_run("UKR", "QUCOL", "--aircraft", "f16c", *gbu10, "--altitude", "15000", "--speed", "480",
                          "--from", "6", "--seconds", "200", "--skill", "2")
    laser_cone = pilot_run("UKR", "QUCOL", "--aircraft", "su25", *gbu10, "--altitude", "8000", "--speed", "400",
                           "--from", "6", "--seconds", "200", "--skill", "2")
    # A player's F/A-18D drops on an AI F-16C's spot; an AI F-14 with a GBU-10 and no designator
    # drops on a player's F-16C's spot; with nobody lasing it chooses not to.
    ai_lases = ["--a2g-run", "UKR", "QUCOL", "--attack", "laser", "--aircraft", "f18", *gbu10, "--altitude", "12000",
                "--speed", "450", "--from", "6", "--seconds", "120", "--buddy", "f16c", "--buddy-ai"]
    ai_drops = pilot_run("UKR", "QUCOL", "--aircraft", "f14", *gbu10, "--altitude", "12000", "--speed", "450",
                         "--from", "6", "--seconds", "150", "--skill", "2", "--buddy", "f16c")
    ai_waits = pilot_run("UKR", "QUCOL", "--aircraft", "f14", *gbu10, "--altitude", "12000", "--speed", "450",
                         "--from", "6", "--seconds", "100", "--skill", "2", "--choose-store")
    a4e_bombs = ["--aircraft", "a4e", "--load", "MK82"]

    def run_list(entries):
        """(args, want) pairs to (first args, then steps, wants)."""
        return entries[0][0], [Step(a, timeout=400) for a, _ in entries[1:]], [w for _, w in entries]

    def want(skill, profile, **extra):
        label = extra.pop("label", f"skill {skill} {profile}")
        return dict(label=label, profile=profile, skill=skill, miss=MISS_FT_MAX[skill], **extra)

    steep = [(forced(s, "dive", *a4e_bombs, "--seconds", "150"),
              want(s, "dive", min_dive=45, min_alt=FLOOR_CLEAR_FT, moving=True)) for s in SKILLS]
    strafe = [(pilot_run("UKR", "QUCOL", "--unit", STRAFE_UNIT, "--aircraft", "a10", "--load", "GAU8",
                         "--seconds", "90", "--skill", str(s), "--profile", "strafe"),
               want(s, "strafe", spread=GUN_SPREAD_FT, bursts=3, no_egress=True, may_lose=True,
                    max_alt=4000, damaged=True)) for s in SKILLS]
    rockets_popup = [(forced(2, "popup", *rockets), want(2, "popup", spread=ROCKET_SPREAD_FT, no_egress=True))]
    rockets_dive = [(forced(2, "dive", *rockets), want(2, "dive", spread=ROCKET_SPREAD_FT, no_egress=True))]
    snakeye = [(forced(s, "laydown", "--aircraft", "a4e", "--load", "MK82HD", "--seconds", "120"),
                want(s, "laydown", max_alt=1000, moving=True)) for s in (1, 2)]
    heavy = [(pilot_run("UKR", "QUFACT", "--aircraft", "c130", "--load", "MK82", "--station", "0", "--count", "8",
                        "--mission-altitude", "10000", "--altitude", "7000", "--speed", "250", "--from", "8",
                        "--seconds", "360", "--skill", "2", "--profile", "level"),
              want(2, "level", min_alt=9500, moving=False, stick=True,
                   label="heavy level from the 10,000 ft mission height"))]
    offsets = [(forced(2, p, *a4e_bombs, "--offset", str(off), "--seconds", "150"),
                want(2, p, first_pass=True, label=f"{p} {off} ft off the line"))
               for p in ("level", "dive") for off in (1000, 3000)]

    def lead_runs(profile):
        return [(pilot_run("UKR", stem, *a4e_bombs, "--seconds", "240", "--skill", str(s), "--profile", profile),
                 want(s, profile, moving=moving, label=f"skill {s} {profile} {stem} {'moving' if moving else 'static'}"))
                for stem, moving in LEAD_STEMS for s in SKILLS]

    maneuvers = [
        ("ai-strike-dive-steep", steep, 900,
         "An A-4E's Mk 82 dive at every skill: rolled inverted onto a dive steeper than 45 degrees (retail's "
         "roll-in), released above the 3,000 ft floor with a lead on the moving column, within the circle."),
        ("ai-strike-strafe", strafe, 900,
         "An A-10's GAU-8 gun run on the column's lighter vehicle at every skill: shallow dive, each burst "
         "opens on its own seeded offset inside the circle (or the ring) and its rounds walk onto the target "
         "over the skill's walk-in time, the bursts' middle within the circle plus the gun's spread, break-off "
         "low; the 150 hit point vehicle is hit and hurt at every skill (the walk-in's rounds, John, 2026-10-12)."),
        ("ai-strike-rockets-popup", rockets_popup, 600,
         "An A-4E's LAU-61 pop-up at skill 2: the pull, the roll-in onto the column, rockets on the cue."),
        ("ai-strike-rockets-dive", rockets_dive, 600,
         "An A-4E's LAU-61 dive at skill 2 from 6,000 ft, rockets on the cue."),
        ("ai-strike-snakeye", snakeye, 600,
         "An A-4E's Mk 82 Snakeye laydown at skills 1 and 2: down to the low level height that clears the "
         "fuze and the fragments (under 1,000 ft), released level with a lead on the column."),
        ("ai-strike-heavy-level", heavy, 900,
         "A C-130 with a bay of Mk 82 on the factory: its release floor is the 10,000 ft Quick Mission "
         "altitude, not the 5,000 ft base. B2-9 (2026-11-15): its eight bombs now leave as a stick."),
        ("ai-strike-offset", offsets, 900,
         "Level and dive Mk 82 passes starting 1,000 and 3,000 ft off the attack line: the sideways law lays "
         "the track on the aim and releases on the first pass."),
        ("ai-strike-lead-dive", lead_runs("dive"), 1200,
         "John's comparison: the same A-4E Mk 82 dive on the moving column and the standing factory at every "
         "skill; the moving target is led, the standing one not, both within the circle."),
        ("ai-strike-lead-level", lead_runs("level"), 1200,
         "The same comparison for the level run."),
    ]
    extra = []
    for name, entries, timeout, notes in maneuvers:
        first, steps, wants = run_list(entries)
        extra.append(Scenario(name=name, lane="flight", args=first, timeout=timeout, then=steps,
                              check=lambda out, wants=wants: strike_problems(out, wants), notes=notes))
    extra.append(Scenario(
        name="ai-strike-level-wind", lane="flight", args=heavy[0][0], timeout=900, driver=drive_level_wind,
        notes="The same C-130 level stick in calm and a 20 ft/s crosswind. Median misses must stay "
              "within one Experienced aim radius of each other.",
    ))
    # B2-9: the first heavy bomber with its own bays (docs/formats/aircraft-variety.md, "B-2 ordnance,
    # missions, multiplayer and replay").
    extra.append(Scenario(
        name="ai-strike-b2-stick", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b2", "--load", "MK82", "--altitude", "20000", "--from", "12",
                       "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=b2_stick_problems,
        notes="An AI B-2 (a Heavy) on the column at 20,000 ft, 12 nm out: a stick of eight Mk 82 from the left "
              "bay's grid, 0.25 s apart, from the grid's own first eight places (front row, bottom tier, "
              "outermost first), then egress. Doors stay shut for the AI's release (coordinator decision).",
    ))
    # LINEUP (2026-12-21): John's wavy line-up. A pointed cue's miss was divided by the cue's range, so
    # far short of the aim the track turned several times too far and swung from side to side.
    extra.append(Scenario(
        name="ai-strike-lineup-climb", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b2", "--load", "MK82", "--altitude", "4000", "--speed", "260",
                       "--from", "14", "--seconds", "180", "--steer-trace"),
        timeout=600, expect=[r"STEER", r"RELEASE"], check=lineup_check(max_swings=LINEUP_CLIMB_SWINGS, release=True),
        notes="John's replay of 2026-12-19: an AI B-2 climbing from 4,000 ft at 260 kt toward the column 14 nm "
              "out. The far-thrown cue's pointing no longer S-turns it: before LINEUP the bank swung across "
              "20 times before the release at 45 to 55 degrees on full aileron, and now not at all. It releases "
              "on its first pass at about 157 s at 10,000 ft, before and after LINEUP.",
    ))
    extra.append(Scenario(
        name="ai-strike-lineup-level", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b52", "--load", "MK82", "--station", "2", "--count", "9",
                       "--altitude", "20000", "--from", "12", "--seconds", "120", "--offset", "30000",
                       "--steer-trace"),
        timeout=600, expect=[r"STEER", r"RELEASE"], check=lineup_check(max_swings=LINEUP_LEVEL_SWINGS, release=True),
        notes="An AI B-52 level run at 20,000 ft starting 30,000 ft off the attack line: one smooth capture onto "
              "the line with no S-turns, and the release on the first pass.",
    ))
    # Flat rudder turns (T.O.R.E, John, 2026-12-21): a committed level bomb run makes its fine
    # corrections on the rudder with the wings level.
    extra.append(Scenario(
        name="ai-strike-flat-rudder", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b52", "--load", "MK82", "--station", "2", "--count", "9",
                       "--altitude", "20000", "--from", "12", "--seconds", "100", "--offset", "5000",
                       "--steer-trace"),
        timeout=600, expect=[r"STEER", r"RELEASE"], check=flat_turn_problems,
        notes="An AI B-52 level Mk 82 run at 20,000 ft, 12 nm out and 5,000 ft off the line. About 8 s before "
              "the release the moving column's aim jumps about 300 ft across: before the flat turns the B-52 "
              "banked 25 degrees for it, now it yaws onto the line on the rudder with the wings within a "
              "quarter of a degree of level, and releases on the first pass.",
    ))
    # Light rudder (T.O.R.E, John, 2026-12-21: "yes lightly, and within reason"): the other attack runs'
    # fine corrections use half the pedal.
    extra.append(Scenario(
        name="ai-strike-rudder-strafe", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--unit", STRAFE_UNIT, "--aircraft", "a10", "--load", "GAU8",
                       "--seconds", "90", "--skill", "2", "--profile", "strafe", "--steer-trace"),
        timeout=600, expect=[r"STEER", r"RELEASE", r"IMPACT"], check=light_rudder_problems(gun=True),
        notes="An AI A-10's GAU-8 gun run on the column's lighter vehicle at skill 2. Its tracking trims the "
              "last degree on the rudder: before, the roll and pull weaved the bank across 5 degrees each "
              "way three times, up to 15 degrees, while the bursts walked on; now the bank stays within "
              "1 degree with no swing, and the vehicle is hurt as before (killed since the rudder).",
    ))
    extra.append(Scenario(
        name="ai-strike-rudder-rockets", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "a4e", "--load", "LAU61", "--seconds", "120", "--skill", "2",
                       "--profile", "straight", "--offset", "1500", "--steer-trace"),
        timeout=600, expect=[r"STEER", r"RELEASE"], check=light_rudder_problems(gun=False),
        notes="An AI A-4E's straight LAU-61 run at skill 2, starting 1,500 ft off the attack line. Before the "
              "light rudder its cue never settled into the circle and it fired nothing; now the rudder "
              "damps its capture of the line, its wings are within half a degree of level in the last 6 s "
              "and it fires on its first pass.",
    ))
    # T26-6: the Tu-26's belly bay (T26-5) with its own grid; the AI's cells are the human's.
    extra.append(Scenario(
        name="ai-strike-tu26-stick", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "tu26", "--load", "MK82", "--station", "4", "--count", "8",
                       "--altitude", "20000", "--from", "12", "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=tu26_stick_problems,
        notes="An AI Tu-26 (a Heavy) on the column at 20,000 ft, 12 nm out: a stick of eight Mk 82 from the belly "
              "bay's grid (loaded into the bay row, station 4), 0.25 s apart, from the grid's own eight places, "
              "the same cells a human's trigger uses (`a2g-release-origin-tu26`), then egress.",
    ))
    # T26-9: the glove pylons, the Quick Mission wing and the anti-ship strike.
    extra.append(Scenario(
        name="ai-strike-tu26-pylon", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "tu26", "--load", "MK82", "--station", "2", "--count", "6",
                       "--altitude", "20000", "--from", "12", "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=tu26_pylon_problems,
        notes="An AI Tu-26 with six Mk 82 on its inner glove row (row 7, station 2): a stick of six leaves 0.25 s "
              "apart from the two gloves, left and right alternating, with the belly doors shut throughout, then "
              "egress.",
    ))
    extra.append(Scenario(
        name="ai-strike-tu26-quick-wing", lane="flight",
        args=pilot_run("UKR", "QUFACT", "--aircraft", "tu26", "--load", "MK82", "--station", "4", "--count", "8",
                       "--quick-wing", "--seconds", "400", "--follow-egress"),
        timeout=900, expect=[r"ROLE", r"RELEASE", r"IMPACT", r"EGRESS"], check=tu26_quick_wing_problems,
        notes="A Quick Mission with the Ukraine factory as the ground target: a Tu-26 wing gets the Strike role from "
              "the mission's bomber-class default, opens its belly doors and drops the stick of eight from the "
              "bay row, then egresses.",
    ))
    extra.append(Scenario(
        name="ai-strike-tu26-antiship", lane="flight",
        args=pilot_run("UKR", "QUSFLT", "--unit", KRIVAK_ID, "--aircraft", "tu26", "--load", "AGM84E",
                       "--station", "2", "--count", "2", "--altitude", "20000", "--from", "15", "--seconds", "60"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"KILL"], check=tu26_antiship_problems,
        notes="An AI Tu-26 with two AGM-84E on its inner glove row, 15 nm from the Ukraine surface fleet at 20,000 "
              "ft: one Harpoon leaves each glove, the doors stay shut, both hit the Krivak and it is destroyed. "
              "The Tu-26's own AS-16 is the T160-9 dependency (no AI release at a ship or a vehicle yet).",
    ))
    extra.append(Scenario(
        name="ai-strike-b1b-stick", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b1b", "--load", "MK82", "--count", "20", "--altitude", "20000",
                       "--from", "12", "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=b1b_stick_problems,
        notes="An AI B-1B (a Heavy) on the column at 20,000 ft, 12 nm out, 20 Mk 82 in its forward bay: a stick of "
              "eight 0.25 s apart from the grid's own first eight places (4 abreast, outermost first, bottom tier "
              "then the next), the cells a human's press leaves from, then egress (B1B-6).",
    ))
    extra.append(Scenario(
        name="ai-strike-b1b-pack", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b1b", "--load", "MK82AIR", "--altitude", "20000",
                       "--from", "12", "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT"], check=b1b_pack_problems,
        notes="An AI B-1B with the default load's seven-packs (four in the forward bay): four packs of seven, the first "
              "bomb of each from the row's own place, doors read open at every release (B1B-6).",
    ))
    # B1B-9 (2026-11-16): the other two bays, and a Quick Mission wing strike (docs/formats/aircraft-variety.md,
    # "B-1B Lancer AI, missions, multiplayer and replay"). The B-1B carries no anti-ship store (the Load
    # Ordnance page admits four unguided bombs), so there is no anti-ship scenario for it.
    extra.append(Scenario(
        name="ai-strike-b1b-mid", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b1b", "--load", "MK82", "--station", "1", "--count", "20",
                       "--altitude", "20000", "--from", "12", "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=b1b_bay_row_problems(1, "B-1B mid bay"),
        notes="An AI B-1B (a Heavy) with 20 Mk 82 in its intermediate bay (row 1): the doors open before the first "
              "bomb, a stick of eight leaves 0.25 s apart from that bay's grid (4 abreast, 19.97 ft forward), the "
              "doors shut after the last, then egress (B1B-9).",
    ))
    extra.append(Scenario(
        name="ai-strike-b1b-aft", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b1b", "--load", "MK82", "--station", "2", "--count", "20",
                       "--altitude", "20000", "--from", "12", "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=b1b_bay_row_problems(2, "B-1B aft bay"),
        notes="An AI B-1B with 20 Mk 82 in its aft bay (row 2, the 15 ft bay behind the wing): the same stick from "
              "that bay's grid (13.03 ft aft of the reference), doors open for it (B1B-9).",
    ))
    extra.append(Scenario(
        name="ai-strike-b1b-quick-wing", lane="flight",
        args=pilot_run("UKR", "QUFACT", "--aircraft", "b1b", "--load", "MK82", "--count", "20",
                       "--quick-wing", "--seconds", "400", "--follow-egress"),
        timeout=900, expect=[r"ROLE", r"RELEASE", r"IMPACT", r"EGRESS"], check=b1b_quick_wing_problems,
        notes="A Quick Mission with the Ukraine factory as the ground target: a B-1B wing gets the Strike role from "
              "the Heavy class's default, opens its doors and drops the stick of eight from its forward bay at the "
              "5,000 ft heavy floor, then egresses (B1B-9).",
    ))
    extra.append(Scenario(
        name="ai-strike-tu160-stick", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "tu160", "--load", "MK82", "--altitude", "20000", "--from", "10",
                       "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=tu160_stick_problems,
        notes="An AI Tu-160 (a Heavy) on the column at 20,000 ft, 10 nm out (12 nm until T160-8, 2026-11-16, see the "
              "Tu-160 flight review): the six Mk 82 of the forward bay leave "
              "from the grid's own places, the same cells a human's release uses (`a2g-release-origin-tu160`), "
              "with the doors open for the release, then egress (T160-6).",
    ))
    # T160-9 (2026-11-16): the Tu-160's bay rows, its AS-16 and the 12 nm start (docs/formats/aircraft-variety.md,
    # "Tu-160 AI, missions, multiplayer and replay").
    extra.append(Scenario(
        name="ai-strike-tu160-stick-12nm", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "tu160", "--load", "MK82", "--altitude", "20000", "--from", "12",
                       "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=tu160_stick_problems,
        notes="The 12 nm start `ai-strike-tu160-stick` lost to the lower corner speed of T160-8, back (T160-9). The "
              "doors were never the cause: the column turns a corner 5 s before this pass releases, the led aim jumps "
              "320 ft sideways and the old cue pointing swung 207 ft past it. A heavy's cue now points with a gain of "
              "0.4 and 3 s of damping, and the six Mk 82 leave with the doors open."))
    extra.append(Scenario(
        name="ai-strike-tu160-stick-12nm-factory", lane="flight",
        args=pilot_run("UKR", "QUFACT", "--aircraft", "tu160", "--load", "MK82", "--altitude", "20000", "--from", "12",
                       "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=tu160_stick_problems,
        notes="The same 12 nm pass over the standing Ukraine factory, which bombed before the cue pointing changed: "
              "the doors open 0.5 s before the first release and the six Mk 82 leave (T160-9)."))
    extra.append(Scenario(
        name="ai-strike-tu160-quick-wing", lane="flight",
        args=pilot_run("UKR", "QUFACT", "--aircraft", "tu160", "--load", "MK82", "--quick-wing", "--quick-wing-load",
                       "--seconds", "600", "--follow-egress"),
        timeout=900, expect=[r"ROLE", r"RELEASE", r"IMPACT", r"EGRESS"], check=tu160_quick_wing_problems,
        notes="A Quick Mission with the Ukraine factory as the ground target: a Tu-160 wing gets the Strike role from the "
              "mission's bomber-class default, starts 7.5 nm out at 5,000 ft at about 570 kt (too fast to line up in "
              "that distance), leaves its first pass to defend, and drops the six Mk 82 of its forward bay at the "
              "5,000 ft heavy floor, then egresses (T160-9). Re-baselined in LINEUP (2026-12-21): the wing's other "
              "Tu-160, no longer S-turning, destroys the factory at 305 s just before this one's stick was due "
              "(324 s before LINEUP), so this one turns to the template's next target and drops the stick there "
              "(515 s); the run is 600 s, not 400."))
    extra.append(Scenario(
        name="ai-strike-tu160-aft", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "tu160", "--load", "MK82", "--station", "1", "--count", "6",
                       "--altitude", "20000", "--from", "10", "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=tu160_aft_problems,
        notes="An AI Tu-160 with six Mk 82 in the aft bay row (station 1): they leave from that row's grid places, "
              "four abreast then two, on the flat belly, with the doors open for them (T160-9)."))
    extra.append(Scenario(
        name="ai-strike-tu160-as16-tank", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "tu160", "--load", "AS16", "--altitude", "20000", "--from", "10",
                       "--seconds", "100"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"KILL"], check=tu160_as16_tank_problems,
        notes="An AI Tu-160 with its AS-16 at 20,000 ft against the column's T-90: one missile leaves the forward bay "
              "from 27,500 ft (the target inside the seeker's 45 degree look-down limit) and kills the tank. Before "
              "T160-9 the AI overflew the target without a shot (`no release`)."))
    extra.append(Scenario(
        name="ai-strike-tu160-antiship", lane="flight",
        args=pilot_run("UKR", "QUSFLT", "--unit", KRIVAK_ID, "--aircraft", "tu160", "--load", "AS16",
                       "--altitude", "20000", "--from", "15", "--seconds", "115"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT"], check=tu160_antiship_problems,
        notes="An AI Tu-160 with its AS-16, 15 nm from the Ukraine surface fleet at 20,000 ft: one missile leaves the "
              "forward bay at 27,500 ft and hits the Krivak (150 of 500 left). The fleet then shoots the Tu-160 down "
              "(about 119 s), so the run stops at 115 s."))
    extra.append(Scenario(
        name="ai-strike-b2-climb", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b2", "--load", "MK82", "--from", "30", "--seconds", "500",
                       "--follow-egress"),
        timeout=900, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=b2_climb_problems,
        notes="An AI B-2 starting at 5,000 ft 30 nm out climbs to its 10,000 ft release floor before it bombs "
              "(at its corner speed, under its level-flight minimum, it sank to the ground before B2-9).",
    ))
    extra.append(Scenario(
        name="ai-strike-b2-paveway", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b2", "--load", "PAVEWA3", "--seconds", "120",
                       "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"KILL", r"EGRESS"], check=b2_paveway_problems,
        notes="An AI B-2's Paveway III (GBU-27) leaves the first place of its left bay's 4 abreast grid and kills "
              "the tank on its own laser spot.",
    ))
    extra.append(Scenario(
        name="ai-strike-su34-origin", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "su34", "--load", "AS14", "--station", "1", "--seconds", "120",
                       "--follow-egress"),
        timeout=900,
        then=[
            Step(pilot_run("UKR", "QUCOL", "--aircraft", "su34", "--load", "AT12", "--station", "2",
                           "--seconds", "120", "--follow-egress"), timeout=600),
            Step(pilot_run("UKR", "QUCOL", "--aircraft", "su34", "--load", "LAU61", "--station", "2",
                           "--seconds", "120", "--follow-egress"), timeout=600),
        ],
        expect=[r"RELEASE", r"ORIGIN", r"IMPACT"], check=su34_origin_problems,
        notes="An AI Su-34 on the Ukraine column with an AS-14, an AT-12 and a LAU-61 pod: every release leaves from "
              "the cell a human's first press leaves from (`a2g-release-origin-su34`), the missiles guide on its own "
              "laser spot and the AS-14 kills the tank (SU34-6).",
    ))
    # B52-9: the B-52 flies the heavy stick from its bay rows and its pylon row, and the Harpoons go against a
    # ship (docs/formats/aircraft-variety.md, "B-52 AI, missions, multiplayer and replay").
    extra.append(Scenario(
        name="ai-strike-b52-stick", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b52", "--load", "MK82", "--station", "2", "--count", "9",
                       "--altitude", "20000", "--from", "12", "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=b52_stick_problems,
        notes="An AI B-52 (a Heavy) on the column at 20,000 ft, 12 nm out, nine Mk 82 in its forward bay row: the "
              "doors open before the first bomb, a stick of eight leaves 0.25 s apart from the row's first eight "
              "places (bottom tier first, outermost first), the doors shut after the last, then egress.",
    ))
    extra.append(Scenario(
        name="ai-strike-b52-pylon", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b52", "--load", "MK82", "--station", "1", "--count", "6",
                       "--altitude", "20000", "--from", "12", "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=b52_pylon_problems,
        notes="An AI B-52 with six Mk 82 on its wing pylons (row 7): a stick of six leaves 0.25 s apart from the "
              "two beams, left and right alternating, with the bay doors shut throughout.",
    ))
    # FOLLOW-THROUGH (0.2.3, John 2026-12-27): with its default load the wing mate's AGM-84E cover every factory
    # and the Mk 82 B-52 has nothing left to bomb (`ai-strike-wing-home-together`), so the stick runs fit the
    # mate with the same Mk 82 (`--quick-wing-load`).
    extra.append(Scenario(
        name="ai-strike-b52-quick-wing", lane="flight",
        args=pilot_run("UKR", "QUFACT", "--aircraft", "b52", "--load", "MK82", "--station", "2", "--count", "9",
                       "--quick-wing", "--quick-wing-load", "--seconds", "400", "--follow-egress"),
        timeout=900, expect=[r"ROLE", r"RELEASE", r"IMPACT", r"EGRESS"], check=b52_quick_wing_problems,
        notes="A Quick Mission with the Ukraine factory as the ground target: a B-52 wing gets the Strike role from "
              "the mission's bomber-class default, opens its doors and drops the stick of eight from its forward "
              "bay row at the 5,000 ft heavy floor, then egresses. Both B-52s carry the Mk 82 (`--quick-wing-load`, "
              "since FOLLOW-THROUGH).",
    ))
    extra.append(Scenario(
        name="ai-strike-wing-home-together", lane="flight",
        args=pilot_run("UKR", "QUFACT", "--aircraft", "b52", "--load", "MK82", "--station", "2", "--count", "9",
                       "--quick-wing", "--seconds", "600", "--follow-through"),
        timeout=900, expect=[r"ROLE", r"MATE .*phase=Egress", r"MATE .*phase=Home"], check=follow_wing_problems,
        notes="The Quick Mission B-52 wing on the Ukraine factories with the mate's default load: the second B-52 "
              "fires one AGM-84E a factory; the driver's Mk 82 B-52 takes no factory those rounds will destroy and "
              "is left with nothing to bomb; the winchester mate waits outside the rings, and the two go home "
              "together (FOLLOW-THROUGH).",
    ))
    extra.append(Scenario(
        name="ai-strike-b52-quick-agm84", lane="flight",
        args=pilot_run("UKR", "QUFACT", "--aircraft", "b52", "--load", "AGM84E", "--station", "1", "--count", "12",
                       "--quick-wing", "--seconds", "400", "--follow-through"),
        timeout=900, expect=[r"ROLE", r"RELEASE", r"KILL"], check=follow_quick_problems,
        notes="John's replay of 2026-12-24 (eleven AGM-84E at one factory in 0.5 s): a Quick Mission B-52 wing with "
              "twelve AGM-84E fires one at each factory it takes, each destroys its factory, and the wing goes home "
              "together (FOLLOW-THROUGH).",
    ))
    extra.append(Scenario(
        name="ai-strike-follow-miss", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "f15e", "--station", "1", "--load", "AGM65G", "--count", "4",
                       "--from", "14", "--seconds", "300", "--defenses", "0", "1", "--surface-seed", "8",
                       "--sead-at", "45", "--follow-through"),
        timeout=900, expect=[r"RELEASE", r"PHASE .*name=Assess", r"KILL"], check=follow_miss_problems,
        notes="An F-15E with four AGM-65G against the Ukraine column, its stand-off release planned around a lone "
              "2S6 that the driver's SEAD then destroys: it watches its Maverick, the Maverick misses, it turns "
              "back at once and the second kills the tank; then home (FOLLOW-THROUGH).",
    ))
    extra.append(Scenario(
        name="ai-strike-winchester-ff", lane="flight",
        args=pilot_run("UKR", "QUFACT", "--aircraft", "b52", "--load", "AGM84E", "--station", "1", "--count", "1",
                       "--sole-store", "--altitude", "20000", "--from", "12", "--seconds", "200", "--follow-through"),
        then=[Step(pilot_run("UKR", "QUSFLT", "--unit", KRIVAK_ID, "--aircraft", "b52", "--load", "AGM84E",
                             "--station", "1", "--count", "2", "--sole-store", "--altitude", "20000", "--from", "15",
                             "--seconds", "200", "--follow-through"), timeout=900)],
        timeout=900, expect=[r"RELEASE", r"KILL"], check=follow_winchester_problems,
        notes="Winchester on fire-and-forget rounds: a B-52 with one AGM-84E at the factory and no known ring goes "
              "home at once; one with two AGM-84E at the Krivak, inside the fleet's known rings, egresses by the "
              "shortest way out, then goes home. Both kills are counted (FOLLOW-THROUGH).",
    ))
    extra.append(Scenario(
        name="ai-strike-winchester-laser", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "f16c", "--load", "GBU10", "--station", "2", "--count", "1",
                       "--sole-store", "--altitude", "15000", "--speed", "480", "--from", "6", "--seconds", "300",
                       "--skill", "2", "--follow-through"),
        timeout=900, expect=[r"RELEASE", r"PHASE .*name=Lase", r"KILL"], check=follow_laser_problems,
        notes="An F-16C with one GBU-10 and nothing else lases its own spot until the bomb lands, then goes home: "
              "no exit and turn back (FOLLOW-THROUGH).",
    ))
    heli_ft = ["--altitude", "1500", "--speed", "120", "--seconds", "300", "--sole-store", "--follow-through"]
    extra.append(Scenario(
        name="ai-strike-heli-follow", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "mi24", "--load", "AT2", "--count", "1", *heli_ft),
        timeout=900,
        then=[Step(pilot_run("UKR", "QUCOL", "--aircraft", "mi24", "--load", "AGM65G", "--station", "1",
                             "--count", "2", *heli_ft), timeout=900)],
        expect=[r"RELEASE", r"IMPACT"], check=heli_follow_problems,
        notes="HELICOPTER FOLLOW-THROUGH (John, 2026-12-27): a Mi-24 with one AT-2 guides it to the impact and, "
              "winchester, goes home from its exit's end without turning back over the column; a Mi-24 with two "
              "AGM-65G fires the one the T-90 needs, leaves at once (fire and forget) and goes home once it is "
              "destroyed.",
    ))
    extra.append(Scenario(
        name="ai-strike-b52-antiship", lane="flight",
        args=pilot_run("UKR", "QUSFLT", "--unit", KRIVAK_ID, "--aircraft", "b52", "--load", "AGM84E",
                       "--station", "1", "--count", "2", "--altitude", "20000", "--from", "15", "--seconds", "60"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"KILL"], check=b52_antiship_problems,
        notes="An AI B-52 with two AGM-84E on its pylons, 15 nm from the Ukraine surface fleet at 20,000 ft: one "
              "Harpoon leaves each wing, the doors stay shut, both hit the Krivak and it is destroyed.",
    ))
    # F111-9: the F-111F (an Attack class) from every kind of station it has: the inner wing pylon with its laser
    # bomb, the three other wing rows with Mk 82, the bay, the Mavericks and the Harpoons, and a Quick Mission wing.
    extra.append(Scenario(
        name="ai-strike-f111-laser", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "f111", "--load", "GBU28", "--station", "0", "--seconds", "120",
                       "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"KILL", r"EGRESS"], check=f111_laser_problems,
        notes="An AI F-111F (an Attack class) on the Ukraine column at 5,000 ft: it lases with its own Pave Tack and "
              "fixed laser, drops a GBU-28 from the inner wing pylon (the wing held at 26 degrees by the default load's "
              "outer stores: the pylon's cell is the human's held cell), kills the tank on its own spot, the bay doors "
              "stay shut, then egresses.",
    ))
    extra.append(Scenario(
        name="ai-strike-f111-pylon", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "f111", "--load", "MK82", "--station", "1", "--count", "2",
                       "--seconds", "120", "--follow-egress"),
        timeout=900, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"],
        then=[Step(pilot_run("UKR", "QUCOL", "--aircraft", "f111", "--load", "MK82", "--station", "2", "--count", "2",
                             "--seconds", "120", "--follow-egress"), timeout=600),
              Step(pilot_run("UKR", "QUCOL", "--aircraft", "f111", "--load", "MK82", "--station", "3", "--count", "2",
                             "--seconds", "120", "--follow-egress"), timeout=600)],
        check=f111_pylon_problems,
        notes="An AI F-111F drops a Mk 82 from each of the three other wing rows in turn: the inner pylon that swivels "
              "(row 6) and the two outer pylons the wing carries (rows 7 and 8), each from its cell on the wing held at "
              "26 degrees, one bomb a pass, doors shut, then egress.",
    ))
    extra.append(Scenario(
        name="ai-strike-f111-bay", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "f111", "--load", "MK82", "--station", "4", "--count", "2",
                       "--seconds", "120", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"BAY", r"IMPACT", r"EGRESS"], check=f111_bay_problems,
        notes="An AI F-111F with two Mk 82 in its bay (the Pave Tack gives way to them): the doors open before the "
              "release, the bomb leaves the shared grid's first place, the doors shut about 2 s after, then egress.",
    ))
    extra.append(Scenario(
        name="ai-strike-f111-maverick", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "f111", "--load", "AGM65G", "--station", "2", "--count", "4",
                       "--seconds", "120", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"KILL"], check=f111_maverick_problems,
        notes="An AI F-111F with the default load's four AGM-65G on its outer pylon pair: the fast high pass fires one "
              "from the held wing's cell and kills the tank, the doors stay shut.",
    ))
    extra.append(Scenario(
        name="ai-strike-f111-antiship", lane="flight",
        args=pilot_run("UKR", "QUSFLT", "--unit", KRIVAK_ID, "--aircraft", "f111", "--load", "AGM84E",
                       "--station", "2", "--count", "2", "--altitude", "20000", "--from", "15", "--seconds", "60"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"KILL"], check=f111_antiship_problems,
        notes="An AI F-111F with two AGM-84E on its outer pylon pair, 15 nm from the Ukraine surface fleet at 20,000 ft: "
              "one Harpoon leaves each wing from the held wing's cells, the doors stay shut, both hit the Krivak and it "
              "is destroyed.",
    ))
    extra.append(Scenario(
        name="ai-strike-f111-quick-wing", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "f111", "--quick-wing", "--seconds", "300", "--follow-egress"),
        timeout=900, expect=[r"ROLE", r"RELEASE", r"IMPACT", r"EGRESS"], check=f111_quick_wing_problems,
        notes="A Quick Mission with the Ukraine column as the ground target: an F-111F wing gets the Strike role from "
              "the mission's bomber-class default and lays the six retarded Mk 82 of its standard load's second inner "
              "row on the column in one low pass, then egresses. (The Ukraine factory is not used: the wingman's "
              "route to it crosses a 730 ft rise and the pass is lost to its own bombs, an open item in "
              "docs/formats/aircraft-variety.md, F111-9.)",
    ))
    # T95-9: the Tu-95 flies its bay stick and the quick-mission strike; the AS-16 runs pin a known limit.
    extra.append(Scenario(
        name="ai-strike-tu95-stick", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "tu95", "--load", "MK82", "--station", "3", "--count", "6",
                       "--altitude", "20000", "--from", "12", "--seconds", "200", "--follow-egress"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=tu95_stick_problems,
        notes="An AI Tu-95 (a Heavy) on the column at 20,000 ft, 12 nm out, six Mk 82 in its belly bay: the doors "
              "open before the first bomb, the six leave 0.25 s apart from the row's places (front row of four "
              "first, outermost first, then the back pair), the doors shut after the last, then egress.",
    ))
    extra.append(Scenario(
        name="ai-strike-tu95-quick-wing", lane="flight",
        args=pilot_run("UKR", "QUFACT", "--aircraft", "tu95", "--load", "MK82", "--station", "3", "--count", "6",
                       "--quick-wing", "--quick-wing-load", "--seconds", "500", "--follow-egress"),
        timeout=900, expect=[r"ROLE", r"RELEASE", r"IMPACT", r"EGRESS"], check=tu95_quick_wing_problems,
        notes="A Quick Mission with the Ukraine factory as the ground target: a Tu-95 wing gets the Strike role from "
              "the mission's bomber-class default, opens its doors and drops the six Mk 82 of its belly bay at the "
              "5,000 ft heavy floor, kills the factory, then egresses.",
    ))
    for station, where in (("3", "belly bay"), ("4", "wing beams")):
        extra.append(Scenario(
            name="ai-strike-tu95-antiship" + ("" if station == "3" else "-beams"), lane="flight",
            args=pilot_run("UKR", "QUSFLT", "--unit", KRIVAK_ID, "--aircraft", "tu95", "--load", "AS16",
                           "--station", station, "--count", "2", "--altitude", "20000", "--from", "15",
                           "--seconds", "135"),
            timeout=600, expect=[r"SELECTION", r"RELEASE", r"IMPACT", r"summary"], check=tu95_antiship_problems(station),
            notes=f"An AI Tu-95 with two AS-16 on its {where}, 15 nm from the Ukraine surface fleet at 20,000 ft: it "
                  "picks the Krivak with its radar missile, flies at it and fires one from about 27,500 ft at 108 s "
                  + ("with the bay doors open for it " if station == "3" else "with no door moving ")
                  + "(150 of 500 left). T95-9 pinned `no release` here (a known limit, 90 s run); T160-9's shared "
                  "AS-16 fire range lifted it, so the run is a positive one now, 135 s (round 7, 2026-11-16).",
        ))
    extra.append(Scenario(
        name="ai-strike-tu26-as16", lane="flight",
        args=pilot_run("UKR", "QUSFLT", "--unit", KRIVAK_ID, "--aircraft", "tu26", "--load", "AS16",
                       "--altitude", "20000", "--from", "15", "--seconds", "125"),
        timeout=600, expect=[r"SELECTION", r"RELEASE", r"IMPACT", r"summary"], check=tu26_as16_problems,
        notes="An AI Tu-26 with only the AS-16, 15 nm from the Ukraine surface fleet at 20,000 ft: one missile "
              "leaves the intake row (station 1) from 27,480 ft at 102 s, no door moving, and hits the Krivak "
              "(150 of 500 left) at 118.6 s; the Tu-26 is still flying at 125 s. T26-9 left the Tu-26's own "
              "AS-16 waiting on T160-9's fire range (round 7, 2026-11-16)."))
    # SU34-9: the Su-34 (strike class Fighter, bomber class word) flies the fighter passes from its fuselage and
    # wing rows, picks its own store from the default load, takes the Strike role in a Quick Mission and sinks a
    # ship with two Harpoons on its pylons (docs/formats/aircraft-variety.md, "Su-34 AI, missions, multiplayer
    # and replay").
    extra.append(Scenario(
        name="ai-strike-su34-bombs", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "su34", "--load", "MK82", "--station", "1", "--seconds", "120",
                       "--follow-egress"),
        timeout=900,
        then=[Step(pilot_run("UKR", "QUCOL", "--aircraft", "su34", "--load", "MK82", "--station", "2",
                             "--seconds", "120", "--follow-egress"), timeout=600)],
        expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"EGRESS"], check=su34_bombs_problems,
        notes="An AI Su-34 (a Fighter, one bomb a pass) drops a Mk 82 from its fuselage row (station 1, under the "
              "intake ducts) and from its wing row (station 2, the outer pylon): the level pass at 5,000 ft, the "
              "bomb leaving the cell a human's first press leaves from, no bay door moving, then egress (SU34-9).",
    ))
    extra.append(Scenario(
        name="ai-strike-su34-default", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "su34", "--station", "1", "--choose-store", "--seconds", "120",
                       "--follow-egress"),
        timeout=600, expect=[r"SELECTION", r"RELEASE", r"IMPACT", r"KILL", r"EGRESS"], check=su34_default_problems,
        notes="An AI Su-34 on its default load chooses its own store: a guided AS-14, released on its own laser "
              "spot, which destroys the tank; then egress (SU34-9).",
    ))
    extra.append(Scenario(
        name="ai-strike-su34-quick-wing", lane="flight",
        args=pilot_run("UKR", "QUFACT", "--aircraft", "su34", "--station", "1", "--quick-wing", "--seconds", "400",
                       "--follow-egress"),
        timeout=900, expect=[r"ROLE", r"RELEASE", r"IMPACT", r"EGRESS"], check=su34_quick_wing_problems,
        notes="A Quick Mission with the Ukraine factory as the ground target: a Su-34 wing carries the bomber "
              "class word, gets the Strike role, flies the default load's AS-14 on its own laser spot and egresses "
              "(SU34-9).",
    ))
    extra.append(Scenario(
        name="ai-strike-su34-antiship", lane="flight",
        args=pilot_run("UKR", "QUSFLT", "--unit", KRIVAK_ID, "--aircraft", "su34", "--load", "AGM84E",
                       "--station", "2", "--count", "2", "--from", "15", "--seconds", "40"),
        timeout=600, expect=[r"RELEASE", r"ORIGIN", r"IMPACT", r"KILL"], check=su34_antiship_problems,
        notes="An AI Su-34 with two AGM-84E on its outer wing pylons, 15 nm from the Ukraine surface fleet: one "
              "Harpoon leaves each wing, both hit the Krivak and it is destroyed (SU34-9). The run stops at "
              "40 s: the jet flies on to the fleet and is shot down at about 52 s (open).",
    ))
    # SAM-3 (2026-11-16): AI stealth aircraft size the threat rings by their own signature. Seed 1's
    # defences with every site but one moved 500,000 ft away: a lone SA-6 (id 0x5000000f) placed where
    # the scenario needs it. The AI strikers start 14 nm out so the picture knows the SA-6 before the
    # release.
    lone_sa6 = ["--defenses", "0", "1", "--surface-seed", "1",
                *(arg for site in ("0x50000009", "0x5000000b", "0x5000000c", "0x50000010", "0x50000018")
                  for arg in ("--place-site", f"{site},90,500000"))]
    sa6_beyond = [*lone_sa6, "--place-site", "0x5000000f,0,4000"]
    sa6_short = [*lone_sa6, "--place-site", "0x5000000f,180,8000"]
    sam3 = ["--from", "14", "--seconds", "200", "--follow-egress", "--site-pass"]
    extra.append(Scenario(
        name="ai-strike-stealth-sa6", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b2", "--station", "0", "--load", "AGM65G", *sam3, *sa6_beyond),
        timeout=900,
        then=[
            Step(pilot_run("UKR", "QUCOL", "--aircraft", "f117", "--station", "0", "--load", "AGM65G", *sam3,
                           *sa6_beyond), timeout=900),
            Step(pilot_run("UKR", "QUCOL", "--aircraft", "b52", "--station", "1", "--load", "AGM65G", *sam3,
                           *sa6_beyond), timeout=900),
            Step(pilot_run("UKR", "QUCOL", "--aircraft", "f15e", "--station", "1", "--load", "AGM65G", *sam3,
                           *sa6_beyond), timeout=900),
        ],
        expect=[r"SITEPASS", r"summary"], check=stealth_sa6_problems,
        notes="SAM-3: a B-2, an F-117, a B-52 and an F-15E each strike the Ukraine column with an AGM-65G, 14 nm out, "
              "with one SA-6 4,000 ft beyond the target. The SA-6 ring of a signature-100 aircraft is 77,000 ft: the "
              "B-52 and the F-15E can plan no release outside it. Since SA6-ABORT (0.2.3) each calls 'target "
              "defended, RTB' when the SA-6 locks it, before the first launch, turns out of the ring and goes home "
              "with no release: the B-52 lands, the F-15E is hit while it defends (before 0.2.3 both flew on and were "
              "shot down without a release). The B-2 and the F-117 release and live: the F-117 flies right over the "
              "site, the B-2 plans a stand-off release outside its own 18,000 ft ring (a PLAN line) and stays out of "
              "it.",
    ))
    extra.append(Scenario(
        name="ai-strike-stealth-b2-bay", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b2", "--station", "0", "--load", "AGM65G", *sam3, *sa6_short,
                       "--ecm-failed"),
        timeout=900, expect=[r"PLAN", r"BAY", r"RELEASE", r"SITEPASS"], check=stealth_bay_problems,
        notes="SAM-3: a B-2 with an AGM-65G in its bay and an SA-6 8,000 ft short of the target. Its usual release is "
              "outside the 18,000 ft ring its closed bay makes and inside the 21,596 ft ring the open doors make, so it "
              "plans its release farther out, opens the doors 28,167 ft from the SA-6 and releases 23,995 ft from it, "
              "and is not shot down. Before SAM-3 it ignored the SA-6 and overflew it. Update RADAR-MERGE "
              "(2026-11-17): it starts with its ECM failed (`--ecm-failed`), since a working jammer shrinks its rings "
              "to 10,537 and 12,456 ft, which this geometry cannot sit between.",
    ))
    # SAM check (2026-12-27): a heavy that sees the site before its ring, with a stand-off store and with bombs.
    b52_2s6 = ["--aircraft", "b52", "--from", "14", "--seconds", "300", "--site-pass",
               "--defenses", "0", "1", "--surface-seed", "8"]
    mk82_9 = ["--load", "MK82", "--station", "2", "--count", "9", "--follow-egress"]
    extra.append(Scenario(
        name="ai-strike-b52-2s6", lane="flight",
        args=pilot_run("UKR", "QUCOL", *b52_2s6, "--altitude", "20000", "--load", "AGM65G", "--station", "1",
                       "--count", "4", "--follow-through"),
        timeout=900,
        then=[Step(pilot_run("UKR", "QUCOL", *b52_2s6, "--altitude", "20000", *mk82_9), timeout=900),
              Step(pilot_run("UKR", "QUCOL", *b52_2s6, "--altitude", "9000", *mk82_9), timeout=900)],
        expect=[r"SITEPASS"], check=b52_2s6_problems,
        notes="SAM check (John, 2026-12-27): a B-52 from 14 nm at the column a lone 2S6 covers (seed 8), its ring "
              "23,600 ft; the 2S6 launches and fires no higher than 9,500 ft over it. It sees the 2S6 about "
              "46,600 ft out. AGM-65G at 20,000 ft: plans and releases from outside the ring and kills the tank. "
              "Mk 82 at 20,000 ft: above the 2S6's reach, it bombs and is never fired at. Mk 82 at 9,000 ft: "
              "'target defended, RTB', no release, never inside the ring on its strike (SITEHOME reports the "
              "driver's flight after the strike, which is not a way home: see the spec).",
    ))
    # SAM check (2026-12-27): a heavy with unguided bombs under a known SA-6.
    extra.append(Scenario(
        name="ai-strike-b52-defended-mk82", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b52", "--load", "MK82", "--station", "2", "--count", "9",
                       "--altitude", "20000", "--from", "20", "--seconds", "300", "--follow-egress", "--site-pass",
                       *sa6_beyond),
        timeout=900, expect=[r"THREAT", r"SITEPASS"], check=b52_defended_mk82_problems,
        notes="SAM check (John, 2026-12-27): a B-52 with nine Mk 82 at the Ukraine column from 20 nm, the lone SA-6 "
              "4,000 ft beyond it. It learns the SA-6 when the site locks it, 4,000 ft inside the 69,500 ft ring it "
              "plans with (jamming); bombs released anywhere it could reach are inside the ring, so it calls 'target "
              "defended, RTB' before the first launch, flies out and releases nothing. Before, unguided stores "
              "pressed under a known SAM on the first pass.",
    ))
    # RADAR-MERGE (2026-11-17): the rings a jamming aircraft plans with.
    rings = ["--from", "14", "--seconds", "120", "--site-pass", *sa6_beyond]
    extra.append(Scenario(
        name="ai-strike-jammer-rings", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "b1b", "--load", "MK82", "--count", "20", "--altitude", "20000",
                       *rings),
        timeout=600,
        then=[
            Step(pilot_run("UKR", "QUCOL", "--aircraft", "f15e", "--station", "1", "--load", "AGM65G", *rings),
                 timeout=600),
        ],
        expect=[r"SITERING"], check=jammer_ring_problems,
        notes="RADAR-MERGE: a B-1B and an F-15E, 14 nm from the Ukraine column with one SA-6 beyond it, each report "
              "the SA-6 ring they plan with (SITERING): the AI jams inside a radar's ring, so the ring is the range "
              "the SA-6 burns through its jammer at the worst aspect. The F-15E keeps its clean ring (its echo beats "
              "the noise to the whole band); the B-1B's falls to 55,996 ft.",
    ))
    extra.append(Scenario(
        name="ai-strike-stealth-control-2s6", lane="flight",
        args=pilot_run("UKR", "QUCOL", "--aircraft", "f15e", "--station", "1", "--load", "AGM65G", "--from", "14",
                       "--seconds", "200", "--follow-egress", "--site-pass", "--defenses", "0", "1",
                       "--surface-seed", "8"),
        timeout=900, expect=[r"PLAN", r"RELEASE", r"SITEPASS"], check=stealth_control_problems,
        notes="SAM-3 control: an F-15E (signature 100) with an AGM-65G against the target a lone 2S6 covers still "
              "stands off as before: its plan and its release are outside the 26,000 ft full-size ring and it is not "
              "lost.",
    ))
    return extra + [
        Scenario(
            name="ai-strike-laser-self", lane="flight",
            args=laser_pod, timeout=600,
            then=[Step(laser_cone, timeout=600)],
            check=laser_self_problems,
            notes="An AI F-16C with a Pave Spike pod drops a GBU-10 on its own spot and holds the spot on the "
                  "tank through the 50 s fall in an offset turn (the target stays under the pod's wings, the "
                  "bomb never goes blind), then exits; an AI Su-25's built-in cone holds its nose on the tank "
                  "instead. Both destroy the tank.",
        ),
        Scenario(
            name="ai-strike-laser-buddy", lane="flight",
            args=ai_lases, timeout=600,
            then=[Step(ai_drops, timeout=600), Step(ai_waits, timeout=600)],
            check=laser_buddy_problems,
            notes="Buddy lasing both ways. An AI F-16C, given the wing order's call, lases for a player's F/A-18D "
                  "GBU-10 (the target page would name it Friendly 2-1). An AI F-14 with only a GBU-10 and no "
                  "designator chooses the bomb because a player's F-16C lases the tank, and drops it on that "
                  "spot; with nobody lasing it says \"No laze support, dropping manual\" and drops the bomb by "
                  "hand as an unguided bomb (slice ST-G).",
        ),
        Scenario(
            name="ai-strike-no-laze", lane="flight",
            args=pilot_run("UKR", "QUCOL", "--aircraft", "f14", *gbu10, "--altitude", "12000", "--speed", "450",
                           "--from", "6", "--seconds", "100", "--skill", "0", "--choose-store"),
            timeout=900,
            then=[
                Step(pilot_run("UKR", "QUCOL", "--aircraft", "f14", *gbu10, "--altitude", "12000", "--speed", "450",
                               "--from", "6", "--seconds", "100", "--skill", "1", "--choose-store"), timeout=600),
                Step(pilot_run("UKR", "QUCOL", "--aircraft", "f14", *gbu10, "--altitude", "12000", "--speed", "450",
                               "--from", "6", "--seconds", "100", "--skill", "2", "--choose-store"), timeout=600),
                Step(pilot_run("UKR", "QUCOL", "--aircraft", "f14", "--load", "AS14", "--station", "2",
                               "--count", "2", "--altitude", "12000", "--speed", "450", "--from", "6",
                               "--seconds", "60", "--skill", "2", "--choose-store"), timeout=300),
            ],
            check=no_laze_problems,
            notes="No laze support (slice ST-G, John 2026-10-12). An AI F-14 with only GBU-10s, no designator "
                  "and nobody lasing says \"No laze support, dropping manual\" and drops the laser bomb by hand "
                  "as an unguided bomb (CCIP/LVL on the ballistic solution, the unguided skill circle and "
                  "scatter, lead) at three skills (the Ace's 10 m circle is rarely met by the F-14's GBU-10 dive: open); with an AS-14 laser missile, which cannot fall unguided, it "
                  "says \"No laze support, RTB\" and goes home. The radio line and the replay's ai.strike "
                  "event mirror the NOLAZE line.",
        ),
        Scenario(
            name="ai-strike-driver", lane="flight",
            args=smoke + ["--skill", "2", "--profile", "dive"], timeout=300,
            then=[
                Step(smoke + ["--skill", "0", "--profile", "popup"], timeout=300),
                Step(smoke + ["--skill", "3"], timeout=300),
            ],
            check=lambda out: driver_problems(out, 3, ["dive", "popup", None]),
            notes="The AI flies an A-4E Mk 82 pass at QUCOL and the driver reports it, at three skills, "
                  "with and without a forced profile; passes before and after the strike behaviour lands.",
        ),
        Scenario(
            name="ai-strike-handback", lane="flight",
            args=pilot_run("UKR", "QUCOL", *hand, "--trigger"), timeout=300,
            then=[Step(pilot_run("UKR", "QUCOL", "--aircraft", "a4e", "--load", "MK82", "--handback", "6",
                                 "--mode", "lvl", "--altitude", "5000", "--seconds", "30"), timeout=300)],
            check=handback_problems,
            notes="A seat designates the column, selects the Mk 82 in LVL and holds the trigger (a bomb is "
                  "released and reported), then gives the aircraft to the AI; and a second run handed back "
                  "before the release. Both report the handoff and what the AI does after it.",
        ),
        Scenario(
            name="ai-strike-takeover", lane="flight",
            args=pilot_run("UKR", "QUCOL", "--aircraft", "f16c", "--load", "GBU10", "--handback", "3", "--mode",
                           "lvl", "--laser", "--take-back", "60", "--altitude", "8000", "--from", "6",
                           "--seconds", "120"),
            timeout=300,
            check=takeover_problems,
            notes="A seat flies an F-16C's GBU-10 pass at the column in LVL with the laser on by hand and gives the "
                  "aircraft back 3 s in; the AI flies the same level pass at the same target with the same store, "
                  "the laser holds the target until the bomb ends, and the seat takes the aircraft back to find "
                  "its cockpit as left, one bomb fewer (slice ST-K).",
        ),
        Scenario(
            name="ai-wing-a7-bomb-vehicles", lane="flight",
            args=pilot_run("KURILE", "QKPLNGR", "--aircraft", "a7", "--load", "MK82", "--station", "3",
                           "--choose-store", "--order", "engage-class", "--order-class", "vehicles",
                           "--order-at", "0", "--unit", "0x4000004f", "--altitude", "7800",
                           "--from", "1", "--skill", "3", "--sead-at", "0", "--seconds", "240"),
            timeout=600,
            expect=[r"Engage target class: 1 applied", r"PROFILE .*name=level", r"RELEASE .*weapon=MK82.JT",
                    r"SELECTION .*kind=Bomb side=2 class=0x0200", r"summary .*target_hp=0/50"],
            notes="The ordered A-7 with Mavericks replaced by bombs must release from a level pass, "
                  "using the unchanged shared bomb solution and Ace circle.",
        ),
        Scenario(
            name="ai-wing-a7-attack-vehicles", lane="flight",
            args=pilot_run("KURILE", "QKPLNGR", "--aircraft", "a7", "--load", "MK82",
                           "--choose-store", "--order", "engage-class", "--order-class", "vehicles",
                           "--order-wingmen", "2", "--order-at", "0", "--unit", "0x4000004f",
                           "--altitude", "10000", "--from", "1", "--skill", "3", "--sead-at", "0",
                           "--seconds", "240", "--record", "{work}/a7-attack-vehicles.tore-replay"),
            timeout=600,
            expect=[r"Engage target class: 2 applied", r"SELECTION .*kind=Seeker side=2 class=0x0200",
                    # 2026-12-27 (the follow-through): one truck needs one missile, so with the first
                    # wingman's in flight the second takes the order, flies its attack and holds its fire.
                    r"MATE t=[0-9.]+ plane=2 phase=Attack", r"KILL .*target=yes",
                    r"WINGMAN id=1 shots=1 hits=1", r"WINGMAN id=2 shots=0",
                    r"recorded .*a7-attack-vehicles"],
            notes="John's A-7E three-ship vehicle order near the Kuril airstrip. Starts near the order's "
                  "geometry at 10,000 ft; the two static ZSU sites are removed, as John had destroyed "
                  "them before his order. Default stores, real seat command; the first wingman's missile is enough, "
                  "so the second holds its fire. The full run is recorded without rendering.",
        ),
        Scenario(
            name="ai-strike-order", lane="flight",
            args=pilot_run("UKR", "QUCOL", "--aircraft", "a4e", "--load", "MK82", "--order", "engage-my-target",
                           "--order-at", "3", "--seconds", "30"),
            timeout=300,
            check=order_problems,
            notes="A seat leads a two-ship wing, designates the column and gives the wingman Engage my "
                  "target; the driver reports the order and the world's reply (taken since slice ST-O).",
        ),
        Scenario(
            name="ai-wing-ground-order", lane="flight",
            args=order_args["engage-my-target"], timeout=600,
            then=[Step(a, timeout=600) for k, a in order_args.items() if k != "engage-my-target"],
            check=lambda out: ground_order_problems(out, ORDER_RUNS),
            notes="A seat leads a two-ship wing and orders the wingman onto the ground: Alt+E and Alt+R "
                  "on the Ukraine armored column (an A-4E's Mk 82), Alt+F on the factory with the "
                  "lead's Pave Spike on it (an F-16C's JDAM), Alt+W on a SAM of the defended column (the "
                  "wingman takes the site's SAMs as a class order), and Alt+E refused by a wingman with only air-to-air "
                  "stores. Each reports the reply and what the wingman holds; the takers release.",
        ),
        Scenario(
            name="qmc-strike-a10-maverick-clear-air", lane="flight",
            args=pilot_run("VLA", "QVCMHQ", "--aircraft", "a10", "--load", "AGM65G",
                           "--quick-wing", "--choose-store", "--clear-air-at", "10", "--follow-egress", "--seconds", "480"),
            timeout=900,
            expect=[r"CLEAR_AIR .*count=1", r"RELEASE", r"IMPACT", r"EGRESS"],
            check=clear_air_strike_problems,
            notes="The A-10 chooses a Maverick for Vladivostok HQ and must finish the strike after the last bandit disappears.",
        ),
        Scenario(
            name="qmc-strike-a10-clear-air", lane="flight",
            args=pilot_run("VLA", "QVCMHQ", "--aircraft", "a10", "--load", "MK82",
                           "--quick-wing", "--clear-air-at", "10", "--follow-egress", "--seconds", "900"),
            timeout=900,
            expect=[r"CLEAR_AIR .*count=1", r"RELEASE", r"IMPACT", r"EGRESS"],
            check=lambda out: clear_air_strike_problems(out, kill=False),
            notes="An A-10 Quick Mission strike wing must attack Vladivostok HQ after the last bandit is removed at "
                  "ten seconds: the Mk 82 striker releases, lands within the miss limit of its target and egresses. "
                  "Its Maverick wingman can kill the striker's target first, and a gun hit can break a pass, so "
                  "the run has 900 s (2026-10-28: an energy-model change moved the first pass by 1 ft/s and "
                  "the 480 s run, which needed a lucky bunker kill, stopped passing).",
        ),
        Scenario(
            name="qmc-strike-wing", lane="flight",
            args=pilot_run("UKR", "QUFACT", "--aircraft", "a4e", "--load", "MK82", "--quick-wing",
                           "--seconds", "300"),
            timeout=900,
            then=[Step(pilot_run("UKR", "QUFACT", "--aircraft", "f16c", "--load", "GBU30", "--station", "2",
                                 "--quick-wing", "--seconds", "60"), timeout=300)],
            check=quick_wing_problems,
            notes="A Quick Mission with the Ukraine factory as the ground target and a second friendly wing "
                  "of two: A-4E bombers get the Strike role from the mission's default (retail's "
                  "bomber-class rule) and attack the column on their own; F-16C fighters keep CAP and "
                  "release nothing.",
        ),
        Scenario(
            name="ai-wing-lase", lane="flight",
            args=lase_args, timeout=300,
            check=lambda out: ground_order_problems(out, [dict(label="lase", kind="lase", flies=True)]),
            notes="The lead of two F-16Cs designates the factory and orders Lase my target: the wingman "
                  "has a designator, takes it and holds the lase order, enters the lase hold at once, "
                  "lases the factory and keeps the spot for the minute, orbiting inside the laser's "
                  "reach, and drops nothing (ST-INT wires the order to slice ST-L's duty).",
        ),
        Scenario(
            name="ai-strike-bombs", lane="flight",
            args=bomb_args[0], timeout=900,
            then=[Step(a, timeout=300) for a in bomb_args[1:]],
            check=lambda out: strike_problems(out, _runs(BOMB_RUNS, hit=False)),
            notes="An A-4E's Mk 82 on the Ukraine armored column: each pass (straight, pop-up, fast-high, "
                  "dive, level) forced once at skill 2 and skills 0, 1 and 3 on the dive. Each run names its "
                  "pass, releases with its drawn aim inside the release circle (or the ring R to 2R when the "
                  "draw says so), ends the bomb within the circle plus the gate plus 400 ft of scatter (the ring's edge plus "
                  "it for a ring draw), leaves and is not lost.",
        ),
        Scenario(
            name="ai-strike-rockets", lane="flight",
            args=forced(*rocket_runs[0], *rockets), timeout=600,
            then=[Step(forced(*r, *rockets), timeout=300) for r in rocket_runs[1:]],
            check=lambda out: strike_problems(out, _runs(rocket_runs, hit=False)),
            notes="An A-4E's LAU-61 pods on the column, straight runs at skills 1 and 2: a burst at the "
                  "record's cadence with the drawn aim inside the circle, each rocket within the circle "
                  "plus the gate plus 400 ft, and the striker leaves.",
        ),
        Scenario(
            name="ai-strike-maverick", lane="flight",
            args=pilot_run("UKR", "QUCOL", *maverick, "--skill", "2", "--profile", "fasthigh"),
            timeout=600,
            check=lambda out: strike_problems(out, _runs([(2, "fasthigh")], miss=False, hit=True)),
            notes="An A-10's Maverick on the Ukraine armored column, fast-high: fired on its lock and "
                  "the tank is hurt.",
        ),
        Scenario(
            name="ai-strike-jdam", lane="flight",
            args=pilot_run("UKR", "QUFACT", *jdam, "--skill", "2", "--profile", "level"),
            timeout=600,
            check=lambda out: strike_problems(out, _runs([(2, "level")], miss=False, hit=True)),
            notes="An F-16C's GBU-30 JDAM on the Ukraine factory, level: the stored point is the target "
                  "(no skill offset for a smart weapon) and the target is hurt. A static target: a JDAM "
                  "flies to the point stored at release, so a moving column would be missed.",
        ),
        Scenario(
            name="ai-sead-harm", lane="flight",
            args=pilot_run("VLA", "QVRDRI", "--surface-seed", "4", "--defenses", "3", "3", "--unit",
                           STRAIGHT_FLUSH, "--aircraft", "f4g", "--load", "AGM88", "--from", "12",
                           "--altitude", "15000", "--seconds", "120", "--skill", "2", "--profile", "fasthigh"),
            timeout=600,
            check=lambda out: strike_problems(out, _runs([(2, "fasthigh")], miss=False, hit=True)),
            notes="An F-4G's HARM on the heavily defended site's radar, fast-high: fired inside the AI's "
                  "100,000 ft HARM range while the radar emits, and the radar is hurt.",
        ),
        Scenario(
            name="ai-strike-heli", lane="flight",
            args=heli_runs[0][0], timeout=600,
            then=[Step(a, timeout=300) for a, _ in heli_runs[1:]],
            check=lambda out: strike_problems(out, [w for _, w in heli_runs]),
            notes="Helicopters strike the Ukraine armored column: a Mi-24's AT-2 from the pop-up, the "
                  "same target under light SAMs whose ring it starts in (it attacks from a stand-off "
                  "outside the ring and its AT-2 hurts the tank), an "
                  "AH-64's rocket burst from the pop-up at skills 2 and 3, the drawn aim inside the "
                  "circle and every rocket within the circle plus the gate plus 400 ft, followed out "
                  "(--follow-egress) until it egresses, turning away from the column. None is lost. "
                  "The stand-off attack is no longer forced on a quiet column: the AI chooses it under "
                  "SAMs itself (ai-strike-heli-defended).",
        ),
        Scenario(
            name="ai-strike-heli-defended", lane="flight",
            args=defended_runs[0][0], timeout=600,
            then=[Step(a, timeout=600) for a, _ in defended_runs[1:]],
            check=lambda out: heli_defense_problems(out, [w for _, w in defended_runs]),
            notes="A Mi-24 against defences (slices ST-H and H4, John's threat rule of 2026-10-12): "
                  "heavy AAA on the moving column (the move-ahead ambush of 2026-10-29: it plans on where "
                  "the tank will be, fires its AT-2 from outside every gun ring it knows, never comes "
                  "within a known gun's reach and hurts the tank), light AAA at the factory (the pop-up given up for a stand-off once the guns are known, "
                  "kill), a SAM that out-ranges the AT-2 and an "
                  "SA-14 team on the target (hidden: its launch is an ambush, it holds off, a move-ahead shot "
                  "is cut short by the seed's other hidden team's ambush, then it goes home), the SA-14 "
                  "with SEAD a minute in "
                  "(it resumes and fires), two ambushes on the factory by an SA-7 and an SA-14 team the "
                  "game hides until it is near or launches (a launch with known=no, then it breaks, "
                  "leaves the ring, holds off, resumes and kills the factory; the site is destroyed after "
                  "its first launch), and the stand-off layout of seed 1 (it holds "
                  "off). Each break is the retail plus or minus 90 degrees to the threat's bearing (or "
                  "the masking alternatives), kept at speed, within 10 degrees of level and clear of "
                  "the ground; the helicopter is never lost.",
        ),
        Scenario(
            name="qmc-strike-heli", lane="flight",
            args=pilot_run("UKR", "QUFACT", "--aircraft", "mi24", "--load", "AT2", "--quick-wing",
                           "--seconds", "300"),
            timeout=900,
            then=[Step(pilot_run("UKR", "QUFACT", "--aircraft", "ah64", "--load", "LAU61", "--quick-wing",
                                 "--seconds", "300"), timeout=900)],
            check=quick_heli_problems,
            notes="A Quick Mission with the Ukraine factory as the ground target and a second friendly "
                  "wing of two AI helicopters (an Mi-24 pair, then an AH-64 pair): the mission offers "
                  "them, gives them the Strike role by the bomber-class rule, starts them 1,500 ft over "
                  "the ground, and they fly the pop-up and release (AT-2, then a rocket burst). Defended "
                  "targets may bring them down, so a loss is allowed.",
        ),
        Scenario(
            name="ai-strike-ac130", lane="flight",
            args=gunship_args[0], timeout=600,
            then=[Step(a, timeout=300) for a in gunship_args[1:]],
            check=lambda out: gunship_problems(
                out, [dict(label=f"ac130 skill {k}", skill=k) for k in gunship_skills]),
            notes="An AC-130 circles the Ukraine armored column on its left-hand orbit from the guns' "
                  "reach and fires its linked guns in bursts (skills 0, 2 and 3): each burst's walked-in "
                  "aim inside the skill circle, the target inside the guns' 13,000 ft and the bank "
                  "under 30 degrees once settled, the tank killed, the gunship not lost.",
        ),
        Scenario(
            name="ai-strike-commit-aaa", lane="flight",
            args=commit_runs[0][0], timeout=600,
            then=[Step(a, timeout=300) for a, _ in commit_runs[1:]],
            check=lambda out: commit_problems(out, [w for _, w in commit_runs]),
            notes="The committed-to-release window (John, 2026-10-28): an A-4E's straight Mk 82 pass on "
                  "the column under its medium AAA (surface seed 1). The window opens 5 s out, a gun "
                  "reaches the striker about 1 s before the release, and the run holds: the bomb leaves "
                  "in the window and the striker defends on the next tick (skills 2, 0 and 3). The "
                  "control moves the column's nearest ZSU-23 14,000 ft out under the run line, so it "
                  "fires about 6 s before the release: the run breaks into Defend with no window open "
                  "and nothing released.",
        ),
        Scenario(
            name="ai-strike-defended", lane="flight",
            args=pilot_run("UKR", "QUCOL", "--aircraft", "f18", "--load", "MK82", "--defenses", "2", "2",
                           "--seconds", "180", "--skill", "2"),
            timeout=600,
            check=lambda out: strike_problems(out, _runs([(2, None)], hit=False, may_lose=True, defends=True)),
            notes="An F/A-18D's Mk 82 on the defended column, its pass chosen by threat (SAMs cover the "
                  "column: a pop-up): releases inside its circle and defends against the defences. The "
                  "column's own guns may still bring it down at the pop-up's low altitude, so a loss is "
                  "allowed; the run checks the release and the defence. The SAM check's defended-target "
                  "rule (2026-12-27) is for heavies only, so this fighter's pass is unchanged.",
        ),
        Scenario(
            name="ai-strike-f117", lane="flight",
            args=pilot_run("UKR", "QUCOL", "--aircraft", "f117", "--load", "PAVEWA3", "--station", "0",
                           "--seconds", "240"),
            timeout=600,
            then=[Step(pilot_run("UKR", "QUFACT", "--aircraft", "f117", "--load", "PAVEWA3", "--quick-wing",
                                 "--seconds", "300"), timeout=600)],
            check=f117_strike_problems,
            notes="The AI F-117A flies the retail strike pass (F117-9, decision 28: the level pass at 5,000 ft, "
                  "no class override) at the Ukraine armored column on its own IRADS spot: it lases, releases a "
                  "GBU-27 from the left bay station, destroys the tank and egresses; then a Quick Mission "
                  "wingman F-117 takes the Strike role at the factory and does the same.",
        ),
        Scenario(
            name="ai-strike-b52-jammer", lane="flight",
            args=pilot_run("UKR", "QUCOL", "--aircraft", "b52", "--load", "MK82", "--station", "2", "--count", "9",
                           "--altitude", "20000", "--from", "20", "--seconds", "200", "--defenses", "0", "3"),
            timeout=600, expect=[r"ai-strike: JAMMER .*state=on"], check=b52_jammer_problems,
            notes="SAM-2 (2026-11-16): an AI B-52 runs at the column with heavy SAM defences from 20 nm. Its "
                  "jammer (B52.ECM) is off while it is outside every SAM's ring for its own signature, comes on "
                  "once inside one (or under a radar lock or a radar missile), and any switch off is outside "
                  "every ring.",
        ),
    ]
