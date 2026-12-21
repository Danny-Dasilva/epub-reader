use std::{
    cell::RefCell,
    collections::HashSet,
    io::{Cursor, Read, Seek},
};
use zip::ZipArchive;

const MAX_FILE: u64 = 64 * 1024 * 1024;
const MAX_ARCHIVE: u64 = 256 * 1024 * 1024;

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
        let mut zip = ZipArchive::new(Box::new(reader) as Box<dyn ReadSeek + 'a>)
            .map_err(|e| format!("invalid ZIP: {e}"))?;
        let mut names = HashSet::new();
        let mut total = 0u64;
        for i in 0..zip.len() {
            let file = zip
                .by_index(i)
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
    pub fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        self.read_bounded(name, MAX_FILE)
    }
    pub fn read_bounded(&self, name: &str, limit: u64) -> Result<Vec<u8>, String> {
        let mut zip = self.zip.borrow_mut();
        let mut file = zip
            .by_name(name)
            .map_err(|e| format!("EPUB entry {name}: {e}"))?;
        let size = file.size();
        if size > limit { return Err(format!("EPUB entry {name} exceeds read limit")); }
        let mut out = Vec::with_capacity(size as usize);
        file.by_ref()
            .take(size + 1)
            .read_to_end(&mut out)
            .map_err(|e| format!("invalid EPUB entry {name}: {e}"))?;
        if out.len() as u64 != size {
            return Err(format!("EPUB entry {name} size mismatch"));
        }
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
    pub fn text(&self, name: &str) -> Result<String, String> {
        decode_text(self.read(name)?, name)
    }
}

/// EPUB XML resources may be UTF-8 or UTF-16. A UTF-16 byte-order mark is
/// needed to decode the document before handing it to the XML/HTML parser.
fn decode_text(bytes: Vec<u8>, name: &str) -> Result<String, String> {
    // XML's byte-order signatures also match other 16-bit encodings. Do not
    // guess from them: these bytes are valid UTF-8 with embedded NULs and would
    // otherwise be rendered as garbage by the lenient HTML fallback.
    if bytes.starts_with(&[0x00, b'<', 0x00, b'?'])
        || bytes.starts_with(&[b'<', 0x00, b'?', 0x00])
    {
        return Err(format!("unsupported BOM-less 16-bit XML encoding in {name}"));
    }
    let little_endian = match bytes.get(..2) {
        Some([0xff, 0xfe]) => Some(true),
        Some([0xfe, 0xff]) => Some(false),
        _ => None,
    };
    if let Some(little_endian) = little_endian {
        let body = &bytes[2..];
        if body.len() % 2 != 0 {
            return Err(format!("invalid UTF-16 in {name}"));
        }
        let units = body.chunks_exact(2).map(|pair| {
            let pair = [pair[0], pair[1]];
            if little_endian { u16::from_le_bytes(pair) } else { u16::from_be_bytes(pair) }
        });
        return char::decode_utf16(units)
            .collect::<Result<String, _>>()
            .map_err(|_| format!("invalid UTF-16 in {name}"));
    }
    String::from_utf8(bytes).map_err(|_| format!("invalid UTF-8 in {name}"))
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
