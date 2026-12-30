//! The one page to have beside you on the day of an interview, as a PDF.

use ceevee_core::Result;

use crate::render::{escape, preamble, render_pdf, Paper};

/// One line: the main words, and a smaller note after them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub main: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub title: String,
    pub lines: Vec<Line>,
}

/// The page, already cut down to what fits on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    pub title: String,
    pub when: String,
    pub sections: Vec<Section>,
}

/// Typst source for the page. What is left at the bottom has lines to write on.
pub fn source(sheet: &Sheet, paper: Paper) -> String {
    let mut s = preamble(paper);
    s.push_str(&format!(
        "#text(size: 16pt, weight: \"bold\")[{}]\n\n",
        escape(&sheet.title)
    ));
    if !sheet.when.is_empty() {
        s.push_str(&format!("{}\n\n", escape(&sheet.when)));
    }
    for part in &sheet.sections {
        s.push_str(&format!("= {}\n", escape(&part.title)));
        for l in &part.lines {
            s.push_str(&format!("#block(below: 0.7em)[{}", escape(&l.main)));
            if !l.note.is_empty() {
                s.push_str(&format!(
                    " #text(size: 9pt, fill: luma(90))[{}]",
                    escape(&l.note)
                ));
            }
            s.push_str("]\n");
        }
    }
    s.push_str("= Notes\n#v(0.6em)\n");
    s.push_str("#for _ in range(5) { v(1.3em); line(length: 100%, stroke: 0.4pt + luma(170)) }\n");
    s
}

pub fn pdf(sheet: &Sheet, paper: Paper) -> Result<Vec<u8>> {
    render_pdf(source(sheet, paper))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whatever_is_written_prints() {
        let sheet = Sheet {
            title: "Acme: R&D #1 *lead*".into(),
            when: "Tuesday, 12 January at 10:00".into(),
            sections: vec![Section {
                title: "Ask Dana [Reed]".into(),
                lines: vec![
                    Line {
                        main: "1. What comes first?".into(),
                        note: "$5 = @you".into(),
                    },
                    Line {
                        main: "+ And then?".into(),
                        note: String::new(),
                    },
                ],
            }],
        };
        let out = pdf(&sheet, Paper::A4).unwrap();
        assert!(out.starts_with(b"%PDF"));
    }
}
