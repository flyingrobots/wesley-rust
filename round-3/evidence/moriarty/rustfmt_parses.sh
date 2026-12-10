#!/usr/bin/env bash
# Control for rustfmt_split.sh: confirm rustfmt parsed every output it
# compared, so that an EQUAL is not two identical parse errors. Prints one
# line per file that rustfmt rejects, then a count. Writes nothing.
set -u
root=$TMPDIR/…
ok=0
bad=0
for f in "$root"/*/*.rs; do
  if rustfmt --edition 2021 < "$f" > /dev/null 2>&1; then
    ok=$((ok + 1))
  else
    bad=$((bad + 1))
    echo "REJECTED $f"
  fi
done
echo "parsed=$ok rejected=$bad"
