//! The viewer driven by keys on a screen in memory: tabs, opening files and
//! the finder.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use clap::Parser;
use crossterm::event::{
    Event, KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::{backend::TestBackend, Terminal};

use super::{draw, App, Figures, Goes, Startup};
use crate::config::Config;
use crate::document::Document;
use crate::layout::test_util::{doc, heading, para};
use crate::Cli;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/minimal.docx");

/// A folder removed with this value.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mauna_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // Temporary folders are links on macOS.
        Folder(dir.canonicalize().unwrap())
    }

    /// A readable Word file at `name`.
    pub fn word(&self, name: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::copy(FIXTURE, &path).unwrap();
        path
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

struct Screen {
    app: App,
    terminal: Terminal<TestBackend>,
}

impl Screen {
    fn sized(width: u16, height: u16) -> Self {
        let cli = Cli::parse_from(["mauna"]);
        let mut app = App::new(&cli, &Config::default());
        // Nothing of the person running the tests is read or written.
        app.persist = false;
        app.clipboard = None;
        app.smooth_scroll = false;
        let terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        let mut screen = Screen { app, terminal };
        screen.draw();
        screen
    }

    fn new() -> Self {
        Self::sized(80, 20)
    }

    /// With a tab for each document.
    fn with(documents: Vec<Document>) -> Self {
        let mut screen = Self::new();
        for d in documents {
            let tab = screen
                .app
                .new_tab(d, Figures::default(), Startup::default());
            screen.app.show_in_front(tab);
        }
        screen.draw();
        screen
    }

    fn draw(&mut self) {
        let app = &mut self.app;
        self.terminal.draw(|f| draw::draw(f, app)).unwrap();
    }

    /// Type `keys`; true when mauna would quit. `\r` is Enter, `\x1b` Esc.
    fn keys(&mut self, keys: &str) -> bool {
        for c in keys.chars() {
            let code = match c {
                '\r' => KeyCode::Enter,
                '\x1b' => KeyCode::Esc,
                c => KeyCode::Char(c),
            };
            let key = KeyEvent::new(code, KeyModifiers::NONE);
            if self.app.handle_event(Event::Key(key)) {
                return true;
            }
        }
        self.draw();
        false
    }

    fn rows(&self) -> Vec<String> {
        let buffer = self.terminal.backend().buffer();
        let width = buffer.area.width as usize;
        buffer
            .content
            .chunks(width.max(1))
            .map(|row| row.iter().map(|c| c.symbol()).collect())
            .collect()
    }

    fn text(&self) -> String {
        self.rows().join("\n")
    }

    fn front(&self) -> String {
        super::open::file_name(self.app.tab.path())
    }

    /// Wait for the threads to finish.
    fn settle(&mut self) {
        let start = Instant::now();
        while self.app.busy() {
            assert!(start.elapsed() < Duration::from_secs(20), "still busy");
            self.app.tick();
            std::thread::sleep(Duration::from_millis(2));
        }
        self.draw();
    }
}

fn long(name: &str) -> Document {
    let mut body = vec![heading(1, "Start", None)];
    body.extend((0..60).map(|i| para(&format!("{name} line {i}"))));
    let mut d = doc(body);
    d.metadata.file_path = format!("/{name}/{name}.docx");
    d
}

#[test]
fn one_document_has_no_tab_bar() {
    let s = Screen::with(vec![long("a")]);
    assert!(s.rows()[0].contains("Start"), "{}", s.rows()[0]);
    let s = Screen::with(vec![long("a"), long("b")]);
    let bar = &s.rows()[0];
    assert!(bar.contains("a.docx") && bar.contains("▸ b.docx"), "{bar}");
}

#[test]
fn tabs_wrap_and_keep_their_places() {
    let mut s = Screen::with(vec![long("a"), long("b"), long("c")]);
    s.keys("K");
    assert_eq!(s.front(), "a.docx");
    s.keys("20j");
    let top = s.app.tab.reader.top;
    assert_eq!(top, 20);
    s.keys("J");
    assert_eq!(s.front(), "c.docx");
    assert_eq!(s.app.tab.reader.top, 0);
    s.keys("zM/line 7\r");
    s.keys("JJ");
    assert_eq!(s.front(), "a.docx");
    assert_eq!(s.app.tab.reader.top, top);
    assert!(s.app.tab.reader.search.query.is_none());
    assert!(s.app.tab.reader.folds.is_empty());
}

#[test]
fn closing_goes_to_the_next_tab_and_the_last_one_quits() {
    let mut s = Screen::with(vec![long("a"), long("b"), long("c")]);
    s.keys("J");
    assert!(!s.keys("q"));
    assert_eq!(s.front(), "c.docx");
    assert!(!s.keys(":q\r"));
    assert_eq!(s.front(), "a.docx");
    assert!(s.keys(" q"));
}

#[test]
fn qall_quits_with_tabs_open() {
    let mut s = Screen::with(vec![long("a"), long("b")]);
    assert!(s.keys(":qa\r"));
    assert_eq!(s.app.tab_count(), 2);
}

#[test]
fn a_letter_or_a_click_goes_to_a_tab() {
    let mut s = Screen::with(vec![long("a"), long("b"), long("c")]);
    s.keys(" bj");
    assert!(s.rows()[0].contains("a a.docx"), "{}", s.rows()[0]);
    s.keys("s");
    assert_eq!(s.front(), "b.docx");
    s.keys(" bjz");
    assert_eq!(s.front(), "b.docx");
    let bar = s.rows()[0].clone();
    let x = bar[..bar.find("c.docx").unwrap()].chars().count() as u16;
    s.app.handle_event(Event::Mouse(MouseEvent {
        kind: MouseEventKind::Down(MouseButton::Left),
        column: x,
        row: 0,
        modifiers: KeyModifiers::NONE,
    }));
    assert_eq!(s.front(), "c.docx");
}

#[test]
fn files_open_in_tabs_once() {
    let dir = Folder::new("open_once");
    let (a, b) = (dir.word("板块 a.docx"), dir.word("b.docx"));
    let mut s = Screen::new();
    s.app.open_path(&a, Goes::Front);
    s.settle();
    s.keys(&format!(":e {}\r", b.display()));
    s.settle();
    assert_eq!(s.app.tab_names(), ["板块 a.docx", "b.docx"]);
    s.keys(&format!(":e {}\r", a.display()));
    s.settle();
    assert_eq!(s.app.tab_count(), 2);
    assert_eq!(s.front(), "板块 a.docx");
}

#[test]
fn a_file_that_cannot_be_read_changes_nothing() {
    let dir = Folder::new("open_bad");
    let bad = dir.0.join("bad.docx");
    std::fs::write(&bad, b"not a zip").unwrap();
    let mut s = Screen::with(vec![long("a")]);
    for path in [bad, dir.0.join("gone.docx")] {
        s.app.open_path(&path, Goes::Front);
        s.settle();
        assert!(s.app.message_is_error);
        assert_eq!(s.app.tab_names(), ["a.docx"]);
        s.keys("j");
    }
}

#[test]
fn files_named_together_keep_their_order() {
    let dir = Folder::new("open_order");
    let names = ["a.docx", "b.docx", "c.docx", "d.docx"];
    let paths: Vec<PathBuf> = names.iter().map(|n| dir.word(n)).collect();
    let mut s = Screen::with(vec![long("first")]);
    for (i, p) in paths.iter().enumerate() {
        s.app.open_path(p, Goes::Behind(i));
    }
    s.settle();
    assert_eq!(s.front(), "first.docx");
    assert_eq!(s.app.tab_names()[1..], names);
}

#[test]
fn typing_is_not_interrupted_by_a_file() {
    let dir = Folder::new("open_typing");
    let a = dir.word("a.docx");
    let mut s = Screen::with(vec![long("x")]);
    s.app.open_path(&a, Goes::Front);
    s.keys("/lin");
    std::thread::sleep(Duration::from_millis(300));
    s.app.tick();
    assert_eq!(s.front(), "x.docx");
    s.keys("e 9\r");
    s.settle();
    assert_eq!(s.front(), "a.docx");
}

#[test]
fn small_windows_draw() {
    for (w, h) in [(20, 4), (1, 1), (3, 8), (200, 6)] {
        let mut s = Screen::sized(w, h);
        for d in [long("a"), long("板块重建")] {
            let tab = s.app.new_tab(d, Figures::default(), Startup::default());
            s.app.show_in_front(tab);
        }
        s.draw();
        s.keys("jK bja q");
    }
}

#[test]
fn a_setting_changed_in_one_tab_reaches_the_others() {
    let mut s = Screen::with(vec![long("a"), long("b")]);
    s.keys(":set tw=30 so=3\r");
    s.keys("K");
    assert_eq!(s.app.tab.layout.width, 30);
    assert_eq!(s.app.tab.reader.scrolloff, 3);
    assert!(s.text().contains("a line 3"));
}
