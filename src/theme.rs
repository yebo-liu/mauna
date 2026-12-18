//! Light or dark terminal: the few colours mauna paints behind text (status
//! bar, selected list entries, search matches, commented text) must suit
//! the terminal's background, or dark text lands on a dark fill.

use std::time::Duration;

use ratatui::style::{Color, Modifier, Style};

/// The terminal's background, as vim's `background` option names it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Background {
    #[default]
    Dark,
    Light,
}

impl Background {
    /// `dark` or `light`; anything else is None.
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "dark" => Some(Background::Dark),
            "light" => Some(Background::Light),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Background::Dark => "dark",
            Background::Light => "light",
        }
    }

    /// The status bar, after the mode badges.
    pub fn status(self) -> Style {
        match self {
            Background::Dark => Style::default().fg(Color::White).bg(Color::DarkGray),
            Background::Light => Style::default()
                .fg(Color::Indexed(235))
                .bg(Color::Indexed(252)),
        }
    }

    /// The selected entry of a list or the sidebar; `focused` when the list
    /// has the keys. The text keeps the terminal's own colour, so only a
    /// fill that suits the background is set.
    pub fn selection(self, focused: bool) -> Style {
        let bg = match (self, focused) {
            (Background::Dark, true) => Color::Rgb(40, 50, 70),
            (Background::Dark, false) => Color::Rgb(35, 35, 35),
            (Background::Light, true) => Color::Rgb(196, 214, 238),
            (Background::Light, false) => Color::Rgb(222, 222, 222),
        };
        Style::default().bg(bg)
    }

    /// The selected entry of a picker list.
    pub fn picker_selection(self) -> Style {
        self.selection(true).add_modifier(Modifier::BOLD)
    }

    /// Search matches other than the current one.
    pub fn search_match(self) -> Style {
        match self {
            Background::Dark => Style::default().bg(Color::Indexed(240)),
            Background::Light => Style::default().bg(Color::Indexed(251)),
        }
    }

    /// Behind text a comment is attached to (with colour on).
    pub fn comment(self) -> Color {
        match self {
            Background::Dark => Color::Rgb(72, 62, 18),
            Background::Light => Color::Rgb(248, 225, 140),
        }
    }

    /// Equations in their own colour (with colour on): bright on dark,
    /// the terminal's text colour on light.
    pub fn equation(self) -> Color {
        match self {
            Background::Dark => Color::White,
            Background::Light => Color::Reset,
        }
    }
}

/// The background to use: `choice` (`dark`, `light`, or `auto`/None to
/// ask). Asking queries the terminal's background colour (OSC 11), then
/// reads `COLORFGBG`, and falls back to dark.
pub fn background(choice: Option<&str>) -> Background {
    if let Some(b) = choice.and_then(Background::parse) {
        return b;
    }
    let mut options = terminal_colorsaurus::QueryOptions::default();
    options.timeout = Duration::from_millis(200);
    match terminal_colorsaurus::theme_mode(options) {
        Ok(terminal_colorsaurus::ThemeMode::Light) => Background::Light,
        Ok(terminal_colorsaurus::ThemeMode::Dark) => Background::Dark,
        Err(_) => from_colorfgbg(std::env::var("COLORFGBG").ok().as_deref()),
    }
}

/// `COLORFGBG="15;0"`: the last field is the background's ANSI index;
/// 7 and 9-15 are light.
fn from_colorfgbg(value: Option<&str>) -> Background {
    let bg = value
        .and_then(|v| v.rsplit(';').next())
        .and_then(|n| n.trim().parse::<u8>().ok());
    match bg {
        Some(7 | 9..=15) => Background::Light,
        _ => Background::Dark,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_parse_both_ways() {
        for b in [Background::Dark, Background::Light] {
            assert_eq!(Background::parse(b.name()), Some(b));
        }
        assert_eq!(Background::parse(" Light "), Some(Background::Light));
        assert_eq!(Background::parse("auto"), None);
    }

    #[test]
    fn a_choice_wins_without_asking() {
        assert_eq!(background(Some("light")), Background::Light);
        assert_eq!(background(Some("dark")), Background::Dark);
    }

    #[test]
    fn colorfgbg_names_the_background() {
        assert_eq!(from_colorfgbg(Some("0;15")), Background::Light);
        assert_eq!(from_colorfgbg(Some("0;default;15")), Background::Light);
        assert_eq!(from_colorfgbg(Some("15;0")), Background::Dark);
        assert_eq!(from_colorfgbg(Some("nonsense")), Background::Dark);
        assert_eq!(from_colorfgbg(None), Background::Dark);
    }

    #[test]
    fn light_fills_are_light() {
        let light = |c: Color| match c {
            Color::Rgb(r, g, b) => (r as u16 + g as u16 + b as u16) / 3 > 160,
            Color::Indexed(i) => i >= 248,
            _ => false,
        };
        let l = Background::Light;
        assert!(light(l.status().bg.unwrap()));
        assert!(light(l.selection(true).bg.unwrap()));
        assert!(light(l.selection(false).bg.unwrap()));
        assert!(light(l.search_match().bg.unwrap()));
        assert!(light(l.comment()));
    }
}
