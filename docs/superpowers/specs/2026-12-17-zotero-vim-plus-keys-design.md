# doxx keys as in Zotero Vim Plus — design

Date: 2026-12-17. Task 1 of 3 (then Markdown, then tables).

## Why

The user reads papers in Zotero with the **Zotero Vim Plus** plugin
(github.com/ZorroStardust/zotero-vim-plus, v2.1.0, installed in their Zotero
profile) and asked from the start that doxx work "as close to that as
possible". On 2026-12-16 doxx's keys were aligned to their LazyVim config by
mistake. They want one set of keys for Zotero and the terminal, and they want
doxx to be a reader first: "why would we need a cursor at all?"

Source of truth for the plugin's keys: `content/zoteroVim.js`
`DEFAULT_BINDINGS` inside the plugin's `.xpi` in the Zotero profile's
`extensions/` folder.

## Goals

- Every job doxx shares with the plugin uses the plugin's key.
- Normal mode reads like the plugin's: the page scrolls, no cursor shows.
  A cursor appears only in cursor mode (`c`) and visual mode (`v`).
- Jobs only doxx has (Zotero lookups, review, toggles, folds) sit on keys the
  plugin leaves unbound, so they never fight the plugin's meaning.

## Non-goals

- Annotating (the plugin's `z` + colour highlights, sticky notes, `dd`,
  `i` insert, `.` repeat): doxx does not write to documents.
- Splits, two-page spreads, Zotero library keys (`Space ff` items, `Space n`).
- Several open documents (`J`/`K` tabs): reserved for task 2, unbound now.
- Changing the `default` and `less` presets.

## Anti-goals

- A key that does something unrelated to what it does in the plugin.
- Losing what works today: search, marks, jump list, folds, yank, review,
  citations, pickers, line numbers, mouse.

## Approaches

- **A. Hidden cursor (chosen by the user).** Keep the reader's cursor
  internally as the reading position; normal mode hides it and moves the
  view, `c` and `v` show it. All existing machinery (search, marks,
  jumps, folds, yank, labels; ~900 tests) keeps working.
- B. Remove the cursor and rebuild around the scroll position. Same look, a
  rewrite of the reader core, and its features and tests rebuilt. Rejected:
  slower and riskier for no visible difference.

## Modes

```
normal (scroll) --c--> cursor --v--> visual --y--> copied, back to normal
       ^                 |              |
       +------ Esc ------+----- Esc ----+
normal --v--> visual (from the selected item, or the top of the screen)
normal --C / V--> labels, then cursor / visual at the chosen spot
```

**Normal.** No cursor drawn. The hidden cursor stays on the screen: on the
selected item when there is one, else on the first text line below the top
scroll margin. Scrolling moves it with the view; it never drags the view.

**Selected item.** `]a` `]r` `]f` `]t` `]e` `]n` `]c` `]u` `]s` and `f`
select one thing (a comment, citation, figure, table, equation, note,
change, link or heading), scroll it into view and highlight it (reverse
video over its anchor or caption). Actions without a cursor act on it.
Scrolling it off the screen, or `Esc`, clears the selection.

**Cursor.** The cursor shows at the selected item, else at the first text
on screen. Vim motions move it (list below). `Esc` hides it and returns to
normal with the view where it is.

**Visual.** As today (`v` characters, `V` is flash, see below); `y`
copies and returns to normal.

## Normal mode keys

