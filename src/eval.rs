//! The old hand-written evaluation: material plus piece-square tables (PeSTO),
//! tapered. The search now uses the network in nnue.rs; this one stays for
//! comparison (`d` prints both) and for `python/tune_eval.py`.
//!
//! Scores are centipawns from the point of view of the SIDE TO MOVE
//! (positive = good for the player about to move), as negamax requires.
//!
//! Every piece gets a middlegame (MG) and an endgame (EG) score that depends on
//! its square. The two totals are blended by how much material is left.
//! Table values: PeSTO's Evaluation Function, Chess Programming Wiki.

use crate::bitboard::pop_lsb;
use crate::eval_params::{EG_TABLE, EG_VALUE, MG_TABLE, MG_VALUE};
use crate::position::Position;
use crate::types::{Color, Piece};

/// How much each piece type counts toward "still a middlegame". Full board = 24.
const PHASE_WEIGHT: [i32; 6] = [0, 1, 1, 2, 4, 0];
const MAX_PHASE: i32 = 24;

/// Evaluate `pos` from the side to move's view.
pub fn evaluate(pos: &Position) -> i32 {
    let mut mg = [0; 2];
    let mut eg = [0; 2];
    let mut phase = 0;
    let mut occ = pos.occupied();
    while occ != 0 {
        let sq = pop_lsb(&mut occ);
        let Some((color, piece)) = pos.piece_at(sq) else { continue };
        let (c, p) = (color as usize, piece as usize);
        // The tables start at a8 but our squares at a1, so White looks up
        // `sq ^ 56` (mirror the rank) and Black `sq`.
        let i = match color {
            Color::White => sq ^ 56,
            Color::Black => sq,
        } as usize;
        mg[c] += MG_VALUE[p] + MG_TABLE[p][i];
        eg[c] += EG_VALUE[p] + EG_TABLE[p][i];
        phase += PHASE_WEIGHT[p];
    }
    let us = pos.side_to_move as usize;
    let them = 1 - us;
    // Promotions can push the phase above 24, so clamp it.
    let phase = phase.min(MAX_PHASE);
    ((mg[us] - mg[them]) * phase + (eg[us] - eg[them]) * (MAX_PHASE - phase)) / MAX_PHASE
}

/// Simple material value in centipawns, used for ordering captures.
pub fn piece_value(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 100,
        Piece::Knight => 320,
        Piece::Bishop => 330,
        Piece::Rook => 500,
        Piece::Queen => 900,
        Piece::King => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(fen: &str) -> i32 {
        evaluate(&Position::from_fen(fen).unwrap())
    }

    #[test]
    fn start_position_is_balanced() {
        assert_eq!(evaluate(&Position::startpos()), 0);
    }

    #[test]
    fn score_is_from_side_to_move() {
        let w = eval("4k3/8/8/8/8/8/8/R3K3 w - - 0 1");
        assert!(w > 400);
        assert_eq!(eval("4k3/8/8/8/8/8/8/R3K3 b - - 0 1"), -w);
    }

    /// Swapping colors and flipping the board must not change the score.
    #[test]
    fn colors_are_mirrored() {
        assert_eq!(
            eval("r3k3/pp3ppp/2n5/8/4P3/5N2/PPP2PPP/4K2R w Kq - 0 1"),
            eval("4k2r/ppp2ppp/5n2/4p3/8/2N5/PP3PPP/R3K3 b Qk - 0 1")
        );
    }

    #[test]
    fn knight_prefers_the_center() {
        assert!(eval("4k3/8/8/8/4N3/8/8/4K3 w - - 0 1") > eval("4k3/8/8/8/8/8/8/N3K3 w - - 0 1"));
    }
}
