# The real program with the lamp's start line, a stand-in for Harness beside it: which thread works at rest, and at what.
sudo sysctl -w kernel.perf_event_paranoid=-1 kernel.kptr_restrict=0 >/dev/null
threads() {
  for t in /proc/$1/task/*; do echo "$(basename $t) $(cat $t/schedstat) $(tr ' ' _ < $t/comm)"; done | sort
}
look() { # name, env...
  name=$1; shift
  D=$(mktemp -d); mkdir -m 700 $D/home $D/store $D/run; mkdir $D/bus; chmod 700 $D
  printf '#!/bin/sh\nexit 1\n' > $D/harness; chmod 755 $D/harness
  env HOME=$D/home "$@" /tmp/${name%% *} serve --enable --watch --progress --push-wait --close-told --answer-ended --reply-named --harness-as-person --set-up-later --targets-from-machines claude --engines-from-machines --folder-missing --sign-in-by-code --app-socket $D/run/app.sock --dir $D/store --socket $D/run/request.sock --voice-socket $D/run/voice.sock --targets $D/store/targets.json --harness $D/harness --bus-root $D/bus > $D/log 2>&1 &
  P=$!; sleep 12
  if ! kill -0 $P; then echo "PROBE $name: it ended"; tail -20 $D/log; return; fi
  threads $P > $D/a; sleep 15; threads $P > $D/b
  echo "PROBE $name, of a core and rounds a second"
  join $D/a $D/b | awk '{c=($6-$2)/15e7; r=($8-$4)/15; t+=c; if (c>0.02) printf "PROBE   %-18s %6.2f %% %6.0f\n", $5, c, r} END {printf "PROBE   all %.2f %%\n", t}'
  kill $P; wait $P 2>/dev/null
}
for n in 1 2 3; do look "before $n"; look "after $n"; done
