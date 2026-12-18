//! Move representation, pseudo-legal and legal move generation.
//!
//! Squares: a1 = 0 ... h8 = 63. Moves are printed in UCI long algebraic
//! notation ("e2e4", "e7e8q"); castling is the king's two-square move ("e1g1").

use crate::position::Position;
use crate::types::{Piece, Square};

/// A move. Plain and `Copy`; feel free to repack into a u16/u32 later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: Square,
    pub to: Square,
    /// Promotion piece (Knight/Bishop/Rook/Queen) if this is a promotion.
    pub promotion: Option<Piece>,
    /// Your own flag bits: capture, double push, en passant, castle, etc.
    /// Define the constants yourself as you need them.
    pub flags: u8,
}

/// Generate all pseudo-legal moves for the side to move: moves that obey piece
/// movement rules but may leave the own king in check.
/// Includes castling (only if rights exist, squares between are empty, and the
/// king does not start on / pass through / land on an attacked square),
/// en passant, and all four promotion choices.
pub fn generate_pseudo_legal(pos: &Position) -> Vec<Move> {
    todo!()
}

/// Generate fully legal moves: pseudo-legal moves filtered by making each move
/// and rejecting those that leave the mover's king attacked.
/// Gotcha: en passant can expose a discovered check along the rank, so do not
/// special-case it away; the make-and-test filter handles it correctly.
pub fn generate_legal(pos: &Position) -> Vec<Move> {
    todo!()
}

/// Format a move as UCI text, e.g. "e2e4" or "a7a8q" (promotion piece lowercase).
pub fn move_to_uci(mv: &Move) -> String {
    todo!()
}

/// Parse UCI move text by matching it against `generate_legal(pos)`, so flags
/// (capture, castle, en passant...) come out right. None if no legal move matches.
pub fn parse_uci_move(pos: &Position, text: &str) -> Option<Move> {
    todo!()
}
