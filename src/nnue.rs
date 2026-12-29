//! NNUE: the evaluation is a small neural network (see docs/NNUE.md).
//!
//! 768 inputs (color x piece x square) -> 256 numbers from White's side and 256
//! from Black's (the "accumulator") -> one score. A move changes at most four
//! inputs, so the accumulator is updated instead of computed from scratch.
//! The last step has 8 sets of weights, chosen by how many pieces are left.
//! `python/train_nnue.py` makes the network file.

use std::sync::LazyLock;

use crate::bitboard::pop_lsb;
use crate::movegen::Move;
use crate::position::Position;
use crate::search::{MATE_BOUND, MAX_PLY};
use crate::types::{Color, Piece, Square};

const INPUTS: usize = 768;
const HIDDEN: usize = 256;
/// Sets of output weights: 2-5 pieces use the first, 30-32 the last.
const BUCKETS: usize = 8;
/// Weights are stored as whole numbers: the real value times QA (first layer)
/// or QB (output layer).
const QA: i32 = 255;
const QB: i32 = 64;
/// Centipawns per unit of network output.
const SCALE: i32 = 400;

struct Network {
    features: [[i16; HIDDEN]; INPUTS],
    feature_bias: [i16; HIDDEN],
    /// Per bucket: first the side to move's half, then the opponent's.
    output: [[[i16; HIDDEN]; 2]; BUCKETS],
    output_bias: [i16; BUCKETS],
}

/// The network file is built into the program and unpacked on first use.
static NETWORK: LazyLock<Box<Network>> = LazyLock::new(|| {
    let bytes = include_bytes!("net.nnue");
    assert_eq!(bytes.len(), 2 * (INPUTS * HIDDEN + HIDDEN + BUCKETS * (2 * HIDDEN + 1)), "wrong network size");
    let mut numbers = bytes.chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]));
    let mut net = Box::new(Network {
        features: [[0; HIDDEN]; INPUTS],
        feature_bias: [0; HIDDEN],
        output: [[[0; HIDDEN]; 2]; BUCKETS],
        output_bias: [0; BUCKETS],
    });
    let Network { features, feature_bias, output, output_bias } = &mut *net;
    let rows = features.iter_mut().chain([feature_bias]).chain(output.iter_mut().flatten());
    for (weight, number) in rows.flatten().chain(output_bias).zip(&mut numbers) {
        *weight = number;
    }
    net
});

/// The hidden numbers from White's side `[0]` and from Black's side `[1]`.
type Accumulator = [[i16; HIDDEN]; 2];

/// One input: a piece of some color on some square.
type Feature = (Color, Piece, Square);

/// Which of the 768 inputs `feature` is, seen from `side`. Each side sees its own
/// pieces first and the board from its own end, so Black looks up `sq ^ 56`.
fn input_index((color, piece, sq): Feature, side: Color) -> usize {
    let theirs = (color != side) as usize;
    let sq = if side == Color::White { sq } else { sq ^ 56 };
    theirs * 384 + piece as usize * 64 + sq as usize
}

/// Add up everything from scratch.
fn refresh(pos: &Position) -> Accumulator {
    let mut acc = [NETWORK.feature_bias; 2];
    let mut occ = pos.occupied();
    while occ != 0 {
        let sq = pop_lsb(&mut occ);
        let Some((color, piece)) = pos.piece_at(sq) else { continue };
        for side in [Color::White, Color::Black] {
            let weights = &NETWORK.features[input_index((color, piece, sq), side)];
            for (a, w) in acc[side as usize].iter_mut().zip(weights) {
                *a += w;
            }
        }
    }
    acc
}

/// Which set of output weights to use for `pos`.
fn bucket(pos: &Position) -> usize {
    (pos.occupied().count_ones() as usize - 2) / 4
}

