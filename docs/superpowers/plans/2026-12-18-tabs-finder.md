# Tabs and File Finder Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Open several documents in tabs and find any readable file by typing parts of its name.

**Architecture:** The per-document fields of `App` move into a `Tab`; `App` keeps the tab in front in `tab` and the others in `before` and `after`, so there is always one in front. Files load, and folders are read, on threads that answer over channels the event loop polls. The finder's matching and folder reading are a UI-free module, `src/finder/`.

**Tech Stack:** Rust, ratatui 0.29, crossterm 0.29; new: `nucleo-matcher` 0.3, `ignore` 0.4.

**Spec:** `docs/superpowers/specs/2026-12-18-tabs-finder-markdown-design.md` (Step 1 only; Markdown has its own plan)

## Global Constraints

- Linux, macOS and Windows; `cargo clippy --all-targets -- -D warnings` clean; no new C dependency.
- Keys as in the spec: `J` `K`, `Space b j`, `Space f f`, `Space f b`, `Space q`/`q`/`ZZ`/`:q`, `:qa`, `:e path`. `J`/`K` in normal mode only.
- With 50,000 files a key shows its result within 50 ms. Startup under 100 ms.
- `.gitignore` is not followed; `.ignore` is; hidden folders, `node_modules`, `target`, `~$` files and `[library] ignore` names are skipped; links to folders are not followed.
- No signature lines in commit messages. Changelog: user-facing changes only.

## Review Focus

- A file deleted or renamed after it was listed: an error in the status line, the document in front unchanged.
- Keys typed while a file is still opening: they act on the document in front, and the file's tab opens when it is ready.
- A library folder that does not exist or cannot be read: the rest is still listed.
- Names in Chinese, with spaces, or with no UTF-8 form: listed, matched and opened.
- A window too small for the tab bar, or resized while in another tab: the layout is rebuilt on switching, and nothing panics.

---

### Task 1: One table of formats, and a picture folder per document

**Files:** Create `src/document/formats.rs`. Modify `src/document/{mod,io}.rs`, `src/image_extractor.rs`, `src/ui/figures.rs`. Tests beside the code.

**Produces:**
- `formats::EXTENSIONS: &[&str] = &["docx", "doc", "docm", "dotx", "dotm"]`, `formats::is_readable(path: &Path) -> bool` (by extension, any case; false for names starting `~$`).
- `ImageExtractor::new()` gives each extractor its own folder inside `run_dir()`.
- `figures::terminal_picker() -> Picker` (asks the terminal) and `Figures::decode(&Document, Picker) -> Figures` (does not touch the terminal); `Figures::load` is the two together.

- [ ] Tests: `is_readable` is true for `a.docx`, `A.DOCX`, `板块.doc`, false for `~$a.docx`, `a.pdf`, `docx`; two extractors given the same `("rId5", "media/image1.png", bytes)` with different bytes keep both contents.
- [ ] Run them, see them fail; implement; `validate_docx_file` uses `EXTENSIONS`; run them, see them pass; commit.

### Task 2: Places found again by their text

**Files:** Modify `src/state.rs`, `src/ui/mod.rs` (`saved_state`, `apply_startup`). Create `src/reader/place.rs`.

**Produces:**
- `place::snippet(text: &str) -> String`: the first 80 characters, white space made single spaces.
- `place::find(l: &DocLayout, block: usize, snippet: &str) -> Option<usize>`: the block nearest `block` whose own snippet is equal; with an empty `snippet`, `Some(block)` when it exists.
- `DocumentState` gains, each `#[serde(default)]`: `pos_text: String`, `top_text: String`, `mark_texts: HashMap<char, String>`, `fold_texts: Vec<String>` (same order as `folds`).
- `state::key(path: &Path) -> PathBuf`: `std::path::absolute`, used by `get_state` and `set_state`.

- [ ] Tests: with blocks `a b c b`, `find(3, "b") == Some(3)`, `find(0, "b") == Some(1)`, `find(2, "x") == None`, `find(1, "") == Some(1)`, `find(9, "") == None`; a state JSON without the new fields loads; a relative and an absolute path read the same entry.
- [ ] Test through `App` (Task 3 adds the helper; write it there): a place, a mark and a fold come back after two paragraphs are put in front.
- [ ] Rules: a mark or fold whose text is gone is dropped; a place whose text is gone uses its number. Implement, run, commit.

### Task 3: Tabs

**Files:** Create `src/ui/tab.rs`, `src/ui/open.rs`, `src/ui/tests.rs`. Modify every file in `src/ui/`, `src/vim/{mod,parser,hints,ex}.rs`, `src/keymap/actions.rs`, `src/main.rs`, `src/cli`-using code.

**Produces:**
- `tab::Tab`: `source, document, review, has_changes, sidebar, sidebar_area, popup, last_picker, layout, layout_key, reader, view, outline, outline_state, anim, figures, startup, relayout_needed, blank`; `Tab::new(document, figures, startup, &TabOptions)`; `Tab::path(&self) -> &Path`. `blank` is the empty tab `mauna` alone starts with, replaced by the first file opened.
- `App { tab: Tab, before: Vec<Tab>, after: Vec<Tab>, .. }` with `next_tab`, `previous_tab` (wrapping), `go_to_tab(index)`, `close_tab(&mut self) -> bool` (saves its state; true when it was the last), `tab_names(&self) -> Vec<String>` (folder added when two names are equal).
- `open::Opener`: `App::open_path(&mut self, path: &Path)`: goes to the tab that has the file, else loads it on a thread; `App::tick(&mut self) -> bool` takes finished work, true to draw again; `App::busy(&self) -> bool` makes the event loop poll every 30 ms.
- `Command::{NextTab, PreviousTab, Leader(LeaderCmd::PickTab | FindFile | FindInFolder)}`, `Ex::{QuitAll, Edit(String)}`, `Action::{NextTab, PreviousTab, FindFile, FindInFolder}` (`next_tab`, `previous_tab`, `find_file`, `find_in_folder`).
- `Cli.file` becomes `files: Vec<PathBuf>`; `--export` and `--extract-images` with more than one file are an error: "--export takes one file".

