//! Written forms that a person reading aloud says differently: abbreviations,
//! Roman numerals, units, ranges, fractions and mathematical signs. Each
//! function looks at one position and returns the words and where to go on.
//! Anything uncertain returns None and is read as it is written.
use crate::paradee_frontend::{cardinal, digit_word, english_integer, english_ordinal, english_year, letter_name};

type Form = Option<(String, usize)>;

fn letters(chars: &[char], at: usize) -> usize { chars[at..].iter().take_while(|c| c.is_alphabetic()).count() }
fn digits(chars: &[char], at: usize) -> usize { chars.get(at..).map_or(0, |rest| rest.iter().take_while(|c| c.is_ascii_digit()).count()) }
fn text(chars: &[char]) -> String { chars.iter().collect() }
fn number(chars: &[char]) -> Option<u64> { if chars.is_empty() || chars.len() > 12 { None } else { text(chars).parse().ok() } }
fn skip_spaces(chars: &[char], at: usize) -> usize { at + chars[at.min(chars.len())..].iter().take_while(|c| c.is_whitespace()).count() }

/// The word that ends just before this position, past spaces and one full stop.
fn word_before(chars: &[char], at: usize) -> (String, usize) {
    let mut end = at - chars[..at].iter().rev().take_while(|c| c.is_whitespace()).count();
    if end > 0 && end < at && chars[end - 1] == '.' { end -= 1; }
    let start = end - chars[..end].iter().rev().take_while(|c| c.is_alphabetic()).count();
    (text(&chars[start..end]), start)
}

/// The number that ends just before this position, one space away.
fn number_before(chars: &[char], at: usize) -> Option<String> {
    let end = at.checked_sub(1).filter(|&end| chars[end].is_whitespace())?;
    let count = chars[..end].iter().rev().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | ',')).count();
    let found = text(&chars[end - count..end]);
    found.ends_with(|c: char| c.is_ascii_digit()).then_some(found)
}

/// Words that begin with a letter.
pub(crate) fn word(chars: &[char], at: usize) -> Form {
    let end = at + letters(chars, at);
    let token = text(&chars[at..end]);
    roman(chars, at, end, &token).or_else(|| initials(chars, at)).or_else(|| unit(chars, at, end, &token))
        .or_else(|| abbreviation(chars, at, end, &token)).or_else(|| lone_letter(chars, at, end, &token)).or_else(|| initialism(chars, end, &token))
}

/// Where to continue after an abbreviation's full stop. The stop is kept when
/// it also ends the text, so the voice still falls.
fn past_stop(chars: &[char], end: usize) -> usize {
    let next = skip_spaces(chars, end + 1);
    let closes = chars[next.min(chars.len())..].iter().all(|c| matches!(c, '”' | '"' | '’' | '\'' | ')' | ']'));
    if closes { end } else { end + 1 }
}

/// "U.S.A.", "e.g.", "a.m." and the initials in "J. R. R. Tolkien".
fn initials(chars: &[char], at: usize) -> Form {
    let mut end = at;
    let mut found = Vec::new();
    while chars.get(end).is_some_and(|c| c.is_ascii_alphabetic()) && chars.get(end + 1) == Some(&'.')
        && (end == at || !chars[end - 1].is_alphanumeric()) { found.push(chars[end]); end += 2; }
    let last = end.checked_sub(1).filter(|_| !found.is_empty())?;
    let lower: String = found.iter().map(char::to_ascii_lowercase).collect();
    if found.len() > 1 {
        let words = match lower.as_str() {
            "eg" => "for example".into(),
            "ie" => "that is".into(),
            _ => found.iter().map(|c| letter_name(*c)).collect::<Vec<_>>().join(" "),
        };
        return Some((words, past_stop(chars, last)));
    }
    // "George W. Bush": a capital, its stop, and a capitalized word.
    let next = skip_spaces(chars, end);
    let name = found[0].is_ascii_uppercase() && chars.get(next).is_some_and(|c| c.is_uppercase()) && next > end;
    (name && at > 0 || name && found[0] != 'I' && letters(chars, next) > 0).then(|| (letter_name(found[0]), end))
}

