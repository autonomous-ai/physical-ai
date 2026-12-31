#!/bin/bash
# lamp-names.sh — the names lampOS goes by on this lamp: its units, folders, programs, bus and set-up marker. Every script of
# the kit has them from here. Sourced, or put in front of a script sent over ssh, it sets them; run by its own name it prints
# them as KEY=value, which is how the kit's Python programs ask. Below them are a few questions more than one script asks of a
# lamp by these names: lamp_speaker, lamp_slide_v2, lamp_arm, lamp_stand_is, lamp_feed, lamp_old_folders ("lamp-names.sh mend" as
# root mends those).
#
# KIND  old    lampOS up to 21233: units lamp-*, /etc/lampOS
#       moved  the renamed lampOS (23970 and later), come to by an update: units pai-*, /etc/pai. The old unit names are
#              aliases there and the old paths links, which only this kind has: nothing in the kit goes by them
#       born   the renamed lampOS with the new names only: from a card, or once lampOS has taken the old ones away
#       mixed  both targets are units, as on a lamp put back by hand. lampOS's own updater takes no build there, and the kit
#              stops: status 1, with the old names set
# It is the updater's own test (migration/admission.rs, ordinary): pai.target a unit file, lampos.target nothing or the
# rename's link to it. Two files are looked at, no systemctl, so it can be asked again at any time: lampOS may rename itself
# while the kit waits for an update under way (lamp-updates.sh).
#
# Not here, because they keep their names on every lamp: the updater (lamp-update, /var/lib/lampos-update, /opt/lampOS/update,
# /etc/lampOS/update), the lamp itself (lamp-ID, also its hotspot) and the kit's own (/var/lib/lamp-test, lamp-amp-auto,
# lamp-fan).
#
# LAMP_ROOT is a folder standing for / (a test's), LAMP_UNITS one standing for /etc/systemd/system.
lamp_names() {
  local x=${LAMP_ROOT:-} u low
  u=${LAMP_UNITS:-$x/etc/systemd/system}
  KIND=old
  if [ -f "$u/pai.target" ] && [ ! -L "$u/pai.target" ]; then
    if [ -L "$u/lampos.target" ] && [ "$(readlink "$u/lampos.target")" = pai.target ]; then KIND=moved
    elif [ -L "$u/lampos.target" ] || [ -e "$u/lampos.target" ]; then KIND=mixed
    else KIND=born; fi
  fi
  case $KIND in
    moved|born) PRE=pai; low=pai; OPT=$x/opt/pai; ETC=$x/etc/pai; SELFTEST_DIR=$x/var/lib/pai/selftest ;;
    *) PRE=lamp; low=lampos; OPT=$x/opt/lampOS; ETC=$x/etc/lampOS; SELFTEST_DIR=$x/var/lib/lampOS/selftest ;;
  esac
  # PRE is each part's: the unit $PRE-body, the program $OPT/body/current/$PRE-body
  TARGET=$low.target; DONE_PATH=$low-setup-done.path; SETUP_DONE=$x/var/lib/$low-setup/done
  BODY_USER=$low; LOCKS=$x/run/$low-locks; BUS=$x/run/$low-bus
  # the factory reset, as the reset plan itself names its unit: a second one cannot start beside it
  SETUP_BIN=$OPT/setup/current/$PRE-setup; RESET_PLAN=$ETC/setup/reset-plan.json; WIPE_UNIT=$PRE-setup-wipe
  PINS=$ETC/controls/controls-pins.json; CONTROLS_JSON=$ETC/controls/controls.json; ENV_FILE=$ETC/body/lamp.env
  # Who has the speaker and the voice's microphone (SOUND) and the ring (LIGHT). Up to 29751 that is one program, the voice. Brain V3 has one
  # for each, and its update takes pai-voice off the lamp: the unit files say which, a build's number does not. VOICE is all of it, stopped and
  # started together wherever the kit wants the speaker, a microphone or the ring for itself. On Brain V3 the gate and the hearing go with
  # them, as in lampOS's own steps.sh: a gate that runs on while Controls is stopped cannot read the slide and mutes the lamp (#2818).
  SOUND=$PRE-voice; LIGHT=$PRE-voice; VOICE=$PRE-voice
  if [ $PRE = pai ] && [ -e "$u/pai-sound.service" ]; then
    SOUND=pai-sound; LIGHT=pai-light; VOICE="pai-gate pai-sound pai-hear pai-light"
  fi
  HELD=$ETC/kit/updates-held                 # the bench's hold on the updates: every factory reset empties this folder
  # everywhere such a hold can be: by either names (a lamp held, then moved or put back), and where the first kits kept it
  HELDS="$x/etc/lampOS/kit/updates-held $x/etc/pai/kit/updates-held $x/var/lib/lamp-test/updates-held"
  [ $KIND != mixed ]
}
# The places a hold can be but this lamp's own, HELD, which a reset empties by itself: a name that goes from a folder while the
# reset empties it stops the reset half way.
lamp_old_holds() { local f; for f in $HELDS; do [ "$f" = "$HELD" ] || [ "$f" -ef "$HELD" ] || echo "$f"; done; }
MIXED="this lamp has both the old and the renamed lampOS's target (lampos.target and pai.target are both units): lampOS's own updater takes no build there, and this kit does not go on. Flash it again"

