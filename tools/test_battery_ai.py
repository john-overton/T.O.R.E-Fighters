"""Tests for the AI lane's output checks (tools/battery_scenarios/ai.py)."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from battery_scenarios import ai  # noqa: E402

CLEAN = """AI probe: aircraft=F/A-18D actors=3 ticks=7200 enemy_skill=None mission=free
t=0 (0.0s) Enemy 1-1 F18: alive=true agl=5000 kt=450 x=1 z=2 hdg=197 terrain_agl=5000
t=1289 (10.7s) destroyed: Enemy 1-1
t=1289 (10.7s) Enemy 1-1 F18: alive=false agl=4185 kt=430 x=1 z=2 hdg=199 terrain_agl=4185
actor=1 Friendly 1-2 F18 activity=In formation alive=true rounds=582 x=1.0 y=2.0 z=3.0 hdg=4.0
actor=2 Enemy 1-1 F18 activity=Destroyed alive=false rounds=582 x=1.0 y=2.0 z=3.0 hdg=4.0
AI probe debrief: FAILURE [Destroy { destroyed: 1, total: 2 }] elapsed=60s player[Alive damage=0% kills=[1, 0, 0, 0, 0, 0, 0, 0, 0, 0] ff=0 a2a=1/1 dmg=140 gun=0/0 a2g=0/0 bomb=0/0 enemy_aam=0/0 enemy_gun=0/0] wingman[-]
AI probe radio: calls=2 heard=2
  5.5s YOU: 'Fox one' ["^FOXONE"]
  10.8s YOU: 'Splash' ["^SPLASH"]
AI probe attack: clicks=1 steps=1 presses=1 missiles=1 gun_bursts=0 gun_rounds=0 player_hits=1 player_kills=1 hits=1 destroyed=1 lost_friendly=0/1 lost_enemy=1/2 player_alive=true player_damaged=0 ejections=0 perceived=1
AI probe totals: wings=3 ticks=7200 shots=3 dropped=0 warnings=0 live_projectiles=0 player_hp=232 target_hp=[1] checksum=0
AI probe invariants: actors=3 samples=7200 anomalies=0 peak_heading_rate=1.0 peak_bank_rate=1.0 peak_kt=450 peak_alt_ft=5000 kinds=[]
"""


class ProbeCheckTests(unittest.TestCase):
    def test_clean_output_passes(self):
        self.assertEqual(ai.probe_problems(CLEAN), [])

    def test_a_kill_needs_a_recorded_hit(self):
        # The spoofed-missile accounting bug: a kill credited, no hit tallied.
        text = CLEAN.replace("a2a=1/1 dmg=140", "a2a=0/1 dmg=0")
        self.assertTrue(any("1 kills but only 0 recorded hits" in p for p in ai.probe_problems(text)))
        # Hits of any weapon class count, in either column.
        text = CLEAN.replace("a2a=1/1 dmg=140", "a2a=0/1 dmg=0").replace("bomb=0/0", "bomb=1/1")
        self.assertEqual(ai.probe_problems(text), [])
        text = CLEAN.replace("wingman[-]", "wingman[Alive damage=0% kills=[0, 1, 0] ff=1 a2a=1/1 dmg=9 gun=0/0 a2g=0/0 bomb=0/0 enemy_aam=0/0 enemy_gun=0/0]")
        self.assertTrue(any("wingman with 2 kills but only 1" in p for p in ai.probe_problems(text)))

    def test_missing_invariants_line(self):
        text = CLEAN.replace("AI probe invariants:", "AI probe other:")
        self.assertTrue(any("invariants" in p for p in ai.probe_problems(text)))

    def test_anomaly_lines_and_allowances(self):
        text = CLEAN + "AI probe anomaly: t=5 (0.0s) outside the world: Enemy 1-1 x=-5 z=1\n"
        self.assertTrue(ai.probe_problems(text))
        self.assertEqual(ai.probe_problems(text, allow_anomalies=("outside the world",)), [])

    def test_labels_and_final_state_must_agree(self):
        text = CLEAN.replace("activity=Destroyed alive=false", "activity=Searching alive=false")
        self.assertTrue(any("dead but" in p for p in ai.probe_problems(text)))
        text = CLEAN.replace("activity=Destroyed alive=false", "activity=Destroyed alive=true")
        problems = ai.probe_problems(text)
        self.assertTrue(any("alive but" in p for p in problems))
        self.assertTrue(any("destroyed at 10.7s but alive" in p for p in problems))

    def test_dropped_launches_and_objective_count(self):
        self.assertTrue(ai.probe_problems(CLEAN.replace("dropped=0", "dropped=2")))
        text = CLEAN.replace("destroyed: 1, total: 2", "destroyed: 2, total: 2")
        self.assertTrue(any("objective" in p for p in ai.probe_problems(text)))
        # Other missions choose their own objective group.
        self.assertEqual(ai.probe_problems(text.replace("mission=free", "mission=intercept")), [])

    def test_debrief_kills_never_below_the_combat_count(self):
        text = CLEAN.replace("kills=[1, 0,", "kills=[0, 0,")
        self.assertTrue(any("kills" in p for p in ai.probe_problems(text)))
        # Credited kills beyond the combat count (an ejection after damage)
        # are fine when each has its recorded hit.
        text = CLEAN.replace("kills=[1, 0,", "kills=[2, 0,").replace("a2a=1/1 dmg=140", "a2a=2/2 dmg=240")
        self.assertEqual(ai.probe_problems(text), [])

    def test_undamaged_ground_collision(self):
        text = CLEAN.replace(
            "t=1289 (10.7s) destroyed: Enemy 1-1\n", ""
        ).replace("alive=false agl=4185 kt=430", "alive=false agl=8 kt=0")
        self.assertTrue(any("flew into the ground" in p for p in ai.probe_problems(text)))
        damaged = text + "AI damage: actor=2 faults=[(4, 1)] return=None\n"
        self.assertFalse(any("flew into the ground" in p for p in ai.probe_problems(damaged)))
        structural = text + "AI damage: actor=2 faults=[] damage_fraction=0.241\n"
        self.assertFalse(any("flew into the ground" in p for p in ai.probe_problems(structural)))
        tiny = text + "AI damage: actor=2 faults=[] damage_fraction=1e-9\n"
        self.assertFalse(any("flew into the ground" in p for p in ai.probe_problems(tiny)))
        healthy = text + "AI damage: actor=2 faults=[] damage_fraction=0\n"
        self.assertTrue(any("flew into the ground" in p for p in ai.probe_problems(healthy)))

    def test_repeated_radio_line(self):
        text = CLEAN + "".join(f"  {20 + i}.0s Red two: 'Contact' []\n" for i in range(3))
        self.assertTrue(any("radio repeats" in p for p in ai.probe_problems(text)))

    def test_hit_calls_may_repeat(self):
        hits = "".join(f"  {20 + i}.0s YOU: 'Get this guy off me' [\"^OFFME\"]\n" for i in range(3))
        self.assertFalse(any("radio repeats" in p for p in ai.probe_problems(CLEAN + hits)))
        calls = "".join(f"  {20 + i}.0s YOU: 'Fox one' [\"^FOXONE\"]\n" for i in range(3))
        self.assertTrue(any("radio repeats" in p for p in ai.probe_problems(CLEAN + calls)))

    def test_scenarios_are_unique_and_named_for_the_lane(self):
        names = [s.name for s in ai.scenarios()]
        self.assertEqual(len(names), len(set(names)))
        self.assertTrue(all(n.startswith("ai-") for n in names))
        self.assertGreater(len(names), 300)

class CrosswindLandingTests(unittest.TestCase):
    """The landing's rudder (2026-12-21): `WHEELS ON` is judged for heading and side speed."""

    WHEELS = ("t=27978 (233.2s) WHEELS ON Friendly 1-2 heading_deg={h} track_deg=-2.08 drift_deg=-2.98 "
              "side_fps={s} cross_ft=-7.0 sink_fps=6.0 kt=109 bank_deg=-0.4 phase=Final\n")

    def check(self, heading: str, side: str, extra: str = "") -> list[str]:
        return ai.crosswind_landing(2.0, 12.0)(CLEAN + self.WHEELS.format(h=heading, s=side) + extra)

    def test_an_aligned_touchdown_passes(self):
        self.assertEqual(self.check("0.90", "-9.6"), [])

    def test_a_crabbed_or_sliding_touchdown_fails(self):
        self.assertTrue(any("degrees off the runway" in p for p in self.check("-5.68", "9.6")))
        self.assertTrue(any("sideways" in p for p in self.check("0.5", "20.0")))

    def test_a_go_around_or_no_touchdown_fails(self):
        self.assertIn("went around", self.check("0.1", "1.0", "t=1 (0.0s) GO-AROUND Friendly 1-2 #1: agl=384\n"))
        self.assertIn("no WHEELS ON line for Friendly 1-2", ai.crosswind_landing(2.0, 12.0)(CLEAN))


