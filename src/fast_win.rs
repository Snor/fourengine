//! Standard 7x6 solver. Each search asks whether a specified colour
//! can force a win. Its opponent succeeds with a win or a draw.
//! A nonempty root may need both questions to determine the exact score.
//! Only the specialised empty-board proof uses trained ordering or workers.
//!
//! One byte per column, bottom bit first, with two guard bits per column.
//! At entry to visit the player on move has no immediate win. The engine
//! checks this at the root and safe() enforces it at every subsequent drop.

use crate::position::Position;
use crate::score::Score;

type B = u64;
const BASE: B = 0x01010101010101;
const BOARD: B = BASE * 63;
const ODD: B = BASE * 21;
const EVEN: B = BASE * 42;
const MASK: B = (1 << 56) - 1;
// The marker of a full column is bit 6. Bit 7 is always free, even in
// the canonical key. The two questions can have different answers.
const O_MUST_WIN: B = 1 << 7;
const WIN: B = 1 << 56;
const IDX: u32 = 17;
const ORDER: [usize; 7] = [3, 2, 4, 1, 5, 0, 6];
#[inline(always)]
fn line<const D: usize>(b: B) -> B {
    let l = b << D;
    let r = b >> D;
    let a = l & (b << (2 * D));
    let c = r & (b >> (2 * D));
    (a & ((b << (3 * D)) | r)) | (c & ((b >> (3 * D)) | l))
}
#[inline(always)]
fn targets(b: B) -> B {
    (line::<7>(b) | line::<8>(b) | line::<9>(b) | ((b << 1) & (b << 2) & (b << 3))) & BOARD
}
#[inline(always)]
fn four<const D: u32>(b: B) -> B {
    let y = b & (b >> D);
    y & (y >> (2 * D))
}
#[inline(always)]
fn won(b: B) -> bool {
    (four::<1>(b) | four::<7>(b) | four::<8>(b) | four::<9>(b)) != 0
}
#[inline(always)]
fn multiple(n: B) -> bool {
    n & n.wrapping_sub(1) != 0
}
#[inline(always)]
fn index(k: B) -> usize {
    (k.wrapping_mul(0x9e3779b97f4a7c15) >> (64 - IDX)) as usize
}
#[inline(always)]
fn safe(legal: B, danger: B) -> B {
    // Two immediate threats are fatal. A single one must be blocked.
    // Never play directly under an opponent's winning square.
    let forced = legal & danger;
    if multiple(forced) {
        return 0;
    }
    (if forced == 0 { legal } else { forced }) & !(danger >> 1)
}
#[derive(Copy, Clone, Default)]
struct Move {
    m: B,
    threats: B,
    score: i32,
}
// A classifier learned on a prior run. A leaf proposes a column only.
// It cannot supply a score, a bound, or a transposition entry.
#[cfg(not(feature = "untrained"))]
const TREE: &[u8] = include_bytes!("order.bin");
#[cfg(feature = "untrained")]
fn guess(_: B, _: B) -> u32 {
    3
}
#[cfg(not(feature = "untrained"))]
#[inline(never)]
fn guess(a: B, occ: B) -> u32 {
    let key = occ + a + BASE;
    let flip = key.swap_bytes() >> 8 < key;
    let (a, occ) = if flip {
        (a.swap_bytes() >> 8, occ.swap_bytes() >> 8)
    } else {
        (a, occ)
    };
    let bits = [a, a ^ occ, occ, 0];
    let mut node = 0;
    loop {
        let z = u32::from_le_bytes(TREE[4 * node..4 * node + 4].try_into().unwrap());
        let f = (z & 255) as usize;
        if f == 255 {
            let c = z >> 8;
            return if flip { 6 - c } else { c };
        }
        node = (z >> 8) as usize + ((bits[f / 56] >> (f % 56)) & 1) as usize;
    }
}
// Can the player who just moved answer every opposing drop by a pair?
// The parity of the empty cells depends on who just played, regardless
// of which side needs a win. X must reserve an odd number of columns,
// O an even number. O may need an extra check to exclude a draw.
// See tools/empty-board/pairing.md for the construction.
#[inline(always)]
fn pairing<const X_MOVED: bool>(opponent: B, occupied: B, legal: B, our_targets: B) -> Option<B> {
    // Normally pair odd rows with the even row above (rows 1..6).
    // We can reverse the parity of a column if the reply on row 3 or 5
    // is guaranteed to win. Prefer columns that already start on even
    // rows. X must reserve at least one column, so if needed also try
    // stacks that first use an exposed odd row in a cross-column pair.
    let even = if X_MOVED {
        (legal | (legal << 1)) & EVEN
    } else {
        legal & EVEN
    };
    let direct = even & (our_targets >> 1);
    let later = (even & (BASE << 1)) & (our_targets >> 3);
    let candidates = direct | later;
    let mut vertical = if X_MOVED && candidates & legal != 0 {
        candidates & legal
    } else {
        candidates
    };
    if X_MOVED && vertical == 0 {
        return None;
    }
    // Cross-column pairs use exposed even rows in ordinary columns
    // and exposed odd rows in reserved columns. Each reservation flips
    // membership, so the number of these loose cells must end up even.
    if (vertical.count_ones() & 1 != 0) != X_MOVED {
        vertical &= vertical - 1;
    }

    // In a normal column the opponent can have the exposed cell and
    // odd rows only, until we complete a four on an even row. Find that
    // cut-off in every byte, using the seventh bit as an end marker.
    let top = BASE << 6;
    let stops = (our_targets & EVEN & !occupied & !legal) | top;
    // Subtracting one per byte and XOR leaves bits through the first
    // stop inclusive. ODD excludes the stop itself and the end marker.
    let below = stops ^ (stops - BASE);
    let odd = ODD & below & !occupied;

    // In reserved columns the opponent may take the exposed cell,
    // the first empty even row and, for a delayed win, also row 4.
    let flags = (vertical + BOARD) & top;
    let columns = flags - (flags >> 6);
    let extra = (vertical & !direct) << 2;
    let possible = opponent | legal | (odd & !columns) | vertical | extra;
    if won(possible) {
        None
    } else {
        Some(vertical)
    }
}

