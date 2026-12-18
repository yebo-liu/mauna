//! The interactive viewer: terminal setup, the event loop, and how keys,
//! mouse events and reader outcomes change the app.

mod command;
mod draw;
mod figures;
mod noninteractive;
mod picker;
mod review;

use std::collections::HashMap;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::Result;
use arboard::Clipboard;
use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEvent, KeyEventKind,
        KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
    tty::IsTty,
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    layout::Rect,
    widgets::ListState,
    Terminal,
};

use crate::{
    config::Config,
    document::*,
    keymap::{Action, KeyBinding, Keymap, KeymapPreset},
    layout::{DocLayout, LayoutOptions, Pos, Query, TextPos},
    reader::{Mode, Outcome, ReaderState},
    state::{DocumentState, StateManager},
    vim::{hints, Command, Feed, Motion, PendingKind, Scroll, VimParser},
    widgets::Panel,
    Cli,
};
use command::CmdLine;
use figures::Figures;
use review::{Popup, Sidebar};

/// Length of an animated page move.
const ANIMATION: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Document,
    Outline,
}

/// A page move being animated from `from` to the reader's `top`.
#[derive(Debug, Clone, Copy)]
struct Animation {
    from: usize,
    start: Instant,
}

/// What to do once the first layout exists.
#[derive(Default)]
struct Startup {
    saved: Option<DocumentState>,
    search: Option<String>,
    page: Option<usize>,
    outline: bool,
}

pub struct App {
    /// The document as loaded, with every tracked change.
    source: Document,
    /// `source` as the review mode reads it, with notes at the end.
    pub document: Document,
    review: crate::document::view::ViewMode,
    /// The document has tracked changes (the status bar shows the mode).
    has_changes: bool,
    sidebar: Option<Sidebar>,
    /// Where the sidebar was drawn last.
    sidebar_area: Rect,
    popup: Option<Popup>,
    /// A leader-menu list (`Space s f`, ...).
    picker: Option<picker::Picker>,
    /// What the last picker listed and what was typed in it (`Space s R`).
    last_picker: Option<(picker::Source, String)>,
    layout: DocLayout,
    /// (text width, text height) the layout was built for.
    layout_key: (u16, u16),
    reader: ReaderState,
    parser: VimParser,
    keymap: Keymap,
    custom: HashMap<KeyBinding, Action>,
    vim: bool,
    view: View,
    outline: Vec<OutlineItem>,
    outline_state: ListState,
    show_help: bool,
    /// Lines the help list is scrolled by, on short screens.
    help_scroll: u16,
    clipboard: Option<Clipboard>,
    message: Option<String>,
    /// `message` is an error (drawn in red).
    message_is_error: bool,
    pending: String,
    color: bool,
    /// `:set number`, `:set relativenumber`.
    pub(super) number: bool,
    pub(super) relative_number: bool,
    /// Dark or light terminal (`:set background`).
    pub(super) background: crate::theme::Background,
    max_width: Option<u16>,
    /// The text width before `Space u w` made it full, to go back to.
    full_width_from: Option<u16>,
    smooth_scroll: bool,
    anim: Option<Animation>,
    figures: Figures,
    /// Figures are drawn (`--images`, `:set images`).
    images: bool,
    /// Where the text was drawn last (for mouse clicks).
    text_area: Rect,
    startup: Option<Startup>,
    /// The `:` line being typed.
    cmdline: Option<CmdLine>,
    cmd_history: Vec<String>,
    /// A list shown until the next key (`:marks`, `:set`).
    panel: Option<Panel>,
    which_key: bool,
    which_key_delay: Duration,
    /// When the pending key sequence started waiting, for which-key.
    pending_since: Option<Instant>,
    /// When a `y` started waiting for a second `y`.
    y_since: Option<Instant>,
    /// The which-key panel is showing.
    show_hints: bool,
    /// Colour, images or the width changed: rebuild the layout.
    relayout_needed: bool,
}

