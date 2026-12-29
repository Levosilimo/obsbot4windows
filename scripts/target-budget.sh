#!/usr/bin/env bash
set -uo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BUDGET="${OBSBOT_TARGET_BUDGET:-6GB}"
SWEEP="${CARGO_SWEEP_BIN:-}"

size_of() {
    du -sb "$ROOT/target" 2>/dev/null | cut -f1 | tr -d '\n'
}

before="$(size_of)"
if [ -z "$before" ]; then
    echo "no target directory at $ROOT/target"
    exit 0
fi

if [ -z "$SWEEP" ]; then
    for candidate in "$HOME/.pi/state/cargo/bin/cargo-sweep" /tmp/sweepbin/bin/cargo-sweep; do
        [ -x "$candidate" ] && SWEEP="$candidate" && break
    done
fi

if ! command -v cargo > /dev/null; then
    for candidate in "$HOME/.cargo/bin" /usr/local/cargo/bin /usr/bin; do
        [ -x "$candidate/cargo" ] && PATH="$candidate:$PATH" && export PATH && break
    done
fi

if ! command -v cargo > /dev/null; then
    echo "cargo is not on PATH, so the target directory cannot be measured or pruned" >&2
    exit 4
fi

if [ -n "$SWEEP" ] && [ -x "$SWEEP" ]; then
    if "$SWEEP" sweep --maxsize "$BUDGET" "$ROOT" > "$ROOT/target/.sweep.log" 2>&1; then
        :
    else
        echo "cargo-sweep failed: $(head -1 "$ROOT/target/.sweep.log")" >&2
    fi
fi

KEEP="${OBSBOT_INCREMENTAL_KEEP:-8}"
pruned=""
for profile in debug release; do
    incremental="$ROOT/target/$profile/incremental"
    [ -d "$incremental" ] || continue
    total="$(find "$incremental" -maxdepth 1 -mindepth 1 -type d | wc -l)"
    if [ "$total" -gt "$KEEP" ]; then
        stale="$(find "$incremental" -maxdepth 1 -mindepth 1 -type d -printf '%T@ %p\n' |
            sort -rn | tail -n +"$((KEEP + 1))" | cut -d' ' -f2-)"
        printf '%s\n' "$stale" | while IFS= read -r directory; do
            [ -n "$directory" ] && rm -rf "$directory"
        done
        pruned="$pruned $profile incremental $(($total - KEEP)) of $total"
    fi
done

if [ -n "$pruned" ]; then
    echo "pruned:$pruned (kept the newest $KEEP units)" >&2
fi

observed="$(size_of)"
budget_bytes="$(printf '%s' "$BUDGET" | awk '{
    unit = tolower($0); gsub(/[^0-9.]/, "", unit)
    if ($0 ~ /[Gg][Bb]?$/) value = unit * 1073741824
    else if ($0 ~ /[Mm][Bb]?$/) value = unit * 1048576
    else value = unit * 1073741824
    printf "%.0f", value
}')"
if [ "${observed:-0}" -gt "${budget_bytes:-0}" ]; then
    echo "still over budget at $((observed / 1073741824)) GiB, removing the dev profile whole" >&2
    cargo clean --profile dev --manifest-path "$ROOT/Cargo.toml" >&2
fi

EXAMPLES_KEEP_DAYS="${OBSBOT_EXAMPLES_KEEP_DAYS:-1}"
for profile in debug release; do
    examples="$ROOT/target/$profile/examples"
    [ -d "$examples" ] || continue
    orphaned="$(find "$examples" -maxdepth 1 -type f -mtime +"$EXAMPLES_KEEP_DAYS" | wc -l)"
    if [ "$orphaned" -gt 0 ]; then
        find "$examples" -maxdepth 1 -type f -mtime +"$EXAMPLES_KEEP_DAYS" -delete 2>/dev/null
        echo "removed $orphaned example artifact(s) older than $EXAMPLES_KEEP_DAYS day(s)" >&2
    fi
done

after="$(size_of)"
awk -v before="${before:-0}" -v after="${after:-0}" 'BEGIN {
    printf "target %.1f GiB -> %.1f GiB\n", before/1073741824, after/1073741824
}'
