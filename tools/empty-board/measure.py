"""Launch the solver in an empty directory each time. Build separately."""
import argparse
import csv
import re
import statistics
import subprocess
import tempfile
import time
from pathlib import Path

parser = argparse.ArgumentParser()
parser.add_argument("executable", type=Path)
parser.add_argument("--repeat", type=int, default=11)
parser.add_argument("--out", default="runs.csv")
args = parser.parse_args()
rows = []
for i in range(args.repeat):
    with tempfile.TemporaryDirectory() as tmp:
        cmd = [str(args.executable.resolve()), "solve"]
        start = time.perf_counter()
        text = subprocess.check_output(cmd, cwd=tmp).decode()
        elapsed = time.perf_counter() - start
    if ("Solving (book disabled)" not in text or "The score is Win" not in text
            or text.splitlines().count(".......") != 6):
        raise ValueError(text)
    search = float(re.search(r"Total time:\s*([\d.]+) s", text)[1])
    nodes = float(re.search(r"Total work:\s*([\d.]+) M", text)[1])
    rows.append((i+1, search, round(elapsed,6), nodes))
    print(f"{i+1:2}  solve {search:.3f} s  process {elapsed:.6f} s  work {nodes:.3f} M",flush=True)
with open(args.out,"w",newline="") as dest:
    writer = csv.writer(dest)
    writer.writerow(["trial","solve_s","process_s","work_millions"])
    writer.writerows(rows)
for col,label in [(1,"Search"),(2,"Process")]:
    xs=[r[col] for r in rows]
    print(f"{label} median {statistics.median(xs):.6f} s, range {min(xs):.6f} to {max(xs):.6f}, below 1 s {sum(x<1 for x in xs)}/{len(xs)}")
