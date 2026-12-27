"""Reads the cpu_minute_summary lines of a play.log.err: cores busy per minute,
and the threads that used the most CPU over the whole session.

    python -I tools\\vram-trend\\cpu_trend.py <path to play.log.err>
"""
import re
import sys
from collections import defaultdict

FIELD = re.compile(r'(\w+)=("[^"]*"|\S+)')


def parse(path):
    minutes = []
    with open(path, encoding="utf-8", errors="replace") as f:
        for line in f:
            if "cpu_minute_summary" not in line:
                continue
            fields = {k: v.strip('"') for k, v in FIELD.findall(line)}
            top = {}
            for pair in fields.get("top", "").split():
                name, _, ms = pair.rpartition("=")
                if name and ms.isdigit():
                    top[name] = int(ms)
            minutes.append((line[:19], float(fields.get("process_cores", 0)), int(fields.get("threads", 0)),
                            int(fields.get("named_ms", 0)), int(fields.get("unnamed_ms", 0)), top))
    return minutes


def main(path):
    minutes = parse(path)
    if not minutes:
        print("no cpu_minute_summary line (older build, or LARP_CPU_TELEMETRY=0)")
        return 1
    print(f"{len(minutes)} minutes")
    print(f"{'time':19}  {'cores':>6}  {'threads':>7}  {'layer_ms':>9}  {'title_ms':>9}  busiest")
    totals = defaultdict(int)
    for at, cores, threads, named, unnamed, top in minutes:
        busiest = next(iter(top), "")
        print(f"{at:19}  {cores:6.2f}  {threads:7}  {named:9}  {unnamed:9}  {busiest}")
        for name, ms in top.items():
            totals[name] += ms
    cores = [m[1] for m in minutes]
    print(f"\ncores busy: first {cores[0]:.2f}, last {cores[-1]:.2f}, mean {sum(cores) / len(cores):.2f}, max {max(cores):.2f}")
    print("\nthreads by CPU over the session (ms, from the per-minute top twelve):")
    for name, ms in sorted(totals.items(), key=lambda kv: -kv[1])[:20]:
        print(f"  {ms:9}  {name}")
    return 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        print(__doc__)
        sys.exit(2)
    sys.exit(main(sys.argv[1]))
