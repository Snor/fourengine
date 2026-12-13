# Fourengine
A perfect Connect-4 solver

## Pairing search for arbitrary positions

This branch solves standard 7 × 6 positions from either side to move.
It returns a win, draw or loss for the player on turn. Nonempty boards
use a single search thread and no trained move selector. The solver
checks for a reply strategy before expanding a subtree. If a pairing
only secures a draw, it continues searching for a possible win.

See [how the exact search works and how to benchmark it](tools/general/README.md).
The [worked position](tools/empty-board/pairing.md) can be solved with
`cargo run --release -- solve 4331343344441`. O is to play and loses.

## Empty-board experiment

The native empty-board shortcut still attempts a parallel proof first
when there is no book. Its default build uses a selector trained on a
prior solve of that same board. See [empty-board measurements and
verification](tools/empty-board/README.md) for the untrained build and
the independent strategy checker.

## Quick start

Run in interactive mode:

`cargo run --release`

Solve the game:

`cargo run --release -- solve`

Solve a position:

`cargo run --release -- solve 444444`

Solve all positions from a file and verify their scores:

`cargo run --release -- test ./test-set.c4`

## Opening book
This repo does not currently include a precompiled book. It can however be generated with:

`cargo run --release -- generate-book`

In interactive mode, the engine will automatically use an opening book if it exists. The book can be explicitly disabled
with the flag --no-book:

`cargo run --release -- --no-book`

The _solve_ subcommand never uses a book even if one exists.

## Profiling

### Setup in WSL2
```shell
git clone --depth=1 https://github.com/microsoft/WSL2-Linux-Kernel.git
cd WSL2-Linux-Kernel/tools/perf

sudo apt install build-essential flex bison libssl-dev libelf-dev
make
# add WSL2-Linux-Kernel/tools/perf to $PATH
```
If building perf fails, try cloning a tag that matches your kernel version
```shell
uname -r
# 5.10.16.3-microsoft-standard-WSL2
git clone --depth=1 --branch=linux-msft-wsl-5.10.16.3 https://github.com/microsoft/WSL2-Linux-Kernel.git
```

### Profile release build
```shell
cargo build --release
perf record target/release/fourengine
perf report
```

## WebAssembly (JavaScript)

```shell
cargo install wasm-pack
# if the above command fails, check its error message because it should say what dependencies to install
cd wasm
./build-for-release.sh
````

### NodeJS example

```shell
node examples/nodejs 444444
```

### Browser example

```shell
cd examples/webpack
npm install
npm start
```
