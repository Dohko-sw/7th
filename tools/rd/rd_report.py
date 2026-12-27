"""rd_report.py : lit un ou deux `play.log.err` et imprime, par fenetre de temps,
les mesures qui servent aux comparaisons A/B de la R&D (fps, percentiles des
temps entre presents, draws, preparation, occupation de la carte, focus,
plafond, FG, listes et barrieres par image, coeurs CPU et threads les plus
occupes, champs choisis de `vram_minute_summary`, zones GPU de
`LARP_CARD_TIMES`). Avec deux fichiers, imprime les deltas B - A et un verdict
sur le p99.

    python -I tools/rd/rd_report.py A.log.err [B.log.err] [options]

Bibliotheque standard seulement. Voir README.md dans ce dossier.
"""
import argparse
import csv
import re
import sys
from collections import Counter, defaultdict
from datetime import datetime, timezone

ANSI = re.compile(r"\x1b\[[0-9;]*m")
STAMP = re.compile(r"^(\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d)(?:\.(\d{1,9}))?(Z|[+-]\d\d:\d\d)")

INTERVALS = re.compile(
    r"times between presents over (\d+) frames: shortest ([\d.]+) ms, median ([\d.]+), "
    r"95th percentile ([\d.]+), 99th ([\d.]+), longest ([\d.]+)"
)
FRAME = {
    "fps": re.compile(r"([\d.]+) fps, [\d.]+ ms/frame"),
    "ms": re.compile(r"fps, ([\d.]+) ms/frame"),
    "prep": re.compile(r"\(([\d.]+) ms preparing"),
    "draws": re.compile(r"(\d+) draws/frame"),
    "busy": re.compile(r"the card about (\d+)% busy"),
    "focused": re.compile(r"\bfocused=([01])\b"),
    "fg": re.compile(r"\bfg=(\d+)x\b"),
    "lists": re.compile(r"\blists/frame=([\d.]+)"),
    "barriers": re.compile(r"\bbarriers/frame=([\d.]+)"),
    # Build 7th du 2026-12-27 : appels ExecuteCommandLists par image et
    # partage du temps ou rien n'est en file sur la carte (ms par image).
    "ecl": re.compile(r"\becl/frame=([\d.]+)"),
    "idle_behind": re.compile(r"\bidle_behind_us=([\d.]+)"),
    "idle_title": re.compile(r"\bidle_title=([\d.]+)"),
}
CAP = re.compile(r"\bcap=(\S+)")
KEY_VALUE = re.compile(r"(\w+)=([\d.]+)(?:/[\d.]+)?")
CPU_CORES = re.compile(r"process_cores=([\d.]+)")
CPU_TOP = re.compile(r'top="([^"]*)"')
CARD_HEAD = "the card's time by what ran"
CARD_ZONES = re.compile(r"the longest stretch in ms\): (.*?); the draws of all pipelines")
CARD_ZONE = re.compile(r"^(.*) ([\d.]+) \(([\d.]+), ([\d.]+)\)$")

DEFAULT_FIELDS = (
    "local_usage_mib,local_accounted_mib,nonlocal_usage_mib,mips_kept_mib,depth_uav,depth_uav_*,rr_*,shadow_*,"
    "mips_hits,mips_misses,mips_rereads,mips_evictions,mips_limit_mib"
)
# Les compteurs cumules de `vram_minute_summary` : hors de la table, dans la
# section "compteurs cumules" (debut, fin, delta et delta par minute).
COUNTER_FIELDS = "rr_*,mips_hits,mips_misses,mips_rereads,mips_evictions,mips_limit_mib"

