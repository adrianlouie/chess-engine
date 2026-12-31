//! Position struct, FEN parsing/printing, and make_move.
//!
//! Design: copy-make. `Position` is `Copy`; `make_move` returns a NEW position
//! and there is no unmake. Keep the struct small enough that copying is cheap.
//!
//! Conventions:
//! - Squares: a1 = 0 ... h8 = 63 (sq = rank * 8 + file).
//! - Color: White = 0, Black = 1.
//! - Castling rights are 4 bits: bit 0 = white kingside (K), bit 1 = white queenside (Q),
//!   bit 2 = black kingside (k), bit 3 = black queenside (q). See the CASTLE_* constants.

use crate::attacks::{bishop_attacks, king_attacks, knight_attacks, pawn_attacks, rook_attacks};
use crate::bitboard::{lsb, pop_lsb, square_bb, Bitboard};
use crate::movegen::Move;
use crate::types::{
    make_square, piece_from_char, piece_to_char, rank_of, square_from_str, square_to_string,
    Color, Piece, Square,
};
use crate::zobrist::{castling_key, ep_key, hash_position, piece_key, side_key};

pub const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

pub const CASTLE_WK: u8 = 1;
pub const CASTLE_WQ: u8 = 2;
pub const CASTLE_BK: u8 = 4;
pub const CASTLE_BQ: u8 = 8;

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
    /// Zobrist key, kept up to date by `make_move` (see zobrist.rs).
    pub hash: u64,
}

/// Castling rights cleared when a move starts or ends on `sq`.
fn castle_mask(sq: Square) -> u8 {
    match sq {
        0 => CASTLE_WQ,
        4 => CASTLE_WK | CASTLE_WQ,
        7 => CASTLE_WK,
        56 => CASTLE_BQ,
        60 => CASTLE_BK | CASTLE_BQ,
        63 => CASTLE_BK,
        _ => 0,
    }
}

impl Position {
    /// A board with no pieces, White to move, no rights. Building block for `from_fen`.
    fn empty() -> Position {
        Position {
            by_color: [0; 2],
            by_piece: [0; 6],
            board: [None; 64],
            side_to_move: Color::White,
            castling: 0,
            ep_square: None,
            halfmove: 0,
            fullmove: 1,
            hash: 0,
        }
    }

    /// Put a piece on an EMPTY square, keeping bitboards and mailbox in sync.
    fn put_piece(&mut self, sq: Square, color: Color, piece: Piece) {
        let bit = square_bb(sq);
        self.by_color[color as usize] |= bit;
        self.by_piece[piece as usize] |= bit;
        self.board[sq as usize] = Some((color, piece));
        self.hash ^= piece_key(color, piece, sq);
    }

    /// The standard starting position.
    pub fn startpos() -> Position {
        Position::from_fen(START_FEN).expect("START_FEN is valid")
    }

