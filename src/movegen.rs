//! Move representation, pseudo-legal and legal move generation.
//!
//! Squares: a1 = 0 ... h8 = 63. Moves are printed in UCI long algebraic
//! notation ("e2e4", "e7e8q"); castling is the king's two-square move ("e1g1").

use crate::attacks::{bishop_attacks, king_attacks, knight_attacks, pawn_attacks, queen_attacks, rook_attacks};
use crate::bitboard::{pop_lsb, square_bb, Bitboard};
use crate::position::{Position, CASTLE_BK, CASTLE_BQ, CASTLE_WK, CASTLE_WQ};
use crate::types::{piece_to_char, rank_of, square_to_string, Color, Piece, Square};

/// Flag bits for `Move::flags`. Combine with `|`.
pub const FLAG_CAPTURE: u8 = 1; // includes en passant
pub const FLAG_DOUBLE_PUSH: u8 = 2;
pub const FLAG_EN_PASSANT: u8 = 4;
pub const FLAG_CASTLE: u8 = 8;

/// A move. Plain and `Copy`; feel free to repack into a u16/u32 later.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Move {
    pub from: Square,
    pub to: Square,
    /// Promotion piece (Knight/Bishop/Rook/Queen) if this is a promotion.
    pub promotion: Option<Piece>,
    /// Flag bits: FLAG_CAPTURE, FLAG_DOUBLE_PUSH, FLAG_EN_PASSANT, FLAG_CASTLE.
    pub flags: u8,
}

impl Move {
    fn new(from: Square, to: Square, flags: u8) -> Move {
        Move { from, to, promotion: None, flags }
    }

    pub fn is_capture(&self) -> bool {
        self.flags & FLAG_CAPTURE != 0
    }

    pub fn is_castle(&self) -> bool {
        self.flags & FLAG_CASTLE != 0
    }

    pub fn is_en_passant(&self) -> bool {
        self.flags & FLAG_EN_PASSANT != 0
    }

    pub fn is_double_push(&self) -> bool {
        self.flags & FLAG_DOUBLE_PUSH != 0
    }
}

const PROMOTION_PIECES: [Piece; 4] = [Piece::Queen, Piece::Rook, Piece::Bishop, Piece::Knight];

/// Push a pawn move, expanding into four moves if it lands on the last rank.
fn push_pawn_move(moves: &mut Vec<Move>, from: Square, to: Square, flags: u8, promo_rank: u8) {
    if rank_of(to) == promo_rank {
        for piece in PROMOTION_PIECES {
            moves.push(Move { from, to, promotion: Some(piece), flags });
        }
    } else {
        moves.push(Move::new(from, to, flags));
    }
}

/// A function giving the squares a piece on `Square` attacks, given the occupancy.
type AttackFn = fn(Square, Bitboard) -> Bitboard;

/// Generate all pseudo-legal moves for the side to move: moves that obey piece
/// movement rules but may leave the own king in check.
/// Includes castling (only if rights exist, squares between are empty, and the
/// king does not start on / pass through / land on an attacked square),
/// en passant, and all four promotion choices.
pub fn generate_pseudo_legal(pos: &Position) -> Vec<Move> {
    generate::<false>(pos)
}

