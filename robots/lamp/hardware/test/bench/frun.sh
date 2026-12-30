# usage: bash frun.sh ID IP — the unset run on a lamp on the network; LAMP_COLOR=dune is the lamp's colour, as the lead says it (none given: ../tools/lamp-color.sh, no default).
# New lamps ship with lamp body v2 (the lead, 30 Dec), and nothing is to be said for it: the run knows the arm by its head servo's own limits, and tests a v1 arm on its own stands;
# the stress is 25 min (a v2 arm: 5 min cycling, then 20 min holding the lower stand); SERVO_STRESS_MIN sets another (under 25 the run ends PARTLY TESTED);
# a lamp whose board passed the full stress in the last 30 days does not do it again, a new card included: RETEST=yes after a new fan, heatsink, servo or arm;
# STEPS=/path/steps.sh takes another steps.sh (lampOS/deploy/factory/steps.sh of the lamp's build), the name kept. Without it a lamp with lampOS's old names gets
# the one in ~/.factory-lamp/kit, and one with the renamed lampOS (../tools/lamp-names.sh) the one of the build it has (../tools/steps-for.sh).
# A lamp with lampOS's old names is sent the kit's own body v2 too (../tools/body-v2, kept on this Mac): on 21233 a lamp with the v2 arm passes with it.
# LAMP_VOLUME (70) is the lamp volume, SPEAKER_LEVEL (100%) HAT v1's own speaker level, DAC_LEVEL a HAT v2's USB sound card's (none given: its make's own, ../tools/hatv2/dac.sh).
# A lamp on a card older than 21233 needs no new card (30 Dec): it is tested as it is, ends PARTLY TESTED, updates itself, and passes when this is run once more
# (../README.md, "An older card"). V2_ANY_BUILD=no refuses such a lamp at the start; V2_ANY_BUILD=yes also tests a v2 arm on 21233 without the kit's own body v2.
# The run is told which kit it is (KIT, ../tools/kit-id.sh) and which board it is for (END0, the lamp's end0 address, read first; END0=<address> given: only that
# board). A name repeats, so a board of the same name this Mac has records of is said and recorded, and only another board than the one started for stops the run.
D=$(cd "$(dirname "$0")" && pwd)  # this bench folder
[ -n "$FRUN_AFTER_REBOOT" ] || { bash "$D/../tools/kit-newest.sh"; case $? in 3) exec bash "$0" "$@" ;; 0) ;; *) echo "nothing started"; exit 1 ;; esac; }   # the newest kit on GitHub, always; not in the middle of a run
ID=$1; T=$D/../tools; K=~/.factory-lamp/kit; O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR"; H=orangepi@$2
# Prompts made by an older kit do not ask for the privacy slide, and the inputs fail when nobody moves it: the missing ones are made.
[ -f $K/prompts/factory_inputs_touch_all.wav ] && [ -f $K/prompts/factory_restart.wav ] || MISSING=yes bash $T/make-prompts.sh $K/prompts >/dev/null; [ -f $K/prompts/factory_inputs_touch_all.wav ] || { echo "the spoken prompts could not be made in $K/prompts (../tools/make-prompts.sh); nothing copied"; exit 1; }
# the hostname first, before anything is written: a wrong IP must never reach another lamp
G='[ "$(hostname)" = lamp-'$ID' ] || { echo "this is $(hostname), not lamp-'$ID'"; exit 1; }'
KIT=$(bash $T/kit-id.sh); [ "$KIT" != unknown ] || { echo "this kit is a copy outside git: no reset would take a PASS of it, as nothing says which kit it is. Run it from the repository; nothing copied"; exit 1; }
e=$(cat $T/lamp-names.sh $D/remote/start.sh | sshpass -p orangepi ssh $O $H "bash -s -- $ID" 2>&1) || { echo "$e"; exit 1; }
read -r names build <<<"$(sed -n 's/^lampos //p' <<<"$e")"
case ${STEPS:+given}$names in moved|born) STEPS=$(bash $T/steps-for.sh "$build") || { echo "lamp-$ID: nothing copied"; exit 1; } ;; esac
B=; if [ "$names" = old ]; then   # the run says which arm, HAT and build the lamp has, once its own updates are done, and whether it needs it
  B=$(bash $T/body-v2/put.sh file) || { echo "WARN lamp-$ID: with a v2 arm it will be refused, as the kit's own body v2 is not on this Mac: $B"; B=; }
