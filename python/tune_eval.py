"""Texel tuning: fit the numbers in src/eval_params.rs to real game results.

The idea: squash the evaluation of a position into an expected score between 0
(Black wins) and 1 (White wins), and compare it with how the game ended. Then
nudge every number so that the average mistake gets smaller.

    python python/tune_eval.py data/tuning/*.txt             # fit, show errors
    python python/tune_eval.py data/tuning/*.txt --write     # also save them

Positions come from `chess-engine datagen` (one `fen;score;result;game` a line).
"""

import argparse
import re
from pathlib import Path

import numpy as np
from scipy.optimize import minimize, minimize_scalar
from scipy.sparse import csr_matrix, vstack
from scipy.special import expit

PARAMS = Path(__file__).resolve().parent.parent / "src" / "eval_params.rs"
PIECES = ["Pawn", "Knight", "Bishop", "Rook", "Queen", "King"]
PHASE_WEIGHT = np.array([0, 1, 1, 2, 4, 0])
MAX_PHASE = 24
PIECE_POINTS = np.array([1, 3, 3, 5, 9, 0])
MAX_HALFMOVE = 30
TERMS = 6 * 64  # one per piece type and square, for each of middlegame and endgame


def load(path):
    """Return (X, phase, result, score, holdout) for one file.

    X has a row per position and a column per term: +1 for a white piece there,
    -1 for a black one. Squares are in table order (a8 first), black ones
    mirrored, exactly as eval.rs does it.
    """
    raw = Path(path).read_bytes()
    raw = raw[: raw.rfind(b"\n") + 1]  # drop a half-written last line
    text = np.frombuffer(raw, dtype=np.uint8)
    line_start = np.concatenate([[0], np.flatnonzero(text == ord("\n")) + 1])[:-1]
    line = np.repeat(np.arange(len(line_start)), np.diff(np.append(line_start, len(text))))

    # Only the text before the first space of each line describes the board.
    spaces = np.cumsum(text == ord(" "), dtype=np.int32)
    board = spaces - spaces[line_start][line] == 0
    text, line = text[board], line[board]

    # A digit skips that many squares, a piece fills one, "/" fills none.
    digit = (text >= ord("1")) & (text <= ord("8"))
    letter = text >= ord("A")
    step = np.where(digit, text - ord("0"), letter).astype(np.int64)
    before = np.cumsum(step) - step
    square = before - 64 * line
    assert before[-1] + step[-1] == 64 * len(line_start), "bad FEN"

    line, square, text = line[letter], square[letter], text[letter]
    black = text >= ord("a")
    lookup = np.zeros(128, dtype=np.int64)
    for i, c in enumerate("pnbrqk"):
        lookup[ord(c)] = lookup[ord(c.upper())] = i
    piece = lookup[text]
    column = piece * 64 + np.where(black, square ^ 56, square)
    X = csr_matrix(
        (np.where(black, -1, 1).astype(np.float32), (line, column)),
        shape=(len(line_start), TERMS),
    )
    phase = np.minimum(np.bincount(line, PHASE_WEIGHT[piece]), MAX_PHASE) / MAX_PHASE

    fields = [row.rsplit(b";", 2) for row in raw.splitlines()]
    result = np.array([float(f[1]) for f in fields])
    score = np.array([float(f[0].rsplit(b";", 1)[1]) for f in fields])
    # Whole games are held out: positions of one game look alike, so splitting
    # them up would make the check too easy.
    holdout = np.array([int(f[2].rsplit(b"-", 1)[1]) % 10 == 0 for f in fields])

    keep = trustworthy(X, result, fields)
    return X[keep], phase[keep], result[keep], score[keep], holdout[keep]


def trustworthy(X, result, fields):
    """Which positions carry a label worth learning from.

    With few nodes per move the engine often can't finish king and queen (or
    rook) against king, and the fifty-move rule makes it a "draw". Learning from
    those would teach that a queen is worth nothing, so drop the whole game.
    """
    game = np.array([f[2] for f in fields])
    halfmove = np.array([int(f[0].rsplit(b" ", 2)[1]) for f in fields])
    lead = abs(X @ np.repeat(PIECE_POINTS, 64))
    first = np.flatnonzero(np.append(True, game[1:] != game[:-1]))
    length = np.diff(np.append(first, len(game)))
    last = first + length - 1
    botched = (result[last] == 0.5) & (halfmove[last] >= 90) & (lead[last] >= 4)
    # Long shuffles repeat nearly the same position dozens of times.
    return ~np.repeat(botched, length) & (halfmove < MAX_HALFMOVE)


def evaluate(X, phase, w):
    """White's score in centipawns. w = middlegame terms, then endgame terms."""
    return phase * (X @ w[:TERMS]) + (1 - phase) * (X @ w[TERMS:])


def error(X, phase, result, k, w):
    return np.mean((result - expit(k * evaluate(X, phase, w))) ** 2)


