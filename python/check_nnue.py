#!/usr/bin/env python3
"""Check that the engine and the trainer agree about a network's scores.

    python3 python/check_nnue.py src/net.nnue data/nnue/gen1-1.txt path/to/chess-engine

Recomputes the network with plain numpy, following docs/NNUE.md, and compares it
with what the engine's `d` command prints. Also shows which of PeSTO and the
network predicts the held-out games better.
"""
import itertools
import subprocess
import sys

import numpy as np

import train_nnue as T


def network_scores(path, boards, white):
    numbers, h = np.fromfile(path, "<i2").astype(np.int64), T.HIDDEN
    features, bias, out, out_bias = np.split(numbers, [768 * h, 769 * h, (769 + 2 * T.BUCKETS) * h])
    bits = np.unpackbits(boards, axis=1, bitorder="little").reshape(-1, 2, 6, 8, 8)
    flipped, w = bits[:, ::-1, :, ::-1], white.reshape(-1, 1, 1, 1, 1)
    views = np.where(w, bits, flipped), np.where(w, flipped, bits)
    hidden = [v.reshape(-1, 768).astype(np.int64) @ features.reshape(768, h) + bias for v in views]
    bucket = (bits.reshape(-1, 768).sum(1, dtype=np.int64) - 2) // 4
    total = (np.clip(np.concatenate(hidden, 1), 0, T.QA) ** 2 * out.reshape(T.BUCKETS, -1)[bucket]).sum(1)
    return (total / T.QA + out_bias[bucket]) * T.SCALE / (T.QA * T.QB)


def main():
    net, data, engine = sys.argv[1:]
    with open(data) as f:
        lines = [line.rstrip("\n") for line in itertools.islice(f, 200_000)]
    boards, white, score, result, held = (x for x in T.parse(lines))
    lines = [line for line, h in zip(lines, held) if h]
    boards, white, score, result = (x[held] for x in (boards, white, score, result))

    commands = "".join(f"position fen {line.split(';')[0]}\nd\n" for line in lines) + "quit\n"
    out = subprocess.run([engine], input=commands, capture_output=True, text=True, check=True).stderr
    words = [line.split() for line in out.splitlines() if " eval " in line]
    assert len(words) == len(lines)
    ours, pesto = (np.array([int(w[w.index(k) + 1]) for w in words]) for k in ("eval", "pesto"))

    theirs = network_scores(net, boards, white)
    # The engine rounds twice, so up to 2 centipawns apart is fine.
    worst = np.abs(ours - theirs).max()
    print(f"{len(lines)} positions, largest difference {worst:.2f} centipawns")

    def expected(s):
        return 1 / (1 + np.exp(-s / T.SCALE))

    target = T.RESULT_SHARE * result + (1 - T.RESULT_SHARE) * expected(score)
    for name, s in (("PeSTO", pesto), ("network", ours)):
        print(f"{name:8} loss {((expected(s) - target) ** 2).mean():.6f}  "
              f"against results only {((expected(s) - result) ** 2).mean():.6f}")
    sys.exit(int(worst > 2))


if __name__ == "__main__":
    main()
