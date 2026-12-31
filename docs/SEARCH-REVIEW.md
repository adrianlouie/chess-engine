# Search review (2026-12-30)

Review of the search, pruning and evaluation of `bin/engine-threat` (commit 29e0c7e, bench 369904). Loaded at startup
through `CLAUDE.md`. **Update the status column when an item changes**, and put match results in the test log in
[ROADMAP.md](ROADMAP.md).

Numbers come from counters in a scratch copy with the same bench: 80 positions from training games at depth 13-14 and the
10 bad positions from `data/nnue/scripts/positions/bad.py` at depth 14-15. Percentages overlap, so don't add them up.
Expected Elo is a guess until a match has been played.

**The list was finished on 2026-12-31:** every item is done, only item 6 was left out. The final version is
`bin/engine-draw0`, bench 117817. Together the changes gained +189 (+-23) over `bin/engine-threat` in 400
games at 8+0.08 (204 W, 6 L, 190 D), with 3 plies more depth in the same time. That is self-play: expect less against
other engines.

## Work list, one change and one match each

| # | Change | Evidence | Expected | Status |
|---|---|---|---|---|
| 1 | Quick tests with 100,000 nodes a move instead of 15,000 | 15,000 nodes finish depth 6-7, real moves about 16 (100,000: 11, 400,000: 14) | better decisions | done: new default in `fastgames.sh` |
| 2 | Skip losing captures in quiescence, needs SEE | 21-24% of all nodes are under them, about 0.5% of them raised alpha | +10 to +25 | done, kept: +8 (+-13) in 1,001 games, no verdict; +39 (+-14) in quick games. `bin/engine-see`, bench 185232 |
| 3 | Main search: losing captures after the quiet moves | 25-37% of nodes are under them, about 2% raised alpha. They score above 100,000, killers 90,000 | +10 to +25 | done, kept: +18 (+-14) in 1,000 games, no formal verdict. `bin/engine-late-lmr`, bench 154242. Only moving them (`bin/engine-late`) needs 9% more nodes; moving them and reducing them like late quiet moves (`bin/engine-late-lmr`, bench 154242) needs 36% fewer at depth 12. Quick games: +12 (+-14) against the baseline, +14 (+-14) against only moving them |
| 4 | Search every later move with a zero window first (PVS) | late full-window moves that fail use 20-24% of nodes, 96% of them fail | +5 to +20 | done, kept: passed its match, +48 (+-19) after 512 games. `bin/engine-pvs`, bench 101590: 9% fewer nodes at depth 12, about 14% more nodes per second, bad positions 55 instead of 90, +21 (+-13) in quick games. Follow-up: see 4b |
| 4b | Aspiration windows: from depth 5, first search the root only within 40 of the last depth's score | on 80 positions 11% fewer nodes at depth 15 and 16% at depth 17 on a typical one; windows from 15 to 60 are about equal | +5 to +15 | done, kept: passed its match, +73 (+-23) after 332 games. `bin/engine-asp`, bench 118476. Bad positions 58 instead of 55. Quick games +47 (+-13). In games it gets 0.9 plies deeper, mostly thanks to the table kept between moves |
| 5 | Test legality only when a move is played | `remove_illegal` takes 34% of search time | +10 to +25 | done, kept: `bin/engine-lazy`, bench 118476 as before: same search on 904 positions (`identical.py`), about 30% more nodes per second. Passed its match, +32 (+-14) after 622 games |
| 6a | Keep 4 results per table slot and replace the least useful one (depth minus 4 for every search since) | depth on consecutive game moves, 600,000 nodes, 8 MB (`ttsize.py`): +0.45 plies (+-0.2); doubling the memory gives only +0.14 (+-0.16) | +10 to +20 | done, kept: +7 (+-12) in 1,001 games, no verdict. `bin/engine-group`, bench 118473, same nodes per second, 0.5 plies deeper in games. Bad positions 71 instead of 58 (one move). Quick games with a 1 MB table +14 (+-13) |
| 6 | Use the transposition table in quiescence | 17-18% of its nodes had a usable result, about 13% of all nodes | 0 to +10 | left out: +3 (+-12) in 1,000 games, about even. `bin/engine-qtt`, bench 125689, code in `bin/qsearch-table.patch`. The table is only read after standing pat fails: reading it at every quiescence node made ten engines at once 15-20% slower (memory), and cost 0.3 plies. With equal time (`ttime.py`) about +0.1 plies. Bad positions 57 instead of 71. Quick games at 1+0.01: -1 (+-13). Idea left: ask the processor to load the slot right after `make_move` (prefetch), about 5% faster but needs `unsafe` |
| 7 | Don't think about a move when it is the only legal one | 30.8 s with 300 s left, but only 0.4% of thinking time in a match | 0 to +2 | done, kept: `bin/engine-forced`, bench 118473 as before: on a clock it stops at depth 8 when only one move is legal. All other searches identical (904 positions). Too small for a real match to measure, so only quick games at 1+0.01: -6 (+-12), no measurable difference |
| 8 | Check for draws at depth 0 too | missed in 0.26% of those nodes in endgames, 0.01% elsewhere | 0 to +3 | done, kept: baseline now `bin/engine-draw0`, bench 117817: `is_draw` before quiescence, and in quiescence the check for too little material left. Same speed, same bad positions. Quick games +5 (+-11), no measurable difference; too small for a real match |