| Key | Action | From |
|---|---|---|
| `j` `k` | Scroll one line (counts work) | plugin |
| `h` `l` | Previous / next page | plugin |
| `gg` `G` | First / last page (start / end) | plugin |
| `Ctrl-d` `Ctrl-u` | Half page | plugin |
| `Ctrl-f` `Ctrl-b`, `PgDn` `PgUp` | Full screen | plugin |
| `Ctrl-o` `Ctrl-i`/`Tab` | Back / forward in the jump list | plugin |
| `zt` `zz` `zb` | Selected item (else top line) to top / middle / bottom | plugin |
| `/` `n` `N` | Search, next, previous | plugin |
| `*` `#` | Search the word at the selected item (else top line) | plugin |
| `:` | Command line | plugin (command palette) |
| `f` | Labels on every visible link, citation, comment, note, figure, table; a label selects it and runs its default (below) | plugin |
| `Enter` | Default action on the selected item | plugin (`Enter` edits the selected annotation) |
| `y` | Copy the selected item (below) | plugin |
| `yy` | Copy the selected comment's text, or the top paragraph when nothing is selected | plugin |
| `[a` `]a` | Comment | plugin |
| `[f` `]f` | Figure (caption when the picture is not in the file) | plugin |
| `[t` `]t` | Table | plugin |
| `[s` `]s` | Heading | plugin |
| `m{a-z0-9}`, `` `{a-z0-9} ``, `dm{x}`, `dM` | Set, jump to, delete one, delete all marks | plugin |
| `v` | Visual from the selected item, else the top of the screen | plugin |
| `c` | Cursor mode | plugin |
| `C` / `V` | Labels on visible words; the chosen spot starts cursor / visual mode | plugin (flash) |
| `Ctrl-h` `Ctrl-l` (`Ctrl-j` `Ctrl-k` unbound) | Focus the text / the sidebar | plugin |
| `Esc` | Clear search highlights and the selection | plugin |

Default action (`Enter`, and after `f`): link → open it (as `gx`);
citation, comment, change, note → the details popup (today's `K`); figure →
the figure preview at full height; table, heading, equation → scroll it to
the top.

`y` on the selected item copies: comment → its text with author; citation →
its full references; link → the URL; note → its text; figure/table → the
caption; heading → its title.

doxx-only keys on keys the plugin leaves unbound (kept):

| Key | Action |
|---|---|
| `[r` `]r`, `[n` `]n`, `[c` `]c`, `[h` `]h`, `[e` `]e`, `[u` `]u` | Citation, note, tracked change (`h` hunk too), equation, link |
| `[[` `]]` | Heading (Vim's own; same as `[s` `]s`) |
| `{` `}` | Scroll to the previous / next paragraph start |
| `Ctrl-e` `Ctrl-y` | Scroll one line (Vim's own) |
| `gd` `gz` `gx` `gr` | On the selected item: reference-list entry or note, show in Zotero, open link or DOI, where the work is cited |
| `R` | Review sidebar |
| `zc` `zo` `za` `zC` `zO` `zA` `zM` `zR` `zm` `zr` `zj` `zk` | Folds (the plugin's `z` colours do not apply: doxx cannot annotate) |
| `o` | Outline |
| `?`, `F1` | All keys |
| `q`, `ZZ`, `ZQ` | Quit |

Removed from normal mode: `d` `u` (half page; `Ctrl-d` `Ctrl-u` stay, and
`d` now starts `dm`/`dM` as in the plugin), `K` (popup moves to `Enter`; `J`/`K` reserved for
documents), `s`/`S` (replaced by `C`/`V` and `f`), `H` `M` `L`, `w` `b` `e`
`0` `^` `$` `f`/`t` finds and `( )` (they move a cursor: cursor mode), the
`y` operator (`yap`, `yw`: cursor and visual mode).

## Cursor mode keys

`h` `j` `k` `l`, `w` `W` `b` `B` `e` `E` `ge` `gE`, `0` `^` `$`,
`f` `F` `t` `T` + char and `;` `,`, `(` `)` `{` `}`, `H` `M` `L`, `*` `#`,
`C` (flash), `v` (visual from here), `y` + motion / text object (`yiw`,
`yap`), `yy` (line), `Esc` (back to normal). Scrolling keys (`Ctrl-d` etc.)
work and the cursor follows, as today.

## Visual mode keys

As today (`h j k l w b e`, `( ) { }`, `0 $`, `o`, `iw aw ip ap is as`,
`y`), plus the plugin's: `giw`, `gi"`, `gi(`, `gi[`, `gi{` (inside
quotes and brackets), `yy` (copy the whole paragraph), `#` (search the
selection), `V` (flash to extend), `v`/`Esc` (back to normal).

## Space menu

| Keys | Action | From |
|---|---|---|
| `Space /` | All keys | plugin |
| `Space e` | Outline | plugin |
| `Space f h` | Pick a heading | plugin |
| `Space f g` | Pick a figure or table caption | plugin |
| `Space f c` `f a` `f n` `f l` `f j` | Pick a citation, comment, note, link, jump | doxx, in the plugin's picker group |
| `Space f /`, `Space f w` | Grep the text, grep the word at the selected item | doxx |
| `Space f r` | Reopen the last list with its query | doxx |
| `Space m` | Marks list | plugin |
| `Space r r` | Cycle Markup / Final / Original | plugin's reading mode |
| `Space r m` `r f` `r o` | Choose one | doxx |
| `Space r n` | Review sidebar | plugin's notes sidebar |
| `Space r t` | Theme: light / dark background | plugin's theme picker |
| `Space y y` | Copy the citekey of the selected (else first visible) citation's work; several works → choose | plugin |
| `Space y r`, `Space y d` | Copy the citation's references, the whole document | doxx |
| `Space o` | Open the document in its app (Word) | plugin (open attachment) |
| `Space q` | Quit | plugin (close the PDF tab) |
| `Space p` | Settings: every `:set` option and its value, in the existing options list (`:set all`) | plugin |
| `Space w h` `w l` `w w` | Focus text / sidebar / other | plugin |
| `Space z z` `z o` `z d` `z r` `z y` `z m` | Show in Zotero, open DOI, reference-list entry, where cited, copy references, missing from the list | doxx |
| `Space u w` `u c` `u i` `u l` `u L` `u h` `u S` `u k` | Width, colour, pictures, line numbers, relative numbers, highlights, smooth scroll, which-key | doxx |

