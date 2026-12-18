//! Transposition table: a fixed-size hash table caching search results by Zobrist key.

use crate::movegen::Move;

/// What kind of score is stored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// Exact score (a PV node).
    Exact,
    /// Score is a lower bound (a beta cutoff happened).
    Lower,
    /// Score is an upper bound (no move raised alpha).
    Upper,
}

#[derive(Clone, Copy, Debug)]
pub struct TTEntry {
    /// Full key (or its upper bits) to detect index collisions.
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
    /// Allocate a table of roughly `size_mb` megabytes.
    /// Tip: use a power-of-two entry count so indexing is `key & (len - 1)`.
    pub fn new(size_mb: usize) -> TranspositionTable {
        todo!()
    }

    /// Look up `key`. Return Some only if the stored key matches exactly.
    pub fn probe(&self, key: u64) -> Option<TTEntry> {
        todo!()
    }

    /// Store an entry. Pick a replacement policy (always-replace is fine to start;
    /// depth-preferred is better).
    /// Gotcha: mate scores must be adjusted by ply when stored/retrieved.
    pub fn store(&mut self, entry: TTEntry) {
        todo!()
    }

    /// Wipe the table (UCI `ucinewgame`).
    pub fn clear(&mut self) {
        todo!()
    }
}
