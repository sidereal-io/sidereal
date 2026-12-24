//! Reads a FITS primary header: 2,880-byte blocks of 80-byte cards, ended
//! by an `END` card. Later header stories ask for more keywords rather
//! than add a second reader.
//!
//! It works on bytes and never decodes a card as text, so a non-ASCII byte
//! in a comment changes nothing.

use sidereal_plugin_abi::{AssetContext, Timestamp, MAX_COUNT};

/// The size of one header block.
const BLOCK: usize = 2880;

/// The size of one header card.
const CARD: usize = 80;

/// The width of a card's keyword field.
const KEYWORD: usize = 8;

/// Why [`read_values`] gave no values.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HeaderError {
    /// The bytes end before an `END` card.
    Unreadable,
    /// A read of the stored file failed, or the host cancelled the run.
    Storage,
}

/// One keyword's first card, as [`read_values`] found it: `None` when no
/// card has the keyword, `Some(None)` when its first card has no `= ` in
/// bytes 9 and 10, and otherwise every byte after `= `, comment included.
/// Each reader finds the value's end itself, since a string may hold a `/`.
pub(crate) type Value = Option<Option<Vec<u8>>>;

/// Read the primary header to `END`, and return the first card's value of
/// each keyword in `wanted`, in the same order. The first card with a
/// wanted keyword settles it. Reads no byte after the block that holds
/// `END`.
pub(crate) fn read_values(
    context: &mut AssetContext<'_>,
    wanted: &[&str],
) -> Result<Vec<Value>, HeaderError> {
    let mut values: Vec<Value> = vec![None; wanted.len()];
    let mut block = [0; BLOCK];
    let mut offset = 0;
    loop {
        let filled = fill(context, offset, &mut block)?;
        for card in block[..filled].as_chunks::<CARD>().0 {
            let (keyword, rest) = card.split_at(KEYWORD);
            if keyword == b"END     " {
                return Ok(values);
            }
            for (value, name) in values.iter_mut().zip(wanted) {
                if value.is_none() && is_keyword(keyword, name) {
                    *value = Some(rest.strip_prefix(b"= ").map(<[u8]>::to_vec));
                }
            }
        }
        if filled < BLOCK {
            return Err(HeaderError::Unreadable);
        }
        offset += BLOCK as u64;
    }
}

/// The value bytes as a whole number from 0 to `MAX_COUNT`: one run of
/// ASCII digits, with only spaces around it and at most one `+` just
/// before it. Anything else, such as a `-`, a decimal point or a quote,
/// gives `None`.
pub(crate) fn whole_number(value: &[u8]) -> Option<i64> {
    let trimmed = trim_spaces(before_comment(value));
    let digits = trimmed.strip_prefix(b"+").unwrap_or(trimmed);
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(digits)
        .ok()?
        .parse::<i64>()
        .ok()
        .filter(|&n| n <= MAX_COUNT)
}

/// The value bytes as a finite decimal number, with only spaces around it.
/// The text must be, in order: at most one `+` or `-`; digits with at most
/// one decimal point, and at least one digit; and optionally an exponent of
/// `E`, `e`, `D` or `d`, at most one `+` or `-`, and at least one digit.
/// Anything else, and a number too large for an `f64`, gives `None`.
/// Negative zero gives zero.
pub(crate) fn decimal(value: &[u8]) -> Option<f64> {
    let trimmed = trim_spaces(before_comment(value));
    if !is_fits_number(trimmed) {
        return None;
    }
    // Rust's parser would also take `inf` and `NaN`, so it only sees text
    // that passed the FITS grammar, with `D` (FITS's double-precision
    // exponent) spelled `E`.
    let text: String = trimmed
        .iter()
        .map(|&b| match b {
            b'D' | b'd' => 'E',
            other => char::from(other),
        })
        .collect();
    let number = text.parse::<f64>().ok().filter(|x| x.is_finite())?;
    Some(number + 0.0)
}

/// The value bytes as a FITS string: after any spaces, a `'`, then
/// printable ASCII in which `''` stands for one `'`, up to the next single
/// `'`. After it, only spaces, or spaces then a `/` and a comment. The
/// result has the spaces at both ends removed. Anything else, a byte
/// outside 0x20 to 0x7E, and an empty result give `None`.
pub(crate) fn string(value: &[u8]) -> Option<String> {
    let start = value.iter().position(|&b| b != b' ')?;
    let mut bytes = value[start..].strip_prefix(b"'")?.iter();
    let mut text = Vec::new();
    loop {
        match *bytes.next()? {
            b'\'' if bytes.as_slice().first() == Some(&b'\'') => {
                bytes.next();
                text.push(b'\'');
            }
            b'\'' => break,
            b @ 0x20..=0x7e => text.push(b),
            _ => return None,
        }
    }
    let after = trim_spaces(bytes.as_slice());
    if !(after.is_empty() || after.starts_with(b"/")) {
        return None;
    }
    let text = trim_spaces(&text);
    if text.is_empty() {
        return None;
    }
    // Every byte is printable ASCII, so this is valid UTF-8.
    String::from_utf8(text.to_vec()).ok()
}

