# realline.sh : after every switch, two real spoken questions and the mind's own word on them; the start's ask alone proves nothing (27 Dec, 03:37). Take the lamp's turn first.
S=~/lamp-tools/dbda-ssh.sh; O=~/lamp-sessions/night-20261226; t=$($S 'date +"%F %T"')
afplay $O/q0.aiff; sleep 16; afplay $O/q1.aiff; sleep 16
$S "sudo -n journalctl -u pai-mind --since '$t' --no-pager -o cat" | grep -E 'the model failed|: whole;' | cut -c1-200 > $O/real.txt; cat $O/real.txt
echo "answered whole $(grep -c ': whole;' $O/real.txt) of 2, a model failed $(grep -c 'the model failed' $O/real.txt) times (a refused line is never whole; the second model may answer)"
if [ $(grep -c ': whole;' $O/real.txt) -ge 2 ]; then echo "REAL LINES GOOD"; else echo "REAL LINES NOT GOOD"; fi