class PatternHeavyLandingTests(unittest.TestCase):
    """The replay case (2026-12-27): the probe's landing line is judged for the pattern's lowest
    height, go-arounds and the runway left at the stop."""

    LINE = ("AI probe landing: Friendly 1-2 B52 bank_pattern=25 bank_final=24 lowest_agl_pattern={low} "
            "lowest_final_out=322 go_arounds={rounds} touchdown_kt=112 cross_ft=-0 past_threshold_ft=1290 "
            "runway_left_ft={left} runway_ft=5532 predicted_ft=5510 fuel_start=283926 dumped_lbs=239646\n")

    def own(self, low: str, rounds: str, left: str) -> list[str]:
        problems = ai.pattern_heavy_landing(900, 130)(CLEAN + self.LINE.format(low=low, rounds=rounds, left=left))
        return [p for p in problems if any(k in p for k in ("over the ground", "went around", "runway left"))]

    def test_a_high_pattern_and_a_stop_on_the_runway_pass(self):
        self.assertEqual(self.own("944", "0", "1129"), [])

    def test_a_low_pattern_a_go_around_or_an_overrun_fails(self):
        self.assertTrue(any("over the ground" in p for p in self.own("394", "0", "1129")))
        self.assertTrue(any("went around" in p for p in self.own("944", "1", "1129")))
        self.assertTrue(any("runway left" in p for p in self.own("944", "0", "-1242")))
        self.assertTrue(any("runway left" in p for p in self.own("944", "0", "-")))

    def test_no_landing_line_fails(self):
        self.assertIn("no AI probe landing line for Friendly 1-2", ai.pattern_heavy_landing(900, 130)(CLEAN))


