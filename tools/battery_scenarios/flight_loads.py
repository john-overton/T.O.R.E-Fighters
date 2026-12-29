"""Lane flight: the loaded-performance sweep (2026-12-19).

John (2026-12-19): "Retail did not include external ordnance drag and everything
was approximated, we need to test to make sure drag from external stores doesn't
cause a plane to be underpowered."

One scenario per selectable aircraft runs `tore-app --loadperf-probe KEY`
(crates/tore-app/src/loadperf_probe.rs). For the clean load, the default mission
load and the heaviest load the Load Ordnance rules allow, on every adapter the
aircraft has, the probe prints one `loadperf:` line with the takeoff ground roll
and climb-out (hybrid only), the level top speed and best climb rate at full
military and afterburner power at a low and a medium altitude, and a moderate
level turn. This file judges those lines. The thresholds are the player's
experience in round numbers (agent decision, 2026-12-19, labelled `opinionated`
in docs/testing/lane-flight.md), not published performance:

- An aircraft that cannot leave the runway, cannot climb, or cannot hold 250 kt
  level at full military power at its cruise altitude is underpowered: FAIL.
- WARN marks an aircraft that flies but is weak against the game's airfields or
  a combat jet's expectations; it is reported, not failed.

Run `python3 tools/battery_scenarios/flight_loads.py LOG...` to turn probe or
battery output into the Markdown results table.
"""
import math
import re
import sys
from pathlib import Path

if __package__ in (None, ""):
    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

from battery import Scenario  # noqa: E402

# Every selectable profile: the 70 retail records, the F/A-XX and the Tornado
# IDS (Clean), by their `--aircraft` keys.
AIRCRAFT = [
    "f18", "rafale", "f14", "a4e", "x31", "mig29", "su27", "mig21", "su25", "mig23", "su35", "f22", "f22n",
    "c130", "ac130", "e3", "il76", "e2", "av8", "yak141", "v22", "ah64", "mi24", "ch47", "mig17", "f4b",
    "f4j", "f4e", "f4g", "a7", "f15", "f16c", "f104", "a10", "b747", "a310", "mig25", "f16a", "mig31",
    "m2000", "f15e", "gripen", "f5e", "tornado", "mf1", "b52", "b2", "f117", "b1b", "tu160", "f111",
    "tu26", "tu95", "su34", "f15j", "a7v", "f18c", "f16e", "f16f", "f31e", "f31f", "f31v", "f5ee", "f5ev",
    "m2000e", "rafalee", "rafalef", "su35b", "su27v", "mig29v", "faxx", "tornadoc",
]

# The runways the game offers, ft (docs/spec/airports.md): every retail field
# but the 1,074 ft STOL strips is 4,060 ft or longer, KURILE 3's 5,532 ft is a
# typical one, and a merged field has one 12,000 ft runway.
SHORTEST_RUNWAY_FT = 4060
TYPICAL_RUNWAY_FT = 5532
LONG_RUNWAY_FT = 12000

# Thresholds by class: (FAIL below / above, WARN below / above).
ROLL_FT = {"fighter": (LONG_RUNWAY_FT, TYPICAL_RUNWAY_FT), "heavy": (LONG_RUNWAY_FT, LONG_RUNWAY_FT)}
# Best low-altitude climb rate at takeoff power, ft/min.
CLIMB_FPM = {"fighter": (1000, 3000), "heavy": (300, 1000), "rotorcraft": (0, 0)}
# The climb rate 30 to 60 s after liftoff on the scripted climb-out, ft/min.
CLIMBOUT_FPM = {"fighter": (500, 2000), "heavy": (200, 500)}
# Level top speed at full power (afterburner where fitted), kt true.
VMAX_KT = {"fighter": (250, 350), "heavy": (250, 250), "rotorcraft": (80, 120)}
# Level top speed at full military power at the cruise (medium) altitude, kt true.
CRUISE_KT = {"fighter": 250, "heavy": 250, "rotorcraft": 80}
# Speed at the end of the two-minute moderate turn at military power, kt true (WARN below).
TURN_KT = {"fighter": 250, "heavy": 180, "rotorcraft": 60}
TURN_DRIFT_FT = 500

