//! Markdown files, Obsidian's notes above all, as the same [`Document`] the
//! Word loader makes. comrak reads the Markdown; this turns its tree into
//! elements in a row, with what they stand in (quotes, callouts, list items)
//! kept beside them as [`Frame`]s.

mod html;
mod inline;
pub mod links;

use std::collections::HashMap;
use std::path::Path;

use anyhow::{Context, Result};
use comrak::nodes::{AstNode, CalloutFold, ListType, NodeList, NodeValue, TableAlignment};
use comrak::{parse_document, Arena, Options};

use super::highlight;
use super::loader::{build_metadata, extract_title};
use super::models::*;
use html::{Part, Tag};
use inline::{Inline, Piece};
use links::Vault;

/// Read the Markdown file at `path`.
pub fn load(path: &Path, image_options: ImageOptions) -> Result<Document> {
    let bytes =
        std::fs::read(path).with_context(|| format!("Could not read {}", path.display()))?;
    // Bytes that are no text show as �.
    let text = String::from_utf8_lossy(&bytes);
    let mut document = parse(&text, path);
    if matches!(text, std::borrow::Cow::Owned(_)) {
        document.notice = Some("Not all of this file is UTF-8 text".into());
    }
    document.metadata.file_size = bytes.len() as u64;
    document.image_options = image_options;
    Ok(document)
}

fn options() -> Options<'static> {
    let mut options = Options::default();
    let e = &mut options.extension;
    e.strikethrough = true;
    e.table = true;
    e.autolink = true;
    e.tasklist = true;
    e.footnotes = true;
    e.inline_footnotes = true;
    e.front_matter_delimiter = Some("---".into());
    e.math_dollars = true;
    e.math_dollars_block = true;
    e.ofm_callouts = true;
    e.ofm_comments = true;
    e.ofm_block_ids = true;
    e.wikilinks_title_after_pipe = true;
    e.highlight = true;
    e.cjk_friendly_emphasis = true;
    options.parse.relaxed_tasklist_matching = true;
    options
}

/// `text`, the contents of the file at `path`.
pub fn parse(text: &str, path: &Path) -> Document {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n");
    let path = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let vault = Vault::of(&path);
    let arena = Arena::new();
    let root = parse_document(&arena, &text, &options());

    let mut reader = Reader::new(&vault);
    // Notes are numbered by their definitions, which comrak puts in the
    // order they are referred to; references need the numbers first.
    let definitions: Vec<(&AstNode, String)> = root
        .descendants()
        .filter_map(|n| match &n.data.borrow().value {
            NodeValue::FootnoteDefinition(d) => Some((n, d.name.clone())),
            _ => None,
        })
        .collect();
    for (i, (_, name)) in definitions.iter().enumerate() {
        reader.notes.insert(name.clone(), i);
    }
    reader.blocks(root);
    reader.close_details(0);

    let notes = definitions
        .iter()
        .enumerate()
        .map(|(i, (node, _))| Note {
            kind: NoteKind::Footnote,
            id: i as i64 + 1,
            number: i + 1,
            text: reader.note_text(node),
        })
        .collect();
    let words = text.split_whitespace().count();
    let mut document = Document {
        title: reader.title.take().unwrap_or_else(|| extract_title(&path)),
        metadata: build_metadata(&path, text.len() as u64, words),
        elements: reader.elements,
        image_options: ImageOptions::default(),
        comments: Vec::new(),
        notes,
        citations: reader.citations,
        frames: reader.frames,
        places: reader.places,
        notice: None,
    };
    highlight::all(&mut document.elements);
    // "(Smith et al., 2020)", when the file has a reference list.
    super::parsing::text_citations::link(&mut document);
    document
}

/// Names of pictures mauna can draw.
fn is_picture(target: &str) -> bool {
    let name = target.split(['?', '#']).next().unwrap_or(target);
    let extension = name.rsplit('.').next().unwrap_or_default();
    ["png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff", "webp"]
        .iter()
        .any(|e| extension.eq_ignore_ascii_case(e))
}

/// Makes the elements while walking comrak's tree.
struct Reader<'v> {
    vault: &'v Vault,
    title: Option<String>,
    elements: Vec<DocumentElement>,
    frames: HashMap<usize, Vec<Frame>>,
    places: HashMap<String, (usize, usize)>,
    citations: Vec<Citation>,
    /// Each footnote's number, less one, by name.
    notes: HashMap<String, usize>,
    /// What the next element stands in.
    inside: Vec<Frame>,
    /// List items waiting for the end of their list.
    items: Vec<ListItem>,
    /// `<details>` not closed yet.
    details: Vec<usize>,
}

