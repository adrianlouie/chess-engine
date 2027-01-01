//! Search: negamax with alpha-beta, iterative deepening, quiescence.
//!
//! Scores are centipawns from the side to move's view.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use crate::eval::{lone_king_score, piece_value};
use crate::movegen::{
    generate_legal, generate_pseudo_legal, generate_pseudo_legal_captures, Move,
};
use crate::nnue::AccumulatorStack;
use crate::position::Position;
use crate::see::{loses_material, see};
use crate::tt::{score_from_tt, score_to_tt, Bound, TTEntry, TranspositionTable};
use crate::types::Piece;

pub const INFINITY: i32 = 32000;
pub const MATE: i32 = 31000;
/// Any score beyond this (either sign) means a forced mate.
pub const MATE_BOUND: i32 = MATE - 1000;
pub const MAX_PLY: usize = 128;

/// Extra margin for reverse futility pruning when one of our pieces is under threat.
const THREAT_MARGIN: i32 = 200;

/// Up to this depth, quiet moves that look pointless are skipped.
const SKIP_QUIETS_DEPTH: u32 = 6;

/// Futility pruning: how much a quiet move may gain per ply still left, at most.
const FUTILITY_MARGIN: i32 = 100;

/// A quiet move may lose this much material per ply still left. Beyond that, skip it.
const LOSS_MARGIN: i32 = 80;

/// How far from the last depth's score we expect the next one to be, at most.
const ASPIRATION_WINDOW: i32 = 40;

/// How deep to look when only one move is legal: enough for a sensible score.
const FORCED_MOVE_DEPTH: u32 = 8;

/// How many plies to take off a late move, indexed by [depth][move number]
/// (both capped at 63). Deeper searches and later moves are reduced more.
static REDUCTIONS: LazyLock<[[u32; 64]; 64]> = LazyLock::new(|| {
    let mut table = [[0; 64]; 64];
    for (depth, row) in table.iter_mut().enumerate().skip(1) {
        for (number, r) in row.iter_mut().enumerate().skip(1) {
            *r = (0.75 + (depth as f64).ln() * (number as f64).ln() / 2.25) as u32;
        }
    }
    table
});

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
    tt: &'a mut TranspositionTable,
    /// Hashes of every earlier position: the game so far, then the search path.
    history: Vec<u64>,
    /// Two "killer" moves per ply: quiet moves that caused a cutoff there.
    killers: [[Option<Move>; 2]; MAX_PLY],
    start: Instant,
    nodes: u64,
    /// How many of them were spent on the best move at the root, in the current depth.
    best_move_nodes: u64,
    /// The last move that beat alpha at the root: the best one so far, also while a
    /// depth is still being searched.
    root_best: Option<Move>,
    /// Depth 1 must finish so there is always a move to play.
    can_abort: bool,
    aborted: bool,
    /// pv[ply] is the best line found from that ply.
    pv: Vec<Vec<Move>>,
    /// The evaluation network's running numbers for each ply.
    nnue: AccumulatorStack,
}

/// How much of the normal thinking time to use, from the share of the last depth's
/// nodes that went into the best move. A large share means no other move came close,
/// so more thinking rarely changes anything. A small share means it is a close call.
fn time_factor(share: f64) -> f64 {
    (2.0 - 1.5 * share).clamp(0.5, 2.0)
}

