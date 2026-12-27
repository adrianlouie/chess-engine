#!/usr/bin/env python3
"""Play against the engine in the terminal.

Usage:
    python3 python/play.py [--black] [--time 2]

Type moves like e4, Nf3, O-O or e2e4. Type "undo" to take back, "quit" to stop.
"""
import argparse
from pathlib import Path

import chess
import chess.engine

ENGINE = Path(__file__).resolve().parent.parent / "target" / "release" / "chess-engine"


def show(board, you):
    """Print the board with your side at the bottom. Capitals are White."""
    ranks = range(7, -1, -1) if you == chess.WHITE else range(8)
    files = range(8) if you == chess.WHITE else range(7, -1, -1)
    print()
    for r in ranks:
        cells = []
        for f in files:
            piece = board.piece_at(chess.square(f, r))
            cells.append(piece.symbol() if piece else ".")
        print(f"  {r + 1}  " + " ".join(cells))
    print("     " + " ".join(chess.FILE_NAMES[f] for f in files))
    print()


def parse(board, text):
    """Read a move in either "Nf3" or "g1f3" form. None if it isn't legal."""
    for reader in (board.parse_san, board.parse_uci):
        try:
            return reader(text)
        except ValueError:
            pass
    return None


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--black", action="store_true", help="play the black pieces")
    ap.add_argument("--time", type=float, default=2.0, help="seconds the engine thinks per move")
    args = ap.parse_args()
    if not ENGINE.exists():
        raise SystemExit("Engine not built yet. Run: cargo build --release")

    you = chess.BLACK if args.black else chess.WHITE
    board = chess.Board()
    engine = chess.engine.SimpleEngine.popen_uci(str(ENGINE))
    try:
        while not board.is_game_over(claim_draw=True):
            if board.turn != you:
                move = engine.play(board, chess.engine.Limit(time=args.time)).move
                print(f"Engine plays {board.san(move)}")
                board.push(move)
                continue
            show(board, you)
            text = input("Your move: ").strip()
            if text == "quit":
                return
            if text == "undo":
                # Take back your last move and the engine's reply.
                if len(board.move_stack) >= 2:
                    board.pop()
                    board.pop()
                continue
            move = parse(board, text)
            if move is None:
                print("Not a legal move. Try something like e4, Nf3 or e2e4.")
                continue
            board.push(move)
        show(board, you)
        outcome = board.outcome(claim_draw=True)
        print(f"Game over: {outcome.result()} ({outcome.termination.name.lower().replace('_', ' ')})")
    except (KeyboardInterrupt, EOFError):
        print()
    finally:
        engine.close()


if __name__ == "__main__":
    main()
