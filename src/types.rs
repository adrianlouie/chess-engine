//! Basic chess types: Color, Piece, and square helpers.
//!
//! Conventions:
//! - Squares are `u8` numbered a1 = 0, b1 = 1, ... h8 = 63 (sq = rank * 8 + file).
//! - Color: White = 0, Black = 1.
//! - Pieces: Pawn, Knight, Bishop, Rook, Queen, King (indices 0..=5).

/// A square index 0..=63 (a1 = 0, h8 = 63).
pub type Square = u8;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Color {
    White = 0,
    Black = 1,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Piece {
    Pawn = 0,
    Knight = 1,
    Bishop = 2,
    Rook = 3,
    Queen = 4,
    King = 5,
}

impl Color {
    /// Return the other color. Handy for "side to move flips" in make_move.
    pub fn opposite(self) -> Color {
        todo!()
    }
}

/// Build a square from file (0 = a .. 7 = h) and rank (0 = rank 1 .. 7 = rank 8).
pub fn make_square(file: u8, rank: u8) -> Square {
    todo!()
}

/// File (0..=7) of a square.
pub fn file_of(sq: Square) -> u8 {
    todo!()
}

/// Rank (0..=7) of a square.
pub fn rank_of(sq: Square) -> u8 {
    todo!()
}

/// Algebraic name of a square, e.g. 0 -> "a1", 63 -> "h8".
pub fn square_to_string(sq: Square) -> String {
    todo!()
}

/// Parse "e4" -> Some(28). Return None for anything malformed (used for FEN
/// en passant fields and UCI moves, so be strict about length and ranges).
pub fn square_from_str(s: &str) -> Option<Square> {
    todo!()
}

/// FEN / UCI character for a piece, e.g. (White, Knight) -> 'N', (Black, Knight) -> 'n'.
pub fn piece_to_char(color: Color, piece: Piece) -> char {
    todo!()
}

/// Inverse of `piece_to_char`. Return None for characters that are not pieces.
pub fn piece_from_char(c: char) -> Option<(Color, Piece)> {
    todo!()
}
