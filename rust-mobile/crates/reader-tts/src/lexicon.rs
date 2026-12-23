//! Compact pronunciation dictionary.
//!
//! The Misaki dictionaries hold about 90,000 entries each. Parsed as a JSON
//! map they cost tens of megabytes in small allocations; here every entry
//! shares one string and lookups are a binary search over offsets.
use serde::de::{Deserialize, Deserializer, IgnoredAny, MapAccess, Visitor};
use std::{borrow::Cow, fmt};

#[derive(Default, Debug)]
pub struct Lexicon {
    /// Each entry's key bytes followed immediately by its value bytes.
    text: String,
    /// Sorted by key.
    entries: Vec<Entry>,
}

#[derive(Clone, Copy, Debug)]
struct Entry { start: u32, key: u16, value: u16 }

impl Lexicon {
    fn key(&self, entry: &Entry) -> &str {
        &self.text[entry.start as usize..][..entry.key as usize]
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        let index = self.entries.binary_search_by(|entry| self.key(entry).cmp(key)).ok()?;
        let entry = self.entries[index];
        Some(&self.text[entry.start as usize + entry.key as usize..][..entry.value as usize])
    }

    #[cfg(test)]
    fn len(&self) -> usize { self.entries.len() }

    fn push(&mut self, key: &str, value: &str) -> Result<(), &'static str> {
        const TOO_LARGE: &str = "pronunciation dictionary entry is too large";
        let entry = Entry {
            start: u32::try_from(self.text.len()).map_err(|_| TOO_LARGE)?,
            key: u16::try_from(key.len()).map_err(|_| TOO_LARGE)?,
            value: u16::try_from(value.len()).map_err(|_| TOO_LARGE)?,
        };
        self.text.push_str(key);
        self.text.push_str(value);
        self.entries.push(entry);
        Ok(())
    }

    /// Source files are already sorted; a duplicate key keeps its last value,
    /// matching a JSON map.
    fn finish(mut self) -> Self {
        let mut entries = std::mem::take(&mut self.entries);
        if !entries.windows(2).all(|pair| self.key(&pair[0]) < self.key(&pair[1])) {
            entries.sort_by(|a, b| self.key(a).cmp(self.key(b)));
            entries.reverse();
            entries.dedup_by(|a, b| self.key(a) == self.key(b));
            entries.reverse();
        }
        entries.shrink_to_fit();
        self.text.shrink_to_fit();
        self.entries = entries;
        self
    }
}

/// Homographs list one pronunciation per part of speech; without a tagger the
/// explicit DEFAULT is used.
struct Pronunciation<'a>(Cow<'a, str>);

impl<'de> Deserialize<'de> for Pronunciation<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Either;
        impl<'de> Visitor<'de> for Either {
            type Value = Pronunciation<'de>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("a pronunciation") }
            fn visit_borrowed_str<E>(self, value: &'de str) -> Result<Self::Value, E> { Ok(Pronunciation(value.into())) }
            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> { Ok(Pronunciation(value.to_owned().into())) }
            fn visit_unit<E>(self) -> Result<Self::Value, E> { Ok(Pronunciation("".into())) }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut default = None;
                while let Some(Key(tag)) = map.next_key()? {
                    if tag == "DEFAULT" { default = map.next_value::<Option<Key>>()?; }
                    else { map.next_value::<IgnoredAny>()?; }
                }
                Ok(Pronunciation(default.map_or("".into(), |Key(value)| value)))
            }
        }
        deserializer.deserialize_any(Either)
    }
}

/// A string borrowed from the input unless it contains escapes.
struct Key<'a>(Cow<'a, str>);
impl<'de> Deserialize<'de> for Key<'de> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Text;
        impl<'de> Visitor<'de> for Text {
            type Value = Key<'de>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("a string") }
            fn visit_borrowed_str<E>(self, value: &'de str) -> Result<Self::Value, E> { Ok(Key(value.into())) }
            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E> { Ok(Key(value.to_owned().into())) }
        }
        deserializer.deserialize_str(Text)
    }
}

impl<'de> Deserialize<'de> for Lexicon {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Entries;
        impl<'de> Visitor<'de> for Entries {
            type Value = Lexicon;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("a pronunciation dictionary") }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Lexicon, A::Error> {
                let mut lexicon = Lexicon::default();
                while let Some((Key(key), Pronunciation(value))) = map.next_entry()? {
                    lexicon.push(&key, &value).map_err(serde::de::Error::custom)?;
                }
                Ok(lexicon.finish())
            }
        }
        deserializer.deserialize_map(Entries)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_entry_and_defaults_homographs() {
        let lexicon: Lexicon = serde_json::from_str(
            r#"{"'em": "əm", "ABS": {"DEFAULT": "ˈæbz", "NOUN": null}, "odd": {"NOUN": "x"}, "read": "ɹˈid", "zoo": "zˈu"}"#).unwrap();
        assert_eq!(lexicon.len(), 5);
        assert_eq!(lexicon.get("'em"), Some("əm"));
        assert_eq!(lexicon.get("ABS"), Some("ˈæbz"));
        assert_eq!(lexicon.get("odd"), Some(""));
        assert_eq!(lexicon.get("read"), Some("ɹˈid"));
        assert_eq!(lexicon.get("zoo"), Some("zˈu"));
        assert_eq!(lexicon.get("rea"), None);
        assert_eq!(lexicon.get("zoos"), None);
        assert!(Lexicon::default().get("a").is_none());
    }

    #[test]
    fn unsorted_duplicate_and_escaped_input_matches_a_json_map() {
        let json = r#"{"b": "1", "a": "2", "b": "3", "tab\tbed": "x\"y"}"#;
        let lexicon: Lexicon = serde_json::from_str(json).unwrap();
        let map: std::collections::HashMap<String, String> = serde_json::from_str(json).unwrap();
        assert_eq!(lexicon.len(), map.len());
        for (key, value) in &map { assert_eq!(lexicon.get(key), Some(value.as_str())); }
        assert!(serde_json::from_str::<Lexicon>("[1]").is_err());
    }
}
