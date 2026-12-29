//! UCI command loop.
//!
//! RULE: stdout must contain ONLY valid UCI. Debug prints go to stderr (eprintln!).
//!
//! The search runs on its own thread so this one can keep reading stdin and
//! react to `stop`, `isready` and `quit` while the engine is thinking.

use std::io::BufRead;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::book;
use crate::eval;
use crate::movegen::{move_to_uci, parse_uci_move};
use crate::nnue;
use crate::position::{Position, START_FEN};
use crate::search::{search, Limits, SearchResult, MATE, MATE_BOUND};
use crate::tt::TranspositionTable;
use crate::types::Color;

/// Default for the time held back on every move for engine-to-GUI delay.
const MOVE_OVERHEAD_MS: u64 = 20;
const HASH_MB: usize = 16;
const MAX_HASH_MB: usize = 1024;

struct Engine {
    pos: Position,
    /// Hashes of the game positions before `pos`, for repetition detection.
    history: Vec<u64>,
    /// Shared with the search thread, which holds the lock while it runs.
    tt: Arc<Mutex<TranspositionTable>>,
    stop: Arc<AtomicBool>,
    worker: Option<JoinHandle<()>>,
    /// The running search is `go infinite` and only ends on `stop`.
    infinite: bool,
    move_overhead_ms: u64,
    own_book: bool,
}

impl Engine {
    /// Wait for the running search (if any) to print its bestmove.
    fn wait(&mut self) {
        if let Some(worker) = self.worker.take() {
            if worker.join().is_err() {
                eprintln!("search thread panicked");
            }
        }
    }

    fn stop_search(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        self.wait();
    }

    fn go(&mut self, line: &str) {
        self.stop_search();
        self.stop.store(false, Ordering::Relaxed);
        let (limits, infinite) =
            parse_go_command(line, self.pos.side_to_move, self.move_overhead_ms);
        self.infinite = infinite;
        // Only when playing on a clock: `go depth` and `go infinite` are
        // requests to analyze, which should really search.
        if self.own_book && !infinite && limits.hard_time.is_some() {
            if let Some(mv) = book::pick(&self.pos, book::random_seed()) {
                println!("info string book move");
                println!("bestmove {}", move_to_uci(&mv));
                return;
            }
        }
        let pos = self.pos;
        let history = self.history.clone();
        let tt = Arc::clone(&self.tt);
        let stop = Arc::clone(&self.stop);
        self.worker = Some(std::thread::spawn(move || {
            // If an earlier search panicked the lock is "poisoned"; the table is
            // only a cache, so carry on with it.
            let mut tt = tt.lock().unwrap_or_else(|e| e.into_inner());
            let result = search(&pos, &history, limits, &mut tt, &stop, print_info);
            // UCI forbids answering `go infinite` before `stop` arrives.
            while infinite && !stop.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(2));
            }
            // "0000" is the UCI way of saying there is no move (mate or stalemate).
            let mv = result.best_move.map_or("0000".to_string(), |m| move_to_uci(&m));
            println!("bestmove {mv}");
        }));
    }
}

impl Engine {
    /// Handle "setoption name <name> value <value>".
    fn set_option(&mut self, line: &str) {
        let Some((name, value)) = line
            .split_once("name ")
            .and_then(|(_, rest)| rest.split_once(" value "))
        else {
            return;
        };
        let (name, value) = (name.trim().to_ascii_lowercase(), value.trim());
        if name == "ownbook" {
            self.own_book = value.eq_ignore_ascii_case("true");
            return;
        }
        let Ok(value) = value.parse::<u64>() else { return };
        match name.as_str() {
            "hash" => {
                self.stop_search();
                let mb = (value as usize).clamp(1, MAX_HASH_MB);
                self.tt = Arc::new(Mutex::new(TranspositionTable::new(mb)));
            }
            "move overhead" => self.move_overhead_ms = value.min(5000),
            _ => {}
        }
    }
}

