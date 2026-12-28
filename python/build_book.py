#!/usr/bin/env python3
"""Build src/book.txt, the engine's opening book, from data/openings/*.tsv.

Usage:
    python3 python/build_book.py

Needs Stockfish (`brew install stockfish`, or set STOCKFISH to its path).

A move's weight is the number of named lines that play it, so main lines are
chosen most often. Two kinds of move are left out: rare sidelines, and moves
Stockfish thinks lose too much. (Our own engine used to be the judge, but it
misses things like trapped pieces and weak kings.)

Each output line is: <fen, 4 fields> ; <move>:<weight> ...
"""
import csv
import io
import os
import queue
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import chess
import chess.engine
import chess.pgn

ROOT = Path(__file__).resolve().parent.parent
STOCKFISH = os.environ.get("STOCKFISH", "stockfish")
NODES = 200_000  # per position; a node limit makes runs repeatable
MAX_LOSS = 40  # centipawns a book move may give up, according to Stockfish
MIN_SHARE = 0.05  # of the most popular move's weight
WORKERS = 8


def read_lines():
    """Return {position: Counter(move -> named lines)} and every position seen."""
    moves = defaultdict(Counter)
    positions = set()
    for path in sorted((ROOT / "data" / "openings").glob("*.tsv")):
        with open(path, newline="") as f:
            for row in csv.DictReader(f, delimiter="\t"):
                game = chess.pgn.read_game(io.StringIO(row["pgn"]))
                if game is None or game.errors:
                    raise SystemExit(f"bad line in {path.name}: {row['pgn']}")
                board = game.board()
                for move in game.mainline_moves():
                    positions.add(board.epd())
                    moves[board.epd()][move.uci()] += 1
                    board.push(move)
                positions.add(board.epd())
    return moves, positions


def evaluate(positions):
    """Score every position from its side to move, using several engines at once."""
    engines = queue.Queue()
    for _ in range(WORKERS):
        engines.put(chess.engine.SimpleEngine.popen_uci(STOCKFISH))

    def score(epd):
        engine = engines.get()
        try:
            board = chess.Board()
            board.set_epd(epd)
            # A new `game` object clears the engine's memory, so runs repeat.
            info = engine.analyse(board, chess.engine.Limit(nodes=NODES), game=object())
            return epd, info["score"].relative.score(mate_score=100_000)
        finally:
            engines.put(engine)

    scores = {}
    with ThreadPoolExecutor(WORKERS) as pool:
        for i, (epd, value) in enumerate(pool.map(score, positions), 1):
            scores[epd] = value
            if i % 500 == 0:
                print(f"evaluated {i}/{len(positions)}", flush=True)
    while not engines.empty():
        engines.get().quit()
    return scores


def main():
    moves, positions = read_lines()
    print(f"{len(moves)} book positions, {len(positions)} to evaluate", flush=True)
    scores = evaluate(sorted(positions))

    lines, kept, rare, bad = [], 0, 0, 0
    for epd, counts in sorted(moves.items()):
        board = chess.Board()
        board.set_epd(epd)
        top = max(counts.values())
        entry = []
        for move, weight in counts.most_common():
            if weight < top * MIN_SHARE:
                rare += 1
                continue
            board.push_uci(move)
            after = -scores[board.epd()]  # from the mover's side again
            board.pop()
            if scores[epd] - after > MAX_LOSS:
                bad += 1
                continue
            entry.append(f"{move}:{weight}")
        if entry:
            kept += len(entry)
            lines.append(f"{epd} ; {' '.join(entry)}")
    (ROOT / "src" / "book.txt").write_text("\n".join(lines) + "\n")
    print(f"wrote {len(lines)} positions, {kept} moves; dropped {rare} rare and {bad} bad moves")


if __name__ == "__main__":
    main()
