//! Shared Paradee text normalization and source mapping for native and web readers.
use crate::spoken_forms as forms;
use std::error::Error;
use unicode_categories::UnicodeCategories;
use unicode_normalization_alignments::UnicodeNormalization;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Punctuation-only EPUB segments stay on the chapter timeline, with no speech
/// or word marks. Symbols that the frontend reads aloud still count as speech.
pub fn is_nonverbal(text: &str) -> bool {
    text.chars().all(|c| !c.is_alphanumeric() && !matches!(c, '©' | '&' | '+' | '/' | '%' | '$' | '£' | '€' | '¥'))
}

/// Normalize common book typography, numbers, units and symbols into words and
/// the punctuation the pronunciation frontend accepts. Marks that carry no
/// spoken content (trademark signs, footnote superscripts, ornaments) become
/// nothing or a word break; they must never make a sentence unreadable.
pub(crate) fn normalize_text(text: &str) -> Result<String> {
    Ok(normalize_mapped(text)?.0)
}

/// Normalized text, with the source position reached at each output position.
/// Entries are `(output byte, source byte)`, ordered in both; text produced
/// between two entries came from the source between them.
pub(crate) fn normalize_mapped(text: &str) -> Result<(String, Vec<(usize, usize)>)> {
    let mut chars = Vec::with_capacity(text.len());
    // Source byte at which each of `chars` starts.
    let mut starts = Vec::with_capacity(text.len() + 1);
    if text.is_ascii() {
        chars.extend(text.chars());
        starts.extend(0..text.len());
    } else {
        let mut source = text.chars();
        for (c, change) in text.nfc() {
            let start = text.len() - source.as_str().len();
            // One source character, plus any composed into it; a positive
            // change is an insertion that consumes none.
            if change <= 0 { source.nth(change.unsigned_abs()); }
            let c = match c {
                // Invisible formatting must not split or reject a word.
                '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}' => continue,
                '₀'..='₉' => char::from_digit(c as u32 - '₀' as u32, 10).unwrap_or(c),
                _ => c,
            };
            chars.push(c);
            starts.push(start);
        }
    }
    starts.push(text.len());
    let digit = |at: usize| chars.get(at).is_some_and(char::is_ascii_digit);
    let alphabetic = |at: usize| chars.get(at).is_some_and(|c| c.is_alphabetic());
    let alphanumeric = |at: usize| chars.get(at).is_some_and(|c| c.is_alphanumeric());
    let mut out = String::with_capacity(text.len());
    let mut steps = Vec::with_capacity(chars.len() + 1);
    let mut i = 0;
    while i < chars.len() {
        steps.push((out.len(), starts[i]));
        let c = chars[i];
        let previous = i.checked_sub(1).map(|at| chars[at]);
        if c.is_ascii_alphabetic() && !previous.is_some_and(|c| c.is_alphanumeric() || matches!(c, '\'' | '’')) {
            if let Some((spoken, next)) = forms::word(&chars, i) {
                out.push_str(&spoken);
                i = next;
                continue;
            }
        }
        if c.is_ascii_uppercase() && !previous.is_some_and(char::is_alphanumeric) {
            if let Some((spoken, next)) = serial_code(&chars, i) {
                out.push_str(&spoken);
                i = next;
                continue;
            }
        }
        if c.is_ascii_digit() {
            if previous.is_some_and(char::is_alphabetic) {
                out.push(' ');
            } else if let Some((spoken, next)) = forms::digit_groups(&chars, i).or_else(|| forms::fraction(&chars, i)) {
                out.push_str(&spoken);
                i = next;
                continue;
            }
            let start = i;
            while digit(i) { i += 1; }
            let mut digits: String = chars[start..i].iter().collect();
            if let Some((spoken, next)) = clock_time(&chars, start, i) {
                out.push_str(&spoken);
                i = next;
                if alphabetic(i) { i = push_suffix(&mut out, &chars, i, &digits); }
                continue;
            }
            if let Some((spoken, next)) = forms::feet_and_inches(&chars, i, &digits) {
                out.push_str(&spoken);
                i = next;
                continue;
            }
            let plain_four = digits.len() == 4 && !(chars.get(i) == Some(&',') && digit(i + 1));
            i = extend_thousands(&chars, start, i, &mut digits);
            // Decades read as years: "1990s" -> "nineteen nineties".
            if plain_four && chars.get(i) == Some(&'s') && !alphanumeric(i + 1) {
                if let Some(year) = digits.parse().ok().filter(|n: &u64| n % 10 == 0).and_then(english_year) {
                    out.push_str(&plural_number_word(&year));
                    i += 1;
                    continue;
                }
            }
            if let Some((spoken, next)) = ordinal_suffix(&chars, i, &digits) {
                out.push_str(&spoken);
                i = next;
                if alphanumeric(i) { out.push(' '); }
                continue;
            }
            // A bare four-digit number in the usual year range is read as a
            // year ("1969" -> "nineteen sixty nine"); decimals keep the
            // cardinal reading.
            let decimal = chars.get(i) == Some(&'.') && digit(i + 1);
            let year = (plain_four && !decimal && !alphabetic(i) && !matches!(chars.get(i), Some('%' | '°')))
                .then(|| digits.parse().ok().and_then(english_year)).flatten();
            let mut spoken = year.unwrap_or_else(|| cardinal(&digits));
            if decimal {
                i += 1;
                let start = i;
                while digit(i) { i += 1; }
                spoken = format!("{spoken} point {}", spell_digits(&chars[start..i]));
                // Versions, sections and network addresses.
                while chars.get(i) == Some(&'.') && digit(i + 1) {
                    let start = i + 1;
                    i = start;
                    while digit(i) { i += 1; }
                    spoken = format!("{spoken} point {}", cardinal(&chars[start..i].iter().collect::<String>()));
                }
            }
            // "the '90s", "two 747s".
            if chars.get(i) == Some(&'s') && !alphanumeric(i + 1) {
                spoken = plural_number_word(&spoken);
                i += 1;
            }
            out.push_str(&spoken);
            if alphabetic(i) {
                let amount = if decimal { "" } else { digits.as_str() };
                i = push_suffix(&mut out, &chars, i, amount);
            }
            continue;
        }
        if let Some((spoken, next)) = currency(&chars, i)? {
            if previous.is_some_and(char::is_alphanumeric) { out.push(' '); }
            out.push_str(&spoken);
            i = next;
            if alphabetic(i) { i = push_suffix(&mut out, &chars, i, ""); }
            continue;
        }
        let after_digit = previous.is_some_and(|c| c.is_ascii_digit());
        if matches!(c, '⁻' | '⁰' | '¹' | '²' | '³' | '⁴'..='⁹') {
            if let Some((spoken, next)) = (c != '⁻').then(|| forms::fraction(&chars, i)).flatten().or_else(|| forms::power(&chars, i)) {
                out.push_str(&spoken);
                if alphanumeric(next) { out.push(' '); }
                i = next;
                continue;
            }
        }
        if let Some(spoken) = (!c.is_ascii()).then(|| forms::sign(c, previous, chars.get(i + 1).copied())).flatten() {
            out.push_str(spoken);
            i += 1;
            continue;
        }
        match c {
            '–' | '-' | '‑' if forms::is_range(&chars, i) => out.push_str(" to "),
            '.' if digit(i + 1) && !previous.is_some_and(|c| c.is_alphanumeric() || c == '.') => {
                let start = i + 1;
                i = start;
                while digit(i) { i += 1; }
                out.push_str("point ");
                out.push_str(&spell_digits(&chars[start..i]));
                if alphabetic(i) { i = push_suffix(&mut out, &chars, i, ""); }
                continue;
            }
            '.' if forms::is_address_dot(&chars, i) => out.push_str(" dot "),
            // "and/or", "24/7" and "he/she" are read without naming the sign.
            '/' | '⁄' if previous.is_some_and(char::is_alphanumeric) && alphanumeric(i + 1) => out.push(' '),
            '’' | '‘' | '‛' | '`' | '´' | 'ʼ' | 'ʻ' | '＇' => out.push('\''),
            '“' | '”' | '„' | '‟' | '«' | '»' => out.push('"'),
            '−' if digit(i + 1) && !previous.is_some_and(char::is_alphanumeric) => out.push_str(" minus "),
            '–' | '‑' | '-' | '‐' | '‒' | '−' => out.push(' '),
            '—' | '―' => out.push_str(" — "),
            '©' => out.push_str(" copyright "),
            '$' => out.push_str(" dollar "),
            '£' => out.push_str(" pound "),
            '€' => out.push_str(" euro "),
            '¥' => out.push_str(" yen "),
            '&' => out.push_str(" and "),
            '+' => out.push_str(" plus "),
            '/' => out.push_str(" slash "),
            '%' => out.push_str(" percent"),
            '‰' => out.push_str(" per thousand"),
            '@' => out.push_str(" at "),
            '#' | '№' if digit(i + 1) => out.push_str(" number "),
            // A run of these is an ornamental rule, not an equation.
            '=' if previous != Some('=') && chars.get(i + 1) != Some(&'=') => out.push_str(" equals "),
            '±' => out.push_str(" plus or minus "),
            '×' => out.push_str(" times "),
            '÷' => out.push_str(" divided by "),
            '§' => out.push_str(" section "),
            '¢' => out.push_str(" cents"),
            '>' if after_digit || digit(i + 1) => out.push_str(" greater than "),
            '<' if after_digit || digit(i + 1) => out.push_str(" less than "),
            '~' if digit(i + 1) => out.push_str(" about "),
            '°' => {
                out.push_str(" degrees");
                let scale = match chars.get(i + 1) { Some('C') => " Celsius", Some('F') => " Fahrenheit", _ => "" };
                if !scale.is_empty() && !alphanumeric(i + 2) { out.push_str(scale); i += 1; }
                if alphanumeric(i + 1) { out.push(' '); }
            }
            '½' | '⅓' | '⅔' | '¼' | '¾' | '⅛' | '⅜' | '⅝' | '⅞' => {
                if after_digit { out.push_str(" and "); }
                out.push_str(match c {
                    '½' => "one half", '⅓' => "one third", '⅔' => "two thirds", '¼' => "one quarter",
                    '¾' => "three quarters", '⅛' => "one eighth", '⅜' => "three eighths",
                    '⅝' => "five eighths", _ => "seven eighths",
                });
                if alphanumeric(i + 1) { out.push(' '); }
            }
            // "m²" is a unit; other superscripts are footnote markers.
            '²' | '³' if previous == Some('m') && !i.checked_sub(3).is_some_and(|at| chars[at].is_alphabetic()) =>
                out.push_str(if c == '²' { " squared" } else { " cubed" }),
            'ﬀ' => out.push_str("ff"),
            'ﬁ' => out.push_str("fi"),
            'ﬂ' => out.push_str("fl"),
            'ﬃ' => out.push_str("ffi"),
            'ﬄ' => out.push_str("ffl"),
            // A raised dot separates titles, or marks syllables inside a word.
            '·' if alphabetic(i + 1) && previous.is_some_and(char::is_alphabetic) => (),
            '·' => out.push(','),
            '\'' | '"' | '.' | ',' | '!' | '?' | ':' | ';' | '…' | '(' | ')' | '[' | ']' => out.push(c),
            // A silent note marker leaves a gap: "word   , next".
            _ if c.is_whitespace() && chars.get(i + 1).is_some_and(|c| c.is_whitespace()) && chars[i..].iter().find(|c| !c.is_whitespace())
                .is_some_and(|next| matches!(next, ',' | '.' | ';' | ':' | '!' | '?')) && previous.is_some_and(|c| !c.is_whitespace()) => {
                while chars.get(i + 1).is_some_and(|c| c.is_whitespace()) { i += 1; }
            }
            _ if c.is_alphabetic() || c.is_whitespace() => out.push(c),
            // Trademark signs, superscript references and combining marks
            // attach to the preceding word; everything else is a word break.
            '™' | '®' | '℠' | '†' | '‡' | '′' | '″' => (),
            _ if c.is_numeric() || c.is_mark() => (),
            _ => out.push(' '),
        }
        i += 1;
    }
    steps.push((out.len(), text.len()));
    Ok((out, steps))
}

