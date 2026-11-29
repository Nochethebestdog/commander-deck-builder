#!/bin/zsh
set -e

cd "$(dirname "$0")"

if [[ -x "./commander-deck-builder" ]]; then
  ./commander-deck-builder &
elif [[ -x "./target/release/commander-deck-builder" ]]; then
  ./target/release/commander-deck-builder &
else
  cargo run --release &
fi

for attempt in {1..60}; do
  if curl -sSf http://127.0.0.1:3000/ >/dev/null 2>&1; then
    open "http://127.0.0.1:3000/"
    exit 0
  fi
  sleep 0.25
done

open "index.html"
echo "The app could not start on port 3000."
