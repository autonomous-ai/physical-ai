#!/bin/bash
# EverOS 1.8.0 on GroupMemBench, one command a part. An Apple Mac or Linux: its database has no build for an Intel Mac. EVEROS.md says why each setting.
#
#   everos.sh prepare FOLDER      fetches its packages by everos.lock.txt (0.4 GB) and its embedding model for Ollama (2.5 GB); asks no model
#   everos.sh first FOLDER PART   the first 1,000 lines and ten questions: does it find anything, and what does it cost?
#   everos.sh run FOLDER PART     Healthcare, Manufacturing, Finance or Technology, whole -> FOLDER/run-PART-everos/found.jsonl
#
# FOLDER is run.sh's, after its `prepare`. first and run need BENCH_RELAY_FILE, as run.sh does. AT_ONCE: calls at a time, 4. STAND_IN=1: no model.
set -u; H=$(cd "$(dirname "$0")" && pwd); A=$(dirname "$H"); DO=${1:-}; F=${2:-}; D=${3:-}
[ -n "$F" ] || { sed -n '2,8p' "$0"; exit 1; }
umask 077; mkdir -p "$F"; F=$(cd "$F" && pwd); E="$F/everos"; export EMBED_URL=${EMBED_URL:-http://127.0.0.1:11434/v1} EMBED_MODEL=${EMBED_MODEL:-qwen3-embedding:4b}
case $DO in
prepare)
  [ "$(uname -s)-$(uname -m)" = Darwin-x86_64 ] && { echo "an Intel Mac: EverOS's database has no build for it"; exit 1; }
  [ -d "$E" ] || uv venv -q --python 3.12 "$E" || exit 1
  VIRTUAL_ENV="$E" uv pip install -q -r "$H/everos.lock.txt" || exit 1
  ollama pull "$EMBED_MODEL" > /dev/null 2>&1 || { echo "no Ollama, or it can't fetch $EMBED_MODEL"; exit 1; }
  echo "prepared";;
first|run)
  [ -f "$F/data/$D/lines.jsonl" ] || { echo "run.sh prepare first, and a part's name"; exit 1; }
  n=$(curl -s -m 120 "$EMBED_URL/embeddings" -H 'content-type: application/json' -d "{\"model\":\"$EMBED_MODEL\",\"input\":[\"a word\"],\"dimensions\":1024}" | python3 -c 'import json,sys; print(len(json.load(sys.stdin)["data"][0]["embedding"]))')
  [ "$n" = 1024 ] || { echo "the embedding server gave ${n:-nothing} instead of 1024 numbers"; exit 1; }
  R="$F/data/$D"; O="$F/run-$D-everos"
  if [ $DO = first ]; then
    R="$F/data/$D-first"; O="$F/first-$D-everos-$(date +%H%M%S)"; mkdir -p "$R"
    python3 -I - "$F/data/$D" "$R" <<'P' || exit 1
import json, sys
lines = open(sys.argv[1] + "/lines.jsonl", encoding="utf-8").read().splitlines()[:1000]
asked = [json.loads(row) for row in open(sys.argv[1] + "/questions.jsonl", encoding="utf-8")]
last = json.loads(lines[-1])
open(sys.argv[2] + "/lines.jsonl", "w", encoding="utf-8").write("\n".join(lines) + "\n")
open(sys.argv[2] + "/questions.jsonl", "w", encoding="utf-8").writelines(
    json.dumps({**q, "after": last["id"], "at_ms": last["at_ms"] + 60_000}) + "\n" for q in asked[::max(1, len(asked) // 10)][:10])
P
  fi
  [ -e "$O" ] && { echo "$O is there already: nobody runs a part twice"; exit 1; }
  P=${BROKER_PORT:-18789}; lsof -nP -iTCP:$P -sTCP:LISTEN > /dev/null && { echo "port $P is taken"; exit 1; }
  [ -n "${STAND_IN:-}" ] || : "${BENCH_RELAY_FILE:?the relay\'s file, please}"
  export BENCH_MODEL=qwen/qwen4-35b-a3b BENCH_MODEL_WITH='{"reasoning_effort":"none"}' BENCH_RELAY_ROUTE=${BENCH_RELAY_ROUTE:-api/v1/ai/v1/qwen/v1} BENCH_AT_ONCE=${AT_ONCE:-4}
  export EVEROS="$E/bin/everos" SANDBOX="$H/shut.sb" EVEROS_OWNER=group EVEROS_SESSION=group EVEROS_METHOD=llm_multiround EVEROS_TOP=20
  # Waits alone, so that a call in the broker's queue isn't given up: nothing of what it keeps or finds.
  export EVEROS_LLM__TIMEOUT_SECONDS=600 EVEROS_EMBEDDING__TIMEOUT_SECONDS=300 EVEROS_MEMORIZE__SESSION_LOCK_TIMEOUT_SECONDS=3600
  python3 -B "$A/broker.py" $P "$O.calls.jsonl" ${STAND_IN:+--stand-in} > "$O.broker.log" 2>&1 & one=$!; trap 'kill $one 2>/dev/null' EXIT; sleep 2
  kill -0 $one || { cat "$O.broker.log"; exit 1; }
  BENCH_MODEL_URL=http://127.0.0.1:$P/$D-everos/v1 python3 -B "$A/bench.py" "$R" "$O" -- python3 -B "$A/arms/everos.py" > "$O.out" 2> "$O.err"; e=$?
  python3 -I - "$O" "$e" <<'P'
import json, os, sys
rows = lambda path: [json.loads(row) for row in open(path, encoding="utf-8")] if os.path.exists(path) else []
found, calls = rows(sys.argv[1] + "/found.jsonl"), rows(sys.argv[1] + ".calls.jsonl")
size = sum(os.path.getsize(os.path.join(at, name)) for at, _, names in os.walk(sys.argv[1] + "/arm") for name in names)
print(f"exit {sys.argv[2]} · {len(found)} asked, {sum(not q['found'] for q in found)} found nothing · {len(calls)} calls, {sum(c['status'] != 200 for c in calls)} failed, "
      f"{sum(c.get('in') or 0 for c in calls):,} tokens in, {sum(c.get('out') or 0 for c in calls):,} out · {size / 1e6:.0f} MB on the disk · lost: {open(sys.argv[1] + '.err').read().count('request(s) lost')}")
P
  ;;
*) sed -n '2,8p' "$0"; exit 1;;
esac
