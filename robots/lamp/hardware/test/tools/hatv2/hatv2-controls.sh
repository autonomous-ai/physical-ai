#!/bin/bash
# hatv2-controls.sh [way|stock] — HAT v2: the wiring lampOS's Controls reads the hands and the privacy slide by. On the lamp, as
# root. factory-run.sh runs it as soon as it has read the board, and hatv2-setup.sh again at the end of a passed run: until
# then a lamp set up from the app has v1's wiring, which reads this board's slide backwards (privacy ON reads as open), and
# a run that failed half way used to leave it so (24 Dec). lamp-controls is stopped first and left stopped: the caller
# keeps it off, or starts it. One that does not stop does not keep the files from being written: it is the next start that reads them.
#   1. The stock files are kept as controls.before-hatv2-dev.json and controls-pins.before-hatv2-dev.json. lampOS's
#      updater takes the second as the mark of a HAT v2 lamp and holds the rename (migration/job.rs, V2_TRACES).
#   2. Touch 2 on line 98; no button and no reset, since line 100 floats on v2 and reads as phantom presses; and the slide the
#      lead's way, privacy ON at position 2 (PL9 high). Controls starts only when controls.json and controls-pins.json name
#      the same buttons and pads place by place (touch_pins.rs), and the stock controls.json names a button, so both change
#      in one step. The pad is head-1, the first name of the stock file, as the updater names it on this board.
#   3. The lamp's own Controls is asked first whether it starts on the two (its replay, which opens no line and no bus).
# lampOS's own way, from build V2_PRIVACY_FROM_BUILD (19998, #9964) on: v2's slide section in the pins file. The early
# way's drop-in and its privacy reader, unit and program, are deleted: the updater holds a lamp that still has the reader.
# The early way ("dev") before that build, whose Controls refuses any section but v1's: lamp-dev-privacy reads the slide, and
# a drop-in has lamp-controls take it from there (--privacy-from) and copy the kit's two files in place at each start.
# The renamed lampOS ("pai", from 23970): its Controls reads all of v2 itself, the main button and BT_3's reset too, when
# /etc/pai/controls/controls-pins.json has them in lampOS's own form (the updater's hatv2_buttons.rs): the slide as above,
# button_chip with BT_2 on chip 1 line 12 and BT_3 on line 5, no button beside them, and Touch 2. A lamp from a card has v1's
# pins there, and so has one that renamed itself before the kit had seen it: only that one file is written, the pad under the
# first name controls.json has (Controls would not start on another), and only when it is not right already. The kit's own two
# readers are for the old names: here they would hold the lines Controls needs, so one still there is deleted.
# way: only says which one this lamp takes, "pai", "lampos" or "dev"; changes nothing.
# stock: the other way round, for a HAT v1 board on a card that was in a HAT v2 lamp. v2's wiring reads that board's slide
# backwards too and names neither its button nor its reset, and the mark would hold its rename for good. The lamp's own files are
# put back in one step, asked about first, the early way's drop-in and reader deleted, and then the copies, the mark among them.
# Prints RECORD lines; exit 1 with the reason in RECORD PRIVACY_PINS=FAIL, the files then as they were.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lamp-names.sh" 2>/dev/null; [ -n "${PRE:-}" ] || { echo "RECORD PRIVACY_PINS=FAIL: no lamp-names.sh in ${HERE%/*}: copy the kit again"; exit 1; }
C=${LAMP_CONTROLS_DIR:-${PINS%/*}}; PINS=$C/controls-pins.json; SD=${LAMP_UNITS:-/etc/systemd/system}
STATE=${LAMP_STATE:-/var/lib/lampos-update/state.json}; LIBEXEC=${LAMP_LIBEXEC:-/usr/local/libexec}
V2_PRIVACY_FROM_BUILD=${V2_PRIVACY_FROM_BUILD-19998}
V2_PRIVACY='{"chip":"/dev/gpiochip1","line":9,"active_low":false,"pull":"up"}'
V2_BUTTONS='{"chip":"/dev/gpiochip1","buttons":[{"name":"primary","line":12,"active_low":true,"pull":"up"}],"reset":{"name":"reset","line":5,"active_low":true,"pull":"up"}}'
DEV_DROPIN=$SD/lamp-controls.service.d/zz-hatv2-dev.conf
fail() { rm -f "$C"/controls.json.hatv2-new "$C"/controls-pins.json.hatv2-new; echo "RECORD PRIVACY_PINS=FAIL: $*"; exit 1; }

[ $KIND != mixed ] || fail "$MIXED"
start_line=$(systemctl cat $PRE-controls 2>/dev/null | grep '^ExecStart=/' | grep -v -- --privacy-from | tail -1)
bin=${start_line#ExecStart=}; bin=${bin%% *}
build=$(jq -r .installed.sequence "$STATE" 2>/dev/null)
keep() { [ -e "$2" ] || { cp -p "$1" "$2.new" && sync && mv "$2.new" "$2"; } || fail "$1 could not be kept as $2"; }
# asked: one tick of nothing is replayed through the two files
starts() {   # CONTROLS.JSON PINS.JSON
  local tick rc
  tick=$(mktemp) && echo '{"now_us":1,"input":{"kind":"tick"}}' > "$tick"
  said=$(PAI_PRIVACY_CONTROLS=on LAMP_PRIVACY_CONTROLS=on "$bin" replay --touch --config "$1" --pins "$2" --input "$tick" --clock-id kit 2>&1); rc=$?
  rm -f "$tick"; return $rc
}
ask() { starts "$@" || fail "lampOS $build's own Controls would not start on $files files: $(grep "$PRE-controls: " <<<"$said" | tail -1)"; }
files="v2's"
# Both at once: everything is on the disk before, and nothing comes between the two renames.
place() {
  python3 - "$C" <<'PY' || fail "controls.json and controls-pins.json could not be put in place in $C"
import os, signal, sys
names = [os.path.join(sys.argv[1], n) for n in ("controls.json", "controls-pins.json")]
os.sync()
signal.pthread_sigmask(signal.SIG_BLOCK, {signal.SIGTERM, signal.SIGINT, signal.SIGHUP})
for name in names:
    os.replace(name + ".hatv2-new", name)
folder = os.open(sys.argv[1], os.O_RDONLY)
os.fsync(folder)
PY
}
reader_off() {   # the early way's privacy reader, unit and program
  [ -e "$SD/lamp-dev-privacy.service" ] || return 0
  systemctl stop lamp-dev-privacy.service; systemctl disable -q --no-reload lamp-dev-privacy.service
  rm -f "$SD/lamp-dev-privacy.service" "$SD/multi-user.target.wants/lamp-dev-privacy.service" "$LIBEXEC/lamp-dev-privacy.py"
}

if [ "${1:-}" = stock ]; then
  [ "$(id -u)" = 0 ] || fail "not root"
  said_so="as they were, only the marks of a HAT v2 lamp taken away"
  if lamp_slide_v2; then
    files="its own"; mine="$C/controls.before-hatv2-dev.json"; [ $PRE = lamp ] || mine="$C/controls.json"   # the renamed lampOS's is never changed
    [ -s "$C/controls-pins.before-hatv2-dev.json" ] && [ -s "$mine" ] || fail "HAT v1 board with HAT v2's wiring, and no copy of the lamp's own files in $C. Flash the lamp again"
    cp -p "$mine" "$C/controls.json.hatv2-new" && cp -p "$C/controls-pins.before-hatv2-dev.json" "$C/controls-pins.json.hatv2-new" || fail "the lamp's own files could not be written in $C"
    ask "$C/controls.json.hatv2-new" "$C/controls-pins.json.hatv2-new"
    was=$(systemctl is-active $PRE-controls); systemctl stop $PRE-controls
    # The drop-in first: it copies v2's files over the two at every start.
    if [ -e "$DEV_DROPIN" ]; then rm -f "$DEV_DROPIN"; systemctl daemon-reload; fi
    place; reader_off
    [ "$was" != active ] || { systemctl reset-failed $PRE-controls 2>/dev/null; systemctl start $PRE-controls; }
    said_so="put back"
  fi
  rm -f "$C"/controls-hatv2.json "$C"/controls-pins-hatv2.json "$C"/controls.before-hatv2-dev.json "$C"/controls-pins.before-hatv2-dev.json
  sync
  echo "RECORD PRIVACY_MAP=v1 (this board is a HAT v1)"
  echo "RECORD PRIVACY_PINS=the lamp's own controls files, $said_so (the card was in a HAT v2 lamp, or was made for one)"
  exit 0
fi

case $start_line in
  *"pai-controls serve"*) WAY=pai; grep -qa button_chip "$bin" || fail "this lampOS's pai-controls (build ${build:-unknown}) does not read HAT v2's buttons (button_chip). Flash the lamp with a newer image" ;;
  *"lamp-controls serve"*)
    if [[ $V2_PRIVACY_FROM_BUILD =~ ^[0-9]+$ && $build =~ ^[0-9]+$ ]] && (( build >= V2_PRIVACY_FROM_BUILD )); then WAY=lampos
    else WAY=dev; grep -qa -- '--privacy-from' "$bin" || fail "this lampOS's lamp-controls has no --privacy-from (build ${build:-unknown}): its slide cannot be read the right way round. Flash the lamp with a newer image"
    fi ;;
  *) fail "$PRE-controls' ExecStart not found" ;;
esac
[ "${1:-}" = way ] && { echo "$WAY"; exit 0; }
[ "$(id -u)" = 0 ] || fail "not root"
systemctl stop $PRE-controls || echo "WARN $PRE-controls did not stop: it goes on by the wiring it started with until the next power-on"

if [ $WAY = pai ]; then
  pad=$(jq -er '.head_pads[0] // "head-1"' "$C/controls.json" 2>/dev/null) || fail "$C/controls.json cannot be read"
  if jq -e --argjson slide "$V2_PRIVACY" --argjson buttons "$V2_BUTTONS" '.chip == "/dev/gpiochip0" and .privacy == $slide and .button_chip == $buttons
      and (.buttons // []) == [] and (has("reset") | not) and any(.head_pads[]; .line == 98)
      and all(.head_pads[]; (.line == 98 or .line == 99) and .active_low == true and .pull == "up")' "$C/controls-pins.json" >/dev/null 2>&1 &&
     starts "$C/controls.json" "$C/controls-pins.json"; then
    wrote="v2's already, in lampOS's own form (lampOS $build, renamed): $C/controls-pins.json left as it is"
  else
    keep "$C/controls-pins.json" "$C/controls-pins.before-hatv2-dev.json"
    jq -nS --arg pad "$pad" --argjson slide "$V2_PRIVACY" --argjson buttons "$V2_BUTTONS" '{chip: "/dev/gpiochip0", buttons: [],
      head_pads: [{name: $pad, line: 98, active_low: true, pull: "up"}], every_ms: 5, privacy: $slide, button_chip: $buttons}' \
      > "$C/controls-pins.json.hatv2-new" && chmod 644 "$C/controls-pins.json.hatv2-new" || fail "controls-pins.json could not be written in $C"
    ask "$C/controls.json" "$C/controls-pins.json.hatv2-new"
    sync; mv -f "$C/controls-pins.json.hatv2-new" "$C/controls-pins.json" || fail "controls-pins.json could not be put in place in $C"
    wrote="written (lampOS $build, renamed: v2's slide, main button, reset and pad $pad in $C/controls-pins.json, lampOS's own form; the lamp's own kept as controls-pins.before-hatv2-dev.json)"
  fi
  # After the pins: with a reader still on the slide's line Controls cannot read it and keeps the microphones closed; the
  # other way round it would start on v1's pins for as long as a pulled plug leaves it there.
  rm -f "$DEV_DROPIN" "$SD/pai-controls.service.d/${DEV_DROPIN##*/}"
  for u in lamp-hatv2-reset lamp-dev-privacy; do
    [ -e "$SD/$u.service" ] || continue
    systemctl stop $u.service; systemctl disable -q --no-reload $u.service
    rm -f "$SD/$u.service" "$SD/multi-user.target.wants/$u.service" "$SD/$u.service.d/zz-hatv2.conf" "$LIBEXEC/$u.py"
  done
  sync
  echo "RECORD PRIVACY_MAP=v2: privacy ON = slide position 2 (PL9 high, PL4 low): $V2_PRIVACY"
  echo "RECORD PRIVACY_PINS=$wrote"
  exit 0
fi

# 1. the stock files, the updater's mark first. Kits before this one wrote v2's slide into the pins first: theirs is the copy then.
stock=$(ls "$C"/controls-pins.json.before-v2-privacy-* 2>/dev/null | head -1)
keep "${stock:-$C/controls-pins.json}" "$C/controls-pins.before-hatv2-dev.json"
keep "$C/controls.json" "$C/controls.before-hatv2-dev.json"

# 2. the two files, beside the ones in place; the kit's own copies are what the early way's drop-in copies
install -m 644 "$HERE/controls-hatv2.json" "$HERE/controls-pins-hatv2.json" "$C/" || fail "the kit's v2 controls files"
if [ $WAY = lampos ]; then section=$V2_PRIVACY; else section=$(jq -c .privacy "$HERE/controls-pins-hatv2.json"); fi
install -m 644 "$HERE/controls-hatv2.json" "$C/controls.json.hatv2-new" &&
  jq --argjson p "$section" '.privacy = $p' "$HERE/controls-pins-hatv2.json" > "$C/controls-pins.json.hatv2-new" &&
  chmod 644 "$C/controls-pins.json.hatv2-new" || fail "controls.json and controls-pins.json could not be written in $C"

# 3. asked
ask "$C/controls.json.hatv2-new" "$C/controls-pins.json.hatv2-new"

# The early way's files before the two, so that Controls never starts on them without its reader.
if [ $WAY = dev ]; then
  install -m 755 -D "$HERE/lamp-dev-privacy.py" "$LIBEXEC/lamp-dev-privacy.py" || fail "lamp-dev-privacy.py"
  install -m 644 "$HERE/lamp-dev-privacy.service" "$SD/lamp-dev-privacy.service" || fail "lamp-dev-privacy.service"
  systemctl enable -q --no-reload lamp-dev-privacy.service || fail "lamp-dev-privacy could not be enabled"
  # Its bytes, comments and all, are how the updater knows an early lamp (hatv2_buttons.rs, KIT_DROP_IN_SHA256): never change
  # them, or lamp-dev-privacy.service's. They still call the pad head-4; what counts is the two files it copies.
  mkdir -p "${DEV_DROPIN%/*}" &&
    { cat "$HERE/lamp-controls-hatv2.conf.head"; echo "ExecStart="; echo "$start_line --privacy-from /run/lamp-dev/privacy"; } \
      > "$DEV_DROPIN.new" && mv "$DEV_DROPIN.new" "$DEV_DROPIN" || fail "lamp-controls' drop-in"
fi
place
if [ $WAY = lampos ]; then rm -f "$DEV_DROPIN"; reader_off; fi   # after the two: until here the early way, if the lamp had it, read the slide right
sync   # the plug can be pulled any time in a run
echo "RECORD PRIVACY_MAP=v2: privacy ON = slide position 2 (PL9 high, PL4 low): $V2_PRIVACY"
if [ $WAY = lampos ]; then
  echo "RECORD PRIVACY_PINS=written (lampOS $build: v2's wiring in controls.json and controls-pins.json; the stock ones kept as *.before-hatv2-dev.json)"
else
  echo "RECORD PRIVACY_PINS=the early way (lampOS $build is before ${V2_PRIVACY_FROM_BUILD:-unset}: lamp-dev-privacy reads the slide, --privacy-from; the stock files kept as *.before-hatv2-dev.json)"
fi
