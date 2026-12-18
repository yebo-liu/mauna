//! Reference-manager fields: what an instruction is, and the works a
//! citation field describes (EndNote XML, CSL JSON from Zotero and others).

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use serde_json::Value;

use crate::document::models::{CitationSource, CitedItem};
use crate::document::parsing::prep::attribute_value;

/// What a field instruction is.
#[derive(Debug, Clone, PartialEq)]
pub enum FieldKind {
    Citation {
        source: CitationSource,
        items: Vec<CitedItem>,
        /// The text the reference manager says the field shows
        /// (`DisplayText`, `plainCitation`).
        display: Option<String>,
    },
    /// `EN.REFLIST`, `ZOTERO_BIBL`, `… CSL_BIBLIOGRAPHY`.
    Bibliography(CitationSource),
    /// `HYPERLINK "url"` → the URL; `HYPERLINK \l "name"` → `#name`.
    Hyperlink(String),
    /// `EN.CITE.DATA`: its payload belongs to the enclosing field.
    Data,
    Other,
}

/// Classify a complete instruction. `data` is the field's decoded `fldData`
/// payload (its own, or one handed up by a nested `EN.CITE.DATA` field).
pub fn classify(instr: &str, data: Option<&str>) -> FieldKind {
    let instr = instr.trim();
    let (keyword, rest) = split_word(instr);
    if keyword.eq_ignore_ascii_case("HYPERLINK") {
        return hyperlink(rest).map_or(FieldKind::Other, FieldKind::Hyperlink);
    }
    if !keyword.eq_ignore_ascii_case("ADDIN") {
        return FieldKind::Other;
    }
    // The add-in's name ends at a space or where its inline data starts.
    let rest = rest.trim_start();
    let name_len = rest
        .find(|c: char| c.is_whitespace() || c == '<' || c == '{')
        .unwrap_or(rest.len());
    let (name, body) = rest.split_at(name_len);
    let name = name.to_ascii_uppercase();
    // ASCII upper-casing keeps byte offsets, so positions carry over to `body`.
    let upper = body.to_ascii_uppercase();
    match name.as_str() {
        "EN.CITE.DATA" => FieldKind::Data,
        "EN.CITE" => {
            let xml = match data {
                Some(data) if data.contains('<') => data,
                _ => body,
            };
            let (items, display) = parse_endnote(xml);
            FieldKind::Citation {
                source: CitationSource::EndNote,
                items,
                display,
            }
        }
        "EN.REFLIST" => FieldKind::Bibliography(CitationSource::EndNote),
        "ZOTERO_BIBL" => FieldKind::Bibliography(CitationSource::Zotero),
        "ZOTERO_ITEM" => csl_citation(CitationSource::Zotero, body),
        "CSL_CITATION" => csl_citation(CitationSource::Csl, body),
        // Other add-ins (Mendeley's) name the CSL kind after their own name.
        _ if upper.contains("CSL_BIBLIOGRAPHY") => FieldKind::Bibliography(CitationSource::Csl),
        _ => match upper.find("CSL_CITATION") {
            Some(at) => csl_citation(CitationSource::Csl, &body[at..]),
            None => FieldKind::Other,
        },
    }
}

fn csl_citation(source: CitationSource, body: &str) -> FieldKind {
    let (items, display) = match (body.find('{'), body.rfind('}')) {
        (Some(open), Some(close)) if open < close => parse_csl(&body[open..=close]),
        _ => (Vec::new(), None),
    };
    FieldKind::Citation {
        source,
        items,
        display,
    }
}

/// The first whitespace-separated word and what follows it.
fn split_word(s: &str) -> (&str, &str) {
    let end = s.find(char::is_whitespace).unwrap_or(s.len());
    s.split_at(end)
}

