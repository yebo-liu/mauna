//! The little HTML that people write in Markdown.

/// A tag: `<img src="x.png">`, `</sub>`.
#[derive(Debug, Clone, PartialEq)]
pub struct Tag {
    /// In lower case.
    pub name: String,
    pub closes: bool,
    attributes: Vec<(String, String)>,
}

impl Tag {
    /// The tag `text` is, from `<` to `>`.
    pub fn parse(text: &str) -> Option<Self> {
        let inner = text.trim().strip_prefix('<')?.strip_suffix('>')?;
        let closes = inner.starts_with('/');
        let inner = inner.trim_start_matches('/').trim_end_matches('/');
        let end = inner
            .find(|c: char| !c.is_ascii_alphanumeric())
            .unwrap_or(inner.len());
        let name = inner[..end].to_ascii_lowercase();
        if name.is_empty() {
            return None;
        }
        let mut attributes = Vec::new();
        let mut rest = inner[end..].trim_start();
        while !rest.is_empty() {
            let stop = rest
                .find(|c: char| c == '=' || c.is_whitespace())
                .unwrap_or(rest.len());
            let key = rest[..stop].to_ascii_lowercase();
            rest = rest[stop..].trim_start();
            let mut value = "";
            if let Some(after) = rest.strip_prefix('=') {
                let after = after.trim_start();
                let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''));
                let (start, stop) = match quote {
                    Some(q) => (1, after[1..].find(q).map_or(after.len(), |i| i + 1)),
                    None => (0, after.find(char::is_whitespace).unwrap_or(after.len())),
                };
                value = &after[start..stop];
                let used = (stop + start).min(after.len());
                rest = after[used..].trim_start();
            } else if key.is_empty() {
                break;
            }
            attributes.push((key, entities(value)));
        }
        Some(Tag {
            name,
            closes,
            attributes,
        })
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// A piece of an HTML block.
#[derive(Debug, Clone, PartialEq)]
pub enum Part {
    Tag(Tag),
    Text(String),
}

/// `html` as tags and the text between them. Comments, scripts and styles
/// are left out.
pub fn parts(html: &str) -> Vec<Part> {
    let mut out = Vec::new();
    let mut rest = html;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix("<!--") {
            rest = after.find("-->").map_or("", |i| &after[i + 3..]);
            continue;
        }
        let starts_tag = rest.starts_with('<')
            && rest[1..].starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!'));
        if starts_tag {
            let end = rest.find('>').map_or(rest.len(), |i| i + 1);
            let tag = Tag::parse(&rest[..end]);
            rest = &rest[end..];
            if let Some(tag) = tag {
                if !tag.closes && matches!(tag.name.as_str(), "script" | "style") {
                    let close = format!("</{}", tag.name);
                    rest = rest
                        .to_ascii_lowercase()
                        .find(&close)
                        .map_or("", |i| &rest[i..]);
                }
                out.push(Part::Tag(tag));
            }
            continue;
        }
        // A `<` that starts no tag is text.
        let next = rest.char_indices().skip(1).find(|(_, c)| *c == '<');
        let end = next.map_or(rest.len(), |(i, _)| i);
        out.push(Part::Text(entities(&rest[..end])));
        rest = &rest[end..];
    }
    out
}

/// The entities people write.
fn entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let mut out = text.to_string();
    for (entity, c) in [
        ("&nbsp;", "\u{a0}"),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#39;", "'"),
        ("&apos;", "'"),
        ("&copy;", "©"),
        ("&middot;", "·"),
        ("&bull;", "•"),
        ("&ndash;", "–"),
        ("&mdash;", "—"),
        ("&amp;", "&"),
    ] {
        out = out.replace(entity, c);
    }
    out
}

/// An address on the web.
pub fn is_web(target: &str) -> bool {
    let target = target.to_ascii_lowercase();
    ["http:", "https:", "//", "data:"]
        .iter()
        .any(|s| target.starts_with(s))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    Sub,
    Super,
}

impl Script {
    /// `text` in small characters, when every one of it has a small form.
    pub fn of(self, text: &str) -> String {
        let (from, to) = match self {
            Script::Sub => (
                "0123456789+-−=()aehijklmnoprstuvx",
                "₀₁₂₃₄₅₆₇₈₉₊₋₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ",
            ),
            Script::Super => (
                "0123456789+-−=()abcdefghijklmnoprstuvwxyz",
                "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁻⁼⁽⁾ᵃᵇᶜᵈᵉᶠᵍʰⁱʲᵏˡᵐⁿᵒᵖʳˢᵗᵘᵛʷˣʸᶻ",
            ),
        };
        text.chars()
            .map(|c| from.chars().position(|f| f == c))
            .map(|at| at.and_then(|i| to.chars().nth(i)))
            .collect::<Option<String>>()
            .unwrap_or_else(|| text.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_and_their_attributes() {
        let tag = Tag::parse(r#"<IMG src="a b.png" alt='x "y"' width=300 hidden/>"#).unwrap();
        assert_eq!(tag.name, "img");
        assert_eq!(tag.get("src"), Some("a b.png"));
        assert_eq!(tag.get("alt"), Some("x \"y\""));
        assert_eq!(tag.get("width"), Some("300"));
        assert_eq!(tag.get("hidden"), Some(""));
        assert!(Tag::parse("</sub>").unwrap().closes);
        for odd in [
            "<>",
            "< a>",
            "<a",
            "",
            "<a =>",
            "<a b=\"c>",
            "<é>",
            "<a b='",
        ] {
            let _ = Tag::parse(odd);
        }
    }

    #[test]
    fn blocks_in_parts() {
        let found = parts("<p>a &lt; b</p><!-- no --><style>p{}</style>1 < 2 é<");
        let text: String = found
            .iter()
            .filter_map(|p| match p {
                Part::Text(t) => Some(t.as_str()),
                Part::Tag(_) => None,
            })
            .collect();
        assert_eq!(text, "a < b1 < 2 é<");
    }

    #[test]
    fn small_letters() {
        assert_eq!(Script::Sub.of("2"), "₂");
        assert_eq!(Script::Super.of("-1"), "⁻¹");
        assert_eq!(Script::Super.of("40Ar"), "40Ar", "no small A");
        let pairs = [(Script::Sub, "0123456789+-−=()aehijklmnoprstuvx")];
        for (script, all) in pairs {
            assert_ne!(script.of(all), all);
        }
    }
}
