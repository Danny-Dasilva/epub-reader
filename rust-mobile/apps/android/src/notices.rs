//! Licenses of the software, voices and fonts in the app, shown under About.

pub struct Notice {
    pub name: &'static str,
    pub license: &'static str,
    /// Texts are long; the reader shows one component at a time.
    pub texts: &'static [&'static str],
}

macro_rules! license { ($name:literal) => { include_str!(concat!("../gradle/app/src/main/assets/licenses/", $name)) }; }

const APACHE: &str = license!("GPUI-APACHE-2.0.txt");
const MIT: &str = license!("ONNX-Runtime-MIT.txt");

pub const NOTICES: &[Notice] = &[
    Notice { name: "eSpeak NG", license: "GPL 3.0 or later", texts: &[
        "Pronounces words that the voices' own dictionaries lack. Source code: https://github.com/espeak-ng/espeak-ng",
        license!("GPL-3.0.txt")] },
    Notice { name: "Mesm voices", license: "Apache 2.0", texts: &[license!("Mesm-NOTICE.txt"), APACHE] },
    Notice { name: "Paradee voices", license: "Apache 2.0", texts: &[
        "Paradee-8M v1.3 by Sahil Mahendrakar, and misaki by hexgrad.", APACHE] },
    Notice { name: "Kale voices", license: "Apache 2.0", texts: &[license!("Kale-NOTICES.txt"), APACHE] },
    Notice { name: "Sky voice", license: "Apache 2.0", texts: &[license!("Sky-NOTICES.txt"), APACHE] },
    Notice { name: "Phonon voice", license: "Apache 2.0", texts: &["Phonon-31m-en by Gradium.", APACHE] },
    Notice { name: "Leokani voice", license: "CC BY-NC 4.0", texts: &[license!("Leokani-CC-BY-NC-4.0.txt")] },
    Notice { name: "GPUI", license: "Apache 2.0", texts: &[APACHE] },
    Notice { name: "ONNX Runtime", license: "MIT", texts: &[MIT] },
    Notice { name: "AndroidX Media3", license: "Apache 2.0", texts: &["Copyright The Android Open Source Project.", APACHE] },
    Notice { name: "Literata", license: "SIL Open Font License", texts: &[license!("Literata-OFL.txt")] },
    Notice { name: "Crimson Pro", license: "SIL Open Font License", texts: &[license!("CrimsonPro-OFL.txt")] },
    Notice { name: "DM Sans", license: "SIL Open Font License", texts: &[license!("DMSans-OFL.txt")] },
    Notice { name: "Noto Naskh Arabic", license: "SIL Open Font License", texts: &[license!("NotoNaskhArabic-OFL.txt")] },
    Notice { name: "Rust libraries", license: "MIT, Apache 2.0 and others", texts: &[license!("rust-crates.txt")] },
];

/// Paragraphs with their hard line breaks removed, so that text fits a phone.
/// Indented and list lines keep their own line.
pub fn paragraphs(text: &str) -> Vec<String> {
    let mut paragraphs = Vec::new();
    let mut current = String::new();
    let mut finish = |current: &mut String| if !current.is_empty() { paragraphs.push(std::mem::take(current)); };
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.chars().all(|c| "-=`".contains(c)) { finish(&mut current); continue; }
        let own_line = trimmed.starts_with("- ") || trimmed.starts_with('#') || trimmed.ends_with(')') && line.contains(" (");
        if own_line { finish(&mut current); }
        if !current.is_empty() { current.push(' '); }
        current.push_str(trimmed.trim_start_matches('#').trim_start());
    }
    finish(&mut current);
    paragraphs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_component_has_its_text() {
        for notice in NOTICES {
            assert!(!notice.texts.is_empty() && notice.texts.iter().all(|text| !text.trim().is_empty()), "{}", notice.name);
        }
        assert!(NOTICES[0].texts[1].contains("GNU GENERAL PUBLIC LICENSE"));
    }

    #[test]
    fn joins_wrapped_lines_and_keeps_lists() {
        assert_eq!(paragraphs("One\nline.\n\n---\n- a\n- b\n  more\n# Head\n"),
            ["One line.", "- a", "- b more", "Head"]);
        let crates = paragraphs("a 1.0 (MIT)\n  Copyright A\nb 2.0 (MIT OR Apache-2.0)\n");
        assert_eq!(crates, ["a 1.0 (MIT) Copyright A", "b 2.0 (MIT OR Apache-2.0)"]);
    }
}
