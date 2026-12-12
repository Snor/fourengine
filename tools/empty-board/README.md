# Empty-board proof for standard 7 × 6 Connect Four

The native `solve` command tries to prove a first-player win from the empty
board when no opening book is attached. The default build uses **up to 16
workers and a decision tree trained on an earlier solve of this same board**.
Each leaf suggests one column. The tree contains no position scores. Each run
starts with empty transposition tables and must prove the win by search.

This is a specialised benchmark. A failed proof falls back to the original
three-outcome search. Nonempty positions, book-backed calls and WebAssembly
use the original path. The result establishes the winner. It gives no lower
bound on how many moves the winner needs.

## Reproduce the timing

Run these commands from the repository root on Linux or WSL. The Python
benchmark starts each process in a fresh empty directory and checks that
the engine reports an empty board, book disabled and a win.

```sh
export RUSTFLAGS="-C target-cpu=native"
cargo test --release --locked
cargo build --release --locked
./target/release/fourengine solve
python3 tools/empty-board/measure.py ./target/release/fourengine --out target/trained.csv
```

To give the same binary one logical CPU, choose a CPU allowed by your system.
For example, the following uses CPU 6. The workers respect the affinity mask.

```sh
taskset -c 6 ./target/release/fourengine solve
```

To omit the tree entirely, build the untrained variant in its own directory.

```sh
cargo build --release --locked --features untrained --target-dir target/plain
./target/plain/release/fourengine solve
```

## Measurements

These are wall-clock medians on an AMD Ryzen 7 5700X (8 cores, 16 logical
CPUs) under Ubuntu 22.04 on WSL2, with rustc 1.100.1 and the flags above.
The original is [upstream 6292069](https://github.com/jpekkala/fourengine/commit/62920692424f7a82f6fe07d52ca6d9fd5d235765).

| Build | Search workers | Runs | Engine time | Launch to exit |
| --- | ---: | ---: | ---: | ---: |
| Upstream | 1 | 3 | 15.848 s | 15.857 s |
| Untrained | Up to 4 | 3 | 6.672 s | 6.681 s |
| Trained | Up to 16 | 11 | 0.638 s | 0.647 s |

The trained runs ranged from 0.571 to 0.788 seconds of search, about 100
million recursive calls per run. The times exclude compilation, training,
proof export and independent replay. One of the three upstream runs overlapped
other development work. [Individual measurements](timings.csv) include both
clocks. Node accounting differs between implementations.

A separate affinity check gave 16.634 s for upstream (one run) and 2.305 s
for this branch (three-run median) pinned to the same logical CPU. With all
CPUs available the trained build took 0.655 s in that comparison (three-run
median). The sub-second result depends on parallelism and prior training.

## Search and training

* [Engine integration](../../src/engine.rs) calls [the proof search](../../src/fast_win.rs)
  only for the standard empty board. The defender succeeds with either a draw
  or a win. The attacker needs a win.
* In the trained build the tree proposes the first two attacker drops along
  each candidate line. Every defensive reply must be covered. If a proposal
  fails, the shortcut fails. After the four-ply split, predictions through
  ply 18 only affect move ordering.
* The untrained build tries the centre and splits after two plies. Reflection
  leaves four distinct replies. This changes how much parallel work is
  available, so comparing the two variants also measures scheduling effects.
* Each worker owns a 2 MiB table and checks full keys. Bitboards detect
  immediate wins, forced blocks and unsafe drops. The search also checks
  whether replying in the same column can deny the attacker a win.

## Verify a strategy independently

The optional witness build exports the attacker's drop choices. Give it a
new output path. The file is about 150 MiB and replay uses about 600 MiB of
memory. The ordinary timed solver never reads this file.

```sh
cargo build --release --locked --features witness --target-dir target/audit
proof=$(mktemp -d)
FOURENGINE_WITNESS="$proof/strategy.bin" ./target/audit/release/fourengine solve
rustc -O --edition=2021 tools/empty-board/check.rs -o "$proof/check"
"$proof/check" "$proof/strategy.bin"
```

[The standalone checker](check.rs) uses a row-major grid and independently
enumerates all 69 winning lines. It tests immediate wins and forced drops by
simulation and checks every legal defender reply. It reuses a board only
after all its replies pass. Two replays confirmed a win starting in column
4 and examined about 73.6 million defender replies each. Thread scheduling
can change the strategy and counts.

## Rebuild the selector

[The teacher](teacher.rs) runs a single-threaded search from scratch.
[The trainer](train.py) uses 133,104 distinct positions after reflection
and weights examples according to the work they took. Its 32,001 leaves
store column numbers. This experiment measures performance on the training
problem itself. It does not test generalisation to new boards.

Reproduction used Python 3.10, NumPy 2.2.6, SciPy 1.15.3 and scikit-learn
1.7.2. These packages are needed only for retraining.

```sh
mkdir -p target/review
rustc -O -C target-cpu=native --edition=2021 tools/empty-board/teacher.rs -o target/review/teacher
target/review/teacher > target/review/trace.txt
python3 tools/empty-board/train.py target/review/trace.txt target/review/rebuilt.bin
cmp target/review/rebuilt.bin src/order.bin
```

The tree is a sequence of four-byte little-endian words. The low byte holds a
feature number or 255 for a leaf. The upper 24 bits encode the left child
index or the proposed zero-based column. The right child follows the left
child. The SHA-256 of the reproduced tree is
`7c614e6c4bec21e25cf5f2421da6abb5c5c4894de20ca3a875fe149f3da6e85f`.