fi
e=$(sed -n 's/^end0 \([0-9a-f:]\{17\}\)$/\1/p' <<<"$e"); [ -n "$e" ] || echo "WARN lamp-$ID at $2: its end0 address cannot be read, so nothing tells this board from another of its name"
[ "$e" = "${END0:-$e}" ] || { echo "the lamp-$ID at $2 is another board: its end0 is ${e:-not readable}, this run is for $END0; nothing copied"; exit 1; }
END0=$e; OTHERS=; [ -z "$END0" ] || OTHERS=$(python3 $T/results.py boards "$ID" "$END0")
[ -z "$OTHERS" ] || echo "WARN lamp-$ID is the name of another board too (end0 $OTHERS in this Mac's records); this one is $END0"
LC=$(bash $T/lamp-color.sh "$ID" "$END0") || exit 1   # never guessed: it says what to ask the lead
# A lamp pro has the UART connector: it is used through its cable beside the run, once the run is on for good (uart-test.sh; the lead, 28 Dec: "every run
# with lamp pro need add a step to test uart session"). Not before a restart for the fan: that goes on in a new frun.sh, which leaves this line behind.
case $LC in *pro*) trap 'rc=$?; [ $rc != 0 ] || { mkdir -p ~/.factory-lamp/runs; nohup bash "$D/uart-test.sh" $ID '"$2"' > ~/.factory-lamp/runs/uart-$ID.log 2>&1 < /dev/null & echo "lamp-$ID is a pro lamp: its UART is tested beside the run (tmux attach -t uart-lamp; ~/.factory-lamp/runs/uart-$ID.log)"; }; exit $rc' EXIT ;; esac
bash "$D/api-key.sh" $ID $2   # the lamp sends its result itself at the end of the run
# The full stress this board passed last goes with the kit, and the run keeps it when the servos and the arm are the same (factory-run.sh, kept_stress).
KEPT=no; S=~/.factory-lamp/runs/stress-$ID.env; mkdir -p ~/.factory-lamp/runs; rm -f "$S"
if [ "${RETEST:-no}" != yes ] && [ -z "${SERVO_STRESS_MIN:-}" ] && [ -n "$END0" ]; then
  if why=$(python3 $T/results.py stress "$ID" "$END0" 2>&1 >"$S"); then KEPT=yes
    echo "lamp-$ID passed the full stress on $(sed -n 's/^KEPT_AT=//p' "$S"): it is not done again when the servos and the arm are the same. After a new fan, heatsink, servo or arm: RETEST=yes"
  else echo "lamp-$ID does the full stress: ${why##*$'\n'}"; rm -f "$S"; fi
