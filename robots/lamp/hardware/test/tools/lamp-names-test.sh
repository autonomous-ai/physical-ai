#!/bin/bash
# Host test for lamp-names.sh, with folders standing for a lamp's / and a stand-in systemctl: no lamp, nothing real is asked.
# Checks which kind each lamp is told to be, by the two targets alone; that sourcing the file, putting it in front of a script
# and running it say the same; that a hold is never told to be an old one when it is the lamp's own through a link; which
# unit and which file get HAT v1's speaker level; which way round Controls reads the slide; whether the next release comes; and
# the old settings folders a renamed lamp has to have; and who has the speaker, the voice's microphone and the ring, one program or
# Brain V3's four, which the factory run stops and starts together.
#
#   bash lamp-names-test.sh
HERE=$(cd "$(dirname "$0")" && pwd); N=$HERE/lamp-names.sh; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; bad=0
ok() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "BAD  $1: '$2', not '$3'"; bad=1; fi; }
mkdir -p "$T/bin"   # systemctl show -p Id --value UNIT: the unit a link leads to, else its own name
printf '%s\n' '#!/bin/bash' 'u=${!#}; l=$(readlink "$LAMP_ROOT/etc/systemd/system/$u"); echo "${l:-$u}"' > "$T/bin/systemctl"; chmod +x "$T/bin/systemctl"; export PATH=$T/bin:$PATH
lamp() { export LAMP_ROOT=$T/$1; U=$LAMP_ROOT/etc/systemd/system; mkdir -p "$U" "$LAMP_ROOT/etc/udev/rules.d"; }
rule() { echo "SUBSYSTEM==\"sound\", ACTION==\"add\", KERNEL==\"controlC*\", TAG+=\"systemd\", ENV{SYSTEMD_WANTS}+=\"$1-cmedia-speaker.service\"" > "$LAMP_ROOT/etc/udev/rules.d/99-lamp-device.rules"; }
get() { bash "$N" 2>/dev/null | sed -n "s/^$1=//p" | sed "s#$LAMP_ROOT##g"; }
spk() { bash -c '. "$1"; lamp_speaker; echo "$SPK_UNIT ${SPK_DROPIN##*/system/} ${SPK_LATER##*/system/}"' _ "$N"; }

lamp old; echo "[Unit]" > "$U/lampos.target"; rule lamp
lamp moved; echo "[Unit]" > "$U/pai.target"; ln -s pai.target "$U/lampos.target"; rule lamp; : > "$U/lamp-cmedia-speaker.service"
lamp fixed; echo "[Unit]" > "$U/pai.target"; ln -s pai.target "$U/lampos.target"; rule lamp; : > "$U/pai-cmedia-speaker.service"; ln -s pai-cmedia-speaker.service "$U/lamp-cmedia-speaker.service"
lamp born; echo "[Unit]" > "$U/pai.target"; rule pai; : > "$U/pai-cmedia-speaker.service"
lamp both; echo "[Unit]" > "$U/pai.target"; echo "[Unit]" > "$U/lampos.target"
lamp other-link; echo "[Unit]" > "$U/pai.target"; ln -s "$U/pai.target" "$U/lampos.target"      # not the rename's own link
lamp only-link; ln -s lampos.target "$U/pai.target"; echo "[Unit]" > "$U/lampos.target"
lamp none
for c in "old old lamp" "moved moved pai" "fixed moved pai" "born born pai" "both mixed lamp" "other-link mixed lamp" "only-link old lamp" "none old lamp"; do
  read -r l kind pre <<<"$c"; lamp $l
  ok "$l is $kind" "$(get KIND)/$(get PRE)" "$kind/$pre"
  said=$(bash "$N" 2>/dev/null); rc=$?; ok "   its exit" $rc $([ $kind = mixed ] && echo 1 || echo 0)
  ok "   sourced, the same" "$(bash -c '. "$1"; r=$?; lamp_names_say; exit $r' _ "$N"; echo $?)" "$said
$rc"
  ok "   in front of a script, the same" "$({ cat "$N"; echo lamp_names_say; } | bash -s)" "$said"
done
lamp old
ok "old: its files" "$(get PINS) $(get ENV_FILE) $(get SETUP_DONE) $(get HELD) $(get BUS) $(get WIPE_UNIT) $(get DONE_PATH)" \
  "/etc/lampOS/controls/controls-pins.json /etc/lampOS/body/lamp.env /var/lib/lampos-setup/done /etc/lampOS/kit/updates-held /run/lampos-bus lamp-setup-wipe lampos-setup-done.path"