impl App {
    pub fn new(document: Document, cli: &Cli, config: &Config) -> Self {
        let restore = cli.restore_position || config.display.restore_position();
        let saved = if restore {
            StateManager::load()
                .ok()
                .and_then(|m| m.get_state(&PathBuf::from(&document.metadata.file_path)))
        } else {
            None
        };
        let figures = if cli.images {
            Figures::load(&document)
        } else {
            Figures::default()
        };
        let outline = generate_outline(&document);
        Self {
            layout: DocLayout::default(),
            layout_key: (0, 0),
            reader: ReaderState::reader(
                config.display.scrolloff(),
                config.preset() == KeymapPreset::Vim,
            ),
            parser: VimParser::default(),
            keymap: config.build_keymap(),
            custom: config.custom_bindings(),
            vim: config.preset() == KeymapPreset::Vim,
            view: View::Document,
            outline,
            outline_state: ListState::default(),
            show_help: false,
            help_scroll: 0,
            clipboard: Clipboard::new().ok(),
            message: None,
            message_is_error: false,
            pending: String::new(),
            color: cli.color || config.display.color(),
            number: config.display.number,
            relative_number: config.display.relative_number,
            background: crate::theme::background(config.display.background.as_deref()),
            max_width: config.display.max_width.filter(|w| *w > 0),
            full_width_from: None,
            smooth_scroll: config.display.smooth_scroll(),
            anim: None,
            images: cli.images,
            figures,
            text_area: Rect::default(),
            cmdline: None,
            cmd_history: Vec::new(),
            panel: None,
            which_key: config.display.which_key(),
            which_key_delay: Duration::from_millis(config.display.which_key_delay()),
            pending_since: None,
            y_since: None,
            show_hints: false,
            relayout_needed: false,
            startup: Some(Startup {
                saved,
                search: cli.search.clone(),
                page: cli.page,
                outline: cli.outline,
            }),
            has_changes: review::has_changes(&document),
            sidebar: None,
            sidebar_area: Rect::default(),
            popup: None,
            picker: None,
            last_picker: None,
            review: config.display.review(),
            document: review::derive(&document, config.display.review()),
            source: document,
        }
    }

    /// Rebuild the layout when the text area changes size, folds change, or
    /// an option that changes the layout was set.
    fn ensure_layout(&mut self, text: Rect) {
        let key = (text.width, text.height);
        let stale = key != self.layout_key
            || self.layout.is_empty()
            || self.reader.refold
            || self.relayout_needed;
        if !stale {
            return;
        }
        self.layout_key = key;
        let refold = std::mem::take(&mut self.reader.refold);
        self.relayout_needed = false;
        let new = self.build_layout(text);
        if self.layout.is_empty() {
            self.reader.set_height(&new, text.height);
        } else {
            self.reader.height = text.height.max(1);
            if refold {
                self.reader.refolded(&self.layout, &new);
            } else {
                self.reader.relayout(&self.layout, &new);
            }
        }
        self.layout = new;
        self.figures.fit(&self.layout, text.height);
        self.anim = None;
        if let Some(startup) = self.startup.take() {
            self.apply_startup(startup);
        }
    }

    fn build_layout(&self, text: Rect) -> DocLayout {
        let opts = LayoutOptions {
            color: self.color,
            background: self.background,
            figure_rows: if self.images {
                self.figures.rows(text.width, text.height)
            } else {
                HashMap::new()
            },
            folds: self.reader.folds.iter().copied().collect(),
        };
        DocLayout::build(&self.document, text.width, &opts)
    }

    /// Apply a fold change or option change right away, so the next key in
    /// the same batch sees the new layout.
    fn sync_layout(&mut self) {
        if (self.reader.refold || self.relayout_needed) && self.text_area.width > 0 {
            self.ensure_layout(self.text_area);
        }
    }

