//! Tables. A cell too long for its column wraps inside it, so nothing is cut;
//! when columns would be too narrow to read, each row is shown as
//! `Header: value` lines instead.

use super::*;

/// Columns narrower than this (when their text is longer) are not worth
/// reading: the rows are stacked instead.
const NARROW: usize = 8;
/// Between two columns.
const GAP: &str = " │ ";

/// Widths for columns whose longest lines are `natural` wide, in `room`
/// columns without the gaps. All of them when they fit; else the short ones
/// keep theirs and the long ones share the rest. None when a column would be
/// too narrow to read.
fn widths(natural: &[usize], room: usize) -> Option<Vec<usize>> {
    if natural.iter().sum::<usize>() <= room {
        return Some(natural.to_vec());
    }
    let mut out = vec![0; natural.len()];
    let mut long: Vec<usize> = (0..natural.len()).collect();
    let mut left = room;
    loop {
        let share = left / long.len().max(1);
        let short: Vec<usize> = long
            .iter()
            .copied()
            .filter(|&i| natural[i] <= share)
            .collect();
        if short.is_empty() {
            let mut extra = left - share * long.len();
            for &i in &long {
                out[i] = share + usize::from(extra > 0);
                extra = extra.saturating_sub(1);
            }
            break;
        }
        for &i in &short {
            out[i] = natural[i];
            left -= natural[i];
        }
        long.retain(|i| !short.contains(i));
    }
    let narrow = long.iter().any(|&i| out[i] < NARROW);
    (!narrow || natural.len() == 1).then_some(out)
}

/// The width of the longest line of `s`.
fn longest_line(s: &str) -> usize {
    s.split('\n').map(UnicodeWidthStr::width).max().unwrap_or(0)
}

/// One row: its text, and each cell's runs with where its text starts.
struct Row {
    text: String,
    cells: Vec<(usize, Vec<FormattedRun>, TextAlignment)>,
}

impl Row {
    fn new(cells: &[TableCell]) -> Self {
        let mut offset = 0;
        Row {
            text: cells
                .iter()
                .map(|c| c.content.as_str())
                .collect::<Vec<_>>()
                .join("\t"),
            cells: cells
                .iter()
                .map(|c| {
                    let at = offset;
                    offset += c.content.chars().count() + 1;
                    (at, c.runs(), c.alignment)
                })
                .collect(),
        }
    }
}

