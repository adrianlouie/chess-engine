//! Entry point.
//!
//! Usage:
//!   chess-engine perft <depth> [fen]   run perft divide (default FEN: start position)
//!   chess-engine bench [depth]         search fixed positions, print nodes and speed
//!   chess-engine datagen <games> <seed> <openings.epd>  self-play positions for training
//!   chess-engine                       start the UCI loop on stdin/stdout
//!
//! Conventions (see README.md):
//! - Squares: a1 = 0, b1 = 1, ... h8 = 63 (sq = rank * 8 + file).
//! - Color: White = 0, Black = 1.
//! - In UCI mode stdout carries ONLY valid UCI. Debug output goes to stderr (eprintln!).

mod attacks;
mod bench;
mod bitboard;
mod book;
mod datagen;
mod eval;
mod eval_params;
mod movegen;
mod nnue;
mod perft;
mod position;
mod search;
mod see;
mod tt;
mod types;
mod uci;
mod zobrist;

use position::{Position, START_FEN};

fn main() {
    let args: Vec<String> = std::env::args().collect();

    if args.len() >= 3 && args[1] == "perft" {
        let depth: u32 = match args[2].parse() {
            Ok(d) => d,
            Err(_) => {
                eprintln!("usage: chess-engine perft <depth> [fen]");
                std::process::exit(2);
            }
        };
        // The FEN may arrive as one quoted argument or as several bare words.
        let fen = if args.len() > 3 {
            args[3..].join(" ")
        } else {
            START_FEN.to_string()
        };
        let pos = match Position::from_fen(&fen) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("invalid FEN: {e}");
                std::process::exit(2);
            }
        };
        perft::perft_divide(&pos, depth);
    } else if args.len() >= 2 && args[1] == "bench" {
        let depth = args.get(2).and_then(|d| d.parse().ok());
        bench::bench(depth.unwrap_or(bench::DEFAULT_DEPTH));
    } else if args.len() >= 5 && args[1] == "datagen" {
        match (args[2].parse(), args[3].parse()) {
            (Ok(games), Ok(seed)) => match datagen::read_openings(&args[4]) {
                Ok(openings) => datagen::datagen(games, seed, &openings),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            },
            _ => {
                eprintln!("usage: chess-engine datagen <games> <seed> <openings.epd>");
                std::process::exit(2);
            }
        }
    } else {
        uci::uci_loop();
    }
}
