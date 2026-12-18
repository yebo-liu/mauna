# Scripts

| Script | Purpose |
|--------|---------|
| `quick-check.sh` | Auto-format, clippy, tests — use during development |
| `check.sh` | Full CI mirror (fmt check, clippy, tests, release build) — use before pushing |
| `pre-push.hook` | Git hook wrapper around `check.sh` |
| `release.sh` | Bump version, validate, commit, tag, and push |
| `regenerate-fixtures.sh` | Rebuild test fixtures via pandoc and `generate_test_docs` |
| `make_demo_docx.py` | Write `assets/demo-manuscript.docx`, the invented manuscript in the README screenshots (standard library only) |
| `screenshot.py` | Drive wodu in a pseudo-terminal and render the screen as a PNG (`uv run --with pyte --with pillow python3 scripts/screenshot.py --help`) |
| `demo_gif.py` | Play a tour of wodu and save it as `assets/demo.gif`; edit `TOUR` in it to change what it shows (needs ffmpeg) |
| `readme_shots.sh` | Take every README picture and the tour again |

## Setup

```bash
# Optional: auto-run full checks before every push
cp scripts/pre-push.hook .git/hooks/pre-push
chmod +x .git/hooks/pre-push
```

## Release workflow

1. Update `CHANGELOG.md` (move `[Unreleased]` entries to the new version section)
2. Run `./scripts/release.sh [major|minor|patch]`

The script bumps `Cargo.toml`, runs fmt/clippy/tests, commits, tags, and pushes.
GitHub Actions handles binaries, crates.io, Homebrew, Scoop, AUR, and WinGet from there.