impl Builder<'_> {
    pub(super) fn table(&mut self, index: usize, table: &TableData) {
        if table.metadata.page_break {
            self.page_lines.push(self.out.lines.len());
        }
        let mut first_block = true;
        if let Some(title) = &table.metadata.title {
            let style = self.style(Color::Cyan).add_modifier(Modifier::BOLD);
            let block = self.begin_block(index, BlockKind::Caption, title.clone(), true);
            let gs = plain_graphemes(title, style);
            self.wrapped(&gs, block, ("", style), "");
            self.end_block(block);
            first_block = false;
        }

        let has_header = table.metadata.has_headers && !table.headers.is_empty();
        let header = has_header.then_some(&table.headers);
        let all = || header.into_iter().chain(&table.rows);
        let cols = all().map(Vec::len).max().unwrap_or(0);
        if cols == 0 {
            return self.blank();
        }
        let natural: Vec<usize> = (0..cols)
            .map(|c| {
                all()
                    .filter_map(|row| row.get(c))
                    .map(|cell| longest_line(&cell.content))
                    .max()
                    .unwrap_or(0)
                    .max(3)
            })
            .collect();
        let room = (self.width as usize).saturating_sub((cols - 1) * GAP.width());
        match widths(&natural, room.max(1)) {
            Some(widths) => self.columns(index, table, header, &widths, first_block),
            None => self.stacked(index, table, header, first_block),
        }
        self.blank();
    }

    /// Rows side by side in columns `widths` wide.
    fn columns(
        &mut self,
        index: usize,
        table: &TableData,
        header: Option<&Vec<TableCell>>,
        widths: &[usize],
        mut first_block: bool,
    ) {
        if let Some(header) = header {
            self.row_in_columns(index, &Row::new(header), widths, true, first_block);
            first_block = false;
            self.rule(widths, Style::default());
        }
        let rows: Vec<Row> = table.rows.iter().map(|r| Row::new(r)).collect();
        // Where one row ends and the next starts only shows without help
        // when every row is one line.
        let first = self.out.lines.len();
        for row in &rows {
            self.row_in_columns(index, row, widths, false, first_block);
            first_block = false;
        }
        if self.out.lines.len() - first == rows.len() {
            return;
        }
        // Again, with rules between: the blocks are the same, their lines
        // move down by the rules above them.
        let lines = self.out.lines.split_off(first);
        let blocks = self.out.blocks.len() - rows.len();
        let mut lines = lines.into_iter();
        let dim = self.style(Color::DarkGray);
        for i in 0..rows.len() {
            if i > 0 {
                self.rule(widths, dim);
            }
            let start = self.out.lines.len();
            let len = self.out.blocks[blocks + i].lines.len();
            self.out.lines.extend(lines.by_ref().take(len));
            self.out.blocks[blocks + i].lines = start..start + len;
        }
    }

    /// A line across the columns.
    fn rule(&mut self, widths: &[usize], style: Style) {
        let parts: Vec<String> = widths.iter().map(|w| "─".repeat(*w)).collect();
        let mut lb = self.line();
        lb.push(&parts.join("─┼─"), style, None);
        self.push(lb, LineKind::Rule, None);
    }

    fn row_in_columns(
        &mut self,
        index: usize,
        row: &Row,
        widths: &[usize],
        header: bool,
        para_start: bool,
    ) {
        let block = self.begin_block(index, BlockKind::TableRow, row.text.clone(), para_start);
        let cells: Vec<_> = row
            .cells
            .iter()
            .enumerate()
            .map(|(c, (at, runs, alignment))| {
                let mut gs = graphemes(runs, self.color, self.opts.background);
                for g in &mut gs {
                    g.ch += at;
                    if header {
                        g.style = self.header_style(g.style);
                    }
                }
                let lines = wrap(&gs, widths[c].max(1));
                (gs, lines, *alignment)
            })
            .collect();
        let height = cells.iter().map(|c| c.1.len()).max().unwrap_or(1);
        let dim = self.style(Color::DarkGray);
        for r in 0..height {
            let mut lb = self.line();
            let mut x = 0;
            for (c, w) in widths.iter().enumerate() {
                if let Some((gs, lines, alignment)) = cells.get(c) {
                    let line = lines.get(r).map_or(&[][..], Vec::as_slice);
                    // A space at the end of a wrapped line takes no room.
                    let end = line.iter().rposition(|&i| gs[i].s != " ");
                    let line = &line[..end.map_or(0, |e| e + 1)];
                    let used: usize = line.iter().map(|&i| gs[i].width).sum();
                    let pad = w.saturating_sub(used);
                    let left = match alignment {
                        TextAlignment::Right => pad,
                        TextAlignment::Center => pad / 2,
                        TextAlignment::Left | TextAlignment::Justify => 0,
                    };
                    lb.pad_to((x + left) as u16, Style::default());
                    for &i in line {
                        lb.push_grapheme(gs[i].s, gs[i].style, Some(gs[i].ch));
                    }
                }
                x += w;
                lb.pad_to(x as u16, Style::default());
                if c + 1 < widths.len() {
                    lb.push(GAP, dim, None);
                    x += GAP.width();
                }
            }
            self.push(lb, LineKind::Text, Some(block));
        }
        for (at, runs, _) in &row.cells {
            self.anchors_from(block, *at, runs);
        }
        self.end_block(block);
    }

    fn header_style(&self, style: Style) -> Style {
        let style = style.add_modifier(Modifier::BOLD);
        if self.color && style.fg.is_none() {
            style.fg(Color::Yellow)
        } else {
            style
        }
    }

    /// Each row as `Header: value` lines, with a rule between rows.
    fn stacked(
        &mut self,
        index: usize,
        table: &TableData,
        header: Option<&Vec<TableCell>>,
        mut first_block: bool,
    ) {
        let mut names: Vec<String> = Vec::new();
        let mut rows: Vec<&Vec<TableCell>> = table.rows.iter().collect();
        if let Some(header) = header {
            if rows.is_empty() {
                rows.push(header);
            } else {
                names = header
                    .iter()
                    .map(|c| c.content.split_whitespace().collect::<Vec<_>>().join(" "))
                    .collect();
                // The header's own block stays, so that blocks have the same
                // numbers at every width.
                let text = Row::new(header).text;
                let block = self.begin_block(index, BlockKind::TableRow, text, first_block);
                first_block = false;
                self.end_block(block);
            }
        }
        let width = self.width as usize;
        let dim = self.style(Color::DarkGray);
        for (n, cells) in rows.into_iter().enumerate() {
            if n > 0 {
                let mut lb = self.line();
                lb.push(&"─".repeat(width), dim, None);
                self.push(lb, LineKind::Rule, None);
            }
            let row = Row::new(cells);
            let block = self.begin_block(index, BlockKind::TableRow, row.text, first_block);
            first_block = false;
            for (c, (at, runs, _)) in row.cells.iter().enumerate() {
                if runs.iter().all(|r| r.text.trim().is_empty()) {
                    continue;
                }
                let name = match names.get(c).filter(|n| !n.is_empty()) {
                    Some(name) => format!("{name}: "),
                    None => format!("{}: ", c + 1),
                };
                let style = self.header_style(Style::default());
                let mut gs = graphemes(runs, self.color, self.opts.background);
                for g in &mut gs {
                    g.ch += at;
                }
                let indent = if width > 12 { "  " } else { "" };
                if name.width() <= width / 2 {
                    self.wrapped_after(&gs, block, (&name, style), indent);
                } else {
                    // A long name has lines of its own.
                    for line in wrap(&plain_graphemes(name.trim_end(), style), width) {
                        let text: Vec<&str> = name.graphemes(true).collect();
                        let mut lb = self.line();
                        for i in line {
                            lb.push(text[i], style, None);
                        }
                        self.push(lb, LineKind::Text, Some(block));
                    }
                    self.wrapped(&gs, block, (indent, Style::default()), indent);
                }
                self.anchors_from(block, *at, runs);
            }
            self.end_block(block);
        }
    }

    /// As `wrapped`, but the first line starts right after `first`, and the
    /// others at `rest`.
    fn wrapped_after(&mut self, gs: &[Grapheme], block: usize, first: (&str, Style), rest: &str) {
        let width = self.width as usize;
        let lines = wrap(gs, width.saturating_sub(first.0.width()).max(1));
        let Some((head, _)) = lines.split_first() else {
            return;
        };
        let mut lb = self.line();
        lb.push(first.0, first.1, None);
        for &i in head {
            lb.push_grapheme(gs[i].s, gs[i].style, Some(gs[i].ch));
        }
        self.push(lb, LineKind::Text, Some(block));
        // The rest is wrapped again, to the wider lines it has.
        let mut from = head.last().map_or(0, |i| i + 1);
        while gs.get(from).is_some_and(|g| g.s == " " || g.s == "\n") {
            from += 1;
        }
        if from < gs.len() {
            self.wrapped(&gs[from..], block, (rest, Style::default()), rest);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::test_util::*;

    #[test]
    fn short_columns_keep_their_width_and_long_ones_share() {
        assert_eq!(widths(&[3, 4], 80), Some(vec![3, 4]));
        assert_eq!(widths(&[4, 60, 50], 60), Some(vec![4, 28, 28]));
        assert_eq!(widths(&[4, 20, 90], 60), Some(vec![4, 20, 36]));
        assert_eq!(widths(&[20; 9], 60), None);
        // Short text may have a narrow column.
        assert_eq!(widths(&[3, 3, 30], 20), Some(vec![3, 3, 14]));
        assert_eq!(widths(&[30], 5), Some(vec![5]));
    }

    const WORDS: &str = "Coastal dunes store the sand that beaches draw on during storms";

    fn shown(l: &DocLayout) -> Vec<String> {
        l.lines
            .iter()
            .map(|v| line_text(v).trim_end().to_string())
            .collect()
    }

    #[test]
    fn long_cells_wrap_in_their_column() {
        let d = doc(vec![table(&[
            &["Site", "Note"],
            &["A1", WORDS],
            &["B2", "x"],
        ])]);
        let l = DocLayout::build(&d, 30, &opts());
        assert_eq!(
            shown(&l),
            [
                "Site │ Note",
                "─────┼────────────────────────",
                "A1   │ Coastal dunes store the",
                "     │ sand that beaches draw",
                "     │ on during storms",
                "─────┼────────────────────────",
                "B2   │ x",
            ]
        );
        // The row is one block, and its text is the cells' without the wraps.
        assert_eq!(l.blocks[1].lines, 2..5);
        assert_eq!(l.blocks[1].text, format!("A1\t{WORDS}"));
        assert_eq!(l.blocks[2].lines, 6..7);
    }

    #[test]
    fn short_tables_have_no_rules_between_rows() {
        let d = doc(vec![table(&[&["A", "B"], &["1", "2"], &["3", "4"]])]);
        let l = DocLayout::build(&d, 30, &opts());
        assert_eq!(shown(&l).len(), 4);
    }

    #[test]
    fn rows_stack_when_columns_would_be_narrow() {
        let d = doc(vec![table(&[
            &["Name", "Where it was measured", "Note", "Again"],
            &["Alpha site", "Northern transects", "", WORDS],
            &[
                "Beta site",
                "Southern transects",
                "dry ground",
                "none of them",
            ],
        ])]);
        let l = DocLayout::build(&d, 30, &opts());
        let text = shown(&l);
        assert_eq!(text[0], "Name: Alpha site");
        assert_eq!(text[1], "Where it was measured:");
        assert_eq!(text[2], "  Northern transects");
        assert_eq!(text[3], "Again: Coastal dunes store the");
        assert_eq!(text[4], "  sand that beaches draw on");
        assert!(text.contains(&"─".repeat(30)));
        assert!(!text.iter().any(|t| t.starts_with("Note: ") && t.len() < 7));
        // Blocks have the same numbers as in columns.
        let wide = DocLayout::build(&d, 200, &opts());
        let texts = |l: &DocLayout| l.blocks.iter().map(|b| b.text.clone()).collect::<Vec<_>>();
        assert_eq!(texts(&l), texts(&wide));
    }

    #[test]
    fn no_text_is_lost_at_any_width() {
        let d = doc(vec![
            table(&[
                &["Site name", "Description of it", "N"],
                &["A1", WORDS, "12"],
                &["B2", "averyveryverylongwordwithoutanyspaces", "3"],
                &["", "", ""],
            ]),
            table(&[&["only", "a header of two"]]),
        ]);
        for width in 1..120 {
            let l = DocLayout::build(&d, width, &opts());
            for (b, block) in l.blocks.iter().enumerate() {
                let stacked_header = block.lines.is_empty();
                let mut seen = vec![false; block.len];
                for v in &l.lines[block.lines.clone()] {
                    assert!(v.cells.iter().all(|c| c.col < width));
                    for ch in v.cells.iter().filter_map(|c| c.ch) {
                        seen[ch] = true;
                    }
                }
                for (i, c) in block.chars.iter().enumerate() {
                    assert!(
                        seen[i] || c.is_whitespace() || stacked_header,
                        "{c:?} of block {b} at width {width}"
                    );
                }
            }
        }
    }

    #[test]
    fn aligned_cells_keep_the_columns_in_line() {
        let mut t = table(&[&["Site", "Where", "Unit"], &["A1", WORDS, "metres"]]);
        if let DocumentElement::Table { table } = &mut t {
            table.rows[0][1].alignment = TextAlignment::Right;
            table.rows[0][2].alignment = TextAlignment::Center;
        }
        for width in 24..80 {
            let l = DocLayout::build(&doc(vec![t.clone()]), width, &opts());
            let lines = shown(&l);
            assert!(lines.iter().any(|t| t.contains("metres")), "{width}");
            if !lines[1].contains('┼') {
                continue;
            }
            let bars = |s: &str| -> Vec<usize> {
                let at = s.char_indices().filter(|(_, c)| matches!(c, '│' | '┼'));
                at.map(|(i, _)| s[..i].width()).collect()
            };
            for line in &lines[2..] {
                assert!(bars(&lines[1]).starts_with(&bars(line)), "{width}: {line}");
            }
        }
    }

    #[test]
    fn wide_characters_and_ragged_rows() {
        let d = doc(vec![table(&[
            &["地点", "说明", "数"],
            &[
                "沙丘",
                "海岸沙丘在风的作用下向内陆迁移，速度取决于植被覆盖",
                "4",
            ],
            &["一"],
        ])]);
        for width in 2..60 {
            let l = DocLayout::build(&d, width, &opts());
            let last = l.blocks.last().unwrap();
            assert_eq!(last.text, "一");
            assert!(!last.lines.is_empty());
        }
    }

    #[test]
    fn a_selection_goes_by_the_text_of_the_cells() {
        use crate::reader::select;
        use crate::vim::VisualKind;
        let d = doc(vec![table(&[
            &["Site", "Note", "Who"],
            &["A1", WORDS, "someone else entirely and more"],
        ])]);
        let l = DocLayout::build(&d, 50, &opts());
        // From the second cell's first line to its last.
        let a = l.screen_pos(TextPos { block: 1, ch: 3 });
        let b = l.screen_pos(TextPos {
            block: 1,
            ch: 3 + WORDS.len() - 1,
        });
        assert!(b.line > a.line);
        let (s, e) = select::visual_range(&l, a, b, VisualKind::Char).unwrap();
        assert_eq!(select::text(&l, s, e), WORDS);
        // Down and to the left, into the first cell.
        let c = Pos { col: 0, ..b };
        assert!(select::in_one_row(&l, a, c));
    }

    #[test]
    fn links_and_matches_are_found_in_wrapped_cells() {
        let mut t = table(&[&["Site", "Note"], &["A1", WORDS]]);
        if let DocumentElement::Table { table } = &mut t {
            let cell = &mut table.rows[0][1];
            let mut runs = cell.runs();
            let rest = runs[0].text.split_off(WORDS.find("storms").unwrap());
            runs.push(FormattedRun {
                text: rest,
                meta: crate::document::RunMeta {
                    link: Some("https://x.org".into()),
                    ..Default::default()
                },
                ..Default::default()
            });
            cell.mark(&runs);
        }
        let l = DocLayout::build(&doc(vec![t]), 30, &opts());
        let at = l.screen_pos(l.anchors[0].start);
        assert_eq!(at.line, 4);
        let text: String = l.lines[4].cells.iter().map(|c| c.c).collect();
        assert!(text.ends_with("storms"));
        let found = search(&l, &Query::new("beaches draw on"));
        assert_eq!(found.len(), 1, "across a wrap");
    }
}