class ShortStripTests(unittest.TestCase):
    """John, 2026-09-30: no ground start on a short strip, and since slice AL1 none at a Redfor
    field, so no AI scenario or fuzz seed uses one."""

    def test_a_short_strip_or_enemy_field_moves_to_the_next_airport_that_is_not(self):
        from battery_scenarios._strips import SHORT_STRIPS, ground_airport, is_enemy_field, is_short_strip

        self.assertEqual(sum(len(v) for v in SHORT_STRIPS.values()), 22)
        self.assertEqual(ground_airport("APA", 1), 1)
        self.assertEqual(ground_airport("APA", 3), 7)
        self.assertEqual(ground_airport("UKR", 1), 2)
        self.assertEqual(ground_airport("UKR", 3), 8)
        self.assertEqual(ground_airport("NSK", 1), 9)
        # No Blue field: the Falklands' one is a short strip, North Vietnam has none.
        self.assertIsNone(ground_airport("LFA", 1))
        self.assertIsNone(ground_airport("TVIET", 1))
        self.assertIsNone(ground_airport("CUB", 3))
        self.assertEqual(ground_airport("~APAF", 2), 2)
        self.assertTrue(is_short_strip("CUB", 13) and not is_short_strip("CUB", 1))
        self.assertTrue(is_enemy_field("UKR", 1) and not is_enemy_field("UKR", 2))

    def test_no_scenario_and_no_fuzz_seed_starts_on_a_short_strip_or_enemy_field(self):
        from battery_scenarios import _ai_fuzz
        from battery_scenarios._strips import is_ground_start

        def theater_and_airport(args):
            if "--ground-start" not in args:
                return None
            theater = args[args.index("--theater") + 1] if "--theater" in args else "UKR"
            return theater, int(args[args.index("--ground-start") + 1])

        from battery_scenarios._strips import is_enemy_field, is_short_strip

        def redfor_start(theater, airport):
            return is_enemy_field(theater, airport) and not is_short_strip(theater, airport)

        for s in ai.scenarios():
            found = theater_and_airport(s.args)
            if found and "--probe-redfor" in s.args:
                # The Redfor seat (slice CL-R) starts at a Redfor field instead.
                self.assertTrue(redfor_start(*found), f"{s.name}: the Redfor seat starts on a short strip or Blue field")
            elif found:
                self.assertTrue(is_ground_start(*found), f"{s.name} starts on a short strip or enemy field")
            if "--enemy-ground-start" in s.args:
                theater = s.args[s.args.index("--theater") + 1] if "--theater" in s.args else "UKR"
                airport = int(s.args[s.args.index("--enemy-ground-start") + 1])
                self.assertTrue(redfor_start(theater, airport), f"{s.name}: the enemy starts on a short strip or Blue field")
        for seed in _ai_fuzz.SEEDS:
            args, _, _ = _ai_fuzz.config(seed)
            found = theater_and_airport(args)
            if found:
                self.assertTrue(is_ground_start(*found), f"fuzz seed {seed} starts on a short strip or enemy field")


class PlayerFliesTests(unittest.TestCase):
    """Probes with no enemy near require the scripted player to survive its climb-out."""

    CRASHED = "player crashed=true gear=false x=1.0 y=2.0 z=3.0 hdg=8.0\n"
    DOWN = "t=2017 (16.8s) player: on_ground=false gear=false crashed=true agl=85 kt=202 x=1 z=2 hdg=8 terrain_agl=85\n"

    def test_a_crashed_player_fails_only_when_asked(self):
        text = CLEAN + self.DOWN + self.CRASHED
        self.assertEqual(ai.probe_problems(text), [])
        problems = ai.probe_problems(text, player_flies=True)
        self.assertEqual(problems, ["the scripted player crashed at tick 2017"])

    def test_a_flying_player_passes(self):
        text = CLEAN + "player crashed=false gear=false x=1.0 y=2.0 z=3.0 hdg=8.0\n"
        self.assertEqual(ai.probe_problems(text, player_flies=True), [])


