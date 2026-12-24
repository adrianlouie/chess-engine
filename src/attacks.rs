//! Attack tables for knights, kings, pawns, and slider attacks.
//!
//! All functions take/return squares in the project numbering (a1 = 0 ... h8 = 63).
//! Gotcha: avoid wrap-around across files (a knight on h-file must not attack the a-file).
//! We avoid it by working with (file, rank) pairs and rejecting anything off the board,
//! instead of adding raw offsets like +17 to the square index.

use std::sync::OnceLock;

use crate::bitboard::{square_bb, Bitboard};
use crate::types::{file_of, make_square, rank_of, Color, Square};

const KNIGHT_DELTAS: [(i8, i8); 8] = [
    (1, 2),
    (2, 1),
    (2, -1),
    (1, -2),
    (-1, -2),
    (-2, -1),
    (-2, 1),
    (-1, 2),
];
const KING_DELTAS: [(i8, i8); 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];
const ROOK_DIRS: [(i8, i8); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const BISHOP_DIRS: [(i8, i8); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];

struct Tables {
    knight: [Bitboard; 64],
    king: [Bitboard; 64],
    /// Indexed [color as usize][sq].
    pawn: [[Bitboard; 64]; 2],
}

static TABLES: OnceLock<Tables> = OnceLock::new();

/// Set bits for every square reachable from `sq` by one step of any (file, rank) delta
/// that stays on the board.
fn leaper(sq: Square, deltas: &[(i8, i8)]) -> Bitboard {
    let (f, r) = (file_of(sq) as i8, rank_of(sq) as i8);
    let mut bb = 0;
    for &(df, dr) in deltas {
        let (nf, nr) = (f + df, r + dr);
        if (0..8).contains(&nf) && (0..8).contains(&nr) {
            bb |= square_bb(make_square(nf as u8, nr as u8));
        }
    }
    bb
}

/// Walk each direction from `sq`, adding squares until we leave the board or hit a
/// blocker. The blocker square itself IS included.
fn slide(sq: Square, occ: Bitboard, dirs: &[(i8, i8)]) -> Bitboard {
    let (f, r) = (file_of(sq) as i8, rank_of(sq) as i8);
    let mut bb = 0;
    for &(df, dr) in dirs {
        let (mut nf, mut nr) = (f + df, r + dr);
        while (0..8).contains(&nf) && (0..8).contains(&nr) {
            let bit = square_bb(make_square(nf as u8, nr as u8));
            bb |= bit;
            if occ & bit != 0 {
                break;
            }
            nf += df;
            nr += dr;
        }
    }
    bb
}

fn build_tables() -> Tables {
    let mut t = Tables {
        knight: [0; 64],
        king: [0; 64],
        pawn: [[0; 64]; 2],
    };
    for sq in 0..64u8 {
        let i = sq as usize;
        t.knight[i] = leaper(sq, &KNIGHT_DELTAS);
        t.king[i] = leaper(sq, &KING_DELTAS);
        t.pawn[Color::White as usize][i] = leaper(sq, &[(-1, 1), (1, 1)]);
        t.pawn[Color::Black as usize][i] = leaper(sq, &[(-1, -1), (1, -1)]);
    }
    t
}

fn tables() -> &'static Tables {
    TABLES.get_or_init(build_tables)
}

/// Precompute the leaper tables. Calling this is optional (the first lookup builds them
/// on demand), but calling it at startup keeps the build cost out of the first search.
pub fn init_tables() {
    tables();
}

/// Squares a knight on `sq` attacks.
pub fn knight_attacks(sq: Square) -> Bitboard {
    tables().knight[sq as usize]
}

/// Squares a king on `sq` attacks.
pub fn king_attacks(sq: Square) -> Bitboard {
    tables().king[sq as usize]
}

/// Squares a pawn of `color` on `sq` attacks (captures only, not pushes).
/// Gotcha: direction depends on color; mind the a/h file edges.
pub fn pawn_attacks(color: Color, sq: Square) -> Bitboard {
    tables().pawn[color as usize][sq as usize]
}

