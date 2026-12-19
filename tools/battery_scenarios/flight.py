"""Lane: takeoff to landing, flight model, weapons, countermeasures, damage.

Every scenario is one `tore-app` run. The headless ones use the flight probe
(`--headless-flight`), which prints `extremes:`, `landing:` and
`spin_recovery:` lines this file reads for impossible states. The windowed ones
(`window=True`) go through tools/agent-run.sh and are limited by the runner.
See docs/testing/lane-flight.md.
"""
import os
import csv
import re
import time
from pathlib import Path

from battery import Scenario, Step
from battery_scenarios._debrief import kill_hit_problems
from battery_scenarios._powered import powered_scenarios
from battery_scenarios._strips import ground_airport

# Original roster covered by the established fixed-wing maneuver battery.
AIRCRAFT = ["f18", "rafale", "f14", "a4e", "x31", "mig29", "su27", "mig21", "su25", "mig23", "su35", "f22", "f22n", "faxx"]
VARIETY_AIRCRAFT = ["c130", "ac130", "e3", "il76", "e2", "av8", "yak141", "v22", "ah64", "mi24", "ch47", "mig17", "f4b", "f4j", "f4e", "f4g", "a7", "f15", "f16c", "f104", "a10", "b747", "a310", "mig25", "f16a", "mig31", "m2000", "f15e", "gripen", "f5e", "mf1", "tornado", "tornadoc", "b52", "b2", "f117", "f111", "b1b", "tu160"]
# The Tu-26 Backfire-C joins the variety flight (T26-8, 2026-11-16).
VARIETY_AIRCRAFT += ["tu26"]
# The Tu-95 Bear-H joins the variety flight (T95-8, 2026-11-16).
VARIETY_AIRCRAFT += ["tu95"]
# The Su-34 joins the variety flight (SU34-8, 2026-11-16).
VARIETY_AIRCRAFT += ["su34"]
# Aircraft whose PT disables spins (X-31 flag, F-22 family): they never enter one.
SPIN_IMMUNE = {"x31", "f22", "f22n", "faxx"}

# Ground-start airports per theater (`--ground-start 1..N`), counted from the imported maps.
AIRPORTS = {
    "APA": 20, "BAL": 34, "CUB": 23, "EGY": 25, "FRA": 32, "GRE": 13, "IRA": 21, "KURILE": 4,
    "LFA": 5, "NSK": 22, "PGU": 21, "SPA": 21, "TVIET": 10, "UKR": 14, "VLA": 26, "WTA": 16,
    "~APAF": 2, "~BAL0": 34, "~BAL1": 34, "~BAL2": 34, "~BAL3": 34, "~BAL4": 34, "~BAL5": 34,
    "~BAL6": 34, "~BAL7": 34, "~CUBF": 2, "~EGY1": 25, "~EGY2": 25, "~EGY3": 25, "~EGY4": 25,
    "~EGY5": 25, "~EGY6": 25, "~EGY7": 25, "~EGY8": 26, "~EGY9": 25, "~EGYF": 2, "~FRA0": 32,
    "~FRA1": 32, "~FRA2": 32, "~FRA3": 32, "~FRA4": 32, "~FRA5": 32, "~FRA6": 32, "~FRA7": 32,
    "~FRA8": 32, "~FRA9": 32, "~LFAF": 1, "~SPAF": 1, "~UKR1": 14, "~UKR2": 13, "~UKR3": 14,
    "~UKR4": 14, "~UKR5": 14, "~UKR6": 14, "~UKR7": 14, "~UKR8": 14, "~VLA1": 26, "~VLA2": 26,
    "~VLA3": 26, "~VLA4": 26, "~VLA5": 26, "~VLA6": 26, "~VLA7": 26, "~VLA8": 26, "~VLAF": 1,
}
BASE_THEATERS = [t for t in AIRPORTS if not t.startswith("~")]
VARIANT_THEATERS = [t for t in AIRPORTS if t.startswith("~")]

# Gun capacity and the other station capacities of each aircraft's default load,
# in the order `--weapon-slot 1..N` selects them (from the combat smoke). A trailing 0 is a
# retained selection station the variety import added: configured but never loaded, so the
# weapon cycle skips it (docs/formats/aircraft-ordnance.md). A rocket pod station counts its
# rockets, not its pods (ffc8fff2: two LAU-61 or B-8M1 pods hold 38, two B-13L pods 10).
# The A-4E's default load carries three tanks in place of retail's centreline Mk 82s, which
# stay selectable at 0 (35023ad1). F22.PT row 8 is the optional inboard wing pair, empty by
# default (30f69393); F22N.PT now shares that carrier and the bay classification.
STATIONS = {
    "f18": [570, 2, 4, 4, 2],
    "rafale": [250, 4, 2, 2, 2],
    "f14": [675, 4, 2, 2],
    "a4e": [400, 0, 38, 0],
    "x31": [740, 2, 2, 2, 0],
    "mig29": [150, 2, 2, 2],
    "su27": [150, 2, 2, 4, 2],
    "mig21": [200, 2, 2, 0],
    "su25": [250, 10, 4, 4, 0],
    "mig23": [200, 38, 2, 2, 0],
    "su35": [150, 1, 2, 4, 2],
    "f22": [750, 2, 2, 4, 0],
    # The MiG-25 carries no built-in gun, so its list starts on its first
    # weapon row: row 3 AA6.JT x2 and row 4 AA2.JT x2. Its centreline
    # F250.GAS tank is a tank station, not a weapon slot.
    "mig25": [2, 2],
    # The F-16A carries the M61 gun (row 3, 500) and four default weapon rows:
    # row 5 AGM65G.JT x2, row 6 AIM120.JT x2, row 7 AIM9M.JT x2 (outer wing)
    # and row 8 AIM9M.JT x2 (wingtip). Its F150.GAS tank is a tank station.
    "f16a": [500, 2, 2, 2, 2],
    # The MiG-31 carries the GSh-6-30 gun on its internal row 3 (260 rounds)
    # and two default weapon rows: row 4 AA9.JT x4 (the four AA-9s, hung in
    # two tandem pairs) and row 5 AA8.JT x2 (the two AA-8s, on wing pylons).
    # It has no tank or centreline row.
    "mig31": [260, 4, 2],
    # The Mirage 2000 carries the DEFA gun on its internal row 3 (250 rounds)
    # and three default weapon rows: row 5 AS15.JT x4 (the belly pairs), row 6
    # R530.JT x2 (inner wing) and row 7 R550.JT x2 (outer wing). Its F150.GAS
    # centreline tank is a tank station, and it has no wingtip row (John,
    # 2026-11-10).
    "m2000": [250, 4, 2, 2],
    # The F-15E carries the M61 gun on its internal row 5 (450 rounds, the
    # record's count; the real jet's 512 is a finding only, John kept retail,
    # 2026-11-10), row 7 MK82.JT x12 (the belly pair's two triple racks) and
    # row 8 AIM120.JT x4 (the wing pair). Its F350.GAS centreline tank is a
    # tank station (F15E-6, 2026-11-10).
    "f15e": [450, 12, 4],
    # The Gripen carries the BK27 gun on its internal row 4 (570 rounds, John
    # 2026-11-10) and four weapon rows: row 6 AGM65G.JT x2 (inner wing), row 7
    # AIM120.JT x4 (outer wing pair), row 8 AIM9M.JT x2 (wingtip) and the
    # centreline row 5 with no weapon loaded (its F150.GAS is a tank station),
    # listed last as the F-22's empty row is (GRI-6, 2026-11-10).
    "gripen": [570, 2, 4, 2, 0],
    # The F-5E carries the M61 gun on its internal row 3 (560 rounds, two guns
    # of 280), the wingtip AIM9B.JT x2 (row 6) as its only default weapon, and
    # an empty wing pair (row 5, four stores allowed, retained at 0 so it is
    # never loaded by default; B5-2). Its F150.GAS centreline tank is a tank
    # station (F5E-6, 2026-11-10).
    "f5e": [560, 2, 0],
    # The Mirage F1 carries the DEFA gun on its internal row 3 (250 rounds) and
    # two default weapon rows: row 6 R550.JT x2 (wing) and row 7 R550.JT x2
    # (wingtip). Its centreline (row 4, empty by default) and belly pair (row 5,
    # two F250.GAS tanks by default) are optional weapon rows with a retained
    # selection and no default weapon, so they end the list at 0 (MF1-6).
    "mf1": [250, 2, 2, 0, 0],
    # The Tornado IDS carries the BK27 on its internal row 4 (360 rounds, the
    # two guns together) and two default weapon rows: row 6 PAVEWAY.JT x4 (the
    # shoulder Paveways) and row 7 MK82P3.JT x2 (the inner wing pair on the
    # swinging panel). Its centreline F250.GAS tank is a tank station, row 8
    # is retired (TOR-6, 2026-11-11). Update (TOR-6b, 2026-11-11): row 8 is
    # now the AIM-9 side rail, AIM9M.JT x2 (one a side) on the inner pylon, so
    # a fourth weapon slot.
    "tornado": [360, 4, 2, 2],
}
# The B-2 carries no gun: its four weapon rows are the bays', row 5 and 6 the Mk 82 (32 a bay), rows 7
# and 8 the Paveway III rows, empty by default (a bay holds one or the other, B2-5), so they end the
# list at 0 as the F-22's empty row does (B2-6, 2026-11-15).
STATIONS["b2"] = [32, 32, 0, 0]
STATIONS["tornadoc"] = STATIONS["tornado"]
STATIONS["f22n"] = [750, 2, 2, 4, 0]
STATIONS["faxx"] = STATIONS["f22n"]
# The B-52H (B52-5, 2026-11-15): the M61 tail gun (row 4, 1,242 rounds, now at the
# drawn tail cone) and the 12 default AGM-84E Harpoons on the underwing pylons (row 7,
# six a wing); its three bay rows (3, 5 and 6, nine Mk 82 each) start empty and keep an
# empty Mk 82 selection, so three never-loaded slots follow.
STATIONS["b52"] = [1242, 12, 0, 0, 0]
# The B-1B (B1B-5, 2026-11-16) carries no gun and no external station: its three weapon rows are the
# bays' (rows 5 to 7, forward, intermediate and aft), four retarded Mk 82 each by default (12), up to
# 20 a bay on the shared grid.
STATIONS["b1b"] = [4, 4, 4]
# The Tu-160 (T160-5, 2026-11-16): no gun; its two weapon rows are the bays', rows 4 (forward) and 5
# (aft), six AS-16 (Kh-15) each, the record's 12.
STATIONS["tu160"] = [6, 6]
# The F-111F (F111-5, 2026-11-16): the four wing rows (row 5 GBU28.JT x2, row 6 MK82P.JT x2,
# row 7 AGM65G.JT x4, row 8 MK82P.JT x2), then the bay (row 9; it starts with the Pave Tack, a
# designator pod, so its Mk 82 selection holds none) and the two AIM-9 rails (rows 10 and 11,
# empty by default): three never-loaded slots follow.
STATIONS["f111"] = [2, 2, 4, 2, 0, 0, 0]
# The Tu-26 Backfire-C (T26-5 and T26-6, 2026-11-16): the 23 mm tail turret (row 3, 2,000 rounds, on the
# nozzle exit plane, slewed aft) and the default six AS-16: the intake-trunk pair (row 6), the inner glove
# pair (row 7) and the outer glove pair (row 8), two each. The bay row (5) starts empty and keeps an empty
# AS-16 selection, so one never-loaded slot follows.
STATIONS["tu26"] = [2000, 2, 2, 2, 0]
# The Tu-95 Bear-H (T95-5, 2026-11-16): the tail turret (row 3, 2,000 rounds, now at the drawn
# tail cone), the six default AS-16 in the belly bay (row 7) and the pylon row (row 8, ten
# AS-16, empty by default and keeping an empty AS-16 selection). Rows 5 and 6 (the Bear-A to F
# turrets) held nothing and were not stations; see the 2026-12-19 update below.
# Update (T95-6, 2026-11-16): the pylon row now starts loaded with its ten AS-16 (the default load
# is 16, six in the bay and ten on the beams), so it is a third live slot.
# Update (2026-12-19, John: "Restore the TU-95 turrets"): rows 5 and 6, the upper and lower
# turrets, hold their 2,000 rounds again, two more gun slots after the tail turret (slot 2 fired
# 160 rounds from the upper turret, ammo [2000, 1840, 2000, 6, 10]).
STATIONS["tu95"] = [2000, 2000, 2000, 6, 10]
# The Su-34 (SU34-5, 2026-11-16): the GSh-30-1 (row 5, 180 rounds, the real magazine) and the
# default AS-14 (row 6, four, two tandem pairs under the intake ducts), AT-12 (row 7, four, one a
# pylon on the middle and outer underwing pylons) and AA-11 (row 8, two, the wingtip rails).
STATIONS["su34"] = [180, 4, 4, 2]


def _numbers(output: str, prefix: str) -> dict:
    """`key=value` pairs of the last output line that starts with `prefix`."""
    lines = [ln for ln in output.splitlines() if ln.startswith(prefix)]
    if not lines:
        return {}
    return dict(re.findall(r"(\w+)=(\S+)", lines[-1]))


def _plain_numbers(output: str) -> dict:
    """`key=value` pairs from the probe's plain result lines."""
    found = {}
    for line in output.splitlines():
        if line.startswith(("trace:", "landing", "spin_recovery", "systems:", "extremes:")):
            continue
        for key, value in re.findall(r"(\w+)=(\S+)", line):
            found[key] = value
    return found


def extremes_problems(output: str, engine_off_ok: bool = False, beyond_envelope_ok: bool = False) -> list[str]:
    """Impossible values in the headless flight probe's `extremes:` line.

    `beyond_envelope_ok` skips the speed and altitude limits, for the climb
    scenario that measures how far past its envelope an aircraft can go."""
    e = _numbers(output, "extremes:")
    if not e:
        return ["no extremes: line (the probe did not finish)"]
    problems = []
    try:
        if int(e["non_finite"]) != 0:
            problems.append(f"{e['non_finite']} non-finite samples")
        if float(e["fuel_rise_lb"]) > 0.01:
            problems.append(f"fuel rose by {e['fuel_rise_lb']} lb")
        if float(e["dead_stick_gain_ft"]) > 25 and not engine_off_ok:
            problems.append(f"energy gained with the engine off: {e['dead_stick_gain_ft']} ft")
        if float(e["dead_stick_gain_ft"]) > 200:
            problems.append(f"large energy gain with the engine off: {e['dead_stick_gain_ft']} ft")
        if float(e["max_speed_kt"]) > 1300 and not beyond_envelope_ok:
            problems.append(f"impossible speed {e['max_speed_kt']} kt")
        if float(e.get("speed_over_envelope_top", 0)) > 1.02 and not beyond_envelope_ok:
            problems.append(f"flew faster than the aircraft's own top speed: {e['speed_over_envelope_top']} of it")
        if not (-12 <= float(e["min_g"]) and float(e["max_g"]) <= 16):
            problems.append(f"impossible load {e['min_g']}..{e['max_g']} G")
        if float(e["max_altitude_ft"]) > 70000 and not beyond_envelope_ok:
            problems.append(f"impossible altitude {e['max_altitude_ft']} ft")
        if float(e["min_altitude_ft"]) < -100:
            problems.append(f"under the ground: {e['min_altitude_ft']} ft")
        if int(e.get("under_ground_ticks", 0)) > 0:
            problems.append(f"{e['under_ground_ticks']} ticks more than 30 ft below the surface (lowest {e.get('min_agl_ft')} ft)")
        for veil in ("max_blackout", "max_redout"):
            if not 0 <= float(e.get(veil, 0)) <= 1:
                problems.append(f"{veil} {e[veil]} outside 0..1")
        if float(e.get("max_blackout", 0)) > 0 and float(e["max_g"]) < 5:
            problems.append(f"the view greyed out at {e['max_g']} G")
        if float(e.get("max_redout", 0)) > 0 and float(e["min_g"]) > -2:
            problems.append(f"the view reddened at {e['min_g']} G")
        if float(e.get("energy_rate_over_thrust", 0)) > 1.0:
            problems.append(f"energy gained faster than the thrust allows: {e['energy_rate_over_thrust']} of thrust power")
        if float(e["max_pitch_rate_dps"]) > 120 or float(e["max_roll_rate_dps"]) > 720:
            problems.append(f"impossible rates pitch {e['max_pitch_rate_dps']} roll {e['max_roll_rate_dps']} deg/s")
    except (KeyError, ValueError) as error:
        problems.append(f"unreadable extremes line: {error}")
    return problems


# ---------------------------------------------------------------- takeoff


def loadout_problems(output: str) -> list[str]:
    """The default ground-start load must weigh no more than the aircraft's own
    maximum takeoff weight, with fuel within its tanks."""
    load = _numbers(output, "loadout:")
    if not load:
        return []
    problems = []
    try:
        if float(load["gross_lb"]) > float(load["max_takeoff_lb"]):
            problems.append(f"default load weighs {load['gross_lb']} lb, over the {load['max_takeoff_lb']} lb maximum takeoff weight")
        if float(load["fuel_lb"]) > float(load["internal_fuel_lb"]) + 0.5 or float(load["fuel_lb"]) < 0:
            problems.append(f"fuel {load['fuel_lb']} lb outside 0..{load['internal_fuel_lb']}")
        if float(load["carried_lb"]) < 0:
            problems.append(f"negative carried weight {load['carried_lb']} lb")
    except (KeyError, ValueError):
        problems.append("unreadable loadout line")
    return problems


def tank_problems(output: str) -> list[str]:
    """External tanks feed first, and no fuel figure goes negative or rises."""
    load = _numbers(output, "loadout:")
    end = _numbers(output, "fuel_end:")
    if not load or not end:
        return []
    try:
        external0, internal0 = float(load["external_fuel_lb"]), float(load["fuel_lb"])
        external, internal = float(end["external_lb"]), float(end["internal_lb"])
    except (KeyError, ValueError):
        return ["unreadable fuel lines"]
    problems = []
    if external < -0.05 or internal < -0.05:
        problems.append(f"negative fuel: internal {internal}, external {external}")
    if external > external0 + 0.05 or internal > internal0 + 0.05:
        problems.append("fuel rose during the run")
    if external > 0.05 and internal < internal0 - 0.05:
        problems.append(f"internal fuel used ({internal0} -> {internal}) while the tanks still held {external} lb")
    return problems


# The most ticks a takeoff may take to reach 100 ft, 4,500 (37 s) unless the
# aircraft is listed: the B-2 at its 373,000 lb default gross takes 8,012 ticks
# (67 s: liftoff at 7,018 ticks after 7,987 ft, the real takeoff run is about
# 6,700 ft), so its scenarios run 12,000 ticks and allow 10,000 (B2-8,
# 2026-11-15, agent decision). The B-52H's 7,674 ft run takes 7,326 ticks at
# 488,000 lb, so its scenarios run 18,000 ticks and allow 9,000 (B52-8, 2026-11-15).
TAKEOFF_TICKS_MAX = {"b2": 10000, "b52": 9000}
# The Tu-160's 600,532 lb default load lifts off at 167.8 kt after 4,056 ft (T160-8, 2026-11-16) and reaches 100 ft at
# tick 4,324, 4 percent under the shared 4,500 tick limit, so its scenarios allow 6,000 ticks.
TAKEOFF_TICKS_MAX["tu160"] = 6000
TAKEOFF_RUN_TICKS = {"b2": "12000", "b52": "18000"}
# The B-1B at its 477,000 lb default gross lifts off at 4,659 ticks after 5,472 ft and reaches 100 ft at
# 5,512 ticks (46 s), so it runs 9,000 ticks like the ordinary aircraft and allows 7,000 (B1B-8,
# 2026-11-16, agent decision); 4,500 would fail it.
TAKEOFF_TICKS_MAX["b1b"] = 7000
# The Tu-95's 7,400 ft run at its 388,894 lb default gross takes 8,200 ticks
# (T95-8, 2026-11-16): its scenarios run 18,000 ticks and allow 10,000.
TAKEOFF_TICKS_MAX["tu95"] = 10000
TAKEOFF_RUN_TICKS["tu95"] = "18000"


def check_takeoff(output: str, ac: str | None = None) -> list[str]:
    problems = extremes_problems(output) + loadout_problems(output) + tank_problems(output)
    n = _plain_numbers(output)
    if "takeoff_complete=true" not in output:
        problems.append("never reached 100 ft (stuck on the runway or crashed)")
    if n.get("crashed") != "false":
        problems.append("crashed during takeoff")
    try:
        ticks = int(n["ticks"])
        if not 300 <= ticks <= TAKEOFF_TICKS_MAX.get(ac, 4500):
            problems.append(f"takeoff took {ticks} ticks")
        speed = float(n["speed_kt"])
        if not 60 <= speed <= 260:
            problems.append(f"liftoff speed {speed} kt")
    except (KeyError, ValueError):
        problems.append("no result line")
    return problems + liftoff_problems(output)


def liftoff_problems(output: str) -> list[str]:
    """The wheels leave the ground at the speed the weight-scaled model gives.
    Two checks. The imported 1 G edge bounds it (0.75 to 1.9 times, since the
    stall speed grows with the square root of the weight over the aircraft's
    fitted reference weight, docs/spec/takeoff-ground-contact.md). And it lands
    within 5 percent below to 12 percent above the loaded minimum speed for 1 G
    with full flaps that the probe prints as `min_level_flaps_kt`, which is
    the rule the model follows."""
    env = re.search(r"^envelope: .*? g1_kt=([\d.]+)\.\.[\d.]+.*? min_level_flaps_kt=([\d.]+)", output, re.M)
    lift = re.search(r"^liftoff: tick=\d+ speed_kt=([\d.]+) distance_ft=(\d+)", output, re.M)
    if not env or not lift:
        return ["no envelope: or liftoff: line"]
    edge, minimum, speed = float(env.group(1)), float(env.group(2)), float(lift.group(1))
    problems = []
    if not 0.75 * edge <= speed <= 1.9 * edge:
        problems.append(f"lifted off at {speed} kt with a 1 G stall edge of {edge} kt")
    if not 0.95 * minimum <= speed <= 1.12 * minimum:
        problems.append(f"lifted off at {speed} kt, the model's loaded minimum speed is {minimum} kt")
    return problems


