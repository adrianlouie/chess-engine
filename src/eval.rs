//! Static evaluation.
//!
//! Scores are centipawns from the point of view of the SIDE TO MOVE
//! (positive = good for the player about to move), as negamax requires.

use crate::position::Position;
use crate::types::Piece;

/// Evaluate `pos`. Start with material only, then add piece-square tables (PSTs).
/// Gotcha: PST tables are usually written from White's view with rank 8 on top;
/// with a1 = 0 you need to flip the index (sq ^ 56) for one of the colors.
pub fn evaluate(pos: &Position) -> i32 {
    todo!()
}

/// Material value of a piece in centipawns (e.g. P=100, N=320, B=330, R=500, Q=900).
/// The king is usually 0 here (it cannot be captured).
pub fn piece_value(piece: Piece) -> i32 {
    todo!()
}
