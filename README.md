# chess-engine

A UCI chess engine in Rust, built as a learning project (Dec 17–31). Bitboards, copy-make, alpha-beta.
It was built day by day; see [docs/PLAN.md](docs/PLAN.md).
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

To play against it, add `target/release/chess-engine` as a UCI engine in a chess GUI.

It searches with iterative deepening, alpha-beta, quiescence, a transposition table, killer moves, null-move
pruning, reverse futility pruning and late move reductions, and evaluates with a small neural network
trained on positions from its own games, scored by Stockfish (see [docs/NNUE.md](docs/NNUE.md)).
UCI options: `Hash` (MB) and `Move Overhead` (ms).

```bash
./target/release/chess-engine bench           # fixed search: node count and speed
```

Perft mode prints Stockfish-style divide output (`e2e4: 20` per root move, then `Nodes searched: N`).

## Play against it

Build the engine, then open [Cute Chess](https://github.com/cutechess/cutechess) (built from source in `~/cutechess`):

```bash
~/cutechess/build/cutechess
```

Choose Game > New, set one side to Human and the other to CPU with `chess-engine`.

## Opening book

In games on a clock the engine plays known openings instantly (UCI option `OwnBook`, on by default; match scripts turn
it off). The lines are the [Lichess openings list](https://github.com/lichess-org/chess-openings) (CC0) in
`data/openings/`. `python/build_book.py` drops rare sidelines and moves Stockfish judges bad, and writes `src/book.txt`:

```bash
python3 python/build_book.py && cargo build --release   # needs Stockfish, about 11 minutes
```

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

## Match testing

```bash
cp target/release/chess-engine bin/old-engine   # before changing search or eval
cargo build --release
python/run_match.sh                             # new build against bin/old-engine
```

`perft_check.py` compares this engine's perft divide with Stockfish's `go perft N` and, with `--descend`,
follows the first mismatching move down the tree to find the buggy position.
`python/run_match.sh` runs an SPRT test with fastchess (`~/fastchess/fastchess`, or set `FASTCHESS`), using the openings
in `python/openings.epd`. Without fastchess it falls back to `python/match.py` (needs only python-chess).

## Modules

| File | Purpose |
|---|---|
| `types.rs` | Color, Piece, square helpers |
| `bitboard.rs` | Bitboard type and bit tricks |
| `position.rs` | Position, FEN, make_move |
| `attacks.rs` | Leaper tables and slider attacks (magic bitboards) |
| `movegen.rs` | Move struct, pseudo-legal and legal generation |
| `perft.rs` | Perft and perft divide |
| `uci.rs` | UCI protocol loop |
| `nnue.rs`, `net.nnue` | Evaluation by neural network, and the network itself |
| `eval.rs`, `eval_params.rs` | The old PeSTO evaluation, for comparison and tuning |
| `datagen.rs` | Self-play games for training |
| `search.rs` | Negamax / alpha-beta search |
| `zobrist.rs` | Zobrist hashing |
| `tt.rs` | Transposition table |
| `bench.rs` | Fixed-position benchmark |
| `book.rs` | Opening book |
