"""Tests de bench_ab.py sur deux dossiers synthetiques.

    cd tools/rd && python -I -m unittest
"""
import csv
import json
import os
import tempfile
import unittest

import bench_ab as ab


def write_run(folder, frame_ms, cpu_ms, gpu_ms, env, route_hash="abc", scene="Port"):
    os.makedirs(folder)
    with open(os.path.join(folder, "run.json"), "w", encoding="utf-8") as f:
        json.dump({"engine": {"build_stamp": "test"}, "route": "r", "route_hash": route_hash,
                   "notes": [], "env": env}, f)
    with open(os.path.join(folder, "frames.csv"), "w", encoding="utf-8", newline="") as f:
        w = csv.writer(f)
        w.writerow(["scene", "frame", "at_s", "present_interval_ms", "real_frame_ms", "generated",
                    "cpu_ms", "gpu_ms", "draws", "shader_misses", "pso_blocked_ms", "x", "y", "z"])
        for i in range(100):
            ms = frame_ms if i < 99 else 60.0
            w.writerow([scene, i, i * 0.03, ms, ms, 0, cpu_ms, gpu_ms, 6000, 0, 0.0, 0, 0, 0])
        # une image generee est ignoree
        w.writerow([scene, 100, 3.0, 1.0, 1.0, 1, 0.1, 0.1, 0, 0, 0.0, 0, 0, 0])


class BenchAb(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.a = os.path.join(self.tmp.name, "a")
        self.b = os.path.join(self.tmp.name, "b")
        write_run(self.a, 30.0, 28.0, 19.0, {"LARP_X": "1", "LARP_DEFER_LISTS": "-"})
        write_run(self.b, 25.0, 22.0, 19.0, {"LARP_X": "1", "LARP_DEFER_LISTS": "auto"})

    def tearDown(self):
        self.tmp.cleanup()

    def test_summary_counts_real_frames_only_and_hitches(self):
        _, rows = ab.read_run(self.a)
        s = ab.summarize(rows)
        self.assertEqual(s["frames"], 100)
        self.assertEqual(s["hitches"], 1)
        self.assertAlmostEqual(s["cpu_p50"], 28.0)
        self.assertAlmostEqual(s["cpu_bound"], 1.0)
        self.assertAlmostEqual(s["low_1"], 1000.0 / 60.0)

    def test_env_diff_lists_only_changed_keys(self):
        ra, _ = ab.read_run(self.a)
        rb, _ = ab.read_run(self.b)
        self.assertEqual(ab.env_diff(ra, rb), [("LARP_DEFER_LISTS", "-", "auto")])

    def test_delta_is_in_frame_time_percent(self):
        self.assertAlmostEqual(ab.delta_pct(40.0, 50.0), -20.0)

    def test_report_flags_a_different_route(self):
        c = os.path.join(self.tmp.name, "c")
        write_run(c, 25.0, 22.0, 19.0, {}, route_hash="other")
        lines = []
        ab.report([self.a, c], out=lines.append)
        self.assertTrue(any("ATTENTION" in l for l in lines), lines)
        # Meme scene sous un autre parcours : comparee quand meme, sur les scenes communes.
        self.assertTrue(any(l.startswith("B scenes communes") for l in lines), lines)
        d = os.path.join(self.tmp.name, "d")
        write_run(d, 25.0, 22.0, 19.0, {}, route_hash="other", scene="Autoroute")
        lines = []
        ab.report([self.a, d], out=lines.append)
        self.assertTrue(any("aucune scene commune" in l for l in lines), lines)
        self.assertFalse(any(l.startswith("B ") for l in lines), lines)
        lines = []
        ab.report([self.a, self.b], scenes=True, out=lines.append)
        self.assertTrue(any("LARP_DEFER_LISTS : - -> auto" in l for l in lines), lines)
        self.assertTrue(any(l.startswith("  Port") for l in lines), lines)


if __name__ == "__main__":
    unittest.main()