/// Append complete ",ddd" groups to `digits` and return the index after them.
/// Anything else after the comma starts a separate number.
fn extend_thousands(chars: &[char], start: usize, mut i: usize, digits: &mut String) -> usize {
    if i - start > 3 { return i; }
    while chars.get(i) == Some(&',') {
        let group = i + 1;
        let end = group + chars[group..].iter().take_while(|c| c.is_ascii_digit()).count();
        if end - group != 3 { break; }
        digits.extend(&chars[group..end]);
        i = end;
    }
    i
}

/// The dictionary's "a" is the article; "eh" is how it lists the letter's name.
pub(crate) fn letter_name(letter: char) -> String {
    if letter.eq_ignore_ascii_case(&'a') { "eh".into() } else { letter.to_ascii_uppercase().to_string() }
}

fn spell_digits(digits: &[char]) -> String {
    digits.iter().map(|c| digit_word(*c)).collect::<Vec<_>>().join(" ")
}

/// Leading zeros and numbers beyond the scale words are read digit by digit.
pub(crate) fn cardinal(digits: &str) -> String {
    (digits.len() == 1 || !digits.starts_with('0')).then(|| digits.parse().ok().and_then(|n| english_integer(n).ok())).flatten()
        .unwrap_or_else(|| spell_digits(&digits.chars().collect::<Vec<_>>()))
}

