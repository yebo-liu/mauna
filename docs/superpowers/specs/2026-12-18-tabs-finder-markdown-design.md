# Tabs, a file finder, and Markdown

Date: 2026-12-18. Tasks 2 (Markdown) and 3 (tables) of the three agreed on
2026-12-17, plus tabs and a finder. Status: waiting for Yebo's approval.

## Intent

mauna should become a comprehensive reader for documents in the terminal.
Today it opens one Word file and has to be quit to read another. Yebo's
words: "basically doxx+glow, but much better", "learn from other good
terminal markdown reader to get their strength", and, on moving between
files: "we should add switch files capabilities, with tabs. with quick
search functions, perhaps called tools like fzf (but with a filter of .md
and docx and other supported formats)".

What it should open with ease: a thousand or more Obsidian notes, in vaults
that may lie inside one another, with front matter, wikilinks, code and
Dataview, beside Word manuscripts; some 15,000 files in all.

## Goals

- Open several documents in tabs, Word and Markdown side by side.
- Find any readable file by typing parts of its name.
- Read Markdown, Obsidian's kind above all, as comfortably as Word files,
  with the same keys.
- Follow links between notes, and come back.
- Never cut off a table cell, in Markdown or in Word.

## Non-goals

Editing. Backlinks and graphs. Running Dataview queries. Drawing Mermaid
or maths. Searching the text inside all files. A preview in the finder.
Splits. PDF. Reading from standard input. CriticMarkup.

## Anti-goals

- A finder that blocks typing while it looks through folders.
- Keys that differ between Word and Markdown.
- Losing the reading position when changing tab, following a link, or when
  the file changes on disk.
- Anything that needs a special font, or another program installed.

## Constraints

- Keys follow Zotero Vim Plus first (`J`/`K` tabs, `Space b j` pick a tab,
  `Space f f` all items, `Space f b` the current collection).
- CI: Linux, macOS, Windows; no warnings; no new C dependency.
- Startup under 100 ms. The binary is 9 MB today; stay under 15 MB.
- Nothing is fetched from the network. Pictures on the web show as a link.

## Approaches

**Finder.** (1) Built into mauna with `nucleo-matcher`, the Helix editor's
matcher, which scores as fzf does: looks like the other lists, nothing to
install, works on Windows, can put recent files first; more code to keep.
(2) Run fzf: less code and the user's own fzf settings, but it takes over
the screen and does nothing where fzf is missing. **Yebo chose (1)**
("build file finder into mauna").

**Markdown.** (1) Parse with comrak into the same `Document` the Word
loader makes, so layout, search, folds, marks, labels and exports work
unchanged. (2) A separate Markdown view: freer, but every reading feature
would be written twice. (1), my call, stated to Yebo on 2026-12-18.
comrak over pulldown-cmark because it reads Obsidian's callouts (all
types, and `[!note]-` folds), comments, block ids, wikilinks and
highlights itself, and bold beside Chinese text (checked in the source of
1.4.0: `ofm_callouts`, `ofm_comments`, `ofm_block_ids`,
`cjk_friendly_emphasis`); syntect (pure-Rust regex build) over tree-sitter, whose
grammars are C.

## Order

Two steps, each merged and usable alone:

1. Tabs and finder (Word files benefit at once).
2. Markdown, with table wrapping for both formats.

## Step 1: tabs and finder

### Tabs

```
 paper.docx │ ▸ reading-notes.md │ methods.docx
──────────────────────────────────────────────
```

- The tab bar is one row at the top, shown only with two or more tabs.
  Names that do not fit are shortened, and the bar scrolls to keep the
  current tab visible. Two tabs with the same file name show the folder
  too. Clicking a name goes to it.
- Each tab keeps its own document, position, folds, marks, jumps, search,
  review mode and sidebar. Colour, pictures, width, line numbers and the
  `:` history are shared by all tabs.
- `mauna a.docx b.docx` opens a tab for each; the first is in front. One
  that cannot be opened is reported in the status line, and the others
  still open. `--page`, `--search` and `--outline` apply to the first.
  `--export` and `--extract-images` take one file, as now.
- Opening a file that is already in a tab goes to that tab.
- The reading position is saved when a tab closes and when mauna quits,
  for every tab, under the file's absolute path. (A path given as relative
  is saved as relative today, so the same file can have two entries.)