class LandOrderTests(unittest.TestCase):
    """The scripted player leads a living wing: its land order is accepted and
    the landing is checked. A probe that loses the player on purpose
    (`player_lost`) follows lead succession: the order is refused and the new AI
    lead flies a mission of opportunity, which with no enemy is a return to base
    (John, 2026-09-30)."""

    DOWN = "t=2017 (16.8s) player: on_ground=false gear=false crashed=true agl=85 kt=202 x=1 z=2 hdg=8 terrain_agl=85\n"
    REFUSED = 't=12000 order=LandAtSelected reply="Wing order unavailable: you are not leading your wing"\n'
    ACCEPTED = 't=12000 order=LandAtSelected reply="Land at Simferopol: 1 landing"\n'
    HOME = "t=2017 (16.8s) mission of opportunity: Friendly 1-2 leads, returning to base (no enemy position known)\n"
    LANDED = "AI probe phases: Friendly 1-2: Waiting@0.0s ClimbOut@57.5s Airborne@83.7s Approach@83.7s Final@377.4s Rollout@409.3s Parked@729.0s\n"
    FLYING = "AI probe phases: Friendly 1-2: Waiting@0.0s ClimbOut@57.5s Airborne@83.7s\n"

    def check(self, text, whole=None, lost=True):
        return ai.land_order_checker(whole or (lambda output: ["did not land"]), player_lost=lost)(text)

    def flying(self, text, whole=None):
        return self.check(text, whole, lost=False)

    def passes(self, output):
        return []

    def test_a_crashed_player_is_refused_and_the_new_lead_lands_at_home(self):
        self.assertEqual(self.check(CLEAN + self.DOWN + self.REFUSED + self.HOME + self.LANDED, whole=self.passes), [])

    def test_the_landing_checks_apply_after_the_refusal(self):
        self.assertEqual(self.check(CLEAN + self.DOWN + self.REFUSED + self.HOME + self.LANDED), ["did not land"])

    def test_the_new_lead_must_return_to_base(self):
        problems = self.check(CLEAN + self.DOWN + self.REFUSED + self.FLYING, whole=self.passes)
        self.assertTrue(any("never returned to base" in p for p in problems), problems)

    def test_the_new_lead_must_land(self):
        problems = self.check(CLEAN + self.DOWN + self.REFUSED + self.HOME + self.FLYING, whole=self.passes)
        self.assertTrue(any("never landed" in p for p in problems), problems)

    def test_the_new_lead_has_no_enemy_to_search_for(self):
        text = CLEAN + self.DOWN + self.REFUSED + self.HOME.replace("no enemy position known", "search time up") + self.LANDED
        self.assertTrue(any("wrong reason" in p for p in self.check(text, whole=self.passes)))

    def test_the_lead_may_no_longer_fly_off_the_map(self):
        text = CLEAN + self.DOWN + self.REFUSED + self.HOME + self.LANDED + "AI probe anomaly: t=5 (0.0s) outside the world: Friendly 1-2 x=-5 z=1\n"
        whole = ai.checker(ground=True, need_takeoff=True)
        self.assertTrue(any("outside the world" in p for p in self.check(text, whole=whole)))

    def test_a_wingman_still_waiting_when_the_wing_goes_home_stays_parked(self):
        parked = "AI probe phases: Friendly 1-4: Waiting@0.0s\n"
        text = CLEAN + self.DOWN + self.LANDED + parked
        self.assertTrue(any("1-4 never took off" in p for p in ai.probe_problems(text, ground=True, need_takeoff=True)))
        self.assertEqual(ai.probe_problems(text + self.HOME, ground=True, need_takeoff=True), [])

    def test_the_lost_lead_flies_the_route_then_lands(self):
        route = (
            "t=7119 (59.3s) mission of opportunity: Friendly 1-2 leads, flying its waypoints, 2 left (no enemy position known)\n"
            "t=25608 (213.4s) mission of opportunity: Friendly 1-2 leads, flying its waypoints, 1 left (no enemy position known)\n"
            "t=43672 (363.9s) mission of opportunity: Friendly 1-2 leads, returning to base (waypoints flown)\n"
        )
        self.assertEqual(ai.lost_lead_route_checker(CLEAN + self.DOWN + route + self.LANDED), [])
        problems = ai.lost_lead_route_checker(CLEAN + self.DOWN + self.HOME + self.LANDED)
        self.assertTrue(any("expected" in p for p in problems), problems)

    def test_a_crashed_player_must_not_be_obeyed(self):
        self.assertTrue(any("already crashed" in p for p in self.check(CLEAN + self.DOWN + self.ACCEPTED)))

    def test_a_lost_player_probe_must_lose_the_player(self):
        problems = self.check(CLEAN + self.ACCEPTED, whole=self.passes)
        self.assertTrue(any("did not" in p for p in problems), problems)

    def test_a_flying_player_is_obeyed_and_the_landing_is_checked(self):
        self.assertEqual(self.flying(CLEAN + self.ACCEPTED, whole=self.passes), [])
        self.assertEqual(self.flying(CLEAN + self.ACCEPTED), ["did not land"])

    def test_a_crashed_player_is_reported_not_excused_when_it_should_fly(self):
        text = CLEAN + self.DOWN + self.REFUSED + self.HOME + self.LANDED
        problems = self.flying(text, whole=self.passes)
        self.assertTrue(any("scripted player crashed" in p for p in problems), problems)
        self.assertTrue(any("refused although the player led" in p for p in problems), problems)

    def test_an_order_that_was_never_given_is_reported(self):
        self.assertTrue(any("never given" in p for p in self.flying(CLEAN, whole=self.passes)))

    def test_the_flying_player_must_not_be_refused(self):
        self.assertTrue(any("still led the wing" in p for p in self.check(CLEAN + self.REFUSED, whole=self.passes)))


class DataLinkPictureTests(unittest.TestCase):
    MEMBERS = "".join(f"t=1 data link: member plane={n} radar=true\n" for n in range(3))
    LOCKED = "t=660 data link: lock plane=0 target=2\n"

    def check(self, text, **kw):
        planes = kw.pop("planes", 3)
        return ai.datalink_picture_check(planes=planes, designated=2)(CLEAN + text)

    def test_a_full_picture_passes(self):
        text = self.MEMBERS + self.LOCKED + "t=900 data link: unlock plane=0 target=2\n"
        self.assertEqual(self.check(text), [])

    def test_every_plane_is_announced_once(self):
        problems = self.check(self.MEMBERS.replace("plane=2", "plane=1") + self.LOCKED)
        self.assertTrue(any("twice" in p for p in problems), problems)
        self.assertTrue(any("announced" in p for p in problems), problems)

    def test_every_plane_reports_a_radar(self):
        problems = self.check(self.MEMBERS.replace("plane=0 radar=true", "plane=0 radar=false") + self.LOCKED)
        self.assertTrue(any("no radar" in p for p in problems), problems)

    def test_the_designation_must_become_a_lock(self):
        problems = self.check(self.MEMBERS)
        self.assertTrue(any("never locked" in p for p in problems), problems)

    def test_a_lock_must_pair_with_its_unlock(self):
        problems = self.check(self.MEMBERS + self.LOCKED + "t=9 data link: unlock plane=1 target=2\n")
        self.assertTrue(any("did not hold" in p for p in problems), problems)
        problems = self.check(self.MEMBERS + self.LOCKED + self.LOCKED)
        self.assertTrue(any("over a lock" in p for p in problems), problems)


F117_CLEAN = """AI probe: aircraft=F-117 actors=3 ticks=7200 enemy_skill=None mission=free
t=0 (0.0s) Enemy 1-1 F117: alive=true agl=5000 kt=379 x=1 z=2 hdg=197 terrain_agl=5000
actor=1 Friendly 1-2 F117 activity=In formation alive=true rounds=2 x=1.0 y=2.0 z=3.0 hdg=4.0
actor=2 Enemy 1-1 F117 activity=In formation alive=true rounds=2 x=1.0 y=2.0 z=3.0 hdg=4.0
actor=3 Enemy 1-2 F117 activity=In formation alive=true rounds=2 x=1.0 y=2.0 z=3.0 hdg=4.0
AI probe attack: clicks=0 steps=0 presses=0 missiles=0 gun_bursts=0 gun_rounds=0 player_hits=0 player_kills=0 hits=0 destroyed=0 lost_friendly=0/1 lost_enemy=0/2 player_alive=true player_damaged=0 ejections=0 perceived=0
AI probe totals: wings=3 ticks=7200 shots=0 dropped=0 warnings=0 live_projectiles=0 player_hp=262 target_hp=[131] checksum=0
AI probe invariants: actors=3 samples=7200 anomalies=0 peak_heading_rate=1.0 peak_bank_rate=1.0 peak_kt=450 peak_alt_ft=5000 kinds=[]
"""