/// "10:30" -> "ten thirty", "9:05" -> "nine oh five", "10:00" -> "ten".
fn clock_time(chars: &[char], start: usize, colon: usize) -> Option<(String, usize)> {
    let end = colon + 3;
    if colon - start > 2 || chars.get(colon) != Some(&':') || start > 0 && matches!(chars[start - 1], ':' | '.')
        || chars.get(end).is_some_and(|c| c.is_ascii_digit())
        || chars.get(end) == Some(&':') && chars.get(end + 1).is_some_and(char::is_ascii_digit)
    { return None; }
    let minute = chars.get(colon + 1..end)?;
    if !minute.iter().all(char::is_ascii_digit) { return None; }
    let number = |part: &[char]| part.iter().collect::<String>().parse::<u64>().ok();
    let (hour, minutes) = (number(&chars[start..colon])?, number(minute)?);
    if hour > 24 || minutes > 59 { return None; }
    let hour_word = english_integer(hour).ok()?;
    let spoken = match minutes {
        0 if hour > 12 => format!("{hour_word} hundred"),
        0 => hour_word,
        1..=9 => format!("{hour_word} oh {}", english_integer(minutes).ok()?),
        _ => format!("{hour_word} {}", english_integer(minutes).ok()?),
    };
    Some((spoken, end))
}

