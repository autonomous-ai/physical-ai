#!/bin/bash
# GroupMemBench where the key is. Everything goes into FOLDER; our Qwen gets one call at a time, and only from 0:45 to 7:00 in Viet Nam (gate.py; HOURS="HH:MM HH:MM" for others).
#
#   run.sh prepare FOLDER     fetches the public data at its commit and Mastra's four packages by their lock file; asks no model
#   run.sh ours FOLDER        the questions of every questions-N.jsonl beside this file that have no reply yet -> FOLDER/replies-N.jsonl
#   run.sh mastra FOLDER      loads and asks Mastra, part after part -> FOLDER/run-PART-mastra/found.jsonl; a part that is through isn't begun again
#
# ours and mastra need BENCH_RELAY_FILE, the relay's file, and take BENCH_RELAY_ROUTE. Neither is ever printed. FOLDER/STOP shuts the gate; whoever waits goes on once it's gone.
set -u; H=$(cd "$(dirname "$0")" && pwd); A=$(dirname "$H"); DO=${1:-}; F=${2:-}
[ -n "$F" ] || { sed -n '2,10p' "$0"; exit 1; }
umask 077; mkdir -p "$F"; F=$(cd "$F" && pwd)
PARTS="Finance Technology Healthcare Manufacturing"; C=461f00c3e8a1a4a3a2ed5814b729014502c4702f
case $DO in
prepare)
  if [ ! -d "$F/data/Manufacturing" ]; then
    [ -d "$F/checkout" ] || { git init -q "$F/checkout" && git -C "$F/checkout" fetch -q --depth 1 https://github.com/UCSB-NLP-Chang/GroupMemBench "$C" && git -C "$F/checkout" checkout -q FETCH_HEAD; } || exit 1
    [ "$(git -C "$F/checkout" rev-parse HEAD)" = "$C" ] || { echo "another commit of the data"; exit 1; }
    mkdir -p "$F/data"; for d in $PARTS; do [ -d "$F/data/$d" ] || python3 -B "$A/groupmem.py" "$F/checkout" $d "$F/data/$d" || exit 1; done
  fi
  (cd "$F/data" && shasum -a 256 -c "$H/data.sha256") || exit 1
  mkdir -p "$F/mastra" && cp "$H/package.json" "$H/package-lock.json" "$F/mastra/" && (cd "$F/mastra" && npm ci --ignore-scripts --no-audit --no-fund) || exit 1
  echo "prepared";;
ours|mastra)
  [ -d "$F/data/Manufacturing" ] || { echo "run.sh prepare first"; exit 1; }
  : "${BENCH_RELAY_FILE:?the relay\'s file, please}"
  export BENCH_MODEL=qwen/qwen4-35b-a3b BENCH_MODEL_WITH='{"reasoning_effort":"none"}' BENCH_RELAY_ROUTE=${BENCH_RELAY_ROUTE:-api/v1/ai/v1/qwen/v1} BENCH_WAIT_S=90 BENCH_STREAM=1 BENCH_AT_ONCE=1
  B=${BROKER_PORT:-18779}; P=${GATE_PORT:-18778}
  for p in $B $P; do lsof -nP -iTCP:$p -sTCP:LISTEN > /dev/null && { echo "port $p is taken: does the other half run? One at a time"; exit 1; }; done
  python3 -B "$A/broker.py" $B "$F/calls.jsonl" ${STAND_IN:+--stand-in} > "$F/broker.log" 2>&1 & one=$!
  GATE_AT="$F" python3 -B "$H/gate.py" $P $B ${HOURS:-00:45 07:00} > "$F/gate.log" 2>&1 & two=$!
  trap 'kill $one $two 2>/dev/null' EXIT; sleep 2
  kill -0 $one && kill -0 $two || { cat "$F/broker.log" "$F/gate.log"; exit 1; }
  if [ $DO = ours ]; then
    for q in "$H"/questions-*.jsonl; do n=$(basename "$q"); BENCH_MODEL_URL=http://127.0.0.1:$P/ours/v1 python3 -B "$H/looks.py" "$F/data" "$q" "$F/replies-${n#questions-}" || exit 1; done
  else
    export SANDBOX="$H/shut.sb" MASTRA_AT="$F/mastra"
    for d in ${ONLY:-$PARTS}; do for t in 1 2; do f="$F/run-$d-mastra"; [ -e "$f/counts.json" ] && break
      [ -e "$f" ] && mv "$f" "$f-broken-$(date +%s)"
      BENCH_MODEL_URL=http://127.0.0.1:$P/$d-mastra/v1 python3 -B "$A/bench.py" "$F/data/$d" "$f" -- node "$A/arms/mastra.mjs" > "$f.out" 2> "$f.err"; e=$?
      echo "$d: try $t, exit $e, $(wc -l < "$f/found.jsonl" | tr -d ' ') of $(wc -l < "$F/data/$d/questions.jsonl" | tr -d ' ') questions, $(date +%H:%M)"; done; done
  fi;;
*) sed -n '2,10p' "$0"; exit 1;;
esac
