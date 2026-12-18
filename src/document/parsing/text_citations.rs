//! Citations typed as plain text, `(Smith et al., 2020; Jones, 2019a)` or
//! `Smith and Jones (2020)`, linked to the document's reference list.
//!
//! Manuscripts often travel with their reference manager's fields converted
//! to text. When the document has a reference list (the paragraphs under a
//! "References" heading), author–year citations in the text that name its
//! entries become citations, as if a field had made them: they carry
//! `RunMeta::citation`, and each work holds its entry as `reference`.

use once_cell::sync::Lazy;
use regex::Regex;

use super::super::models::*;

/// A heading that opens the reference list.
pub(crate) fn is_reference_heading(text: &str) -> bool {
    let t = text
        .trim()
        .trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c.is_whitespace())
        .trim_end_matches(':')
        .to_lowercase();
    [
        "references",
        "reference",
        "reference list",
        "references cited",
        "cited references",
        "bibliography",
        "literature cited",
        "works cited",
    ]
    .contains(&t.as_str())
}

/// A family name: capitalised, with particles (`van Hunen`, `de la Rosa`).
/// Ends the reference of a typed citation whose work the reference list lacks.
pub const NOT_FOUND: &str = "(not found in the reference list)";

const NAME: &str = r"(?:(?:[Vv]an|[Vv]on|[Dd]e|[Dd]er|[Dd]en|[Dd]u|[Dd]a|[Dd]i|[Dd]el|[Dd]os|[Ll]e|[Ll]a)\s+)*\p{Lu}[\p{L}'’\-]*\p{L}";
const YEAR: &str = r"(?:1[6-9]|20)\d\d[a-z]?";

/// `Smith`, `Smith and Jones`, `Smith & Jones`, `Smith et al.`.
static AUTHORS: Lazy<String> = Lazy::new(|| {
    format!(r"(?P<a>{NAME})(?:\s+(?P<etal>et\s+al\.?)|\s+(?:and|&)\s+(?P<b>{NAME}))?")
});

/// One segment of a parenthetical citation: authors, then years.
static SEGMENT: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"{}\s*,?\s*(?P<years>{YEAR}(?:\s*,\s*{YEAR})*)(?:\s*,\s*pp?\.?\s*[\d\-–]+)?\s*$",
        *AUTHORS
    ))
    .unwrap()
});

/// A segment of years only, after `Li et al., 2003; 2004`.
static YEARS_ONLY: Lazy<Regex> =
    Lazy::new(|| Regex::new(&format!(r"^\s*(?P<years>{YEAR}(?:\s*,\s*{YEAR})*)\s*$")).unwrap());

/// `Smith et al. (2020)`, `Smith and Jones (2019, 2020)`.
static NARRATIVE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(&format!(
        r"{}\s+\((?P<years>{YEAR}(?:\s*[,;]\s*{YEAR})*)\)",
        *AUTHORS
    ))
    .unwrap()
});

static PARENS: Lazy<Regex> = Lazy::new(|| Regex::new(r"\(([^()]*)\)").unwrap());
static ANY_YEAR: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"\b({YEAR})\b")).unwrap());
static ENTRY_YEAR: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"\b((?:1[6-9]|20)\d\d)([a-z])?\b").unwrap());
static DOI: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\b(10\.\d{4,9}/\S+)").unwrap());
static URL: Lazy<Regex> = Lazy::new(|| Regex::new(r"https?://\S+").unwrap());

/// One entry of the reference list.
#[derive(Debug)]
struct Entry {
    /// First author's family name, lowercased.
    family: String,
    /// `2023` and the letter that tells same-year works apart.
    year: String,
    letter: Option<char>,
    /// The text before the year, lowercased: the authors.
    authors_text: String,
    authors: usize,
    item: CitedItem,
}

