#!/bin/bash
# hatv2-controls.sh [way] — HAT v2: the wiring lampOS's Controls reads the hands and the privacy slide by. On the lamp, as
# root. factory-run.sh runs it as soon as it has read the board, and hatv2-setup.sh again at the end of a passed run: until
# then a lamp set up from the app has v1's wiring, which reads this board's slide backwards (privacy ON reads as open), and
# a run that failed half way used to leave it so (24 Dec). lamp-controls is stopped first and left stopped: the caller
# keeps it off, or starts it.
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
# way: only says which one this lamp takes, "pai" (renamed: lampOS reads v2 itself), "lampos" or "dev"; changes nothing.
# Prints RECORD lines; exit 1 with the reason in RECORD PRIVACY_PINS=FAIL, the files then as they were.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
C=${LAMP_CONTROLS_DIR:-/etc/lampOS/controls}; SD=${LAMP_UNITS:-/etc/systemd/system}
STATE=${LAMP_STATE:-/var/lib/lampos-update/state.json}; LIBEXEC=${LAMP_LIBEXEC:-/usr/local/libexec}
V2_PRIVACY_FROM_BUILD=${V2_PRIVACY_FROM_BUILD-19998}
V2_PRIVACY='{"chip":"/dev/gpiochip1","line":9,"active_low":false,"pull":"up"}'
DEV_DROPIN=$SD/lamp-controls.service.d/zz-hatv2-dev.conf
fail() { rm -f "$C"/controls.json.hatv2-new "$C"/controls-pins.json.hatv2-new; echo "RECORD PRIVACY_PINS=FAIL: $*"; exit 1; }

start_line=$(systemctl cat lamp-controls 2>/dev/null | grep '^ExecStart=/' | grep -v -- --privacy-from | tail -1)
bin=${start_line#ExecStart=}; bin=${bin%% *}
build=$(jq -r .installed.sequence "$STATE" 2>/dev/null)
case $start_line in
  *"pai-controls serve"*) WAY=pai ;;    # lampOS renamed: lamp-controls is pai-controls' alias
  *"lamp-controls serve"*)
    if [[ $V2_PRIVACY_FROM_BUILD =~ ^[0-9]+$ && $build =~ ^[0-9]+$ ]] && (( build >= V2_PRIVACY_FROM_BUILD )); then WAY=lampos
    else WAY=dev; grep -qa -- '--privacy-from' "$bin" || fail "this lampOS's lamp-controls has no --privacy-from (build ${build:-unknown}): its slide cannot be read the right way round. Flash the lamp with a newer image"
    fi ;;
  *) fail "lamp-controls' ExecStart not found" ;;
esac
[ "${1:-}" = way ] && { echo "$WAY"; exit 0; }
[ $WAY != pai ] || fail "this lamp runs the renamed lampOS, whose own Controls reads v2: nothing to write"
[ "$(id -u)" = 0 ] || fail "not root"
systemctl stop lamp-controls || fail "lamp-controls did not stop"

# 1. the stock files, the updater's mark first. Kits before this one wrote v2's slide into the pins first: theirs is the copy then.
stock=$(ls "$C"/controls-pins.json.before-v2-privacy-* 2>/dev/null | head -1)
keep() { [ -e "$2" ] || { cp -p "$1" "$2.new" && sync && mv "$2.new" "$2"; } || fail "$1 could not be kept as $2"; }
keep "${stock:-$C/controls-pins.json}" "$C/controls-pins.before-hatv2-dev.json"
keep "$C/controls.json" "$C/controls.before-hatv2-dev.json"

# 2. the two files, beside the ones in place; the kit's own copies are what the early way's drop-in copies
install -m 644 "$HERE/controls-hatv2.json" "$HERE/controls-pins-hatv2.json" "$C/" || fail "the kit's v2 controls files"
if [ $WAY = lampos ]; then section=$V2_PRIVACY; else section=$(jq -c .privacy "$HERE/controls-pins-hatv2.json"); fi
install -m 644 "$HERE/controls-hatv2.json" "$C/controls.json.hatv2-new" &&
  jq --argjson p "$section" '.privacy = $p' "$HERE/controls-pins-hatv2.json" > "$C/controls-pins.json.hatv2-new" &&
  chmod 644 "$C/controls-pins.json.hatv2-new" || fail "controls.json and controls-pins.json could not be written in $C"

# 3. asked: one tick of nothing is replayed through the two files
tick=$(mktemp) && echo '{"now_us":1,"input":{"kind":"tick"}}' > "$tick"
said=$(LAMP_PRIVACY_CONTROLS=on "$bin" replay --touch --config "$C/controls.json.hatv2-new" --pins "$C/controls-pins.json.hatv2-new" \
  --input "$tick" --clock-id kit 2>&1); rc=$?; rm -f "$tick"
[ $rc = 0 ] || fail "lampOS $build's own Controls would not start on v2's files: $(grep 'lamp-controls: ' <<<"$said" | tail -1)"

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
# Both at once: everything is on the disk before, and nothing comes between the two renames.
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
if [ $WAY = lampos ]; then   # after the two: until here the early way, if the lamp had it, read the slide right
  rm -f "$DEV_DROPIN"
  if [ -e "$SD/lamp-dev-privacy.service" ]; then
    systemctl stop lamp-dev-privacy.service; systemctl disable -q --no-reload lamp-dev-privacy.service
    rm -f "$SD/lamp-dev-privacy.service" "$SD/multi-user.target.wants/lamp-dev-privacy.service" "$LIBEXEC/lamp-dev-privacy.py"
  fi
fi
sync   # the plug can be pulled any time in a run
echo "RECORD PRIVACY_MAP=v2: privacy ON = slide position 2 (PL9 high, PL4 low): $V2_PRIVACY"
if [ $WAY = lampos ]; then
  echo "RECORD PRIVACY_PINS=written (lampOS $build: v2's wiring in controls.json and controls-pins.json; the stock ones kept as *.before-hatv2-dev.json)"
else
  echo "RECORD PRIVACY_PINS=the early way (lampOS $build is before ${V2_PRIVACY_FROM_BUILD:-unset}: lamp-dev-privacy reads the slide, --privacy-from; the stock files kept as *.before-hatv2-dev.json)"
fi