class F117UnarmedTests(unittest.TestCase):
    """The F-117A engages nobody (F117-9): both GBU-27 stay in the bays."""

    def test_a_fight_where_nobody_fired_passes(self):
        self.assertEqual(ai.f117_unarmed_problems(F117_CLEAN, shots=0), [])
        # Against shooters the shot count is theirs; the F-117s still hold both bombs.
        self.assertEqual(ai.f117_unarmed_problems(F117_CLEAN.replace("shots=0", "shots=4")), [])

    def test_a_spent_store_fails(self):
        text = F117_CLEAN.replace("actor=1 Friendly 1-2 F117 activity=In formation alive=true rounds=2", "actor=1 Friendly 1-2 F117 activity=In formation alive=true rounds=1")
        self.assertTrue(any("it fired" in p for p in ai.f117_unarmed_problems(text)))

    def test_a_shot_in_an_all_f117_fight_fails(self):
        self.assertTrue(any("1 shots" in p for p in ai.f117_unarmed_problems(F117_CLEAN.replace("shots=0", "shots=1"), shots=0)))

    def test_no_f117_in_the_list_fails(self):
        self.assertTrue(any("no F-117" in p for p in ai.f117_unarmed_problems(CLEAN)))

    def test_the_scenarios_exist(self):
        names = {s.name for s in ai.scenarios()}
        for name in ("ai-f117-quick-mission-2v2", "ai-f117-vs-f16c-2v2", "ai-merged-airfield-f117-wing2"):
            self.assertIn(name, names)


F111_STORES = ai.F111_STANDARD_STORES
F111_FIGHT = "\n".join(
    [f"AI stores: actor={n} tanks=0 external_fuel=0 payload=24105 stations=[{F111_STORES}]" for n in (1, 2, 3)]
    + ["AI probe totals: wings=3 ticks=7200 shots=0 dropped=0 warnings=0 live_projectiles=0 player_hp=250 target_hp=[125]"]
)


class F111UnarmedTests(unittest.TestCase):
    """The F-111F engages nobody (F111-9): its standard load has no air-to-air store and no gun."""

    def test_a_fight_where_nobody_fired_passes(self):
        self.assertEqual([p for p in ai.f111_unarmed_problems(F111_FIGHT, wings=3, shots=0) if "stores" in p or "shots" in p], [])
        # Against shooters the shot count is theirs; the F-111Fs still hold their whole load.
        text = F111_FIGHT.replace("shots=0", "shots=3")
        self.assertEqual([p for p in ai.f111_unarmed_problems(text, wings=3) if "stores" in p or "shots" in p], [])

    def test_a_spent_store_fails(self):
        text = F111_FIGHT.replace("AGM-65 x4", "AGM-65 x3", 1)
        self.assertTrue(any("stores changed" in p for p in ai.f111_unarmed_problems(text, wings=3)))

    def test_a_shot_in_an_all_f111_fight_fails(self):
        text = F111_FIGHT.replace("shots=0", "shots=1")
        self.assertTrue(any("1 shots" in p for p in ai.f111_unarmed_problems(text, wings=3, shots=0)))

    def test_a_missing_wing_fails(self):
        self.assertTrue(any("stores lines" in p for p in ai.f111_unarmed_problems("AI probe totals: shots=0 dropped=0\n", wings=3)))

    def test_the_scenarios_exist(self):
        names = {s.name for s in ai.scenarios()}
        for name in ("ai-f111-quick-mission-2v2", "ai-f111-vs-su27-2v2"):
            self.assertIn(name, names)


HEAVY_LANDED = """\
t=70289 (585.7s) Friendly 1-2 B2: phase=Rollout activity="Landing" alive=true agl=11 kt=160 x=268127 z=1423486 hdg=2 terrain_agl=11
AI probe phases: Friendly 1-2: Waiting@0.0s Taxi@60.0s LineUp@73.3s TakeoffRoll@83.7s ClimbOut@139.9s Airborne@205.2s Marshal@250.0s Approach@250.0s Final@555.9s Rollout@585.7s TaxiClear@600.9s Parked@900.0s
AI probe pavement: ground_samples=66500 off_pavement=0
"""


