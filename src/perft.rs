//! Perft (performance test): counts leaf nodes of the legal move tree.
//! The main correctness tool for move generation.
//!
//! CLI output format (matches Stockfish's `go perft N`, so python/perft_check.py
//! can diff the two):
//!   e2e4: 20
//!   ...
//!
//!   Nodes searched: 8902

use crate::position::Position;

/// Count leaf nodes at exactly `depth` plies.
/// depth 0 -> 1. Gotcha: at depth 1 you may return `generate_legal(pos).len()`
/// (bulk counting) for a big speedup.
pub fn perft(pos: &Position, depth: u32) -> u64 {
    todo!()
}

/// Perft divide: for each legal root move print "<uci move>: <perft(depth-1) of child>"
/// to stdout, then a blank line and "Nodes searched: <total>". Return the total.
/// Gotcha: depth 0 has no root moves; treat depth < 1 as depth 1 or print just the total.
pub fn perft_divide(pos: &Position, depth: u32) -> u64 {
    todo!()
}