fn parse_entry(text: &str) -> Option<Entry> {
    let text = text.trim();
    let m = ENTRY_YEAR.captures(text)?;
    let whole = m.get(0)?;
    let year = m[1].to_string();
    let letter = m.get(2).and_then(|l| l.as_str().chars().next());
    let authors_raw = &text[..whole.start()];
    let family_raw = match authors_raw.split_once(',') {
        Some((f, _)) => f,
        None => authors_raw.split_whitespace().next().unwrap_or(""),
    }
    .trim()
    .trim_end_matches(['.', '(', ',']);
    if family_raw.is_empty() || family_raw.chars().count() > 60 {
        return None;
    }
    let pieces = authors_raw
        .split(',')
        .filter(|p| !p.trim().trim_matches(['(', '&', '.']).trim().is_empty())
        .count();
    let rest = text[whole.end()..].trim_start_matches(|c: char| ").,:; ".contains(c));
    let title = rest
        .find(". ")
        .or_else(|| rest.find("? "))
        .map(|end| &rest[..end])
        .unwrap_or(rest)
        .trim();
    let doi = DOI
        .captures(text)
        .map(|c| c[1].trim_end_matches(['.', ',', ';', ')']).to_string());
    let url = match doi {
        Some(_) => None,
        None => URL.find(text).map(|u| {
            u.as_str()
                .trim_end_matches(['.', ',', ';', ')'])
                .to_string()
        }),
    };
    Some(Entry {
        family: family_raw.to_lowercase(),
        year: year.clone(),
        letter,
        authors_text: authors_raw.to_lowercase(),
        authors: pieces.div_ceil(2).max(1),
        item: CitedItem {
            authors: vec![family_raw.to_string()],
            title: (title.chars().count() > 3).then(|| title.to_string()),
            year: Some(match letter {
                Some(l) => format!("{year}{l}"),
                None => year,
            }),
            doi,
            url,
            reference: Some(text.to_string()),
            ..CitedItem::default()
        },
    })
}

/// How a citation names its authors.
#[derive(Debug, Clone, PartialEq)]
struct Cited {
    first: String,
    second: Option<String>,
    et_al: bool,
    /// As written: `Smith et al.`.
    written: String,
}

impl Cited {
    fn from(c: &regex::Captures) -> Self {
        let a = &c["a"];
        let b = c.name("b").map(|m| m.as_str().to_string());
        let et_al = c.name("etal").is_some();
        let written = match (&b, et_al) {
            (Some(b), _) => format!("{a} and {b}"),
            (None, true) => format!("{a} et al."),
            (None, false) => a.to_string(),
        };
        Cited {
            first: a.to_string(),
            second: b,
            et_al,
            written,
        }
    }
}

/// The entry `cited` names for `year` (`2023` or `2023b`).
fn find_entry<'e>(entries: &'e [Entry], cited: &Cited, year: &str) -> Option<&'e Entry> {
    let family = cited.first.to_lowercase();
    let (digits, letter) = match year.chars().last() {
        Some(c) if c.is_ascii_lowercase() => (&year[..year.len() - 1], Some(c)),
        _ => (year, None),
    };
    entries
        .iter()
        .filter(|e| e.family == family && e.year == digits)
        .filter(|e| letter.is_none() || e.letter.is_none() || e.letter == letter)
        .max_by_key(|e| {
            let mut score = 0;
            if letter.is_some() && e.letter == letter {
                score += 3;
            }
            if let Some(b) = &cited.second {
                if e.authors_text.contains(&b.to_lowercase()) {
                    score += 2;
                }
            }
            let count_fits = match (cited.et_al, &cited.second) {
                (true, _) => e.authors >= 3,
                (false, Some(_)) => e.authors == 2,
                (false, None) => e.authors == 1,
            };
            score + usize::from(count_fits)
        })
}

fn years(text: &str) -> Vec<String> {
    ANY_YEAR
        .find_iter(text)
        .map(|m| m.as_str().to_string())
        .collect()
}

/// The works a citation names, and whether any is in the reference list.
fn items(entries: &[Entry], named: &[(Cited, Vec<String>)]) -> (Vec<CitedItem>, bool) {
    let mut found = false;
    let mut out = Vec::new();
    for (cited, years) in named {
        for year in years {
            match find_entry(entries, cited, year) {
                Some(e) => {
                    found = true;
                    out.push(e.item.clone());
                }
                None => out.push(CitedItem {
                    authors: vec![cited.first.clone()],
                    year: Some(year.clone()),
                    reference: Some(format!("{}, {year} {NOT_FOUND}", cited.written)),
                    ..CitedItem::default()
                }),
            }
        }
    }
    (out, found)
}

