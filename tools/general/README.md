# Solving nonempty 7 × 6 positions

The [engine](../../src/engine.rs) returns an exact result from the
perspective of the player to move. It checks terminal states and immediate
wins first. The [pairing solver](../../src/fast_win.rs) then handles
nonempty positions on a single thread, without training data or opening
proposals. No book is loaded by the `solve` command.

If a caller attaches a book, the existing book-aware search handles the
prefix through its deepest stored ply. Beyond that ply it uses the general
pairing search. The original solver remains available for other board
dimensions. The native empty-board shortcut and its witness format are
described [separately](../empty-board/README.md).

## How the solver distinguishes all three results

X plays first. O may be the player to move at the root. After a forced
sequence, the score must be flipped if the number of forced drops was odd.
The solver follows those forced drops once before splitting the problem.

1. Can X force a win? O succeeds in this search by winning or drawing.
2. If X cannot win, can O force a win? X now succeeds with a draw or a win.
3. If neither side can force a win, the position is a draw.

Each pass uses a Boolean search. The side to move succeeds if some safe
drop makes its opponent fail. A move exposing an immediate enemy win is
unsafe. A successful [pairing strategy](../empty-board/pairing.md) can
also settle a move directly. The root checks the previous player's
pairing because it has no parent to do so.

An important distinction is that **turn parity determines which cells
can be paired, while the search goal determines whether a draw suffices**.
O can prove a win by reserving a positive even number of winning columns.
With zero reservations, an O pairing can also guarantee a win if the
existing O discs and the empty even cells strictly above the exposed cells
make four together. A full board under that strategy would contain all
those discs. The pairing already rules out X winning. Otherwise an O
defence proves only that X cannot win, and the solver still has to check
whether O wins.

The canonical transposition key includes the full board and a bit for
which side must win. Each byte stores a column with a marker at most at
bit 6, leaving bit 7 free. This keeps the two answers distinct. The
2 MiB table is allocated on demand, reused across calls and cleared by
`Engine::reset`. Book-prefix searches retain the original table.

## Measured results

The baseline is [f55ca45](https://github.com/Snor/fourengine/commit/f55ca4508bdb198bd1842aa86f21738844d1ecd3),
which uses the upstream engine on nonempty boards. Both versions were
pinned to logical CPU 6 on an AMD Ryzen 7 5700X under Ubuntu 22.04 on
WSL2 with rustc 1.100.1 and native CPU flags. No opening book or trained
ordering was used in either search. Timings cover `Engine::solve`,
excluding process startup, generating positions, resetting the engine
and setting the board. The two algorithms count work differently.

### Mixed positions

The [driver](../../examples/positions.rs) uses a fixed seed. It alternates
even and odd move counts within each group, avoids terminal positions and
immediate wins, and removes duplicates up to reflection. Scores agreed
on all 500 boards, comprising 147 wins, 41 draws and 312 losses. In each
of five trials the engine was reset for each board. Trial order alternated
between versions. Each time below is the median of five group totals.

| Drops played | Boards | Previous | Pairing |
| --- | ---: | ---: | ---: |
| 8–9 | 12 | 605.19 ms | 122.22 ms |
| 14–15 | 32 | 67.16 ms | 13.13 ms |
| 20–21 | 100 | 10.17 ms | 2.61 ms |
| 28–29 | 256 | 0.476 ms | 0.248 ms |
| 34–35 | 100 | 0.055 ms | 0.048 ms |
| **All** | **500** | **683.78 ms** | **136.53 ms** |

The aggregate speedup was **5.01×**. Early boards dominate the time. On
230 individual boards the new median was slower, with a difference below
one microsecond in 229 cases. Differences that small are sensitive to timer
resolution. The total reported work went from 11,494,415 to 3,064,260.
Work decreased on 172 boards, stayed equal on 288 and increased on 40.
See [trial totals](trials.csv).

### Other positions

A separate set of [16 selected positions](openings.csv) includes the four
distinct one-disc openings up to reflection. All scores agreed. Each
position was timed once per version, so these numbers are illustrative.

| First column | Result for O | Previous | Pairing |
| --- | --- | ---: | ---: |
| 1 | Win | 3.38 s | 0.70 s |
| 2 | Win | 19.17 s | 3.56 s |
| 3 | Draw | 22.23 s | 4.69 s |
| 4 | Loss | 16.12 s | 1.77 s |

## Reproduce

Run from the repository root. Choose a logical CPU allowed by the host.

```sh
export RUSTFLAGS="-C target-cpu=native"
cargo test --release --locked
cargo test --release --locked --lib check_published_scores -- --ignored
cargo build --release --locked --example positions
taskset -c 6 target/release/examples/positions > target/mixed.csv
taskset -c 6 target/release/examples/positions --openings > target/openings.csv
```

To compare with the parent, compile the same `examples/positions.rs`
against `f55ca45` using the same flags. The driver also accepts a list
of variations in place of `--openings`. Its last column is nanoseconds.
Group 0 denotes explicit input. Other group labels are the lower ply
of a two-ply interval.

The default tests compare 10,000 generated endgames and their reflections
with the original search. For 512 of them a plain recursive minimax search
also checks the result. Tests cover both win questions, forced moves,
reusing and resetting the table, playing out pairing plans, and crossing
the opening-book boundary. The additional test solves 128 evenly spaced
entries from the included eight-ply book **without** giving the engine
that book. These checks exercise the general solver. The separate
empty-board witness checker does not certify arbitrary positions.
