//! UCI command loop.
//!
//! RULE: stdout must contain ONLY valid UCI. Debug prints go to stderr (eprintln!).
//! Always flush stdout after writing a response (stdout is line-buffered only on a tty).

use crate::position::Position;

/// Read commands from stdin until "quit" or EOF.
/// Handle: uci (reply id name / id author / uciok), isready (readyok),
/// ucinewgame, position [startpos | fen <fen>] [moves ...], go (depth N at first;
/// later movetime / wtime / btime / infinite), stop, quit.
/// Gotcha: ignore unknown commands rather than crashing.
pub fn uci_loop() {
    todo!()
}

/// Handle a "position ..." command line and return the resulting Position.
/// Applies the trailing `moves ...` list one by one via `parse_uci_move` + `make_move`.
pub fn parse_position_command(line: &str) -> Position {
    todo!()
}

/// Handle a "go ..." command line: run the search and print "bestmove <move>".
/// Optionally print "info depth .. score cp .. nodes .. pv .." lines while searching.
pub fn handle_go(pos: &Position, line: &str) {
    todo!()
}
