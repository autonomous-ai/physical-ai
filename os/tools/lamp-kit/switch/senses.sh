# senses.sh : after a switch, does the lamp see, hear, feel and stand? Read-only. Ages of the newest words, no content.
# exit 0 = all fresh and the arm stands; 1 = one is late or missing (said).
G=${KIT:-$HOME/lamp-kit}
~/lamp-tools/dbda-ssh.sh 'B=/opt/pai-brain-trial/bin/pai-bus
for t in gate/senses:2000 humans/faces/tracked:3000 ears/classes:5000 ears/level:5000 body/joint_states:1000 body/posture:3000 world/state:5000 consent/state:5000 speaker/volume:0; do
 n=${t%:*}; m=${t#*:}; l=$(sudo -n timeout 5 $B latest $n 2>/dev/null | head -1); a=$(printf "%s" "$l" | grep -oE "\"at_unix_ms\":[0-9]+" | cut -d: -f2); now=$(date +%s%3N)
 if [ -z "$a" ]; then echo "NONE $n"; elif [ $m -gt 0 ] && [ $((now-a)) -gt $m ]; then echo "LATE $n $((now-a)) ms"; else echo "ok $n $((now-a)) ms"; fi; done
printf "gate open: "; sudo -n timeout 5 $B latest gate/senses 2>/dev/null | grep -oE "\"open\":(true|false)"
for t in mic2/audio mic2/over_voice; do printf "%s: " $t; sudo -n timeout 9 $B hz $t --seconds 3 2>&1 | tail -1 | cut -c1-140; done
printf "sound lost by pai-name: "; sudo -n timeout 8 $B drops 2>/dev/null | grep "mic2/audio name" | grep -oE "dropped=[0-9]+" || echo unknown' > $G/x/senses.txt 2>&1
cat $G/x/senses.txt; zsh $G/x/stands.sh | tee $G/x/senses-stand.txt
bad=$(grep -cE "^(NONE|LATE)|open\":false" $G/x/senses.txt); up=$(awk '{print $1}' $G/x/senses-stand.txt | head -1)
[ "$bad" = 0 ] && [ "${up:-0}" -gt 0 ] && echo "SENSES GOOD" || { [ -n "${NOBODY:-}" ] && [ "$(grep -E "^(NONE|LATE)" $G/x/senses.txt | grep -vcE "body/(joint_states|posture)")" = 0 ] && ! grep -q 'open":false' $G/x/senses.txt && echo "SENSES GOOD, the body off as wanted"; } || { echo "NOT GOOD: late or missing $bad, steps standing ${up:-0}"; exit 1; }
