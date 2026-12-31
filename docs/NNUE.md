# NNUE plan

Goal: replace the PeSTO evaluation with a small neural network. Rounds 1 to 4 were trained on this engine's own games.
That is not a rule: Stockfish's scores and outside data are fine if they make the engine stronger.
Why: evaluation is the main weakness, king danger above all. PeSTO scores each piece on its own, so it can't
see that a queen *near* a bare king is worth more. A network can learn such combinations.

## The network

`768 -> 256 (for each side) -> 1`, with 8 sets of output weights

- **768 inputs**: 2 colors x 6 pieces x 64 squares. An input is 1 if that piece stands there, otherwise 0.
- **256 numbers per side** (the *accumulator*): the board seen from White's side and from Black's side.
- **Output**: the side to move's 256 first, then the opponent's 256, combined into one score.
- **8 output sets**: the number of pieces left picks one, `(pieces - 2) / 4`. 2-5 pieces use the first, 30-32 the last.
- **Activation**: SCReLU, `clamp(x, 0, 1)^2`.
- **Whole numbers in the engine**: weights are multiplied by 255 (first layer) and 64 (output) and rounded.
  Score = output x 400 centipawns.

Example of why it is fast: after Ng1-f3 only two inputs change. The engine subtracts the 256 numbers for "knight on
g1" and adds those for "knight on f3". It is the running-score trick again, with 256 totals instead of one.

## Steps

1. **Data generator** (`src/datagen.rs`)
   - Start from real named openings, not random moves. The 500 test openings are left out.
   - About 4000 nodes per move. The number varies at random, so games from one opening differ.
   - Drop a whole game when a side was clearly winning but the 50-move rule made it a draw.
