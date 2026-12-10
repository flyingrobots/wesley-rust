#!/usr/bin/env bash
# Holmes probe P2c: full blank-line-insensitive rustfmt diffs (built-in "<",
# wesley-rust ">") for every codec/model output that P2b found UNEQUAL, so each
# changed line can be checked by eye against the named accepted rules.
# Read-only over the P1 dump.
set -u
dump=$TMPDIR/…
for dir in "$dump"/*/; do
  name=$(basename "$dir")
  for kind in models codecs; do
    a=$(rustfmt --edition 2021 --emit stdout "$dir/builtin-$kind.rs" 2>&1 | sed '1{/\.rs:$/d;}' | grep -v '^[[:space:]]*$')
    b=$(rustfmt --edition 2021 --emit stdout "$dir/external-$kind.rs" 2>&1 | sed '1{/\.rs:$/d;}' | grep -v '^[[:space:]]*$')
    if [ "$a" != "$b" ]; then
      echo "=== $name $kind"
      diff <(printf '%s\n' "$a") <(printf '%s\n' "$b") | grep '^[<>]'
    fi
  done
done
