# over23.sh PERCENT [CALLS] [SECONDS] : "Hey Lamp" over the lamp's voice at one volume, a new story whenever the voice stops. Messages only, no sound is kept, pai-sound isn't touched.
# PERCENT is the mixer's own level: `speaker/volume` is a share of the ceiling, and at night the ceiling is 35. Under a ceiling nothing is set by voice.
# over23.sh back : the volume as it was found, hearing on, turn freed
set -u; umask 077; S=~/lamp-tools/dbda-ssh.sh; D=~/lamp-sessions/over-1227-23; mkdir -p $D; BUS=/opt/pai-brain-trial/bin/pai-bus; C=~/lamp-tools/mics-1226/clips
T="speaker/played speaker/volume name/heard hearing/line hearing/turn voice/state voice/saying call/verdict"
L=~/lamp-tools/sound-tonight-1227/list.csv
renew(){ ~/lamp-tools/lamp-turn take pipeline 10 | grep -q '^yours' || { echo "NOT MINE"; exit 9; }; }
mac(){ osascript -e "set volume output volume $1"; }
speak(){ mac 70; say -v Samantha -o $D/say.aiff "$1"; afplay $D/say.aiff; }
volume(){ $S "sudo -n $BUS latest speaker/volume | tail -1" | grep -oE '"volume":[0-9]+' | cut -d: -f2; }
raw(){ $S "amixer -c 0 scontents" | grep -oE 'Playback [0-9]+ \[' | head -1 | tr -dc 0-9; }
ceiling(){ $S "sudo -n $BUS latest output/caps | tail -1" | grep -oE '"volume_raw_max":[0-9]+' | cut -d: -f2 | sort -n | head -1; }
level(){ $S "sudo -n timeout 1 $BUS tap speaker/played 2>/dev/null | grep -cE '\"level\":0\.[0-9]*[1-9]'"; }
hear(){ $S "sudo -n systemctl $1 pai-hear"; [ $1 = start ] && sleep 6; return 0; }
quiet(){ for i in {1..30}; do [ "$(level)" -lt 2 ] && return 0; sleep 1; done; echo "IT STILL SPEAKS"; return 1; }
setvol(){ for n in 1 2 3; do W="$(raw)"; [ "$W" = "$1" ] && { echo "the mixer stands at $1, speaker/volume says $(volume), ceiling $(ceiling)"; return 0; }
  [ -n "$(ceiling)" ] && { echo "a ceiling of $(ceiling) holds, the mixer is at $W"; return 1; }; quiet; speak "Hey Lamp, set your volume to $1 percent."; sleep 7; done; [ "$(raw)" = "$1" ]; }
STORY=("a lighthouse keeper and a whale" "a fox who learns to sail" "a clockmaker in the mountains" "a baker who finds a map" "two sisters and a balloon" "a gardener on a small island" "a pilot who collects clouds" "a shepherd and the moon")
[ -e $D/mac-before.txt ] || osascript -e 'output volume of (get volume settings)' > $D/mac-before.txt
[ -e $D/lamp-before.txt ] || raw > $D/lamp-before.txt
if [ $1 = back ]; then renew; hear start; setvol $(cat $D/lamp-before.txt) || echo "VOLUME IS NOT AS IT WAS: $(cat $D/lamp-before.txt)"; $S "for u in pai-hear pai-speak pai-sound pai-mind; do echo \$u \$(systemctl is-active \$u); done"; mac $(cat $D/mac-before.txt); ~/lamp-tools/lamp-turn free pipeline; exit; fi
V=$1; N=${2:-24}; END=$(( $(date +%s) + ${3:-480} )); [ -e $D/play-$V.csv ] && { echo "there already"; exit 2; }
renew; hear start; setvol $V || { echo "VOLUME IS NOT $V"; exit 3; }
$S "sudo -n timeout 700 $BUS record /dev/shm/over-$V $T --seconds 660 --max-mb 60" > $D/rec-$V.txt 2>&1 & R=$!; sleep 3
echo "nr,voice,from_ms,to_ms,story" > $D/play-$V.csv; n=0; st=0; on=0
grep ',over,name,' $L | cut -d, -f1,4,7 > $D/calls.txt; typeset -a K; K=(${(f)"$(cat $D/calls.txt)"})
while [ $n -lt $N ] && [ $(date +%s) -lt $END ]; do
  if [ "$(level)" -lt 2 ]; then   # the voice has stopped, or there was none yet
    [ $st -ge 8 ] && break; renew; [ $on = 1 ] && hear start; st=$((st+1)); on=1
    speak "Hey Lamp, tell me a very long story yourself, out loud, at least ten minutes long, about ${STORY[$st]}. Don't stop until it is over."
    for i in {1..12}; do [ "$(level)" -ge 2 ] && break; sleep 1; done; hear stop; mac 78; continue
  fi
  k=$K[$(( n % ${#K} + 1 ))]; a=$(perl -MTime::HiRes=time -e 'printf "%d",time*1000'); afplay "${k##*,}"; z=$(perl -MTime::HiRes=time -e 'printf "%d",time*1000')
  echo "$((n+1)),$(echo $k | cut -d, -f2),$a,$z,$st" >> $D/play-$V.csv; n=$((n+1)); sleep 3
done
hear start; echo "the mixer at the end: $(raw)"; $S "sudo -n pkill -INT -f '^$BUS record /dev/shm/over-$V'"; wait $R; $S "sudo -n tar -C /dev/shm -czf - over-$V" > $D/over-$V.tgz; gzip -t $D/over-$V.tgz && echo "volume $V: $n calls in $st stories, whole"; date +%T
