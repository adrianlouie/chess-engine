#!/usr/bin/env python3
"""Train the evaluation network on positions from `chess-engine datagen`.

    python3 python/train_nnue.py data/nnue/gen1-*.txt --out data/nnue/gen1.nnue

Input lines are `fen;score;result;game`, score and result from White's view.
The network is described in docs/NNUE.md. The output file holds little-endian
i16 numbers: feature weights [768][HIDDEN], feature biases [HIDDEN], output
weights [BUCKETS][2 * HIDDEN], output biases [BUCKETS]. src/nnue.rs reads exactly this.
"""
import argparse
import time

import numpy as np
import torch

HIDDEN = 256
BUCKETS = 8  # sets of output weights, chosen by how many pieces are left
SCALE = 400  # centipawns per unit of network output
QA, QB = 255, 64  # what the weights are multiplied by before rounding
MAX_OUT_WEIGHT = 127 / QB  # so that activation * weight fits in an i16
RESULT_SHARE = 0.3  # the rest of the target is the search score
MAX_SCORE = 3000
REPEAT = None  # optional, one number per position: how often an epoch uses it (None: once each)
BATCH = 16384

PIECE_INDEX = np.zeros(128, dtype=np.int64)
for _i, _c in enumerate("PNBRQKpnbrqk"):
    PIECE_INDEX[ord(_c)] = _i


def parse(lines):
    """Boards as 96 bytes each: [color][piece][rank], bit = file. A bitboard's
    bytes are its ranks, so this is just the engine's 12 bitboards."""
    fens, scores, results, games = zip(*(line.split(";") for line in lines))
    boards, sides, _ = zip(*(fen.split(" ", 2) for fen in fens))
    text = np.frombuffer("/".join(boards).encode() + b"/", dtype=np.uint8)
    digit = (text >= ord("1")) & (text <= ord("8"))
    letter = text >= ord("A")
    step = np.where(digit, text - ord("0"), letter).astype(np.int64)
    square = np.cumsum(step) - step  # counts from a8, 64 per board
    assert step.sum() == 64 * len(lines), "bad FEN"
    square, piece = square[letter], PIECE_INDEX[text[letter]]
    board, rank, file = square // 64, 7 - square % 64 // 8, square % 8
    bits = np.bincount(board * 96 + piece * 8 + rank, 1 << file, 96 * len(lines))
    white = np.array(sides) == "w"
    sign = np.where(white, 1, -1)
    result = np.array(results, dtype=np.float32)
    return (
        bits.astype(np.uint8).reshape(-1, 96),
        white,
        np.clip(np.array(scores, dtype=np.float32) * sign, -MAX_SCORE, MAX_SCORE),
        np.where(white, result, 1 - result).astype(np.float32),
        # 5% of the games are kept aside, never single positions: positions of
        # one game are too alike to be a fair test.
        np.array([int(g.rsplit("-", 1)[1]) % 20 == 0 for g in games]),
    )


def load(paths):
    parts = []
    for path in paths:
        with open(path) as f:
            text = f.read()
        lines = text[: text.rfind("\n")].split("\n")  # drop a half-written last line
        parts += [parse(lines[i : i + 200_000]) for i in range(0, len(lines), 200_000)]
    return [np.concatenate(column) for column in zip(*parts)]


def unpacker(device):
    """Returns a function that turns boards into the 768 inputs seen from the side
    to move and from the other side."""
    # The 8 bits of every possible byte. Looking them up is far faster on the GPU
    # than taking bytes apart.
    bits = torch.tensor([[b >> i & 1 for i in range(8)] for b in range(256)],
                        dtype=torch.float32, device=device)
    # Black's view: swap the colors and turn the board upside down.
    flip = torch.arange(96, device=device).view(2, 6, 8).flip(0, 2).flatten()

    def inputs(boards, white):
        flipped, w = boards[:, flip], white.view(-1, 1)
        views = torch.where(w, boards, flipped), torch.where(w, flipped, boards)
        return [torch.nn.functional.embedding(v.int(), bits).flatten(1) for v in views]

    return inputs


