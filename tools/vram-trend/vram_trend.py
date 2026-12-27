import re, sys
# Parse vram_minute_summary lines and print per-category growth (first -> last, and slope MiB/min).
rows = []
for line in open(sys.argv[1], encoding="utf-8", errors="replace"):
    if "vram_minute_summary" not in line:
        continue
    d = {}
    for k, v in re.findall(r"(\w+)=([\d.]+)(?:/[\d.]+)?", line):
        try: d[k] = float(v)
        except: pass
    rows.append(d)
if len(rows) < 2:
    print(f"only {len(rows)} summary lines"); sys.exit(0)
first, last = rows[0], rows[-1]
minutes = (last["elapsed_ms"] - first["elapsed_ms"]) / 60000.0
print(f"{len(rows)} samples over {minutes:.1f} min")
out = []
for k in last:
    if k in first and k != "elapsed_ms":
        delta = last[k] - first[k]
        if abs(delta) >= 1:
            out.append((delta, k, first[k], last[k]))
out.sort(reverse=True)
print(f"{'key':40s} {'first':>12s} {'last':>12s} {'delta':>10s} {'per_min':>9s}")
for delta, k, a, b in out:
    print(f"{k:40s} {a:12.1f} {b:12.1f} {delta:10.1f} {delta/minutes:9.1f}")
