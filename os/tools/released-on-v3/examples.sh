#!/bin/bash
# Every example of the SDK, unchanged from origin/main, against the running lamp (ROBOT), the room played by pai-sim. usage: examples.sh REPO OUT
# run.sh sets ROBOT, BIN and DIR.
case ${ROBOT:-} in 127.0.0.1:*) ;; *) echo "ROBOT must be the virtual lamp on this machine, 127.0.0.1:PORT: these programs move a lamp"; exit 2;; esac
repo=$1; out=$2; ex=$out/examples; mkdir "$ex" || { echo "$out holds results already: give another OUT"; exit 2; }; git -C "$repo" archive origin/main sdk/examples | tar -x -C "$ex" --strip-components=2; cd "$ex" || exit 1
sim() { "$BIN/pai-sim" "$@" "$DIR" 2>&1 | sed 's/^/   [room] /'; }
go() { n=$1; secs=$2; shift 2; echo "== $n"; timeout -s INT -k 5 "$secs" "$@" >"$out/ex-$n.log" 2>&1 & E=$!; }
end() { wait $E; x=$?; [ $x = 124 ] && echo "   still running when stopped, as meant" || echo "   exit $x"; sed 's/^/   | /' "$out/ex-$n.log" | cut -c1-300 | tail -12; }
command -v node >/dev/null && { go hello-node 40 node hello.mjs; end; } || echo "== hello-node: not run, no node here"
sim people 0; sleep 6; go hello-nod 25 python -u hello-nod/main.py; sleep 6; sim people 1; end
go new_gesture 30 python -u new_gesture.py; end
go clap-light 20 python -u clap-light/main.py; sleep 6; sim clap; sleep .5; sim clap; sleep 5; end
go clap_dance 25 python -u clap_dance.py; sleep 6; sim clap; end
go sound_light 15 python -u sound_light.py; sleep 5; sim clap; end
go little-dance 45 python -u little-dance/main.py; sleep 3; for _ in $(seq 18); do sim sound music >/dev/null; sleep 1.5; done; end
go turn_to_face 15 python -u turn_to_face.py; end
go sitting_nudge 40 python -u sitting_nudge.py --minutes 0.1; end
go record 75 python -u record_replay.py record minute.json; end
go replay 75 python -u record_replay.py replay minute.json; end
go see-you 40 python -u see-you/main.py --now; end
go knock 30 python -u knock_thought.py; sleep 6; pai topic pub ears/sudden '{"short": true, "peak_db": -20, "floor_db": -60}' | sed 's/^/   [room] /'; end
go plan-evening 60 python -u plan-evening/main.py; end
go focus-buddy 35 python -u focus-buddy/main.py; sleep 6; pai topic pub focus/start '{"minutes": 0.2}' | sed 's/^/   [room] /'; end