Examples:
- 2 and 3: in `4k3/8/4p3/3p4/8/8/8/3QK3 w - - 0 1`, Qxd5 gives a queen for a pawn.
- 7: `6k1/6p1/Q1p2rrp/3p4/PP2p3/4P1P1/5P1P/2R2RKq w - - 3 27`, only Kxh1 is legal.
- 8: `7k/8/8/8/4b3/8/4p3/4K3 w - - 0 1`, Kxe2 is a dead draw. Depth 1 says -161, depth 2 says 0. `negamax` goes to
  `quiescence` at depth 0 before it calls `is_draw`.

Risks:
- 2: may miss a sacrifice at the very end of a line. 3: finds real sacrifices later.
- 5: mate, stalemate and the move number used for reductions must count legal moves only.
- 6: a different position always overwrites a slot in `tt.rs`, so shallow results would push out deep ones.

Quick tests still overstate search changes at 100,000 nodes: item 2 gained +39 (+-14) there and +8 (+-13) in the real match,
where it reached only 0.2 plies more depth on average (0.4-0.5 in the first 20 moves). Use them to find bad versions, not
to predict the gain. Items 4 and 4b went the other way: +21 and +47 in quick games, +48 and +73 in the real matches. When comparing
the depth two versions reach, keep the table from move to move, as in a game: starting each position with an empty one hid
most of what 4b gains.

## Reverse futility pruning (RFP): leave it alone for now

- Versions A, B and the softer A (now in use) were written correctly. C was too strict: after a free enemy capture it still
  asked for the full margin, although we are to move and could save the piece.
- The quick tests of A, B, C and of the margins ran at depth 6-7, where RFP (depth 8 and below) covers almost the whole
  search. Version B6 searched 75 of 80 positions exactly like the baseline, so that test said little. At 400,000 nodes B6
  still changed no move and B4 changed 2, so neither is worth a retest.
- About 0.2% of sampled prunes were wrong, almost never by 100 or more, and close calls were wrong about equally often at
  every game stage. So 80 per depth fits the network. The engine's own search judged this, so it can't show the network's
  own blind spots.
- The threat rule works: the prunes it blocks would be wrong in 2-7% of cases.
- Only form left to try: also count undefended pieces attacked by an equal or bigger piece (a rook hitting a loose
  knight). At most about +5.

## Checked, nothing to do

- Network updates for null moves, king moves, castling, promotions and en passant are correct (code and tests).
- Mate scores in the table, repetition below the root and null move: no problem found.
- Sorting quiet moves by piece-square gain: no better than the current order (average place of the best one 9.5, now 8.8).
- Table scores as a guard for RFP: that case almost never happens.
- Bishop, knight and pawn against a king scores lower (647) than without the pawn (about 1370), so the engine may give the
  pawn away. Rare; in the one position tried it still found a mate.
- King safety training stays as planned: enemy pieces near the king barely predict wrong prunes, so an RFP rule is
  unlikely to replace it.
