//! Search: negamax with alpha-beta, iterative deepening, quiescence.
//!
//! Scores are centipawns from the side to move's view.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::eval::{evaluate, piece_value};
use crate::movegen::{generate_legal, Move};
use crate::position::Position;
use crate::types::Piece;

pub const INFINITY: i32 = 32000;
pub const MATE: i32 = 31000;
/// Any score beyond this (either sign) means a forced mate.
pub const MATE_BOUND: i32 = MATE - 1000;
pub const MAX_PLY: usize = 128;

/// When to stop searching. `None` means "no limit of this kind".
#[derive(Clone, Copy, Debug, Default)]
pub struct Limits {
    pub depth: Option<u32>,
    pub nodes: Option<u64>,
    /// Don't start a new iteration after this much time.
    pub soft_time: Option<Duration>,
    /// Abort in the middle of an iteration after this much time.
    pub hard_time: Option<Duration>,
}

/// Result of a search, also reported after every completed depth.
#[derive(Clone, Debug)]
pub struct SearchResult {
    pub best_move: Option<Move>,
    pub score: i32,
    pub depth: u32,
    pub nodes: u64,
    pub time: Duration,
    /// The principal variation: the line both sides are expected to play.
    pub pv: Vec<Move>,
}

struct Searcher<'a> {
    limits: Limits,
    stop: &'a AtomicBool,
    start: Instant,
    nodes: u64,
    /// Depth 1 must finish so there is always a move to play.
    can_abort: bool,
    aborted: bool,
    /// The previous depth's best move, tried first at the root.
    root_first: Option<Move>,
    /// pv[ply] is the best line found from that ply.
    pv: Vec<Vec<Move>>,
}

/// Iterative deepening: search depth 1, 2, 3... until a limit is hit, and
/// return the last depth that finished. `on_depth` is called after each one.
pub fn search(
    pos: &Position,
    limits: Limits,
    stop: &AtomicBool,
    mut on_depth: impl FnMut(&SearchResult),
) -> SearchResult {
    let mut s = Searcher {
        limits,
        stop,
        start: Instant::now(),
        nodes: 0,
        can_abort: false,
        aborted: false,
        root_first: None,
        pv: vec![Vec::new(); MAX_PLY + 1],
    };
    let mut result = SearchResult {
        best_move: None,
        score: 0,
        depth: 0,
        nodes: 0,
        time: Duration::ZERO,
        pv: Vec::new(),
    };
    let max_depth = limits.depth.unwrap_or(u32::MAX).clamp(1, MAX_PLY as u32 - 1);

    for depth in 1..=max_depth {
        let score = s.negamax(pos, depth, 0, -INFINITY, INFINITY);
        if s.aborted {
            break;
        }
        result = SearchResult {
            best_move: s.pv[0].first().copied(),
            score,
            depth,
            nodes: s.nodes,
            time: s.start.elapsed(),
            pv: s.pv[0].clone(),
        };
        on_depth(&result);
        s.can_abort = true;
        s.root_first = result.best_move;
        let out_of_time = limits.soft_time.is_some_and(|t| s.start.elapsed() >= t);
        // No legal moves: deeper searches can't change anything.
        if out_of_time || result.best_move.is_none() || stop.load(Ordering::Relaxed) {
            break;
        }
    }
    result.nodes = s.nodes;
    result.time = s.start.elapsed();
    result
}