/// The value bytes as a capture time: a [`string`] of the form
/// `YYYY-MM-DDThh:mm:ss`, then optionally `.` and one or more digits, then
/// optionally `Z`, for a date and time that exists, read as UTC. The
/// fraction keeps its first three digits and drops the rest. Anything else
/// gives `None`.
pub(crate) fn date_obs(value: &[u8]) -> Option<Timestamp> {
    const FORM: &[u8; 19] = b"dddd-dd-ddTdd:dd:dd";
    let text = string(value)?;
    let bytes = text.as_bytes();
    let (head, mut rest) = bytes.split_at_checked(FORM.len())?;
    let matches = head.iter().zip(FORM).all(|(&b, &f)| match f {
        b'd' => b.is_ascii_digit(),
        _ => b == f,
    });
    if !matches {
        return None;
    }
    let mut millisecond = 0;
    if let Some(fraction) = rest.strip_prefix(b".") {
        let digits = fraction.iter().take_while(|b| b.is_ascii_digit()).count();
        if digits == 0 {
            return None;
        }
        // `.12` is 120 milliseconds: pad on the right, then cut to three.
        millisecond = fraction[..digits]
            .iter()
            .chain(b"00")
            .take(3)
            .fold(0, |n, b| n * 10 + u16::from(b - b'0'));
        rest = &fraction[digits..];
    }
    if !(rest.is_empty() || rest == b"Z") {
        return None;
    }
    let number = |range: std::ops::Range<usize>| {
        head[range]
            .iter()
            .fold(0u16, |n, b| n * 10 + u16::from(b - b'0'))
    };
    // Each field has at most four digits, so every cast below is exact.
    Timestamp::from_utc(
        i32::from(number(0..4)),
        number(5..7) as u8,
        number(8..10) as u8,
        number(11..13) as u8,
        number(14..16) as u8,
        number(17..19) as u8,
        millisecond,
    )
}

/// The value bytes up to the first `/`, which starts a comment in a card
/// that holds no string.
fn before_comment(value: &[u8]) -> &[u8] {
    let end = value.iter().position(|&b| b == b'/').unwrap_or(value.len());
    &value[..end]
}

/// Whether `text` follows the grammar [`decimal`] describes.
fn is_fits_number(text: &[u8]) -> bool {
    let text = unsigned(text);
    let split = text
        .iter()
        .position(|b| b"EeDd".contains(b))
        .unwrap_or(text.len());
    let (mantissa, exponent) = text.split_at(split);
    let mantissa_ok = mantissa.iter().any(u8::is_ascii_digit)
        && mantissa.iter().filter(|&&b| b == b'.').count() <= 1
        && mantissa.iter().all(|&b| b.is_ascii_digit() || b == b'.');
    let exponent_ok = match exponent.split_first() {
        None => true,
        Some((_, rest)) => {
            let digits = unsigned(rest);
            !digits.is_empty() && digits.iter().all(u8::is_ascii_digit)
        }
    };
    mantissa_ok && exponent_ok
}

/// `part` without one leading `+` or `-`.
fn unsigned(part: &[u8]) -> &[u8] {
    part.strip_prefix(b"+")
        .or_else(|| part.strip_prefix(b"-"))
        .unwrap_or(part)
}

/// `value` without the space bytes at either end.
fn trim_spaces(value: &[u8]) -> &[u8] {
    let start = value.iter().position(|&b| b != b' ').unwrap_or(value.len());
    let end = value
        .iter()
        .rposition(|&b| b != b' ')
        .map_or(start, |i| i + 1);
    &value[start..end]
}

/// Fill `block` from `offset`, with as many reads as it takes, since one
/// read may return fewer bytes than asked. Returns how many bytes it got:
/// fewer than a block only where the stored file ends.
fn fill(
    context: &mut AssetContext<'_>,
    offset: u64,
    block: &mut [u8; BLOCK],
) -> Result<usize, HeaderError> {
    let mut filled = 0;
    while filled < BLOCK {
        if context.is_cancelled() {
            return Err(HeaderError::Storage);
        }
        let read = context
            .read_candidate(offset + filled as u64, &mut block[filled..])
            .map_err(|_| HeaderError::Storage)?;
        if read == 0 {
            break;
        }
        filled += read;
    }
    Ok(filled)
}

/// Whether the keyword field holds `name`, padded with spaces to 8 bytes.
fn is_keyword(field: &[u8], name: &str) -> bool {
    let name = name.as_bytes();
    name.len() <= KEYWORD
        && field[..name.len()] == *name
        && field[name.len()..].iter().all(|&b| b == b' ')
}