/// Rook attacks from `sq` given occupancy `occ`. The ray includes the first
/// blocker (own or enemy); the caller masks out own pieces.
/// Start with simple ray-walking; upgrade to magic bitboards later if you want.
pub fn rook_attacks(sq: Square, occ: Bitboard) -> Bitboard {
    slide(sq, occ, &ROOK_DIRS)
}

/// Bishop attacks from `sq` given occupancy `occ`. Same blocker rule as rooks.
pub fn bishop_attacks(sq: Square, occ: Bitboard) -> Bitboard {
    slide(sq, occ, &BISHOP_DIRS)
}

/// Queen attacks = rook | bishop.
pub fn queen_attacks(sq: Square, occ: Bitboard) -> Bitboard {
    rook_attacks(sq, occ) | bishop_attacks(sq, occ)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitboard::popcount;
    use crate::types::square_from_str;

    fn sq(s: &str) -> Square {
        square_from_str(s).unwrap()
    }

    fn bb_of(squares: &[&str]) -> Bitboard {
        squares.iter().fold(0, |acc, s| acc | square_bb(sq(s)))
    }

    #[test]
    fn knight_corner_and_center() {
        assert_eq!(knight_attacks(sq("a1")), bb_of(&["b3", "c2"]));
        assert_eq!(knight_attacks(sq("h8")), bb_of(&["f7", "g6"]));
        assert_eq!(popcount(knight_attacks(sq("e4"))), 8);
        assert_eq!(
            knight_attacks(sq("e4")),
            bb_of(&["d6", "f6", "c5", "g5", "c3", "g3", "d2", "f2"])
        );
    }

    #[test]
    fn knight_does_not_wrap_files() {
        // A knight on h4 must not reach the a-file.
        let a_file = 0x0101_0101_0101_0101u64;
        assert_eq!(knight_attacks(sq("h4")) & a_file, 0);
        assert_eq!(knight_attacks(sq("a4")) & (a_file << 7), 0);
    }

    #[test]
    fn king_attacks_counts() {
        assert_eq!(king_attacks(sq("a1")), bb_of(&["a2", "b1", "b2"]));
        assert_eq!(popcount(king_attacks(sq("e4"))), 8);
        assert_eq!(popcount(king_attacks(sq("h4"))), 5);
    }

    #[test]
    fn pawn_attacks_by_color_and_edge() {
        assert_eq!(pawn_attacks(Color::White, sq("e4")), bb_of(&["d5", "f5"]));
        assert_eq!(pawn_attacks(Color::Black, sq("e5")), bb_of(&["d4", "f4"]));
        assert_eq!(pawn_attacks(Color::White, sq("a2")), bb_of(&["b3"]));
        assert_eq!(pawn_attacks(Color::White, sq("h2")), bb_of(&["g3"]));
        assert_eq!(pawn_attacks(Color::Black, sq("h7")), bb_of(&["g6"]));
        // A white pawn on the last rank attacks nothing (it can't exist, but must not wrap).
        assert_eq!(pawn_attacks(Color::White, sq("e8")), 0);
    }

    #[test]
    fn rook_on_empty_board_hits_14() {
        for s in 0..64 {
            assert_eq!(popcount(rook_attacks(s, 0)), 14);
        }
    }

    #[test]
    fn rook_stops_at_blockers_and_includes_them() {
        let occ = bb_of(&["a4", "d1"]);
        let att = rook_attacks(sq("a1"), occ);
        assert_eq!(att, bb_of(&["a2", "a3", "a4", "b1", "c1", "d1"]));
    }

    #[test]
    fn bishop_counts_and_blockers() {
        assert_eq!(popcount(bishop_attacks(sq("d4"), 0)), 13);
        assert_eq!(popcount(bishop_attacks(sq("a1"), 0)), 7);
        let att = bishop_attacks(sq("c1"), bb_of(&["e3"]));
        assert_eq!(att, bb_of(&["b2", "a3", "d2", "e3"]));
    }

    #[test]
    fn queen_is_rook_plus_bishop() {
        assert_eq!(popcount(queen_attacks(sq("d4"), 0)), 27);
        let occ = bb_of(&["d6", "f6", "b2"]);
        assert_eq!(
            queen_attacks(sq("d4"), occ),
            rook_attacks(sq("d4"), occ) | bishop_attacks(sq("d4"), occ)
        );
    }
}