// For a reservation the responder must win before that column fills.
// Without one, O would still take every empty even row above the exposed
// cells. If those discs guarantee four, finishing in a draw is impossible.
#[inline(always)]
fn guarantees_win(reserved: B, ours: B, occupied: B, legal: B) -> bool {
    reserved != 0 || won(ours | (EVEN & !(occupied | legal)))
}

#[inline(always)]
fn strategy<const X_MOVED: bool, const O_ATTACKS: bool>(
    opponent: B,
    occupied: B,
    legal: B,
    our_targets: B,
) -> Option<B> {
    let reserved = pairing::<X_MOVED>(opponent, occupied, legal, our_targets)?;
    if O_ATTACKS && !X_MOVED && !guarantees_win(reserved, occupied ^ opponent, occupied, legal) {
        return None;
    }
    Some(reserved)
}

// Convert Fourengine's seven-bit columns into byte lanes at the root.
fn spaced(b: B) -> B {
    (0..7).map(|c| ((b >> (c * 7)) & 63) << (c * 8)).sum()
}

// The general solver reuses one table across calls. Each opening worker
// has its own. Each slot retains one expensive and one recent result.
struct Search<const OPENING: bool> {
    #[cfg(feature = "witness")]
    evidence: Vec<B>,
    table: Vec<[B; 2]>,
    n: B,
}
impl<const OPENING: bool> Search<OPENING> {
    fn new() -> Self {
        Self {
            #[cfg(feature = "witness")]
            evidence: Vec::new(),
            table: vec![[0; 2]; 1 << IDX],
            n: 0,
        }
    }

