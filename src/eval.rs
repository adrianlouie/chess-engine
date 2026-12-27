//! Static evaluation.
//!
//! Scores are centipawns from the point of view of the SIDE TO MOVE
//! (positive = good for the player about to move), as negamax requires.

use crate::bitboard::popcount;
use crate::position::Position;
use crate::types::Piece;

const PIECES: [Piece; 6] = [
    Piece::Pawn,
    Piece::Knight,
    Piece::Bishop,
    Piece::Rook,
    Piece::Queen,
    Piece::King,
];

/// Material balance of `pos`, from the side to move's view.
pub fn evaluate(pos: &Position) -> i32 {
    let us = pos.side_to_move;
    let them = us.opposite();
    PIECES
        .iter()
        .map(|&p| {
            let ours = popcount(pos.pieces(us, p)) as i32;
            let theirs = popcount(pos.pieces(them, p)) as i32;
            (ours - theirs) * piece_value(p)
        })
        .sum()
}

/// Material value of a piece in centipawns. The king is 0 (it cannot be captured).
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

    #[test]
    fn start_position_is_balanced() {
        assert_eq!(evaluate(&Position::startpos()), 0);
    }

    #[test]
    fn score_is_from_side_to_move() {
        // White has an extra rook.
        let w = Position::from_fen("4k3/8/8/8/8/8/8/R3K3 w - - 0 1").unwrap();
        let b = Position::from_fen("4k3/8/8/8/8/8/8/R3K3 b - - 0 1").unwrap();
        assert_eq!(evaluate(&w), 500);
        assert_eq!(evaluate(&b), -500);
    }
}