/// The shared generator. `CAPTURES_ONLY` is a compile-time switch: the compiler
/// builds two separate versions of this function, so testing it costs nothing.
/// When true, only captures and promotions to a queen are generated.
fn generate<const CAPTURES_ONLY: bool>(pos: &Position) -> Vec<Move> {
    let mut moves = Vec::with_capacity(64);
    let us = pos.side_to_move;
    let them = us.opposite();
    let own = pos.by_color[us as usize];
    let enemy = pos.by_color[them as usize];
    let occ = pos.occupied();

    // ---- Pawns ----
    // White moves up the board (+8), Black down (-8).
    let (push, start_rank, promo_rank): (i8, u8, u8) = match us {
        Color::White => (8, 1, 7),
        Color::Black => (-8, 6, 0),
    };
    let mut pawns = pos.pieces(us, Piece::Pawn);
    while pawns != 0 {
        let from = pop_lsb(&mut pawns);

        // Pushes. A pawn can never be on the last rank, so from + push is on the board.
        let one = (from as i8 + push) as Square;
        if CAPTURES_ONLY {
            if rank_of(one) == promo_rank && occ & square_bb(one) == 0 {
                moves.push(Move { from, to: one, promotion: Some(Piece::Queen), flags: 0 });
            }
        } else if occ & square_bb(one) == 0 {
            push_pawn_move(&mut moves, from, one, 0, promo_rank);
            if rank_of(from) == start_rank {
                let two = (one as i8 + push) as Square;
                if occ & square_bb(two) == 0 {
                    moves.push(Move::new(from, two, FLAG_DOUBLE_PUSH));
                }
            }
        }

        // Captures.
        let attacks = pawn_attacks(us, from);
        let mut targets = attacks & enemy;
        while targets != 0 {
            let to = pop_lsb(&mut targets);
            push_pawn_move(&mut moves, from, to, FLAG_CAPTURE, promo_rank);
        }

        // En passant: the target square is empty, so it is NOT in `enemy`.
        if let Some(ep) = pos.ep_square {
            if attacks & square_bb(ep) != 0 {
                moves.push(Move::new(from, ep, FLAG_CAPTURE | FLAG_EN_PASSANT));
            }
        }
    }

    // ---- Knights, bishops, rooks, queens ----
    // Each piece attacks a set of squares; we may move to any that don't hold our own piece.
    let allowed = if CAPTURES_ONLY { enemy } else { !own };
    let pieces: [(Piece, AttackFn); 4] = [
        (Piece::Knight, |sq, _| knight_attacks(sq)),
        (Piece::Bishop, bishop_attacks),
        (Piece::Rook, rook_attacks),
        (Piece::Queen, queen_attacks),
    ];
    for (piece, attacks_of) in pieces {
        let mut bb = pos.pieces(us, piece);
        while bb != 0 {
            let from = pop_lsb(&mut bb);
            push_targets(&mut moves, from, attacks_of(from, occ) & allowed, enemy);
        }
    }

    // ---- King ----
    let king_sq = pos.king_square(us);
    push_targets(&mut moves, king_sq, king_attacks(king_sq) & allowed, enemy);
    if CAPTURES_ONLY {
        return moves;
    }

    // ---- Castling ----
    // Rank offsets: `base` is a1 for White, a8 for Black, so base + 4 is the king's home
    // square (e1/e8), base + 7 and base are the rook homes (h1/h8 and a1/a8).
    // Rules: rights bit set, our rook still there, squares between king and rook empty,
    // and the king may not start on, cross, or land on an attacked square.
    let base: Square = if us == Color::White { 0 } else { 56 };
    let (ks_right, qs_right) = match us {
        Color::White => (CASTLE_WK, CASTLE_WQ),
        Color::Black => (CASTLE_BK, CASTLE_BQ),
    };
    let king_home = base + 4;
    if king_sq == king_home && !pos.is_square_attacked(king_home, them) {
        let own_rook = Some((us, Piece::Rook));
        // Kingside: f and g files empty, king passes f and lands on g.
        if pos.castling & ks_right != 0
            && pos.piece_at(base + 7) == own_rook
            && occ & (square_bb(base + 5) | square_bb(base + 6)) == 0
            && !pos.is_square_attacked(base + 5, them)
            && !pos.is_square_attacked(base + 6, them)
        {
            moves.push(Move::new(king_home, base + 6, FLAG_CASTLE));
        }
        // Queenside: b, c and d files empty (the rook crosses b), king passes d and lands on c.
        if pos.castling & qs_right != 0
            && pos.piece_at(base) == own_rook
            && occ & (square_bb(base + 1) | square_bb(base + 2) | square_bb(base + 3)) == 0
            && !pos.is_square_attacked(base + 3, them)
            && !pos.is_square_attacked(base + 2, them)
        {
            moves.push(Move::new(king_home, base + 2, FLAG_CASTLE));
        }
    }

    moves
}