    // Return whether the side on move can reach its goal. The attacker
    // needs a win and the defender can draw. Only X_TO_MOVE alternates.
    fn visit<const X_TO_MOVE: bool, const O_ATTACKS: bool>(
        &mut self,
        a: B,
        occ: B,
        danger: B,
        ply: u32,
    ) -> bool {
        self.n += 1;
        let legal = (occ + BASE) & BOARD;
        let mut ds = safe(legal, danger);
        if ds == 0 {
            return false;
        }
        // With at most two cells remaining and a safe move, play draws.
        if ply >= 40 {
            return X_TO_MOVE == O_ATTACKS;
        }
        let b = occ ^ a;
        if !multiple(ds) {
            let t = targets(a | ds);
            let after = occ | ds;
            let next = (after + BASE) & BOARD;
            if let Some(_plan) = strategy::<X_TO_MOVE, O_ATTACKS>(b, after, next, t) {
                #[cfg(feature = "witness")]
                if OPENING && X_TO_MOVE {
                    self.evidence.push(record(occ + a + BASE, ds));
                    self.evidence
                        .push(record_plan(after + (a | ds) + BASE, _plan));
                }
                return true;
            }
            return if X_TO_MOVE {
                !self.visit::<false, O_ATTACKS>(b, after, t, ply + 1)
            } else {
                !self.visit::<true, O_ATTACKS>(b, after, t, ply + 1)
            };
        }
        // Adding BASE puts a marker immediately above each occupied
        // stack. Adding the current player's bits encodes every disc.
        let key = occ + a + BASE;
        let rev = key.swap_bytes() >> 8;
        if key == rev {
            ds &= 0xffffffff;
        }
        let k = key.min(rev) | if O_ATTACKS { O_MUST_WIN } else { 0 };
        let slot = self.table[index(k)];
        if slot[0] & MASK == k {
            return slot[0] & WIN != 0;
        }
        if slot[1] & MASK == k {
            return slot[1] & WIN != 0;
        }
        let start = self.n;
        let hint = if OPENING && !cfg!(feature = "untrained") && X_TO_MOVE && ply <= 18 {
            guess(a, occ)
        } else {
            9
        };
        let mut moves = [Move::default(); 7];
        let mut n = 0;
        for c in ORDER {
            let m = ds & (63 << (8 * c));
            if m == 0 {
                continue;
            }
            let h = targets(a | m);
            let o = occ | m;
            let next = (o + BASE) & BOARD;
            if safe(next, h) == 0 {
                #[cfg(feature = "witness")]
                if OPENING && X_TO_MOVE {
                    self.evidence.push(record(key, m));
                }
                return true;
            }
            // Test *all* candidates for a closed-form strategy before
            // searching any subtree. This also catches quiet winning moves.
            if let Some(_plan) = strategy::<X_TO_MOVE, O_ATTACKS>(b, o, next, h) {
                #[cfg(feature = "witness")]
                if OPENING && X_TO_MOVE {
                    self.evidence.push(record(key, m));
                    self.evidence.push(record_plan(o + (a | m) + BASE, _plan));
                }
                return true;
            }
            let y = (m.trailing_zeros() & 7) as usize;
            let mid = 3 - c.abs_diff(3);
            const POS: [[i32; 4]; 3] = [[3, 4, 5, 7], [4, 6, 8, 10], [5, 8, 11, 13]];
            let score = if c as u32 == hint { 100000 } else { 0 }
                + ((h & !o).count_ones() as i32) * 1000
                + POS[y.min(5 - y)][mid]
                + if ply > 19 { y as i32 * 20 } else { 0 };
            let mut j = n;
            n += 1;
            while j > 0 && moves[j - 1].score < score {
                moves[j] = moves[j - 1];
                j -= 1;
            }
            moves[j] = Move {
                m,
                threats: h,
                score,
            };
        }
        let mut res = false;
        for mv in &moves[..n] {
            let r = if X_TO_MOVE {
                self.visit::<false, O_ATTACKS>(b, occ | mv.m, mv.threats, ply + 1)
            } else {
                self.visit::<true, O_ATTACKS>(b, occ | mv.m, mv.threats, ply + 1)
            };

            if !r {
                #[cfg(feature = "witness")]
                if OPENING && X_TO_MOVE {
                    self.evidence.push(record(key, mv.m));
                }
                res = true;
                break;
            }
        }
        let work = ((self.n - start) >> 3).min(127);
        let item = k | (if res { WIN } else { 0 }) | (work << 57);
        let slot = &mut self.table[index(k)];
        if work >= (slot[0] >> 57) {
            slot[1] = slot[0];
            slot[0] = item
        } else {
            slot[1] = item
        }
        res
    }
}

