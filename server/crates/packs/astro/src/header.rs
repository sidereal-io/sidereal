//! Reads a FITS primary header: 2,880-byte blocks of 80-byte cards, ended
//! by an `END` card. Later header stories ask for more keywords rather
//! than add a second reader.
//!
//! It works on bytes and never decodes a card as text, so a non-ASCII byte
//! in a comment changes nothing.

use sidereal_plugin_abi::{AssetContext, MAX_COUNT};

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
/// bytes 9 and 10, and otherwise the raw bytes between `= ` and any `/`.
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
                    *value = Some(rest.strip_prefix(b"= ").map(|text| {
                        let end = text.iter().position(|&b| b == b'/').unwrap_or(text.len());
                        text[..end].to_vec()
                    }));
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
    let start = value.iter().position(|&b| b != b' ')?;
    let end = value.iter().rposition(|&b| b != b' ')? + 1;
    let trimmed = &value[start..end];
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

/// The value bytes as a finite decimal number, with the spaces around it
/// removed. Anything else gives `None`.
pub(crate) fn decimal(value: &[u8]) -> Option<f64> {
    std::str::from_utf8(value)
        .ok()?
        .trim_matches(' ')
        .parse::<f64>()
        .ok()
        .filter(|x| x.is_finite())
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
