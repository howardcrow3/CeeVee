//! A tiny reader for the simple XML job feeds (Teamtailor, Personio). It is not a general XML
//! parser: it finds repeated blocks and the text of a tag inside one, which is all a feed needs.

/// The inner text of every `<tag>…</tag>` block in `xml`, in order. Self-closing tags have none.
pub fn blocks<'a>(xml: &'a str, tag: &str) -> Vec<&'a str> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&open) {
        let after = &rest[i + open.len()..];
        let Some(j) = after.find(&close) else { break };
        out.push(&after[..j]);
        rest = &after[j + close.len()..];
    }
    out
}

fn decode(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// The text of the first `<tag>` in a block, with CDATA unwrapped and entities decoded.
pub fn text(block: &str, tag: &str) -> Option<String> {
    let inner = blocks(block, tag).into_iter().next()?.trim();
    let t = match inner.strip_prefix("<![CDATA[") {
        Some(c) => c.strip_suffix("]]>").unwrap_or(c).to_string(),
        None => decode(inner),
    };
    let t = t.trim();
    (!t.is_empty()).then(|| t.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_blocks_and_text() {
        let x = "<a><i><t>One &amp; Two</t><d><![CDATA[<p>Hi</p>]]></d><e/></i><i><t> </t></i></a>";
        let b = blocks(x, "i");
        assert_eq!(b.len(), 2);
        assert_eq!(text(b[0], "t").as_deref(), Some("One & Two"));
        assert_eq!(text(b[0], "d").as_deref(), Some("<p>Hi</p>"));
        assert_eq!(text(b[0], "e"), None);
        assert_eq!(text(b[1], "t"), None);
        assert!(blocks("<a>", "i").is_empty());
    }
}
