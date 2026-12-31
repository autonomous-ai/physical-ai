#!/usr/bin/env bash
# factory-run.sh — one lamp's whole factory run, on the lamp itself, with no
# one at a console: started by factory-lamp.sh (systemd-run), it says every
# step on the lamp's speaker and keeps its results on the lamp, so the Mac
# can leave for the next lamp at once.
#
#   factory-run.sh unset ID      a lamp set up from the app (from 18890 on its
#                                body starts on no other): checks (r2, 4b,
#                                4e–4g; 4i the card, judged at the end), the
#                                servos calibrated when any is new or
#                                replaced (servo-calibrate.py, spoken; the
#                                reset button ends it, every press recorded),
#                                head onto its stop (head-nudge.py), step 1
#                                (the arm stand), every input in one window
#                                (input-check.py: head pads, button, reset,
#                                privacy), step 3 (the key), 4d (--gaze),
#                                the fan, HAT v2 (hatv2/fan-check.py: 100/50/0 % on
#                                its tacho; pwm5 not live: overlays written, the lamp reboots),
#                                4h the arm stress test (servo-stress.py,
#                                SERVO_STRESS_MIN minutes, default 25;
#                                0 records it as not run, never a pass;
#                                one this lamp passed in the last 30 days
#                                is kept, kept_stress below;
#                                a v2 arm, what new lamps ship with: 5 min on
#                                its lower and high stands, then the lower one held)
#   factory-run.sh selftest ID   lamp set up from the app: step 4 (4c4), the
#                                ring judged within 4 s, not checked allowed
#                                only for touch_by_hand and storage (#3530);
#                                4i the card; with RESET=yes a
#                                passed lamp is reset for packing, after its
#                                record is written, as steps.sh resets it
#   factory-run.sh note ID K=V…  set keys in the record (used before a reset)
#
# On the lamp, in /var/lib/lamp-test (outside the reset's wipe list, so it
# survives the 5 s reset):
#   factory.env         the record: KEY=value, every result of every run
#   factory-run.log     everything the steps printed
#   history/            every run's own copy: its record, its part of the log and
#                       the files its steps wrote (the next run writes over those)
#   factory-run.status  RUNNING <step> | PASS <mode> | FAIL <mode>: <why>
#
# The ring: a colour drawn within 4 s passes (the hardware lead, 27 Oct);
# when lamp-selftest fails only the ring (it allows 1 s), ring-check.py
# decides it.
#
# The main board is HAT v1 or HAT v2, read at the start (input-check.py
# --detect, recorded as HAT=); on v2 the prompts play on its speaker (the
# ReSpeaker Lite, or the basic variant's USB DAC)
# for this run only, the inputs are v2's lines, and lampOS's Controls gets
# v2's wiring as soon as the board is read (hatv2/hatv2-controls.sh,
# PRIVACY_PINS), so that a run that stops half way leaves the lamp with its
# privacy slide the right way round, and marked for lampOS's updater as a
# HAT v2 lamp. A passed v2 unset run ends with hatv2/hatv2-setup.sh
# (HATV2_*): what else the lamp needs to run lampOS until lampOS has v2
# support (#9865).
#
# lampOS goes by the old names up to 21233 (lamp-*, /etc/lampOS) and by new
# ones from 23970 on (pai-*, /etc/pai): lamp-names.sh says which this lamp has,
# and every unit, file and program here is asked for by them. $PRE is each
# part's first word: $PRE-body is lamp-body or pai-body. $VOICE is who has the speaker,
# the voice's microphone and the ring: lamp-voice, pai-voice, or Brain V3's four.
#
# lampOS's own updates are held from the run's first step on, and stay held
# when it ends (lamp-updates.sh). The bench script that starts the run sends
# which kit it is (KIT=<commit>, recorded) and the end0 address of the board
# it is for (END0): on any other board the run stops with nothing written.
#
# Needs in /home/orangepi: steps.sh (of this lamp's lampOS, by its names),
# lamp-names.sh, factory-voice.py, head-nudge.py,
# input-check.py, ring-check.py, measure.py, servo-calibrate.py, servo-stress.py,
# device-tests.sh, lamp-updates.sh, lamp-guard.sh, hatv2/; body-v2/ (the
# kit's own lamp-body for a v2 arm, tools/body-v2) on a lamp on the build it
# is made for; the prompts in /var/lib/lamp-test/prompts.
# Each unset and selftest run, pass or fail, ends by sending the record to the
# Device Tests API (device-tests.sh; the key in /run/lamp-test, never kept).
# As root.
set -uo pipefail

MODE=${1:-}; ID=${2:-}
DIR=/var/lib/lamp-test; HOME_DIR=/home/orangepi
REC=$DIR/factory.env; LOG=$DIR/factory-run.log; STATUS=$DIR/factory-run.status
GAZE=${GAZE:-755,555}; NUDGE_TARGET=${NUDGE_TARGET:-2010}
# This lamp's names (PRE, ETC, PINS, ENV_FILE, SETUP_DONE, ...), and what hangs on them. Called again once the updates are
# held: a rename that was under way is let finish first.
names() {
  . "$HOME_DIR/lamp-names.sh" 2>/dev/null
  CTL_HOLD=/run/systemd/system/$PRE-controls.service.d/zz-factory-hat-v2.conf   # HAT v2: Controls held off for this run
  V2_MARK=${PINS%.json}.before-hatv2-dev.json                                   # lampOS's mark of a HAT v2 lamp (hatv2-controls.sh)
}
[[ -f $HOME_DIR/lamp-names.sh ]] && names
# The first lampOS build whose lamp-controls takes HAT v2's privacy section
# (PL9 HIGH muted): 19998 (#9964). Empty: the early way on every build.
V2_PRIVACY_FROM_BUILD=${V2_PRIVACY_FROM_BUILD-19998}
export V2_PRIVACY_FROM_BUILD   # hatv2-controls.sh's
V2_FROM_BUILD=21233            # the oldest build a HAT v2 lamp passes on
[[ $MODE == unset || $MODE == selftest || $MODE == note ]] && [[ $ID =~ ^[0-9a-f]{4}$ ]] || { sed -n '2,23p' "$0" | sed 's/^# \{0,1\}//'; exit 2; }
mkdir -p "$DIR"
exec >>"$LOG" 2>&1
cd "$HOME_DIR" || exit 2

say() { echo "[$(date '+%F %T')] factory-run: $*"; }
status() { echo "$*" > "$STATUS"; say "status: $*"; }
speak() { [[ -f $DIR/prompts/$1.wav ]] && aplay -q -D device_speaker "$DIR/prompts/$1.wav" 2>/dev/null; }
# A line the run says anyway, while both microphones listen (measure.py; review #12331, section 1; the hardware lead, 25 Dec): numbers
# in the record, and nobody fails by them. Said once, whatever becomes of measure.py: its player leaves the file "said", and where that
# is missing the line is said here. 25 s at most (a line of 5 s takes about 10); its whole process group is gone after it, so nothing of
# it holds a microphone. HAT v1's gain is put back here too, when measure.py was killed before it did that.
ROOM_CARD=""; VOICE_CARD=""                 # the two microphones' cards, known from the speaker step on
speak_measured() {   # PROMPT [_2]: a second time in a run, its keys end in _2
  local out="" pid rc k began=$SECONDS limit=25 why="no measure.py in this kit"; local -a m=()
  rm -f "$DIR/said"
  [[ -f $DIR/prompts/$1.wav ]] || why="no prompt $1.wav"
  if [[ -f $HOME_DIR/measure.py && -f $DIR/prompts/$1.wav && ! -e $DIR/said ]]; then
    timeout -k 5 $limit python3 "$HOME_DIR/measure.py" sound "$DIR/prompts/$1.wav" "$ROOM_CARD" "$VOICE_CARD" >"$DIR/measure.out" 2>&1 & pid=$!
    wait "$pid"; rc=$?; why="measure.py ended with $rc"
    if [[ $rc == 124 ]] || (( rc == 137 && SECONDS - began >= limit )); then why="measure.py was not done after $limit s"      # 137: deaf to the first signal
    elif [[ $rc == 137 ]]; then why="measure.py was killed"; fi
    for _ in $(seq 40); do pgrep -g "$pid" -f aplay >/dev/null || break; sleep 0.2; done    # it broke while the line was being said
    measure_over "$pid"
    out=$(cat "$DIR/measure.out"); echo "$out"
    mapfile -t m < <(sed -n "s/^RECORD \([A-Z_]*\)=/\1${2:-}=/p" <<<"$out")
    [[ $rc != 124 ]] || m=(${m[@]+"${m[@]/%: stopped/: $why}"})      # its own word for it, which reads as if a person had
  fi
  for k in SPEAKER_DB MIC_VOICE; do [[ $'\n'$out == *$'\n'"RECORD $k="* ]] || m+=("$k${2:-}=not checked: $why"); done
  rec "${m[@]}"
  [[ -e $DIR/said ]] || speak "$1"
}
measure_over() {   # [PID]: the process group of a measure.py that has just ended; none given: only the gain
  [[ -z ${1:-} ]] || kill -KILL -- "-$1" 2>/dev/null
  [[ ! -e $DIR/room-gain ]] || timeout -k 5 15 python3 "$HOME_DIR/measure.py" back
}
# The lamp says which one it is, "Lamp, 9, 5, 1, 3", before and after its calibration (kyle-aus 16 Dec: ten lamps on one
# bench). Joined here from one prompt a character, the silence round each cut short; a prompt missing: nothing is said.
speak_id() {
  python3 - "$DIR/prompts" "$ID" 2>/dev/null <<'PY' && speak lamp_id
import array, sys, wave
folder, lamp = sys.argv[1:]; out = array.array("h"); rate = 24000
for part in ["lamp", *lamp]:
    with wave.open(f"{folder}/factory_id_{part}.wav") as w:
        rate = w.getframerate(); pcm = array.array("h", w.readframes(w.getnframes()))
    loud = [i for i, v in enumerate(pcm) if abs(v) > 300] or [0]
    pad = rate // 50
    out += pcm[max(0, loud[0] - pad):loud[-1] + pad]; out.extend([0] * (rate // 8))
with wave.open(f"{folder}/lamp_id.wav", "wb") as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate); w.writeframes(out.tobytes())
PY
}
# Set KEY=value lines in the record, replacing a key already there.
rec() {
  local kv key
  touch "$REC"
  { flock -w 5 8 2>/dev/null || true          # one writer at a time: a note from the bench (bench/color.sh) while a run writes
    for kv in "$@"; do
      key=${kv%%=*}
      grep -v "^$key=" "$REC" > "$REC.new"; echo "$kv" >> "$REC.new"; mv "$REC.new" "$REC"
    done; } 8<"$DIR"
  chmod 0644 "$REC"
}
fail() { rec "RESULT_${MODE^^}=FAIL: $*" "RESULT_${MODE^^}_AT=$(date '+%F %T %z')"; status "FAIL $MODE: $*"; speak factory_failed; exit 1; }
# A stop that is no fault: the lamp restarts and bench/frun.sh starts the run again. The record and the API say partly tested, and the lamp says that
# it restarts, not that a step failed (the lead, 28 Dec, about "FAIL: REBOOTING for the fan's pwm5 overlay": "what is this?"). The status keeps its
# FAIL, so whoever follows the run stops on it; frun.sh knows the word REBOOTING.
again() { rec "RESULT_${MODE^^}=PARTLY TESTED: $*" "RESULT_${MODE^^}_AT=$(date '+%F %T %z')"; status "FAIL $MODE: $*"; speak factory_restart; exit 1; }
# steps.sh under factory-voice: spoken, and each question answered after "Starting in five seconds".
steps() { python3 "$HOME_DIR/factory-voice.py" --auto "$@" </dev/null; }
# 4i, the card (kyle-aus, 17 Dec): lamp-1dd6's card held the image with 97 files
# wrong (its eyes' and ears' models, lamp-phonon, two voice models, 92 system
# files) and passed this run, whose camera check (4b) does not start the eyes.
# card_start runs `dpkg --verify` in the background at idle priority (16 s on
# lamp-3595); card_check fails the run on a file Debian's packages own outside
# /etc that no longer matches its checksum (settings under /etc and the
# image's missing *.dpkg-dist files are the image's own, the same on every
# lamp), on a lampOS model that did not match its pinned SHA256 this boot, or
# on the eyes or the ears failed. A check that could not run fails too.
CARD_VERIFY=$DIR/card-verify.txt; CARD_PID=""
card_start() {
  ( ionice -c3 nice -n 19 dpkg --verify > "$CARD_VERIFY" 2>/dev/null; echo "rc=$?" >> "$CARD_VERIFY" ) &
  CARD_PID=$!
}
card_check() {
  local pin failed bad u
  status "RUNNING 4i the card"
  pin=$(journalctl -b --no-pager -o cat 2>/dev/null | grep -E "does not match the pinned SHA256|invalid_model" | sort -u | head -3)
  [[ -z $pin ]] || fail "the card (4i): a lampOS model does not match its pinned SHA256: ${pin//$'\n'/; }"
  # Failed because it was started too often in 10 min (its start limit) is not the card's doing, and a flash does not mend it.
  failed=""; for u in lamp-eyes lamp-ears pai-eyes pai-ears; do systemctl is-failed -q "$u" 2>/dev/null &&
    failed="$failed $u$([[ $(systemctl show -p Result --value "$u") == start-limit-hit ]] && echo " (started too often, not the card: switch the lamp off and on)")"; done
  [[ -z $failed ]] || fail "the card (4i):$failed failed (journalctl -u for why)"
  [[ -n $CARD_PID ]] && wait "$CARD_PID"
  [[ $(tail -1 "$CARD_VERIFY" 2>/dev/null) == rc=0 ]] || fail "the card (4i): dpkg --verify did not run ($(tail -1 "$CARD_VERIFY" 2>/dev/null))"
  bad=$(awk '$1 != "missing" && $NF ~ /^\/(usr|bin|sbin|lib)\// {print $NF}' "$CARD_VERIFY" | head -5)
  [[ -z $bad ]] || fail "the card (4i): system files do not match their packages: ${bad//$'\n'/ }"
  rec "CARD_4I=PASS models, eyes, ears and system files as installed"
}

# The lamp first, before anything is written (review #12331 B): a wrong ID or
# IP must not put a note, a FAIL or this run's keys into another lamp's record.
if [[ $(hostname) != "lamp-$ID" ]]; then
  say "this lamp is $(hostname), not lamp-$ID: nothing written"; exit 1
fi
# Names repeat (the last four digits of a board's serial: three names on seven boards so far), so the board too, by the
# address the run was started for (END0, bench/frun.sh): another lamp of the same name can have its IP after a reboot.
end0=$(cat /sys/class/net/end0/address 2>/dev/null)
if [[ -n ${END0:-} && $end0 != "$END0" ]]; then
  say "this run was started for the lamp-$ID whose end0 is $END0, and this one's is ${end0:-not readable}: nothing written"; exit 1
fi

if [[ $MODE == note ]]; then
  shift 2; rec "$@"
  for kv in "$@"; do [[ $kv != LAMP_COLOR=* ]] || rec "LAMP_COLOR_SAID=$(date '+%F %T %z')"; done
  say "noted: $*"; exit 0
fi

# Until this run ends, its result is "interrupted" (review #12331 A2): a rerun
# stopped part-way must not send, or leave, the last run's PASS. That result
# is kept beside it, for the record.
old=$(sed -n "s/^RESULT_${MODE^^}=//p" "$REC" 2>/dev/null)
# A run that was itself interrupted keeps the result before it.
[[ -n $old && $old != "FAIL: interrupted"* ]] && rec "RESULT_${MODE^^}_BEFORE=$old ($(sed -n "s/^RESULT_${MODE^^}_AT=//p" "$REC"))"
rec "RESULT_${MODE^^}=FAIL: interrupted (this run did not finish)" "RESULT_${MODE^^}_AT=$(date '+%F %T %z')"
# What the run before found is not this run's, which may stop before it looks: a fan that passed, then a new HAT and a run that
# stopped at the camera, read as a passed fan. Its own copy is in history/.
if [[ $MODE == unset ]]; then
  for k in CAMERA_4B USB_HAT UPDATE_CHANNEL_4F V1_UNITS_4G CARD_4I FAN_TEST FAN_RPM_100 FAN_RPM_50 FAN_RPM_0 FACTORY_FAN \
           INPUTS HEAD_PAD_LINES HEAD_PADS HEAD_PAD_DROPOUT BUTTON_PRIMARY RESET_BUTTON PRIVACY_SWITCH BUTTON_BT3 SLIDE_SWITCH PRIVACY_LEFT \
           SERVO_STRESS SERVO_STRESS_CPU_RESULT SERVO_RELEASED HATV2_SETUP FACTORY_4C1 FACTORY_4C2 FACTORY_4C3 FACTORY_4D FACTORY_4H \
           SPEAKER_LEVEL_WAS ROOM_MIC_GAIN SPEAKER_DB MIC_VOICE SOUND SPEAKER_DB_2 MIC_VOICE_2 SOUND_2 MIC_ROOM_DB UART_TEST; do
    grep -q "^$k=" "$REC" && rec "$k=not run in this run"
  done
  rm -f "$DIR/measure.jsonl"                  # measure.py adds to it; the run before has its own copy in history/
  # and what a run writes only when there is something to say
  sed -i -E '/^(SERVO_CAL_NEEDED|LOOK_AT|DAC_DROPPED|PWM5_REBOOT|BODY_V2_FROM|BODY_V2_STAND|LAMP_ENV_ASIDE|MAC_END0_OTHERS)=/d' "$REC"
fi
rec "LAMP_ID=$ID" "HOSTNAME=$(hostname)" \
    "BUILD=$(jq -r .installed.sequence /var/lib/lampos-update/state.json)" \
    "BUILD_COMMIT=$(jq -r .installed.commit /var/lib/lampos-update/state.json)" \
    "STEPS_SHA=$(sha256sum "$HOME_DIR/steps.sh" | cut -c1-64)"
# The lamp's colour, as the lead says it (kyle-aus, 23 Dec), in the record, so the Device Tests API has it with every run. No
# default since 28 Dec (lamp-color.sh): without one, or while the lead is being asked, what was said before stays.
LAMP_COLOR=$(printf %s "${LAMP_COLOR:-}" | tr '[:upper:] ' '[:lower:]-' | tr -cd 'a-z0-9-')
case $LAMP_COLOR in
  ""|ask) c=$(sed -n 's/^LAMP_COLOR=//p' "$REC")
    [[ -n $(sed -n 's/^LAMP_COLOR_SAID=//p' "$REC") || ( -n $c && $c != charcoal ) ]] || rec "LAMP_COLOR=not said yet" ;;
  *) rec "LAMP_COLOR=$LAMP_COLOR" "LAMP_COLOR_SAID=$(date '+%F %T %z')"
    [[ $MODE != unset || $LAMP_COLOR != *pro* ]] || rec "UART_TEST=not run in this run" ;;     # from the bench Mac, beside this run: bench/uart-test.sh
