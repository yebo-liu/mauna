//! Marks (`m`, `'`, `` ` ``) and the jumplist (`Ctrl-o`, `Ctrl-i`).

use std::collections::HashMap;

use crate::layout::TextPos;

/// Named marks plus the "previous position" mark (`''` and ``` `` ```).
#[derive(Debug, Clone, Default)]
pub struct Marks {
    pub map: HashMap<char, TextPos>,
    pub last_jump: Option<TextPos>,
}

impl Marks {
    pub fn set(&mut self, mark: char, at: TextPos) {
        if mark.is_ascii_lowercase() || mark.is_ascii_digit() {
            self.map.insert(mark, at);
        }
    }

    /// `dm{x}`: forget a mark.
    pub fn remove(&mut self, mark: char) {
        self.map.remove(&mark);
    }

    /// `dM`: forget every mark.
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// `'` and `` ` `` name the position before the last jump.
    pub fn get(&self, mark: char) -> Option<TextPos> {
        match mark {
            '`' | '\'' => self.last_jump,
            _ => self.map.get(&mark).copied(),
        }
    }
}

const MAX_JUMPS: usize = 100;

/// Positions jumped away from. A new jump drops anything newer than the
/// current place in the list (as with vim's `jumpoptions=stack`).
#[derive(Debug, Clone, Default)]
pub struct JumpList {
    list: Vec<TextPos>,
    idx: usize,
}

impl JumpList {
    /// Record `at` as the place a jump leaves from.
    pub fn push(&mut self, at: TextPos) {
        self.list.truncate(self.idx);
        self.list.retain(|p| *p != at);
        self.list.push(at);
        if self.list.len() > MAX_JUMPS {
            self.list.remove(0);
        }
        self.idx = self.list.len();
    }

    /// Change every place; those `to` has nothing for are dropped.
    pub fn retain_map(&mut self, to: impl Fn(TextPos) -> Option<TextPos>) {
        let older = self.list[..self.idx.min(self.list.len())].iter();
        let idx = older.filter(|t| to(**t).is_some()).count();
        self.list = self.list.iter().filter_map(|t| to(*t)).collect();
        self.idx = idx;
    }

    /// The places in the list, oldest first.
    pub fn entries(&self) -> &[TextPos] {
        &self.list
    }

    /// Go `n` entries back from `current`.
    pub fn older(&mut self, current: TextPos, n: usize) -> Option<TextPos> {
        if self.idx == self.list.len() {
            if self.list.last() != Some(&current) {
                self.list.push(current);
            }
            self.idx = self.list.len() - 1;
        }
        if self.idx == 0 {
            return None;
        }
        self.idx = self.idx.saturating_sub(n.max(1));
        self.list.get(self.idx).copied()
    }

    /// Go `n` entries forward.
    pub fn newer(&mut self, n: usize) -> Option<TextPos> {
        let next = self.idx + n.max(1);
        if next < self.list.len() {
            self.idx = next;
            self.list.get(next).copied()
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(block: usize) -> TextPos {
        TextPos { block, ch: 0 }
    }

    #[test]
    fn older_then_newer() {
        let mut j = JumpList::default();
        j.push(t(0));
        j.push(t(9));
        assert_eq!(j.older(t(5), 1), Some(t(9)));
        assert_eq!(j.older(t(9), 1), Some(t(0)));
        assert_eq!(j.older(t(0), 1), None);
        assert_eq!(j.newer(1), Some(t(9)));
        assert_eq!(j.newer(1), Some(t(5)));
        assert_eq!(j.newer(1), None);
    }

    #[test]
    fn a_jump_drops_newer_entries() {
        let mut j = JumpList::default();
        j.push(t(0));
        assert_eq!(j.older(t(9), 1), Some(t(0)));
        j.push(t(0));
        assert_eq!(j.newer(1), None);
    }

    #[test]
    fn previous_position_mark() {
        let mut m = Marks {
            last_jump: Some(t(3)),
            ..Marks::default()
        };
        m.set('a', t(1));
        m.set('A', t(2)); // upper-case marks are not supported
        assert_eq!(m.get('a'), Some(t(1)));
        assert_eq!(m.get('A'), None);
        assert_eq!(m.get('`'), Some(t(3)));
        assert_eq!(m.get('\''), Some(t(3)));
    }
}