/// The target of a HYPERLINK field: its first argument, plus `#location` for
/// `\l`. Other switches (`\o "tip"`, `\t "frame"`, `\m`, `\n`) are skipped.
fn hyperlink(args: &str) -> Option<String> {
    let mut url: Option<String> = None;
    let mut location: Option<String> = None;
    let mut args = field_arguments(args).into_iter();
    while let Some((arg, quoted)) = args.next() {
        if !quoted && arg.starts_with('\\') {
            match arg.to_ascii_lowercase().as_str() {
                "\\l" => location = args.next().map(|(a, _)| a),
                "\\o" | "\\t" => {
                    args.next();
                }
                _ => {}
            }
        } else if url.is_none() {
            url = Some(arg);
        }
    }
    let url = url.unwrap_or_default();
    let target = match location {
        Some(location) if !location.is_empty() => format!("{url}#{location}"),
        _ => url,
    };
    (!target.is_empty()).then_some(target)
}

/// Field arguments: quoted strings (with `\"` and `\\` escapes) or bare
/// words, each with whether it was quoted.
fn field_arguments(s: &str) -> Vec<(String, bool)> {
    let mut args = Vec::new();
    let mut chars = s.chars().peekable();
    loop {
        while chars.next_if(|c| c.is_whitespace()).is_some() {}
        let Some(c) = chars.next() else { break };
        let mut arg = String::new();
        if c == '"' {
            while let Some(c) = chars.next() {
                match c {
                    '"' => break,
                    '\\' if matches!(chars.peek(), Some('"' | '\\')) => {
                        arg.extend(chars.next());
                    }
                    _ => arg.push(c),
                }
            }
            args.push((arg, true));
        } else {
            arg.push(c);
            while let Some(c) = chars.next_if(|c| !c.is_whitespace()) {
                arg.push(c);
            }
            args.push((arg, false));
        }
    }
    args
}

/// What a piece of text inside a `<Cite>` belongs to.
#[derive(Debug, Clone, Copy, PartialEq)]
enum EnField {
    CiteAuthor,
    CiteYear,
    CiteRecNum,
    DisplayText,
    Author,
    Title,
    SecondaryTitle,
    FullTitle,
    Year,
    Volume,
    Number,
    Pages,
    Doi,
    Url,
    RecNumber,
}

/// The element path below `<Cite>` (and below `<record>` for record
/// fields) that each field is read from.
fn endnote_field(path: &[String]) -> Option<EnField> {
    let path: Vec<&str> = path.iter().map(String::as_str).collect();
    let cite = path.iter().rposition(|n| *n == "Cite")?;
    let below = &path[cite + 1..];
    Some(match below {
        ["Author"] => EnField::CiteAuthor,
        ["Year"] => EnField::CiteYear,
        ["RecNum"] => EnField::CiteRecNum,
        ["DisplayText"] => EnField::DisplayText,
        ["record", rest @ ..] => match rest {
            ["contributors", "authors", "author"] => EnField::Author,
            ["titles", "title"] => EnField::Title,
            ["titles", "secondary-title"] => EnField::SecondaryTitle,
            ["periodical", "full-title"] => EnField::FullTitle,
            ["dates", "year"] => EnField::Year,
            ["volume"] => EnField::Volume,
            ["number"] => EnField::Number,
            ["pages"] => EnField::Pages,
            ["electronic-resource-num"] => EnField::Doi,
            ["urls", "related-urls", "url"] => EnField::Url,
            ["rec-number"] => EnField::RecNumber,
            _ => return None,
        },
        _ => return None,
    })
}

/// A `<Cite>` being read.
#[derive(Default)]
struct CiteState {
    item: CitedItem,
    author: Option<String>,
    year: Option<String>,
    rec_num: Option<String>,
    full_title: Option<String>,
    has_record: bool,
}

impl CiteState {
    fn set(&mut self, field: EnField, text: String) {
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        // EndNote keeps database links such as `<Go to ISI>://…` among the
        // URLs; only web addresses are worth opening.
        let web = text.starts_with("http://") || text.starts_with("https://");
        if matches!(field, EnField::Url) && !web {
            return;
        }
        let item = &mut self.item;
        let slot = match field {
            EnField::Author => {
                item.authors.push(text);
                return;
            }
            EnField::DisplayText => return,
            EnField::CiteAuthor => &mut self.author,
            EnField::CiteYear => &mut self.year,
            EnField::CiteRecNum => &mut self.rec_num,
            EnField::FullTitle => &mut self.full_title,
            EnField::Title => &mut item.title,
            EnField::SecondaryTitle => &mut item.container,
            EnField::Year => &mut item.year,
            EnField::Volume => &mut item.volume,
            EnField::Number => &mut item.issue,
            EnField::Pages => &mut item.pages,
            EnField::Doi => &mut item.doi,
            EnField::Url => &mut item.url,
            EnField::RecNumber => &mut item.endnote_record,
        };
        slot.get_or_insert(text);
    }