/// "Plan A" and "vitamin A," name the letter. "A plan" does not.
fn lone_letter(chars: &[char], at: usize, end: usize, token: &str) -> Form {
    if token != "A" { return None; }
    let before = chars[..at].iter().rev().find(|c| !c.is_whitespace()).is_some_and(|c| c.is_alphanumeric());
    let after = chars.get(end).is_none_or(|c| matches!(c, '.' | ',' | ';' | ':' | '?' | '!' | ')'));
    (before && after).then(|| (letter_name('A'), end))
}

/// Initialisms that the pronunciation dictionary lacks and would sound out.
fn initialism(chars: &[char], end: usize, token: &str) -> Form {
    let body = token.strip_suffix('s').unwrap_or(token);
    if !(2..=6).contains(&body.len()) || !body.bytes().all(|c| c.is_ascii_uppercase()) { return None; }
    if chars.get(end).is_some_and(|c| c.is_ascii_digit()) { return None; }
    let known = matches!(body, "USA" | "UK" | "EU" | "UN" | "UAE" | "ATM" | "UFO" | "IQ" | "AI" | "CIA" | "API" | "URL" | "IOU" | "MRI" | "NIH" | "IRS" | "HIV" | "DIY"
        | "ADHD" | "IBM" | "EEG" | "ECG" | "EKG" | "IVF" | "ICU" | "EMT" | "OCD" | "APA" | "MIT" | "UCLA" | "NYU" | "ACLU" | "YMCA" | "YWCA" | "ESP" | "USB" | "USSR" | "IPO"
        | "MBA" | "MA" | "BA" | "EPA" | "CPA" | "AOL" | "UPS" | "USDA" | "FDA" | "IUD" | "AKA" | "VIP" | "CEO" | "CFO" | "NBA" | "DNA" | "RNA" | "NSA" | "PTA" | "IPA" | "DOI");
    let word = matches!(body, "MR" | "MRS" | "DR" | "ST" | "VS" | "HM" | "HMM" | "HMMM" | "SH" | "SHH" | "SHHH" | "PSST" | "PST" | "TSK" | "BRR" | "BRRR" | "GRR" | "GRRR" | "PFFT" | "ZZZ" | "NTH" | "MS" | "MT" | "FT" | "CWM");
    if word || !(known || !body.bytes().any(|c| matches!(c, b'A' | b'E' | b'I' | b'O' | b'U' | b'Y'))) { return None; }
    let mut names: Vec<String> = body.chars().map(letter_name).collect();
    if body.len() < token.len() { names.last_mut()?.push_str("'s"); }
    Some((names.join(" "), end))
}

fn roman_value(token: &str) -> Option<u64> {
    let value = |c| Some(match c { 'I' => 1, 'V' => 5, 'X' => 10, 'L' => 50, 'C' => 100, 'D' => 500, 'M' => 1000, _ => return None });
    let numbers: Vec<u64> = token.chars().map(value).collect::<Option<_>>()?;
    let total = numbers.iter().enumerate().fold(0i64, |sum, (at, &n)| if numbers.get(at + 1).is_some_and(|&next| next > n) { sum - n as i64 } else { sum + n as i64 });
    // Writing the value again rejects words such as "VIM" and "DIM".
    let mut rest = u64::try_from(total).ok().filter(|n| (1..4000).contains(n))?;
    let mut written = String::new();
    for (n, form) in [(1000, "M"), (900, "CM"), (500, "D"), (400, "CD"), (100, "C"), (90, "XC"), (50, "L"), (40, "XL"), (10, "X"), (9, "IX"), (5, "V"), (4, "IV"), (1, "I")] {
        while rest >= n { written.push_str(form); rest -= n; }
    }
    (written == token).then_some(total as u64)
}

