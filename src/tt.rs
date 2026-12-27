//! Transposition table: a fixed-size cache of search results, indexed by hash.
//!
//! Different move orders often reach the same position. The table remembers what
//! we found there last time: the score, how deep we looked, and the best move.

use crate::movegen::Move;
use crate::search::MATE_BOUND;

/// What kind of score is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// Exact score.
    Exact,
    /// The real score is at least this (a beta cutoff happened).
    Lower,
    /// The real score is at most this (no move raised alpha).
    Upper,
}

#[derive(Clone, Copy, Debug)]
pub struct TTEntry {
    /// Full key, to tell apart positions that share a slot.
    pub key: u64,
    pub best_move: Option<Move>,
    pub score: i32,
    pub depth: u32,
    pub bound: Bound,
}

pub struct TranspositionTable {
    entries: Vec<Option<TTEntry>>,
}

impl TranspositionTable {
    /// Allocate a table of at most `size_mb` megabytes.
    pub fn new(size_mb: usize) -> TranspositionTable {
        let fits = size_mb.max(1) * 1024 * 1024 / std::mem::size_of::<Option<TTEntry>>();
        // A power of two, so `key & (len - 1)` picks a slot.
        let len = 1 << fits.ilog2();
        TranspositionTable { entries: vec![None; len] }
    }

    fn index(&self, key: u64) -> usize {
        key as usize & (self.entries.len() - 1)
    }

    pub fn probe(&self, key: u64) -> Option<TTEntry> {
        self.entries[self.index(key)].filter(|e| e.key == key)
    }

    /// A deeper result for the same position is worth more than a shallow one,
    /// unless the new one is exact. A different position always takes the slot.
    pub fn store(&mut self, entry: TTEntry) {
        let i = self.index(entry.key);
        let keep = self.entries[i].is_some_and(|old| {
            old.key == entry.key && old.depth > entry.depth && entry.bound != Bound::Exact
        });
        if !keep {
            self.entries[i] = Some(entry);
        }
    }

    pub fn clear(&mut self) {
        self.entries.fill(None);
    }
}

/// Mate scores count plies from the root, but the same position can be found at
/// different plies. So the table stores "mate in N from HERE" instead.
pub fn score_to_tt(score: i32, ply: usize) -> i32 {
    if score > MATE_BOUND {
        score + ply as i32
    } else if score < -MATE_BOUND {
        score - ply as i32
    } else {
        score
    }
}

/// Inverse of `score_to_tt`.
pub fn score_from_tt(score: i32, ply: usize) -> i32 {
    if score > MATE_BOUND {
        score - ply as i32
    } else if score < -MATE_BOUND {
        score + ply as i32
    } else {
        score
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::MATE;

    fn entry(key: u64, depth: u32, bound: Bound) -> TTEntry {
        TTEntry { key, best_move: None, score: 1, depth, bound }
    }

    #[test]
    fn store_probe_and_replace() {
        let mut tt = TranspositionTable::new(1);
        assert!(tt.probe(42).is_none());
        tt.store(entry(42, 5, Bound::Lower));
        tt.store(entry(42, 2, Bound::Upper));
        assert_eq!(tt.probe(42).unwrap().depth, 5);
        // Same slot, different key: replaced, and the old key no longer hits.
        let other = 42 + tt.entries.len() as u64;
        tt.store(entry(other, 1, Bound::Exact));
        assert!(tt.probe(42).is_none());
        assert!(tt.probe(other).is_some());
        tt.clear();
        assert!(tt.probe(other).is_none());
    }

    #[test]
    fn mate_scores_move_with_the_ply() {
        for score in [MATE - 5, -MATE + 6, 37] {
            assert_eq!(score_from_tt(score_to_tt(score, 3), 3), score);
        }
        // Stored at ply 3, read at ply 1: the mate is two plies closer to the root.
        assert_eq!(score_from_tt(score_to_tt(MATE - 5, 3), 1), MATE - 3);
    }
}