- Saved places, marks and folds are block numbers today, so a paragraph
  added in Obsidian or Word while mauna is closed shifts them all. Each is
  saved with a little of its text as well, and found again by that text,
  nearest the old number; a mark or fold whose text is gone is dropped,
  and a place whose text is gone falls back to the number. Old saved files
  still load.
- Each document's extracted pictures get a folder of their own (two Word
  files both name a picture `rId5.png`).

### Keys (`vim` preset)

| Key | Does |
|---|---|
| `J` `K` | Previous, next tab, wrapping round |
| `Space b j` | A letter on each tab name; press one to go there |
| `Space f f` | Find in all library folders |
| `Space f b` | Find in this document's folder and below |
| `Space q`, `q`, `ZZ`, `:q` | Close the tab; on the last one, quit |
| `:qa` | Quit, whatever is open |
| `:e path` | Open a path in a new tab, with Tab completion |

`J` and `K` switch tabs in normal mode, where both are free today and
where the plugin has them. In cursor and visual mode and in the focused
sidebar, `K` still shows the details. The other keys work in every mode
that has the `Space` menu. Actions `next_tab`,
`previous_tab`, `find_file` and `find_in_folder` can be bound under
`[keymap.custom]`, for the `default` and `less` presets too.

### Finder

```
 Find: geodyn plu                        12 of 1,268
 ▸ geodynamics-of-plumes.md     Notes/Research   recent
   plume-geodynamics.docx       Project/review
```

- The list at the bottom, like the other pickers: same keys, `Enter` opens
  in a new tab, `Esc` `Esc` closes.
- **What it lists:** files mauna can open, by extension: `.docx`, `.doc`, `.docm`,
  `.dotx` and `.dotm` in step 1; `.md` and `.markdown` join in step 2. One table of formats in
  the code decides, so a new format appears in the finder by itself.
- **Matching:** fzf's: letters in order, words in any order, case ignored
  unless the query has a capital. `'word` matches exactly, `!word`
  excludes, `.docx$` keeps one type. The folder is matched too, but a
  match in the file name ranks higher.
- **Order:** by score, with recently read files raised. With nothing typed,
  recently read files come first, then the rest, newest change first.
- **Where it looks:** `[library] folders = ["~/Notes", …]` in the
  settings file, read into all subfolders. With none set, `Space f f` looks
  in the folder mauna was started in, and a line at the bottom says how to
  set library folders. Recently read files are always listed while they
  still exist.
- **What it skips:** hidden folders, `node_modules`, `target`, Word's
  `~$` lock files, names in `[library] ignore`, and what a `.ignore` file
  lists. `.gitignore` is not followed: repositories often ignore `*.docx`.
  Symbolic links to folders are not followed.
- **Speed:** looking runs in the background; files appear as they are
  found and the count grows. The list found is kept while mauna runs and
  looked up again, in the background, each time the finder opens. With
  50,000 files a key shows its result within 50 ms.
- Opening runs in the background too, with "Opening name…" in the status
  line. If it fails the reason shows there and nothing else changes.
- `mauna` alone, which is an error today, opens the finder on the library;
  `mauna folder` opens it on that folder. `Esc` `Esc` then quits.

## Step 2: Markdown

### Opening

`.md` and `.markdown` files open like Word files, everywhere a path is
accepted, `--export` included. A file that is not UTF-8 opens with the bad
bytes replaced and a note in the status line. Title: front matter `title`,
else the file name.

### What shows how

| In the file | On screen |
|---|---|
| Headings, lists, bold, italic, strikethrough, rules | As in Word files; they feed the outline and folds |
| Front matter | One folded line, `▸ Properties: title, tags, date`; opens with `Enter` or `zo` into `name: value` lines |
| `- [ ]`, `- [x]` | `☐`, `☑` |
| `` `code` `` | Its own colour, no back-quotes |
| `==text==` | Highlighted background |
| Quotes | A bar at the left for each level |
| `> [!note] Title` | A bar and title in the callout's colour; all of Obsidian's types; `[!note]-` starts folded |
| Code blocks | Coloured by language, name of the language above; long lines wrap with a `↪` |
| `dataview`, `mermaid` blocks | Shown as code |
| Footnotes | Like Word's notes: number in the text, `]n`, notes at the end |
| Pictures, `![[figure.png]]`, `\|300` widths | Like Word's figures, with `]f` and captions; a web address shows as a link |
| `![[other note]]` | A link to that note |
| `$…$`, `$$…$$` | LaTeX, as Word's equations show; `]e` stops at display ones |
| `%%comment%%`, HTML comments | Hidden |
| HTML | `<br>`, `<sub>`, `<sup>`, `<img>`, `<details>` understood; other tags dropped, their text kept |
| `#tags` | Coloured |

