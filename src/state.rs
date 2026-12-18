//! Document state persistence
//!
//! This module handles saving and loading document state (scroll position, search, view mode)
//! across sessions. State is stored in a platform-specific config directory.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Component, Path, PathBuf},
    time::{Duration, SystemTime},
};

use crate::layout::TextPos;

/// State for a single document
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentState {
    /// Element index of the reading position (older versions saved only this)
    pub scroll_offset: usize,
    /// Last search query
    pub last_search: String,
    /// When this document was last accessed
    #[serde(default = "SystemTime::now")]
    pub last_accessed: SystemTime,
    /// Cursor position in the text
    #[serde(default)]
    pub pos: Option<TextPos>,
    /// Text at the top of the window
    #[serde(default)]
    pub top_pos: Option<TextPos>,
    /// Marks a-z
    #[serde(default)]
    pub marks: HashMap<char, TextPos>,
    /// Recent searches, oldest first
    #[serde(default)]
    pub search_history: Vec<String>,
    /// Element indices of folded headings
    #[serde(default)]
    pub folds: Vec<usize>,
    /// Recent `:` commands, oldest first
    #[serde(default)]
    pub command_history: Vec<String>,
    /// The start of the text at `pos` and `top_pos`, at each mark and at
    /// each of `folds`: places are found again by it when the file was
    /// edited (see `reader::place`).
    #[serde(default)]
    pub pos_text: String,
    /// The review mode those texts were read in: Final leaves deleted words
    /// out. Empty in older files.
    #[serde(default)]
    pub review: String,
    #[serde(default)]
    pub top_text: String,
    #[serde(default)]
    pub mark_texts: HashMap<char, String>,
    #[serde(default)]
    pub fold_texts: Vec<String>,
}

impl Default for DocumentState {
    fn default() -> Self {
        Self {
            scroll_offset: 0,
            last_search: String::new(),
            last_accessed: SystemTime::now(),
            pos: None,
            top_pos: None,
            marks: HashMap::new(),
            search_history: Vec::new(),
            folds: Vec::new(),
            command_history: Vec::new(),
            pos_text: String::new(),
            review: String::new(),
            top_text: String::new(),
            mark_texts: HashMap::new(),
            fold_texts: Vec::new(),
        }
    }
}

/// The name a document's state is saved under: its absolute path, so that
/// `paper.docx` and `~/work/paper.docx` share one entry.
fn key(path: &Path) -> String {
    absolute(path).to_string_lossy().to_string()
}

/// `path` from the root, without `..`. Links are left as they are, except
/// those a `..` comes after: only the disk knows where it leads.
pub fn absolute(path: &Path) -> PathBuf {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let parts: Vec<Component> = full.components().collect();
    let Some(last) = parts.iter().rposition(|c| *c == Component::ParentDir) else {
        return full;
    };
    let above: PathBuf = parts[..=last].iter().collect();
    match above.canonicalize() {
        Ok(above) => above.join(parts[last + 1..].iter().collect::<PathBuf>()),
        Err(_) => full,
    }
}

/// Global state manager for all documents
#[derive(Debug, Serialize, Deserialize)]
pub struct StateManager {
    /// Map of absolute file paths to their state
    documents: HashMap<String, DocumentState>,
}

impl StateManager {
    /// Create a new empty state manager
    pub fn new() -> Self {
        Self {
            documents: HashMap::new(),
        }
    }

    /// Load state from disk, or create new if doesn't exist
    pub fn load() -> Result<Self> {
        let state_path = Self::state_file_path()?;

        if !state_path.exists() {
            return Ok(Self::new());
        }

        let contents = fs::read_to_string(&state_path).context("Failed to read state file")?;

        let mut manager: StateManager =
            serde_json::from_str(&contents).context("Failed to parse state file")?;

        // Clean up old entries (older than 90 days)
        manager.cleanup_old_entries(Duration::from_secs(90 * 24 * 60 * 60));

        Ok(manager)
    }

    /// Save state to disk
    pub fn save(&self) -> Result<()> {
        let state_path = Self::state_file_path()?;

        // Create parent directory if it doesn't exist
        if let Some(parent) = state_path.parent() {
            fs::create_dir_all(parent).context("Failed to create state directory")?;
        }

        let contents = serde_json::to_string_pretty(self).context("Failed to serialize state")?;

        fs::write(&state_path, contents).context("Failed to write state file")?;

        Ok(())
    }

    /// Get state for a document
    pub fn get_state(&self, file_path: &Path) -> Option<DocumentState> {
        self.documents
            .get(&key(file_path))
            // Older versions saved under the path as it was typed.
            .or_else(|| self.documents.get(&*file_path.to_string_lossy()))
            .cloned()
    }

    /// The documents read before and when, in no order.
    pub fn read_before(&self) -> impl Iterator<Item = (&Path, SystemTime)> {
        self.documents
            .iter()
            .map(|(path, state)| (Path::new(path), state.last_accessed))
    }

    /// Update state for a document
    pub fn set_state(&mut self, file_path: &Path, state: DocumentState) {
        self.documents.remove(&*file_path.to_string_lossy());
        self.documents.insert(key(file_path), state);
    }

