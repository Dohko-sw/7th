"""Tests du parseur de rd_report.py sur des lignes synthetiques.

    cd tools/rd && python -I -m unittest
"""
import unittest

import rd_report as rd

T = "2026-01-01T00:{m:02d}:{s:02d}.000000Z  INFO larp_gpu::host: "

INTERVALS = T + (
    "times between presents over {frames} frames: shortest 1.1 ms, median {p50}, 95th percentile {p95}, "
    "99th {p99}, longest {longest}; change from one to the next: median 0.2 ms, 95th percentile 1.0, largest 9.0"
)
FRAME_OLD = T + (
    "{fps} fps, 8.3 ms/frame ({prep} ms preparing: copies 0.0 ms 0.0 MB; 0.0 ms on the GPU; 0.0 ms copying back "
    "0.0 MB), {draws} draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 0 indirect executions; "
    "the card's busy share unknown (no card clock)"
)
FRAME_NEW = T + (
    "{fps} fps, 8.3 ms/frame ({prep} ms preparing: copies 0.0 ms 0.0 MB; 0.0 ms on the GPU; 0.0 ms copying back "
    "0.0 MB), {draws} draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 0 indirect executions; "
    "the card about {busy}% busy; focused={focused} cap={cap} fg={fg}x lists/frame={lists} barriers/frame={barriers}"
)
# Build 7th du 2026-12-27 : part d'inactivite de la carte et appels ECL par image.
FRAME_V1 = T + (
    "{fps} fps, 8.3 ms/frame ({prep} ms preparing: copies 0.0 ms 0.0 MB; 0.0 ms on the GPU; 0.0 ms copying back "
    "0.0 MB), {draws} draws/frame; dropped per frame: 0 without a host pipeline (0 being made), 0 indirect executions; "
    "the card about {busy}% busy (idle_behind_us={behind} idle_title={title} ms/frame); focused={focused} cap={cap} "
    "fg={fg}x lists/frame={lists} barriers/frame={barriers} ecl/frame={ecl}"
)
CPU = (
    "2026-01-01T00:{m:02d}:{s:02d}.000000Z  INFO cpu_telemetry: cpu_minute_summary elapsed_ms=60000 "
    'process_cores={cores} user_ms=1 kernel_ms=1 threads=10 named_ms=1 unnamed_ms=1 top="{top}"'
)
VRAM = (
    "2026-01-01T00:{m:02d}:{s:02d}.000000Z  INFO vram_telemetry: vram_minute_summary elapsed_ms=60000 uma=false "
    "local_usage_mib={usage} textures_used_mib=228.438/0.000 mips_kept_mib={mips} depth_uav_count=3 rr_captures=7 "
    "shadow_largest=4096 pager_refusals=0"
)
# La ligne du lot E2 : jauges (depth_uav_*) et compteurs cumules (mips_*, rr_*) avant pager_refusals.
VRAM_E2 = (
    "2026-01-01T00:{m:02d}:{s:02d}.000000Z  INFO vram_telemetry: vram_minute_summary elapsed_ms=60000 uma=false "
    "local_usage_mib={usage} mips_kept_mib=256.000 mips_shown_mib=10.000 stream_used_mib=na depth_uav=7 "
    "depth_uav_mib=96.000 depth_uav_twin_mib=48.500 depth_uav_max=4096 depth_uav_made=12 mips_hits={hits} "
    "mips_misses={misses} mips_rereads=0 mips_evictions=0 mips_limit_mib=512.000 rr_frames_raw={raw} "
    "rr_frames_not_raw=0 rr_glass_captured={glass} rr_glass_recorded=0 rr_glass_dropped_layout=0 "
    "rr_glass_dropped_other=0 rr_glass_unused=0 rr_water_captured=0 rr_water_recorded=0 rr_water_dropped=0 "
    "rr_water_unused=0 rr_layout_untracked=0 rr_layout_undefined=0 pager_refusals=0 lower_caps=na"
)
CARD = T + (
    "the card's time by what ran (LARP_CARD_TIMES), per frame over 300 frames: graphics queue 7.10 ms in 3 kinds, "
    "compute queue 0.50 ms in 1 kinds, 0.0 marks not taken (list full); the heaviest as ms a frame (stretches a frame, "
    "the longest stretch in ms): draws: ps aaaa 3.000 (2.0, 5.000); dispatches (compute queue) 0.500 (1.0, 0.600); "
    "between lists 0.100 (4.0, 0.200); the draws of all pipelines by their last stage's program (the pixel program "
    "where there is one), the heaviest thirty of 2 as ms a frame: ps aaaa 3.000; ps bbbb 0.100"
)