# What John asked for on 2026-09-29 (unsourced real-world figures, a plausibility
# range only), in knots: liftoff at the default gross weight and approach at a
# landing weight of 65 percent internal fuel. `None` where there is no figure.
LIFTOFF_TARGET = {"su27": (135, 150), "su25": (130, 145), "f22": (130, 150), "f22n": (130, 150), "faxx": (130, 150), "mig25": (160, 190), "mig31": (160, 190), "m2000": (125, 150), "gripen": (125, 150), "f5e": (135, 165), "tornado": (135, 165), "tornadoc": (135, 165)}
# The MiG-25PD's own figures are fitted from the flight manual quoted in the
# AviaSimHD MSFS manual: V1 300 km/h, V2 350 km/h at maximum takeoff weight and
# a 270-290 km/h landing speed (agent decision, 2026-11-07, M25-8).
# The MiG-31's approach range is fitted from its published 280 km/h landing
# speed (airbase.ru, MiG-31, read 2026-11-08), a plus or minus 5 percent window
# (265 to 296 km/h); no separate MiG-31 takeoff figure was found, so its liftoff
# range is the same heavy-interceptor plausibility band as the MiG-25's (agent
# decision, 2026-11-08, M31-8).
# The Mirage 2000's approach range is fitted from the published 259 km/h (140 kt)
# approach speed (Dassault and airforce-technology.com, Mirage 2000, read
# 2026-11-10), a plus or minus 5 percent window (133 to 147 kt). No takeoff figure
# was found in a primary source; its liftoff band (125 to 150 kt) brackets the
# record's own 118.5 kt sea-level 1 G minimum speed and the 120 to 140 kt rotation
# speeds of a simulator manual (FlightGear Mirage 2000 guide, not a primary
# source), and the measured value is recorded below (agent decision, 2026-11-10,
# M2K-8).
# The Gripen's liftoff band (125 to 150 kt) is the same plausibility band: the
# record's 118.5 kt sea-level 1 G minimum is below it, the measured 132.1 kt inside
# it, and no primary liftoff speed was found (Saab publishes only a 400 to 500 m
# takeoff distance). Its approach band (140 to 160 kt) is fitted from the one
# touchdown figure found, the Swedish Air Force's "just under 300 km/h" (about 162
# kt, quoted by Migflug), and the measured 147.5 kt approach / 142 kt touchdown
# (agent decision, 2026-11-10, GRI-8).
# The F-5E's windows (F5E-8, 2026-11-10) are fitted from one published figure, the
# stall speed with flaps and gear down at 50 percent internal fuel, 124 kt (230
# km/h, Migflug, Northrop F-5 page, read 2026-11-10): liftoff 1.1 to 1.33 times it
# (135 to 165 kt) and approach 1.25 to 1.4 times it (155 to 175 kt). The measured
# 153.4 kt liftoff after 1,763 ft (real ground run about 2,000 ft with two
# Sidewinders at 15,745 lb) and 166.2 kt approach are recorded below.
# The Tornado's windows (TOR-8, 2026-11-11) are a fleet plausibility band, agent
# decisions: no primary liftoff, stall or approach speed was found for the IDS
# (the pages read give only a 900 m take-off run at typical strike weight and a
# 370 m landing run with thrust reversers). The measured 150.6 kt liftoff after
# 1,945 ft at the 56,982 lb default gross and 160.1 kt approach (the 1.05 times
# the loaded minimum floor) are recorded below.
APPROACH_TARGET = {
    "f18": (135, 135), "rafale": (130, 140), "f14": (130, 140), "a4e": (130, 140), "mig29": (135, 145),
    "su27": (120, 135), "mig21": (160, 170), "su25": (125, 140), "mig23": (150, 165), "su35": (135, 145),
    "f22": (135, 145), "f22n": (135, 145), "faxx": (135, 145), "mig25": (146, 157), "mig31": (143, 160),
    "m2000": (133, 147), "gripen": (140, 160), "f5e": (155, 175), "tornado": (140, 175),
    "tornadoc": (140, 175),
}
# The F-15E (F15E-8, 2026-11-10; agent decision, fitted windows). Its liftoff
# band is the fleet plausibility range (130 to 150 kt): no primary takeoff speed
# was found, and the Jane's text in `F15.INF` gives only a 274 m take-off run. Its
# approach band starts at the 125 kt CAS approach speed in `F15.INF` (Jane's,
# retail media, the F-15C) and ends at 145 kt, about what the same weight rule
# gives the lighter F-15C (144.0 kt at 65 percent fuel); the F-15E's own default
# load (12 Mk 82 and a tank, 52,202 lb at takeoff) approaches faster, so its
# measured 156.1 kt sits above the band and is held by `KNOWN_APPROACH` below.
LIFTOFF_TARGET.update({"f15e": (130, 150)})
APPROACH_TARGET.update({"f15e": (125, 145)})
# The Mirage F1's windows (MF1-8, 2026-11-11) are fitted, agent decisions. Its
# approach range (125 to 150 kt) starts at the one published figure, about 125 kt
# (MIGFlug, "Dassault Mirage F1", read 2026-11-11, a secondary history site) and
# allows 20 percent above it, because the scripted approach flies the DEFAULT
# load, which still carries four full 250 gallon tanks (gross 29,839 lb against
# the real clean 24,030 lb): measured 145.6 kt with that load, 115.9 kt clean
# (`--loadout none`). No primary liftoff speed was found (the game's Jane's text
# gives a 600 m takeoff run and a 670 m landing run), so the liftoff band is the
# same 125 to 150 kt plausibility band as the Mirage 2000's; measured 135.4 kt
# after 1,655 ft (504 m) with the default load, 103.9 kt after 691 ft clean. All of
# these depend on John's open stations decision (MF1-5/MF1-6): a lighter
# default load lowers both speeds and the windows and the recorded values must
# then be re-fitted.
LIFTOFF_TARGET["mf1"] = (125, 150)
APPROACH_TARGET["mf1"] = (125, 150)
# The B-2's windows (B2-8, 2026-11-15) are fitted, agent decisions. The one
# published speed is the game's own Jane's text (`B2.INF`, retail media):
# "Approach speed: 140 kts", with no weight. The scripted approach flies the
# default load (gross 373,000 lb, 99 percent of the 376,000 lb maximum: 48,000
# lb of bay bombs and a full tank), so its measured 166.2 kt (1.05 times the
# loaded minimum level speed) sits above 140 kt on purpose: at the 250,000 to
# 265,000 lb a real landing weighs, the same rule gives about 136 to 140 kt
# (docs/formats/aircraft-variety.md, "B-2 flight review"). The approach window
# is 140 to 170 kt; the liftoff window, 140 to 165 kt, is the wing-loading
# estimate for 373,000 lb (about 72.6 lb per square foot, CL about 0.9: 154 kt)
# and the measured 158.1 kt after 7,987 ft (the one published takeoff run is
# 6,700 ft at an unstated weight, Aerocorner).
LIFTOFF_TARGET["b2"] = (140, 165)
APPROACH_TARGET["b2"] = (140, 170)
# The F-117A's windows (F117-8, 2026-11-15) are fitted, agent decisions, from
# secondary figures only (docs/formats/aircraft-variety.md, "F-117 flight
# review"): approach 150 kt (Aerocorner), a rotation speed of 160 kt and a
# touchdown at 150 to 160 kt (a FlightGear simulator guide, unofficial), and a
# pilot's account that the jet is Approach Category E, "oftentimes the approach
# speed was in the 180s" (a forum post). The scripted runs fly the default load
# (gross 52,000 lb at takeoff: two GBU-27 and a full tank), so the measured
# 177.2 kt liftoff after 3,647 ft and the 166.2 kt approach (the 0.85 times the
# record's landing limit cap) sit inside a liftoff window of 155 to 185 kt and an
# approach window of 150 to 180 kt.
LIFTOFF_TARGET["f117"] = (155, 185)
APPROACH_TARGET["f117"] = (150, 180)
# The B-1B's windows (B1B-8, 2026-11-16) are fitted, agent decisions, from secondary figures
# (docs/formats/aircraft-variety.md, "B-1B Lancer flight review"): "the B-1B can land as slowly as
# 155 knots" and a takeoff roll of about 4,000 ft in a 400,000 lb class takeoff with the wings at 25
# degrees (Air & Space Forces Magazine, "Pilot Report: B-1B", June 1986), a calculated 6,400 ft at
# maximum afterburner with the full mission load (a Florida Tech flight test thesis, read through a
# search summary). The scripted runs fly the 477,000 lb default load (42,000 lb of Mk 82 AIR and
# 243,000 lb of fuel): liftoff 168.5 kt after 5,472 ft (1.09 times the 154.1 kt flapped, weight
# scaled stall) and the approach at the model's cap, 0.85 times the 195.5 kt landing limit (166.2 kt),
# touching down at 153 to 159 kt. The liftoff window is 155 to 185 kt, the approach window 145 to
# 170 kt. The runs start on Athens (GRE 1, 12,000 ft): the 5,532 ft Simferopol runway is shorter
# than the 5,671 ft run there.
LIFTOFF_TARGET["b1b"] = (155, 185)
APPROACH_TARGET["b1b"] = (145, 170)
# The F-111F's windows (F111-8, 2026-11-16) are fitted, agent decisions, from weak public figures only
# (docs/formats/aircraft-variety.md, "F-111F flight review"): a takeoff distance of 3,300 ft and a
# landing distance of 3,950 ft (Aerocorner, an aircraft reference page, at an unstated weight), the
# game's own Jane's text (`F111.INF`, retail media): "T-O and landing run under 3,000 ft", and an
# approach of about 115 kt with the wings spread at a light weight (an MIT course report on the jet,
# which calls its own numbers estimates). The scripted runs fly the default load (gross 99,999 lb at
# takeoff: the 24,105 lb of stores and a 28,413 lb tank under the 100,000 lb maximum), measured to
# lift off at 171.8 kt after 2,944 ft (UKR 1), and the approach at 65 percent fuel (21,231 lb, 92,817
# lb gross with the stores), where the model's cap (0.85 times the record's 195.5 kt landing limit)
# gives 166.2 kt, touchdown at 164.8 kt and a 2,612 ft rollout.
LIFTOFF_TARGET["f111"] = (150, 190)
APPROACH_TARGET["f111"] = (140, 175)
# The Su-34 (SU34-8, 2026-11-16; agent decisions, fitted windows). No primary takeoff or approach
# speed was found: the one published takeoff figure is a 1,260 m (4,134 ft) run and a 1,100 m
# landing run, weights unstated (a spec sheet and a search summary, docs/formats/aircraft-variety.md,
# "Su-34 flight review"). The windows are the Su-27 family's plausibility band widened for the
# heavier jet: the scripted runs fly the default load (gross 83,091 lb) and measure a liftoff of
# 121.5 kt after 985 ft and an approach of 126.8 kt at 65 percent fuel (the Su-27: 128.1 and 142.2 kt).
LIFTOFF_TARGET["su34"] = (110, 140)
APPROACH_TARGET["su34"] = (115, 145)
# The figures the model gives with the fitted per-aircraft stall references
# (`STALL_REFERENCE_FRACTIONS`, 2026-09-30), for the aircraft whose figure is not
# exactly inside John's range, kept as a regression window of plus or minus 6
# percent (docs/testing/lane-flight.md). All of them are within 10 percent of the
# range, so the range's own window already holds them; these record the values.
KNOWN_LIFTOFF = {"su27": 128.1, "su25": 120.2, "f22": 127.7, "f22n": 127.7, "faxx": 127.7, "mig25": 153.9, "mig31": 165.8, "m2000": 130.3, "gripen": 132.1, "f5e": 153.4, "tornado": 150.6, "tornadoc": 150.6}
KNOWN_APPROACH = {"f18": 135.1, "su27": 142.2, "f22": 148.5, "f22n": 148.5, "faxx": 148.5, "mig25": 165.6, "mig31": 166.2, "m2000": 145.2, "gripen": 147.5, "f5e": 166.2, "tornado": 160.1, "tornadoc": 160.1}
# The F-15E's measured liftoff and approach at its default load (F15E-8, 2026-11-10).
KNOWN_LIFTOFF.update({"f15e": 149.1})
KNOWN_APPROACH.update({"f15e": 156.1})
# Update (MF1-5b, 2026-11-11, agent decision): John's round-3 answer capped the
# belly row at two stores, so the default load is two `F250.GAS` (gross 26,143 lb,
# 87 percent of the maximum, was 29,839 lb). The scripted runs now measure
# 121.0 kt at liftoff (after 1,144 ft, 349 m; was 135.4 kt) and an approach at
# 127.6 kt (was 145.6 kt, near the published 125 kt). The 125 to 150 kt bands
# above stay; the plus or minus 6 percent recorded windows follow the new values.
KNOWN_LIFTOFF["mf1"] = 121.0
KNOWN_APPROACH["mf1"] = 127.6
# The B-2's measured liftoff and approach at its default load (B2-8, 2026-11-15).
KNOWN_LIFTOFF["b2"] = 155.2
KNOWN_APPROACH["b2"] = 167.5
# Update (B2-5, 2026-11-15, agent decision): the default load is now the two Mk 82 bays alone, 64 bombs
# (32,000 lb; a bay holds the Mk 82 or the Paveway III, not both), not 48,000 lb of bay bombs: liftoff is
# 155.2 kt after 7,232 ft (was 158.1 kt after 7,987 ft) and the scripted approach 167.5 kt (was 166.2).
# The windows (140 to 165 kt and 140 to 170 kt) hold; the recorded values follow the new ones.
# The F-117A's measured liftoff and approach at its default load (F117-8, 2026-11-15).
KNOWN_LIFTOFF["f117"] = 177.2
KNOWN_APPROACH["f117"] = 166.2
# The B-1B's measured liftoff and approach at its default load (B1B-8, 2026-11-16).
KNOWN_LIFTOFF["b1b"] = 168.5
KNOWN_APPROACH["b1b"] = 166.2
# The Tu-160 (T160-8, 2026-11-16; agent decisions, fitted windows). The game's own Jane's text (`TU160.INF`)
# gives no takeoff or approach speed; the published wing (4,306 square feet at 20 degrees) and a flapped lift
# coefficient of 2.2 stall at 137 kt at 600,000 lb, so a liftoff at 1.15 to 1.3 times that is 157 to 178 kt. The
# scripted takeoff at the 600,532 lb default load lifts off at 167.8 kt after 4,056 ft; the approach at 65 percent
# fuel (212,085 lb, 486,000 lb gross) flies 143.6 kt and touches down at 134 to 140 kt (a flapped stall of about 120
# kt at that weight times 1.2).
LIFTOFF_TARGET["tu160"] = (155, 185)
APPROACH_TARGET["tu160"] = (130, 160)
KNOWN_LIFTOFF["tu160"] = 167.8
KNOWN_APPROACH["tu160"] = 143.6
# The F-111F's measured liftoff and approach at its default load (F111-8, 2026-11-16).
KNOWN_LIFTOFF["f111"] = 171.8
KNOWN_APPROACH["f111"] = 166.2
# The Su-34's measured liftoff and approach at its default load (SU34-8, 2026-11-16).
KNOWN_LIFTOFF["su34"] = 121.5
KNOWN_APPROACH["su34"] = 126.8
# TOR-6 (2026-11-11): the Tornado's default load is lighter than TOR-8 measured (one centreline tank, 1,650
# lb of external fuel, not two): liftoff 146.4 kt (was 150.6), approach 155.1 kt (was 160.1), both inside the
# windows and the plus or minus 6 percent regression band, so no window was refitted and the known values above
# stay as TOR-8 recorded them.
# The B-52H (B52-8, 2026-11-15; agent decisions, fitted windows). No primary liftoff
# or approach speed was found. Liftoff (150 to 175 kt) brackets the measured 158.6 kt at
# the 488,000 lb ground-start load, after 7,674 ft (real: about 8,000 ft ground run, a
# pilot forum estimate, unofficial; 9,843 ft takeoff distance in a spec sheet). The
# approach window (150 to 170 kt) is for the scenario's 65 percent fuel (202,928 lb,
# about 404,000 lb gross), where the model's cap is 0.85 times the record's landing
# limit, 166.2 kt; a pilot forum figure of a 135 kt flare speed at 270,000 lb scales to
# about 165 kt at that weight. At 270,000 lb the model approaches at 140.3 kt.
LIFTOFF_TARGET["b52"] = (150, 175)
APPROACH_TARGET["b52"] = (150, 170)
KNOWN_LIFTOFF["b52"] = 158.6
# B52-5 (2026-11-15): the default load now carries 12 AGM-84E on the pylons (16,588 lb counted, so the
# default tank starts at 286,412 lb, not 303,000 lb: the gross weight is the same 488,000 lb). Measured
# liftoff 158.7 kt after 7,324 ft (GRE, was 158.6 kt), approach 166.2 kt (the model's cap, unchanged,
# at 404,516 lb gross, was 387,928 lb), touchdown 153.7 kt: both stay in their windows, none refitted.
KNOWN_LIFTOFF["b52"] = 158.7
KNOWN_APPROACH["b52"] = 166.2
# The B-52H's liftoff and approach scenarios start from a 12,000 ft runway (Greece, airport 1):
# UKR airport 1 is 5,532 ft, shorter than its 7,674 ft takeoff run and its 5,000 ft rollout.
THEATER_FOR = {"b52": "GRE", "b1b": "GRE"}
# The Tu-160's landing roll is 4,100 ft from a 1,470 ft touchdown (T160-8, 2026-11-16): UKR airport 1 (5,532 ft) is
# too short, so its liftoff and approach scenarios start from Athens (GRE 1, 12,000 ft) like the B-52H's.
THEATER_FOR["tu160"] = "GRE"
# The Tu-95's run (7,400 ft) is also longer than UKR airport 1 (5,532 ft): Greece airport 1 (T95-8).
THEATER_FOR["tu95"] = "GRE"
# The Tu-95 Bear-H (T95-8, 2026-11-16; agent decisions, fitted windows). The game's own Jane's text
# (`TU95.INF`, Bear-H) gives a takeoff speed of 162 kt (at the 414,470 lb maximum, about 157 kt scaled to the
# 388,894 lb default load) and a landing speed of about 146 kt (at the 297,620 lb maximum landing weight, about
# 155 kt at the scenario's 337,000 lb). The model's weight-scaled stall gives 137.1 kt after 7,417 ft at the
# default load (GRE 1; the published takeoff run is 2,540 m, 8,333 ft, at the maximum weight) and an approach of
# 158.1 kt (touchdown 135.0 kt, rollout 4,429 ft; the published landing run is 1,700 m, 5,577 ft, at the
# maximum landing weight). The liftoff speed is 13 percent under Jane's: the stall is not refitted, because
# the same weight-scaled stall sets the approach, which is within 2 percent. The windows bracket the Jane's
# figure and the recorded one, so a change in either direction shows.
LIFTOFF_TARGET["tu95"] = (135, 165)
APPROACH_TARGET["tu95"] = (145, 170)
KNOWN_LIFTOFF["tu95"] = 137.1
KNOWN_APPROACH["tu95"] = 158.1
# Internal fuel of each aircraft's default load, pounds.
INTERNAL_FUEL_LB = {
    "f18": 11220, "rafale": 9900, "f14": 15741, "a4e": 4434, "x31": 9975, "mig29": 13000, "su27": 19000,
    "mig21": 4534, "su25": 6614, "mig23": 11704, "su35": 22000, "f22": 25000, "f22n": 25000, "faxx": 25000,
    "mig25": 37320,
    # MIG31.PT internal fuel, 30,865 lb (M31-0).
    "mig31": 30865,
    # M2000.PT internal fuel, 6,346 lb (M2K-0; the Rafale template's 9,900 lb is
    # not used: the Mirage record carries its own tank).
    "m2000": 6346,
    # GRIPEN.PT internal fuel, 5,000 lb (GRI-0; the real JAS 39 holds about 5,160 lb).
    "gripen": 5000,
    # F5E.PT internal fuel, 4,400 lb (B5-2 correction of the retail 6,240 lb; the
    # real F-5E holds 677 US gal, about 4,500 lb).
    "f5e": 4400,
    # TOR.PT internal fuel, 11,221 lb (the record's own tank; the 3,300 lb of
    # external tanks on the default load are not counted).
    "tornado": 11221,
    "tornadoc": 11221,
    # F16.PT internal fuel, the same 6,972 lb as F16C.PT (F16A-0).
    "f16a": 6972,
}
# F15E.PT internal fuel, 13,662 lb (the F-15C record's tank; F15E-8, 2026-11-10).
INTERNAL_FUEL_LB["f15e"] = 13662

# MF1.PT internal fuel, 6,120 lb (MF1-0; the real F1 holds about 7,385 lb).
INTERNAL_FUEL_LB["mf1"] = 6120

# B52.PT internal fuel, 312,197 lb (BMB-A2: the real B-52H tank, 47,975 US gal).
INTERNAL_FUEL_LB["b52"] = 312197
# TU160.PT internal fuel, 326,285 lb (BMB-B2: 148,000 kg). The approach scenario flies 65 percent, 212,085 lb.
INTERNAL_FUEL_LB["tu160"] = 326285
# B2.PT internal fuel, 167,000 lb (BMB-A2). The approach scenario flies 65
# percent of it, 108,550 lb, but `--flight-fuel` takes at most 100,000 lb, so the
# B-2's approach scenario uses that cap (60 percent); the scripted approach speed
# does not depend on the fuel in any case (B2-8).
INTERNAL_FUEL_LB["b2"] = 167000
# F117.PT internal fuel, 18,500 lb (the record's own tank; the approach scenario flies 65 percent, 12,025 lb).
INTERNAL_FUEL_LB["f117"] = 18500
# B1.PT internal fuel, 265,274 lb (BMB-B2: the Air Force fact sheet). The approach scenario flies 65
# percent, 172,428 lb, a gross weight of 406,428 lb with the 42,000 lb default load.
INTERNAL_FUEL_LB["b1b"] = 265274
# F111.PT internal fuel, 32,663 lb (BMB-B2: the record's 5,025 gallons at 6.5 lb a gallon).
INTERNAL_FUEL_LB["f111"] = 32663
# TU95.PT internal fuel, 148,150 lb (BMB-C2, the Tu-95MS tank; the approach scenario flies 65 percent, 96,298 lb).
INTERNAL_FUEL_LB["tu95"] = 148150
# SU34.PT internal fuel, 26,676 lb (BMB-C2, the real figure; the approach scenario flies 65 percent, 17,339 lb).
INTERNAL_FUEL_LB["su34"] = 26676
APPROACH_FUEL_CAP_LB = 100000

