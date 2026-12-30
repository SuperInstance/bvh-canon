//! Exact decimal numbers, carried as a mantissa and an exponent.
//!
//! No floating point is used anywhere in this crate, and none is used here.
//! A number is a pair `(mantissa, exponent)` with the value
//! `mantissa * 10^exponent`, which is what makes the canonical form of a
//! file independent of how that file happened to spell its numbers.

use alloc::string::String;
use core::fmt;

/// Why a number could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecimalError {
    /// The text is not in the accepted syntax.
    Malformed,
    /// The text is outside the representable range.
    Range,
}

/// An exact decimal number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Decimal {
    mantissa: i128,
    exponent: i32,
}

impl Decimal {
    /// Zero.
    pub const ZERO: Decimal = Decimal {
        mantissa: 0,
        exponent: 0,
    };

    /// The largest absolute exponent this crate accepts.
    pub const MAX_EXPONENT: i32 = 60;

    /// The smallest absolute exponent this crate accepts.
    pub const MIN_EXPONENT: i32 = -60;

    /// Read a number from its text.
    ///
    /// The accepted syntax is an optional sign, at least one digit, an
    /// optional fraction with at least one digit, and an optional decimal
    /// exponent. Nothing else is accepted.
    pub fn parse(text: &str) -> Result<Decimal, DecimalError> {
        let bytes = text.as_bytes();
        let mut i = 0usize;

        let negative = match bytes.first() {
            Some(b'+') => {
                i = 1;
                false
            }
            Some(b'-') => {
                i = 1;
                true
            }
            _ => false,
        };

        let mut mantissa: i128 = 0;
        let mut int_digits = 0usize;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            mantissa = mantissa
                .checked_mul(10)
                .and_then(|m| m.checked_add(i128::from(bytes[i] - b'0')))
                .ok_or(DecimalError::Range)?;
            int_digits += 1;
            i += 1;
        }
        if int_digits == 0 {
            return Err(DecimalError::Malformed);
        }

        let mut frac_digits = 0usize;
        if i < bytes.len() && bytes[i] == b'.' {
            i += 1;
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                mantissa = mantissa
                    .checked_mul(10)
                    .and_then(|m| m.checked_add(i128::from(bytes[i] - b'0')))
                    .ok_or(DecimalError::Range)?;
                frac_digits += 1;
                i += 1;
            }
            if i == start {
                return Err(DecimalError::Malformed);
            }
        }

        let mut exponent = 0i32;
        if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
            i += 1;
            let exp_negative = match bytes.get(i) {
                Some(b'+') => {
                    i += 1;
                    false
                }
                Some(b'-') => {
                    i += 1;
                    true
                }
                _ => false,
            };
            let mut value = 0i32;
            let mut digits = 0usize;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                value = value
                    .checked_mul(10)
                    .and_then(|v| v.checked_add(i32::from(bytes[i] - b'0')))
                    .ok_or(DecimalError::Range)?;
                digits += 1;
                i += 1;
            }
            if digits == 0 {
                return Err(DecimalError::Malformed);
            }
            exponent = if exp_negative { -value } else { value };
        }
        if i != bytes.len() {
            return Err(DecimalError::Malformed);
        }

        let exponent = exponent
            .checked_sub(i32::try_from(frac_digits).map_err(|_| DecimalError::Range)?)
            .ok_or(DecimalError::Range)?;
        if !(Decimal::MIN_EXPONENT..=Decimal::MAX_EXPONENT).contains(&exponent) {
            return Err(DecimalError::Range);
        }

        let mantissa = if negative {
            mantissa.checked_neg().ok_or(DecimalError::Range)?
        } else {
            mantissa
        };
        Ok(Decimal { mantissa, exponent })
    }

    /// The value is zero.
    pub fn is_zero(&self) -> bool {
        self.mantissa == 0
    }

    /// The value is below zero.
    pub fn is_negative(&self) -> bool {
        self.mantissa < 0
    }

    /// The mantissa of the value.
    pub const fn mantissa(&self) -> i128 {
        self.mantissa
    }

    /// The exponent of the value.
    pub const fn exponent(&self) -> i32 {
        self.exponent
    }

    /// The canonical text of this number.
    ///
    /// This is the only number text this crate ever writes: trailing zeros
    /// are stripped from the mantissa, a zero loses its sign, and the
    /// result is the shortest exact spelling of the value.
    pub fn canonical_text(&self) -> String {
        if self.mantissa == 0 {
            return String::from("0");
        }
        let mut mantissa = self.mantissa;
        let mut exponent = self.exponent;
        while mantissa % 10 == 0 {
            mantissa /= 10;
            exponent += 1;
        }

        let negative = mantissa < 0;
        let magnitude = mantissa.unsigned_abs();
        let mut digits = String::new();
        push_u128(magnitude, &mut digits);

        let mut out = String::new();
        if negative {
            out.push('-');
        }
        if exponent >= 0 {
            out.push_str(&digits);
            for _ in 0..exponent {
                out.push('0');
            }
        } else {
            let frac = usize::try_from(-exponent).unwrap_or(0);
            if digits.len() <= frac {
                out.push_str("0.");
                for _ in 0..(frac - digits.len()) {
                    out.push('0');
                }
                out.push_str(&digits);
            } else {
                let split = digits.len() - frac;
                out.push_str(&digits[..split]);
                out.push('.');
                out.push_str(&digits[split..]);
            }
        }
        out
    }
}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.canonical_text())
    }
}

fn push_u128(mut value: u128, out: &mut String) {
    let mut buffer = [0u8; 40];
    let mut len = 0usize;
    loop {
        buffer[len] = b'0' + (value % 10) as u8;
        value /= 10;
        len += 1;
        if value == 0 {
            break;
        }
    }
    while len > 0 {
        len -= 1;
        out.push(buffer[len] as char);
    }
}