// Reuse the cache between roots, but allocate it only for positions
// that actually branch. Forced sequences are common in late endgames.
#[derive(Default)]
pub(crate) struct Solver {
    cache: Option<Search<false>>,
}

impl Solver {
    pub(crate) fn reset(&mut self) {
        if let Some(search) = &mut self.cache {
            search.table.fill([0; 2]);
        }
    }

    // The public engine has already checked for terminal positions and
    // immediate wins. A safe drop preserves the latter precondition.
    pub(crate) fn solve(&mut self, position: Position) -> (Score, B) {
        let mut a = spaced(position.current.0);
        let mut b = spaced(position.other.0);
        let mut ply = (a | b).count_ones();
        let mut forced = 0;
        let mut work = 0;
        let score = loop {
            let occ = a | b;
            let legal = (occ + BASE) & BOARD;
            let danger = targets(b);
            let moves = safe(legal, danger);
            work += 1;
            if moves == 0 {
                break Score::Loss;
            }
            if ply >= 40 {
                break Score::Draw;
            }
            // Peel forced replies once, before asking either win question.
            if !multiple(moves) {
                (a, b) = (b, a | moves);
                ply += 1;
                forced += 1;
                continue;
            }

            // An external root has no parent to check the previous
            // player's pairing strategy. A winning one settles it here.
            let x_to_move = ply % 2 == 0;
            let plan = if x_to_move {
                pairing::<false>(a, occ, legal, danger)
            } else {
                pairing::<true>(a, occ, legal, danger)
            };
            if let Some(reserved) = plan {
                if guarantees_win(reserved, b, occ, legal) {
                    break Score::Loss;
                }
            }

            let s = self.cache.get_or_insert_with(Search::new);
            s.n = 0;
            // At even ply, an O drawing strategy already rules out an
            // X win. At odd ply, every successful X pairing wins.
            let result = if x_to_move {
                if plan.is_none() && s.visit::<true, false>(a, occ, danger, ply) {
                    Score::Win
                } else if s.visit::<true, true>(a, occ, danger, ply) {
                    Score::Draw
                } else {
                    Score::Loss
                }
            } else if !s.visit::<false, false>(a, occ, danger, ply) {
                Score::Loss
            } else if s.visit::<false, true>(a, occ, danger, ply) {
                Score::Win
            } else {
                Score::Draw
            };
            // The first visit already counts this branching position.
            work += s.n - 1;
            break result;
        };
        (if forced % 2 == 0 { score } else { score.flip() }, work)
    }
}

#[cfg(feature = "witness")]
fn record(key: B, m: B) -> B {
    let rev = key.swap_bytes() >> 8;
    let c = m.trailing_zeros() / 8;
    key.min(rev) | (((if key > rev { 6 - c } else { c }) as u64) << 56)
}

// An odd-ply entry describes the reply strategy from this O turn.
// The low seven bits of its tag mark the reserved columns. Reflections
// use the same convention as ordinary X choices.
#[cfg(feature = "witness")]
fn record_plan(key: B, vertical: B) -> B {
    let rev = key.swap_bytes() >> 8;
    let mask = if rev < key {
        vertical.swap_bytes() >> 8
    } else {
        vertical
    };
    let mut tag = 0x80u64;
    for c in 0..7 {
        if mask & (63 << (8 * c)) != 0 {
            tag |= 1 << c;
        }
    }
    key.min(rev) | (tag << 56)
}

