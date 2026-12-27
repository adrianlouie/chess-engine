#!/usr/bin/env bash
# Test whether a new engine build is stronger than an old one.
# Usage: python/run_match.sh [new_binary] [old_binary]
# Tip: copy a release build to ./bin/old-engine before changing the code, then compare.
#
# With fastchess, this runs an SPRT: games continue until it can say whether NEW
# is better ("H1 accepted": keep the change) or not ("H0 accepted": revert it).
# Without fastchess it falls back to a fixed 100-game match (python/match.py).
set -euo pipefail

NEW="${1:-./target/release/chess-engine}"
OLD="${2:-./bin/old-engine}"
HERE="$(dirname "$0")"
FASTCHESS="${FASTCHESS:-$HOME/fastchess/fastchess}"

if [ ! -x "$FASTCHESS" ]; then
  exec python3 "$HERE/match.py" "$NEW" "$OLD"
fi

exec "$FASTCHESS" \
  -engine cmd="$NEW" name=new \
  -engine cmd="$OLD" name=old \
  -each tc=8+0.08 proto=uci option.OwnBook=false \
  -openings file="$HERE/openings.epd" format=epd order=random \
  -rounds 20000 -games 2 -repeat \
  -concurrency 8 \
  -sprt elo0=0 elo1=10 alpha=0.05 beta=0.05 \
  -pgnout file=match.pgn
