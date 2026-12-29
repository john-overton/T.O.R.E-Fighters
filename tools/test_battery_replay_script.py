"""Tests for the hand-flown script checks (tools/battery_scenarios/_replay_script.py)."""
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from battery_scenarios import _replay_script  # noqa: E402


def write_log(work: Path, commands: list[str]) -> None:
    """A recording log with the given player commands, one missile launch and both decoys."""
    events = [{"type": "event", "tick": 100 + i, "t": 1.0, "kind": "player.command", "subject": 0, "object": 1,
               "fields": {"command": c}} for i, c in enumerate(commands)]
    events.append({"type": "event", "tick": 300, "t": 2.5, "kind": "weapon.launch", "subject": 0, "object": 1,
                   "fields": {"class": "missile"}})
    events += [{"type": "event", "tick": 600 + i, "t": 5.0, "kind": "combat.countermeasure", "subject": 0,
                "fields": {"decoy": decoy}} for i, decoy in enumerate(("chaff", "flare"))]
    (work / "log").mkdir()
    (work / "log" / "log.jsonl").write_text("".join(json.dumps(e) + "\n" for e in events))


class MissileCheck(unittest.TestCase):
    def check(self, commands: list[str]) -> list[str]:
        with tempfile.TemporaryDirectory() as folder:
            write_log(Path(folder), commands)
            return _replay_script.missile_check(Path(folder), "")

    def test_key_t_designating_a_contact_by_id_counts(self):
        # The recording's spelling since 2026-10-23: the contact key t picked.
        self.assertEqual(self.check(["designate-id:1", "selection-next"]), [])

    def test_the_older_bare_designate_still_counts(self):
        self.assertEqual(self.check(["designate", "selection-next"]), [])

    def test_no_designation_is_reported(self):
        self.assertEqual(self.check(["selection-next"]), ["key t did not designate a target"])

    def test_a_malformed_designation_is_not_counted(self):
        self.assertIn("key t did not designate a target", self.check(["designate-id:x", "selection-next"]))


if __name__ == "__main__":
    unittest.main()