def fit(X, phase, result, k, start, pull):
    """Minimize the error, plus a small pull toward the starting values so that
    terms seen only a few times don't run off to silly numbers."""
    Xt, n = X.T.tocsr(), len(result)

    def loss(w):
        p = expit(k * evaluate(X, phase, w))
        slope = 2 * k / n * (p - result) * p * (1 - p)
        away = w - start
        grad = np.concatenate([Xt @ (slope * phase), Xt @ (slope * (1 - phase))])
        return np.mean((result - p) ** 2) + pull * (away @ away), grad + 2 * pull * away

    # Work in units of 100 centipawns, so the first step has a sensible size.
    def scaled(v):
        value, grad = loss(v * 100)
        return value * 1000, grad * 100 * 1000

    r = minimize(scaled, start / 100, jac=True, method="L-BFGS-B", options={"maxiter": 200})
    print(f"  stopped after {r.nit} steps: {r.message}")
    return r.x * 100


def read_params():
    """Current terms, with the material value added into each square."""
    source = PARAMS.read_text()

    def numbers(name):
        body = re.search(rf"{name}: [^=]*= (.*?);", source, re.S).group(1)
        return np.array([int(x) for x in re.findall(r"-?\d+", re.sub(r"//.*", "", body))])

    parts = []
    for stage in ("MG", "EG"):
        value, table = numbers(f"{stage}_VALUE"), numbers(f"{stage}_TABLE").reshape(6, 64)
        parts.append((table + value[:, None]).ravel())
    return np.concatenate(parts).astype(float)


def write_params(w, seen):
    """Split each term back into a material value (the average over the squares
    where the piece really stands) and a table around it."""
    out = [
        "//! Evaluation numbers, written by `python/tune_eval.py`. Don't edit by hand.",
        "//!",
        "//! Tables are written as you see a board: a8 first, h1 last.",
    ]
    for stage, terms in (("MG", w[:TERMS]), ("EG", w[TERMS:])):
        terms = terms.reshape(6, 64)
        value = np.rint((terms * seen).sum(1) / seen.sum(1)).astype(int)
        value[5] = 0  # both sides always have a king
        table = np.rint(terms - value[:, None]).astype(int)
        table[0, :8] = table[0, -8:] = 0  # pawns never stand here
        name = "Middlegame" if stage == "MG" else "Endgame"
        out += ["", f"/// {name} material values, indexed by `Piece as usize`."]
        out.append(f"pub const {stage}_VALUE: [i32; 6] = [{', '.join(map(str, value))}];")
        out += ["", f"/// {name} bonus per piece and square."]
        out += ["#[rustfmt::skip]", f"pub const {stage}_TABLE: [[i32; 64]; 6] = ["]
        for piece, squares in zip(PIECES, table):
            out += [f"    // {piece}", "    ["]
            out += ["        " + " ".join(f"{x:4d}," for x in row) for row in squares.reshape(8, 8)]
            out.append("    ],")
        out.append("];")
    PARAMS.write_text("\n".join(out) + "\n")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("files", nargs="+")
    parser.add_argument("--pull", type=float, default=3e-10, help="pull toward the old values")
    parser.add_argument("--blend", type=float, default=0.3, help="1: game results, 0: search scores")
    parser.add_argument("--write", action="store_true", help="save the result")
    args = parser.parse_args()

    X, phase, result, score, holdout = zip(*map(load, args.files))
    X = vstack(X, format="csr")
    phase, result, score, holdout = map(np.concatenate, (phase, result, score, holdout))
    train, check = np.flatnonzero(~holdout), np.flatnonzero(holdout)
    print(f"{len(result)} positions, {len(check)} held out")

    old = read_params()
    seen = np.asarray(abs(X).sum(0)).reshape(6, 64)
    data = X[train], phase[train], result[train]
    held = X[check], phase[check], result[check]

    # k says how many centipawns make a winning advantage. Fitting it to the old
    # numbers and then freezing it keeps "100 = about a pawn" true, which the
    # pruning margins in search.rs rely on.
    k = minimize_scalar(lambda k: error(*data, k, old), bounds=(1e-4, 0.05), method="bounded").x
    print(f"k = {k:.5f} (+100 centipawns scores {expit(100 * k):.0%})")

    # One game gives only one result, shared by all its positions, so results
    # alone are mostly luck. The search score looks several moves ahead and is
    # much steadier, so aim for a mix of the two.
    target = args.blend * result + (1 - args.blend) * expit(k * score)
    new = fit(X[train], phase[train], target[train], k, old, args.pull)
    for name, d in (("train", data), ("held out", held)):
        print(f"{name:9} error {error(*d, k, old):.5f} -> {error(*d, k, new):.5f}")
    if args.write:
        write_params(new, seen)
        print(f"wrote {PARAMS}")


if __name__ == "__main__":
    main()
