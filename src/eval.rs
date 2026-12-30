//! The old hand-written evaluation: material plus piece-square tables (PeSTO),
//! tapered. The search now uses the network in nnue.rs; this one stays for
//! comparison (`d` prints both) and for `python/tune_eval.py`. The search does use
//! `lone_king_score`, in endings where the network makes no progress.
//!
//! Scores are centipawns from the point of view of the SIDE TO MOVE
//! (positive = good for the player about to move), as negamax requires.
//!
//! Every piece gets a middlegame (MG) and an endgame (EG) score that depends on
//! its square. The two totals are blended by how much material is left.
//! Table values: PeSTO's Evaluation Function, Chess Programming Wiki.

use crate::bitboard::{lsb, pop_lsb};
use crate::eval_params::{EG_TABLE, EG_VALUE, MG_TABLE, MG_VALUE};
use crate::position::Position;
use crate::types::{file_of, rank_of, Color, Piece};

/// How much each piece type counts toward "still a middlegame". Full board = 24.
const PHASE_WEIGHT: [i32; 6] = [0, 1, 1, 2, 4, 0];
const MAX_PHASE: i32 = 24;
/// Added to every ending `lone_king_score` knows. Keeps its scores near the network's.
const WON_ENDING: i32 = 500;

/// Evaluate `pos` from the side to move's view.
pub fn evaluate(pos: &Position) -> i32 {
    let mut mg = [0; 2];
    let mut eg = [0; 2];
    let mut phase = 0;
    let mut occ = pos.occupied();
    while occ != 0 {
        let sq = pop_lsb(&mut occ);
        let Some((color, piece)) = pos.piece_at(sq) else { continue };
        let (c, p) = (color as usize, piece as usize);
        // The tables start at a8 but our squares at a1, so White looks up
        // `sq ^ 56` (mirror the rank) and Black `sq`.
        let i = match color {
            Color::White => sq ^ 56,
            Color::Black => sq,
        } as usize;
        mg[c] += MG_VALUE[p] + MG_TABLE[p][i];
        eg[c] += EG_VALUE[p] + EG_TABLE[p][i];
        phase += PHASE_WEIGHT[p];
    }
    let us = pos.side_to_move as usize;
    let them = 1 - us;
    // Promotions can push the phase above 24, so clamp it.
    let phase = phase.min(MAX_PHASE);
    ((mg[us] - mg[them]) * phase + (eg[us] - eg[them]) * (MAX_PHASE - phase)) / MAX_PHASE
}

/// Score for an ending against a lone king, from the side to move's view, or None
/// if the network should judge it. The network has two problems here:
/// - It knows a simple ending is won but not how to make progress: with king and
///   queen against king its score changes by hundreds of centipawns for no good reason.
/// - It thinks some drawn endings are won (see `is_drawn`). Those score 0.
///
/// Mate needs the lone king at the edge and our own king close by, so both count.
pub fn lone_king_score(pos: &Position) -> Option<i32> {
    let us = pos.side_to_move;
    let them = us.opposite();
    let is_alone = |color: Color| pos.by_color[color as usize].count_ones() == 1;
    let (winner, sign) = if is_alone(them) {
        (us, 1)
    } else if is_alone(us) {
        (them, -1)
    } else {
        return None;
    };
    // The loser has only a king, so every other piece is the winner's.
    let count = |piece: Piece| pos.by_piece[piece as usize].count_ones() as i32;
    let (knights, bishops) = (count(Piece::Knight), count(Piece::Bishop));
    let (rooks, queens) = (count(Piece::Rook), count(Piece::Queen));
    if is_drawn(pos, winner) {
        return Some(0);
    }
    let can_mate = queens + rooks > 0 || (bishops > 0 && knights + bishops > 1);
    // With pawns left the network does know the way forward: promote one.
    if !can_mate || count(Piece::Pawn) > 0 {
        return None;
    }
    let material = knights * piece_value(Piece::Knight)
        + bishops * piece_value(Piece::Bishop)
        + rooks * piece_value(Piece::Rook)
        + queens * piece_value(Piece::Queen);

    let (hunter, prey) = (pos.king_square(winner), pos.king_square(winner.opposite()));
    // Steps from the four center squares: 0 on e4, 6 in a corner.
    let from_center = |x: u8| if x < 4 { 3 - x } else { x - 4 } as i32;
    let to_edge = from_center(file_of(prey)) + from_center(rank_of(prey));
    // Files plus ranks between the kings, at most 14.
    let apart = (file_of(hunter).abs_diff(file_of(prey)) + rank_of(hunter).abs_diff(rank_of(prey))) as i32;
    Some(sign * (WON_ENDING + material + 20 * to_edge + 10 * (14 - apart)))
}

/// Is this ending against a lone king a draw although `strong` has extra pieces?
/// - Two knights: they can't force mate.
/// - Bishop and edge pawn, when the bishop can't control the corner where the pawn
///   promotes and the lone king is on or next to that corner. It just stays there:
///   it can always step into the corner, and nothing can check it there.
///   `data/nnue/scripts/fortress.py` checks every such position.
fn is_drawn(pos: &Position, strong: Color) -> bool {
    let pieces = |piece: Piece| pos.pieces(strong, piece);
    // Both endings have exactly four pieces, the kings included.
    if pos.occupied().count_ones() != 4 {
        return false;
    }
    if pieces(Piece::Knight).count_ones() == 2 {
        return true;
    }
    let (bishop, pawn) = (pieces(Piece::Bishop), pieces(Piece::Pawn));
    if bishop == 0 || pawn == 0 {
        return false;
    }
    let file = file_of(lsb(pawn));
    if file != 0 && file != 7 {
        return false;
    }
    let rank = if strong == Color::White { 7 } else { 0 };
    let is_dark = |file: u8, rank: u8| (file + rank).is_multiple_of(2);
    let bishop = lsb(bishop);
    let king = pos.king_square(strong.opposite());
    is_dark(file_of(bishop), rank_of(bishop)) != is_dark(file, rank)
        && file_of(king).abs_diff(file) <= 1
        && rank_of(king).abs_diff(rank) <= 1
}

