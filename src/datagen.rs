//! `chess-engine datagen <games> <seed> <openings.epd>`: play quick games against
//! itself and print positions labeled with how each game ended, for
//! `python/train_nnue.py` and `python/tune_eval.py`.
//!
//! One line per position: `fen;score;result;game`
//! - score: what the search thought, in centipawns from White's view
//! - result: 1 White won, 0.5 draw, 0 Black won
//! - game: game number, so all positions of one game can be kept together

use std::io::Write;
use std::sync::atomic::AtomicBool;

use crate::movegen::{generate_legal, Move};
use crate::position::Position;
use crate::search::{insufficient_material, search, Limits, MATE_BOUND};
use crate::tt::TranspositionTable;
use crate::types::Color;
use crate::zobrist::next_random;

/// Nodes searched per move: about a millisecond. Drawn at random from this range
/// for every move, so two games from the same opening soon go different ways.
const MIN_NODES: u64 = 2000;
const MAX_NODES: u64 = 6000;
/// Wider range for the first moves: more variety, but never a senseless move.
const EARLY_PLIES: usize = 8;
const EARLY_MIN_NODES: u64 = 200;
/// Skip openings that are already this lopsided.
const MAX_OPENING_SCORE: i32 = 400;
/// Call the game won once the score stays beyond this for `WIN_PLIES`.
const WIN_SCORE: i32 = 2000;
const WIN_PLIES: u32 = 6;
/// A side this far ahead that still ran into the 50-move rule was winning and
/// just didn't know how to mate. Calling that a draw would teach the wrong thing.
const WASTED_WIN_SCORE: i32 = 300;

/// Play `games` games from random `openings` and print their positions to stdout.
pub fn datagen(games: u64, seed: u64, openings: &[Position]) {
    // Spread the seeds out: xorshift gives similar numbers for similar seeds.
    let mut random = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut tt = TranspositionTable::new(4);
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut done = 0;
    while done < games {
        let start = openings[random_below(&mut random, openings.len() as u64) as usize];
        tt.clear();
        let Some((positions, result)) = play(start, &mut tt, &mut random) else { continue };
        for (fen, score) in positions {
            if writeln!(out, "{fen};{score};{result};{seed}-{done}").is_err() {
                return; // the reader went away
            }
        }
        done += 1;
    }
}

/// Read starting positions, one FEN or EPD per line.
pub fn read_openings(path: &str) -> Result<Vec<Position>, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let openings: Result<Vec<_>, _> =
        text.lines().filter(|l| !l.trim().is_empty()).map(Position::from_fen).collect();
    openings.and_then(|o| if o.is_empty() { Err(format!("{path}: no positions")) } else { Ok(o) })
}

/// A random number from 0 up to but not including `n`.
fn random_below(random: &mut u64, n: u64) -> u64 {
    (next_random(random) >> 32) % n
}

/// Play one game. Returns its quiet positions with their scores, and the
/// result; None if the opening was too lopsided or a win was wasted.
fn play(
    mut pos: Position,
    tt: &mut TranspositionTable,
    random: &mut u64,
) -> Option<(Vec<(String, i32)>, f32)> {
    // Highest score of either side since the last capture or pawn move.
    let mut peak = 0;
    let mut positions = Vec::new();
    let mut history: Vec<u64> = Vec::new();
    let mut winning_plies = 0;
    loop {
        let repeats = history.iter().filter(|&&h| h == pos.hash).count();
        let moves = generate_legal(&pos);
        if moves.is_empty() && pos.in_check() {
            return Some((positions, if pos.side_to_move == Color::White { 0.0 } else { 1.0 }));
        }
        if is_wasted_win(&pos, peak) {
            return None;
        }
        if moves.is_empty() || repeats >= 2 || pos.halfmove >= 100 || insufficient_material(&pos) {
            return Some((positions, 0.5));
        }

        let min = if history.len() < EARLY_PLIES { EARLY_MIN_NODES } else { MIN_NODES };
        let nodes = min + random_below(random, MAX_NODES - min);
        let limits = Limits { nodes: Some(nodes), ..Limits::default() };
        let r = search(&pos, &history, limits, tt, &AtomicBool::new(false), |_| {});
        let best = r.best_move?;
        let score = if pos.side_to_move == Color::White { r.score } else { -r.score };
        if history.is_empty() && score.abs() > MAX_OPENING_SCORE {
            return None;
        }
        peak = if pos.halfmove == 0 { score.abs() } else { peak.max(score.abs()) };
        winning_plies = if score.abs() > WIN_SCORE { winning_plies + 1 } else { 0 };
        if winning_plies >= WIN_PLIES {
            return Some((positions, if score > 0 { 1.0 } else { 0.0 }));
        }
        if is_quiet(&pos, &best) && score.abs() < MATE_BOUND {
            positions.push((pos.to_fen(), score));
        }
        history.push(pos.hash);
        pos = pos.make_move(&best);
    }
}

/// Did a side that was clearly winning (by `peak` centipawns) run into the
/// 50-move rule?
fn is_wasted_win(pos: &Position, peak: i32) -> bool {
    pos.halfmove >= 100 && peak >= WASTED_WIN_SCORE
}

/// The static evaluation can only be right when nothing is hanging, so skip
/// positions in check and those where the best move is a capture or promotion.
fn is_quiet(pos: &Position, best: &Move) -> bool {
    !pos.in_check() && !best.is_capture() && best.promotion.is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lopsided_openings_are_skipped() {
        let pos = Position::from_fen("4k3/8/8/8/8/8/P7/R3K3 w - - 0 1").unwrap();
        assert!(play(pos, &mut TranspositionTable::new(1), &mut 1).is_none());
    }

    #[test]
    fn wins_wasted_by_the_fifty_move_rule_are_dropped() {
        let rook_up = |clock: u32| {
            Position::from_fen(&format!("8/8/8/4k3/8/8/8/R3K3 w - - {clock} 80")).unwrap()
        };
        assert!(is_wasted_win(&rook_up(100), 500));
        assert!(!is_wasted_win(&rook_up(99), 500)); // the game isn't over yet
        assert!(!is_wasted_win(&rook_up(100), 50)); // a real draw
    }

    #[test]
    fn games_repeat_for_the_same_seed() {
        let game = |mut seed: u64| play(Position::startpos(), &mut TranspositionTable::new(1), &mut seed);
        assert_eq!(game(1), game(1));
        assert_ne!(game(1), game(2));
    }
}