/// Citations in `text`: (char start, char end, citation).
fn find_citations(text: &str, entries: &[Entry]) -> Vec<(usize, usize, Citation)> {
    let mut found: Vec<(usize, usize, Citation)> = Vec::new();
    let char_at = |byte: usize| text[..byte].chars().count();
    for paren in PARENS.captures_iter(text) {
        let whole = paren.get(0).unwrap();
        let inner = &paren[1];
        if !ANY_YEAR.is_match(inner) {
            continue;
        }
        let mut named: Vec<(Cited, Vec<String>)> = Vec::new();
        for segment in inner.split(';') {
            if let Some(c) = SEGMENT.captures(segment) {
                named.push((Cited::from(&c), years(&c["years"])));
            } else if let Some(c) = YEARS_ONLY.captures(segment) {
                if let Some((last, _)) = named.last() {
                    let cited = last.clone();
                    named.push((cited, years(&c["years"])));
                }
            }
        }
        // A parenthetical citation counts even when its works are missing
        // from the reference list: the popup says so.
        let (items, _) = items(entries, &named);
        if !items.is_empty() {
            found.push((
                char_at(whole.start()),
                char_at(whole.end()),
                Citation {
                    source: CitationSource::Text,
                    bibliography: false,
                    text: whole.as_str().to_string(),
                    items,
                },
            ));
        }
    }
    for c in NARRATIVE.captures_iter(text) {
        let whole = c.get(0).unwrap();
        let (start, end) = (char_at(whole.start()), char_at(whole.end()));
        if found.iter().any(|(s, e, _)| start < *e && *s < end) {
            continue;
        }
        let (items, any) = items(entries, &[(Cited::from(&c), years(&c["years"]))]);
        if any {
            found.push((
                start,
                end,
                Citation {
                    source: CitationSource::Text,
                    bibliography: false,
                    text: whole.as_str().to_string(),
                    items,
                },
            ));
        }
    }
    found.sort_by_key(|(s, _, _)| *s);
    found
}

/// `runs` with the runs inside each span (char start, end, citation index)
/// split off and marked. A span over a deleted run or an existing citation
/// is left alone.
fn mark_runs(runs: &[FormattedRun], spans: &[(usize, usize, usize)]) -> Vec<FormattedRun> {
    let mut out = Vec::with_capacity(runs.len());
    let mut pos = 0;
    for run in runs {
        let chars: Vec<char> = run.text.chars().collect();
        let (rs, re) = (pos, pos + chars.len());
        pos = re;
        let mut cuts = vec![rs, re];
        for &(s, e, _) in spans {
            for cut in [s, e] {
                if cut > rs && cut < re {
                    cuts.push(cut);
                }
            }
        }
        cuts.sort_unstable();
        cuts.dedup();
        if chars.is_empty() {
            out.push(run.clone());
            continue;
        }
        for w in cuts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let mut piece = run.clone();
            piece.text = chars[a - rs..b - rs].iter().collect();
            if let Some(&(_, _, id)) = spans.iter().find(|&&(s, e, _)| a >= s && b <= e) {
                piece.meta.citation = Some(id);
            }
            out.push(piece);
        }
    }
    out
}

/// Spans of `text` (the runs' joined text) that are citations, as
/// (start, end, index into `citations`), pushing the citations.
fn link_runs(
    runs: &[FormattedRun],
    entries: &[Entry],
    citations: &mut Vec<Citation>,
) -> Option<Vec<FormattedRun>> {
    let text: String = runs.iter().map(|r| r.text.as_str()).collect();
    if !text.contains('(') {
        return None;
    }
    // Char ranges a citation may not cover.
    let mut blocked = Vec::new();
    let mut pos = 0;
    for run in runs {
        let len = run.text.chars().count();
        if run.is_deleted() || run.meta.citation.is_some() {
            blocked.push((pos, pos + len));
        }
        pos += len;
    }
    let mut spans = Vec::new();
    for (s, e, citation) in find_citations(&text, entries) {
        if blocked.iter().any(|&(bs, be)| s < be && bs < e) {
            continue;
        }
        citations.push(citation);
        spans.push((s, e, citations.len() - 1));
    }
    (!spans.is_empty()).then(|| mark_runs(runs, &spans))
}

fn link_cell(cell: &mut TableCell, entries: &[Entry], citations: &mut Vec<Citation>) {
    if !cell.content.contains('(') {
        return;
    }
    for (s, e, citation) in find_citations(&cell.content, entries) {
        if cell
            .marks
            .iter()
            .any(|m| s < m.start + m.len && m.start < e)
        {
            continue;
        }
        citations.push(citation);
        cell.marks.push(CellMark {
            start: s,
            len: e - s,
            meta: RunMeta {
                citation: Some(citations.len() - 1),
                ..RunMeta::default()
            },
        });
    }
    cell.marks.sort_by_key(|m| m.start);
}

