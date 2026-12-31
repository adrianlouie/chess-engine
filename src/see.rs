//! Static exchange evaluation (SEE): who comes out ahead if both sides keep
//! capturing on one square?
//!
//! Example: a queen takes a pawn that another pawn defends. We win 100, then lose
//! 900, so the exchange is worth -800. No search needed.

use crate::bitboard::{lsb, square_bb};
use crate::eval::piece_value;
use crate::movegen::Move;
use crate::position::Position;
use crate::types::{Piece, Square};

/// Cheapest first: that is the order in which pieces should recapture.
const CHEAPEST_FIRST: [Piece; 6] =
    [Piece::Pawn, Piece::Knight, Piece::Bishop, Piece::Rook, Piece::Queen, Piece::King];

/// Does the capture (or promotion) `mv` lose material?
pub fn loses_material(pos: &Position, mv: &Move) -> bool {
    // Taking something worth at least as much as the piece we take with can't
    // lose, even if we are taken back. This settles most captures cheaply.
    let value_on = |sq: Square| pos.piece_at(sq).map_or(0, |(_, p)| piece_value(p));
    if mv.promotion.is_none() && value_on(mv.to) >= value_on(mv.from) {
        return false;
    }
    see(pos, mv) < 0
}

/// Material won (or lost, if negative) by `mv` and the captures that follow on the
/// same square, in centipawns. Either side may stop when going on would cost more.
/// Pins are ignored, so now and then the answer is wrong.
pub fn see(pos: &Position, mv: &Move) -> i32 {
    let mut side = pos.side_to_move;
    let mut occ = pos.occupied() & !square_bb(mv.from);
    let Some((_, mut standing)) = pos.piece_at(mv.from) else { return 0 };

    // gains[i] is what the side making capture i is ahead by, if it ends there.
    let mut gains = [0; 32];
    gains[0] = if mv.is_en_passant() {
        occ &= !square_bb(mv.to ^ 8); // the captured pawn stands beside us
        piece_value(Piece::Pawn)
    } else {
        pos.piece_at(mv.to).map_or(0, |(_, p)| piece_value(p))
    };
    if let Some(promoted) = mv.promotion {
        gains[0] += piece_value(promoted) - piece_value(Piece::Pawn);
        standing = promoted;
    }

    let mut last = 0;
    while last + 1 < gains.len() {
        side = side.opposite();
        // Looked up again each time: a piece that captured may have opened a line
        // for the rook, bishop or queen behind it.
        let attackers = pos.attackers_to(mv.to, occ) & occ;
        let ours = attackers & pos.by_color[side as usize];
        let next = CHEAPEST_FIRST.into_iter().find(|&p| ours & pos.by_piece[p as usize] != 0);
        let Some(piece) = next else { break };
        // A king can't take a piece that is still defended.
        if piece == Piece::King && attackers != ours {
            break;
        }
        last += 1;
        gains[last] = piece_value(standing) - gains[last - 1];
        standing = piece;
        occ &= !square_bb(lsb(ours & pos.by_piece[piece as usize]));
    }
    // Walk back: at every step the side to capture may also decline.
    while last > 0 {
        gains[last - 1] = -(-gains[last - 1]).max(gains[last]);
        last -= 1;
    }
    gains[0]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::parse_uci_move;

    fn check(fen: &str, uci: &str, expected: i32) {
        let pos = Position::from_fen(fen).unwrap();
        let mv = parse_uci_move(&pos, uci).unwrap();
        assert_eq!(see(&pos, &mv), expected, "{uci} in {fen}");
        assert_eq!(loses_material(&pos, &mv), expected < 0, "{uci} in {fen}");
    }

    #[test]
    fn simple_exchanges() {
        check("4k3/8/8/3p4/8/8/8/3QK3 w - - 0 1", "d1d5", 100); // free pawn
        check("4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1", "d1d5", -800); // defended pawn
        check("4k3/8/4p3/3q4/8/8/8/3RK3 w - - 0 1", "d1d5", 400); // rook for a queen
        check("4k3/8/2p5/3n4/8/4B3/8/3RK3 w - - 0 1", "d1d5", -180); // rook for a knight
    }

    /// Two well-known examples from the Chess Programming Wiki.
    #[test]
    fn long_exchanges() {
        check("1k1r4/1pp4p/p7/4p3/8/P5P1/1PP4P/2K1R3 w - - 0 1", "e1e5", 100);
        check("1k1r3q/1ppn3p/p4b2/4p3/8/P2N2P1/1PP1R1BP/2K1Q3 w - - 0 1", "d3e5", -220);
    }

    #[test]
    fn pieces_behind_join_in() {
        // The second rook backs up the first: rook takes pawn, rook takes, rook takes.
        check("3rk3/8/8/3p4/8/8/3R4/3RK3 w - - 0 1", "d2d5", 100);
        check("3rk3/8/8/3p4/8/8/3R4/4K3 w - - 0 1", "d2d5", -400);
    }

    #[test]
    fn a_king_cannot_take_a_defended_piece() {
        check("8/8/4k3/3p4/8/8/3R4/3RK3 w - - 0 1", "d2d5", 100);
        check("8/8/4k3/3p4/8/8/3R4/4K3 w - - 0 1", "d2d5", -400);
    }

    #[test]
    fn en_passant_and_promotion() {
        check("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2", "e5d6", 100);
        check("4k3/2p5/8/3pP3/8/8/8/4K3 w - d6 0 2", "e5d6", 0); // taken back
        check("8/P6k/8/8/8/8/8/4K3 w - - 0 1", "a7a8q", 800);
        check("7r/P6k/8/8/8/8/8/4K3 w - - 0 1", "a7a8q", -100); // the new queen is lost
    }
}