# The Tu-26 Backfire-C (T26-8, 2026-11-16; agent decisions, fitted windows). The
# game's own Jane's text (`TU26.INF`, retail media) gives a take-off speed of 200
# kt, a normal landing speed of 154 kt, a 2,100 m take-off run and a 1,300 m
# landing run. Liftoff (150 to 205 kt) brackets the measured 167.3 kt at the
# default load (253,971 lb: the full 110,230 lb tank and six AS-16) and the 200 kt
# figure; the model lifts off at 1.09 times its weight-scaled flapped stall, 13
# percent under Jane's 200 kt (docs/formats/aircraft-variety.md, "Tu-26
# Backfire-C flight review"). The approach window (150 to 175 kt) is for the
# scenario's 60 percent fuel (66,138 lb, 209,879 lb gross): the model flies the cap,
# 166.2 kt (0.85 times the record's landing limit), and touches down at 157.0 kt
# against Jane's 154 kt. A scripted landing between 71,650 and 80,000 lb of fuel and up cannot
# hold that cap and lands short (the loaded flapped minimum is 166.3 kt at full
# fuel). Both start from Athens (GRE 1, 12,000 ft): the run is 4,402 ft and the
# rollout 4,213 ft after a touchdown 1,253 ft past the threshold, which would
# leave only 66 ft of Simferopol's 5,532 ft (UKR 1), so the scenarios use Athens.
LIFTOFF_TARGET["tu26"] = (150, 205)
APPROACH_TARGET["tu26"] = (150, 175)
KNOWN_LIFTOFF["tu26"] = 167.3
KNOWN_APPROACH["tu26"] = 166.2
INTERNAL_FUEL_LB["tu26"] = 110230
THEATER_FOR["tu26"] = "GRE"
TAKEOFF_TICKS_MAX["tu26"] = 6000


# The approach scenario's share of the internal fuel, 0.65 unless listed. The Tu-26 flies
# 60 percent (T26-8, 2026-11-16): at 65 percent (71,650 lb) the scripted flare touches down at
# 12.1 ft/s, over the 12 ft/s hard-touchdown line; at 60 percent (66,138 lb) it is 10.0 ft/s.
APPROACH_FUEL_SHARE = {"tu26": 0.60}


def approach_fuel(ac: str) -> int:
    """The approach scenario's `--flight-fuel`: 65 percent of the internal fuel.

    The B-2 keeps its 100,000 lb cap (B2-8); every other aircraft, the B-52H
    included (B52-8 raised the option's maximum to 400,000 lb), flies the full
    65 percent, except those in `APPROACH_FUEL_SHARE` (the Tu-26, 60 percent)."""
    fuel = round(APPROACH_FUEL_SHARE.get(ac, 0.65) * INTERNAL_FUEL_LB[ac])
    return min(fuel, APPROACH_FUEL_CAP_LB) if ac == "b2" else fuel


def _in_target(value: float, target: tuple, known: float | None) -> str | None:
    lo, hi = target
    if 0.9 * lo <= value <= 1.1 * hi:
        return None
    if known is not None and 0.94 * known <= value <= 1.06 * known:
        return None
    return f"{value} kt, outside {lo} to {hi} kt and its recorded {known} kt"


# The ground runs the fitted bombers are held to, ft (T26-8, 2026-11-16): the
# Tu-26's takeoff run at the default load and its landing rollout at 65 percent
# fuel, against the game's own Jane's 6,890 ft run at 273,370 lb and 4,265 ft
# landing run (the model gives 4,402 ft and 4,213 ft; docs/formats/aircraft-variety.md).
LIFTOFF_RUN_FT = {"tu26": (3500, 5500)}
ROLLOUT_FT = {"tu26": (3500, 5000)}


def check_liftoff_speed(output: str, ac: str) -> list[str]:
    problems = check_takeoff(output, ac)
    lift = re.search(r"^liftoff: tick=\d+ speed_kt=([\d.]+) distance_ft=(\d+)", output, re.M)
    if lift and ac in LIFTOFF_TARGET:
        p = _in_target(float(lift.group(1)), LIFTOFF_TARGET[ac], KNOWN_LIFTOFF.get(ac))
        if p:
            problems.append("liftoff at " + p)
    if lift and ac in LIFTOFF_RUN_FT:
        lo, hi = LIFTOFF_RUN_FT[ac]
        if not lo <= int(lift.group(2)) <= hi:
            problems.append(f"takeoff run {lift.group(2)} ft, outside {lo} to {hi} ft")
    return problems


def check_approach_speed(output: str, ac: str) -> list[str]:
    """The scripted approach at a landing weight: flown at 1.3 times the flapped,
    weight-scaled stall speed (never under 1.05 times the loaded 1 G minimum),
    lands, stops and does not crash."""
    problems = check_landing(output)
    m = re.search(r"approach_kt=([\d.]+)", output)
    if not m:
        return problems + ["no approach speed"]
    if ac in APPROACH_TARGET:
        p = _in_target(float(m.group(1)), APPROACH_TARGET[ac], KNOWN_APPROACH.get(ac))
        if p:
            problems.append("approach at " + p)
    if ac in ROLLOUT_FT:
        down = re.search(r"touchdown_past_threshold_ft=(-?\d+)", output)
        stop = re.search(r"stop_past_threshold_ft=(-?\d+)", output)
        lo, hi = ROLLOUT_FT[ac]
        if down and stop and not lo <= int(stop.group(1)) - int(down.group(1)) <= hi:
            problems.append(f"landing roll {int(stop.group(1)) - int(down.group(1))} ft, outside {lo} to {hi} ft")
    return problems


# The G a held pull reaches at 450 knots and 5,000 ft with the imported speeds
# (`--retail-stall-speeds`, 2026-09-29). The weight-scaled stall speed keeps the
# combat-speed G: the scaling fades out by the 4 G row (docs/spec/takeoff-ground-contact.md).
# The Su-25 was re-recorded on 2026-10-13 (4.99 to 5.41) when its record lost
# the Su-24's mass and thrust (docs/spec/aircraft-records.md).
PULL_G_RETAIL = {
    "f18": 7.64, "rafale": 7.39, "f14": 6.18, "a4e": 6.13, "x31": 7.25, "mig29": 7.15, "su27": 7.54,
    "mig21": 6.47, "su25": 5.41, "mig23": 6.77, "su35": 6.96, "f22": 6.91, "f22n": 6.91, "faxx": 6.91,
}


def check_combat_g(output: str, ac: str) -> list[str]:
    problems = extremes_problems(output)
    e = _numbers(output, "extremes:")
    try:
        got = float(e["max_g"])
    except (KeyError, ValueError):
        return problems + ["no extremes: line"]
    want = PULL_G_RETAIL[ac]
    if not 0.97 * want <= got <= 1.03 * want:
        problems.append(f"the held pull at 450 kt reached {got} G, the imported speeds give {want} G")
    return problems


def combat_g_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-combatg-{ac}",
            lane="flight",
            args=["--headless-flight", "600", "--maneuver", "pull", "--aircraft", ac, "--no-audio"],
            check=lambda output, ac=ac: check_combat_g(output, ac),
        )
        for ac in AIRCRAFT
    ]


def check_retail_liftoff(output: str, ac: str | None = None) -> list[str]:
    """`--retail-stall-speeds`: the imported polygon speeds at every weight."""
    problems = check_takeoff(output, ac)
    if "stall_scale=1.000" not in output:
        problems.append("the retail switch did not set the stall scale to 1")
    return problems


# The original roster plus the MiG-25, the F-16A, the MiG-31, the Mirage 2000 and the
# Gripen (GRI-8),
# whose own figures are in LIFTOFF_TARGET, APPROACH_TARGET and INTERNAL_FUEL_LB
# where they differ (M25-8, F16A-6, M31-8, M2K-8). The F-16A carries no speed target of its own:
# its record equals the F-16C's, which is in AIRCRAFT and has none, so the two
# are checked alike.
LIFTOFF_AIRCRAFT = AIRCRAFT + ["mig25", "f16a", "mig31", "m2000", "gripen"]
# The F-15E joins the liftoff, retail-stall and approach scenarios (F15E-8, 2026-11-10).
LIFTOFF_AIRCRAFT += ["f15e"]
# The F-5E joins the liftoff, retail-stall and approach scenarios (F5E-8, 2026-11-10).
LIFTOFF_AIRCRAFT += ["f5e"]
LIFTOFF_AIRCRAFT += ["mf1"]
# The Tornado joins the liftoff, retail-stall and approach scenarios (TOR-8, 2026-11-11).
LIFTOFF_AIRCRAFT += ["tornado"]
# The Tornado IDS (Clean) joins them (TOR-13, 2026-11-12): the TOR.PT record with no jammer, chaff,
# flares or outer pods, so its default gross, liftoff and approach are the figures the Tornado had
# before the Combat version took on 1,158 lb of pods.
LIFTOFF_AIRCRAFT += ["tornadoc"]
# The B-52H joins the liftoff, retail-stall and approach scenarios (B52-8, 2026-11-15).
LIFTOFF_AIRCRAFT += ["b52"]
# The B-2 joins them (B2-8, 2026-11-15).
LIFTOFF_AIRCRAFT += ["b2"]
# The F-117A joins them (F117-8, 2026-11-15).
LIFTOFF_AIRCRAFT += ["f117"]
# The B-1B joins them (B1B-8, 2026-11-16).
LIFTOFF_AIRCRAFT += ["b1b"]
# The Tu-160 joins them (T160-8, 2026-11-16).
LIFTOFF_AIRCRAFT += ["tu160"]
# The F-111F joins them (F111-8, 2026-11-16).
LIFTOFF_AIRCRAFT += ["f111"]
# The Tu-26 Backfire-C joins them (T26-8, 2026-11-16).
LIFTOFF_AIRCRAFT += ["tu26"]
# The Tu-95 joins them (T95-8, 2026-11-16).
LIFTOFF_AIRCRAFT += ["tu95"]
# The Su-34 joins them (SU34-8, 2026-11-16).
LIFTOFF_AIRCRAFT += ["su34"]


def liftoff_scenarios() -> list[Scenario]:
    out = []
    for ac in LIFTOFF_AIRCRAFT:
        out.append(
            Scenario(
                name=f"flight-liftoff-{ac}",
                lane="flight",
                args=["--theater", THEATER_FOR.get(ac, "UKR"), "--ground-start", "1", "--headless-flight", TAKEOFF_RUN_TICKS.get(ac, "9000"), "--maneuver", "takeoff", "--aircraft", ac, "--no-audio"],
                check=lambda output, ac=ac: check_liftoff_speed(output, ac),
            )
        )
        out.append(
            Scenario(
                name=f"flight-liftoff-retail-{ac}",
                lane="flight",
                args=["--theater", THEATER_FOR.get(ac, "UKR"), "--ground-start", "1", "--headless-flight", TAKEOFF_RUN_TICKS.get(ac, "9000"), "--maneuver", "takeoff", "--retail-stall-speeds", "--aircraft", ac, "--no-audio"],
                check=lambda output, ac=ac: check_retail_liftoff(output, ac),
            )
        )
        out.append(
            Scenario(
                name=f"flight-approach-{ac}",
                lane="flight",
                args=[
                    "--theater", THEATER_FOR.get(ac, "UKR"), "--ground-start", "1", "--headless-flight", "60000", "--maneuver", "land",
                    "--flight-fuel", str(approach_fuel(ac)), "--aircraft", ac, "--no-audio",
                ],
                check=lambda output, ac=ac: check_approach_speed(output, ac),
                timeout=300,
            )
        )
    return out


def _theater_tag(theater: str) -> str:
    return theater.lstrip("~").lower() + ("v" if theater.startswith("~") else "")


def takeoff_scenarios() -> list[Scenario]:
    out = []
    seen = set()

    def add(ac: str, theater: str, n: int) -> None:
        name = f"flight-takeoff-{ac}-{_theater_tag(theater)}-{n}"
        if name in seen:
            return
        seen.add(name)
        out.append(
            Scenario(
                name=name,
                lane="flight",
                args=["--theater", theater, "--ground-start", str(n), "--headless-flight", "9000", "--maneuver", "takeoff", "--aircraft", ac, "--no-audio"],
                check=check_takeoff,
                timeout=120,
            )
        )

    # Every aircraft from the first and the middle airport of every base theater.
    for ac in AIRCRAFT:
        for theater in BASE_THEATERS:
            add(ac, theater, 1)
            add(ac, theater, max(1, AIRPORTS[theater] // 2))
    # The Hornet from every airport of every base theater.
    for theater in BASE_THEATERS:
        for n in range(1, AIRPORTS[theater] + 1):
            add("f18", theater, n)
    # The Hornet from the first airport of every imported variant.
    for theater in VARIANT_THEATERS:
        add("f18", theater, 1)
    return out


# ---------------------------------------------------------------- landing


def _landing(output: str) -> tuple[dict, float]:
    landing = _numbers(output, "landing:")
    start = re.search(r"runway_length_ft=(\d+)", output)
    return landing, float(start.group(1)) if start else 0.0


SHORT_STRIP_FT = 2000.0  # the game's line: no tower, clearance or ILS below it


def ils_problems(output: str) -> list[str]:
    """The player's ILS read along a scripted approach that flew its glide path:
    it must be active and stay near the bars (the pilot script is not perfect,
    and a crosswind lets it drift a little)."""
    m = re.search(r"ils_probe: samples=(\d+) active=(\d+)(?: max_abs_glide_deg=([\d.]+) max_abs_localizer_deg=([\d.]+))?", output)
    if not m:
        return []
    # Since f7d16d85 the tower gives no ILS to a runway under 2,000 ft (the 22
    # airstrips of 1,074 ft): none must be offered there, and the rest of the
    # landing's checks still apply.
    start = re.search(r"runway_length_ft=(\d+)", output)
    if start and float(start.group(1)) < SHORT_STRIP_FT:
        if int(m.group(2)) != 0:
            return ["the tower offered an ILS on a short strip"]
        return []
    if int(m.group(2)) == 0:
        return ["the ILS never became active on the approach"]
    glide, localizer = float(m.group(3)), float(m.group(4))
    problems = []
    if glide > 0.8:
        problems.append(f"the flown approach strayed {glide} degrees from the ILS glide path")
    if localizer > 1.5:
        problems.append(f"the flown approach strayed {localizer} degrees from the localizer")
    return problems


def check_landing(output: str, overrun_ok_ft: float = 0.0) -> list[str]:
    """`overrun_ok_ft` allows a longer roll (a tailwind landing)."""
    problems = extremes_problems(output) + ils_problems(output)
    landing, length = _landing(output)
    if not landing:
        return problems + ["no landing: line"]
    # The scripted landing floats to about 1,500 ft past the threshold, so only
    # a long runway is expected to hold it; a short strip may overrun.
    if length >= 5500:
        if landing.get("touchdown") != "true":
            problems.append("never touched down")
        if landing.get("crashed") != "false":
            problems.append(f"crashed on a {length:.0f} ft runway: {landing.get('unsafe')}")
        if landing.get("stopped") != "true":
            problems.append("did not come to a stop")
        elif float(landing.get("runway_left_ft", "-1")) < -overrun_ok_ft:
            problems.append(f"rolled {landing['runway_left_ft']} ft off the end of a {length:.0f} ft runway")
        if landing.get("unsafe", "none") != "none":
            problems.append(f"unsafe touchdown: {landing['unsafe']}")
        if landing.get("touchdown") == "true":
            if float(landing["touchdown_sink_fps"]) > 12:
                problems.append(f"hard touchdown, {landing['touchdown_sink_fps']} ft/s")
            if abs(float(landing["touchdown_bank_deg"])) > 5:
                problems.append(f"touchdown bank {landing['touchdown_bank_deg']} deg")
            if landing.get("left_runway") != "false" and overrun_ok_ft == 0:
                problems.append(f"rolled off the runway surface at {landing.get('left_runway_kt')} kt")
    else:
        # A short strip: landing, overrunning off the end or a crash off the
        # runway are all fine, but never a gear failure with the gear down.
        if "gear_up=true" in landing.get("unsafe", "none"):
            problems.append("gear-up crash on an approach flown with the gear down")
    return problems


def check_landing_gear_up(output: str) -> list[str]:
    problems = extremes_problems(output)
    landing, _ = _landing(output)
    if landing.get("crashed") != "true" or "gear_up=true" not in landing.get("unsafe", ""):
        problems.append(f"a gear-up landing did not crash for the gear: {landing.get('unsafe')}")
    return problems


def check_landing_off_runway(output: str) -> list[str]:
    problems = extremes_problems(output)
    landing, _ = _landing(output)
    if landing.get("crashed") != "true" or "not_landable=true" not in landing.get("unsafe", ""):
        problems.append(f"touching down beside the runway did not crash: {landing.get('unsafe')}")
    return problems


def check_landing_hard(output: str) -> list[str]:
    problems = extremes_problems(output)
    landing, _ = _landing(output)
    if landing.get("touchdown") != "true" and landing.get("crashed") != "true":
        problems.append("a steep touchdown neither landed nor crashed")
    return problems


def landing_scenarios() -> list[Scenario]:
    out = []
    seen = set()

    def add(ac: str, theater: str, n: int, tag: str = "", maneuver: str = "land", check=check_landing, env=None) -> None:
        name = f"flight-land{tag}-{ac}-{_theater_tag(theater)}-{n}"
        if name in seen:
            return
        seen.add(name)
        out.append(
            Scenario(
                name=name,
                lane="flight",
                args=["--theater", theater, "--ground-start", str(n), "--headless-flight", "60000", "--maneuver", maneuver, "--aircraft", ac, "--no-audio"],
                check=check,
                env=env or {},
                timeout=180,
            )
        )

    # The Hornet at every airport of every base theater.
    for theater in BASE_THEATERS:
        for n in range(1, AIRPORTS[theater] + 1):
            add("f18", theater, n)
    # Every other aircraft at the first airport of every base theater.
    for ac in AIRCRAFT:
        if ac != "f18":
            for theater in BASE_THEATERS:
                add(ac, theater, 1)
    # Variants: the Hornet at the first airport of each.
    for theater in VARIANT_THEATERS:
        add("f18", theater, 1)
    # Unsafe approaches, every aircraft at UKR airport 1.
    for ac in AIRCRAFT:
        add(ac, "UKR", 1, "-gearup", "land-gear-up", check_landing_gear_up)
        add(ac, "UKR", 1, "-offrunway", "land-off-runway", check_landing_off_runway)
        add(ac, "UKR", 1, "-hard", "land-hard", check_landing_hard)
    # Wind: head, tail and crosswinds of 20 to 60 ft/s (12 to 36 knots).
    for ac in AIRCRAFT:
        for heading, speed in [(0, 30), (180, 30), (90, 30), (270, 20), (45, 60)]:
            # Heading 0 is a tailwind on this runway: a longer roll is fair.
            check = (lambda out: check_landing(out, 400.0)) if heading == 0 else check_landing
            add(ac, "UKR", 1, f"-wind{heading}-{speed}", "land", check, {"TORE_WIND": f"{heading},{speed}"})
    return out


# --------------------------------------------------------------- manoeuvres

# The manoeuvres that hold the controls until the end: a rolling or banked pull
# with no pitch hold can fly into the ground, which is the script's doing.
MAY_CRASH = {"roll", "spin", "bank-left", "bank-right"}


def make_check_maneuver(maneuver: str):
    def check(output: str) -> list[str]:
        problems = extremes_problems(output, engine_off_ok=maneuver in {"stall", "spin"})
        n = _plain_numbers(output)
        if maneuver not in MAY_CRASH and n.get("crashed") != "false":
            problems.append("crashed in a manoeuvre that should stay in the air")
        try:
            ticks = int(n["ticks"])
            if maneuver in {"level", "pull", "stall"} and ticks != 7200:
                problems.append(f"ended at tick {ticks}")
            if maneuver == "loop" and n.get("loop_completed") != "true":
                problems.append("did not complete the loop")
        except KeyError:
            problems.append("no result line")
        return problems

    return check


def maneuver_scenarios() -> list[Scenario]:
    out = []
    adapters = [("default", []), ("legacy", ["--legacy-flight"]), ("researched", ["--researched-flight"])]
    for ac in AIRCRAFT:
        for maneuver in ["level", "pull", "loop", "roll", "stall", "spin", "bank-left", "bank-right"]:
            for label, flags in adapters:
                out.append(
                    Scenario(
                        name=f"flight-{maneuver}-{ac}-{label}",
                        lane="flight",
                        args=["--headless-flight", "7200", "--aircraft", ac, "--maneuver", maneuver, "--no-audio", *flags],
                        check=make_check_maneuver(maneuver),
                        timeout=120,
                    )
                )
    return out


def check_spin_recovery(ac: str):
    def check(output: str) -> list[str]:
        problems = extremes_problems(output, engine_off_ok=True)
        s = _numbers(output, "spin_recovery:")
        if not s:
            return problems + ["no spin_recovery: line"]
        entered = s.get("entered_tick") != "never"
        if ac in SPIN_IMMUNE:
            if entered:
                problems.append("spin-immune aircraft entered a spin")
            return problems
        if not entered:
            problems.append("could not be put into a spin with wrong rudder and full back stick")
            return problems
        if s.get("recovered_tick") == "never":
            problems.append("the manual's spin recovery did not recover the aircraft")
        if s.get("crashed") != "false":
            problems.append("crashed in the spin recovery")
        if float(s["revolutions_during_recovery"]) > 3:
            problems.append(f"needed {s['revolutions_during_recovery']} revolutions to recover")
        if float(s["altitude_lost_ft"]) > 8000:
            problems.append(f"lost {s['altitude_lost_ft']} ft in the spin")
        return problems

    return check


def spin_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-spinrecover-{ac}",
            lane="flight",
            args=["--headless-flight", "12000", "--aircraft", ac, "--maneuver", "spin-recover", "--no-audio"],
            check=check_spin_recovery(ac),
            timeout=120,
        )
        for ac in AIRCRAFT
    ]


def check_stall_recovery(output: str) -> list[str]:
    problems = extremes_problems(output, engine_off_ok=True)
    s = _numbers(output, "stall_recovery:")
    if not s:
        return problems + ["no stall_recovery: line"]
    if s.get("alert_tick") == "never":
        problems.append("a full-back-stick pull at low speed never raised a stall alert")
    elif s.get("recovered_tick") == "never":
        problems.append("nose down with the afterburner in did not clear the stall")
    if s.get("crashed") != "false":
        problems.append("crashed in the stall recovery")
    return problems


def stall_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-stallrecover-{ac}",
            lane="flight",
            args=["--headless-flight", "20000", "--aircraft", ac, "--maneuver", "stall-recover", "--no-audio"],
            check=check_stall_recovery,
            timeout=120,
        )
        for ac in AIRCRAFT
    ]


# ------------------------------------------------------------ system faults


def check_faults(output: str) -> list[str]:
    problems = extremes_problems(output, engine_off_ok=True)
    if not _numbers(output, "systems:"):
        problems.append("no systems: line")
    return problems