def log(*lines):
    return [l + "\n" for l in lines]


class ParserTests(unittest.TestCase):
    def test_old_frame_line_without_the_tail_still_parses(self):
        lines = log(
            INTERVALS.format(m=0, s=0, frames=100, p50=8.0, p95=10.0, p99=12.0, longest=20.0),
            FRAME_OLD.format(m=0, s=0, fps=120.0, prep=0.5, draws=3000),
        )
        windows, t0 = rd.parse(lines, window_s=60, start_min=0)
        self.assertEqual(len(windows), 1)
        row = rd.summarize(windows[0])
        self.assertEqual(row["fps"], 120.0)
        self.assertEqual(row["draws"], 3000)
        self.assertEqual(row["prep"], 0.5)
        self.assertIsNone(row["busy"])
        self.assertIsNone(row["focused"])
        self.assertIsNone(row["cap"])
        self.assertIsNone(row["lists"])
        self.assertEqual(row["p99"], 12.0)
        self.assertEqual(row["max"], 20.0)

    def test_new_fields_percentiles_are_frame_weighted_and_cap_is_the_mode(self):
        lines = log(
            INTERVALS.format(m=0, s=0, frames=100, p50=8.0, p95=10.0, p99=10.0, longest=20.0),
            FRAME_NEW.format(m=0, s=0, fps=120.0, prep=0.5, draws=3000, busy=80, focused=1, cap="none", fg=2,
                             lists=12.0, barriers=100.0),
            INTERVALS.format(m=0, s=5, frames=300, p50=8.0, p95=10.0, p99=30.0, longest=50.0),
            FRAME_NEW.format(m=0, s=5, fps=100.0, prep=0.7, draws=3200, busy=90, focused=1, cap="60", fg=2,
                             lists=14.0, barriers=120.0),
            FRAME_NEW.format(m=0, s=10, fps=100.0, prep=0.7, draws=3200, busy=90, focused=0, cap="none", fg=2,
                             lists=14.0, barriers=120.0),
        )
        windows, _ = rd.parse(lines, window_s=60, start_min=0)
        row = rd.summarize(windows[0])
        self.assertAlmostEqual(row["p99"], (10.0 * 100 + 30.0 * 300) / 400)
        self.assertEqual(row["max"], 50.0)
        self.assertAlmostEqual(row["fps"], (120.0 + 100.0 + 100.0) / 3)
        self.assertAlmostEqual(row["busy"], (80 + 90 + 90) / 3)
        self.assertAlmostEqual(row["focused"], 2 / 3)
        self.assertEqual(row["cap"], "none")
        self.assertEqual(row["fg"], 2.0)
        self.assertAlmostEqual(row["lists"], (12.0 + 14.0 + 14.0) / 3)
        self.assertAlmostEqual(row["barriers"], (100.0 + 120.0 + 120.0) / 3)

    def test_cpu_vram_and_card_lines_land_in_their_window(self):
        lines = log(
            FRAME_OLD.format(m=0, s=0, fps=100.0, prep=0.5, draws=1),
            CPU.format(m=1, s=0, cores=3.5, top="tid1=500 larp-pipelines-0=300 x=200 y=100"),
            VRAM.format(m=1, s=0, usage=1000.5, mips=0.0),
            VRAM.format(m=1, s=30, usage=1200.5, mips=256.0),
            CARD.format(m=1, s=5),
            CARD.format(m=1, s=10),
        )
        windows, _ = rd.parse(lines, window_s=60, start_min=0)
        self.assertEqual([w.index for w in windows], [0, 1])
        row = rd.summarize(windows[1])
        self.assertEqual(row["cores"], 3.5)
        self.assertEqual(row["threads"], "tid1=500,larp-pipelines-0=300,x=200")
        # Le dernier echantillon de la fenetre ; les champs par defaut seulement.
        self.assertEqual(row["vram"], {"local_usage_mib": 1200.5, "mips_kept_mib": 256.0, "depth_uav_count": 3.0,
                                       "rr_captures": 7.0, "shadow_largest": 4096.0})
        top = rd.card_top(windows, 2)
        self.assertEqual(top, [("draws: ps aaaa", 3.0), ("dispatches (compute queue)", 0.5)])

    def test_start_and_end_exclude_minutes_from_the_first_line(self):
        lines = log(
            FRAME_OLD.format(m=0, s=0, fps=10.0, prep=0.5, draws=1),
            FRAME_OLD.format(m=3, s=0, fps=20.0, prep=0.5, draws=1),
            FRAME_OLD.format(m=5, s=0, fps=30.0, prep=0.5, draws=1),
        )
        windows, _ = rd.parse(lines, window_s=60, start_min=3, end_min=5)
        self.assertEqual([w.index for w in windows], [3])
        self.assertEqual(rd.summarize(windows[0])["fps"], 20.0)

    def test_fields_selector_takes_names_and_prefixes(self):
        wanted = rd.field_selector("local_usage_mib, rr_*")
        self.assertTrue(wanted("local_usage_mib"))
        self.assertTrue(wanted("rr_captures"))
        self.assertFalse(wanted("rt_used_mib"))
        self.assertFalse(wanted("mips_kept_mib"))

    def test_default_fields_cover_the_e2_counters_and_sort_them_as_counters(self):
        wanted = rd.field_selector(rd.DEFAULT_FIELDS)
        for name in ("depth_uav", "depth_uav_mib", "depth_uav_twin_mib", "depth_uav_max", "depth_uav_made",
                     "mips_hits", "mips_misses", "mips_rereads", "mips_evictions", "mips_limit_mib", "mips_kept_mib",
                     "rr_frames_raw", "rr_frames_not_raw", "rr_glass_captured", "rr_layout_undefined"):
            self.assertTrue(wanted(name), name)
        for name in ("mips_shown_mib", "mips_going_mib", "textures_used_mib", "pager_refusals"):
            self.assertFalse(wanted(name), name)
        # Les jauges restent des colonnes ; les compteurs cumules vont dans leur section.
        for name in ("rr_frames_raw", "rr_glass_captured", "mips_hits", "mips_misses", "mips_rereads",
                     "mips_evictions", "mips_limit_mib"):
            self.assertTrue(rd.is_counter(name), name)
        for name in ("mips_kept_mib", "depth_uav", "depth_uav_made", "local_usage_mib", "shadow_largest"):
            self.assertFalse(rd.is_counter(name), name)

    def test_counters_leave_the_table_and_show_as_deltas_over_the_interval(self):
        lines = log(
            FRAME_OLD.format(m=0, s=0, fps=100.0, prep=0.5, draws=1),
            VRAM_E2.format(m=1, s=0, usage=1000.0, hits=100, misses=10, raw=600, glass=0),
            VRAM_E2.format(m=2, s=0, usage=1100.0, hits=160, misses=25, raw=1200, glass=0),
            VRAM_E2.format(m=3, s=0, usage=1200.0, hits=220, misses=40, raw=1800, glass=0),
        )
        windows, _ = rd.parse(lines, window_s=60, start_min=0)
        rows = [rd.summarize(w) for w in windows]
        # Les compteurs ne sont pas des colonnes de la table ; les jauges si.
        columns = rd.vram_columns(rows)
        self.assertEqual(columns, ["local_usage_mib", "mips_kept_mib", "depth_uav", "depth_uav_mib",
                                   "depth_uav_twin_mib", "depth_uav_max", "depth_uav_made"])
        self.assertIn("mips_hits", rd.vram_columns(rows, counters=True))
        text = rd.table(rows, 60)
        self.assertIn("depth_uav_twin", text)
        self.assertIn(" depth_uav  depth_uav_mib ", text)  # les deux colonnes restent distinctes
        self.assertNotIn("mips_hits", text)
        self.assertNotIn("rr_frames_raw", text)
        # Le dernier echantillon garde tous les champs voulus (CSV).
        self.assertEqual(rows[-1]["vram"]["mips_hits"], 220.0)
        # La section : fin - debut sur l'intervalle echantillonne, une ligne par compteur non nul.
        summary = rd.counter_summary(windows)
        self.assertEqual(summary["span_s"], 120.0)
        self.assertEqual(summary["fields"]["mips_hits"], (100.0, 220.0))
        self.assertEqual(summary["fields"]["mips_misses"], (10.0, 40.0))
        self.assertEqual(summary["fields"]["rr_frames_raw"], (600.0, 1800.0))
        self.assertEqual(summary["fields"]["rr_glass_captured"], (0.0, 0.0))
        self.assertNotIn("depth_uav", summary["fields"])
        section = rd.counters_text("A, compteurs cumules :", summary)
        self.assertIn("mips_hits", section)
        self.assertIn("+120", section)
        self.assertIn("60.00", section)  # 120 sur 2 minutes
        self.assertIn("mips_limit_mib", section)  # constant mais non nul
        self.assertIn("+0.0", section)
        self.assertNotIn("rr_glass_captured", section)
        self.assertNotIn("rr_water", section)
        self.assertIn("(fin - debut sur 120 s)", section)
        self.assertIn("(aucune ligne vram_minute_summary", rd.counters_text("B :", None))
        old_line = VRAM.format(m=1, s=0, usage=1.0, mips=0.0).replace(" rr_captures=7", "")
        old, _ = rd.parse(log(old_line), window_s=60, start_min=0)
        self.assertIn("build d'avant le lot E2", rd.counters_text("vieux :", rd.counter_summary(old)))
        # Un seul echantillon : pas de pente, mais les valeurs sont la.
        one, _ = rd.parse(lines[:2], window_s=60, start_min=0)
        single = rd.counter_summary(one)
        self.assertEqual(single["span_s"], 0.0)
        self.assertIn("mips_hits", rd.counters_text("un :", single))

    def test_counters_compare_a_and_b_deltas(self):
        a = log(
            VRAM_E2.format(m=0, s=0, usage=1000.0, hits=100, misses=10, raw=600, glass=0),
            VRAM_E2.format(m=1, s=0, usage=1000.0, hits=200, misses=20, raw=1200, glass=0),
        )
        b = log(
            VRAM_E2.format(m=0, s=0, usage=1000.0, hits=100, misses=10, raw=600, glass=5),
            VRAM_E2.format(m=1, s=0, usage=1000.0, hits=260, misses=15, raw=1200, glass=9),
        )
        wa, _ = rd.parse(a, window_s=60, start_min=0)
        wb, _ = rd.parse(b, window_s=60, start_min=0)
        text = rd.counters_compare_text(rd.counter_summary(wa), rd.counter_summary(wb))
        lines = {l.split()[0]: l.split()[1:] for l in text.splitlines()[2:]}
        self.assertEqual(lines["mips_hits"], ["+100", "+160", "+60"])
        self.assertEqual(lines["mips_misses"], ["+10", "+5", "-5"])
        self.assertEqual(lines["rr_frames_raw"], ["+600", "+600", "+0"])
        self.assertEqual(lines["rr_glass_captured"], ["+0", "+4", "+4"])
        self.assertNotIn("rr_water_captured", lines)
        self.assertNotIn("mips_limit_mib", lines)  # constant des deux cotes
        self.assertIn("(compteurs absents", rd.counters_compare_text(None, rd.counter_summary(wb)))

    def test_deltas_and_verdict(self):
        a = log(
            INTERVALS.format(m=0, s=0, frames=100, p50=8.0, p95=10.0, p99=20.0, longest=30.0),
            FRAME_NEW.format(m=0, s=0, fps=100.0, prep=0.5, draws=3000, busy=80, focused=1, cap="none", fg=1,
                             lists=10.0, barriers=100.0),
        )
        b = log(
            INTERVALS.format(m=0, s=0, frames=100, p50=8.0, p95=10.0, p99=16.0, longest=25.0),
            FRAME_NEW.format(m=0, s=0, fps=110.0, prep=0.4, draws=3000, busy=85, focused=1, cap="60", fg=1,
                             lists=9.0, barriers=90.0),
        )
        wa, _ = rd.parse(a, window_s=60, start_min=0)
        wb, _ = rd.parse(b, window_s=60, start_min=0)
        ra, rb = [rd.summarize(w) for w in wa], [rd.summarize(w) for w in wb]
        d = rd.deltas(ra, rb)
        self.assertEqual(len(d), 1)
        self.assertAlmostEqual(d[0]["p99"], -4.0)
        self.assertAlmostEqual(d[0]["fps"], 10.0)
        self.assertAlmostEqual(d[0]["lists"], -1.0)
        self.assertEqual(d[0]["cap"], "none>60")
        text = rd.verdict(rd.overall(wa), rd.overall(wb), 5.0)
        self.assertIn("MIEUX", text)
        self.assertIn("-20.0 %", text)
        self.assertIn("PIRE", rd.verdict(rd.overall(wb), rd.overall(wa), 5.0))
        self.assertIn("EGAL", rd.verdict(rd.overall(wa), rd.overall(wa), 5.0))
        # La table s'imprime sans erreur, avec et sans deltas.
        self.assertIn("p99", rd.table(ra, 60))
        self.assertIn("+10.0", rd.table(d, 60, delta=True))

    def test_ansi_colour_codes_are_stripped(self):
        line = "\x1b[2m" + FRAME_OLD.format(m=0, s=0, fps=50.0, prep=0.5, draws=1) + "\x1b[0m"
        windows, _ = rd.parse([line], window_s=60, start_min=0)
        self.assertEqual(rd.summarize(windows[0])["fps"], 50.0)


