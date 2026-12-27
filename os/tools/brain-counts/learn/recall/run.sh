#!/usr/bin/env bash
# Run from either unpacked artifact. "both" expects the two sibling directories.
set -euo pipefail
export LC_ALL=C
dir=$(cd "$(dirname "$0")" && pwd -P)
export PAI_MEMORY_SEMANTIC_MODEL="${PAI_MEMORY_SEMANTIC_MODEL:-/opt/pai/memory/models/semantic}"
scratch=$(mktemp -d /tmp/recall-report.XXXXXXXX)
trap 'rm -f "$scratch"/{before,after,only}.{log,ids,times}; rmdir "$scratch"' EXIT

run_recall() (
  cd "$1"
  sha256sum -c SHA256SUMS
  cat encoder.txt
  (cd "$PAI_MEMORY_SEMANTIC_MODEL" && sha256sum -c "$1/model.sha256")
  # ZIP downloads from Actions lose their executable bits.
  chmod u+x time_spoken_recall_over_bus
  ./time_spoken_recall_over_bus --ignored --nocapture --exact \
    server::services::tests::time_spoken_recall_over_bus 2>&1 | tee "$scratch/$2.log"
  awk -v out="$scratch/$2" '
    $1 == "BUS96" {
      key = $2 " " $3
      if (seen[key,$4]++ || length($9) != 64) exit 2
      print key, $4, $5, $9 > (out ".ids")
      if ($4 == 0) words[key] = $6
      else if ($4 == 1 && (key in words)) {
        print words[key] + $6 > (out ".times")
        n++
      } else exit 2
    }
    END { if (n != 33) {print "Expected 33 pairs, got", n > "/dev/stderr"; exit 1} }
  ' "$scratch/$2.log"
  first=$(head -1 "$scratch/$2.times")
  sort -n "$scratch/$2.times" | awk -v first="$first" '
    NR==17 {middle=$1} NR==30 {p90=$1}
    END {printf "PAIR96 n=33 first=%.3f median=%.3f p90=%.3f ms\n", first/1000, middle/1000, p90/1000}'
)

case "${1:-one}" in
  one) run_recall "$dir" only ;;
  both)
    run_recall "$dir/../recall-71719bd5bc" before
    run_recall "$dir/../recall-f38626dc7e" after
    cmp "$scratch/before.ids" "$scratch/after.ids"
    echo "All 66 reply digests and counts match."
    ;;
  *) echo "usage: bash run.sh [both]" >&2; exit 2 ;;
esac
