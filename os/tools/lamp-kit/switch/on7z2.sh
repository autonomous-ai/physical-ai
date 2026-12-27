# on7x.sh NAME MMDDHHMM ON : from ON, a build put on by the new switch, straight to NAME, straight back, and to NAME again; never over A, so the old voice never starts. The body held off all the time. The build must lie on the lamp already (send-lean.sh NAME)
set -u; umask 077; N=$1; AT=${2:-12262200}; ON=$3; S=~/lamp-tools/dbda-ssh.sh; G=${KIT:-$HOME/lamp-kit}; D=/home/orangepi/barm-$N; O=~/lamp-sessions/on7-$N; mkdir -p $O ~/lamp-sessions/$N
$S "test -f $D/barm-steps.sh" || { echo "NOT ON THE LAMP: $D"; exit 7; }
while [ $(date +%m%d%H%M) -lt $AT ]; do sleep 3; done
for i in {1..360}; do ~/lamp-tools/lamp-turn who | grep -q '^free' && ~/lamp-tools/lamp-turn take pipeline 10 | grep -q '^yours' && { got=1; break; }; sleep 5; done; [[ -n ${got:-} ]] || { echo "never free, nothing done"; exit 9; }
fin(){ ~/lamp-tools/lamp-turn free pipeline; date +"free %T"; }; trap fin EXIT
echo "mine $(date +%T)"; $S "systemctl list-units 'pai-*' --no-legend --plain | awk '{print \$1,\$3}'" > $O/before.txt
$S "sudo -n nice -n 19 journalctl --since '-50min' --no-pager -o short-precise | gzip -1c" > $O/journal-before.txt.gz
# 0. my own recording of today's build ended and kept
pkill -f "zsh ${KIT:-$HOME/lamp-kit}/x/on7[nxyz]2?.sh $ON"
pkill -f "^zsh ${KIT:-$HOME/lamp-kit}/x/loop17.sh $ON"
$S "sudo -n pkill -INT -f '^/opt/pai-brain-trial/bin/pai-bus (record /dev/shm/loud-|tap )'; true"
for i in {1..100}; do pgrep -f 'x/rec-trial7.sh ' > /dev/null || break; sleep 2; done; ~/lamp-tools/lamp-turn take pipeline 10 | head -1
# 1. nothing may start the body between the two; the schedule, memory and people copied on the lamp itself, root's alone
$S "sudo -n sh -c 'umask 077; mkdir -p /run/systemd/system.control && ln -sfn /dev/null /run/systemd/system.control/pai-body.service && for u in lamp-update.service lamp-update-back.timer lamp-update-back.service; do ln -sfn /dev/null /run/systemd/system.control/\$u; done && systemctl daemon-reload; systemctl stop lamp-update-back.timer lamp-update lamp-update-back; systemctl show -p LoadState,ActiveState --value lamp-update lamp-update-back.timer; systemctl stop pai-body; systemctl is-enabled pai-body; systemctl is-active pai-body; k=/home/orangepi/kept-before-7; [ -e \$k ] || { mkdir \$k; for s in schedule memory people eyes learn seen; do [ -e /var/lib/pai-\$s ] && cp -a /var/lib/pai-\$s \$k/; done; }; ls \$k'" | tee $O/kept.txt
# the word of systemd itself, or nothing is switched
m=$($S "systemctl show -p LoadState --value pai-body; systemctl show -p ActiveState --value pai-body" | tr '\n' ' '); echo "body: $m"
[[ "$m" == "masked inactive " ]] || { echo "NOT MASKED ($m): nothing switched"; exit 6; }
# the watcher: every half second, on the lamp, for at most 45 minutes; a line for each time the body's program or unit is seen
$S "for i in \$(seq 5000); do [ -e /run/user/\$(id -u)/pipe-w-end ] && break; pgrep -x pai-body >/dev/null && date '+SEEN %T'; case \$(systemctl show -p ActiveState --value pai-body) in inactive) ;; *) date '+ACTIVE %T';; esac; sleep 0.5; done; echo \"looked \$i times\"" > $O/bodywatch.txt 2>&1 &
W=$!
OLD=/home/orangepi/barm-$ON
held(){ m=$($S "systemctl show -p LoadState --value pai-body; systemctl show -p ActiveState --value pai-body" | tr '\n' ' '); echo "body: $m"; [[ "$m" == "masked inactive " ]]; }
on(){ $S "sudo -n sh $1/barm-steps.sh on $1 2>&1" > $O/on-$2.txt; c=$?; echo "$2 on: code $c $(date +%T)"; grep -vE ': OK$' $O/on-$2.txt | tail -8 | cut -c1-240
  # the old build's back takes its bin/ away, and the new switch has none: the lists' and my own tools read the bus by that path
  $S "cmp -s $1/pai-bus /opt/pai-brain-trial/bin/pai-bus || { sudo -n install -d -m 0755 /opt/pai-brain-trial/bin && sudo -n install -m 0755 $1/pai-bus /opt/pai-brain-trial/bin/pai-bus; }"
  $S "sudo -n sh $1/barm-steps.sh check 2>&1" > $O/check-$2.txt; k=$?; echo "$2 check: code $k $(date +%T)"; tail -10 $O/check-$2.txt | cut -c1-240; held || k=99; [[ $c == 0 && $k == 0 ]]; }
