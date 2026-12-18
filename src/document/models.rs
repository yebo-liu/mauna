//! Core data structures for document representation
//!
//! This module defines all the public types used to represent a parsed document,
//! including elements, formatting, tables, and metadata.

use serde::{Deserialize, Serialize};

// Type aliases for convenience
pub type TableRows = Vec<Vec<TableCell>>;
pub type NumberingInfo = (i32, u8);

/// Image rendering options
#[derive(Debug, Clone, Default)]
pub struct ImageOptions {
    pub enabled: bool,
    pub max_width: Option<u32>,
    pub max_height: Option<u32>,
    pub scale: Option<f32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Document {
    pub title: String,
    pub metadata: DocumentMetadata,
    pub elements: Vec<DocumentElement>,
    #[serde(skip)]
    pub image_options: ImageOptions,
    /// Comments and replies, in Word's order. `RunMeta::comments` indexes this.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<Comment>,
    /// Footnotes and endnotes. `RunMeta::note` indexes this.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<Note>,
    /// Citation and bibliography fields. `RunMeta::citation` indexes this.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub citations: Vec<Citation>,
}

/// A Word comment or reply.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Comment {
    /// Word's comment id.
    pub id: usize,
    pub author: String,
    /// ISO 8601, as Word stores it (may be empty).
    pub date: String,
    /// Paragraphs joined with newlines.
    pub text: String,
    /// Index in `Document::comments` of the comment this replies to.
    pub parent: Option<usize>,
    /// Marked resolved ("done") in Word.
    pub done: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoteKind {
    Footnote,
    Endnote,
}

/// A footnote or endnote.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Note {
    pub kind: NoteKind,
    /// Word's note id.
    pub id: i64,
    /// The number shown at the reference, counted per kind from 1.
    pub number: usize,
    /// Paragraphs joined with newlines.
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CitationSource {
    /// `ADDIN EN.CITE` / `EN.REFLIST`
    EndNote,
    /// `ADDIN ZOTERO_ITEM` / `ZOTERO_BIBL`
    Zotero,
    /// `ADDIN CSL_CITATION` / `CSL_BIBLIOGRAPHY` without Zotero's prefix (Mendeley and others)
    Csl,
    /// Typed as text, `(Smith et al., 2020)`, and found in the reference list
    Text,
}

/// A citation field, or the bibliography field a reference manager keeps.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Citation {
    pub source: CitationSource,
    /// True for the bibliography field (`EN.REFLIST`, `ZOTERO_BIBL`).
    pub bibliography: bool,
    /// The text Word shows for the field.
    pub text: String,
    /// The cited works (empty for a bibliography).
    pub items: Vec<CitedItem>,
}

/// One cited work, as far as the field describes it.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct CitedItem {
    /// "Family, Given" (or a literal name), in order.
    pub authors: Vec<String>,
    pub title: Option<String>,
    pub year: Option<String>,
    /// Journal or book title.
    pub container: Option<String>,
    pub volume: Option<String>,
    pub issue: Option<String>,
    pub pages: Option<String>,
    pub doi: Option<String>,
    pub url: Option<String>,
    /// Item type, e.g. "Journal Article" or "article-journal".
    pub kind: Option<String>,
    /// Zotero item URI (`http://zotero.org/users/.../items/KEY`).
    pub zotero_uri: Option<String>,
    /// EndNote record number and library id.
    pub endnote_record: Option<String>,
    pub endnote_db: Option<String>,
    /// The entry as the document's reference list writes it (for citations
    /// typed as text).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

impl CitedItem {
    /// A work cited in the text that the reference list lacks.
    pub fn is_missing(&self) -> bool {
        use super::parsing::text_citations::NOT_FOUND;
        self.reference
            .as_deref()
            .is_some_and(|r| r.ends_with(NOT_FOUND))
    }
}

/// A tracked change.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Revision {
    pub kind: RevisionKind,
    pub author: String,
    pub date: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RevisionKind {
    #[default]
    Insert,
    Delete,
}

/// What a run carries besides text and formatting.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct RunMeta {
    /// Inserted or deleted with tracked changes. Deleted runs are kept so a
    /// review view can show them; readers of the final text skip them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<Revision>,
    /// Comments whose range covers this run (indices into `Document::comments`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub comments: Vec<usize>,
    /// Hyperlink target: a URL, or `#bookmark` for a link inside the document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// Part of a citation or bibliography field (index into `Document::citations`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub citation: Option<usize>,
    /// The reference mark of a note (index into `Document::notes`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<usize>,
    /// A Word page starts here (where Word last laid the page out, or at a
    /// page break). Set on an empty run at that spot.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub page_break: bool,
}