const COUNTED: &[&str] = &["chapter", "part", "book", "volume", "vol", "act", "scene", "section", "sec", "appendix", "canto", "stage", "phase", "type", "war",
    "article", "title", "level", "grade", "class", "figure", "fig", "table", "plate", "lesson", "unit", "psalm", "sonnet", "mark", "bowl", "note", "letter",
    "chap", "ch", "lecture", "essay", "epistle", "game", "round", "wave", "division", "corps", "category", "schedule", "rocky", "apollo", "olympiad", "no"];
const RULERS: &[&str] = &["Henry", "Louis", "George", "Edward", "Richard", "Charles", "James", "William", "Elizabeth", "John", "Paul", "Pius", "Benedict", "Leo",
    "Clement", "Gregory", "Innocent", "Urban", "Alexander", "Napoleon", "Philip", "Ferdinand", "Frederick", "Friedrich", "Wilhelm", "Nicholas", "Catherine", "Peter",
    "Ramses", "Rameses", "Ramesses", "Ptolemy", "Cleopatra", "Constantine", "Francis", "Franz", "Otto", "Boniface", "Sixtus", "Julius", "Martin", "Stephen", "Baldwin",
    "Gustav", "Gustavus", "Christian", "Haakon", "Olaf", "Olav", "Carl", "Juan", "Alfonso", "Isabella", "Umberto", "Emmanuel", "Malcolm", "Robert", "David",
    "Darius", "Xerxes", "Artaxerxes", "Antiochus", "Seleucus", "Mithridates", "Thutmose", "Tutmose", "Amenhotep", "Seti", "Cyrus", "Theodosius", "Valentinian", "Justinian",
    "Michael", "Leopold", "Joseph", "Maximilian", "Sigismund", "Casimir", "Ivan", "Selim", "Suleiman", "Mehmed", "Murad", "Edmund", "Harold", "Celestine", "Honorius",
    "Eugene", "Callixtus", "Adrian", "Hadrian", "Nero", "Augustus", "Harald", "Eric", "Erik", "Pedro", "Carlos", "Felipe", "Victor", "Rudolf", "Conrad", "Lothair"];

fn roman(chars: &[char], at: usize, end: usize, token: &str) -> Form {
    if !token.bytes().all(|c| matches!(c, b'I' | b'V' | b'X' | b'L' | b'C' | b'D' | b'M')) || token.len() > 12 { return None; }
    if chars.get(end).is_some_and(|c| c.is_alphanumeric() || matches!(c, '\'' | '’') && chars.get(end + 1).is_some_and(|c| c.is_alphabetic() && *c != 's')) { return None; }
    let value = roman_value(token)?;
    let (before, start) = word_before(chars, at);
    let next = skip_spaces(chars, end);
    // "Part I of" is a number. "The part I played" is not.
    let pronoun = token == "I" && next > end && chars.get(next).is_some_and(|c| c.is_lowercase())
        && !matches!(text(&chars[next..next + letters(chars, next)]).as_str(), "of" | "and" | "to" | "or" | "in" | "is" | "was" | "covers" | "begins" | "ends");
    let short = english_integer(value).ok()?;
    let lower = before.to_lowercase();
    if COUNTED.contains(&lower.as_str()) && !(token == "I" && (pronoun || before.starts_with(|c: char| c.is_lowercase()))) { return Some((short, end)); }
    // "Henry V. Miller" has a middle initial.
    let initial = token.len() == 1 && chars.get(end) == Some(&'.') && skip_spaces(chars, end + 1) > end + 1
        && chars.get(skip_spaces(chars, end + 1)).is_some_and(|c| c.is_uppercase());
    let first = matches!(chars.get(end), Some(',' | '.' | ';' | ')' | '’' | '\'')) || text(&chars[next..next + letters(chars, next)]) == "of";
    if RULERS.contains(&before.as_str()) && value < 40 && (token != "I" || first) && !initial {
        return Some((format!("the {}", english_ordinal(value).ok()?), end));
    }
    // On its own, only a form that is not a word or an initialism.
    let plain = token.len() >= 2 && token.bytes().all(|c| matches!(c, b'I' | b'V' | b'X')) && token != "XX" && token != "XXX";
    // "an IV drip"
    if token == "IV" && matches!(before.as_str(), "an" | "the" | "his" | "her" | "my" | "your" | "their" | "by" | "with") { return Some(("I V".into(), end)); }
    let year = token.len() >= 4 && token.starts_with('M');
    if year { return Some((english_year(value).unwrap_or(short), end)); }
    let alone = start == 0 && before.is_empty() && matches!(token, "I" | "V" | "X" | "L" | "C") && chars.get(end) == Some(&'.')
        && skip_spaces(chars, end + 1) == chars.len();
    (plain || alone).then_some((short, end))
}

