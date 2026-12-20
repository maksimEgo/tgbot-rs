"""Print medians of the recorded v0.5 experiments using Python 3."""
from collections import defaultdict
from pathlib import Path
import re
from statistics import median


def summarize(filename):
    rows = defaultdict(list)
    for line in Path(__file__).with_name(filename).read_text().splitlines():
        if line.startswith("["):
            build, bench, affinity = line.strip()[1:-1].split()
        elif line.startswith("threads="):
            threads, pools, *values = map(int, re.findall(r"=(\d+)", line))
            rows[bench, build, affinity, threads, pools].append(values)
        elif line.startswith("mode="):
            mode, value = re.fullmatch(r"mode=(\w+) events/s=(\d+)", line.strip()).groups()
            rows[bench, build, affinity, mode].append([int(value)])
        elif line.startswith("10000 bots"):
            match = re.search(r": (\d+) req.* = (\d+)/(\d+)/(\d+) VmRSS:\s+(\d+)", line)
            rows[bench, build, affinity].append(list(map(int, match.groups())))
    print(filename, "HTTP columns are RPS, p50/p95/p99 in us, RSS in KiB if recorded")
    for key, data in rows.items():
        print(*key, f"n={len(data)}", *map(median, zip(*data)))


if __name__ == "__main__":
    summarize("runs.txt")
    summarize("pinned.txt")