    fn apply_startup(&mut self, s: Startup) {
        if let Some(saved) = &s.saved {
            if !saved.folds.is_empty() {
                self.reader.folds = saved.folds.iter().copied().collect();
                let text = Rect::new(0, 0, self.layout_key.0, self.layout_key.1);
                self.layout = self.build_layout(text);
                self.figures.fit(&self.layout, text.height);
            }
            self.cmd_history = saved.command_history.clone();
        }
        let l = &self.layout;
        // Start on the first character of text, not on a heading marker.
        self.reader.goto_text(l, TextPos::default(), false);
        if let Some(saved) = s.saved {
            if let Some(pos) = saved.pos {
                self.reader.goto_text(l, pos, false);
                if let Some(top) = saved.top_pos {
                    self.reader.top = l.screen_pos(top).line.min(self.reader.cursor.line);
                    self.reader.goto_text(l, pos, false);
                }
            } else if let Some(&line) = l.element_first_line.get(saved.scroll_offset) {
                self.reader
                    .goto_text(l, l.text_pos(Pos { line, col: 0 }), false);
            }
            self.reader.marks.map = saved.marks;
            self.reader.search.history = saved.search_history;
            if !saved.last_search.is_empty() {
                self.reader
                    .search
                    .set_query(l, Query::new(&saved.last_search));
                self.reader.highlight = false;
            }
        }
        if let Some(page) = s.page {
            let element = page.saturating_sub(1) * 10;
            let line = l
                .element_first_line
                .get(element)
                .copied()
                .unwrap_or(l.last_line());
            self.reader
                .goto_text(l, l.text_pos(Pos { line, col: 0 }), false);
        }
        if let Some(q) = s.search {
            self.reader.search.push_history(&q);
            self.reader.search.set_query(l, Query::new(&q));
            self.reader.search.forward = true;
            self.reader.goto_text(l, TextPos::default(), false);
            let outcome = self.reader.apply(
                l,
                Command::SearchNext {
                    reverse: false,
                    count: None,
                },
            );
            self.handle_outcome(outcome);
        }
        if s.outline {
            self.open_outline();
        }
    }

    /// The first line drawn: the reader's `top`, or a step of a page animation.
    fn display_top(&self) -> usize {
        match self.anim {
            Some(a) => {
                let t = a.start.elapsed().as_secs_f32() / ANIMATION.as_secs_f32();
                interpolate(a.from, self.reader.top, t)
            }
            None => self.reader.top,
        }
    }

    /// Ends a finished animation; true while one is running.
    fn animating(&mut self) -> bool {
        if let Some(a) = self.anim {
            if a.start.elapsed() >= ANIMATION {
                self.anim = None;
            }
        }
        self.anim.is_some()
    }

    /// Handle one event; true means quit.
    fn handle_event(&mut self, event: Event) -> bool {
        match event {
            Event::Key(key) if key.kind == KeyEventKind::Press => self.handle_key(key),
            Event::Mouse(mouse) => {
                self.handle_mouse(mouse);
                false
            }
            _ => false,
        }
    }

    fn handle_key(&mut self, key: KeyEvent) -> bool {
        let quit = self.handle_key_inner(key);
        self.sync_layout();
        self.update_hint_timer();
        if !self.parser.flushable() {
            self.y_since = None;
        } else if self.y_since.is_none() {
            self.y_since = Some(Instant::now());
        }
        quit
    }

    /// Time left before a waiting `y` acts alone.
    fn y_wait(&self) -> Option<Duration> {
        self.y_since
            .map(|since| crate::vim::Y_TIMEOUT.saturating_sub(since.elapsed()))
    }

    /// A `y` waited long enough: act as `y` alone.
    fn flush_y(&mut self) -> bool {
        self.y_since = None;
        self.pending.clear();
        self.update_hint_timer();
        match self.parser.flush() {
            Some(cmd) => {
                let outcome = self.reader.apply(&self.layout, cmd);
                let quit = self.handle_outcome(outcome);
                self.sync_layout();
                quit
            }
            None => false,
        }
    }