    /// Parse a FEN string.
    /// Gotchas: the last two fields (halfmove/fullmove) may be MISSING in test
    /// positions, default them to 0 and 1. Return Err with a useful message on
    /// bad input instead of panicking. Fill bitboards AND the mailbox.
    pub fn from_fen(fen: &str) -> Result<Position, String> {
        let fields: Vec<&str> = fen.split_whitespace().collect();
        if fields.len() < 4 {
            return Err(format!(
                "expected at least 4 fields (placement, side, castling, en passant), got {}",
                fields.len()
            ));
        }
        if fields.len() > 6 {
            return Err(format!("expected at most 6 fields, got {}", fields.len()));
        }

        let mut pos = Position::empty();

        // 1. Piece placement. FEN lists rank 8 first, a-file first.
        let ranks: Vec<&str> = fields[0].split('/').collect();
        if ranks.len() != 8 {
            return Err(format!("expected 8 ranks in placement, got {}", ranks.len()));
        }
        for (i, rank_str) in ranks.iter().enumerate() {
            let rank = 7 - i as u8;
            let mut file = 0u8;
            for c in rank_str.chars() {
                if let Some(n) = c.to_digit(10) {
                    if !(1..=8).contains(&n) {
                        return Err(format!("bad empty-square count '{c}' in rank {}", rank + 1));
                    }
                    file += n as u8;
                } else if let Some((color, piece)) = piece_from_char(c) {
                    if file >= 8 {
                        return Err(format!("rank {} has more than 8 squares", rank + 1));
                    }
                    pos.put_piece(make_square(file, rank), color, piece);
                    file += 1;
                } else {
                    return Err(format!("unknown character '{c}' in placement"));
                }
                if file > 8 {
                    return Err(format!("rank {} has more than 8 squares", rank + 1));
                }
            }
            if file != 8 {
                return Err(format!("rank {} has {file} squares, expected 8", rank + 1));
            }
        }
        for color in [Color::White, Color::Black] {
            let kings = pos.by_color[color as usize] & pos.by_piece[Piece::King as usize];
            if kings.count_ones() != 1 {
                return Err(format!("{color:?} must have exactly one king"));
            }
        }

        // 2. Side to move.
        pos.side_to_move = match fields[1] {
            "w" => Color::White,
            "b" => Color::Black,
            other => return Err(format!("side to move must be 'w' or 'b', got '{other}'")),
        };

        // 3. Castling rights.
        if fields[2] != "-" {
            for c in fields[2].chars() {
                pos.castling |= match c {
                    'K' => CASTLE_WK,
                    'Q' => CASTLE_WQ,
                    'k' => CASTLE_BK,
                    'q' => CASTLE_BQ,
                    _ => return Err(format!("bad castling character '{c}'")),
                };
            }
        }

        // 4. En passant target.
        if fields[3] != "-" {
            let sq = square_from_str(fields[3])
                .ok_or_else(|| format!("bad en passant square '{}'", fields[3]))?;
            pos.ep_square = Some(sq);
        }

        // 5 and 6. Counters (optional).
        if let Some(s) = fields.get(4) {
            pos.halfmove = s.parse().map_err(|_| format!("bad halfmove clock '{s}'"))?;
        }
        if let Some(s) = fields.get(5) {
            pos.fullmove = s.parse().map_err(|_| format!("bad fullmove number '{s}'"))?;
        }
        pos.validate()?;
        pos.hash = hash_position(&pos);
        Ok(pos)
    }

    /// Reject positions that can't arise in a game and that move generation
    /// would crash on.
    fn validate(&self) -> Result<(), String> {
        let pawns = self.by_piece[Piece::Pawn as usize];
        if pawns & 0xFF00_0000_0000_00FF != 0 {
            return Err("pawn on the first or last rank".to_string());
        }
        let us = self.side_to_move;
        let them = us.opposite();
        if self.is_square_attacked(self.king_square(them), us) {
            return Err("the side that just moved is still in check".to_string());
        }
        if let Some(ep) = self.ep_square {
            // The pawn that just double-pushed stands one step past `ep`.
            let (rank, pawn_sq) = match us {
                Color::White => (5, ep.wrapping_sub(8)),
                Color::Black => (2, ep + 8),
            };
            if rank_of(ep) != rank || self.piece_at(pawn_sq) != Some((them, Piece::Pawn)) {
                return Err("en passant square doesn't follow a double push".to_string());
            }
        }
        Ok(())
    }

    /// Serialize back to FEN. Round-tripping `from_fen(x).to_fen()` is a great test.
    #[allow(clippy::wrong_self_convention)] // Position is Copy, but big to pass around.
    pub fn to_fen(&self) -> String {
        let mut out = String::new();
        for rank in (0..8u8).rev() {
            let mut empty = 0;
            for file in 0..8u8 {
                match self.board[make_square(file, rank) as usize] {
                    Some((color, piece)) => {
                        if empty > 0 {
                            out.push_str(&empty.to_string());
                            empty = 0;
                        }
                        out.push(piece_to_char(color, piece));
                    }
                    None => empty += 1,
                }
            }
            if empty > 0 {
                out.push_str(&empty.to_string());
            }
            if rank > 0 {
                out.push('/');
            }
        }

        out.push(' ');
        out.push(match self.side_to_move {
            Color::White => 'w',
            Color::Black => 'b',
        });

        out.push(' ');
        if self.castling == 0 {
            out.push('-');
        } else {
            for (bit, c) in [
                (CASTLE_WK, 'K'),
                (CASTLE_WQ, 'Q'),
                (CASTLE_BK, 'k'),
                (CASTLE_BQ, 'q'),
            ] {
                if self.castling & bit != 0 {
                    out.push(c);
                }
            }
        }

        out.push(' ');
        match self.ep_square {
            Some(sq) => out.push_str(&square_to_string(sq)),
            None => out.push('-'),
        }

        out.push_str(&format!(" {} {}", self.halfmove, self.fullmove));
        out
    }