/// Read an uppercase code that contains digits character by character:
/// "BN20197F" -> "B N two zero one nine seven F". Short digit groups stay
/// numbers ("B52" -> "B fifty two").
fn serial_code(chars: &[char], start: usize) -> Option<(String, usize)> {
    let end = start + chars[start..].iter().take_while(|c| c.is_alphanumeric()).count();
    let token = &chars[start..end];
    if !token.iter().any(char::is_ascii_digit) || !token.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        return None;
    }
    // A long letter run is a word ("COVID19"), not an identifier.
    if token.split(char::is_ascii_digit).any(|letters| letters.len() > 4) { return None; }
    let mut parts = Vec::new();
    let mut i = 0;
    while i < token.len() {
        if token[i].is_ascii_uppercase() { parts.push(letter_name(token[i])); i += 1; continue; }
        let run = token[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        let digits: String = token[i..i + run].iter().collect();
        parts.push(if run <= 2 { cardinal(&digits) } else { spell_digits(&token[i..i + run]) });
        i += run;
    }
    Some((parts.join(" "), end))
}

/// "21st", "3rd" and the older "2ndly". A mismatched suffix ("12nd") is still
/// an ordinal to a reader.
fn ordinal_suffix(chars: &[char], at: usize, digits: &str) -> Option<(String, usize)> {
    let run: String = chars[at.min(chars.len())..].iter().take_while(|c| c.is_alphabetic()).take(5)
        .map(char::to_ascii_lowercase).collect();
    let (suffix, adverb) = run.strip_suffix("ly").map_or((run.as_str(), ""), |suffix| (suffix, "ly"));
    if !matches!(suffix, "st" | "nd" | "rd" | "th") { return None; }
    let ordinal = english_ordinal(digits.parse().ok()?).ok()?;
    Some((ordinal + adverb, at + run.len()))
}

