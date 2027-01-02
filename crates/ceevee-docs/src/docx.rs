//! Resumes and cover letters as Word files. A .docx is a zip of XML parts; these are written by
//! hand with real Word styles and lists, so the file can be edited like one typed in Word and
//! read by the software employers use.

use std::io::{Cursor, Write};

use ceevee_core::{Error, Result};
use serde_json::Value;
use zip::write::SimpleFileOptions;

use crate::render::{list, text, Paper};

/// Page size and side margin in twentieths of a point.
fn page(paper: Paper) -> (u32, u32, u32) {
    match paper {
        Paper::UsLetter => (12240, 15840, 1152),
        Paper::A4 => (11906, 16838, 1152),
    }
}

/// Text made safe for XML. Control characters are not allowed in XML at all, so they go.
fn xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push(' '),
            c if c.is_control() || matches!(c, '\u{FFFE}' | '\u{FFFF}') => {}
            c => out.push(c),
        }
    }
    out
}

/// A run of text. Line breaks inside it stay line breaks.
fn run(s: &str, bold: bool) -> String {
    let props = if bold { "<w:rPr><w:b/></w:rPr>" } else { "" };
    let lines: Vec<String> = s
        .lines()
        .map(|l| format!("<w:t xml:space=\"preserve\">{}</w:t>", xml(l)))
        .collect();
    format!("<w:r>{props}{}</w:r>", lines.join("<w:br/>"))
}

fn para(style: &str, runs: &str) -> String {
    format!("<w:p><w:pPr><w:pStyle w:val=\"{style}\"/></w:pPr>{runs}</w:p>")
}

/// A line with something at the left and the dates at the right edge.
fn dated(left: &str, right: &str) -> String {
    let right = if right.is_empty() {
        String::new()
    } else {
        format!("<w:r><w:tab/></w:r>{}", run(right, false))
    };
    para("Entry", &format!("{left}{right}"))
}

fn joined(parts: &[&str], with: &str) -> String {
    let full: Vec<&str> = parts.iter().copied().filter(|p| !p.is_empty()).collect();
    full.join(with)
}

/// Bold first part, then the rest after a comma, leaving out whatever is empty.
fn bold_then(first: &str, rest: &str) -> String {
    match (first.is_empty(), rest.is_empty()) {
        (true, _) => run(rest, false),
        (false, true) => run(first, true),
        (false, false) => run(first, true) + &run(&format!(", {rest}"), false),
    }
}

fn resume_body(resume: &Value) -> String {
    let mut s = String::new();
    let basics = resume.get("basics").unwrap_or(&Value::Null);
    s += &para("Title", &run(text(basics, "name"), false));
    let city = text(basics.get("location").unwrap_or(&Value::Null), "city");
    let contact = joined(&[text(basics, "email"), text(basics, "phone"), city], " | ");
    if !contact.is_empty() {
        s += &para("Contact", &run(&contact, false));
    }
    let heading = |t: &str| para("Heading1", &run(t, false));
    let summary = text(basics, "summary");
    if !summary.is_empty() {
        s += &heading("Summary");
        s += &para("Normal", &run(summary, false));
    }
    let work = list(resume, "work");
    if !work.is_empty() {
        s += &heading("Experience");
        for job in work {
            let end = match text(job, "endDate") {
                "" => "Present",
                e => e,
            };
            let dates = match text(job, "startDate") {
                "" => text(job, "endDate").to_string(),
                start => format!("{start} to {end}"),
            };
            s += &dated(&bold_then(text(job, "position"), text(job, "name")), &dates);
            for h in list(job, "highlights").iter().filter_map(Value::as_str) {
                s += &para("ListBullet", &run(h, false));
            }
        }
    }
    let edu = list(resume, "education");
    if !edu.is_empty() {
        s += &heading("Education");
        for e in edu {
            let degree = joined(&[text(e, "studyType"), text(e, "area")], " ");
            s += &dated(
                &bold_then(text(e, "institution"), &degree),
                text(e, "endDate"),
            );
        }
    }
    let skills = list(resume, "skills");
    if !skills.is_empty() {
        s += &heading("Skills");
        for g in skills {
            let words: Vec<&str> = list(g, "keywords")
                .iter()
                .filter_map(Value::as_str)
                .collect();
            let name = text(g, "name");
            let label = if name.is_empty() {
                String::new()
            } else {
                run(&format!("{name}: "), true)
            };
            s += &para("Normal", &(label + &run(&words.join(", "), false)));
        }
    }
    s
}