    /// Piece (and its color) on `sq`, if any.
    pub fn piece_at(&self, sq: Square) -> Option<(Color, Piece)> {
        self.board[sq as usize]
    }

    /// All occupied squares (both colors).
    pub fn occupied(&self) -> Bitboard {
        self.by_color[0] | self.by_color[1]
    }

    /// Squares holding `color`'s pieces of type `piece`.
    pub fn pieces(&self, color: Color, piece: Piece) -> Bitboard {
        self.by_color[color as usize] & self.by_piece[piece as usize]
    }

    /// Square of `color`'s king. Gotcha: assumes exactly one king exists.
    pub fn king_square(&self, color: Color) -> Square {
        lsb(self.pieces(color, Piece::King))
    }

    /// Is `sq` attacked by any piece of `by`? Used for check detection, legality
    /// filtering and castling-through-check tests. Needs attacks.rs.
    ///
    /// Trick: instead of generating the enemy's moves, look outward FROM `sq` as if
    /// a piece of each type stood there. If that imaginary piece would "see" a real
    /// enemy piece of the same type, then that enemy piece attacks `sq` too. For
    /// pawns the colors flip: a `by` pawn attacks `sq` exactly when a pawn of the
    /// opposite color standing on `sq` would attack that pawn's square.
    pub fn is_square_attacked(&self, sq: Square, by: Color) -> bool {
        let occ = self.occupied();
        let queens = self.pieces(by, Piece::Queen);

        pawn_attacks(by.opposite(), sq) & self.pieces(by, Piece::Pawn) != 0
            || knight_attacks(sq) & self.pieces(by, Piece::Knight) != 0
            || king_attacks(sq) & self.pieces(by, Piece::King) != 0
            || bishop_attacks(sq, occ) & (self.pieces(by, Piece::Bishop) | queens) != 0
            || rook_attacks(sq, occ) & (self.pieces(by, Piece::Rook) | queens) != 0
    }

    /// All pieces of both colors that attack `sq` when `occ` are the occupied squares.
    /// Leaving a piece out of `occ` shows what stands behind it.
    pub fn attackers_to(&self, sq: Square, occ: Bitboard) -> Bitboard {
        let of = |piece: Piece| self.by_piece[piece as usize];
        let queens = of(Piece::Queen);

        pawn_attacks(Color::Black, sq) & self.pieces(Color::White, Piece::Pawn)
            | pawn_attacks(Color::White, sq) & self.pieces(Color::Black, Piece::Pawn)
            | knight_attacks(sq) & of(Piece::Knight)
            | king_attacks(sq) & of(Piece::King)
            | bishop_attacks(sq, occ) & (of(Piece::Bishop) | queens)
            | rook_attacks(sq, occ) & (of(Piece::Rook) | queens)
    }

    /// Does a cheaper enemy piece attack one of the side to move's pieces?
    /// (A pawn attacking any piece, a knight or bishop attacking a rook or
    /// queen, or a rook attacking a queen.)
    pub fn under_threat(&self) -> bool {
        let us = self.side_to_move;
        let them = us.opposite();
        let occ = self.occupied();
        let pawns = self.pieces(them, Piece::Pawn);
        let knights = self.pieces(them, Piece::Knight);
        let bishops = self.pieces(them, Piece::Bishop);
        let rooks = self.pieces(them, Piece::Rook);

        let queens = self.pieces(us, Piece::Queen);
        let majors = queens | self.pieces(us, Piece::Rook);
        let mut pieces = majors | self.pieces(us, Piece::Knight) | self.pieces(us, Piece::Bishop);
        while pieces != 0 {
            let sq = pop_lsb(&mut pieces);
            let bit = square_bb(sq);
            if pawn_attacks(us, sq) & pawns != 0
                || bit & majors != 0
                    && (knight_attacks(sq) & knights != 0 || bishop_attacks(sq, occ) & bishops != 0)
                || bit & queens != 0 && rook_attacks(sq, occ) & rooks != 0
            {
                return true;
            }
        }
        false
    }

