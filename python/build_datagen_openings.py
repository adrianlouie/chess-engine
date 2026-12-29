#!/usr/bin/env python3
"""Build data/nnue/openings.epd, the starting positions for `chess-engine datagen`.

Usage:
    python3 python/build_datagen_openings.py

Takes every position between move 2 and move 10 of the named openings in
data/openings/, except the ones used for test matches. Lopsided ones are fine:
datagen skips those itself.
"""
import csv
import io
from pathlib import Path

import chess.pgn

ROOT = Path(__file__).resolve().parent.parent
MIN_PLIES, MAX_PLIES = 4, 20


def main():
    test = set((ROOT / "python" / "openings.epd").read_text().split("\n"))
    found = set()
    for path in sorted((ROOT / "data" / "openings").glob("*.tsv")):
        with open(path, newline="") as f:
            for row in csv.DictReader(f, delimiter="\t"):
                board = chess.Board()
                for move in chess.pgn.read_game(io.StringIO(row["pgn"])).mainline_moves():
                    board.push(move)
                    if MIN_PLIES <= board.ply() <= MAX_PLIES and not board.is_check():
                        found.add(board.epd())
    out = ROOT / "data" / "nnue" / "openings.epd"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text("\n".join(sorted(found - test)) + "\n")
    print(f"wrote {len(found - test)} positions, left out {len(found & test)} test openings")


if __name__ == "__main__":
    main()