good(){ sleep 40; NOBODY=1 zsh $G/x/senses.sh | tee $O/senses-$1.txt; grep -q 'SENSES GOOD' $O/senses-$1.txt; }
skills(){ $S "sudo -n sh /dev/shm/pipe-skills2.sh $1 $2" 2>&1 | tee $O/skills-$1-$2.txt; [[ $1 == neutral ]] && grep -q '^neutral' $O/skills-$1-$2.txt || grep -q '^SKILLS GOOD' $O/skills-$1-$2.txt; }
home(){ echo "GOING HOME to $ON"; on $OLD home; good home; skills lay ${ON#*-}; c=1; }
voice(){ $S "sudo -n journalctl -u pai-voice --since '$SINCE' --no-pager -o cat | grep -c 'Started\|Starting'"; }
SINCE=$($S 'date +"%F %T"')
# 3. the new build over the one that is on, the way back tried, on again
held || exit 6
[[ $($S 'cat /opt/pai-brain-trial/runs/current/dir') == $OLD ]] || { echo "ANOTHER BUILD IS ON: nothing switched"; exit 5; }
$S "test -d /run/pai-skills-all/skills-${N#*-} && test -d /run/pai-skills-all/skills-${ON#*-}" || { echo 'NO SKILLS FOLDER FOR BOTH: nothing switched'; exit 4; }
skills neutral quiet || { echo 'NOT NEUTRAL: nothing switched'; skills lay ${ON#*-}; exit 4; }
if on $D first && good first; then ~/lamp-tools/lamp-turn take pipeline 10 | head -1
  if on $OLD try && good try; then ~/lamp-tools/lamp-turn take pipeline 10 | head -1
    on $D second && good second && skills lay ${N#*-} && { c=0; k=0; } || home
  else echo "THE WAY BACK IS NOT GOOD"; c=1; fi
else home; fi
echo "the old voice started: $(voice) times"; $S "systemctl show -p MainPID --value pai-mind | xargs -I{} sudo -n sh -c 'tr \"\\0\" \" \" < /proc/{}/cmdline' | grep -oE -- '--judge [a-z]+'; cat /opt/pai-brain-trial/runs/current/dir"
$S "systemctl is-active pai-body; systemctl list-units 'pai-*' --state=failed --no-legend --plain; sudo -n find /var/lib/pai* -name '*.newer-*' -o -path '/var/lib/pai*' -name '*.unreadable-*'; ls /home/orangepi/kept-before-7 | wc -l; df -h / | tail -1"
$S 'touch /run/user/$(id -u)/pipe-w-end'; wait $W; $S 'rm /run/user/$(id -u)/pipe-w-end'; echo "body watch:"; tail -5 $O/bodywatch.txt; $S "systemctl show -p LoadState --value pai-body"
zsh $G/x/realline.sh | tee $O/real.txt; grep -q "REAL LINES GOOD" $O/real.txt || k=98
[[ $c == 0 && $k == 0 ]] && echo "ALL GOOD, build 7 is on" || { echo "NOT GOOD: read the lines above"; exit 1; }
( for i in {1..12}; do zsh $G/x/rec-trial7.sh $N 2700 > ~/lamp-sessions/$N/rec-pm$i.txt 2>&1; done ) > /dev/null 2>&1 & disown; date +"recording from %T"