Colours suit the light or dark background and go away with colour off.

A single line break joins the lines, as the standard says, except in an
Obsidian vault (a `.obsidian` folder at or above the file), where it stays
a break, as Obsidian shows it, unless the vault's settings say
`strictLineBreaks`.

### Links

- Links of all kinds are stops for `]u`, letters for `f`, and open with
  `Enter`, as in Word files.
- `[[note]]`, `[[note|words]]`, `[[note#heading]]`, `[[note#^block]]`,
  `[[#heading]]`, `[words](other.md#heading)`.
- A link to a file mauna can open replaces the document in the same tab,
  at the heading if one is named. `Ctrl-o` returns to the note before, at
  the same place; `Ctrl-i` goes forward. The jump list therefore belongs
  to the tab and crosses documents.
- This holds even when the file is also open in another tab, so that
  `Ctrl-o` always leads back: two tabs may then show one file, and the
  place saved is that of the one closed last. (Only the finder, `:e` and
  the command line go to the tab that has the file.)
- Links in Word files to a file mauna can open work the same way. Word's
  links to its own bookmarks stay as they are today.
- `[[note]]` is looked up as a path from the vault's root, then from the
  note's folder, then by name anywhere in the vault; of several, the one
  in the nearest folder. The vault is the nearest folder above with a
  `.obsidian`, else the git repository, else the note's own folder. Names
  match whatever their case.
- A link to a note that does not exist is dim, and `Enter` says so.
- Other files open in the system's app, web addresses in the browser.

### Citations

Pandoc's `[@smith2020; @lee2019, p. 4]` and `@smith2020` are always
citations, by their form alone: they show as written and are stops for
`]r`, letters for `f`, and entries in the citation list. `Space y y`
copies the citekey without Zotero. `gz`, and the details on `Enter`, ask
Better BibTeX for the item with that citekey; this is new (mauna asks it
today only for the citekey of a known item). With Zotero closed, or an
unknown key, they say so. Code, e-mail addresses and links are never
citations. Reading `.bib` files is left for later.

### Tables, in Word files too

- A cell that is too long wraps inside its column; nothing is cut. A row
  is as tall as its tallest cell.
- Columns get the width they need when all fit. Otherwise narrow columns
  keep theirs and wide ones share the rest.
- When a column would be narrower than 8 characters (or its whole text, if
  shorter), the table is stacked: each row becomes `Header: value` lines
  with a rule between rows. Without a header row, `1:`, `2:`.
- Bold, italic, code and links show inside Markdown cells, and `:--:`
  alignment is kept. The table model holds one format for a whole cell
  today, so it changes to runs of text, as paragraphs have; Word cells
  then keep bold or italic on part of a cell too.
- Search, labels and selection work on wrapped and stacked cells, and the
  text copied is the cell's, without the wrapping.

### Files that change

An open file, Markdown or Word, that changes on disk is read again within
about two seconds, keeping the place by the text at the top of the window,
and folds and marks where their text still exists. The status line says
"Reloaded". If it cannot be read, the old text stays. Background tabs are
checked when they come to the front.

## Words for people

The README, `--help`, `Space /` and the which-key lists describe the new
keys. The README no longer says mauna is for Word files only. Changelog:
user-facing changes only.

## Done when

- A folder of real notes opens, is searched and is followed from link to
  link without quitting mauna.
- Tests cover: tab switching and saved places; the finder's filter, order,
  skips and growing list; every row of the table above, from fixtures; the
  link lookup rules, with nested vaults; wrapped and stacked tables for
  both formats; reload.
- A 1 MB Markdown file opens in under 300 ms.
- The existing Word fixtures look the same, tables apart.
- CommonMark and Obsidian edge cases come from comrak, not from code of
  ours, wherever comrak covers them.

## Left to the builder

How quotes, callouts and front matter are held in the document model, so
long as the outline, search, folds and saved places count them like other
blocks. (Only headings
fold today; front matter and callouts extend that.) How `App` is split into shared and per-tab state. Colours. How
changes on disk are noticed (asking for the file's time is enough). The
bonus for recent files.