fn letter_body(body: &str) -> String {
    body.replace("\r\n", "\n")
        .split("\n\n")
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(|p| para("Letter", &run(p, false)))
        .collect()
}

const NS: &str = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\"";
const HEAD: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

fn styles(right_edge: u32) -> String {
    // Georgia comes with both Windows and macOS.
    format!(
        "{HEAD}<w:styles {NS}>\
<w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii=\"Georgia\" w:hAnsi=\"Georgia\" w:cs=\"Georgia\"/><w:sz w:val=\"20\"/><w:lang w:val=\"en-US\"/></w:rPr></w:rPrDefault>\
<w:pPrDefault><w:pPr><w:spacing w:after=\"60\" w:line=\"259\" w:lineRule=\"auto\"/></w:pPr></w:pPrDefault></w:docDefaults>\
<w:style w:type=\"paragraph\" w:default=\"1\" w:styleId=\"Normal\"><w:name w:val=\"Normal\"/><w:qFormat/></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Title\"><w:name w:val=\"Title\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:spacing w:after=\"40\"/><w:jc w:val=\"center\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"38\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"Contact\"><w:name w:val=\"Contact\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:jc w:val=\"center\"/></w:pPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"Heading1\"><w:name w:val=\"heading 1\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"Normal\"/><w:qFormat/><w:pPr><w:keepNext/><w:pBdr><w:bottom w:val=\"single\" w:sz=\"4\" w:space=\"1\" w:color=\"auto\"/></w:pBdr><w:spacing w:before=\"220\" w:after=\"100\"/><w:outlineLvl w:val=\"0\"/></w:pPr><w:rPr><w:b/><w:sz w:val=\"23\"/></w:rPr></w:style>\
<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"Entry\"><w:name w:val=\"Entry\"/><w:basedOn w:val=\"Normal\"/><w:next w:val=\"ListBullet\"/><w:pPr><w:keepLines/><w:tabs><w:tab w:val=\"right\" w:pos=\"{right_edge}\"/></w:tabs><w:spacing w:before=\"100\" w:after=\"40\"/></w:pPr></w:style>\
<w:style w:type=\"paragraph\" w:styleId=\"ListBullet\"><w:name w:val=\"List Bullet\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:numPr><w:numId w:val=\"1\"/></w:numPr><w:spacing w:after=\"30\"/><w:contextualSpacing/></w:pPr></w:style>\
<w:style w:type=\"paragraph\" w:customStyle=\"1\" w:styleId=\"Letter\"><w:name w:val=\"Letter\"/><w:basedOn w:val=\"Normal\"/><w:pPr><w:spacing w:after=\"200\"/></w:pPr><w:rPr><w:sz w:val=\"21\"/></w:rPr></w:style>\
</w:styles>"
    )
}

const TYPES: &str = "<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\">\
<Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
<Default Extension=\"xml\" ContentType=\"application/xml\"/>\
<Override PartName=\"/word/document.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml\"/>\
<Override PartName=\"/word/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml\"/>\
<Override PartName=\"/word/numbering.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml\"/>\
</Types>";

const RELS: &str = "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument\" Target=\"word/document.xml\"/>\
</Relationships>";

const DOC_RELS: &str = "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">\
<Relationship Id=\"rId1\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles\" Target=\"styles.xml\"/>\
<Relationship Id=\"rId2\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering\" Target=\"numbering.xml\"/>\
</Relationships>";

fn numbering() -> String {
    format!(
        "{HEAD}<w:numbering {NS}><w:abstractNum w:abstractNumId=\"0\"><w:multiLevelType w:val=\"hybridMultilevel\"/>\
<w:lvl w:ilvl=\"0\"><w:start w:val=\"1\"/><w:numFmt w:val=\"bullet\"/><w:pStyle w:val=\"ListBullet\"/><w:lvlText w:val=\"\u{2022}\"/><w:lvlJc w:val=\"left\"/>\
<w:pPr><w:ind w:left=\"360\" w:hanging=\"240\"/></w:pPr></w:lvl></w:abstractNum>\
<w:num w:numId=\"1\"><w:abstractNumId w:val=\"0\"/></w:num></w:numbering>"
    )
}

