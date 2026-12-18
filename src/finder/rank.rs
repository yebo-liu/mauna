//! Choosing files by what is typed, as fzf does: the letters of each word in
//! order, words in any order; `'word` exact, `!word` without, `^` start and
//! `$` end.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use nucleo_matcher::pattern::{Atom, AtomKind, CaseMatching, Normalization};
use nucleo_matcher::{Config, Matcher, Utf32Str};

/// What a match in the file name is worth over one in the folder.
const IN_NAME: u32 = 40;
/// What a file read just now is worth, fading over [`FADES`].
const READ_NOW: u32 = 30;
const FADES: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// A file to choose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    /// The folder as shown, without a slash at the end.
    pub folder: String,
    /// When it was last read in mauna.
    pub recent: Option<SystemTime>,
    /// When it was last changed.
    pub modified: Option<SystemTime>,
}

impl Entry {
    fn whole(&self) -> String {
        format!("{}/{}", self.folder, self.name)
    }
}

pub struct Ranker {
    /// For file names, and for whole paths.
    name: Matcher,
    path: Matcher,
    chars: Vec<char>,
}

impl Default for Ranker {
    fn default() -> Self {
        Ranker {
            name: Matcher::new(Config::DEFAULT),
            path: Matcher::new(Config::DEFAULT.match_paths()),
            chars: Vec::new(),
        }
    }
}

/// The words of a query. Case counts only in words with a capital.
fn atoms(query: &str) -> Vec<Atom> {
    query
        .split_whitespace()
        .map(|w| Atom::parse(w, CaseMatching::Smart, Normalization::Smart))
        .filter(|a| !a.needle_text().is_empty())
        .collect()
}

impl Ranker {
    /// The entries that match, best first, as indices. With nothing typed:
    /// those read lately, then those changed lately.
    pub fn rank(&mut self, entries: &[Entry], query: &str) -> Vec<usize> {
        let atoms = atoms(query);
        let now = SystemTime::now();
        let mut scored: Vec<(u32, usize)> = entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let mut score = 0;
                if !atoms.is_empty() {
                    let whole = e.whole();
                    for atom in &atoms {
                        score += self.score(atom, e, &whole)?;
                    }
                    score += freshness(e.recent, now);
                }
                Some((score, i))
            })
            .collect();
        scored.sort_by(|&(s, i), &(t, j)| {
            let (a, b) = (&entries[i], &entries[j]);
            t.cmp(&s)
                .then_with(|| b.recent.cmp(&a.recent))
                .then_with(|| b.modified.cmp(&a.modified))
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.path.cmp(&b.path))
        });
        scored.into_iter().map(|(_, i)| i).collect()
    }

    fn score(&mut self, atom: &Atom, e: &Entry, whole: &str) -> Option<u32> {
        let in_path = atom.score(Utf32Str::new(whole, &mut self.chars), &mut self.path);
        if atom.negative {
            // Without the word anywhere, folder included.
            return in_path.map(u32::from);
        }
        let in_name = atom
            .score(Utf32Str::new(&e.name, &mut self.chars), &mut self.name)
            .map(|s| u32::from(s) + IN_NAME);
        in_name.max(in_path.map(u32::from))
    }

    /// The characters the query matches in an entry's name and folder.
    pub fn hits(&mut self, e: &Entry, query: &str) -> (Vec<usize>, Vec<usize>) {
        let (mut name, mut folder) = (Vec::new(), Vec::new());
        let folder_len = e.folder.chars().count();
        for atom in atoms(query).iter().filter(|a| !a.negative) {
            let mut at = Vec::new();
            let text = Utf32Str::new(&e.name, &mut self.chars);
            if atom.indices(text, &mut self.name, &mut at).is_some() {
                name.extend(at.iter().map(|&i| i as usize));
                continue;
            }
            at.clear();
            let whole = e.whole();
            let text = Utf32Str::new(&whole, &mut self.chars);
            if atom.indices(text, &mut self.path, &mut at).is_some() {
                for i in at.iter().map(|&i| i as usize) {
                    if i < folder_len {
                        folder.push(i);
                    } else if i > folder_len {
                        name.push(i - folder_len - 1);
                    }
                }
            }
        }
        for v in [&mut name, &mut folder] {
            v.sort_unstable();
            v.dedup();
        }
        (name, folder)
    }
}

