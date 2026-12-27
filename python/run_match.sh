#!/usr/bin/env bash
# Play a match between two engine binaries.
# Usage: python/run_match.sh [new_binary] [old_binary]
# Tip: copy a release build to ./bin/old-engine before changing the code, then compare.
# Uses cutechess-cli if it is installed, otherwise python/match.py.
set -euo pipefail

NEW="${1:-./target/release/chess-engine}"
OLD="${2:-./bin/old-engine}"

if ! command -v cutechess-cli >/dev/null; then
  exec python3 "$(dirname "$0")/match.py" "$NEW" "$OLD"
fi

cutechess-cli \
  -engine name=new cmd="$NEW" proto=uci \
  -engine name=old cmd="$OLD" proto=uci \
  -each tc=10+0.1 \
  -rounds 100 -games 2 -repeat \
  -concurrency 2 \
  -maxmoves 200 \
  -draw movenumber=40 movecount=8 score=10 \
  -resign movecount=4 score=800 \
  -pgnout match.pgn