/// Add one move per set bit in `targets`, flagging captures (target holds an enemy piece).
fn push_targets(moves: &mut Vec<Move>, from: Square, mut targets: Bitboard, enemy: Bitboard) {
    while targets != 0 {
        let to = pop_lsb(&mut targets);
        let flags = if enemy & square_bb(to) != 0 { FLAG_CAPTURE } else { 0 };
        moves.push(Move::new(from, to, flags));
    }
}

/// Generate fully legal moves: pseudo-legal moves filtered by making each move
/// and rejecting those that leave the mover's king attacked.
/// Gotcha: en passant can expose a discovered check along the rank, so do not
/// special-case it away; the make-and-test filter handles it correctly.
pub fn generate_legal(pos: &Position) -> Vec<Move> {
    let mut moves = generate_pseudo_legal(pos);
    remove_illegal(pos, &mut moves);
    moves
}

/// Only the legal captures and queen promotions, for quiescence search.
pub fn generate_legal_captures(pos: &Position) -> Vec<Move> {
    let mut moves = generate::<true>(pos);
    remove_illegal(pos, &mut moves);
    moves
}

/// Drop the moves that leave the mover's own king attacked.
fn remove_illegal(pos: &Position, moves: &mut Vec<Move>) {
    let us = pos.side_to_move;
    moves.retain(|mv| {
        let next = pos.make_move(mv);
        !next.is_square_attacked(next.king_square(us), us.opposite())
    });
}

/// Format a move as UCI text, e.g. "e2e4" or "a7a8q" (promotion piece lowercase).
pub fn move_to_uci(mv: &Move) -> String {
    let mut s = format!("{}{}", square_to_string(mv.from), square_to_string(mv.to));
    if let Some(p) = mv.promotion {
        s.push(piece_to_char(Color::Black, p)); // Black's chars are lowercase
    }
    s
}

/// Parse UCI move text by matching it against `generate_legal(pos)`, so flags
/// (capture, castle, en passant...) come out right. None if no legal move matches.
pub fn parse_uci_move(pos: &Position, text: &str) -> Option<Move> {
    let text = text.trim();
    generate_legal(pos).into_iter().find(|mv| move_to_uci(mv) == text)
}

#[cfg(test)]
mod tests {

    use crate::position::Position as P;

    fn play(fen: &str, mv: &str) -> P {
        let pos = P::from_fen(fen).unwrap();
        let m = parse_uci_move(&pos, mv).unwrap_or_else(|| panic!("illegal {mv}"));
        pos.make_move(&m)
    }

    #[test]
    fn castling_moves_rook_and_strips_rights() {
        let p = play("r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1", "e1g1");
        assert_eq!(p.to_fen(), "r3k2r/8/8/8/8/8/8/R4RK1 b kq - 1 1");
        let p = play("r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1", "e8c8");
        assert_eq!(p.to_fen(), "2kr3r/8/8/8/8/8/8/R3K2R w KQ - 1 2");
    }

    #[test]
    fn rook_capture_strips_rights() {
        let p = play("r3k2r/8/8/8/8/8/6b1/R3K2R b KQkq - 0 1", "g2h1");
        assert_eq!(p.castling & crate::position::CASTLE_WK, 0);
        assert_ne!(p.castling & crate::position::CASTLE_WQ, 0);
    }

    #[test]
    fn en_passant_removes_right_pawn() {
        let p = play("rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3", "e5f6");
        assert!(p.board[37].is_none()); // f5 pawn gone
        assert!(p.ep_square.is_none());
    }

