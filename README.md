# chess-engine

A UCI chess engine in Rust, built as a learning project (Dec 17–31). Bitboards, copy-make, alpha-beta.
The engine logic is written by hand, day by day; see [docs/PLAN.md](docs/PLAN.md).
For the long-term plan to make it strong, see [docs/ROADMAP.md](docs/ROADMAP.md).

## Conventions

- **Squares** are numbered a1 = 0, b1 = 1, ... h8 = 63 (`sq = rank * 8 + file`).
- **Color:** White = 0, Black = 1.
- **Pieces:** Pawn, Knight, Bishop, Rook, Queen, King.
- **Position** derives `Clone` and `Copy` and is copied for `make_move` (copy-make, no unmake). It holds per-color
  and per-piece bitboards, a 64-entry array of pieces ("what is on this square"), side to move, castling rights
  (4 bits), en passant square, and halfmove/fullmove counters.
- **Output:** in UCI mode stdout must contain only valid UCI. Debug prints go to stderr.

## Usage

```bash
cargo build --release
./target/release/chess-engine                 # UCI loop
./target/release/chess-engine perft 4         # perft divide, start position
./target/release/chess-engine perft 3 "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq -"
```

Perft mode prints Stockfish-style divide output (`e2e4: 20` per root move, then `Nodes searched: N`).

## Tests

```bash
cargo test                          # unit tests (perft tests are #[ignore]d: slow in debug)
cargo test --release -- --ignored   # run the perft tests
```

## Python tooling

```bash
python3 -m venv .venv && source .venv/bin/activate
pip install -r python/requirements.txt
python python/perft_check.py --stockfish /path/to/stockfish --depth 4
```

`perft_check.py` compares this engine's perft divide with Stockfish's `go perft N` and, with `--descend`,
follows the first mismatching move down the tree to find the buggy position.
`python/run_match.sh` is an example `cutechess-cli` command for comparing two engine binaries.

## Modules

| File | Purpose |
|---|---|
| `types.rs` | Color, Piece, square helpers |
| `bitboard.rs` | Bitboard type and bit tricks |
| `position.rs` | Position, FEN, make_move |
| `attacks.rs` | Leaper tables and slider attacks |
| `movegen.rs` | Move struct, pseudo-legal and legal generation |
| `perft.rs` | Perft and perft divide |
| `uci.rs` | UCI protocol loop |
| `eval.rs` | Static evaluation |
| `search.rs` | Negamax / alpha-beta search |
| `zobrist.rs` | Zobrist hashing |
| `tt.rs` | Transposition table |