// Generate a candidate first-player strategy down to the split depth.
// If even one proposed move fails, this attempt proves nothing. Every
// opponent response is covered, up to exact reflection and wins in one.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone, Copy)]
struct Job {
    x: B,
    occ: B,
    depth: u32,
}
#[cfg(not(target_arch = "wasm32"))]
fn expand(
    x: B,
    o: B,
    p: u32,
    end: u32,
    out: &mut Vec<Job>,
    #[cfg(feature = "witness")] head: &mut Vec<B>,
) -> bool {
    let occ = x | o;
    let legal = (occ + BASE) & BOARD;
    if targets(x) & legal != 0 {
        return true;
    }
    if p >= end {
        out.push(Job { x, occ, depth: p });
        return true;
    }
    let safe_x = safe(legal, targets(o));
    let m = safe_x & (63 << (8 * guess(x, occ)));
    if m == 0 {
        return false;
    }
    #[cfg(feature = "witness")]
    head.push(record(occ + x + BASE, m));
    let xx = x | m;
    let mut replies = safe(((occ | m) + BASE) & BOARD, targets(xx));
    let key = (occ | m) + o + BASE;
    if key == key.swap_bytes() >> 8 {
        replies &= 0xffffffff;
    }
    for c in ORDER {
        let reply = replies & (63 << (8 * c));
        if reply != 0
            && !expand(
                xx,
                o | reply,
                p + 2,
                end,
                out,
                #[cfg(feature = "witness")]
                head,
            )
        {
            return false;
        }
    }
    true
}
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn prove() -> (bool, B) {
    // With no trained ordering, try the central opening and search every
    // non-equivalent reply directly, without guessing the second X move.
    let end = if cfg!(feature = "untrained") { 2 } else { 4 };
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(16);
    #[cfg(feature = "witness")]
    let mut proof = Vec::new();
    let mut args = Vec::new();
    if !expand(
        0,
        0,
        0,
        end,
        &mut args,
        #[cfg(feature = "witness")]
        &mut proof,
    ) {
        return (false, 0);
    }
    // Start centre-heavy positions first to reduce idle time at the end.
    args.sort_by_key(|j| std::cmp::Reverse(((j.occ >> 24) & 63).count_ones()));
    let jobs = std::sync::atomic::AtomicUsize::new(0);
    let ok = std::sync::atomic::AtomicBool::new(true);
    use std::sync::atomic::Ordering::Relaxed;
    std::thread::scope(|sc| {
        let workers: Vec<_> = (0..threads.min(args.len()))
            .map(|_| {
                sc.spawn(|| {
                    let mut s = Search::<true>::new();
                    while ok.load(Relaxed) {
                        let idx = jobs.fetch_add(1, Relaxed);
                        if idx >= args.len() {
                            break;
                        }
                        let j = args[idx];

                        if !s.visit::<true, false>(j.x, j.occ, targets(j.occ ^ j.x), j.depth) {
                            ok.store(false, Relaxed);
                            break;
                        }
                    }
                    s
                })
            })
            .collect();
        let mut work = 0;
        for worker in workers {
            let result = worker.join().expect("proof worker failed");
            work += result.n;
            #[cfg(feature = "witness")]
            proof.extend(result.evidence);
        }
        let success = ok.load(Relaxed);
        #[cfg(feature = "witness")]
        if success {
            use std::io::Write;
            let path = std::env::var_os("FOURENGINE_WITNESS")
                .expect("set FOURENGINE_WITNESS to a new file");
            let file = std::fs::File::create_new(path).expect("cannot create witness");
            let mut buf = std::io::BufWriter::new(file);
            for v in proof {
                buf.write_all(&v.to_le_bytes()).unwrap();
            }
            buf.flush().unwrap();
        }
        (success, work)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::Engine;
    use crate::position::Position;
    use crate::score::Score;

    #[cfg(not(feature = "witness"))]
    #[test]
    fn win_requires_search() {
        let mut engine = Engine::new();
        assert_eq!(engine.solve(), Score::Win);
        assert!(engine.work_count > 0);
    }

    #[cfg(not(feature = "untrained"))]
    #[test]
    fn tree_outputs_only_columns() {
        assert_eq!(TREE.len() % 4, 0);
        for (i, part) in TREE.chunks_exact(4).enumerate() {
            let value = u32::from_le_bytes(part.try_into().unwrap());
            let next = (value >> 8) as usize;
            if value & 255 == 255 {
                assert!(next < 7);
            } else {
                assert!(value & 255 < 168);
                assert!(next > i && next + 1 < TREE.len() / 4);
            }
        }
    }

    #[test]
    fn cross_column_pair_forces_the_diagonal() {
        // The example in pairing.md reserves column 2 for a win on row 3.
        let pos = Position::from_variation("4331343344441").unwrap();
        let o = spaced(pos.current.0);
        let x = spaced(pos.other.0);
        let occ = x | o;
        let plan = pairing::<true>(o, occ, (occ + BASE) & BOARD, targets(x));
        assert_eq!(plan, Some(1 << 9));
        replay(pos, plan.unwrap(), true);
    }

    #[test]
    fn exposed_even_threat_is_not_a_barrier() {
        // The opponent can take a winning cell if it is already playable.
        // Ignoring higher odd rows in that column once caused a false draw.
        let pos =
            Position::from_string("..X.X..\n.XO.OXX\nOOX.XOO\nXXO.OXX\nOXX.OOO\nOOXOXXO").unwrap();
        let mut engine = Engine::new();
        engine.set_position(pos);
        assert_eq!(engine.solve(), Score::Win);
        let a = spaced(pos.current.0);
        let b = spaced(pos.other.0);
        assert!(Search::<false>::new().visit::<true, false>(a, a | b, targets(b), 32));
    }

    // Play a proposed strategy to the end without testing any of its
    // bitboard conditions again. Even a losing opponent may play any move.
    fn replay(pos: Position, plan: B, need_win: bool) {
        if pos.get_ply() == 42 {
            assert!(!need_win);
            return;
        }
        let loose = |c: u32| {
            let height = pos.get_height(c);
            let reserved = plan & (63 << (8 * c)) != 0;
            height < 6 && (height % 2 != 0) != reserved
        };
        for c in 0..7 {
            let Some(next) = pos.position_after_drop(c) else {
                continue;
            };
            assert!(!next.other.has_won(), "{pos}");
            let response = if loose(c) {
                (0..7).find(|&j| j != c && loose(j)).unwrap()
            } else {
                c
            };
            let after = next
                .position_after_drop(response)
                .expect("illegal response");
            if !after.other.has_won() {
                replay(after, plan, need_win);
            }
        }
    }

    // A deliberately small oracle. No table, move ordering, threat
    // shortcuts, pairing, or calls to either solver.
    fn minimax(pos: Position) -> Score {
        if pos.get_ply() == 42 {
            return Score::Draw;
        }
        let mut best = Score::Loss;
        for col in 0..7 {
            if let Some(child) = pos.position_after_drop(col) {
                if child.other.has_won() {
                    return Score::Win;
                }
                let score = minimax(child).flip();
                if score > best {
                    best = score;
                }
                if best == Score::Win {
                    break;
                }
            }
        }
        best
    }

    #[test]
    fn handles_draws_forced_moves_and_reused_tables() {
        let mut engine = Engine::new();
        for (moves, expected) in [
            ("4331343344441", Score::Loss),
            ("65365573472453616466", Score::Loss),
            ("43561763154427217267173112573", Score::Draw),
            ("4321135436635215676211563465", Score::Win),
            ("121212", Score::Win),
            ("1212121", Score::Loss),
        ] {
            let pos = Position::from_variation(moves).unwrap();
            for board in [pos, pos.flip(), pos] {
                engine.set_position(board);
                let start = engine.work_count;
                assert_eq!(engine.solve(), expected, "{moves}");
                assert_eq!(engine.position, board);
                if moves == "4331343344441" {
                    assert_eq!(engine.work_count - start, 1);
                }
            }
        }
        engine.reset();
        assert_eq!(engine.work_count, 0);
    }

    #[test]
    fn honours_book_and_switches_to_pairing_after_last_book_ply() {
        use crate::book::Book;
        let mut engine = Engine::new();
        let early = Position::from_variation("71711535").unwrap();
        let line = format!("{}+", early.as_hex_string());
        engine.set_book(Box::new(Book::from_lines(&line).unwrap()));
        engine.set_position(early);
        assert_eq!(engine.solve(), Score::Win);
        assert_eq!(engine.work_count, 1);
        engine.reset();
        engine.set_position(Position::from_variation("4331343344441").unwrap());
        assert_eq!(engine.solve(), Score::Loss);
        assert_eq!(engine.work_count, 1);
        // A missing entry at the book boundary must still search its children.
        engine.set_position(Position::from_variation("13373247").unwrap());
        assert_eq!(engine.solve(), Score::Win);
        assert!(engine.work_count > 2);
    }

    #[test]
    #[ignore = "solves 128 eight-ply positions without loading a book into the engine"]
    fn check_published_scores() {
        use crate::book::Book;
        let reference = Book::from_lines(include_str!("../books/7x6-ply8.txt")).unwrap();
        let mut engine = Engine::new();
        assert!(reference.len() >= 128);
        for entry in reference.iter().step_by(reference.len() / 128).take(128) {
            let pos = entry.get_position();
            engine.reset();
            engine.set_position(pos);
            assert_eq!(engine.solve(), entry.get_score(), "{pos}");
        }
    }

    // Random, reachable nonterminal boards, generated without using the classifier.
    // Keep the original three-outcome search as an independent reference.
    #[test]
    fn endgames_match_fourengine() {
        let mut state = 12345u64;
        let mut search = Search::<false>::new();
        let mut engine = Engine::reference();
        let mut actual = Engine::new();
        for ply in [32, 33] {
            let mut checked = 0;
            let mut plans = 0;
            for _ in 0..50000 {
                let mut pos = Position::empty();
                for _ in 0..ply {
                    state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                    let start = (state >> 33) as u32 % 7;
                    let child = (0..7)
                        .filter_map(|i| pos.position_after_drop((start + i) % 7))
                        .find(|q| !q.has_anyone_won());
                    if let Some(q) = child {
                        pos = q;
                    } else {
                        break;
                    }
                }
                if pos.get_ply() != ply || pos.get_immediate_wins().0 != 0 {
                    continue;
                }
                let a = spaced(pos.current.0);
                let b = spaced(pos.other.0);
                let occ = a | b;
                let legal = (occ + BASE) & BOARD;
                let t = targets(b);
                engine.set_position(pos);
                let score = engine.solve();
                assert!(score.is_exact());
                if checked < 256 {
                    assert_eq!(minimax(pos), score, "plain minimax {pos}");
                }
                actual.set_position(pos);
                assert_eq!(actual.solve(), score, "{pos}");
                actual.set_position(pos.flip());
                assert_eq!(actual.solve(), score, "reflected {pos}");
                let plan = if ply % 2 == 0 {
                    assert_eq!(
                        search.visit::<true, false>(a, occ, t, ply),
                        score == Score::Win,
                        "{pos}"
                    );
                    assert_eq!(
                        search.visit::<true, true>(a, occ, t, ply),
                        score != Score::Loss,
                        "{pos}"
                    );
                    pairing::<false>(a, occ, legal, t)
                } else {
                    assert_eq!(
                        search.visit::<false, false>(a, occ, t, ply),
                        score != Score::Loss,
                        "{pos}"
                    );
                    assert_eq!(
                        search.visit::<false, true>(a, occ, t, ply),
                        score == Score::Win,
                        "{pos}"
                    );
                    pairing::<true>(a, occ, legal, t)
                };
                if let Some(mask) = plan {
                    let must_win = guarantees_win(mask, b, occ, legal);
                    assert!(must_win || ply % 2 == 0);
                    replay(pos, mask, must_win);
                    plans += 1;
                }
                checked += 1;
                if checked == 5000 {
                    break;
                }
            }
            assert_eq!(checked, 5000);
            assert!(plans > 0);
        }
    }
}