esac
# Which kit runs (24 Dec: an older copy still passed lamps, and nothing said so). The pass-mode reset asks for it, and for
# the PASS below to be this kit's. A self-test's is kept apart, as it gives no unset PASS.
KIT=$(printf %s "${KIT:-}" | tr -cd '0-9a-z+')
if [[ $MODE == unset ]]; then rec "KIT=${KIT:-not sent}"; else rec "KIT_${MODE^^}=${KIT:-not sent}"; fi
say "start $MODE on $(hostname), lamp $ID"
# The login on UART7, header pins 8 and 10, is the first thing of a run (the hardware lead, 28 Dec: "move the enable UART to first step"). The port comes
# with the HAT v2's overlay, which only a boot reads: a new lamp has it after the restart for its fan (below, which writes this login's files before it).
# The files are written without a daemon-reload, as that could start the lamp's own parts: a boot reads them. In this boot a unit of its own holds the
# login until hatv2-setup.sh, the last step, starts the lasting one.
uart_login() {
  { install -m 644 -D "$HOME_DIR/hatv2/serial-getty-uart7.conf" /etc/systemd/system/serial-getty@ttyS7.service.d/uart7-115200.conf &&
    systemctl enable -q --no-reload serial-getty@ttyS7.service; } >/dev/null 2>&1 || { say "WARN the login on UART7 could not be written"; return 0; }
  [[ -e /dev/ttyS7 ]] || return 0
  systemctl is-active -q serial-getty@ttyS7 && return 0
  systemctl is-active -q uart7-console && return 0
  /usr/bin/gpio mode 4 up >/dev/null 2>&1        # pin 10 rests high with nothing connected
  systemctl reset-failed uart7-console 2>/dev/null
  systemd-run --unit=uart7-console --collect -p Conflicts=serial-getty@ttyS7.service -p Restart=always -p RestartSec=1 \
    /sbin/agetty 115200 ttyS7 vt220 >/dev/null 2>&1 || { say "WARN no login on UART7 before the end of this run"; return 0; }
  say "UART7: a login on header pins 8 and 10, 115200"
}
[[ ! -e /dev/ttyS7 ]] || uart_login
# Each network interface's MAC address, kept with the record (kyle-aus 30 Nov:
# the team traces a lamp by its MAC as well as its name).
sed -i '/^MAC_/{/^MAC_END0_OTHERS=/!d;}' "$REC"   # an address that cannot be read now must not be the one of an earlier board
for n in wlan0 end0 eth0; do
  [[ -r /sys/class/net/$n/address ]] && rec "MAC_${n^^}=$(cat /sys/class/net/$n/address)"
done
# The bench Mac knows another board, or more, by this name (bench/frun.sh, results.py boards): kept with this one's, no stop.
if [[ -n ${END0_OTHERS:-} ]]; then
  rec "MAC_END0_OTHERS=$END0_OTHERS (other boards with this name in the bench's records)"
  say "WARN lamp-$ID is the name of another board too: end0 $END0_OTHERS; this one's is ${end0:-not readable}"
fi
# The record goes to the Device Tests API when the run ends, however it ends.
began_run=$(date +%s); reported=""; log_from=$(wc -l < "$LOG")
report() {
  [[ -n $reported ]] && return; reported=yes
  local overall=fail out
  case $(sed -n "s/^RESULT_${MODE^^}=//p" "$REC") in
    PASS) overall=pass ;;
    "PARTLY TESTED"*) overall=partial ;;
  esac
  # with the record itself: what is noted later is sent with the whole record once more, and those rows had no time (the lead, 28 Dec)
  rec "RESULT_${MODE^^}_STARTED=$(date -d "@$began_run" '+%F %T %z')" "RESULT_${MODE^^}_TOOK_S=$(( $(date +%s) - began_run ))"
  if [[ -f $HOME_DIR/device-tests.sh ]]; then
    out=$(bash "$HOME_DIR/device-tests.sh" "$MODE" "$overall" "$began_run" 2>&1)
    say "$out"; [[ $out == DEVICE_TESTS_SENT=* ]] && rec "$(tail -1 <<<"$out")"
  else
    rec "DEVICE_TESTS_SENT=no (no $HOME_DIR/device-tests.sh)"
  fi
  keep_run "$overall"
}
# This run's own copy on the lamp (kyle-aus, 10 Dec): the next run writes over
# the record. results.py brings it to the bench Mac.
keep_run() {
  local f to; to=$DIR/history/$(date -d "@$began_run" +%Y%m%d-%H%M%S)-$MODE-$1
  mkdir -p "$to" && cp -p "$REC" "$to/" && echo "$began_run" > "$to/began" || { say "WARN this run is not kept in $to"; return; }
  tail -n +"$((log_from + 1))" "$LOG" > "$to/factory-run.log"
  for f in input-check.out servo-stress.log cal-touch.json measure.jsonl; do
    [[ -f $DIR/$f ]] && (( $(stat -c %Y "$DIR/$f") >= began_run )) && cp -p "$DIR/$f" "$to/"
  done
  sync
}
trap report EXIT

# What measure.py found that needs no limit: a part that looks dead, not a weak one. Said beside the PASS, for a person to look at, and
# kept as LOOK_AT; it holds nothing up. A part that one of the two takes heard is not dead. The voice microphone is named for not
# hearing the lamp only where the room microphone heard it: else it may be the speaker.
look_at() {
  local i r v o="" room="" loud="" voice="" silent="" deaf="" none="" dead="not checked: dead: "
  val() { sed -n "s/^$1=//p" "$REC" | tail -1; }
  for i in "" _2; do
    r=$(val SPEAKER_DB$i); v=$(val MIC_VOICE$i)
    if [[ $r =~ ^-?[0-9] ]]; then room=$r; [[ $v != "not heard"* ]] || deaf=yes; fi
    [[ $r != "not checked: too loud"* ]] || loud=yes            # so it hears
    [[ $v != heard* ]] || voice=yes
    [[ $r != "not heard"* ]] || { silent=yes; [[ $v != "not heard"* ]] || none=yes; }
  done
  if [[ -z $room && -z $loud && -n $silent ]]; then
    if [[ -n $voice ]]; then o="the room microphone did not hear the lamp speak, the voice microphone did"
    elif [[ -n $none ]]; then o="neither microphone heard the lamp speak"
    else o="the room microphone did not hear the lamp speak"; fi
  fi
  [[ -n $voice || -z $deaf ]] || o="${o:+$o; }the voice microphone did not hear the lamp speak, the room microphone did (${room%% (*} dB)"
  for i in SPEAKER_DB SPEAKER_DB_2 MIC_ROOM_DB MIC_VOICE MIC_VOICE_2; do
    r=$(val $i)
    case $i in SPEAKER*) [[ -z $room ]] || continue ;; MIC_VOICE*) [[ -z $voice ]] || continue ;; esac
    [[ $r != "$dead"* || $o == *"${r#"$dead"}"* ]] || o="${o:+$o; }${r#"$dead"}"
  done
  r=$(val HATV2_DAC_LEVEL); [[ $r != NOT* ]] || o="${o:+$o; }the sound board's level is $r"
  echo "$o"
}