class HeavyBomberTests(unittest.TestCase):
    """BMB-AI: the touchdown speed and the heavy scenarios' own checks."""

    def test_the_touchdown_speed_is_read_from_the_rollout_line(self):
        self.assertEqual(ai.touchdown_problems(HEAVY_LANDED, 175), [])
        self.assertTrue(any("160 kt" in p for p in ai.touchdown_problems(HEAVY_LANDED, 150)))
        self.assertTrue(any("never touched down" in p for p in ai.touchdown_problems("", 175)))

    def test_a_takeoff_that_never_finished_its_climb_out_fails(self):
        text = HEAVY_LANDED.replace("Airborne@205.2s ", "")
        self.assertTrue(any("Airborne" in p for p in ai.heavy_takeoff(text)))

    def test_the_heavy_scenarios_exist(self):
        names = {s.name for s in ai.scenarios()}
        for name in (
            "ai-merged-airfield-b2-wing2", "ai-merged-airfield-b52-wing2",
            "ai-heavy-takeoff-b2-gre-a1", "ai-heavy-takeoff-b52-gre-a1", "ai-heavy-takeoff-f117-gre-a2",
            "ai-heavy-takeoff-tu26-gre-a1", "ai-merged-airfield-tu26-wing2",
            "ai-heavy-land-b2-ukr-a2", "ai-heavy-land-b52-ukr-a2", "ai-heavy-land-f117-ukr-a2",
            "ai-merged-airfield-b1b-wing2", "ai-heavy-takeoff-b1b-gre-a1", "ai-heavy-land-b1b-ukr-a2",
            "ai-heavy-takeoff-tu160-gre-a1", "ai-heavy-land-tu160-ukr-a2", "ai-merged-airfield-tu160-wing2",
            "ai-heavy-takeoff-f111-gre-a1", "ai-heavy-land-f111-ukr-a2", "ai-merged-airfield-f111-wing2",
            "ai-heavy-land-tu26-ukr-a2",
            # SU34-8 (2026-11-16): the Su-34 takes off and lands under the ordinary laws and passes cleanly.
            "ai-heavy-takeoff-su34-gre-a1", "ai-heavy-land-su34-ukr-a2",
            # SU34-9: and parks on the pavement after a full cycle.
            "ai-merged-airfield-su34-wing2",
        ):
            self.assertIn(name, names)

    def test_the_b52_mission_scenarios_exist_and_the_gun_fight_check_reads_harpoons_and_shots(self):
        names = {s.name for s in ai.scenarios()}
        self.assertIn("ai-b52-quick-mission-2v2", names)
        self.assertIn("ai-b52-vs-su27-2v2", names)
        stores = "\n".join(
            f"AI stores: actor={n} tanks=0 external_fuel=0 payload=16588 stations=[M61 x1200, AGM-84E x{h}, MK-82 x0]"
            for n, h in ((1, 12), (2, 12), (3, 12))
        )
        text = stores + "\nAI probe totals: wings=3 ticks=7200 shots=251 dropped=0 warnings=0\n"
        problems = ai.b52_gun_fight_problems(text)
        self.assertFalse([p for p in problems if "Harpoon" in p or "shot" in p or "stores" in p], problems)
        self.assertTrue(any("Harpoons" in p for p in ai.b52_gun_fight_problems(text.replace("AGM-84E x12", "AGM-84E x11", 1))))
        self.assertTrue(any("never fired" in p for p in ai.b52_gun_fight_problems(text.replace("shots=251", "shots=0"))))

    def test_the_b1b_mission_scenarios_exist_and_the_check_reads_guns_stores_and_shots(self):
        names = {s.name for s in ai.scenarios()}
        self.assertIn("ai-b1b-quick-mission-2v2", names)
        self.assertIn("ai-b1b-vs-su27-2v2", names)
        actors = "\n".join(
            f"actor={n} Friendly 1-{n} B1b activity=In formation alive=true rounds={r} x=1.0 y=2.0 z=3.0 hdg=4.0"
            for n, r in ((1, 12), (2, 12), (3, 12))
        )
        stores = "\n".join(
            f"AI stores: actor={n} tanks=0 external_fuel=0 payload=42000 stations=[MK-82AIR7 x4, MK-82AIR7 x4, MK-82AIR7 x4]"
            for n in (1, 2, 3)
        )
        text = actors + "\n" + stores + "\nAI probe attack: player missiles=0 gun_bursts=0 gun_rounds=0 \nAI probe totals: wings=3 ticks=7200 shots=0 dropped=0 warnings=0\n"
        check = ai.b1b_no_air_to_air_checker()
        problems = check(text)
        self.assertFalse([p for p in problems if "B-1B" in p], problems)
        self.assertTrue(any("store rounds" in p for p in check(text.replace("rounds=12", "rounds=1254", 1))))
        self.assertTrue(any("carries" in p for p in check(text.replace("MK-82AIR7 x4, MK-82AIR7", "AGM-84E x4, MK-82AIR7", 1))))
        self.assertTrue(any("no B-1B actor" in p for p in check(stores)))
        self.assertTrue(any("a shot was fired" in p for p in check(text.replace("shots=0", "shots=4"))))
        self.assertFalse(any("a shot was fired" in p for p in ai.b1b_no_air_to_air_checker(False)(text.replace("shots=0", "shots=4"))))
        self.assertFalse(any("store rounds" in p for p in ai.b1b_no_air_to_air_checker(False)(text.replace("rounds=12", "rounds=0", 1))))

    def test_the_tu160_mission_scenarios_exist_and_the_fight_check_reads_guns_stores_and_shots(self):
        names = {s.name for s in ai.scenarios()}
        self.assertIn("ai-tu160-quick-mission-2v2", names)
        self.assertIn("ai-tu160-vs-su27-2v2", names)
        actors = "\n".join(
            f"actor={n} Friendly 1-{n} Tu160 activity=Flying alive=true rounds=12 x=1 y=2 z=3" for n in (1, 2)
        )
        stores = "\n".join(
            f"AI stores: actor={n} tanks=0 external_fuel=0 payload=16588 stations=[AS-16 x12, MK-82 x0]" for n in (1, 2)
        )
        text = actors + "\n" + stores + "\nAI probe attack: wings=2 missiles=0 gun_bursts=0 gun_rounds=0 \n"
        check = ai.tu160_no_air_to_air_checker()
        problems = check(text)
        self.assertFalse([p for p in problems if "Tu-160" in p], problems)
        self.assertTrue(any("a gun?" in p for p in check(text.replace("rounds=12", "rounds=1254", 1))))
        self.assertTrue(any("carries" in p for p in check(text.replace("AS-16 x12", "AIM-9M x2", 1))))
        self.assertTrue(any("fired" in p for p in check(text.replace("missiles=0", "missiles=1"))))


    def test_the_tu26_mission_scenarios_exist_and_the_gun_fight_check_reads_the_missiles_the_shots_and_the_hits(self):
        names = {s.name for s in ai.scenarios()}
        self.assertIn("ai-tu26-quick-mission-2v2", names)
        self.assertIn("ai-tu26-vs-su27-2v2", names)
        stores = "\n".join(
            f"AI stores: actor={n} tanks=0 external_fuel=0 payload=15873 stations=[23mmx1 x1900, AS-16 x{h}, AS-16 x2, AS-16 x2, AS-16 x0]"
            for n, h in ((1, 2), (2, 2), (3, 2))
        )
        actors = "\n".join(f"actor={n} Friendly 1-{n} Tu26 activity=Landed alive=true rounds={1950 - n} x=1.0 y=2.0 z=3.0 hdg=1.0" for n in (1, 2, 3))
        text = (stores + "\n" + actors + "\nAI probe attack: clicks=2 steps=0 hits=3 destroyed=0 lost_friendly=0/1\n"
                "AI probe totals: wings=3 ticks=7200 shots=189 dropped=0 warnings=0\n")
        problems = ai.tu26_gun_fight_problems(text)
        self.assertFalse([p for p in problems if "AS-16" in p or "shot" in p or "hit" in p or "round" in p or "stores" in p], problems)
        self.assertTrue(any("AS-16" in p for p in ai.tu26_gun_fight_problems(text.replace("AS-16 x2", "AS-16 x1", 1))))
        self.assertTrue(any("never fired" in p for p in ai.tu26_gun_fight_problems(text.replace("shots=189", "shots=0"))))
        # Since B21 (2026-12-19) no bomber chases another, so a fight with no hit passes.
        self.assertFalse([p for p in ai.tu26_gun_fight_problems(text.replace("hits=3", "hits=0")) if "hit" in p])
        self.assertTrue(any("spent" in p for p in ai.tu26_gun_fight_problems(text.replace("rounds=1949", "rounds=2006").replace("rounds=1948", "rounds=2006").replace("rounds=1947", "rounds=2006"))))

    def test_the_tu95_mission_scenarios_exist_and_the_gun_fight_check_reads_as16_and_shots(self):
        names = {s.name for s in ai.scenarios()}
        for name in ("ai-tu95-quick-mission-2v2", "ai-tu95-vs-su27-2v2", "ai-merged-airfield-tu95-wing2",
                     "ai-heavy-takeoff-tu95-gre-a1", "ai-heavy-land-tu95-ukr-a2"):
            self.assertIn(name, names)
        stores = "\n".join(
            f"AI stores: actor={n} tanks=0 external_fuel=0 payload=42329 stations=[23mmx1 x1900, AS-16 x6, AS-16 x10]"
            for n in (1, 2, 3)
        )
        text = stores + "\nAI probe totals: wings=3 ticks=7200 shots=263 dropped=0 warnings=0\n"
        problems = ai.tu95_gun_fight_problems(text)
        self.assertFalse([p for p in problems if "AS-16" in p or "shot" in p or "stores" in p], problems)
        self.assertTrue(any("lost AS-16" in p for p in ai.tu95_gun_fight_problems(text.replace("AS-16 x10", "AS-16 x9", 1))))
        self.assertTrue(any("never fired" in p for p in ai.tu95_gun_fight_problems(text.replace("shots=263", "shots=0"))))

    def test_the_su34_mission_scenarios_exist_and_the_fight_check_reads_aa11s_and_shots(self):
        names = {s.name for s in ai.scenarios()}
        self.assertIn("ai-su34-quick-mission-2v2", names)
        self.assertIn("ai-su34-vs-su27-2v2", names)
        stores = "\n".join(
            f"AI stores: actor={n} tanks=0 external_fuel=0 payload=463 stations=[GSh-301 x180, AS-14 x4, AT-12 x4, AA-11 x{a}]"
            for n, a in ((1, 2), (2, 2), (3, 0))
        )
        text = stores + "\nAI probe totals: wings=3 ticks=7200 shots=182 dropped=0 warnings=0\n"
        problems = ai.su34_air_fight_problems(text)
        self.assertFalse([p for p in problems if "AA-11" in p or "shot" in p or "stores" in p or "holds" in p], problems)
        self.assertTrue(any("AA-11" in p for p in ai.su34_air_fight_problems(text.replace("AA-11 x0", "AA-11 x2"))))
        self.assertTrue(any("no shot" in p for p in ai.su34_air_fight_problems(text.replace("shots=182", "shots=0"))))
        self.assertTrue(any("holds 5 AS-14" in p for p in ai.su34_air_fight_problems(text.replace("AS-14 x4", "AS-14 x5", 1))))