# Colonnes numeriques de la table (dans l'ordre), avec leur format.
NUMERIC = [
    ("fps", "{:.1f}"),
    ("p50", "{:.2f}"),
    ("p95", "{:.2f}"),
    ("p99", "{:.2f}"),
    ("max", "{:.1f}"),
    ("draws", "{:.0f}"),
    ("prep", "{:.2f}"),
    ("busy", "{:.0f}"),
    ("focused", "{:.2f}"),
    ("fg", "{:.1f}"),
    ("lists", "{:.1f}"),
    ("barriers", "{:.1f}"),
    ("ecl", "{:.1f}"),
    ("idle_behind", "{:.1f}"),
    ("idle_title", "{:.1f}"),
    ("cores", "{:.2f}"),
]


def timestamp(text):
    """L'horodatage ISO en tete d'une ligne du log, en UTC ; None s'il manque."""
    match = STAMP.match(text)
    if not match:
        return None
    clock, fraction, zone = match.groups()
    if fraction:
        clock += "." + fraction[:6].ljust(6, "0")
    try:
        return datetime.fromisoformat(clock + zone.replace("Z", "+00:00")).astimezone(timezone.utc)
    except ValueError:
        return None


def number(pattern, line):
    match = pattern.search(line)
    return float(match[1]) if match else None


def field_selector(spec):
    """Un predicat sur les noms de champs de `vram_minute_summary` : noms exacts
    ou prefixes termines par `*`, separes par des virgules."""
    exact, prefixes = set(), []
    for item in (spec or "").split(","):
        item = item.strip()
        if not item:
            continue
        if item.endswith("*"):
            prefixes.append(item[:-1])
        else:
            exact.add(item)

    def wanted(name):
        return name in exact or any(name.startswith(p) for p in prefixes)

    return wanted


is_counter = field_selector(COUNTER_FIELDS)


def parse_cpu_top(text):
    """`top="a=12 b=3"` -> [("a", 12), ("b", 3)]."""
    out = []
    for pair in text.split():
        name, _, ms = pair.rpartition("=")
        if name and ms.isdigit():
            out.append((name, int(ms)))
    return out


def parse_card_zones(line):
    """Les zones de la ligne `LARP_CARD_TIMES` : {nom: ms par image}."""
    match = CARD_ZONES.search(line)
    if not match:
        return {}
    zones = {}
    for item in match[1].split("; "):
        m = CARD_ZONE.match(item.strip())
        if m:
            zones[m[1]] = float(m[2])
    return zones


class Window:
    """Les echantillons d'une fenetre de temps."""

    def __init__(self, index):
        self.index = index
        self.intervals = []  # (frames, p50, p95, p99, longest)
        self.frames = []  # dict des champs de la ligne d'image
        self.caps = []
        self.cores = []
        self.threads = Counter()
        self.vram = {}  # dernier echantillon de la fenetre
        self.vram_at = None  # son decalage en secondes depuis la premiere ligne
        self.vram_first = {}  # premier echantillon de la fenetre
        self.vram_first_at = None
        self.card = defaultdict(list)  # zone -> [ms par image]