impl Searcher<'_> {
    /// Count a node and check the limits.
    fn visit(&mut self) {
        self.nodes += 1;
        if !self.can_abort || self.aborted {
            return;
        }
        if self.limits.nodes.is_some_and(|n| self.nodes >= n) {
            self.aborted = true;
        }
        // Reading the clock isn't free, so only do it now and then.
        if self.nodes % 1024 == 0 {
            let too_long = self.limits.hard_time.is_some_and(|t| self.start.elapsed() >= t);
            if too_long || self.stop.load(Ordering::Relaxed) {
                self.aborted = true;
            }
        }
    }

    /// Alpha-beta: `alpha` is the score we can already force, `beta` the score
    /// the opponent can already hold us to. Once a move reaches `beta` the
    /// opponent would never allow this position, so we stop looking.
    fn negamax(&mut self, pos: &Position, depth: u32, ply: usize, mut alpha: i32, beta: i32) -> i32 {
        self.pv[ply].clear();
        if depth == 0 || ply >= MAX_PLY - 1 {
            return self.quiescence(pos, ply, alpha, beta);
        }
        self.visit();
        if self.aborted {
            return 0;
        }

        let mut moves = generate_legal(pos);
        if moves.is_empty() {
            return if pos.in_check() { -MATE + ply as i32 } else { 0 };
        }
        let first = if ply == 0 { self.root_first } else { None };
        order_moves(pos, &mut moves, first);

        let mut best = -INFINITY;
        for mv in moves {
            let score = -self.negamax(&pos.make_move(&mv), depth - 1, ply + 1, -beta, -alpha);
            if self.aborted {
                return 0;
            }
            best = best.max(score);
            if score > alpha {
                alpha = score;
                let (line, rest) = self.pv.split_at_mut(ply + 1);
                line[ply].clear();
                line[ply].push(mv);
                line[ply].extend_from_slice(&rest[0]);
                if score >= beta {
                    break;
                }
            }
        }
        best
    }

    /// At the horizon, keep playing captures until the position is quiet, so we
    /// never judge a position in the middle of an exchange.
    fn quiescence(&mut self, pos: &Position, ply: usize, mut alpha: i32, beta: i32) -> i32 {
        self.pv[ply].clear();
        self.visit();
        if self.aborted {
            return 0;
        }
        if ply >= MAX_PLY - 1 {
            return evaluate(pos);
        }

        let in_check = pos.in_check();
        let mut moves = generate_legal(pos);
        let mut best = -INFINITY;
        if in_check {
            // No standing still while in check: every escape must be searched.
            if moves.is_empty() {
                return -MATE + ply as i32;
            }
        } else {
            // "Stand pat": we are not forced to capture anything.
            best = evaluate(pos);
            if best >= beta {
                return best;
            }
            alpha = alpha.max(best);
            moves.retain(|m| m.is_capture() || m.promotion == Some(Piece::Queen));
        }
        order_moves(pos, &mut moves, None);

        for mv in moves {
            let score = -self.quiescence(&pos.make_move(&mv), ply + 1, -beta, -alpha);
            if self.aborted {
                return 0;
            }
            best = best.max(score);
            if score > alpha {
                alpha = score;
                if score >= beta {
                    break;
                }
            }
        }
        best
    }
}

/// Sort moves so the likely best come first, which lets alpha-beta cut more.
/// Order: `first`, then captures (biggest victim by smallest attacker) and
/// promotions, then everything else.
fn order_moves(pos: &Position, moves: &mut [Move], first: Option<Move>) {
    moves.sort_by_cached_key(|mv| {
        let score = if Some(*mv) == first {
            1_000_000
        } else if mv.is_capture() || mv.promotion.is_some() {
            let attacker = pos.piece_at(mv.from).map_or(0, |(_, p)| piece_value(p));
            let victim = if mv.is_en_passant() {
                piece_value(Piece::Pawn)
            } else {
                pos.piece_at(mv.to).map_or(0, |(_, p)| piece_value(p))
            };
            match mv.promotion {
                // Underpromotions are almost never right: try them last.
                Some(p) if p != Piece::Queen => -1,
                Some(p) => 100_000 + piece_value(p) * 10 + victim * 10,
                None => 100_000 + victim * 10 - attacker,
            }
        } else {
            0
        };
        std::cmp::Reverse(score)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::move_to_uci;

    fn run(fen: &str, depth: u32) -> SearchResult {
        let pos = Position::from_fen(fen).unwrap();
        let limits = Limits { depth: Some(depth), ..Limits::default() };
        search(&pos, limits, &AtomicBool::new(false), |_| {})
    }

    fn best(fen: &str, depth: u32) -> String {
        move_to_uci(&run(fen, depth).best_move.unwrap())
    }

    #[test]
    fn finds_mate_in_one() {
        let r = run("6k1/5ppp/8/8/8/8/8/R5K1 w - - 0 1", 3);
        assert_eq!(move_to_uci(&r.best_move.unwrap()), "a1a8");
        assert_eq!(r.score, MATE - 1);
    }

    #[test]
    fn finds_mate_in_two() {
        // Two rooks "ladder" the king: 3 plies.
        let r = run("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 4);
        assert_eq!(r.score, MATE - 3);
        assert_eq!(r.pv.len(), 3);
    }

    #[test]
    fn takes_a_free_queen() {
        assert_eq!(best("4k3/8/8/3q4/8/8/8/3RK3 w - - 0 1", 3), "d1d5");
    }

    #[test]
    fn quiescence_sees_the_recapture() {
        // The d5 pawn is defended. At depth 1 only quiescence can notice.
        assert_ne!(best("4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1", 1), "d1d5");
    }

    #[test]
    fn mate_and_stalemate_have_no_move() {
        let r = run("R5k1/5ppp/8/8/8/8/8/6K1 b - - 0 1", 3);
        assert!(r.best_move.is_none());
        assert_eq!(r.score, -MATE);
        assert_eq!(run("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1", 3).score, 0);
    }

    #[test]
    fn a_stopped_search_still_has_a_move() {
        let limits = Limits::default();
        let r = search(&Position::startpos(), limits, &AtomicBool::new(true), |_| {});
        assert!(r.best_move.is_some());
    }

    #[test]
    fn node_limit_is_respected() {
        let limits = Limits { nodes: Some(5000), ..Limits::default() };
        let r = search(&Position::startpos(), limits, &AtomicBool::new(false), |_| {});
        assert_eq!(r.nodes, 5000);
    }
}
