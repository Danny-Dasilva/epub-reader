use std::{
    cell::RefCell,
    collections::HashSet,
    io::{Cursor, Read, Seek},
};
use crate::encoding::decode_text;
use zip::ZipArchive;

const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_ARCHIVE: u64 = 256 * 1024 * 1024;

/// Why an entry could not be read. A book can do without a missing or damaged
/// entry, but one that breaks a size limit must stop the import.
#[derive(Debug)]
pub enum EntryError { Unreadable(String), Limit(String) }
impl From<EntryError> for String {
    fn from(error: EntryError) -> Self { match error { EntryError::Unreadable(text) | EntryError::Limit(text) => text } }
}

trait ReadSeek: Read + Seek {}
impl<T: Read + Seek> ReadSeek for T {}

pub struct Archive<'a> { zip: RefCell<ZipArchive<Box<dyn ReadSeek + 'a>>> }
impl<'a> Archive<'a> {
    pub fn open(data: &'a [u8]) -> Result<Self, String> {
        Self::open_reader(Cursor::new(data))
    }
    pub fn open_limited(data: &'a [u8], expanded_limit: u64) -> Result<Self, String> {
        Self::open_reader_limited(Cursor::new(data), expanded_limit)
    }
    pub fn open_reader(reader: impl Read + Seek + 'a) -> Result<Self, String> {
        Self::open_reader_limited(reader, MAX_ARCHIVE)
    }
    fn open_reader_limited(reader: impl Read + Seek + 'a, expanded_limit: u64) -> Result<Self, String> {
        let zip = ZipArchive::new(Box::new(reader) as Box<dyn ReadSeek + 'a>)
            .map_err(|e| format!("invalid ZIP: {e}"))?;
        let mut names = HashSet::new();
        let mut total = 0u64;
        for i in 0..zip.len() {
            // Only the central directory is needed here. An entry whose data is
            // damaged or cannot be decompressed is reported when it is read.
            let file = zip
                .by_index_data(i)
                .map_err(|e| format!("invalid ZIP entry: {e}"))?;
            if !names.insert(
                file.name()
                    .map_err(|e| format!("invalid ZIP filename: {e}"))?
                    .into_owned(),
            ) {
                return Err("duplicate EPUB entry".into());
            }
            if file.size() > MAX_FILE {
                return Err("EPUB entry exceeds size limit".into());
            }
            total = total.checked_add(file.size()).ok_or("EPUB too large")?;
            if total > expanded_limit.min(MAX_ARCHIVE) {
                return Err("EPUB uncompressed size exceeds limit".into());
            }
        }
        Ok(Self {
            zip: RefCell::new(zip),
        })
    }
    pub fn read(&self, name: &str) -> Result<Vec<u8>, EntryError> {
        self.read_bounded(name, MAX_FILE)
    }
    pub fn read_bounded(&self, name: &str, limit: u64) -> Result<Vec<u8>, EntryError> {
        let mut zip = self.zip.borrow_mut();
        let mut file = zip
            .by_name(name)
            .map_err(|e| EntryError::Unreadable(format!("EPUB entry {name}: {e}")))?;
        let size = file.size();
        if size > limit { return Err(EntryError::Limit(format!("EPUB entry {name} exceeds read limit"))); }
        let mut out = Vec::with_capacity(size as usize);
        file.by_ref()
            .take(size + 1)
            .read_to_end(&mut out)
            .map_err(|e| {
                // An entry that expands past its declared size evades the limits
                // above. The ZIP reader stops it, with only this text to tell.
                if e.to_string().contains("larger than its declared") { EntryError::Limit(format!("EPUB entry {name} size mismatch: {e}")) }
                else { EntryError::Unreadable(format!("invalid EPUB entry {name}: {e}")) }
            })?;
        if out.len() as u64 > size { return Err(EntryError::Limit(format!("EPUB entry {name} size mismatch"))); }
        if out.len() as u64 != size { return Err(EntryError::Unreadable(format!("EPUB entry {name} size mismatch"))); }
        Ok(out)
    }
    pub fn copy_to(&self, name: &str, output: &mut impl std::io::Write) -> Result<(), String> {
        let mut zip = self.zip.borrow_mut();
        let mut file = zip.by_name(name).map_err(|e| format!("EPUB entry {name}: {e}"))?;
        let size = file.size();
        if size > MAX_FILE { return Err(format!("EPUB entry {name} exceeds size limit")); }
        let copied = std::io::copy(&mut file.by_ref().take(size + 1), output)
            .map_err(|e| format!("invalid EPUB entry {name}: {e}"))?;
        if copied != size { return Err(format!("EPUB entry {name} size mismatch")); }
        Ok(())
    }
    pub fn text(&self, name: &str) -> Result<String, EntryError> {
        decode_text(self.read(name)?, name).map_err(EntryError::Unreadable)
    }
}

#[cfg(test)]
mod tests {
    use super::decode_text;

    #[test]
    fn decodes_utf16_in_both_byte_orders_without_replacement() {
        let value = "Café 🐈 世界";
        for little_endian in [true, false] {
            let mut bytes = if little_endian { vec![0xff, 0xfe] } else { vec![0xfe, 0xff] };
            for unit in value.encode_utf16() {
                bytes.extend_from_slice(&if little_endian { unit.to_le_bytes() } else { unit.to_be_bytes() });
            }
            assert_eq!(decode_text(bytes, "chapter.xhtml").unwrap(), value);
        }
        assert!(decode_text(vec![0xff, 0xfe, 0x41], "bad").is_err());
        assert!(decode_text(vec![0xff, 0xfe, 0x00, 0xd8], "bad").is_err());
        assert!(decode_text(vec![0xff], "bad").is_err());
    }

    #[test]
    fn rejects_bomless_16_bit_xml_signatures_instead_of_parsing_nuls() {
        for bytes in [vec![0, b'<', 0, b'?'], vec![b'<', 0, b'?', 0]] {
            assert_eq!(decode_text(bytes, "chapter.xhtml").unwrap_err(),
                "unsupported BOM-less 16-bit XML encoding in chapter.xhtml");
        }
    }
}
