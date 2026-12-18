//! Position struct, FEN parsing/printing, and make_move.
//!
//! Design: copy-make. `Position` is `Copy`; `make_move` returns a NEW position
//! and there is no unmake. Keep the struct small enough that copying is cheap.
//!
//! Conventions:
//! - Squares: a1 = 0 ... h8 = 63 (sq = rank * 8 + file).
//! - Color: White = 0, Black = 1.
//! - Castling rights are 4 bits. Suggested layout: bit 0 = white kingside (K),
//!   bit 1 = white queenside (Q), bit 2 = black kingside (k), bit 3 = black queenside (q).

use crate::bitboard::Bitboard;
use crate::movegen::Move;
use crate::types::{Color, Piece, Square};

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[derive(Clone, Copy, Debug)]
pub struct Position {
    /// Occupancy per color, indexed by `Color as usize`.
    pub by_color: [Bitboard; 2],
    /// Occupancy per piece type (both colors), indexed by `Piece as usize`.
    pub by_piece: [Bitboard; 6],
    /// "What is on this square?" mailbox. Must always agree with the bitboards.
    pub board: [Option<(Color, Piece)>; 64],
    pub side_to_move: Color,
    /// 4-bit castling rights (see module docs for bit layout).
    pub castling: u8,
    /// En passant target square (the square the capturing pawn moves TO), if any.
    pub ep_square: Option<Square>,
    /// Plies since last capture or pawn move (fifty-move rule).
    pub halfmove: u32,
    /// Starts at 1, incremented after Black moves.
    pub fullmove: u32,
}

impl Position {
    /// The standard starting position.
    pub fn startpos() -> Position {
        todo!()
    }

    /// Parse a FEN string.
    /// Gotchas: the last two fields (halfmove/fullmove) may be MISSING in test
    /// positions, default them to 0 and 1. Return Err with a useful message on
    /// bad input instead of panicking. Fill bitboards AND the mailbox.
    pub fn from_fen(fen: &str) -> Result<Position, String> {
        todo!()
    }

    /// Serialize back to FEN. Round-tripping `from_fen(x).to_fen()` is a great test.
    pub fn to_fen(&self) -> String {
        todo!()
    }

    /// Piece (and its color) on `sq`, if any.
    pub fn piece_at(&self, sq: Square) -> Option<(Color, Piece)> {
        todo!()
    }

    /// All occupied squares (both colors).
    pub fn occupied(&self) -> Bitboard {
        todo!()
    }

    /// Square of `color`'s king. Gotcha: assumes exactly one king exists.
    pub fn king_square(&self, color: Color) -> Square {
        todo!()
    }

    /// Is `sq` attacked by any piece of `by`? Used for check detection, legality
    /// filtering and castling-through-check tests. Needs attacks.rs.
    pub fn is_square_attacked(&self, sq: Square, by: Color) -> bool {
        todo!()
    }

    /// Is the side to move currently in check?
    pub fn in_check(&self) -> bool {
        todo!()
    }

    /// Return the position after playing `mv` (copy-make, no unmake).
    /// Must handle: captures, double pawn push (set ep_square only then),
    /// en passant (remove the pawn BEHIND the target square), castling (also
    /// move the rook), promotions, castling-rights updates (king/rook moves AND
    /// rook captured on its home square), halfmove/fullmove counters, side flip.
    /// Does NOT check legality; movegen filters that.
    pub fn make_move(&self, mv: &Move) -> Position {
        todo!()
    }
}
