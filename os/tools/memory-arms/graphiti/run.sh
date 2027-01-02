#!/bin/bash
# Graphiti 1.0.1 behind bench.py, with a Neo4j of its own for each record. Everything lies in FOLDER, for its owner alone.
#
#   run.sh prepare FOLDER               Neo4j 5.26.0, Java 21 and Ollama by their sums, its nomic-embed-text, Graphiti by requirements.txt (a Mac with an Intel chip); asks no model
#   run.sh go FOLDER RECORD NAME        RECORD has lines.jsonl and questions.jsonl -> FOLDER/NAME/found.jsonl. Stopped? The same line again goes on behind the last talk
#   run.sh again FOLDER RECORD NAME     asks a record that is through once more from its graph, and takes nothing in again; what was found before stays as NAME-before
#   run.sh how FOLDER NAME              how far it is, numbers alone
#
# go needs BENCH_MODEL_URL, the broker on this machine. PORT is its database's and the one after it its embedding's, 18920 without one: two records at once need two.
set -u; H=$(cd "$(dirname "$0")" && pwd); A=$(dirname "$H"); DO=${1:-}; F=${2:-}
[ -n "$F" ] || { sed -n '2,9p' "$0"; exit 1; }
umask 077; mkdir -p "$F"; F=$(cd "$F" && pwd)
case $DO in
prepare)
  mkdir -p "$F/neo" && cd "$F/neo" || exit 1
  [ -s neo4j.tgz ] || curl -fsSL -o neo4j.tgz https://dist.neo4j.org/neo4j-community-5.26.0-unix.tar.gz || exit 1
  [ -s jre.tgz ] || curl -fsSL -o jre.tgz "https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.13.1%2B2/OpenJDK21U-jre_x64_mac_hotspot_21.0.13.1_2.tar.gz" || exit 1
  [ -s ollama.tgz ] || curl -fsSL -o ollama.tgz https://github.com/ollama/ollama/releases/download/v0.40.26/ollama-darwin.tgz || exit 1
  shasum -a 256 -c "$H/neo.sha256" || exit 1
  [ -x ollama/ollama ] || { mkdir -p ollama && tar -xzf ollama.tgz -C ollama; } || exit 1
  [ -d neo4j-community-5.26.0 ] || tar -xzf neo4j.tgz || exit 1
  ls -d jdk*/Contents/Home > /dev/null 2>&1 || tar -xzf jre.tgz || exit 1
  [ -x "$F/V/bin/python" ] || { uv venv -q --python 3.12 "$F/V" && uv pip install -q --python "$F/V/bin/python" -r "$H/requirements.txt"; } || exit 1
  export OLLAMA_HOST=127.0.0.1:18929 OLLAMA_MODELS="$F/neo/models" HOME="$F/neo"
  "$F/neo/ollama/ollama" serve > "$F/neo/ollama.out" 2>&1 & one=$!; trap 'kill $one 2>/dev/null' EXIT; sleep 3
  "$F/neo/ollama/ollama" pull nomic-embed-text > /dev/null 2>&1 || { echo "nomic-embed-text wasn't fetched"; exit 1; }
  "$F/neo/ollama/ollama" list; echo prepared;;
