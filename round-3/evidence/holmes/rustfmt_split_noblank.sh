#!/usr/bin/env bash
# Holmes probe P2b: as rustfmt_split.sh, but blank lines are dropped from both
# rustfmt outputs before comparing (rustfmt keeps a single blank line between
# items, which prettyplease removes). Prints EQUAL/UNEQUAL per output and, for
# UNEQUAL, the first differing lines (diff, first 6 lines). Read-only.
set -u
dump=$TMPDIR/…
for dir in "$dump"/*/; do
  name=$(basename "$dir")
  for kind in models codecs; do
    a=$(rustfmt --edition 2021 --emit stdout "$dir/builtin-$kind.rs" 2>&1 | sed '1{/\.rs:$/d;}' | grep -v '^[[:space:]]*$')
    b=$(rustfmt --edition 2021 --emit stdout "$dir/external-$kind.rs" 2>&1 | sed '1{/\.rs:$/d;}' | grep -v '^[[:space:]]*$')
    if [ "$a" = "$b" ]; then
      echo "EQUAL $name $kind"
    else
      echo "UNEQUAL $name $kind"
      diff <(printf '%s\n' "$a") <(printf '%s\n' "$b") | head -6 | sed 's/^/    /'
    fi
  done
done