    fn handle_key_inner(&mut self, key: KeyEvent) -> bool {
        self.anim = None;
        self.show_hints = false;
        if self.show_help {
            let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
            match key.code {
                KeyCode::Char('j') | KeyCode::Down => self.help_scroll += 1,
                KeyCode::Char('k') | KeyCode::Up => {
                    self.help_scroll = self.help_scroll.saturating_sub(1)
                }
                KeyCode::Char('d') if ctrl => self.help_scroll += 10,
                KeyCode::Char('u') if ctrl => {
                    self.help_scroll = self.help_scroll.saturating_sub(10)
                }
                _ => {
                    self.show_help = false;
                    self.help_scroll = 0;
                }
            }
            return false;
        }
        if self.panel.take().is_some() {
            return false;
        }
        if self.picker.is_some() {
            self.picker_key(key);
            return false;
        }
        if self.popup.is_some() {
            self.popup_key(key);
            return false;
        }
        if self.view == View::Outline {
            return self.outline_key(key);
        }
        if self.cmdline.is_some() {
            return self.cmdline_key(key);
        }
        self.message = None;
        if self.sidebar.as_ref().is_some_and(|s| s.focused) {
            return self.sidebar_key(key);
        }
        self.message_is_error = false;
        let outcome = if self.reader.mode == Mode::Prompt {
            self.reader.prompt_key(&self.layout, key)
        } else if self.reader.mode == Mode::Label {
            self.reader.label_key(&self.layout, key)
        } else if self.vim {
            match self.custom.get(&binding(key)).copied() {
                Some(action) if self.parser.is_idle() => self.run_action(action),
                _ => match self.parser.feed(key, self.key_mode()) {
                    Feed::Pending(keys) => {
                        self.pending = keys;
                        return false;
                    }
                    Feed::Command(cmd) => {
                        self.pending.clear();
                        self.reader.apply(&self.layout, cmd)
                    }
                    Feed::Ignored => {
                        self.pending.clear();
                        Outcome::None
                    }
                },
            }
        } else {
            match self.keymap.get_action(&binding(key)) {
                Some(action) => self.run_action(action),
                None => Outcome::None,
            }
        };
        self.handle_outcome(outcome)
    }

    /// A single-key action from a legacy preset or `[keymap.custom]`.
    fn run_action(&mut self, action: Action) -> Outcome {
        let cmd = match action {
            Action::ScrollUp => scroll(Scroll::LineUp),
            Action::ScrollDown => scroll(Scroll::LineDown),
            Action::PageUp => scroll(Scroll::PageUp),
            Action::PageDown => scroll(Scroll::PageDown),
            Action::HalfPageUp => scroll(Scroll::HalfUp),
            Action::HalfPageDown => scroll(Scroll::HalfDown),
            Action::GotoStart => Command::Move {
                motion: Motion::FileStart,
                count: None,
            },
            Action::GotoEnd => Command::Move {
                motion: Motion::FileEnd,
                count: None,
            },
            Action::ToggleOutline => Command::ToggleOutline,
            Action::EnterSearch => Command::StartSearch { forward: true },
            Action::ToggleHelp => Command::ToggleHelp,
            Action::ToggleSearchState => Command::ClearHighlight,
            Action::SearchNext => Command::SearchNext {
                reverse: false,
                count: None,
            },
            Action::SearchPrevious => Command::SearchNext {
                reverse: true,
                count: None,
            },
            Action::Copy => Command::CopyDocument,
            Action::Quit => Command::Quit,
            Action::Escape => Command::Escape,
            Action::OutlineSelect | Action::SearchDeleteChar | Action::SearchSubmit => {
                return Outcome::None
            }
        };
        self.reader.apply(&self.layout, cmd)
    }

    /// Act on a reader outcome; true means quit.
    fn handle_outcome(&mut self, outcome: Outcome) -> bool {
        match outcome {
            Outcome::None => {}
            Outcome::Quit => return true,
            Outcome::Yank(text) => {
                let what = match text.lines().count() {
                    0 | 1 => format!("{} characters yanked", text.chars().count()),
                    n => format!("{n} lines yanked"),
                };
                self.message = Some(match self.copy(&text) {
                    Ok(()) => what,
                    Err(e) => e,
                });
            }
            Outcome::Message(m) => self.message = Some(m),
            Outcome::OpenOutline => self.open_outline(),
            Outcome::ToggleHelp => self.show_help = !self.show_help,
            Outcome::CopyDocument => {
                use crate::document::view::{view, with_notes, ViewMode};
                let final_text = with_notes(view(&self.source, ViewMode::Final));
                let text = crate::export::format_as_text(&final_text);
                self.message = Some(match self.copy(&text) {
                    Ok(()) => "Copied the document to the clipboard".into(),
                    Err(e) => e,
                });
            }
            Outcome::CommandLine => self.cmdline = Some(CmdLine::default()),
            Outcome::App(cmd) => self.app_command(cmd),
            Outcome::Animate { from_top } => {
                if self.smooth_scroll {
                    self.anim = Some(Animation {
                        from: from_top,
                        start: Instant::now(),
                    });
                }
            }
        }
        false
    }

