import re, sys
# Correlate "card memory, the system's count" (local MB) with the layer's own "hostmem=... card N MiB (free F; cat=v, ...)" breakdown.
path = sys.argv[1]
sys_rows = []   # (time, local_mb)
lay_rows = []   # (time, total, free, {cat: mib})
for line in open(path, encoding="utf-8", errors="replace"):
    t = re.search(r"T(\d\d:\d\d:\d\d)", line)
    if not t: continue
    t = t.group(1)
    m = re.search(r"card's own in use (\d+) MB of a budget", line)
    if m:
        sys_rows.append((t, int(m.group(1)))); continue
    m = re.search(r"hostmem=.*?card ([\d.]+) MiB \(free ([\d.]+); ([^)]*)\)", line)
    if m:
        cats = {}
        for c, v in re.findall(r"([^,=;]+?)=([\d.]+)", m.group(3)):
            cats[c.strip()] = float(v)
        lay_rows.append((t, float(m.group(1)), float(m.group(2)), cats))
print(f"{len(sys_rows)} system samples, {len(lay_rows)} layer samples")
allcats = sorted({c for r in lay_rows for c in r[3]})
def nearest_sys(t):
    best = None
    for st, v in sys_rows:
        if st <= t: best = v
    return best
print("time     sys_local  layer_total  layer_free  residual | " + " ".join(f"{c[:10]:>10s}" for c in allcats))
step = max(1, len(lay_rows)//14)
for i, (t, total, free, cats) in enumerate(lay_rows):
    if i % step and i != len(lay_rows)-1: continue
    s = nearest_sys(t)
    res = (s - total) if s is not None else float('nan')
    print(f"{t} {s if s is not None else '-':>9} {total:12.0f} {free:11.0f} {res:9.0f} | " + " ".join(f"{cats.get(c,0):10.0f}" for c in allcats))
if len(lay_rows) >= 2:
    a, b = lay_rows[1] if len(lay_rows) > 2 else lay_rows[0], lay_rows[-1]
    print("\nDelta from 2nd sample to last (MiB):")
    for c in allcats:
        print(f"  {c:30s} {b[3].get(c,0)-a[3].get(c,0):9.0f}")
    print(f"  {'layer total':30s} {b[1]-a[1]:9.0f}")
    print(f"  {'layer free (fragmentation)':30s} {b[2]-a[2]:9.0f}")
    sa, sb = nearest_sys(a[0]), nearest_sys(b[0])
    if sa and sb:
        print(f"  {'system local':30s} {sb-sa:9.0f}")
        print(f"  {'residual (driver/SDK)':30s} {(sb-b[1])-(sa-a[1]):9.0f}")