# Per-aircraft speed allowances (agent decision, 2026-12-19): a top speed that
# is the record's own and the same on every load is not a stores problem. The
# key is the probe's aircraft key less ".pt"; the value the FAIL floor in kt for
# the level top speeds and the cruise check, and the reason the report prints.
SPEED_ALLOWANCE = {
    # The AC-130's 1 G row tops out at 261 kt at sea level and 258 kt at
    # 20,000 ft; the heavy transports level out at 0.96 of it by design
    # (docs/spec/variety-flight.md), 249 and 246 kt, with loadedDrag 0, so
    # clean, default and heaviest are the same.
    "ac130": (240, "the AC-130 record's own top speed, the same on every load"),
}

LINE = re.compile(r"^loadperf: (.*)$", re.M)
PAIR = re.compile(r'(\w+)=("[^"]*"|\S+)')


def parse(output: str) -> list[dict]:
    rows = []
    for body in LINE.findall(output):
        if body.strip() == "done":
            continue
        rows.append({k: v.strip('"') for k, v in PAIR.findall(body)})
    return rows


def _f(row: dict, key: str):
    try:
        return float(row[key])
    except (KeyError, ValueError):
        return None


def judge(row: dict) -> tuple[list[str], list[str]]:
    """(failures, warnings) for one aircraft, adapter and load."""
    if "error" in row:
        return [f"probe error: {row['error']}"], []
    fails: list[str] = []
    warns: list[str] = []
    cls = row.get("class", "fighter")
    hybrid = row.get("model") == "hybrid"
    allowance = SPEED_ALLOWANCE.get(row.get("aircraft", "").removesuffix(".pt"))
    speed_floor = VMAX_KT[cls][0] if allowance is None else allowance[0]
    # Bookkeeping that would be a bug, not weakness.
    carried, implied = _f(row, "carried_lb"), _f(row, "load_total_payload_lb")
    if carried is not None and implied is not None and abs(carried - implied) > 1:
        fails.append(f"flight carries {carried:.0f} lb but the Load Ordnance total implies {implied:.0f} lb")
    law = _f(row, "drag_law")
    for key, value in row.items():
        if key.endswith("_drag_factor") and value != "none" and law is not None:
            if abs(float(value) / law - 1) > 0.005:
                fails.append(f"{key} {value} differs from the stated law {law:.3f}")
    if cls == "rotorcraft" and hybrid:
        if row.get("hover_collective") == "none":
            fails.append("cannot hover at 1,000 ft (no trim)")
        for band in ("low", "medium"):
            top = _f(row, f"vmax_{band}_kt")
            fail, warn = VMAX_KT["rotorcraft"]
            if top is None or top < fail:
                fails.append(f"{band} trimmed top speed {row.get(f'vmax_{band}_kt')} kt under {fail}")
            elif top < warn:
                warns.append(f"{band} trimmed top speed {top:.0f} kt under {warn}")
        return fails, warns
    if hybrid and cls != "rotorcraft":
        roll = _f(row, "roll_ft")
        fail, warn = ROLL_FT[cls]
        if row.get("takeoff_crashed") == "true":
            fails.append("crashed on takeoff or climb-out")
        if roll is None:
            fails.append("no liftoff within 30,000 ft")
        elif roll > fail:
            fails.append(f"ground roll {roll:.0f} ft over {fail} ft")
        elif roll > warn:
            warns.append(f"ground roll {roll:.0f} ft over {warn} ft")
        climb = _f(row, "climbout_fpm")
        fail, warn = CLIMBOUT_FPM[cls]
        if roll is not None and (climb is None or climb < fail):
            fails.append(f"climb-out {row.get('climbout_fpm')} ft/min under {fail}")
        elif climb is not None and climb < warn:
            warns.append(f"climb-out {climb:.0f} ft/min under {warn}")
    power = "ab" if row.get("afterburner") == "true" else "mil"
    for band in ("low", "medium"):
        if row.get(f"{band}_{power}_crashed") == "true" or row.get(f"{band}_mil_crashed") == "true":
            fails.append(f"crashed in level flight at the {band} altitude")
        top = _f(row, f"{band}_{power}_vmax_kt")
        fail, warn = VMAX_KT[cls]
        for p in ("mil", "ab"):
            if row.get(f"{band}_{p}_sink") != "true":
                continue
            # The legacy adapter has no 1 G floor: near its top speed a loaded
            # aircraft's G limit falls under 1 and it sinks (docs/FLIGHT-MODEL.md,
            # "Envelope limits and loading"; check_sprint in flight.py). Known.
            edge = _f(row, f"{band}_top_kt") or 0
            speed = _f(row, f"{band}_{p}_vmax_kt") or 0
            if row.get("model") == "legacy" and speed >= 0.85 * edge:
                warns.append(f"legacy cannot hold 1 G past {speed:.0f} kt at the {band} altitude ({p})")
            else:
                fails.append(f"cannot hold altitude at {speed:.0f} kt at the {band} altitude ({p})")
        if top is None or top < min(fail, speed_floor):
            fails.append(f"{band} top speed {row.get(f'{band}_{power}_vmax_kt')} kt under {min(fail, speed_floor)}")
        elif top < fail:
            warns.append(f"{band} top speed {top:.0f} kt under {fail} (allowed: {allowance[1]})")
        elif top < warn:
            warns.append(f"{band} top speed {top:.0f} kt under {warn}")
    climb = _f(row, f"low_{power}_roc_fpm")
    fail, warn = CLIMB_FPM[cls]
    if climb is None or climb < fail:
        fails.append(f"low-altitude climb {row.get(f'low_{power}_roc_fpm')} ft/min under {fail}")
    elif climb < warn:
        warns.append(f"low-altitude climb {climb:.0f} ft/min under {warn}")
    cruise = _f(row, "medium_mil_vmax_kt")
    if allowance is not None and cruise is not None and allowance[0] <= cruise < CRUISE_KT[cls]:
        warns.append(f"holds {cruise:.0f} kt at {row.get('medium_alt_ft')} ft (allowed: {allowance[1]})")
    elif cruise is None or cruise < CRUISE_KT[cls]:
        fails.append(f"cannot hold {CRUISE_KT[cls]} kt at military power at {row.get('medium_alt_ft')} ft "
                     f"(tops out at {row.get('medium_mil_vmax_kt')} kt)")
    if row.get("turn_crashed") == "true":
        fails.append("crashed in the moderate turn")
    else:
        drift = _f(row, "turn_drift_ft")
        bank, limit = _f(row, "turn_bank_deg"), _f(row, "turn_limit_g")
        needed = 1 / math.cos(math.radians(bank)) if bank is not None else None
        if drift is not None and drift > TURN_DRIFT_FT and limit is not None and needed is not None \
                and limit < needed + 0.01:
            # The envelope, not the thrust: the loaded G limit is under the
            # bank's load factor at any power (throttle part open).
            warns.append(f"lift-limited: the loaded G limit {limit:.2f} is under the {needed:.3f} G a "
                         f"{bank:.0f} degree bank needs; lost {drift:.0f} ft")
        elif drift is None or drift > TURN_DRIFT_FT:
            fails.append(f"lost {row.get('turn_drift_ft')} ft in the {row.get('turn_bank_deg')} degree turn")
        end, throttle, trend = _f(row, "turn_end_kt"), _f(row, "turn_throttle"), _f(row, "turn_trend_kt_s")
        if end is not None and end < TURN_KT[cls]:
            warns.append(f"the {row.get('turn_bank_deg')} degree turn bleeds to {end:.0f} kt")
        elif throttle is not None and throttle > 0.99 and trend is not None and trend < -0.3:
            warns.append(f"the {row.get('turn_bank_deg')} degree turn is still slowing at full military power "
                         f"({end:.0f} kt, {trend:.1f} kt/s)")
    return fails, warns


