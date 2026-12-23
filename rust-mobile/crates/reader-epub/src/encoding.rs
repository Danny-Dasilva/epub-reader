//! Text decoding for XHTML, NCX and package files.

/// Decode by byte-order mark, then as UTF-8, then by the declared encoding.
/// Text in a single-byte encoding is practically never valid UTF-8 by chance,
/// so UTF-8 comes first: many books are UTF-8 with an outdated declaration.
pub(crate) fn decode_text(bytes: Vec<u8>, name: &str) -> Result<String, String> {
    match bytes.get(..2) {
        Some([0xff, 0xfe]) => return utf16(&bytes[2..], true, name),
        Some([0xfe, 0xff]) => return utf16(&bytes[2..], false, name),
        _ => {}
    }
    if let Some(body) = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]) {
        return String::from_utf8(body.to_vec()).map_err(|_| format!("invalid UTF-8 in {name}"));
    }
    // XML's byte-order signatures also match other 16-bit encodings, and these
    // bytes are valid UTF-8 with embedded NULs. Only an explicit byte order is
    // enough to decode them; the plain name "UTF-16" requires a mark.
    if bytes.starts_with(&[0x00, b'<', 0x00, b'?']) || bytes.starts_with(&[b'<', 0x00, b'?', 0x00]) {
        let little_endian = bytes[0] != 0;
        let head: Vec<u8> = bytes.iter().take(512).copied().filter(|&byte| byte != 0).collect();
        let wanted = if little_endian { "utf-16le" } else { "utf-16be" };
        if declared_encoding(&head).as_deref() == Some(wanted) { return utf16(&bytes, little_endian, name); }
        return Err(format!("unsupported BOM-less 16-bit XML encoding in {name}"));
    }
    let bytes = match String::from_utf8(bytes) {
        Ok(text) => return Ok(text),
        Err(error) => error.into_bytes(),
    };
    match declared_encoding(&bytes).as_deref() {
        // As in web browsers, Windows-1252 also stands for its subsets.
        Some("windows-1252" | "cp1252" | "x-cp1252" | "iso-8859-1" | "iso8859-1" | "iso_8859-1" | "latin1" | "l1" | "us-ascii" | "ascii") =>
            Ok(bytes.into_iter().map(windows_1252).collect()),
        None | Some("utf-8" | "utf8") => Err(format!("invalid UTF-8 in {name}")),
        Some(other) => Err(format!("unsupported text encoding {other} in {name}")),
    }
}

fn utf16(body: &[u8], little_endian: bool, name: &str) -> Result<String, String> {
    if body.len() % 2 != 0 { return Err(format!("invalid UTF-16 in {name}")); }
    let units = body.chunks_exact(2).map(|pair| {
        let pair = [pair[0], pair[1]];
        if little_endian { u16::from_le_bytes(pair) } else { u16::from_be_bytes(pair) }
    });
    char::decode_utf16(units).collect::<Result<String, _>>().map_err(|_| format!("invalid UTF-16 in {name}"))
}

fn windows_1252(byte: u8) -> char {
    // The five unassigned bytes keep their control codes, as in browsers.
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
        '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
    ];
    match byte { 0x80..=0x9f => HIGH[usize::from(byte - 0x80)], _ => char::from(byte) }
}

/// The encoding named by an XML declaration, or else by an HTML meta element.
fn declared_encoding(bytes: &[u8]) -> Option<String> {
    let head: String = bytes.iter().take(2048).map(|&byte| char::from(byte.to_ascii_lowercase())).collect();
    let head = head.trim_start();
    if let Some(declaration) = head.strip_prefix("<?xml").and_then(|rest| rest.split_once("?>")) {
        if let Some(label) = value_of(declaration.0, "encoding") { return Some(label); }
    }
    head.split("<meta").skip(1).find_map(|rest| value_of(rest.split('>').next()?, "charset"))
}

fn value_of(text: &str, key: &str) -> Option<String> {
    let rest = text[text.find(key)? + key.len()..].trim_start().strip_prefix('=')?;
    let label: String = rest.trim_start().trim_start_matches(['"', '\'']).chars()
        .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':')).take(40).collect();
    (!label.is_empty()).then_some(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "Café “naïve” – €5";
    const WINDOWS: &[u8] = b"Caf\xe9 \x93na\xefve\x94 \x96 \x805";

    fn joined(head: &str, body: &[u8]) -> Vec<u8> { [head.as_bytes(), body].concat() }

    #[test]
    fn honours_xml_declarations_and_meta_charsets() {
        for head in [
            r#"<?xml version="1.0" encoding="windows-1252"?>"#,
            "<?xml version='1.0' encoding = 'ISO-8859-1' ?>",
            r#"<html><head><meta charset="Windows-1252"/>"#,
            r#"<html><head><meta name="a" content="b"/><meta http-equiv="Content-Type" content="text/html; charset=iso-8859-1"/>"#,
        ] {
            assert_eq!(decode_text(joined(head, WINDOWS), "c").unwrap(), format!("{head}{TEXT}"));
        }
        // The XML declaration comes first when the two disagree.
        let head = r#"<?xml version="1.0" encoding="utf-8"?><meta charset="windows-1252"/>"#;
        assert_eq!(decode_text(joined(head, WINDOWS), "c").unwrap_err(), "invalid UTF-8 in c");
        let head = r#"<?xml version="1.0" encoding="Shift_JIS"?>"#;
        assert_eq!(decode_text(joined(head, WINDOWS), "c").unwrap_err(), "unsupported text encoding shift_jis in c");
        assert!(decode_text(WINDOWS.to_vec(), "c").is_err());
    }

    #[test]
    fn utf8_wins_over_an_outdated_declaration_and_drops_its_mark() {
        let text = format!(r#"<?xml version="1.0" encoding="ISO-8859-1"?>{TEXT}"#);
        assert_eq!(decode_text(text.clone().into_bytes(), "c").unwrap(), text);
        assert_eq!(decode_text(joined("\u{feff}", TEXT.as_bytes()), "c").unwrap(), TEXT);
        assert!(decode_text(joined("\u{feff}", WINDOWS), "c").is_err());
    }

    #[test]
    fn utf16_without_a_mark_needs_a_declared_byte_order() {
        for (label, little_endian, valid) in [("UTF-16LE", true, true), ("UTF-16BE", false, true),
            ("UTF-16LE", false, false), ("UTF-16", true, false)] {
            let text = format!(r#"<?xml version="1.0" encoding="{label}"?>{TEXT}"#);
            let bytes = text.encode_utf16().flat_map(|unit| if little_endian { unit.to_le_bytes() } else { unit.to_be_bytes() }).collect();
            assert_eq!(decode_text(bytes, "c").ok(), valid.then_some(text));
        }
    }
}