/// Units one space after a number: "60 km/h", "5 ft. 6 in."
fn unit(chars: &[char], at: usize, end: usize, token: &str) -> Form {
    let amount = number_before(chars, at)?;
    let stop = chars.get(end) == Some(&'.');
    let next = skip_spaces(chars, end + usize::from(stop));
    let name = match token {
        "km" => "kilometers", "cm" => "centimeters", "mm" => "millimeters", "nm" => "nanometers", "kg" => "kilograms", "mg" => "milligrams",
        "ml" | "mL" => "milliliters", "lb" | "lbs" => "pounds", "oz" => "ounces", "ft" => "feet", "yd" | "yds" => "yards", "mph" => "miles per hour",
        "Hz" => "hertz", "kHz" => "kilohertz", "MHz" => "megahertz", "GHz" => "gigahertz", "KB" | "kB" => "kilobytes", "MB" => "megabytes",
        "GB" => "gigabytes", "TB" => "terabytes", "kW" => "kilowatts", "kWh" => "kilowatt hours", "hr" | "hrs" => "hours", "min" | "mins" => "minutes",
        "sec" | "secs" => "seconds",
        "m" if chars.get(end).is_none_or(|c| !matches!(c, '\'' | '’' | '-')) => "meters",
        "g" if chars.get(end).is_none_or(|c| !matches!(c, '\'' | '’' | '-')) => "grams",
        "in" if stop && chars.get(next).is_none_or(|c| !c.is_uppercase()) => "inches",
        "AM" if amount.len() <= 5 => return Some(("eh M".into(), end)),
        "PM" | "pm" if amount.len() <= 5 => return Some(("P M".into(), end)),
        "BC" | "AD" | "CE" | "BCE" => return Some((token.chars().map(letter_name).collect::<Vec<_>>().join(" "), end)),
        _ => return None,
    };
    let one = amount == "1";
    let mut spoken = match name {
        "feet" if one => "foot".to_owned(),
        "inches" if one => "inch".into(),
        "hertz" | "miles per hour" => name.into(),
        name if one => name.trim_end_matches('s').into(),
        name => name.into(),
    };
    let mut end = end;
    let shape = match chars.get(end) { Some('²') => "square ", Some('³') => "cubic ", _ => "" };
    if !shape.is_empty() { spoken.insert_str(0, shape); end += 1; }
    if chars.get(end) == Some(&'/') {
        let to = end + 1 + letters(chars, end + 1);
        let per = match text(&chars[end + 1..to]).as_str() {
            "h" | "hr" | "hour" => "hour", "s" | "sec" | "second" => "second", "min" | "minute" => "minute", "day" => "day", "week" => "week",
            "month" => "month", "year" | "yr" => "year", "kg" => "kilogram", "l" | "L" => "liter", "ml" | "mL" => "milliliter", "m" => "meter", _ => "",
        };
        if !per.is_empty() {
            spoken.push_str(" per ");
            spoken.push_str(per);
            end = to;
            if matches!(chars.get(end), Some('²')) { spoken.push_str(" squared"); end += 1; }
            return Some((spoken, end));
        }
    }
    Some((spoken, if stop && end + 1 <= chars.len() { past_stop(chars, end) } else { end }))
}