impl<'v> Reader<'v> {
    fn new(vault: &'v Vault) -> Self {
        Reader {
            vault,
            title: None,
            elements: Vec::new(),
            frames: HashMap::new(),
            places: HashMap::new(),
            citations: Vec::new(),
            notes: HashMap::new(),
            inside: Vec::new(),
            items: Vec::new(),
            details: Vec::new(),
        }
    }

    /// Add an element; its index.
    fn add(&mut self, element: DocumentElement) -> usize {
        let index = self.elements.len();
        if !self.inside.is_empty() {
            self.frames.insert(index, self.inside.clone());
        }
        self.elements.push(element);
        index
    }

    /// Add the list items read so far.
    fn end_list(&mut self) {
        if !self.items.is_empty() {
            let items = std::mem::take(&mut self.items);
            self.add(DocumentElement::List {
                items,
                ordered: false,
            });
        }
    }

    /// What `read` adds, inside `frame`.
    fn within(&mut self, frame: Frame, read: impl FnOnce(&mut Self)) {
        self.inside.push(frame);
        let open = self.details.len();
        read(self);
        self.close_details(open);
        self.inside.pop();
    }

    fn blocks<'a>(&mut self, node: &'a AstNode<'a>) {
        for child in node.children() {
            self.block(child);
        }
    }

    fn block<'a>(&mut self, node: &'a AstNode<'a>) {
        let value = node.data.borrow().value.clone();
        match value {
            NodeValue::FrontMatter(text) => self.properties(&text),
            NodeValue::Heading(h) => self.heading(node, h.level),
            NodeValue::Paragraph => self.paragraph(node),
            NodeValue::List(list) => {
                self.list(node, &list, 0);
                self.end_list();
            }
            NodeValue::BlockQuote | NodeValue::MultilineBlockQuote(_) => {
                self.within(Frame::Quote, |r| r.blocks(node))
            }
            NodeValue::Callout(callout) => {
                let title = node
                    .children()
                    .find(|n| matches!(n.data.borrow().value, NodeValue::CalloutTitle))
                    .map(inline::text_of)
                    .filter(|t| !t.trim().is_empty())
                    .unwrap_or_else(|| capitalized(&callout.callout_type));
                let closed = callout.fold == CalloutFold::Collapsed;
                let frame = Frame::Callout(callout.callout_type.clone());
                self.within(frame, |r| {
                    let first = r.add(DocumentElement::Fold {
                        kind: callout.callout_type.clone(),
                        title: title.trim().to_string(),
                        len: 0,
                        closed,
                    });
                    for child in node.children() {
                        if !matches!(child.data.borrow().value, NodeValue::CalloutTitle) {
                            r.block(child);
                        }
                    }
                    r.close_fold(first);
                });
            }
            NodeValue::CodeBlock(code) => {
                // ```rust title="x", ```{r chunk}
                let info = code.info.trim().trim_start_matches(['{', '.']);
                let language = info
                    .split(|c: char| c.is_whitespace() || matches!(c, ',' | '{' | '}' | ':'))
                    .next()
                    .unwrap_or_default();
                self.code(&code.literal, language);
            }
            NodeValue::MathBlock(math) => self.equation(&math.literal),
            NodeValue::Table(table) => self.table(node, &table.alignments),
            NodeValue::ThematicBreak(_) => {
                self.add(DocumentElement::PageBreak);
            }
            NodeValue::HtmlBlock(html) => self.html(&html.literal),
            NodeValue::FootnoteDefinition(_)
            | NodeValue::MultilineComment(_)
            | NodeValue::LinkReferenceDefinition(_) => {}
            _ => self.blocks(node),
        }
    }

    /// The front matter: a closed fold with its names, and its lines inside.
    fn properties(&mut self, text: &str) {
        let body = text
            .trim()
            .trim_start_matches("---")
            .trim_end_matches("---")
            .trim_matches('\n');
        if body.trim().is_empty() {
            return;
        }
        let mut names = Vec::new();
        for line in body.lines() {
            let Some((name, value)) = line.split_once(':') else {
                continue;
            };
            let named = !name.is_empty() && !name.starts_with([' ', '\t', '-', '#', '"', '\'']);
            if !named {
                continue;
            }
            names.push(name.trim());
            let value = value.trim().trim_matches(['"', '\'']);
            if name.trim().eq_ignore_ascii_case("title") && !value.is_empty() {
                self.title = Some(value.to_string());
            }
        }
        self.add(DocumentElement::Fold {
            kind: "properties".into(),
            title: match names.is_empty() {
                true => "Properties".into(),
                false => format!("Properties: {}", names.join(", ")),
            },
            len: 1,
            closed: true,
        });
        // Without a language named: `highlight::all` knows what it is.
        self.add(DocumentElement::CodeBlock {
            text: body.to_string(),
            language: None,
            tokens: Vec::new(),
        });
    }

    fn heading<'a>(&mut self, node: &'a AstNode<'a>, level: u8) {
        let (runs, pictures) = self.runs(node);
        let text: String = runs.iter().map(|r| r.text.as_str()).collect();
        // Inside a quote or a list item it heads nothing of the document.
        if self.inside.is_empty() {
            self.add_heading(level, &text);
        } else {
            self.add_bold(runs);
        }
        self.pictures(pictures);
    }

    fn add_heading(&mut self, level: u8, text: &str) {
        self.add(DocumentElement::Heading {
            level,
            text: text.split_whitespace().collect::<Vec<_>>().join(" "),
            number: None,
            comments: Vec::new(),
            page_break: false,
        });
    }

    fn add_bold(&mut self, mut runs: Vec<FormattedRun>) {
        for run in &mut runs {
            run.formatting.bold = true;
        }
        if !runs.is_empty() {
            self.add(DocumentElement::Paragraph { runs });
        }
    }

    /// The runs of `node` with its pictures after them, for where a picture
    /// cannot stand in the text.
    fn runs<'a>(&mut self, node: &'a AstNode<'a>) -> (Vec<FormattedRun>, Vec<Piece>) {
        let mut runs = Vec::new();
        let mut pictures = Vec::new();
        for piece in Inline::read(self, node) {
            match piece {
                Piece::Run(run) => runs.push(run),
                Piece::Math(latex) => runs.push(plain(format!("${latex}$"))),
                Piece::Picture { .. } => pictures.push(piece),
                Piece::Place(name) => {
                    let here = (self.elements.len(), self.items.len());
                    self.places.insert(name, here);
                }
            }
        }
        (runs, pictures)
    }

    /// A paragraph; pictures and display equations in it stand by
    /// themselves.
    fn paragraph<'a>(&mut self, node: &'a AstNode<'a>) {
        let mut runs: Vec<FormattedRun> = Vec::new();
        for piece in Inline::read(self, node) {
            match piece {
                Piece::Run(run) => runs.push(run),
                Piece::Math(latex) => {
                    self.text(&mut runs);
                    self.equation(&latex);
                }
                Piece::Picture { .. } => {
                    self.text(&mut runs);
                    self.pictures(vec![piece]);
                }
                Piece::Place(name) => {
                    self.text(&mut runs);
                    let last = self.elements.len().saturating_sub(1);
                    // `^id` on a line of its own names what is before it.
                    self.places.insert(name, (last, 0));
                }
            }
        }
        self.text(&mut runs);
    }

    fn text(&mut self, runs: &mut Vec<FormattedRun>) {
        let mut runs = std::mem::take(runs);
        if let Some(last) = runs.last_mut() {
            last.text.truncate(last.text.trim_end().len());
        }
        if let Some(first) = runs.first_mut() {
            first.text = first.text.trim_start().to_string();
        }
        runs.retain(|r| !r.text.is_empty());
        if !runs.is_empty() {
            self.add(DocumentElement::Paragraph { runs });
        }
    }

    fn equation(&mut self, latex: &str) {
        let latex = latex.trim().to_string();
        self.add(DocumentElement::Equation {
            fallback: latex.clone(),
            latex,
        });
    }

    fn code(&mut self, text: &str, language: &str) {
        let text = text.strip_suffix('\n').unwrap_or(text);
        self.add(DocumentElement::CodeBlock {
            text: text.to_string(),
            language: (!language.is_empty()).then(|| language.to_string()),
            tokens: Vec::new(),
        });
    }

    fn pictures(&mut self, pictures: Vec<Piece>) {
        for picture in pictures {
            let Piece::Picture {
                target,
                wikilink,
                description,
                width,
            } = picture
            else {
                continue;
            };
            let file = match wikilink {
                true => self.vault.find(&target),
                false => self.vault.file(&links::decode(&target)),
            };
            let name = target.rsplit('/').next().unwrap_or(&target);
            let description = match description.is_empty() {
                true => links::decode(name),
                false => description,
            };
            let Some(file) = file else {
                let mut run = plain(format!("{description} (no such file: {target})"));
                run.meta.link = Some(format!("{}{target}", crate::layout::wrap::MISSING));
                self.add(DocumentElement::Paragraph { runs: vec![run] });
                continue;
            };
            // Its own size, or the one asked for: an icon is not a figure.
            let own = image::image_dimensions(&file).ok().map(|(w, _)| w);
            self.add(DocumentElement::Image {
                description,
                width: width.or(own),
                height: None,
                relationship_id: None,
                image_path: Some(file),
            });
        }
    }

    /// The items of a list and of the lists in it, one after another.
    fn list<'a>(&mut self, node: &'a AstNode<'a>, list: &NodeList, level: u8) {
        for (number, item) in (list.start..).zip(node.children()) {
            let marker = match &item.data.borrow().value {
                NodeValue::TaskItem(task) => Some(match task.symbol {
                    None => "☐".to_string(),
                    Some('x' | 'X') => "☑".to_string(),
                    Some(other) => format!("[{other}]"),
                }),
                _ if list.list_type == ListType::Ordered => Some(format!("{number}.")),
                _ => None,
            };
            self.item(item, marker, level);
        }
    }

    fn item<'a>(&mut self, node: &'a AstNode<'a>, marker: Option<String>, level: u8) {
        let width = marker.as_ref().map_or(1, |m| m.chars().count()) + 1;
        let indent = (2 * level as usize + width).min(u8::MAX as usize) as u8;
        let mut children = node.children().peekable();
        // The item's first paragraph is its text.
        let first = children.next_if(|n| matches!(n.data.borrow().value, NodeValue::Paragraph));
        let (mut runs, pictures) = first.map(|n| self.runs(n)).unwrap_or_default();
        if runs.iter().all(|r| r.text.is_empty()) {
            // Something to hang the marker on.
            runs = vec![plain(" ".into())];
        }
        self.items.push(ListItem {
            runs,
            level,
            marker,
        });
        let inside = |r: &mut Self, read: &mut dyn FnMut(&mut Self)| {
            r.end_list();
            r.within(Frame::Indent(indent), |r| read(r));
        };
        if !pictures.is_empty() {
            let mut pictures = Some(pictures);
            inside(self, &mut |r| {
                r.pictures(pictures.take().unwrap_or_default())
            });
        }
        for child in children {
            let list = match &child.data.borrow().value {
                NodeValue::List(list) => Some(list.clone()),
                _ => None,
            };
            match list {
                Some(list) => self.list(child, &list, level.saturating_add(1)),
                None => inside(self, &mut |r| r.block(child)),
            }
        }
    }

    fn table<'a>(&mut self, node: &'a AstNode<'a>, alignments: &[TableAlignment]) {
        let mut rows: Vec<Vec<TableCell>> = Vec::new();
        for row in node.children() {
            let mut cells = Vec::new();
            for (c, cell) in row.children().enumerate() {
                let (mut runs, pictures) = self.runs(cell);
                for picture in pictures {
                    if let Piece::Picture {
                        target,
                        description,
                        ..
                    } = picture
                    {
                        let words = match description.is_empty() {
                            true => target.clone(),
                            false => description,
                        };
                        let mut run = plain(words);
                        run.meta.link = Some(self.vault.link(&target));
                        runs.push(run);
                    }
                }
                let content: String = runs.iter().map(|r| r.text.as_str()).collect();
                let mut cell = TableCell::new(content);
                cell.mark(&runs);
                cell.alignment = match alignments.get(c) {
                    Some(TableAlignment::Center) => TextAlignment::Center,
                    Some(TableAlignment::Right) => TextAlignment::Right,
                    _ => TextAlignment::Left,
                };
                cells.push(cell);
            }
            rows.push(cells);
        }
        if rows.is_empty() {
            return;
        }
        let headers = rows.remove(0);
        let mut table = TableData::new(headers, rows);
        table.metadata.column_alignments = alignments
            .iter()
            .map(|a| match a {
                TableAlignment::Center => TextAlignment::Center,
                TableAlignment::Right => TextAlignment::Right,
                _ => TextAlignment::Left,
            })
            .collect();
        self.add(DocumentElement::Table { table });
    }

    /// Fold `first` holds everything added since.
    fn close_fold(&mut self, first: usize) {
        let inside = self.elements.len() - first - 1;
        if let Some(DocumentElement::Fold { len, .. }) = self.elements.get_mut(first) {
            *len = inside;
        }
    }

    /// Close the `<details>` opened after the first `keep`.
    fn close_details(&mut self, keep: usize) {
        while self.details.len() > keep {
            if let Some(first) = self.details.pop() {
                self.close_fold(first);
            }
        }
    }

    /// An HTML block: its text, with the few tags that shape a document.
    fn html(&mut self, html: &str) {
        let mut runs: Vec<FormattedRun> = Vec::new();
        let mut formatting = TextFormatting::default();
        let mut link: Option<String> = None;
        let mut summary: Option<String> = None;
        let mut heading: Option<(u8, String)> = None;
        for part in html::parts(html) {
            let tag = match part {
                Part::Text(text) => {
                    // White space is for the one who writes HTML.
                    let mut words = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    if words.is_empty() {
                        continue;
                    }
                    if let Some(summary) = &mut summary {
                        summary.push_str(&words);
                        continue;
                    }
                    if let Some((_, heading)) = &mut heading {
                        heading.push_str(&words);
                        continue;
                    }
                    if text.starts_with(char::is_whitespace) && !runs.is_empty() {
                        words.insert(0, ' ');
                    }
                    if text.ends_with(char::is_whitespace) {
                        words.push(' ');
                    }
                    let mut run = plain(words);
                    run.formatting = formatting.clone();
                    run.meta.link = link.clone();
                    runs.push(run);
                    continue;
                }
                Part::Tag(tag) => tag,
            };
            let on = !tag.closes;
            match tag.name.as_str() {
                "details" if on => {
                    self.text(&mut runs);
                    let first = self.add(DocumentElement::Fold {
                        kind: "details".into(),
                        title: "Details".into(),
                        len: 0,
                        closed: tag.get("open").is_none(),
                    });
                    self.details.push(first);
                }
                "details" => {
                    self.text(&mut runs);
                    let keep = self.details.len().saturating_sub(1);
                    self.close_details(keep);
                }
                "summary" if on => summary = Some(String::new()),
                "summary" => {
                    let words = summary.take().filter(|s| !s.is_empty());
                    let fold = self.details.last().and_then(|&i| self.elements.get_mut(i));
                    if let (Some(words), Some(DocumentElement::Fold { title, .. })) = (words, fold)
                    {
                        *title = words;
                    }
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if on => {
                    self.text(&mut runs);
                    heading = Some((tag.name.as_bytes()[1] - b'0', String::new()));
                }
                "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                    if let Some((level, text)) = heading.take().filter(|h| !h.1.is_empty()) {
                        match self.inside.is_empty() {
                            true => self.add_heading(level, &text),
                            false => self.add_bold(vec![plain(text)]),
                        }
                    }
                }
                "p" | "div" | "table" | "ul" | "ol" | "center" | "section" | "blockquote" => {
                    self.text(&mut runs)
                }
                "br" | "tr" if !runs.is_empty() => runs.push(plain("\n".into())),
                "li" if on => runs.push(plain("\n• ".into())),
                "td" | "th" if !on => runs.push(plain("  ".into())),
                "hr" => {
                    self.text(&mut runs);
                    self.add(DocumentElement::PageBreak);
                }
                "b" | "strong" => formatting.bold = on,
                "i" | "em" => formatting.italic = on,
                "code" | "pre" | "kbd" => formatting.code = on,
                "a" => link = tag.get("href").filter(|_| on).map(|u| self.vault.link(u)),
                "img" => self.html_picture(&tag, &mut runs, &link),
                _ => {}
            }
        }
        self.text(&mut runs);
    }

    fn html_picture(&mut self, tag: &Tag, runs: &mut Vec<FormattedRun>, link: &Option<String>) {
        let Some(src) = tag.get("src") else { return };
        let description = tag.get("alt").unwrap_or_default().to_string();
        if !html::is_web(src) && is_picture(src) {
            self.text(runs);
            let width = tag.get("width").and_then(|w| w.parse().ok());
            return self.pictures(vec![Piece::Picture {
                target: src.to_string(),
                wikilink: false,
                description,
                width,
            }]);
        }
        let name = match description.is_empty() {
            true => src.rsplit('/').next().unwrap_or(src).to_string(),
            false => description,
        };
        if !runs.is_empty() {
            runs.push(plain(" ".into()));
        }
        let mut run = plain(name);
        run.meta.link = link.clone().or_else(|| Some(self.vault.link(src)));
        runs.push(run);
    }

    /// A footnote's paragraphs, one on a line.
    fn note_text<'a>(&mut self, node: &'a AstNode<'a>) -> String {
        node.children()
            .map(inline::text_of)
            .map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
            .filter(|t| !t.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

fn plain(text: String) -> FormattedRun {
    FormattedRun {
        text,
        ..FormattedRun::default()
    }
}

/// `note` as a callout without a title shows it: `Note`.
fn capitalized(kind: &str) -> String {
    let mut chars = kind.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => "Note".into(),
    }
}

#[cfg(test)]
mod tests;
