//! Static evaluation: material plus piece-square tables (PeSTO), tapered.
//!
//! Scores are centipawns from the point of view of the SIDE TO MOVE
//! (positive = good for the player about to move), as negamax requires.
//!
//! Every piece gets a middlegame (MG) and an endgame (EG) score that depends on
//! its square. The two totals are blended by how much material is left.
//! Table values: PeSTO's Evaluation Function, Chess Programming Wiki.

use crate::eval_params::{EG_TABLE, EG_VALUE, MG_TABLE, MG_VALUE};
use crate::position::Position;
use crate::types::{Color, Piece, Square};

/// How much each piece type counts toward "still a middlegame". Full board = 24.
const PHASE_WEIGHT: [i32; 6] = [0, 1, 1, 2, 4, 0];
const MAX_PHASE: i32 = 24;

/// What one piece on one square adds to the evaluation, from White's view
/// (so black pieces count negative). Also used for the sum over all pieces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PieceScore {
    mg: i32,
    eg: i32,
    phase: i32,
}

impl PieceScore {
    pub const ZERO: PieceScore = PieceScore { mg: 0, eg: 0, phase: 0 };

    pub fn add(&mut self, other: &PieceScore) {
        self.mg += other.mg;
        self.eg += other.eg;
        self.phase += other.phase;
    }

    pub fn subtract(&mut self, other: &PieceScore) {
        self.mg -= other.mg;
        self.eg -= other.eg;
        self.phase -= other.phase;
    }
}

/// Every `PieceScore`, indexed by [color][piece][square]. Built at compile time.
static PIECE_SCORES: [[[PieceScore; 64]; 6]; 2] = build_piece_scores();

// `const fn` can't use `for` loops yet, hence the `while`s.
const fn build_piece_scores() -> [[[PieceScore; 64]; 6]; 2] {
    let mut scores = [[[PieceScore::ZERO; 64]; 6]; 2];
    let mut p = 0;
    while p < 6 {
        let mut sq = 0;
        while sq < 64 {
            // The tables start at a8 but our squares at a1, so White looks up
            // `sq ^ 56` (mirror the rank) and Black `sq`.
            scores[Color::White as usize][p][sq] = PieceScore {
                mg: MG_VALUE[p] + MG_TABLE[p][sq ^ 56],
                eg: EG_VALUE[p] + EG_TABLE[p][sq ^ 56],
                phase: PHASE_WEIGHT[p],
            };
            scores[Color::Black as usize][p][sq] = PieceScore {
                mg: -(MG_VALUE[p] + MG_TABLE[p][sq]),
                eg: -(EG_VALUE[p] + EG_TABLE[p][sq]),
                phase: PHASE_WEIGHT[p],
            };
            sq += 1;
        }
        p += 1;
    }
    scores
}

pub fn piece_score(color: Color, piece: Piece, sq: Square) -> &'static PieceScore {
    &PIECE_SCORES[color as usize][piece as usize][sq as usize]
}

/// Evaluate `pos` from the side to move's view. The sum over all pieces is
/// already in `pos.score`: `make_move` updates it for the pieces that moved.
pub fn evaluate(pos: &Position) -> i32 {
    let PieceScore { mg, eg, phase } = pos.score;
    // Promotions can push the phase above 24, so clamp it.
    let phase = phase.min(MAX_PHASE);
    let white = (mg * phase + eg * (MAX_PHASE - phase)) / MAX_PHASE;
    match pos.side_to_move {
        Color::White => white,
        Color::Black => -white,
    }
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
    use crate::movegen::generate_legal;

    /// The running sum must equal adding up every piece from scratch.
    #[test]
    fn running_score_matches_recount() {
        fn check(pos: &Position, depth: u32) {
            let mut sum = PieceScore::ZERO;
            for sq in 0..64 {
                if let Some((color, piece)) = pos.piece_at(sq) {
                    sum.add(piece_score(color, piece, sq));
                }
            }
            assert_eq!(pos.score, sum, "wrong for {}", pos.to_fen());
            if depth > 0 {
                for mv in generate_legal(pos) {
                    check(&pos.make_move(&mv), depth - 1);
                }
            }
        }
        // Castling, en passant, captures and promotions for both sides.
        for fen in [
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
        ] {
            check(&Position::from_fen(fen).unwrap(), 2);
        }
    }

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
}
