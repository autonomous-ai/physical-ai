#!/bin/sh
# memory.sh on RUN | check | off : run ON the lamp as root. For Monday's hour the programs that keep something of a person see empty folders; the real ones aren't read or written.
#
# All of it lies in /run, so a restart takes it away. It deletes nothing, neither of the real folders nor of the hour's.
# Each program's unit gets its folder by way of ONE link, /run/pai-hour/now: it points at the hour's folders, or at `real`, which leads to the folders of always.
# So all of them change at once, or none. On the way in nothing is started behind a step that failed; on the way back only a memory that fails holds up the rest.
# Ends with: 0 good, 1 nothing is switched, 2 it wasn't begun, 3 a real file changed or couldn't be summed, 4 it is stuck and nothing is started, 5 the real folders are back and not all stands.
set -u
umask 077
A=/run/pai-hour
C=/run/systemd/system.control
BUS=/opt/pai-brain-trial/bin/pai-bus
# Folders under /var/lib.
KEEP="pai-memory pai-eyes pai-schedule pai-thought pai-seen pai-skills-state"
# What only the agents see. Their programs lie in there too, so an empty folder is no agent: they are silent in the hour, and these are watched as the others are.
THEIRS="pai-tasks pai-hermes pai-openclaw"
# The test of all skills gives pai-skills a state of its own already: then that one stays, and the real one is as shut.
[ -e $C/pai-skills.service.d/zz-zz-a-skills.conf ] && KEEP="pai-memory pai-eyes pai-schedule pai-thought pai-seen"
# Shut for the mind: the settings' door ("forget me" clears the town and the logs through it) and what the old monitor kept.
SHUT="/run/pai-setup-change /var/lib/pai-peek"
# Stopped in this order, started from its end: memory first.
STOP="pai-mind pai-hear pai-thought pai-learn pai-seen pai-skills pai-world pai-same-voice pai-schedule pai-eyes pai-memory"
START=$(for u in $STOP; do echo "$u"; done | tac)
# Silent in the hour, whoever starts them, and back with the real memory: so the lamp takes no job meanwhile.
AGENT="pai-tasks pai-hermes-gateway"

unit_of() { case $1 in pai-skills-state) echo pai-skills ;; *) echo "$1" ;; esac; }
now() { basename "$(readlink $A/now 2>/dev/null)" 2>/dev/null; }
is() { systemctl show "$1" -p "$2" --value; }
ran() { systemctl list-units 'pai-*.service' --state=active --no-legend --plain | awk '{print $1}' | grep -v '@' | sort; }

# Each file's number, size and age; and the content of all that isn't a program.
sums() {
  cd /var/lib || return 1
  find $KEEP $THEIRS pai-peek -type f -printf '%i %s %T@ %C@ %p\n' > "$1.list" || return 1
  sort -k5 "$1.list" || return 1
  find $KEEP $THEIRS pai-peek -type f ! -path '*/runtime/*' ! -path '*/node_modules/*' ! -path '*/hermes-agent/*' ! -path '*/.hermes/tools/*' \
    ! -path '*/.hermes/installs/*' ! -path 'pai-openclaw/node/*' -print0 > "$1.names" || return 1
  sort -z "$1.names" | xargs -0 nice sha256sum
}

# The units' settings, laid once. They hold in both directions: only the link changes. Each program looks from inside, before it starts, whether its folder is the link's.
lay() {
  for k in $KEEP $THEIRS; do [ -d "/var/lib/$k" ] || { echo "not on this lamp: /var/lib/$k"; return 1; }; done
  for s in $SHUT; do [ -d "$s" ] || { echo "not on this lamp: $s"; return 1; }; done
  mkdir -p $A/real && chmod 0711 $A $A/real || return 1
  for k in $KEEP; do ln -sfn /var/lib/"$k" $A/real/"$k" || return 1; done
  for s in $SHUT; do ln -sfn "$s" $A/real/"$(basename "$s")" || return 1; done
  [ -L $A/now ] || ln -s real $A/now || return 1
  for u in $STOP; do
    f=$C/$u.service.d/zz-zz-hour.conf
    mkdir -p "$C/$u.service.d" || return 1
    {
      echo '[Service]'
      for k in $KEEP; do
        [ "$(unit_of "$k")" = "$u" ] || continue
        echo "BindPaths=$A/now/$k:/var/lib/$k"
        echo "ExecStartPre=/usr/bin/test /var/lib/$k -ef $A/now/$k"
      done
      if [ "$u" = pai-mind ]; then for s in $SHUT; do
        echo "BindPaths=$A/now/$(basename "$s"):$s"
        echo "ExecStartPre=/usr/bin/test $s -ef $A/now/$(basename "$s")"
      done; fi
    } > "$f.new" && chmod 0644 "$f.new" && mv "$f.new" "$f" || return 1
  done
  # A condition that isn't met skips the start and is no failure, so nothing is counted against them.
  for u in $AGENT; do
    f=$C/$u.service.d/zz-zz-hour.conf
    mkdir -p "$C/$u.service.d" && printf '[Service]\nExecCondition=/usr/bin/test %s -ef %s\n' $A/now $A/real > "$f.new" && chmod 0644 "$f.new" && mv "$f.new" "$f" || return 1
  done
  systemctl daemon-reload || return 1
  for u in $AGENT; do is "$u" ExecCondition | grep -qF "$A/now -ef $A/real" || { echo "systemd doesn't hold $u"; return 1; }; done
  for k in $KEEP; do is "$(unit_of "$k")" BindPaths | grep -qF "$A/now/$k:/var/lib/$k" || { echo "systemd doesn't have $k"; return 1; }; done
  for s in $SHUT; do is pai-mind BindPaths | grep -qF ":$s" || { echo "systemd doesn't have $s"; return 1; }; done
}

