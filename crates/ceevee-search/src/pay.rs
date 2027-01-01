//! Pay for the Jobs list: a short range to show, whether the posting says there is more than
//! salary (bonus, equity, commission), and a number to sort by.
//!
//! Pay is shown only when the posting states it, in its pay field or in its own text. A job that
//! states no pay shows none; nothing here is ever a guess.

/// What the Jobs list shows for one job's pay.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub struct PaySummary {
    /// `$120k-$160k`, `$55/hr`, or the posting's own words for pay in another currency.
    pub text: String,
    /// The posting mentions pay on top of salary. Lists what it names, such as `bonus, equity`.
    pub extras: Vec<String>,
    /// The top of the range as dollars a year, for sorting. `None` when not in dollars.
    pub top: Option<u32>,
}

/// Words that mean pay beyond the base, each shown under its plain name.
const EXTRAS: &[(&[&str], &str)] = &[
    (&["bonus"], "bonus"),
    (&["commission"], "commission"),
    (
        &[
            "stock option",
            "stock grant",
            "restricted stock",
            "rsu",
            "equity grant",
            "equity award",
            "equity compensation",
            "equity package",
            "equity refresh",
            "equity stake",
            "significant equity",
            "stock-based",
            "employee stock",
            "+ equity",
            "and equity",
            "plus equity",
            "& equity",
        ],
        "equity",
    ),
    (&["profit sharing", "profit-sharing"], "profit sharing"),
    (
        &[
            "on-target earnings",
            "on target earnings",
            "variable compensation",
            "variable pay",
        ],
        "variable pay",
    ),
];

/// Summarise the pay for a job from its pay field and its posting text.
/// `None` when neither states a pay figure.
pub fn summarize(pay: Option<&str>, body: Option<&str>) -> Option<PaySummary> {
    let pay = pay.map(str::trim).filter(|s| !s.is_empty());
    let mut s = match pay {
        Some(p) => from_pay_field(p),
        None => None,
    };
    if s.is_none() {
        s = body.and_then(from_body);
    }
    let mut s = s?;
    let mut hay = pay.unwrap_or("").to_lowercase();
    if let Some(b) = body {
        hay.push(' ');
        hay.push_str(&b.to_lowercase());
    }
    s.extras = extras_in(&hay, pay.unwrap_or(""));
    Some(s)
}

fn extras_in(hay: &str, pay_field: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (phrases, name) in EXTRAS {
        if phrases.iter().any(|p| hay.contains(p)) {
            out.push((*name).to_string());
        }
    }
    // "OTE" as a word, in the pay field only (in a body it is too easily part of another word).
    let field = pay_field.to_lowercase();
    let ote = field
        .split(|c: char| !c.is_alphanumeric())
        .any(|w| w == "ote");
    if ote && !out.iter().any(|e| e == "variable pay") {
        out.push("variable pay".into());
    }
    out
}

struct Nums {
    values: Vec<f64>,
    hourly: bool,
}

fn numbers(text: &str) -> Nums {
    let lower = text.to_lowercase().replace("401k", "").replace("403b", "");
    let hourly = ["/hr", "/hour", "per hour", "an hour", "hourly"]
        .iter()
        .any(|m| lower.contains(m));
    let chars: Vec<char> = lower.chars().collect();
    let mut values = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !chars[i].is_ascii_digit() {
            i += 1;
            continue;
        }
        let mut num = String::new();
        while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == ',' || chars[i] == '.') {
            if chars[i] != ',' {
                num.push(chars[i]);
            }
            i += 1;
        }
        let Ok(mut v) = num.trim_end_matches('.').parse::<f64>() else {
            continue;
        };
        if i < chars.len() && chars[i] == 'k' {
            v *= 1000.0;
        }
        let floor = if hourly { 8.0 } else { 1000.0 };
        if v >= floor {
            values.push(v);
        }
    }
    Nums { values, hourly }
}

fn is_dollars(text: &str) -> bool {
    let l = text.to_lowercase();
    let other = [
        "eur", "gbp", "cad", "aud", "chf", "sek", "inr", "nzd", "€", "£", "pln", "sgd",
    ];
    let has_other = other.iter().any(|c| l.contains(c));
    let has_usd = l.contains("usd") || l.contains('$');
    has_usd && !(has_other && !l.contains("usd")) || !has_other
}

fn from_pay_field(p: &str) -> Option<PaySummary> {
    let n = numbers(p);
    if n.values.is_empty() {
        return None;
    }
    if !is_dollars(p) {
        // Another currency: show what the posting said, shortened, and do not sort by it.
        let text: String = p.chars().take(28).collect();
        return Some(PaySummary {
            text,
            extras: vec![],
            top: None,
        });
    }
    Some(render(&n))
}

fn render(n: &Nums) -> PaySummary {
    let lo = n.values.iter().cloned().fold(f64::MAX, f64::min);
    let hi = n.values.iter().cloned().fold(0.0, f64::max);
    if n.hourly {
        let f = |v: f64| format!("${}", trim_dec(v));
        let text = if (hi - lo).abs() < 0.01 {
            format!("{}/hr", f(lo))
        } else {
            format!("{}-{}/hr", f(lo), f(hi))
        };
        return PaySummary {
            text,
            extras: vec![],
            top: Some((hi * 2080.0).round() as u32),
        };
    }
    let k = |v: f64| format!("${}k", trim_dec((v / 100.0).round() / 10.0));
    let text = if (hi - lo).abs() < 1.0 {
        k(lo)
    } else {
        format!("{}-{}", k(lo), k(hi))
    };
    PaySummary {
        text,
        extras: vec![],
        top: Some(hi.round() as u32),
    }
}

fn trim_dec(v: f64) -> String {
    let s = format!("{v:.1}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A stated range in the posting text, read only near a word that says it is pay.
fn from_body(body: &str) -> Option<PaySummary> {
    let chars: Vec<char> = body.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] != '$' {
            i += 1;
            continue;
        }
        // The dollar figure and anything that looks like the rest of a range.
        let end = (i + 60).min(chars.len());
        let span: String = chars[i..end].iter().collect();
        let mut cut = span.len();
        // Stop at the first sentence end or tag-free break that is not part of a range.
        for (idx, c) in span.char_indices().skip(1) {
            if c == '\n'
                || c == ';'
                || (c == '.' && !span[idx + 1..].starts_with(|d: char| d.is_ascii_digit()))
            {
                cut = idx;
                break;
            }
        }
        let span = &span[..cut];
        let before: String = chars[i.saturating_sub(200)..i]
            .iter()
            .collect::<String>()
            .to_lowercase();
        let near_pay = [
            "salary",
            "base",
            "pay",
            "compensation",
            "range",
            "earn",
            "wage",
        ]
        .iter()
        .any(|w| before.contains(w));
        let n = numbers(span);
        if near_pay && !n.values.is_empty() {
            // Take the first one or two figures: a range or a single number.
            let take: Vec<f64> = n.values.iter().cloned().take(2).collect();
            let picked = Nums {
                values: take,
                hourly: n.hourly,
            };
            return Some(render(&picked));
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests;
