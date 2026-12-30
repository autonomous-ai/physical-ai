#!/bin/bash
# HAT v2, basic audio variant: find the USB DAC that drives the amp, on every run, whatever its make.
# factory-run.sh and hatv2-setup.sh call it (as root) on a v2 board without the ReSpeaker Lite.
#
# The DAC is the one USB sound card that can play and is neither a camera (a video interface on the
# same USB device) nor the voice mic (lampOS's device_micro1/2, the Jieli 4c4a:4155). Seen so far: the
# AB17X (001f:0b23) on lamp-1baa, lamp-b841 and lamp-879b, 10 Dec 2026. It writes
# /etc/udev/rules.d/90-lamp-hat-dac.rules for that card's USB id, so it is card lamp_dac now and after
# each boot (on "change", as lampOS's own 99-lamp-device.rules names its cards), and waits until the
# renamed card answers. Its hardware level is its first control with a playback volume (the AB17X's
# 'Headset'), or none. The rule sets it to DAC_LEVEL (none given: the level of its make, level_of below) each time
# the card appears, not once: after a power-on the AB17X drops off USB at its first sound and comes back as a new
# card at 100 %, and what alsactl had stored went to the card that was gone (lamp-32d1, 25 Dec: 17 dB louder).
#
# Prints, for eval: DAC_USBID, DAC_NAME, DAC_CTL (empty when it has no level of its own) and DAC_LEVEL, as amixer takes it.
# Exit 1: no DAC, more than one, or the card did not come up as lamp_dac; the reason on stderr.
set -u
RULE=/etc/udev/rules.d/90-lamp-hat-dac.rules

# What each make plays at on every lamp, in tests and as shipped. The AB17X: step 111 of its 120, -4.5 dB, 92 in alsamixer: the
# hardware lead set it by ear on lamp-0a1f (30 Dec: "use that volume as default for ALL lamp has same DAC type"; 70 %, -18 dB,
# from 23 Dec till then). In steps, since 92% is step 110. A make nobody has heard yet: 70 %.
level_of() { case $1 in 001f:0b23) echo 111 ;; *) echo 70% ;; esac; }

cards() {   # every USB sound card: "card-number id usb-id playback video"
  local c n dev pb vid
  for c in /proc/asound/card[0-9]*; do
    [[ -e $c/usbid ]] || continue
    n=${c##*card}; dev=$(readlink -f "/sys/class/sound/card$n/device"); dev=${dev%/*}
    pb=no; compgen -G "$c/pcm*p" >/dev/null && pb=yes
    vid=no; grep -qx 0e "$dev"/*/bInterfaceClass 2>/dev/null && vid=yes
    echo "$n $(cat "$c/id") $(cat "$c/usbid") $pb $vid"
  done
}
all=$(cards)
dac=$(awk '$4 == "yes" && $5 == "no" && $2 != "device_micro1" && $2 != "device_micro2" && $3 != "4c4a:4155" && $2 != "Lite"' <<<"$all")
listed=$(awk '{printf " %s %s%s%s", $2, $3, ($4 == "yes" ? " plays" : ""), ($5 == "yes" ? " (camera)" : "")}' <<<"$all")
case $(grep -c . <<<"$dac") in
  0) echo "no USB DAC: no USB sound card that plays, other than a camera or the voice mic; USB sound cards:${listed:- none}" >&2; exit 1 ;;
  1) ;;
  *) echo "more than one USB card that could be the DAC:${listed}" >&2; exit 1 ;;
esac
read -r n id usbid _ <<<"$dac"
vp=${usbid%:*}; pp=${usbid#*:}
dev=$(readlink -f "/sys/class/sound/card$n/device"); dev=${dev%/*}
want="SUBSYSTEM==\"sound\", KERNEL==\"card*\", ACTION==\"change\", ATTRS{idVendor}==\"$vp\", ATTRS{idProduct}==\"$pp\", ATTR{id}=\"lamp_dac\""
write_rule() {   # RULE's one line, when it is not that already
  [[ "$(grep -v '^#' "$RULE" 2>/dev/null)" != "$1" ]] || return 0
  { echo "# Written by the factory kit's hatv2/dac.sh: the HAT v2 basic variant's USB DAC as card lamp_dac, at its level."
    echo "# $(cat "$dev/product" 2>/dev/null || echo "USB audio") ($usbid), found $(date '+%F %T')."
    echo "$1"; } > "$RULE" || { echo "cannot write $RULE" >&2; exit 1; }
}
# named already, and at its level: left as it is until the level is known again below
[[ "$(grep -v '^#' "$RULE" 2>/dev/null)" == "$want"* ]] || write_rule "$want"
if [[ $id != lamp_dac ]]; then
  udevadm control --reload; udevadm trigger --action=change --subsystem-match=sound; udevadm settle -t 10
fi
# A card just renamed can be out of reach for a moment (lamp-879b, 10 Dec): up to 10 s.
ok=no
for _ in $(seq 1 20); do
  [[ -e /proc/asound/lamp_dac ]] && amixer -c lamp_dac info >/dev/null 2>&1 && { ok=yes; break; }
  sleep 0.5
done
[[ $ok == yes ]] || { echo "the USB DAC ($usbid, card $id) did not come up as card lamp_dac ($RULE)" >&2; exit 1; }
lvl=${DAC_LEVEL:-$(level_of "$usbid")}
ctl=$(amixer -c lamp_dac scontents 2>/dev/null | awk -F"'" '/^Simple mixer control/ {name = $2} /Capabilities:.*pvolume/ && name != "" {print name; exit}')
if [[ -n $ctl ]]; then   # udev reads % as its own sign, so %% is one
  install -m 755 -D "$(dirname "$0")/lamp-dac-level" /usr/local/libexec/lamp-dac-level || { echo "cannot write lamp-dac-level" >&2; exit 1; }
  write_rule "$want, RUN+=\"/usr/local/libexec/lamp-dac-level lamp_dac '$ctl' ${lvl//%/%%}\""
else write_rule "$want"; fi
udevadm control --reload
printf 'DAC_USBID=%q\nDAC_NAME=%q\nDAC_CTL=%q\nDAC_LEVEL=%q\n' "$usbid" "$(cat "$dev/product" 2>/dev/null || echo "USB audio")" "$ctl" "$lvl"
