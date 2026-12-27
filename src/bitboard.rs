//! Bitboard type and helpers.
//!
//! Bit `i` of a bitboard corresponds to square `i` (a1 = bit 0, h8 = bit 63).

use crate::types::Square;

/// A set of squares, one bit per square.
pub type Bitboard = u64;

/// Bitboard with only `sq` set.
pub fn square_bb(sq: Square) -> Bitboard {
    1u64 << sq
}

/// Number of set bits.
#[cfg(test)]
pub fn popcount(bb: Bitboard) -> u32 {
    bb.count_ones()
}

/// Index of the least significant set bit.
/// Gotcha: undefined for an empty bitboard; callers must check `bb != 0` first.
pub fn lsb(bb: Bitboard) -> Square {
    debug_assert!(bb != 0, "lsb called on an empty bitboard");
    bb.trailing_zeros() as Square
}

/// Return the least significant set bit's square AND clear it from `bb`.
/// This is the standard way to loop over pieces: `while bb != 0 { let sq = pop_lsb(&mut bb); ... }`
pub fn pop_lsb(bb: &mut Bitboard) -> Square {
    let sq = lsb(*bb);
    *bb &= *bb - 1;
    sq
}

/// Pretty-print a bitboard as an 8x8 grid for debugging, rank 8 at the top,
/// file a on the left. Return a String; the caller decides where to print it
/// (use stderr in UCI mode!).
#[allow(dead_code)] // Debugging helper: drop it into an eprintln! when needed.
pub fn bb_to_string(bb: Bitboard) -> String {
    let mut out = String::new();
    for rank in (0..8).rev() {
        out.push_str(&format!("{} ", rank + 1));
        for file in 0..8 {
            let sq = rank * 8 + file;
            out.push(if bb & square_bb(sq) != 0 { '1' } else { '.' });
            out.push(' ');
        }
        out.push('\n');
    }
    out.push_str("  a b c d e f g h\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_bb_corners() {
        assert_eq!(square_bb(0), 1);
        assert_eq!(square_bb(7), 0x80);
        assert_eq!(square_bb(63), 1 << 63);
    }

    #[test]
    fn popcount_basics() {
        assert_eq!(popcount(0), 0);
        assert_eq!(popcount(u64::MAX), 64);
        assert_eq!(popcount(0b101001), 3);
    }

    #[test]
    fn lsb_basics() {
        assert_eq!(lsb(1), 0);
        assert_eq!(lsb(0b1000), 3);
        assert_eq!(lsb(1 << 63), 63);
    }

    #[test]
    fn pop_lsb_drains_in_order() {
        let mut bb: Bitboard = 0b101001;
        assert_eq!(pop_lsb(&mut bb), 0);
        assert_eq!(pop_lsb(&mut bb), 3);
        assert_eq!(pop_lsb(&mut bb), 5);
        assert_eq!(bb, 0);
    }

    #[test]
    fn printer_rank_1_is_bottom() {
        let s = bb_to_string(0xFF); // rank 1 full
        let lines: Vec<&str> = s.lines().collect();
        assert_eq!(lines[7], "1 1 1 1 1 1 1 1 1 ");
        assert_eq!(lines[0], "8 . . . . . . . . ");
        assert_eq!(lines[8], "  a b c d e f g h");
    }
}
