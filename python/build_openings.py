#!/usr/bin/env python3
"""Build python/openings.epd, the starting positions for test matches.

Usage:
    python3 python/build_openings.py      (needs Stockfish, takes a minute or two)

Takes the final positions of named openings (data/openings/) and keeps a random
selection that Stockfish calls roughly even, so games are varied but fair.
"""
import csv
import io
import random

import chess.pgn

from build_book import ROOT, evaluate

COUNT = 500
CANDIDATES = 1000  # more than COUNT, because some turn out lopsided
MIN_PLIES, MAX_PLIES = 6, 16
MAX_SCORE = 60  # centipawns either side may be ahead


def main():
    ends = set()
    for path in sorted((ROOT / "data" / "openings").glob("*.tsv")):
        with open(path, newline="") as f:
            for row in csv.DictReader(f, delimiter="\t"):
                board = chess.pgn.read_game(io.StringIO(row["pgn"])).end().board()
                if MIN_PLIES <= board.ply() <= MAX_PLIES and not board.is_check():
                    ends.add(board.epd())
    # A fixed seed, so running this again gives the same positions.
    candidates = random.Random(1).sample(sorted(ends), CANDIDATES)
    scores = evaluate(candidates)
    fair = [epd for epd in candidates if abs(scores[epd]) <= MAX_SCORE]
    if len(fair) < COUNT:
        raise SystemExit(f"only {len(fair)} fair positions, raise CANDIDATES")
    (ROOT / "python" / "openings.epd").write_text("\n".join(sorted(fair[:COUNT])) + "\n")
    print(f"{len(ends)} openings, {len(fair)} of {CANDIDATES} fair, wrote {COUNT}")


if __name__ == "__main__":
    main()
