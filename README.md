# mauna

[![License: MIT](https://img.shields.io/badge/License-MIT-%232196F3.svg?style=for-the-badge)](https://opensource.org/licenses/MIT)
[![Rust](https://img.shields.io/badge/rust-1.89%2B-%23D34516.svg?style=for-the-badge&logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![Release](https://img.shields.io/github/v/release/yebo-liu/mauna?style=for-the-badge)](https://github.com/yebo-liu/mauna/releases)

> **For people who want to read Word documents and Markdown notes in the terminal.**

*मौन (mauna): the silence of a sage.* A quiet reader for the terminal: the page scrolls, nothing else moves, and everything a manuscript holds is a key away. Tracked changes, comments and citations that lead to your reference list and your Zotero library, with the keys of Vim and [Zotero Vim Plus](https://github.com/ZorroStardust/zotero-vim-plus).

mauna was built for reading and reviewing scientific manuscripts, but it works for any Word file and for Markdown, Obsidian's notes included. It started as a fork of [bgreenwell/doxx](https://github.com/bgreenwell/doxx), the terminal viewer for Word documents, and has grown into its own reader.

<div align="center">
  <img src="assets/review.png" alt="A manuscript in Markup view: tracked insertions and deletions, a highlighted comment, citations, and the review sidebar listing comments" width="860">
  <br><em>A manuscript in Markup view: tracked changes, citations and a commented citation, with the review sidebar (<code>R</code>) following the cursor</em>
</div>

## What it does

| | |
|---|---|
| **The keys of Zotero Vim Plus** | mauna reads with the keys of [Zotero Vim Plus](https://github.com/ZorroStardust/zotero-vim-plus), so one set of keys works in Zotero's PDF reader and in the terminal: `j` `k` scroll, `h` `l` turn Word's pages, `]s` `]f` `]t` `]a` go to the next heading, figure, table or comment, `f` labels everything on screen, and `Space` opens the same menu (`Space f h` headings, `Space f g` captions, `Space y y` citekey, `Space /` all keys). |
| **A reader, with a cursor when you want one** | No cursor while reading: `]a` and friends *select* a comment, citation or figure, and `Enter`, `y`, `gd`, `gz` act on it. `c` shows a cursor with Vim's motions, `v` selects text to copy, `C` and `V` jump there by label. Search, marks, a jump list (`Ctrl-o`), folds (`zc` `zM` `zR`), a `:` command line and a which-key panel; the place is remembered per document. |
| **Lists you can type into** | Headings, captions, equations, citations, comments, notes, links, marks, jumps and grep results open in a list along the bottom of the screen. Typing filters and the document previews the entry; `Esc` stops typing, and then a letter picks a row; `Enter` goes there. |
| **Figures, tables and equations as places** | `]f` `[f`, `]t` `[t`, `]e` `[e` move between them. In a manuscript whose figures sit in separate files, `]f` stops at the captions instead. |
| **Review** | Tracked changes in Markup, Final or Original (`Space r r`), comments with replies, footnotes and endnotes, and a sidebar that follows the reading (`R`). `]c` `]a` `]n` move between changes, comments and notes; `Enter` shows who changed what and when. |
| **Citations that resolve** | EndNote, Zotero and Mendeley citations are read from the document. `Enter` on a citation lists the full references, `gd` jumps to the entry in the reference list, `gr` lists everywhere the work is cited, `gx` opens the DOI, `gz` shows the work in your Zotero library and `Space y y` copies its Better BibTeX citekey. |
| **Citations typed as text** | In a manuscript whose citation fields were flattened to text, `(Smith et al., 2020)` is still linked to its reference-list entry, and a work missing from the list is flagged (`Space z m` lists them all). |
| **Markdown, as Obsidian shows it** | Callouts, properties, checkboxes, `[[links]]`, footnotes, pictures, coloured code and citations like `[@smith2020]`, with the same keys as Word documents. `Enter` follows a link to the next note, `Ctrl-o` comes back. See [Markdown](#markdown). |
| **Every document at hand** | Files open in tabs, and `Space f f` finds one by parts of its name. A file changed in another program is read again where you are. |
| **Manuscripts as they are** | Headings in custom styles based on Word's Heading styles, figure captions listed at the end, captions with or without a full stop, tables split across pages, and old `.doc` files. Long table cells wrap; in a narrow window each row becomes `Header: value` lines. |

It also keeps everything mauna did: formatting, tables, equations as LaTeX, terminal images, colours, and export to Markdown, text, CSV, JSON and ANSI.

## Screenshots

<div align="center">
  <table>
    <tr>
      <td align="center" width="50%">
        <img src="assets/leader.png" alt="The Space menu listing commands and groups">
        <br><em><code>Space</code>: the leader menu, with groups for lists, Zotero, review and toggles</em>
      </td>
      <td align="center" width="50%">
        <img src="assets/citation.png" alt="The K popup on a citation of two works, listing their full references">
        <br><em><code>K</code> on a citation: the full references; <code>z</code> shows the work in Zotero</em>
      </td>
    </tr>
    <tr>
      <td align="center" width="50%">
        <img src="assets/picker.png" alt="The citation list along the bottom of the screen, filtered by typing">
        <br><em><code>Space f c</code>: every citation, filtered as you type</em>
      </td>
      <td align="center" width="50%">
        <img src="assets/grep.png" alt="Grep across the document with the matches highlighted">
        <br><em><code>Space /</code>: grep the text; the document follows the selection</em>
      </td>
    </tr>
    <tr>
      <td align="center" width="50%">
        <img src="assets/figure.png" alt="A figure drawn in the terminal above its caption">
        <br><em><code>Space f g</code>, <code>]f</code>: figures, drawn in the terminal with <code>--images</code></em>
      </td>
      <td align="center" width="50%">
        <img src="assets/folds.png" alt="Sections folded to their headings, with line counts">
        <br><em><code>zM</code>: fold every section to its heading</em>
      </td>
    </tr>
    <tr>
      <td align="center" colspan="2">
        <img src="assets/help.png" alt="The cheat sheet of every key" width="50%">
        <br><em><code>?</code>: every key on one page</em>
      </td>
    </tr>
  </table>
</div>

The screenshots show [`assets/demo-manuscript.docx`](assets/demo-manuscript.docx), an invented manuscript made by [`scripts/make_demo_docx.py`](scripts/make_demo_docx.py). [`scripts/screenshot.py`](scripts/screenshot.py) drives mauna in a pseudo-terminal and renders the screen.

## Install

**Homebrew** (macOS, Linux):

```bash
brew install yebo-liu/tap/mauna
```

**Installer script** (macOS, Linux), or a ready-made binary from the [releases page](https://github.com/yebo-liu/mauna/releases):

```bash
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/yebo-liu/mauna/releases/latest/download/mauna-installer.sh | sh
```

**From source** with Cargo (Rust 1.89 or later):

```bash
cargo install --git https://github.com/yebo-liu/mauna --locked
```

Coming from doxx? mauna copies your doxx settings and saved reading positions across the first time it runs.

On Linux you also need `libxcb` (clipboard). Optional extras:

- [Zotero](https://www.zotero.org) 7 or later, for `gz` (see [Citations](#citations)).
- [LibreOffice](https://www.libreoffice.org), to read `.doc` files with their tables and pictures (`brew install --cask libreoffice`).

## Quick start

```bash
mauna manuscript.docx            # one document, or a Markdown note
mauna draft.docx reviews.docx    # each in a tab
mauna                            # find one by name
```

| Try | What happens |
|-----|--------------|
| `j` `k`, `h` `l` | Scroll; previous and next page (`p. 8/38` in the status bar) |
| `Space` | The menu. Wait a moment and it lists every key. |
| `Space f h` | Pick a heading by typing part of it. |
| `]r`, then `Enter` | Select the next citation and show its full references. `gd` jumps to the reference list, `Ctrl-o` comes back. |
| `]a`, `]c` | Next comment, next tracked change. `R` opens the sidebar of all of them. |
| `f` | A letter on every link, citation, comment and figure on screen; press one to open it. |
| `]f`, `Space f g` | Next figure; every figure and table caption in a list. |
| `zM`, `zo` | Fold every section to its heading; open the one at the top. |
| `/word`, `n` | Search, next match. `Space f /` lists every match. |
| `Space /` or `?` | Every key on one page. |
| `Space f f`, `J` `K` | Find another file by typing parts of its name; it opens in a tab. Previous and next tab. |
| `q` | Close the document (the last one quits). Next time it opens where you left it. |

## Same keys as Zotero Vim Plus

mauna's `vim` preset (the default) follows [Zotero Vim Plus](https://github.com/ZorroStardust/zotero-vim-plus), the plugin that gives Zotero's PDF reader Vim keys. Where the plugin has a key for a job, mauna uses it; what only mauna does (folds, the Zotero and review groups, toggles) sits on keys the plugin leaves free. Most keys take a count (`5j`, `3l`, `2]a`). `?` shows a cheat sheet.

### Reading (normal mode)

There is no cursor while reading: the page scrolls.

| Keys | Action |
|------|--------|
| `j` `k`, arrows | Scroll a line |
| `h` `l` | Previous / next page: Word's pages when the file records them, else a screen |
| `Ctrl-d` `Ctrl-u`, `Ctrl-f` `Ctrl-b` | Half a screen, a screen |
| `gg` `G` | Start, end |
| `{` `}` | Bring the previous / next paragraph to the top |
| `]s` `[s` (or `]]` `[[`) | Next / previous heading |
| `]f` `[f`, `]t` `[t`, `]e` `[e` | Figure, table, display equation. Without pictures in the file, `]f` stops at figure captions |
| `]a` `[a`, `]r` `[r`, `]n` `[n`, `]c` `[c`, `]u` `[u` | Comment, citation, note, tracked change, link |
| `f` | A letter on every visible link, citation, comment, note, figure and table: press one to select and open it |
| `/` `n` `N`, `*` `#` | Search, next / previous match, search the word at the selection |
| `ma`, `` `a ``, `dma`, `dM` | Set a mark (`a`-`z`, `0`-`9`), go to it, delete it, delete all |
| `Ctrl-o` `Ctrl-i` | Back / forward through jumps, and through the documents that links led to |
| `zt` `zz` `zb` | The selection (or the top line) to the top, middle, bottom |
| `zc` `zo` `za`, `zM` `zR`, `zm` `zr` | Fold the section at the top, all sections, one level more / less |
| `o`, `R` | Outline in a sidebar on the left; review sidebar on the right |
| `:` | Command line |
| `J` `K` | Previous / next tab |
| `q` | Close the tab; on the last one, quit |

### Files and tabs

| Keys | Action |
|------|--------|
| `Space f f`, `Space Space` | Find a file in your library folders |
| `Space f b` | Find a file in this document's folder and below |
| `Space ,` | The open tabs in a list, the last used first: type to filter, `Enter` goes there, `Ctrl-x` closes one, `Esc` `Esc` returns. The document above shows the one selected |
| `Space b b` | Back to the tab used before this one |
| `J` `K`, `Space b j` | Previous / next tab; a letter on every tab to go to one (a click works too) |
| `Space b o` | Close the other tabs |
| `:e paper.docx` | Open a path (`Tab` completes it); a folder opens the finder there |
| `q`, `Space q`, `Space b d`, `:q` | Close the tab; on the last one, quit |
| `:qa` | Quit with every tab |

The finder matches as [fzf](https://github.com/junegunn/fzf) does: type letters of the name in order (`geodyn plu` finds `geodynamics-of-plumes.docx`), words in any order, or a folder's name. `'word` must match exactly, `!word` must not match, `^` and `$` mark the start and end (`.docx$`). Files you read often and lately come first: each opening counts, and counts half as much after a week. `mauna` without a file opens it, and `mauna folder` opens it on that folder.

Tell it where your documents are in the [config file](#configuration):

```toml
[library]
folders = ["~/Papers", "~/Projects"]   # searched with every folder inside
ignore = ["old", "backup"]             # names of folders and files to leave out
```

Without `[library]` it searches the folder you started mauna in. Hidden folders, `node_modules` and `target` are left out, and so is what a `.ignore` file lists; `.gitignore` is not followed.

### The selected item

`]a`, `]r`, `]f`, `]s` and the other brackets, and `f`, select what they reach; it is drawn reversed. Scrolling it off the screen or `Esc` clears it.

| Keys | Action |
|------|--------|
| `Enter` | Open it: a link opens in the browser, or here when it leads to a document; a citation, comment, change or note shows its details (the full references, the comment thread, who changed what and when); a figure or table comes to the top |
| `y`, `yy` | Copy it (a comment with its author, a citation's references, a link's address, a caption); `yy` copies a comment's text alone. Nothing selected: the paragraph at the top |
| `gd`, `gr` | Its entry in the reference list (or a note's text); every place its work is cited |
| `gz`, `gx` | Show the cited work in Zotero; open the link or DOI |

### Cursor and selection

| Keys | Action |
|------|--------|
| `c` | Show a cursor (at the selection, or the top of the screen). Then `h` `j` `k` `l`, `w` `b` `e`, `0` `^` `$`, `f` `t` + char, `(` `)` `{` `}`, `H` `M` `L` move it, `y` + motion or object copies (`yiw`, `yap`), `Esc` hides it |
| `v` | Select text from the selection or the top of the screen; `y` copies it, `yy` copies the whole paragraph |
| `C`, `V` | Type a few characters, then a label: the cursor (`C`) or a selection (`V`) starts there |
| `giw`, `gi(`, `gi[`, `gi{`, `gi"` | In a selection: a word, or the text inside brackets or quotes |
| `#` | In a selection: search for it |

Yanked text goes to the system clipboard, or through the terminal (OSC 52) over SSH. The mouse wheel scrolls, a click places the cursor and a drag selects. A closed section shows its heading and `⋯ N lines`. After a prefix key such as `Space`, `g`, `z`, `[`, `m` or `d`, a short pause lists what can follow.

### The `Space` menu

| Keys | Action |
|------|--------|
| `Space /` | All keys |
| `Space e` | Outline: `j` `k` choose a heading, `Enter` goes there, `Esc` back to the text, `o` or `q` closes it |
| `Space m` | Marks |
| `Space f` + key | Files: `f` in the library, `b` in this folder. Lists: `h` headings, `g` figure and table captions, `c` citations, `a` comments, `n` notes, `l` links, `e` equations, `j` jumps, `/` grep the text, `w` grep the word, `r` the last list again |
| `Space r` + key | Reading view: `r` Markup → Final → Original, `m` `f` `o` choose one, `n` review sidebar, `c` `a` sidebar on changes, comments, `t` light or dark theme |
| `Space y` + key | Copy: `y` the citation's Better BibTeX citekey (several works: `key1,key2`), `r` its full references, `d` the whole document |
| `Space z` + key | Zotero and citations: `z` show in Zotero, `o` open the DOI, `d` reference-list entry, `r` where cited, `k` details, `y` copy references, `m` citations missing from the reference list |
| `Space u` + key | Toggles: `w` text width, `c` colour, `i` pictures, `l` line numbers, `L` relative numbers, `h` search highlights, `S` smooth scrolling, `k` which-key panel |
| `Space w` + key | Windows: `h` left (outline), `l` right (review sidebar), `w` the other |
| `Space ,` | Open tabs |
| `Space b` + key | Tabs: `j` go by letter, `b` the last one, `d` close, `o` close the others |
| `Space o`, `Space p`, `Space q` | Open the document in Word (the system's app for it), settings, close the tab |

`Space y y` asks [Better BibTeX](https://retorque.re/zotero-better-bibtex/) in the running Zotero. Zotero citations name their item; EndNote, Mendeley and typed citations are matched to your library first, as `gz` does.

### Lists

The lists (`Space f …`, `Space m`, `Space z m`, `gr`) open along the bottom of the screen on the entry nearest the reading position.

| Keys | Action |
|------|--------|
| Typing | Filter: every word must match, in any case; matches are highlighted |
| `Backspace`, `Ctrl-w` | Delete a character, a word |
| `Ctrl-j` `Ctrl-k`, `Ctrl-n` `Ctrl-p`, `Up` `Down`, `Tab` | Move; the document above shows the selected entry |
| `Ctrl-d` `Ctrl-u`, `PageDown` `PageUp` | Half a page, a page |
| `Enter` | Go there (`Ctrl-o` comes back) |
| `Esc` | Stop typing: then each row shows a letter that picks it, `j` `k` `gg` `G` move, `/` types again |
| `Esc` again, `q`, `Ctrl-c` | Close and return to where you were |

### Command line

`:` takes vim's commands where they make sense for reading; `Tab` completes and `Up`/`Down` recall earlier commands.

| Command | Effect |
|---------|--------|
| `:42`, `:$` | Go to line 42, to the last line |
| `:noh` | Hide search highlights |
| `:set so=3`, `:set tw=80`, `:set nu`, `:set rnu`, `:set color!`, `:set so?`, `:set` | Change, toggle or show an option for this session: `scrolloff`, `textwidth` (the column cap, 0 = full width), `number`, `relativenumber`, `smoothscroll`, `images`, `color`, `background`, `whichkey`, `foldlevel`, `review` (`:set rv=final`) |
| `:marks`, `:delm a`, `:delm!` | List marks, delete marks |
| `:foldclose`, `:foldopen` (`!` for every level) | Like `zc` / `zo` |
| `:w notes.md` | Export the document (final text): `.md`, `.txt`, `.json`, `.csv` or `.ansi` by extension (`:w!` overwrites) |
| `:%y`, `:y` | Copy the document, copy the cursor line |
| `:e paper.docx` | Open a file in a tab |
| `:toc`, `:help`, `:q`, `:qa` | Outline, help, close the tab, quit |

## Review

Documents with tracked changes open in Markup: insertions green and underlined, deletions red and struck through, commented text on a yellow background, citations cyan and links blue. The status bar shows the mode. Colour is on unless `NO_COLOR` is set or the config says `color = false`; `Space u c` or `:set color!` switches it.

mauna asks the terminal whether its background is light or dark and picks the fills behind text (status bar, selected entries, search matches, comments) to suit. Set `background = "light"` or `"dark"` in the config, or `:set background=light` / `Space r t` in a session, if it guesses wrong.

| Keys | Action |
|------|--------|
| `Space r r` | Markup (both sides) → Final → Original (`Space r m`, `f`, `o` choose one) |
| `]c` `[c` (or `]h` `[h`), `]a` `[a`, `]n` `[n` | Select the next / previous tracked change, comment, note reference |
| `Enter` | Details of the selected item: the comment thread, the change's author and date, the note |
| `R`, `Space r n` | Review sidebar: comments, changes, citations and notes, following the reading. `Ctrl-w w` (or `Ctrl-l`) focuses it; then `j`/`k`, `Enter`, `h`/`l` for tabs, `K`, `Esc`; `Ctrl-w c` closes it |

Footnotes and endnotes appear as superscript numbers and are listed at the end of the document; `gd` on a note number jumps to the note.

## Citations

EndNote, Zotero and Mendeley (CSL) citations are read from the document's fields.

| Keys | Action |
|------|--------|
| `]r` `[r` | Select the next / previous citation |
| `Enter` | The full references. With several works, `j`/`k` choose one, `Enter` opens its DOI, `z` shows it in Zotero, `d` jumps to its reference-list entry, `y` copies the reference |
| `gd` | The citation's entry in the reference list (`Ctrl-o` back) |
| `gr` | Every place the work is cited, from a citation or from its reference-list entry (with several works, any of them) |
| `gx` | Open the cited work's DOI or link in the browser |
| `gz` | Show the cited work in Zotero |
| `Space y y` | Copy the Better BibTeX citekey |
| `Space z m` | Citations whose work is missing from the reference list |

`gz` uses the Zotero running on your computer: Zotero 7 or later, with *Settings → Advanced → Allow other applications on this computer to communicate with Zotero* switched on. Zotero citations open their own item; EndNote citations are looked up in your library by DOI, title, or first author and year. Nothing leaves your computer.

Citations typed as text work too. When the document has a reference list under a heading such as "References", `(Smith et al., 2020; Jones and Lee, 2019a)` and `Smith et al. (2020)` are linked to its entries. A work the list lacks is shown as "not found in the reference list", which makes missing and mistyped references easy to find.

## Markdown

`.md` and `.markdown` files open like Word documents: the same outline, folds, search, marks, lists and exports. mauna reads standard Markdown with tables, footnotes and task lists, and what Obsidian adds to it:

| In the file | In mauna |
|-------------|----------|
| Properties (front matter) | One closed line at the top; `Enter` or `zo` opens it |
| `> [!note] Title`, `> [!tip]-` | A callout in its colour; with `-` it starts closed. `<details>` too |
| `[[note]]`, `[[note#heading]]`, `[[note#^block]]`, `[words](other.md)` | A link: `]u` or `f`, then `Enter`. It opens in the same tab and `Ctrl-o` comes back. A link to a note that does not exist is grey |
| `![[picture.png]]`, `![words](picture.png)`, `\|300` | The picture, no larger than it is. Pictures on the web are links: mauna fetches nothing |
| `[@smith2020, p. 4]`, `@smith2020` | A citation: `]r`, `Enter` and `gz` ask Better BibTeX in the running Zotero for the work, `Space y y` copies the key |
| ```` ```python ```` | Code in colour, long lines wrapped with `↪` |
| `$x^2$`, `$$…$$` | LaTeX, as Word's equations |

Notes are looked up as Obsidian does: from the vault's root (the nearest folder above with a `.obsidian`, else the git repository), then by name, the nearest first. In a vault a single line break stays a break, unless its settings ask for strict line breaks; elsewhere it joins the lines. Dataview queries and Mermaid diagrams are shown as code. mauna does not edit.

A file that another program changes, Markdown or Word, is read again within about two seconds, and you stay where you were.

## Older `.doc` files

Word 97-2003 `.doc` files are converted to `.docx` in a temporary folder, which is removed afterwards. mauna uses [LibreOffice](https://www.libreoffice.org) when it is installed, which keeps tables, pictures, comments, tracked changes and notes; set `MAUNA_SOFFICE` if `soffice` is somewhere unusual. Without it, macOS's built-in `textutil` is used, which keeps only the text, headings, lists and formatting, and mauna says so. A `.docx` renamed `.doc` is read directly.

## Configuration

Nothing is required: mauna works out of the box with the `vim` preset. A config file switches presets, remaps keys and tunes the reader.

| Platform | Path |
|----------|------|
| macOS | `~/Library/Application Support/mauna/config.toml` |
| Linux | `~/.config/mauna/config.toml` (or `$XDG_CONFIG_HOME/mauna/config.toml`) |
| Windows | `%APPDATA%\mauna\config.toml` |

`mauna config init` writes a default file and prints its path.

```toml
[keymap]
preset = "vim"          # "vim", "default" or "less"

[display]
max_width = 100         # cap the text column and centre it (0 = full width)
images = true           # show figures without passing --images
scrolloff = 5           # lines kept visible above and below the cursor
smooth_scroll = true    # animate page moves (about 100 ms; any key finishes it)
restore_position = true # reopen each document where you left it
which_key = true        # after a prefix key (Space, g, z, [, ', y...), list what can follow
which_key_delay = 400   # milliseconds before that list opens
review = "markup"       # tracked changes at start: "markup", "final" or "original"
color = true            # colour markup, citations, links and headings (default true)
background = "auto"     # "auto" asks the terminal; "light" or "dark" to choose
number = false          # line numbers beside the text (:set number, Space u l)
relative_number = false # numbers counted from the cursor (:set relativenumber, Space u L)

[library]
folders = []            # where Space f f looks, e.g. ["~/Papers"]; empty: the folder mauna started in
ignore = []             # names of folders and files it leaves out
```

mauna remembers, per document, the cursor position, the marks `a`-`z`, closed folds, and recent searches and commands. It finds them again by their text, so they stay in place when you edit the document elsewhere.

<details>
<summary><b>Custom key bindings</b></summary>

Add a `[keymap.custom]` table to override or add bindings on top of the active preset:

```toml
[keymap.custom]
n = "scroll_up"
m = "scroll_down"
```

Each entry maps a **key string** to an **action name**. A custom binding always wins over the preset. With the `vim` preset it applies when no key sequence is pending, so `x = "quit"` makes `x` quit while `gx` still waits for its second key.

- Key strings: a character (`"n"`, `"/"`), a modifier combo (`"ctrl-d"`, `"shift-h"`), or a named key (`"enter"`, `"esc"`, `"backspace"`, `"tab"`, `"up"`, `"down"`, `"left"`, `"right"`, `"pageup"`, `"pagedown"`, `"home"`, `"end"`, `"f1"`, `"f2"`, `"space"`).
- Actions: `scroll_up`, `scroll_down`, `page_up`, `page_down`, `half_page_up`, `half_page_down`, `goto_start`, `goto_end`, `toggle_outline`, `find_file`, `find_in_folder`, `next_tab`, `previous_tab`, `search`, `search_next`, `search_previous`, `toggle_search_state`, `toggle_help`, `copy`, `outline_select`, `escape`, `search_delete_char`, `search_submit`.

A key or action that can't be parsed is skipped with a warning on stderr (`mauna file.docx 2>/tmp/mauna-config-errors.log` to see it). `mauna config set keymap.preset vim` and `mauna config get keymap.preset` manage the preset from the shell.

</details>

<details>
<summary><b>The <code>default</code> and <code>less</code> presets</b></summary>

For single-key reading without a cursor, run `mauna config set keymap.preset default` (or `less`).

| Key | `default` | `less` changes |
|-----|-----------|----------------|
| `↑`/`k`, `↓`/`j` | Scroll up / down | |
| `PageUp` / `PageDown` | Page up / down | also `b` / `Space` |
| `Home` / `End` | Start / end | also `g` / `G` |
| `u`, `d` | | Half page up / down (also `Ctrl-u` / `Ctrl-d`) |
| `o` | Outline | |
| `s` | Search | `/` |
| `S` | Toggle search highlighting | |
| `n` / `p` | Next / previous match | `n` / `N` |
| `c`, `F2` | Copy the view, copy search results with context | |
| `h` / `F1` | Help | |
| `q` | Quit | |

</details>

## Command-line options

```bash
mauna [OPTIONS] [FILE]...
```

| Option | Description |
|--------|-------------|
| `-o, --outline` | Start with the outline open |
| `-p, --page <PAGE>` | Start at a page |
| `-s, --search <TERM>` | Search and highlight a term at start |
| `-r, --restore-position` | Reopen at the last position even if `restore_position = false` |
| `--color` | Colour on, whatever the config or `NO_COLOR` says |
| `--images`, `--no-images` | Show figures inline (Kitty, iTerm2, WezTerm, Sixel, half-blocks elsewhere), or never |
| `--image-width <COLS>`, `--image-height <ROWS>`, `--image-scale <S>` | Limit or scale figures |
| `--extract-images <DIR>` | Save the document's pictures to a folder |
| `--export <FORMAT>` | Print `markdown` (a Markdown file as it is), `text`, `csv` (tables only), `json` or `ansi` instead of opening the viewer |
| `-w, --terminal-width <COLS>`, `--color-depth <auto\|1\|4\|8\|24>` | Width and colours for `--export ansi` |
| `--force-ui` | Open the viewer even when output is not a terminal |
| `--debug-terminal` | Print the terminal's image support and exit |

```bash
mauna report.docx --export markdown > report.md      # Markdown
mauna data.docx --export csv > tables.csv            # every table, as CSV
mauna paper.docx --export json | jq '.citations'     # citations, comments, changes and notes, as data
mauna paper.docx --export ansi | less -R             # coloured text in a pager
```

## Known limitations

- An equation on its own line inside a table cell is shown in the cell's text, as `$...$`.
- Pictures inside table cells are not shown.
- Captions numbered by Word list numbering, and captions not in English, are not found by `]f` and `]t`.
- The AGU template's caption style carries an outline level, so its captions appear as headings.

## Development

```bash
cargo build --release
cargo test
./scripts/check.sh            # fmt, clippy, tests, release build
cargo run -- tests/fixtures/comprehensive.docx
```

[`FORK.md`](FORK.md) lists what mauna changed from mauna.

## Credits

mauna grew out of [doxx](https://github.com/bgreenwell/doxx), created by [@bgreenwell](https://github.com/bgreenwell) and inspired by Charm's [Glow](https://github.com/charmbracelet/glow); thank you. mauna builds on it with [ratatui](https://ratatui.rs), [docx-rs](https://crates.io/crates/docx-rs) and [ratatui-image](https://crates.io/crates/ratatui-image), and takes its keys from [Zotero Vim Plus](https://github.com/ZorroStardust/zotero-vim-plus) and [Vim](https://www.vim.org).

MIT License; see [LICENSE](LICENSE).
