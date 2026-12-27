# Plan: Dec 17 – Dec 31

Tick a box when the milestone's code works and is committed.
For what comes after Dec 31 (and the order to add strength features), see [ROADMAP.md](ROADMAP.md).

- [x] **12/17** Bitboard printer (`bitboard.rs`, `types.rs` helpers)
- [x] **12/18** Position + FEN parse/print (`position.rs`)
- [x] **12/19** Attack tables: knights, kings, pawns, sliders (`attacks.rs`)
- [x] **12/20** Pseudo-legal move generation (`movegen.rs`)
- [x] **12/21** `make_move`, legality filtering, basic perft (`perft.rs`)
- [x] **12/22** Castling, en passant, perft divide CLI
- [x] **12/23** Perft matches all test positions (`cargo test --release -- --ignored`)
- [ ] **12/24–25** Off
- [x] **12/26** UCI loop + fixed-depth search (`uci.rs`, `search.rs`, `eval.rs`)
- [x] **12/27** Alpha-beta, iterative deepening, quiescence, PSTs
- [x] **12/28** Zobrist hashing + transposition table (`zobrist.rs`, `tt.rs`)
- [x] **12/29** Killer moves, null-move pruning, match testing (`python/run_match.sh`)
- [x] **12/30** Polish
- [ ] **12/31** Wrap-up

## Tools

- `cargo run -- perft 4` : perft divide from the start position
- `python python/perft_check.py --stockfish /path/to/stockfish --depth 4 [--fen "..."]` : diff against Stockfish
- `python/run_match.sh` : match between two engine binaries (cutechess-cli if installed, else `python/match.py`)
