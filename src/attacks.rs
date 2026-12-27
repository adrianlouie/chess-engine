//! Attack tables for knights, kings, pawns, and sliders (magic bitboards).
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

// Magic factors, found once by trying random numbers until each square had one
// that files every blocker arrangement without a clash (the tests check this).
#[rustfmt::skip]
const ROOK_FACTORS: [u64; 64] = [
    0x2480_00a0_4004_8210, 0x00c0_3000_2000_4000, 0x8200_2200_0880_1041, 0x0080_0800_1000_8006,
    0x2080_0800_8002_0400, 0x1280_0400_0180_0200, 0x0200_4102_0000_8408, 0x4100_0100_0080_3042,
    0x0012_0022_0080_4104, 0x0002_4000_2000_5000, 0x8060_8010_0020_0080, 0x0102_000a_0410_4020,
    0x0001_0004_1100_0800, 0x6502_8004_0080_0200, 0x2000_8002_0001_0080, 0x0065_0004_a200_cb00,
    0x0920_8180_00e1_4000, 0x8040_0040_2010_0040, 0x8260_8080_2000_1004, 0x0002_0200_0820_93c0,
    0x0800_0500_1008_0100, 0x4002_8080_0200_0400, 0x1854_0400_0108_5290, 0x0080_1200_0041_941b,
    0x0080_0042_4004_2000, 0x4040_0082_8020_0140, 0x04a0_0800_4010_0040, 0x0048_1000_8008_0080,
    0x0148_0101_0004_0810, 0x0018_0400_8080_0200, 0x0400_5004_0022_0821, 0x0000_2082_0001_0044,
    0x0080_0040_0040_2000, 0x0088_8046_0200_2100, 0x40b0_0024_0020_0800, 0x0002_8010_0480_0802,
    0x0180_8008_0080_0401, 0x210c_0002_0080_0480, 0x4020_0148_4400_1002, 0x0100_9100_6200_0084,
    0x60c0_0020_4080_8000, 0x4502_2010_0044_4002, 0x91d0_0400_2800_2000, 0x0a01_0020_1005_0008,
    0x0408_0008_0400_8080, 0x8903_0400_0200_8080, 0x8000_0200_0401_0100, 0x0000_0400_8042_0011,
    0x3080_04c0_0020_0340, 0x0400_4000_8220_0180, 0x3208_1842_0080_2200, 0x8040_8108_0010_0180,
    0x0038_0801_0010_8500, 0x9004_0004_0200_8080, 0x1004_0810_8201_0400, 0x4862_8008_4700_2080,
    0x2288_8412_0021_0042, 0x2000_8010_2042_010a, 0x0043_0010_402c_a001, 0x0053_0004_2008_1001,
    0x0206_0004_2008_1002, 0x0881_0048_0400_0231, 0x0008_2210_40a8_0104, 0x0402_0400_8040_2902,
];
#[rustfmt::skip]
const BISHOP_FACTORS: [u64; 64] = [
    0x0088_0190_0881_0100, 0x0002_0208_1105_0000, 0x2010_0400_a028_0000, 0x0004_0502_0201_0800,
    0xc016_1210_0080_0442, 0x8002_0822_4800_8224, 0x4012_0092_2052_18a2, 0x4202_0114_0201_0418,
    0x0520_0a20_312c_0108, 0x002a_4410_0656_08a0, 0x8618_1224_0842_0000, 0x0330_0806_8104_0004,
    0x0200_1405_2020_0020, 0x0088_0202_1104_0005, 0x0481_8119_0130_4042, 0x001c_0301_0910_0300,
    0x0009_8010_2008_1ab6, 0x0008_1184_0108_0220, 0x0830_0001_0440_8100, 0x4090_2401_0400_8298,
    0x4012_0004_00a2_0148, 0x0860_8001_00a0_0150, 0x0000_5000_8424_2040, 0x0000_2802_0501_1800,
    0x0010_4804_0409_1000, 0x0008_2002_0401_0238, 0x2004_0400_2200_2405, 0x0092_0800_0401_0420,
    0x0200_8400_0280_2000, 0x0010_0040_0208_0220, 0x2442_0400_0480_c820, 0x4044_1108_3882_c320,
    0x0004_04c0_0520_0200, 0x1410_8420_1c04_8800, 0x4108_8041_0910_0400, 0x0020_1108_0004_0040,
    0x0020_0a84_000d_8021, 0x2000_9810_4002_0100, 0x288e_0404_1011_0884, 0x1228_e060_8105_0424,
    0x000a_1005_2004_4418, 0x0010_8801_1040_0800, 0x9800_0c00_4400_0802, 0x8510_0104_1104_0800,
    0x1001_4018_1040_0200, 0x0062_1006_0200_8020, 0x0002_100c_0110_20a8, 0x8801_4821_0040_0900,
    0x4428_880c_300e_0088, 0x0061_8220_9220_0000, 0x0a80_8208_8404_2202, 0x0094_1000_8424_0480,
    0x2100_0208_1024_0041, 0x1000_2082_0282_0000, 0x6020_2122_0083_1040, 0x0004_1040_a200_8180,
    0x6020_8209_1011_0400, 0x4000_4101_0110_0212, 0x0080_0002_8401_2120, 0x4c20_4401_0042_0200,
    0x6042_0005_2004_2400, 0x0e01_0440_1811_4444, 0x0040_4008_2820_c08a, 0x0204_2002_0401_0012,
];