    /// Remove old entries that haven't been accessed recently
    fn cleanup_old_entries(&mut self, max_age: Duration) {
        let now = SystemTime::now();
        self.documents.retain(|_, state| {
            now.duration_since(state.last_accessed)
                .map(|age| age < max_age)
                .unwrap_or(false)
        });
    }

    /// Get the platform-specific state file path
    ///
    /// Returns:
    /// - macOS: ~/Library/Application Support/mauna/state.json
    /// - Linux: ~/.config/mauna/state.json
    /// - Windows: %APPDATA%\mauna\state.json
    fn state_file_path() -> Result<PathBuf> {
        let config_dir = dirs::config_dir().context("Failed to determine config directory")?;

        Ok(crate::config::app_dir(&config_dir).join("state.json"))
    }
}

impl Default for StateManager {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_state_manager_new() {
        let manager = StateManager::new();
        assert_eq!(manager.documents.len(), 0);
    }

    #[test]
    fn a_relative_path_is_the_same_document() {
        let mut manager = StateManager::new();
        manager.set_state(Path::new("a b.docx"), DocumentState::default());
        let absolute = std::env::current_dir().unwrap().join("a b.docx");
        assert!(manager.get_state(&absolute).is_some());
    }

    #[test]
    fn a_path_with_parent_folders_is_the_same_document() {
        let here = std::env::current_dir().unwrap().canonicalize().unwrap();
        assert_eq!(absolute(Path::new("src/../a.docx")), here.join("a.docx"));
        let gone = Path::new("no such folder/../a.docx");
        assert!(absolute(gone).ends_with("a.docx"));
    }

    #[test]
    fn a_relative_path_saved_by_an_older_version_is_found_and_renamed() {
        let mut manager = StateManager::new();
        let old = DocumentState {
            scroll_offset: 7,
            ..DocumentState::default()
        };
        manager.documents.insert("a.docx".into(), old);
        let path = Path::new("a.docx");
        let state = manager.get_state(path).unwrap();
        assert_eq!(state.scroll_offset, 7);
        manager.set_state(path, state);
        assert_eq!(manager.documents.len(), 1);
        assert!(!manager.documents.contains_key("a.docx"));
    }

    #[test]
    fn state_saved_by_an_older_version_loads() {
        let old = r#"{"documents":{"/a.docx":{"scroll_offset":3,"last_search":"x",
            "marks":{"a":{"block":2,"ch":0}},"folds":[4]}}}"#;
        let manager: StateManager = serde_json::from_str(old).unwrap();
        let state = manager.get_state(Path::new("/a.docx"));
        #[cfg(not(windows))]
        assert_eq!(state.unwrap().folds, vec![4]);
        #[cfg(windows)]
        let _ = state;
    }

    #[test]
    fn test_set_and_get_state() {
        let mut manager = StateManager::new();
        let path = PathBuf::from("/test/document.docx");

        let state = DocumentState {
            scroll_offset: 42,
            last_search: "test".to_string(),
            ..DocumentState::default()
        };

        manager.set_state(&path, state.clone());

        let retrieved = manager.get_state(&path).unwrap();
        assert_eq!(retrieved.scroll_offset, 42);
        assert_eq!(retrieved.last_search, "test");
    }

    #[test]
    fn test_cleanup_old_entries() {
        let mut manager = StateManager::new();
        let path = PathBuf::from("/test/old.docx");

        // Create a state with an old timestamp
        let old_time = SystemTime::now() - Duration::from_secs(100 * 24 * 60 * 60); // 100 days ago
        let state = DocumentState {
            last_accessed: old_time,
            ..DocumentState::default()
        };

        manager.set_state(&path, state);
        assert_eq!(manager.documents.len(), 1);

        // Clean up entries older than 90 days
        manager.cleanup_old_entries(Duration::from_secs(90 * 24 * 60 * 60));

        // Old entry should be removed
        assert_eq!(manager.documents.len(), 0);
    }

    #[test]
    fn reading_position_round_trips() {
        let mut state = DocumentState {
            pos: Some(TextPos { block: 7, ch: 12 }),
            top_pos: Some(TextPos { block: 6, ch: 0 }),
            search_history: vec!["pole".into()],
            folds: vec![4, 9],
            command_history: vec!["set so=2".into()],
            ..DocumentState::default()
        };
        state.marks.insert('a', TextPos { block: 3, ch: 1 });
        let json = serde_json::to_string(&state).unwrap();
        let back: DocumentState = serde_json::from_str(&json).unwrap();
        assert_eq!(back.pos, state.pos);
        assert_eq!(back.top_pos, state.top_pos);
        assert_eq!(back.marks, state.marks);
        assert_eq!(back.search_history, state.search_history);
        assert_eq!(back.folds, state.folds);
        assert_eq!(back.command_history, state.command_history);
    }

    #[test]
    fn old_state_without_position_loads() {
        let json = r#"{"scroll_offset": 9, "last_search": "x"}"#;
        let state: DocumentState = serde_json::from_str(json).unwrap();
        assert_eq!(state.scroll_offset, 9);
        assert!(state.pos.is_none());
        assert!(state.marks.is_empty());
    }

    #[test]
    fn test_state_file_path_returns_path() {
        let path = StateManager::state_file_path();
        assert!(path.is_ok());
        let path = path.unwrap();
        assert!(path.ends_with("mauna/state.json") || path.ends_with("mauna\\state.json"));
    }
}
