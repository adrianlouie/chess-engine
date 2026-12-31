//! Transposition table: a fixed-size cache of search results, indexed by hash.
//!
//! Different move orders often reach the same position. The table remembers what
//! we found there last time: the score, how deep we looked, and the best move.

use std::ops::Range;

use crate::movegen::Move;
use crate::search::MATE_BOUND;

/// How many positions with the same index can be stored side by side.
const GROUP: usize = 4;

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
    /// Which search stored it. Filled in by `store`.
    pub age: u8,
}

pub struct TranspositionTable {
    entries: Vec<Option<TTEntry>>,
    /// Goes up by one with every search, and starts over after 255.
    age: u8,
}

impl TranspositionTable {
    /// Allocate a table of at most `size_mb` megabytes.
    pub fn new(size_mb: usize) -> TranspositionTable {
        let fits = size_mb.max(1) * 1024 * 1024 / std::mem::size_of::<Option<TTEntry>>();
        // A power of two, so `key & (len - 1)` picks a slot.
        let len = 1 << fits.ilog2();
        TranspositionTable { entries: vec![None; len], age: 0 }
    }

    /// Call before each search, so results of earlier moves can make room.
    pub fn new_search(&mut self) {
        self.age = self.age.wrapping_add(1);
    }

    /// The slots where `key` may be stored.
    fn group(&self, key: u64) -> Range<usize> {
        let start = key as usize & (self.entries.len() - 1) & !(GROUP - 1);
        start..start + GROUP
    }

    pub fn probe(&self, key: u64) -> Option<TTEntry> {
        self.entries[self.group(key)].iter().flatten().find(|e| e.key == key).copied()
    }

    /// A deeper result for the same position is worth more than a shallow one,
    /// unless the new one is exact. A new position takes an empty slot, or else
    /// the place of the least useful result in its group.
    pub fn store(&mut self, mut entry: TTEntry) {
        entry.age = self.age;
        let age = self.age;
        let slots = self.group(entry.key);
        let group = &mut self.entries[slots];
        if let Some(old) = group.iter_mut().flatten().find(|e| e.key == entry.key) {
            if old.depth <= entry.depth || entry.bound == Bound::Exact {
                *old = entry;
            }
            return;
        }
        // Shallow results are cheap to find again, and old ones may never be needed
        // again: every search that has passed counts like 4 plies less depth.
        let usefulness = |slot: &Option<TTEntry>| {
            slot.map_or(i32::MIN, |e| e.depth as i32 - 4 * age.wrapping_sub(e.age) as i32)
        };
        if let Some(slot) = group.iter_mut().min_by_key(|slot| usefulness(slot)) {
            *slot = Some(entry);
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
        TTEntry { key, best_move: None, score: 1, depth, bound, age: 0 }
    }

    #[test]
    fn store_probe_and_replace() {
        let mut tt = TranspositionTable::new(1);
        assert!(tt.probe(42).is_none());
        tt.store(entry(42, 5, Bound::Lower));
        tt.store(entry(42, 2, Bound::Upper));
        assert_eq!(tt.probe(42).unwrap().depth, 5);
        tt.store(entry(42, 2, Bound::Exact));
        assert_eq!(tt.probe(42).unwrap().depth, 2);
        tt.clear();
        assert!(tt.probe(42).is_none());
    }

    #[test]
    fn a_full_group_loses_its_least_useful_result() {
        let mut tt = TranspositionTable::new(1);
        let key = |n: u64| 42 + n * tt.entries.len() as u64; // all in the same group
        let keys: Vec<u64> = (0..7).map(key).collect();
        for (&k, depth) in keys.iter().zip([9, 3, 7, 5]) {
            tt.store(entry(k, depth, Bound::Lower));
        }
        assert!(keys[..4].iter().all(|&k| tt.probe(k).is_some()));
        // Even a shallower result gets in. The shallowest one makes room.
        tt.store(entry(keys[4], 1, Bound::Lower));
        assert!(tt.probe(keys[1]).is_none() && tt.probe(keys[4]).is_some());
        // Two searches later, depth 9 counts like 1 and depth 1 like -7.
        tt.new_search();
        tt.new_search();
        tt.store(entry(keys[5], 2, Bound::Lower));
        assert!(tt.probe(keys[4]).is_none());
        // Now the old depth 5 counts like -3, less than the new depth 2.
        tt.store(entry(keys[6], 2, Bound::Lower));
        assert!(tt.probe(keys[3]).is_none() && tt.probe(keys[5]).is_some());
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
