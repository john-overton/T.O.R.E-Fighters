"""Staying inside the envelope (opinionated, T.O.R.E, John, 2026-12-23; the
margins and the recovery law are agent decisions): docs/spec/ai.md, "Staying
inside the envelope".

John's playtest of 2026-12-23: a lone AI B-52 with twelve AGM-84E, its target
gone, flew straight at its planned top speed at 12,000 ft on the legacy
adapter. That speed was the top of its 2 G row, where its loaded G limit fell
from 1.23 G to 0.61 G; the nose dropped, it gathered speed at idle and broke
up past overspeed 104 s later. "the AI should not intentionally fly a plane
outside its envelope or dangerously hit the edge of it's envelope, all the AI
had to was cut throttle and add brakes and recover."

Each scenario is one `--ai-envelope-probe ALT_FT:KT:PITCH_DEG:SECONDS` run (or
several, as `then` steps): one AI aircraft alone with its default stores and a
full tank, started at that speed and pitch. On the base (393fe306) every
scenario here loses its aircraft to a structural failure.
"""
from __future__ import annotations

import re
from typing import Callable

from battery import Scenario, Step

SUMMARY = re.compile(r"^ai-envelope: summary (.*)$", re.M)
SECOND = re.compile(r"^ai-envelope: t=(\d+) (.*)$", re.M)


def fields(text: str) -> dict[str, str]:
    return dict(f.split("=", 1) for f in text.split() if "=" in f)


def runs(output: str) -> list[tuple[dict[str, str], dict[str, str]]]:
    """Each run's summary and its last one-second line."""
    found = []
    last: dict[str, str] = {}
    for line in output.splitlines():
        m = SECOND.match(line)
        if m:
            last = fields(m.group(2))
            continue
        m = SUMMARY.match(line)
        if m:
            found.append((fields(m.group(1)), last))
            last = {}
    return found


def envelope_problems(output: str, *, count: int, recovery: bool, lowest_ft: float,
                      peak: float = 1.01) -> list[str]:
    """`count` runs, none of them losing the aircraft. With `recovery` each run
    must start a recovery in its first second and end it, back inside the
    planned margins; without, no recovery and no below-1-G second at all. The
    aircraft never falls under `lowest_ft` nor passes `peak` of overspeed."""
    problems: list[str] = []
    got = runs(output)
    if len(got) != count:
        return [f"{len(got)} ai-envelope summaries, want {count}"]
    for summary, last in got:
        name = summary.get("aircraft", "?")
        if summary.get("destroyed") != "no":
            problems.append(f"{name} lost at {summary.get('lost_at')} s ({summary.get('reason')})")
            continue
        recovering = float(summary["recovering_s"])
        if recovery:
            first = summary.get("first_recovery", "none")
            if first == "none" or float(first) > 1.0:
                problems.append(f"{name} recovery started at {first}, want within the first second")
            if recovering > 20.:
                problems.append(f"{name} recovered for {recovering} s, want under 20 s")
        else:
            if recovering > 0.:
                problems.append(f"{name} needed {recovering} s of recovery at its planned speed")
            if float(summary["below_1g_s"]) > 0.:
                problems.append(f"{name} spent {summary['below_1g_s']} s under a 1 G limit")
        if float(summary["peak_overspeed"]) > peak:
            problems.append(f"{name} reached {summary['peak_overspeed']} of overspeed, want {peak} or less")
        if float(summary["lowest_ft"]) < lowest_ft:
            problems.append(f"{name} fell to {summary['lowest_ft']} ft, want {lowest_ft:.0f} or higher")
        if last.get("recovery") != "none":
            problems.append(f"{name} still recovering at the end ({last.get('recovery')})")
        if float(last.get("g_limit", "0")) < 1.2:
            problems.append(f"{name} ends with a {last.get('g_limit')} G limit, want 1.2 or more")
        if float(last.get("overspeed", "1")) > 0.96:
            problems.append(f"{name} ends at {last.get('overspeed')} of overspeed, want 0.96 or less")
    return problems


def checker(**kw) -> Callable[[str], list[str]]:
    return lambda output: envelope_problems(output, **kw)


def run(aircraft: str, start: str, *extra: str) -> list[str]:
    return ["--aircraft", aircraft, *extra, "--ai-envelope-probe", start, "--no-audio"]


# The other aircraft the roster scan found reaching a below-1-G band or
# overspeed at full power in level flight (docs/spec/ai.md, the scan
# table), each started past its own G edge or near its overspeed speed at
# 12,000 ft (the F-22 at 5,000 ft).
ROSTER = (
    ("b2", "12000:455:0:120"),
    ("tu95", "12000:420:0:120"),
    ("c130", "12000:330:0:120"),
    ("f4", "12000:880:0:120"),
    ("f22", "5000:1130:0:120"),
)


def scenarios() -> list[Scenario]:
    return [
        Scenario(
            name="ai-envelope-b52-full-power-12k",
            lane="ai",
            args=run("b52", "12000:405:0:180"),
            timeout=300,
            expect=[r"ai-envelope: summary "],
            check=checker(count=1, recovery=False, lowest_ft=11_500., peak=0.96),
            notes="John's replay (2026-12-23): a lone loaded B-52 at 12,000 ft at its planned top speed. Its plan "
                  "now sits 4% under the speed where its loaded G limit falls under 1.2 G and 5% under overspeed, "
                  "so it never needs a recovery. The base (393fe306) flew the 2 G row's top, fell nose down at "
                  "0.61 G and broke up at 42 s.",
        ),
        Scenario(
            name="ai-envelope-b52-recover-past-edge",
            lane="ai",
            args=run("b52", "12000:430:0:120"),
            timeout=300,
            expect=[r"ai-envelope: summary "],
            check=checker(count=1, recovery=True, lowest_ft=11_000.),
            notes="A loaded B-52 started at 430 kt, past its G edge and at its overspeed speed: idle, airbrake, "
                  "wings level and full aft stick, then back to its planned speed within 20 s, losing under "
                  "1,000 ft. The base broke up at 22.7 s.",
        ),
        Scenario(
            name="ai-envelope-b52-recover-dive",
            lane="ai",
            args=run("b52", "12000:420:-20:120"),
            timeout=300,
            expect=[r"ai-envelope: summary "],
            check=checker(count=1, recovery=True, lowest_ft=7_000.),
            notes="A loaded B-52 started 20 degrees nose down at 420 kt: it pulls out at idle with the airbrake "
                  "out and recovers above 7,000 ft. The base broke up at 8.0 s.",
        ),
        Scenario(
            name="ai-envelope-roster-recover",
            lane="ai",
            args=run("b52", "12000:430:0:120", "--probe-flight-model", "researched"),
            timeout=900,
            expect=[r"ai-envelope: summary "],
            then=[Step(args=run(a, start), timeout=300) for a, start in ROSTER],
            check=checker(count=1 + len(ROSTER), recovery=True, lowest_ft=4_000.),
            notes="The recovery on the hybrid B-52 (near overspeed) and on the B-2, Tu-95, C-130, F-4 and F-22 "
                  "started past their G edge or near overspeed: none is lost and each ends back inside its "
                  "margins. The base lost the B-2 at 29.7 s and the Tu-95 at 48.6 s.",
        ),
    ]