    fn finish(self) -> CitedItem {
        let mut item = self.item;
        if item.container.is_none() {
            item.container = self.full_title;
        }
        if item.authors.is_empty() && !self.has_record {
            item.authors.extend(self.author);
        }
        if item.year.is_none() {
            item.year = self.year;
        }
        if item.endnote_record.is_none() {
            item.endnote_record = self.rec_num;
        }
        item
    }
}

/// The works in an `<EndNote>` document, and the first `DisplayText`.
pub fn parse_endnote(xml: &str) -> (Vec<CitedItem>, Option<String>) {
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(false);
    reader.config_mut().check_end_names = false;
    let mut items = Vec::new();
    let mut display: Option<String> = None;
    let mut path: Vec<String> = Vec::new();
    let mut cite: Option<CiteState> = None;
    // The field being collected, the depth it was opened at, and its text.
    let mut capture: Option<(EnField, usize, String)> = None;
    loop {
        let event = match reader.read_event() {
            Ok(Event::Eof) | Err(_) => break,
            Ok(event) => event,
        };
        match event {
            Event::Start(e) => {
                path.push(String::from_utf8_lossy(e.name().as_ref()).into_owned());
                open_endnote_element(&e, &path, &mut cite);
                if capture.is_none() && cite.is_some() {
                    if let Some(field) = endnote_field(&path) {
                        capture = Some((field, path.len(), String::new()));
                    }
                }
            }
            Event::Empty(e) => {
                path.push(String::from_utf8_lossy(e.name().as_ref()).into_owned());
                open_endnote_element(&e, &path, &mut cite);
                path.pop();
            }
            Event::End(_) => {
                if let Some((field, depth, text)) = capture.take() {
                    if depth == path.len() {
                        if field == EnField::DisplayText && display.is_none() {
                            let text = text.trim();
                            if !text.is_empty() {
                                display = Some(text.to_string());
                            }
                        }
                        if let Some(cite) = cite.as_mut() {
                            cite.set(field, text);
                        }
                    } else {
                        capture = Some((field, depth, text));
                    }
                }
                if path.pop().as_deref() == Some("Cite") {
                    if let Some(done) = cite.take() {
                        items.push(done.finish());
                    }
                }
            }
            Event::Text(e) => {
                if let Some((_, _, text)) = capture.as_mut() {
                    match e.unescape() {
                        Ok(t) => text.push_str(&t),
                        Err(_) => text.push_str(&String::from_utf8_lossy(&e)),
                    }
                }
            }
            Event::CData(e) => {
                if let Some((_, _, text)) = capture.as_mut() {
                    text.push_str(&String::from_utf8_lossy(&e));
                }
            }
            _ => {}
        }
    }
    (items, display)
}

/// Starts a `<Cite>`, and reads the attributes that carry fields.
fn open_endnote_element(e: &BytesStart, path: &[String], cite: &mut Option<CiteState>) {
    let name = e.name();
    match name.as_ref() {
        b"Cite" => *cite = Some(CiteState::default()),
        b"record" => {
            if let Some(cite) = cite.as_mut() {
                cite.has_record = true;
            }
        }
        b"ref-type" | b"key" => {
            let Some(cite) = cite.as_mut() else { return };
            let n = path.len();
            let parent = n.checked_sub(2).map(|i| path[i].as_str());
            let (attribute, slot) = match (name.as_ref(), parent) {
                (b"ref-type", Some("record")) => ("name", &mut cite.item.kind),
                (b"key", Some("foreign-keys")) => ("db-id", &mut cite.item.endnote_db),
                _ => return,
            };
            if slot.is_none() {
                *slot = e
                    .attributes()
                    .flatten()
                    .find(|a| a.key.as_ref() == attribute.as_bytes())
                    .map(|a| attribute_value(&a.value).trim().to_string())
                    .filter(|v| !v.is_empty());
            }
        }
        _ => {}
    }
}