Removed: `Space Space`, `Space :`, `Space ?` (now `Space /`), `Space s …`,
`Space x x`, `Space c s`, `Space f o`/`f s` (save-as stays as `:w`),
`Space w d`/`w p`, `Space u z`/`u r`/`u b` (`r t` instead), `Space q q`.
Unbound plugin keys with no doxx meaning: `Space -` `|` `s` `S` `n` `ff`
`fb` `bj` `rn`… (`Space f f` is kept free for task 2's document picker).

## Keys that are also the start of longer ones

As in the plugin (`_processBuffer`, about 800 ms): normal `y` vs `yy`, and
visual `y` vs `yy`, are told apart by a timeout. `y` alone acts when no
second key comes within 800 ms; `yy` acts at once. The parser gets a
"finish the pending key" path driven by the event loop's timer (the
which-key delay already has one). No other key needs it: `d` is no longer
a command on its own, and `m`, `` ` ``, `g`, `z`, `[`, `]` are always
prefixes. *(Builder-check call: the plugin's behaviour, with `d`/`u` half
page dropped instead of making `d` wait.)*

With nothing selected, normal `y` copies the paragraph at the top of the
screen, and `yy` the same; with a non-comment selected, `yy` copies the
same as `y`.

## Citekeys (`Space y y`)

*(Builder-check call.)* From Better BibTeX through the running Zotero (the
user has it installed), as the plugin does: Zotero field citations use
their item URI; EndNote, Mendeley and typed citations are first matched to
a library item the way `gz` matches them (DOI, title, first author and
year), then asked for their citekey. Zotero not running, Better BibTeX
missing, or no match: a message saying which, nothing copied. A citation of
several works opens the work chooser (as `K` does today); `Enter` copies
that work's key.

## Lists (pickers)

As the plugin's: typing filters; `Ctrl-j`/`Ctrl-k`/`Ctrl-n`/`Ctrl-p`/arrows
move; `Ctrl-d`/`Ctrl-u` half a page; `Enter` goes. `Esc` leaves typing for
list mode: `j`/`k`, `gg`/`G`, `/` types again, and each visible row shows a
letter label that picks it; `Esc` again closes and returns to where the
reader was.

## Pages

`h`/`l` and the status bar use the document's real pages when known: for a
Word file, the page breaks Word recorded at its last save
(`w:lastRenderedPageBreak`) and explicit page breaks, read in the package
pass as markers. The status bar shows `p. 8/38`. With no page information a
page is one screenful less two lines, and the status bar shows the
percentage.

## Status bar and screen

Mode badge `NORMAL` / `CURSOR` / `VISUAL` (plus `PICK`, `SEARCH`, `JUMP`).
Position: page when known, else percent; the line count is not shown in
normal mode. Line numbers (`Space u l`) count from the top line; relative
numbers count from the top line in normal mode and the cursor in cursor
mode. The which-key panel and the cheat sheet (`?`, `Space /`) list the
new keys.

## Constraints

- Rust, ratatui 0.29, crossterm 0.28; `vim` preset only.
- Read-only documents.
- CI: fmt, clippy `-D warnings`, tests, release build.

## Left to the builder

- How the selection is stored (an anchor index or block, cleared on scroll
  off screen) and drawn.
- Picker row labels: which letters, skipping those the list mode uses
  (`j k g G`).
- Where the hidden cursor sits exactly after `h`/`l` and `gg`/`G`.
- Reading `lastRenderedPageBreak` in the package pass, and the page of each
  layout line.
- Updating README, CHANGELOG, FORK.md, the cheat sheet, which-key tables and
  the leader/help screenshots; the README's "If you use LazyVim" section is
  replaced by "Same keys as Zotero Vim Plus".
