#!/usr/bin/env bash
# Iteration-3 desktop engine e2e.
#
# Prerequisites:
#   - Postgres on the URL below (see kurobar-relay/README.md);
#   - kurobar-relay checkout next to kurobar-core (or set RELAY_DIR).
#
# Run from the kurobar-core repo root:
#   ./scripts/iteration3-desktop-e2e.sh

set -euo pipefail

CORE="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
RELAY_DIR="${RELAY_DIR:-$CORE/../kurobar-relay}"
DATABASE_URL="${DATABASE_URL:-postgres://postgres:kurobar@127.0.0.1:55432/kurobar}"
RELAY_PORT="${RELAY_PORT:-18887}"
RELAY_URL="http://127.0.0.1:${RELAY_PORT}"
WORK="${WORK:-/tmp/opencode/kurobar-iter3}"
CLI="$RELAY_DIR/target/debug/kurobar-cli"
RELAY="$RELAY_DIR/target/debug/kurobar-relay"
SMOKE="$CORE/src-tauri/target/debug/sync-smoke"

mkdir -p "$WORK"
RELAY_PID=""
cleanup() {
  [ -n "$RELAY_PID" ] && kill "$RELAY_PID" 2>/dev/null || true
}
trap cleanup EXIT

wait_health() {
  for _ in $(seq 1 30); do
    curl -sf "$RELAY_URL/health" >/dev/null 2>&1 && return 0
    sleep 1
  done
  echo "relay health timeout" >&2
  exit 1
}

echo "== build =="
cargo build -q --manifest-path "$CORE/src-tauri/Cargo.toml" --bin sync-smoke
(
  cd "$RELAY_DIR"
  cargo build -q -p kurobar-relay -p kurobar-cli
)

echo "== start relay =="
DATABASE_URL="$DATABASE_URL" RELAY_BIND="127.0.0.1:${RELAY_PORT}" \
  "$RELAY" >"$WORK/relay.log" 2>&1 &
RELAY_PID=$!
wait_health

echo "== create CLI pairing keys =="
rm -rf "$WORK/a" "$WORK/b" "$WORK/db-a" "$WORK/db-b" "$WORK/pair.log"
"$CLI" --dir "$WORK/a" init --relay "$RELAY_URL" --name desktop-a >"$WORK/init-a.log"
"$CLI" --dir "$WORK/a" pair --yes >"$WORK/pair.log" 2>&1 &
PAIR_PID=$!
for _ in $(seq 1 30); do
  grep -q '^URI=' "$WORK/pair.log" 2>/dev/null && break
  sleep 1
done
URI="$(grep '^URI=' "$WORK/pair.log" | head -1 | cut -d= -f2-)"
[ -n "$URI" ] || { echo "pairing URI missing" >&2; exit 1; }
"$CLI" --dir "$WORK/b" join --uri "$URI" --name desktop-b >"$WORK/join-b.log" 2>&1
wait "$PAIR_PID" || true
grep -q APPROVED "$WORK/pair.log" || { echo "host did not approve" >&2; exit 1; }

echo "== desktop SyncEngine two-way =="
"$SMOKE" \
  --dir-a "$WORK/db-a" \
  --dir-b "$WORK/db-b" \
  --store-a "$WORK/a/store.json" \
  --store-b "$WORK/b/store.json" | tee "$WORK/sync-smoke.log"

grep -q 'PASS: desktop sync engine two-way' "$WORK/sync-smoke.log"
echo "PASS: iteration 3 desktop e2e"
echo "artifacts: $WORK"