class Net(torch.nn.Module):
    def __init__(self):
        super().__init__()
        self.features = torch.nn.Linear(768, HIDDEN)
        self.output = torch.nn.Linear(2 * HIDDEN, BUCKETS)
        torch.nn.init.uniform_(self.features.weight, -0.1, 0.1)
        torch.nn.init.zeros_(self.features.bias)

    def forward(self, us, them):
        both = torch.cat([self.features(us), self.features(them)], 1)
        bucket = (us.sum(1, keepdim=True).long() - 2) // 4  # one input per piece
        return self.output(both.clamp(0, 1) ** 2).gather(1, bucket).squeeze(1)


def save(net, path):
    parts = [
        net.features.weight.T * QA,  # Linear keeps [out][in], the engine wants [in][out]
        net.features.bias * QA,
        net.output.weight * QB,
        net.output.bias * QA * QB,
    ]
    numbers = torch.cat([p.detach().cpu().flatten() for p in parts]).round().numpy()
    assert np.abs(numbers).max() < 32768, "a weight doesn't fit in an i16"
    numbers.astype("<i2").tofile(path)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("files", nargs="+")
    ap.add_argument("--out", required=True)
    ap.add_argument("--epochs", type=int, default=20)
    args = ap.parse_args()

    start = time.time()
    device = "mps" if torch.backends.mps.is_available() else "cpu"
    boards, white, score, result, held = load(args.files)
    target = RESULT_SHARE * result + (1 - RESULT_SHARE) / (1 + np.exp(-score / SCALE))
    target = target.astype(np.float32)  # the GPU has no float64

    def on_device(mask):
        return [torch.from_numpy(x[mask]).to(device) for x in (boards, white, target)]

    train, test = on_device(~held), on_device(held)
    n, n_test = len(train[0]), len(test[0])
    print(f"{n} training and {n_test} test positions, {time.time() - start:.0f}s", flush=True)
    rows = None
    if REPEAT is not None:
        rows = torch.from_numpy(np.repeat(np.arange(n, dtype=np.int32), REPEAT[~held])).to(device)
        n = len(rows)
        print(f"{n} per epoch with the repeated ones", flush=True)

    torch.manual_seed(1)
    net = Net().to(device)
    inputs = unpacker(device)
    steps = args.epochs * (n // BATCH)
    opt = torch.optim.Adam(net.parameters(), lr=1e-3)
    schedule = torch.optim.lr_scheduler.CosineAnnealingLR(opt, steps, eta_min=1e-5)

    def loss_on(data, rows):
        b, w, t = (x[rows] for x in data)
        return ((torch.sigmoid(net(*inputs(b, w))) - t) ** 2).mean()

    for epoch in range(args.epochs):
        order = torch.randperm(n, device=device)
        if rows is not None:
            order = rows[order]
        total = torch.zeros((), device=device)
        for i in range(n // BATCH):
            loss = loss_on(train, order[i * BATCH : (i + 1) * BATCH])
            opt.zero_grad()
            loss.backward()
            opt.step()
            schedule.step()
            with torch.no_grad():
                net.output.weight.clamp_(-MAX_OUT_WEIGHT, MAX_OUT_WEIGHT)
            total += loss.detach()
        with torch.no_grad():
            tests = [loss_on(test, slice(i, i + BATCH)) for i in range(0, n_test - BATCH + 1, BATCH)]
            test_loss = torch.stack(tests).mean().item()
        print(f"epoch {epoch + 1:2}  train {total.item() / (n // BATCH):.6f}  "
              f"test {test_loss:.6f}  {time.time() - start:.0f}s", flush=True)
        save(net, args.out)


if __name__ == "__main__":
    main()