# HAT v1's speaker level: SPK_UNIT is the unit that sets it at every power-on, SPK_DIR its drop-in folder, SPK_DROPIN the kit's
# file there. It is the unit udev starts as the card comes, and that rule is the image's, which no update changes. So a lamp made
# from an older image still starts lamp-cmedia-speaker.service under the renamed lampOS; the rename only moved the factory's file to
# pai-cmedia-speaker.service.d, where no unit reads it (24 Dec: a lamp at -28 dB from its next power-on). There the level goes into
# the folder of the unit that starts, under another file name: at zz-factory-speaker.conf's old name it would stop the lamp's
# next factory reset half way, for good. SPK_LATER is then the file's new name, written too: lampOS is to give that unit its
# new name with the old one as an alias, and systemd then reads both files, SPK_LATER's last.
lamp_speaker() {
  local x=${LAMP_ROOT:-} u rule
  u=${LAMP_UNITS:-$x/etc/systemd/system}; SPK_LATER=""
  SPK_UNIT=lamp-cmedia-speaker.service; SPK_DROPIN=$u/$SPK_UNIT.d/zz-factory-speaker.conf
  if [ $PRE = pai ]; then
    rule=$(sed -n 's/^SUBSYSTEM.*SYSTEMD_WANTS}+="\([a-z]*-cmedia-speaker\.service\)".*/\1/p' "$x/etc/udev/rules.d/"*.rules 2>/dev/null | tail -1)
    SPK_UNIT=$(systemctl show -p Id --value "${rule:-pai-cmedia-speaker.service}")
    if [ "$SPK_UNIT" = lamp-cmedia-speaker.service ]; then
      SPK_DROPIN=$u/$SPK_UNIT.d/zz-factory-speaker-level.conf; SPK_LATER=$u/pai-cmedia-speaker.service.d/zz-factory-speaker.conf
    else SPK_UNIT=pai-cmedia-speaker.service; SPK_DROPIN=$u/$SPK_UNIT.d/zz-factory-speaker.conf; fi
  fi
  SPK_DIR=${SPK_DROPIN%/*}
}

# HAT v2: whether Controls reads the privacy slide the right way round on this lamp, by v2's section in its pins file or, by the
# old names only, by the early way's drop-in, which has the kit's own reader read it (the rename sets that drop-in aside).
# hatv2/hatv2-controls.sh writes either. The file beside the pins that marks a HAT v2 lamp for lampOS's updater
# (*.before-hatv2-dev.json) does not say it: a card can carry the mark with v1's pins, and a cut leaves the two like that too.
lamp_slide_v2() {
  jq -e '.privacy.active_low == false' "$PINS" >/dev/null 2>&1 ||
    { [ $PRE = lamp ] && [ -e "${LAMP_UNITS:-${LAMP_ROOT:-}/etc/systemd/system}/lamp-controls.service.d/zz-hatv2-dev.conf" ]; }
}

# Which arm a lamp has, v1, v2 or unknown, by how far its head pitch servo can go: LO-HI, the limits a calibration stored in that
# servo. Nothing else says it, as the kit calibrates every arm to the same counts at rest: 738-892 to 2099-2475 on every v2 arm,
# 1172-1441 to 2861-3090 on every v1 arm (106 calibrations of 80 lamps until 30 Dec 2026), nothing between.
lamp_arm() {
  local lo hi
  [[ ${1:-} =~ ^([0-9]+)-([0-9]+)$ ]] || { echo unknown; return; }
  lo=${BASH_REMATCH[1]} hi=${BASH_REMATCH[2]}
  if (( lo >= 600 && lo < 1000 && hi < 2650 )); then echo v2
  elif (( lo > 1100 && hi > 2650 && hi < 3300 )); then echo v1
  else echo unknown; fi
}
# Those limits out of a record's SERVO_CAL, "1:OFFSET/LO-HI ... 5:OFFSET/LO-HI (when)".
lamp_head_limits() { sed -n 's/^\(.* \)\{0,1\}5:-\{0,1\}[0-9]*\/\([0-9]*-[0-9]*\).*/\2/p' <<<"${1:-}" | tail -1; }
# How the stand in lamp.env suits the arm with these head limits (LO-HI), in one word:
#   fits      a v1 arm on a v1 stand, or a v2 arm on its own lower stand with --body v2
#   v1-stand  a v2 arm on the v1 stand: it gets there, and looks at the table. Right only where lampOS's body knows no v2 arm (21233
#             and older), as the kit's own body v2 has the lower stand in a file of its own there
#   too-far   the head servo does not get there, or nearer than 20 counts to its end (lampOS's own margin), or --body v2 on a v1 arm:
#             driven there it would press against its end. A v1 arm misses the v2 stand by 357 counts at the least
#   none      no poses in lamp.env
#   unknown   an arm that is neither
lamp_stand_is() {
  local poses home stand arm lo hi
  poses=$(sed -n 's/^BODY_POSES=//p' "$ENV_FILE" 2>/dev/null | tail -1)
  home=$(grep -oE -- '--home [0-9]+' <<<"$poses" | head -1); home=${home#* }
  stand=$(grep -oE -- '--stand [0-9]+' <<<"$poses" | head -1); stand=${stand#* }
  [ -n "$home" ] && [ -n "$stand" ] || { echo none; return; }
  arm=$(lamp_arm "${1:-}"); [ $arm != unknown ] || { echo unknown; return; }
  lo=${1%-*} hi=${1#*-}
  if (( 10#$stand < lo + 20 || 10#$stand > hi - 20 )) || [[ $arm == v1 && $poses == *"--body v2"* ]]; then echo too-far
  elif [[ $arm == v2 ]] && { [[ $poses != *"--body v2"* ]] || (( 10#$stand > 10#$home - 800 )); }; then echo v1-stand
  else echo fits; fi
}

# Why lampOS's next release would not come to this lamp by itself; nothing said: it does. What lamp-update really runs is looked
# at, the last ExecStart of its unit and drop-ins, not their whole text: a drop-in that pins a lamp to one release leaves the
# unit's own line, with the stable address in it, above it. The address is its CDN mirror (#6256 F2) or the GitHub release.
lamp_feed() {
  local run
  run=$(systemctl cat lamp-update 2>/dev/null | awk '/^ExecStart=/ { x = $0; sub(/^ExecStart=/, "", x) } END { print x }')
  case $run in
    *cdn.autonomous.ai/lampos/stable/*|*releases/download/lampos-stable/*) ;;
    "") echo "lamp-update's command was not found"; return ;;
    *) echo "lamp-update is not on the stable feed but on $(grep -o -- '--channel-url [^ ]*' <<<"$run" || echo "$run"), so no later release would come: take the drop-in away that says so (systemctl cat lamp-update)"; return ;;
  esac
  systemctl is-enabled -q lamp-update 2>/dev/null || echo "lamp-update does not start at a power-on: systemctl enable lamp-update"
}

# The renamed lampOS, come to by an update: the two old settings folders with a moved file in them, body and policy, have to be
# real folders. On a lamp that renamed itself before its first calibration /etc/lampOS/body is not there. lampOS makes every old
# settings name that is missing a link to the new one at the lamp's next ordinary update (settings_links.rs), and from then on
# the factory reset refuses for good, its set-up marker already gone, since the old name of a moved file lies below a link
# (private_stores.rs, present). Below a real folder it links the files one by one, and the reset goes through: both tried with
# 25181's own code. Says each folder that is not a real one; with "mend" it makes them so, and says only what it could not. It
# makes none while lampOS updates itself, which may be at the same names.
lamp_old_folders() {
  local x=${LAMP_ROOT:-} mend=${1:-} r d old f
  r=$x/var/lib/lampos-update
  [ $PRE = pai ] && [ -e "$r/migration-kept.json" ] && [ -d "$x/etc/lampOS" ] || return 0
  for f in journal self migration-active; do [ ! -e "$r/$f.json" ] || mend=""; done
  for d in body policy; do
    old=$x/etc/lampOS/$d
    [ -d "$old" ] && [ ! -L "$old" ] && continue
    if [ "$mend" = mend ] && { [ ! -e "$old" ] && [ ! -L "$old" ] || [ "$(readlink "$old")" = "../pai/$d" ]; }; then
      rm -rf "$old.hw-new" && mkdir -m 755 "$old.hw-new" || { echo "/etc/lampOS/$d"; continue; }
      for f in "$x/etc/pai/$d"/*; do   # the names lampOS's own link led to, each as lampOS links it
        [ -f "$f" ] && ln -s "../../pai/$d/${f##*/}" "$old.hw-new/${f##*/}"
      done
      rm -f "$old" && mv "$old.hw-new" "$old" && continue
    fi
    echo "/etc/lampOS/$d"
  done
}

lamp_names_say() {
  local k
  for k in KIND PRE OPT ETC TARGET DONE_PATH SETUP_DONE SELFTEST_DIR BODY_USER LOCKS BUS SETUP_BIN RESET_PLAN WIPE_UNIT PINS CONTROLS_JSON ENV_FILE SOUND LIGHT VOICE HELD HELDS; do
    printf '%s=%s\n' "$k" "${!k}"
  done
}

lamp_names
case ${0##*/} in lamp-names.sh)
  if [ "${1:-}" = mend ]; then lamp_old_folders mend; exit; fi   # as root, by hand
  lamp_names_say; [ $KIND != mixed ] || { echo "$MIXED" >&2; exit 1; }; exit 0 ;; esac
[ $KIND != mixed ]   # what the script that sources this looks at