fn package(body: &str, paper: Paper) -> Result<Vec<u8>> {
    let (w, h, side) = page(paper);
    let document = format!(
        "{HEAD}<w:document {NS}><w:body>{body}<w:sectPr><w:pgSz w:w=\"{w}\" w:h=\"{h}\"/>\
<w:pgMar w:top=\"1008\" w:right=\"{side}\" w:bottom=\"1008\" w:left=\"{side}\" w:header=\"720\" w:footer=\"720\" w:gutter=\"0\"/></w:sectPr></w:body></w:document>"
    );
    let parts = [
        ("[Content_Types].xml", format!("{HEAD}{TYPES}")),
        ("_rels/.rels", format!("{HEAD}{RELS}")),
        ("word/document.xml", document),
        ("word/_rels/document.xml.rels", format!("{HEAD}{DOC_RELS}")),
        ("word/styles.xml", styles(w - 2 * side)),
        ("word/numbering.xml", numbering()),
    ];
    let fail = |e: String| Error::Other(format!("could not write the Word file: {e}"));
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, text) in parts {
        zip.start_file(name, SimpleFileOptions::default())
            .map_err(|e| fail(e.to_string()))?;
        zip.write_all(text.as_bytes())
            .map_err(|e| fail(e.to_string()))?;
    }
    Ok(zip.finish().map_err(|e| fail(e.to_string()))?.into_inner())
}

pub fn resume_docx(resume: &Value, paper: Paper) -> Result<Vec<u8>> {
    package(&resume_body(resume), paper)
}

pub fn letter_docx(body: &str, paper: Paper) -> Result<Vec<u8>> {
    package(&letter_body(body), paper)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Read;

    fn part(file: Vec<u8>, name: &str) -> String {
        let mut z = zip::ZipArchive::new(Cursor::new(file)).unwrap();
        let mut s = String::new();
        z.by_name(name).unwrap().read_to_string(&mut s).unwrap();
        s
    }

    #[test]
    fn a_resume_has_its_sections_as_word_headings_and_real_bullets() {
        let r = json!({
            "basics": {"name": "Ada & Co", "email": "a@b.co", "summary": "Builds <things>."},
            "work": [{"name": "Acme", "position": "Engineer", "startDate": "2020", "highlights": ["Led \"x\""]}],
            "education": [{"institution": "MIT", "studyType": "BS", "area": "Math", "endDate": "2019"}],
            "skills": [{"name": "Tools", "keywords": ["Rust", "SQL"]}]
        });
        let x = part(
            resume_docx(&r, Paper::UsLetter).unwrap(),
            "word/document.xml",
        );
        assert!(x.contains("Ada &amp; Co"));
        assert!(x.contains("Builds &lt;things&gt;."));
        assert!(x.contains("2020 to Present"));
        assert!(x.contains("Led &quot;x&quot;"));
        assert_eq!(x.matches("w:val=\"Heading1\"").count(), 4);
        assert_eq!(x.matches("w:val=\"ListBullet\"").count(), 1);
        assert!(x.contains("w:w=\"12240\""));
    }

    #[test]
    fn missing_details_leave_no_stray_commas_or_dates() {
        let r = json!({"basics": {"name": "Ada"}, "work": [{"position": "Engineer"}, {"name": "Acme"}]});
        let x = part(resume_docx(&r, Paper::A4).unwrap(), "word/document.xml");
        assert!(!x.contains(", "));
        assert!(!x.contains("Present"));
        assert!(x.contains("w:w=\"11906\""));
    }

    #[test]
    fn a_letter_keeps_its_paragraphs_and_line_breaks_and_drops_control_characters() {
        let x = part(
            letter_docx(
                "Dear team,\r\n\r\nHi\u{0007}.\n\n\n\nBest,\nAda",
                Paper::UsLetter,
            )
            .unwrap(),
            "word/document.xml",
        );
        assert_eq!(x.matches("<w:p>").count(), 3);
        assert_eq!(x.matches("<w:br/>").count(), 1);
        assert!(x.contains(">Hi.<"));
    }
}
