#!/bin/bash
# Host test for lamp-names.sh, with folders standing for a lamp's / and a stand-in systemctl: no lamp, nothing real is asked.
# Checks which kind each lamp is told to be, by the two targets alone; that sourcing the file, putting it in front of a script
# and running it say the same; that a hold is never told to be an old one when it is the lamp's own through a link; and which
# unit and which file get HAT v1's speaker level.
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
[ $bad = 0 ] && echo PASS || { echo FAIL; exit 1; }