/// Read letters attached to a number: units, plurals, dimensions or a code.
/// Returns the index after them. `amount` selects a singular unit when "1".
fn push_suffix(out: &mut String, chars: &[char], at: usize, amount: &str) -> usize {
    let end = at + chars[at..].iter().take_while(|c| c.is_alphabetic()).count();
    let run: String = chars[at..end].iter().collect();
    let next_digit = chars.get(end).is_some_and(char::is_ascii_digit);
    let unit = match run.as_str() {
        "x" | "X" => if next_digit { "by" } else { "times" },
        "mm" => "millimeters", "cm" => "centimeters", "m" => "meters", "km" => "kilometers",
        "g" => "grams", "mg" => "milligrams", "kg" | "kgs" => "kilograms", "ml" | "mL" => "milliliters",
        "in" => "inches", "ft" => "feet", "yds" | "yd" => "yards", "lb" | "lbs" => "pounds", "oz" => "ounces",
        "mph" => "miles per hour", "kph" | "kmh" => "kilometers per hour",
        "Hz" | "hz" => "hertz", "kHz" => "kilohertz", "MHz" => "megahertz", "GHz" => "gigahertz",
        "KB" | "kB" => "kilobytes", "MB" => "megabytes", "GB" => "gigabytes", "TB" => "terabytes",
        "k" => "thousand", "bn" => "billion",
        "am" | "AM" => "eh M", "pm" | "PM" => "P M",
        "sec" | "secs" => "seconds", "min" | "mins" => "minutes", "hr" | "hrs" => "hours",
        _ => "",
    };
    out.push(' ');
    if unit == "feet" && amount == "1" { out.push_str("foot"); }
    else if unit == "inches" && amount == "1" { out.push_str("inch"); }
    else if !unit.is_empty() {
        let countable = unit.ends_with('s') && !unit.contains(' ') && unit != "times";
        out.push_str(if amount == "1" && countable { unit.trim_end_matches('s') } else { unit });
    } else if run.chars().count() <= 3 && run.is_ascii() {
        // An unrecognized short suffix is a label ("1L", "42b").
        out.push_str(&run.chars().map(letter_name).collect::<Vec<_>>().join(" "));
    } else { out.push_str(&run); }
    if next_digit { out.push(' '); }
    end
}

/// Map the English words sent to this voice's frontend back to the EPUB.
/// A numeric expansion shares one source range until its last spoken word.
pub fn spoken_words(text: &str) -> Result<Vec<crate::transcript::SpokenWord>> {
    use crate::transcript::{SpokenWord, lexical_spans};

    fn english_words(text: &str) -> Result<Vec<String>> {
        use std::borrow::Cow;
        let printable = if text.is_ascii() {
            Cow::Borrowed(text)
        } else {
            let mut folded = String::with_capacity(text.len());
            for (c, _) in text.nfd() {
                if c.is_mark() { continue; }
                // Letters without a canonical decomposition, as the aligner's
                // English alphabet would hear them.
                match c {
                    'æ' | 'Æ' => folded.push_str("ae"),
                    'œ' | 'Œ' => folded.push_str("oe"),
                    'ø' | 'Ø' => folded.push('o'),
                    'ß' => folded.push_str("ss"),
                    'ł' | 'Ł' => folded.push('l'),
                    'đ' | 'Đ' | 'ð' | 'Ð' => folded.push('d'),
                    'þ' | 'Þ' => folded.push_str("th"),
                    'ı' => folded.push('i'),
                    c if c.is_alphabetic() && !c.is_ascii() =>
                        return Err("English word alignment cannot represent this text".into()),
                    c => folded.push(c),
                }
            }
            Cow::Owned(folded)
        };
        Ok(printable.split(|c: char| !c.is_ascii_alphabetic() && c != '\'')
            .map(|token| token.trim_matches('\''))
            .filter(|token| !token.is_empty())
            .map(str::to_ascii_lowercase)
            .collect())
    }

    if is_nonverbal(text) { return Ok(Vec::new()); }
    let expected = english_words(&normalize_text(text)?)?;
    let mut mapped = Vec::with_capacity(expected.len());
    let mut remaining = text;
    for fragment in text.split_whitespace() {
        let skip = remaining.len() - remaining.trim_start().len();
        let start = text.len() - remaining.len() + skip;
        remaining = &remaining[skip + fragment.len()..];
        let full = english_words(&normalize_text(fragment)?)?;
        let mut precise = Vec::new();
        for local in lexical_spans(fragment) {
            let Ok(words) = normalize_text(&fragment[local.clone()]).and_then(|s| english_words(&s)) else {
                precise.clear();
                break;
            };
            let source = start + local.start..start + local.end;
            precise.extend(words.into_iter().map(|spoken| SpokenWord { spoken, source: source.clone() }));
        }
        if precise.iter().map(|word| &word.spoken).eq(full.iter()) {
            mapped.extend(precise);
        } else {
            let source = start..start + fragment.len();
            mapped.extend(full.into_iter().map(|spoken| SpokenWord { spoken, source: source.clone() }));
        }
    }
    if !expected.is_empty() && !mapped.iter().map(|word| &word.spoken).eq(expected.iter()) {
        // Some readings depend on their neighbors, as in "Henry VIII". Follow
        // the record of where each part of the normalized text came from.
        mapped.clear();
        let (normalized, steps) = normalize_mapped(text)?;
        for piece in normalized.split_whitespace() {
            let start = piece.as_ptr() as usize - normalized.as_ptr() as usize;
            let first = steps.partition_point(|&(output, _)| output <= start).saturating_sub(1);
            let last = steps.partition_point(|&(output, _)| output < start + piece.len());
            let span = steps[first].1..steps[last].1;
            let inside = &text[span.clone()];
            let from = span.start + (inside.len() - inside.trim_start_matches(|c: char| !c.is_alphanumeric()).len());
            let to = span.end - (inside.len() - inside.trim_end_matches(|c: char| !c.is_alphanumeric()).len());
            let source = if from < to { from..to } else { span };
            mapped.extend(english_words(piece)?.into_iter().map(|spoken| SpokenWord { spoken, source: source.clone() }));
        }
    }
    if expected.is_empty() || !mapped.iter().map(|word| &word.spoken).eq(expected.iter()) {
        return Err("Paradee transcript does not match the synthesized phrase".into());
    }
    Ok(mapped)
}

