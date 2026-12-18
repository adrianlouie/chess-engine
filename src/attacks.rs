//! Attack tables for knights, kings, pawns, and slider attacks.
//!
//! All functions take/return squares in the project numbering (a1 = 0 ... h8 = 63).
//! Gotcha: avoid wrap-around across files (a knight on h-file must not attack the a-file).

use crate::bitboard::Bitboard;
use crate::types::{Color, Square};

/// Precompute the leaper tables (and slider tables, if you go that way).
/// Call once at startup (main/uci_loop). Alternatively use `const fn` tables or
/// `std::sync::OnceLock` to avoid an explicit init step.
pub fn init_tables() {
    todo!()
}

/// Squares a knight on `sq` attacks.
pub fn knight_attacks(sq: Square) -> Bitboard {
    todo!()
}

/// Squares a king on `sq` attacks.
pub fn king_attacks(sq: Square) -> Bitboard {
    todo!()
}

/// Squares a pawn of `color` on `sq` attacks (captures only, not pushes).
/// Gotcha: direction depends on color; mind the a/h file edges.
pub fn pawn_attacks(color: Color, sq: Square) -> Bitboard {
    todo!()
}

/// Rook attacks from `sq` given occupancy `occ`. The ray includes the first
/// blocker (own or enemy); the caller masks out own pieces.
/// Start with simple ray-walking; upgrade to magic bitboards later if you want.
pub fn rook_attacks(sq: Square, occ: Bitboard) -> Bitboard {
    todo!()
}

/// Bishop attacks from `sq` given occupancy `occ`. Same blocker rule as rooks.
pub fn bishop_attacks(sq: Square, occ: Bitboard) -> Bitboard {
    todo!()
}

/// Queen attacks = rook | bishop.
pub fn queen_attacks(sq: Square, occ: Bitboard) -> Bitboard {
    todo!()
}