/// Simple material value in centipawns, used for ordering captures.
pub fn piece_value(piece: Piece) -> i32 {
    match piece {
        Piece::Pawn => 100,
        Piece::Knight => 320,
        Piece::Bishop => 330,
        Piece::Rook => 500,
        Piece::Queen => 900,
        Piece::King => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eval(fen: &str) -> i32 {
        evaluate(&Position::from_fen(fen).unwrap())
    }

    #[test]
    fn start_position_is_balanced() {
        assert_eq!(evaluate(&Position::startpos()), 0);
    }

    #[test]
    fn score_is_from_side_to_move() {
        let w = eval("4k3/8/8/8/8/8/8/R3K3 w - - 0 1");
        assert!(w > 400);
        assert_eq!(eval("4k3/8/8/8/8/8/8/R3K3 b - - 0 1"), -w);
    }

    /// Swapping colors and flipping the board must not change the score.
    #[test]
    fn colors_are_mirrored() {
        assert_eq!(
            eval("r3k3/pp3ppp/2n5/8/4P3/5N2/PPP2PPP/4K2R w Kq - 0 1"),
            eval("4k2r/ppp2ppp/5n2/4p3/8/2N5/PP3PPP/R3K3 b Qk - 0 1")
        );
    }

    #[test]
    fn knight_prefers_the_center() {
        assert!(eval("4k3/8/8/8/4N3/8/8/4K3 w - - 0 1") > eval("4k3/8/8/8/8/8/8/N3K3 w - - 0 1"));
    }

    fn lone_king(fen: &str) -> Option<i32> {
        lone_king_score(&Position::from_fen(fen).unwrap())
    }

    #[test]
    fn lone_king_belongs_at_the_edge_with_our_king_near() {
        let center = lone_king("8/8/8/4k3/8/8/8/KQ6 w - - 0 1");
        let edge = lone_king("4k3/8/8/8/8/8/8/KQ6 w - - 0 1");
        let edge_and_near = lone_king("4k3/8/4K3/8/8/8/8/1Q6 w - - 0 1");
        assert!(center < edge && edge < edge_and_near);
    }

    #[test]
    fn lone_king_score_is_from_side_to_move() {
        let w = lone_king("4k3/8/4K3/8/8/8/8/1R6 w - - 0 1").unwrap();
        assert!(w > 0);
        assert_eq!(lone_king("4k3/8/4K3/8/8/8/8/1R6 b - - 0 1"), Some(-w));
        assert_eq!(lone_king("1r6/8/8/8/8/4k3/8/4K3 b - - 0 1"), Some(w));
    }

    #[test]
    fn other_endings_are_left_to_the_network() {
        for fen in [
            "4k3/8/8/8/8/8/8/K7 w - - 0 1",      // bare kings
            "4k3/8/8/8/8/8/8/KB6 w - - 0 1",     // can't mate
            "4k3/8/8/8/8/8/P7/KQ6 w - - 0 1",    // pawns left
            "4k2r/8/8/8/8/8/8/KQ6 w - - 0 1",    // not a lone king
        ] {
            assert_eq!(lone_king(fen), None, "{fen}");
        }
    }

    #[test]
    fn drawn_endings_score_zero() {
        for fen in [
            "4k3/8/8/8/8/8/8/KNN5 w - - 0 1",   // two knights
            "4k3/8/8/8/8/8/8/KNN5 b - - 0 1",   // lone king to move
            "knn5/8/8/8/8/8/8/4K3 w - - 0 1",   // Black has the knights
            "7k/8/8/6KP/8/8/4B3/8 w - - 0 1",   // h8 is dark, the bishop light
            "8/6k1/8/6KP/8/8/4B3/8 b - - 0 1",  // next to the corner
            "1k6/8/8/PK6/8/8/3B4/8 w - - 0 1",  // a8 is light, the bishop dark
            "8/4b3/8/8/6kp/8/8/7K b - - 0 1",   // h1 is light, the bishop dark
            "8/3b4/8/8/pk6/8/1K6/8 b - - 0 1",  // a1 is dark, the bishop light
        ] {
            assert_eq!(lone_king(fen), Some(0), "{fen}");
        }
    }

    #[test]
    fn similar_won_endings_are_not_called_drawn() {
        for fen in [
            "7k/8/8/6KP/8/8/3B4/8 w - - 0 1",   // the bishop controls the corner
            "8/8/3k4/6KP/8/8/4B3/8 w - - 0 1",  // the king is too far away
            "7k/8/8/6KP/8/7P/4B3/8 w - - 0 1",  // not proven: two pawns
            "6k1/8/8/5KP1/8/8/4B3/8 w - - 0 1", // not an edge pawn
            "7k/8/8/6KP/8/8/4N3/8 w - - 0 1",   // a knight, not a bishop
            "k7/8/8/6KP/8/8/4B3/8 w - - 0 1",   // the wrong corner
        ] {
            assert_eq!(lone_king(fen), None, "{fen}");
        }
        // Three knights do win. So does a bishop with a knight.
        assert_eq!(lone_king("4k3/8/8/8/8/8/8/KNNN4 w - - 0 1"), None);
        assert!(lone_king("4k3/8/8/8/8/8/8/KBN5 w - - 0 1") > Some(0));
    }
}
