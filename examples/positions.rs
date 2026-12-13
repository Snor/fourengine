//! Repeatable nonempty-position benchmarks. See tools/general/README.md.
//! Groups start at the indicated ply and alternate even and odd lengths.
//! The opening group (0) consists of explicitly listed legal variations.
use fourengine::{engine::Engine, position::Position};
use std::{collections::HashSet, time::Instant};
fn main() {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    if args == ["--openings"] {
        args = "1 2 3 4 41 42 43 44 444 4444 443 442 4422 3434 12345 4331343344441"
            .split_whitespace()
            .map(str::to_owned)
            .collect();
    }
    let mut engine = Engine::new();
    let mut sample = Vec::new();
    let mut state = 0x4f757273_u64;
    let mut seen = HashSet::new();
    for (lo, n) in [(8, 12), (14, 32), (20, 100), (28, 256), (34, 100)] {
        let mut k = 0;
        while k < n {
            let mut pos = Position::empty();
            let mut seq = String::new();
            let len = lo + (k % 2);
            for _ in 0..len {
                let choices: Vec<_> = (0..7)
                    .filter_map(|c| pos.position_after_drop(c).map(|p| (c, p)))
                    .filter(|(_, p)| !p.has_anyone_won())
                    .collect();
                if choices.is_empty() {
                    break;
                }
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                let (c, p) = choices[((state >> 32) as usize) % choices.len()];
                seq.push((b'1' + c as u8) as char);
                pos = p;
            }
            if pos.get_ply() != len
                || pos.get_immediate_wins().0 != 0
                || !seen.insert(pos.normalize())
            {
                continue;
            }
            sample.push((lo, seq));
            k += 1;
        }
    }
    if !args.is_empty() {
        sample = args.into_iter().map(|s| (0, s)).collect()
    }
    println!("group,moves,score,calls,ns");
    for (lo, seq) in sample {
        let pos = Position::from_variation(&seq).unwrap();
        engine.reset();
        engine.set_position(pos);
        let start = Instant::now();
        let score = engine.solve();
        let ns = start.elapsed().as_nanos();
        assert!(score.is_exact());
        println!("{},{},{:?},{},{}", lo, seq, score, engine.work_count, ns);
    }
}