    /// Copy to the system clipboard, falling back to the terminal (OSC 52).
    fn copy(&mut self, text: &str) -> Result<(), String> {
        if let Some(clipboard) = &mut self.clipboard {
            if clipboard.set_text(text.to_string()).is_ok() {
                return Ok(());
            }
        }
        let seq = format!("\x1b]52;c;{}\x07", base64(text.as_bytes()));
        let mut out = io::stdout();
        out.write_all(seq.as_bytes())
            .and_then(|_| out.flush())
            .map_err(|_| "Clipboard not available".to_string())
    }

    fn handle_mouse(&mut self, mouse: MouseEvent) {
        self.anim = None;
        if self.cmdline.is_some() || self.reader.mode == Mode::Label || self.picker.is_some() {
            return;
        }
        match (self.view, mouse.kind) {
            (View::Outline, MouseEventKind::ScrollUp) => self.outline_move(-1),
            (View::Outline, MouseEventKind::ScrollDown) => self.outline_move(1),
            (View::Document, MouseEventKind::ScrollUp) => {
                self.reader.apply(&self.layout, scroll_n(Scroll::LineUp, 3));
            }
            (View::Document, MouseEventKind::ScrollDown) => {
                self.reader
                    .apply(&self.layout, scroll_n(Scroll::LineDown, 3));
            }
            (View::Document, MouseEventKind::Down(MouseButton::Left))
                if self.sidebar_click(mouse.column, mouse.row) => {}
            (View::Document, MouseEventKind::Down(MouseButton::Left)) => {
                self.popup = None;
                if let Some(p) = self.mouse_pos(mouse) {
                    self.reader.click(&self.layout, p);
                }
            }
            (View::Document, MouseEventKind::Drag(MouseButton::Left)) => {
                if let Some(p) = self.mouse_pos(mouse) {
                    self.reader.drag(&self.layout, p);
                }
            }
            _ => {}
        }
    }

    /// Layout position under the mouse, if it is over the text.
    fn mouse_pos(&self, mouse: MouseEvent) -> Option<Pos> {
        let a = self.text_area;
        if mouse.row < a.y || mouse.row >= a.y + a.height || self.layout.is_empty() {
            return None;
        }
        let line = self.reader.top + (mouse.row - a.y) as usize;
        if line > self.layout.last_line() {
            return None;
        }
        Some(Pos {
            line,
            col: mouse.column.saturating_sub(a.x),
        })
    }

    /// Show the outline with the heading of the cursor's section selected.
    fn open_outline(&mut self) {
        let element = if self.layout.is_empty() {
            0
        } else {
            let t = self.layout.text_pos(self.reader.cursor);
            self.layout.blocks.get(t.block).map_or(0, |b| b.element)
        };
        let here = self
            .outline
            .iter()
            .rposition(|item| item.element_index <= element)
            .unwrap_or(0);
        self.outline_state.select(if self.outline.is_empty() {
            None
        } else {
            Some(here)
        });
        self.view = View::Outline;
    }

    fn outline_move(&mut self, delta: isize) {
        let len = self.outline.len();
        if len == 0 {
            return;
        }
        let current = self.outline_state.selected().unwrap_or(0) as isize;
        let next = (current + delta).clamp(0, len as isize - 1) as usize;
        self.outline_state.select(Some(next));
    }

