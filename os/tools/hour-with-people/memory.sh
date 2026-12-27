#!/bin/sh
# memory.sh on RUN | check | off : run ON the lamp as root. For Monday's hour the programs that keep something of a person see empty folders; the real ones aren't read or written.
#
# All of it lies in /run, so a restart takes it away. It deletes nothing, neither of the real folders nor of the hour's.
# Each program's unit gets its folder by way of ONE link, /run/pai-hour/now: it points at the hour's folders, or at `real`, which leads to the folders of always.
# So all of them change at once, or none. Nothing is started behind a step that failed.
# Ends with: 0 good, 1 nothing is switched, 2 it wasn't begun, 3 a real file changed or couldn't be summed, 4 it is stuck and nothing is started, 5 the real folders are back and not all stands.
set -u
umask 077
A=/run/pai-hour
C=/run/systemd/system.control
BUS=/opt/pai-brain-trial/bin/pai-bus
# Folders under /var/lib. The agents' two are written, and emptied, by pai-tasks alone.
KEEP="pai-memory pai-eyes pai-schedule pai-thought pai-seen pai-skills-state pai-tasks pai-hermes pai-openclaw"
# The test of all skills gives pai-skills a state of its own already: then that one stays, and the real one is as shut.
[ -e $C/pai-skills.service.d/zz-zz-a-skills.conf ] && KEEP="pai-memory pai-eyes pai-schedule pai-thought pai-seen pai-tasks pai-hermes pai-openclaw"
# Shut for the mind: the settings' door ("forget me" clears the town and the logs through it) and what the old monitor kept.
SHUT="/run/pai-setup-change /var/lib/pai-peek"
# Stopped in this order, started from its end: memory first.
STOP="pai-mind pai-hear pai-thought pai-learn pai-seen pai-skills pai-tasks pai-world pai-same-voice pai-schedule pai-eyes pai-memory"
START=$(for u in $STOP; do echo "$u"; done | tac)
# It sees Hermes' real folder of its own accord: silent in the hour, back with the real memory.
AGENT=pai-hermes-gateway

unit_of() { case $1 in pai-skills-state) echo pai-skills ;; pai-hermes | pai-openclaw) echo pai-tasks ;; *) echo "$1" ;; esac; }
now() { basename "$(readlink $A/now 2>/dev/null)" 2>/dev/null; }
is() { systemctl show "$1" -p "$2" --value; }
ran() { systemctl list-units 'pai-*.service' --state=active --no-legend --plain | awk '{print $1}' | grep -v '@' | sort; }

# Each file's number, size and age; and the content of all that isn't a program.
sums() {
  cd /var/lib || return 1
  find $KEEP pai-peek -type f -printf '%i %s %T@ %C@ %p\n' > "$1.list" || return 1
  sort -k5 "$1.list" || return 1
  find $KEEP pai-peek -type f ! -path '*/runtime/*' ! -path '*/node_modules/*' ! -path '*/hermes-agent/*' ! -path '*/.hermes/tools/*' \
    ! -path '*/.hermes/installs/*' ! -path 'pai-openclaw/node/*' -print0 > "$1.names" || return 1
  sort -z "$1.names" | xargs -0 nice sha256sum
}

# The units' settings, laid once. They hold in both directions: only the link changes. Each program looks from inside, before it starts, whether its folder is the link's.
lay() {
  for k in $KEEP; do [ -d "/var/lib/$k" ] || { echo "not on this lamp: /var/lib/$k"; return 1; }; done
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
  systemctl daemon-reload || return 1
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
  for u in $START; do
    systemctl start "$u" || { echo "NOT STARTED: $u, and nobody behind it"; return 1; }
    [ "$u" = pai-memory ] && { pages || return 1; }
  done
  if [ "$(now)" = real ]; then systemctl start $AGENT || return 1; fi
  # What went down with them comes up again.
  for u in $(ran | comm -13 - $A/ran); do
    [ "$u" = $AGENT.service ] && continue
    echo "started besides: $u"
    systemctl start "$u" || return 1
  done
  sleep 8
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
  if [ "$(now)" != real ]; then
    d=$(stat -c %d /var/lib)
    for k in $KEEP; do find "/var/lib/$k" -type f -printf "$d:%i\n"; done | sort > $A/real-files
    for f in /proc/[0-9]*/fd/*; do stat -L -c '%d:%i %n' "$f" 2>/dev/null; done | sort | join - $A/real-files > $A/open
    [ -s $A/open ] && no "OPEN IN A REAL FOLDER: $(wc -l < $A/open)"
    P=$(is pai-mind MainPID)
    [ -S "/proc/$P/root/run/pai-setup-change/change.sock" ] && no "THE MIND REACHES THE SETTINGS"
    [ "$(is $AGENT ActiveState)" = active ] && no "$AGENT RUNS, ON THE REAL FOLDER"
    [ -s /etc/pai/person/name ] && no "A NAME IS TYPED IN"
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
  up && stands || { echo "THE REAL FOLDERS ARE BACK, BUT NOT ALL STANDS"; [ $c = 3 ] || c=5; }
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
    case $RUN in '' | real | now | ran | open | real-files | *[!0-9a-z-]*) echo "a run has a name of its own, of small letters and numbers"; exit 2 ;; esac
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