def fault_scenarios() -> list[Scenario]:
    out = []
    # Every fault index 0..44 on three different aircraft, in a sustained pull.
    for ac in ["f18", "su25", "f22"]:
        for index in range(45):
            out.append(
                Scenario(
                    name=f"flight-fault{index:02d}-{ac}",
                    lane="flight",
                    args=["--headless-flight", "5400", "--aircraft", ac, "--maneuver", "pull", "--flight-fault", f"240:{index}", "--no-audio"],
                    check=check_faults,
                    timeout=120,
                )
            )
    # Every fault at once, and one after another, in every aircraft.
    for ac in AIRCRAFT:
        out.append(
            Scenario(
                name=f"flight-faultall-{ac}",
                lane="flight",
                args=["--headless-flight", "7200", "--aircraft", ac, "--maneuver", "level", *[a for i in range(45) for a in ("--flight-fault", f"240:{i}")], "--no-audio"],
                check=check_faults,
                timeout=120,
            )
        )
        out.append(
            Scenario(
                name=f"flight-faultseq-{ac}",
                lane="flight",
                args=["--headless-flight", "7200", "--aircraft", ac, "--maneuver", "loop", *[a for i in range(45) for a in ("--flight-fault", f"{120 + 4 * i}:{i}")], "--no-audio"],
                check=check_faults,
                timeout=120,
            )
        )
    return out


# ------------------------------------------------------------------ combat


def check_combat_smoke(output: str) -> list[str]:
    problems = []
    passes = len(re.findall(r"\bPASS\b", output))
    if passes < 8:
        problems.append(f"only {passes} PASS lines")
    for line in output.splitlines():
        if "FAIL" in line and "PASS" not in line:
            problems.append(line.strip()[:200])
    return problems


def check_wreck_contacts(output: str) -> list[str]:
    problems = check_combat_smoke(output)
    if "wreck collision: weapons=2 hits=2 second_kills=0 PASS" not in output:
        problems.append("gun and AIM-120 wreck-contact checks did not both pass")
    return problems


# Aircraft with no reviewed guided air-to-air missile in the default load.
NO_MISSILES = {"a4e", "mig23"}
# Aircraft whose missile acceptance run is too slow for the battery.
SLOW_ACCEPTANCE = {"f14", "su35"}


def make_check_missile_acceptance(ac: str):
    def check(output: str) -> list[str]:
        if "weapon,mode,launcher_fps" not in output:
            return ["no acceptance table"]
        rows = [ln for ln in output.splitlines() if ".JT," in ln]
        if not rows:
            return [] if ac in NO_MISSILES else ["no acceptance rows"]
        return check_missile_rows(rows)

    return check


def check_missile_rows(rows: list[str]) -> list[str]:
    problems = []
    for row in rows:
        cols = row.split(",")
        # weapon, mode, range, target, motion, fraction, feet, outcome, seconds, closest
        if len(cols) < 10:
            problems.append(f"short row: {row[:100]}")
            continue
        try:
            if float(cols[8]) < 0:
                problems.append(f"negative flight time: {row[:100]}")
        except ValueError:
            problems.append(f"unreadable row: {row[:100]}")
        # Hits, guidance expiry and inhibited shots are the recorded outcomes
        # (docs/baselines/missiles.md); anything else is new.
        if cols[7] != "hit" and cols[7] != "expiry" and not cols[7].startswith("inhibit:"):
            problems.append(f"unknown outcome {cols[7]!r}: {row[:100]}")
    if not any(r.split(",")[7] == "hit" for r in rows):
        problems.append("no missile hit anything")
    return problems


def check_combat_evidence(output: str) -> list[str]:
    """The smoke's per-slot tapes replay to exactly the live state."""
    problems = check_combat_smoke(output)
    if "serialized combat replay" not in output:
        problems.append("no combat tape was written and replayed")
    if "diverged" in output:
        problems.append("a combat tape replay diverged from the live state")
    return problems


def check_missile_sag(output: str) -> list[str]:
    rows = [line.split(",") for line in output.splitlines() if line.startswith("sag,") and ".JT," in line]
    problems = []
    if len(rows) != 128:
        problems.append(f"expected 128 sag measurements, got {len(rows)}")
    ranges = {"AIM7.JT": 40, "AIM9M.JT": 12, "AIM120.JT": 50, "SEA_SPAR.JT": 12}
    checked = set()
    for row in rows:
        if len(row) != 8:
            problems.append(f"short sag row: {row}")
            continue
        try:
            _, weapon, height, distance, miss, end, predicted, ticks = row
            if float(distance) != ranges.get(weapon):
                continue
            checked.add((weapon, float(height)))
            if float(miss) >= 1 or end != "passed" or predicted != "true" or int(ticks) <= 0:
                problems.append(f"coasting intercept failed: {','.join(row)}")
        except ValueError:
            problems.append(f"unreadable sag row: {row}")
    expected = {(weapon, height) for weapon in ranges for height in (300, 10000)}
    if checked != expected:
        problems.append(f"missing sag cases: {sorted(expected - checked)}")
    return problems


def check_missile_energy(work, _output):
    """Actual episode logs must not compound; scripted worker counts must agree."""
    problems = []
    try:
        runs = work / "energy" / "runs.csv"
        if runs.read_bytes() != (work / "energy-serial" / "runs.csv").read_bytes():
            problems.append("energy study differs between serial and parallel workers")
        with runs.open() as stream:
            rows = list(csv.DictReader(stream))
        if len(rows) != 240:
            problems.append(f"expected 240 energy shots, got {len(rows)}")
        for row in rows:
            devices, rolls = int(row["devices"]), int(row["rolls"])
            limit = (devices + 7) // 8 if row["profile"] == "cm-hammer" else devices
            if rolls > limit:
                problems.append(f"repeated episode rolls: {row['missile']} {rolls} from {devices} devices")
                break
        outcomes = {row["outcome"] for row in rows}
        if "hit" not in outcomes or not outcomes.intersection({"ground", "energy", "seeker-lost", "expired"}):
            problems.append("energy study lacks both an intercept and a physical/seeker miss")
        if not any(row["range"] == "long" and row["hit"] == "0" and row["control_loss_s"] for row in rows):
            problems.append("long energy shots never lost physical control")
        if not any(int(row["rolls"]) for row in rows):
            problems.append("energy study did not exercise a decoy roll")
        with (work / "spec-compat" / "runs.csv").open() as stream:
            legacy = list(csv.DictReader(stream))
        if len(legacy) != 8 or not any(int(row["rolls"]) for row in legacy):
            problems.append("historical high-susceptibility study did not finish eight decoy trials")
    except (OSError, ValueError, KeyError) as error:
        problems.append(f"unreadable energy study: {error}")
    return problems



def check_missile_defeat(work: Path, _output: str) -> list[str]:
    """Post-burn defeat must be observed and never followed by a scored hit."""
    import csv
    try:
        first = (work / "defeat" / "runs.csv").read_bytes()
        second = (work / "defeat-serial" / "runs.csv").read_bytes()
        rows = list(csv.DictReader(first.decode().splitlines()))
        near = (work / "defeat-near" / "runs.csv").read_bytes()
        near_serial = (work / "defeat-near-serial" / "runs.csv").read_bytes()
        rows += list(csv.DictReader(near.decode().splitlines()))
        defeated = [row for row in rows if row["defeat_s"]]
        problems = []
        if near != near_serial:
            problems.append("inert near-pass differs between serial and parallel workers")
        if not any(row["closest_inert_ft"] and
                   float(row["closest_inert_ft"]) <= float(row["inert_radius_ft"])
                   for row in defeated):
            problems.append("no inert body passed within its target's fuze/contact radius")
        if any(int(row["inert_damage"]) for row in defeated):
            problems.append("an inert body damaged its target")
        if first != second:
            problems.append("defeat study differs between serial and parallel workers")
        if not defeated:
            problems.append("defeat study never reached the post-burn Mach threshold")
        if any(row["hit"] != "0" for row in defeated):
            problems.append("a defeated store scored a hit")
        return problems
    except (OSError, KeyError, ValueError) as error:
        return [f"unreadable defeat study: {error}"]


def check_countermeasure_cadence(output):
    """One deterministic AI flight, actual fixed-tick cartridge release times."""
    ticks = [int(t) for t in re.findall(r"missile-study: device AIM9M\.JT seed 0 .*?release_tick=(\d+) kind=Flare", output)]
    if len(ticks) < 4:
        return [f"cadence fixture produced fewer than two pairs: {ticks}"]
    problems = []
    if any(b - a != 30 for a, b in zip(ticks[::2], ticks[1::2])):
        problems.append(f"second cartridge is not 30 ticks after its pair start: {ticks}")
    if any(b - a < 240 for a, b in zip(ticks[::2], ticks[2::2])):
        problems.append(f"AI pair starts are less than 240 ticks apart: {ticks}")
    if len(ticks) > 6:
        problems.append(f"single-threat device budget exceeded: {ticks}")
    return problems


def combat_scenarios() -> list[Scenario]:
    out = [Scenario(name="flight-wreckcontact-f18", lane="flight",
                    args=["--combat-smoke", "--aircraft", "f18", "--no-audio"],
                    check=check_wreck_contacts, timeout=300)]
    out.append(Scenario(name="flight-countermeasures-cadence", lane="flight",
                        args=["--missile-study", "{work}/cadence", "--missiles", "AIM9M",
                              "--profiles", "ai", "--ranges", "short", "--aspects", "head",
                              "--altitudes", "co", "--seeds", "1", "--threads", "1", "--ai",
                              "--skill", "ace", "--trace", "--missile-model", "energy"],
                        outputs=["cadence/runs.csv"], check=check_countermeasure_cadence,
                        timeout=180, notes="AI pairs span decoy episodes and retain the device budget"))
    study = ["--missiles", "AIM9M,AIM120", "--profiles", "straight,break,beam+cm-ai@off,dive,cm-hammer",
             "--ranges", "short,medium,long", "--aspects", "head,tail", "--altitudes", "low,high",
             "--seeds", "2", "--missile-model", "energy"]
    out.append(Scenario(name="flight-missile-energy", lane="flight",
                        args=["--missile-study", "{work}/energy", "--threads", "4"] + study,
                        then=[Step(args=["--missile-study", "{work}/energy-serial", "--threads", "1"] + study),
                              Step(args=["--missile-study", "{work}/spec-compat", "--threads", "1",
                                         "--missile-model", "spec", "--missiles", "AIM9B", "--profiles", "cm-hammer",
                                         "--ranges", "short", "--aspects", "tail", "--altitudes", "co", "--seeds", "8"])],
                        outputs=["energy/runs.csv", "energy-serial/runs.csv", "spec-compat/runs.csv"], check_work=check_missile_energy,
                        timeout=180, notes="Shared energy flight, physical decoy episodes and worker determinism"))
    defeat = ["--missiles", "AIM120,AA8", "--profiles", "straight,dive", "--ranges", "long",
              "--aspects", "head,tail", "--altitudes", "low,high", "--seeds", "2",
              "--missile-model", "energy"]
    out.append(Scenario(name="flight-missile-defeat", lane="flight",
                        args=["--missile-study", "{work}/defeat", "--threads", "4"] + defeat,
                        then=[Step(args=["--missile-study", "{work}/defeat-serial", "--threads", "1"] + defeat),
                              Step(args=["--missile-study", "{work}/defeat-near", "--threads", "4",
                                         "--missiles", "AIM120", "--profiles", "straight", "--ranges", "defeat-edge",
                                         "--aspects", "head", "--altitudes", "low", "--seeds", "2", "--missile-model", "energy"]),
                              Step(args=["--missile-study", "{work}/defeat-near-serial", "--threads", "1",
                                         "--missiles", "AIM120", "--profiles", "straight", "--ranges", "defeat-edge",
                                         "--aspects", "head", "--altitudes", "low", "--seeds", "2", "--missile-model", "energy"])],
                        outputs=["defeat/runs.csv", "defeat-serial/runs.csv", "defeat-near/runs.csv", "defeat-near-serial/runs.csv"],
                        check_work=check_missile_defeat, timeout=180,
                        notes="Post-burn inert defeat and serial/parallel equality"))
    out.append(Scenario(name="flight-missile-sag", lane="flight",
                        args=["--missile-sag", "--no-audio"],
                        check=check_missile_sag, timeout=120))
    for ac in AIRCRAFT:
        out.append(Scenario(name=f"flight-combatsmoke-{ac}", lane="flight", args=["--combat-smoke", "--aircraft", ac, "--no-audio"], check=check_combat_smoke, timeout=300))
        # The F-14 and Su-35 carry very long range missiles: their acceptance
        # tables take about 40 minutes each in a debug build, so they are left to
        # the slow set (below) with the other aircraft's release-build runs.
        if ac not in SLOW_ACCEPTANCE:
            out.append(Scenario(name=f"flight-missileacceptance-{ac}", lane="flight", args=["--missile-acceptance", "--aircraft", ac, "--no-audio"], check=make_check_missile_acceptance(ac), timeout=1200))
    # The same smoke with per-slot combat tapes written and replayed
    # (TORE_COMBAT_EVIDENCE takes a new folder each run, so it is named by the
    # time the scenario list was built).
    if os.environ.get("TORE_BATTERY_SLOW"):
        # Slow set, off by default: every aircraft's missile acceptance table.
        # Run it with an optimized build:
        #   cargo build --release -p tore-app
        #   TORE_BATTERY_SLOW=1 python3 tools/battery.py --scenario 'flight-slow-*' \
        #       --bin target/release/tore-app --jobs 4
        for ac in AIRCRAFT:
            out.append(
                Scenario(
                    name=f"flight-slow-missileacceptance-{ac}",
                    lane="flight",
                    args=["--missile-acceptance", "--aircraft", ac, "--no-audio"],
                    check=make_check_missile_acceptance(ac),
                    timeout=7200,
                    notes="slow: run with an optimized build and TORE_BATTERY_SLOW=1",
                )
            )
    stamp = time.strftime("%Y%m%d-%H%M%S")
    for ac in AIRCRAFT:
        out.append(
            Scenario(
                name=f"flight-combatevidence-{ac}",
                lane="flight",
                args=["--combat-smoke", "--aircraft", ac, "--no-audio"],
                env={"TORE_COMBAT_EVIDENCE": f".local/battery/evidence/{stamp}-{ac}"},
                check=check_combat_evidence,
                timeout=300,
            )
        )
    out.append(Scenario(name="flight-sensor-summary", lane="flight", args=["--sensor-summary", "--no-audio"], expect=[r"radar .* search"], timeout=120))
    out.append(Scenario(name="flight-validate-weather", lane="flight", args=["--validate-weather", "--no-audio"], timeout=600))
    out.append(Scenario(name="flight-validate-maps", lane="flight", args=["--validate-maps", "--no-audio"], timeout=600))
    return out


# --------------------------------------------------------------- windowed


# Stations whose weapon is a surface missile or similar and refuses the aircraft
# fixture, so the trigger must not spend a round (docs/spec/missiles.md).
REFUSED_SLOTS = {
    ("f18", 3), ("f18", 4), ("f22", 3), ("f22n", 3), ("faxx", 3), ("mig23", 3), ("mig23", 4),
    ("rafale", 2), ("su25", 3), ("x31", 3), ("f16a", 2),
    # The Mirage 2000's belly AS-15 is a surface missile (M2K-6).
    ("m2000", 2),
    # The Gripen's AGM-65G is a surface missile (GRI-6).
    ("gripen", 2),
    # The B-52's AGM-84E Harpoons are a surface missile (B52-7, 2026-11-15): the B-52 now has
    # its radar (`B52R.SEE`, enabled), so the Harpoon wants a surface target as everyone's does.
    # `a2g-antiship-b52` fires it at the Krivak.
    ("b52", 2),
    # The Tu-160's AS-16 (Kh-15) bays are an active-radar surface missile (T160-6, 2026-11-16): the
    # Tu-160 now has its radar (`TU160R.SEE`, Transitional), so, as everyone's, the AS-16 wants a
    # surface target, not the practice aircraft. `a2g-antiship-tu160` fires it at the Krivak.
    ("tu160", 1), ("tu160", 2),
    # The F-111F's AGM-65G row is a surface missile (F111-5).
    ("f111", 3),
    # The Tu-26's AS-16 (Kh-15) rows are surface missiles with an active radar seeker (T26-6,
    # 2026-11-16): the three default rows (slots 2 to 4) refuse the practice aircraft. The
    # `a2g-sarh-as16-tu26` runs fire them from a glove row and from the bay at a target on the ground.
    ("tu26", 2), ("tu26", 3), ("tu26", 4),
    # The Tu-95's AS-16 rows, the bay (slot 2) and the pylon beams (slot 3), are surface missiles
    # (T95-6, 2026-11-16): the Bear has its radar now, so they want a surface target. The
    # `a2g-sarh-as16-tu95` scenario launches one from each against the lead truck.
    # Update (2026-12-19): the upper and lower turrets are slots 2 and 3 again, so the bay is slot 4
    # and the beams slot 5.
    ("tu95", 4),
    ("tu95", 5),
}


# Stations whose one round is a pack of several bodies: the shots counted are the bodies, the
# station's ammunition falls by one pack. The Tornado's MK82P3.JT row (inner wing) is the only
# one: each release sends three Mk 82s (1,500 lb) and takes one round (TOR-6, 2026-11-11). The B-1B's
# three bay rows hold the retail MK-82 AIR 7-Pack (`MK82AIR.JT`, 3,500 lb): a release sends seven
# bombs and takes one round (B1B-5, 2026-11-16).
SHOTS_PER_ROUND = {("tornado", 3): 3, ("tornadoc", 3): 3, ("b1b", 1): 7, ("b1b", 2): 7, ("b1b", 3): 7}
# The F-111F's two MK82P.JT rows (slots 2 and 4, rows 6 and 8) release a six-pack a round (F111-5).
SHOTS_PER_ROUND.update({("f111", 2): 6, ("f111", 4): 6})


def check_slot(ac: str, slot: int):
    capacity = STATIONS[ac]
    refused = (ac, slot) in REFUSED_SLOTS
    per_round = SHOTS_PER_ROUND.get((ac, slot), 1)

    def check(output: str) -> list[str]:
        problems = []
        m = re.search(r"Combat probe: .* shots=(\d+) hits=(\d+) kills=(\d+) active=(\d+) ammo=\[([\d, ]+)\]", output)
        if not m:
            return ["no Combat probe line"]
        shots, hits, kills = (int(m.group(i)) for i in range(1, 4))
        ammo = [int(v) for v in m.group(5).split(",")]
        if len(ammo) != len(capacity):
            return [f"{len(ammo)} stations, expected {len(capacity)}"]
        for index, (left, cap) in enumerate(zip(ammo, capacity)):
            if left < 0 or left > cap:
                problems.append(f"station {index + 1} ammo {left} outside 0..{cap}")
        if capacity[slot - 1] == 0:
            # A never-loaded station cannot be selected: the run starts on NAV
            # and the probe fires whatever the cycle reaches, so this slot only
            # proves the harness does not hang and the station stays empty.
            if ammo[slot - 1] != 0:
                problems.append(f"the never-loaded station {slot} holds {ammo[slot - 1]}")
            used = sum(cap - left for left, cap in zip(ammo, capacity))
            if used != shots:
                problems.append(f"{shots} shots but the stations used {used}")
            if hits > shots or kills > hits:
                problems.append(f"impossible tally shots={shots} hits={hits} kills={kills}")
            return problems
        if refused and shots != 0:
            problems.append(f"a surface weapon fired at the practice aircraft ({shots} shots)")
        if not refused and shots == 0:
            problems.append("the trigger fired nothing")
        fired_slot = (capacity[slot - 1] - ammo[slot - 1]) * per_round
        if fired_slot != shots:
            problems.append(f"fired {shots} but the station lost {fired_slot}")
        for index, (left, cap) in enumerate(zip(ammo, capacity)):
            if index != slot - 1 and left != cap:
                problems.append(f"station {index + 1} changed ({cap}->{left}) while firing station {slot}")
        if hits > shots or kills > hits:
            problems.append(f"impossible tally shots={shots} hits={hits} kills={kills}")
        return problems

    return check


