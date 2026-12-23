//! Convert the legacy PWA's exported ParsedBook JSON without changing IDs.
//! JS offsets are UTF-16 code units; the native document uses UTF-8 bytes.
use crate::{Book, Chapter, ChapterImage, FormattingSpan, Sentence, TocItem};
use serde_json::Value;

fn string<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}
fn required<'a>(v: &'a Value, key: &str) -> Result<&'a str, String> {
    string(v, key).ok_or_else(|| format!("missing {key}"))
}
fn byte_offset(text: &str, units: usize) -> Result<usize, String> {
    let mut n = 0;
    for (i, c) in text.char_indices() {
        if n == units {
            return Ok(i);
        }
        n += c.len_utf16();
        if n > units {
            return Err(format!("UTF-16 offset {units} splits a character"));
        }
    }
    if n == units {
        Ok(text.len())
    } else {
        Err(format!("UTF-16 offset {units} exceeds string length"))
    }
}
fn toc(value: &Value) -> Result<TocItem, String> {
    Ok(TocItem {
        id: required(value, "id")?.to_owned(),
        href: string(value, "href").unwrap_or("").to_owned(),
        label: string(value, "label").unwrap_or("").to_owned(),
        subitems: value
            .get("subitems")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(toc).collect())
            .transpose()?
            .unwrap_or_default(),
    })
}
/// Import a decompressed legacy `ParsedBook` export. Sentence IDs, chapter IDs,
/// and book IDs are retained so progress can be migrated separately.
pub fn import_web_book_json(input: &str) -> Result<Book, String> {
    let v: Value = serde_json::from_str(input).map_err(|e| format!("invalid book JSON: {e}"))?;
    let chapters = v
        .get("chapters")
        .and_then(Value::as_array)
        .ok_or("missing chapters")?
        .iter()
        .map(chapter)
        .collect::<Result<Vec<_>, _>>()?;
    let navigation = crate::navigation::Navigation::new(&chapters, &[], &[], "");
    Ok(Book {
        navigation,
        unreadable_chapters: 0,
        id: required(&v, "id")?.into(),
        title: string(&v, "title").unwrap_or("Unknown Title").into(),
        author: string(&v, "author").unwrap_or("Unknown Author").into(),
        cover: string(&v, "cover").map(str::to_owned),
        chapters,
        toc: v
            .get("toc")
            .and_then(Value::as_array)
            .map(|a| a.iter().map(toc).collect())
            .transpose()?
            .unwrap_or_default(),
    })
}
fn chapter(v: &Value) -> Result<Chapter, String> {
    let id = required(v, "id")?.to_string();
    let title = string(v, "title").unwrap_or("").to_string();
    let plain = string(v, "plainText").unwrap_or("").to_string();
    let spoken = format!("{title}.\n\n{plain}");
    let mut previous = 0usize;
    let mut sentences = Vec::new();
    for s in v
        .get("sentences")
        .and_then(Value::as_array)
        .ok_or("missing sentences")?
    {
        let text = required(s, "text")?.to_string();
        let original = s
            .get("startIndex")
            .and_then(Value::as_u64)
            .and_then(|i| byte_offset(&spoken, i as usize).ok());
        let start = original
            .filter(|&i| {
                i >= previous && spoken.get(i..).is_some_and(|tail| tail.starts_with(&text))
            })
            .or_else(|| {
                spoken
                    .get(previous..)
                    .and_then(|tail| tail.find(&text).map(|i| previous + i))
            })
            .ok_or_else(|| {
                format!(
                    "sentence {} cannot be located in chapter text",
                    string(s, "id").unwrap_or("?")
                )
            })?;
        let end = start + text.len();
        previous = end;
        let formatting = s
            .get("formatting")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .map(|f| {
                        let start = f
                            .get("startIndex")
                            .and_then(Value::as_u64)
                            .ok_or("missing formatting start")?
                            as usize;
                        let end = f
                            .get("endIndex")
                            .and_then(Value::as_u64)
                            .ok_or("missing formatting end")?
                            as usize;
                        let start = byte_offset(&text, start)?;
                        let end = byte_offset(&text, end)?;
                        if start >= end {
                            return Err::<FormattingSpan, String>(
                                "empty or reversed formatting range".into(),
                            );
                        }
                        Ok(FormattingSpan {
                            start_index: start,
                            end_index: end,
                            kind: required(f, "type")?.into(),
                        })
                    })
                    .collect()
            })
            .transpose()?
            .unwrap_or_default();
        // An export keeps no markup, so only plain text can show what to skip.
        let (marks, mut silent) = crate::notes::plain_text(&text, Vec::new());
        let mut formatting: Vec<FormattingSpan> = formatting;
        formatting.extend(marks.iter().map(|mark| FormattingSpan { start_index: mark.range.start, end_index: mark.range.end, kind: crate::notes::MARKER.into() }));
        silent.extend(marks.into_iter().map(|mark| mark.range));
        let spoken = crate::notes::narration(&text, &silent);
        sentences.push(Sentence {
            id: required(s, "id")?.into(),
            chapter_id: string(s, "chapterId").unwrap_or(&id).into(),
            text,
            start_index: start,
            end_index: end,
            formatting,
            block_type: string(s, "blockType").map(str::to_owned),
            block_level: s
                .get("blockLevel")
                .and_then(Value::as_u64)
                .and_then(|n| u8::try_from(n).ok()),
            is_block_start: s
                .get("isBlockStart")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            is_block_end: s
                .get("isBlockEnd")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            spoken,
        });
    }
    let images = v
        .get("images")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .map(|i| {
                    let index =
                        i.get("sentenceIndex").and_then(Value::as_u64).unwrap_or(0) as usize;
                    if index > sentences.len() {
                        return Err::<ChapterImage, String>(
                            "image sentence index exceeds chapter".into(),
                        );
                    }
                    Ok(ChapterImage {
                        id: required(i, "id")?.into(),
                        src: required(i, "src")?.into(),
                        alt: string(i, "alt").unwrap_or("").into(),
                        sentence_index: index,
                    })
                })
                .collect()
        })
        .transpose()?
        .unwrap_or_default();
    Ok(Chapter {
        id,
        href: string(v, "href").unwrap_or("").into(),
        title,
        content: string(v, "content").unwrap_or("").into(),
        plain_text: plain,
        sentences,
        images,
        linear: v.get("linear").and_then(Value::as_bool).unwrap_or(true),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preserves_ids_and_converts_unicode_offsets() {
        let input = r#"{"id":"book1","title":"One","author":"A","chapters":[{"id":"c1","title":"Intro","plainText":"Hi 🐈 cat.","sentences":[{"id":"c1-s0","chapterId":"c1","text":"Intro.","startIndex":0},{"id":"c1-s1","chapterId":"c1","text":"Hi 🐈 cat.","startIndex":8,"formatting":[{"startIndex":6,"endIndex":9,"type":"bold"}]}]}]}"#;
        let book = import_web_book_json(input).unwrap();
        let ch = &book.chapters[0];
        assert!(ch.linear); // legacy web backups omit the field
        let s = &ch.sentences[1];
        assert_eq!(book.id, "book1");
        assert_eq!(s.id, "c1-s1");
        let spoken = format!("{}.\n\n{}", ch.title, ch.plain_text);
        assert_eq!(&spoken[s.start_index..s.end_index], "Hi 🐈 cat.");
        let span = &s.formatting[0];
        assert_eq!(&s.text[span.start_index..span.end_index], "cat");
        let mut updated: serde_json::Value = serde_json::from_str(input).unwrap();
        updated["chapters"][0]["linear"] = false.into();
        assert!(!import_web_book_json(&updated.to_string()).unwrap().chapters[0].linear);
    }
    #[test]
    fn rejects_split_surrogate_pair() {
        assert!(byte_offset("🐈", 1).is_err())
    }
    #[test]
    fn recovers_stale_sentence_offsets_after_split() {
        let input = r#"{"id":"b","chapters":[{"id":"c","title":"Intro","plainText":"First. Next.","sentences":[{"id":"old-id","text":"Next.","startIndex":9}]}]}"#;
        let b = import_web_book_json(input).unwrap();
        assert_eq!(b.chapters[0].sentences[0].id, "old-id");
        assert_eq!(b.chapters[0].sentences[0].start_index, 15);
    }
}
