//! Zobrist hashing: a 64-bit key per position, built by XOR-ing random numbers.
//!
//! Needs random keys for: each (color, piece, square), side to move, each of
//! the 16 castling-rights states (or 4 bits), and each en passant FILE.
//! No `rand` crate: write a tiny deterministic PRNG (e.g. xorshift64) so keys
//! are the same every run.

use crate::position::Position;

/// Generate and store the random keys (once, at startup), or use a
/// `OnceLock` so no explicit init is needed.
pub fn init_keys() {
    todo!()
}

/// Compute the hash of `pos` from scratch. Use this to test incremental updates.
/// Gotcha: only include the en passant file if it matters to your design, and be
/// consistent between this function and incremental updates in make_move.
pub fn hash_position(pos: &Position) -> u64 {
    todo!()
}