/// English year reading for 1100–1999 and 2010–2099; other values keep the
/// cardinal reading ("2005" -> "two thousand five").
pub(crate) fn english_year(n: u64) -> Option<String> {
    if !(1100..=1999).contains(&n) && !(2010..=2099).contains(&n) { return None; }
    let (high, low) = (n / 100, n % 100);
    let high = english_integer(high).ok()?;
    Some(match low {
        0 => format!("{high} hundred"),
        1..=9 => format!("{high} oh {}", english_integer(low).ok()?),
        _ => format!("{high} {}", english_integer(low).ok()?),
    })
}

/// Pluralize the final word of a spoken number ("ninety" -> "nineties").
fn plural_number_word(words: &str) -> String {
    let (prefix, last) = words.rsplit_once(' ').map_or(("", words), |(a, b)| (a, b));
    let last = if let Some(stem) = last.strip_suffix('y') { format!("{stem}ies") }
        else if last.ends_with('x') { format!("{last}es") } else { format!("{last}s") };
    if prefix.is_empty() { last } else { format!("{prefix} {last}") }
}

/// Expand a currency amount starting at `at` ("$12.50", "£3", "€1,200",
/// "$2.5 million"). Returns the spoken words and the index after the amount,
/// or None when `at` is not a currency sign followed by a digit.
fn currency(chars: &[char], at: usize) -> Result<Option<(String, usize)>> {
    let (unit, units, sub, subs) = match chars[at] {
        '$' => ("dollar", "dollars", "cent", "cents"),
        '£' => ("pound", "pounds", "penny", "pence"),
        '€' => ("euro", "euros", "cent", "cents"),
        '¥' => ("yen", "yen", "sen", "sen"),
        _ => return Ok(None),
    };
    if !chars.get(at + 1).is_some_and(char::is_ascii_digit) { return Ok(None); }
    let mut i = at + 1;
    let mut whole = String::new();
    while i < chars.len() && chars[i].is_ascii_digit() { whole.push(chars[i]); i += 1; }
    i = extend_thousands(chars, at + 1, i, &mut whole);
    let mut fraction = String::new();
    if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
        let mut end = i + 1;
        while end < chars.len() && chars[end].is_ascii_digit() { end += 1; }
        fraction = chars[i + 1..end].iter().collect();
        i = end;
    }
    let Some(amount) = whole.parse::<u64>().ok().filter(|n| *n < 1_000_000_000_000_000) else {
        return Ok(Some((format!("{} {units}", cardinal(&whole)), i)));
    };
    // "$2.5 million" -> "two point five million dollars".
    let rest: String = chars[i..chars.len().min(i + 12)].iter().collect();
    for scale in ["thousand", "million", "billion", "trillion"] {
        let Some(after) = rest.strip_prefix(' ').and_then(|r| r.strip_prefix(scale)) else { continue };
        if after.chars().next().is_some_and(char::is_alphanumeric) { continue; }
        let mut spoken = english_integer(amount)?;
        if !fraction.is_empty() {
            spoken.push_str(" point ");
            spoken.push_str(&fraction.chars().map(digit_word).collect::<Vec<_>>().join(" "));
        }
        return Ok(Some((format!("{spoken} {scale} {units}"), i + 1 + scale.len())));
    }
    if let Some((scale, end)) = crate::spoken_forms::money_scale(chars, i) {
        let point = if fraction.is_empty() { String::new() } else { format!(" point {}", fraction.chars().map(digit_word).collect::<Vec<_>>().join(" ")) };
        return Ok(Some((format!("{}{point} {scale} {units}", english_integer(amount)?), end)));
    }
    let cents = match fraction.len() {
        0 => 0,
        2 => fraction.parse::<u64>().map_err(|_| "invalid cents")?,
        _ => {
            let mut spoken = english_integer(amount)?;
            spoken.push_str(" point ");
            spoken.push_str(&fraction.chars().map(digit_word).collect::<Vec<_>>().join(" "));
            return Ok(Some((format!("{spoken} {units}"), i)));
        }
    };
    let main = format!("{} {}", english_integer(amount)?, if amount == 1 { unit } else { units });
    let spoken = match (amount, cents) {
        (_, 0) => main,
        (0, _) => format!("{} {}", english_integer(cents)?, if cents == 1 { sub } else { subs }),
        _ => format!("{main} and {} {}", english_integer(cents)?, if cents == 1 { sub } else { subs }),
    };
    Ok(Some((spoken, i)))
}