if __name__ == "__main__":
    unittest.main()


class FrameV1Tests(unittest.TestCase):
    def test_the_v1_frame_line_gives_the_idle_split_and_the_ecl_calls(self):
        lines = [
            FRAME_V1.format(m=0, s=0, fps=30.0, prep=4.0, draws=9000, busy=57, behind=2.5, title=13.5, focused=1,
                            cap="none", fg=2, lists=190.0, barriers=820.0, ecl=12.0),
            FRAME_V1.format(m=0, s=5, fps=32.0, prep=3.0, draws=8000, busy=61, behind=1.5, title=10.5, focused=1,
                            cap="none", fg=2, lists=180.0, barriers=800.0, ecl=10.0),
        ]
        samples = [{k: rd.number(p, line) for k, p in rd.FRAME.items()} for line in lines]
        self.assertEqual([s["ecl"] for s in samples], [12.0, 10.0])
        self.assertEqual([s["idle_behind"] for s in samples], [2.5, 1.5])
        self.assertEqual([s["idle_title"] for s in samples], [13.5, 10.5])
        # Une ligne d'avant le build (sans ces champs) ne casse rien : None.
        old = FRAME_NEW.format(m=0, s=10, fps=30.0, prep=4.0, draws=9000, busy=57, focused=1, cap="none", fg=2,
                               lists=190.0, barriers=820.0)
        sample = {k: rd.number(p, old) for k, p in rd.FRAME.items()}
        self.assertIsNone(sample["ecl"])
        self.assertEqual(sample["busy"], 57.0)
