//! `chess-engine bench`: search a fixed set of positions to a fixed depth.
//!
//! The node total is a fingerprint of the search. A change that is only meant to
//! make the engine faster must leave it the same; nodes per second shows speed.

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use crate::position::{Position, START_FEN};
use crate::search::{search, Limits};
use crate::tt::TranspositionTable;

pub const DEFAULT_DEPTH: u32 = 7;

const POSITIONS: [&str; 12] = [
    // Openings.
    START_FEN,
    "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3",
    "rnbqkb1r/pp2pppp/3p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R b KQkq - 2 5",
    // Middlegames and tactics.
    "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
    "r4rk1/1pp1qppp/p1np1n2/2b1p1B1/2B1P1b1/P1NP1N2/1PP1QPPP/R4RK1 w - - 0 10",
    "rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8",
    "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
    "2rq1rk1/pp1bppbp/2np1np1/8/3NP3/1BN1BP2/PPPQ2PP/2KR3R b - - 8 11",
    // Endgames.
    "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
    "8/5pk1/6p1/8/3R4/6P1/r4PK1/8 w - - 0 40",
    "8/8/4k3/8/2P5/4K3/8/8 w - - 0 1",
    "6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1",
];

/// Search every position and return the total number of nodes.
pub fn run(depth: u32) -> u64 {
    let limits = Limits { depth: Some(depth), ..Limits::default() };
    let mut tt = TranspositionTable::new(16);
    let mut nodes = 0;
    for fen in POSITIONS {
        let pos = Position::from_fen(fen).expect("bench FENs are valid");
        // Each position starts from an empty table, so the count is repeatable.
        tt.clear();
        nodes += search(&pos, &[], limits, &mut tt, &AtomicBool::new(false), |_| {}).nodes;
    }
    nodes
}

/// Run the benchmark and print "<nodes> nodes <nps> nps".
pub fn bench(depth: u32) {
    let start = Instant::now();
    let nodes = run(depth);
    let ms = start.elapsed().as_millis() as u64;
    println!("{nodes} nodes {} nps", nodes * 1000 / ms.max(1));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_count_is_repeatable() {
        assert_eq!(run(3), run(3));
    }
}
