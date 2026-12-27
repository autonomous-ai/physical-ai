# snd21.sh prep | short NAME | names NAME MACVOL "STORY" | vol PERCENT | alone NAME | back : the PM's 21:00 sound (8117077007 2, 8116751277 4). Mac 2 only; numbers alone on GitHub.
set -u; umask 077; X=${KIT:-$HOME/lamp-kit}/x; S=~/lamp-tools/dbda-ssh.sh; D=~/lamp-sessions/sound-1227-21; mkdir -p $D; BUS=/opt/pai-brain-trial/bin/pai-bus
DR=/run/systemd/system.control/pai-sound.service.d; CF=$DR/zz-z-pipe-raw.conf; T="mic1/audio mic2/audio mic2/over_voice speaker/play speaker/played hearing/line hearing/turn name/heard voice/state voice/saying voice/now call/verdict speaker/volume ears/level"
OFF="rm -f $CF; systemctl daemon-reload; systemctl restart pai-sound"
renew(){ ~/lamp-tools/lamp-turn take pipeline 10 | grep -q '^yours' || { echo "NOT MINE"; exit 9; }; }
mac(){ osascript -e "set volume output volume $1"; }
speak(){ say -v Samantha -o $D/say.aiff "$1"; date +"%s ask" >> $D/asks.txt; afplay $D/say.aiff; }
rec(){ $S "date +'%s.%N lamp'; stat -c '%s raw bytes' /dev/shm/pipe-raw2.raw; sudo -n timeout 390 $BUS record /dev/shm/pipe21-$1 $T --seconds 360 --max-mb 600; stat -c '%s raw bytes' /dev/shm/pipe-raw2.raw" > $D/log-$1.txt 2>&1 & R=$!; sleep 4
  rm -f $X/room21-$1*; python3 -I -B $X/camwatch3.py $X/room21-$1 $S "sudo -n pkill -INT -f '^$BUS record /dev/shm/pipe21-$1'" > $D/room-$1.txt 2>&1 & W=$!; ~/lamp-tools/lamp-senses hear 340 $D/mac-mic-$1.wav > $D/mac-mic-$1.txt 2>&1 & M=$!; date +"%s mac-mic $1" >> $D/asks.txt; }
endrec(){ $S "sudo -n pkill -INT -f '^$BUS record /dev/shm/pipe21-$1'"; wait $R; : > $X/room21-$1.done; wait $W; kill -INT $M 2>/dev/null; tail -1 $D/room-$1.txt; tail -2 $D/log-$1.txt; date +%T; }
level(){ $S "sudo -n timeout 2 $BUS tap speaker/played 2>/dev/null | grep -cE '\"level\":0\.[0-9]*[1-9]'"; }
silence(){ for i in {1..25}; do [ "$(level)" -lt 3 ] && { sleep 2; [ "$(level)" -lt 3 ] && return 0; }; sleep 1; done; echo "IT STILL SPEAKS"; return 1; }
volume(){ $S "sudo -n $BUS latest speaker/volume | tail -1" | grep -oE '"volume":[0-9]+' | cut -d: -f2; }
sounding(){ for i in {1..12}; do [ "$($S "sudo -n timeout 2 $BUS tap speaker/played 2>/dev/null | grep -cE '\"level\":0\.[0-9]*[1-9]'")" -gt 5 ] && return 0; sleep 1; done; echo "IT DOES NOT SPEAK"; return 1; }
hearoff(){ $S "sudo -n systemctl stop pai-hear; echo hear \$(systemctl is-active pai-hear)"; }
hearon(){ $S "sudo -n systemctl start pai-hear; sleep 6; echo hear \$(systemctl is-active pai-hear)"; }
case $1 in
prep) renew; osascript -e 'output volume of (get volume settings)' > $D/mac-before.txt; ls $D | grep -c .
  $S "sudo -n sh -c 'systemctl stop zz-pipe-raw.timer 2>/dev/null; systemd-run -q --unit=zz-pipe-raw --on-active=2400 sh -c \"$OFF; systemctl start pai-hear\"; mkdir -p $DR; cat > $CF; systemctl daemon-reload; systemctl restart pai-sound; sleep 4; systemctl is-active pai-sound; ls -l /dev/shm/pipe-raw2.raw; sleep 2; ls -l /dev/shm/pipe-raw2.raw'" <<'U'
[Service]
ExecStart=
ExecStart=/opt/pai/sound/current/pai-sound --bus-root /run/pai-bus --microphone "tee:'plug:device_micro2',/dev/shm/pipe-raw2.raw,raw"
U
  zsh $X/mic1.sh on 40;;
vol) renew; for n in 1 2 3; do silence; mac 70; speak "Hey Lamp, set your volume to $2 percent."; sleep 7; [ "$(volume)" = "$2" ] && { echo "volume $2"; break; }; echo "not yet: $(volume)"; done; silence; [ "$(volume)" = "$2" ];;
names) renew; silence; B=$2; [ -e $D/play-$B.csv ] && { echo "there already"; exit 2; }; rec $B; mac 70
  speak "Hey Lamp, tell me a very long story yourself, out loud, at least ten minutes long, about $4. Don't stop until it is over."; sleep 3
  sounding || { endrec $B; exit 3; }; hearoff; mac $3
  python3 -I -B $X/play2.py over $D/play-$B.csv > $D/play-$B.txt 2>&1; tail -1 $D/play-$B.txt; mac 55; endrec $B; hearon;;
alone) renew; silence; B=$2; rec $B; mac 70   # the hearing stays on: does it open a line, and begin a sentence again, by its own voice?
  speak "Hey Lamp, tell me a very long story yourself, out loud, at least ten minutes long, about $3. Don't stop until it is over."; sleep 3
  sounding || { endrec $B; exit 3; }; sleep 125; endrec $B;;
short) renew; B=$2; rec $B; mac 70; i=0
  while IFS= read -r q; do i=$((i+1)); [ $i = 5 ] && renew; speak "Hey Lamp, $q"; sleep 25; done <<'Q'
what's the capital of Peru?
how many legs does a spider have?
what colour is a ripe lemon?
which planet is the largest?
what's seven times eight?
who painted the Mona Lisa?
how many days are in a leap year?
what's the opposite of early?
which ocean is the deepest?
what do bees make?
Q
  endrec $B;;
back) $S "sudo -n sh -c 'cp /dev/shm/pipe-raw2.raw /dev/shm/pipe21-raw.raw; $OFF; systemctl stop zz-pipe-raw.timer; systemctl start pai-hear; sleep 4; for u in pai-sound pai-hear pai-act pai-mind pai-thought pai-speak; do echo \$u \$(systemctl is-active \$u); done; systemctl show -p ExecStart --value pai-sound | grep -c tee; $BUS latest speaker/volume | tail -1 | grep -oE \"muted.*\"'"; zsh $X/mic1.sh off
  mac $(cat $D/mac-before.txt); $S "cd /dev/shm; sudo -n tar -cf - pipe21-* | nice gzip -1" > $D/lamp.tgz; ls -l $D/lamp.tgz; gzip -t $D/lamp.tgz && echo whole; ~/lamp-tools/lamp-turn free pipeline;;
esac
