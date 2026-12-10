#!/usr/bin/env bash
# Holmes probe P2: independent re-run of the PR body's rustfmt split claim
# ("56 outputs equal, 16 not"). For each fixture dumped by probe P1, format the
# built-in and wesley-rust outputs with rustfmt (stdout only; no file is
# modified) and print EQUAL or UNEQUAL per output. Read-only over the dump.
set -u
dump=$TMPDIR/…
for dir in "$dump"/*/; do
  name=$(basename "$dir")
  for kind in models codecs; do
    a=$(rustfmt --edition 2021 --emit stdout "$dir/builtin-$kind.rs" 2>&1)
    b=$(rustfmt --edition 2021 --emit stdout "$dir/external-$kind.rs" 2>&1)
    # rustfmt --emit stdout prefixes each file's output with its path; strip it.
    a=$(printf '%s\n' "$a" | sed '1{/\.rs:$/d;}')
    b=$(printf '%s\n' "$b" | sed '1{/\.rs:$/d;}')
    if [ "$a" = "$b" ]; then
      echo "EQUAL $name $kind"
    else
      echo "UNEQUAL $name $kind"
    fi
  done
done
