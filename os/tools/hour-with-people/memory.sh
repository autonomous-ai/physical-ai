#!/bin/sh
# memory.sh on RUN | check RUN | off RUN : run ON the lamp as root. For Monday's hour the programs that keep something of a person see empty folders; the real ones aren't read or written.
# All of it lies in /run: a restart takes it away. It deletes nothing of the real folders and nothing of the hour's.
set -u; umask 077; V=$1; RUN=$2; H=/run/pai-hour/$RUN; C=/run/systemd/system.control; DI=zz-zz-hour.conf; BUS=/opt/pai-brain-trial/bin/pai-bus
KEEP="pai-memory pai-eyes pai-schedule pai-thought pai-seen pai-skills-state pai-tasks"          # folders under /var/lib
STOP="pai-mind pai-hear pai-thought pai-learn pai-seen pai-skills pai-tasks pai-world pai-same-voice pai-schedule pai-eyes pai-memory"   # in this order; started from the end
unit_of(){ [ $1 = pai-skills-state ] && echo pai-skills || echo $1; }
START=$(for u in $STOP; do echo $u; done | tac)
sums(){ cd /var/lib && find $KEEP pai-peek -type f ! -path 'pai-tasks/.harness/runtime/*' -print0 | sort -z | xargs -0 sha256sum; }
stopall(){ systemctl stop $STOP; for u in $STOP; do s=$(systemctl show $u -p ActiveState --value); [ "$s" = inactive ] || [ "$s" = failed ] || { echo "NOT STOPPED $u $s"; return 1; }; done; }
startall(){ for u in $START; do systemctl start $u || echo "NOT STARTED $u"
    [ $u = pai-memory ] && { ok=; for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do P=$(systemctl show pai-memory -p MainPID --value); $BUS info memory/pages 2>/dev/null | grep -q "publisher .*pid=$P " && { ok=1; break; }; sleep 1; done; [ -n "$ok" ] || { echo "MEMORY SAYS NO PAGES"; return 1; }; }; done; return 0; }
# which folder does each running program see, and does it hold a file open in one it must not
sees(){ want=$1; bad=0; for k in $KEEP; do u=$(unit_of $k); P=$(systemctl show $u -p MainPID --value); [ "$P" -gt 0 ] || { echo "NO $u"; bad=1; continue; }
    a=$(stat -L -c %d:%i /proc/$P/root/var/lib/$k); r=$(stat -c %d:%i /var/lib/$k); h=$(stat -c %d:%i $H/$k 2>/dev/null)
    if [ $want = hour ]; then [ "$a" = "$h" ] && [ "$a" != "$r" ] || { echo "$u SEES THE REAL $k"; bad=1; }; else [ "$a" = "$r" ] || { echo "$u DOES NOT SEE THE REAL $k"; bad=1; }; fi; done
  if [ $want = hour ]; then
    d=$(stat -c %d /var/lib); for k in $KEEP; do for i in $(find /var/lib/$k -type f ! -path '*/.harness/runtime/*' -printf '%i\n'); do echo $d:$i; done; done | sort > /run/pai-hour/real-files
    for f in /proc/[0-9]*/fd/*; do stat -L -c '%d:%i %n' $f 2>/dev/null; done | sort | join - /run/pai-hour/real-files > /run/pai-hour/open; [ -s /run/pai-hour/open ] && { echo "OPEN IN A REAL FOLDER: $(wc -l < /run/pai-hour/open)"; bad=1; }
    P=$(systemctl show pai-mind -p MainPID --value); [ -S /proc/$P/root/run/pai-setup-change/change.sock ] && { echo "THE MIND REACHES THE SETTINGS"; bad=1; }
    [ -s /etc/pai/person/name ] && { echo "A NAME IS TYPED IN"; bad=1; }; fi
  [ "$(systemctl show pai-body -p LoadState --value) $(systemctl show pai-body -p ActiveState --value)" = "masked inactive" ] || { echo "THE BODY IS NOT HELD"; bad=1; }
  for u in $STOP; do [ "$(systemctl show $u -p ActiveState --value)" = active ] || { echo "$u IS NOT RUNNING"; bad=1; }; done; [ $bad = 0 ]; }
away(){ for k in $KEEP; do rm -f $C/$(unit_of $k).service.d/$DI; done; rm -f $C/pai-mind.service.d/$DI; systemctl daemon-reload; }
[ "$(id -u)" = 0 ] || exit 2
case $RUN in ''|*[!0-9a-z-]*) echo "a run is named with small letters and numbers"; exit 2;; esac
case $V in
on) [ -e $H ] && { echo "$H is there already: every run has a new name"; exit 2; }; [ -e /run/pai-hour/on ] && { echo "one is on: $(cat /run/pai-hour/on)"; exit 2; }
  [ "$(systemctl show pai-mind -p FragmentPath --value)" = $C/pai-mind.service ] || { echo "no trial build is on"; exit 2; }
  mkdir -p $H; chmod 0711 /run/pai-hour $H; for k in $KEEP; do mkdir $H/$k; chown --reference=/var/lib/$k $H/$k; chmod --reference=/var/lib/$k $H/$k; done
  T=$(date +%s); stopall || { startall; exit 1; }; sums > $H/before; echo "$(wc -l < $H/before) real files summed"
  for k in $KEEP; do u=$(unit_of $k); mkdir -p $C/$u.service.d; printf '[Service]\nBindPaths=%s:/var/lib/%s\n' $H/$k $k > $C/$u.service.d/$DI; chmod 0644 $C/$u.service.d/$DI; done
  mkdir -p $C/pai-mind.service.d; printf '[Service]\nInaccessiblePaths=-/run/pai-setup-change -/var/lib/pai-peek\n' > $C/pai-mind.service.d/$DI; chmod 0644 $C/pai-mind.service.d/$DI
  systemctl daemon-reload; echo $RUN > /run/pai-hour/on; startall; sleep 8
  if sees hour; then echo "THE HOUR'S OWN MEMORY IS ON, after $(($(date +%s)-T)) s"; else echo "NOT GOOD, going back"; stopall; away; rm /run/pai-hour/on; startall; sleep 8; sees real && echo "the real memory is back"; exit 1; fi;;
check) sees hour && echo "all see the hour's folders, none holds a real file";;
off) [ "$(cat /run/pai-hour/on 2>/dev/null)" = $RUN ] || { echo "that one isn't on"; exit 2; }
  T=$(date +%s); stopall || exit 1; sums > $H/after; if cmp -s $H/before $H/after; then echo "NOT ONE BYTE OF THE REAL FOLDERS CHANGED ($(wc -l < $H/after) files)"; else echo "THE REAL FOLDERS CHANGED:"; diff $H/before $H/after | awk '{print $1,$3}' | head -20; fi
  away; rm /run/pai-hour/on; startall; sleep 8; sees real && echo "THE REAL MEMORY IS BACK, after $(($(date +%s)-T)) s";;
*) sed -n 2,3p "$0"; exit 2;;
esac