/// The second half of the network: from accumulator to centipawns for the side to
/// move in `pos`.
fn output(acc: &Accumulator, pos: &Position) -> i32 {
    let (us, bucket) = (pos.side_to_move, bucket(pos));
    let mut sum = 0;
    for (side, weights) in [us, us.opposite()].into_iter().zip(&NETWORK.output[bucket]) {
        for (&a, &w) in acc[side as usize].iter().zip(weights) {
            let a = a.clamp(0, QA as i16);
            // a * w fits in an i16 because the trainer keeps w within +-127.
            sum += (a * w) as i32 * a as i32;
        }
    }
    let score = (sum / QA + NETWORK.output_bias[bucket] as i32) * SCALE / (QA * QB);
    // Leave the scores beyond this to real mates.
    score.clamp(-MATE_BOUND + 1, MATE_BOUND - 1)
}

/// Evaluate one position from scratch, from the side to move's view.
pub fn evaluate(pos: &Position) -> i32 {
    output(&refresh(pos), pos)
}

/// The accumulator of one position on the search path.
#[derive(Clone)]
struct Entry {
    acc: Accumulator,
    /// False until someone needs `acc`. Many positions are never evaluated.
    ready: bool,
    /// What the move leading here changed. Castling changes the most: 2 and 2.
    added: [Option<Feature>; 2],
    removed: [Option<Feature>; 2],
}

/// Accumulators for the line being searched, indexed by ply.
pub struct AccumulatorStack {
    entries: Vec<Entry>,
}

impl AccumulatorStack {
    pub fn new(root: &Position) -> AccumulatorStack {
        let empty =
            Entry { acc: [[0; HIDDEN]; 2], ready: false, added: [None; 2], removed: [None; 2] };
        let mut entries = vec![empty; MAX_PLY + 1];
        entries[0].acc = refresh(root);
        entries[0].ready = true;
        AccumulatorStack { entries }
    }

    /// Note that `mv` is about to be played in `pos`, which is at `ply`.
    pub fn push_move(&mut self, ply: usize, pos: &Position, mv: &Move) {
        let us = pos.side_to_move;
        let (_, piece) = pos.piece_at(mv.from).expect("push_move: no piece on from-square");
        let e = &mut self.entries[ply + 1];
        e.ready = false;
        e.added = [Some((us, mv.promotion.unwrap_or(piece), mv.to)), None];
        e.removed = [Some((us, piece, mv.from)), None];
        if mv.is_en_passant() {
            // The captured pawn stands beside us, one step behind `to`.
            e.removed[1] = Some((us.opposite(), Piece::Pawn, mv.to ^ 8));
        } else if mv.is_capture() {
            e.removed[1] = pos.piece_at(mv.to).map(|(color, piece)| (color, piece, mv.to));
        } else if mv.is_castle() {
            let (from, to) = if mv.to > mv.from { (mv.to + 1, mv.to - 1) } else { (mv.to - 2, mv.to + 1) };
            e.added[1] = Some((us, Piece::Rook, to));
            e.removed[1] = Some((us, Piece::Rook, from));
        }
    }

    /// Passing changes no pieces.
    pub fn push_null(&mut self, ply: usize) {
        let e = &mut self.entries[ply + 1];
        e.ready = false;
        e.added = [None; 2];
        e.removed = [None; 2];
    }

    /// Evaluate `pos`, which is at `ply`, from the side to move's view.
    pub fn evaluate(&mut self, ply: usize, pos: &Position) -> i32 {
        // Go back to the last accumulator we have (the root always is), then
        // catch up move by move.
        let mut from = ply;
        while !self.entries[from].ready {
            from -= 1;
        }
        for i in from + 1..=ply {
            let (before, after) = self.entries.split_at_mut(i);
            update(&before[i - 1].acc, &mut after[0]);
        }
        output(&self.entries[ply].acc, pos)
    }
}

