# chess-engine

Rust UCI chess engine (bitboards, copy-make). Learning project, schedule in `docs/PLAN.md`, strength plan in `docs/ROADMAP.md`.

Current work list with evidence, loaded automatically (keep its status column up to date):
@docs/SEARCH-REVIEW.md

## Rules
- Squares a1=0..h8=63; White=0, Black=1. UCI mode: stdout carries only UCI, debug to stderr.
- Perft must stay correct: run `cargo test --release -- --ignored` after any movegen/make_move change.
- Measure search/eval changes (see ROADMAP golden rules); one change per test.
- Commits: no Claude co-author trailer.
- User is new to Rust, knows Java: write code, then explain in small pieces with one concrete example.

## Commands
- `cargo build --release`, `cargo test`, `cargo test --release -- --ignored`
- `./target/release/chess-engine perft <depth> [fen]`
- `./target/release/chess-engine bench` (node count must not change on speed-only edits)
