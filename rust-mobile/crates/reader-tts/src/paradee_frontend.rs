//! Shared Paradee text normalization and source mapping for native and web readers.
use std::error::Error;
use unicode_categories::UnicodeCategories;
use unicode_normalization_alignments::UnicodeNormalization;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Punctuation-only EPUB segments stay on the chapter timeline, with no speech
/// or word marks. Symbols that the frontend reads aloud still count as speech.
pub fn is_nonverbal(text: &str) -> bool {
    text.chars().all(|c| !c.is_alphanumeric() && !matches!(c, '©' | '&' | '+' | '/' | '%' | '$' | '£' | '€'))
}

/// Normalize common book typography, numbers, and ordinals without discarding text.
pub(crate) fn normalize_text(text: &str) -> Result<String> {
    let chars: Vec<char> = if text.is_ascii() {
        text.chars().collect()
    } else {
        text.nfc().map(|(character, _)| character).collect()
    };
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() {
            if i > 0 && chars[i - 1].is_alphabetic() {
                out.push(' ');
            }
            let start = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            let mut digits: String = chars[start..i].iter().collect();
            let plain_four = digits.len() == 4
                && !(i + 1 < chars.len() && chars[i] == ',' && chars[i + 1].is_ascii_digit());
            // A comma immediately followed by digits is either a complete
            // thousands group or ambiguous; never pronounce it as two numbers.
            while i + 1 < chars.len() && chars[i] == ',' && chars[i + 1].is_ascii_digit() {
                let group = i + 1;
                let mut end = group;
                while end < chars.len() && chars[end].is_ascii_digit() {
                    end += 1;
                }
                if end - group != 3 || (digits.len() > 3 && i == start + digits.len()) {
                    return Err("ambiguous grouped number".into());
                }
                digits.extend(chars[group..end].iter());
                i = end;
            }
            // Decades read as years: "1990s" -> "nineteen nineties".
            if plain_four && i < chars.len() && chars[i] == 's'
                && chars.get(i + 1).is_none_or(|c| !c.is_alphanumeric())
            {
                if let Some(year) = digits.parse().ok().filter(|n: &u64| n % 10 == 0).and_then(english_year) {
                    out.push_str(&plural_number_word(&year));
                    i += 1;
                    continue;
                }
            }
            if i < chars.len() && chars[i].is_alphabetic() {
                if i + 1 >= chars.len() || chars.get(i + 2).is_some_and(|c| c.is_alphanumeric()) {
                    return Err("mixed alphanumeric text unsupported".into());
                }
                let number = digits.parse::<u64>().map_err(|_| "number too large")?;
                out.push_str(&english_ordinal(number, [chars[i], chars[i + 1]])?);
                i += 2;
                continue;
            }
            // A bare four-digit number in the usual year range is read as a
            // year ("1969" -> "nineteen sixty nine"); decimals keep the
            // cardinal reading.
            let decimal = i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit();
            let year = (plain_four && !decimal && !chars.get(i).is_some_and(|c| *c == '%'))
                .then(|| digits.parse().ok().and_then(english_year)).flatten();
            let words = if let Some(year) = year {
                year
            } else if digits.len() > 1 && digits.starts_with('0') {
                digits.chars().map(digit_word).collect::<Vec<_>>().join(" ")
            } else {
                english_integer(digits.parse::<u64>().map_err(|_| "number too large")?)?
            };
            out.push_str(&words);
            if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
                out.push_str(" point ");
                i += 1;
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                out.push_str(
                    &chars[start..i]
                        .iter()
                        .map(|c| digit_word(*c))
                        .collect::<Vec<_>>()
                        .join(" "),
                );
            }
            continue;
        }
        if let Some((spoken, next)) = currency(&chars, i)? {
            if i > 0 && chars[i - 1].is_alphanumeric() { out.push(' '); }
            out.push_str(&spoken);
            i = next;
            continue;
        }
        match c {
            '’' | '‘' => out.push('\''),
            '“' | '”' => out.push('"'),
            '–' | '‑' | '-' => out.push(' '),
            '—' => {
                out.push(' ');
                out.push('—');
                out.push(' ');
            }
            '•' | '*' | '_' => out.push(' '),
            '©' => out.push_str(" copyright "),
            '&' => out.push_str(" and "),
            '+' => out.push_str(" plus "),
            '/' => out.push_str(" slash "),
            '%' => out.push_str(" percent"),
            _ => out.push(c),
        }
        i += 1;
    }
    Ok(out)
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
                if c.is_alphabetic() && !c.is_ascii() {
                    return Err("English word alignment cannot represent this text".into());
                }
                folded.push(c);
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
    if expected.is_empty() || !mapped.iter().map(|word| &word.spoken).eq(expected.iter()) {
        return Err("Paradee transcript does not match the synthesized phrase".into());
    }
    Ok(mapped)
}

/// English year reading for 1100–1999 and 2010–2099; other values keep the
/// cardinal reading ("2005" -> "two thousand five").
fn english_year(n: u64) -> Option<String> {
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
        _ => return Ok(None),
    };
    if !chars.get(at + 1).is_some_and(char::is_ascii_digit) { return Ok(None); }
    let mut i = at + 1;
    let mut whole = String::new();
    while i < chars.len() && chars[i].is_ascii_digit() { whole.push(chars[i]); i += 1; }
    while i + 1 < chars.len() && chars[i] == ',' && chars[i + 1].is_ascii_digit() {
        let group = i + 1;
        let mut end = group;
        while end < chars.len() && chars[end].is_ascii_digit() { end += 1; }
        if end - group != 3 || whole.len() > 3 && i == at + 1 + whole.len() {
            return Err("ambiguous grouped number".into());
        }
        whole.extend(chars[group..end].iter());
        i = end;
    }
    let mut fraction = String::new();
    if i + 1 < chars.len() && chars[i] == '.' && chars[i + 1].is_ascii_digit() {
        let mut end = i + 1;
        while end < chars.len() && chars[end].is_ascii_digit() { end += 1; }
        fraction = chars[i + 1..end].iter().collect();
        i = end;
    }
    let amount: u64 = whole.parse().map_err(|_| "number too large")?;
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

fn english_ordinal(number: u64, suffix: [char; 2]) -> Result<String> {
    let expected = match (number % 100, number % 10) {
        (11..=13, _) => ['t', 'h'],
        (_, 1) => ['s', 't'],
        (_, 2) => ['n', 'd'],
        (_, 3) => ['r', 'd'],
        _ => ['t', 'h'],
    };
    if suffix.map(|c| c.to_ascii_lowercase()) != expected {
        return Err("mixed alphanumeric text unsupported".into());
    }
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

fn digit_word(c: char) -> &'static str {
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

fn english_integer(n: u64) -> Result<String> {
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