class TailGunnerTests(unittest.TestCase):
    """2026-12-19, the bomber gunners: the bomber-vs-Su-27 fights check that the tail guns fired, inside the arcs."""

    def test_the_tail_guns_must_fire_inside_their_arcs(self):
        fired = CLEAN.replace(
            "AI probe invariants:", "AI probe slewed guns: rounds=43 with_target=43 out_of_arc=0\nAI probe invariants:"
        )
        self.assertEqual(ai.tail_guns_fired_problems(fired), [])
        self.assertTrue(any("never fired" in p for p in ai.tail_guns_fired_problems(CLEAN)))
        out = fired.replace("out_of_arc=0", "out_of_arc=2")
        self.assertTrue(any("outside the arcs" in p for p in ai.tail_guns_fired_problems(out)))

    def test_the_bomber_vs_su27_fights_check_their_tail_guns(self):
        checks = {s.name: s.check for s in ai.scenarios()}
        for name in ("ai-b52-vs-su27-2v2", "ai-tu26-vs-su27-2v2", "ai-tu95-vs-su27-2v2"):
            self.assertIs(checks[name], ai.tail_guns_fired_problems, name)


def matrix_case(name: str, *extra: str) -> str:
    """One `--probe-matrix` case: its header, then a clean probe's own lines and `extra` before the closing line."""
    body = CLEAN.replace("AI probe invariants:", "".join(f"{line}\n" for line in extra) + "AI probe invariants:")
    return f"AI probe matrix: {name}\n{body}"


