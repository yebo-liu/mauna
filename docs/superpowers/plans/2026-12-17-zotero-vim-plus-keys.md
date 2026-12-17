# doxx keys as in Zotero Vim Plus — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** In the `vim` preset, doxx reads like Zotero Vim Plus: normal mode scrolls with no visible cursor, things are selected with `]x`/`f` and acted on with `Enter`/`y`/`g…`, a cursor appears only in cursor (`c`) and visual (`v`) mode, and the Space menu uses the plugin's keys.

**Architecture:** Keep `ReaderState.cursor` as a hidden reading position (spec approach A). The parser gains a `KeyMode` (normal / cursor / visual) with one key table each, and a timed `flush` for `y` vs `yy`. The reader gains `Mode::Cursor`, a `Selection`, and page moves; the app acts on the selection and draws it.

**Tech Stack:** Rust 2021 (MSRV 1.88), ratatui 0.29, crossterm 0.28; Better BibTeX JSON-RPC on Zotero's port 23119.

**Spec:** `docs/superpowers/specs/2026-12-17-zotero-vim-plus-keys-design.md` (read it first; its key tables are the requirements and are not repeated here).

## Global Constraints

- `vim` preset only; `default` and `less` presets keep today's behaviour (visible cursor, their own keys).
- Documents are read-only.
- Every commit passes `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`.
- Commit messages: no signature block; end with
  `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` and
  `Claude-Session: https://claude.ai/code/session_01K82RXSHCUTUf6haudzv5hG`.
- Work on branch `zvp-keys` from `yebo`; merge into `yebo` locally at the end; never push.
- Private manuscripts under `~/Dropbox/Project` may be used for local checks only, never in tests, fixtures or commits.

## Review Focus

1. Scrolling in normal mode at the very start/end of a document and in documents shorter than the window: the view must not jitter and the hidden cursor must stay on screen (test in Task 2).
2. A selection that relayout invalidates (resize, fold, review mode switch, `Space u w`): stored as `TextPos`, it must still resolve or quietly clear, never point at the wrong item or panic (Task 2).
3. `y` timeout racing other keys: `y` then `j` within 800 ms must not copy, and `y` then a count must not be lost (Task 1).
4. `f` hints with more targets than label letters, and with none visible ("No targets") (Task 3).
5. `Space y y` with Zotero closed, Better BibTeX missing, or an EndNote citation with no library match: a message, nothing copied, no hang longer than the 2 s HTTP timeout (Task 5).

---

### Task 1: Key tables for normal, cursor and visual mode

**Files:**
- Modify: `src/vim/mod.rs`, `src/vim/parser.rs`, `src/vim/hints.rs`, `src/ui/mod.rs` (the one `feed` call), `src/reader/view.rs` (new commands as no-ops for now)

**Interfaces:**
- Produces:
  - `pub enum KeyMode { Normal, Cursor, Visual }` in `src/vim/mod.rs`.
  - `VimParser::feed(&mut self, event: KeyEvent, mode: KeyMode) -> Feed` (replaces the `in_visual: bool` parameter).
  - `VimParser::flush(&mut self) -> Option<Command>`: a pending `y`/visual `y` that the 800 ms timeout completes; `None` otherwise. `pub const Y_TIMEOUT: Duration = Duration::from_millis(800);`
  - `VimParser::flushable(&self) -> bool`: true while a `y` waits for a possible second `y`.
  - New `Command` variants: `Page { forward: bool, count: Option<usize> }`, `EnterCursor`, `Flash { visual: bool }`, `Hints`, `Activate`, `YankItem { comment: bool }`, `DeleteMark(char)`, `DeleteAllMarks`, `SearchSelection`.
  - New `Motion` variants: `HeadingFwd`, `HeadingBack` (`]s` `[s`; same targets as `SectionFwd/Back`), `ParaScrollFwd`, `ParaScrollBack` (normal `}` `{`).
  - New `TextObject` variants: `Quote`, `Paren`, `Bracket`, `Brace` (inner only, for `gi"` `gi(` `gi[` `gi{`).
  - Leader: `LeaderCmd::{CopyCitekey, OpenFile, Settings, ToggleTheme, Resume, GrepWord, Pick(PickKind)}` with `PickKind::Captions` added (figures and tables together); remove `LeaderCmd::SaveAs` and its handler.
  - `src/ui/mod.rs` passes `KeyMode::Visual` when `reader.mode` is `Mode::Visual`, `KeyMode::Cursor` when it is `Mode::Cursor` (added in Task 2; until then always `Normal`/`Visual`).

