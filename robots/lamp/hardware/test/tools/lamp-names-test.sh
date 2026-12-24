#!/bin/bash
# Host test for lamp-names.sh, with folders standing for a lamp's / and a stand-in systemctl: no lamp, nothing real is asked.
# Checks which kind each lamp is told to be, by the two targets alone; that sourcing the file, putting it in front of a script
# and running it say the same; that a hold is never told to be an old one when it is the lamp's own through a link; which
# unit and which file get HAT v1's speaker level; which way round Controls reads the slide; whether the next release comes; and
# the old settings folders a renamed lamp has to have.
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
