//! Search: negamax with alpha-beta, iterative deepening, quiescence.
//!
//! Scores are centipawns from the side to move's view. Use a MATE constant
//! well inside i32 range and adjust mate scores by ply so shorter mates win.

use crate::movegen::Move;
use crate::position::Position;

pub const INFINITY: i32 = 32000;
pub const MATE: i32 = 31000;

/// Result of a search.
#[derive(Clone, Copy, Debug)]
pub struct SearchResult {
    pub best_move: Option<Move>,
    pub score: i32,
    pub nodes: u64,
}

/// Find the best move for `pos` searching to `depth` plies.
/// Day 1: fixed-depth negamax. Later: iterative deepening (depth 1..=N, keep the
/// last completed result) with time control.
pub fn search(pos: &Position, depth: u32) -> SearchResult {
    todo!()
}

/// Negamax with alpha-beta pruning. `ply` is the distance from the root.
/// Gotchas: no legal moves => checkmate (-MATE + ply) if in check, else stalemate (0).
/// Fifty-move rule and repetition detection are optional extras.
pub fn negamax(pos: &Position, depth: u32, ply: u32, alpha: i32, beta: i32) -> i32 {
    todo!()
}

/// Quiescence search: at depth 0, keep searching captures only until the position
/// is quiet, to avoid the horizon effect. Use the static eval as a "stand pat" bound.
/// Gotcha: do not stand pat when in check.
pub fn quiescence(pos: &Position, alpha: i32, beta: i32) -> i32 {
    todo!()
}

/// Order moves so the best are tried first (TT move, captures by MVV-LVA, killers, ...).
/// Good ordering is what makes alpha-beta fast.
pub fn order_moves(pos: &Position, moves: &mut Vec<Move>) {
    todo!()
}