Switching tabs brings the shared `scrolloff` along and sets `relayout_needed` when the colour, background, pictures, width or window size changed since the tab was last in front.

- [ ] Parser tests: normal `J`/`K` give `PreviousTab`/`NextTab`; cursor `K` still gives `Popup`; ` bj`, ` ff`, ` fb`; `ex`: `qa`, `qall`, `quitall`, `xa`, `wqa` are `QuitAll`, `q`, `x`, `wq` are `Quit`, `e ~/a b.docx` is `Edit("~/a b.docx")`, `e` alone is "E32: No file name".
- [ ] App tests (drawn on ratatui's `TestBackend`, no terminal): opening two files gives two names and a bar row, one file gives no bar; place, folds and search stay per tab; `J` and `K` wrap; closing the middle tab shows the next; the last `q` quits; opening an open file switches to it; a missing file leaves the tab in front and sets an error; two `report.docx` show their folders; `Space b j` then a letter switches; a 20×4 and a 1×1 window draw without a panic; clicking a name switches.
- [ ] Implement; `cargo test`; commit.

### Task 4: The finder's core

**Files:** Create `src/finder/{mod,scan,rank}.rs`; modify `src/lib.rs`, `src/main.rs`, `src/config.rs`, `Cargo.toml`.

**Produces:**
- `config::LibraryConfig { folders: Vec<String>, ignore: Vec<String> }` as `Config.library`; `folders()` expands `~/`.
- `scan::Found { path: PathBuf, modified: Option<SystemTime> }`; `scan::start(roots: Vec<PathBuf>, ignore: Vec<String>) -> Scan`; `Scan::poll(&mut self) -> Vec<Found>`, `Scan::done(&self) -> bool`; dropping a `Scan` stops it. A file under two roots is listed once.
- `rank::Entry { name, folder, recent: Option<SystemTime>, modified: Option<SystemTime>, path }`; `rank::Ranker::rank(&mut self, entries: &[Entry], query: &str) -> Vec<usize>`; `Ranker::hits(&mut self, entry: &Entry, query: &str) -> (Vec<usize>, Vec<usize>)` (characters to light up in name and folder).

Each word of the query is one nucleo atom. A plain atom scores the better of its match in the name (plus 40) and in `folder/name`; a `!` atom is tried on `folder/name` alone. Recently read files add up to 30, fading over 30 days. Ties: recent, then newest change, then name.

- [ ] Scan tests in a temporary folder: finds `.docx` and `.DOC` in subfolders; skips `.hidden/`, `node_modules/`, `target/`, `~$x.docx`, `x.pdf`, an ignored name, what `.ignore` lists; finds a file `.gitignore` lists; a missing root is passed over; nested roots list a file once; a link to a folder is not entered (Unix).
- [ ] Rank tests: `geodyn plu` finds `geodynamics-of-plumes.docx`; words in any order; `Plume` does not match `plume`; `'plume` needs the letters together; `!old` drops a file in `old/`; `.docx$`; `^geo` matches a name's start; `板块` matches; a name match beats a folder match; of equal names the recent one is first; an empty query gives recent files, then newest.
- [ ] `#[ignore]` timing test: 50,000 entries ranked in under 50 ms in release.
- [ ] Implement, run, commit.

### Task 5: The finder on screen

**Files:** Create `src/ui/finder.rs`, `src/ui/listbox.rs` (typing, moving, letters and drawing, taken out of `picker.rs` and used by both); modify `src/ui/{mod,picker,draw}.rs`, `src/main.rs`.

**Produces:** `App::open_finder(&mut self, scope: Scope)`, `Scope::{Library, Folder(PathBuf)}`.

- `Enter` opens in a new tab. Title ` Find 12/1268 `, with `…` while folders are still being read. Rows: name, folder with `~`, `recent`.
- Files found stay in memory by scope and are read again on each opening; the selected file stays selected while the list grows.
- With no library folders set, `Space f f` reads the start folder and shows `Set [library] folders in <config path> to search more`.
- `mauna` alone opens the finder on the library, `mauna folder` on that folder; leaving it with no document open quits. Without a terminal, `mauna` alone keeps today's error.

- [ ] App tests: typing narrows; `Enter` opens a tab; a file found late does not move the selection; a deleted file gives an error; `Esc` `Esc` on a blank tab quits, on a document returns to it.
- [ ] Implement; existing picker tests still pass; commit.

### Task 6: Words, settings, and a real run

- [ ] README (key tables, several files, finder, `[library]`), `--help`, `Space /` page, which-key, CHANGELOG, FORK.md's `DOXX_SOFFICE`, AGENTS.md's structure.
- [ ] `./scripts/check.sh`; run the built program in a real terminal (tmux) on Word files: tabs, finder, closing, reopening; time startup and the first finder results on real folders.
- [ ] A fresh reviewer reads the branch; fix what is real; commit.