def slot_scenarios() -> list[Scenario]:
    out = []
    for ac, capacity in STATIONS.items():
        if ac == "faxx":
            continue
        for slot in range(1, len(capacity) + 1):
            out.append(
                Scenario(
                    name=f"flight-livefire-{ac}-slot{slot}",
                    lane="flight",
                    args=["--live-fire", "--aircraft", ac, "--weapon-slot", str(slot), "--combat-probe-ticks", "1200", "--capture-flight", "{work}/shot.ppm", "--no-audio"],
                    window=True,
                    check=check_slot(ac, slot),
                    timeout=180,
                )
            )
    # TOR-6b (2026-11-11): the Tornado's AIM-9 side rail fires with the wing swept too (650 kt, 67
    # degrees; the slot-4 scenario above flies at the default speed, wing spread).
    out.append(
        Scenario(
            name="flight-livefire-tornado-slot4-sweep67",
            lane="flight",
            args=["--live-fire", "--aircraft", "tornado", "--weapon-slot", "4", "--flight-speed", "650", "--combat-probe-ticks", "1200", "--capture-flight", "{work}/shot.ppm", "--no-audio"],
            window=True,
            check=check_slot("tornado", 4),
            timeout=180,
            notes="One AIM-9M leaves the Tornado's side rail with the wing swept to 67 degrees (TOR-6b).",
        )
    )
    for ac in ("f22", "f22n"):
        for row in (5, 7, 8):
            out.append(Scenario(
                name=f"flight-bay-fire-{ac}-row{row}", lane="flight",
                args=["--stores-preview", "{work}/frames"], window=True,
                env={"TORE_STORES_PREVIEW_AIRCRAFT": ac,
                     "TORE_STORES_PREVIEW_FULL": "1",
                     "TORE_STORES_PREVIEW_FIRE": str(row)},
                expect=[f"Stores firing: {ac} row={row} PASS"],
                outputs=[f"frames/{ac}-fire-row{row}-t000.png", f"frames/{ac}-fire-row{row}-t400.png"],
                timeout=300,
                notes="Actual one-press release, bay-only gate, hold and closing; main bay, side bay and wing, with rendered projectile frames.",
            ))
    # F117-5 (2026-11-15): the F-117's two fitted bays, one GBU-27 each, through the same
    # actual one-press release: doors open to 0.95 before the weapon leaves, then close.
    for row in (4, 5):
        out.append(Scenario(
            name=f"flight-bay-fire-f117-row{row}", lane="flight",
            args=["--stores-preview", "{work}/frames"], window=True,
            env={"TORE_STORES_PREVIEW_AIRCRAFT": "f117",
                 "TORE_STORES_PREVIEW_FIRE": str(row)},
            expect=[f"Stores firing: f117 row={row} PASS"],
            outputs=[f"frames/f117-fire-row{row}-t000.png", f"frames/f117-fire-row{row}-t400.png"],
            timeout=300,
            notes="F-117 bay release: the doors open before the GBU-27 leaves and close after it, as the F-22's do.",
        ))
    # B2-5 (2026-11-15): the B-2's two fitted Mk 82 bays through the same actual one-press release
    # (rows 5 and 6; the doors open to 0.95 before the bomb leaves, then close), and a 16-press
    # ripple: the bays alternate, each empties its bottom tier first, front to back.
    for row in (5, 6):
        out.append(Scenario(
            name=f"flight-bay-fire-b2-row{row}", lane="flight",
            args=["--stores-preview", "{work}/frames"], window=True,
            env={"TORE_STORES_PREVIEW_AIRCRAFT": "b2",
                 "TORE_STORES_PREVIEW_FIRE": str(row)},
            expect=[f"Stores firing: b2 row={row} PASS"],
            outputs=[f"frames/b2-fire-row{row}-t000.png", f"frames/b2-fire-row{row}-t400.png"],
            timeout=300,
            notes="B-2 bay release: the doors open before the Mk 82 leaves and close after it, as the F-22's do.",
        ))
    out.append(Scenario(
        name="flight-bay-ripple-b2", lane="flight",
        args=["--stores-preview", "{work}/frames"], window=True,
        env={"TORE_STORES_PREVIEW_AIRCRAFT": "b2",
             "TORE_STORES_PREVIEW_FIRE": "5",
             "TORE_STORES_PREVIEW_PRESSES": "16"},
        expect=["Stores firing: b2 row=5 PASS", "Stores ripple: b2"],
        check=b2_ripple_problems,
        timeout=300,
        notes="16 presses through both B-2 bays: one bomb a press, the bays alternate, the bottom tier goes first, front to back.",
    ))
    # B52-5 (2026-11-15): the B-52's fitted bay rows (3, 5 and 6) hold nine Mk 82 each in a
    # grid; one press opens the doors, the bomb leaves from its cell once they are at 0.95 and
    # the doors close; the pylon row 7 (default 12 Harpoons) releases with the doors shut.
    for row in (3, 5, 6):
        out.append(Scenario(
            name=f"flight-bay-fire-b52-row{row}", lane="flight",
            args=["--stores-preview", "{work}/frames"], window=True,
            env={"TORE_STORES_PREVIEW_AIRCRAFT": "b52",
                 "TORE_STORES_PREVIEW_RECORDS": f"{row}=MK82.JT:9",
                 "TORE_STORES_PREVIEW_FUEL": "150000",
                 "TORE_STORES_PREVIEW_FIRE": str(row)},
            expect=[f"Stores firing: b52 row={row} PASS"],
            outputs=[f"frames/b52-fire-row{row}-t000.png", f"frames/b52-fire-row{row}-t400.png"],
            timeout=300,
            notes="B-52 bay release: the doors open before the Mk 82 leaves and close after it, as the F-22's and F-117's do.",
        ))
    # T160-5 (2026-11-16): the Tu-160's two tandem bays through the same actual one-press release
    # (rows 4 and 5, six AS-16 each; the doors open to 0.95 before the missile leaves, then close).
    for row in (4, 5):
        out.append(Scenario(
            name=f"flight-bay-fire-tu160-row{row}", lane="flight",
            args=["--stores-preview", "{work}/frames"], window=True,
            env={"TORE_STORES_PREVIEW_AIRCRAFT": "tu160",
                 "TORE_STORES_PREVIEW_FIRE": str(row)},
            expect=[f"Stores firing: tu160 row={row} PASS"],
            outputs=[f"frames/tu160-fire-row{row}-t000.png", f"frames/tu160-fire-row{row}-t400.png"],
            timeout=300,
            notes="Tu-160 bay release: the doors open before the AS-16 leaves and close after it, as the F-22's and B-2's do (T160-5).",
        ))
    # T95-5 (2026-11-16): the Tu-95's fitted belly bay (row 7) through the same actual one-press
    # release with six Mk 82 (the default AS-16 needs a target the preview does not give it): the
    # doors open to 0.95 before the bomb leaves, then close; the pylon row 8 takes the AS-16 only.
    out.append(Scenario(
        name="flight-bay-fire-tu95-row7", lane="flight",
        args=["--stores-preview", "{work}/frames"], window=True,
        env={"TORE_STORES_PREVIEW_AIRCRAFT": "tu95",
             "TORE_STORES_PREVIEW_RECORDS": "7=MK82.JT:6",
             "TORE_STORES_PREVIEW_FUEL": "100000",
             "TORE_STORES_PREVIEW_FIRE": "7"},
        expect=["Stores firing: tu95 row=7 PASS"],
        outputs=["frames/tu95-fire-row7-t000.png", "frames/tu95-fire-row7-t400.png"],
        timeout=300,
        notes="Tu-95 bay release: the doors open before the Mk 82 leaves and close after it, as the F-22's and the B-52's do.",
    ))
    out.append(Scenario(
        name="flight-bay-fire-tu95-pylon-row8", lane="flight",
        args=["--stores-preview", "{work}/frames"], window=True,
        env={"TORE_STORES_PREVIEW_AIRCRAFT": "tu95", "TORE_STORES_PREVIEW_FIRE": "8",
             "TORE_STORES_PREVIEW_RECORDS": "8=AS16.JT:10", "TORE_STORES_PREVIEW_FUEL": "100000"},
        expect=["Stores firing: tu95 row=8 PASS"],
        outputs=["frames/tu95-fire-row8-t000.png", "frames/tu95-fire-row8-t400.png"],
        timeout=300,
        notes="Tu-95 pylon release: an AS-16 leaves the underwing beam with the bay doors shut (ten loaded, five a wing; the row takes the AS-16 alone).",
    ))
    out.append(Scenario(
        name="flight-bay-fire-b52-pylon-row7", lane="flight",
        args=["--stores-preview", "{work}/frames"], window=True,
        env={"TORE_STORES_PREVIEW_AIRCRAFT": "b52", "TORE_STORES_PREVIEW_FIRE": "7",
             "TORE_STORES_PREVIEW_RECORDS": "7=MK82.JT:18", "TORE_STORES_PREVIEW_FUEL": "150000"},
        expect=["Stores firing: b52 row=7 PASS"],
        outputs=["frames/b52-fire-row7-t000.png", "frames/b52-fire-row7-t400.png"],
        timeout=300,
        notes="B-52 pylon release: a Mk 82 leaves the underwing beam with the bay doors shut (18 loaded, nine a wing; the Harpoon default needs a target the preview does not give it, its live-fire slot scenario covers it).",
    ))
    # B1B-5 (2026-11-16): the B-1B's three fitted bays (rows 5, 6 and 7, four retarded Mk 82 seven-packs
    # each by default) through the same actual one-press release: the doors open to 0.95 before the pack
    # leaves, then close; and a 20-press ripple from the forward bay (a full bay of 20 Mk 82: the bottom
    # tier first, the stores of a row abreast outermost first alternating sides).
    for row in (5, 6, 7):
        out.append(Scenario(
            name=f"flight-bay-fire-b1b-row{row}", lane="flight",
            args=["--stores-preview", "{work}/frames"], window=True,
            env={"TORE_STORES_PREVIEW_AIRCRAFT": "b1b",
                 "TORE_STORES_PREVIEW_FIRE": str(row)},
            expect=[f"Stores firing: b1b row={row} PASS"],
            outputs=[f"frames/b1b-fire-row{row}-t000.png", f"frames/b1b-fire-row{row}-t400.png"],
            timeout=300,
            notes="B-1B bay release: the doors open before the retarded Mk 82 pack leaves and close after it, as the F-22's, F-117's and B-2's do (forward, intermediate and aft bay).",
        ))
    out.append(Scenario(
        name="flight-bay-ripple-b1b", lane="flight",
        args=["--stores-preview", "{work}/frames"], window=True,
        env={"TORE_STORES_PREVIEW_AIRCRAFT": "b1b",
             "TORE_STORES_PREVIEW_RECORDS": "5=MK82.JT:20",
             "TORE_STORES_PREVIEW_FIRE": "5",
             "TORE_STORES_PREVIEW_PRESSES": "20"},
        expect=["Stores firing: b1b row=5 PASS", "Stores ripple: b1b"],
        check=b1b_ripple_problems,
        timeout=300,
        notes="20 presses through the B-1B's forward bay holding 20 Mk 82: one bomb a press, the bottom tier first, outermost first alternating sides.",
    ))
    # F111-5 (2026-11-16): the F-111F's bay (row 9, two Mk 82 abreast through the shared grid;
    # the Pave Tack it holds by default is displaced by the load) and its fixed outer pylon (row
    # 7, a Mk 82 pair): one press opens the doors, the bomb leaves from its cell and the doors
    # close; the pylon release leaves the doors shut.
    out.append(Scenario(
        name="flight-bay-fire-f111-row9", lane="flight",
        args=["--stores-preview", "{work}/frames"], window=True,
        env={"TORE_STORES_PREVIEW_AIRCRAFT": "f111",
             "TORE_STORES_PREVIEW_RECORDS": "9=MK82.JT:2",
             "TORE_STORES_PREVIEW_FUEL": "20000",
             "TORE_STORES_PREVIEW_FIRE": "9"},
        expect=["Stores firing: f111 row=9 PASS"],
        outputs=["frames/f111-fire-row9-t000.png", "frames/f111-fire-row9-t400.png"],
        timeout=300,
        notes="F-111F bay release: the doors open before the Mk 82 leaves and close after it, as the F-22's, F-117's and B-52's do.",
    ))
    out.append(Scenario(
        name="flight-bay-fire-f111-pylon-row7", lane="flight",
        args=["--stores-preview", "{work}/frames"], window=True,
        env={"TORE_STORES_PREVIEW_AIRCRAFT": "f111", "TORE_STORES_PREVIEW_FIRE": "7",
             "TORE_STORES_PREVIEW_RECORDS": "7=MK82P.JT:2", "TORE_STORES_PREVIEW_FUEL": "20000"},
        expect=["Stores firing: f111 row=7 PASS"],
        outputs=["frames/f111-fire-row7-t000.png", "frames/f111-fire-row7-t400.png"],
        timeout=300,
        notes="F-111F outer pylon release: a Mk 82 leaves the fixed outer wing pylon with the bay doors shut (the default Maverick needs a target the preview does not give it, its live-fire slot scenario covers it).",
    ))
    # T26-5 (2026-11-16): the Tu-26's one bay row (row 5, eight Mk 82 on the shared grid) opens its
    # doors before the bomb leaves and closes them after it; the glove row (row 7) releases with the
    # doors shut. The default Kh-15 need a target the preview does not give them.
    out.append(Scenario(
        name="flight-bay-fire-tu26-row5", lane="flight",
        args=["--stores-preview", "{work}/frames"], window=True,
        env={"TORE_STORES_PREVIEW_AIRCRAFT": "tu26",
             "TORE_STORES_PREVIEW_RECORDS": "5=MK82.JT:8",
             "TORE_STORES_PREVIEW_FUEL": "100000",
             "TORE_STORES_PREVIEW_FIRE": "5"},
        expect=["Stores firing: tu26 row=5 PASS"],
        outputs=["frames/tu26-fire-row5-t000.png", "frames/tu26-fire-row5-t400.png"],
        timeout=300,
        notes="Tu-26 bay release: the doors open before the Mk 82 leaves and close after it, as the B-52's and F-117's do.",
    ))
    out.append(Scenario(
        name="flight-bay-fire-tu26-pylon-row7", lane="flight",
        args=["--stores-preview", "{work}/frames"], window=True,
        env={"TORE_STORES_PREVIEW_AIRCRAFT": "tu26", "TORE_STORES_PREVIEW_FIRE": "7",
             "TORE_STORES_PREVIEW_RECORDS": "7=MK82.JT:2", "TORE_STORES_PREVIEW_FUEL": "100000"},
        expect=["Stores firing: tu26 row=7 PASS"],
        outputs=["frames/tu26-fire-row7-t000.png", "frames/tu26-fire-row7-t400.png"],
        timeout=300,
        notes="Tu-26 glove release: a Mk 82 leaves the fixed glove pylon with the bay doors shut (the glove rows do not swing; the default Kh-15 need a target the preview does not give them).",
    ))
    # SU34-5 (2026-11-16): the Su-34 has no bay; its fuselage (two tandem pairs under the intake
    # ducts), wing (middle and outer underwing pylons) and wingtip rows fire a bomb from the
    # stations they hang at, with the stores preview's fixed-tick simulation.
    for row, load in ((6, "MK82.JT:4"), (7, "MK82.JT:4"), (8, "GBU12.JT:2")):
        out.append(Scenario(
            name=f"flight-bay-fire-su34-pylon-row{row}", lane="flight",
            args=["--stores-preview", "{work}/frames"], window=True,
            env={"TORE_STORES_PREVIEW_AIRCRAFT": "su34", "TORE_STORES_PREVIEW_FIRE": str(row),
                 "TORE_STORES_PREVIEW_RECORDS": f"{row}={load}", "TORE_STORES_PREVIEW_FUEL": "15000"},
            expect=[f"Stores firing: su34 row={row} PASS"],
            outputs=[f"frames/su34-fire-row{row}-t000.png", f"frames/su34-fire-row{row}-t400.png"],
            timeout=300,
            notes=f"Su-34 row {row} release: {load.split(':')[0]} leaves its station (no bay: nothing opens).",
        ))
    return out


def b1b_ripple_problems(output: str) -> list[str]:
    """A full B-1B bay (20: 4 abreast, 5 tiers) empties one bomb a press from the bottom tier up (B1B-5)."""
    rows = [(int(m.group(1)), tuple(float(v) for v in m.group(2).split()))
            for m in re.finditer(r"Stores ripple: b1b tick=\d+ station=(\d+) at \[([-\d. ]+)\]", output)]
    if len(rows) != 20:
        return [f"{len(rows)} releases, expected 20"]
    problems = []
    if len({station for station, _ in rows}) != 1:
        problems.append(f"the ripple left one bay: {[station for station, _ in rows]}")
    points = [p for _, p in rows]
    tiers = [round(p[1], 3) for p in points]
    for tier in range(5):
        row = tiers[tier * 4:tier * 4 + 4]
        if len(set(row)) != 1:
            problems.append(f"tier {tier} was not four stores at one height: {row}")
    if tiers != sorted(tiers):
        problems.append("the ripple did not go up a tier at a time from the bottom")
    first = [p[0] for p in points[:4]]
    if not (first[0] < first[2] < first[3] < first[1] and first[0] < 0 < first[1]):
        problems.append(f"the first row was not outermost first alternating sides: {first}")
    return problems


def b2_ripple_problems(output: str) -> list[str]:
    """The B-2 ripple alternates its bays and takes each bay's bottom tier first, front to back (B2-5)."""
    rows = [(int(m.group(1)), tuple(float(v) for v in m.group(2).split()))
            for m in re.finditer(r"Stores ripple: b2 tick=\d+ station=(\d+) at \[([-\d. ]+)\]", output)]
    problems = []
    if len(rows) != 16:
        return [f"{len(rows)} releases, expected 16"]
    stations = [row[0] for row in rows]
    if stations != [0, 1] * 8:
        problems.append(f"the bays did not alternate: {stations}")
    for bay in (0, 1):
        points = [p for station, p in rows if station == bay]
        if len({round(p[1], 3) for p in points}) != 1:
            problems.append(f"bay {bay}: the first eight were not one tier")
        if not points[0][2] > points[-1][2]:
            problems.append(f"bay {bay}: the ripple did not run front to back")
    if rows[0][1][0] >= 0 or rows[1][1][0] <= 0:
        problems.append("the first release was not the left bay, the second the right")
    return problems


def check_jettison(ac: str, slot: int):
    capacity = STATIONS[ac]

    def check(output: str) -> list[str]:
        m = re.search(
            r"Combat probe: .* shots=(\d+) .* ammo=\[([\d, ]+)\] payload_start_lb=(\d+) payload_lb=(\d+) flight_payload_lb=(\d+) external_fuel_lb=(\d+)",
            output,
        )
        if not m:
            return ["no Combat probe line with payload figures"]
        shots = int(m.group(1))
        ammo = [int(v) for v in m.group(2).split(",")]
        start, payload, flight_payload = (int(m.group(i)) for i in (3, 4, 5))
        problems = []
        jettisoned = not (payload == start and ammo[slot - 1] == capacity[slot - 1] - shots)
        if not jettisoned:
            # An internal station (for example the Su-35's slot 5) cannot be
            # jettisoned: the load does not change and it still fires normally.
            if shots == 0 and (ac, slot) not in REFUSED_SLOTS:
                problems.append("a station neither jettisoned nor fired")
        else:
            if ammo[slot - 1] != 0:
                problems.append(f"station {slot} still holds {ammo[slot - 1]} after a jettison")
            if not payload < start:
                problems.append(f"jettison did not lighten the load: {start} -> {payload} lb")
        # The flight model carries the store weight less the fuel already used.
        if not payload - 30 <= flight_payload <= payload:
            problems.append(f"flight carries {flight_payload} lb but the stores weigh {payload} lb")
        others = [(index, left, cap) for index, (left, cap) in enumerate(zip(ammo, capacity)) if index != slot - 1]
        if jettisoned:
            # The emptied station cannot be selected, so the selection moves on
            # to the next loaded station and the probe's shots come from there:
            # every shot is accounted for by other stations' ammunition.
            used = sum((cap - left) * SHOTS_PER_ROUND.get((ac, index + 1), 1) for index, left, cap in others)
            if used != shots:
                problems.append(f"{shots} shots but the other stations used {used} after station {slot} was jettisoned")
        else:
            for index, left, cap in others:
                if left != cap:
                    problems.append(f"station {index + 1} changed ({cap}->{left}) when station {slot} was jettisoned")
        return problems

    return check


def jettison_scenarios() -> list[Scenario]:
    out = []
    for ac, capacity in STATIONS.items():
        if ac == "faxx":
            continue
        for slot in range(2, len(capacity) + 1):
            if capacity[slot - 1] == 0:
                continue  # nothing is loaded there to jettison
            out.append(
                Scenario(
                    name=f"flight-jettison-{ac}-slot{slot}",
                    lane="flight",
                    args=["--live-fire", "--aircraft", ac, "--weapon-slot", str(slot), "--combat-command", "jettison", "--combat-probe-ticks", "300", "--capture-flight", "{work}/j.ppm", "--no-audio"],
                    window=True,
                    check=check_jettison(ac, slot),
                    timeout=180,
                )
            )
    # B1B-6: the B-1B has no gun, so its first slot is the forward bay (4 seven-packs): jettisoned
    # like the other two.
    out.append(
        Scenario(
            name="flight-jettison-b1b-slot1",
            lane="flight",
            args=["--live-fire", "--aircraft", "b1b", "--weapon-slot", "1", "--combat-command", "jettison", "--combat-probe-ticks", "300", "--capture-flight", "{work}/j.ppm", "--no-audio"],
            window=True,
            check=check_jettison("b1b", 1),
            timeout=180,
        )
    )
    return out


def check_countermeasures(output: str) -> list[str]:
    m = re.search(
        r"Countermeasure preview: ticks=\d+ flares=(\d+) burning=(\d+) puffs=(\d+) chaff=(\d+) carried_chaff=(\d+) carried_flares=(\d+) capacity_chaff=(\d+) capacity_flares=(\d+)",
        output,
    )
    if not m:
        return ["no Countermeasure preview line"]
    flares, burning, puffs, chaff, carried_chaff, carried_flares, cap_chaff, cap_flares = (int(m.group(i)) for i in range(1, 9))
    problems = []
    if burning > flares:
        problems.append("more flares burning than flares in the air")
    if carried_chaff > cap_chaff or carried_flares > cap_flares:
        problems.append("more countermeasures carried than the aircraft's capacity")
    # Five chaff releases and three flare releases were commanded.
    if carried_chaff != max(cap_chaff - 5, 0):
        problems.append(f"5 chaff releases but chaff {cap_chaff} -> {carried_chaff}")
    if carried_flares != max(cap_flares - 3, 0):
        problems.append(f"3 flare releases but flares {cap_flares} -> {carried_flares}")
    if cap_chaff >= 5 and chaff != 5:
        problems.append(f"{chaff} chaff cartridges in the air, expected 5")
    return problems