/// Iterative deepening: search depth 1, 2, 3... until a limit is hit, and
/// return the last depth that finished, or a better move that the unfinished one
/// had already found. `on_depth` is called after each finished depth.
/// `history` holds the hashes of the positions played before `pos`.
pub fn search(
    pos: &Position,
    history: &[u64],
    limits: Limits,
    tt: &mut TranspositionTable,
    stop: &AtomicBool,
    mut on_depth: impl FnMut(&SearchResult),
) -> SearchResult {
    tt.new_search();
    let mut s = Searcher {
        limits,
        stop,
        tt,
        history: history.to_vec(),
        killers: [[None; 2]; MAX_PLY],
        start: Instant::now(),
        nodes: 0,
        best_move_nodes: 0,
        root_best: None,
        can_abort: false,
        aborted: false,
        pv: vec![Vec::new(); MAX_PLY + 1],
        nnue: AccumulatorStack::new(pos),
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
    // On a clock, don't think about a move we have to play anyway.
    let forced = limits.soft_time.is_some() && generate_legal(pos).len() == 1;

    for depth in 1..=max_depth {
        let (score, tried_nodes) = s.search_root(pos, depth, result.score);
        if s.aborted {
            // The old best move is always searched first, so a different one here
            // has beaten it at this greater depth.
            if s.root_best != result.best_move {
                result.best_move = s.root_best;
                result.pv = s.root_best.into_iter().collect();
            }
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
        // Each depth takes longer than all the ones before it, so one started
        // late runs far past the target. Usually past 60% of it, don't start another.
        let share = s.best_move_nodes as f64 / tried_nodes.max(1) as f64;
        let out_of_time = limits
            .soft_time
            .is_some_and(|t| s.start.elapsed() >= t.mul_f64(0.6 * time_factor(share)));
        let decided = forced && depth >= FORCED_MOVE_DEPTH;
        // No legal moves: deeper searches can't change anything.
        if out_of_time || decided || result.best_move.is_none() || stop.load(Ordering::Relaxed) {
            break;
        }
    }
    result.nodes = s.nodes;
    result.time = s.start.elapsed();
    result
}

impl Searcher<'_> {
    /// Search the root position to `depth`. The score rarely differs much from
    /// `last_score`, one depth earlier, so first only look close to it (an
    /// "aspiration window"): that cuts more. If the score turns out to be outside,
    /// we only know on which side, so search again with more room there.
    /// Also returns the number of nodes of the search that settled it.
    fn search_root(&mut self, pos: &Position, depth: u32, last_score: i32) -> (i32, u64) {
        let mut margin = ASPIRATION_WINDOW;
        let (mut alpha, mut beta) = (-INFINITY, INFINITY);
        // The scores of the first depths still jump around too much.
        if depth >= 5 && last_score.abs() < MATE_BOUND {
            (alpha, beta) = (last_score - margin, last_score + margin);
        }
        loop {
            let nodes_before = self.nodes;
            let score = self.negamax(pos, depth, 0, alpha, beta, false);
            let too_low = score <= alpha && alpha > -INFINITY;
            let too_high = score >= beta && beta < INFINITY;
            if self.aborted || !(too_low || too_high) {
                return (score, self.nodes - nodes_before);
            }
            // Give up guessing after a few tries, for example when we found a mate.
            margin = if margin > 200 { INFINITY } else { margin * 2 };
            if too_low {
                alpha = (last_score - margin).max(-INFINITY);
            } else {
                beta = (last_score + margin).min(INFINITY);
            }
        }
    }

    /// Count a node and check the limits.
    fn visit(&mut self) {
        // After an abort, the re-searches of a reduced move can still get here on
        // the way out. They do no work, so don't count them.
        if self.aborted {
            return;
        }
        self.nodes += 1;
        if !self.can_abort {
            return;
        }
        if self.limits.nodes.is_some_and(|n| self.nodes >= n) {
            self.aborted = true;
        }
        // Reading the clock isn't free, so only do it now and then.
        if self.nodes.is_multiple_of(1024) {
            let too_long = self.limits.hard_time.is_some_and(|t| self.start.elapsed() >= t);
            if too_long || self.stop.load(Ordering::Relaxed) {
                self.aborted = true;
            }
        }
    }

    /// Score `pos` without searching: the network, except against a lone king.
    fn evaluate(&mut self, ply: usize, pos: &Position) -> i32 {
        lone_king_score(pos).unwrap_or_else(|| self.nnue.evaluate(ply, pos))
    }

    /// Alpha-beta: `alpha` is the score we can already force, `beta` the score
    /// the opponent can already hold us to. Once a move reaches `beta` the
    /// opponent would never allow this position, so we stop looking.
    fn negamax(
        &mut self,
        pos: &Position,
        depth: u32,
        ply: usize,
        mut alpha: i32,
        beta: i32,
        can_null: bool,
    ) -> i32 {
        self.pv[ply].clear();
        // Not at the root: there we still need to pick a move.
        if ply > 0 && self.is_draw(pos) {
            self.visit();
            return 0;
        }
        if depth == 0 || ply >= MAX_PLY - 1 {
            return self.quiescence(pos, ply, alpha, beta);
        }
        self.visit();
        if self.aborted {
            return 0;
        }

        let entry = self.tt.probe(pos.hash);
        if let Some(e) = entry {
            if ply > 0 && e.depth >= depth {
                let score = score_from_tt(e.score, ply);
                let usable = match e.bound {
                    Bound::Exact => true,
                    Bound::Lower => score >= beta,
                    Bound::Upper => score <= alpha,
                };
                if usable {
                    return score;
                }
            }
        }

        let in_check = pos.in_check();
        // A "PV node" has a real window: we want its exact score, so be careful.
        let pv_node = beta - alpha > 1;
        // The evaluation before searching anything. Meaningless while in check.
        let static_eval = if in_check { -INFINITY } else { self.evaluate(ply, pos) };

        // Reverse futility pruning: near the end of a line, a position far above
        // beta is very unlikely to drop below it, so don't search it. The margin
        // we ask for grows with the depth still left. It is bigger when a cheaper
        // enemy piece attacks one of ours, because then we may be about to lose it.
        if !pv_node
            && !in_check
            && depth <= 8
            && beta.abs() < MATE_BOUND
            && static_eval - 80 * depth as i32 >= beta
            && (static_eval - 80 * depth as i32 - THREAT_MARGIN >= beta || !pos.under_threat())
        {
            return static_eval;
        }

        // Null-move pruning: let the opponent move twice. If a shallower search
        // still says we are at or above beta, a real move would be even better.
        // Not done in check (passing would be illegal) or with only king and
        // pawns, where having to move can be what loses ("zugzwang").
        if can_null
            && !in_check
            && depth >= 3
            && beta.abs() < MATE_BOUND
            && has_pieces(pos)
            && static_eval >= beta
        {
            let reduction = 3 + depth / 3;
            let next = pos.make_null_move();
            self.nnue.push_null(ply);
            let next_depth = depth.saturating_sub(1 + reduction);
            self.history.push(pos.hash);
            // A one-point window: we only ask "is it at least beta?".
            let score = -self.negamax(&next, next_depth, ply + 1, -beta, -beta + 1, false);
            self.history.pop();
            if self.aborted {
                return 0;
            }
            if score >= beta {
                // A "mate" found after passing is not proven.
                return if score > MATE_BOUND { beta } else { score };
            }
            self.pv[ply].clear();
        }

        // Some of these may be illegal. Testing that takes time and most moves are
        // never played, so each move is only tested when its turn comes.
        let mut moves = generate_pseudo_legal(pos);
        // Even from a shallower search, the stored move is the best first guess. The
        // table may have lost the root's entry, so there we remember it ourselves.
        let stored = entry.and_then(|e| e.best_move);
        let first = if ply == 0 { self.root_best.or(stored) } else { stored };
        let losing_from = order_moves(pos, &mut moves, first, self.killers[ply], true);

        // The most we expect from a quiet move here, for futility pruning below.
        let hoped_for = static_eval + FUTILITY_MARGIN * (depth as i32 + 1);
        let futile = hoped_for <= alpha;
        let may_skip =
            !pv_node && !in_check && depth <= SKIP_QUIETS_DEPTH && alpha.abs() < MATE_BOUND;

        let original_alpha = alpha;
        let mut best = -INFINITY;
        let mut best_move = None;
        let mut number = 0; // of legal moves so far
        for (i, mv) in moves.into_iter().enumerate() {
            let next = pos.make_move(&mv);
            if next.mover_in_check() {
                continue;
            }
            number += 1;
            let quiet = !mv.is_capture() && mv.promotion.is_none();
            // Skip quiet moves that look pointless with so few plies left:
            // - Futility pruning: we are too far behind for a quiet move to catch up.
            //   Example: 300 behind with one ply left, a move like h3 won't help.
            // - The move gives a piece away, like a knight to a square a pawn attacks.
            // Checks are still searched, and so is the first move. While all we know
            // is that we get mated, keep looking.
            if may_skip
                && quiet
                && number > 1
                && best > -MATE_BOUND
                && (futile || gives_piece_away(pos, &mv, depth))
                && !next.in_check()
            {
                if futile {
                    best = best.max(hoped_for);
                }
                continue;
            }
            // Late move reductions: moves are ordered best-first, so a quiet
            // move far down the list is unlikely to matter. Nor is a capture that
            // loses material.
            let first_reduced = if pv_node { 3 } else { 2 };
            let losing_capture = i >= losing_from && mv.promotion.is_none();
            let reduction = if depth >= 3 && number >= first_reduced && (quiet || losing_capture) {
                // Always leave at least one ply of normal search.
                REDUCTIONS[depth.min(63) as usize][number.min(63)].min(depth - 2)
            } else {
                0
            };

            let nodes_before = self.nodes;
            self.history.push(pos.hash);
            self.nnue.push_move(ply, pos, &mv);
            let score = if number == 1 {
                // The first move is probably the best, so get its exact score.
                -self.negamax(&next, depth - 1, ply + 1, -beta, -alpha, true)
            } else {
                // First a cheap question: can it beat alpha at all?
                let reduced = depth - 1 - reduction;
                let mut score = -self.negamax(&next, reduced, ply + 1, -alpha - 1, -alpha, true);
                // It can, so don't trust the shallow search: ask again at full depth.
                if reduction > 0 && score > alpha {
                    score = -self.negamax(&next, depth - 1, ply + 1, -alpha - 1, -alpha, true);
                }
                // Still better in a PV node: now get the exact score.
                if pv_node && score > alpha {
                    score = -self.negamax(&next, depth - 1, ply + 1, -beta, -alpha, true);
                }
                score
            };
            self.history.pop();
            if self.aborted {
                return 0;
            }
            best = best.max(score);
            if score > alpha {
                best_move = Some(mv);
                alpha = score;
                if ply == 0 {
                    self.root_best = Some(mv);
                    self.best_move_nodes = self.nodes - nodes_before;
                }
                let (line, rest) = self.pv.split_at_mut(ply + 1);
                line[ply].clear();
                line[ply].push(mv);
                line[ply].extend_from_slice(&rest[0]);
                if score >= beta {
                    // Captures are already tried early; remember quiet moves.
                    if quiet && self.killers[ply][0] != Some(mv) {
                        self.killers[ply] = [Some(mv), self.killers[ply][0]];
                    }
                    break;
                }
            }
        }

        if number == 0 {
            return if in_check { -MATE + ply as i32 } else { 0 };
        }

        let bound = if best >= beta {
            Bound::Lower
        } else if best > original_alpha {
            Bound::Exact
        } else {
            Bound::Upper
        };
        self.tt.store(TTEntry {
            key: pos.hash,
            // If no move raised alpha, keep the move we already knew about.
            best_move: best_move.or(entry.and_then(|e| e.best_move)),
            score: score_to_tt(best, ply),
            depth,
            bound,
            age: 0,
        });
        best
    }

    /// Draw by repetition, the fifty-move rule or insufficient material.
    fn is_draw(&self, pos: &Position) -> bool {
        // Only positions since the last capture or pawn move can repeat, and
        // only every second one has the same side to move.
        let repeated = self
            .history
            .iter()
            .rev()
            .take(pos.halfmove as usize)
            .skip(1)
            .step_by(2)
            .any(|&h| h == pos.hash);
        // Checkmate on the hundredth half-move still counts as checkmate.
        let fifty = pos.halfmove >= 100 && (!pos.in_check() || !generate_legal(pos).is_empty());
        repeated || fifty || insufficient_material(pos)
    }

    /// At the horizon, keep playing captures until the position is quiet, so we
    /// never judge a position in the middle of an exchange.
    fn quiescence(&mut self, pos: &Position, ply: usize, mut alpha: i32, beta: i32) -> i32 {
        self.pv[ply].clear();
        self.visit();
        // Captures can't repeat a position, but they can take the last piece that
        // could still win.
        if self.aborted || insufficient_material(pos) {
            return 0;
        }
        if ply >= MAX_PLY - 1 {
            return self.evaluate(ply, pos);
        }

        let in_check = pos.in_check();
        let mut best = -INFINITY;
        if !in_check {
            // "Stand pat": we are not forced to capture anything. Checked before
            // generating moves, because it often ends the search right here.
            best = self.evaluate(ply, pos);
            if best >= beta {
                return best;
            }
            alpha = alpha.max(best);
        }
        // No standing still while in check: every escape must be searched.
        let mut moves =
            if in_check { generate_pseudo_legal(pos) } else { generate_pseudo_legal_captures(pos) };
        order_moves(pos, &mut moves, None, [None; 2], false); // losing captures are skipped below

        for mv in moves {
            // Not worth a look: standing pat is better than losing material. In
            // check we can't stand pat, so there every move counts.
            if !in_check && loses_material(pos, &mv) {
                continue;
            }
            let next = pos.make_move(&mv);
            if next.mover_in_check() {
                continue; // illegal
            }
            self.nnue.push_move(ply, pos, &mv);
            let score = -self.quiescence(&next, ply + 1, -beta, -alpha);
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
        // Only possible in check, when no escape was legal.
        if best == -INFINITY {
            return -MATE + ply as i32;
        }
        best
    }
}

/// Does the quiet move `mv` lose more material than `depth` plies can make up for?
fn gives_piece_away(pos: &Position, mv: &Move, depth: u32) -> bool {
    let limit = LOSS_MARGIN * depth as i32;
    // At worst we lose the piece itself, so most moves need no closer look. A king
    // counts as 0: it can't be taken, which also covers castling.
    let value = pos.piece_at(mv.from).map_or(0, |(_, p)| piece_value(p));
    value > limit && see(pos, mv) < -limit
}

/// Does the side to move have anything besides its king and pawns?
fn has_pieces(pos: &Position) -> bool {
    let pawns_and_king = pos.by_piece[Piece::Pawn as usize] | pos.by_piece[Piece::King as usize];
    pos.by_color[pos.side_to_move as usize] & !pawns_and_king != 0
}

/// Neither side can ever mate: bare kings, or one knight or bishop extra.
pub fn insufficient_material(pos: &Position) -> bool {
    let kings = pos.by_piece[Piece::King as usize];
    let minors = pos.by_piece[Piece::Knight as usize] | pos.by_piece[Piece::Bishop as usize];
    let rest = pos.occupied() & !kings;
    rest & !minors == 0 && rest.count_ones() <= 1
}

/// Sort moves so the likely best come first, which lets alpha-beta cut more.
/// Order: `first` (from the transposition table), then captures (biggest victim
/// by smallest attacker) and promotions, then killers, then everything else. With
/// `losing_last`, captures that lose material (queen takes a defended pawn) come
/// after the quiet moves. Returns the place where those begin.
fn order_moves(
    pos: &Position,
    moves: &mut [Move],
    first: Option<Move>,
    killers: [Option<Move>; 2],
    losing_last: bool,
) -> usize {
    if moves.len() < 2 {
        return moves.len();
    }
    let score_of = |mv: &Move| {
        if Some(*mv) == first {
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
                Some(p) if p != Piece::Queen => -20_000,
                Some(p) => 100_000 + piece_value(p) * 10 + victim * 10,
                None if losing_last && loses_material(pos, mv) => -10_000 + victim * 10 - attacker,
                None => 100_000 + victim * 10 - attacker,
            }
        } else if Some(*mv) == killers[0] {
            90_000
        } else if Some(*mv) == killers[1] {
            80_000
        } else {
            0
        }
    };
    // Insertion sort: slide each move left past every move with a lower score.
    // Lists are short, and equal scores keep their order. (Rust's own
    // `sort_by_cached_key` asks for memory on every call, which is slower.)
    let mut scores = [0; 256]; // no position has more than 218 legal moves
    for i in 0..moves.len() {
        let mv = moves[i];
        let score = score_of(&mv);
        let mut j = i;
        while j > 0 && scores[j - 1] < score {
            moves[j] = moves[j - 1];
            scores[j] = scores[j - 1];
            j -= 1;
        }
        moves[j] = mv;
        scores[j] = score;
    }
    // Only losing captures and underpromotions score below zero.
    scores[..moves.len()].iter().position(|&score| score < 0).unwrap_or(moves.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::{move_to_uci, parse_uci_move};

    fn run(fen: &str, depth: u32) -> SearchResult {
        let pos = Position::from_fen(fen).unwrap();
        let limits = Limits { depth: Some(depth), ..Limits::default() };
        run_with(&pos, &[], limits, false)
    }

    fn run_with(pos: &Position, history: &[u64], limits: Limits, stop: bool) -> SearchResult {
        let mut tt = TranspositionTable::new(4);
        search(pos, history, limits, &mut tt, &AtomicBool::new(stop), |_| {})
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
        // Two rooks "ladder" the king: 3 plies. Searched deeper than that:
        // late move reductions and reverse futility pruning hide the quiet first
        // move at low depths. How long depends on the network (depth 5 or 7 so far).
        let r = run("7k/8/8/8/8/8/R7/1R4K1 w - - 0 1", 8);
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
        let r = run_with(&Position::startpos(), &[], limits, true);
        assert!(r.best_move.is_some());
    }

    #[test]
    fn node_limit_is_respected() {
        let limits = Limits { nodes: Some(5000), ..Limits::default() };
        let r = run_with(&Position::startpos(), &[], limits, false);
        assert_eq!(r.nodes, 5000);
    }

    /// Black is losing here, so the 0 an aborted search returns would look like a
    /// great score. Anything but taking the queen loses at once.
    #[test]
    fn a_cut_off_search_plays_no_unchecked_move() {
        let pos = Position::from_fen("3rk3/8/8/3Q4/8/8/8/3RK2R b - - 0 1").unwrap();
        for nodes in 50..3000 {
            let limits = Limits { nodes: Some(nodes), ..Limits::default() };
            let r = run_with(&pos, &[], limits, false);
            assert_eq!(move_to_uci(&r.best_move.unwrap()), "d8d5", "{nodes} nodes");
        }
    }

    /// Some node limits here cut a depth off after it has found a better move than
    /// the last finished one. If a search change breaks this test, look for another
    /// position where that happens.
    #[test]
    fn a_cut_off_search_keeps_a_better_move() {
        let fen = "rn1qkb1r/1p2pppp/p1p2n2/3p1b2/2PP4/2N1PN2/PP3PPP/R1BQKB1R w KQkq - 0 1";
        let pos = Position::from_fen(fen).unwrap();
        let mut changed = 0;
        for nodes in (8000..60_000).step_by(2000) {
            let limits = Limits { nodes: Some(nodes), ..Limits::default() };
            let mut tt = TranspositionTable::new(4);
            let mut finished = None;
            let r = search(&pos, &[], limits, &mut tt, &AtomicBool::new(false), |d| {
                finished = d.best_move;
            });
            assert_eq!(r.pv.first().copied(), r.best_move);
            changed += (r.best_move != finished) as u32;
        }
        assert!(changed > 0);
    }

    /// After Qg8+ Rxg8 White is far behind, but the quiet move Nf7 is mate. Futility
    /// pruning must not skip it.
    #[test]
    fn a_quiet_mate_is_found_while_far_behind() {
        let r = run("r6k/6pp/7N/8/2Q5/8/1q4PP/6K1 w - - 0 1", 6);
        assert_eq!(move_to_uci(&r.best_move.unwrap()), "c4g8");
        assert_eq!(r.score, MATE - 3);
    }

    #[test]
    fn spots_quiet_moves_that_give_a_piece_away() {
        let check = |fen: &str, uci: &str, depth: u32| {
            let pos = Position::from_fen(fen).unwrap();
            gives_piece_away(&pos, &parse_uci_move(&pos, uci).unwrap(), depth)
        };
        // The pawn on c6 attacks d5. A knight (320) is too much with 3 plies left.
        let knight = "4k3/8/2p5/8/8/4N3/8/4K3 w - - 0 1";
        assert!(check(knight, "e3d5", 3));
        assert!(!check(knight, "e3d5", 4));
        assert!(!check(knight, "e3c4", 1)); // nothing attacks c4
        // With a pawn on e4 to take back, it only costs 220.
        let defended = "4k3/8/2p5/8/4P3/4N3/8/4K3 w - - 0 1";
        assert!(check(defended, "e3d5", 2));
        assert!(!check(defended, "e3d5", 3));
        // Castling never gives the king away.
        assert!(!check("4k3/8/8/8/8/8/8/4K2R w K - 0 1", "e1g1", 1));
    }

    #[test]
    fn close_calls_get_more_time_than_clear_moves() {
        assert_eq!(time_factor(0.0), 2.0);
        assert_eq!(time_factor(1.0), 0.5);
        assert!(time_factor(0.3) > 1.0 && time_factor(0.9) < 1.0);
    }

    #[test]
    fn repetition_is_a_draw() {
        // White is a queen down but can repeat: Kh1 gets back to an old position.
        let pos = Position::from_fen("7k/8/8/8/8/8/q7/6K1 w - - 8 20").unwrap();
        let old = Position::from_fen("7k/8/8/8/8/8/q7/7K b - - 5 18").unwrap();
        // Four half-moves before the position after g1h1.
        let history = [old.hash, 1, 2];
        let limits = Limits { depth: Some(3), ..Limits::default() };
        let r = run_with(&pos, &history, limits, false);
        assert_eq!(move_to_uci(&r.best_move.unwrap()), "g1h1");
        assert_eq!(r.score, 0);
    }

    #[test]
    fn null_move_flips_only_the_side() {
        let pos = Position::from_fen("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 2").unwrap();
        let next = pos.make_null_move();
        assert_eq!(next.to_fen(), "4k3/8/8/3pP3/8/8/8/4K3 b - - 0 2");
        assert_eq!(next.hash, crate::zobrist::hash_position(&next));
    }

    #[test]
    fn pawn_endings_are_not_passed() {
        assert!(!has_pieces(&Position::from_fen("4k3/8/8/8/8/8/4P3/4K3 w - - 0 1").unwrap()));
        assert!(has_pieces(&Position::startpos()));
    }

    #[test]
    fn a_forced_move_is_played_at_once() {
        // The queen gives check and only the king can take it.
        let fen = "6k1/6p1/Q1p2rrp/3p4/PP2p3/4P1P1/5P1P/2R2RKq w - - 3 27";
        let pos = Position::from_fen(fen).unwrap();
        let soft_time = Some(Duration::from_secs(60));
        let r = run_with(&pos, &[], Limits { soft_time, ..Limits::default() }, false);
        assert_eq!((move_to_uci(&r.best_move.unwrap()).as_str(), r.depth), ("g1h1", 8));
        // Without a clock, search as deep as asked.
        assert_eq!(run(fen, 9).depth, 9);
    }

    #[test]
    fn a_score_far_outside_the_window_is_still_exact() {
        // Mate in three: too deep for depth 4, so at depth 5 the score suddenly
        // jumps from a normal one to mate, far outside the aspiration window.
        let fen = "r1b1kb1r/pppp1ppp/5q2/4n3/3KP3/2N3PN/PPP4P/R1BQ1B1R b kq - 0 1";
        assert!(run(fen, 4).score < MATE_BOUND);
        assert_eq!(run(fen, 7).score, MATE - 5);
        assert_eq!(best(fen, 7), "f8c5");
    }

    #[test]
    fn losing_captures_come_after_quiet_moves() {
        // Rook takes knight wins a piece, queen takes the defended pawn loses one.
        let pos = Position::from_fen("4k3/8/4p3/3p4/8/8/n7/R2QK3 w - - 0 1").unwrap();
        let mut moves = generate_legal(&pos);
        let losing_from = order_moves(&pos, &mut moves, None, [None; 2], true);
        assert_eq!(losing_from, moves.len() - 1);
        assert_eq!(move_to_uci(&moves[0]), "a1a2");
        assert_eq!(move_to_uci(moves.last().unwrap()), "d1d5");
        // The move from the transposition table stays first, whatever it is.
        let first = moves.last().copied();
        order_moves(&pos, &mut moves, first, [None; 2], true);
        assert_eq!(Some(moves[0]), first);
    }

    #[test]
    fn dead_positions_score_zero() {
        assert_eq!(run("4k3/8/8/8/8/8/8/3NK3 w - - 0 1", 3).score, 0);
        assert_eq!(run("4k3/8/8/8/8/8/8/3RK3 w - - 100 80", 3).score, 0);
        // Also when it only happens at the very end of the line: the king takes
        // the last pawn.
        assert_eq!(run("7k/8/8/8/4b3/8/4p3/4K3 w - - 0 1", 1).score, 0);
    }
}