/// The works in a CSL citation (`{"citationItems": [...]}`), and its
/// `properties.plainCitation`.
pub fn parse_csl(json: &str) -> (Vec<CitedItem>, Option<String>) {
    let Ok(root) = serde_json::from_str::<Value>(json) else {
        return (Vec::new(), None);
    };
    let items = root["citationItems"]
        .as_array()
        .map(|items| items.iter().map(csl_item).collect())
        .unwrap_or_default();
    let display = text_value(&root["properties"]["plainCitation"])
        .or_else(|| text_value(&root["properties"]["formattedCitation"]).map(|t| strip_tags(&t)))
        .or_else(|| text_value(&root["mendeley"]["plainTextFormattedCitation"]))
        .or_else(|| text_value(&root["mendeley"]["formattedCitation"]).map(|t| strip_tags(&t)));
    (items, display)
}

fn csl_item(entry: &Value) -> CitedItem {
    let zotero_uri = ["uris", "uri"].iter().find_map(|key| match &entry[*key] {
        Value::Array(uris) => uris.first().and_then(text_value),
        other => text_value(other),
    });
    CitedItem {
        zotero_uri,
        ..csl_data(&entry["itemData"])
    }
}

/// A work as CSL JSON describes it.
pub(crate) fn csl_data(data: &Value) -> CitedItem {
    let authors = data["author"]
        .as_array()
        .map(|names| names.iter().filter_map(csl_name).collect())
        .unwrap_or_default();
    CitedItem {
        authors,
        title: text_value(&data["title"]),
        year: csl_year(&data["issued"]),
        container: text_value(&data["container-title"]),
        volume: text_value(&data["volume"]),
        issue: text_value(&data["issue"]),
        pages: text_value(&data["page"]),
        doi: text_value(&data["DOI"]),
        url: text_value(&data["URL"]),
        kind: text_value(&data["type"]),
        ..CitedItem::default()
    }
}

/// "Family, Given", a literal name, or whichever part there is.
fn csl_name(name: &Value) -> Option<String> {
    if let Some(literal) = text_value(&name["literal"]) {
        return Some(literal);
    }
    let family = text_value(&name["family"]).map(|family| {
        match text_value(&name["non-dropping-particle"]) {
            Some(particle) => format!("{particle} {family}"),
            None => family,
        }
    });
    match (family, text_value(&name["given"])) {
        (Some(family), Some(given)) => Some(format!("{family}, {given}")),
        (family, given) => family.or(given),
    }
}

fn csl_year(issued: &Value) -> Option<String> {
    match &issued["date-parts"][0][0] {
        Value::Number(n) => return Some(n.to_string()),
        Value::String(s) => {
            if let Some(year) = four_digits(s) {
                return Some(year);
            }
        }
        _ => {}
    }
    ["raw", "literal"]
        .iter()
        .find_map(|key| issued[*key].as_str().and_then(four_digits))
}

/// The first run of exactly four digits.
fn four_digits(s: &str) -> Option<String> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i - start == 4 {
                return Some(s[start..i].to_string());
            }
        } else {
            i += 1;
        }
    }
    None
}

/// A JSON string or number as trimmed text; `None` when empty or absent.
fn text_value(v: &Value) -> Option<String> {
    let text = match v {
        Value::String(s) => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => return None,
    };
    (!text.is_empty()).then_some(text)
}