impl RunMeta {
    pub fn is_empty(&self) -> bool {
        *self == RunMeta::default()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentMetadata {
    pub file_path: String,
    pub file_size: u64,
    pub word_count: usize,
    pub page_count: usize,
    pub created: Option<String>,
    pub modified: Option<String>,
    pub author: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DocumentElement {
    Heading {
        level: u8,
        text: String,
        number: Option<String>,
        /// Comments on the heading (indices into `Document::comments`).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        comments: Vec<usize>,
        /// A Word page starts in this heading.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        page_break: bool,
    },
    Paragraph {
        runs: Vec<FormattedRun>,
    },
    List {
        items: Vec<ListItem>,
        ordered: bool,
    },
    Table {
        table: TableData,
    },
    Image {
        description: String,
        width: Option<u32>,
        height: Option<u32>,
        relationship_id: Option<String>, // Link to DOCX relationship for image extraction
        image_path: Option<std::path::PathBuf>, // Path to extracted image file
    },
    Equation {
        latex: String,
        fallback: String,
    },
    CodeBlock {
        text: String,
    },
    TextBox {
        lines: Vec<String>,
    },
    PageBreak,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct TextFormatting {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub font_size: Option<f32>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FormattedRun {
    pub text: String,
    pub formatting: TextFormatting,
    #[serde(default, skip_serializing_if = "RunMeta::is_empty")]
    pub meta: RunMeta,
}

impl FormattedRun {
    /// Deleted with tracked changes: not part of the final text.
    pub fn is_deleted(&self) -> bool {
        matches!(
            &self.meta.change,
            Some(Revision {
                kind: RevisionKind::Delete,
                ..
            })
        )
    }

    /// The text of the runs that are not deleted.
    pub fn final_text(runs: &[FormattedRun]) -> String {
        runs.iter()
            .filter(|r| !r.is_deleted())
            .map(|r| r.text.as_str())
            .collect()
    }

    /// Consolidate adjacent runs with identical formatting into single runs
    pub fn consolidate_runs(runs: Vec<FormattedRun>) -> Vec<FormattedRun> {
        if runs.is_empty() {
            return runs;
        }

        let mut consolidated = Vec::new();
        let mut current_run = runs[0].clone();

        for run in runs.into_iter().skip(1) {
            if current_run.formatting == run.formatting && current_run.meta == run.meta {
                // Same formatting - merge the text
                current_run.text.push_str(&run.text);
            } else {
                // Different formatting - push current and start new
                consolidated.push(current_run);
                current_run = run;
            }
        }

        // last run
        consolidated.push(current_run);
        consolidated
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ListItem {
    pub runs: Vec<FormattedRun>,
    pub level: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableData {
    pub headers: Vec<TableCell>,
    pub rows: Vec<Vec<TableCell>>,
    pub metadata: TableMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableCell {
    pub content: String,
    pub alignment: TextAlignment,
    pub formatting: TextFormatting,
    pub data_type: CellDataType,
    /// Parts of `content` that carry run metadata (note references,
    /// citations, links, comments, insertions).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<CellMark>,
}

/// `len` characters of a cell's content from character `start`, and what
/// their run carried.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CellMark {
    pub start: usize,
    pub len: usize,
    pub meta: RunMeta,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TableMetadata {
    pub column_count: usize,
    pub row_count: usize,
    pub has_headers: bool,
    pub column_widths: Vec<usize>,
    pub column_alignments: Vec<TextAlignment>,
    pub title: Option<String>,
    /// A Word page starts inside the table.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub page_break: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
pub enum TextAlignment {
    #[default]
    Left,
    Center,
    Right,
    Justify,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Default)]
pub enum CellDataType {
    #[default]
    Text,
    Number,
    Currency,
    Percentage,
    Date,
    Boolean,
    Empty,
}

#[derive(Debug, Clone)]
pub struct SearchResult {
    #[allow(dead_code)]
    pub element_index: usize,
    pub text: String,
    #[allow(dead_code)]
    pub start_pos: usize,
    #[allow(dead_code)]
    pub end_pos: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutlineItem {
    pub title: String,
    pub level: u8,
    pub element_index: usize,
}
