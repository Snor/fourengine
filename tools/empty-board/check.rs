// Standalone verifier. No Fourengine code, pruning, trained ordering or search scores.
// Represent each colour on a dense 7-column by 6-row grid in row-major order.
use std::collections::HashSet;
use std::io::Read;

#[derive(Copy, Clone, Default)]
struct Board {
    x: u64,
    o: u64,
    height: [u8; 7],
}

impl Board {
    fn drop(&self, c: usize, x: bool) -> (Self, usize) {
        let mut b = *self;
        let r = b.height[c] as usize;
        assert!(r < 6, "illegal column");
        let i = 7 * r + c;
        b.height[c] += 1;
        if x {
            b.x |= 1 << i;
        } else {
            b.o |= 1 << i;
        }
        (b, i)
    }
    // A stack is encoded as one marker followed by X/O bits, top to bottom.
    fn key(&self) -> u64 {
        let mut v = 0u64;
        for c in 0..7 {
            let mut stack = 1u64;
            for r in (0..self.height[c] as usize).rev() {
                stack = 2 * stack + ((self.x >> (7 * r + c)) & 1);
            }
            v |= stack << (8 * c);
        }
        v
    }
}
struct Check {
    policy: Vec<u64>,
    lines: [Vec<u64>; 42],
    done: HashSet<u64>,
    replies: u64,
    direct: u64,
    max_ply: usize,
    paired: u64,
}
impl Check {
    fn wins(&self, discs: u64, cell: usize) -> bool {
        self.lines[cell].iter().any(|&m| (m & discs) == m)
    }
    fn immediate(&self, b: Board, x: bool) -> bool {
        for c in 0..7 {
            if b.height[c] == 6 {
                continue;
            }
            let (after, i) = b.drop(c, x);
            if self.wins(if x { after.x } else { after.o }, i) {
                return true;
            }
        }
        false
    }
    // Read an untrusted prescription. X turns hold a column, O turns
    // optionally start a whole strategy. Do not infer its validity from
    // the tag. Replay it against every possible O drop.
    fn lookup(&self, k: u64) -> Option<u8> {
        let mut rev = 0;
        for i in 0..7 {
            rev = (rev << 8) | ((k >> (i * 8)) & 255);
        }
        let canonical = k.min(rev);
        let i = self.policy.partition_point(|&z| (z >> 8) < canonical);
        let z = *self.policy.get(i)?;
        if z >> 8 != canonical {
            return None;
        }
        let token = z as u8;
        Some(if rev >= k {
            token
        } else if token < 7 {
            6 - token
        } else {
            0x80 | ((token & 0x7f).reverse_bits() >> 1)
        })
    }

    fn visit(&mut self, b: Board, ply: usize, reply: Option<(usize, u8)>) {
        assert!(ply <= 41);
        if self.immediate(b, true) {
            self.direct += 1;
            self.max_ply = self.max_ply.max(ply);
            return;
        }
        let k = b.key();
        // No reuse of a board until every opposing reply has been checked.
        if self.done.contains(&k) {
            return;
        }
        let c = if let Some((column, _)) = reply {
            self.paired += 1;
            column
        } else if let Some(col) = self.lookup(k) {
            assert!(col < 7);
            col as usize
        } else {
            // The solver omits forced drops. Verify uniqueness by simulation.
            let mut candidate = None;
            for c in 0..7 {
                if b.height[c] == 6 {
                    continue;
                }
                let (next, _) = b.drop(c, true);
                if !self.immediate(next, false) {
                    assert!(candidate.is_none(), "missing choice at {k:x}");
                    candidate = Some(c);
                }
            }
            candidate.expect("no safe X move")
        };
        let (after, _) = b.drop(c, true);
        if ply == 1 {
            println!("First column {}", c + 1);
        }
        let plan = reply.map(|(_, v)| v).or_else(|| self.lookup(after.key()));
        if let Some(v) = plan {
            assert!(v > 0x80);
        }
        let mut any = false;
        for j in 0..7 {
            if after.height[j] == 6 {
                continue;
            }
            self.replies += 1;
            any = true;
            let (next, cell) = after.drop(j, false);
            assert!(
                !self.wins(next.o, cell),
                "O wins in column {} at {k:x}",
                j + 1
            );
            let follow = plan.map(|v| {
                // In an ordinary column, X replies on even rows. A reserved
                // column reverses that parity. A landing that doesn't start
                // a vertical pair must have a partner in a different column.
                let loose = |c: usize| {
                    after.height[c] < 6 && (after.height[c] % 2 == 1) != (v & (1 << c) != 0)
                };
                let column = if loose(j) {
                    (0..7)
                        .find(|&c| c != j && loose(c))
                        .expect("missing partner")
                } else {
                    j
                };
                (column, v)
            });
            self.visit(next, ply + 2, follow);
        }
        assert!(any, "draw");
        self.done.insert(k);
    }
}

fn main() {
    let mut lines: [Vec<u64>; 42] = std::array::from_fn(|_| Vec::new());
    let mut count = 0;
    for x in 0..7i32 {
        for y in 0..6i32 {
            for (dx, dy) in [(1, 0), (0, 1), (1, 1), (1, -1)] {
                if !(0..7).contains(&(x + 3 * dx)) || !(0..6).contains(&(y + 3 * dy)) {
                    continue;
                }
                let points: [usize; 4] =
                    std::array::from_fn(|n| ((y + n as i32 * dy) * 7 + x + n as i32 * dx) as usize);
                let mask = points.iter().fold(0u64, |val, id| val | (1u64 << id));
                for i in points {
                    lines[i].push(mask);
                }
                count += 1;
            }
        }
    }
    assert_eq!(count, 69);
    let path = std::env::args().nth(1).expect("pass a witness file");
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    assert_eq!(bytes.len() % 8, 0);
    let mut policy = Vec::with_capacity(bytes.len() / 8);
    for chunk in bytes.chunks_exact(8) {
        let z = u64::from_le_bytes(chunk.try_into().unwrap());
        assert!(z >> 56 < 7 || z >> 56 > 0x80);
        policy.push(z.rotate_left(8));
    }
    drop(bytes);
    policy.sort_unstable();
    policy.dedup_by_key(|z| *z >> 8);
    let mut ck = Check {
        policy,
        lines,
        done: HashSet::new(),
        replies: 0,
        direct: 0,
        max_ply: 0,
        paired: 0,
    };
    ck.visit(Board::default(), 1, None);
    println!("Explicit paired responses replayed: {}", ck.paired);
    println!("Verified X win from the empty standard board");
    println!(
        "Distinct X turns requiring a continuation: {}",
        ck.done.len()
    );
    println!("Legal O replies checked: {}", ck.replies);
    println!(
        "Immediate X finishes checked, including repeats: {}",
        ck.direct
    );
    println!("Longest line in this strategy: {} plies", ck.max_ply);
}