    #[test]
    fn en_passant_discovered_check_rejected() {
        // Capturing exd6 e.p. would expose the white king on a5 to the rook on h5.
        let pos = P::from_fen("8/8/8/KPpr3k/8/8/8/8 w - c6 0 1").unwrap();
        assert!(parse_uci_move(&pos, "b5c6").is_none());
    }

    #[test]
    fn parse_flags_and_promotion() {
        let pos = P::from_fen("4k2r/P7/8/8/8/8/8/R3K2R w KQk - 0 1").unwrap();
        assert!(parse_uci_move(&pos, "e1g1").unwrap().is_castle());
        let m = parse_uci_move(&pos, "a7a8q").unwrap();
        assert_eq!(m.promotion, Some(Piece::Queen));
        assert!(parse_uci_move(&pos, "e1e5").is_none());
    }
    use super::*;
    use crate::position::START_FEN;

    fn uci_set(fen: &str) -> Vec<String> {
        let pos = Position::from_fen(fen).unwrap();
        let mut v: Vec<String> = generate_pseudo_legal(&pos).iter().map(move_to_uci).collect();
        v.sort();
        v
    }

    fn find(fen: &str, uci: &str) -> Move {
        let pos = Position::from_fen(fen).unwrap();
        *generate_pseudo_legal(&pos)
            .iter()
            .find(|m| move_to_uci(m) == uci)
            .unwrap_or_else(|| panic!("{uci} not generated for {fen}"))
    }

    #[test]
    fn startpos_has_20_moves() {
        assert_eq!(uci_set(START_FEN).len(), 20);
    }

    #[test]
    fn startpos_moves_exact() {
        let mut expected: Vec<String> = Vec::new();
        for f in "abcdefgh".chars() {
            expected.push(format!("{f}2{f}3"));
            expected.push(format!("{f}2{f}4"));
        }
        for m in ["b1a3", "b1c3", "g1f3", "g1h3"] {
            expected.push(m.to_string());
        }
        expected.sort();
        assert_eq!(uci_set(START_FEN), expected);
    }

    #[test]
    fn uci_formatting() {
        let m = Move { from: 52, to: 60, promotion: Some(Piece::Queen), flags: 0 };
        assert_eq!(move_to_uci(&m), "e7e8q");
        let m = Move { from: 12, to: 28, promotion: None, flags: FLAG_DOUBLE_PUSH };
        assert_eq!(move_to_uci(&m), "e2e4");
    }

    #[test]
    fn flags_are_set() {
        let k = "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1";
        assert!(find(k, "e1g1").is_castle());
        assert!(find(k, "e1c1").is_castle());
        assert!(find(k, "e2a6").is_capture()); // bishop takes bishop
        assert!(!find(k, "e2d1").is_capture());
        assert!(find(k, "a2a4").is_double_push());
        assert!(!find(k, "a2a3").is_double_push());

        let ep = "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3";
        let m = find(ep, "e5f6");
        assert!(m.is_en_passant() && m.is_capture());
        // The pawn on e5 can push, and with no ep square on d6 it must not "capture" there.
        assert!(!find(ep, "e5e6").is_capture());
        let pos = Position::from_fen(ep).unwrap();
        assert!(!generate_pseudo_legal(&pos).iter().any(|m| move_to_uci(m) == "e5d6"));
    }

    #[test]
    fn promotions_expand_to_four() {
        let fen = "4k3/P7/8/8/8/8/8/4K3 w - - 0 1";
        let moves = uci_set(fen);
        for m in ["a7a8q", "a7a8r", "a7a8b", "a7a8n"] {
            assert!(moves.contains(&m.to_string()), "missing {m}");
        }
        assert!(!moves.contains(&"a7a8".to_string()));
    }

    #[test]
    fn capture_promotions() {
        let fen = "1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1";
        let moves = uci_set(fen);
        for m in ["a7b8q", "a7b8r", "a7b8b", "a7b8n", "a7a8q"] {
            assert!(moves.contains(&m.to_string()), "missing {m}");
        }
        assert!(find(fen, "a7b8q").is_capture());
    }