fn abbreviation(chars: &[char], at: usize, end: usize, token: &str) -> Form {
    if chars.get(end) != Some(&'.') || chars.get(end + 1).is_some_and(|c| c.is_alphanumeric()) {
        return (token == "vs" || token == "Vs").then(|| ("versus".into(), end));
    }
    let next = skip_spaces(chars, end + 1);
    let follows = chars.get(next);
    let named = follows.is_some_and(|c| c.is_uppercase());
    let numbered = follows.is_some_and(|c| c.is_ascii_digit() || *c == '#')
        || follows.is_some_and(|_| roman_value(&text(&chars[next..next + letters(chars, next)])).is_some());
    let spaced = next > end + 1;
    let capital = token.starts_with(|c: char| c.is_uppercase());
    let lower = token.to_lowercase();
    let title = if !(capital && named && spaced) { "" } else { match lower.as_str() {
        "mr" => "Mister", "mrs" => "Missus", "ms" => "Miz", "dr" => "Doctor", "prof" => "Professor", "gen" => "General", "col" => "Colonel", "lt" => "Lieutenant",
        "capt" => "Captain", "sgt" => "Sergeant", "cpl" => "Corporal", "maj" => "Major", "cmdr" => "Commander", "adm" => "Admiral", "rev" => "Reverend",
        "hon" => "Honorable", "gov" => "Governor", "sen" => "Senator", "rep" => "Representative", "pres" => "President", "supt" => "Superintendent",
        "mt" => "Mount", "ft" if number_before(chars, at).is_none() => "Fort", "messrs" => "Messieurs", "st" => {
            let (before, _) = word_before(chars, at);
            if before.starts_with(|c: char| c.is_uppercase()) && !matches!(before.as_str(), "In" | "At" | "The" | "And" | "Of" | "From" | "To" | "On" | "By" | "For" | "San") { "Street" } else { "Saint" }
        }
        _ => "",
    } };
    let counted = if !numbered { "" } else { match lower.as_str() {
        "fig" => "figure", "figs" => "figures", "p" => "page", "pp" => "pages", "vol" => "volume", "vols" => "volumes", "ch" | "chap" => "chapter", "chs" => "chapters",
        "no" => "number", "nos" => "numbers", "sec" | "sect" => "section", "secs" => "sections", "eq" => "equation", "eqs" => "equations", "art" => "article",
        "app" => "appendix", "c" if !follows.is_some_and(|c| c.is_ascii_digit()) || digits(chars, next) < 3 => "chapter", "ca" | "c" | "circ" => "circa", "pt" => "part", "bk" => "book", "l" => "line", "ll" => "lines", "n" => "note", "nn" => "notes", "ex" => "example",
        "v" | "vv" => "verse", "ver" => "version", "ext" => "extension", "tel" => "telephone", "approx" => "approximately", "b" if !capital => "born", "d" if !capital => "died", _ => "",
    } };
    let month = if !capital { "" } else { match lower.as_str() {
        "jan" => "January", "feb" => "February", "mar" if numbered => "March", "apr" => "April", "jun" => "June", "jul" => "July", "aug" => "August",
        "sept" | "sep" => "September", "oct" => "October", "nov" => "November", "dec" => "December",
        "tues" | "tue" => "Tuesday", "wed" if !named || numbered => "Wednesday", "thurs" | "thu" | "thur" => "Thursday", "fri" => "Friday", _ => "",
    } };
    let general = match lower.as_str() {
        "approx" => "approximately", "vs" => "versus", "esp" => "especially", "dept" => "department", "govt" => "government", "corp" if capital => "Corporation",
        "inc" if capital => "Incorporated", "ltd" if capital => "Limited", "co" if capital => "Company", "bros" if capital => "Brothers", "jr" => "Junior", "sr" if capital => "Senior",
        "ave" if capital => "Avenue", "blvd" => "Boulevard", "rd" if capital => "Road", "st" if capital => "Street", "etc" => "et cetera", "viz" => "namely", "cf" => "compare",
        "min" if number_before(chars, at).is_some() => "minutes", "misc" => "miscellaneous", "assn" => "association", "univ" => "university", "ed" if chars.get(end + 1) == Some(&')') => "edition",
        "eds" if chars.get(end + 1) == Some(&')') => "editors", _ => "",
    };
    let spoken = [title, counted, month, general].into_iter().find(|form| !form.is_empty())?;
    Some((spoken.into(), past_stop(chars, end)))
}

