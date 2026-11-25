// Parity and speed of the two block rebuilds on your own texture pools:
// bcpack-rs's own (BC1 fitted, BC3/4/5/7) against VIctory's port (`victory`,
// GPL-3.0-or-later), both on bcpack-rs's rANS lanes. Reads stores at run
// time; writes nothing.
//
//   cargo run --release --example parity --features ttpf,victory -- [--every K] <store.ttpf>...
use bcpack::format::Mode;
use bcpack::ttpf::Store;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Tally {
    chunks: usize,
    blocks: usize,
    bytes: u64,
    differing_blocks: usize,
    differing_chunks: usize,
    ours_failed: usize,
    victory_failed: usize,
    ours: Duration,
    victory: Duration,
}

fn ours(bc: u8, chunk: &[u8], len: usize) -> Option<Vec<u8>> {
    match bc {
        1 => bcpack::bc1::decode(chunk, len / 8, &bcpack::bc1::Window::default_table(), &bcpack::bc1::QuadTable::default_table())
            .ok()
            .map(|r| r.blocks),
        3 | 4 | 5 => {
            let mode = [Mode::Bc3, Mode::Bc4, Mode::Bc5][bc as usize - 3];
            bcpack::bcn::decode(chunk, len, bcpack::bcn::Tables::default_for(mode)?).ok().map(|r| r.blocks)
        }
        7 => bcpack::bc7::decode(chunk, len, bcpack::bc7::Tables::default_table()).ok().map(|r| r.blocks),
        _ => None,
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut every = 1usize;
    if args.first().map(String::as_str) == Some("--every") {
        every = args[1].parse().expect("--every K");
        args.drain(..2);
    }
    let tables = bcpack::victory::Tables::builtin().expect("VIctory tables");
    let mut tally: [Tally; 8] = Default::default();
    let mut n = 0usize;
    for path in &args {
        let store = Store::open(path.as_ref()).unwrap_or_else(|e| panic!("{path}: {e}"));
        for c in &store.chunks {
            let bc = c.codec >> 2;
            if c.codec == 0 || c.codec & 3 != 0 || !(1..=7).contains(&bc) {
                continue;
            }
            n += 1;
            if n % every != 0 {
                continue;
            }
            let Ok(chunk) = store.chunk_bytes(c.index, true) else { continue };
            let len = c.vlen as usize;
            let t = &mut tally[bc as usize];
            t.chunks += 1;
            t.bytes += len as u64;
            let block = if matches!(bc, 1 | 4) { 8 } else { 16 };
            t.blocks += len / block;
            let start = Instant::now();
            let a = ours(bc, chunk, len);
            t.ours += start.elapsed();
            let mut b = vec![0u8; len];
            let start = Instant::now();
            let vb = bcpack::victory::decode(bc, chunk, &mut b, &tables).is_ok();
            t.victory += start.elapsed();
            if !vb {
                t.victory_failed += 1;
            }
            match a {
                None => {
                    if bc != 6 {
                        t.ours_failed += 1;
                    }
                }
                Some(a) if vb => {
                    let d = a.chunks(block).zip(b.chunks(block)).filter(|(x, y)| x != y).count();
                    t.differing_blocks += d;
                    t.differing_chunks += (d > 0) as usize;
                }
                Some(_) => {}
            }
        }
    }
    println!("bc chunks blocks MB differing_chunks differing_blocks ours_failed victory_failed ours_MB/s victory_MB/s");
    for (bc, t) in tally.iter().enumerate().filter(|(_, t)| t.chunks > 0) {
        let mbs = |d: Duration| if d.is_zero() { 0.0 } else { t.bytes as f64 / 1e6 / d.as_secs_f64() };
        println!(
            "BC{bc} {} {} {:.1} {} {} {} {} {:.1} {:.1}",
            t.chunks,
            t.blocks,
            t.bytes as f64 / 1e6,
            t.differing_chunks,
            t.differing_blocks,
            t.ours_failed,
            t.victory_failed,
            mbs(t.ours),
            mbs(t.victory)
        );
    }
}
