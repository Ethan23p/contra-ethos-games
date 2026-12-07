//! The pool and groups the difficulty schedule gives at each peak, as a
//! table: `cargo run -p blob --example pool -- grace_at=12 slip_at=19`.
//! Columns: log₂ of the peak, the peak, the pool's floor and ceiling, its
//! width, the groups in play, and the kinds of blob the launcher can offer.

use blob::{Rules, Value};
/// 16384 as 16k, as on the blobs: a short copy of `engine::number`, so the
/// example needs only the rules crate.
fn abbreviate(v: Value) -> String {
    let s = v.to_string();
    if s.len() < 5 {
        return s;
    }
    let lead = (s.len() - 1) % 3 + 1;
    let suffix = ["k", "M", "B", "T", "aa", "ab", "ac", "ad", "ae", "af", "ag"];
    format!("{}{}", &s[..lead], suffix.get((s.len() - 1) / 3 - 1).unwrap_or(&"…"))
}

fn main() {
    let mut r = Rules::default();
    let mut upto = 72;
    for arg in std::env::args().skip(1) {
        let Some((k, v)) = arg.split_once('=') else { continue };
        let v: u32 = v.parse().expect("number");
        match k {
            "grace_at" => r.grace_at = v,
            "slip_at" => r.slip_at = v,
            "slip_every" => r.slip_every = v,
            "group_at" => r.group_at = v,
            "max_groups" => r.max_groups = v as u8,
            "upto" => upto = v,
            _ => panic!("unknown rule {k}"),
        }
    }
    println!("exp\tpeak\tfloor\tceiling\twidth\tgroups\tkinds");
    for exp in 3..=upto {
        let pool = r.pool(Value::pow2(exp), exp);
        let (width, groups) = (pool.len(), r.groups(exp));
        let (lo, hi) = (abbreviate(pool[0]), abbreviate(*pool.last().unwrap()));
        let peak = abbreviate(Value::pow2(exp));
        println!("{exp}\t{peak}\t{lo}\t{hi}\t{width}\t{groups}\t{}", width * groups as usize);
    }
}
