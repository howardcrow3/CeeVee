//! Hiding a model's reasoning.
//!
//! Qwen3 and similar models write their reasoning between `<think>` and `</think>` before the
//! answer. That text is for the model, not the person, so it is removed before anything is shown.

const OPEN: &str = "<think>";
const CLOSE: &str = "</think>";

/// The answer without any `<think>...</think>` blocks. An unclosed block (the model ran out of
/// room mid-thought) is dropped too, and a stray `</think>` hides everything before it.
pub fn strip_think(text: &str) -> String {
    let mut f = ThinkFilter::default();
    let mut out = f.push(text);
    out.push_str(&f.finish());
    out.trim().to_string()
}

/// Removes think blocks from text that arrives in pieces, holding back a piece of a tag until the
/// rest of it shows up.
#[derive(Debug, Default)]
pub struct ThinkFilter {
    buf: String,
    inside: bool,
    /// True once any visible text was let through, so a leading `</think>` can be told apart.
    seen_answer: bool,
}

impl ThinkFilter {
    /// Feed the next piece; returns the part that is safe to show now.
    pub fn push(&mut self, piece: &str) -> String {
        self.buf.push_str(piece);
        let mut out = String::new();
        loop {
            if self.inside {
                if let Some(i) = self.buf.find(CLOSE) {
                    self.buf.drain(..i + CLOSE.len());
                    self.inside = false;
                } else {
                    // Keep only a possible start of the closing tag.
                    let keep = partial_suffix(&self.buf, CLOSE);
                    let cut = self.buf.len() - keep;
                    self.buf.drain(..cut);
                    break;
                }
            } else if let Some(i) = self.buf.find(OPEN) {
                out.push_str(&self.buf[..i]);
                self.buf.drain(..i + OPEN.len());
                self.inside = true;
            } else if let Some(i) = self.buf.find(CLOSE) {
                // The opening tag was never sent (the template put it in the prompt).
                if !self.seen_answer && out.trim().is_empty() {
                    out.clear();
                    self.buf.drain(..i + CLOSE.len());
                } else {
                    break;
                }
            } else {
                let keep = partial_suffix(&self.buf, OPEN).max(partial_suffix(&self.buf, CLOSE));
                let cut = self.buf.len() - keep;
                out.push_str(&self.buf[..cut]);
                self.buf.drain(..cut);
                break;
            }
        }
        if !out.trim().is_empty() {
            self.seen_answer = true;
        }
        out
    }

    /// The end of the answer: whatever was held back, unless it is inside a think block.
    pub fn finish(&mut self) -> String {
        let rest = std::mem::take(&mut self.buf);
        if self.inside {
            String::new()
        } else {
            rest
        }
    }
}

/// Length of the longest suffix of `s` that is a proper prefix of `tag`.
fn partial_suffix(s: &str, tag: &str) -> usize {
    (1..tag.len())
        .rev()
        .find(|&n| s.len() >= n && s.is_char_boundary(s.len() - n) && s.ends_with(&tag[..n]))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_a_block() {
        assert_eq!(
            strip_think("<think>\nthe user asks\n</think>\n\nHello."),
            "Hello."
        );
    }

    #[test]
    fn removes_an_empty_block_from_no_think() {
        assert_eq!(strip_think("<think>\n\n</think>\n\nHi there"), "Hi there");
    }

    #[test]
    fn drops_an_unclosed_block() {
        assert_eq!(strip_think("Sure.<think>hmm, the user"), "Sure.");
    }

    #[test]
    fn handles_a_missing_opening_tag() {
        assert_eq!(
            strip_think("reasoning here</think>The answer"),
            "The answer"
        );
    }

    #[test]
    fn leaves_plain_text_alone() {
        assert_eq!(strip_think("You have 3 jobs."), "You have 3 jobs.");
        assert_eq!(strip_think("a < b and c > d"), "a < b and c > d");
    }

    #[test]
    fn streams_across_split_tags() {
        let mut f = ThinkFilter::default();
        let mut shown = String::new();
        for p in [
            "<th",
            "ink>plan",
            " it</thi",
            "nk>You ",
            "have 2 jo",
            "bs",
            " <",
        ] {
            shown.push_str(&f.push(p));
        }
        shown.push_str(&f.finish());
        assert_eq!(shown.trim(), "You have 2 jobs <");
    }

    #[test]
    fn nothing_leaks_while_thinking() {
        let mut f = ThinkFilter::default();
        assert_eq!(f.push("<think>the user is"), "");
        assert_eq!(f.push(" asking"), "");
    }
}