class ProbeMatrixTests(unittest.TestCase):
    """The fighter matrix and the bomber and support sets (2026-12-19)."""

    def test_the_matrices_are_split_by_probe_group(self):
        by_name = {s.name: s for s in ai.scenarios()}
        self.assertEqual(ai.FIGHTER_MATRIX_CASES, 3744)
        self.assertNotIn("--probe-matrix-opponents", by_name["ai-probe-matrix"].args)
        for group in ("bombers", "support"):
            args = by_name[f"ai-probe-{group}"].args
            self.assertEqual(args[args.index("--probe-matrix-opponents") + 1], group)
            self.assertEqual(args[args.index("--probe-matrix-skills") + 1], "novice,ace")
        self.assertEqual(ai.BOMBER_MATRIX_CASES, 252)

    def test_the_fighter_matrix_wants_every_case_and_no_anomaly(self):
        text = matrix_case("F22-SU27-skill0-Head-legacy") * ai.FIGHTER_MATRIX_CASES
        self.assertEqual(ai.matrix_problems(text), [])
        self.assertTrue(ai.matrix_problems(matrix_case("F22-SU27-skill0-Head-legacy")))
        flap = matrix_case("F22-SU27-skill0-Head-legacy", "AI probe anomaly: t=9 (0.1s) activity flapping: Enemy 1-1 x")
        self.assertTrue(any("flapping" in p for p in ai.matrix_problems(text + flap)))

    # The entry the bomber set carried until B21 (2026-12-19) ended the tail-gun flap; kept here to test the
    # known-anomaly mechanism itself.
    KNOWN = (
        ai.KnownMatrixAnomaly(
            cases=rf"^[A-Z0-9]+-({'|'.join(ai.TAIL_GUNNERS)})-skill\d-Rear-",
            anomaly=r"^activity flapping: Enemy 1-[12] \d+ changes in 3 s, now (Attacking|Acquiring)$",
            why="tail-gun bombers flap Attacking/Acquiring against a fighter astern",
        ),
    )

    def bombers(self, *cases: str) -> list[str]:
        return ai.group_matrix_problems("".join(cases), cases=len(cases), known=self.KNOWN)

    def test_no_group_carries_a_known_anomaly_since_b21(self):
        self.assertEqual(ai.KNOWN_MATRIX_ANOMALIES, {})

    def test_the_tail_gun_flap_is_known_in_rear_cases_only(self):
        flap = "AI probe anomaly: t=138 (1.1s) activity flapping: Enemy 1-1 30 changes in 3 s, now Attacking"
        guns = "AI probe slewed guns: rounds=43 with_target=43 out_of_arc=0"
        self.assertEqual(self.bombers(matrix_case("F22-B52-skill3-Rear-researched", flap, guns)), [])
        # The same flap in a head-on case, or by a bomber with no tail gun, is not known.
        problems = self.bombers(matrix_case("F22-B52-skill3-Rear-researched", flap, guns),
                                matrix_case("F22-B52-skill3-Head-researched", flap))
        self.assertEqual(len(problems), 1, problems)
        self.assertIn("Head", problems[0])
        self.assertTrue(self.bombers(matrix_case("F22-B52-skill3-Rear-researched", flap, guns),
                                     matrix_case("FAXX-B1-skill0-Rear-legacy", flap)))
        # Once no case shows it, the entry must go.
        problems = self.bombers(matrix_case("F22-B52-skill3-Rear-researched", guns))
        self.assertTrue(any("no longer seen" in p for p in problems), problems)

    def test_after_three_seconds_the_lanes_allowances_apply_but_never_to_the_arcs(self):
        flap = "AI probe anomaly: t=138 (1.1s) activity flapping: Enemy 1-1 30 changes in 3 s, now Attacking"
        guns = "AI probe slewed guns: rounds=43 with_target=43 out_of_arc=0"
        rear = matrix_case("F22-TU95-skill0-Rear-legacy", flap, guns)
        late = "AI probe anomaly: t=600 (5.0s) activity flapping: Enemy 1-1 30 changes in 3 s, now Pursuing"
        early = "AI probe anomaly: t=300 (2.5s) activity flapping: Friendly 2-1 30 changes in 3 s, now Pursuing"
        arc = "AI probe anomaly: t=900 (7.5s) tail gun fired out of arc: Enemy 1-1 station=0"
        self.assertEqual(self.bombers(rear, matrix_case("F22-TU95-skill0-Side-legacy", late)), [])
        self.assertTrue(self.bombers(rear, matrix_case("F22-TU95-skill0-Side-legacy", early)))
        self.assertTrue(any("out of arc" in p for p in self.bombers(rear, matrix_case("F22-TU95-skill0-Side-legacy", arc))))

    def test_a_bomber_lost_early_an_unfinished_case_and_a_silent_tail_gun_fail(self):
        flap = "AI probe anomaly: t=138 (1.1s) activity flapping: Enemy 1-1 30 changes in 3 s, now Attacking"
        guns = "AI probe slewed guns: rounds=43 with_target=43 out_of_arc=0"
        rear = matrix_case("F22-B52-skill3-Rear-researched", flap, guns)
        lost = matrix_case("F22-B2-skill0-Side-legacy").replace("t=1289 (10.7s) destroyed: Enemy 1-1",
                                                               "t=200 (1.7s) destroyed: Enemy 1-1")
        self.assertTrue(any("inside the first 3 s" in p for p in self.bombers(rear, lost)))
        unfinished = matrix_case("F22-B2-skill0-Side-legacy").split("AI probe invariants:")[0]
        self.assertTrue(any("did not finish" in p for p in self.bombers(rear, unfinished)))
        silent = matrix_case("F22-B52-skill3-Rear-researched", flap)
        self.assertTrue(any("B52 tail gun never fired" in p for p in self.bombers(silent)))
        self.assertTrue(any("of 2 cases" in p for p in ai.group_matrix_problems(rear, cases=2)))


if __name__ == "__main__":
    unittest.main()
