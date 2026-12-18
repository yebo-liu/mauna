//! Saved places that survive edits. Blocks are numbered, and a paragraph
//! added while mauna is closed shifts the numbers; so each saved place keeps
//! a little of its block's text, and is found again by it.

use crate::layout::{Block, DocLayout};

/// Characters of text kept with a place.
const KEPT: usize = 80;

/// The start of `text`, with white space as single spaces.
pub fn snippet(text: &str) -> String {
    let mut out = String::new();
    let mut n = 0;
    for word in text.split_whitespace() {
        for c in (n > 0).then_some(' ').into_iter().chain(word.chars()) {
            if n == KEPT {
                return out;
            }
            out.push(c);
            n += 1;
        }
    }
    out
}

/// The snippet of block `block`, empty when there is none.
pub fn snippet_of(l: &DocLayout, block: usize) -> String {
    l.blocks
        .get(block)
        .map(|b| snippet(&b.text))
        .unwrap_or_default()
}

/// The block that `kept` came from: of those with that text, the one nearest
/// `near`. Without text (a picture, or a place saved by an older version),
/// `near` itself.
pub fn find(l: &DocLayout, near: usize, kept: &str) -> Option<usize> {
    find_among(l, near, kept, |_| true)
}

/// As [`find`], among the blocks `takes` accepts.
pub fn find_among(
    l: &DocLayout,
    near: usize,
    kept: &str,
    takes: impl Fn(&Block) -> bool,
) -> Option<usize> {
    let is = |i: usize| takes(&l.blocks[i]) && (kept.is_empty() || snippet_of(l, i) == kept);
    if near < l.blocks.len() && is(near) {
        return Some(near);
    }
    if kept.is_empty() {
        return None;
    }
    (0..l.blocks.len())
        .filter(|&i| is(i))
        .min_by_key(|&i| i.abs_diff(near))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::test_util::*;

    #[test]
    fn the_nearest_block_with_the_text() {
        let d = doc(vec![para("a"), para("b"), para("c"), para("b")]);
        let l = DocLayout::build(&d, 40, &opts());
        assert_eq!(find(&l, 3, "b"), Some(3));
        assert_eq!(find(&l, 0, "b"), Some(1));
        assert_eq!(find(&l, 90, "b"), Some(3));
        assert_eq!(find(&l, 2, "x"), None);
        assert_eq!(find(&l, 1, ""), Some(1));
        assert_eq!(find(&l, 9, ""), None);
    }

    #[test]
    fn snippets_are_short_and_on_one_line() {
        assert_eq!(snippet("  one\n two\t three "), "one two three");
        assert_eq!(snippet(&"板块 ".repeat(60)).chars().count(), 80);
        assert_eq!(snippet(" \n"), "");
    }
}
