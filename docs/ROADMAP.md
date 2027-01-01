# Strength roadmap

How to take this engine from "plays legal chess" to as strong as it can get, in the order that pays off.
[PLAN.md](PLAN.md) is the two-week schedule (Dec 17-31). This document is the long game: refer back to it
every time you ask "what should I add next?".

Each feature has a checkbox so you can track progress here. Elo figures are rough self-play ballparks from
how hobby engines typically gain. They depend heavily on what's already in the engine, and self-play inflates
them. Treat them as a ranking of priorities, not a promise. The only number that counts is the one your own
SPRT test reports.

---

## Contents

1. [Golden rules](#1-golden-rules)
2. [The whole order on one page](#2-the-whole-order-on-one-page)
3. [Phase 0: Testing rig](#3-phase-0-testing-rig)
4. [Phase 1: Correct foundations](#4-phase-1-correct-foundations)
5. [Phase 2: Baseline search and eval](#5-phase-2-baseline-search-and-eval)
6. [Phase 3: Move ordering and the big selectivity wins](#6-phase-3-move-ordering-and-the-big-selectivity-wins)
7. [Phase 4: Speed](#7-phase-4-speed)
8. [Phase 5: Hand-crafted evaluation and tuning](#8-phase-5-hand-crafted-evaluation-and-tuning)
9. [Phase 6: Advanced search](#9-phase-6-advanced-search)
10. [Phase 7: NNUE](#10-phase-7-nnue)
11. [Phase 8: Scaling and polish](#11-phase-8-scaling-and-polish)
12. [Elo leaks: bugs that silently cost strength](#12-elo-leaks-bugs-that-silently-cost-strength)
13. [Code changes this roadmap will force](#13-code-changes-this-roadmap-will-force)
14. [Rust notes for this project](#14-rust-notes-for-this-project)
15. [Resources](#15-resources)
16. [Test log](#16-test-log)

---

## 1. Golden rules

1. **Correct before fast, fast before clever.** A move generator bug makes every later test meaningless. Perft
   must match before you write search.
2. **Measure every change.** Intuition about chess engines is wrong surprisingly often. A feature that "obviously
   helps" can lose Elo because of how it interacts with everything else. Run an SPRT test (Phase 0) for every
   change that alters search or eval.
3. **One change per test.** If you change two things and gain 20 Elo, you don't know if one of them lost 10.
4. **Search beats eval, until NNUE.** A fast, selective search with a simple eval beats a slow search with a clever
   eval. Most of the Elo before NNUE comes from searching the right moves deeper.
5. **Move ordering is the multiplier.** Alpha-beta is only fast when the best move is usually tried first. Almost
   every pruning technique also depends on good ordering.
6. **Keep a `bench` number.** A deterministic node count that changes only when search behavior changes. If you make a
   "speed only" change and bench moves, you changed behavior by accident.
7. **Re-tune after big additions.** Constants that were optimal before NNUE or singular extensions usually aren't after.

---

## 2. The whole order on one page

If you only read one section, read this. Rough Elo is the typical self-play gain when the feature is added at that point.

| # | Feature | Phase | Rough gain |
|---|---|---|---|
| 1 | Perft-correct move generation | 1 | Required |
| 2 | UCI with a search thread, `stop`, time limits | 1 | Required (time losses otherwise) |
| 3 | Negamax alpha-beta, material eval | 2 | Baseline |
| 4 | Quiescence search (captures only) | 2 | +200-400 |
| 5 | MVV-LVA capture ordering | 2 | +100-200 |
| 6 | Iterative deepening | 2 | Enables time control and ordering |
| 7 | Piece-square tables, tapered (PeSTO) | 2 | +200-300 |
| 8 | Zobrist hash, repetition and 50-move detection | 2 | Required (throws games otherwise) |
| 9 | Transposition table: move ordering and cutoffs | 2 | +100-200 |
| 10 | Testing rig: bench, fastchess, SPRT | 0 | Makes everything after this measurable |
| 11 | Killer moves | 3 | +30-60 |
| 12 | History heuristic | 3 | +30-60 |
| 13 | Principal variation search (PVS) | 3 | +10-40 |
| 14 | Null move pruning | 3 | +60-120 |
| 15 | Late move reductions (LMR) | 3 | +80-150 |
| 16 | Reverse futility pruning | 3 | +30-80 |
| 17 | Check extension | 3 | +10-30 |
| 18 | Aspiration windows | 3 | +10-30 |
| 19 | Late move pruning, futility pruning | 3 | +20-60 each |
| 20 | SEE: qsearch pruning and capture ordering | 3 | +20-50 |
| 21 | Magic bitboards, no heap allocation in search | 4 | +30-80 (speed) |
| 22 | Staged move generation, incremental hash and eval | 4 | +10-40 (speed) |
| 23 | Eval terms: mobility, passed pawns, king safety and others | 5 | +50-150 |
| 24 | Texel tuning of all eval weights | 5 | +50-150 |
| 25 | Improving heuristic, IIR | 6 | +10-30 each |
| 26 | Continuation history, capture history | 6 | +20-60 |
| 27 | Singular extensions | 6 | +20-60 |
| 28 | Correction history | 6 | +15-40 |
| 29 | NNUE evaluation | 7 | +150-400 over a hand-crafted eval |
| 30 | Lazy SMP (multithreading) | 8 | Large gain per thread doubling, shrinking with more threads |
| 31 | Advanced time management | 8 | +10-40 |
| 32 | SPSA tuning of search constants | 8 | +10-50 |
| 33 | Syzygy tablebases | 8 | +5-20 |

**Very rough rating-list ballpark** (CCRL-style scale; comparable hobby engines vary a lot):

| Milestone | Ballpark |
|---|---|
| End of the Dec plan (alpha-beta, qsearch, PST, TT, killers, null move) | 1800-2300 |
| Phase 3 done | 2300-2700 |
| Phases 4-6 done, with a tuned hand-crafted eval | 2700-3000 |
| First good NNUE | 3000-3300+ |
| Years of steady SPRT-tested improvements | 3400+ |

---

## 3. Phase 0: Testing rig

**When:** set up the basics around 12/29 (the "match testing" day in PLAN.md), as soon as the engine plays full games.
Everything after this point depends on it.

### 3.1 `bench` command

- [x] Add `chess-engine bench` to `main.rs`. It searches a fixed list of about 30-50 varied positions (openings,
  middlegames, endgames, tactical positions) to a fixed depth, then prints the total nodes and nodes per second:
  `12345678 nodes 1500000 nps`.
- The node count is the engine's fingerprint. It must be identical across runs and machines (single thread, cleared TT
  before each position).
- Put it in commit messages (`Bench: 12345678`). This is the OpenBench convention, and it lets you tell at a glance
  which commits changed search behavior.
- Pick a depth that takes about 5-10 seconds in release mode, and raise it as the engine gets faster.

### 3.2 Match runner

- [x] Install a match runner. **fastchess** (github.com/Disservin/fastchess) is the modern choice and is what most
  engine developers use now. **cutechess-cli** (github.com/cutechess/cutechess) also works and is what
  `python/run_match.sh` targets. Both build from source. On this machine fastchess is in `~/fastchess`, and
  `run_match.sh` uses it.
- [ ] Install Stockfish for perft checking: `brew install stockfish`. It's needed by `python/perft_check.py`.
- [ ] Get an opening book. Engines are deterministic, so without varied openings you'd play the same game over and over.
  Use one from github.com/official-stockfish/books, for example `8moves_v3.pgn` (balanced) or one of the `UHO_*` books
  (unbalanced, which makes it easier to detect differences between engines).
- [x] Keep old binaries: `cp target/release/chess-engine bin/engine-<short-commit>`, and add `bin/` to `.gitignore`.

### 3.3 SPRT: how to decide whether a change is good

Fixed-length matches are a trap. 500 games can't distinguish +10 Elo from noise. **SPRT** (sequential probability ratio
test) keeps playing until it's statistically confident that the change is good or bad, then stops by itself.

- **New features (gainers):** `elo0=0 elo1=10` early on. Tighten to `elo0=0 elo1=5` once the engine is decent,
  and `0/3` when gains become small.
- **Simplifications and speedups (non-regression):** `elo0=-5 elo1=0`. "Doesn't lose" is enough.
- `alpha=0.05 beta=0.05`.
- **Short time control (STC):** `8+0.08` (8 seconds plus 0.08 per move). Use it for most tests.
- **Long time control (LTC):** `40+0.4`. Confirm search changes here, because some only work at higher depth.
- This machine has 12 cores; run about `-concurrency 10` to leave headroom.

Example (fastchess):

```bash
fastchess -engine cmd=./bin/engine-new name=new -engine cmd=./bin/engine-old name=old -each tc=8+0.08 proto=uci -openings file=books/8moves_v3.pgn format=pgn order=random -rounds 20000 -games 2 -repeat -concurrency 10 -sprt elo0=0 elo1=5 alpha=0.05 beta=0.05 -pgnout file=match.pgn
```

Results to watch: **H1 accepted** means merge the change. **H0 accepted** means revert it. Record every result in the
[test log](#16-test-log).

### 3.4 Later: absolute strength and distributed testing

- Self-play inflates gains. Every few weeks, run a gauntlet against 3-4 engines with known CCRL ratings to see where you
  actually stand.
- **OpenBench** (github.com/AndyGrant/OpenBench) is a self-hosted web framework that queues SPRT tests and spreads them
  across machines. It also runs SPSA tuning. Worth it once you're running tests daily.

---

## 4. Phase 1: Correct foundations

**When:** 12/17-12/23 (move generation and perft) and 12/26 (UCI). Already in PLAN.md; this section lists what
"correct" needs to cover.

### 4.1 Move generation

- [x] Perft matches all 4 test positions: `cargo test --release -- --ignored`.
- [x] Add more positions as you find bugs. The Chess Programming Wiki's "Perft Results" page has more, including
  promotion-heavy and en passant edge cases.
- [ ] Use `python/perft_check.py --descend` to find the exact position where a count goes wrong.
- Edge cases that break most first attempts:
  - En passant that exposes your king along the rank (both pawns leave the rank). Make-and-test handles this correctly.
  - Castling: the king can't castle out of check, through an attacked square, or into check. The rook's path squares
    must be empty (on the queenside that includes b1/b8, which may be attacked).
  - Castling rights are lost when a rook is **captured** on its home square, not only when it moves.
  - Underpromotions: generate all four promotion pieces, including on captures.

### 4.2 UCI and threading

- [x] **Search runs on its own thread.** The main thread keeps reading stdin, so `stop`, `isready` and `quit` work during a
  search. Share an `Arc<AtomicBool>` stop flag. See [Rust notes](#14-rust-notes-for-this-project).
- [x] Support `go` with `wtime btime winc binc movestogo movetime depth nodes infinite`.
- [ ] Print `info depth D seldepth S score cp X nodes N nps N time T hashfull H pv ...` after each iteration.
- [x] Print mate scores as `score mate N` (moves, not plies). With `MATE = 31000` and the score at the root:
  - Mating: `N = (MATE - score + 1) / 2`.
  - Being mated: `N = -(MATE + score) / 2`.
- [x] Always print exactly one `bestmove`, even when stopped at depth 1. A missing bestmove forfeits the game.
- [ ] UCI options: `Hash` (MB), `Threads` (1 for now), `Move Overhead` (ms, default about 10-30). The overhead absorbs
  GUI and OS latency so you don't lose on time.

### 4.3 Time management (simple version)

- Two limits per move, computed when `go` arrives:
  - **Soft limit:** `remaining / 20 + increment / 2`. With `movestogo`, use `remaining / movestogo`. Don't start a new
    iteration past this.
  - **Hard limit:** `min(3 * soft, remaining / 2)`, minus Move Overhead. Abort the search mid-iteration past this.
- Check the clock every 2048 nodes, not every node (`Instant::now()` isn't free).
- When aborted mid-iteration, play the best move from the last **completed** iteration. That's the safe rule to start with.

---

## 5. Phase 2: Baseline search and eval

**When:** 12/26-12/28. This is where the engine starts playing real chess.

### 5.1 Negamax with alpha-beta

- [x] Fail-soft negamax: return the best score found, even if it's outside the `[alpha, beta]` window. Most modern engines
  use fail-soft and it gives better TT bounds.
- [x] No legal moves: return `-MATE + ply` if in check (checkmate), `0` otherwise (stalemate). Using `ply` makes shorter
  mates score higher.
- [x] Collect the principal variation with a triangular PV table (one array per ply), not from the TT.
- Keep `INFINITY = 32000` as in `search.rs`. Never use `i32::MIN`: `-i32::MIN` overflows.

### 5.2 Quiescence search

The single biggest early gain. Without it the engine stops searching in the middle of a capture sequence and thinks it's
winning a queen it's about to lose (the **horizon effect**).

- [x] At depth 0, call `quiescence` instead of `evaluate`.
- [x] **Stand pat:** `eval = evaluate(pos)`. If `eval >= beta`, return `eval`. Otherwise raise alpha to `eval`.
- [x] Then search only captures (and queen promotions), ordered by MVV-LVA.
- Don't stand pat when in check. The simple fix: when in check, search all evasions instead.

### 5.3 MVV-LVA ordering

- [x] Most Valuable Victim, Least Valuable Attacker: score captures as `victim_value * 10 - attacker_value`, then sort.
  PxQ comes first and QxP last.
- Use a "pick the best remaining move" selection loop instead of sorting the whole list. Often a cutoff happens after
  1-2 moves, and the rest never needs sorting.

### 5.4 Iterative deepening

- [x] Search depth 1, then 2, then 3, and so on until time runs out. It sounds wasteful but is faster overall, because each
  iteration fills the TT and move-ordering tables for the next.
- It's also what makes time control work: you always have a completed result ready.

### 5.5 Piece-square tables (PeSTO)

- [x] Replace material-only eval with **PeSTO's tapered tables** (Chess Programming Wiki, "PeSTO's Evaluation Function").
  Each piece has a middlegame and an endgame value per square.
- [x] **Tapered eval:** blend the two by game phase. Phase = knights x1 + bishops x1 + rooks x2 + queens x4, max 24.
  `score = (mg * phase + eg * (24 - phase)) / 24`.
- [x] Flip the square for one color. The tables are written with a8 first, while this engine uses a1 = 0. `sq ^ 56`
  mirrors the rank.
- [x] Return the score from the side to move's point of view. A sign error here makes the engine play the worst moves.
- PeSTO alone puts a basic engine well ahead of material-only. It's also good enough to bootstrap NNUE training later.

### 5.6 Zobrist hashing and draw detection

- [x] Add `hash: u64` to `Position`. Update it incrementally in `make_move` by XOR-ing out the old and in the new, for
  pieces, side to move, castling rights and the en passant file. Verify against `hash_position` in debug builds.
- [x] **Repetition detection:** keep a `Vec<u64>` of hashes for the game moves (from `position ... moves`) plus the current
  search path. A position repeating within the search is scored as a draw (0). Only look back as far as the halfmove
  clock allows, stepping 2 plies at a time.
- [x] **50-move rule:** `halfmove >= 100` means a draw.
- [x] **Insufficient material:** K vs K, KN vs K, KB vs K are draws.
- Without repetition detection the engine throws away won positions and walks into draws it could avoid.

### 5.7 Transposition table

- [ ] Entry: key (or its upper bits), best move, score, depth, bound (Exact, Lower, Upper), age. Pack it into 16 bytes or less.
- [ ] **Indexing:** for any table size, `((key as u128 * len as u128) >> 64) as usize` gives a uniform index, no power of
  two needed.
- [x] **TT move first** in move ordering. This is most of the TT's value.
- [ ] **TT cutoffs** in non-PV nodes, when `entry.depth >= depth` and the bound allows it: Exact; Lower with
  `score >= beta`; Upper with `score <= alpha`.
- [x] **Mate scores:** store `score + ply` for mating scores and `score - ply` for mated scores, and reverse when reading.
  Otherwise mate distances come out wrong and the engine can shuffle forever instead of mating.
- [ ] **Replacement:** replace if the key differs, the new depth is at least the old depth minus a small margin, the new
  bound is Exact, or the old entry is from a previous search (age).
- [x] Before playing a TT move, check that it's pseudo-legal in the current position. Index collisions happen.

---

## 6. Phase 3: Move ordering and the big selectivity wins

**When:** 12/29 onward. This is where most of the pre-NNUE Elo lives. Add these one at a time, each with its own SPRT test.

### 6.1 Move ordering

Final order, highest first:

1. TT move.
2. Good captures and queen promotions (MVV-LVA, later SEE >= 0).
3. Killer moves (2 per ply).
4. Counter move (the quiet move that refuted the opponent's last move).
5. Other quiets by history score.
6. Bad captures (SEE < 0).

- [ ] **Killers:** store the last 2 quiet moves that caused a beta cutoff at each ply. Try them early at the same ply in
  sibling nodes. Clear the killers for `ply + 1` when entering a node.
- [ ] **History heuristic:** `history[color][from][to]`. On a quiet beta cutoff, add a bonus to the move that caused it and
  subtract it (a malus) from every quiet tried before it. Use the gravity formula to keep values bounded:
  `h += bonus - h * |bonus| / 16384`, with a bonus like `clamp(300 * depth - 250, 0, 2500)` as a starting point.
- [ ] **Counter moves:** `counter[prev_piece][prev_to]` holds a quiet move. Cheap and decent.

### 6.2 Principal variation search (PVS)

- [x] Search the first move with the full window. Search the rest with a null window `(-alpha - 1, -alpha)` to prove
  they're worse. If one unexpectedly scores above alpha, re-search it with the full window.
- With good ordering, most null-window searches fail low quickly. That's where the savings come from.
- Track whether a node is a PV node (`beta - alpha > 1`). Many later techniques behave differently at PV nodes.

### 6.3 Null move pruning (NMP)

Idea: if you can skip your turn and still beat beta, your position is so good that a real move will too.

- [ ] Conditions: not a PV node, not in check, `depth >= 3`, static eval >= beta, side to move has non-pawn material
  (to avoid zugzwang), previous move wasn't a null move.
- [x] With copy-make a null move is easy: copy the position, flip the side, clear the en passant square, update the hash.
- [x] Search `-negamax(null_pos, depth - 1 - R, -beta, -beta + 1)`. Start with `R = 3 + depth / 3`; later add
  `min((eval - beta) / 200, 3)`.
- [x] If the score is >= beta, return it, but not an unproven mate score: return `beta` instead.

### 6.4 Late move reductions (LMR)

Idea: with good ordering, moves late in the list are rarely best, so search them shallower first.

- [x] Precompute `reduction[depth][move_number] = 0.75 + ln(depth) * ln(move_number) / 2.25`.
- [x] Apply to quiet moves after the first few (move number >= 3 at PV nodes, >= 2 elsewhere) when `depth >= 3`.
- [x] Search reduced with a null window. If it beats alpha, re-search at full depth (null window), and if that still beats
  alpha at a PV node, re-search with the full window.
- [ ] Adjustments, added one at a time later: reduce less at PV nodes, when in check, or for moves that give check; reduce
  more when not improving (Phase 6) or at expected cut nodes; adjust by `history / 8192`.

### 6.5 Reverse futility pruning (RFP, also called static null move)

- [x] Not PV, not in check, `depth <= 8`, and `eval - 80 * depth >= beta`: return `eval`. The position is so far above beta
  that a shallow search won't bring it down.
- [x] When a cheaper enemy piece attacks one of ours, ask for 200 more.

### 6.6 Extensions and windows

- [ ] **Check extension:** if the side to move is in check, search one ply deeper. Cheap and important for tactics.
- [x] **Aspiration windows:** from depth 5, search the root with a window of about `prev_score +- 25`. On fail low, lower
  alpha; on fail high, raise beta. Double the window each retry.
- [ ] **Mate distance pruning:** `alpha = max(alpha, -MATE + ply)`, `beta = min(beta, MATE - ply - 1)`. If
  `alpha >= beta`, return `alpha`. Small but free.

### 6.7 Move-loop pruning (quiet moves at low depth)

Only apply these after at least one move has been searched and when the best score isn't a mated score.

- [ ] **Late move pruning (LMP):** at `depth <= 8`, skip remaining quiets after `(3 + depth * depth) / (2 - improving)` quiets.
  Use `improving = 0` until Phase 6.
- [x] **Futility pruning:** at `depth <= 6`, skip quiets when `eval + 100 + 100 * depth <= alpha`. Not in PV nodes or in
  check, and never a move that gives check.

### 6.8 Static exchange evaluation (SEE)

SEE answers "if both sides keep capturing on this square with their cheapest attacker, who comes out ahead?"

- [x] Implement the swap algorithm, including x-rays (a rook behind a rook).
- [x] **Qsearch:** skip captures with SEE < 0.
- [x] **Ordering:** captures with SEE < 0 go after quiets.
- [ ] **Main search:** at low depth, prune quiets with `SEE < -50 * depth * depth` and captures with `SEE < -100 * depth`.

All constants in this phase are starting points. Tune them with SPSA later (Phase 8).

---

## 7. Phase 4: Speed

More nodes per second means more depth in the same time. Doubling speed is worth very roughly 50-70 Elo at short time
controls, less at long ones. Profile first; don't guess.

### 7.1 Measure

- [ ] Track perft NPS (move generation speed) and bench NPS (full engine speed).
- [ ] Profile with `samply` (`cargo install samply`, then `samply record ./target/release/chess-engine bench`) or
  Instruments' Time Profiler. Add a profiling profile to `Cargo.toml` so symbols survive:
  ```toml
  [profile.profiling]
  inherits = "release"
  debug = true
  ```
- [ ] For local testing, build with `RUSTFLAGS="-C target-cpu=native"`. Don't ship those binaries to other machines.

### 7.2 The usual wins, roughly in order of value

- [x] **Magic bitboards for sliders.** Replace ray-walking in `rook_attacks` and `bishop_attacks` with "fancy magics":
  mask the relevant blockers, multiply by a magic number, shift, and look up a precomputed table (about 800 KB for rooks,
  41 KB for bishops). This machine is **Apple Silicon (arm64)**, so PEXT, the x86 BMI2 alternative, isn't available.
  Magics are the right choice here. Find magics at startup by random trial (takes milliseconds) or hardcode published ones.
- [ ] **No heap allocation in search.** `generate_*` currently returns `Vec<Move>`. Replace it with a stack
  `MoveList { moves: [Move; 256], len: usize }`. The maximum number of legal moves in any position is 218.
- [ ] **Pack `Move` into a `u16`:** 6 bits from, 6 bits to, 4 bits flags (promotion piece, castle, en passant, double push).
  Smaller TT entries and move lists.
- [ ] **Staged move generation:** try the TT move before generating anything, then generate captures, then killers, then
  quiets. Many nodes cut off before quiets are ever generated.
- [ ] **Incremental updates in `make_move`:** Zobrist hash (Phase 2) and PST middlegame/endgame sums, so `evaluate`
  doesn't loop over every piece.
- [ ] **Shrink `Position`.** Copy-make copies it every move. A `[u8; 64]` mailbox (piece code, 12 = empty) is smaller
  than `[Option<(Color, Piece)>; 64]`.
- [ ] **Legal move generation with pin and check masks** (optional). Compute pinned pieces and checkers once per node and
  generate only legal moves. Big perft speedup, moderate in search.

---

## 8. Phase 5: Hand-crafted evaluation and tuning

**Decision point:** you can skip most of this phase and go straight to NNUE (Phase 7). PeSTO is enough to generate
first training data. Doing this phase teaches you a lot of chess knowledge, and a tuned hand-crafted eval is a
better base for the first NNUE data. Either path is reasonable.

### 8.1 Eval terms, roughly in order of value

- [ ] **Mobility:** per piece type, count attacked squares not occupied by own pieces and not attacked by enemy pawns.
  Score with a small table per count.
- [ ] **Passed pawns:** bonus by rank, much bigger in the endgame. Extra if the path is free, adjusted by king distance.
- [ ] **King safety:** count attacks on the squares around the king, weighted by attacker type. Add pawn shield and open
  files near the king. Usually the hardest term to get right, and one of the most valuable.
- [ ] **Threats:** minor or major piece attacked by a pawn; hanging pieces.
- [ ] **Bishop pair**, **rook on open or semi-open file**.
- [ ] **Pawn structure:** isolated, doubled, backward, connected or phalanx pawns.
- [ ] **Tempo:** a small bonus for the side to move.
- [ ] **Endgame scaling:** opposite-colored bishops and drawish material (KR vs KB, no pawns) scale the eval toward 0.

### 8.2 Texel tuning

Hand-picking weights doesn't scale. Texel tuning fits all weights at once to real game results.

- [ ] Get labeled positions. Commonly used sets include zurichess's `quiet-labeled.epd` and Andrew Grant's
  `lichess-big3-resolved`. Later, use your own self-play games.
- [ ] Minimize `mean((result - sigmoid(K * eval(pos)))^2)`, where result is 1, 0.5 or 0, and fit `K` first.
- [ ] Use gradient descent (Adam), not the original one-parameter-at-a-time local search. It's orders of magnitude faster.
- [ ] **A good fit for your Python tooling:** add a "trace" mode to the engine that prints, for each position, how many
  times each eval term applies. Then a Python script with numpy runs Adam over those coefficients and writes the
  weights out as a generated Rust file (for example `src/eval_params.rs`).
- [ ] Tune on quiet positions only (not in check, no hanging captures), or resolve each position through qsearch first.

---

## 9. Phase 6: Advanced search

Add these once Phase 3 is solid. Each one interacts with the rest, so SPRT every step and expect some to fail
until constants are re-tuned.

- [ ] **Improving heuristic:** keep a stack of static evals per ply. `improving = eval[ply] > eval[ply - 2]`. When not
  improving, prune and reduce more: RFP margin, LMP count, LMR, NMP.
- [ ] **Internal iterative reductions (IIR):** no TT move and `depth >= 4` means `depth -= 1`. Nodes without a TT move are
  probably not important.
- [ ] **Continuation history:** `cont_hist[prev_piece][prev_to][piece][to]`, for the previous ply and two plies back.
  It captures "this move is good after that move". Needs a search stack recording which piece moved where. Add it to quiet
  ordering and to LMR adjustments.
- [ ] **Capture history:** `capt_hist[piece][to][captured]`, used alongside MVV in capture ordering.
- [ ] **Singular extensions:** when the TT move looks much better than everything else, extend it.
  - Conditions: `depth >= 8`, not root, TT entry depth `>= depth - 3`, TT bound isn't Upper, no mate score.
  - Search every other move with `singular_beta = tt_score - 2 * depth` at depth `(depth - 1) / 2`, with the TT move
    excluded.
  - If that fails low, extend the TT move by 1, or by 2 when it fails low by a wide margin (cap how often this happens).
  - **Multi-cut:** if `singular_beta >= beta`, return `singular_beta`.
  - **Negative extension:** if `tt_score >= beta`, reduce the TT move instead.
  - Search needs an "excluded move" parameter, and it must skip TT cutoffs and TT stores during the excluded-move search.
- [ ] **Correction history:** a table indexed by side to move and pawn-structure hash. It learns how wrong the static eval
  tends to be for that pawn structure and corrects it: `eval = raw_eval + correction[stm][pawn_hash % N] / GRAIN`.
  Update after each search with the gap between search score and raw eval, weighted by depth. Needs an incremental pawn
  hash. Further variants index by non-pawn material or by the previous move.
- [ ] **ProbCut:** at high depth, if a shallow search of a good capture clears `beta + margin`, cut off.
- [ ] **TT in quiescence search:** probe for cutoffs and the best move.
- [ ] **History-adjusted LMR:** reduce good-history quiets less and bad-history quiets more.

---

## 10. Phase 7: NNUE

The single biggest strength jump available. NNUE (efficiently updatable neural network) replaces `evaluate` with a
small neural net. It's fast enough for alpha-beta search because the first layer's inputs are one-hot
(piece, square) features, and a move changes only 2-4 of them. So you update the first layer's output (the
**accumulator**) incrementally instead of recomputing it.

### 10.1 Architecture, simplest first

- [ ] **Start:** `768 -> 128 (x2 perspectives) -> 1`. The 768 inputs are 2 colors x 6 pieces x 64 squares. Use one
  accumulator from White's view and one from Black's, ordered "side to move first" when feeding the output layer.
- [ ] Activation: CReLU (`clamp(x, 0, 1)`) first, then SCReLU (`clamp(x, 0, 1)^2`), which is usually stronger.
- [ ] **Quantize** to integers for speed: i16 first-layer weights and accumulators. Common constants: `QA = 255`,
  `QB = 64`, output scale `400`.
- [ ] **Grow later:** hidden size 256 -> 512 -> 1024+, output buckets by material count, king-square input buckets,
  horizontal mirroring.

### 10.2 Data generation

- [ ] Add `chess-engine datagen` to `main.rs`: multithreaded self-play, 8-9 random plies from the start position for
  variety, then about 5000 nodes per move. Adjudicate decided games early.
- [ ] Record each position's FEN, search score and the final game result. Skip positions in check, positions where the
  best move is a capture or promotion, and mate scores.
- [ ] Start with tens of millions of positions. Strong nets use billions.
- [ ] **Iterate:** net N plays the games that train net N+1. Each round usually gains.
- **Outside data:** training on Stockfish's scores or other public data is allowed here. The engine isn't meant for
  tournaments, so strength matters more than originality.

### 10.3 Training

- [ ] **bullet** (github.com/jw1912/bullet) is the standard trainer, and it's written in Rust. It trains fastest on an
  NVIDIA or AMD GPU; check its README for which backends currently run on a Mac. Its examples include the simple
  architecture above with matching inference code.
- [ ] **Alternative:** a small PyTorch trainer in `python/` using Apple Silicon's MPS backend. Slower and more work, but it
  runs locally and you'd understand every line.
- [x] Training target: a blend of the sigmoid of the search score and the game result (WDL). In use: 90% Stockfish
  score, 10% result, which beat 70/30 (12/30 in the test log).

### 10.4 Inference in the engine

- [ ] Embed the net with `include_bytes!` and align it to 64 bytes. No runtime file loading needed.
- [ ] **Copy-make fits NNUE well:** keep an accumulator stack indexed by ply, separate from `Position` (each accumulator is
  `2 x hidden x i16`, 1 KB at 256 hidden). At each move, the child accumulator = parent + added features - removed features.
- [ ] **Mirror bullet's example inference code exactly.** Quantization or perspective mismatches between trainer and engine
  are the most common NNUE bug. Test by comparing the engine's eval of a few FENs against the trainer's output.
- [ ] Write the dot products as simple `i16`/`i32` loops first and check the compiler auto-vectorizes them (it usually does).
  Hand-written NEON via `std::arch::aarch64` comes later, and only if profiling says so.

---

## 11. Phase 8: Scaling and polish

- [ ] **Lazy SMP (multithreading):** N threads run the same iterative-deepening search on the same root and share the TT.
  They naturally diverge and help each other through TT entries. The main thread handles time and output.
  - The shared TT must be safe across threads: store each entry as `AtomicU64` pairs with relaxed ordering, and check
    integrity with the XOR trick (store `key ^ data`).
  - Each thread gets its own history, killers and search stack.
- [ ] **Advanced time management:** (Adrian asked to come back to this)
  - Scale the soft limit by the fraction of nodes spent on the best root move (more nodes on it means more confidence,
    stop earlier). Done 12/30, see the test log.
  - Stop earlier when the best move has been stable for several iterations.
  - Extend when the score drops sharply.
- [ ] **SPSA tuning** of every search constant (margins, reductions, history bonuses). OpenBench has it built in. Needs
  tens of thousands of games per run, but reliably finds Elo.
- [ ] **Syzygy endgame tablebases:** perfect play with few pieces. WDL probes in search, DTZ at the root. Requires a
  dependency, either the Fathom C library through FFI or a Rust crate such as `shakmaty-syzygy`. Decide when you get here.
- [ ] **Chess960 (FRC) support:** needed for FRC rating lists. If you might want it, note that castling encoded as
  "king moves two squares" doesn't generalize; engines usually encode castling internally as "king captures own rook".
- [ ] **Release:** GitHub releases with binaries, a clean UCI log, no crashes, no time losses. Then submit to rating lists
  (CCRL, CEGT) for an official rating.

---

## 12. Elo leaks: bugs that silently cost strength

Each of these lets the engine play "fine" while losing games it shouldn't. Run down this list when something feels off.

- [ ] Anything other than UCI on stdout in UCI mode. GUIs may disconnect or misparse it.
- [ ] Losses on time: no Move Overhead, clock checked too rarely, or `stop` not handled while searching.
- [ ] No `bestmove` printed after a stop or at very low depth.
- [ ] Eval sign error: not from the side to move's view.
- [ ] Mate scores in the TT not adjusted by ply.
- [ ] Stalemate scored as checkmate, or the reverse.
- [ ] Repetitions or the 50-move rule not detected, so won positions get drawn.
- [ ] Null move that forgets to clear the en passant square or its hash key.
- [ ] Zobrist en passant key included inconsistently (sometimes on every double push, sometimes only when a capture is
  possible).
- [ ] TT move played without checking it's legal in the current position.
- [ ] Missing castling-rights update when a rook is captured on its home square.
- [ ] Missing underpromotions.
- [ ] History tables that grow without bound (no gravity formula) and overflow `i16`.
- [ ] Debug-only panics hiding in release logic: `bb - 1` with `bb = 0`, magic multiplication without `wrapping_mul`.
  Debug builds panic on these; release builds silently wrap.
- [ ] A "speed only" change that moves the bench node count.

---

## 13. Code changes this roadmap will force

The current stubs are shaped for learning, not for a strong engine. Expect these changes, roughly in this order:

1. **`main.rs`:** add `bench` (Phase 0), later `datagen` (Phase 7).
2. **`uci.rs`:** search on a separate thread with an `Arc<AtomicBool>` stop flag (Phase 1).
3. **`search.rs`:** replace the free functions with a `Searcher` struct (or `ThreadData`). It holds the TT reference,
   killers, histories, eval stack, PV table, node count, stop flag and time limits. `negamax` becomes a method.
   `search(pos, depth)` becomes `search(pos, limits, game_history)`.
4. **`position.rs`:** add `hash: u64`, later a pawn hash and incremental PST sums. Possibly shrink the mailbox.
5. **`movegen.rs`:** `Vec<Move>` becomes a stack `MoveList`, and `Move` becomes a packed `u16` (Phase 4).
6. **`attacks.rs`:** ray-walking becomes magic bitboards (Phase 4).
7. **`tt.rs`:** `Vec<Option<TTEntry>>` becomes packed entries, then atomics for multithreading (Phases 4 and 8).
8. **`eval.rs`:** weights move into a parameter table the Texel tuner can regenerate (Phase 5), then NNUE replaces most
   of it (Phase 7). Keep the hand-crafted eval around for datagen and comparison.

---

## 14. Rust notes for this project

- **Stop flag across threads:** `Arc<AtomicBool>`. The UCI thread calls `stop.store(true, Ordering::Relaxed)`; the search
  checks `stop.load(Ordering::Relaxed)` every 2048 nodes. `Arc` is a thread-safe shared pointer, and `AtomicBool` is a
  bool many threads can read and write without a lock.
- **Spawning the search:** `std::thread::spawn(move || { ... })` and keep the `JoinHandle` so a new `go` waits for the
  old search to finish. For Lazy SMP, `std::thread::scope` lets threads borrow shared data without `Arc`.
- **Timing:** `std::time::Instant::now()` and `elapsed()`.
- **Precomputed tables:** use `const fn` to build attack tables at compile time, or `std::sync::OnceLock` to build them
  once at startup. Both avoid the explicit `init_tables()` call.
- **Overflow:** debug builds panic on integer overflow, release builds wrap. Use `wrapping_mul` and `wrapping_sub`
  where wrapping is intended (magic indexing, PRNG).
- **Bounds checks:** indexing `[T; 64]` with `sq as usize` adds a check. The compiler often removes it when it can prove
  the index is in range. Only reach for `get_unchecked` (unsafe) if profiling shows a hot spot.
- **No dependencies needed** until tablebases (Phase 8). The Zobrist PRNG, move list, magics and NNUE inference are all
  small enough to write yourself.
- **Release builds for anything performance-related.** Debug builds are 10-50x slower and will make perft and testing feel
  broken.

---

## 15. Resources

- **Chess Programming Wiki** (chessprogramming.org): the reference for every technique named here. Look up the pages for
  PeSTO, Texel's Tuning Method, Magic Bitboards, Late Move Reductions, Null Move Pruning, SEE and Lazy SMP.
- **Readable engine source to compare against:**
  - Rust: Viridithas, Akimbo, Black Marlin.
  - C: Ethereal, Weiss, Berserk. Ethereal is especially well commented.
  - C++: Stockfish, once you're advanced. Dense but the state of the art.
- **Rust learning path:** the Rustic chess engine and its accompanying book, written for people learning Rust and engines
  together.
- **Tools:** fastchess, cutechess-cli, OpenBench, bullet, Stockfish (perft reference).
- **Community:** the Engine Programming and Stockfish Discord servers are where most engine developers discuss these
  techniques and share test results.

---

## 16. Test log

**Plan from 12/30**, one change per test: 1. retune the pruning margins for the new network (reverse futility done: 80 stays, plus 200 under threat), 2. time management (first change done),
3. a rating check against Stockfish (done, about 2940), 4. king buckets (tried, left out), 5. a 512 network, 6. Lazy SMP. Details in [NNUE.md](NNUE.md).

Record every SPRT test here, including failures. Failed ideas are worth remembering so you don't retry them blindly.

| Date | Change | Bounds | TC | Result | Elo +- | Games | Bench |
|---|---|---|---|---|---|---|---|
| 12/26 | Transposition table, Zobrist, draw detection | fixed 200 games | 4+0.04 | Better | +191 (+150 to +237) | 200 | |
| 12/26 | Killer moves and null move (tested together) | fixed 200 games | 4+0.04 | Better | +160 (+115 to +210) | 200 | 3822691 |
| 12/26 | Rating check against Stockfish 19, `UCI_Elo` 2200, book off | fixed 400 games | 8+0.08 | About 2150 | -41 (+-33) vs SF 2200; -65 without SF's 23 time forfeits | 400 | 3822691 |
| 12/26 | Magic bitboards | SPRT 0/10, H1 accepted | 8+0.08 | Keep | +80 (+-28) | 400 | 3822691 |
| 12/26 | Late move reductions | SPRT 0/10, H1 accepted | 8+0.08 | Keep | +202 (+-43) | 206 | 756463 |
| 12/26 | Reverse futility pruning | SPRT 0/10, H1 accepted | 8+0.08 | Keep | +49 (+-21) | 656 | 678396 |
| 12/27 | Rating check against Stockfish 19, `UCI_Elo` 2200, book off | fixed 400 games | 8+0.08 | About 2240 | +37 (+-33) vs SF 2200; no time forfeits | 400 | 678396 |
| 12/27 | Late move pruning | SPRT 0/10, H0 accepted | 8+0.08 | Reverted | -195 (+-43) | 206 | 529471 |
| 12/27 | Passed pawn bonus | SPRT 0/10, stopped by hand at LLR -2.77 | 8+0.08 | Left out | -15 (+-14) | 1422 | 681775 |
| 12/27 | Stop starting new depths past 60% of the soft time | SPRT 0/10, H1 accepted | 8+0.08 | Keep | +52 (+-20) | 502 | 678396 |
| 12/27 | Texel-tuned piece-square tables, fit to game results only (32,000 self-play games) | SPRT 0/10, H0 accepted | 8+0.08 | Reverted: two halves of the data gave different numbers, so mostly noise | -92 (+-32) | 328 | 712936 |
| 12/27 | Texel-tuned piece-square tables, fit to 30% game result and 70% search score | SPRT 0/10, stopped by hand at LLR -1.75 | 8+0.08 | Reverted: no measurable gain | -6 (+-13) | 1640 | 718950 |
| 12/28 | Opening book checked by Stockfish instead of our engine, both sides using their book | SPRT 0/10, stopped by hand at LLR 0.54 | 8+0.08 | Keep: not proven, but Stockfish prefers its moves | +8 (+-15) | 1258 | 678396 |
| 12/28 | Keep the best move of a search cut off by the clock (first match with 500 openings) | SPRT 0/10, stopped by hand at LLR 0.20 | 8+0.08 | Left out: no clear gain, retry after NNUE. 16 games lost on time while the Mac slept, split 8-8 | +5 (+-14) | 1158 | 678396 |
| 12/28 | Check extensions (one ply, up to twice the normal depth) | 1,000 fixed games plus 770 from an SPRT 0/10 run spoiled by sleep (time losses left out) | 8+0.08 | Left out: no gain, finds mates at a lower depth but searches far more positions | -4 (+-12) | 1770 | 749217 |
| 12/28 | Speed: stand pat before generating moves, captures-only generator, running evaluation score, sort without allocating. 1.25M to 5.3M nodes per second. A fixed-size move list was 2.5% slower than `Vec`, left out | SPRT 0/10, H1 accepted | 8+0.08 | Keep | +211 (+-44) | 210 | 678396 |
| 12/28 | NNUE round 1: 768 -> 256x2 -> 1, trained on 12.1M self-play positions (30% result, 70% search score). 4.2M instead of 5.3M nodes per second | SPRT 0/10, H1 accepted | 8+0.08 | Keep | +39 (+-20) | 928 | 531055 |
| 12/28 | NNUE round 2: same network, trained on 35.9M positions, 23.8M of them played by the round 1 engine | SPRT 0/10, H1 accepted | 8+0.08 | Keep. Also +319 (+-70) against the PeSTO engine, 200 games | +343 (+-66) | 172 | 439633 |
| 12/28 | Rating check against Stockfish 19, `UCI_Elo` 2700, book off | fixed 200 games | 8+0.08 | About 2700 | +3 (+-40) vs SF 2700; no time forfeits | 200 | 439633 |
| 12/28 | NNUE round 3: same network, trained on 61.3M positions, 25.4M of them played by the round 2 engine | SPRT 0/10, H1 accepted | 8+0.08 | Keep | +175 (+-41) | 232 | 417919 |
| 12/28 | Rating check against Stockfish 19, `UCI_Elo` 2850, book off | fixed 200 games | 8+0.08 | About 2760 | -89 (+-38) vs SF 2850; no time forfeits. In 52 games it scored itself +4 or more and didn't win; full-strength Stockfish called 32 of those peak positions about equal | 200 | 417919 |
| 12/28 | Against a lone king, without pawns: a formula (drive the king to the edge, bring ours closer) instead of the network | SPRT 0/10, stopped by hand at LLR -1.96 | 8+0.08 | Finishes simple wins: 432 of 440 test positions instead of 301. No measurable gain in games. In 1,741 positions from the match the engines never chose a different move with 10 or more pieces left, and Stockfish never called the new move clearly worse | -11 (+-13) | 998 | 417919 |
| 12/29 | NNUE round 4: same network, trained on 87.1M positions, 25.8M of them played by the round 3 engine with the lone-king formula | SPRT 0/10, H1 accepted | 8+0.08 | Keep | +52 (+-22) | 624 | 487582 |
| 12/29 | NNUE with 8 sets of output weights, chosen by pieces left. Same data as round 4 | SPRT 0/10, stopped by hand at LLR 2.41 | 8+0.08 | Keep | +26 (+-16) | 980 | 621281 |
| 12/29 | Rating check of NNUE with 8 output sets against Stockfish 19, `UCI_Elo` 2850, book off | fixed 400 games | 8+0.08 | About 2830 | -22 (+-28) vs SF 2850; no time forfeits. In 102 games it scored itself +4 or more and didn't win; full-strength Stockfish called 72 of those peak positions about equal | 400 | 621281 |
| 12/29 | Score two drawn endings against a lone king as 0 instead of asking the network: two knights, and bishop with edge pawn when the bishop can't control the promotion corner and the king is on or next to it | SPRT 0/10, stopped at 1,000 games as planned, LLR 0.32 | 8+0.08 | Keep: no measurable gain or loss in games. Of 360 won test positions, 0 instead of 15 were drawn by entering one of these endings. Simple wins still 432 of 440, same speed. Checked all 72,720 bishop positions: always a draw | +5 (+-13) | 1000 | 621281 |
| 12/30 | NNUE trained on Stockfish 19's scores (1,000 nodes) of the same 87M positions; target still 70% score, 30% result | SPRT 0/10 | 8+0.08 | Keep: passed, LLR 2.98 | +88 (+-28) | 376 | 341047 |
| 12/30 | Same, but the target is 90% score, 10% result; against the 70/30 network | SPRT 0/10 | 8+0.08 | Keep: passed, LLR 2.97 | +35 (+-17) | 858 | 367987 |
| 12/30 | Same, but the target is 100% score, no results; against the 90/10 network | SPRT 0/10, stopped at 1,000 games as planned, LLR 0.17 | 8+0.08 | Left out: no clear gain, 90/10 stays | +5 (+-14) | 978 | 334937 |
| 12/30 | Reverse futility margin 40, 60, 100 and 120 instead of 80 per depth, for the new network's scale | fixed 1,200 games each (60: 2,400) | 15,000 nodes per move | 80 stays: 60, 80 and 100 are about equal, 40 and 120 look worse. No real match played | 40: -13 (+-15), 60: +3 (+-11), 100: -1 (+-14), 120: -15 (+-14) | 6000 | 367987 (80) |
| 12/30 | Thinking time follows the share of the last depth's nodes spent on the best move: 0.5 times the usual time when all of them were, up to 2 times when few were | SPRT 0/10, stopped at 1,000 games as planned, LLR 1.61 | 8+0.08 | Keep: no verdict, but clearly leaning better. No time losses. In 1,140 positions the move changed later in 48% of those with a share under 20%, and in 9% of those over 97% | +15 (+-13) | 978 | 367987 |
| 12/30 | Rating check of the 90/10 network with the timing change against Stockfish 19, `UCI_Elo` 2950, book off | fixed 400 games | 8+0.08 | About 2940 | -8 (+-27) vs SF 2950; no time forfeits | 400 | 367987 |
| 12/30 | King buckets: 4 sets of first-layer weights per side, picked by the zone of its own king (home ranks files a-c, d-f, g-h, or further up); trained like the 90/10 network | SPRT 0/10, stopped at 1,000 games as planned, LLR -2.02 | 8+0.08 | Left out: no verdict, but leaning worse. Held-out error about 2% lower, speed about 3-4% lower | -14 (+-16) | 1000 | 337345 |
| 12/30 | Careful reverse futility pruning, quick tests: A. off when a cheaper enemy piece attacks one of ours, B. only up to depth 4, 5 or 6, C. only if the enemy's best captures still leave us past the margin | fixed 1,200 games each | 15,000 nodes per move | Left out: none better. C finds some better moves but needs 2.9 times the nodes for the same depth. No real match played | A: -5 (+-14), B: -9 (+-7), -6 (+-6), -2 (+-5), C: -97 (+-16) | 6000 | A: 399728 |
| 12/30 | Reverse futility pruning asks for 200 more when a cheaper enemy piece attacks one of ours | SPRT 0/10, stopped at 1,000 games as planned, LLR 1.23 | 8+0.08 | Keep: no verdict, but leaning better, same speed. In fast games (15,000 nodes, 3,600 games) +9 (+-8); 50 and 100 instead of 200 gave +3 and +4 (+-14) | +12 (+-13) | 1000 | 369904 |
| 12/30 | Quiescence skips captures that lose material (static exchange evaluation, `src/see.rs`). Half the nodes at depth 7, 27% fewer at depth 12, same nodes per second | SPRT 0/10, stopped at 1,000 games as planned, LLR 0.77 | 8+0.08 | Keep: no verdict, leaning slightly better: 200 W, 178 L, 623 D. In quick games (100,000 nodes, 1,200 games) +39 (+-14), so those overstated it. Average depth 17.4 instead of 17.2, same time per move. Move accuracy 96.8 against 96.7 (about 640 moves each), no difference | +8 (+-13) | 1001 | 185232 |
| 12/31 | Main search tries captures that lose material after the quiet moves and reduces them like late quiet moves. 36% fewer nodes at depth 12, same nodes per second | SPRT 0/10, stopped at 1,000 games as planned, LLR 1.79 | 8+0.08 | Keep: no formal verdict, leaning better: 224 W, 173 L, 603 D. Quick games (100,000 nodes, 1,200 games each): +12 (+-14); only moving them, without reducing, needs 9% more nodes and lost to this version by 14 (+-14). Average depth 17.6 instead of 17.5, same time per move. Move accuracy 96.8 against 96.3 (about 360 moves each), within the noise | +18 (+-14) | 1000 | 154242 |
| 12/31 | Principal variation search: every move after the first is searched with a zero window, and again with the full window only if it beats alpha. 9% fewer nodes at depth 12, about 14% more nodes per second | SPRT 0/10, passed after 512 games, LLR 2.95 | 8+0.08 | Keep: better, 131 W, 60 L, 321 D. Matches that stop early on a pass tend to overstate the gain. Quick games (100,000 nodes, 1,200 games) +21 (+-13). Average depth 18.4 instead of 17.6, same time per move. Bad positions: 55 win chance lost instead of 90. Move accuracy 96.8 against 96.5 (about 365 moves each), within the noise | +48 (+-19) | 512 | 101590 |
| 12/31 | Aspiration windows: from depth 5 the root is searched within 40 of the last depth's score first, doubling the room on the side that fails. About 11% fewer nodes at depth 15 and 16% at depth 17 on a typical position, same nodes per second | SPRT 0/10, passed after 332 games, LLR 2.97 | 8+0.08 | Keep: better, 99 W, 30 L, 203 D. Matches that stop early on a pass tend to overstate the gain. Quick games (100,000 nodes, 1,200 games) +47 (+-13). Average depth 19.2 instead of 18.3, same time per move. Most of that depth comes from the table kept between moves: at 600,000 nodes +1.0 plies with it, +0.4 with a cleared one. Move accuracy 97.1 against 97.0 (about 360 moves each), no difference | +73 (+-23) | 332 | 118476 |
| 12/31 | The search tests whether a move is legal only when it is about to play it, instead of testing all moves first. Same search (identical on 904 positions), about 30% more nodes per second | SPRT 0/10, passed after 622 games, LLR 2.95 | 8+0.08 | Keep: better, 116 W, 59 L, 447 D. Matches that stop early on a pass tend to overstate the gain. No quick games: with equal nodes both versions play the same. Average depth 19.7 instead of 19.0, same time per move. Move accuracy 97.0 against 96.7 (about 310 moves each), within the noise | +32 (+-14) | 622 | 118476 |
| 12/31 | Transposition table keeps 4 results per slot and replaces the least useful one (depth, minus 4 for every search since), instead of always overwriting. Same nodes per second | SPRT 0/10, stopped at 1,000 games as planned, LLR 0.54 | 8+0.08 | Keep: no verdict, leaning slightly better: 156 W, 137 L, 708 D. Quick games (100,000 nodes, 1 MB table, 1,200 games) +14 (+-13). Average depth 20.4 instead of 19.8, same time per move. Move accuracy 97.3 against 97.2 (about 830 moves each), no difference | +7 (+-12) | 1001 | 118473 |
| 12/31 | Quiescence uses the transposition table: read once standing pat fails, results stored with depth 0 | SPRT 0/10, stopped at 1,000 games as planned, LLR 0.06 | 8+0.08 | Left out: about even, 176 W, 166 L, 658 D. Quick games at 1+0.01 (1,200 games) -1 (+-13). Average depth 20.1 instead of 20.0, same time per move. Move accuracy 97.2 against 96.5 (about 450 moves each), within the noise. Reading the table at every quiescence node made ten engines at once 15-20% slower | +3 (+-12) | 1000 | 125689 |
| 12/31 | On a clock, stop at depth 8 when only one move is legal. Every other search is identical (904 positions) | fixed 1,200 games | 1+0.01 | Keep: no measurable difference, 259 W, 278 L, 663 D, no problem games. No real match played: forced moves take 0.4% of the thinking time, far too little for one to show. Part of the saving is probably lost, because thinking about a forced move also fills the table for the next one (not measured) | -6 (+-12) | 1200 | 118473 |
| 12/31 | Draws are also spotted at depth 0, and in quiescence when too little material is left to win. Same nodes per second | fixed 1,200 games | 100,000 nodes per move | Keep: no measurable difference, leaning slightly better, 274 W, 257 L, 669 D, no problem games. No real match played: draws were missed in 0.26% of the depth 0 nodes in endgames and 0.01% elsewhere, too little for one to show | +5 (+-11) | 1200 | 117817 |
| 12/31 | Everything from the search review together (`docs/SEARCH-REVIEW.md`): `bin/engine-draw0` against `bin/engine-threat`, the version before it | fixed 400 games | 8+0.08 | Much better: 204 W, 6 L, 190 D, no problem games. Average depth 20.0 instead of 17.0, same time per move. Move accuracy 97.5 against 96.2 (about 450 moves each). Self-play, so expect less against other engines | +189 (+-23) | 400 | 117817 |
| 12/31 | Rating check of `bin/engine-draw0` (everything from the search review) against Stockfish 19, `UCI_Elo` 3050, book off | fixed 400 games | 8+0.08 | About 3090 | +43 (+-26) vs SF 3050: 157 W, 108 L, 135 D; one time forfeit, by Stockfish. About 150 more than the last check (2940), against +189 in self-play | 400 | 117817 |
| 12/31 | Network trained with every stuck-king position (d-f file of the back two ranks, can't castle, enemy queen on, 14+ pieces; 3.8% of the data) used 4 times per epoch. Otherwise like the 90/10 network | no games: held-out check and move test | 100,000 nodes per move | Left out, no match played. Held-out error 6.3% lower with a stuck king but 1.7% higher elsewhere (limit set before: 1%). Moves on random held-out positions, graded by Stockfish: no difference, with a stuck king +0.02% win chance (+-0.23), without -0.09% (+-0.17). The known bad positions looked much better (36 instead of 73 lost at 10 s), but they were picked because the old network failed there | none | 0 | 123109 |
| 12/31 | When time runs out partway through a depth, play the better move it has already found instead of the last finished depth's. Searches that aren't cut off are identical (904 positions) | fixed 1,200 games | 1+0.01 | Keep: no measurable difference, leaning slightly better: 275 W, 245 L, 680 D, no problem games. No real match played, the effect is too small: of 2,000 searches stopped early it changed the move in 1.8%, gaining 2.2% win chance (+-2.1) each time, and only about 4% of the bot's moves are stopped early | +9 (+-12) | 1200 | 117817 |
| 12/31 | Futility pruning: at depth 1-6, skip later quiet moves that give no check when the evaluation plus 100 * (depth + 1) still doesn't beat alpha. `bin/engine-futile` against `bin/engine-keep`. Before the match: 22% of nodes were under such moves, and 1 in 80,000 of them beat alpha | SPRT 0/10, passed after 732 games, LLR 2.98 | 8+0.08 | Keep: passed, better, 136 W, 79 L, 517 D, no problem games. Matches that stop early on a pass tend to overstate the gain. Average depth 20.5 instead of 20.2, same time per move. About 11% fewer nodes per second, because the skipped nodes were the cheapest. Move accuracy 97.6 against 97.4 (about 390 moves each), within the noise | +27 (+-13) | 732 | 105198 |
| 12/31 | Also skip quiet moves that give a piece away at depth 1-6: static exchange evaluation below -80 * depth, no check. `bin/engine-loss` against `bin/engine-futile` | SPRT 0/10, stopped at 1,000 games as planned, LLR 0.41 | 8+0.08 | Keep: no verdict, leaning slightly better: 176 W, 160 L, 664 D, no problem games. Average depth 20.2 instead of 20.1, same time per move, about 12% fewer nodes per second. Move accuracy 97.2 against 97.1 (about 385 moves each), no difference | +6 (+-12) | 1000 | 94992 |