def check_loads(output: str, aircraft: str) -> list[str]:
    rows = [r for r in parse(output) if r.get("aircraft") == aircraft]
    if "loadperf: done" not in output:
        return ["the probe did not finish"]
    problems = []
    seen = {(r.get("model"), r.get("load")) for r in rows if "error" not in r}
    for load in ("clean", "default", "heavy"):
        for model in ("hybrid", "legacy"):
            if (model, load) not in seen:
                problems.append(f"no {model} {load} result")
    for row in rows:
        fails, _ = judge(row)
        problems += [f"{row.get('model', '?')} {row.get('load', '?')}: {p}" for p in fails]
    return problems


# Aircraft whose scenario fails for a reason reported to John and not yet
# decided; the battery reports it as a known failure until it passes.
KNOWN_FAILURES = {
    # Retail gearDrag 179 (every other fixed-wing record 23 or 38) is 0.70 of
    # the weight with the gear down: with two FAB-1000s (13,064 lb) the jet
    # floats in ground effect below the 10 ft gear-up height and cannot
    # accelerate. The A-7A's 153 was corrected to 23 on 2026-12-18 (VAR-2).
    "mig17": "MiG-17F gearDrag 179: no climb away at its heaviest load (2026-12-19, for John)",
}


def scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-loads-{ac}",
            lane="flight",
            args=["--loadperf-probe", ac, "--no-audio"],
            check=lambda output, ac=ac: check_loads(output, ac),
            timeout=900,
            notes="Loaded performance: clean, default and heaviest legal load on each adapter (2026-12-19).",
            known_failure=KNOWN_FAILURES.get(ac, ""),
        )
        for ac in AIRCRAFT
    ]


