//! Reads a FITS primary header: 2,880-byte blocks of 80-byte cards, ended
//! by an `END` card. Later header stories ask for more keywords rather
//! than add a second reader.

use sidereal_plugin_abi::AssetContext;

/// Why [`read_values`] gave no values.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum HeaderError {
    /// The bytes end before an `END` card.
    Unreadable,
    /// A read of the stored file failed, or the host cancelled the run.
    Storage,
}

/// Read the primary header to `END`, and return the first value of each
/// keyword in `wanted`, in the same order, as the raw bytes between `= `
/// and any `/`. A keyword with no value card gives `None`. Reads no byte
/// after the block that holds `END`.
pub(crate) fn read_values(
    context: &mut AssetContext<'_>,
    wanted: &[&str],
) -> Result<Vec<Option<Vec<u8>>>, HeaderError> {
    let _ = (context, wanted);
    unimplemented!()
}

/// The value bytes as a whole number from 0 to `MAX_COUNT`: one run of
/// ASCII digits, with only spaces around it and at most one `+` just
/// before it.
pub(crate) fn whole_number(value: &[u8]) -> Option<i64> {
    let _ = value;
    unimplemented!()
}
