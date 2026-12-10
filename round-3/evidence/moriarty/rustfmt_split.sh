#!/usr/bin/env bash
# Independent oracle for the parity report (Moriarty, case wr16-r3b).
# For every fixture directory written by the probe-instrumented harness
# (calibration worktree only), format the built-in and wesley-rust outputs
# with rustfmt (a printer independent of prettyplease) and report whether
# they are equal. With argument "diff", print the unified diff of each
# unequal pair after rustfmt. Writes nothing; prints to stdout only.
set -u
root=$TMPDIR/…
mode="${1:-split}"
# Second argument "B" ignores changes that only insert or delete blank lines
# (diff -B), the one layout difference rustfmt does not normalise.
blank="${2:-}"
dflag=""
[ "$blank" = B ] && dflag="-B"
equal=0
unequal=0
for dir in "$root"/*/; do
  name=$(basename "$dir")
  for kind in models codecs; do
    b="$dir/builtin_$kind.rs"
    e="$dir/external_$kind.rs"
    [ -f "$b" ] || continue
    if diff $dflag -q <(rustfmt --edition 2021 < "$b" 2>&1) <(rustfmt --edition 2021 < "$e" 2>&1) > /dev/null; then
      equal=$((equal + 1))
      [ "$mode" = split ] && echo "EQUAL   $kind $name"
    else
      unequal=$((unequal + 1))
      if [ "$mode" = split ]; then
        echo "UNEQUAL $kind $name"
      else
        echo "=== $kind $name"
        diff $dflag -u <(rustfmt --edition 2021 < "$b" 2>&1) <(rustfmt --edition 2021 < "$e" 2>&1) | grep -E '^[-+]' | grep -vE '^(---|\+\+\+) '
      fi
    fi
  done
done
echo "equal=$equal unequal=$unequal"
