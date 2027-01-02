//! Reading a spreadsheet into plain rows of cells: an `.xlsx` workbook (first sheet, with the
//! links people attach to cells) or a CSV/TSV file. No spreadsheet library: an `.xlsx` is a zip of
//! small XML files, and only a few parts of them matter here.

use std::collections::HashMap;
use std::io::Read;

use ceevee_core::{Error, Result};

/// The most rows read, so a huge file cannot flood the app.
pub const MAX_ROWS: usize = 5_000;
/// The most one unpacked part of a workbook may be.
const MAX_PART: u64 = 64 * 1024 * 1024;

/// One cell: its text, and the link attached to it, if any.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Cell {
    pub text: String,
    pub link: Option<String>,
}

/// Every row of the sheet, header row included.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Table {
    pub rows: Vec<Vec<Cell>>,
}

fn bad(why: &str) -> Error {
    Error::Invalid(format!(
        "CeeVee could not read that file ({why}). Use an .xlsx or .csv file."
    ))
}

/// Read a file's bytes: a workbook when it is a zip, otherwise text.
pub fn read(bytes: &[u8]) -> Result<Table> {
    if bytes.starts_with(b"PK") {
        read_xlsx(bytes)
    } else {
        read_text(&String::from_utf8_lossy(bytes))
    }
}

/// A CSV, or a file split by semicolons or tabs.
pub fn read_text(text: &str) -> Result<Table> {
    let text = text.trim_start_matches('\u{feff}');
    let first = text.lines().next().unwrap_or("");
    let delim = b"\t;,"
        .iter()
        .copied()
        .max_by_key(|d| first.bytes().filter(|b| b == d).count())
        .unwrap_or(b',');
    let mut rdr = csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delim)
        .from_reader(text.as_bytes());
    let mut rows = Vec::new();
    for rec in rdr.records() {
        let rec = rec.map_err(|_| bad("it is not a spreadsheet"))?;
        rows.push(
            rec.iter()
                .map(|c| Cell {
                    text: c.trim().to_string(),
                    link: None,
                })
                .collect(),
        );
        if rows.len() > MAX_ROWS {
            break;
        }
    }
    Ok(Table { rows })
}

fn part(zip: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>, name: &str) -> Option<String> {
    let f = zip.by_name(name).ok()?;
    let mut s = String::new();
    f.take(MAX_PART).read_to_string(&mut s).ok()?;
    Some(s)
}

fn read_xlsx(bytes: &[u8]) -> Result<Table> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes))
        .map_err(|_| bad("it is not a workbook"))?;
    // The first sheet: workbook order is the order of the sheet files for ordinary exports.
    let mut sheets: Vec<String> = zip
        .file_names()
        .filter_map(|n| n.ok().map(|n| n.into_owned()))
        .filter(|n| n.starts_with("xl/worksheets/sheet") && n.ends_with(".xml"))
        .collect();
    sheets.sort_by_key(|n| {
        n.trim_start_matches("xl/worksheets/sheet")
            .trim_end_matches(".xml")
            .parse::<u32>()
            .unwrap_or(u32::MAX)
    });
    let sheet_name = sheets
        .first()
        .cloned()
        .ok_or_else(|| bad("it has no sheet"))?;
    let sheet = part(&mut zip, &sheet_name).ok_or_else(|| bad("the sheet is unreadable"))?;
    let strings = part(&mut zip, "xl/sharedStrings.xml")
        .map(|s| shared_strings(&s))
        .unwrap_or_default();
    let rels_name = sheet_name.replace("worksheets/", "worksheets/_rels/") + ".rels";
    let rels = part(&mut zip, &rels_name)
        .map(|r| relationships(&r))
        .unwrap_or_default();
    Ok(Table {
        rows: sheet_rows(&sheet, &strings, &rels),
    })
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&#10;", "\n")
        .replace("&#13;", "")
        .replace("&amp;", "&")
}

/// The value of `name="…"` inside one tag's attributes.
fn attr(tag: &str, name: &str) -> Option<String> {
    let key = format!(" {name}=\"");
    let i = tag.find(&key)? + key.len();
    let j = tag[i..].find('"')?;
    Some(unescape(&tag[i..i + j]))
}

/// All the `<t>…</t>` text inside one block, joined (rich text is split into runs).
fn texts(block: &str) -> String {
    let mut out = String::new();
    let mut rest = block;
    while let Some(i) = rest.find("<t") {
        let after = &rest[i + 2..];
        // `<t>` or `<t xml:space="preserve">`, not `<tr>` or `<top>`.
        if !(after.starts_with('>') || after.starts_with(' ')) {
            rest = after;
            continue;
        }
        let Some(open_end) = after.find('>') else {
            break;
        };
        if after[..open_end].ends_with('/') {
            rest = &after[open_end..];
            continue;
        }
        let body = &after[open_end + 1..];
        let Some(close) = body.find("</t>") else {
            break;
        };
        out.push_str(&unescape(&body[..close]));
        rest = &body[close + 4..];
    }
    out
}

