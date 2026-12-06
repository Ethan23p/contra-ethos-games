//! Numbers short enough to fit on a piece: 8192 stays whole, 16384 shows as
//! 16k. Works on the decimal text of any integer, so there's no largest number
//! it can show: past k, M, B and T the suffixes run aa, ab, … zz, aaa, … for as
//! long as the digits go.

use std::fmt::Display;

/// The shortest number written out in full is this many digits or fewer;
/// longer ones are abbreviated.
pub const FULL_DIGITS: usize = 4;

/// `n` written out if it has at most [`FULL_DIGITS`] digits, otherwise
/// abbreviated: the leading one to three digits and the suffix of its power of
/// a thousand, the rest dropped (16384 is 16k, 1048576 is 1M, 999999 is
/// 999k). Anything that isn't an integer comes back as it was.
pub fn abbreviate(n: impl Display) -> String {
    abbreviate_past(n, FULL_DIGITS)
}

/// [`abbreviate`], writing out numbers of up to `full` digits.
pub fn abbreviate_past(n: impl Display, full: usize) -> String {
    let text = n.to_string();
    let (sign, digits) = text.strip_prefix('-').map_or(("", text.as_str()), |d| ("-", d));
    if digits.len() <= full.max(3) || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return text;
    }
    let tier = (digits.len() - 1) / 3;
    let lead = &digits[..digits.len() - 3 * tier];
    format!("{sign}{lead}{}", suffix(tier))
}

/// The suffix for 1000^`tier`: k, M, B, T, then two lowercase letters (aa is
/// 10^15), then three once the pairs run out, and so on without end.
pub fn suffix(tier: usize) -> String {
    const NAMED: [&str; 5] = ["", "k", "M", "B", "T"];
    if let Some(name) = NAMED.get(tier) {
        return name.to_string();
    }
    // Every two-letter name, then every three-letter one, … each run in order.
    let (mut index, mut len) = ((tier - NAMED.len()) as u128, 2u32);
    while index >= 26u128.pow(len) {
        index -= 26u128.pow(len);
        len += 1;
    }
    let mut letters = vec![b'a'; len as usize];
    for slot in letters.iter_mut().rev() {
        *slot = b'a' + (index % 26) as u8;
        index /= 26;
    }
    String::from_utf8(letters).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abbreviate_starts_at_five_digits() {
        assert_eq!(abbreviate(8192), "8192");
        assert_eq!(abbreviate(9999), "9999");
        assert_eq!(abbreviate(10000), "10k");
        assert_eq!(abbreviate(16384), "16k");
        assert_eq!(abbreviate(2), "2");
    }

    #[test]
    fn abbreviate_drops_the_remainder() {
        assert_eq!(abbreviate(131072), "131k");
        assert_eq!(abbreviate(999_999), "999k");
        assert_eq!(abbreviate(1_048_576), "1M");
        assert_eq!(abbreviate(33_554_432), "33M");
        assert_eq!(abbreviate(1u64 << 30), "1B");
        assert_eq!(abbreviate(1u64 << 42), "4T");
        assert_eq!(abbreviate(-16384), "-16k");
    }

    #[test]
    fn abbreviate_has_no_largest_number() {
        // 2^50 = 1125899906842624, 2^63 = 9223372036854775808.
        assert_eq!(abbreviate(1u64 << 50), "1aa");
        assert_eq!(abbreviate(1u64 << 63), "9ab");
        assert_eq!(abbreviate(u128::MAX), "340ah");
        // Two hundred digits: tier 66, the 62nd pair after T, so "cj".
        let huge = format!("12{}", "0".repeat(198));
        assert_eq!(abbreviate(&huge), "12cj");
    }

    #[test]
    fn suffix_runs_on_without_end() {
        assert_eq!(suffix(4), "T");
        assert_eq!(suffix(5), "aa");
        assert_eq!(suffix(6), "ab");
        assert_eq!(suffix(5 + 25), "az");
        assert_eq!(suffix(5 + 26), "ba");
        assert_eq!(suffix(5 + 675), "zz");
        assert_eq!(suffix(5 + 676), "aaa");
        assert_eq!(suffix(5 + 676 + 17575), "zzz");
        assert_eq!(suffix(5 + 676 + 17576), "aaaa");
        // Each suffix is new, so the order is never ambiguous.
        let names: std::collections::HashSet<String> = (0..20_000).map(suffix).collect();
        assert_eq!(names.len(), 20_000);
    }

    #[test]
    fn abbreviate_leaves_other_text_alone() {
        assert_eq!(abbreviate("NOVA"), "NOVA");
        assert_eq!(abbreviate("12.5"), "12.5");
    }
}
