# yebo-liu/doxx: personal fork of bgreenwell/doxx

This fork carries changes that upstream doesn't have yet. The installed
`doxx` (`~/.cargo/bin/doxx`, ahead of Homebrew's on PATH) is built from the
`yebo` branch.

## Branches

- `yebo`: upstream's `devel` plus our commits, kept as a short stack on top.
  This is the fork's default branch.
- `devel`, `main`: untouched mirrors of upstream.

Remotes: `origin` = github.com/yebo-liu/doxx, `upstream` = github.com/bgreenwell/doxx.

## Our changes

| Commit | Change | Config |
|---|---|---|
| Fix uppercase key bindings | `G`, `N`, `H`, `L` never matched (Shift mismatch) | none |
| `[display] max_width` | Caps and centres the text column | `max_width = 100` |
| `[display] images` | Figures on without `--images`; `--no-images` works | `images = true` |
| Figure sizing | Figures fill the column at their real aspect ratio, not 15x80 | none |
| Figures by relationship | Each drawing shows its own figure (via `r:embed`), PDF figures are rasterised (pdftoppm, else sips), per-run temp folder removed on exit | none |
| Word content | Tracked insertions show (deletions hidden), hyperlink and table-cell text complete, footnotes/endnotes as superscripts with note sections at the end; comments, revisions, links and EndNote/Zotero/CSL citations kept in the model (JSON export). Parsing commits are upstreamable | none |
| Review view | Markup / Final / Original (`Space r r`), review sidebar (`R`, `Space r n`), `]c` `]a` `]r` `]n` select, `Enter` details, `gx` opens links and DOIs | `review = "markup"` |
| Citations | `gd` to the reference list or note, `gz` to Zotero (local API), choose a work in the details (`Enter`), `Space y y` Better BibTeX citekey; citations typed as text linked to the reference list | Zotero's local API on |
| Heading styles | Styles based on a Heading style, with an outline level, or named "heading N" are headings | none |
| `.doc` files | Converted to `.docx` with LibreOffice (else macOS `textutil`), in a temp folder | `DOXX_SOFFICE` |
| `?` help | `?` opens the cheat sheet (scrolls on short screens); `/` + `N` searches backward | none |
| Keys | The keys of Zotero Vim Plus: no cursor while reading (`j`/`k`, `h`/`l` Word pages), `]x` and `f` select, `Enter`/`y` act, `c` cursor, `v` select, `C`/`V` flash; `Space` menu as the plugin's (`/` keys, `e` outline, `f h` `f g` lists, `m` marks, `r r` view, `y y` citekey), doxx groups on `Space z`, `Space u` | none |
| Pickers | Lists along the bottom (Telescope ivy): type to filter, the document previews the entry, `Enter` goes, `Esc` returns | none |
| More jumps | `]f` `[f` figures (or their captions), `]t` `[t` tables, `]e` `[e` equations, `]u` `[u` links | none |
| Vim plus | Folds (`zc` `zo` `za` `zM` `zR`...), jump labels (`s`, `S`), which-key panel, `:` command line (`:set`, `:w`, `:marks`...) | `which_key = true`, `which_key_delay = 400` |
| Reading core | Vim reader: screen-line layout with a cursor, motions, counts, search, marks, jumps, visual yank, smooth paging, cropped figures, saved position. `vim` is the default preset | `scrolloff = 5`, `smooth_scroll = true`, `restore_position = true` |
| Outline navigation | `j`/`k`, `d`/`u`, `gg`/`G` move the outline selection (upstream scrolled the hidden page, so only the mouse worked); opens at the current section; `o` again closes it | none |

Config file: `~/Library/Application Support/doxx/config.toml`.

## Sync with upstream

```sh
git fetch upstream
git rebase upstream/devel        # on branch yebo; fix conflicts, then
cargo test && cargo install --path . --locked --force
git push --force-with-lease origin yebo
```

Drop a commit from the stack once upstream ships the same fix.

## Build and install

```sh
cargo build --release
cargo test
cargo install --path . --locked --force   # puts it in ~/.cargo/bin/doxx
```

`target/` is marked Dropbox-ignored (`xattr -w com.dropbox.ignored 1 target`);
re-run that if the folder is deleted and rebuilt.

## Testing the TUI without opening a window

Drive it in a pseudo-terminal with pyte (`uv run --with pyte`). Set `HOME` to a
scratch folder so the saved reading position doesn't leak between runs, and wait
for the first frame before sending keys: keys typed while the document loads or
while the image query runs are lost. For kitty image
detection the harness must answer the queries doxx sends: `_Gi=31...a=q` with
`\e_Gi=31;OK\e\\`, `\e[16t` with a cell size such as `\e[6;20;10t`, `\e[c`,
`\e[6n` and `\e[5n` (with `\e[0n`). Without the `5n` reply, detection falls back
to half-block images.