ok "old: the speaker" "$(spk)" "lamp-cmedia-speaker.service lamp-cmedia-speaker.service.d/zz-factory-speaker.conf "
lamp born
ok "born: its files" "$(get PINS) $(get ENV_FILE) $(get SETUP_DONE) $(get HELD) $(get BUS) $(get WIPE_UNIT) $(get DONE_PATH)" \
  "/etc/pai/controls/controls-pins.json /etc/pai/body/lamp.env /var/lib/pai-setup/done /etc/pai/kit/updates-held /run/pai-bus pai-setup-wipe pai-setup-done.path"
ok "born: the speaker" "$(spk)" "pai-cmedia-speaker.service pai-cmedia-speaker.service.d/zz-factory-speaker.conf "
lamp fixed; ok "moved, its speaker's unit renamed: the speaker" "$(spk)" "pai-cmedia-speaker.service pai-cmedia-speaker.service.d/zz-factory-speaker.conf "
lamp moved; ok "moved: the speaker" "$(spk)" "lamp-cmedia-speaker.service lamp-cmedia-speaker.service.d/zz-factory-speaker-level.conf pai-cmedia-speaker.service.d/zz-factory-speaker.conf"
holds() { bash -c '. "$1"; lamp_old_holds' _ "$N" | sed "s#$LAMP_ROOT##g" | tr '\n' ' '; }
mkdir -p "$LAMP_ROOT/etc/pai/kit" "$LAMP_ROOT/etc/lampOS"; : > "$LAMP_ROOT/etc/pai/kit/updates-held"; ok "moved: the old holds" "$(holds)" "/etc/lampOS/kit/updates-held /var/lib/lamp-test/updates-held "
ln -s ../pai/kit "$LAMP_ROOT/etc/lampOS/kit"; ok "   and when the old folder is a link to the new one" "$(holds)" "/var/lib/lamp-test/updates-held "

who() { echo "$(get SOUND)/$(get LIGHT)/$(get VOICE)"; }
lamp old; ok "old: the speaker, the ring, all of the voice" "$(who)" "lamp-voice/lamp-voice/lamp-voice"
: > "$U/pai-sound.service"; ok "   and with a file of Brain V3's lying there" "$(who)" "lamp-voice/lamp-voice/lamp-voice"; rm "$U/pai-sound.service"
lamp born; : > "$U/pai-voice.service"; ok "born, up to 29751" "$(who)" "pai-voice/pai-voice/pai-voice"
v3="pai-gate pai-sound pai-hear pai-light"
for l in born moved; do
  lamp $l; rm -f "$U/pai-voice.service"; for u in $v3; do : > "$U/$u.service"; done
  ok "$l, on Brain V3" "$(who)" "pai-sound/pai-light/$v3"
done
# The run's own quiet_voice and its start again, on a systemctl that keeps which units are on, each a file: "is-active" of several is
# yes when one of them is, as systemd's own.
R=$T/run; mkdir -p "$R/bin" "$R/on"; export ON=$R/on
printf '%s\n' '#!/bin/bash' 'c=$1; shift; [ "$1" != -q ] || shift' 'case $c in' \
  'is-active) for u; do [ -e "$ON/$u" ] && exit 0; done; exit 3 ;;' 'stop) for u; do rm -f "$ON/$u"; done ;;' 'start) for u; do : > "$ON/$u"; done ;;' esac > "$R/bin/systemctl"; chmod +x "$R/bin/systemctl"
