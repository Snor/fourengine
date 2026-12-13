# Empty-board proof for standard 7 × 6 Connect Four

The native `solve` command tries to prove a first-player win from the empty
board when no opening book is attached. The default build uses **up to 16
workers and a decision tree trained on an earlier solve of this same board**.
Each leaf suggests one column. The tree contains no position scores. Each run
starts with empty transposition tables and must prove the win by search.

The measurements here describe the specialised empty-board benchmark at
`f55ca45`. This branch now uses the [general pairing solver](../general/README.md)
for nonempty boards, WebAssembly and the fallback after an inconclusive
opening proof. The witness exporter below covers only the native empty-board
proof. The result establishes the winner, without a lower bound on how many
moves the winner needs.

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

## How much search the pairing proof saves

The [pairing rule and worked example](pairing.md) explain when one reply
strategy can settle a subtree. The baseline here is [the previous version,
f712b2a](https://github.com/Snor/fourengine/commit/f712b2a883e9176653327385289d44c4154618eb).
Both builds use the same move scores, cache, parallel split, compiler and
flags. The untrained build excludes the trained tree entirely.

| Ordering | Workers | Previous calls | Pairing calls | Previous time | Pairing time |
| --- | ---: | ---: | ---: | ---: | ---: |
| Untrained | 1 | 417.632 M | 40.978 M | 25.943 s | 3.353 s |
| Untrained | Up to 4 | 431.344 M | 45.791 M | 12.405 s | 2.290 s |
| Trained | 1 | 77.669 M | 8.697 M | 4.691 s | 0.872 s |
| Trained | Up to 16 | 99.899 M | 11.115 M | 1.513 s | 0.198 s |

These are medians of recursive calls and engine wall time on a Ryzen 7
5700X under Ubuntu 22.04 on WSL2 with rustc 1.100.1. The single-worker
runs were pinned to logical CPU 6. The machine was under varying load
from other work. Use the single-worker call counts as the most repeatable
comparison. The pairing test costs more per call. An untrained solve
on one CPU made 90.2% fewer calls and was about 7.7 times faster by the
ratio of the measured medians.

[All 36 trials](pairing-timings.csv) include launch-to-exit time. Runs
alternated which version went first. There were five trials per setting
except the slower untrained baseline, which ran three. Every trial ran
in a fresh directory with no book. The trained build with pairing took
0.547 to 1.074 seconds on one worker and 0.122 to 0.327 seconds with all
CPUs available. Four of five single-worker searches were under one second.
Training, compilation, proof export and replay are outside these timings.
[Earlier timings against upstream](timings.csv) predate the pairing changes
and were collected at a different system load.

To measure the single-worker untrained case after the build above, run

```sh
taskset -c 6 python3 tools/empty-board/measure.py ./target/plain/release/fourengine --repeat 5 --out target/plain.csv
```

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
  immediate wins, forced blocks and unsafe drops. Before descending, the
  search tests each candidate for a guaranteed win or a defence that
  prevents a loss, depending on the player's goal.

## Verify a strategy independently

The optional witness build records attacker choices and the columns
reserved for a winning reply. Give it a new path. The single-worker files
here were 29 MiB (trained) and 103 MiB (untrained). The ordinary timed
solver never reads them.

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
after all its replies pass. To check the untrained version, use
`--features witness,untrained`. To repeat a single-worker replay, prefix
the solver invocation after the environment variable with `taskset -c 6`.
The checker needs no affinity setting.

Both single-worker witnesses started in column 4 and won by ply 41 at the
latest. The checker examined 55,706,876 legal O replies for the untrained
version and 80,222,280 for the trained version. These totals describe
the strategy being replayed. A single pairing shortcut in the search can
require many moves during replay. A separate parallel trained witness passed with
80,256,395 legal replies. Parallel scheduling can change the counts.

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