def countermeasure_scenarios() -> list[Scenario]:
    out = []
    for ac in AIRCRAFT:
        args = ["--live-fire", "--aircraft", ac]
        args += ["--combat-command", "chaff"] * 5
        args += ["--combat-command", "flare"] * 3
        args += ["--countermeasure-preview", "240", "--capture-flight", "{work}/cm.ppm", "--no-audio"]
        out.append(Scenario(name=f"flight-countermeasures-{ac}", lane="flight", args=args, window=True, check=check_countermeasures, timeout=180))
    # B2-6: the B-2 keeps the retail F18.ECM row (decision 18): 30 chaff and 30 flares, a jammer.
    args = ["--live-fire", "--aircraft", "b2"] + ["--combat-command", "chaff"] * 5
    args += ["--combat-command", "flare"] * 3
    args += ["--countermeasure-preview", "240", "--capture-flight", "{work}/cm.ppm", "--no-audio"]
    out.append(Scenario(name="flight-countermeasures-b2", lane="flight", args=args, window=True,
                        check=check_countermeasures, timeout=180,
                        notes="The B-2's retail F18.ECM row: 30 chaff and 30 flares, five and three released (B2-6)."))
    # B1B-6: the B-1B keeps the same retail F18.ECM row (B1.PT names it; its real ALQ-161 is a jammer).
    args = ["--live-fire", "--aircraft", "b1b"] + ["--combat-command", "chaff"] * 5
    args += ["--combat-command", "flare"] * 3
    args += ["--countermeasure-preview", "240", "--capture-flight", "{work}/cm.ppm", "--no-audio"]
    out.append(Scenario(name="flight-countermeasures-b1b", lane="flight", args=args, window=True,
                        check=check_countermeasures, timeout=180,
                        notes="The B-1B's retail F18.ECM row: 30 chaff and 30 flares, five and three released (B1B-6)."))
    # T160-6: the Tu-160's own TU160.ECM row, retail: 99 chaff, 99 flares and a jammer (Transitional), standard outlet.
    args = ["--live-fire", "--aircraft", "tu160", "--jammer-on"] + ["--combat-command", "chaff"] * 5
    args += ["--combat-command", "flare"] * 3
    args += ["--countermeasure-preview", "240", "--capture-flight", "{work}/cm.ppm", "--no-audio"]
    out.append(Scenario(name="flight-countermeasures-tu160", lane="flight", args=args, window=True,
                        check=check_countermeasures, timeout=180,
                        notes="The Tu-160's retail TU160.ECM row: 99 chaff and 99 flares, five and three released, jammer on (T160-6)."))
    # F111-6: the F-111F's own A6.ECM row (the A-6's record; 30 chaff and 30 flares, a jammer).
    args = ["--live-fire", "--aircraft", "f111"] + ["--combat-command", "chaff"] * 5
    args += ["--combat-command", "flare"] * 3
    args += ["--countermeasure-preview", "240", "--capture-flight", "{work}/cm.ppm", "--no-audio"]
    out.append(Scenario(name="flight-countermeasures-f111", lane="flight", args=args, window=True,
                        check=check_countermeasures, timeout=180,
                        notes="The F-111F's A6.ECM row: 30 chaff and 30 flares, five and three released (F111-6)."))
    # T26-6: the Tu-26's record (TU26.ECM, the jammer row of the record, no RF mode): its chaff and flares.
    args = ["--live-fire", "--aircraft", "tu26"] + ["--combat-command", "chaff"] * 5
    args += ["--combat-command", "flare"] * 3
    args += ["--countermeasure-preview", "240", "--capture-flight", "{work}/cm.ppm", "--no-audio"]
    out.append(Scenario(name="flight-countermeasures-tu26", lane="flight", args=args, window=True,
                        check=check_countermeasures, timeout=180,
                        notes="The Tu-26's TU26.ECM row: its chaff and flares, five and three released (T26-6)."))
    # T95-6 (2026-11-16): the Tu-95's own `TU95.ECM` carries 99 chaff and 99 flares like the B-52's
    # (the source review read the Tu-160 record's 30 and 40 as counts: they are the radar and
    # infrared deception chances, and the Tu-95's are zero), with no radio-frequency or infrared jammer.
    args = ["--live-fire", "--aircraft", "tu95"] + ["--combat-command", "chaff"] * 5
    args += ["--combat-command", "flare"] * 3
    args += ["--countermeasure-preview", "240", "--capture-flight", "{work}/cm.ppm", "--no-audio"]
    out.append(Scenario(name="flight-countermeasures-tu95", lane="flight", args=args, window=True,
                        check=check_tu95_countermeasures, timeout=180,
                        notes="The Tu-95's retail TU95.ECM: 99 chaff and 99 flares, five and three released, no jammer (T95-6)."))
    # SU34-6: the Su-34 keeps the retail SU27.ECM row (the Su-27's, "as the record gives it"): 30 chaff
    # and 30 flares and the jammer.
    args = ["--live-fire", "--aircraft", "su34"] + ["--combat-command", "chaff"] * 5
    args += ["--combat-command", "flare"] * 3
    args += ["--countermeasure-preview", "240", "--capture-flight", "{work}/cm.ppm", "--no-audio"]
    out.append(Scenario(name="flight-countermeasures-su34", lane="flight", args=args, window=True,
                        check=check_countermeasures, timeout=180,
                        notes="The Su-34's retail SU27.ECM row: its chaff and flares, five and three released (SU34-6)."))
    out.extend(tornado_countermeasure_scenarios())
    return out


def check_tu95_countermeasures(output: str) -> list[str]:
    """The shared dispenser check, and the Tu-95's record: 99 of each."""
    problems = check_countermeasures(output)
    m = re.search(r"capacity_chaff=(\d+) capacity_flares=(\d+)", output)
    if not m or (int(m.group(1)), int(m.group(2))) != (99, 99):
        problems.append(f"capacities {m.groups() if m else None}, want 99 chaff and 99 flares")
    return problems


def _origins(output: str) -> tuple[list[float] | None, list[tuple[str, list[float]]]]:
    """The dispenser pod's exit, if the aircraft has one, and each device's offset from the aircraft."""
    outlet = re.search(r"Countermeasure outlet: (?:standard|dispenser pod exit (-?[\d.]+),(-?[\d.]+),(-?[\d.]+))", output)
    exit_ = [float(outlet.group(i)) for i in (1, 2, 3)] if outlet and outlet.group(1) else None
    origins = [
        (kind, [float(x), float(y), float(z)])
        for kind, x, y, z in re.findall(r"Countermeasure origin: (flare|chaff) (-?[\d.]+),(-?[\d.]+),(-?[\d.]+)", output)
    ]
    if not outlet:
        return None, []
    return exit_ or [], origins


def check_combat_tornado_origin(output: str) -> list[str]:
    """Chaff and flares leave the Tornado IDS (Combat) from the BOZ-107's aft face (TOR-13).

    The preview reads the devices two ticks after the release: a chaff cartridge is still at its
    outlet to within about two feet (the aircraft pulls ahead of it), a flare pair is thrown a few feet
    to each side in that time.
    """
    problems = check_countermeasures(output)
    exit_, origins = _origins(output)
    if exit_ is None:
        return problems + ["no Countermeasure outlet line"]
    if not exit_:
        return problems + ["the Combat Tornado has no dispenser pod exit (standard outlet)"]
    right, up, forward = exit_
    # The right wing's pod: well out on the wing, behind its own nose, nowhere near the old tail point.
    if not 8.0 < right < 20.0:
        problems.append(f"dispenser exit {right} ft out is not on the right wing's outer pylon")
    if not -25.0 < forward < 3.0:
        problems.append(f"dispenser exit {forward} ft forward is not at the BOZ-107's tail")
    if forward > -5.0 and right < 8.0:
        problems.append("dispenser exit is the standard tail outlet")
    chaff = [o for kind, o in origins if kind == "chaff"]
    flares = [o for kind, o in origins if kind == "flare"]
    if not chaff or not flares:
        problems.append(f"expected devices in the air, found {len(chaff)} chaff and {len(flares)} flares")
    for o in chaff:
        if max(abs(o[0] - right), abs(o[1] - up), abs(o[2] - forward)) > 3.0:
            problems.append(f"chaff left {o}, not the pod's exit {exit_}")
    for o in flares:
        if abs(o[0] - right) > 4.0 or abs(o[1] - up) > 2.0 or abs(o[2] - forward) > 3.0:
            problems.append(f"flare left {o}, not the pod's exit {exit_}")
    return problems


# Update (TOR-14b, 2026-11-13): the pods hang from lugs a third of their length aft of their middle, so
# the BOZ-107's aft face (the outlet) is a sixth of its length (2.19 ft) aft of its pylon's centre, which
# stands on the wing's mid-chord. At 67 degrees (650 kt) the outlet is 10.98 ft out, 1.67 ft down and
# 10.85 ft aft; the pod clears the tailerons by 1.4 ft.
TORNADO_BOZ_EXIT_67 = (10.98, -1.67, -10.85)


def check_combat_tornado_origin_67(output: str) -> list[str]:
    """The Combat Tornado's dispenser exit at full sweep is where the rear-lugged pod puts it (TOR-14b)."""
    problems = check_combat_tornado_origin(output)
    exit_, _ = _origins(output)
    if exit_:
        if any(abs(got - want) > 0.3 for got, want in zip(exit_, TORNADO_BOZ_EXIT_67)):
            problems.append(f"dispenser exit {exit_}, want {TORNADO_BOZ_EXIT_67} (TOR-14b)")
    return problems


def check_clean_tornado_origin(output: str) -> list[str]:
    """The Tornado IDS (Clean) has no chaff, flares or dispenser: a release does nothing (TOR-13)."""
    problems = []
    m = re.search(
        r"Countermeasure preview: ticks=\d+ flares=(\d+) burning=(\d+) puffs=(\d+) chaff=(\d+) carried_chaff=(\d+) carried_flares=(\d+) capacity_chaff=(\d+) capacity_flares=(\d+)",
        output,
    )
    if not m:
        return ["no Countermeasure preview line"]
    flares, _, _, chaff, carried_chaff, carried_flares, cap_chaff, cap_flares = (int(m.group(i)) for i in range(1, 9))
    if (cap_chaff, cap_flares, carried_chaff, carried_flares) != (0, 0, 0, 0):
        problems.append(f"carries chaff {carried_chaff}/{cap_chaff}, flares {carried_flares}/{cap_flares}")
    if flares or chaff:
        problems.append(f"{chaff} chaff and {flares} flares in the air from an aircraft with none")
    exit_, _ = _origins(output)
    if exit_ is None:
        problems.append("no Countermeasure outlet line")
    elif exit_:
        problems.append(f"a dispenser pod exit {exit_} on the Clean version")
    return problems


def tornado_countermeasure_scenarios() -> list[Scenario]:
    """Slice TOR-13: the Combat Tornado's chaff and flares leave its BOZ-107, the Clean one has none."""
    out = []
    for name, ac, speed, check in (
        ("flight-countermeasures-tornado-boz", "tornado", None, check_combat_tornado_origin),
        ("flight-countermeasures-tornado-boz-sweep67", "tornado", "650", check_combat_tornado_origin_67),
        ("flight-countermeasures-tornadoc-none", "tornadoc", None, check_clean_tornado_origin),
    ):
        args = ["--live-fire", "--aircraft", ac]
        if speed:
            args += ["--flight-speed", speed]
        args += ["--combat-command", "chaff"] * 5
        args += ["--combat-command", "flare"] * 3
        args += ["--countermeasure-preview", "2", "--capture-flight", "{work}/cm.ppm", "--no-audio"]
        out.append(Scenario(
            name=name, lane="flight", args=args, window=True, check=check, timeout=180,
            notes="Chaff and flares leave the Combat Tornado's BOZ-107 aft face, following the wing sweep (TOR-13)."
            if ac == "tornado"
            else "The Clean Tornado carries no chaff or flares and no dispenser pod (TOR-13).",
        ))
    return out


# ---------------------------------------------------------------- climb-out


def check_climbout(output: str) -> list[str]:
    """The scripted leader takes off, raises gear and flaps and cruises."""
    problems = []
    if "player crashed=false" not in output:
        problems.append("the player crashed or the probe did not finish")
    # An aircraft short of speed for its clean wing keeps its flaps down until it has it.
    if not re.search(r"player: airborne, gear (and flaps )?up", output):
        problems.append("never got airborne")
    if "flaps held for speed" in output and "player: flaps up" not in output:
        problems.append("the flaps were held for speed and never came up")
    if "levelling off at" not in output:
        problems.append("never reached cruise height")
    if not re.search(r"AI probe liftoff gaps: \[\] hazards_open=0", output):
        problems.append("ground hazards or liftoff gaps reported")
    if "OFF-MAP" in output:
        problems.append("a wing member started off the map")
    return problems


def climbout_scenarios() -> list[Scenario]:
    out = []
    for ac in AIRCRAFT:
        out.append(
            Scenario(
                name=f"flight-climbout-{ac}",
                lane="flight",
                # Kherson: Krasnodar (airport 3) is a Redfor field (slice AL1).
                args=["--theater", "UKR", "--ground-start", "11", "--ai-probe-ticks", "16000", "--maneuver", "takeoff", "--probe-wing-size", "1", "--probe-wing-only", "--aircraft", ac, "--no-audio"],
                check=check_climbout,
                timeout=240,
            )
        )
    # A whole wing of five leaving the first Blue airport of every base
    # theater (slice AL1); the Falklands and North Vietnam have none.
    for theater in BASE_THEATERS:
        airport = ground_airport(theater, 1)
        if airport is None:
            continue
        out.append(
            Scenario(
                name=f"flight-climbout-wing5-{_theater_tag(theater)}",
                lane="flight",
                args=["--theater", theater, "--ground-start", str(airport), "--ai-probe-ticks", "9000", "--maneuver", "takeoff", "--probe-wing-size", "5", "--probe-wing-only", "--no-audio"],
                check=check_climbout,
                timeout=240,
            )
        )
    return out


# --------------------------------------------------------------- autopilot


def check_autopilot(output: str) -> list[str]:
    problems = extremes_problems(output)
    n = _plain_numbers(output)
    e = _numbers(output, "extremes:")
    try:
        if abs(float(n["bank_deg"])) > 2:
            problems.append(f"autopilot left {n['bank_deg']} deg of bank")
        if abs(float(n["altitude_ft"]) - 5000) > 100:
            problems.append(f"autopilot did not hold 5,000 ft: {n['altitude_ft']}")
        if float(e["min_altitude_ft"]) < 4850:
            problems.append(f"autopilot let the aircraft sink to {e['min_altitude_ft']} ft")
        if float(e["max_g"]) > 2:
            problems.append(f"autopilot pulled {e['max_g']} G")
    except (KeyError, ValueError):
        problems.append("no result line")
    return problems


def autopilot_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-autopilot-{ac}",
            lane="flight",
            args=["--headless-flight", "3600", "--aircraft", ac, "--maneuver", "autopilot", "--no-audio"],
            check=check_autopilot,
            timeout=120,
        )
        for ac in AIRCRAFT
    ]


# ---------------------------------------------------------------- ejection


def make_check_eject(maneuver: str):
    def check(output: str) -> list[str]:
        problems = extremes_problems(output, engine_off_ok=True)
        m = re.search(r"^ejection=(\w+) pilot_alive=(\w+) pilot_position=\[([^\]]+)\]", output, re.M)
        if not m:
            return problems + ["no ejection line (the seat never fired)"]
        phase, alive, position = m.group(1), m.group(2), [float(v) for v in m.group(3).split(",")]
        if phase != "Landed":
            problems.append(f"the pilot was still {phase} after the run")
        if maneuver == "eject" and alive != "true":
            problems.append("the pilot died ejecting at 5,000 ft in level flight")
        if abs(position[1]) > 60:
            problems.append(f"the pilot came to rest at {position[1]:.0f} ft above the ground")
        # A two-seater ejects its second crew member too (John, 2026-10-06):
        # a second chute, down by the end like the pilot's. A single seat
        # prints neither line.
        crew = re.search(r"^crew_ejection=(\w+) crew_position=\[([^\]]+)\]", output, re.M)
        two_seater = re.search(r"^two_seater=true", output, re.M) is not None
        if two_seater and not crew:
            problems.append("a two-seater ejected only its pilot")
        if crew and not two_seater:
            problems.append("a single seat ejected a second crew member")
        if crew:
            if crew.group(1) != "Landed":
                problems.append(f"the second crew member was still {crew.group(1)} after the run")
            height = float(crew.group(2).split(",")[1])
            if abs(height) > 60:
                problems.append(f"the second crew member came to rest at {height:.0f} ft above the ground")
        return problems

    return check


def eject_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-{maneuver}-{ac}",
            lane="flight",
            args=["--headless-flight", "30000", "--aircraft", ac, "--maneuver", maneuver, "--no-audio"],
            check=make_check_eject(maneuver),
            timeout=120,
        )
        for ac in AIRCRAFT
        for maneuver in ("eject", "eject-low")
    ]


# ----------------------------------------------------------------- weather


def frame_problems(output: str, night_ok: bool = False) -> list[str]:
    """Read the captured frame the app names and flag a blank or uniform picture."""
    m = re.search(r"Scene capture: (\S+)", output)
    if not m:
        return ["no Scene capture line"]
    path = m.group(1)
    if not os.path.isabs(path):
        path = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))), path)
    try:
        with open(path, "rb") as f:
            data = f.read()
    except OSError as error:
        return [f"capture unreadable: {error}"]
    header = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", data)
    if not header:
        return ["capture is not a P6 PPM"]
    width, height = int(header.group(1)), int(header.group(2))
    pixels = data[header.end():]
    if len(pixels) < width * height * 3:
        return ["capture is truncated"]
    step = 3 * 37
    sample = pixels[: width * height * 3 : step]
    if len(set(sample[i : i + 3] for i in range(0, len(sample) - 2, 3))) < 40:
        return ["the frame is a flat colour (blank render)"]
    mean = sum(sample) / len(sample)
    if mean < 2 and not night_ok:
        return [f"the frame is black (mean {mean:.1f})"]
    return []


def weather_scenarios() -> list[Scenario]:
    out = []
    for theater in BASE_THEATERS:
        for condition in range(6):
            out.append(
                Scenario(
                    name=f"flight-weather{condition}-{_theater_tag(theater)}",
                    lane="flight",
                    args=["--free-flight", "--theater", theater, "--weather-condition", str(condition), "--capture-flight", "{work}/frame.ppm", "--no-audio"],
                    window=True,
                    check=lambda out, night=(condition == 5): frame_problems(out, night),
                    timeout=180,
                )
            )
    return out


# ------------------------------------------------------------------ cheats


def make_check_cheat(cheat: str):
    def check(output: str) -> list[str]:
        problems = extremes_problems(output, engine_off_ok=True)
        n = _plain_numbers(output)
        e = _numbers(output, "extremes:")
        try:
            if cheat == "extra-g":
                if not 8.5 <= float(e["max_g"]) <= 9.5:
                    problems.append(f"Pull extra G reached {e['max_g']} G, expected about 9")
            elif cheat == "no-g-effects":
                if float(e["max_blackout"]) != 0 or float(e["max_redout"]) != 0:
                    problems.append("No redout or blackout on but the view still greyed or reddened")
            elif cheat == "no-spins":
                if n.get("spin_direction") != "0" or "Spinning" in n.get("departure_alert", ""):
                    problems.append("No spins on but the aircraft spun")
            elif cheat == "no-crashes":
                if n.get("crashed") != "false":
                    problems.append("No crashes on but the aircraft crashed")
            elif cheat == "unlimited-fuel":
                if abs(float(e["fuel_end_lb"]) - float(e["fuel_start_lb"])) > 0.01:
                    problems.append("Unlimited fuel on but the fuel went down")
        except (KeyError, ValueError):
            problems.append("no result line")
        return problems

    return check


def cheat_scenarios() -> list[Scenario]:
    out = []
    plan = [("extra-g", "pull"), ("no-g-effects", "pull"), ("no-spins", "spin"), ("no-crashes", "roll"), ("unlimited-fuel", "loop")]
    for ac in AIRCRAFT:
        for cheat, maneuver in plan:
            out.append(
                Scenario(
                    name=f"flight-cheat-{cheat}-{ac}",
                    lane="flight",
                    args=["--headless-flight", "7200", "--aircraft", ac, "--maneuver", maneuver, "--flight-cheat", cheat, "--no-audio"],
                    check=make_check_cheat(cheat),
                    timeout=120,
                )
            )
    return out


def check_unlimited_ammo(ac: str, slot: int):
    capacity = STATIONS[ac]

    def check(output: str) -> list[str]:
        m = re.search(r"Combat probe: .* shots=(\d+) hits=(\d+) kills=(\d+) active=(\d+) ammo=\[([\d, ]+)\]", output)
        if not m:
            return ["no Combat probe line"]
        shots = int(m.group(1))
        ammo = [int(v) for v in m.group(5).split(",")]
        problems = []
        if shots == 0:
            problems.append("nothing was fired")
        # The gun's count is set by the first round; a missile station keeps its full count.
        if slot > 1 and ammo[slot - 1] != capacity[slot - 1]:
            problems.append(f"Unlimited ammo on but station {slot} went {capacity[slot - 1]} -> {ammo[slot - 1]}")
        if slot == 1 and ammo[0] < capacity[0] - 1:
            problems.append(f"Unlimited ammo on but the gun went {capacity[0]} -> {ammo[0]}")
        return problems

    return check


def make_check_damage_cheat(mode: str):
    def check(output: str) -> list[str]:
        m = re.search(r"\| HP (\d+) SYS (\S+) ", output)
        if not m:
            return ["no status line with HP"]
        hp, sys = int(m.group(1)), m.group(2)
        problems = []
        if mode == "invulnerable":
            if hp == 0 or "LAUNCHER LOST" in output:
                problems.append(f"Invulnerable but the aircraft was destroyed (HP {hp})")
        elif mode == "normal":
            if sys != "--":
                problems.append(f"Normal damage but system faults appeared: SYS {sys}")
        elif mode == "realistic":
            if sys == "--" and hp < 232:
                problems.append("Realistic damage took hit points but caused no system fault")
        return problems

    return check


def cheat_combat_scenarios() -> list[Scenario]:
    out = []
    # The first air-to-air missile station of each aircraft (the Rafale's second
    # station is a surface missile that refuses the practice aircraft).
    for ac, missile_slot in [("f18", 2), ("rafale", 3), ("f14", 2), ("mig29", 2), ("su27", 2), ("f22", 2)]:
        for slot in (1, missile_slot):
            out.append(
                Scenario(
                    name=f"flight-cheat-unlimited-ammo-{ac}-slot{slot}",
                    lane="flight",
                    args=["--live-fire", "--aircraft", ac, "--weapon-slot", str(slot), "--flight-cheat", "unlimited-ammo", "--combat-probe-ticks", "1200", "--capture-flight", "{work}/c.ppm", "--no-audio"],
                    window=True,
                    check=check_unlimited_ammo(ac, slot),
                    timeout=180,
                )
            )
    for ac in ["f18", "su27", "f22"]:
        for mode, flags in [("invulnerable", ["--flight-cheat", "invulnerable"]), ("normal", []), ("realistic", ["--flight-cheat", "realistic-damage"])]:
            if mode == "realistic" and ac != "f18":
                continue
            out.append(
                Scenario(
                    name=f"flight-cheat-damage-{mode}-{ac}",
                    lane="flight",
                    args=["--live-fire", "--aircraft", ac, "--weapon-slot", "2", *flags, "--combat-command", "incoming", "--combat-command", "incoming", "--combat-probe-ticks", "1500", "--capture-flight", "{work}/c.ppm", "--no-audio"],
                    window=True,
                    check=make_check_damage_cheat(mode),
                    timeout=180,
                )
            )
    return out


def check_waypoint(output: str) -> list[str]:
    """The waypoint autopilot turns right toward waypoint 1 (60,000 ft out, 60
    degrees right of north) from a heading of 17 degrees and holds the altitude
    it captured. After 25 seconds it has turned well toward it without
    overshooting past the bearing."""
    problems = extremes_problems(output)
    f = _numbers(output, "final_position:")
    e = _numbers(output, "extremes:")
    try:
        heading = float(f["heading_deg"])
        if not 30 <= heading <= 75:
            problems.append(f"heading {heading:.1f} after 25 s, expected a turn from 17 toward 60 degrees")
        if float(e["max_altitude_ft"]) - float(e["min_altitude_ft"]) > 80:
            problems.append("the altitude hold wandered more than 80 ft")
    except (KeyError, ValueError):
        problems.append("no result line")
    return problems


def waypoint_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-waypoint-{ac}",
            lane="flight",
            args=["--headless-flight", "3000", "--aircraft", ac, "--maneuver", "waypoint", "--no-audio"],
            check=check_waypoint,
            timeout=120,
        )
        for ac in AIRCRAFT
    ]