quiet() { PATH=$R/bin:$PATH bash -c '. "$1"; voice_on=no; eval "$(grep "^quiet_voice() " "$2")"; quiet_voice; echo "off: $(ls "$ON" | tr "\n" " ")voice_on=$voice_on"
  [ $voice_on = no ] || systemctl start $VOICE; echo "after: $(ls "$ON" | tr "\n" " ")"' _ "$N" "$HERE/factory-run.sh"; }
on() { rm -f "${ON:?}"/*; for u; do : > "$ON/$u"; done; }
on $v3 pai-body pai-ears; ok "Brain V3: the run stops the four and starts them again, nothing else" "$(quiet)" "off: pai-body pai-ears voice_on=yes
after: pai-body pai-ears pai-gate pai-hear pai-light pai-sound "
on pai-light pai-body; ok "   also when only one of them is on" "$(quiet | head -1)" "off: pai-body voice_on=yes"
on pai-body; ok "   and none of them: left as it is" "$(quiet)" "off: pai-body voice_on=no
after: pai-body "
lamp old; on lamp-voice lamp-ears; ok "old names: the voice alone" "$(quiet)" "off: lamp-ears voice_on=yes
after: lamp-ears lamp-voice "
unset ON; lamp born; for u in $v3; do rm "$U/$u.service"; done; lamp moved; for u in $v3; do rm "$U/$u.service"; done

slide() { bash -c '. "$1"; lamp_slide_v2 && echo v2 || echo v1' _ "$N"; }
pins() { mkdir -p "$LAMP_ROOT/etc/$1/controls"; echo "$2" > "$LAMP_ROOT/etc/$1/controls/controls-pins.json"; }
lamp old; ok "old, no pins file: the slide" "$(slide)" v1
pins lampOS '{"privacy": {"chip": 1, "line": 9}}'; ok "   v1's pins" "$(slide)" v1
: > "$LAMP_ROOT/etc/lampOS/controls/controls-pins.before-hatv2-dev.json"; ok "   v1's pins with the mark of a HAT v2" "$(slide)" v1
pins lampOS '{"privacy": {"chip": 1, "line": 9, "active_low": true}}'; ok "   active_low true" "$(slide)" v1
mkdir -p "$U/lamp-controls.service.d"; : > "$U/lamp-controls.service.d/zz-hatv2-dev.conf"; ok "   v1's pins and the early way's drop-in" "$(slide)" v2
rm "$U/lamp-controls.service.d/zz-hatv2-dev.conf"; pins lampOS '{"privacy": {"chip": 1, "line": 9, "active_low": false}}'; ok "   v2's pins" "$(slide)" v2
lamp moved; pins pai '{"privacy": {"chip": 1, "line": 9}}'; mkdir -p "$U/lamp-controls.service.d"; : > "$U/lamp-controls.service.d/zz-hatv2-dev.conf"
ok "moved: the early way's drop-in reads nothing any more" "$(slide)" v1; rm -r "$U/lamp-controls.service.d"
pins pai '{"privacy": {"chip": 1, "line": 9, "active_low": false}}'; ok "moved, v2's pins" "$(slide)" v2

printf '%s\n' '#!/bin/bash' 'case $1 in cat) cat "$LAMP_ROOT/unit" 2>/dev/null ;; is-enabled) [ -e "$LAMP_ROOT/enabled" ] ;; esac' > "$T/bin/systemctl"
feed() { bash -c '. "$1"; lamp_feed' _ "$N" | cut -c1-46; }
unit() { printf '%s\n' "[Service]" "ExecStart=/opt/lampOS/update/lamp-update --channel-url $1" > "$LAMP_ROOT/unit"; }
lamp old; ok "no lamp-update there" "$(feed)" "lamp-update's command was not found"
unit https://cdn.autonomous.ai/lampos/stable/; ok "the stable feed, but not at a power-on" "$(feed)" "lamp-update does not start at a power-on: syst"
: > "$LAMP_ROOT/enabled"; ok "the stable feed" "$(feed)" ""
unit https://github.com/autonomous-ai/lampOS/releases/download/lampos-stable/; ok "   and its other address" "$(feed)" ""
printf '%s\n' "[Service]" "ExecStart=" "ExecStart=/opt/lampOS/update/lamp-update --channel-url file:///var/lib/lamp-test/pin/" >> "$LAMP_ROOT/unit"
ok "a drop-in that pins it to one release" "$(feed)" "lamp-update is not on the stable feed but on -"

old() { bash -c '. "$1"; lamp_old_folders $2' _ "$N" "${1:-}" | tr '\n' ' '; }
lamp born; ok "born: no old folder to ask for" "$(old)" ""
lamp moved; X=$LAMP_ROOT; mkdir -p "$X/etc/lampOS" "$X/etc/pai/body" "$X/etc/pai/policy" "$X/var/lib/lampos-update"; echo A=1 > "$X/etc/pai/body/lamp.env"
ok "moved, the rename not done yet: nothing said" "$(old)" ""
: > "$X/var/lib/lampos-update/migration-kept.json"; ln -s ../pai/policy "$X/etc/lampOS/policy"
ok "moved before its first calibration" "$(old)" "/etc/lampOS/body /etc/lampOS/policy "
: > "$X/var/lib/lampos-update/journal.json"; ok "   nothing made while lampOS updates itself" "$(old mend)$(ls "$X/etc/lampOS" | tr '\n' ' ')" "/etc/lampOS/body /etc/lampOS/policy kit policy "
rm "$X/var/lib/lampos-update/journal.json"; ok "   mended" "$(old mend)$(old)" ""
ok "   both real folders, the file in one linked as lampOS does" "$([ -L "$X/etc/lampOS/body" ] || [ -L "$X/etc/lampOS/policy" ] || echo real) $(readlink "$X/etc/lampOS/body/lamp.env") $(cat "$X/etc/lampOS/body/lamp.env")" "real ../../pai/body/lamp.env A=1"
rm -r "$X/etc/lampOS/body"; : > "$X/etc/lampOS/body"; ok "   a file there is left, and said" "$(old mend)$([ -f "$X/etc/lampOS/body" ] && echo left)" "/etc/lampOS/body left"
[ $bad = 0 ] && echo PASS || { echo FAIL; exit 1; }
