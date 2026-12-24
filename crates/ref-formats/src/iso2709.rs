//! ISO 2709, the exchange format of library catalogues that MARC and MAB2 are written in: a
//! 24-byte leader, a directory of the fields (12 digits each: tag, length, position), the fields,
//! and a byte that ends each field and record.

pub(crate) const RECORD_END: u8 = 0x1d;
pub(crate) const FIELD_END: u8 = 0x1e;
/// Before each subfield's code.
pub const SUBFIELD: char = '\u{1f}';

/// The file's records. Blank lines between them are skipped, and a last record without its end is
/// one (Zotero's translators drop it without a word).
pub(crate) fn records(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes).split(|b| *b == RECORD_END).map(<[u8]>::trim_ascii).filter(|r| !r.is_empty())
}

/// A record cut up; lengths and positions count bytes.
pub(crate) struct Record<'a> {
    pub leader: &'a [u8],
    /// How long a subfield's mark and code are together (2 in every MARC format).
    pub code_len: usize,
    /// Each field's tag, and its bytes after the indicators.
    pub fields: Vec<(u32, &'a [u8])>,
}

/// JavaScript's `parseInt`: the digits at the start.
pub(crate) fn number(b: &[u8]) -> Option<u32> {
    let b = b.trim_ascii_start();
    let end = b.iter().position(|c| !c.is_ascii_digit()).unwrap_or(b.len());
    std::str::from_utf8(b.get(..end)?).ok()?.parse().ok()
}

fn size(b: Option<&[u8]>) -> Option<usize> {
    usize::try_from(number(b?)?).ok()
}

impl<'a> Record<'a> {
    pub fn parse(rec: &'a [u8]) -> Result<Self, String> {
        let leader = rec.get(..24).ok_or("the record is shorter than its 24-byte leader")?;
        let base = size(leader.get(12..17)).ok_or("the record's leader has no base address of data")?;
        let (indicator_len, code_len) = (size(leader.get(10..11)).unwrap_or(2), size(leader.get(11..12)).unwrap_or(2));
        let directory = rec.get(24..).unwrap_or_default().split(|b| *b == FIELD_END).next().unwrap_or_default();
        let content = rec.get(base..).unwrap_or_default();
        let field = |e: &[u8]| {
            let (tag, len, at) = (number(e.get(..3)?)?, size(e.get(3..7))?, size(e.get(7..12))?);
            // Without its end; cut short where the record is.
            let start = (at + indicator_len).min(content.len());
            Some((tag, content.get(start..(at + len).saturating_sub(1).clamp(start, content.len()))?))
        };
        Ok(Record { leader, code_len, fields: directory.chunks(12).filter_map(field).collect() })
    }
}