again|go)
  R=$(cd "$3" && pwd) && N=$4 && P=${PORT:-18920} && E=$((P+1)) && : "${BENCH_MODEL_URL:?the broker, please}" || exit 1
  O="$F/$N"
  if [ "$DO" = again ]; then [ -e "$O/counts.json" ] && [ ! -e "$O-before" ] && mv "$O" "$O-before" || { echo "$N isn't through yet, or was asked again before"; exit 1; }; fi
  [ -e "$O/counts.json" ] && { echo "$N is through already"; exit 1; }
  for p in "$P" "$E"; do lsof -nP -iTCP:"$p" -sTCP:LISTEN > /dev/null && { echo "port $p is taken"; exit 1; }; done
  D="$F/$N.graph"; mkdir -p "$D/conf" "$D/data" "$D/logs" "$D/run"; cp "$F"/neo/neo4j-community-5.26.0/conf/*.xml "$D/conf/"
  printf '%s\n' "server.directories.data=$D/data" "server.directories.logs=$D/logs" "server.directories.run=$D/run" server.default_listen_address=127.0.0.1 "server.bolt.listen_address=127.0.0.1:$P" \
    server.http.enabled=false server.https.enabled=false dbms.security.auth_enabled=false dbms.usage_report.enabled=false client.allow_telemetry=false db.logs.query.enabled=OFF \
    server.memory.heap.initial_size=1g server.memory.heap.max_size=3g server.memory.pagecache.size=1g > "$D/conf/neo4j.conf"
  export JAVA_HOME; JAVA_HOME=$(ls -d "$F"/neo/jdk*/Contents/Home)
  NEO4J_CONF="$D/conf" sandbox-exec -f "$H/shut.sb" "$F/neo/neo4j-community-5.26.0/bin/neo4j" console > "$D/neo4j.out" 2>&1 & one=$!
  OLLAMA_HOST=127.0.0.1:$E OLLAMA_MODELS="$F/neo/models" OLLAMA_KEEP_ALIVE=-1 HOME="$F/neo" sandbox-exec -f "$H/shut.sb" "$F/neo/ollama/ollama" serve > "$D/ollama.out" 2>&1 & two=$!
  trap 'kill $(lsof -nP -t -a -iTCP:'"$P"' -sTCP:LISTEN) $one $two 2>/dev/null; wait $one $two 2>/dev/null' EXIT
  for _ in $(seq 60); do grep -q 'Started\.' "$D/neo4j.out" && break; sleep 1; done
  grep -q 'Started\.' "$D/neo4j.out" || { echo "Neo4j doesn't start, see $N.graph/neo4j.out"; exit 1; }
  [ -e "$O" ] && mv "$O" "$O-stopped-$(date +%s)"
  GRAPHITI_TELEMETRY_ENABLED=false EMBED_URL="http://127.0.0.1:$E/v1" EMBED_MODEL=nomic-embed-text SANDBOX="$H/shut.sb" GRAPH_AT="$D" GRAPH_FILES="$D/data" GRAPH_BOLT="bolt://127.0.0.1:$P" \
    python3 -B "$A/bench.py" "$R" "$O" -- "$F/V/bin/python" "$A/arms/graphiti_graph.py" > "$F/$N.out" 2> "$F/$N.err"; e=$?
  echo "$N: exit $e, $(date +%H:%M)"; "$0" how "$F" "$N"; exit $e;;
how)
  python3 -I - "$F" "$3" <<'P'
import json, os, sys
at, name = sys.argv[1:]
def rows(path):
    return [json.loads(line) for line in open(path, encoding="utf-8")] if os.path.exists(path) else []
talks, found = {row["talk"]: row for row in rows(f"{at}/{name}.graph/talks.jsonl")}, rows(f"{at}/{name}/found.jsonl")
took = [row["s"] for row in talks.values()]
why = {}
for row in talks.values():
    if row["why"] and not row["episode"]:
        why[row["why"]] = why.get(row["why"], 0) + 1
size = sum(os.path.getsize(os.path.join(d, f)) for d, _, fs in os.walk(f"{at}/{name}.graph/data") for f in fs)
print("talks", len(talks), "| left out", sum(why.values()), why or "", "| facts", sum(row["facts"] for row in talks.values()), "| hours so far", round(sum(took) / 3600, 2), "| seconds a talk, middle", sorted(took)[len(took) // 2] if took else "-", "| MB on the disk", round(size / 1e6))
if found:
    print("asked", len(found), "| found nothing", sum(not row["found"] for row in found), "| of the first ten", sum(not row["found"] for row in found[:10]), "| letters found, middle", sorted(len(row["found"]) for row in found)[len(found) // 2])
P
  ;;
*) sed -n '2,9p' "$0"; exit 1;;
esac