/// The bonus for a file read at `recent`.
fn freshness(recent: Option<SystemTime>, now: SystemTime) -> u32 {
    let Some(read) = recent else { return 0 };
    let age = now.duration_since(read).unwrap_or_default();
    let left = 1.0 - age.as_secs_f32() / FADES.as_secs_f32();
    (READ_NOW as f32 * left.max(0.0)).round() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str) -> Entry {
        let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
        Entry {
            path: path.into(),
            name: name.into(),
            folder: folder.into(),
            recent: None,
            modified: None,
        }
    }

    fn days_ago(n: u64) -> Option<SystemTime> {
        Some(SystemTime::now() - Duration::from_secs(n * 24 * 60 * 60))
    }

    fn ranked(entries: &[Entry], query: &str) -> Vec<String> {
        let order = Ranker::default().rank(entries, query);
        let paths = order.into_iter().map(|i| &entries[i].path);
        paths.map(|p| p.to_string_lossy().to_string()).collect()
    }

    fn of(paths: &[&str], query: &str) -> Vec<String> {
        ranked(&paths.iter().map(|p| entry(p)).collect::<Vec<_>>(), query)
    }

    #[test]
    fn letters_in_order_and_words_in_any() {
        let all = ["n/geodynamics-of-plumes.docx", "n/subduction.docx"];
        assert_eq!(of(&all, "geodyn plu"), all[..1]);
        assert_eq!(of(&all, "plume gdn"), all[..1]);
        assert_eq!(of(&all, "xyz"), [""; 0]);
        assert_eq!(
            of(&["n/板块重建.docx", "n/a.docx"], "板重"),
            ["n/板块重建.docx"]
        );
    }

    #[test]
    fn a_capital_makes_case_count() {
        let all = ["n/Plume.docx", "n/plume.docx"];
        assert_eq!(of(&all, "plume").len(), 2);
        assert_eq!(of(&all, "Plume"), all[..1]);
    }

    #[test]
    fn fzf_marks() {
        let all = ["old/plume.docx", "new/p-l-u-m-e.docx", "new/plume.doc"];
        assert_eq!(of(&all, "'plume").len(), 2);
        assert_eq!(of(&all, "!old").len(), 2);
        assert_eq!(of(&all, ".docx$").len(), 2);
        assert_eq!(of(&all, "'plume .doc$"), ["new/plume.doc"]);
        assert_eq!(of(&all, "^p .doc$"), ["new/plume.doc"]);
        // A mark alone, still being typed, hides nothing.
        assert_eq!(of(&all, "!").len(), 3);
    }

    #[test]
    fn the_name_counts_more_than_the_folder() {
        assert_eq!(
            of(&["plume/notes.docx", "notes/a-plume-b.docx"], "plume"),
            ["notes/a-plume-b.docx", "plume/notes.docx"]
        );
        // Words may match the two parts.
        assert_eq!(of(&["mantle/plume.docx"], "plume mantle").len(), 1);
    }

    #[test]
    fn recent_files_come_first() {
        let mut all = vec![entry("a/r.docx"), entry("b/r.docx"), entry("c/r.docx")];
        all[1].recent = days_ago(1);
        all[2].modified = days_ago(2);
        all[0].modified = days_ago(9);
        for query in ["", "r.docx"] {
            assert_eq!(ranked(&all, query), ["b/r.docx", "c/r.docx", "a/r.docx"]);
        }
        assert_eq!(freshness(days_ago(60), SystemTime::now()), 0);
    }

    #[test]
    fn hits_light_up_the_name_first() {
        let e = entry("mantle/plume.docx");
        let mut r = Ranker::default();
        assert_eq!(r.hits(&e, "plu"), (vec![0, 1, 2], vec![]));
        assert_eq!(r.hits(&e, "man !x"), (vec![], vec![0, 1, 2]));
    }

    #[test]
    fn plain_kinds_are_fuzzy() {
        assert_eq!(atoms("abc")[0].kind, AtomKind::Fuzzy);
    }

    /// `cargo test --release -- --ignored ranks_fifty --nocapture`
    #[test]
    #[ignore]
    fn ranks_fifty_thousand_files_quickly() {
        let all: Vec<Entry> = (0..50_000)
            .map(|i| {
                entry(&format!(
                    "~/Projects/plates {}/drafts/mantle-flow-and-plume-{i}.docx",
                    i % 700
                ))
            })
            .collect();
        let mut r = Ranker::default();
        for query in ["p", "mantle plu", "plates 12 flow 99"] {
            let start = std::time::Instant::now();
            let n = r.rank(&all, query).len();
            let took = start.elapsed();
            println!("{query:?}: {n} in {took:?}");
            assert!(took < Duration::from_millis(50), "{query:?} took {took:?}");
        }
    }
}
