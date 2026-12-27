#!/bin/sh
# skills2.sh neutral | lay NAME : ON the lamp as root. lay: the skills of /run/pai-skills-all/skills-NAME before the lamp's programs, over the build that is on, with a state of its own for that build: all on but room-temperature and room-humidity.
# neutral: the six settings say nothing any more (before a switch). Deletes nothing; the real folder and state are never touched.
set -u; umask 022; A=/run/pai-skills-all; C=/run/systemd/system.control; DI=zz-zz-a-skills.conf
R="pai-skills pai-expression pai-tasks pai-control pai-speak pai-hermes-gateway"
real(){ find /var/lib/pai/skills /var/lib/pai-skills-state -type f -printf '%i %s %T@ %p\n' | sort | sha256sum; }
case ${1:-} in
neutral) for u in $R; do [ -d $C/$u.service.d ] && echo '[Service]' > $C/$u.service.d/$DI; done; systemctl daemon-reload
  [ "${2:-}" = quiet ] && { echo "neutral, nothing started again: the switch does that"; exit 0; } ;;
lay) S=$A/skills-$2; [ -d "$S" ] || { echo "no $S"; exit 2; }; ST=$A/state-$2; [ -d $ST ] || { mkdir $ST && printf 'room-temperature\nroom-humidity\n' > $ST/off && chown -R pai:pai $ST && chmod 700 $ST; } || exit 2
  for u in $R; do
    files=$(systemctl show $u -p FragmentPath -p DropInPaths --value | tr ' ' '\n' | grep '^/' | grep -v "/$DI$")
    mkdir -p $C/$u.service.d; { echo '[Service]'; echo 'BindPaths='
      cat $files | grep -E '^Bind(ReadOnly)?Paths=.' | tr ' ' '\n' | grep -v ':/var/lib/pai/skills$' | awk '/^Bind/{split($0,a,"=");k=a[1];print;next}{print k"="$0}' | awk '!s[$0]++'
      echo "BindPaths=$S:/var/lib/pai/skills"; [ $u = pai-skills ] && echo "BindPaths=$ST:/var/lib/pai-skills-state"; } > $C/$u.service.d/$DI
    grep -c '^BindReadOnlyPaths=/opt/pai-brain-trial/shown/opt:/opt/pai$' $C/$u.service.d/$DI | grep -qx 1 || { echo "$u: the build's own mount isn't in it; nothing is started again"; for v in $R; do [ -d $C/$v.service.d ] && echo '[Service]' > $C/$v.service.d/$DI; done; systemctl daemon-reload; exit 1; }
  done; systemctl daemon-reload ;;
*) exit 2 ;;
esac
systemctl stop pai-expression pai-speak pai-control pai-hermes-gateway pai-tasks pai-skills; b=$(real); bad=0
for u in pai-skills pai-tasks pai-hermes-gateway pai-control pai-speak pai-expression; do systemctl start $u || { echo "NOT STARTED $u"; bad=1; }; done; sleep 12
M=$(systemctl show pai-mind -p MainPID --value); D=$(cat /opt/pai-brain-trial/runs/current/dir)
for u in $R; do P=$(systemctl show $u -p MainPID --value); a=$(systemctl is-active $u); n=$(ls /proc/$P/root/var/lib/pai/skills | grep -vc '\.pub$'); o=$([ /proc/$P/root/opt/pai -ef /proc/$M/root/opt/pai ] && echo yes || echo NO)
  s=-; [ -f $D/$u ] && s=$([ "$(sha256sum < /proc/$P/exe)" = "$(sha256sum < $D/$u)" ] && echo same || echo OTHER); echo "$u $a sees $n skills; sees the build: $o; its program: $s"; [ "$a $o" = "active yes" ] && [ "$s" != OTHER ] || bad=1; done
P=$(systemctl show pai-skills -p MainPID --value); [ "$1" = lay ] && { [ /proc/$P/root/var/lib/pai-skills-state -ef $A/state-$2 ] && echo "a state of its own for this build" || { echo "THE STATE IS THE REAL ONE"; bad=1; }; }
[ "$b" = "$(real)" ] && echo "real folders unchanged" || { echo "THE REAL FOLDERS CHANGED"; bad=1; }
[ "$(systemctl show pai-body -p LoadState --value)" = masked ] && echo "body held" || { echo "BODY NOT HELD"; bad=1; }
journalctl -u pai-skills --since -40s --no-pager -o cat | grep -E 'loaded|turned off|refus|left out' | grep -v 'pai-bus' | cut -c1-1300; systemctl list-units 'pai-*' --state=failed,activating --no-legend --plain
[ $bad = 0 ] && echo "SKILLS GOOD" || { echo "SKILLS NOT GOOD"; exit 1; }