/// Groups of digits that name something rather than count: telephone numbers,
/// ISBNs and dates such as "2020-12-25".
pub(crate) fn digit_groups(chars: &[char], at: usize) -> Form {
    if at > 0 && matches!(chars[at - 1], '-' | '‑' | '/' | '.') { return None; }
    let mut groups = Vec::new();
    let mut end = at;
    loop {
        let count = digits(chars, end);
        groups.push(&chars[end..end + count]);
        end += count;
        if !(matches!(chars.get(end), Some('-' | '‑')) && chars.get(end + 1).is_some_and(char::is_ascii_digit)) { break; }
        end += 1;
    }
    let total: usize = groups.iter().map(|group| group.len()).sum();
    if chars.get(end).is_some_and(|c| c.is_alphanumeric()) { return None; }
    if let [year, month, day] = groups[..] {
        if year.len() == 4 && month.len() == 2 && day.len() == 2 {
            if let (Some(year), Some(month @ 1..=12), Some(day @ 1..=31)) = (number(year), number(month), number(day)) {
                const NAMES: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
                let year = english_year(year).or_else(|| english_integer(year).ok())?;
                return Some((format!("{} {}, {year}", NAMES[month as usize - 1], english_ordinal(day).ok()?), end));
            }
        }
    }
    let telephone = groups.len() == 2 && groups[0].len() == 3 && groups[1].len() == 4;
    if !(telephone || groups.len() >= 3 && total >= 7) { return None; }
    let spoken: Vec<String> = groups.iter().map(|group| group.iter().map(|c| digit_word(*c)).collect::<Vec<_>>().join(" ")).collect();
    Some((spoken.join(", "), end))
}

