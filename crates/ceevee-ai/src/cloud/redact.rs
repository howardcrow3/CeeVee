//! "Hide contact details from the cloud": the phone number and home address are swapped for
//! placeholders such as `[phone]` before a prompt leaves the computer, and swapped back in the
//! answer, so a cover letter's contact line still comes out right.
//!
//! Two sources: the values saved on the profile (always masked when present), and anything in
//! the text that looks like a phone number or a street address, so a number typed into a resume
//! but not the profile is caught too.

/// Street words that end a street address ("12 Oak Street").
const STREET_WORDS: [&str; 24] = [
    "street",
    "st",
    "avenue",
    "ave",
    "road",
    "rd",
    "boulevard",
    "blvd",
    "lane",
    "ln",
    "drive",
    "dr",
    "way",
    "court",
    "ct",
    "place",
    "pl",
    "terrace",
    "parkway",
    "pkwy",
    "highway",
    "hwy",
    "circle",
    "cir",
];

/// The swaps made for one request.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Redactor {
    /// `(placeholder, original)`, longest original first so overlapping values swap cleanly.
    pairs: Vec<(String, String)>,
}

impl Redactor {
    /// Find what to hide in `text`. `phone` and `address` are the profile's values, if any.
    pub fn for_text(text: &str, phone: Option<&str>, address: Option<&str>) -> Self {
        let mut phones: Vec<String> = Vec::new();
        let mut addresses: Vec<String> = Vec::new();
        if let Some(p) = phone.map(str::trim).filter(|p| p.len() >= 5) {
            phones.push(p.to_owned());
        }
        // A profile location such as "Seattle, WA" is a city, not a home address; only one with a
        // number in it is treated as an address.
        if let Some(a) = address
            .map(str::trim)
            .filter(|a| a.chars().any(|c| c.is_ascii_digit()))
        {
            addresses.push(a.to_owned());
        }
        for p in find_phones(text) {
            if !phones.contains(&p) {
                phones.push(p);
            }
        }
        for a in find_street_addresses(text) {
            if !addresses.iter().any(|x| x.contains(&a)) {
                addresses.push(a);
            }
        }
        let mut pairs = Vec::new();
        for (kind, list) in [("phone", phones), ("address", addresses)] {
            for (i, original) in list.into_iter().enumerate() {
                let tag = if i == 0 {
                    format!("[{kind}]")
                } else {
                    format!("[{kind} {}]", i + 1)
                };
                pairs.push((tag, original));
            }
        }
        pairs.sort_by_key(|(_, o)| std::cmp::Reverse(o.len()));
        Self { pairs }
    }

    pub fn is_empty(&self) -> bool {
        self.pairs.is_empty()
    }

    /// The text with every hidden value replaced by its placeholder.
    pub fn hide(&self, text: &str) -> String {
        let mut out = text.to_owned();
        for (tag, original) in &self.pairs {
            out = out.replace(original.as_str(), tag);
        }
        out
    }

    /// The answer with the placeholders put back.
    pub fn restore(&self, text: &str) -> String {
        let mut out = text.to_owned();
        // Longer tags first, so "[phone 2]" is not half-matched by "[phone]"... they can't overlap,
        // but restoring in reverse insertion order keeps it obviously safe.
        let mut pairs: Vec<&(String, String)> = self.pairs.iter().collect();
        pairs.sort_by_key(|(t, _)| std::cmp::Reverse(t.len()));
        for (tag, original) in pairs {
            out = out.replace(tag.as_str(), original);
        }
        out
    }
}

/// Runs of digits and phone punctuation with 10 to 15 digits, optionally starting with `+`.
/// Dates ("2019-2021", "2020-01-31") have 8 digits or fewer and are left alone; a spaced dash
/// ("2019-01 - 2021-06") ends a run, and a run with two years in it ("2019 2020 2021") is a list
/// of years, not a phone number.
pub fn find_phones(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let starts = c.is_ascii_digit() || ((c == '+' || c == '(') && i + 1 < chars.len());
        let after_word = i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_');
        if !starts || after_word {
            i += 1;
            continue;
        }
        let mut j = i;
        let mut digits = 0;
        while j < chars.len() {
            let d = chars[j];
            if d.is_ascii_digit() {
                digits += 1;
            } else if (matches!(d, '-' | '–') && j > i && chars[j - 1] == ' ')
                || !(matches!(d, ' ' | '-' | '.' | '(' | ')') || (d == '+' && j == i))
            {
                // A spaced dash separates two things, such as the ends of a date range.
                break;
            }
            j += 1;
        }
        // Trim trailing separators.
        let mut end = j;
        while end > i && !chars[end - 1].is_ascii_digit() && chars[end - 1] != ')' {
            end -= 1;
        }
        let followed_by_word = end < chars.len() && chars[end].is_alphanumeric();
        let s: String = chars[i..end].iter().collect();
        let years = s
            .split(|c: char| !c.is_ascii_digit())
            .filter(|g| g.len() == 4 && (g.starts_with("19") || g.starts_with("20")))
            .count();
        if (10..=15).contains(&digits) && !followed_by_word && years < 2 {
            let s = s.trim().to_owned();
            if !out.contains(&s) {
                out.push(s);
            }
            i = end;
        } else {
            i = j.max(i + 1);
        }
    }
    out
}

/// "<number> <up to four words> <street word>", such as "1234 NE 5th St" or "12 Oak Street".
/// The words after the number and the street word must be capitalised (or numbers, like "5th"),
/// so a sentence such as "40% and helped drive growth" is never taken for an address.
pub fn find_street_addresses(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let words: Vec<(usize, &str)> = word_spans(line);
        for (k, (start, w)) in words.iter().enumerate() {
            let is_number = w.chars().next().is_some_and(|c| c.is_ascii_digit())
                && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                && w.len() <= 6;
            if !is_number || (*start > 0 && line[..*start].ends_with(['$', '£', '€'])) {
                continue;
            }
            let named = |w: &str| {
                w.chars()
                    .next()
                    .is_some_and(|c| c.is_uppercase() || c.is_ascii_digit())
            };
            for (n, (end_start, end_word)) in words.iter().enumerate().skip(k + 1).take(5) {
                if !named(end_word) {
                    break;
                }
                if n < k + 2 {
                    continue;
                }
                let bare = end_word.trim_end_matches(['.', ',']).to_ascii_lowercase();
                if STREET_WORDS.contains(&bare.as_str()) {
                    let end = end_start + end_word.trim_end_matches(',').len();
                    let s = line[*start..end].to_owned();
                    if !out.contains(&s) {
                        out.push(s);
                    }
                    break;
                }
            }
        }
    }
    out
}

fn word_spans(line: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in line.char_indices() {
        let part = c.is_alphanumeric() || matches!(c, '-' | '.' | ',' | '#' | '\'');
        match (part, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push((s, &line[s..i]));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s, &line[s..]));
    }
    // Commas and periods only end a word; drop leading ones.
    out.retain(|(_, w)| w.chars().any(char::is_alphanumeric));
    out
}