/// Everything needed to look up one slider's attacks from one square.
struct Magic {
    /// Squares where a piece can block the view from here.
    mask: Bitboard,
    /// Multiplier that packs the blockers into the top bits of the product.
    factor: u64,
    shift: u32,
    /// Where this square's entries start in the shared attack list.
    offset: usize,
}

impl Magic {
    /// Turn the board's occupancy into an index into this square's entries.
    fn index(&self, occ: Bitboard) -> usize {
        ((occ & self.mask).wrapping_mul(self.factor) >> self.shift) as usize
    }
}

/// The lookup tables for rooks or for bishops.
struct Slider {
    magics: Vec<Magic>,
    attacks: Vec<Bitboard>,
}

impl Slider {
    fn attacks(&self, sq: Square, occ: Bitboard) -> Bitboard {
        let m = &self.magics[sq as usize];
        self.attacks[m.offset + m.index(occ)]
    }
}

struct Sliders {
    rook: Slider,
    bishop: Slider,
}

static SLIDERS: OnceLock<Sliders> = OnceLock::new();

fn sliders() -> &'static Sliders {
    SLIDERS.get_or_init(|| Sliders {
        rook: build_slider(&ROOK_DIRS, &ROOK_FACTORS),
        bishop: build_slider(&BISHOP_DIRS, &BISHOP_FACTORS),
    })
}

/// The squares whose occupancy matters: each ray without its last square,
/// because a piece on the edge has nothing behind it to hide.
fn blocker_mask(sq: Square, dirs: &[(i8, i8)]) -> Bitboard {
    let (f, r) = (file_of(sq) as i8, rank_of(sq) as i8);
    let on_board = |f: i8, r: i8| (0..8).contains(&f) && (0..8).contains(&r);
    let mut bb = 0;
    for &(df, dr) in dirs {
        let (mut nf, mut nr) = (f + df, r + dr);
        while on_board(nf + df, nr + dr) {
            bb |= square_bb(make_square(nf as u8, nr as u8));
            nf += df;
            nr += dr;
        }
    }
    bb
}

/// For every square, work out the attacks for every arrangement of blockers
/// with the slow `slide`, and file each one where the lookup will find it.
fn build_slider(dirs: &[(i8, i8)], factors: &[u64; 64]) -> Slider {
    let mut magics = Vec::with_capacity(64);
    let mut attacks = Vec::new();
    for sq in 0..64u8 {
        let mask = blocker_mask(sq, dirs);
        let bits = mask.count_ones();
        let magic = Magic {
            mask,
            factor: factors[sq as usize],
            shift: 64 - bits,
            offset: attacks.len(),
        };
        attacks.resize(magic.offset + (1 << bits), 0);

        // Visit every subset of the mask, i.e. every arrangement of blockers.
        let mut occ: Bitboard = 0;
        loop {
            attacks[magic.offset + magic.index(occ)] = slide(sq, occ, dirs);
            occ = occ.wrapping_sub(mask) & mask;
            if occ == 0 {
                break;
            }
        }
        magics.push(magic);
    }
    Slider { magics, attacks }
}

/// Walk each direction from `sq`, adding squares until we leave the board or hit a
/// blocker. The blocker square itself IS included. Too slow for the search; used
/// only to fill the magic tables.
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
pub fn rook_attacks(sq: Square, occ: Bitboard) -> Bitboard {
    sliders().rook.attacks(sq, occ)
}

/// Bishop attacks from `sq` given occupancy `occ`. Same blocker rule as rooks.
pub fn bishop_attacks(sq: Square, occ: Bitboard) -> Bitboard {
    sliders().bishop.attacks(sq, occ)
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

    fn next_random(state: &mut u64) -> u64 {
        *state ^= *state << 13;
        *state ^= *state >> 7;
        *state ^= *state << 17;
        *state
    }

    /// The table lookup must agree with ray walking, whatever is on the board.
    #[test]
    fn magics_match_ray_walking() {
        let mut state = 12345;
        for _ in 0..2000 {
            let occ = next_random(&mut state) & next_random(&mut state);
            for s in 0..64u8 {
                assert_eq!(rook_attacks(s, occ), slide(s, occ, &ROOK_DIRS));
                assert_eq!(bishop_attacks(s, occ), slide(s, occ, &BISHOP_DIRS));
            }
        }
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