    /// Is the side to move currently in check?
    pub fn in_check(&self) -> bool {
        let us = self.side_to_move;
        self.is_square_attacked(self.king_square(us), us.opposite())
    }

    /// Did the side that just moved leave its own king attacked? Then that move
    /// was illegal.
    pub fn mover_in_check(&self) -> bool {
        let mover = self.side_to_move.opposite();
        self.is_square_attacked(self.king_square(mover), self.side_to_move)
    }

    /// Return the position after playing `mv` (copy-make, no unmake).
    /// Must handle: captures, double pawn push (set ep_square only then),
    /// en passant (remove the pawn BEHIND the target square), castling (also
    /// move the rook), promotions, castling-rights updates (king/rook moves AND
    /// rook captured on its home square), halfmove/fullmove counters, side flip.
    /// Does NOT check legality; movegen filters that.
    pub fn make_move(&self, mv: &Move) -> Position {
        let mut p = *self;
        let us = self.side_to_move;
        let them = us.opposite();
        let (_, piece) = self.board[mv.from as usize].expect("make_move: no piece on from-square");

        // Capture (en passant removes the pawn behind the target square).
        if mv.is_en_passant() {
            let cap_sq = if us == Color::White { mv.to - 8 } else { mv.to + 8 };
            p.remove_piece(cap_sq);
        } else if mv.is_capture() {
            p.remove_piece(mv.to);
        }

        // Move the piece, promoting if needed.
        p.remove_piece(mv.from);
        p.put_piece(mv.to, us, mv.promotion.unwrap_or(piece));

        // Castling also moves the rook.
        if mv.is_castle() {
            let (rf, rt) = match mv.to {
                6 => (7, 5),
                2 => (0, 3),
                62 => (63, 61),
                _ => (56, 59),
            };
            p.remove_piece(rf);
            p.put_piece(rt, us, Piece::Rook);
        }

        // Castling rights: lost when anything touches a king/rook home square.
        p.castling &= !(castle_mask(mv.from) | castle_mask(mv.to));

        // En passant target only after a double push.
        p.ep_square = if mv.is_double_push() {
            Some(if us == Color::White { mv.from + 8 } else { mv.from - 8 })
        } else {
            None
        };

        p.halfmove = if piece == Piece::Pawn || mv.is_capture() { 0 } else { self.halfmove + 1 };
        if us == Color::Black {
            p.fullmove += 1;
        }
        p.side_to_move = them;
        // Pieces were hashed by put/remove above; now swap the old state bits.
        p.hash ^= side_key()
            ^ castling_key(self.castling)
            ^ castling_key(p.castling)
            ^ ep_key(self)
            ^ ep_key(&p);
        p
    }

    /// "Pass": the same position with the other side to move. Not a legal chess
    /// move; the search uses it for null-move pruning.
    pub fn make_null_move(&self) -> Position {
        let mut p = *self;
        p.side_to_move = self.side_to_move.opposite();
        p.ep_square = None;
        // Repetitions can't be counted across a pass.
        p.halfmove = 0;
        p.hash ^= side_key() ^ ep_key(self);
        p
    }

