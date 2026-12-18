#!/usr/bin/env python3
"""Compare this engine's `perft <depth> <fen>` divide output with Stockfish's `go perft N`.

Usage:
    python python/perft_check.py --stockfish /path/to/stockfish --depth 4 [--fen "..."] [--descend]

With --descend, follows the first move whose count differs and re-runs one ply
shallower from that position, until it finds the position where move generation
is wrong (needs python-chess to apply moves).
"""
import argparse
import re
import subprocess
import sys

import chess

START_FEN = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
LINE = re.compile(r"^([a-h][1-8][a-h][1-8][qrbn]?):\s*(\d+)\s*$")


def parse_divide(text):
    """Parse 'move: count' lines into a dict."""
    result = {}
    for line in text.splitlines():
        m = LINE.match(line.strip())
        if m:
            result[m.group(1)] = int(m.group(2))
    return result


def engine_divide(engine, fen, depth):
    out = subprocess.run(
        [engine, "perft", str(depth), fen], capture_output=True, text=True, check=False
    )
    if out.returncode != 0:
        sys.exit(f"engine failed:\n{out.stderr}")
    return parse_divide(out.stdout)


def stockfish_divide(stockfish, fen, depth):
    commands = f"position fen {fen}\ngo perft {depth}\nquit\n"
    out = subprocess.run(
        [stockfish], input=commands, capture_output=True, text=True, check=False
    )
    return parse_divide(out.stdout)


def compare(engine, stockfish, fen, depth):
    """Return a list of (move, mine, theirs) mismatches (None = missing)."""
    mine = engine_divide(engine, fen, depth)
    theirs = stockfish_divide(stockfish, fen, depth)
    diffs = []
    for move in sorted(set(mine) | set(theirs)):
        if mine.get(move) != theirs.get(move):
            diffs.append((move, mine.get(move), theirs.get(move)))
    return diffs


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--engine", default="./target/release/chess-engine")
    ap.add_argument("--stockfish", default="stockfish")
    ap.add_argument("--depth", type=int, default=4)
    ap.add_argument("--fen", default=START_FEN)
    ap.add_argument("--descend", action="store_true", help="follow the first mismatch down the tree")
    args = ap.parse_args()

    fen, depth = args.fen, args.depth
    while True:
        diffs = compare(args.engine, args.stockfish, fen, depth)
        if not diffs:
            print(f"OK: fen={fen} depth={depth}")
            return 0
        print(f"MISMATCH at depth {depth}, fen: {fen}")
        for move, mine, theirs in diffs:
            print(f"  {move}: engine={mine} stockfish={theirs}")
        # Missing/extra moves mean the bug is right here; stop descending.
        both = [d for d in diffs if d[1] is not None and d[2] is not None]
        if not args.descend or depth <= 1 or len(both) != len(diffs):
            return 1
        board = chess.Board(fen)
        board.push_uci(both[0][0])
        fen, depth = board.fen(), depth - 1
        print(f"  -> descending into {both[0][0]}")


if __name__ == "__main__":
    sys.exit(main())