/// Read commands from stdin until "quit" or EOF. Unknown commands are ignored.
pub fn uci_loop() {
    let mut engine = Engine {
        pos: Position::startpos(),
        history: Vec::new(),
        tt: Arc::new(Mutex::new(TranspositionTable::new(HASH_MB))),
        stop: Arc::new(AtomicBool::new(false)),
        worker: None,
        infinite: false,
        move_overhead_ms: MOVE_OVERHEAD_MS,
        own_book: true,
    };
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        match line.split_whitespace().next() {
            Some("uci") => {
                println!("id name chess-engine\nid author Adrian");
                println!("option name Hash type spin default {HASH_MB} min 1 max {MAX_HASH_MB}");
                println!(
                    "option name Move Overhead type spin default {MOVE_OVERHEAD_MS} min 0 max 5000"
                );
                println!("option name OwnBook type check default true");
                println!("uciok");
            }
            Some("setoption") => engine.set_option(&line),
            Some("isready") => println!("readyok"),
            Some("ucinewgame") => {
                engine.stop_search();
                engine.pos = Position::startpos();
                engine.history.clear();
                engine.tt.lock().unwrap_or_else(|e| e.into_inner()).clear();
            }
            Some("position") => {
                engine.stop_search();
                match parse_position_command(&line) {
                    Ok((pos, history)) => {
                        engine.pos = pos;
                        engine.history = history;
                    }
                    Err(e) => eprintln!("bad position command: {e}"),
                }
            }
            Some("go") => engine.go(&line),
            Some("stop") => engine.stop_search(),
            // Not part of UCI: show the position, what the network thinks of it, and
            // what the old evaluation would have said.
            Some("d") => eprintln!(
                "{} eval {} pesto {}",
                engine.pos.to_fen(),
                nnue::evaluate(&engine.pos),
                eval::evaluate(&engine.pos)
            ),
            Some("quit") => {
                engine.stop_search();
                return;
            }
            _ => {}
        }
    }
    // Input closed (for example piped commands): let a limited search finish.
    if engine.infinite {
        engine.stop_search();
    } else {
        engine.wait();
    }
}

/// Handle "position [startpos | fen <fen>] [moves ...]". Also returns the
/// hashes of the positions passed through on the way.
pub fn parse_position_command(line: &str) -> Result<(Position, Vec<u64>), String> {
    let mut words = line.split_whitespace().skip(1).peekable();
    let fen = match words.next() {
        Some("startpos") => START_FEN.to_string(),
        Some("fen") => {
            let mut fields = Vec::new();
            while let Some(w) = words.next_if(|&w| w != "moves") {
                fields.push(w);
            }
            fields.join(" ")
        }
        _ => return Err("expected 'startpos' or 'fen'".to_string()),
    };
    let mut pos = Position::from_fen(&fen)?;
    let mut history = Vec::new();
    for text in words.skip_while(|&w| w == "moves") {
        let mv = parse_uci_move(&pos, text).ok_or_else(|| format!("illegal move '{text}'"))?;
        history.push(pos.hash);
        pos = pos.make_move(&mv);
    }
    Ok((pos, history))
}

