# Proving a whole subtree with a reply strategy

The test in [fast_win.rs](../../src/fast_win.rs) runs after a candidate
drop, while the opponent is about to move. Call the player who made the
drop the **responder**. We try to construct a legal reply to every future
opposing move and bound the squares the opponent could ever own. If even
that superset cannot contain four in a row, the responder cannot lose.
For a first-player win we need one additional guarantee that rules out a
draw.

## A position you can check by hand

Number the columns 1 to 7 from the left. Play `4331343344441`. X has
just moved. Rows count upwards from 1. The right grid includes every cell that O
could occupy under the strategy, even when the choices are incompatible.

```text
    Position     Possible O cells
6   ...O...      ..OO...
5   ..OX...      O.O.OOO
4   ..XO...      ...O...
3   ..XX...      O...OOO
2   X.XO...      .O.O...
1   O.OX...      OOO.OOO
    1234567      1234567
```

* Pair the **bottom of column 2** with the **top of column 3**.
  Whichever one O plays, X takes the other. Both are playable right now.
* In each other case X plays directly above O in the same column.
* Once that cross-column pair is used, the next drop in column 2
  must be O on row 2. X replies on row 3, completing a diagonal
  through columns 1 to 4.

The right grid contains no four. O can delay the deciding drop, but every
pair elsewhere consumes two cells. Eventually O must enter column 2 if X
hasn't won already. This proves a win with 29 cells still empty. The test
`cross_column_pair_forces_the_diagonal` replays this example to the end.

## Construction

1. In an ordinary column, pair every empty odd row with the even row
   above it. If the exposed cell (the lowest empty cell) is even, set
   it aside for a cross-column reply.
2. A **reserved** column reverses this rule. Set aside the exposed cell
   if it is odd. Pair the first empty even row with the next odd row,
   repeating if necessary. Use this only when the responder already has
   three discs that will make a four by taking row 3 or 5 in one of
   those replies. The target must be above the first empty even row.
   Gravity and the reply rule prevent the opponent from taking the
   target. The three existing discs cannot move. The unpaired top row
   is unreachable because the target ends the game first.
3. With no reservations the number of cells set aside has the parity
   of the number of empty cells. Changing a column to reserved toggles
   its membership. Choose an odd number of reservations after X moves
   and an even number after O moves. This gives an even number of
   exposed cells to pair across columns.
4. Reply to a move on a set-aside cell by taking **any** other such
   cell. Both columns are now ready for vertical play. Reply vertically
   everywhere else. A vertical pair leaves the remaining stack with
   the same parity as before. These operations preserve legality and
   leave an even number of set-aside cells after each reply.

## Ruling out opposing wins

Start with all the opponent's discs and every exposed cell. Add the
following possible future opposing discs.

* **Ordinary columns** admit the empty odd rows below the first
  responder winning square on an even row **strictly above the exposed
  cell**, or all empty odd rows if there is no such square. A winning
  even cell that is already exposed cannot truncate this bound. The
  opponent might take it in a cross-column pair.
* **Reserved columns** admit the first empty even row. If that is row 2
  and the guaranteed reply only wins on row 5, include row 4 as well.

This covers even an opposing move that would win immediately, before
our next reply. We test the union for four in every direction. If it has
a four or a required reservation is missing, the test is inconclusive
and ordinary search continues. Otherwise O as responder can at least
draw. X as responder has at least one reserved column. Since the board
is finite and a reserved column must produce a win before it fills,
X must win.

For the [general solver](../general/README.md), O sometimes also needs
a win. A nonempty reservation set already guarantees one. Otherwise O
will take every currently empty even row strictly above the exposed
cells, if the game lasts that long. When these guaranteed cells and
the existing O discs contain a line, play must end with an O win. If
neither test succeeds, the pairing only proves O can avoid a loss.

The implementation tries one inexpensive set of reservations per move.
It prefers exposed even landings and removes one reservation if needed
to fix parity. It can miss other valid strategies. The search checks
candidates for this sufficient condition before recursively exploring
the first child. Move scores, opening proposals, worker limits, cache
size and replacement rules are unchanged from `f712b2a`.

## Independent checks

The optional witness records an X move or a seven-bit mask of reserved
columns at the start of a strategy. [check.rs](check.rs) reconstructs
the board in a different layout and explores all legal O replies. It
plays out the pairings, checking moves and wins explicitly. A previously
verified X position can be reused because any winning continuation from
that position suffices. No search score or bitboard bound is trusted.

The unit tests compare the two search goals with the original engine on
5,000 reachable positions at ply 32 and 5,000 at ply 33. They also
simulate proposed strategies on these boards, including ones where O
only needs to draw. A separate regression test covers an exposed even
threat that an earlier prototype incorrectly treated as a stopping point.
See the [benchmark and verification instructions](README.md).
