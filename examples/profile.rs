// Where BCPack decode time goes on your own pools: rANS lanes alone, then
// VIctory's whole decode (lanes + rebuild), per format.
//   cargo run --release --example profile --features ttpf,victory -- <store.ttpf>...
use bcpack::format::Mode;
use bcpack::ttpf::Store;
use std::time::{Duration, Instant};

fn main() {
    let tables = bcpack::victory::Tables::builtin().unwrap();
    let mut t = [(0u64, Duration::ZERO, Duration::ZERO); 8];
    for path in std::env::args().skip(1) {
        let store = Store::open(path.as_ref()).unwrap();
        for c in &store.chunks {
            let bc = (c.codec >> 2) as usize;
            if c.codec & 3 != 0 || !(1..=7).contains(&bc) || bc == 2 {
                continue;
            }
            let Ok(chunk) = store.chunk_bytes(c.index, true) else { continue };
            let len = c.vlen as usize;
            let mode = [Mode::Bc1, Mode::Bc1, Mode::Bc1, Mode::Bc3, Mode::Bc4, Mode::Bc5, Mode::Bc6h, Mode::Bc7][bc];
            let per = if matches!(bc, 1 | 4) { 1 } else { 2 };
            let block = if matches!(bc, 1 | 4) { 8 } else { 16 };
            let s = Instant::now();
            let _ = bcpack::rans::decode_slice(chunk, mode.alphabet_bits(), len / block * per);
            t[bc].1 += s.elapsed();
            let mut out = vec![0u8; len];
            let s = Instant::now();
            let _ = bcpack::victory::decode(bc as u8, chunk, &mut out, &tables);
            t[bc].2 += s.elapsed();
            t[bc].0 += len as u64;
        }
    }
    println!("bc MB lanes_MB/s whole_MB/s lanes_share");
    for (bc, (b, l, w)) in t.iter().enumerate().filter(|x| x.1 .0 > 0) {
        let r = |d: &Duration| *b as f64 / 1e6 / d.as_secs_f64();
        println!("BC{bc} {:.1} {:.1} {:.1} {:.0}%", *b as f64 / 1e6, r(l), r(w), 100.0 * l.as_secs_f64() / w.as_secs_f64());
    }
}