- [ ] **Step 1: Write failing parser tests** in `src/vim/parser.rs` `mod tests`, using a helper `last_in(mode: KeyMode, keys: &str) -> Feed`:
  - normal: `j`→`Scroll{LineDown}`, `3k`→`Scroll{LineUp, Some(3)}`, `l`→`Page{forward:true}`, `h`→`Page{forward:false}`, `gg`→`Move{FileStart}`, `]s`→`Move{HeadingFwd}`, `[s`→`Move{HeadingBack}`, `f`→`Hints`, `Enter`→`Activate`, `c`→`EnterCursor`, `C`→`Flash{visual:false}`, `V`→`Flash{visual:true}`, `v`→`Visual(Char)`, `ma`→`SetMark('a')`, `` `a ``→`JumpMark{a, exact:true}`, `m1`→`SetMark('1')`, `dma`→`DeleteMark('a')`, `dM`→`DeleteAllMarks`, `}`→`Move{ParaScrollFwd}`, `R`→`ToggleSidebar`, `gd`/`gz`/`gx`/`gr` unchanged, `w`/`e`/`b`/`0`/`$`/`H`/`K`/`s`/`S`/`d`/`u` → `Feed::Ignored`.
  - `yy` → `YankItem{comment:true}`; `y` → `Pending`, then `flush()` → `Some(YankItem{comment:false})`; `y` then `j` → `Ignored` and nothing to flush.
  - cursor mode: `w`→`Move{WordFwd}`, `f,`→`Move{Find{F, ','}}`, `j`→`Move{Down}`, `yiw`→`Yank{Object(Word)}`, `yy`→`Yank{Line}`, `v`→`Visual(Char)`, `C`→`Flash{visual:false}`.
  - visual: `gi(`→`SelectObject(Paren)`, `giw`→`SelectObject(Word{around:false})`, `#`→`SearchSelection`, `y`→`Pending` then `flush()`→`Yank{Selection}`, `yy`→`Yank{Object(Paragraph{around:false})}`, `V`→`Flash{visual:true}`.
  - leader (spec Space table): `" /"`→`ToggleHelp`, `" e"`→`ToggleOutline`, `" fh"`→`Pick(Headings)`, `" fg"`→`Pick(Captions)`, `" f/"`→`Pick(Text)`, `" fw"`→`GrepWord`, `" fr"`→`Resume`, `" m"`→`Pick(Marks)`, `" rr"`→`CycleReview`, `" rn"`→`ToggleSidebar`, `" rt"`→`ToggleTheme`, `" yy"`→`CopyCitekey`, `" o"`→`OpenFile`, `" q"`→`Quit`, `" p"`→`Settings`; removed ones (`"  "`, `" :"`, `" ?"`, `" xx"`, `" cs"`, `" ss"`, `" qq"`, `" uz"`) → `Ignored`.
- [ ] **Step 2: Run** `cargo test --lib vim::parser` — expected: compile errors / failures for the new names.
- [ ] **Step 3: Implement.** Split `lookup` into `normal_key`, `cursor_key` (today's normal table minus `s`/`S`/`K`/`R`/`o`/`d`/`u`, which stay in normal), `visual_key`. Visual `gi` is a `Prefix::GInner` that waits for `w " ( [ {`. `d` in normal is `Prefix::Delete` waiting for `m{x}` or `M`. `m`/`` ` `` accept `a-z0-9`. The `y` pending in normal/visual is completed by `yy` or by `flush()`; any other key ignores it (normal) — in cursor mode `y` keeps today's operator behaviour with no timeout.
- [ ] **Step 4: Update `src/vim/hints.rs`** to the spec's tables (normal `]`/`[` lists gain `s`; `LEADER`, `LEADER_FIND` (`f`), `LEADER_READ` (`r`), `LEADER_YANK` (`y`: `y` citekey, `r` references, `d` document), `LEADER_WINDOW` (`h l w`), `LEADER_ZOTERO`, `LEADER_UI` per spec); the hint tests' `KINDS`/`prefix()` follow the new groups.
- [ ] **Step 5: Run** `cargo test` — expected: all pass (reader treats the new commands as `Outcome::None` until Tasks 2–3).
- [ ] **Step 6: Commit** `Keys: normal, cursor and visual tables as in Zotero Vim Plus`.

### Task 2: Hidden cursor, selection, cursor mode and pages by screen

**Files:**
- Modify: `src/reader/view.rs`, `src/reader/review.rs`, `src/reader/labels.rs`, `src/reader/marks.rs`, `src/reader/tests.rs`

**Interfaces:**
- Consumes: Task 1's commands.
- Produces:
  - `Mode::Cursor` in `src/reader/view.rs`.
  - `pub enum Target { Review(ReviewKind), Heading }` and `pub struct Selection { pub target: Target, pub at: TextPos }` in `src/reader/review.rs`.
  - `ReaderState.selection: Option<Selection>`; `ReaderState::selected(&self, l: &DocLayout) -> Option<(Selection, Vec<Anchor>)>` (anchors at `at`, empty for headings/figures/tables/equations).
  - `ReaderState::park(&mut self, l: &DocLayout)`: in `Mode::Normal`, put the hidden cursor on the selection if it is on screen, else clear the selection and put the cursor on the first text line of the cursor band.
  - `Marks::remove(&mut self, c: char)`, `Marks::clear(&mut self)`.

- [ ] **Step 1: Write failing tests** in `src/reader/tests.rs` (existing helpers build layouts from `test_util`):
  - `normal_scroll_parks_cursor_at_top`: 100-line doc, height 10, `Scroll{LineDown}×5` in `Mode::Normal` → `top == 5` and `cursor.line` is the first text line ≥ `top + so`.
  - `short_document_does_not_scroll`: 5-line doc, height 10, `Page{forward:true}` → `top == 0`.
  - `page_moves_by_screen_less_two_lines`: height 10 → `top` 0→8→16; `count` 2 → 16.
  - `review_jump_selects_and_esc_clears`: `Move{Review{Comment, true}}` → `selection == Some(Selection{Review(Comment), at})`; `Escape` → `None` and highlight off.
  - `heading_jump_selects_heading`: `Move{HeadingFwd}` → `Target::Heading` at the heading's block.
  - `selection_scrolled_off_clears`: select, then `Page` forward twice → `None`.
  - `selection_survives_relayout`: select a comment, rebuild the layout at another width, `selected(l)` still returns that comment's anchor.
  - `enter_cursor_at_selection_else_top`: `EnterCursor` → `Mode::Cursor`, cursor at selection; `Escape` → `Mode::Normal`.
  - `visual_from_normal_starts_at_selection_else_top`.
  - `zt_puts_selection_at_top`.
  - `delete_marks`: `SetMark('a')`, `DeleteMark('a')` → `get('a') == None`; `DeleteAllMarks` empties.
  - `flash_starts_labels_then_enters_cursor_or_visual`: `Flash{visual:false}` → `Mode::Label` with `prev`-target cursor; choosing a label → `Mode::Cursor` at it; `visual:true` → `Mode::Visual{anchor: label pos}`.
  - `para_scroll_moves_top_to_next_paragraph`.
- [ ] **Step 2: Run** `cargo test --lib reader` — expected failures.
- [ ] **Step 3: Implement.** In `Mode::Normal` `Scroll`/`Page`/`ParaScroll` move `top` and call `park`; `Move{Review|HeadingFwd/Back}` set `selection` and scroll it to the top band (as today's jump does); `Escape` in normal clears `selection` and highlights; in `Mode::Cursor` `Escape` returns to normal and calls `park`. `Page{forward}`: `top ± (height − 2) × count`, clamped. Flash reuses `start_labels(l, false)` with a flag in `LabelSession` (`then: Option<Mode>`) saying which mode the chosen label enters. Search (`/ n N * #`) in normal mode selects nothing; it moves `top` so the match is in the band and leaves the hidden cursor on the match (today's behaviour), and `*`/`#` take the word at the selection else the top line.
- [ ] **Step 4: Run** `cargo test` — expected: all pass; existing reader tests that assumed a visible normal-mode cursor are run in `Mode::Cursor` (change their setup, not their assertions).
- [ ] **Step 5: Commit** `Reader: hidden cursor, selection, cursor mode, page moves`.

### Task 3: Acting on the selection, hints, drawing, timeout

**Files:**
- Modify: `src/ui/mod.rs`, `src/ui/review.rs`, `src/ui/draw.rs`, `src/widgets/reader_view.rs`, `src/reader/labels.rs`

**Interfaces:**
- Consumes: Task 2's `Selection`, `selected`, `Mode::Cursor`; Task 1's `flush`, `Y_TIMEOUT`.
- Produces:
  - `labels::item_labels(l: &DocLayout, top: usize, rows: usize) -> Vec<(Label, Selection)>`: one label per visible link, citation, comment, note, change anchor, figure, table and equation caption, in reading order, letters as `block_labels` assigns them (two letters past 26).
  - `App::activate(&mut self)` (Enter / after a hint): link → `OpenLink`; citation/comment/change/note → popup; figure → preview; table/heading/equation → `Scroll{CursorTop}`.
  - `App::yank_item(&mut self, comment: bool)`: per spec "`y` on the selected item copies"; nothing selected → the paragraph at the top line.
  - `gd`/`gz`/`gx`/`gr`/`K`-popup code paths read `reader.selected(l)` first and fall back to the hidden cursor position.

- [ ] **Step 1: Write failing tests:** `item_labels_cover_visible_anchors_and_captions` (labels.rs, layout with a link, a citation and a figure caption on screen → 3 labels in order, kinds right); `item_labels_none_visible` → empty. In `src/ui/review.rs` tests (pure helpers): `yank_text_for_selection` returns comment text with author, references for a citation, URL for a link, caption for a figure.
- [ ] **Step 2: Run** them — expected failures.
- [ ] **Step 3: Implement.** Hints run as a label session whose labels map to `Selection`s; choosing one sets `reader.selection` then calls `activate`. Event loop (`run_app`): while `parser.flushable()`, poll with the time left of `Y_TIMEOUT` since the `y` (store `y_since: Option<Instant>` on `App`), then feed `parser.flush()` into `reader.apply`/`handle_outcome`. Drawing: no terminal cursor in `Mode::Normal` (`draw_document` sets the cursor position only in `Cursor`/`Visual`/`Label`); the selected item's anchor range (or heading/caption line) is drawn reversed in `ReaderView` (new field `selected: Option<(Pos, Pos)>`); status badge `CURSOR` (cyan) for `Mode::Cursor`; in normal mode the right of the status bar shows the percentage (page comes in Task 4) and no line count; relative line numbers count from the top line in normal mode.
- [ ] **Step 4: Run** `cargo test`, then in a pty (`scripts/screenshot.py --dump` on `assets/demo-manuscript.docx`): `]a` shows the comment reversed and no cursor; `Enter` opens the popup; `f` shows labels, a letter on a citation opens its references; `c` shows the cursor; `y` then wait copies (message "… copied").
- [ ] **Step 5: Commit** `Selected items: Enter, f hints, y, drawing`.

### Task 4: Word's pages

**Files:**
- Modify: `src/document/parsing/prep.rs`, `src/document/parsing/runs.rs`, `src/document/models.rs`, `src/layout/mod.rs`, `src/layout/build.rs`, `src/reader/view.rs`, `src/ui/draw.rs`

**Interfaces:**
- Produces:
  - `Marker::Page` (letter `P`, no number) written by the package pass for `<w:lastRenderedPageBreak/>` and `<w:br w:type="page"/>`.
  - `FormattedRun.meta.page_break: bool` set on the run that follows a marker (serde default, skipped when false).
  - `DocLayout.page_starts: Vec<usize>`: layout line of each page start (page 1 at line 0); empty when the document has no markers.
  - `DocLayout::page_of(&self, line: usize) -> Option<(usize, usize)>`: (page, total), 1-based.

- [ ] **Step 1: Failing tests:** prep `page_breaks_become_markers` (both forms, inside and outside runs); layout `pages_from_breaks` (three paragraphs, break before the second → `page_starts == [0, line of p2]`, `page_of(that line) == Some((2, 2))`); reader `page_moves_follow_word_pages` (`Page{forward}` puts `top` on the next page start; past the last page → end); `no_breaks_means_screen_pages`.
- [ ] **Step 2: Run** — failures.
- [ ] **Step 3: Implement.** A break inside a paragraph starts the page at that paragraph's first line (pages are approximate; the spec accepts that). `Page` uses `page_starts` when non-empty, else the screen rule from Task 2. Status bar: `p. N/M` when `page_of` is `Some`, else `NN%`.
- [ ] **Step 4: Run** `cargo test`; check on the demo document and on `tests/fixtures/*.docx` that page counts are plausible (compare with `docProps/app.xml` `<Pages>` where present; within ±2).
- [ ] **Step 5: Commit** `Pages: h/l and the status bar follow Word's pages`.

### Task 5: Space menu actions and pickers

**Files:**
- Modify: `src/zotero.rs`, `src/ui/command.rs`, `src/ui/picker.rs`, `src/ui/review.rs`

**Interfaces:**
- Produces:
  - `zotero::item_key(item: &CitedItem) -> Result<Option<String>, String>`: the library item key (`ABCD1234`, with `"<group>:"` prefix for group items) via `find`'s matching.
  - `zotero::citekey(key: &str) -> Result<Option<String>, String>`: POST `/better-bibtex/json-rpc` `{"jsonrpc":"2.0","method":"item.citationkey","params":[["KEY"]],"id":1}`; `result` maps the key to the citekey (verified 2026-12-17: `{"P7CVRBSI":"Sanderson_LonglivedThermalDynamo2027"}`). Add a `post(path, body)` beside `get` with the same 2 s timeout.
  - `PickKind::Captions` items: figures then tables in document order (`targets::figures` + `targets::tables`, sorted by position).
  - Picker list mode: each visible row gets a label letter (`a`…`z` minus `j k g G` and `/`); typing it picks the row; `/` returns to typing.

- [ ] **Step 1: Failing tests:** `citekey_request_and_response` (build the request body; parse a recorded response and an error response); `captions_are_figures_and_tables_in_order`; picker `list_mode_labels_skip_navigation_keys` and `label_picks_row`.
- [ ] **Step 2: Run** — failures.
- [ ] **Step 3: Implement** the leader handlers: `CopyCitekey` (selection's citation, else first citation on screen; several works → the popup's work chooser with `Enter` copying the key; messages "Zotero is not running", "Better BibTeX is not installed" (JSON-RPC 404), "Not in your Zotero library"); `OpenFile` (as `Space f o` was); `Settings` (`:set all` list); `ToggleTheme` (as `Space u b`); `Resume`, `GrepWord` (moved); `Quit`.
- [ ] **Step 4: Run** `cargo test`; live check `Space y y` on a Zotero-field citation in a local manuscript (not committed) with Zotero open, and with Zotero quit.
- [ ] **Step 5: Commit** `Space menu as in Zotero Vim Plus: citekeys, captions, settings, theme`.

### Task 6: Help, docs, screenshots

**Files:**
- Modify: `src/ui/draw.rs` (`VIM_HELP`), `README.md`, `CHANGELOG.md`, `FORK.md`, `assets/fork-leader.png`, `assets/fork-help.png`, `assets/fork-picker.png`

- [ ] **Step 1:** Rewrite `VIM_HELP` by mode (Normal, Selected item, Cursor, Visual, Space, Lists) from the spec tables; it must fit 100×34 (check with `scripts/screenshot.py --dump --cols 100 --rows 34 … '?'`).
- [ ] **Step 2:** README: replace "Reading like Vim", "The Space menu", "If you use LazyVim" with "Same keys as Zotero Vim Plus" (normal/cursor/visual/Space tables from the spec, a line crediting the plugin with a link); Quick start uses `]a`, `Enter`, `f`, `Space f h`; Review and Citations sections use `Space r r`, `Enter`, `R`. CHANGELOG `[Unreleased]`: one entry for the new keys (replacing the LazyVim entry's text). FORK.md leader row.
- [ ] **Step 3:** Re-shoot the three screenshots with the scratch wrapper's settings (100×30 for leader and picker, 100×34 for help); view each PNG.
- [ ] **Step 4:** `./scripts/check.sh` — expected "All checks passed!".
- [ ] **Step 5: Commit** `Docs: keys as in Zotero Vim Plus`; merge `zvp-keys` into `yebo` (`--ff-only`), `cargo install --path . --locked --force`.