2. **Data**: 10 million positions or more. Runs at low priority so the Lichess bot keeps its speed.
3. **Trainer** (`python/train_nnue.py`, PyTorch on the Mac's GPU)
   - Target: 70% search score, 30% game result. Since 12/30 90% Stockfish score, 10% result (see the results).
   - Keep 5% of the *games* aside. Check: the network must predict them better than PeSTO does.
4. **Engine** (`src/nnue.rs`)
   - The network is built into the program. Accumulators are kept per ply and only updated when needed.
   - Tests: updated accumulator = one computed from scratch; engine score = trainer score.
5. **Match**: SPRT 0/10 against `bin/engine-speed`. Commit only after Adrian has seen the result.
6. **Repeat**: the new engine makes better data, which trains the next network. Do this if step 5 passes.

## If it fails

- Worse than PeSTO on the held-out games: a trainer or data bug, or too little data. Don't run a match.
- Better there but loses the match: check speed first (a drop below about 2M nodes per second is suspicious), then
  whether engine and trainer scores agree.

## Results

| Round | Data | Held-out loss | Speed | Match | Elo +- |
|---|---|---|---|---|---|
| PeSTO | | 0.01307 | 5.3M nps | | |
| 1 | 12.1M positions by the PeSTO engine | 0.01008 | 4.2M nps | beat PeSTO, 928 games | +39 (+-20) |
| 2 | round 1 data + 23.8M positions by the round 1 engine | 0.00949 | 4.3M nps | beat round 1, 172 games | +343 (+-66) |
| 3 | round 1 and 2 data + 25.4M positions by the round 2 engine | 0.00972 | 4.4M nps | beat round 2, 232 games | +175 (+-41) |
| 4 | round 1 to 3 data + 25.8M positions by the round 3 engine with the lone-king formula | 0.01005 | 4.2M nps | beat round 3, 624 games | +52 (+-22) |
| 4, 8 output sets | same as round 4 | 0.00993 | 4.2M nps | ahead of round 4, 980 games, stopped by hand | +26 (+-16) |
| 4, Stockfish's scores | the same 87M positions, scored by Stockfish 19 at 1,000 nodes | 0.01228 (other targets, not comparable) | 4.3M nps | ahead of 8 output sets, 376 games, passed | +88 (+-28) |
| 4, Stockfish's scores, 90/10 | same, with 90% score and 10% result as the target | 0.00604 (other targets, not comparable) | same design | ahead of 70/30, 858 games, passed | +35 (+-17) |
| 4, Stockfish's scores, 100/0 | same, with the score alone as the target | 0.00531 (other targets, not comparable) | same design | even with 90/10, 978 games, no verdict, not used | +5 (+-14) |

Losses are from `python/check_nnue.py` on the same held-out games.

Round 1 notes:
- The trainer's loss was 0.0083 on its own data and 0.0102 on held-out games, and the held-out loss stopped improving
  early. The network partly memorizes, so round 2 gets more data.
- Both engines sometimes fail to win from +4 or more (23 games for the network, 21 for PeSTO), mostly through the
  50-move rule.

Round 2 notes:
- On held-out games of the round 2 data: round 1 network 0.01192, trained on the new data only 0.01005, on old and new
  data 0.01003. The last two are about equal; the last one is in use.
- The gain was suspiciously large, so two more matches of 200 games: +319 (+-70) against the PeSTO engine
  (`bin/engine-speed`), and +3 (+-40) against Stockfish 19 limited to `UCI_Elo` 2700.
- Why it is so much better than round 1 is not known. More data and better data changed at the same time.

Round 3 notes:
- On held-out games of the round 3 data: round 1 network 0.01439, round 2 network 0.01098, trained on the new data only
  0.01022, on all three rounds 0.01002. The last one is in use.
- The table's loss is slightly worse than round 2's, yet the network is much stronger. That column uses round 1 games,
  whose scores came from PeSTO, so it no longer says which network is better. Compare on the newest data instead.
- Against Stockfish 19 limited to `UCI_Elo` 2850: -89 (+-38) over 200 games, so about 2760. Round 2 was about 2700.
  Gains against our own older networks look bigger than they are.

Round 4 notes:
- On held-out games of the round 4 data: round 3 network 0.01116, round 4 network 0.01049. On round 3's held-out games:
  0.01002 and 0.00979. (The table's loss got worse again. It uses round 1 games, see the round 3 notes.)
- The opponent in the match was round 3 with the lone-king formula. Speed is the same for both.
- Winning king, bishop and pawn against king now takes a median of 54 moves instead of 11 (39 of 40 still won).

8 output sets (same data as round 4, so only the design changed):
- Held-out loss on round 4 games: 0.01046 instead of 0.01049. Slightly better or equal everywhere except with 30-32
  pieces (0.0167 instead of 0.0163), the set with the fewest positions.
- Match against the round 4 network with one set: +26 (+-16) over 980 games. Same speed.
- The gain is larger than the small change in loss suggests. Why is not known.
- Against Stockfish 19 limited to `UCI_Elo` 2850: -22 (+-28) over 400 games, so about 2830. Round 3 was about 2760.
- Drawn endgames still look won. In 72 of those 400 games (18%) the network scored itself +4 or more in a position that
  full-strength Stockfish called about equal, against 32 of 200 (16%) for round 3. The worst ones are two knights
  against a lone king (up to +15) and bishop and rook pawn with a bishop that can't cover the promotion corner (+11).

Stockfish's scores (same positions and design, so only the scores changed):
- Stockfish's centipawns are multiplied by 1.3 to fit our scale. Three blends of score and result were trained.
- 24,000 held-out round 4 positions against Stockfish at 20,000 nodes, mean squared error at each network's best scale:
  own scores 0.00886, 70/30 0.00649, 90/10 0.00608, 100/0 0.00602. Against 1.29M game results: 0.0832, 0.0825, 0.0832, 0.0839.
- Match, 70/30 against 8 output sets: +88 (+-28) over 376 games. Move accuracy in those games (Lichess formula,
  about 450 moves each) 96.2 against 94.7.
- Match, 90/10 against 70/30: +35 (+-17) over 858 games. Move accuracy 95.9 against 96.4 (about 510 moves each), no clear
  difference. 90/10 predicts game results slightly worse than 70/30 but plays better, so that measure is a poor guide.
- Match, 100/0 against 90/10: +5 (+-14) over 978 games, no verdict. 90/10 is kept.
- Not measured yet: 90/10 directly against the old network, and its rating against Stockfish.
- The scales differ. To get the same spread as our old scores, Stockfish's would need x1.90 with 2-9 pieces, x1.30 with
  10-17, x0.95 with 18-25 and x0.70 with 26-32. One factor (1.3) is used for all, so the new network scores higher in
  openings and lower in endgames than the old one. The pruning margins in `src/search.rs` were set for the old scale.
- Exposed kings: error 0.00960 against 0.00575 for other positions. Better than the old network (0.01404), still a weakness.

How it was done (scripts in `data/nnue/scripts/`, not in git; each explains itself at the top):
- `rescore.py` scores all positions with Stockfish (about 6 hours, can be stopped and resumed), into `data/nnue/sf1000/`.
- `train_blends.py --factor=1.3 --shares=0.3,0.1,0` trains one network per result share, about 30 minutes each.
- `heldout.py NET...` compares networks on held-out games. `accuracy.py PGN NAME` measures move accuracy in played games.
- The network in use is `data/nnue/sf90.nnue`, the engine with it `bin/engine-sf90`.

## Known weaknesses after round 3

- **Drawn endgames look won.** In 52 of the 200 games against Stockfish 2850 the network scored itself +4 or more and
  didn't win. At its most confident moment, full-strength Stockfish called 32 about equal and 14 really winning.
  Example: bishop and one pawn against a bare king, +9.6 for us, drawn.
- **Simple wins aren't finished.** In a sample of 2,800 kept training games, 204 more were dropped by the 50-move rule,
  some as easy as king and queen against king. 170 were real wins, 34 were real draws the network never got to see.

Next, one change per test:
1. Done: against a lone king without pawns, `lone_king_score` in `src/eval.rs` replaces the network. A bonus on top was
   not enough, because with king and queen against king the network's score changes by hundreds of centipawns depending
   on where the queen stands. At 2,000 to 6,000 nodes per move, wins from 440 simple endings went from 301 to 432.
   Bishop and knight still fails sometimes (33 of 40): that mate needs a corner of the bishop's color.
2. Done: separate output weights depending on how many pieces are left, trained on round 4 data (see above).
3. Done: train on Stockfish's scores instead of our own (see above).
4. Done: reverse futility margin checked for the new network's scale. 80 per depth stays, 60 to 100 are about equal.
   Later 200 was added when a cheaper enemy piece attacks one of ours (about +12).
5. King buckets: first-layer weights chosen by where the king stands, about 4 zones, for exposed kings.
6. 512 numbers per side instead of 256. Measure the speed with an untrained network first.
