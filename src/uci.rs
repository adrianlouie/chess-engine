//! UCI command loop.
//!
//! RULE: stdout must contain ONLY valid UCI. Debug prints go to stderr (eprintln!).

use std::io::BufRead;

use crate::movegen::{move_to_uci, parse_uci_move};
use crate::position::{Position, START_FEN};
use crate::search::search;

const DEFAULT_DEPTH: u32 = 4;

/// Read commands from stdin until "quit" or EOF. Unknown commands are ignored.
pub fn uci_loop() {
    let mut pos = Position::startpos();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        match line.split_whitespace().next() {
            Some("uci") => println!("id name chess-engine\nid author Adrian\nuciok"),
            Some("isready") => println!("readyok"),
            Some("ucinewgame") => pos = Position::startpos(),
            Some("position") => match parse_position_command(&line) {
                Ok(p) => pos = p,
                Err(e) => eprintln!("bad position command: {e}"),
            },
            Some("go") => handle_go(&pos, &line),
            Some("quit") => break,
            _ => {}
        }
    }
}

/// Handle "position [startpos | fen <fen>] [moves ...]".
pub fn parse_position_command(line: &str) -> Result<Position, String> {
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
    for text in words.skip_while(|&w| w == "moves") {
        let mv = parse_uci_move(&pos, text).ok_or_else(|| format!("illegal move '{text}'"))?;
        pos = pos.make_move(&mv);
    }
    Ok(pos)
}

/// Handle "go [depth N]": search and print "bestmove <move>".
pub fn handle_go(pos: &Position, line: &str) {
    let mut words = line.split_whitespace();
    let depth = words
        .find(|&w| w == "depth")
        .and_then(|_| words.next())
        .and_then(|d| d.parse().ok())
        .unwrap_or(DEFAULT_DEPTH);
    let result = search(pos, depth);
    println!("info depth {depth} score cp {} nodes {}", result.score, result.nodes);
    // "0000" is the UCI way of saying there is no move (mate or stalemate).
    let mv = result.best_move.map_or("0000".to_string(), |m| move_to_uci(&m));
    println!("bestmove {mv}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_startpos_with_moves() {
        let p = parse_position_command("position startpos moves e2e4 e7e5 g1f3").unwrap();
        assert_eq!(
            p.to_fen(),
            "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2"
        );
    }

    #[test]
    fn position_fen_with_and_without_moves() {
        let fen = "4k3/8/8/8/8/8/8/R3K3 w Q - 0 1";
        let p = parse_position_command(&format!("position fen {fen}")).unwrap();
        assert_eq!(p.to_fen(), fen);
        let p = parse_position_command(&format!("position fen {fen} moves e1c1")).unwrap();
        assert_eq!(p.to_fen(), "4k3/8/8/8/8/8/8/2KR4 b - - 1 1");
    }

    #[test]
    fn bad_position_commands_are_errors() {
        assert!(parse_position_command("position").is_err());
        assert!(parse_position_command("position startpos moves e2e5").is_err());
    }
}