stopall() {
  systemctl stop $STOP $AGENT
  for u in $STOP $AGENT; do case $(is "$u" ActiveState) in inactive | failed) ;; *) echo "NOT STOPPED: $u"; return 1 ;; esac; done
}

# Memory first, and its own pages waited for: thinking lets its day go when memory's mark isn't the one it knows.
pages() {
  for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20; do
    P=$(is pai-memory MainPID)
    [ "$P" -gt 0 ] && $BUS info memory/pages 2>/dev/null | grep -q "publisher .*pid=$P " && return 0
    sleep 1
  done
  echo "MEMORY SAYS NO PAGES"
  return 1
}
up() {
  half=0
  # systemd counts the starts of the last minutes, and refuses a sixth.
  systemctl reset-failed $STOP $AGENT 2>/dev/null
  for u in $START; do
    systemctl start "$u" || {
      half=1
      [ "$(now)" = real ] && [ "$u" != pai-memory ] && { echo "NOT STARTED: $u, the others go on"; continue; }
      echo "NOT STARTED: $u, and nobody behind it"
      return 1
    }
    [ "$u" = pai-memory ] && { pages || return 1; }
  done
  if [ "$(now)" = real ]; then for u in $AGENT; do systemctl start "$u" || { echo "NOT STARTED: $u"; half=1; }; done; fi
  # What went down with them comes up again.
  for u in $(ran | comm -13 - $A/ran); do
    case " $AGENT " in *" ${u%.service} "*) continue ;; esac
    echo "started besides: $u"
    systemctl start "$u" || { echo "NOT STARTED: $u"; half=1; }
  done
  sleep 8
  [ $half = 0 ]
}

