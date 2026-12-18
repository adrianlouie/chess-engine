//! Bitboard type and helpers.
//!
//! Bit `i` of a bitboard corresponds to square `i` (a1 = bit 0, h8 = bit 63).

use crate::types::Square;

/// A set of squares, one bit per square.
pub type Bitboard = u64;

/// Bitboard with only `sq` set.
pub fn square_bb(sq: Square) -> Bitboard {
    todo!()
}

/// Number of set bits.
pub fn popcount(bb: Bitboard) -> u32 {
    todo!()
}

/// Index of the least significant set bit.
/// Gotcha: undefined for an empty bitboard; callers must check `bb != 0` first.
pub fn lsb(bb: Bitboard) -> Square {
    todo!()
}

/// Return the least significant set bit's square AND clear it from `bb`.
/// This is the standard way to loop over pieces: `while bb != 0 { let sq = pop_lsb(&mut bb); ... }`
pub fn pop_lsb(bb: &mut Bitboard) -> Square {
    todo!()
}

/// Pretty-print a bitboard as an 8x8 grid for debugging, rank 8 at the top,
/// file a on the left. Return a String; the caller decides where to print it
/// (use stderr in UCI mode!).
pub fn bb_to_string(bb: Bitboard) -> String {
    todo!()
}