    /// Keys in the outline: movement keys move the selection, Enter opens it.
    fn outline_key(&mut self, key: KeyEvent) -> bool {
        let action = match key.code {
            KeyCode::Enter => Some(Action::OutlineSelect),
            _ => self.keymap.get_action(&binding(key)),
        };
        let step = match action {
            Some(Action::ScrollUp) => Some(-1),
            Some(Action::ScrollDown) => Some(1),
            Some(Action::HalfPageUp) => Some(-5),
            Some(Action::HalfPageDown) => Some(5),
            Some(Action::PageUp) => Some(-10),
            Some(Action::PageDown) => Some(10),
            Some(Action::GotoStart) => Some(isize::MIN / 2),
            Some(Action::GotoEnd) => Some(isize::MAX / 2),
            _ => None,
        };
        if let Some(step) = step {
            self.outline_move(step);
            return false;
        }
        match action {
            Some(Action::Quit) => return true,
            Some(Action::ToggleOutline) | Some(Action::Escape) => self.view = View::Document,
            Some(Action::OutlineSelect) => {
                let element = self
                    .outline_state
                    .selected()
                    .and_then(|i| self.outline.get(i))
                    .map(|item| item.element_index);
                if let Some(e) = element {
                    // Open the folds that hide the heading first.
                    let hiding = crate::reader::fold::containing(&self.layout, e);
                    if !hiding.is_empty() {
                        for i in hiding {
                            self.reader.folds.remove(&self.layout.sections[i].element);
                        }
                        self.reader.refold = true;
                        self.sync_layout();
                    }
                    if let Some(&line) = self.layout.element_first_line.get(e) {
                        self.reader.goto_heading(&self.layout, line);
                    }
                }
                self.view = View::Document;
            }
            Some(Action::ToggleHelp) => self.show_help = true,
            _ => {}
        }
        false
    }

    /// The key table the reader's mode reads keys with.
    fn key_mode(&self) -> crate::vim::KeyMode {
        use crate::vim::KeyMode;
        match self.reader.mode {
            Mode::Visual { .. } => KeyMode::Visual,
            Mode::Normal => KeyMode::Normal,
            _ => KeyMode::Cursor,
        }
    }

    /// Start or stop the which-key timer after a key.
    fn update_hint_timer(&mut self) {
        let waiting = self.vim
            && self.which_key
            && self.view == View::Document
            && self.parser.pending_kind().is_some_and(has_hints);
        if !waiting {
            self.pending_since = None;
            self.show_hints = false;
        } else if self.pending_since.is_none() {
            self.pending_since = Some(Instant::now());
        }
    }

    /// Time left before the which-key panel opens, if it is due.
    fn hint_wait(&self) -> Option<Duration> {
        match self.pending_since {
            Some(since) if !self.show_hints => {
                Some(self.which_key_delay.saturating_sub(since.elapsed()))
            }
            _ => None,
        }
    }

    /// The which-key panel for the keys waiting now.
    fn hints_panel(&self) -> Option<Panel> {
        let kind = self.parser.pending_kind()?;
        let mut entries: Vec<(String, String)> = Vec::new();
        if matches!(kind, PendingKind::Mark | PendingKind::Quote { .. }) {
            let l = &self.layout;
            let mut marks: Vec<_> = self.reader.marks.map.iter().collect();
            marks.sort();
            for (c, t) in marks {
                entries.push((
                    c.to_string(),
                    command::line_preview(l, l.screen_pos(*t).line),
                ));
            }
            if let (PendingKind::Quote { .. }, Some(t)) = (kind, self.reader.marks.last_jump) {
                entries.push(("'".into(), command::line_preview(l, l.screen_pos(t).line)));
            }
        }
        entries.extend(
            hints::hints(kind, self.key_mode())
                .iter()
                .map(|h| (h.keys.to_string(), h.desc.to_string())),
        );
        (!entries.is_empty()).then(|| Panel {
            title: self.pending.clone(),
            entries,
        })
    }

    /// The reading position and marks to remember for this document.
    fn saved_state(&self) -> DocumentState {
        let l = &self.layout;
        let mut state = DocumentState {
            last_search: self
                .reader
                .search
                .query
                .as_ref()
                .map(|q| q.text.clone())
                .unwrap_or_default(),
            marks: self.reader.marks.map.clone(),
            search_history: self.reader.search.history.clone(),
            folds: self.reader.folds.iter().copied().collect(),
            command_history: self.cmd_history.clone(),
            ..DocumentState::default()
        };
        if !l.is_empty() {
            let pos = l.text_pos(self.reader.cursor);
            state.pos = Some(pos);
            state.top_pos = Some(l.text_pos(Pos {
                line: self.reader.top,
                col: 0,
            }));
            state.scroll_offset = l.blocks.get(pos.block).map_or(0, |b| b.element);
        }
        state
    }
}

