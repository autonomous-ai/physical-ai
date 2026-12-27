# The real program with the lamp's start line, a stand-in for Harness beside it: which thread works at rest, and at what.
sudo sysctl -w kernel.perf_event_paranoid=-1 kernel.kptr_restrict=0 >/dev/null
threads() {
  for t in /proc/$1/task/*; do echo "$(basename $t) $(cat $t/schedstat) $(tr ' ' _ < $t/comm)"; done | sort
}
look() { # name, seconds, env...
  name=$1; shift
  D=$(mktemp -d); mkdir -m 700 $D/home $D/store $D/run; mkdir $D/bus; chmod 700 $D
  printf '#!/bin/sh\nexit 1\n' > $D/harness; chmod 755 $D/harness
  env HOME=$D/home "$@" target/release/pai-tasks serve --enable --watch --progress --push-wait --close-told --answer-ended --reply-named --harness-as-person --set-up-later --targets-from-machines claude --engines-from-machines --folder-missing --sign-in-by-code --app-socket $D/run/app.sock --dir $D/store --socket $D/run/request.sock --voice-socket $D/run/voice.sock --targets $D/store/targets.json --harness $D/harness --bus-root $D/bus > $D/log 2>&1 &
  P=$!; sleep 12
  if ! kill -0 $P; then echo "PROBE $name: it ended"; tail -20 $D/log; return; fi
  threads $P > $D/a; sleep 15; threads $P > $D/b
  echo "PROBE $name, of a core and rounds a second"
  join $D/a $D/b | awk '{c=($6-$2)/15e7; r=($8-$4)/15; t+=c; if (c>0.02) printf "PROBE   %-18s %6.2f %% %6.0f\n", $5, c, r} END {printf "PROBE   all %.2f %%\n", t}'
  PERF=$(ls /usr/lib/linux-tools/*/perf 2>/dev/null | tail -1)
  if [ -n "$PERF" ]; then
    $PERF record -q -e cpu-clock -F 999 -g -p $P -o $D/perf -- sleep 12 2>/dev/null
    $PERF report -i $D/perf --no-children -g none --sort comm,symbol --stdio 2>/dev/null | grep -v '^#' | grep . | head -40 | sed 's/^/PERF /'
  fi
  sudo timeout 6 strace -c -f -p $P 2>&1 | head -25 | sed 's/^/STRACE /'
  echo "LOG $name"; tail -12 $D/log | cut -c1-200
  kill $P; wait $P 2>/dev/null
}
look "as it is"
look "with the lamp's own agents direct" PAI_TASKS_CODEX_DIRECT=on PAI_TASKS_CLAUDE_DIRECT=on PAI_TASKS_HERMES_DIRECT=on PAI_TASKS_OPENCLAW_DIRECT=on PAI_AGENT_SERVICES=on PAI_SKILL_SECRETS=on PAI_SKILL_DEFAULT_AGENT=on PAI_MADE_SKILL_ASKS=on