/// Turn a "go ..." line into search limits. The bool is true for `go infinite`
/// (or a bare `go`), where we must wait for `stop`.
pub fn parse_go_command(line: &str, side: Color, overhead_ms: u64) -> (Limits, bool) {
    let words: Vec<&str> = line.split_whitespace().collect();
    // The number following `name`, if present. Some GUIs send negative clocks.
    let value = |name: &str| -> Option<u64> {
        let i = words.iter().position(|&w| w == name)?;
        let n: i64 = words.get(i + 1)?.parse().ok()?;
        Some(n.max(0) as u64)
    };
    let mut limits = Limits {
        depth: value("depth").map(|d| d as u32),
        nodes: value("nodes"),
        ..Limits::default()
    };
    let (time, inc) = match side {
        Color::White => ("wtime", "winc"),
        Color::Black => ("btime", "binc"),
    };
    if let Some(ms) = value("movetime") {
        let ms = ms.saturating_sub(overhead_ms).max(1);
        limits.hard_time = Some(Duration::from_millis(ms));
    } else if let Some(left) = value(time) {
        let inc = value(inc).unwrap_or(0);
        // Soft limit: a slice of the clock plus part of the increment.
        let soft = match value("movestogo") {
            Some(n) => left / n.max(1),
            None => left / 20 + inc / 2,
        };
        // Hard limit: never more than half of what is left.
        let hard = (soft * 3)
            .min(left / 2)
            .saturating_sub(overhead_ms)
            .max(1);
        limits.soft_time = Some(Duration::from_millis(soft.min(hard)));
        limits.hard_time = Some(Duration::from_millis(hard));
    }
    let unlimited =
        limits.depth.is_none() && limits.nodes.is_none() && limits.hard_time.is_none();
    (limits, unlimited || words.contains(&"infinite"))
}

/// Report one completed depth.
fn print_info(r: &SearchResult) {
    let score = if r.score.abs() > MATE_BOUND {
        // UCI counts mates in moves, not plies; negative means we get mated.
        let moves = (MATE - r.score.abs() + 1) / 2;
        format!("mate {}", if r.score > 0 { moves } else { -moves })
    } else {
        format!("cp {}", r.score)
    };
    let ms = r.time.as_millis() as u64;
    let nps = r.nodes * 1000 / ms.max(1);
    let pv: Vec<String> = r.pv.iter().map(move_to_uci).collect();
    println!(
        "info depth {} score {score} nodes {} nps {nps} time {ms} pv {}",
        r.depth,
        r.nodes,
        pv.join(" ")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_startpos_with_moves() {
        let (p, history) = parse_position_command("position startpos moves e2e4 e7e5 g1f3").unwrap();
        assert_eq!(history.len(), 3);
        assert_eq!(
            p.to_fen(),
            "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2"
        );
    }

    #[test]
    fn position_fen_with_and_without_moves() {
        let fen = "4k3/8/8/8/8/8/8/R3K3 w Q - 0 1";
        let (p, _) = parse_position_command(&format!("position fen {fen}")).unwrap();
        assert_eq!(p.to_fen(), fen);
        let (p, _) = parse_position_command(&format!("position fen {fen} moves e1c1")).unwrap();
        assert_eq!(p.to_fen(), "4k3/8/8/8/8/8/8/2KR4 b - - 1 1");
    }

    #[test]
    fn bad_position_commands_are_errors() {
        assert!(parse_position_command("position").is_err());
        assert!(parse_position_command("position startpos moves e2e5").is_err());
    }

    #[test]
    fn go_uses_the_clock_of_the_side_to_move() {
        let line = "go wtime 60000 btime 2000 winc 1000 binc 0";
        let (l, infinite) = parse_go_command(line, Color::White, 20);
        assert!(!infinite);
        assert_eq!(l.soft_time, Some(Duration::from_millis(3500)));
        assert_eq!(l.hard_time, Some(Duration::from_millis(10480)));
        let (l, _) = parse_go_command(line, Color::Black, 20);
        assert_eq!(l.soft_time, Some(Duration::from_millis(100)));
    }

    #[test]
    fn go_variants() {
        assert_eq!(parse_go_command("go depth 5", Color::White, 20).0.depth, Some(5));
        assert!(parse_go_command("go infinite", Color::White, 20).1);
        assert!(parse_go_command("go", Color::White, 20).1);
        let (l, _) = parse_go_command("go movetime 500", Color::White, 20);
        assert_eq!(l.hard_time, Some(Duration::from_millis(480)));
        // An almost empty (or negative) clock still gets a tiny limit.
        let (l, _) = parse_go_command("go wtime -5", Color::White, 20);
        assert_eq!(l.hard_time, Some(Duration::from_millis(1)));
    }
}