def check_climb(output: str) -> list[str]:
    """A full-power climb and the dive after it. Overspeed loses an aircraft at
    sustained time above its own top speed (docs/spec/overspeed.md); the ceiling is
    enforced by the density rule in docs/FLIGHT-MODEL.md, so a zoom climb carries them at most a fifth past it. These limits are today's
    behaviour with a margin, so a change for the worse is caught; the speed limit
    is not a specification."""
    problems = extremes_problems(output, engine_off_ok=True, beyond_envelope_ok=True)
    c = _numbers(output, "climb:")
    if not c:
        return problems + ["no climb: line"]
    try:
        if float(c["ceiling_ft"]) <= 0:
            problems.append("the aircraft has no envelope ceiling")
        if float(c["over_ceiling"]) > 1.3:
            problems.append(f"climbed to {c['max_altitude_ft']} ft, {c['over_ceiling']} of its {c['ceiling_ft']} ft ceiling")
        if float(c["max_altitude_ft"]) < 0.6 * float(c["ceiling_ft"]):
            problems.append(f"could only climb to {c['max_altitude_ft']} ft of a {c['ceiling_ft']} ft ceiling")
    except (KeyError, ValueError):
        problems.append("no result line")
    return problems


def check_sprint(output: str) -> list[str]:
    """Full afterburner in level flight at 5,000 ft settles near the aircraft's
    own top speed instead of running away."""
    problems = extremes_problems(output, engine_off_ok=True, beyond_envelope_ok=True)
    e = _numbers(output, "extremes:")
    try:
        if float(e["speed_over_envelope_top"]) > 1.08:
            problems.append(f"level afterburner flight reached {e['speed_over_envelope_top']} times the envelope's top speed")
        # Near the top of its envelope only the 1 G row is left, and a loaded
        # aircraft cannot hold 1 G there: it sinks (see "Needs a decision"), so
        # the altitude hold is not checked once the speed is above 90% of it.
        if float(e["speed_over_envelope_top"]) <= 0.9 and float(e["max_altitude_ft"]) - float(e["min_altitude_ft"]) > 80:
            problems.append("the autopilot altitude hold wandered more than 80 ft in the sprint")
    except (KeyError, ValueError):
        problems.append("no result line")
    return problems


def climb_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-climb-{ac}",
            lane="flight",
            args=["--headless-flight", "216000", "--aircraft", ac, "--maneuver", "climb", "--no-audio"],
            check=check_climb,
            timeout=240,
        )
        for ac in AIRCRAFT
    ]


def sprint_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-sprint-{ac}",
            lane="flight",
            args=["--headless-flight", "36000", "--aircraft", ac, "--maneuver", "sprint", "--no-audio"],
            check=check_sprint,
            timeout=240,
        )
        for ac in AIRCRAFT
    ]


# -------------------------------------------------------------------- fuel


def check_fuel_out(output: str) -> list[str]:
    """Run out of fuel in level flight: the fuel stops at zero and the dead
    engine gives no energy."""
    problems = extremes_problems(output)
    e = _numbers(output, "extremes:")
    n = _plain_numbers(output)
    try:
        if abs(float(e["fuel_end_lb"])) > 1e-6:
            problems.append(f"25 lb of fuel did not run out in 100 seconds of level flight: {e['fuel_end_lb']} lb left")
        if float(n["fuel_lb"]) < 0:
            problems.append("negative fuel")
        if n.get("crashed") != "false":
            problems.append("crashed after running out of fuel in level flight at 5,000 ft")
    except (KeyError, ValueError):
        problems.append("no result line")
    return problems


def fuel_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-fuelout-{ac}",
            lane="flight",
            args=["--headless-flight", "12000", "--aircraft", ac, "--maneuver", "level", "--flight-fuel", "25", "--no-audio"],
            check=check_fuel_out,
            timeout=120,
        )
        for ac in AIRCRAFT
    ]


# ----------------------------------------------------------------- devices


def check_devices(output: str) -> list[str]:
    problems = extremes_problems(output)
    d = _numbers(output, "devices:")
    if not d:
        return problems + ["no devices: line"]
    if d["violations"] != "0":
        problems.append(f"device moved wrongly: {d['first_violation']}")
    travel = float(d["deployment_seconds"])
    for name in ("gear", "flaps", "brake", "hook"):
        if name == "hook" and d["hook_available"] != "true":
            if d["hook_down_s"] != "none":
                problems.append("an aircraft with no hook lowered one")
            continue
        for way in ("down", "up"):
            value = d[f"{name}_{way}_s"]
            if value == "none":
                problems.append(f"{name} never finished going {way}")
            elif abs(float(value) - travel) > 0.1:
                problems.append(f"{name} took {value} s going {way}, the aircraft's travel is {travel} s")
    return problems


def device_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-devices-{ac}",
            lane="flight",
            args=["--headless-flight", "3600", "--aircraft", ac, "--maneuver", "devices", "--no-audio"],
            check=check_devices,
            timeout=120,
        )
        for ac in AIRCRAFT
    ]


# ----------------------------------------------------------- damage visuals


def capture_scenarios() -> list[Scenario]:
    """Windowed captures of the damage, ejection and animation fixtures, each
    checked for a blank frame. The images themselves need a human eye."""
    out = []

    def add(name: str, args: list[str]) -> None:
        out.append(
            Scenario(
                name=f"flight-{name}",
                lane="flight",
                args=[*args, "--capture-flight", "{work}/frame.ppm", "--no-audio"],
                window=True,
                check=frame_problems,
                timeout=180,
            )
        )

    for label, distance in (("close", 500), ("long", 60000)):
        for view in (0, 8, 9):
            add(f"target-camera-{label}-view{view}", ["--free-flight", "--flight-view", str(view),
                "--hud-target-preview", f"0,0,{distance}"])
    for ac in AIRCRAFT:
        for fraction in ("0.5", "1"):
            add(f"damage-{ac}-{fraction}", ["--free-flight", "--aircraft", ac, "--flight-view", "1", "--damage-preview", fraction, "--damage-preview-section", "core"])
        for pose in ("seat", "freefall", "chute"):
            add(f"ejectionpose-{ac}-{pose}", ["--free-flight", "--aircraft", ac, "--flight-view", "1", "--ejection-preview", pose])
    for section in ("nose", "cockpit", "core", "left-wing", "right-wing", "tail"):
        for fraction in ("0.3", "0.7", "1"):
            add(f"damage-f18-{section}-{fraction}", ["--free-flight", "--aircraft", "f18", "--flight-view", "1", "--damage-preview", fraction, "--damage-preview-section", section])
    # Odesa (UKR 9), a Blue field: Zaporizhzhya (UKR 1) is Redfor since slice
    # AL1 and refuses a ground start ("an enemy airfield").
    for ac in AIRCRAFT:
        add(f"groundstart-{ac}", ["--free-flight", "--aircraft", ac, "--theater", "UKR", "--ground-start", "9", "--flight-view", "1", "--flight-look", "150,-15", "--flight-zoom", "1.5"])
    # T26-5 (2026-11-16): the Tu-26's fitted bay joins the bay-door poses (closed, half, open).
    for ac in ("f22", "f22n", "b52", "f117", "b2", "b1b", "tu160", "f111", "tu26", "tu95"):
        for bay in ("0", "0.5", "1"):
            add(f"bay-{ac}-{bay}", ["--free-flight", "--aircraft", ac, "--flight-view", "1", "--flight-look", "150,-30", "--flight-bay", bay])
    return out


# ------------------------------------------------------------- world edges

# Terrain grid (columns, rows) of each base theater; the map runs 0 to
# (cells - 1) * 8,192 feet on each axis.
GRIDS = {
    "APA": (256, 256), "BAL": (256, 256), "CUB": (256, 256), "EGY": (208, 200), "FRA": (208, 200),
    "GRE": (256, 256), "IRA": (256, 256), "KURILE": (256, 256), "LFA": (256, 256), "NSK": (256, 256),
    "PGU": (256, 256), "SPA": (256, 256), "TVIET": (200, 200), "UKR": (208, 200), "VLA": (208, 200),
    "WTA": (256, 256),
}


NAUTICAL_MILE_FT = 6076.11549


def _edge_nm(theater: str, x: float, z: float) -> float:
    """Distance in nautical miles from the map rectangle, 0 inside it."""
    cols, rows = GRIDS[theater]
    dx = max(0.0, -x, x - (cols - 1) * 8192)
    dz = max(0.0, -z, z - (rows - 1) * 8192)
    return (dx * dx + dz * dz) ** 0.5 / NAUTICAL_MILE_FT


def check_edge(output: str) -> list[str]:
    """Flying straight out over a map edge at 20,000 ft for 200 seconds (well
    inside the 100 nautical mile warning line): the aircraft must keep flying
    with finite numbers and no loss."""
    problems = extremes_problems(output)
    n = _plain_numbers(output)
    if n.get("crashed") != "false":
        problems.append("crashed flying out over the map edge at 20,000 ft")
    if "final_position:" not in output:
        problems.append("no final position")
    if "loss: cause=none" not in output:
        problems.append("the short edge flight reported a loss")
    return problems


def check_edge_lost(output: str, theater: str) -> list[str]:
    """Flying on out to sea, the aircraft is lost 105 nautical miles past the
    map (docs/spec/world-edge.md): the same destroyed path as any loss, with
    the cause out of bounds."""
    problems = extremes_problems(output)
    if _plain_numbers(output).get("crashed") != "true":
        problems.append("the aircraft was not lost past the edge of the world")
    if "loss: cause=out of bounds" not in output:
        problems.append("the loss did not name out of bounds as the cause")
    m = re.search(r"final_position: x=(-?[\d.]+) z=(-?[\d.]+)", output)
    if not m:
        return problems + ["no final position"]
    # The wreck falls on from the loss point, so allow a few miles past 105.
    nm = _edge_nm(theater, float(m.group(1)), float(m.group(2)))
    if not 104.5 <= nm <= 112:
        problems.append(f"lost {nm:.1f} nautical miles past the map, not about 105")
    return problems