def parse(lines, window_s=60.0, start_min=3.0, end_min=None, wanted=None):
    """Lit les lignes d'un log et range les echantillons par fenetre.
    `start_min` / `end_min` : minutes depuis la premiere ligne horodatee.
    Retourne (fenetres triees, horodatage de depart)."""
    wanted = wanted or field_selector(DEFAULT_FIELDS)
    windows = {}
    t0 = None
    start_s = (start_min or 0.0) * 60.0
    end_s = end_min * 60.0 if end_min is not None else None
    for raw in lines:
        line = ANSI.sub("", raw.rstrip("\r\n"))
        at = timestamp(line)
        if at is None:
            continue
        if t0 is None:
            t0 = at
        offset = (at - t0).total_seconds()
        if offset < start_s or (end_s is not None and offset >= end_s):
            continue
        index = int(offset // window_s)
        if "times between presents over " in line:
            m = INTERVALS.search(line)
            if m:
                w = windows.setdefault(index, Window(index))
                frames, _shortest, p50, p95, p99, longest = (float(x) for x in m.groups())
                w.intervals.append((frames, p50, p95, p99, longest))
        elif " fps, " in line and " ms/frame" in line:
            sample = {k: number(p, line) for k, p in FRAME.items()}
            if sample["fps"] is None:
                continue
            w = windows.setdefault(index, Window(index))
            w.frames.append(sample)
            cap = CAP.search(line)
            if cap:
                w.caps.append(cap[1])
        elif "cpu_minute_summary" in line:
            w = windows.setdefault(index, Window(index))
            cores = number(CPU_CORES, line)
            if cores is not None:
                w.cores.append(cores)
            top = CPU_TOP.search(line)
            if top:
                for name, ms in parse_cpu_top(top[1]):
                    w.threads[name] += ms
        elif "vram_minute_summary" in line:
            w = windows.setdefault(index, Window(index))
            _, _, tail = line.partition("vram_minute_summary")
            sample = {k: float(v) for k, v in KEY_VALUE.findall(tail) if wanted(k)}
            if w.vram_at is None:
                w.vram_first, w.vram_first_at = sample, offset
            w.vram, w.vram_at = sample, offset
        elif CARD_HEAD in line:
            w = windows.setdefault(index, Window(index))
            for zone, ms in parse_card_zones(line).items():
                w.card[zone].append(ms)
    return [windows[i] for i in sorted(windows)], t0


def mean(values):
    values = [v for v in values if v is not None]
    return sum(values) / len(values) if values else None


def weighted(pairs):
    """Moyenne ponderee de (valeur, poids)."""
    pairs = [(v, w) for v, w in pairs if v is not None and w]
    total = sum(w for _, w in pairs)
    return sum(v * w for v, w in pairs) / total if total else None


def summarize(window):
    """Une ligne de table : {colonne: valeur} (None si absent)."""
    row = {"index": window.index, "n": len(window.frames)}
    row["p50"] = weighted((p50, f) for f, p50, _, _, _ in window.intervals)
    row["p95"] = weighted((p95, f) for f, _, p95, _, _ in window.intervals)
    row["p99"] = weighted((p99, f) for f, _, _, p99, _ in window.intervals)
    row["max"] = max((lg for _, _, _, _, lg in window.intervals), default=None)
    for key in ("fps", "prep", "draws", "busy", "focused", "fg", "lists", "barriers", "ecl", "idle_behind", "idle_title"):
        row[key] = mean(s[key] for s in window.frames)
    row["cap"] = Counter(window.caps).most_common(1)[0][0] if window.caps else None
    row["cores"] = mean(window.cores)
    row["threads"] = ",".join(f"{name}={ms}" for name, ms in window.threads.most_common(3)) or None
    row["vram"] = dict(window.vram)
    return row


def card_top(windows, top=10):
    """Les zones GPU les plus lourdes sur les fenetres : [(zone, ms par image moyen)]."""
    sums = defaultdict(list)
    for w in windows:
        for zone, values in w.card.items():
            sums[zone].extend(values)
    ranked = sorted(((mean(v), zone) for zone, v in sums.items()), reverse=True)
    return [(zone, ms) for ms, zone in ranked[:top]]


def label(index, window_s):
    if index < 0:
        return "tout"
    seconds = int(index * window_s)
    return f"{seconds // 60}:{seconds % 60:02d}"


def vram_columns(rows, counters=False):
    """Les champs VRAM des lignes, dans l'ordre vu ; sans les compteurs cumules
    (section a part) sauf si `counters`."""
    seen = []
    for row in rows:
        for k in row["vram"]:
            if k not in seen and (counters or not is_counter(k)):
                seen.append(k)
    return seen


def counter_summary(windows):
    """Les compteurs cumules sur l'intervalle : {"span_s", "fields": {nom: (debut, fin)}}
    entre le premier et le dernier echantillon de `vram_minute_summary` ; None sans echantillon."""
    sampled = [w for w in windows if w.vram_at is not None]
    if not sampled:
        return None
    first, last = sampled[0], sampled[-1]
    fields = {}
    for name, end in last.vram.items():
        if is_counter(name):
            fields[name] = (first.vram_first.get(name, 0.0), end)
    return {"span_s": last.vram_at - first.vram_first_at, "fields": fields}


def counters_text(title, summary):
    """La section des compteurs cumules : une ligne par champ non nul, debut, fin,
    delta (fin - debut) et delta par minute sur l'intervalle echantillonne."""
    out = [title]
    if summary is None:
        out.append("  (aucune ligne vram_minute_summary dans l'intervalle)")
        return "\n".join(out)
    rows = []
    minutes = summary["span_s"] / 60.0
    for name, (start, end) in summary["fields"].items():
        if start == 0 and end == 0:
            continue
        delta = end - start
        rate = f"{delta / minutes:.2f}" if minutes > 0 else "-"
        rows.append([name, f"{start:.1f}" if name.endswith("_mib") else f"{start:.0f}",
                     f"{end:.1f}" if name.endswith("_mib") else f"{end:.0f}",
                     f"{delta:+.1f}" if name.endswith("_mib") else f"{delta:+.0f}", rate])
    if not summary["fields"]:
        out.append("  (aucun compteur cumule dans ces lignes : build d'avant le lot E2)")
        return "\n".join(out)
    if not rows:
        out.append("  (tous les compteurs a zero)")
        return "\n".join(out)
    head = ["champ", "debut", "fin", "delta", "delta/min"]
    widths = [max(len(h), *(len(r[i]) for r in rows)) for i, h in enumerate(head)]
    out.append(f"  (fin - debut sur {summary['span_s']:.0f} s)")
    out.append("  " + "  ".join(h.ljust(w) if i == 0 else h.rjust(w) for i, (h, w) in enumerate(zip(head, widths))))
    for r in rows:
        out.append("  " + "  ".join(c.ljust(w) if i == 0 else c.rjust(w) for i, (c, w) in enumerate(zip(r, widths))))
    return "\n".join(out)


def counters_compare_text(summary_a, summary_b):
    """Les deltas (fin - debut) des compteurs de A et de B cote a cote, et B - A."""
    out = ["Compteurs cumules, deltas A et B (fin - debut) :"]
    if summary_a is None or summary_b is None:
        out.append("  (compteurs absents dans A ou B)")
        return "\n".join(out)
    names = list(summary_a["fields"])
    names += [n for n in summary_b["fields"] if n not in names]
    rows = []
    for name in names:
        da = summary_a["fields"].get(name)
        db = summary_b["fields"].get(name)
        da = None if da is None else da[1] - da[0]
        db = None if db is None else db[1] - db[0]
        if not da and not db:
            continue
        pattern = "{:+.1f}" if name.endswith("_mib") else "{:+.0f}"
        diff = None if da is None or db is None else db - da
        rows.append([name, fmt(da, pattern), fmt(db, pattern), fmt(diff, pattern)])
    if not rows:
        out.append("  (tous les compteurs a zero)")
        return "\n".join(out)
    head = ["champ", "A", "B", "B-A"]
    widths = [max(len(h), *(len(r[i]) for r in rows)) for i, h in enumerate(head)]
    out.append("  " + "  ".join(h.ljust(w) if i == 0 else h.rjust(w) for i, (h, w) in enumerate(zip(head, widths))))
    for r in rows:
        out.append("  " + "  ".join(c.ljust(w) if i == 0 else c.rjust(w) for i, (c, w) in enumerate(zip(r, widths))))
    return "\n".join(out)


def short(name, columns=()):
    """L'en-tete d'une colonne VRAM : sans `_mib`, sauf si le nom court est lui-meme
    une colonne (`depth_uav` et `depth_uav_mib`)."""
    if name.endswith("_mib") and name[:-4] not in columns:
        return name[:-4]
    return name


def fmt(value, pattern="{:.1f}"):
    if value is None:
        return "-"
    if isinstance(value, str):
        return value
    return pattern.format(value)


def table(rows, window_s, title=None, delta=False):
    """La table alignee d'une liste de lignes (`summarize`)."""
    out = []
    if title:
        out.append(title)
    if not rows:
        out.append("  (aucune fenetre dans l'intervalle)")
        return "\n".join(out)
    vram = vram_columns(rows)
    head = ["win", "n"] + [k for k, _ in NUMERIC] + ["cap"] + [short(v, vram) for v in vram] + ["top_threads"]
    body = []
    for row in rows:
        cells = [label(row["index"], window_s), str(row["n"])]
        for key, pattern in NUMERIC:
            if delta:
                pattern = pattern.replace("{:", "{:+")
            cells.append(fmt(row.get(key), pattern))
        cells.append(fmt(row.get("cap")))
        for v in vram:
            cells.append(fmt(row["vram"].get(v), "{:+.1f}" if delta else "{:.1f}"))
        cells.append(fmt(row.get("threads")))
        body.append(cells)
    widths = [max(len(h), *(len(r[i]) for r in body)) for i, h in enumerate(head)]
    out.append("  ".join(h.rjust(w) for h, w in zip(head, widths)))
    for cells in body:
        out.append("  ".join(c.rjust(w) for c, w in zip(cells, widths)))
    return "\n".join(out)


def deltas(rows_a, rows_b):
    """B - A par fenetre (meme index), colonnes numeriques et champs VRAM."""
    by_a = {r["index"]: r for r in rows_a}
    out = []
    for b in rows_b:
        a = by_a.get(b["index"])
        if a is None:
            continue
        d = {"index": b["index"], "n": b["n"], "cap": None, "threads": None, "vram": {}}
        for key, _ in NUMERIC:
            d[key] = None if a.get(key) is None or b.get(key) is None else b[key] - a[key]
        if a.get("cap") != b.get("cap"):
            d["cap"] = f"{a.get('cap') or '-'}>{b.get('cap') or '-'}"
        for k in a["vram"]:
            if k in b["vram"]:
                d["vram"][k] = b["vram"][k] - a["vram"][k]
        out.append(d)
    return out


def overall(windows):
    """Les mesures sur tout l'intervalle (percentiles ponderes par images)."""
    merged = Window(-1)
    for w in windows:
        merged.intervals.extend(w.intervals)
        merged.frames.extend(w.frames)
        merged.caps.extend(w.caps)
        merged.cores.extend(w.cores)
    return summarize(merged)


def verdict(a, b, threshold_pct):
    """Le verdict sur le p99 de B contre A au-dela d'un seuil en pour cent."""
    pa, pb = a.get("p99"), b.get("p99")
    if pa is None or pb is None or pa == 0:
        return "verdict : p99 indisponible dans A ou B"
    change = (pb - pa) / pa * 100.0
    if change <= -threshold_pct:
        word = "MIEUX"
    elif change >= threshold_pct:
        word = "PIRE"
    else:
        word = "EGAL"
    fps = ""
    if a.get("fps") and b.get("fps"):
        fps = f" ; fps moyen {a['fps']:.1f} -> {b['fps']:.1f} ({(b['fps'] - a['fps']) / a['fps'] * 100.0:+.1f} %)"
    return f"verdict : p99 {pa:.2f} -> {pb:.2f} ms ({change:+.1f} %, seuil {threshold_pct:g} %) : {word}{fps}"


def csv_rows(name, rows, window_s):
    vram = vram_columns(rows, counters=True)
    for row in rows:
        record = {"file": name, "win": label(row["index"], window_s), "n": row["n"]}
        for key, _ in NUMERIC:
            record[key] = "" if row.get(key) is None else row[key]
        record["cap"] = row.get("cap") or ""
        for v in vram:
            record[v] = row["vram"].get(v, "")
        record["top_threads"] = row.get("threads") or ""
        yield record


def read(path, **kw):
    with open(path, encoding="utf-8", errors="replace") as f:
        return parse(f, **kw)


def main(argv=None):
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("a", help="play.log.err de reference (A)")
    ap.add_argument("b", nargs="?", help="play.log.err a comparer (B)")
    ap.add_argument("--window", type=float, default=60.0, help="largeur des fenetres en secondes (defaut 60)")
    ap.add_argument("--start", type=float, default=3.0, help="minutes depuis le debut du log a exclure (defaut 3)")
    ap.add_argument("--end", type=float, default=None, help="fin en minutes depuis le debut du log (defaut : tout)")
    ap.add_argument("--fields", default=DEFAULT_FIELDS, help="champs de vram_minute_summary (noms ou prefixes*)")
    ap.add_argument("--threshold", type=float, default=5.0, help="seuil du verdict p99 en pour cent (defaut 5)")
    ap.add_argument("--top", type=int, default=10, help="zones LARP_CARD_TIMES a lister (defaut 10)")
    ap.add_argument("--csv", action="store_true", help="sortie CSV au lieu de la table alignee")
    args = ap.parse_args(argv)
    wanted = field_selector(args.fields)
    kw = dict(window_s=args.window, start_min=args.start, end_min=args.end, wanted=wanted)

    windows_a, t0_a = read(args.a, **kw)
    rows_a = [summarize(w) for w in windows_a]
    windows_b, rows_b = [], []
    if args.b:
        windows_b, _ = read(args.b, **kw)
        rows_b = [summarize(w) for w in windows_b]

    if args.csv:
        fields = ["file", "win", "n"] + [k for k, _ in NUMERIC] + ["cap"]
        fields += sorted(set(vram_columns(rows_a, True)) | set(vram_columns(rows_b, True))) + ["top_threads"]
        writer = csv.DictWriter(sys.stdout, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(csv_rows("A", rows_a, args.window))
        if args.b:
            writer.writerows(csv_rows("B", rows_b, args.window))
            writer.writerows(csv_rows("B-A", deltas(rows_a, rows_b), args.window))
        return 0

    span = f"fenetres de {args.window:g} s, de la minute {args.start:g}" + (
        f" a la minute {args.end:g}" if args.end is not None else " a la fin"
    )
    print(f"A = {args.a} (debut {t0_a.isoformat() if t0_a else '?'}) ; {span}")
    print(table(rows_a, args.window, title="A :"))
    counters_a = counter_summary(windows_a)
    print(counters_text("A, compteurs cumules :", counters_a))
    zones_a = card_top(windows_a, args.top)
    if zones_a:
        print("A, zones LARP_CARD_TIMES les plus lourdes (ms par image) :")
        for zone, ms in zones_a:
            print(f"  {ms:8.3f}  {zone}")
    if not args.b:
        return 0
    print()
    print(f"B = {args.b}")
    print(table(rows_b, args.window, title="B :"))
    counters_b = counter_summary(windows_b)
    print(counters_text("B, compteurs cumules :", counters_b))
    zones_b = card_top(windows_b, args.top)
    if zones_b:
        print("B, zones LARP_CARD_TIMES les plus lourdes (ms par image) :")
        for zone, ms in zones_b:
            print(f"  {ms:8.3f}  {zone}")
    print()
    print(table(deltas(rows_a, rows_b), args.window, title="B - A par fenetre :", delta=True))
    print(counters_compare_text(counters_a, counters_b))
    print()
    all_a, all_b = overall(windows_a), overall(windows_b)
    print(table([all_a, all_b], args.window, title="Sur tout l'intervalle (A puis B) :"))
    print(verdict(all_a, all_b, args.threshold))
    return 0


if __name__ == "__main__":
    sys.exit(main())
