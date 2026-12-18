//! Opening documents while reading: files load on threads of their own, and
//! the event loop takes them when they are ready.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

use anyhow::Result;

use super::figures::{self, Figures};
use super::tab::DocTab;
use super::{App, Startup};
use crate::document::{self, Document, ImageOptions};
use crate::reader::Mode;

/// Where a document goes when it has loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Goes {
    /// In a new tab, in front.
    Front,
    /// Behind the tab in front: the nth file on the command line.
    Behind(usize),
}

/// A file that has loaded, or failed to.
struct Loaded {
    path: PathBuf,
    goes: Goes,
    result: Result<(Document, Figures)>,
}

/// The files being loaded.
pub(super) struct Opener {
    send: Sender<Loaded>,
    receive: Receiver<Loaded>,
    loading: Vec<PathBuf>,
    ready: VecDeque<Loaded>,
}

impl Default for Opener {
    fn default() -> Self {
        let (send, receive) = channel();
        Opener {
            send,
            receive,
            loading: Vec::new(),
            ready: VecDeque::new(),
        }
    }
}

impl Opener {
    pub(super) fn is_loading(&self) -> bool {
        !self.loading.is_empty()
    }
}

/// `path` from the root, without asking the disk.
pub(super) fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The same file, whatever links lead to it.
fn same_file(a: &Path, b: &Path) -> bool {
    a == b
        || match (a.canonicalize(), b.canonicalize()) {
            (Ok(a), Ok(b)) => a == b,
            _ => false,
        }
}

pub(super) fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy())
        .to_string()
}

impl App {
    /// Open `path`: go to the tab that has it, else load it.
    pub(super) fn open_path(&mut self, path: &Path, goes: Goes) {
        let path = absolute(path);
        let open = self.tabs().position(|t| same_file(t.path(), &path));
        if let Some(i) = open {
            if goes == Goes::Front {
                self.go_to_tab(i);
            }
            return;
        }
        if self.opener.loading.contains(&path) {
            return;
        }
        if !path.exists() {
            return self.error(format!("File not found: {}", path.display()));
        }
        if goes == Goes::Front {
            self.message = Some(format!("Opening {}…", file_name(&path)));
            self.message_is_error = false;
        }
        let options = ImageOptions {
            enabled: self.images,
            ..self.image_options.clone()
        };
        // Only this thread may ask the terminal how it draws pictures.
        let graphics = self.images.then(|| self.graphics());
        let send = self.opener.send.clone();
        self.opener.loading.push(path.clone());
        std::thread::spawn(move || {
            let load = || {
                let document = document::load_document(&path, options)?;
                let figures = match graphics {
                    Some(g) => Figures::decode(&document, g),
                    None => Figures::default(),
                };
                Ok((document, figures))
            };
            // A panic in a parser must not leave the file loading for ever.
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(load))
                .unwrap_or_else(|_| Err(anyhow::anyhow!("mauna could not read this file")));
            let _ = send.send(Loaded { path, goes, result });
        });
    }

    /// How this terminal draws pictures, asked once.
    pub(super) fn graphics(&mut self) -> ratatui_image::picker::Picker {
        self.graphics
            .get_or_insert_with(figures::terminal_picker)
            .clone()
    }

    /// Take the files that have loaded; true when the screen changed. A new
    /// tab does not come to the front in the middle of typing.
    pub(super) fn take_loaded(&mut self) -> bool {
        self.opener.ready.extend(self.opener.receive.try_iter());
        let typing = self.cmdline.is_some() || self.tab.reader.mode == Mode::Prompt;
        if typing || self.picker.is_some() || self.finder.is_some() {
            return false;
        }
        let mut changed = false;
        while let Some(loaded) = self.opener.ready.pop_front() {
            self.opener.loading.retain(|p| *p != loaded.path);
            self.finish_open(loaded);
            changed = true;
        }
        changed
    }

    fn finish_open(&mut self, loaded: Loaded) {
        match loaded.result {
            Ok((document, figures)) => {
                self.message = document::convert::notice(&loaded.path);
                self.message_is_error = false;
                let mut tab = self.new_tab(document, figures, Startup::default());
                match loaded.goes {
                    Goes::Front => self.show_in_front(tab),
                    Goes::Behind(n) => {
                        tab.order = Some(n);
                        if self.tab.blank {
                            self.show_in_front(tab);
                        } else {
                            self.put_behind(tab);
                        }
                    }
                }
            }
            Err(e) => {
                // The status line has one row: the first line of the reason.
                let reason = e.to_string();
                let reason = reason.lines().next().unwrap_or_default();
                let text = format!("{}: {reason}", file_name(&loaded.path));
                // With nothing else open, back to choosing a file.
                if self.tab.blank && !self.opener.is_loading() {
                    self.open_finder(self.last_scope.clone());
                }
                self.error(text);
            }
        }
    }

    /// A tab for `document`, at the place saved for it.
    pub(super) fn new_tab(&self, document: Document, figures: Figures, startup: Startup) -> DocTab {
        let saved = self
            .restore
            .then(|| self.load_state(Path::new(&document.metadata.file_path)))
            .flatten();
        DocTab::new(
            document,
            figures,
            self.new_reader(),
            self.default_review,
            Startup { saved, ..startup },
        )
    }
}