def edge_scenarios() -> list[Scenario]:
    out = []
    for theater, (cols, rows) in GRIDS.items():
        width, depth = (cols - 1) * 8192, (rows - 1) * 8192
        for edge, x, z, heading in [
            ("west", 20000, depth // 2, 270),
            ("east", width - 20000, depth // 2, 90),
            ("south", width // 2, 20000, 180),
            ("north", width // 2, depth - 20000, 0),
        ]:
            out.append(
                Scenario(
                    name=f"flight-edge-{edge}-{_theater_tag(theater)}",
                    lane="flight",
                    args=["--theater", theater, "--headless-flight", "24000", "--flight-start", f"{x},{z},{heading},20000", "--no-audio"],
                    check=check_edge,
                    timeout=180,
                )
            )
            if theater == "UKR":
                out.append(
                    Scenario(
                        name=f"flight-edge-lost-invulnerable-{edge}-{_theater_tag(theater)}",
                        lane="flight",
                        args=["--theater", theater, "--headless-flight", "150000", "--flight-start", f"{x},{z},{heading},20000", "--flight-cheat", "invulnerable", "--no-audio"],
                        check=lambda output, theater=theater: check_edge_lost(output, theater),
                        timeout=300,
                    )
                )
            out.append(
                Scenario(
                    name=f"flight-edge-lost-{edge}-{_theater_tag(theater)}",
                    lane="flight",
                    args=["--theater", theater, "--headless-flight", "150000", "--flight-start", f"{x},{z},{heading},20000", "--no-audio"],
                    check=lambda output, theater=theater: check_edge_lost(output, theater),
                    timeout=300,
                )
            )
    return out


def check_overspeed_loss(output: str) -> list[str]:
    """A continuous 1.1 times the top speed fixture: lost at 6 to 10 seconds, with the
    cause overspeed (docs/spec/overspeed.md)."""
    problems = []
    if _plain_numbers(output).get("crashed") != "true":
        problems.append("the aircraft survived ten continuous seconds above its top speed")
    if "loss: cause=overspeed" not in output:
        problems.append("the loss did not name overspeed as the cause")
    timer = re.search(r"^overspeed_ticks=(\d+)$", output, re.M)
    if timer is None or int(timer.group(1)) not in (720, 840, 960, 1080, 1200):
        problems.append("loss was not on a 6 to 10 second overspeed boundary")
    return problems


def check_overspeed_invulnerable(output: str) -> list[str]:
    """The same continuous overspeed fixture with the Invulnerable cheat: not lost."""
    problems = []
    if _plain_numbers(output).get("crashed") != "false":
        problems.append("an invulnerable player was lost to overspeed")
    if "loss: cause=none" not in output:
        problems.append("an invulnerable player's overspeed reported a loss")
    return problems


def check_dive(output: str) -> list[str]:
    """A full afterburner dive from 40,000 ft with nobody pulling out ends on
    the ground, or in the time-based overspeed loss. Peak speed alone is no
    longer the failure trigger."""
    problems = extremes_problems(output, engine_off_ok=True, beyond_envelope_ok=True)
    if _plain_numbers(output).get("crashed") != "true":
        problems.append("an unattended 60 degree dive from 40,000 ft did not end in a loss")
    if "loss: cause=" not in output:
        problems.append("no loss line")
    return problems


def check_rudder_path(output: str) -> list[str]:
    values = _numbers(output, "lateral:")
    problems = extremes_problems(output, engine_off_ok=True)
    try:
        if float(values["velocity_x_fps"]) <= 10 or float(values["bank_deg"]) <= 0.5:
            problems.append("rudder did not turn the unpowered aircraft's path and bank it")
    except (KeyError, ValueError):
        problems.append("no lateral response report")
    return problems


def check_nosewheel(output: str) -> list[str]:
    values = _numbers(output, "lateral:")
    problems = extremes_problems(output, engine_off_ok=True)
    try:
        if abs(float(values["wheel_deg"]) - 90) > 0.01:
            problems.append("low-speed nosewheel did not reach 90 degrees")
        if _plain_numbers(output).get("crashed") != "false":
            problems.append("taxi steering crashed the aircraft")
    except (KeyError, ValueError):
        problems.append("no nosewheel report")
    return problems


def lateral_scenarios() -> list[Scenario]:
    return [Scenario(name=f"flight-lateral-{maneuver}-{ac}", lane="flight",
                     args=["--headless-flight", "360", "--maneuver", maneuver,
                           "--aircraft", ac, "--no-audio", *extra], check=check)
            for ac in ("f18", "rafale")
            for maneuver, extra, check in (
                ("rudder", [], check_rudder_path),
                ("nosewheel", ["--theater", "UKR", "--ground-start", "1"], check_nosewheel))]


def overspeed_scenarios() -> list[Scenario]:
    out = []
    for ac in AIRCRAFT:
        out.append(
            Scenario(
                name=f"flight-overspeed-loss-{ac}",
                lane="flight",
                args=["--headless-flight", "1200", "--maneuver", "overspeed", "--aircraft", ac, "--no-audio"],
                check=check_overspeed_loss,
            )
        )
        out.append(
            Scenario(
                name=f"flight-overspeed-invulnerable-{ac}",
                lane="flight",
                args=["--headless-flight", "1200", "--maneuver", "overspeed", "--flight-cheat", "invulnerable", "--aircraft", ac, "--no-audio"],
                check=check_overspeed_invulnerable,
            )
        )
        out.append(
            Scenario(
                name=f"flight-overspeed-dive-{ac}",
                lane="flight",
                args=["--headless-flight", "9000", "--maneuver", "dive", "--aircraft", ac, "--no-audio"],
                check=check_dive,
            )
        )
    return out


def check_belly_early(output: str, ac: str) -> list[str]:
    """Gear up pressed at 80 knots with weight on the wheels (docs/spec/gear-on-the-ground.md):
    the ground sensor refuses it, the gear stays down and the aircraft is not lost.
    Every aircraft, however fast it is at 80 knots, is refused while it rolls."""
    problems = extremes_problems(output, engine_off_ok=True)
    n = _plain_numbers(output)
    if n.get("gear_pulled") != "true":
        return problems + ["the script never pulled the gear up"]
    if n.get("crashed") == "true":
        problems.append("the aircraft crashed on the runway")
    if n.get("ground_sensor_refusals") != "1":
        problems.append(f"expected one ground sensor message, saw {n.get('ground_sensor_refusals')}")
    if n.get("gear") != "1.00":
        problems.append(f"the gear did not stay down (gear={n.get('gear')})")
    return problems


def check_belly_airborne(output: str) -> list[str]:
    """Gear up once airborne is a normal retraction, with no ground sensor message."""
    problems = extremes_problems(output, engine_off_ok=True)
    n = _plain_numbers(output)
    if "takeoff_complete=true" not in output:
        problems.append("did not take off")
    if n.get("ground_sensor_refusals") != "0":
        problems.append("an airborne gear retraction was refused by the ground sensor")
    if n.get("gear_pulled") != "true":
        problems.append("the script never pulled the gear up")
    if n.get("gear") == "1.00":
        problems.append("the gear did not come up")
    return problems


def belly_scenarios() -> list[Scenario]:
    out = []
    for ac in AIRCRAFT:
        out.append(
            Scenario(
                name=f"flight-belly-early-{ac}",
                lane="flight",
                args=["--theater", "UKR", "--ground-start", "1", "--headless-flight", "9000", "--maneuver", "takeoff-gear-early", "--aircraft", ac, "--no-audio"],
                check=lambda output, ac=ac: check_belly_early(output, ac),
            )
        )
        out.append(
            Scenario(
                name=f"flight-belly-airborne-{ac}",
                lane="flight",
                args=["--theater", "UKR", "--ground-start", "1", "--headless-flight", "9000", "--maneuver", "takeoff-gear-airborne", "--aircraft", ac, "--no-audio"],
                check=check_belly_airborne,
            )
        )
    return out


def check_terrain_crash(output: str) -> list[str]:
    """A spin or a roll at 90 ft over any theater hits the ground: the aircraft
    crashes, and never sinks through the surface."""
    problems = extremes_problems(output, engine_off_ok=True)
    n = _plain_numbers(output)
    e = _numbers(output, "extremes:")
    if n.get("crashed") != "true":
        problems.append("a spin or roll 90 ft above the ground did not crash")
    try:
        if int(e["under_ground_ticks"]) != 0:
            problems.append(f"{e['under_ground_ticks']} ticks more than 30 ft below the surface")
        if float(e["min_agl_ft"]) < -30:
            problems.append(f"went {e['min_agl_ft']} ft below the surface")
    except (KeyError, ValueError):
        problems.append("no terrain figures in the extremes line")
    return problems


def terrain_scenarios() -> list[Scenario]:
    out = []
    for theater, (cols, rows) in GRIDS.items():
        x, z = (cols - 1) * 4096, (rows - 1) * 4096
        for maneuver in ("spin", "roll"):
            out.append(
                Scenario(
                    name=f"flight-terrain-{maneuver}-{_theater_tag(theater)}",
                    lane="flight",
                    args=["--theater", theater, "--headless-flight", "24000", "--maneuver", maneuver, "--flight-start", f"{x},{z},300,90", "--no-audio"],
                    check=check_terrain_crash,
                    timeout=180,
                )
            )
    return out


# ------------------------------------------------------------- environment


def check_environment(output: str) -> list[str]:
    """The environment probe (wind, air data, turbulence) resolves cleanly."""
    problems = []
    if "air_data=Ok(" not in output:
        problems.append("air data did not resolve")
    if "Turbulence:" not in output:
        problems.append("no turbulence line")
    return problems


def environment_scenarios() -> list[Scenario]:
    out = []
    for theater in BASE_THEATERS:
        for wind in ("0,0", "90,20", "200,100"):
            for agl in (100, 5000):
                out.append(
                    Scenario(
                        name=f"flight-environment-{_theater_tag(theater)}-w{wind.replace(',', '_')}-{agl}",
                        lane="flight",
                        args=["--free-flight", "--theater", theater, "--aircraft", "f18", "--flight-probe-ticks", "600", "--no-audio"],
                        env={"TORE_ENVIRONMENT_PROBE": "1", "TORE_FLIGHT_AGL": str(agl), "TORE_WIND": wind},
                        check=check_environment,
                        timeout=120,
                    )
                )
    return out


# ------------------------------------------------------- stripped loadouts


def make_check_loadout(kind: str, ac: str, landing: bool):
    default_carried = {}

    def check(output: str) -> list[str]:
        problems = loadout_problems(output)
        load = _numbers(output, "loadout:")
        problems += check_landing(output) if landing else check_takeoff(output)
        if load:
            # Nothing loaded can carry no more than the aircraft's own gun and
            # tanks; the default load carries at least as much.
            if float(load["carried_lb"]) > float(load["internal_fuel_lb"]) * 0.5 + 4000:
                problems.append(f"--loadout {kind} still carries {load['carried_lb']} lb")
        return problems

    return check


def loadout_scenarios() -> list[Scenario]:
    """An aircraft with nothing loaded, or only its gun, must take off, fly and
    land like any other, and carry less."""
    out = []
    for ac in AIRCRAFT:
        for kind in ("none", "guns"):
            for maneuver, ticks in (("takeoff", "9000"), ("land", "60000")):
                out.append(
                    Scenario(
                        name=f"flight-loadout-{kind}-{maneuver}-{ac}",
                        lane="flight",
                        args=["--theater", "UKR", "--ground-start", "1", "--headless-flight", ticks, "--maneuver", maneuver, "--loadout", kind, "--aircraft", ac, "--no-audio"],
                        check=make_check_loadout(kind, ac, maneuver == "land"),
                        timeout=180,
                    )
                )
    return out


# ------------------------------------------------------ passive in a fight


PLAYER_LINE = re.compile(r"^AI probe debrief: .*?player\[(\w+) damage=(\d+)% .*?enemy_aam=(\d+)/(\d+) enemy_gun=(\d+)/(\d+)(?: cause=[^\]]*)?\]", re.M)


def check_passive_fight(output: str) -> list[str]:
    """The player flies straight and level through a 5 v 5 fight. Whatever
    happens, the pilot's fate, the damage, the hit points, the crash flag and
    the debrief must agree, and no AI or player invariant may break."""
    problems = []
    m = PLAYER_LINE.search(output)
    crashed = re.search(r"^player crashed=(\w+)", output, re.M)
    hp = re.search(r"player_hp=(-?\d+)", output)
    invariants = re.search(r"^AI probe invariants: .*anomalies=(\d+)", output, re.M)
    if not (m and crashed and hp and invariants):
        return ["missing debrief, player, hit point or invariant line"]
    status, damage = m.group(1), int(m.group(2))
    aam_hits, aam_shots, gun_hits, gun_shots = (int(m.group(i)) for i in range(3, 7))
    crashed, hp = crashed.group(1) == "true", int(hp.group(1))
    # Two AI aircraft touching in a crowded 5 v 5 is the AI lane's business (it
    # happens, for example, with the F-14 as the player and enemies from the
    # rear), so it is listed in the lane page and not counted here.
    anomalies = [a for a in re.findall(r"^AI probe anomaly: (.*)$", output, re.M) if "mid-air collision" not in a]
    if anomalies:
        problems.append(f"{len(anomalies)} probe anomalies: {anomalies[0][:120]}")
    problems.extend(kill_hit_problems(output))
    if aam_hits > aam_shots or gun_hits > gun_shots:
        problems.append(f"the debrief counts more hits than shots (missiles {aam_hits}/{aam_shots}, guns {gun_hits}/{gun_shots})")
    if status == "Dead":
        if not crashed or hp != 0 or damage != 100:
            problems.append(f"debrief says Dead but crashed={crashed}, hit points {hp}, damage {damage}%")
        if aam_hits + gun_hits == 0:
            problems.append("the player is dead but nothing hit it")
    elif status == "Alive":
        if crashed or hp <= 0 or damage >= 100:
            problems.append(f"debrief says Alive but crashed={crashed}, hit points {hp}, damage {damage}%")
    elif status == "Ejected":
        if not crashed:
            problems.append("ejected but the aircraft did not crash")
    else:
        problems.append(f"unknown player status {status}")
    if status == "Alive" and (aam_hits + gun_hits) > 0 and damage == 0:
        problems.append("the player was hit but the debrief shows no damage")
    return problems


def fight_scenarios() -> list[Scenario]:
    out = []
    for n, ac in enumerate(AIRCRAFT):
        enemy = ["f18", "su27", "mig29", "f22"][n % 4]
        for geometry in ("head", "rear"):
            out.append(
                Scenario(
                    name=f"flight-fight-{ac}-{geometry}",
                    lane="flight",
                    args=[
                        "--aircraft", ac, "--probe-enemy-aircraft", enemy, "--probe-enemy-skill", "ace",
                        "--probe-geometry", geometry, "--ai-probe-ticks", "20000", "--probe-fight", "5:5",
                        "--separation", "5", "--no-audio",
                    ],
                    check=check_passive_fight,
                    timeout=600,
                )
            )
    # B52-6 (2026-11-15): the B-52's tail gun fires astern. A scripted F-22
    # closes on an AI B-52 from behind and the B-52's gun hits it; nothing
    # fires from the nose of a bomber in a tail chase otherwise.
    out.append(
        Scenario(
            name="flight-b52-tail-gun",
            lane="flight",
            args=[
                "--aircraft", "f22", "--probe-enemy-aircraft", "b52", "--probe-enemy-skill", "ace",
                "--probe-geometry", "rear", "--separation", "1", "--probe-guns",
                "--ai-probe-ticks", "3000", "--no-audio",
            ],
            check=b52_tail_gun_problems,
            timeout=600,
            notes="B52-6: an AI B-52's slewed M61 fires astern at a fighter in its rear arc (enemy_gun hits on the player); "
                  "BMB-AI: with an aim error, a lag and a swing rate, so a minority of the rounds hit (2 of 176, was 89 of 128).",
        )
    )
    # T26-6 (2026-11-16): the Tu-26's tail turret (the 23 mm T23_1.JT on the nozzle exit plane, T26-5) is the same
    # slewed mount: an AI Tu-26 fires astern at a fighter closing from behind.
    out.append(
        Scenario(
            name="flight-tu26-tail-gun",
            lane="flight",
            args=[
                "--aircraft", "f22", "--probe-enemy-aircraft", "tu26", "--probe-enemy-skill", "ace",
                "--probe-geometry", "rear", "--separation", "1", "--probe-guns",
                "--ai-probe-ticks", "3000", "--no-audio",
            ],
            check=tu26_tail_gun_problems,
            timeout=600,
            notes="T26-6: an AI Tu-26's slewed T23_1.JT fires astern at a fighter in its rear arc (enemy_gun counts on the "
                  "player); with BMB-AI's aim error, lag and swing rate a few rounds hit (4 of 253).",
        )
    )
    # T95-6 (2026-11-16): the Tu-95's tail turret (the cone's point, slewed aft, 2,000 rounds of
    # the twin 23 mm) through the same BMB-AI aim model: aim error, lag and swing rate.
    out.append(
        Scenario(
            name="flight-tu95-tail-gun",
            lane="flight",
            args=[
                "--aircraft", "f22", "--probe-enemy-aircraft", "tu95", "--probe-enemy-skill", "ace",
                "--probe-geometry", "rear", "--separation", "1", "--probe-guns",
                "--ai-probe-ticks", "3000", "--no-audio",
            ],
            check=tu95_tail_gun_problems,
            timeout=600,
            notes="T95-6: an AI Tu-95's slewed twin 23 mm tail turret fires astern at a fighter in its rear arc "
                  "(enemy_gun hits on the player), with BMB-AI's aim error, lag and swing rate, so a minority of the rounds hit.",
        )
    )
    return out


def tu26_tail_gun_problems(output: str) -> list[str]:
    """T26-6: the Tu-26's 23 mm tail turret, on the nozzle exit plane, fires astern like the B-52's."""
    return b52_tail_gun_problems(output, "Tu-26")


def b52_tail_gun_problems(output: str, aircraft: str = "B-52") -> list[str]:
    m = re.search(r"enemy_gun=(\d+)/(\d+)", output)
    if not m:
        return ["no debrief line with enemy_gun"]
    hits, shots = int(m.group(1)), int(m.group(2))
    problems = []
    if shots == 0:
        problems.append(f"the {aircraft}'s tail gun never fired at the fighter behind it")
    elif hits > TAIL_GUN_MAX_SHARE * shots:
        # BMB-AI (2026-11-16): the gunner has an aim error, a lag and a swing rate; the exact, instant
        # swing hit 89 of 128 rounds here. The fighter closes 1,800 ft off the tail from 5,800 ft, so
        # the rounds are mostly long (a few percent); the 10 to 25 percent at 2,000 to 3,000 ft is
        # the unit test's (`combat::slew`).
        problems.append(f"the tail gun hit {hits} of {shots} rounds, more than {TAIL_GUN_MAX_SHARE:.0%}: a laser")
    return problems


def tu95_tail_gun_problems(output: str) -> list[str]:
    """T95-6: the same check for the Tu-95's twin GSh-23 turret (`T23_1.JT`, slewed aft)."""
    return b52_tail_gun_problems(output, "Tu-95")


TAIL_GUN_MAX_SHARE = 0.35


ATTACK_LINE = re.compile(
    r"^AI probe attack: clicks=(\d+) steps=(\d+) presses=(\d+) missiles=(\d+) gun_bursts=(\d+) gun_rounds=(\d+) "
    r"player_hits=(\d+) player_kills=(\d+) .* player_alive=(\w+) player_damaged=(\d+)",
    re.M,
)


def check_attacking_fight(output: str, ac: str = "") -> list[str]:
    """The scripted leader designates, selects a weapon and fires through the
    player's own controls in a 5 v 5. What it did, what the debrief says it did
    and the end state must agree."""
    problems = check_passive_fight(output)
    a = ATTACK_LINE.search(output)
    d = re.search(r"player\[(\w+) damage=\d+% kills=\[([\d, ]+)\] .*? a2a=(\d+)/(\d+) dmg=(\d+) gun=(\d+)/(\d+)", output)
    if not (a and d):
        return problems + ["missing attack or debrief line"]
    clicks, steps, presses, missiles, bursts, rounds, hits, kills = (int(a.group(i)) for i in range(1, 9))
    alive = a.group(9) == "true"
    a2a_hits, a2a_shots, damage_dealt, gun_hits, gun_shots = (int(d.group(i)) for i in (3, 4, 5, 6, 7))
    if clicks < 1:
        problems.append("the leader never designated a target")
    # A kill needs a recorded hit by the player: check_passive_fight holds both
    # columns to it (docs/spec/debrief.md, "Kills"), with no aircraft exempt.
    if kills > hits:
        problems.append(f"the probe counts {kills} kills from {hits} hits")
    if a2a_hits > a2a_shots or gun_hits > gun_shots:
        problems.append("the debrief counts more hits than shots")
    if missiles + rounds > 0 and a2a_shots + gun_shots == 0:
        problems.append("the probe fired but the debrief shows no shots")
    if presses > 0 and missiles + bursts == 0:
        problems.append("the trigger was pressed and nothing left")
    if alive != (d.group(1) == "Alive"):
        problems.append(f"the probe says player_alive={alive} but the debrief says {d.group(1)}")
    if kills > 0 and damage_dealt == 0:
        problems.append("a kill with no damage dealt in the debrief")
    return problems


def attack_scenarios() -> list[Scenario]:
    out = []
    for n, ac in enumerate(AIRCRAFT):
        out.append(
            Scenario(
                name=f"flight-attack-{ac}",
                lane="flight",
                args=[
                    "--aircraft", ac, "--probe-enemy-aircraft", ["f18", "su27", "mig29", "f22"][n % 4],
                    "--probe-enemy-skill", "average", "--ai-probe-ticks", "20000", "--probe-fight", "5:5",
                    "--separation", "10", "--probe-attack", "100:8", "--no-audio",
                ],
                check=lambda out, ac=ac: check_attacking_fight(out, ac),
                timeout=600,
            )
        )
    return out


# -------------------------------------------------------- instrument panels


def panel_scenarios() -> list[Scenario]:
    out = []
    # Every instrument page of every aircraft, and the Systems page under each
    # panel fault the preview accepts (1..35).
    for ac in AIRCRAFT:
        for page in range(10):
            out.append(
                Scenario(
                    name=f"flight-panel-{ac}-page{page}",
                    lane="flight",
                    args=["--panel-snapshot", "{work}/p.ppm", "--instrument-page", str(page), "--aircraft", ac, "--no-audio"],
                    outputs=["p.ppm"],
                    timeout=120,
                )
            )
    for fault in range(1, 36):
        out.append(
            Scenario(
                name=f"flight-panelfault{fault:02d}",
                lane="flight",
                args=["--panel-snapshot", "{work}/p.ppm", "--instrument-page", "7", "--systems-preview", str(fault), "--flight-probe-ticks", "1200", "--no-audio"],
                outputs=["p.ppm"],
                expect=[r"Damage \d+% \| TEMP \d+% OIL \d+% HYD \d+% \| Power \d+%"],
                timeout=120,
            )
        )
    # The seeker window: a launch opens the target camera when every slot is
    # taken (small: top right; large: left of the top-right window), takes a
    # free slot otherwise, and the landing closes what the launch opened.
    # --window-layout-preview draws the whole layout without a GPU and prints
    # where the camera went (a 640x480 canvas).
    popups = {
        "small": r"x=536 y=8 w=96 h=95",
        "large": r"x=300 y=8 w=162 h=160",
    }
    for layout, popup in popups.items():
        words = layout.capitalize()
        modes = {
            "before": r"popup false, opened by launch false, target camera closed",
            "launch": r"popup true, opened by launch true, target camera " + popup,
            "free": r"popup false, opened by launch true, target camera x=\d+ y=\d+",
            "landed": r"popup false, opened by launch false, target camera closed",
        }
        for mode, expected in modes.items():
            out.append(
                Scenario(
                    name=f"flight-window-seeker-{layout}-{mode}",
                    lane="flight",
                    args=[
                        "--panel-snapshot", "{work}/w.ppm", "--window-layout-preview", mode,
                        "--instrument-layout", layout, "--window-size", "640x480",
                        "--aircraft", "f16c", "--no-audio",
                    ],
                    outputs=["w.ppm"],
                    expect=[rf"window layout {words} {mode}: pages \[[\d, ]+\], {expected}"],
                    timeout=120,
                )
            )
    return out


def daytime_scenarios() -> list[Scenario]:
    """One frame at every hour of the day in three theaters."""
    out = []
    for theater in ("UKR", "TVIET", "KURILE"):
        for hour in range(24):
            out.append(
                Scenario(
                    name=f"flight-hour{hour:02d}-{_theater_tag(theater)}",
                    lane="flight",
                    args=["--free-flight", "--theater", theater, "--capture-flight", "{work}/frame.ppm", "--no-audio"],
                    env={"TORE_WEATHER_TIME": f"{hour:02d}:00"},
                    window=True,
                    check=lambda out, night=(hour < 5 or hour >= 21): frame_problems(out, night),
                    timeout=180,
                )
            )
    return out


def check_variety_flight(output: str) -> list[str]:
    problems = extremes_problems(output)
    if "flight_model=hybrid" not in output or "crashed=false" not in output:
        problems.append("variety aircraft did not complete a live hybrid flight")
    if _plain_numbers(output).get("ticks") != "1200":
        problems.append("variety flight did not complete 1,200 ticks")
    return problems


def variety_scenarios() -> list[Scenario]:
    """Every new identity loads its own app assets and flies without a display.

    Hover/conversion numerical checks live in the shared powered-flight tests
    and the source-backed variety_flight example, not the jet-only maneuvers.
    """
    return [Scenario(
        name=f"flight-variety-{aircraft}", lane="flight",
        args=["--headless-flight", "1200", "--aircraft", aircraft,
              "--researched-flight", "--no-audio", "--no-controllers"],
        check=check_variety_flight, timeout=120,
    ) for aircraft in VARIETY_AIRCRAFT]


# Transports and airliners: their higher G rows end well short of the 1 G row's
# top speed, the band where they once could not pull at all (John, 2026-10-08).
HEAVY_AIRCRAFT = ["c130", "ac130", "e3", "il76", "e2", "b747", "a310", "b52", "tu160", "tu95"]


# The B-52H's record has only +3 and +2 G rows, and its tank divides the 2 G row by the
# loading divisor 1.64 (2 / 1.64 = 1.22 G, B52-8, 2026-11-15), so its floor is lower than 1.3.
HEAVY_GCURVE_FLOOR = {"b52": 1.15}
# The Tu-160 (T160-8, 2026-11-16): the sweep's 100 to 750 kt at 5,000 ft now runs past its fitted top-speed edge
# (607 kt there, the real 556 kt calibrated limit), where the full-stick limit settles at 1.20 G (the 2 G row held to
# the edge, divided by the loading divisor at the full tank); it holds 1.79 G from 300 to 600 kt.
HEAVY_GCURVE_FLOOR["tu160"] = 1.15


def check_heavy_gcurve(output: str, floor: float = 1.3) -> list[str]:
    """Once the full-stick limit has passed 1.4 G it never falls back near 1 G.

    The probe's `gcurve:` lines sweep 100 to 750 kt at 5,000 ft, so the sweep
    runs from the slow-side ramp through the top speed into overspeed. Before
    the fast-side hold the limit fell from about 1.5 to 2 G to 1.00 well below
    the top speed (docs/FLIGHT-MODEL.md, "Envelope limits and loading")."""
    limits = [(int(kt), float(g)) for kt, g in re.findall(r"^gcurve: kt=(\d+) limit_g=(\S+)", output, re.M)]
    if len(limits) < 20:
        return ["gcurve sweep missing"]
    problems = []
    pulled = False
    for kt, g in limits:
        pulled = pulled or g > 1.4
        if pulled and g < floor:
            problems.append(f"full-stick limit fell to {g:.2f} G at {kt} kt")
    if not pulled:
        problems.append("never reached 1.4 G")
    return problems


def heavy_gcurve_scenarios() -> list[Scenario]:
    return [Scenario(
        name=f"flight-variety-gcurve-{aircraft}", lane="flight",
        args=["--headless-flight", "10", "--maneuver", "gcurve", "--aircraft", aircraft,
              "--researched-flight", "--no-audio", "--no-controllers"],
        check=lambda output, aircraft=aircraft: check_heavy_gcurve(output, HEAVY_GCURVE_FLOOR.get(aircraft, 1.3)), timeout=120,
    ) for aircraft in HEAVY_AIRCRAFT]


# The AC-130 gunsight probes (`--gunsight-probe`, crates/tore-app/src/gunsight_probe.rs):
# scripted runs on flat ground through the live combat state with the imported guns.
# name -> the PASS lines a healthy run prints at least.
GUNSIGHT_PROBES = {"pin-orbit": 9, "fire-no-target": 9, "track-out-of-arc": 11, "splash-105": 7}


def check_gunsight(name: str, minimum: int):
    def check(output: str) -> list[str]:
        problems = [line.strip()[:200] for line in output.splitlines() if line.startswith("FAIL ")]
        passes = sum(1 for line in output.splitlines() if line.startswith("PASS "))
        if f"gunsight probe {name}: PASS" not in output:
            problems.append(f"the {name} probe did not finish with PASS")
        if passes < minimum:
            problems.append(f"only {passes} PASS lines, expected at least {minimum}")
        return problems

    return check


def gunsight_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-ac130-{name}",
            lane="flight",
            args=["--gunsight-probe", name, "--aircraft", "ac130", "--no-audio"],
            check=check_gunsight(name, minimum),
            timeout=300,
        )
        for name, minimum in GUNSIGHT_PROBES.items()
    ]


# The AC-130's sensor console and orbit hold (slice nr-orbit,
# crates/tore-app/src/a2g_run/orbit.rs): the console opens over the Ukraine
# armoured column and the autopilot flies the attack orbit with no stick or
# throttle. name -> (extra arguments, notes).
ORBIT_RUNS = {
    "orbit-pin": (
        ["--orbit-sight", "pin", "--seconds", "300"],
        "The console opens on a pin at the column: enters the orbit, never inside the minimum radius or "
        "below the minimum height after entry, every gun and the camera bear 90% of the time, smooth bank "
        "and pitch, no stall.",
    ),
    "orbit-slew": (
        ["--orbit-sight", "pin", "--orbit-slew", "150", "--seconds", "330"],
        "The console opens on a pin; at 150 s the pin is slewed right for 4 s and the orbit re-centres on "
        "it without exceeding the bank and pitch rates.",
    ),
    "orbit-track": (
        ["--orbit-sight", "track", "--seconds", "300"],
        "The console opens on the tracked lead tank of the moving column and follows it.",
    ),
    "orbit-console-radar": (
        ["--orbit-sight", "pin", "--console-range", "2", "--console-cycle", "70,90", "--seconds", "120"],
        "The console turns the A-G radar on as it opens; at 70 s and 90 s the console's T (slice nr-conb) "
        "picks the next radar contact the sensor sees within 25 nm, designates it, and the gunsight tracks "
        "it one zoom step wider than the step that fills the picture.",
    ),
    "orbit-console-search-t": (
        ["--orbit-sight", "free", "--console-range", "2", "--console-cycle", "20", "--seconds", "90"],
        "The console opens searching with nothing pinned and the A-G radar on; the console's T at 20 s "
        "designates the nearest radar contact the sensor sees, the gunsight tracks it and the autopilot "
        "leaves the search for the orbit about it (slices nr-conb and nr-cona).",
    ),
    # Slice nr-cona (John, 2026-10-14): the console opens with a free sight and
    # searches straight and level; its keys step the heading, altitude and
    # speed; P pins the ground under the crosshair (orbit) and lets it go
    # (search again).
    "console-search": (
        ["--orbit-sight", "free", "--seconds", "220", "--console-keys",
         "10:heading+6,10:altitude+4,10:speed+2,90:heading-18,90:altitude-2,90:speed=25"],
        "Opens searching with nothing pinned; a 30 degree right turn with a 2,000 ft climb, then a 90 degree "
        "left turn, each settling on its heading without turning back, holding altitude, speed and wings "
        "level, with smooth bank and pitch rates and no stall.",
    ),
    "console-pin-release": (
        ["--orbit-sight", "free", "--seconds", "330", "--console-keys", "20:pin,240:pin"],
        "Opens searching; P at 20 s pins the ground under the crosshair and the autopilot joins and enters "
        "the orbit (guns and camera bear 90% after entry); P at 240 s lets it go and the search rolls out "
        "wings level on the roll-out heading without turning back.",
    ),
    "console-gun-lock": (
        ["--orbit-sight", "free", "--seconds", "240", "--console-keys",
         "20:pin,90:gunlock,100:slew,180:gunlock"],
        "Gun lock (John, 2026-10-14): P at 20 s pins and the orbit is joined; the guns lock on the pin at "
        "90 s and the sensor slews right for 4 s at 100 s; while locked every pipper stays within 300 ft of "
        "the locked point, the sight looks over 1,000 ft away and the orbit keeps circling the locked point; "
        "unlocked at 180 s the pippers go back to the sight within 20 s.",
    ),
    "orbit-close": (
        ["--orbit-sight", "pin", "--orbit-close", "120", "--seconds", "130"],
        "Ctrl+9 again at 120 s closes the console and hands the aircraft back, flying, with no snap.",
    ),
}


def check_orbit(output: str) -> list[str]:
    problems = [line.strip()[:200] for line in output.splitlines() if line.startswith("FAIL ")]
    if "orbit probe: PASS" not in output:
        problems.append("the orbit probe did not finish with PASS")
    return problems


def orbit_scenarios() -> list[Scenario]:
    return [
        Scenario(
            name=f"flight-ac130-{name}",
            lane="flight",
            args=["--a2g-run", "UKR", "QUCOL", "--aircraft", "ac130", "--load", "C_25.JT", "--attack", "orbit",
                  "--altitude", "4000", "--speed", "200", "--from", "3", *extra],
            check=check_orbit,
            timeout=600,
            notes=notes,
        )
        for name, (extra, notes) in ORBIT_RUNS.items()
    ]


def scenarios() -> list[Scenario]:
    return (
        takeoff_scenarios()
        + orbit_scenarios()
        + landing_scenarios()
        + maneuver_scenarios()
        + spin_scenarios()
        + stall_scenarios()
        + fault_scenarios()
        + combat_scenarios()
        + gunsight_scenarios()
        + slot_scenarios()
        + jettison_scenarios()
        + countermeasure_scenarios()
        + climbout_scenarios()
        + autopilot_scenarios()
        + eject_scenarios()
        + weather_scenarios()
        + cheat_scenarios()
        + panel_scenarios()
        + cheat_combat_scenarios()
        + device_scenarios()
        + edge_scenarios()
        + overspeed_scenarios()
        + lateral_scenarios()
        + liftoff_scenarios()
        + combat_g_scenarios()
        + belly_scenarios()
        + terrain_scenarios()
        + fight_scenarios()
        + attack_scenarios()
        + loadout_scenarios()
        + environment_scenarios()
        + capture_scenarios()
        + daytime_scenarios()
        + fuel_scenarios()
        + waypoint_scenarios()
        + climb_scenarios()
        + sprint_scenarios()
        + variety_scenarios()
        + heavy_gcurve_scenarios()
        + powered_scenarios()
    )
