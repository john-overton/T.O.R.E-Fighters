"""Tests for the loaded-performance sweep's checks (tools/battery_scenarios/flight_loads.py)."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from battery_scenarios import flight_loads  # noqa: E402

# One synthetic fighter line per adapter and load, every check passing.
HYBRID = (
    "loadperf: aircraft=f16 model=hybrid load={load} law=game class=fighter afterburner=true empty_lb=19000 "
    "fuel_lb=7000 carried_lb={carried} load_total_payload_lb={carried} external_fuel_lb=0 bay_lb=0 "
    "gross_lb=30000 max_takeoff_lb=42300 loaded_drag_pct=30 drag_law=1.130 gear_drag=23 flaps_drag=76 "
    "roll_ft=1800 liftoff_kt=150.0 climbout_fpm=9000 height_60s_ft=8000 takeoff_crashed=false takeoff_crash=none "
    "low_alt_ft=1000 low_top_kt=790 low_min_kt=150 "
    "low_mil_vmax_kt=600 low_mil_mach=0.91 low_mil_settled=true low_mil_edge=false low_mil_sink=false "
    "low_mil_crashed=false low_mil_roc_fpm=20000 low_mil_roc_kt=350 low_mil_drift_ft=20 low_mil_drag_factor=1.130 "
    "low_ab_vmax_kt=780 low_ab_mach=1.18 low_ab_settled=false low_ab_edge=true low_ab_sink=false "
    "low_ab_crashed=false low_ab_roc_fpm=40000 low_ab_roc_kt=400 low_ab_drift_ft=20 low_ab_drag_factor=1.130 "
    "medium_alt_ft=15000 medium_top_kt=900 medium_min_kt=190 "
    "medium_mil_vmax_kt=520 medium_mil_mach=0.85 medium_mil_settled=true medium_mil_edge=false "
    "medium_mil_sink=false medium_mil_crashed=false medium_mil_roc_fpm=12000 medium_mil_roc_kt=350 "
    "medium_mil_drift_ft=20 medium_mil_drag_factor=1.130 "
    "medium_ab_vmax_kt=880 medium_ab_mach=1.45 medium_ab_settled=false medium_ab_edge=true medium_ab_sink=false "
    "medium_ab_crashed=false medium_ab_roc_fpm=30000 medium_ab_roc_kt=450 medium_ab_drift_ft=20 "
    "medium_ab_drag_factor=1.130 "
    "turn_bank_deg=45 turn_start_kt=350 turn_end_kt=350 turn_throttle=0.70 turn_trend_kt_s=0.00 "
    "turn_drift_ft=30 turn_g=1.41 turn_limit_g=5.00 turn_crashed=false stores={stores}"
)


def line(load="default", carried=4000, stores="AIM9x2", **changes) -> str:
    text = HYBRID.format(load=load, carried=carried, stores=stores)
    for key, value in changes.items():
        text = text.replace(f" {key}=", f" {key}=REPLACED_", 1)
        head, tail = text.split(f" {key}=REPLACED_", 1)
        tail = tail.split(" ", 1)[1] if " " in tail else ""
        text = f"{head} {key}={value} {tail}".rstrip()
    return text


def legacy(text: str) -> str:
    return text.replace("model=hybrid", "model=legacy")


def full_output(**changes) -> str:
    lines = []
    for load in ("clean", "default", "heavy"):
        hybrid = line(load=load, **changes)
        lines += [hybrid, legacy(hybrid)]
    return "\n".join(lines + ["loadperf: done"]) + "\n"


class JudgeTests(unittest.TestCase):
    def judge(self, text: str):
        rows = flight_loads.parse(text)
        self.assertEqual(len(rows), 1)
        return flight_loads.judge(rows[0])

    def test_a_healthy_fighter_passes(self):
        self.assertEqual(self.judge(line()), ([], []))

    def test_a_drag_factor_off_the_stated_law_fails(self):
        fails, _ = self.judge(line(low_mil_drag_factor="1.276"))
        self.assertTrue(any("differs from the stated law" in f for f in fails), fails)

    def test_payload_that_disagrees_with_load_ordnance_fails(self):
        text = line().replace("load_total_payload_lb=4000", "load_total_payload_lb=2600")
        fails, _ = self.judge(text)
        self.assertTrue(any("Load Ordnance total" in f for f in fails), fails)

    def test_no_liftoff_fails(self):
        fails, _ = self.judge(line(roll_ft="none", liftoff_kt="none", climbout_fpm="none"))
        self.assertIn("no liftoff within 30,000 ft", fails)

    def test_long_roll_warns_then_fails(self):
        _, warns = self.judge(line(roll_ft="6000"))
        self.assertTrue(any("ground roll 6000" in w for w in warns), warns)
        fails, _ = self.judge(line(roll_ft="13000"))
        self.assertTrue(any("ground roll 13000" in f for f in fails), fails)

    def test_slow_cruise_fails(self):
        fails, _ = self.judge(line(medium_mil_vmax_kt="240"))
        self.assertTrue(any("cannot hold 250 kt" in f for f in fails), fails)

    def test_legacy_sink_near_top_speed_is_a_known_warning(self):
        text = legacy(line(low_mil_sink="true", low_mil_vmax_kt="700", low_top_kt="790"))
        fails, warns = self.judge(text)
        self.assertEqual(fails, [])
        self.assertTrue(any("legacy cannot hold 1 G past 700 kt" in w for w in warns), warns)

    def test_sink_well_below_top_speed_fails(self):
        fails, _ = self.judge(line(low_mil_sink="true", low_mil_vmax_kt="400"))
        self.assertTrue(any("cannot hold altitude at 400 kt" in f for f in fails), fails)

    def test_turn_altitude_loss_fails_unless_lift_limited(self):
        fails, _ = self.judge(line(turn_drift_ft="900"))
        self.assertTrue(any("lost 900 ft" in f for f in fails), fails)
        fails, warns = self.judge(line(turn_drift_ft="900", turn_bank_deg="30", turn_limit_g="1.15"))
        self.assertEqual(fails, [])
        self.assertTrue(any("lift-limited" in w for w in warns), warns)

    def test_ac130_allowance_turns_its_top_speed_into_a_warning(self):
        text = line(low_ab_vmax_kt="249", medium_ab_vmax_kt="246", medium_mil_vmax_kt="246")
        text = text.replace("aircraft=f16", "aircraft=ac130.pt").replace("class=fighter", "class=heavy")
        text = text.replace("climbout_fpm=9000", "climbout_fpm=900")
        fails, warns = self.judge(text)
        self.assertEqual(fails, [])
        self.assertTrue(any("allowed" in w for w in warns), warns)
        fails, _ = self.judge(text.replace("aircraft=ac130.pt", "aircraft=c130.pt"))
        self.assertTrue(any("under 250" in f for f in fails), fails)


class CheckTests(unittest.TestCase):
    def test_complete_output_passes(self):
        self.assertEqual(flight_loads.check_loads(full_output(), "f16"), [])

    def test_missing_rows_and_unfinished_runs_fail(self):
        self.assertEqual(flight_loads.check_loads("loadperf: aircraft=f16 error=\"x\"\n", "f16"),
                         ["the probe did not finish"])
        text = full_output().replace("model=legacy load=heavy", "model=legacy load=other")
        self.assertIn("no legacy heavy result", flight_loads.check_loads(text, "f16"))

    def test_every_selectable_aircraft_has_one_scenario(self):
        names = [s.name for s in flight_loads.scenarios()]
        self.assertEqual(len(names), 72)
        self.assertEqual(len(set(names)), 72)
        known = [s for s in flight_loads.scenarios() if s.known_failure]
        self.assertEqual([s.name for s in known], ["flight-loads-mig17"])

    def test_report_marks_failures(self):
        rows = flight_loads.parse(full_output(roll_ft="none"))
        table = flight_loads.report(rows)
        self.assertIn("FAIL", table)
        self.assertEqual(table.count("\n| f16"), 6)


if __name__ == "__main__":
    unittest.main()