# --- what an unset run holds, and lets go when it ends (cleanup, armed before anything is held) ---
stage=waiting                               # run: the updates are held, and parts of the lamp may be stopped
voice_on=no; input_pid=""; wired=no         # wired: Controls' files are right for the board that is there
amp_pid=""                                  # HAT v2: the amp's holder
V2_OWN=(); v2_setup_done=no                 # HAT v2: the lamp's own holders of v2's lines
# The voice holds the C-Media speaker (device_speaker), so every prompt failed
# "Device or resource busy" while it ran (build 10824 runs it unset, lamp-9224
# 9 Nov): it is stopped for the run and started again at the end, pass or fail.
# Called again after the speaker step: restarting lamp-cmedia-speaker brings
# the voice back within seconds (lamp-9224, 9 Nov).
quiet_voice() { systemctl is-active -q $VOICE && { voice_on=yes; systemctl stop $VOICE; }; }
# The ring for the kit's own light. lampOS's waking face holds it from power-on until the voice asks for it, so for as long as this run keeps the voice
# off: the ring stayed dark in 6 of 8 stresses (lamp-4b27, 28 Dec). The next start of the voice brings it back.
free_ring() { quiet_voice; systemctl stop $PRE-waking 2>/dev/null; }
# The lamp's body may not start before the run says so: each daemon-reload can have lampos-setup-done.path start every
# stopped part of a set-up lamp again (lamp-fd08, 10 Dec), with hands in the arm. lamp-updates.sh puts the condition on it
# before the run's first reload ("hold body"); these two only move the file it looks at, /run's, gone at the next boot.
BODY_OFF=/run/lamp-test/factory-body-off
body_off() { mkdir -p "${BODY_OFF%/*}" && : >"$BODY_OFF"; }
body_may_start() { rm -f "$BODY_OFF"; }
# lamp-body leaves all five servos holding when it is stopped, by design: the
# person at the pads fought the motors (lamp-fd08, 10 Dec), and a base held
# after a failed run went from 38 to 53 C in 2 min (lamp-1dd6, 9 Dec).
# Not while another program still has the servo port: "systemctl stop factory-run" tells every program of the run to stop, this
# script too, and the stress and steps.sh's own lamp-body fold the arm before they end, up to 15 s. Torque taken off meanwhile
# dropped a standing arm half a second after the stop (a stand-in arm, 24 Dec). The unit is given 90 s to stop.
SERVO_PORT=${SERVO_PORT:-/dev/ttyACM0}
port_used() { [[ $(ls -l /proc/[0-9]*/fd 2>/dev/null) == *"-> $SERVO_PORT"* ]]; }
# Whether touches made in boot $1, on the board with the end0 address $2 and the servo adapter $3, are this board's (input-check.py,
# made_here). A HAT, or the card, is not changed without switching the lamp off. So a lamp that only rebooted since still has its own:
# systemd-logind says "rebooting" at the end of such a boot, and says something else, or nothing, at a power-off or a pulled plug. The
# servo adapter is a part of HAT v2: its serial number says, after a power-off too, that this is the HAT that was touched. On v1 it is not.
same_board() {
  local b up="" now; now=$(cat /proc/sys/kernel/random/boot_id)
  [[ -n $end0 && ${2:-} == "$end0" ]] || return 1
  [[ $HAT == v2 && $(cat "/sys/class/tty/${SERVO_PORT##*/}/device/../serial" 2>/dev/null) == "${3:--}" ]] && return 0
  [[ $1 == "$now" ]] && return 0
  while read -r _ b _; do
    [[ $b != "${1//-/}" ]] || up=1
    [[ -n $up && $b != "${now//-/}" ]] || continue
    [[ $(journalctl -b "$b" -t systemd-logind -o cat --no-pager 2>/dev/null) == *"System is rebooting."* ]] || return 1
  done < <(journalctl --list-boots --no-pager 2>/dev/null)
  [[ -n $up ]]
}
# Whether the full arm and CPU stress this lamp has passed before still counts (the hardware lead, 25 Dec: a lamp that ships does not go through a
# passed stress twice; a new card is no reason to). The bench Mac finds it on record and sends it (results.py stress, bench/frun.sh, STRESS_KEPT=yes):
# the last full one of this board, both parts passed, 30 days old at most, no fail since. Here it counts only for the servos, the calibration and
# the arm it was made with, and only when no stress on this card ended otherwise since. Else 1, and KEPT_WHY; what cannot be read is a no.
kval() { sed -n "s/^$1=//p" "$HOME_DIR/stress-kept.env" | tail -1; }
kept_stress() {
  local k a b d
  KEPT_WHY=""
  [[ ${STRESS_KEPT:-no} == yes && -s $HOME_DIR/stress-kept.env ]] || return 1
  [[ $calibrated == no ]] || { KEPT_WHY="the servos were calibrated in this run"; return 1; }
  [[ -n $end0 && $(kval KEPT_BOARD) == "$end0" ]] || { KEPT_WHY="it is of another board"; return 1; }
  [[ $(kval KEPT_HAT) == "$HAT" && $(kval KEPT_ARM) == "$ARM" ]] || { KEPT_WHY="it was made with HAT $(kval KEPT_HAT) and a $(kval KEPT_ARM) arm"; return 1; }
  [[ -n $servos_now && $(kval KEPT_SERVO_CAL) == "$servos_now" ]] || { KEPT_WHY="the servos do not hold the calibration it was made with"; return 1; }
  for k in SERVO_FIRMWARE SERVO_MAX_ACCEL; do
    a=$(kval KEPT_$k)
    [[ -n $a && $a != *"?"* && $a == "$(sed -n "s/^$k=//p" "$REC" | tail -1)" ]] || { KEPT_WHY="$k is not what it was"; return 1; }
  done
  # An arm that was opened since and put together a hole further has the same numbers in its servos (lamp-14d0). What rests on a stop, the head's
  # pitch, the shoulder and the elbow, has to rest where it did: within the 150 counts after which servo-calibrate.py asks for a calibration.
  a=$(kval KEPT_REST); a=(${a//,/ })
  b="$(grep '^BODY_POSES=' "$ENV_FILE" | grep -oE -- '--home [0-9]+' | cut -d' ' -f2) $(grep '^BODY_POSES=' "$ENV_FILE" | grep -oE -- '--folded-arm [0-9]+,[0-9]+' | cut -d' ' -f2)"; b=(${b//,/ })
  (( ${#a[@]} == 3 && ${#b[@]} == 3 )) || { KEPT_WHY="where the arm rests is not known"; return 1; }
  for k in 0 1 2; do
    d=$(( a[k] - b[k] )); (( d <= 150 && d >= -150 )) || { KEPT_WHY="the arm rests at ${b[*]} (head, shoulder, elbow), not at ${a[*]} as then"; return 1; }
  done
  # What this card knows and the Mac may not: one that was cut short is in the log only, and the last run here with a verdict has it in its own copy.
  if [[ -s $DIR/servo-stress.log ]]; then
    [[ $(grep -E '^[0-9:]+ (start|RESULT): ' "$DIR/servo-stress.log" | tail -1) == *" RESULT: PASS;"* ]] || { KEPT_WHY="the last stress in this card's log did not end in a PASS"; return 1; }
  fi
  while read -r d; do
    a=$(grep -E '^SERVO_STRESS(_CPU_RESULT)?=(PASS|FAIL)' "$d/factory.env" 2>/dev/null) || continue
    [[ $a != *=FAIL* ]] || { KEPT_WHY="the last stress on this card failed (${d##*/})"; return 1; }
    break
  done < <(ls -d "$DIR"/history/*-unset-* 2>/dev/null | sort -r)
  [[ $(kval SERVO_STRESS) == PASS* && $(kval SERVO_STRESS_CPU_RESULT) == PASS* ]] || { KEPT_WHY="it does not say PASS"; return 1; }
}
release_servos() {
  local out st n
  st=$(systemctl is-active $PRE-body)        # every caller has just stopped it
  [[ $st =~ ^(inactive|failed)$ ]] || { rec "SERVO_RELEASED=NO: $PRE-body still $st"; say "$PRE-body still $st: torque not turned off"; return 0; }
  for ((n = 0; n < 60; n++)); do             # 30 s
    port_used || break
    (( n )) || say "a program of this run still has the servos: waiting until it has folded the arm"
    sleep 0.5
  done
  (( n < 60 )) || say "WARN it still has them after 30 s: they are let go all the same"
  for n in 1 2; do                           # twice: a stop that comes right now ends the first one
    out=$(timeout 15 python3 "$HOME_DIR/servo-calibrate.py" release 2>&1) && break
  done && rec "SERVO_RELEASED=yes" || rec "SERVO_RELEASED=NO: $(tail -1 <<<"$out")"
  say "$out"
}
# HAT v2: a holder of v2's lines that the lamp has from an earlier run, held off for this one; it is stopped by the caller.
own_off() {
  local hold=/run/systemd/system/$1.service.d/zz-factory-hat-v2.conf
  mkdir -p "${hold%/*}"
  printf '%s\n' "# factory-run.sh (HAT v2): held off for the run" "[Unit]" "ConditionPathExists=/run/lamp-test/hat-v2-controls-never" >"$hold"
  V2_OWN+=("$1")
}
# HAT v2: lamp-controls held off, then v2's wiring put in its files (hatv2/hatv2-controls.sh), as soon as the board is read.
# A lamp set up from the app has v1's, which reads this board's privacy slide backwards; a run that stopped before its end
# left it so from the next power-on, and free to rename itself (24 Dec). Held off until the next boot, not only stopped:
# lamp-voice Wants it, and input-check.py and servo-calibrate.py start again what they stopped. A runtime drop-in whose
# condition never holds makes every start a no-op; /run is emptied at boot. Returns 1, with the reason in V2_WHY. The files are
# written whatever else goes wrong, a Controls that does not stop too: it is the next power-on that reads them.
v2_wiring() {
  local out rc vr
  V2_WHY=""
  mkdir -p "${CTL_HOLD%/*}"
  printf '%s\n' "# factory-run.sh (HAT v2): this run reads v2's lines and holds line 37 itself; held off until the next boot" \
    "[Unit]" "ConditionPathExists=/run/lamp-test/hat-v2-controls-never" >"$CTL_HOLD"
  systemctl daemon-reload
  # The voice first, which the reload may just be starting again: one that listens on without lamp-controls keeps its
  # microphones closed, also after a restart (#2818).
  quiet_voice; systemctl stop $VOICE
  if systemctl is-active -q $PRE-controls; then
    systemctl stop $PRE-controls || V2_WHY="$PRE-controls did not stop: it holds line 37 (the amp's mute)"
  fi
  if [[ -z $V2_WHY ]]; then
    systemctl start $PRE-controls 2>/dev/null
    systemctl is-active -q $PRE-controls && V2_WHY="$PRE-controls could not be held off ($CTL_HOLD)" ||
      rec "CONTROLS=held off until the next boot (HAT v2: this run reads the lines itself)"
  fi
  [[ -f $HOME_DIR/hatv2/hatv2-controls.sh ]] || { V2_WHY="no $HOME_DIR/hatv2/hatv2-controls.sh: copy the kit again"; return 1; }
  out=$(bash "$HOME_DIR/hatv2/hatv2-controls.sh" 2>&1); rc=$?; echo "$out"
  mapfile -t vr < <(sed -n 's/^RECORD //p' <<<"$out"); rec ${vr[@]+"${vr[@]}"}
  [[ $rc == 0 ]] || { V2_WHY=$(sed -n 's/^RECORD PRIVACY_PINS=FAIL: //p' <<<"$out"); V2_WHY=${V2_WHY:-$(tail -1 <<<"$out")}; return 1; }
  wired=yes
  # The early way's reader, new on this lamp, would take the slide's two lines, which this run reads itself.
  if systemctl cat lamp-dev-privacy.service >/dev/null 2>&1 && [[ " ${V2_OWN[*]-} " != *" lamp-dev-privacy "* ]]; then
    own_off lamp-dev-privacy; systemctl daemon-reload; systemctl stop lamp-dev-privacy
  fi
  [[ -z $V2_WHY ]]
}
# Which of the Orange Pi's sockets the HAT v2's USB cable is in. The HAT's hub (USB 2.0) brings the camera, the servo board and,
# without a ReSpeaker, the voice's microphone. The LATE one is the BLUE socket: USB 3.0 has its own lines there, and the USB 2.0
# lines go to the OTG controller (bus 5, or 6 at full speed; the board's manual v1.4, 5.3.1, and its schematic, sheet 21), which
# is no host until the image's own script makes it one, 10 to 12 s after the start. In the other three sockets the servo board is
# there after 3 to 6 s: the one right under the blue is bus 1, the two beside them are bus 3. lampOS's body looks for it at
# about 11 s and gives up after three starts, so in the blue one each power-on is a race: one lamp lost both of its two (25 Dec).
# 8 of the 37 HAT v2 lamps tested so far are in it. Said and recorded, and the run goes on: at once, for 10 s, as the bench looks
# every 4 and a look takes its time, and again with the PASS, before the lamp is reset and packed.
usb_late=""
hat_usb() {
  local d
  for d in /sys/bus/usb/devices/*; do
    [[ $(cat "$d/idVendor" 2>/dev/null):$(cat "$d/idProduct" 2>/dev/null) == 1a86:55d3 ]] || continue
    case $(readlink -f "$d") in
      */4101000.ehci0*|*/4101400.ohci0*)
        rec "USB_HAT=LATE ${d##*/} (the blue socket: what is on the HAT's hub, the servo board and the camera, comes up 10 s late at every power-on)"
        usb_late="; WARN the HAT's USB cable is in the BLUE socket (${d##*/}), which comes up late: move it to the socket right under it"
        status "RUNNING checks$usb_late"
        sleep 10 ;;
      *) rec "USB_HAT=ok ${d##*/}" ;;
    esac
    return 0
  done
  rec "USB_HAT=not read: no servo board 1a86:55d3 on USB"
}
# HAT v1 with HAT v2's wiring, or only lampOS's mark of such a lamp: a card that was in a HAT v2 lamp, or was made for one, or a
# HAT changed back. The slide reads backwards there too, neither its button nor its reset has a name, and the mark holds its
# rename for good. Its own files are put back (hatv2/hatv2-controls.sh stock). Returns 1, with the reason in V2_WHY.
v1_wiring() {
  local out rc vr
  V2_WHY=""
  if lamp_slide_v2 || [[ -e $V2_MARK ]]; then
    [[ -f $HOME_DIR/hatv2/hatv2-controls.sh ]] || { V2_WHY="no $HOME_DIR/hatv2/hatv2-controls.sh: copy the kit again"; return 1; }
    out=$(bash "$HOME_DIR/hatv2/hatv2-controls.sh" stock 2>&1); rc=$?; echo "$out"
    mapfile -t vr < <(sed -n 's/^RECORD //p' <<<"$out"); rec ${vr[@]+"${vr[@]}"}
    [[ $rc == 0 ]] || { V2_WHY=$(sed -n 's/^RECORD PRIVACY_PINS=FAIL: //p' <<<"$out"); V2_WHY=${V2_WHY:-$(tail -1 <<<"$out")}; return 1; }
  fi
  wired=yes
}
# The wiring of a lamp whose board this run has not read, or whose files it did not get to write: a run that failed in its first
# checks (no camera, the feed), was stopped while it wrote them, or never began because the lamp renamed itself meanwhile. The
# files are asked, not the mark beside them: a card can carry the mark with v1's wiring, and so does a lamp whose run was cut between
# the two.
wire_unread_board() {
  local out
  out=$(python3 "$HOME_DIR/input-check.py" --detect 2>&1); echo "$out"
  out=$(grep -m1 '^HAT=v[12] ' <<<"$out") && rec "$out"
  case $out in
    "HAT=v2 "*) lamp_slide_v2 || v2_wiring || say "WARN HAT v2: $V2_WHY" ;;
    "HAT=v1 "*) v1_wiring || say "WARN HAT v1: $V2_WHY" ;;
  esac
}
cleanup() {
  local u own=()
  trap : TERM                                # a "systemctl stop" from here on does not end this half way, the lamp's parts off and nothing sent
  # Stopped while it waited for an update of the lamp's own: that must not lose a part now (21233 refused for good, 24 Dec).
  [[ $stage == run ]] || { report; return; }
  body_off                                   # against the reloads below; stopped and let go at the end, as ever
  [[ -n $input_pid ]] && { kill -INT "$input_pid" 2>/dev/null; wait "$input_pid" 2>/dev/null; }
  # the holder sets line 37 high (amp muted) as it ends
  [[ -n $amp_pid ]] && { kill "$amp_pid" 2>/dev/null; wait "$amp_pid" 2>/dev/null; }
  [[ $wired == yes ]] || wire_unread_board
  # HAT v2, a run that ended before hatv2-setup.sh let them go: the lamp's own
  # holders of v2's lines back, the amp's after the run's holder let line 37 go.
  if [[ ${#V2_OWN[@]} -gt 0 && $v2_setup_done != yes ]]; then
    for u in "${V2_OWN[@]}"; do
      rm -f "/run/systemd/system/$u.service.d/zz-factory-hat-v2.conf"
      [[ -e /etc/systemd/system/$u.service ]] && own+=("$u")   # hatv2-controls.sh deletes the early way's reader
    done
    systemctl daemon-reload; (( ${#own[@]} )) && systemctl start "${own[@]}" 2>/dev/null
  fi
  # HAT v2: lamp-controls stays held off (CTL_HOLD) and is NOT started again: it comes back with a boot, on v2's lines,
  # or when a passed run ends with hatv2-setup.sh (below).
  [[ $voice_on == yes ]] && { systemctl reset-failed $VOICE 2>/dev/null; systemctl start $VOICE; }   # its start limit
  # Every unset run ends with torque off on all five, a passed one too (the
  # hardware lead, 23 Dec). Last, after the daemon-reloads.
  systemctl stop $PRE-body 2>/dev/null; systemctl reset-failed $PRE-body 2>/dev/null
  release_servos
  body_may_start                             # when the lamp is next set up, reset or switched on; nothing starts it now
  # The hold on lampOS's updates stays (lamp-updates.sh): a lamp that failed, or waits for its reset, must not rename itself.
  report                                     # this trap replaces report's own
}

# lampOS's own updates (24 Dec): from 25181 on stable, a lamp set up from the app renames itself to pai-* about 10 min
# after its set-up, in the middle of a run as well. tools/lamp-updates.sh lets what is under way finish, then holds
# lamp-update from here on, also after the run: until a factory reset, or lamp-updates.sh free. From then on the run goes by
# the names the lamp has now. One with both lampOS's targets (lamp-names.sh, mixed) is refused here, before anything on it is
# stopped or written.
for f in lamp-names.sh lamp-updates.sh lamp-guard.sh; do [[ -f $HOME_DIR/$f ]] || fail "no $HOME_DIR/$f: copy the kit again"; done
# SET_UP_OK=yes: a lamp set up from the app before its factory steps (lamp-ee17), as every one is since 24 Dec.
[[ $MODE == unset && -e $SETUP_DONE && ${SET_UP_OK:-} != yes ]] &&
  fail "already set up: the unset run is for a lamp before the app setup (SET_UP_OK=yes runs it anyway)"
# A servo benchmark, the wire test or a burn-in is on, or a benchmark has left the lamp's body off until the next boot, as hands
# may be on the arm; a hold put there by hand means the same. The run would only find out after the whole stress. Nothing is
# stopped or let go here: the arm may be up.
for u in servo-bench servo-bench-loop wire-test lamp-burn-in; do systemctl is-active -q $u && fail "$u is on: let it end first"; done
[[ ! -e /run/lamp-test/hold-body ]] || fail "the lamp's body is held off (/run/lamp-test/hold-body: a servo benchmark, the wire test, or hands on the arm): switch the lamp off and on first, nobody's hands in it"
if [[ $MODE == unset || ${RESET:-no} == yes ]]; then   # a self-test that ends in a reset must not meet an update either
  # The hold's reload would start a stopped lamp-body, the lamp left so by the unset run before: kept off here too, until the
  # self-test itself starts it, after it has said that the lamp will stand up.
  if [[ $MODE == unset ]]; then trap cleanup EXIT; else trap 'body_may_start; report' EXIT; fi
  status "RUNNING hold lampOS's updates (up to 15 min when one is under way); hands off the arm"
  out=$(bash "$HOME_DIR/lamp-updates.sh" hold body 2>&1); rc=$?; echo "$out"
  names                                      # a rename under way was let finish
  [[ $rc == 2 ]] && fail "$MIXED"
  [[ $rc == 0 ]] || fail "lampOS's updates could not be held for the run: $(tail -1 <<<"$out")"
  # an update that was let finish may have moved the build on
  rec "UPDATES=held, also after the run: until a factory reset or lamp-updates.sh free" \
      "BUILD=$(jq -r .installed.sequence /var/lib/lampos-update/state.json)" \
      "BUILD_COMMIT=$(jq -r .installed.commit /var/lib/lampos-update/state.json)"
elif [[ $(bash "$HOME_DIR/lamp-updates.sh" state) == mixed ]]; then fail "$MIXED"
fi
# steps.sh is lampOS's own and names its programs and files itself: the copy here has to be one for the names this lamp has. A
# lamp that renamed itself while the run waited has the wrong one, and the run is started again; the lamp's body is left alone.
# But a HAT v2 lamp comes out of its rename with v1's wiring, privacy ON read as open, and held as it is now it gets nothing of
# lampOS's to put that right: its wiring is written before the run ends, and only Controls, and for a moment the voice, stopped.
grep -q /opt/pai/ "$HOME_DIR/steps.sh" && steps_for=pai || steps_for=lamp
if [[ $steps_for != "$PRE" && $MODE == unset ]]; then
  wire_unread_board; [[ $voice_on == yes ]] && systemctl start $VOICE
fi
[[ $steps_for == "$PRE" ]] || { body_may_start; fail "steps.sh is for lampOS's $([[ $PRE == pai ]] && echo "old names, and this lamp has the renamed lampOS" || echo "new names, and this lamp has the old ones"): start the run again (bench/frun.sh takes the lamp's own; STEPS=<file> another)"; }
stage=run
# What a reset would refuse at the end, asked before a person calibrates and 25 min of stress: a build lampOS refused for good, a
# mark a rename left, a file at a moved old name (lamp-guard.sh). A lamp that renamed itself before its first calibration has not
# every old folder it needs, and is given it first.
if [[ $MODE == unset || ${RESET:-no} == yes ]]; then
  lamp_old_folders mend
  out=$(bash "$HOME_DIR/lamp-guard.sh" start 2>&1); why=$(tail -1 <<<"$out")
  if [[ $why != "GUARD|ok" ]]; then
    echo "$out"; [[ $MODE != unset ]] || { quiet_voice; speak factory_run_start; }   # "Hands off me": the clean-up folds the arm and lets it go
    fail "this lamp could not be reset after the run: ${why#GUARD|refused|}"
  fi
fi
# On the renamed lampOS the record says so, and whether the old names are still there as links. lamp-guard.sh asks for it: a
# PASS from before a lamp renamed itself is not one for the lamp it is now.
case $MODE$KIND in
  unsetmoved) rec "LAMPOS_NAMES=moved: the renamed lampOS (pai-*, /etc/pai), come to by an update; the old names are links there" ;;
  unsetborn) rec "LAMPOS_NAMES=born: the renamed lampOS (pai-*, /etc/pai), with no old names on it" ;;
esac

if [[ $MODE == selftest ]]; then
  status "RUNNING 4c4 self-test"
  [[ -e $SETUP_DONE ]] || fail "not set up from the app: step 4 runs on a set-up lamp"
  card_start
  began=$(date +%s)
  body_may_start                             # factory-voice.py says it first, then steps.sh starts the body
  # steps.sh's reset question is answered no: this decides the ring and
  # resets the lamp itself, the way steps.sh would.
  steps --decline-reset -- ./steps.sh --unit-id "$ID" --write --from 4; steps_rc=$?
  # steps.sh ends 0 (passed) or 1 (a part failed, judged below); anything else
  # (2 usage, 130 stopped) means step 4 did not finish (review #12331 A3).
  [[ $steps_rc == 0 || $steps_rc == 1 ]] || fail "step 4 did not finish (steps.sh exit $steps_rc, see the log)"
  latest=$(ls -t "$SELFTEST_DIR"/*.json 2>/dev/null | grep -v latest | head -1)
  [[ -n $latest && $(stat -c %Y "$latest") -ge $began ]] || fail "step 4 did not run the self-test (see the log)"
  # A record that cannot be read is a FAIL, never "no failed parts", and every
  # part must say pass, fail, not_checked or not_fitted (lampOS msgs::selftest::Verdict).
  jq -e 'type == "object"' "$latest" >/dev/null 2>&1 || fail "the self-test record $latest cannot be read"
  parts() { jq -er --arg v "$1" '[.. | objects | select(.verdict? == $v and (.part // "") != "" and .part != "selftest") | .part] | join(",")' "$latest" \
    || fail "the self-test record $latest cannot be read"; }
  odd=$(jq -er '[.. | objects | select(has("verdict") and (.part // "") != "" and .part != "selftest" and (.verdict | IN("pass", "fail", "not_checked", "not_fitted") | not)) | "\(.part)=\(.verdict)"] | join(",")' "$latest") \
    || fail "the self-test record $latest cannot be read"
  [[ -z $odd ]] || fail "the self-test gave parts a verdict it does not know: $odd"
  # parts() fails inside $( ): the record is written there, and this shell stops.
  passed=$(parts pass) || exit 1; [[ -n $passed ]] || fail "the self-test record $latest names no part that passed"
  failed=$(parts fail) || exit 1; unchecked=$(parts not_checked) || exit 1
  rec "SELFTEST_FAILED=${failed:-none}" "SELFTEST_NOT_CHECKED=${unchecked:-none}" "SELFTEST_RECORD=$latest"
  # The ring: the hardware lead accepts a colour drawn within 4 s (#3530,
  # 27 Oct); lamp-selftest allows 1 s. When it is the only failed part,
  # ring-check.py decides it.
  if [[ $failed == ring ]]; then
    status "RUNNING ring within 4 s"
    out=$(python3 "$HOME_DIR/ring-check.py" 2>&1); rc=$?; echo "$out"
    mapfile -t ring < <(sed -n 's/^RECORD //p' <<<"$out"); rec "${ring[@]}"
    [[ $rc == 0 ]] && failed="" || fail "ring: $(sed -n 's/^RECORD RING=//p' <<<"$out")"
  fi
  [[ -z $failed ]] || fail "self-test failed: $failed"
  # Not checked counts as a pass only for the parts #3530 allows (no person
  # touched in its own window: input-check.py recorded the inputs; the
  # kernel's log rotated). Any other part not checked (head_move while the
  # lamp listens or a joint is warm, the speaker, the camera) is run again,
  # never reset and packed (hw-agent2nd on gray, 27 Oct).
  allowed=",${ALLOWED_NOT_CHECKED:-touch_by_hand,storage},"
  other=""; IFS=, read -ra seen_parts <<<"$unchecked"
  for part in ${seen_parts[@]+"${seen_parts[@]}"}; do [[ $allowed == *",$part,"* ]] || other="${other:+$other,}$part"; done
  [[ -z $other ]] || fail "not checked: $other (only ${ALLOWED_NOT_CHECKED:-touch_by_hand,storage} may be): let the lamp rest and run step 4 again"
  card_check
  rec "FACTORY_4C4=PASS" "RESULT_SELFTEST=PASS" "RESULT_SELFTEST_AT=$(date '+%F %T %z')"
  if [[ ${RESET:-no} != yes ]]; then
    status "PASS selftest (not reset: RESET=yes resets it for packing)"; exit 0
  fi
  # As steps.sh resets after a passed step 4: the lamp stopped first and each
  # part waited on (a part writing as it stops wrote back into what the reset
  # had just emptied, lamp-29e7 on 26 Oct), the path unit first, then
  # lamp-setup's reset-now in a unit of its own, which reboots into setup.
  # It is a pass-mode reset: lamp-guard.sh says what stands in its way, as for every reset of the bench.
  status "RUNNING reset"
  out=$(LAMP_GUARD_OWN=factory-run bash "$HOME_DIR/lamp-guard.sh" pass 2>&1); echo "$out"; why=$(tail -1 <<<"$out")
  if [[ $why != "GUARD|ok" ]]; then
    why=${why#GUARD|refused|}
    rec "RESET=refused $(date '+%F %T %z'): $why"
    status "FAIL selftest: passed, but not reset: $why"; speak factory_failed; exit 1
  fi
  listed=$(systemctl show -p ConsistsOf --value $TARGET) || fail "the lamp's parts could not be read to stop them before the reset"
  read -ra lamp_parts <<<"$listed"
  systemctl stop $DONE_PATH && systemctl stop $TARGET ${lamp_parts[@]+"${lamp_parts[@]}"} \
    || fail "the lamp could not be stopped before the reset"
  release_servos                             # lamp-body leaves them holding, and after the reset nothing lets them go
  rec "RESET=started $(date '+%F %T %z')"
  report                                     # while the lamp is still online
  status "PASS selftest, resetting"
  speak factory_resetting
  systemd-run --no-block --collect --unit=$WIPE_UNIT --property=Type=oneshot \
    "$SETUP_BIN" reset-now --plan "$RESET_PLAN" --enable \
    || fail "could not start the reset: hold the button 5 s"
  # The hold on the updates ends with the reset, which empties the folder its file is in (never taken away beside it: a name
  # that goes while the reset empties its folder stops it half way). What no reset reaches goes here, as in bench/remote/reset.sh.
  # shellcheck disable=SC2046  # a space-separated list
  rm -f $(lamp_old_holds) /etc/systemd/system/lamp-update.service.d/zz-factory-hold.conf
  # Only a boot starts the path unit again (23 Dec): once the wipe is over, for a lamp set up again without being switched off.
  systemd-run --collect --on-active=180 --unit=factory-path-again /usr/bin/systemctl start $DONE_PATH
  exit 0
fi

# unset
# lampOS's body starts only on a lamp set up from the app (a condition of its unit, since 18890 at the latest), and this run ends
# by seeing it run on the new lamp.env: a lamp not set up failed there, after the whole stress (11 Dec).
if [[ ! -e $SETUP_DONE && $'\n'$(systemctl cat $PRE-body 2>/dev/null)$'\n' == *$'\n'"ConditionPathExists=$SETUP_DONE"$'\n'* ]]; then
  fail "not set up from the app: this lampOS's body starts only on a set-up lamp, and the run ends by seeing it run. Set the lamp up, then start again (bench/frun.sh)"
fi
status "RUNNING checks"
quiet_voice
# "Hands off me until I ask", before anything can move: lamp-body folds the arm as it stops, so it is stopped only once this
# was heard. A HAT v2 lamp whose sound is not set up yet has no speaker here (aplay fails): its arm is left alone until the
# speaker step has said it.
told=no; speak factory_run_start && told=yes
if [[ -e $SETUP_DONE ]]; then
  # steps.sh stops what holds the touch lines itself; lamp-body is stopped so the servo port is free.
  if [[ $told == yes ]]; then
    systemctl stop $PRE-body; systemctl reset-failed $PRE-body 2>/dev/null
    release_servos
  fi
  rec "SET_UP_BEFORE_STEPS=yes"
fi
grep -q ^country_code /etc/hostapd/hostapd.conf && fail "old image (country_code in hostapd.conf)"
# The camera by its ids on any USB port: the product's eyes take it so since
# #4074 (lamp-dbda, a63e and cb94 have it on 3-1.3.4, the rest on 3-1.1.4).
cam=""; for d in /sys/bus/usb/devices/*; do
  [[ $(cat "$d/idVendor" 2>/dev/null):$(cat "$d/idProduct" 2>/dev/null) == 01da:5875 ]] && { cam=${d##*/}; break; }
done
# /home/orangepi/NO_CAMERA_OK: test the rest of a lamp whose camera is out.
# A check left out is never a pass (the PM, 12 Dec: lamp-a180's run passed with
# no camera and counted for three days): the run ends PARTLY TESTED (below).
not_tested=()
if [[ -n $cam ]]; then rec "CAMERA_4B=PASS $cam 01da:5875"
elif [[ -e /home/orangepi/NO_CAMERA_OK ]]; then rec "CAMERA_4B=FAIL no camera, rest tested anyway"; say "WARN no camera (4b): testing the rest"
  not_tested+=("the camera (4b): none on USB, NO_CAMERA_OK")
else fail "no camera 01da:5875 on any USB port (4b)"; fi
# The stable feed: the command lamp-update really runs, and that it starts at a power-on (lamp-names.sh, lamp_feed).
feed=$(lamp_feed); [[ -z $feed ]] && rec "UPDATE_CHANNEL_4F=PASS the stable feed" || fail "$feed (4f)"
r=""; for u in bootstrap os-server hal; do systemctl is-active -q $u && r="$r $u"; done
[[ -z $r ]] && rec "V1_UNITS_4G=PASS none running" || fail "V1 units running:$r (4g)"
card_start

# The main board (kyle-aus 7 Dec): HAT v1, or HAT v2 (PCB_Lamp_Main_v2,
# robots/lamp/hardware/hat-v2), told by v2's slide switch end PL4
# (input-check.py --detect; HAT=v1|v2 sets it). input-check.py and
# servo-calibrate.py read the inputs on its lines. v2 has no C-Media speaker
# (a ReSpeaker Lite, or a USB DAC on the HAT) and lampOS has no v2 audio yet:
# the speaker step below plays this run's prompts on the ReSpeaker Lite or the
# basic variant's USB DAC (the one before it, factory_run_start, is silent on
# a v2 lamp whose sound is not set up yet, and is said again there).
# A lamp set up by hatv2-setup.sh before (a rerun): its own holders of v2's
# lines (37: lamp-amp-auto; PL9 and PL4: lamp-dev-privacy; PL5: lamp-hatv2-reset)
# are held off for the run, before the board is read (--detect reads PL4 and
# PL5), as lamp-controls is below; hatv2-setup.sh lets them go on a pass,
# cleanup on a fail. Only such a lamp has these units.
for u in lamp-amp-auto lamp-dev-privacy lamp-hatv2-reset; do
  systemctl cat "$u.service" >/dev/null 2>&1 && own_off "$u"
done
if (( ${#V2_OWN[@]} )); then
  systemctl daemon-reload
  systemctl stop "${V2_OWN[@]}" || fail "HAT v2: ${V2_OWN[*]} did not stop: they hold v2's lines"
  rec "V2_OWN_HELD=${V2_OWN[*]} (a lamp set up for v2 before: held off for the run)"
fi
out=$(python3 "$HOME_DIR/input-check.py" --detect 2>&1); rc=$?; echo "$out"
HAT=$(sed -n 's/^HAT=\(v[12]\) .*/\1/p' <<<"$out" | head -1)
[[ $rc == 0 && -n $HAT ]] || fail "the main board is neither v1 nor v2: $(tail -1 <<<"$out") (HAT=v1|v2 sets it)"
export HAT
rec "$(grep -m1 '^HAT=' <<<"$out")"
# HAT v2's wiring at once, before anything can fail or reboot the lamp: from here on its privacy slide is read the right way
# round at every power-on, and lampOS's updater knows it for a HAT v2 lamp.
if [[ $HAT == v2 ]]; then
  v2_wiring || fail "HAT v2: $V2_WHY"
  hat_usb
  # An older build is no reason for a new card: since 28786 (28 Dec) lampOS's updater takes a HAT v2 lamp that this run has set up to the
  # newest build by itself (lamp-4011, lamp-8f93 and lamp-b55c, 30 Dec). It is tested as it is, which never ends in a PASS, and passes on the
  # new build: updates freed, off and on, about 10 minutes, then factory env once more, which keeps the passed stress. V2_ANY_BUILD=no refuses it.
  build=$(jq -r .installed.sequence /var/lib/lampos-update/state.json)
  if [[ $PRE == lamp ]] && (( build < V2_FROM_BUILD )); then
    why="build $build is older than $V2_FROM_BUILD. It needs no new card: sudo bash $HOME_DIR/lamp-updates.sh free, then off and on, and it is on the newest build by itself in about 10 minutes. Then factory env once more, about 5 minutes"
    [[ ${V2_ANY_BUILD:-} != no ]] || fail "HAT v2: $why"
    not_tested+=("a build this lamp can be sold on: $why")
  fi
else
  v1_wiring || fail "HAT v1: $V2_WHY"
  # Its slide reads right again, but the amp's service takes a head pad's line and asound.conf names cards this board has not.
  (( ${#V2_OWN[@]} == 0 )) || fail "this board is a HAT v1, and its card is set up for a HAT v2 (${V2_OWN[*]}, its sound): flash the card again"
fi

# HAT v2: the fan test and the CPU stress (4h) need the fan, and the fan needs the pwm5 overlay,
# read only at boot (kyle-aus, 23 Dec: "need test fan, fan speed, cpu stress test, pass, before
# ship"; this round's lamps ran their stress with the fan off). A lamp without it live gets the
# overlays written now and the run stops here, before any input, and the lamp reboots to read them.
if [[ $HAT == v2 ]]; then
  # live = channel 5 takes enable=1: pwm0 itself is there without the overlay (lamp-d152, 23 Dec)
  [[ -f $HOME_DIR/hatv2/fan-check.py && -f $HOME_DIR/hatv2/overlays.sh ]] || fail "no $HOME_DIR/hatv2/fan-check.py or overlays.sh: copy the kit again"
  if ! python3 "$HOME_DIR/hatv2/fan-check.py" --live >/dev/null 2>&1; then
    # A lamp booted with pwm5 already in the file and still not live: a reboot will not change it.
    boot=$(( $(date +%s) - $(cut -d. -f1 /proc/uptime) ))
    if grep -qE '^overlays=(.* )?pwm5( |$)' /boot/orangepiEnv.txt && (( $(stat -c %Y /boot/orangepiEnv.txt) < boot )); then
      rec "FAN_TEST=FAIL: pwm5 is in the overlays read at this boot and channel 5 still refuses to turn on"
      fail "fan test: pwm5 is in the overlays this boot read, and channel 5 still refuses to turn on (the HAT or the image?)"
    fi
    ov=$(bash "$HOME_DIR/hatv2/overlays.sh"); rc=$?; echo "$ov"
    [[ $rc == 0 ]] || fail "HAT v2 overlays: ${ov#RECORD HATV2_SETUP=FAIL: }"
    # The lamp reboots itself to read it (kyle-aus, 23 Dec: "Reboot it, why ask me to do?"); bench/frun.sh
    # follows the reboot and starts the run again. 10 s: the cleanup below lets the servos and v2's lines go first.
    uart_login                                    # its port is there after this restart too
    rec "${ov#RECORD }" "FAN_TEST=NOT RUN: pwm5 written now, live after the reboot" "PWM5_REBOOT=$(date '+%F %T %z')"
    sync; systemd-run --on-active=10 --unit=factory-pwm5-reboot /bin/systemctl reboot >/dev/null 2>&1 \
      || fail "the fan's pwm5 overlay was written, but the reboot could not be started: reboot the lamp, then factory env again"
    again "REBOOTING for the fan: its setting was written just now and works after a restart. No fault, nothing was tested yet; the test starts again by itself"
  fi
fi

# The speaker's hardware level, kept across boots (100%, kyle-aus 23 Nov, for
# the new mass-production speaker, which is quieter than the old one: lamp-321f
# was right at 100% here plus lamp volume 100; it was 75% from 3 Nov), and
# set first, before the inputs (4 Nov), so a run that fails on an input still
# leaves the level set. lamp-cmedia-speaker pins the C-Media "Speaker" at step 9 at every boot, so
# alsactl store cannot hold a level. A drop-in replaces that pin with
# SPEAKER_LEVEL and keeps the unit's other ExecStart lines (the first PCM
# open that makes the softvol control). Delete the drop-in for the default.
status "RUNNING speaker level"
SPEAKER_LEVEL=${SPEAKER_LEVEL:-100%}
# HAT v2 basic (a USB DAC): the DAC's own level goes by its make (hatv2/dac.sh, level_of: the AB17X at step 111, 92 in alsamixer,
# the hardware lead, 30 Dec), or is DAC_LEVEL when that is given; hatv2-setup.sh sets it again and stores it.
# The lamp volume (the softvol over -30..0 dB, 0-100), kept by alsactl store
# and read back into the record: 70 on every lamp, in tests and as shipped
# (kyle-aus, 2 Dec; review #12331 found the default still at 100). The
# speaker's own level is SPEAKER_LEVEL above, set by its type.
LAMP_VOLUME=${LAMP_VOLUME:-70}
if [[ $HAT == v1 ]]; then
  lamp_speaker                               # SPK_UNIT, the unit that starts on this lamp, and SPK_DROPIN (lamp-names.sh)
  systemctl cat "$SPK_UNIT" >/dev/null 2>&1 || fail "no $SPK_UNIT: the speaker level cannot be kept"
  # lampOS has given the unit its new name since an earlier run: that run's file for the old one is no longer needed.
  [[ $SPK_UNIT == pai-* ]] && rm -f /etc/systemd/system/lamp-cmedia-speaker.service.d/zz-factory-speaker-level.conf
  mkdir -p "${SPK_DROPIN%/*}"
  # At boot the unit can run before udev names the card device_cmedia
  # ("Invalid card number", lamp-b626 3 Nov: the level stayed at the card's
  # power-on 46%), so it waits up to 15 s for the name first.
  { echo "# factory-run.sh: the speaker at $SPEAKER_LEVEL at every boot instead of the unit's pin"
    echo "[Service]"
    echo 'ExecStartPre=/bin/sh -c "for i in $(seq 30); do [ -e /proc/asound/device_cmedia ] && exit 0; sleep 0.5; done; exit 0"'
    echo "ExecStart="
    echo "ExecStart=/usr/bin/amixer -q -c device_cmedia sset Speaker $SPEAKER_LEVEL"
    systemctl cat "$SPK_UNIT" | grep '^ExecStart=' | grep -v -e amixer -e '^ExecStart=$'
  } >"$SPK_DROPIN"
  if [[ -n $SPK_LATER ]]; then
    mkdir -p "${SPK_LATER%/*}" && cp "$SPK_DROPIN" "$SPK_LATER" || fail "the speaker level could not be written in $SPK_LATER"
  fi
  # What the lamp itself played at until now: a lamp whose start does not set its level shows it here, at the first run after a power-on.
  spk=$(timeout -k 1 3 amixer -c device_cmedia sget Speaker 2>/dev/null | sed -n 's/.*\[\([0-9]*%\)\] \[\([-0-9.]*dB\)\].*/\1 \2/p' | head -1)
  rec "SPEAKER_LEVEL_WAS=${spk:-not checked: the level of the C-Media card cannot be read} (before this run set it)"
  systemctl daemon-reload
  if [[ $PRE == pai ]]; then
    [[ $(systemctl show -p DropInPaths --value "$SPK_UNIT") == *"$SPK_DROPIN"* ]] || fail "$SPK_UNIT does not read $SPK_DROPIN: the speaker level would be gone at the next power-on"
    if [[ -n $SPK_LATER ]]; then rec "SPEAKER_UNIT=$SPK_UNIT: what udev starts on this lamp, made from an older image; its level in ${SPK_DROPIN##*/}, and in ${SPK_LATER%/*} for when lampOS gives the unit its new name"
    else rec "SPEAKER_UNIT=$SPK_UNIT: what udev starts on this lamp; its level in ${SPK_DROPIN##*/}"; fi
  fi
  systemctl restart "$SPK_UNIT" || fail "$SPK_UNIT failed with the speaker at $SPEAKER_LEVEL"
  spk=$(amixer -c device_cmedia sget Speaker | grep -o '\[[0-9]*%\]' | head -1 | tr -d '[]')
  [[ -n $spk ]] || fail "the speaker level cannot be read after setting $SPEAKER_LEVEL"
  rec "SPEAKER_LEVEL=$spk (asked $SPEAKER_LEVEL, $SPK_DROPIN)"
  amixer -q -c allwinnerhdmi cset name="Speaker Playback Volume" "$LAMP_VOLUME,$LAMP_VOLUME" \
    || fail "the lamp volume cannot be set to $LAMP_VOLUME"
  alsactl store 2>/dev/null
  vol=$(amixer -c allwinnerhdmi cget name="Speaker Playback Volume" | sed -n 's/.*: values=\([0-9]*\).*/\1/p')
  rec "LAMP_VOLUME=$vol (asked $LAMP_VOLUME, alsactl store)"
else
  # HAT v2 plays its prompts the way hat-v2/docs/03 (3.2, 3.3) does: the
  # ReSpeaker Lite (card Lite, 16 kHz, no mixer of its own) through the
  # softvol "HAT Volume" at LAMP_VOLUME, and the TPA3138 amp unmuted while a
  # prompt plays (MUTE_AMP, gpiochip0 line 37, low; high again after 2 s of
  # quiet). Only this run's aplay sees it: an aplay first on PATH gives it a
  # HOME whose .asoundrc replaces device_speaker; lampOS's /etc/asound.conf is
  # not touched. lamp-controls is held off for the rest of this boot
  # (v2_wiring): before that it holds line 37 as a v1 pad.
  # The basic variant (the handoff's asound.conf.basic) has a USB DAC in the
  # ReSpeaker's place, driving the same amp. hatv2/dac.sh finds it on every run,
  # whatever its make (the one USB card that plays and is not the camera or the
  # voice mic; so far the AB17X, 001f:0b23), and names it lamp_dac. The prompts
  # play there, through a softvol on the HDMI card at LAMP_VOLUME as lampOS's
  # speaker will (asound-basic.conf), the DAC's own level (if it has one) as
  # it ships (DAC_LEVEL), and the amp unmuted while lamp_dac plays.
  V2_AUDIO=$DIR/hat-v2-audio
  mkdir -p "$V2_AUDIO/bin"
  if [[ -e /proc/asound/Lite ]]; then
    V2_VARIANT=respeaker; AMP_CARD=Lite
    cat >"$V2_AUDIO/.asoundrc" <<'EOF'
# factory-run.sh (HAT v2): device_speaker on the ReSpeaker Lite, as hat-v2/code/config/asound.conf.respeaker
pcm.!device_speaker { type plug slave.pcm "hat_softvol" }
pcm.hat_softvol {
    type softvol
    slave.pcm "hw:CARD=Lite,DEV=0"
    control { name "HAT Volume" card Lite }
    min_dB -45.0
    max_dB 0.0
    resolution 101
}
ctl.!device_speaker { type hw card Lite }
EOF
  else
    dac=$(bash "$HOME_DIR/hatv2/dac.sh" 2>"$V2_AUDIO/dac.err") \
      || fail "HAT v2: no ReSpeaker Lite (card Lite), and $(tail -1 "$V2_AUDIO/dac.err")"
    eval "$dac"
    V2_VARIANT=basic; AMP_CARD=lamp_dac
    cat >"$V2_AUDIO/.asoundrc" <<'EOF'
# factory-run.sh (HAT v2, basic): device_speaker on the USB DAC, as hatv2/asound-basic.conf
pcm.!device_speaker {
    type softvol
    slave.pcm { type plug slave.pcm "hw:CARD=lamp_dac,DEV=0" }
    control { name "Speaker Playback Volume" card allwinnerhdmi }
    min_dB -30.0
    max_dB 0.0
    resolution 101
}
ctl.!device_speaker { type hw card allwinnerhdmi }
EOF
  fi
  rec "HAT_V2_AUDIO=$V2_VARIANT (card $AMP_CARD$([[ $AMP_CARD == lamp_dac ]] && echo ", $DAC_NAME $DAC_USBID"))"
  printf '#!/bin/sh\nHOME=%s exec /usr/bin/aplay "$@"\n' "$V2_AUDIO" >"$V2_AUDIO/bin/aplay"
  chmod 0755 "$V2_AUDIO/bin/aplay"
  export PATH=$V2_AUDIO/bin:$PATH
  # The holder says READY once line 37 is its own (muted); its error, if any, goes to amp.err.
  rm -f "$V2_AUDIO/amp.ready" "$V2_AUDIO/amp.err"
  AMP_CARD=$AMP_CARD READY=$V2_AUDIO/amp.ready python3 - 2>"$V2_AUDIO/amp.err" <<'EOF' &
import fcntl, glob, os, signal, struct, sys, time
def iowr(nr, size): return (3 << 30) | (size << 16) | (0xB4 << 8) | nr
req = bytearray(592)                         # struct gpio_v2_line_request
struct.pack_into("<I", req, 0, 37)           # offsets[0]: MUTE_AMP (PB5)
req[256:271] = b"factory-run-amp"            # consumer
struct.pack_into("<Q", req, 288, 1 << 3)     # config.flags: OUTPUT
struct.pack_into("<I", req, 296, 1)          # config.num_attrs
struct.pack_into("<I", req, 320, 2)          # attrs[0]: OUTPUT_VALUES
struct.pack_into("<Q", req, 328, 1)          #   1: muted
struct.pack_into("<Q", req, 336, 1)          #   mask
struct.pack_into("<I", req, 560, 1)          # num_lines
for _ in range(50):
    try:
        chip = os.open("/dev/gpiochip0", os.O_RDWR)
        try:
            fcntl.ioctl(chip, iowr(0x07, 592), req)
        finally:
            os.close(chip)
        break
    except OSError:
        time.sleep(0.1)
else:
    sys.exit("factory-run: line 37 (MUTE_AMP) stays busy: the prompts stay muted")
fd = struct.unpack_from("<i", req, 588)[0]
def mute(m): fcntl.ioctl(fd, iowr(0x0F, 16), bytearray(struct.pack("<QQ", m, 1)))
open(os.environ["READY"], "w").close()       # line 37 held, muted: the prompts can play
def end(*_):
    mute(1)
    os._exit(0)
signal.signal(signal.SIGTERM, end)
signal.signal(signal.SIGINT, end)
muted, last = 1, 0.0
while True:
    playing = False
    for path in glob.glob("/proc/asound/%s/pcm*p/sub*/status" % os.environ["AMP_CARD"]):
        try:
            with open(path) as f:
                s = f.read()
        except OSError:
            continue
        playing = playing or any(w in s for w in ("RUNNING", "PREPARED", "DRAINING"))
    now = time.monotonic()
    if playing:
        last = now
        if muted:
            mute(0)
            muted = 0
    elif not muted and now - last > 2.0:
        mute(1)
        muted = 1
    time.sleep(0.02)
EOF
  amp_pid=$!
  for _ in $(seq 80); do                     # the holder tries for 5 s
    [[ -e $V2_AUDIO/amp.ready ]] && break
    kill -0 "$amp_pid" 2>/dev/null || break
    sleep 0.1
  done
  if [[ ! -e $V2_AUDIO/amp.ready ]]; then
    kill "$amp_pid" 2>/dev/null; wait "$amp_pid" 2>/dev/null; amp_pid=""
    why=$(tail -1 "$V2_AUDIO/amp.err" 2>/dev/null)
    fail "HAT v2: the amp's mute (line 37) could not be held, the prompts would be silent: ${why:-the holder was not ready in 8 s}"
  fi
  quiet_voice                                # a reload above may have brought it back, and on a rerun it plays on this card
  # The softvol control comes with the first open: a second of silence, then the level.
  # A card just renamed by udev (basic: lamp_dac) can refuse its first open
  # for a moment (lamp-1baa, 10 Dec; the same open worked by hand after): 5 tries.
  opened=no
  for _ in 1 2 3 4 5; do
    aplay -q -D device_speaker -t raw -f S16_LE -r 16000 -c 2 -d 1 /dev/zero 2>"$V2_AUDIO/open.err" && { opened=yes; break; }
    sleep 1
  done
  [[ $opened == yes ]] || fail "the HAT v2 speaker ($V2_VARIANT, card $AMP_CARD) cannot be opened: $(tail -1 "$V2_AUDIO/open.err")"
  if [[ $V2_VARIANT == respeaker ]]; then
    amixer -q -c Lite sset HAT "$LAMP_VOLUME%" || fail "the HAT v2 speaker cannot be set to $LAMP_VOLUME%"
    spk=$(amixer -c Lite sget HAT | grep -o '\[[0-9]*%\]' | head -1 | tr -d '[]')
    rec "SPEAKER_LEVEL=$spk (HAT v2: ReSpeaker Lite, softvol HAT Volume, this run only)" "LAMP_VOLUME=not set (HAT v2: lampOS has no v2 audio)"
  else
    # dac.sh waited for the renamed card to answer (lamp-879b, 10 Dec: no
    # control found 1 s after the rename) and picked its playback level, if any.
    if [[ -n $DAC_CTL ]]; then
      # The AB17X can drop off USB for a second as the amp is first unmuted
      # (lamp-17f0, 10 Dec): up to 10 s for it to come back, and the drop recorded.
      tries=0
      until amixer -q -c lamp_dac sset "$DAC_CTL" "$DAC_LEVEL"; do
        (( ++tries < 20 )) || fail "HAT v2: the DAC's $DAC_CTL cannot be set to $DAC_LEVEL"
        sleep 0.5
      done
      (( tries == 0 )) || rec "DAC_DROPPED=yes: card lamp_dac gone as its level was set, back after $tries tries (0.5 s apart)"
      lvl="$(amixer -c lamp_dac sget "$DAC_CTL" | grep Playback | grep -oE '\[[0-9]+%\]( \[[-0-9.]+dB\])?' | head -1 | tr -d '[]') (asked $DAC_LEVEL; HAT v2 basic: the DAC's $DAC_CTL)"
    else
      lvl="none (HAT v2 basic: the DAC has no level of its own)"
    fi
    amixer -q -c allwinnerhdmi cset name="Speaker Playback Volume" "$LAMP_VOLUME,$LAMP_VOLUME" \
      || fail "the lamp volume cannot be set to $LAMP_VOLUME"
    vol=$(amixer -c allwinnerhdmi cget name="Speaker Playback Volume" | sed -n 's/.*: values=\([0-9]*\).*/\1/p')
    rec "SPEAKER_LEVEL=$lvl" "LAMP_VOLUME=$vol (asked $LAMP_VOLUME, softvol on the HDMI card)"
  fi
fi
sleep 5; quiet_voice
[[ $told == yes ]] || { speak factory_run_start && told=yes; }   # "Hands off", unheard at the start (HAT v2, its sound new)
# HAT v2: which card each mic is, and that both hear, before anything moves
# (hatv2/mics.py); hatv2-setup.sh writes the mapping at the end of a passed run.
if [[ $HAT == v2 ]]; then
  status "RUNNING mics"
  # The room microphone is the main board's own codec, and the Orange Pi's start script sets its gain on sound card number 1. When the
  # camera's sound part comes up first, as in the socket the HAT's cable belongs in, the codec is card 2 and stays at 0, 30 dB too low
  # (4a07 and 9a27 read; 13 more by their levels). So by its name; hatv2-setup.sh does it again and stores it. It fails nobody,
  # and a mixer that hangs holds nobody up.
  codec_gain() { timeout -k 1 3 amixer -c sndi2s4 cget name="ADC$1 PGA Volume" 2>/dev/null | sed -n 's/.*: values=//p'; }
  gain_was="$(codec_gain L)/$(codec_gain R)"
  for c in L R; do timeout -k 1 3 amixer -q -c sndi2s4 cset name="ADC$c PGA Volume" 10 >/dev/null 2>&1; done
  gain="$(codec_gain L)/$(codec_gain R)"
  if [[ $gain == 10/10 ]]; then rec "ROOM_MIC_GAIN=10/10 (was $gain_was; 10 is 30 dB)"
  else rec "ROOM_MIC_GAIN=not set: card sndi2s4, ADCL and ADCR PGA Volume read $gain after 10 was asked (was $gain_was)"; fi
  mics=$(python3 "$HOME_DIR/hatv2/mics.py" 2>"$V2_AUDIO/mics.err") || fail "HAT v2: $(tail -1 "$V2_AUDIO/mics.err")"
  eval "$mics"
  rec "MIC_1=$MIC1" "MIC_2=$MIC2"
  ROOM_CARD=$MIC1_CARD; VOICE_CARD=$MIC2_CARD
else ROOM_CARD=device_cmedia; VOICE_CARD=device_micro2
fi

# Servo calibration, spoken (kyle-aus 6 Nov, a replaced servo on lamp-a0ae):
# a servo still at the factory limits 0-4095 (new or replaced) is calibrated
# here, before the inputs are read, so moving the joints by hand cannot open
# the touch window. So is a lamp whose folded arm does not rest where its
# lamp.env says (an arm that was opened or changed, 24 Dec), and one whose
# last calibration was begun and not finished. CALIBRATE=yes calibrates a
# calibrated lamp again. A new calibration sets lamp.env aside before it
# writes to a servo, so the stand is measured afresh.
status "RUNNING servo check"
systemctl stop $PRE-body 2>/dev/null; systemctl reset-failed $PRE-body 2>/dev/null
release_servos
quiet_voice; speak_measured factory_checks_done   # said now that every lamp lies folded and still
out=$(python3 "$HOME_DIR/servo-calibrate.py" check 2>&1); rc=$?; echo "$out"
mapfile -t sv < <(sed -n 's/^RECORD //p' <<<"$out"); rec "${sv[@]}"
[[ $rc == 0 || $rc == 3 ]] || fail "servo check: $(tail -1 <<<"$out")"
servos_now=$(sed -n 's/^servo-calibrate: stored //p' <<<"$out" | tail -1); calibrated=no   # for kept_stress
touch_args=()
if [[ $rc == 3 || ${CALIBRATE:-no} == yes ]]; then
  calibrated=yes; rm -f "$DIR/cal-touch.json"
  end_press="the reset button"; [[ $HAT == v2 ]] && end_press="BT_3"
  status "RUNNING servo calibration (press $end_press when done, ${CAL_SECONDS:-300} s at most)"
  speak_id
  rec "SERVO_CAL=FAIL: begun, not finished"   # the numbers of the one before no longer hold, however this one ends
  out=$(python3 "$HOME_DIR/servo-calibrate.py" run "${CAL_SECONDS:-300}" 2>&1); rc=$?; echo "$out"
  speak_id
  mapfile -t cal < <(sed -n 's/^RECORD //p' <<<"$out"); rec "${cal[@]}"
  [[ $rc == 0 ]] || fail "servo calibration: $(sed -n 's/^RECORD SERVO_CAL=FAIL //p' <<<"$out")"
  # The pads and buttons pressed while calibrating are the input test's
  # touches (kyle-aus 10 Nov): input-check.py then reads only its quiet window.
  [[ -s $DIR/cal-touch.json ]] && touch_args=(--touch-from "$DIR/cal-touch.json")
  sleep 10                                   # the arm folded down, as asked
else
  # A card flashed again has no record of the calibration the servos still have. A later lampOS asks it for the head's limits before it
  # repairs a v2 arm's stand (migration/host/body_v2.rs, pitch_limits).
  grep -q '^SERVO_CAL=[1-5]:' "$REC" || { r=$(sed -n 's/^servo-calibrate: stored //p' <<<"$out" | tail -1); [[ -z $r ]] || rec "SERVO_CAL=$r (read from the servos: calibrated before this record)"; }
  speak_id
  speak factory_cal_ok
  # A rerun soon after a calibration (a stand that stopped, the accel-50
  # rerun, a reboot) keeps the touches made while calibrating: nothing pressed
  # twice. Not with another HAT, or with the card in another lamp: nobody has
  # touched the pads and the slide of that one.
  read -r t_boot t_end0 t_adapter < <(jq -r '.made | "\(.boot_id) \(.end0) \(.adapter)"' "$DIR/cal-touch.json" 2>/dev/null)
  [[ -n $(find "$DIR/cal-touch.json" -mmin -120 -size +0 2>/dev/null) ]] && same_board "${t_boot:-}" "${t_end0:-}" "${t_adapter:-}" &&
    touch_args=(--touch-from "$DIR/cal-touch.json")
fi

# Which arm the lamp has (24 Dec). Lamp body v2 is another arm, not only another pose: the kit calibrates every rest pose
# to the same counts, so on a v2 arm the v1 stand (head pitch 1772) looks at the table, and a v1 arm cannot reach the
# lower stand. The head pitch servo's own limits tell them apart (lamp-names.sh, lamp_arm). New lamps ship with body v2 (the
# hardware lead, 30 Dec: "from now on hw team ship body v2 by default"), and nothing is to be said at the start for either: the
# arm decides which stands are stressed, written and shipped, whatever the start said.
lim=$(sed -n 's/^RECORD SERVO_CAL=.* 5:-\{0,1\}[0-9]*\/\([0-9]*-[0-9]*\).*/\1/p; s/^servo-calibrate: limits .*head pitch \([0-9]*-[0-9]*\).*/\1/p' <<<"$out" | tail -1)
ARM=$(lamp_arm "$lim"); lo=${lim%-*} hi=${lim#*-}
rec "ARM=$ARM (head pitch servo ${lim:-not read})"
[[ $ARM != unknown ]] || fail "the arm is neither v1 nor v2: the head pitch servo goes ${lim:-?} (v2: 738-892 to 2099-2475, v1: 1172-1441 to 2861-3090). Calibrate again (CALIBRATE=yes)"
BODY_V2=no; v1_arm=""
if [[ $ARM == v2 ]]; then BODY_V2=yes; say "a v2 arm: tested on its own stands"
else
  # It goes on as ever, on the v1 stands: every v2 one is out of its reach, and its head servo would press against its end there.
  v1_arm="; WARN a v1 arm, and new lamps ship with body v2: ask the lead before it is packed"
  say "a v1 arm: tested on its own stands"
fi
# lamp.env can hold another arm's stand: an arm that was changed comes calibrated to the same rest, so nothing before this says so. A v1 arm never gets
# to a v2 stand, and would press against its end for the whole stress ("ensure it wont harm any issue to servo of body v1", the lead, 30 Dec). Such a
# lamp.env is set aside with lampOS's note of a stand it has just lowered, before anything moves, and step 1 measures this arm's own.
if [[ $(lamp_stand_is "$lim") == too-far ]]; then
  aside=$(date +%Y%m%d%H%M%S)
  for f in "$ENV_FILE.v2-stand-pending" "$ENV_FILE"; do
    [[ ! -e $f && ! -L $f ]] || mv "$f" "$f.before-arm-$aside" || fail "$f has another arm's stand and could not be set aside: nothing may drive this arm there"
  done
  say "lamp.env has a stand that this $ARM arm cannot reach: set aside (lamp.env.before-arm-$aside), and measured again"
  rec "LAMP_ENV_ASIDE=$(date '+%F %T %z'): its stand was out of this $ARM arm's reach (head pitch servo $lim), so another arm's"
fi
# Whether this lampOS's body can hold a v2 arm's lower stand (its help is read whole, then looked through: a grep that stops early ends the writer).
body_takes_v2() {
  local bin
  bin=$(systemctl show -p ExecStart --value $PRE-body | grep -o 'path=[^ ;]*' | head -1 | cut -d= -f2)
  [[ -x $bin && $("$bin" --help 2>&1) == *'--body v2'* ]]
}
# 18890, 20540 and 21233 cannot: a v2 arm looks at the table there. The kit's own body v2 (tools/body-v2) holds the stand on 21233, and lampOS's
# rename knows it and carries its stand over (migration/host/body_v2.rs). Every lamp with a v2 arm gets it from this run, put on where the run starts
# the lamp's body, further on: with either HAT, since body v2 is what ships (30 Dec; lamp-9adf, a HAT v1, has stood on it since 16 Dec). On an older
# build nothing holds it: such a lamp is tested on the kit's own stands and ends PARTLY TESTED (V2_ANY_BUILD=no refuses it now). It comes out of its
# next updates on the v1 stand (lamp-0a1f, 30 Dec): factory env once more after them, or bench/stand.sh, gives it its own.
OWN_BODY_V2=/etc/systemd/system/lamp-body.service.d/zz-hw-body-v2.conf
own_fits() {   # it came with the kit (bench/frun.sh), and is made for the lampOS this lamp runs: its install.sh asks the same
  local for_build; for_build=$(cat "$HOME_DIR/body-v2/lamp-body.commit" 2>/dev/null)
  [[ -n $for_build && -f $HOME_DIR/body-v2/lamp-body && -f $HOME_DIR/body-v2/install.sh ]] &&
    [[ $for_build == "$(jq -r .installed.commit /var/lib/lampos-update/state.json)" ]]
}
# Its poses, in a file of their own, as its install.sh writes them from lamp.env. A calibration sets that file aside, and a lamp that has this
# body does not start it without: written as soon as the new stand is known, since a stress that fails never reaches the end of the run.
OWN_POSES=/opt/hw-first/body-v2/stand.env
own_poses() {   # STAND: 0 it had them, 1 written now, 2 not written
  local poses; poses=$(grep '^BODY_POSES=' "$ENV_FILE" | sed -E "s/--stand [0-9,]+/--stand $1/")
  [[ $(cat "$OWN_POSES" 2>/dev/null) == "$poses" ]] && return 0
  echo "$poses" >"$OWN_POSES.new" && chmod 644 "$OWN_POSES.new" && mv "$OWN_POSES.new" "$OWN_POSES" && return 1
  return 2
}
own_body=no                                  # yes: this run puts it on
if [[ $ARM == v1 && $PRE == lamp && -f $OWN_BODY_V2 ]]; then
  # A v1 arm in a lamp that had a v2 one: this body's stand is out of its reach, and the run would only find out after the stress. The reload
  # does not start the lamp's body, which is held off still, but the voice.
  rm -f "$OWN_BODY_V2"; systemctl daemon-reload; quiet_voice; systemctl stop $VOICE
  say "a v1 arm: the kit's own body v2, on this lamp from before, is taken off"; rec "BODY_V2_STAND=none: a v1 arm now, and the kit's own body v2 was taken off"
elif [[ $ARM == v2 && $PRE == lamp ]] && ! body_takes_v2; then
  if own_fits; then
    own_body=yes; say "a v2 arm on a build that cannot hold its stand: the kit's own body v2 goes on at the end of this run"
  elif [[ ! -f $OWN_BODY_V2 && ${V2_ANY_BUILD:-} != yes ]]; then
    build=$(jq -r .installed.sequence /var/lib/lampos-update/state.json); why=""
    if [[ $build == 21233 ]]; then why="The kit's own body v2, which holds it on 21233, did not come with the kit: start the run with bench/frun.sh, which sends it, and says so when this Mac has no copy (tools/body-v2/README.md). V2_ANY_BUILD=yes tests it as it is, never a PASS"
    elif [[ ${V2_ANY_BUILD:-} == no ]]; then why="Let it update itself: sudo bash $HOME_DIR/lamp-updates.sh free, then off and on, and wait until it is on the new build. Then start again"; fi
    [[ -z $why ]] || fail "this lamp has a v2 arm, and build $build cannot hold its lower stand by itself (23970 and later can). $why"
    say "a v2 arm on build $build, which cannot hold its stand: it gets its own once the lamp has updated itself and factory env is run again"
  fi
fi

# 4c2 beside 4c1 (kyle-aus 4 Nov, ~70 s a lamp): the inputs are read while
# the arm stands, so the person touches the pads and presses the buttons
# during the stand. input-check.py's touch window opens at the first touch
# (it waits up to 300 s), so nobody races the arm. INPUTS_WITH_STAND=no reads
# them after the stand, as before. A run that fails first stops it with
# SIGINT, so its finally starts lamp-controls and the voice again.
INPUT_OUT=$DIR/input-check.out
if [[ ${INPUTS_WITH_STAND:-yes} == yes ]]; then
  python3 "$HOME_DIR/input-check.py" ${touch_args[@]+"${touch_args[@]}"} >"$INPUT_OUT" 2>&1 & input_pid=$!
  # waited for by cleanup (EXIT): the unit ending kills what is left, its finally included
  say "4c2 inputs read beside the arm stand: touch the pads and press the buttons now"
fi

if ! grep -q ^BODY_POSES= "$ENV_FILE" 2>/dev/null; then
  # The speaker step's daemon-reload has systemd try lamp-body again, which
  # then waits to restart ("activating", lamp-dbd1 4 Nov) and holds step 1
  # off the servo port: stopped again here.
  systemctl stop $PRE-body 2>/dev/null; systemctl reset-failed $PRE-body 2>/dev/null
  status "RUNNING head rest"
  speak factory_head_rest
  MEASURE=$OPT/body/current/$PRE-body-measure
  rest_read() { setpriv --reuid $BODY_USER --regid $BODY_USER --init-groups -- "$MEASURE" \
    --device /dev/ttyACM0 --unit-id "$ID" --lock-directory "$LOCKS/motor" 2>&1 | grep -v ^BODY_POSES; }
  out=$(rest_read); echo "$out"
  if grep -q 'a head off its stop' <<<"$out"; then
    say "the head is off its stop: nudging it toward $NUDGE_TARGET"
    python3 "$HOME_DIR/head-nudge.py" --target "$NUDGE_TARGET"
    out=$(rest_read); echo "$out"
    grep -q 'a head off its stop' <<<"$out" && { speak factory_head_off; fail "the head rests off its stop after the nudge: press it down by hand"; }
  fi
  grep -q "^$PRE-body-measure: " <<<"$out" && fail "the rest read refused: $(grep "^$PRE-body-measure:" <<<"$out" | head -1)"
  rec "HEAD_REST=$(grep -o 'pitch [0-9]*;' <<<"$out" | head -1 | tr -d ';')"

  # A v2 arm on a lampOS that knows its stand (23970 and later): step 1 takes the lower stand itself, on the same offsets as
  # below (pai-body-measure --low-stand), and the arm is seen to reach it. The head servo's own limits first: past one it would
  # only stop there and strain, and lampOS stays 20 counts inside them (body.rs, OWN_RANGE_MARGIN). Everywhere else it is the v1
  # stand, as before.
  low=()
  if [[ $PRE == pai && $BODY_V2 == yes && ${BODY_V2_LOWER:-431,1,-994} == 431,1,-994 ]] && grep -q -- --low-stand "$HOME_DIR/steps.sh"; then
    help=$("$MEASURE" --help 2>&1)
    if [[ $help == *--low-stand* ]]; then
      up=$(grep -o 'pitch [0-9]*;' <<<"$out" | head -1 | tr -dc 0-9); up=$(( ${up:-0} - 994 ))
      (( up >= lo + 20 && up <= hi - 20 )) || fail "body v2: the lower stand wants the head at $up, and its servo goes $lim: calibrate again with the head moved all the way up (CALIBRATE=yes)"
      low=(--low-stand)
    fi
  fi
  status "RUNNING 4c1 arm stand"
  steps -- ./steps.sh --unit-id "$ID" --write --to 1 ${low[@]+"${low[@]}"} || fail "step 1 (the arm stand) stopped"
fi
grep -q ^BODY_POSES= "$ENV_FILE" || fail "step 1 wrote no lamp.env"
rec "$(grep ^BODY_POSES= "$ENV_FILE")" "FACTORY_4C1=PASS"

status "RUNNING 4c2 inputs"
if [[ -n $input_pid ]]; then
  wait "$input_pid"; rc=$?; input_pid=""; out=$(cat "$INPUT_OUT")
else
  out=$(python3 "$HOME_DIR/input-check.py" ${touch_args[@]+"${touch_args[@]}"} 2>&1); rc=$?
fi
echo "$out"
mapfile -t inputs < <(sed -n 's/^RECORD //p' <<<"$out")
rec "${inputs[@]}"
# Only touches that passed are kept for a rerun: lamp-17f0 got new pads (10 Dec),
# and its old ones' failed touches would have failed it again.
[[ $rc == 0 ]] || { rm -f "$DIR/cal-touch.json"; fail "inputs: $(sed -n 's/^RECORD INPUTS=//p' <<<"$out")"; }
rec "FACTORY_4C2=PASS"
# The slide is where the person left it. Closed, no reset goes on (lamp-guard.sh): asked for while that person is still there, and said
# again on the run's longest step.
slide_left=""
if grep -q '^RECORD PRIVACY_LEFT=closed' <<<"$out"; then
  slide_left="; the privacy slide is closed: open it (HAT v2: position 1), or the lamp is not reset"; speak factory_slide_open
fi

status "RUNNING 4c3 update key$slide_left"
speak factory_key_next
steps -- ./steps.sh --unit-id "$ID" --write --from 3 --to 3 || fail "step 3 (the update key) stopped"
rec "FACTORY_4C3=PASS"

status "RUNNING 4d gaze"
speak factory_gaze
grep -q -- --gaze "$ENV_FILE" || { cp -p "$ENV_FILE" "$ENV_FILE.before-4d" && sed -i "s/^\(BODY_POSES=\".*\)\"\$/\1 --gaze $GAZE\"/" "$ENV_FILE"; }
grep -q -- "--gaze $GAZE" "$ENV_FILE" || fail "4d: --gaze $GAZE is not in lamp.env"
[[ $HAT == v2 ]] ||   # v2: the pins file is left as it is (input-check.py)
  jq -e '(.head_pads | length) >= 2 and (.head_rest | length) == (.head_pads | length)' "$PINS" >/dev/null || fail "the pins file has no head pads"
rec "$(grep ^BODY_POSES= "$ENV_FILE")" "FACTORY_4D=PASS $GAZE"

# A stand SHOULDER,ELBOW,PITCH from lamp.env's rest, said as lamp-body takes it: PITCH,ROLL,YAW,SHOULDER,ELBOW.
low_stand() {
  python3 - "$ENV_FILE" "$1" <<'PY'
import re, sys
env, off = sys.argv[1], [int(x) for x in sys.argv[2].split(",")]
line = next(l for l in open(env) if l.startswith("BODY_POSES="))
get = lambda k: [int(x) for x in re.search(rf"--{k} ([0-9,]+)", line).group(1).split(",")]
home, fold, stand = get("home"), get("folded-arm"), get("stand")
new = [home[0] + off[2], stand[1], stand[2], fold[0] + off[0], fold[1] + off[1]]   # PITCH,ROLL,YAW,SHOULDER,ELBOW
assert all(0 <= v <= 4095 for v in new), new
print(",".join(map(str, new)))
PY
}
# Lamp body v2 in lampOS (kyle-aus, 24 Dec: lamp-bde1 stood on the v1 stand, its head to the table): a v2 arm gets
# the lower stand the stress holds (BODY_V2_LOWER, offsets from rest: the head pitched up) and --body v2
# (the servos let go when folded), when this lampOS's body takes them: its --help names --body v2, and a stand
# pitched under the 1670 floor takes the floor down with it there. lamp-body is restarted on it further on.
# 18890, 20540 and 21233 have no such option: their body does not start with it, and stops half way up on the lower
# stand without it. There lamp.env keeps the v1 stand, and the kit's own body v2 has the lower one in a file of its own
# (own_body, above). Without it a v2 arm looks at the table, which is not a lamp to ship: the run ends PARTLY TESTED and
# says so (until 24 Dec it ended PASS).
if [[ $BODY_V2 == yes ]]; then
  [[ -L $ENV_FILE ]] && ENV_FILE=$(readlink -f "$ENV_FILE")   # sed -i would replace the link, not the file behind it
  if body_takes_v2; then
    v2s=$(low_stand "${BODY_V2_LOWER:-431,1,-994}") || fail "body v2: the lower stand cannot be worked out from $ENV_FILE"
    # lampOS's body does not start on a head pitch nearer than 20 counts to that servo's own limits (lo and hi, read above).
    (( ${v2s%%,*} >= lo + 20 && ${v2s%%,*} <= hi - 20 )) || fail "body v2: the lower stand wants the head at ${v2s%%,*}, and its servo goes $lim: lamp.env not changed. Calibrate again with the head moved all the way up (CALIBRATE=yes)"
    grep -q -- "--stand $v2s" "$ENV_FILE" && grep -q -- '--body v2' "$ENV_FILE" ||
      { cp -p "$ENV_FILE" "$ENV_FILE.before-v2-stand-$(date +%Y%m%d%H%M%S)" &&
        sed -i -E "/^BODY_POSES=/{s/--stand [0-9,]+/--stand $v2s/; / --body v2/!s/\"\$/ --body v2\"/;}" "$ENV_FILE"; }
    grep -q -- "--stand $v2s" "$ENV_FILE" && grep -q -- '--body v2' "$ENV_FILE" || fail "body v2: lamp.env has not the lower stand"
    rec "BODY_V2_STAND=$v2s (the lower stand, head pitched up; --body v2)"
  elif [[ $own_body == yes ]]; then
    v2s=$(low_stand 431,1,-994) || fail "body v2: the lower stand cannot be worked out from $ENV_FILE"
    # its body does not start either on a head pitch that servo cannot reach: said now, not after the stress
    (( ${v2s%%,*} >= lo + 20 && ${v2s%%,*} <= hi - 20 )) || fail "body v2: the lower stand wants the head at ${v2s%%,*}, and its servo goes $lim. Calibrate again with the head moved all the way up (CALIBRATE=yes)"
    if [[ -f $OWN_BODY_V2 ]]; then own_poses "$v2s"; (( $? < 2 )) || fail "body v2: $OWN_POSES is from before this calibration and could not be written again"; fi
    rec "BODY_V2_STAND=not on yet: the kit's own lamp-body (tools/body-v2) goes on at the end of the run, stand $v2s"
  else
    rec "BODY_V2_STAND=not written: this lampOS's lamp-body has no --body v2, the v1 stand stays"
    if [[ $PRE == lamp && -f $OWN_BODY_V2 ]]; then
      # tools/body-v2 wrote its poses once, from the lamp.env of that day. After a calibration they count from a rest that is
      # gone: written again as its install.sh writes them, before the body may start, and its put.sh has to check the stand.
      v2s=$(low_stand 431,1,-994) || fail "body v2: the lower stand cannot be worked out from $ENV_FILE"
      own_poses "$v2s"; case $? in
        0) rec "BODY_V2_STAND=the kit's own lamp-body (tools/body-v2) holds the lower stand" ;;
        1) rec "BODY_V2_STAND=$v2s (the kit's own lamp-body, tools/body-v2: its poses were from another calibration and are written again)"
           not_tested+=("the lower stand in lampOS: tools/body-v2 was put on before the last calibration, so its stand is new: put.sh $ID IP on, again") ;;
        *) fail "body v2: $OWN_POSES is from before this calibration and could not be written again" ;;
      esac
    else
      not_tested+=("the lower stand in lampOS: build $(jq -r .installed.sequence /var/lib/lampos-update/state.json) cannot hold it, so this v2 arm stands on the v1 stand, its head to the table. Once the lamp has updated itself: factory env again, which gives it its own")
    fi
  fi
fi

# The fan (HAT v2; kyle-aus, 23 Dec; lampOS's own 4g is the v1 units check): it turns at 100 %, follows 50 % and stops at 0 %, read on
# its tacho (hatv2/fan-check.py; lamp-01c0's fan stood still at full PWM). It then cools the CPU
# stress below: lamp-fan's own curve when lamp-fan runs (a rerun), else 100 % held by hand until
# hatv2-setup.sh starts lamp-fan at the end.
if [[ $HAT == v2 ]]; then
  status "RUNNING fan test (HAT v2)"
  [[ -f $HOME_DIR/hatv2/fan-check.py ]] || fail "no $HOME_DIR/hatv2/fan-check.py: copy the kit again (fan test)"
  out=$(python3 "$HOME_DIR/hatv2/fan-check.py" 2>&1); rc=$?; echo "$out"
  r=$(sed -n 's/^FAN|//p' <<<"$out" | tail -1)
  IFS='|' read -r _ f100 f50 f0 < <(grep '^RPM|' <<<"$out" | tail -1)
  rec "FAN_TEST=${r/|/: }" "FAN_RPM_100=${f100:-none}" "FAN_RPM_50=${f50:-none}" "FAN_RPM_0=${f0:-none}"
  [[ -n $r ]] || { rec "FAN_TEST=FAIL: fan-check.py gave no verdict"; fail "fan test: fan-check.py gave no verdict: $(tail -1 <<<"$out")"; }
  [[ $rc == 0 ]] || fail "fan test: ${r#*|}"
  if systemctl is-active -q lamp-fan; then rec "FAN_DURING_STRESS=lamp-fan's curve"
  else
    out=$(python3 "$HOME_DIR/hatv2/fan-check.py" --full 2>&1) || fail "fan test: not held at 100 %: $out"
    rec "FAN_DURING_STRESS=100 % by hand (lamp-fan not set up yet)"
  fi
  rec "FACTORY_FAN=PASS"
fi

# 4h the arm stress test (kyle-aus 30 Nov): the arm stands, swings its base and
# folds for SERVO_STRESS_MIN minutes on the measured poses, so a servo that
# overheats, slips or sags shows here, not at a customer (lamp-74ff's elbow
# jumped under load on 27 Nov; lamp-a786's shoulder reached 60 C at rest after
# 16 min on 30 Nov, while lamp-dbda passed 25 min at 46 C). lamp-body is
# stopped: the test owns the servo port. SERVO_STRESS_MIN=0 skips it, recorded
# as not run, and the run ends PARTLY TESTED, never PASS.
STRESS_FULL=25; stood=no; kept=""
SERVO_STRESS_MIN=${SERVO_STRESS_MIN:-$STRESS_FULL}
if [[ $SERVO_STRESS_MIN == 0 ]]; then
  rec "SERVO_STRESS=NOT RUN (SERVO_STRESS_MIN=0)" "MIC_ROOM_DB=not checked: no arm stress in this run"
  not_tested+=("the arm stress (4h): SERVO_STRESS_MIN=0")
elif [[ $SERVO_STRESS_MIN == "$STRESS_FULL" ]] && kept_stress; then
  mapfile -t ss < <(grep '^SERVO_STRESS' "$HOME_DIR/stress-kept.env")
  rec "${ss[@]}" "FACTORY_4H=PASS" "MIC_ROOM_DB=not checked: no arm stress in this run"
  kept="the stress of $(kval KEPT_AT)"
  status "RUNNING 4h servo stress: not again, $kept is kept (same board, servos and arm)$slide_left"
else
  [[ -z ${KEPT_WHY:-} ]] || say "4h: the stress on record does not count: $KEPT_WHY"
  status "RUNNING 4h servo stress ($SERVO_STRESS_MIN min, on the $ARM arm's stands)$slide_left"
  # Lamp body v2 (kyle-aus, 14 Dec, lamp-f76a): a v2 arm (BODY_V2=yes, from
  # the arm itself, above) cycles the lower and high stands for 5 min, then holds
  # the lower stand for the rest, 20 of 25 min, to load the shoulder (kyle-aus,
  # 18 Dec; servo-stress.py says how).
  export BODY_V2
  free_ring
  speak_measured factory_servo_stress _2
  [[ -f $HOME_DIR/servo-stress.py ]] || fail "no $HOME_DIR/servo-stress.py: copy the kit again (4h)"
  systemctl stop $PRE-body 2>/dev/null; systemctl reset-failed $PRE-body 2>/dev/null
  # In its first 90 s the room microphone hears the arm move, a sound the speaker has no part in (measure.py). It never outlives the stress.
  arm_pid=""; ss=("MIC_ROOM_DB=not checked: no measure.py in this kit")
  if [[ -f $HOME_DIR/measure.py ]]; then
    timeout -k 5 130 python3 "$HOME_DIR/measure.py" arm 90 "$ROOM_CARD" >"$DIR/measure.out" 2>&1 & arm_pid=$!
  fi
  out=$(python3 "$HOME_DIR/servo-stress.py" "$SERVO_STRESS_MIN" 2>&1); rc=$?; echo "$out"
  if [[ -n $arm_pid ]]; then
    # In a full run it ended 23 min ago, and its number may be another program's by now: killed only while it is still this run's job.
    if [[ $'\n'$(jobs -pr)$'\n' == *$'\n'"$arm_pid"$'\n'* ]]; then kill "$arm_pid" 2>/dev/null; wait "$arm_pid" 2>/dev/null; measure_over "$arm_pid"
    else measure_over; fi
    cat "$DIR/measure.out"; mapfile -t ss < <(sed -n 's/^RECORD //p' "$DIR/measure.out")
    (( ${#ss[@]} )) || ss=("MIC_ROOM_DB=not checked: measure.py ended without a word")
  fi
  rec "${ss[@]}"
  mapfile -t ss < <(sed -n 's/^RECORD //p' <<<"$out"); rec "${ss[@]}"
  # exit 3: the arm passed, the CPU stress did not (kyle-aus, 23 Dec: it must pass before ship)
  [[ $rc == 3 ]] && { speak factory_servo_stress_fail; fail "CPU stress (4h): $(sed -n 's/^RECORD SERVO_STRESS_CPU_RESULT=FAIL: //p' <<<"$out")"; }
  [[ $rc == 0 ]] || { speak factory_servo_stress_fail; fail "servo stress: $(sed -n 's/^RECORD SERVO_STRESS=//p' <<<"$out")"; }
  grep -q '^RECORD SERVO_STRESS_CPU_RESULT=PASS' <<<"$out" ||
    not_tested+=("the CPU stress (4h): $(sed -n 's/^RECORD SERVO_STRESS_CPU_RESULT=//p' <<<"$out")")
  rec "FACTORY_4H=PASS"; stood=yes
  # A shorter run says the arm moves well, not that it stays cool: the run ends PARTLY TESTED.
  (( SERVO_STRESS_MIN >= STRESS_FULL )) || not_tested+=("the full $STRESS_FULL min arm stress (4h): SERVO_STRESS_MIN=$SERVO_STRESS_MIN, passed")
  speak factory_servo_stress_pass
fi

# lamp-body on the new lamp.env (gaze included): a run resumed after a failed
# step, or a lamp that booted without lamp.env, left it stopped (ff83, 8dbe,
# 0b32, a0ae on 4 Nov). The first time in this run that it may start.
if [[ $stood == no ]]; then                  # no stress in this run: what it shows and says is done here
  free_ring
  out=$(timeout 90 python3 "$HOME_DIR/servo-stress.py" --ring-only 35 2>&1); echo "$out"   # its seven colours, once
  mapfile -t ss < <(sed -n 's/^RECORD //p' <<<"$out"); rec ${ss[@]+"${ss[@]}"}
  speak_measured factory_selftest_stand _2   # "Standing up for a small head move. Stand clear.", not "hands off my arm"
fi
body_may_start
if [[ $own_body == yes ]]; then
  # The kit's own body v2 in place of lampOS's: its installer works the stand out of this lamp.env, starts it, watches it for 20 s, and puts
  # lampOS's own back when it is not well. Its daemon-reload can start the voice again, which holds the speaker.
  status "RUNNING the kit's own body v2: the lamp stands up"
  out=$(IN_RUN=yes bash "$HOME_DIR/body-v2/install.sh" "$ID" on 2>&1); rc=$?; echo "$out"
  quiet_voice; systemctl stop $VOICE
  v2s=$(sed -n 's/^BODY_V2=on: stand \([0-9,]*\) .*/\1/p' <<<"$out")
  [[ $rc == 0 && -n $v2s && -f $OWN_BODY_V2 ]] || fail "the kit's own body v2 did not go on: $(tail -1 <<<"$out")"
  rec "BODY_V2_STAND=$v2s, held by the kit's own lamp-body (tools/body-v2), as lampOS's cannot on this build"
else
  systemctl reset-failed $PRE-body 2>/dev/null; systemctl restart $PRE-body
  for _ in $(seq 20); do systemctl is-active -q $PRE-body && break; sleep 0.5; done
  sleep 4                                    # one that does not take its poses is active for a moment, then ends
  systemctl is-active -q $PRE-body && [[ $(systemctl show -p NRestarts --value $PRE-body) == 0 ]] || fail "$PRE-body did not start on the new lamp.env"
fi
# It runs. Folded and let go again now, before the last words and the board setup: said while it was awake, "All steps done" had
# the arm fold and go limp in the hands of the person who came to pack it.
body_off
systemctl stop $PRE-body; release_servos

# HAT v2: lampOS has no v2 support yet (#9865), so a passed v2 lamp is left
# what it needs to run lampOS (hatv2/hatv2-setup.sh: the overlays, the amp,
# the fan, the sound on the ReSpeaker Lite or the USB DAC, the inputs on v2's lines and the
# privacy slide the lead's way), which the reset and lampOS updates keep. It
# runs after the last prompt, since the voice holds the speaker once it runs, and
# the run's amp holder lets line 37 go to lamp-amp-auto first.
spoke_done=no
if [[ $HAT == v2 ]]; then
  if (( ${#not_tested[@]} )); then speak factory_failed; else speak factory_all_done; fi
  spoke_done=yes
  status "RUNNING v2 lampOS setup"
  [[ -f $HOME_DIR/hatv2/hatv2-setup.sh ]] || fail "no $HOME_DIR/hatv2/hatv2-setup.sh: copy the kit again"
  [[ -n $amp_pid ]] && { kill "$amp_pid" 2>/dev/null; wait "$amp_pid" 2>/dev/null; amp_pid=""; }
  out=$(LAMP_VOLUME=$LAMP_VOLUME bash "$HOME_DIR/hatv2/hatv2-setup.sh" 2>&1); rc=$?; echo "$out"
  mapfile -t hs < <(sed -n 's/^RECORD //p' <<<"$out"); rec "${hs[@]}"
  [[ $rc == 0 ]] || fail "HAT v2 lampOS setup: $(sed -n 's/^RECORD HATV2_SETUP=FAIL: //p' <<<"$out")"
  v2_setup_done=yes
fi
card_check
look=$(look_at); [[ -z $look ]] || rec "LOOK_AT=$look"

# A run that left a check out ends PARTLY TESTED: the record says which, the
# Device Tests API gets it as partial, and the status starts with FAIL, so every
# follower stops on it and nothing resets or ships the lamp as passed.
if (( ${#not_tested[@]} )); then
  why=$(printf '%s; ' "${not_tested[@]}"); why=${why%; }
  rec "RESULT_UNSET=PARTLY TESTED: not tested: $why; every other step passed" "RESULT_UNSET_AT=$(date '+%F %T %z')"
  status "FAIL unset: partly tested, not tested: $why${kept:+; kept: $kept}"
  [[ $spoke_done == yes ]] || speak factory_failed
  exit 1
fi
at=$(date '+%F %T %z')
rec "RESULT_UNSET=PASS" "RESULT_UNSET_AT=$at" "RESULT_UNSET_KIT=${KIT:-not sent} $at"   # this PASS is this kit's (lamp-guard.sh)
# What would stop its reset now, said with the PASS, not when the person has left: the slide closed, for one.
why=$(LAMP_GUARD_OWN=factory-run bash "$HOME_DIR/lamp-guard.sh" pass 2>&1 | tail -1)
[[ $why == "GUARD|ok" ]] && why="" || why=": it would not be reset now: ${why#GUARD|refused|}"
status "PASS unset${kept:+; kept: $kept}$why$usb_late$v1_arm${look:+; WARN look at it: $look}"
[[ $spoke_done == yes ]] || speak factory_all_done