/// Save the reading state for next time (errors are ignored).
fn save_app_state(app: &App) {
    let mut manager = StateManager::load().unwrap_or_default();
    let path = PathBuf::from(&app.document.metadata.file_path);
    manager.set_state(&path, app.saved_state());
    let _ = manager.save();
}

pub async fn run_viewer(document: Document, cli: &Cli, config: &Config) -> Result<()> {
    if !cli.force_ui && !IsTty::is_tty(&io::stdout()) {
        let document = review::derive(&document, crate::document::view::ViewMode::Final);
        return noninteractive::run_non_interactive(document, cli).await;
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(document, cli, config);
    if let Some(note) =
        crate::document::convert::notice(Path::new(&app.document.metadata.file_path))
    {
        app.message = Some(note);
    }
    let res = run_app(&mut terminal, &mut app);
    save_app_state(&app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("{err:?}");
    }
    Ok(())
}

/// Draw, then wait for input; every event already waiting is handled before
/// the next frame, so a held key never queues up frames.
fn run_app<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> Result<()> {
    let mut dirty = true;
    loop {
        let was_animating = app.anim.is_some();
        let animating = app.animating();
        // Keep drawing while animating, and once more when it ends (cursor, figures).
        if dirty || animating || was_animating {
            terminal.draw(|f| draw::draw(f, app))?;
            dirty = false;
        }
        let wait = if app.anim.is_some() {
            Duration::from_millis(16)
        } else {
            [app.hint_wait(), app.y_wait()]
                .into_iter()
                .flatten()
                .min()
                .unwrap_or(Duration::from_secs(60))
        };
        if !event::poll(wait)? {
            if app.hint_wait().is_some_and(|w| w.is_zero()) {
                app.show_hints = true;
                dirty = true;
            }
            if app.y_wait().is_some_and(|w| w.is_zero()) {
                if app.flush_y() {
                    return Ok(());
                }
                dirty = true;
            }
            continue;
        }
        loop {
            if app.handle_event(event::read()?) {
                return Ok(());
            }
            if !event::poll(Duration::ZERO)? {
                break;
            }
        }
        dirty = true;
    }
}

/// Prefixes that get a which-key panel (any character follows `f`/`t`).
fn has_hints(kind: PendingKind) -> bool {
    kind != PendingKind::Find
}

/// The binding a key event matches in a keymap (Shift is part of the char).
fn binding(key: KeyEvent) -> KeyBinding {
    let modifiers = match key.code {
        KeyCode::Char(_) => key.modifiers - KeyModifiers::SHIFT,
        _ => key.modifiers,
    };
    KeyBinding::new(key.code, modifiers)
}

fn scroll(scroll: Scroll) -> Command {
    Command::Scroll {
        scroll,
        count: None,
    }
}

fn scroll_n(scroll: Scroll, n: usize) -> Command {
    Command::Scroll {
        scroll,
        count: Some(n),
    }
}

/// Ease-out from `from` to `to` at time `t` (0 to 1).
fn interpolate(from: usize, to: usize, t: f32) -> usize {
    let t = t.clamp(0.0, 1.0);
    let eased = 1.0 - (1.0 - t).powi(3);
    let (from, to) = (from as f32, to as f32);
    (from + (to - from) * eased).round() as usize
}

/// Standard base64 for OSC 52.
fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            chunk.get(1).copied().unwrap_or(0),
            chunk.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(TABLE[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolation_runs_from_start_to_target() {
        assert_eq!(interpolate(10, 30, 0.0), 10);
        assert_eq!(interpolate(10, 30, 1.0), 30);
        assert_eq!(interpolate(30, 10, 1.0), 10);
        let steps: Vec<usize> = (0..=10)
            .map(|i| interpolate(0, 100, i as f32 / 10.0))
            .collect();
        assert!(steps.windows(2).all(|w| w[0] <= w[1]));
        assert_eq!(interpolate(5, 9, 7.0), 9);
    }

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64("地".as_bytes()), "5Zyw");
    }
}
