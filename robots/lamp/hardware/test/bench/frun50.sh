# usage: bash frun50.sh ID IP -- factory run for an accel-capped (50) lamp; drop-in written first (systemd reads it with the run's own first reload, once
# the lamp's body is held off: a reload here could start it, with hands in the arm). On the renamed lampOS (../tools/lamp-names.sh) the drop-in is pai-body's and
# the steps are the lamp's own build's (../tools/steps-for.sh), at 50.
LC=$(printf %s "${LAMP_COLOR:-charcoal}" | tr "[:upper:] " "[:lower:]-" | tr -cd "a-z0-9-"); LC=${LC:-charcoal}  # the lamp colour (the lead, each run)
D=$(cd "$(dirname "$0")" && pwd)  # this bench folder
bash "$D/../tools/kit-newest.sh"; case $? in 3) exec bash "$0" "$@" ;; 0) ;; *) echo "nothing started"; exit 1 ;; esac   # the newest kit on GitHub, always
ID=$1; T=$D/../tools; K=~/.factory-lamp/kit; S=$D
O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"; H=orangepi@$2
# the hostname first, before anything is written: a wrong IP must never reach another lamp
G='[ "$(hostname)" = lamp-'$ID' ] || { echo "this is $(hostname), not lamp-'$ID'"; exit 1; }'
# Prompts made by an older kit do not ask for the privacy slide, and the inputs fail when nobody moves it: the missing ones are made.
[ -f $K/prompts/factory_inputs_touch_all.wav ] && [ -f $K/prompts/factory_restart.wav ] || MISSING=yes bash $T/make-prompts.sh $K/prompts >/dev/null; [ -f $K/prompts/factory_inputs_touch_all.wav ] || { echo "the spoken prompts could not be made in $K/prompts (../tools/make-prompts.sh); nothing copied"; exit 1; }
KIT=$(bash $T/kit-id.sh); [ "$KIT" != unknown ] || { echo "this kit is a copy outside git: no reset would take a PASS of it, as nothing says which kit it is. Run it from the repository; nothing copied"; exit 1; }   # and the board (END0), as frun.sh sends them
e=$(cat $T/lamp-names.sh $D/remote/start.sh | sshpass -p orangepi ssh $O $H "bash -s -- $ID" 2>&1) || { echo "$e"; exit 1; }
read -r names build <<<"$(sed -n 's/^lampos //p' <<<"$e")"; PRE=lamp; S50=$S/steps-acc50.sh
if [ "$names" != old ]; then
  PRE=pai; own=$(bash $T/steps-for.sh "$build") && S50=$(mktemp -d)/steps-acc50.sh && trap 'rm -rf "${S50%/*}"' EXIT &&
    sed 's/--servo-acceleration 60/--servo-acceleration 50/' "$own" > "$S50" && [ "$(grep -c -e '--servo-acceleration 50' "$S50")" = 1 ] || { echo "lamp-$ID: no steps at acceleration 50 for its lampOS; nothing copied"; exit 1; }