/// Link the plain-text citations of `doc` to its reference list.
pub(crate) fn link(doc: &mut Document) {
    // Elements of the reference list, and its entries.
    let mut in_refs = vec![false; doc.elements.len()];
    let mut entries = Vec::new();
    let mut open: Option<u8> = None;
    for (i, element) in doc.elements.iter().enumerate() {
        if let DocumentElement::Heading { level, text, .. } = element {
            match open {
                Some(l) if *level > l => {}
                _ => open = is_reference_heading(text).then_some(*level),
            }
            continue;
        }
        if open.is_none() {
            continue;
        }
        in_refs[i] = true;
        let texts: Vec<String> = match element {
            DocumentElement::Paragraph { runs } => vec![FormattedRun::final_text(runs)],
            DocumentElement::List { items, .. } => items
                .iter()
                .map(|item| FormattedRun::final_text(&item.runs))
                .collect(),
            _ => Vec::new(),
        };
        entries.extend(texts.iter().filter_map(|t| parse_entry(t)));
    }
    if entries.is_empty() {
        return;
    }
    let mut citations = std::mem::take(&mut doc.citations);
    for (i, element) in doc.elements.iter_mut().enumerate() {
        if in_refs[i] {
            continue;
        }
        match element {
            DocumentElement::Paragraph { runs } => {
                if let Some(new) = link_runs(runs, &entries, &mut citations) {
                    *runs = new;
                }
            }
            DocumentElement::List { items, .. } => {
                for item in items {
                    if let Some(new) = link_runs(&item.runs, &entries, &mut citations) {
                        item.runs = new;
                    }
                }
            }
            DocumentElement::Table { table } => {
                for cell in table
                    .headers
                    .iter_mut()
                    .chain(table.rows.iter_mut().flatten())
                {
                    link_cell(cell, &entries, &mut citations);
                }
            }
            _ => {}
        }
    }
    doc.citations = citations;
}

#[cfg(test)]
mod tests {
    use super::*;

    const REFS: &[&str] = &[
        "Ballmer, M.D., Ito, G., van Hunen, J., Tackley, P.J., 2011. Spatial and temporal variability in Hawaiian hotspot volcanism. Nature Geoscience 4, 457-460.",
        "Carlson, R.W., Boyet, M., 2008. Composition of the Earth's interior: the importance of early events. Phil. Trans. R. Soc. A 366, 4077-4103.",
        "Davidson, P.C., Koppers, A.A.P., Sano, T., 2023a. A younger and protracted emplacement. Nature Communications 14, 1-10.",
        "Davidson, P.C., Koppers, A.A.P., Sano, T., 2023b. Ages of the Manihiki Plateau. G-cubed 24, e2022GC010.",
        "Jackson, M.G., Carlson, R.W., 2011. An ancient recipe for flood-basalt genesis. Nature 476, 316-319. https://doi.org/10.1038/nature10326",
        "Jackson, M.G., Carlson, R.W., Kurz, M.D., 2010. Evidence for the survival of the oldest terrestrial mantle reservoir. Nature 466, 853-856.",
        "Larson, R.L., 1991. Latest pulse of Earth: Evidence for a mid-Cretaceous superplume. Geology 19, 547-550.",
    ];

    fn entries() -> Vec<Entry> {
        REFS.iter().filter_map(|r| parse_entry(r)).collect()
    }

    #[test]
    fn entries_read_author_year_title_and_doi() {
        let e = entries();
        assert_eq!(e.len(), REFS.len());
        assert_eq!(e[0].family, "ballmer");
        assert_eq!(e[0].year, "2011");
        assert_eq!(e[0].authors, 4);
        assert_eq!(
            e[0].item.title.as_deref(),
            Some("Spatial and temporal variability in Hawaiian hotspot volcanism")
        );
        assert_eq!(e[1].authors, 2);
        assert_eq!(e[3].letter, Some('b'));
        assert_eq!(e[3].item.year.as_deref(), Some("2023b"));
        assert_eq!(e[4].item.doi.as_deref(), Some("10.1038/nature10326"));
        assert_eq!(e[6].authors, 1);
    }

    fn cited(text: &str) -> Vec<(String, Vec<Option<String>>)> {
        let e = entries();
        find_citations(text, &e)
            .into_iter()
            .map(|(s, end, c)| {
                let shown: String = text.chars().skip(s).take(end - s).collect();
                assert_eq!(shown, c.text);
                let titles = c.items.iter().map(|i| i.title.clone()).collect();
                (c.text, titles)
            })
            .collect()
    }

