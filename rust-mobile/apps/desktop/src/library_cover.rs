//! Bounded background extraction and downsampling for library cards.
use base64::{engine::general_purpose::STANDARD, Engine};
use reader_library::{BookEntry, BookFormat, Library};
use std::io::Cursor;

const MAX_INPUT: usize = 5 * 1024 * 1024;

pub(crate) fn thumbnail(data_url: &str) -> Option<Vec<u8>> {
    let (header, encoded) = data_url.split_once(',')?;
    if !header.starts_with("data:image/") || !header.ends_with(";base64") || encoded.len() > MAX_INPUT * 4 / 3 + 8 { return None; }
    let bytes = STANDARD.decode(encoded).ok()?;
    if bytes.len() > MAX_INPUT { return None; }
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    limits.max_alloc = Some(64 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?.thumbnail(360, 540).to_rgb8();
    let mut output = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut output, 80).encode_image(&image).ok()?;
    (output.len() <= 128 * 1024).then_some(output)
}

pub fn load(library: &Library, entry: &BookEntry) -> Option<Vec<u8>> {
    if let Some(cached) = library.read_cover_thumbnail(&entry.id).ok().flatten() {
        let dimensions = image::ImageReader::new(Cursor::new(&cached)).with_guessed_format().ok()
            .and_then(|reader| reader.into_dimensions().ok());
        if dimensions.is_some_and(|(width, height)| width > 0 && height > 0 && width <= 360 && height <= 540) {
            return Some(cached);
        }
    }
    let data_url = match entry.format {
        BookFormat::Epub => reader_epub::extract_cover_from_reader(library.open_book_for_background_read(&entry.id).ok()?).ok().flatten(),
        BookFormat::ParsedJson => {
            let bytes = library.read_book_bounded(&entry.id, 8 * 1024 * 1024).ok()?;
            serde_json::from_slice::<serde_json::Value>(&bytes).ok()?.get("cover")?.as_str().map(str::to_owned)
        }
    }?;
    let bytes = thumbnail(&data_url)?;
    let _ = library.store_cover_thumbnail(&entry.id, &bytes);
    Some(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn creates_small_jpeg_and_rejects_invalid_or_oversized_input() {
        let image = image::RgbImage::from_pixel(800, 1200, image::Rgb([100, 80, 40]));
        let mut png = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgb8(image).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let url = format!("data:image/png;base64,{}", STANDARD.encode(png.into_inner()));
        let bytes = thumbnail(&url).unwrap();
        assert!(bytes.starts_with(&[0xff, 0xd8, 0xff]));
        let result = image::load_from_memory(&bytes).unwrap();
        assert!(result.width() <= 360 && result.height() <= 540);
        assert!(thumbnail("data:image/png;base64,invalid").is_none());
        assert!(thumbnail(&format!("data:image/png;base64,{}", "A".repeat(MAX_INPUT * 2))).is_none());
    }
}