pub(crate) fn english_ordinal(number: u64) -> Result<String> {
    let cardinal = english_integer(number)?;
    let (prefix, last) = cardinal.rsplit_once(' ').unwrap_or(("", cardinal.as_str()));
    let ordinal = match last {
        "one" => "first".into(),
        "two" => "second".into(),
        "three" => "third".into(),
        "five" => "fifth".into(),
        "eight" => "eighth".into(),
        "nine" => "ninth".into(),
        "twelve" => "twelfth".into(),
        _ if last.ends_with('y') => format!("{}ieth", last.trim_end_matches('y')),
        _ => format!("{last}th"),
    };
    Ok(if prefix.is_empty() { ordinal } else { format!("{prefix} {ordinal}") })
}

pub(crate) fn digit_word(c: char) -> &'static str {
    match c {
        '0' => "zero",
        '1' => "one",
        '2' => "two",
        '3' => "three",
        '4' => "four",
        '5' => "five",
        '6' => "six",
        '7' => "seven",
        '8' => "eight",
        '9' => "nine",
        _ => unreachable!(),
    }
}

pub(crate) fn english_integer(n: u64) -> Result<String> {
    const SMALL: [&str; 20] = [
        "zero",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
    ];
    const TENS: [&str; 10] = [
        "", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety",
    ];
    if n < 20 {
        return Ok(SMALL[n as usize].into());
    }
    if n < 100 {
        return Ok(if n % 10 == 0 {
            TENS[(n / 10) as usize].into()
        } else {
            format!("{} {}", TENS[(n / 10) as usize], SMALL[(n % 10) as usize])
        });
    }
    for (scale, name) in [
        (1_000_000_000_000, "trillion"),
        (1_000_000_000, "billion"),
        (1_000_000, "million"),
        (1000, "thousand"),
        (100, "hundred"),
    ] {
        if n >= scale {
            if n / scale >= 1000 {
                return Err("number too large".into());
            }
            let mut out = format!("{} {name}", english_integer(n / scale)?);
            if n % scale != 0 {
                out.push(' ');
                out.push_str(&english_integer(n % scale)?);
            }
            return Ok(out);
        }
    }
    unreachable!()
}

