//! `chess-engine datagen <games> <seed>`: play quick games against itself and
//! print positions labeled with how each game ended, for `python/tune_eval.py`.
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

/// Nodes searched per move: a few milliseconds.
const NODES: u64 = 4000;
/// Random moves at the start, so that every game is different.
const RANDOM_PLIES: u64 = 8;
/// Skip openings that are already this lopsided after the random moves.
const MAX_OPENING_SCORE: i32 = 400;
/// Call the game won once the score stays beyond this for `WIN_PLIES`.
const WIN_SCORE: i32 = 2000;
const WIN_PLIES: u32 = 6;

/// Play `games` games and print their positions to stdout.
pub fn datagen(games: u64, seed: u64) {
    let mut random = seed;
    let mut tt = TranspositionTable::new(4);
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    let mut done = 0;
    while done < games {
        let Some(start) = random_opening(&mut random) else { continue };
        tt.clear();
        let Some((positions, result)) = play(start, &mut tt) else { continue };
        for (fen, score) in positions {
            if writeln!(out, "{fen};{score};{result};{seed}-{done}").is_err() {
                return; // the reader went away
            }
        }
        done += 1;
    }
}

/// Make a few random moves from the start. None if that ended the game.
fn random_opening(random: &mut u64) -> Option<Position> {
    let mut pos = Position::startpos();
    // One extra ply half of the time, so both colors get to move first.
    let plies = RANDOM_PLIES + (next_random(random) >> 63);
    for _ in 0..plies {
        let moves = generate_legal(&pos);
        let i = (next_random(random) >> 32).checked_rem(moves.len() as u64)?;
        pos = pos.make_move(&moves[i as usize]);
    }
    Some(pos)
}

/// Play one game. Returns its quiet positions with their scores, and the
/// result; None if the opening was too lopsided.
fn play(mut pos: Position, tt: &mut TranspositionTable) -> Option<(Vec<(String, i32)>, f32)> {
    let limits = Limits { nodes: Some(NODES), ..Limits::default() };
    let mut positions = Vec::new();
    let mut history: Vec<u64> = Vec::new();
    let mut winning_plies = 0;
    loop {
        let repeats = history.iter().filter(|&&h| h == pos.hash).count();
        let moves = generate_legal(&pos);
        if moves.is_empty() && pos.in_check() {
            return Some((positions, if pos.side_to_move == Color::White { 0.0 } else { 1.0 }));
        }
        if moves.is_empty() || repeats >= 2 || pos.halfmove >= 100 || insufficient_material(&pos) {
            return Some((positions, 0.5));
        }

        let r = search(&pos, &history, limits, tt, &AtomicBool::new(false), |_| {});
        let best = r.best_move?;
        let score = if pos.side_to_move == Color::White { r.score } else { -r.score };
        if history.is_empty() && score.abs() > MAX_OPENING_SCORE {
            return None;
        }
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
        assert!(play(pos, &mut TranspositionTable::new(1)).is_none());
    }

    #[test]
    fn openings_repeat_for_the_same_seed() {
        let fen = |mut seed: u64| random_opening(&mut seed).map(|p| p.to_fen());
        assert_eq!(fen(1), fen(1));
        assert_ne!(fen(1), fen(2));
    }
}
