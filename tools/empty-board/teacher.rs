// Offline teacher for the move-ordering tree. Run once from an empty board.
// Its output is training data, never part of the timed solver's inputs.
type B = u64;
const BASE: B = 0x01010101010101;
const BOARD: B = BASE * 63;
const ODD: B = BASE * 21;
const EVEN: B = BASE * 42;
const MASK: B = (1 << 56) - 1;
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
struct Search {
    data: Vec<(B, B, u32, u32, B, bool)>,
    table: Vec<[B; 2]>,
    n: B,
}
impl Search {
    fn new() -> Self {
        Self {
            data: Vec::new(),
            table: vec![[0; 2]; 1 << IDX],
            n: 0,
        }
    }
    fn visit<const DRAW: bool>(&mut self, a: B, occ: B, danger: B, ply: u32) -> bool {
        self.n += 1;
        let legal = (occ + BASE) & BOARD;
        let mut ds = safe(legal, danger);
        if ds == 0 {
            return false;
        }
        if ply >= 40 {
            return DRAW;
        }
        let b = occ ^ a;
        if !multiple(ds) {
            let t = targets(a | ds);
            return if DRAW {
                !self.visit::<false>(b, occ | ds, t, ply + 1)
            } else {
                !self.visit::<true>(b, occ | ds, t, ply + 1)
            };
        }
        if !DRAW && (ds & EVEN) == 0 {
            let all = (ds + BOARD) & (BASE << 6);
            let open = all.wrapping_sub(all >> 6);
            let top = BASE << 6;
            let stop = (danger & EVEN & !occ) | top;
            let below = (stop & ((!stop).wrapping_add(BASE))) - BASE;
            if !won(a | legal | (ODD & open & below & !occ)) {
                return false;
            }
        }
        let key = occ + a + BASE;
        let rev = key.swap_bytes() >> 8;
        if key == rev {
            ds &= 0xffffffff;
        }
        let k = key.min(rev);
        let slot = self.table[index(k)];
        if slot[0] & MASK == k {
            return slot[0] & WIN != 0;
        }
        if slot[1] & MASK == k {
            return slot[1] & WIN != 0;
        }
        let start = self.n;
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
                return true;
            }
            let y = (m.trailing_zeros() & 7) as usize;
            let mid = 3 - c.abs_diff(3);
            const POS: [[i32; 4]; 3] = [[3, 4, 5, 7], [4, 6, 8, 10], [5, 8, 11, 13]];
            let score = ((h & !o).count_ones() as i32) * 1000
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
        let mut best = 0;
        for mv in &moves[..n] {
            let r = if DRAW {
                self.visit::<false>(b, occ | mv.m, mv.threats, ply + 1)
            } else {
                self.visit::<true>(b, occ | mv.m, mv.threats, ply + 1)
            };

            if !r {
                best = mv.m;
                res = true;
                break;
            }
        }
        if res && ply <= 20 && self.n - start > 32 {
            self.data
                .push((a, occ, ply, best.trailing_zeros() / 8, self.n - start, DRAW));
        }
        let work = ((self.n - start) >> 3).min(127);
        let item = k | if res { WIN } else { 0 } | (work << 57);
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
fn main() {
    use std::io::Write;
    let mut s = Search::new();
    assert!(s.visit::<false>(0, 0, 0, 0));
    eprintln!("Teacher proved a win in {} calls", s.n);
    let mut out = std::io::BufWriter::with_capacity(1 << 20, std::io::stdout().lock());
    for (a, o, p, c, w, d) in s.data {
        writeln!(out, "{:x} {:x} {} {} {} {}", a, o, p, c, w, d as u8).unwrap();
    }
}