# Is a town set? The bus says its head, then the word itself. Only yes, no or unknown is told.
town() {
  b=$($BUS latest setup/place 2>/dev/null | tail -1 | sed 's/^[^}]*} *//')
  case $b in *'"name":"'[!\"]*) echo yes ;; '{'*'}') echo no ;; *) echo unknown ;; esac
}

# Which folder does each running program see, does anybody hold a real file open, and is all as it has to be?
stands() {
  bad=0
  no() { echo "$*"; bad=1; }
  for u in $STOP; do [ "$(is "$u" ActiveState)" = active ] || no "NOT RUNNING: $u"; done
  for k in $KEEP; do
    P=$(is "$(unit_of "$k")" MainPID)
    seen=$(stat -L -c %d:%i "/proc/$P/root/var/lib/$k" 2>/dev/null)
    [ -n "$seen" ] && [ "$seen" = "$(stat -L -c %d:%i "$A/now/$k")" ] || no "SEES ANOTHER $k THAN IT SHOULD"
    if [ "$(now)" = real ]; then [ "$seen" = "$(stat -c %d:%i "/var/lib/$k")" ] || no "DOES NOT SEE THE REAL $k"
    else [ "$seen" != "$(stat -c %d:%i "/var/lib/$k")" ] || no "SEES THE REAL $k"; fi
  done
  if [ "$(now)" = real ]; then for u in $AGENT; do [ "$(is "$u" ActiveState)" = active ] || no "NOT RUNNING: $u"; done
  else
    d=$(stat -c %d /var/lib)
    for k in $KEEP $THEIRS; do find "/var/lib/$k" -type f -printf "$d:%i\n"; done | sort > $A/real-files
    sort -u -o $A/real-files $A/real-files
    for f in /proc/[0-9]*/fd/*; do stat -L -c '%d:%i %n' "$f" 2>/dev/null; done | sort -k1,1 | join - $A/real-files > $A/held
    # Harness's own daemon is no program of the lamp's and runs on: it holds its log and its list of talks, and hears nothing of the hour. What it writes shows in the sums.
    : > $A/open
    beside=0
    while read -r id f; do
      P=${f#/proc/}
      if grep -q '/harnessd\.service$' "/proc/${P%%/*}/cgroup" 2>/dev/null; then beside=$((beside + 1)); else echo "$id $f" >> $A/open; fi
    done < $A/held
    [ -s $A/open ] && no "OPEN IN A REAL FOLDER: $(wc -l < $A/open)"
    P=$(is pai-mind MainPID)
    [ -S "/proc/$P/root/run/pai-setup-change/change.sock" ] && no "THE MIND REACHES THE SETTINGS"
    for u in $AGENT; do [ "$(is "$u" ActiveState)" = active ] && no "$u RUNS, ON THE REAL FOLDER"; done
    [ -s /etc/pai/person/name ] && no "A NAME IS TYPED IN"
    echo "silent for the hour: $AGENT; open real files of Harness's own daemon: $beside"
    echo "pages of people on the bus: $($BUS topics | grep -c '^memory/people/'); a town set: $(town)"
  fi
  [ "$(is pai-body LoadState) $(is pai-body ActiveState)" = "masked inactive" ] || no "THE BODY IS NOT HELD"
  [ $bad = 0 ]
}

# Back to the real folders.
home() {
  c=0
  H=$A/$(now)
  stopall || { echo "STUCK ON THE HOUR'S FOLDERS: nothing is started"; return 4; }
  if sums "$H.after" > "$H.after" && [ -s "$H.before" ] && cmp -s "$H.before" "$H.after"; then
    echo "NOT ONE BYTE OF THE REAL FOLDERS CHANGED ($(wc -l < "$H.after") lines)"
  else
    echo "THE REAL FOLDERS CHANGED, or couldn't be summed; lines that differ: $(diff "$H.before" "$H.after" | grep -c '^[<>]')"
    c=3
  fi
  ln -sfn real $A/now && [ "$(now)" = real ] || { echo "THE LINK DOESN'T TURN: nothing is started"; return 4; }
  up; came=$?
  stands && [ $came = 0 ] || { echo "THE REAL FOLDERS ARE BACK, BUT NOT ALL STANDS"; [ $c = 3 ] || c=5; }
  return $c
}

[ "$(id -u)" = 0 ] || exit 2
T=$(date +%s)
# A lost connection must not end it half way: systemd runs it, and this one only waits and shows what it said.
case ${1:-} in on | off)
  if [ -z "${HOUR_INSIDE:-}" ]; then
    mkdir -p $A && chmod 0711 $A || exit 2
    L=$A/said-$T-$$
    systemd-run --quiet --collect --wait --unit=hour-memory -p "StandardOutput=append:$L" -p "StandardError=append:$L" --setenv=HOUR_INSIDE=1 --setenv=PATH="$PATH" /bin/sh "$(readlink -f "$0")" "$@"
    c=$?
    cat "$L" 2>/dev/null || echo "IT DID NOT RUN"
    exit $c
  fi ;;
esac
case ${1:-} in
  on)
    RUN=${2:-}
    case $RUN in '' | real | now | ran | open | held | real-files | *[!0-9a-z-]*) echo "a run has a name of its own, of small letters and numbers"; exit 2 ;; esac
    H=$A/$RUN
    [ -e "$H" ] && { echo "$H is there already: every run has a new name"; exit 2; }
    [ -L $A/now ] && [ "$(now)" != real ] && { echo "one is on: $(now)"; exit 2; }
    [ "$(is pai-mind FragmentPath)" = $C/pai-mind.service ] || { echo "no trial build is on"; exit 2; }
    [ -s /etc/pai/person/name ] && { echo "A NAME IS TYPED IN: whoever set the lamp up could be forgotten"; exit 2; }
    lay || { echo "THE SETTINGS DIDN'T ALL GO IN: nothing is stopped"; exit 2; }
    mkdir "$H" && chmod 0711 "$H" || exit 2
    for k in $KEEP; do mkdir "$H/$k" && chown --reference="/var/lib/$k" "$H/$k" && chmod --reference="/var/lib/$k" "$H/$k" || exit 2; done
    for s in $SHUT; do mkdir -m 0755 "$H/$(basename "$s")" || exit 2; done
    ran > $A/ran
    [ -s $A/ran ] || exit 2
    if stopall && sums "$H.before" > "$H.before" && [ -s "$H.before" ]; then echo "$(wc -l < "$H.before") lines kept about the real files"
    else
      echo "NOT ALL STOPPED, or not all could be summed: nothing is switched"
      if up && stands; then echo "all runs as before"; else echo "NOT ALL RUNS AS BEFORE"; fi
      exit 1
    fi
    ln -sfn "$RUN" $A/now
    if [ "$(now)" = "$RUN" ] && up && stands; then echo "THE HOUR'S OWN MEMORY IS ON, after $(($(date +%s) - T)) s"
    else
      echo "NOT GOOD, going back"
      home || exit $?
      exit 1
    fi
    ;;
  check) stands && echo "all see the folders of: $(now)" ;;
  off)
    [ -L $A/now ] && [ -s $A/ran ] || { echo "none was ever on"; exit 2; }
    if [ "$(now)" = real ]; then
      stands > /dev/null && { echo "none is on, and all stands"; exit 2; }
      echo "none is on, but not all stands: it broke off before the link turned"
      up && stands && { echo "ALL RUNS AGAIN, on the real folders"; exit 0; }
      exit 5
    fi
    home
    c=$?
    [ $c = 0 ] && echo "THE REAL MEMORY IS BACK, after $(($(date +%s) - T)) s"
    exit $c
    ;;
  *) sed -n 2,7p "$0"; exit 2 ;;
esac