    /// Remove whatever stands on `sq` (must be occupied), keeping all views in sync.
    fn remove_piece(&mut self, sq: Square) {
        let (color, piece) = self.board[sq as usize].expect("remove_piece: empty square");
        let bit = square_bb(sq);
        self.by_color[color as usize] &= !bit;
        self.by_piece[piece as usize] &= !bit;
        self.board[sq as usize] = None;
        self.hash ^= piece_key(color, piece, sq);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bitboard::popcount;

    const KIWIPETE: &str = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
    const POS3: &str = "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1";
    const POS4: &str = "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1";
    const EP_FEN: &str = "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3";

    fn sq(s: &str) -> Square {
        square_from_str(s).unwrap()
    }

    #[test]
    fn startpos_fen_round_trip() {
        assert_eq!(Position::startpos().to_fen(), START_FEN);
    }

    #[test]
    fn fens_round_trip() {
        for fen in [KIWIPETE, POS3, POS4, EP_FEN, "4k3/8/8/8/8/8/8/4K3 b - - 37 90"] {
            assert_eq!(Position::from_fen(fen).unwrap().to_fen(), fen);
        }
    }

    #[test]
    fn missing_counters_default() {
        let p = Position::from_fen("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -")
            .unwrap();
        assert_eq!((p.halfmove, p.fullmove), (0, 1));
        let p = Position::from_fen("8/8/8/8/8/8/8/K6k w - - 5").unwrap();
        assert_eq!((p.halfmove, p.fullmove), (5, 1));
    }

    #[test]
    fn startpos_contents() {
        let p = Position::startpos();
        assert_eq!(popcount(p.occupied()), 32);
        assert_eq!(popcount(p.by_color[Color::White as usize]), 16);
        assert_eq!(popcount(p.pieces(Color::White, Piece::Pawn)), 8);
        assert_eq!(p.piece_at(sq("e1")), Some((Color::White, Piece::King)));
        assert_eq!(p.piece_at(sq("d8")), Some((Color::Black, Piece::Queen)));
        assert_eq!(p.piece_at(sq("e4")), None);
        assert_eq!(p.king_square(Color::White), sq("e1"));
        assert_eq!(p.king_square(Color::Black), sq("e8"));
        assert_eq!(p.castling, CASTLE_WK | CASTLE_WQ | CASTLE_BK | CASTLE_BQ);
        assert_eq!(p.ep_square, None);
    }

    #[test]
    fn bitboards_and_mailbox_agree() {
        for fen in [START_FEN, KIWIPETE, POS3, POS4] {
            let p = Position::from_fen(fen).unwrap();
            for s in 0..64u8 {
                let bit = square_bb(s);
                match p.piece_at(s) {
                    Some((c, pc)) => {
                        assert_ne!(p.by_color[c as usize] & bit, 0);
                        assert_ne!(p.by_piece[pc as usize] & bit, 0);
                    }
                    None => assert_eq!(p.occupied() & bit, 0),
                }
            }
        }
    }

    #[test]
    fn ep_and_side_parsed() {
        let p = Position::from_fen(EP_FEN).unwrap();
        assert_eq!(p.ep_square, Some(sq("f6")));
        assert_eq!(p.side_to_move, Color::White);
        assert_eq!(Position::from_fen("4k3/8/8/8/8/8/8/4K3 b - - 0 1").unwrap().side_to_move, Color::Black);
    }

    #[test]
    fn bad_fens_are_errors() {
        for bad in [
            "",
            "8/8/8/8/8/8/8 w - -",                      // 7 ranks
            "9/8/8/8/8/8/8/8 w - -",                    // bad digit
            "4k3/8/8/8/8/8/8/4K2 w - -",                // short rank
            "4k3/8/8/8/8/8/8/4K4 w - -",                // long rank
            "4k3/8/8/8/8/8/8/4X3 w - -",                // unknown piece
            "4k3/8/8/8/8/8/8/8 w - -",                  // no white king
            "4k3/8/8/8/8/8/8/KK6 w - -",                // two white kings
            "4k3/8/8/8/8/8/8/4K3 x - -",                // bad side
            "4k3/8/8/8/8/8/8/4K3 w Z -",                // bad castling
            "4k3/8/8/8/8/8/8/4K3 w - e9",               // bad ep
            "4k3/8/8/8/8/8/8/4K3 w - - abc 1",          // bad counter
            "4k3/8/8/8/8/8/8/4K3 w -",                  // too few fields
            "4k2P/8/8/8/8/8/8/4K3 w - -",               // pawn on the last rank
            "4k3/8/8/8/8/8/8/4RK2 w - -",               // Black in check, White to move
            "4k3/8/8/8/8/8/8/4K3 w - e6",               // ep with no pawn to take
        ] {
            assert!(Position::from_fen(bad).is_err(), "{bad:?} should be rejected");
        }
    }

    #[test]
    fn square_attacks_startpos() {
        let p = Position::startpos();
        // White attacks its own third rank (pawns, knights) but not the middle.
        assert!(p.is_square_attacked(sq("e3"), Color::White));
        assert!(p.is_square_attacked(sq("f3"), Color::White)); // knight g1 + pawns
        assert!(p.is_square_attacked(sq("b1"), Color::White)); // defended by rook a1
        assert!(!p.is_square_attacked(sq("e4"), Color::White));
        assert!(!p.is_square_attacked(sq("e5"), Color::White));
        assert!(p.is_square_attacked(sq("e6"), Color::Black));
        assert!(!p.is_square_attacked(sq("e3"), Color::Black));
    }

    #[test]
    fn slider_attacks_respect_blockers() {
        // White rook a1 with a white pawn on a3: it attacks a2, a3 but not a4.
        let p = Position::from_fen("4k3/8/8/8/8/P7/8/R3K3 w - - 0 1").unwrap();
        assert!(p.is_square_attacked(sq("a2"), Color::White));
        assert!(p.is_square_attacked(sq("a3"), Color::White));
        assert!(!p.is_square_attacked(sq("a4"), Color::White));
        assert!(p.is_square_attacked(sq("d1"), Color::White));
    }

    #[test]
    fn pawn_attack_direction_is_right() {
        // White pawn e4 attacks d5/f5, not d3/f3. Black pawn e5 attacks d4/f4, not d6/f6.
        let p = Position::from_fen("4k3/8/8/4p3/4P3/8/8/4K3 w - - 0 1").unwrap();
        assert!(p.is_square_attacked(sq("d5"), Color::White));
        assert!(p.is_square_attacked(sq("f5"), Color::White));
        assert!(!p.is_square_attacked(sq("d3"), Color::White));
        assert!(p.is_square_attacked(sq("d4"), Color::Black));
        assert!(!p.is_square_attacked(sq("d6"), Color::Black));
    }

    #[test]
    fn in_check_detection() {
        assert!(!Position::startpos().in_check());
        // Scholar's mate final position: Black king e8 checked by queen f7 (protected by bishop c4).
        let mate = Position::from_fen("r1bqkb1r/pppp1Qpp/2n2n2/4p3/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 0 4").unwrap();
        assert!(mate.in_check());
        // Knight check.
        let knight = Position::from_fen("4k3/8/2N5/8/8/8/8/4K3 b - - 0 1").unwrap();
        assert!(!knight.in_check()); // Nc6 does not attack e8
        let knight = Position::from_fen("4k3/8/3N4/8/8/8/8/4K3 b - - 0 1").unwrap();
        assert!(knight.in_check()); // Nd6 attacks e8
        let knight = Position::from_fen("4k3/8/5N2/8/8/8/8/4K3 b - - 0 1").unwrap();
        assert!(knight.in_check()); // Nf6 attacks e8
        // Position 4: Black's bishop b6 checks White's king g1 along the diagonal,
        // which is why that position only has 6 legal moves.
        assert!(Position::from_fen(POS4).unwrap().in_check());
        assert!(!Position::from_fen(KIWIPETE).unwrap().in_check());
        // Mirrored: black to move and in check from a pawn.
        let pawn = Position::from_fen("4k3/3P4/8/8/8/8/8/4K3 b - - 0 1").unwrap();
        assert!(pawn.in_check());
    }

    #[test]
    fn threats_come_from_cheaper_pieces() {
        let threat = |fen: &str| Position::from_fen(fen).unwrap().under_threat();
        assert!(!threat(START_FEN));
        // Pawn e5 attacks the knight on f6, but only Black has something to lose.
        assert!(threat("4k3/8/5n2/4P3/8/8/8/4K3 b - - 0 1"));
        assert!(!threat("4k3/8/5n2/4P3/8/8/8/4K3 w - - 0 1"));
        // Bishop b2 attacks the rook on d4, unless a pawn on c3 is in the way.
        assert!(threat("4k3/8/8/8/3r4/8/1B6/4K3 b - - 0 1"));
        assert!(!threat("4k3/8/8/8/3r4/2p5/1B6/4K3 b - - 0 1"));
        // A rook attacking a queen counts, a queen attacking a rook doesn't.
        assert!(threat("3qk3/8/8/8/8/8/8/3RK3 b - - 0 1"));
        assert!(!threat("3rk3/8/8/8/8/8/8/3QK3 b - - 0 1"));
    }
}