    #[test]
    fn no_castling_through_or_out_of_check() {
        // Rook on f2 attacks f1: no kingside castling, queenside is fine.
        let m = uci_set("r3k2r/8/8/8/8/8/5r2/R3K2R w KQkq - 0 1");
        assert!(!m.contains(&"e1g1".to_string()) && m.contains(&"e1c1".to_string()));
        // In check from e4: no castling at all.
        let m = uci_set("r3k2r/8/8/8/4r3/8/8/R3K2R w KQkq - 0 1");
        assert!(!m.contains(&"e1g1".to_string()) && !m.contains(&"e1c1".to_string()));
        // b1 attacked only: queenside castling is still allowed.
        let m = uci_set("r3k2r/8/8/8/8/8/1r6/R3K2R w KQkq - 0 1");
        assert!(m.contains(&"e1c1".to_string()));
    }

    #[test]
    fn no_castling_without_rights_or_with_blockers() {
        let m = uci_set("r3k2r/8/8/8/8/8/8/R3K2R w - - 0 1");
        assert!(!m.contains(&"e1g1".to_string()) && !m.contains(&"e1c1".to_string()));
        let m = uci_set("r3k2r/8/8/8/8/8/8/RN2K1NR w KQkq - 0 1");
        assert!(!m.contains(&"e1g1".to_string()) && !m.contains(&"e1c1".to_string()));
    }

    #[test]
    fn black_castling() {
        let m = uci_set("r3k2r/8/8/8/8/8/8/R3K2R b KQkq - 0 1");
        assert!(m.contains(&"e8g8".to_string()) && m.contains(&"e8c8".to_string()));
    }

    #[test]
    fn black_pawns_move_down() {
        let m = uci_set("4k3/4p3/8/8/8/8/8/4K3 b - - 0 1");
        assert!(m.contains(&"e7e6".to_string()) && m.contains(&"e7e5".to_string()));
        assert!(!m.contains(&"e7e8".to_string()));
    }

    #[test]
    fn blocked_pawn_has_no_pushes() {
        let m = uci_set("4k3/8/8/8/4n3/4P3/8/4K3 w - - 0 1");
        assert!(!m.iter().any(|s| s.starts_with("e3e")));
    }

    /// Must give the same moves in the same order as filtering the full list.
    #[test]
    fn captures_match_filtered_legal_moves() {
        let check = |pos: &Position| {
            let mut expected = generate_legal(pos);
            expected.retain(|m| m.is_capture() || m.promotion == Some(Piece::Queen));
            assert_eq!(generate_legal_captures(pos), expected, "mismatch for {}", pos.to_fen());
        };
        let data = include_str!("../tests/data/pseudo_legal.txt");
        for line in data.lines().filter(|l| !l.trim().is_empty()) {
            let pos = Position::from_fen(line.split_once(" ; ").unwrap().0).unwrap();
            check(&pos);
            // Also every position two moves on, for en passant, checks and promotions.
            for mv in generate_legal(&pos) {
                let next = pos.make_move(&mv);
                check(&next);
                for reply in generate_legal(&next) {
                    check(&next.make_move(&reply));
                }
            }
        }
    }

    /// Compare against python-chess, which generated tests/data/pseudo_legal.txt
    /// (see python/gen_movegen_data.py). One line per position: "<fen> ; <moves...>".
    #[test]
    fn matches_python_chess_pseudo_legal() {
        let data = include_str!("../tests/data/pseudo_legal.txt");
        let mut checked = 0;
        for line in data.lines().filter(|l| !l.trim().is_empty()) {
            let (fen, moves) = line.split_once(" ; ").expect("bad data line");
            let mut expected: Vec<String> = moves.split_whitespace().map(String::from).collect();
            expected.sort();
            assert_eq!(uci_set(fen), expected, "mismatch for {fen}");
            checked += 1;
        }
        assert!(checked >= 10, "expected a decent set of positions, got {checked}");
    }
}
