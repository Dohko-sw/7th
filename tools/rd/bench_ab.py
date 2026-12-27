"""Compare des dossiers du benchmark natif 7th (C:\\Game\\7th\\benchmarks\\<id>).

    python -I tools\\rd\\bench_ab.py <dossier A> [<dossier B> ...] [--scenes]

Le premier dossier est la reference ; chaque suivant est compare a lui :
fps, 1 % low, p99, temps CPU et GPU par image reelle (frames.csv), accrocs,
puis les variables LARP_* qui different (run.json "env"), le build et le
parcours. Les deltas sont en pour cent du temps d'image (negatif = plus
rapide). Python 3 et bibliotheque standard seulement.
"""
import argparse
import csv
import json
import os
import statistics
import sys


def percentile(values, q):
    v = sorted(values)
    if not v:
        return float("nan")
    return v[min(len(v) - 1, int(len(v) * q))]


def read_run(folder):
    with open(os.path.join(folder, "run.json"), encoding="utf-8") as f:
        run = json.load(f)
    frames = []
    with open(os.path.join(folder, "frames.csv"), encoding="utf-8", newline="") as f:
        for row in csv.DictReader(f):
            if row.get("generated", "0") not in ("0", "", "false"):
                continue
            frames.append(row)
    return run, frames


def summarize(rows):
    """Resume d'une liste de lignes de frames.csv (images reelles)."""
    ms = [float(r["real_frame_ms"]) for r in rows]
    cpu = [float(r["cpu_ms"]) for r in rows]
    gpu = [float(r["gpu_ms"]) for r in rows]
    n = len(ms)
    worst = sorted(ms, reverse=True)
    low1 = worst[: max(1, n // 100)]
    return {
        "frames": n,
        "fps": 1000.0 / statistics.mean(ms) if n else float("nan"),
        "low_1": 1000.0 / statistics.mean(low1) if n else float("nan"),
        "p99_ms": percentile(ms, 0.99),
        "cpu_p50": percentile(cpu, 0.5),
        "cpu_p95": percentile(cpu, 0.95),
        "gpu_p50": percentile(gpu, 0.5),
        "gpu_p95": percentile(gpu, 0.95),
        "cpu_bound": sum(1 for c, g in zip(cpu, gpu) if c > g) / n if n else float("nan"),
        "hitches": sum(1 for m in ms if m > 50.0),
        "misses": sum(int(float(r.get("shader_misses", 0))) for r in rows),
    }


def by_scene(rows):
    scenes = {}
    for r in rows:
        scenes.setdefault(r["scene"], []).append(r)
    return scenes


def env_diff(a, b):
    """Cles LARP_* dont la valeur differe entre deux runs (absente = '-')."""
    ea, eb = a.get("env") or {}, b.get("env") or {}
    keys = sorted(set(ea) | set(eb))
    return [(k, ea.get(k, "-"), eb.get(k, "-")) for k in keys if ea.get(k) != eb.get(k)]


def delta_pct(ref, new):
    """Ecart de temps d'image en pour cent, a partir de deux fps."""
    if not ref or not new or ref != ref or new != new:
        return float("nan")
    return (1000.0 / new - 1000.0 / ref) / (1000.0 / ref) * 100.0


def line(label, s, ref=None):
    out = "%-34s %5d %6.1f %6.1f %6.1f  %5.1f/%-5.1f %5.1f/%-5.1f %4.0f%% %3d %3d" % (
        label[:34], s["frames"], s["fps"], s["low_1"], s["p99_ms"], s["cpu_p50"], s["cpu_p95"],
        s["gpu_p50"], s["gpu_p95"], s["cpu_bound"] * 100, s["hitches"], s["misses"],
    )
    if ref is not None:
        out += "  %+6.1f%% image, CPU %+5.1f ms, GPU %+5.1f ms" % (
            delta_pct(ref["fps"], s["fps"]), s["cpu_p50"] - ref["cpu_p50"], s["gpu_p50"] - ref["gpu_p50"])
    return out


HEADER = "%-34s %5s %6s %6s %6s  %-11s %-11s %5s %3s %3s" % (
    "scene", "n", "fps", "1%low", "p99", "cpu p50/p95", "gpu p50/p95", "cpu>", "hit", "mis")


def report(folders, scenes=False, out=print):
    runs = [read_run(f) for f in folders]
    ref_run, ref_rows = runs[0]
    ref_all = summarize(ref_rows)
    out("reference %s : %s" % (os.path.basename(folders[0].rstrip("\\/")), ref_run.get("engine", {}).get("build_stamp", "?")))
    out("  parcours %s (%s)" % (ref_run.get("route"), ref_run.get("route_hash")))
    for note in ref_run.get("notes") or []:
        out("  note : %s" % note)
    out(HEADER)
    out(line("A ensemble", ref_all))
    ref_scenes = by_scene(ref_rows)
    if scenes:
        for name, rows in ref_scenes.items():
            out(line("  " + name, summarize(rows)))
    for folder, (run, rows) in zip(folders[1:], runs[1:]):
        out("")
        out("contre %s : %s" % (os.path.basename(folder.rstrip("\\/")), run.get("engine", {}).get("build_stamp", "?")))
        same_route = run.get("route_hash") == ref_run.get("route_hash")
        b_scenes = by_scene(rows)
        shared = [n for n in ref_scenes if n in b_scenes]
        if not same_route:
            out("  ATTENTION : parcours different (%s) ; l'ensemble est compare sur les %d scenes communes seulement"
                % (run.get("route_hash"), len(shared)))
            if not shared:
                out("  aucune scene commune : comparaison sans valeur")
                continue
        for note in run.get("notes") or []:
            out("  note : %s" % note)
        diff = env_diff(ref_run, run)
        if diff:
            for k, va, vb in diff:
                out("  %s : %s -> %s" % (k, va, vb))
        else:
            out("  aucune variable LARP_* ne differe")
        if same_route:
            out(line("B ensemble", summarize(rows), ref_all))
        else:
            a_shared = summarize([r for n in shared for r in ref_scenes[n]])
            b_shared = summarize([r for n in shared for r in b_scenes[n]])
            out(line("A scenes communes", a_shared))
            out(line("B scenes communes", b_shared, a_shared))
        if scenes:
            for name, srows in b_scenes.items():
                ref_s = summarize(ref_scenes[name]) if name in ref_scenes else None
                out(line("  " + name, summarize(srows), ref_s))


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("folders", nargs="+", help="dossiers benchmarks\\<id> ; le premier est la reference")
    ap.add_argument("--scenes", action="store_true", help="detail par scene")
    args = ap.parse_args(argv)
    report(args.folders, scenes=args.scenes)
    return 0


if __name__ == "__main__":
    sys.exit(main())