# ---------------------------------------------------------------- report

def _cell(row: dict, key: str, digits: int = 0) -> str:
    value = _f(row, key)
    return "-" if value is None else f"{value:,.{digits}f}"


def report(rows: list[dict]) -> str:
    out = [
        "| Aircraft | Model | Load | Gross lb (MTOW) | Carried lb | Drag x | Roll ft | Climb-out fpm | "
        "Low top kt | Low climb fpm | Med top kt | Med MIL kt | Turn end kt | Verdict | Stores |",
        "| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |",
    ]
    for row in rows:
        fails, warns = judge(row)
        verdict = "**FAIL**: " + "; ".join(fails) if fails else ("WARN: " + "; ".join(warns) if warns else "pass")
        if "error" in row:
            out.append(f"| {row.get('aircraft')} | {row.get('model', '-')} | {row.get('load', '-')} | "
                       + " | ".join(["-"] * 10) + f" | {verdict} | - |")
            continue
        power = "ab" if row.get("afterburner") == "true" else "mil"
        if row.get("class") == "rotorcraft" and row.get("model") == "hybrid":
            low, med, climb, cruise = _cell(row, "vmax_low_kt"), _cell(row, "vmax_medium_kt"), "-", "-"
        else:
            low, med = _cell(row, f"low_{power}_vmax_kt"), _cell(row, f"medium_{power}_vmax_kt")
            climb, cruise = _cell(row, f"low_{power}_roc_fpm"), _cell(row, "medium_mil_vmax_kt")
        out.append(
            f"| {row['aircraft']} | {row['model']} | {row['load']} | {_cell(row, 'gross_lb')} "
            f"({_cell(row, 'max_takeoff_lb')}) | {_cell(row, 'carried_lb')} | {_cell(row, 'drag_law', 2)} | "
            f"{_cell(row, 'roll_ft')} | {_cell(row, 'climbout_fpm')} | {low} | {climb} | {med} | {cruise} | "
            f"{_cell(row, 'turn_end_kt')} | {verdict} | {row.get('stores', '-')} |"
        )
    return "\n".join(out) + "\n"


if __name__ == "__main__":
    text = "".join(Path(p).read_text(errors="replace") for p in sys.argv[1:]) if sys.argv[1:] else sys.stdin.read()
    sys.stdout.write(report(parse(text)))
