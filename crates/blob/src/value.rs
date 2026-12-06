//! A blob's value: 1, 2, 4, 8, … with no upper bound. Every value is a power
//! of two, so it's kept as its exponent, which never runs out in play; the
//! exact number is worked out only to show it or score it.

use std::fmt;
use std::str::FromStr;

use num_bigint::BigUint;

/// 2^`exp`. Ordered by size; written and parsed as the exact decimal number,
/// so saves read the same as when values were machine integers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Value(u32);

impl Value {
    pub const ONE: Value = Value(0);

    /// 2^`exp`.
    pub const fn pow2(exp: u32) -> Self {
        Self(exp)
    }

    /// `n` if it's a power of two, otherwise the largest power of two below it
    /// (at least 1).
    pub const fn at_most(n: u64) -> Self {
        Self(if n <= 1 { 0 } else { n.ilog2() })
    }

    /// The doublings from 1 to this value: log₂ of it.
    pub const fn exp(self) -> u32 {
        self.0
    }

    /// This value doubled `times` times.
    pub const fn doubled(self, times: u32) -> Self {
        Self(self.0.saturating_add(times))
    }

    /// Half this value, never below 1.
    pub const fn halved(self) -> Self {
        Self(self.0.saturating_sub(1))
    }

    /// The exact number.
    pub fn big(self) -> BigUint {
        BigUint::from(1u8) << self.0
    }
}

/// Literal values, for tests and fixed openings. Panics on a number that
/// isn't a power of two, since no blob can hold one.
impl From<u32> for Value {
    fn from(n: u32) -> Self {
        assert!(n.is_power_of_two(), "{n} isn't a blob value");
        Self(n.ilog2())
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match 1u64.checked_shl(self.0) {
            Some(n) if self.0 < 64 => write!(f, "{n}"),
            _ => write!(f, "{}", self.big()),
        }
    }
}

impl FromStr for Value {
    type Err = ();

    fn from_str(s: &str) -> Result<Self, ()> {
        let n: BigUint = s.parse().map_err(|_| ())?;
        let exp = n.bits().checked_sub(1).ok_or(())?;
        (n.count_ones() == 1 && exp <= u32::MAX as u64).then_some(Self(exp as u32)).ok_or(())
    }
}

/// Compares with a plain number, as when a test checks a blob holds an 8.
impl PartialEq<u32> for Value {
    fn eq(&self, n: &u32) -> bool {
        n.is_power_of_two() && n.ilog2() == self.0
    }
}

impl PartialOrd<u32> for Value {
    fn partial_cmp(&self, n: &u32) -> Option<std::cmp::Ordering> {
        Some(match *n {
            0 => std::cmp::Ordering::Greater,
            _ if self.0 >= 32 => std::cmp::Ordering::Greater,
            n => (1u64 << self.0).cmp(&(n as u64)),
        })
    }
}
