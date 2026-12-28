//! Zobrist hashing: a 64-bit key per position, built by XOR-ing random numbers.
//!
//! There is one random number for each (color, piece, square), one for "Black to
//! move", one per castling-rights state and one per en passant file. A position's
//! hash is the XOR of the numbers for everything that is true about it. XOR is its
//! own inverse, so `make_move` can update the hash by XOR-ing things out and in.

use std::sync::OnceLock;

use crate::attacks::pawn_attacks;
use crate::position::Position;
use crate::types::{file_of, Color, Piece, Square};

struct Keys {
    piece: [[[u64; 64]; 6]; 2],
    black_to_move: u64,
    castling: [u64; 16],
    ep_file: [u64; 8],
}

static KEYS: OnceLock<Keys> = OnceLock::new();

/// A tiny pseudo-random generator (xorshift). The fixed seed means the keys are
/// the same on every run, so searches are reproducible.
pub fn next_random(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

fn build_keys() -> Keys {
    let mut state = 0x9E37_79B9_7F4A_7C15;
    let mut keys = Keys {
        piece: [[[0; 64]; 6]; 2],
        black_to_move: next_random(&mut state),
        castling: [0; 16],
        ep_file: [0; 8],
    };
    for k in keys.piece.iter_mut().flatten().flatten() {
        *k = next_random(&mut state);
    }
    for k in keys.castling.iter_mut().chain(keys.ep_file.iter_mut()) {
        *k = next_random(&mut state);
    }
    keys
}

fn keys() -> &'static Keys {
    KEYS.get_or_init(build_keys)
}

pub fn piece_key(color: Color, piece: Piece, sq: Square) -> u64 {
    keys().piece[color as usize][piece as usize][sq as usize]
}

pub fn side_key() -> u64 {
    keys().black_to_move
}

pub fn castling_key(rights: u8) -> u64 {
    keys().castling[rights as usize]
}

/// The en passant part of the hash. It only counts when a pawn could actually
/// make the capture; otherwise two identical positions would hash differently
/// and repetitions would be missed.
pub fn ep_key(pos: &Position) -> u64 {
    let Some(ep) = pos.ep_square else { return 0 };
    let us = pos.side_to_move;
    // Looking backwards from the target square finds our capturing pawns.
    if pawn_attacks(us.opposite(), ep) & pos.pieces(us, Piece::Pawn) == 0 {
        return 0;
    }
    keys().ep_file[file_of(ep) as usize]
}

/// Compute the hash of `pos` from scratch.
pub fn hash_position(pos: &Position) -> u64 {
    let mut hash = 0;
    for sq in 0..64u8 {
        if let Some((color, piece)) = pos.piece_at(sq) {
            hash ^= piece_key(color, piece, sq);
        }
    }
    if pos.side_to_move == Color::Black {
        hash ^= side_key();
    }
    hash ^ castling_key(pos.castling) ^ ep_key(pos)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::movegen::{generate_legal, parse_uci_move};

    /// Walk the move tree and check the incremental hash against a fresh one.
    fn walk(pos: &Position, depth: u32) {
        assert_eq!(pos.hash, hash_position(pos), "{}", pos.to_fen());
        if depth > 0 {
            for mv in generate_legal(pos) {
                walk(&pos.make_move(&mv), depth - 1);
            }
        }
    }

    #[test]
    fn incremental_hash_matches_from_scratch() {
        for fen in [
            "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1",
            "8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1",
            "r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1",
        ] {
            walk(&Position::from_fen(fen).unwrap(), 2);
        }
    }

    #[test]
    fn same_position_by_different_move_order_has_same_hash() {
        let play = |moves: &str| {
            moves.split(' ').fold(Position::startpos(), |p, m| {
                p.make_move(&parse_uci_move(&p, m).unwrap())
            })
        };
        assert_eq!(play("g1f3 g8f6 b1c3").hash, play("b1c3 g8f6 g1f3").hash);
        assert_ne!(play("g1f3").hash, play("b1c3").hash);
        // Knights out and back again is the starting position.
        assert_eq!(play("g1f3 g8f6 f3g1 f6g8").hash, Position::startpos().hash);
    }
}
