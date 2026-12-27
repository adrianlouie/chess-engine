#!/usr/bin/env python3
"""Play a match between two UCI engines, using python-chess as the referee.

Usage:
    python python/match.py NEW_ENGINE OLD_ENGINE [--games 100] [--tc 5+0.05]

Every opening is played twice with colors swapped. Prints wins, draws and losses
for NEW_ENGINE and the rating difference that score suggests.
"""
import argparse
import math
import sys
import time
from concurrent.futures import ThreadPoolExecutor, as_completed

import chess
import chess.engine

# Short, ordinary openings so the games differ from each other.
OPENINGS = [
    "e2e4 e7e5 g1f3 b8c6 f1b5", "e2e4 e7e5 g1f3 b8c6 f1c4", "e2e4 e7e5 g1f3 g8f6",
    "e2e4 c7c5 g1f3 d7d6 d2d4", "e2e4 c7c5 g1f3 b8c6 d2d4", "e2e4 c7c5 b1c3",
    "e2e4 e7e6 d2d4 d7d5", "e2e4 c7c6 d2d4 d7d5", "e2e4 d7d5 e4d5 d8d5",
    "e2e4 d7d6 d2d4 g8f6", "e2e4 g8f6 e4e5 f6d5", "d2d4 d7d5 c2c4 e7e6",
    "d2d4 d7d5 c2c4 c7c6", "d2d4 d7d5 c2c4 d5c4", "d2d4 g8f6 c2c4 e7e6 b1c3 f8b4",
    "d2d4 g8f6 c2c4 g7g6 b1c3 f8g7", "d2d4 g8f6 c2c4 c7c5 d4d5", "d2d4 g8f6 g1f3 g7g6",
    "d2d4 f7f5 g2g3 g8f6", "d2d4 d7d5 c1f4 g8f6", "c2c4 e7e5 b1c3", "c2c4 g8f6 b1c3 e7e6",
    "c2c4 c7c5 g1f3", "g1f3 d7d5 g2g3", "g1f3 g8f6 c2c4 g7g6", "b2b3 e7e5 c1b2",
    "e2e4 e7e5 b1c3 g8f6", "e2e4 e7e5 f2f4 e5f4", "d2d4 e7e6 c2c4 f7f5", "e2e4 g7g6 d2d4 f8g7",
]
MAX_PLIES = 400


def play(white_path, black_path, opening, base, inc):
    """Play one game. Return (result for White: 1, 0.5 or 0; how it ended)."""
    board = chess.Board()
    for move in opening.split():
        board.push_uci(move)
    engines = []
    try:
        for path in (white_path, black_path):
            engines.append(chess.engine.SimpleEngine.popen_uci(path))
            # The book would hide differences in search, which is what we test.
            if "OwnBook" in engines[-1].options:
                engines[-1].configure({"OwnBook": False})
        clocks = [base, base]  # White, Black
        while True:
            outcome = board.outcome(claim_draw=True)
            if outcome:
                score = 0.5 if outcome.winner is None else float(outcome.winner == chess.WHITE)
                return score, outcome.termination.name.lower()
            if board.ply() >= MAX_PLIES:
                return 0.5, "move limit"
            side = 0 if board.turn == chess.WHITE else 1
            loss = (0.0 if side == 0 else 1.0)
            limit = chess.engine.Limit(
                white_clock=clocks[0], black_clock=clocks[1], white_inc=inc, black_inc=inc
            )
            start = time.monotonic()
            try:
                # `game` tells python-chess to send ucinewgame once per game.
                result = engines[side].play(board, limit, game=board.root())
            except chess.engine.EngineError as e:
                print(f"engine error: {e}", file=sys.stderr)
                return loss, "engine error"
            clocks[side] += inc - (time.monotonic() - start)
            if clocks[side] < 0:
                return loss, "time forfeit"
            if result.move is None or result.move not in board.legal_moves:
                return loss, "illegal move"
            board.push(result.move)
    finally:
        for engine in engines:
            engine.close()


def elo(score):
    """Rating difference that would give this average score."""
    score = min(max(score, 0.001), 0.999)
    return -400 * math.log10(1 / score - 1)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("new")
    ap.add_argument("old")
    ap.add_argument("--games", type=int, default=100)
    ap.add_argument("--tc", default="5+0.05", help="seconds+increment per side")
    ap.add_argument("--concurrency", type=int, default=8)
    args = ap.parse_args()
    base, inc = (float(x) for x in args.tc.split("+"))

    def game(i):
        opening = OPENINGS[(i // 2) % len(OPENINGS)]
        new_is_white = i % 2 == 0
        white, black = (args.new, args.old) if new_is_white else (args.old, args.new)
        score, reason = play(white, black, opening, base, inc)
        return (score if new_is_white else 1 - score), reason

    scores, reasons = [], {}
    with ThreadPoolExecutor(args.concurrency) as pool:
        for future in as_completed([pool.submit(game, i) for i in range(args.games)]):
            score, reason = future.result()
            scores.append(score)
            reasons[reason] = reasons.get(reason, 0) + 1

    n = len(scores)
    wins, draws, losses = (scores.count(v) for v in (1, 0.5, 0))
    mean = sum(scores) / n
    # 95% confidence interval from the spread of the game scores.
    margin = 1.96 * math.sqrt(sum((s - mean) ** 2 for s in scores) / n / n)
    print(f"Games: {n}  W: {wins}  D: {draws}  L: {losses}  score: {mean:.1%}")
    print(f"Elo: {elo(mean):+.0f}  (95% range {elo(mean - margin):+.0f} to {elo(mean + margin):+.0f})")
    print("Endings: " + ", ".join(f"{k} {v}" for k, v in sorted(reasons.items())))


if __name__ == "__main__":
    main()