fn shared_strings(xml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find("<si") {
        let after = &rest[i + 3..];
        if !(after.starts_with('>') || after.starts_with(' ') || after.starts_with('/')) {
            rest = after;
            continue;
        }
        let Some(end) = after.find("</si>") else {
            break;
        };
        out.push(texts(&after[..end]));
        rest = &after[end + 5..];
    }
    out
}

/// Relationship id to link target, for the sheet's hyperlinks.
fn relationships(xml: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for tag in xml.split("<Relationship ").skip(1) {
        let tag = tag.split('>').next().unwrap_or("");
        let tag = format!(" {tag}");
        if let (Some(id), Some(target)) = (attr(&tag, "Id"), attr(&tag, "Target")) {
            out.insert(id, target);
        }
    }
    out
}

/// Column letters to a zero-based index: `A` is 0, `AB` is 27.
fn column(reference: &str) -> usize {
    reference
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .fold(0, |n, c| {
            n * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1)
        })
        .saturating_sub(1)
}

fn row_number(reference: &str) -> usize {
    reference
        .trim_start_matches(|c: char| c.is_ascii_alphabetic())
        .parse::<usize>()
        .unwrap_or(0)
}

/// The first quoted argument of `HYPERLINK("https://…","text")`.
fn formula_link(f: &str) -> Option<String> {
    let f = unescape(f);
    let rest = f.trim().strip_prefix("HYPERLINK(")?;
    let rest = rest.trim_start().strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_string())
}

fn sheet_rows(sheet: &str, strings: &[String], rels: &HashMap<String, String>) -> Vec<Vec<Cell>> {
    // Links attached to cells: `<hyperlink ref="B2" r:id="rId1"/>`.
    let mut links: HashMap<String, String> = HashMap::new();
    for tag in sheet.split("<hyperlink ").skip(1) {
        let tag = format!(" {}", tag.split('>').next().unwrap_or(""));
        if let (Some(r), Some(id)) = (attr(&tag, "ref"), attr(&tag, "r:id")) {
            if let Some(target) = rels.get(&id) {
                links.insert(r, target.clone());
            }
        }
    }
    let mut cells: HashMap<(usize, usize), Cell> = HashMap::new();
    let (mut max_row, mut max_col) = (0, 0);
    let mut rest = sheet;
    while let Some(i) = rest.find("<c ") {
        let after = &rest[i + 3..];
        let Some(tag_end) = after.find('>') else {
            break;
        };
        let tag = format!(" {}", &after[..tag_end]);
        let (body, next) = if after[..tag_end].ends_with('/') {
            ("", &after[tag_end + 1..])
        } else {
            let b = &after[tag_end + 1..];
            let end = b.find("</c>").unwrap_or(b.len());
            (&b[..end], &b[(end + 4).min(b.len())..])
        };
        rest = next;
        let Some(r) = attr(&tag, "r") else { continue };
        let (row, col) = (row_number(&r), column(&r));
        if row == 0 || row > MAX_ROWS + 1 {
            continue;
        }
        let kind = attr(&tag, "t").unwrap_or_default();
        let value = body
            .split_once("<v>")
            .and_then(|(_, v)| v.split_once("</v>"))
            .map(|(v, _)| unescape(v));
        let text = match kind.as_str() {
            "s" => value
                .and_then(|v| v.trim().parse::<usize>().ok())
                .and_then(|n| strings.get(n).cloned())
                .unwrap_or_default(),
            "inlineStr" => texts(body),
            _ => value.unwrap_or_default(),
        };
        let formula = body
            .split_once("<f>")
            .or_else(|| body.split_once("<f "))
            .map(|(_, f)| f.split_once('>').map_or(f, |(_, x)| x))
            .and_then(|f| f.split("</f>").next())
            .and_then(formula_link);
        let link = links.get(&r).cloned().or(formula);
        if text.trim().is_empty() && link.is_none() {
            continue;
        }
        max_row = max_row.max(row);
        max_col = max_col.max(col + 1);
        cells.insert(
            (row - 1, col),
            Cell {
                text: text.trim().to_string(),
                link,
            },
        );
    }
    (0..max_row)
        .map(|r| {
            (0..max_col)
                .map(|c| cells.remove(&(r, c)).unwrap_or_default())
                .collect()
        })
        .collect()
}