/// Text without HTML tags (`formattedCitation` may hold `<sup>`, `<i>`).
fn strip_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENDNOTE: &str = r#"<EndNote><Cite><Author>Smith</Author><Year>2019</Year><RecNum>12</RecNum><DisplayText><style face="superscript">1, 2</style></DisplayText><record><rec-number>12</rec-number><foreign-keys><key app="EN" db-id="abc123" timestamp="0">12</key></foreign-keys><ref-type name="Journal Article">17</ref-type><contributors><authors><author><style face="normal" font="default" size="100%">Smith, J. A.</style></author><author>O&apos;Brien, K.</author></authors></contributors><titles><title><style face="normal" font="default" size="100%">Rocks &amp; </style><style face="italic" font="default" size="100%">minerals</style></title><secondary-title>Journal of Rocks</secondary-title><alt-title>J Rocks</alt-title></titles><periodical><full-title>J. Rocks</full-title></periodical><alt-periodical><full-title>Alt</full-title></alt-periodical><pages>1-10</pages><volume>5</volume><number>2</number><dates><year><style face="normal" font="default" size="100%">2019</style></year><pub-dates><date>Feb</date></pub-dates></dates><urls><related-urls><url><style face="underline" font="default" size="100%">https://example.org/a</style></url><url>&lt;Go to ISI&gt;://000075666800047</url><url>https://example.org/b</url></related-urls></urls><electronic-resource-num> 10.1000/xyz
</electronic-resource-num></record></Cite><Cite><Author>Jones</Author><Year>2001</Year><RecNum>40</RecNum><DisplayText>second</DisplayText><record><rec-number>40</rec-number><ref-type name="Book">6</ref-type><contributors><authors><author>Jones, B.</author></authors></contributors><titles><title>A book</title></titles><periodical><full-title>Fallback Journal</full-title></periodical></record></Cite></EndNote>"#;

    #[test]
    fn endnote_records_give_works() {
        let (items, display) = parse_endnote(ENDNOTE);
        assert_eq!(display.as_deref(), Some("1, 2"));
        assert_eq!(
            items,
            vec![
                CitedItem {
                    citekey: None,
                    authors: vec!["Smith, J. A.".into(), "O'Brien, K.".into()],
                    title: Some("Rocks & minerals".into()),
                    year: Some("2019".into()),
                    container: Some("Journal of Rocks".into()),
                    volume: Some("5".into()),
                    issue: Some("2".into()),
                    pages: Some("1-10".into()),
                    doi: Some("10.1000/xyz".into()),
                    url: Some("https://example.org/a".into()),
                    kind: Some("Journal Article".into()),
                    zotero_uri: None,
                    endnote_record: Some("12".into()),
                    endnote_db: Some("abc123".into()),
                    reference: None,
                },
                CitedItem {
                    citekey: None,
                    authors: vec!["Jones, B.".into()],
                    title: Some("A book".into()),
                    year: Some("2001".into()),
                    container: Some("Fallback Journal".into()),
                    kind: Some("Book".into()),
                    endnote_record: Some("40".into()),
                    ..Default::default()
                },
            ]
        );
    }

    #[test]
    fn endnote_cite_without_a_record() {
        let (items, display) = parse_endnote(
            "<EndNote><Cite><Author>Lee</Author><Year>1999</Year></Cite><Cite></Cite></EndNote>",
        );
        assert_eq!(display, None);
        assert_eq!(
            items,
            vec![
                CitedItem {
                    citekey: None,
                    authors: vec!["Lee".into()],
                    year: Some("1999".into()),
                    ..Default::default()
                },
                CitedItem::default(),
            ]
        );
    }

    #[test]
    fn broken_endnote_xml_does_not_panic() {
        assert_eq!(parse_endnote(""), (Vec::new(), None));
        assert_eq!(parse_endnote("not xml at all"), (Vec::new(), None));
        let (items, _) = parse_endnote("<EndNote><Cite><Author>A</Author></Cite><Cite><Author>B");
        assert_eq!(items.len(), 1);
        // EndNote ends its payload with a NUL; text after the root is ignored.
        let (items, _) = parse_endnote("<EndNote><Cite><Year>2000</Year></Cite></EndNote>\0");
        assert_eq!(items[0].year.as_deref(), Some("2000"));
    }

    const CSL: &str = r#"{"citationID":"x","properties":{"formattedCitation":"(Hoffman <i>et al.</i>, 1998)","plainCitation":"(Hoffman et al., 1998)","noteIndex":0},
      "citationItems":[
        {"id":1,"uris":["http://zotero.org/users/1/items/ABC"],"itemData":{"id":1,"type":"article-journal","title":"A Neoproterozoic snowball Earth","container-title":"Science","volume":"281","issue":"5381","page":"1342-1346","DOI":"10.1126/science.281.5381.1342","URL":"https://example.org","author":[{"family":"Hoffman","given":"Paul F."},{"literal":"CAMP Consortium"},{"family":"Halverson"},{"family":"Hoff","given":"Jan","non-dropping-particle":"van"}],"issued":{"date-parts":[[1998,8,28]]}}},
        {"id":2,"uri":["http://zotero.org/users/1/items/DEF"],"itemData":{"type":"book","title":" Second ","volume":12,"issued":{"date-parts":[["2004"]]}}},
        {"id":3,"itemData":{"issued":{"raw":"Spring 1987"}}},
        {"id":4,"itemData":{"issued":{"literal":"c. 1850s"}}},
        {"id":5}
      ],"schema":"https://github.com/citation-style-language/schema/raw/master/csl-citation.json"}"#;

    #[test]
    fn csl_items_give_works() {
        let (items, display) = parse_csl(CSL);
        assert_eq!(display.as_deref(), Some("(Hoffman et al., 1998)"));
        assert_eq!(items.len(), 5);
        assert_eq!(
            items[0],
            CitedItem {
                citekey: None,
                authors: vec![
                    "Hoffman, Paul F.".into(),
                    "CAMP Consortium".into(),
                    "Halverson".into(),
                    "van Hoff, Jan".into(),
                ],
                title: Some("A Neoproterozoic snowball Earth".into()),
                year: Some("1998".into()),
                container: Some("Science".into()),
                volume: Some("281".into()),
                issue: Some("5381".into()),
                pages: Some("1342-1346".into()),
                doi: Some("10.1126/science.281.5381.1342".into()),
                url: Some("https://example.org".into()),
                kind: Some("article-journal".into()),
                zotero_uri: Some("http://zotero.org/users/1/items/ABC".into()),
                endnote_record: None,
                endnote_db: None,
                reference: None,
            }
        );
        assert_eq!(items[1].title.as_deref(), Some("Second"));
        assert_eq!(items[1].volume.as_deref(), Some("12"));
        assert_eq!(items[1].year.as_deref(), Some("2004"));
        assert_eq!(
            items[1].zotero_uri.as_deref(),
            Some("http://zotero.org/users/1/items/DEF")
        );
        assert_eq!(items[2].year.as_deref(), Some("1987"));
        assert_eq!(items[3].year.as_deref(), Some("1850"));
        assert_eq!(items[4], CitedItem::default());
    }

    #[test]
    fn csl_display_falls_back_to_formatted_citation() {
        let json = r#"{"properties":{"formattedCitation":"<sup>3</sup>"},"citationItems":[]}"#;
        assert_eq!(parse_csl(json), (Vec::new(), Some("3".to_string())));
        let mendeley =
            r#"{"citationItems":[],"mendeley":{"plainTextFormattedCitation":"(Doe 2010)"}}"#;
        assert_eq!(parse_csl(mendeley).1.as_deref(), Some("(Doe 2010)"));
        assert_eq!(parse_csl("{not json"), (Vec::new(), None));
    }

    fn citation(kind: FieldKind) -> (CitationSource, Vec<CitedItem>, Option<String>) {
        match kind {
            FieldKind::Citation {
                source,
                items,
                display,
            } => (source, items, display),
            other => panic!("not a citation: {other:?}"),
        }
    }

    #[test]
    fn endnote_citation_reads_its_payload_first() {
        let (source, items, display) = citation(classify(" ADDIN EN.CITE ", Some(ENDNOTE)));
        assert_eq!(source, CitationSource::EndNote);
        assert_eq!(items.len(), 2);
        assert_eq!(display.as_deref(), Some("1, 2"));

        // Without a payload the XML follows the keyword in the instruction.
        let instr = " ADDIN EN.CITE <EndNote><Cite><Author>Lee</Author><Year>1999</Year><DisplayText>(Lee, 1999)</DisplayText></Cite></EndNote>";
        let (_, items, display) = citation(classify(instr, None));
        assert_eq!(items[0].authors, vec!["Lee".to_string()]);
        assert_eq!(display.as_deref(), Some("(Lee, 1999)"));

        // A payload without XML does not hide the inline XML.
        let (_, items, _) = citation(classify(instr, Some("")));
        assert_eq!(items.len(), 1);

        // Keywords are case-insensitive; broken XML is still a citation.
        let (source, items, display) = citation(classify("addin en.cite <EndNote><Cite", None));
        assert_eq!(
            (source, items.len(), display),
            (CitationSource::EndNote, 0, None)
        );
        let (_, items, _) = citation(classify("ADDIN EN.CITE", None));
        assert!(items.is_empty());
    }

    #[test]
    fn endnote_data_and_bibliography() {
        assert_eq!(
            classify(" ADDIN EN.CITE.DATA ", Some(ENDNOTE)),
            FieldKind::Data
        );
        assert_eq!(
            classify(" ADDIN EN.REFLIST ", None),
            FieldKind::Bibliography(CitationSource::EndNote)
        );
    }

    #[test]
    fn zotero_and_csl_fields() {
        let (source, items, display) = citation(classify(
            &format!(" ADDIN ZOTERO_ITEM CSL_CITATION {CSL} "),
            None,
        ));
        assert_eq!(source, CitationSource::Zotero);
        assert_eq!(items.len(), 5);
        assert_eq!(display.as_deref(), Some("(Hoffman et al., 1998)"));

        let (source, items, _) = citation(classify(&format!("ADDIN CSL_CITATION {CSL}"), None));
        assert_eq!((source, items.len()), (CitationSource::Csl, 5));
        let (source, items, _) = citation(classify(
            &format!("ADDIN Mendeley Citation{{abc}} CSL_CITATION {CSL}"),
            None,
        ));
        assert_eq!((source, items.len()), (CitationSource::Csl, 5));

        // Bad JSON is still a citation, with no works.
        let (source, items, display) = citation(classify(
            "ADDIN ZOTERO_ITEM CSL_CITATION {\"citationItems\":[",
            None,
        ));
        assert_eq!(
            (source, items.len(), display),
            (CitationSource::Zotero, 0, None)
        );

        assert_eq!(
            classify(
                r#" ADDIN ZOTERO_BIBL {"uncited":[],"omitted":[],"custom":[]} CSL_BIBLIOGRAPHY "#,
                None
            ),
            FieldKind::Bibliography(CitationSource::Zotero)
        );
        assert_eq!(
            classify("ADDIN Mendeley Bibliography CSL_BIBLIOGRAPHY", None),
            FieldKind::Bibliography(CitationSource::Csl)
        );
    }

    #[test]
    fn hyperlink_fields() {
        let link = |s: &str| classify(s, None);
        assert_eq!(
            link(r#" HYPERLINK "https://example.com/a b" \o "A tip" "#),
            FieldKind::Hyperlink("https://example.com/a b".into())
        );
        assert_eq!(
            link(r#"HYPERLINK \l "_Ref123""#),
            FieldKind::Hyperlink("#_Ref123".into())
        );
        assert_eq!(
            link(r#"hyperlink \t "_blank" "https://x.org" \l "part""#),
            FieldKind::Hyperlink("https://x.org#part".into())
        );
        assert_eq!(
            link("HYPERLINK https://x.org/p?q=1"),
            FieldKind::Hyperlink("https://x.org/p?q=1".into())
        );
        assert_eq!(
            link(r#"HYPERLINK "C:\\Docs\\a \"b\".docx""#),
            FieldKind::Hyperlink(r#"C:\Docs\a "b".docx"#.into())
        );
        assert_eq!(link("HYPERLINK"), FieldKind::Other);
        assert_eq!(link(r#"HYPERLINK \o "tip only""#), FieldKind::Other);
    }

    #[test]
    fn other_fields() {
        for instr in [
            "",
            "  ",
            " PAGE ",
            "TOC \\o \"1-3\"",
            "ADDIN",
            "ADDIN SOMETHING.ELSE",
            "REF _Ref1 \\h",
            "MERGEFIELD EN.CITE",
        ] {
            assert_eq!(classify(instr, None), FieldKind::Other, "{instr:?}");
        }
    }
}