    #[test]
    fn parenthetical_citations_name_their_entries() {
        let got = cited(
            "Plumes rise (Larson, 1991; Jackson et al., 2010; Jackson and Carlson, 2011) here.",
        );
        assert_eq!(got.len(), 1);
        assert_eq!(
            got[0].0,
            "(Larson, 1991; Jackson et al., 2010; Jackson and Carlson, 2011)"
        );
        let titles: Vec<_> = got[0].1.iter().map(|t| t.clone().unwrap()).collect();
        assert_eq!(
            titles,
            vec![
                "Latest pulse of Earth: Evidence for a mid-Cretaceous superplume",
                "Evidence for the survival of the oldest terrestrial mantle reservoir",
                "An ancient recipe for flood-basalt genesis",
            ]
        );
    }

    #[test]
    fn prefixes_letters_repeated_years_and_narratives() {
        let got =
            cited("(e.g., Davidson et al., 2023b) and (Primitive Mantle, Carlson and Boyet, 2008)");
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].1, vec![Some("Ages of the Manihiki Plateau".into())]);
        assert_eq!(got[1].0, "(Primitive Mantle, Carlson and Boyet, 2008)");

        let got = cited("(Davidson et al., 2023a, 2023b)");
        assert_eq!(got[0].1.len(), 2);

        let got = cited("as Jackson and Carlson (2011) argued");
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].0, "Jackson and Carlson (2011)");

        // Works missing from the list are still cited; narrative mentions
        // and non-citations are left alone.
        assert_eq!(cited("(Smith et al., 2019)").len(), 1);
        assert!(cited("Smith et al. (2019)").is_empty());
        assert!(cited("(Fig. 2) and (~2,500 km) and (in 2011) and (No. 2019)").is_empty());
    }

    #[test]
    fn unknown_works_beside_known_ones_are_listed() {
        let e = entries();
        let found = find_citations("(Larson, 1991; Smith, 2005)", &e);
        let items = &found[0].2.items;
        assert_eq!(items.len(), 2);
        assert_eq!(
            items[1].reference.as_deref(),
            Some("Smith, 2005 (not found in the reference list)")
        );
    }

    fn para(text: &str) -> DocumentElement {
        DocumentElement::Paragraph {
            runs: vec![FormattedRun {
                text: text.into(),
                ..FormattedRun::default()
            }],
        }
    }

    fn heading(text: &str) -> DocumentElement {
        DocumentElement::Heading {
            level: 2,
            text: text.into(),
            number: None,
            comments: Vec::new(),
            page_break: false,
        }
    }

    #[test]
    fn link_marks_runs_outside_the_reference_list() {
        let mut elements = vec![
            heading("Introduction"),
            para("A pulse (Larson, 1991) and more."),
            heading("References"),
        ];
        elements.extend(REFS.iter().map(|r| para(r)));
        elements.push(heading("Figure captions"));
        elements.push(para("Figure 1. After Larson (1991)."));
        let mut doc = Document {
            title: String::new(),
            metadata: DocumentMetadata {
                file_path: String::new(),
                file_size: 0,
                word_count: 0,
                page_count: 0,
                created: None,
                modified: None,
                author: None,
            },
            elements,
            image_options: Default::default(),
            comments: vec![],
            notes: vec![],
            citations: vec![],
        };
        link(&mut doc);
        assert_eq!(doc.citations.len(), 2);
        let DocumentElement::Paragraph { runs } = &doc.elements[1] else {
            panic!()
        };
        let texts: Vec<(&str, Option<usize>)> = runs
            .iter()
            .map(|r| (r.text.as_str(), r.meta.citation))
            .collect();
        assert_eq!(
            texts,
            vec![
                ("A pulse ", None),
                ("(Larson, 1991)", Some(0)),
                (" and more.", None)
            ]
        );
        // Entries themselves are not citations; captions after the list are.
        for e in &doc.elements[3..3 + REFS.len()] {
            let DocumentElement::Paragraph { runs } = e else {
                panic!()
            };
            assert!(runs.iter().all(|r| r.meta.citation.is_none()));
        }
        assert_eq!(doc.citations[1].text, "Larson (1991)");
    }

    #[test]
    fn reference_headings() {
        assert!(is_reference_heading("References"));
        assert!(is_reference_heading("7. Reference"));
        assert!(is_reference_heading("Literature Cited:"));
        assert!(!is_reference_heading("Reference frame and plate circuit"));
    }
}