/// "1/2" and "3⁄4", and "¹/₂" from raised and lowered figures.
pub(crate) fn fraction(chars: &[char], at: usize) -> Form {
    let plain = |c: char| c.to_digit(10).or_else(|| "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|raised| raised == c).map(|digit| digit as u32));
    let raised = !chars[at].is_ascii_digit();
    if at > 0 && matches!(chars[at - 1], '/' | '.' | '$') { return None; }
    let read = |from: usize| {
        let count = chars[from.min(chars.len())..].iter().take_while(|c| plain(**c).is_some()).take(4).count();
        let value = chars[from..from + count].iter().fold(0, |sum, c| sum * 10 + plain(*c).unwrap_or(0));
        (count > 0 && count < 4).then_some((u64::from(value), from + count))
    };
    let (top, slash) = read(at)?;
    if !matches!(chars.get(slash), Some('/' | '⁄')) { return None; }
    let (bottom, end) = read(slash + 1)?;
    let usual = matches!(bottom, 2..=10 | 12 | 16 | 20 | 32 | 64 | 100);
    // "24/7" and "9/11" are not parts of a whole.
    if top == 0 || top >= bottom || !(raised || usual) || chars.get(end).is_some_and(|c| c.is_alphanumeric() || *c == '/') { return None; }
    let part = match bottom { 2 => "half".into(), 4 => "quarter".into(), _ => english_ordinal(bottom).ok()? };
    let mut spoken = format!("{} {part}{}", english_integer(top).ok()?, if top > 1 { "s" } else { "" });
    let whole = at > 0 && chars[at - 1].is_ascii_digit() || number_before(chars, at).is_some();
    if whole { spoken = format!("{}and {spoken}", if chars[at - 1].is_whitespace() { "" } else { " " }); }
    Some((spoken, end))
}

/// A dash between two numbers: "1914–1918", "pp. 12-15".
pub(crate) fn is_range(chars: &[char], at: usize) -> bool {
    let spaced = chars[at] == '–' && at > 1 && chars[at - 1] == ' ' && chars.get(at + 1) == Some(&' ');
    let (left, right) = if spaced { (at - 1, at + 2) } else { (at, at + 1) };
    let count = |end: usize| chars[..end].iter().rev().take_while(|c| c.is_ascii_digit()).count();
    let (before, after) = (count(left), digits(chars, right));
    if before == 0 || after == 0 || before > 4 || after > 4 { return false; }
    if chars.get(right + after).is_some_and(|c| c.is_alphabetic()) && chars[at] != '–' { return false; }
    if left > before && chars[left - before - 1].is_alphabetic() { return false; }
    let chained = |at: Option<&char>| matches!(at, Some('-' | '‑'));
    if chained(chars.get(right + after)) && digits(chars, right + after + 1) > 0 || left > before && chained(chars.get(left - before - 1)) { return false; }
    chars[at] == '–' || after <= before || (number(&chars[right..right + after]) > number(&chars[left - before..left]) && after <= before + 1)
}

/// "10⁶" and "x²". Note markers never reach narration, so a number raised after
/// a word is something else and is left alone.
pub(crate) fn power(chars: &[char], at: usize) -> Form {
    let value = |c: char| "⁰¹²³⁴⁵⁶⁷⁸⁹".chars().position(|raised| raised == c);
    let negative = chars[at] == '⁻';
    let from = at + usize::from(negative);
    let count = chars[from..].iter().take_while(|c| value(**c).is_some()).count();
    if count == 0 || count > 3 { return None; }
    let run = chars[..at].iter().rev().take_while(|c| c.is_alphabetic()).count();
    let base = at > 0 && match run {
        0 => chars[at - 1].is_ascii_digit() || matches!(chars[at - 1], ')' | ']'),
        1 => true,
        2 => matches!(text(&chars[at - 2..at]).as_str(), "km" | "cm" | "mm" | "ft" | "mc" | "in"),
        _ => false,
    };
    if !base { return None; }
    let exponent = chars[from..from + count].iter().fold(0, |sum, c| sum * 10 + value(*c).unwrap_or(0)) as u64;
    let spoken = match (negative, exponent) {
        (false, 2) => " squared".into(),
        (false, 3) => " cubed".into(),
        (false, n) => format!(" to the {}", english_ordinal(n).ok()?),
        (true, n) => format!(" to the minus {}", english_integer(n).ok()?),
    };
    Some((spoken, from + count))
}

/// 5'6" and 5′ 6″, and primes on their own.
pub(crate) fn feet_and_inches(chars: &[char], after: usize, amount: &str) -> Form {
    let mark = chars.get(after)?;
    if *mark == '″' { return Some((format!("{} {}", cardinal(amount), if amount == "1" { "inch" } else { "inches" }), after + 1)); }
    if !matches!(mark, '\'' | '’' | '′') || amount.len() > 2 { return None; }
    let from = after + 1 + usize::from(chars.get(after + 1) == Some(&' ') && *mark == '′');
    let count = digits(chars, from);
    let end = from + count;
    if (1..=2).contains(&count) && matches!(chars.get(end), Some('"' | '”' | '″')) {
        return Some((format!("{} foot {}", cardinal(amount), cardinal(&text(&chars[from..end]))), end + 1));
    }
    (*mark == '′').then(|| (format!("{} {}", cardinal(amount), if amount == "1" { "foot" } else { "feet" }), after + 1))
}

/// A full stop inside an address: "example.com", "jo.smith@example.com".
pub(crate) fn is_address_dot(chars: &[char], at: usize) -> bool {
    let part = |c: &char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '@' | '+');
    if at == 0 || !chars[at - 1].is_ascii_alphanumeric() || !chars.get(at + 1).is_some_and(|c| c.is_ascii_alphanumeric()) { return false; }
    let start = at - chars[..at].iter().rev().take_while(|c| part(c)).count();
    let end = at + chars[at..].iter().take_while(|c| part(c)).count();
    let token = text(&chars[start..end]);
    let token = token.trim_end_matches(['.', '-']);
    let kind = token.rsplit('.').next().unwrap_or("");
    token.contains('@') || matches!(kind, "com" | "org" | "net" | "edu" | "gov" | "io" | "uk" | "de" | "info" | "ca" | "eu" | "fr" | "au" | "dev" | "ai" | "app")
}