/// Compute `e.acc` from its parent's accumulator.
fn update(parent: &Accumulator, e: &mut Entry) {
    for side in [Color::White, Color::Black] {
        let weights = |f: Feature| &NETWORK.features[input_index(f, side)];
        let (old, new) = (&parent[side as usize], &mut e.acc[side as usize]);
        // Written out per case so that each is a single pass over the numbers.
        match (e.added, e.removed) {
            ([Some(a), None], [Some(r), None]) => {
                let (a, r) = (weights(a), weights(r));
                for i in 0..HIDDEN {
                    new[i] = old[i] + a[i] - r[i];
                }
            }
            ([Some(a), None], [Some(r), Some(r2)]) => {
                let (a, r, r2) = (weights(a), weights(r), weights(r2));
                for i in 0..HIDDEN {
                    new[i] = old[i] + a[i] - r[i] - r2[i];
                }
            }
            ([Some(a), Some(a2)], [Some(r), Some(r2)]) => {
                let (a, a2, r, r2) = (weights(a), weights(a2), weights(r), weights(r2));
                for i in 0..HIDDEN {
                    new[i] = old[i] + a[i] + a2[i] - r[i] - r2[i];
                }
            }
            _ => *new = *old, // a pass
        }
    }
    e.ready = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::generate_legal;

    /// Walk the move tree. Updated accumulators must equal fresh ones, also when
    /// several moves are caught up at once.
    #[test]
    fn updates_match_refresh() {
        fn walk(stack: &mut AccumulatorStack, pos: &Position, ply: usize, depth: usize) {
            // Only look at some positions, so that the others stay behind.
            if depth == 0 || pos.hash % 3 == 0 {
                assert_eq!(stack.evaluate(ply, pos), evaluate(pos), "{}", pos.to_fen());
                assert!(stack.entries[ply].acc == refresh(pos), "{}", pos.to_fen());
            }
            if depth == 0 {
                return;
            }
            if !pos.in_check() {
                stack.push_null(ply);
                walk(stack, &pos.make_null_move(), ply + 1, depth - 1);
            }
            for mv in generate_legal(pos) {
                stack.push_move(ply, pos, &mv);
                walk(stack, &pos.make_move(&mv), ply + 1, depth - 1);
            }
        }
        // Castling, en passant, captures and promotions for both sides.
        for fen in [
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
            "rnbqkbnr/ppp1p1pp/8/3pPp2/8/8/PPPP1PPP/RNBQKBNR w KQkq f6 0 3",
            "r3k2r/8/8/8/3pP3/8/8/R3K2R b KQkq e3 0 1",
        ] {
            let pos = Position::from_fen(fen).unwrap();
            walk(&mut AccumulatorStack::new(&pos), &pos, 0, 2);
        }
    }

    /// Swapping colors and flipping the board must not change the score.
    #[test]
    fn colors_are_mirrored() {
        let eval = |fen| evaluate(&Position::from_fen(fen).unwrap());
        assert_eq!(
            eval("r3k3/pp3ppp/2n5/8/4P3/5N2/PPP2PPP/4K2R w Kq - 0 1"),
            eval("4k2r/ppp2ppp/5n2/4p3/8/2N5/PP3PPP/R3K3 b Qk - 0 1")
        );
    }

    #[test]
    fn bucket_depends_on_pieces_left() {
        let bucket_of = |fen| bucket(&Position::from_fen(fen).unwrap());
        assert_eq!(bucket_of("4k3/8/8/8/8/8/8/4K3 w - - 0 1"), 0); // 2 pieces
        assert_eq!(bucket_of("4k3/8/8/8/8/8/PPP5/4K3 w - - 0 1"), 0); // 5
        assert_eq!(bucket_of("4k3/8/8/8/8/8/PPPP4/4K3 w - - 0 1"), 1); // 6
        assert_eq!(bucket(&Position::startpos()), BUCKETS - 1); // 32
    }

    /// Larger output weights would overflow in `output`.
    #[test]
    fn output_weights_are_small() {
        assert!(NETWORK.output.iter().flatten().flatten().all(|w| w.abs() <= 127));
    }
}