fi
e=$(sed -n 's/^end0 \([0-9a-f:]\{17\}\)$/\1/p' <<<"$e"); [ -n "$e" ] || echo "WARN lamp-$ID at $2: its end0 address cannot be read, so nothing tells this board from another of its name"
[ "$e" = "${END0:-$e}" ] || { echo "the lamp-$ID at $2 is another board: its end0 is ${e:-not readable}, this run is for $END0; nothing copied"; exit 1; }
END0=$e; OTHERS=; [ -z "$END0" ] || OTHERS=$(python3 $T/results.py boards "$ID" "$END0")
[ -z "$OTHERS" ] || echo "WARN lamp-$ID is the name of another board too (end0 $OTHERS in this Mac's records); this one is $END0"
bash "$D/api-key.sh" $ID $2   # the lamp sends its result itself at the end of the run
sshpass -p orangepi scp -q $O $S50 $T/factory-run.sh $T/lamp-names.sh $T/lamp-updates.sh $T/lamp-guard.sh $T/factory-voice.py $T/head-nudge.py $T/input-check.py $T/ring-check.py $T/measure.py $T/servo-calibrate.py $T/servo-stress.py $T/device-tests.sh $H:/tmp/fkit/ && sshpass -p orangepi scp -q $O $K/prompts/*.wav $H:/tmp/fkit/prompts/ && sshpass -p orangepi scp -q -r $O $T/hatv2 $H:/tmp/fkit/ && \
sshpass -p orangepi ssh $O $H "$G"'; P(){ echo orangepi | sudo -S -p "" "$@"; }; hostname
B='$PRE'-body; ex=$(systemctl cat $B | grep "^ExecStart=/" | tail -1); new=${ex/--servo-acceleration 60/--servo-acceleration 50}
if [ "$new" != "$ex" ]; then printf "# lamp-'$ID' only: its servos cap acceleration at 50 (firmware), 5 Nov 2026\n[Service]\nExecStart=\n%s\n" "$new" > /tmp/zz-acc50.conf; P mkdir -p /etc/systemd/system/$B.service.d; P cp /tmp/zz-acc50.conf /etc/systemd/system/$B.service.d/zz-acceleration-50.conf; echo "drop-in written"; else echo "no 60 in ExecStart: drop-in not written"; fi
cd /tmp/fkit && cp steps-acc50.sh /home/orangepi/steps.sh && cp factory-run.sh lamp-names.sh lamp-updates.sh lamp-guard.sh factory-voice.py head-nudge.py input-check.py ring-check.py measure.py servo-calibrate.py servo-stress.py device-tests.sh /home/orangepi/ && P rm -rf /home/orangepi/hatv2 /home/orangepi/body-v2 && cp -r hatv2 /home/orangepi/ && chmod 0755 /home/orangepi/steps.sh /home/orangepi/factory-run.sh /home/orangepi/device-tests.sh && P mkdir -p /var/lib/lamp-test/prompts && P cp prompts/*.wav /var/lib/lamp-test/prompts/
P /home/orangepi/factory-run.sh note '$ID' "SERVO_ACCEL_CAP=50 servos cap acceleration at 50 (firmware); this lamp only runs at 50: steps.sh --servo-acceleration 50 + $B drop-in zz-acceleration-50.conf"
P rm -f /var/lib/lamp-test/factory-run.status || exit 1; P systemctl reset-failed factory-run 2>/dev/null; P systemd-run --unit=factory-run --collect --setenv=SET_UP_OK=yes --setenv=GAZE=755,555 --setenv=NUDGE_TARGET=2010 --setenv=SPEAKER_LEVEL='${SPEAKER_LEVEL:-100%}' --setenv=LAMP_VOLUME='${LAMP_VOLUME:-70}' --setenv=CALIBRATE='${CALIBRATE:-no}' --setenv=LAMP_COLOR='$LC' --setenv=V2_ANY_BUILD='${V2_ANY_BUILD:-no}' --setenv=KIT='$KIT' --setenv=END0='$END0' --setenv=END0_OTHERS='$OTHERS' /home/orangepi/factory-run.sh unset '$ID' || { echo "factory-run did not start"; exit 1; }; sleep 5; P cat /var/lib/lamp-test/factory-run.status' || {   # the connection can break right after the start: the lamp says whether its run is on
  on=; for i in $(seq 12); do on=$(bash $D/run-look.sh $ID $2); [ -z "$on" ] || break; sleep 5; done
  case $on in on\|*) echo "the connection broke, and lamp-$ID's run is on: ${on#on|}" ;; *) echo "STOPPED: the factory run did not start"; exit 1 ;; esac; }
bash $D/run-watch.sh $ID $2; gone=$?; s=$(bash $D/run-look.sh $ID $2); echo "RESULT: ${s#*|}"
sshpass -p orangepi ssh $O $H 'echo orangepi | sudo -S -p "" sh -c "grep -E \"^(CAMERA_4B|SPEAKER_LEVEL|INPUTS)=\" /var/lib/lamp-test/factory.env | cut -c1-70; grep \"stands at\" /var/lib/lamp-test/factory-run.log; grep -E \"^pad line [0-9]+: touch\" /var/lib/lamp-test/input-check.out; sleep 6; echo body \$(systemctl is-active '$PRE'-body) \$(tr \"\\0\" \" \" < /proc/\$(systemctl show '$PRE'-body -p MainPID --value)/cmdline 2>/dev/null | grep -o \"servo-acceleration [0-9]*\"); journalctl -u '$PRE'-body --since -20s --no-pager -o cat | grep -oE \"it may stand|read back as[^\\\"]*|will not stand\" | tail -1"'; rc=$?
bash "$D/save.sh" "$ID" "$2"
[ $gone = 0 ] || exit 1
exit $rc