fi
sshpass -p orangepi scp -q $O ${STEPS:-$K/steps.sh} $T/factory-run.sh $T/lamp-names.sh $T/lamp-updates.sh $T/lamp-guard.sh $T/factory-voice.py $T/head-nudge.py $T/input-check.py $T/ring-check.py $T/measure.py $T/servo-calibrate.py $T/servo-stress.py $T/device-tests.sh $H:/tmp/fkit/ && sshpass -p orangepi scp -q $O $K/prompts/*.wav $H:/tmp/fkit/prompts/ && sshpass -p orangepi scp -q -r $O $T/hatv2 $H:/tmp/fkit/ && \
{ [ -z "$B" ] || sshpass -p orangepi scp -q $O "$B" $T/body-v2/install.sh $T/body-v2/lamp-body.commit $H:/tmp/fkit/body-v2/; } && \
{ [ $KEPT = no ] || sshpass -p orangepi scp -q $O "$S" $H:/tmp/fkit/stress-kept.env; } && \
sshpass -p orangepi ssh $O $H "$G"'; P(){ echo orangepi | sudo -S -p "" "$@"; }; cd /tmp/fkit && cp steps.sh factory-run.sh lamp-names.sh lamp-updates.sh lamp-guard.sh factory-voice.py head-nudge.py input-check.py ring-check.py measure.py servo-calibrate.py servo-stress.py device-tests.sh /home/orangepi/ && P rm -rf /home/orangepi/hatv2 /home/orangepi/body-v2 /home/orangepi/stress-kept.env && cp -r hatv2 body-v2 $(ls stress-kept.env 2>/dev/null) /home/orangepi/ && chmod 0755 /home/orangepi/steps.sh /home/orangepi/factory-run.sh /home/orangepi/device-tests.sh && P mkdir -p /var/lib/lamp-test/prompts && P cp prompts/*.wav /var/lib/lamp-test/prompts/; P rm -f /var/lib/lamp-test/factory-run.status || exit 1; P systemctl reset-failed factory-run 2>/dev/null; P systemd-run --unit=factory-run --collect --setenv=SET_UP_OK=yes --setenv=GAZE=755,555 --setenv=NUDGE_TARGET=2010 --setenv=CALIBRATE='${CALIBRATE:-no}' --setenv=SPEAKER_LEVEL='${SPEAKER_LEVEL:-100%}' --setenv=DAC_LEVEL='${DAC_LEVEL:-}' --setenv=LAMP_VOLUME='${LAMP_VOLUME:-70}' --setenv=LAMP_COLOR='$LC' --setenv=SERVO_STRESS_MIN='${SERVO_STRESS_MIN:-}' --setenv=SERVO_STRESS_CPU='${SERVO_STRESS_CPU:-1}' --setenv=STRESS_KEPT='$KEPT' --setenv=V2_ANY_BUILD='${V2_ANY_BUILD:-}' --setenv=KIT='$KIT' --setenv=END0='$END0' --setenv=END0_OTHERS='$OTHERS' /home/orangepi/factory-run.sh unset '$ID' || { echo "factory-run did not start"; exit 1; }; sleep 5; P cat /var/lib/lamp-test/factory-run.status || { P tail -n 2 /var/lib/lamp-test/factory-run.log; exit 1; }' || {
  # The connection can break right after the start, and the arm moves all the same: the lamp says whether its run is on.
  on=; for i in $(seq 12); do on=$(bash $D/run-look.sh $ID $2); [ -z "$on" ] || break; sleep 5; done
  case $on in on\|*) echo "the connection broke, and lamp-$ID's run is on: ${on#on|}" ;; *) exit 1 ;; esac; }
# HAT v2 with pwm5 not live: the run writes the fan's overlay and the lamp reboots (the lead, 23 Dec:
# "Reboot it, why ask me to do?"); follow the reboot and start the run again, once.
[ -n "$FRUN_AFTER_REBOOT" ] || [ "${SAVES:-}" = caller ] || { mkdir -p ~/.factory-lamp/runs; nohup bash "$D/run-save.sh" $ID $2 > ~/.factory-lamp/runs/save-$ID.log 2>&1 < /dev/null & }   # nobody may watch this run: its results are saved all the same
[ -n "$FRUN_AFTER_REBOOT" ] && exit 0
# The run's first step can wait up to 15 min for an update of the lamp's own: not counted in the 12 looks, but only while the
# run is there, and 17 min at most.
st=; n=0; off=0; warned=; end=$(( $(date +%s) + ${HOLD_WAIT_S:-1020} )); while [ $n -lt 12 ]; do
  st=$(bash $D/run-look.sh $ID $2)
  # what the run warns of in its checks is over before anyone watches (run-watch.sh starts after this)
  case $st in *"; WARN "*) [ -n "$warned" ] || echo "WARN lamp-$ID: ${st#*; WARN }"; warned=yes ;; esac
  case $st in
    *"REBOOTING for the fan"*) break;; *"speaker level"*|*"|PASS"*|*"|FAIL"*) exit 0;;
    off\|*) off=$((off+1)); [ $off -lt 3 ] || { echo "lamp-$ID's factory run is gone, its last word: ${st#off|} (the plug pulled, or a stop). Start it again"; bash $D/run-look.sh $ID $2 held; exit 1; };;
    *"hold lampOS"*) off=0; [ "$(date +%s)" -lt $end ] || { echo "lamp-$ID still waits for an update of its own after 17 min: look at it (systemctl status lamp-update), its run is on"; exit 1; };;
    on\|*) off=0; n=$((n+1));; *) n=$((n+1));;
  esac
  sleep 5
done
case $st in *"REBOOTING for the fan"*) ;; *) exit 0;; esac
echo "lamp-$ID reboots for the fan's pwm5 overlay; the run starts again after the boot"
sleep 30; u=; for i in $(seq 60); do
  u=$(sshpass -p orangepi ssh -n $O -o ConnectTimeout=5 $H "$G"'; cut -d. -f1 /proc/uptime' 2>/dev/null)
  [[ $u =~ ^[0-9]+$ ]] && [ "$u" -lt 600 ] && break; u=; sleep 5
done
[ -n "$u" ] || { echo "lamp-$ID did not come back within 5 min of its reboot"; exit 1; }
sleep 40   # lampOS up again
FRUN_AFTER_REBOOT=1 END0=$END0 exec bash "$0" "$@"
