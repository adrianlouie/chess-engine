//! Search: fixed-depth negamax.
//!
//! Scores are centipawns from the side to move's view.

use crate::eval::evaluate;
use crate::movegen::{generate_legal, Move};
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
pub fn search(pos: &Position, depth: u32) -> SearchResult {
    let mut nodes = 0;
    let mut best_move = None;
    let mut score = -INFINITY;
    for mv in generate_legal(pos) {
        // The child's score is from the opponent's view, so negate it.
        let s = -negamax(&pos.make_move(&mv), depth.saturating_sub(1), 1, &mut nodes);
        if s > score {
            score = s;
            best_move = Some(mv);
        }
    }
    if best_move.is_none() {
        score = if pos.in_check() { -MATE } else { 0 };
    }
    SearchResult { best_move, score, nodes }
}

/// Best score the side to move can force. `ply` is the distance from the root.
fn negamax(pos: &Position, depth: u32, ply: i32, nodes: &mut u64) -> i32 {
    *nodes += 1;
    let moves = generate_legal(pos);
    if moves.is_empty() {
        // Checkmate or stalemate. Adding `ply` makes a quicker mate score higher.
        return if pos.in_check() { -MATE + ply } else { 0 };
    }
    if depth == 0 {
        return evaluate(pos);
    }
    let mut best = -INFINITY;
    for mv in moves {
        best = best.max(-negamax(&pos.make_move(&mv), depth - 1, ply + 1, nodes));
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::move_to_uci;

    fn best(fen: &str, depth: u32) -> String {
        let pos = Position::from_fen(fen).unwrap();
        move_to_uci(&search(&pos, depth).best_move.unwrap())
    }

    #[test]
    fn finds_mate_in_one() {
        assert_eq!(best("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 2), "a1a8");
    }

    #[test]
    fn takes_a_free_queen() {
        assert_eq!(best("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", 2), "d1d5");
    }

    #[test]
    fn mate_and_stalemate_have_no_move() {
        let mated = Position::from_fen("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1").unwrap();
        let r = search(&mated, 2);
        assert!(r.best_move.is_none());
        assert_eq!(r.score, -MATE);
        let stale = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
        assert_eq!(search(&stale, 2).score, 0);
    }
}