/// Signs and letters with a usual reading that no pronunciation dictionary has.
pub(crate) fn sign(c: char, before: Option<char>, after: Option<char>) -> Option<&'static str> {
    let alone = !before.is_some_and(|c| c.is_alphabetic() && !c.is_ascii()) && !after.is_some_and(|c| c.is_alphabetic() && !c.is_ascii());
    Some(match c {
        '≤' => " less than or equal to ", '≥' => " greater than or equal to ", '≠' => " not equal to ", '≈' => " approximately ", '≡' => " equivalent to ",
        '√' => " the square root of ", '∞' => " infinity ", '∑' => " the sum of ", '∫' => " the integral of ", '∂' => " partial ", '∆' => " delta ",
        '∈' => " in ", '∪' => " union ", '∩' => " intersection ", '⇒' => " implies ", '∝' => " proportional to ", 'µ' if !alone => " micro ",
        '♯' => " sharp ", '♭' => " flat ", '⊂' | '⊆' => " a subset of ", '∀' => " for all ", '∃' => " there exists ",
        'ℂ' => " C ", 'ℝ' => " R ", 'ℕ' => " N ", 'ℤ' => " Z ", 'ℚ' => " Q ", 'ℒ' => " L ", 'ℛ' => " R ", 'ℓ' => " l ", 'ℰ' => " E ", '′' if before.is_some_and(char::is_alphabetic) => " prime ",
        _ if !alone => return None,
        'α' | 'Α' => " alpha ", 'β' | 'Β' => " beta ", 'γ' | 'Γ' => " gamma ", 'δ' | 'Δ' => " delta ", 'ε' | 'ϵ' => " epsilon ", 'ζ' => " zeta ", 'η' => " eta ",
        'θ' | 'Θ' | 'ϑ' => " theta ", 'ι' => " iota ", 'κ' => " kappa ", 'λ' | 'Λ' => " lambda ", 'μ' | 'µ' => " mu ", 'ν' => " nu ", 'ξ' | 'Ξ' => " xi ",
        'π' | 'Π' => " pi ", 'ρ' => " rho ", 'σ' | 'Σ' | 'ς' => " sigma ", 'τ' => " tau ", 'υ' => " upsilon ", 'φ' | 'Φ' | 'ϕ' => " phi ", 'χ' => " chi ",
        'ψ' | 'Ψ' => " psi ", 'ω' | 'Ω' => " omega ",
        _ => return None,
    })
}

/// The scale after an amount of money: "$5m", "£3.2bn".
pub(crate) fn money_scale(chars: &[char], at: usize) -> Option<(&'static str, usize)> {
    let end = at + letters(chars, at.min(chars.len()));
    if chars.get(end).is_some_and(|c| c.is_ascii_digit()) { return None; }
    let scale = match text(&chars[at.min(end)..end]).as_str() {
        "k" | "K" => "thousand", "m" | "M" | "mn" | "mm" | "MM" => "million", "b" | "B" | "bn" | "Bn" => "billion", "t" | "T" | "tn" | "trn" => "trillion", _ => return None,
    };
    Some((scale, end))
}
