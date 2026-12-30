#!/bin/bash
# hatv2-setup.sh — what a HAT v2 lamp needs to run lampOS until lampOS has its own HAT v2 support
# (#9865). As root on the lamp: factory-run.sh runs it at the end of a v2 unset run; by hand,
# sudo bash hatv2-setup.sh. Prints RECORD lines; exits 1 when the lamp is not left working.
#   - the HAT's overlays (uart7, pwm5 for the fan; read at the next boot), the lists of the lead's
#     hat_test/setup_hat_test.sh without its apt-get: the image has the packages, and a lamp on its
#     own hotspot has no internet
#   - the lead's code in code/ (HAT_v2_dev_handoff_dec08): the servo adapter's udev link, lamp-amp-auto
#     (the amp on while the speaker's card plays; the lead's unit, with this board's settings in it) and
#     lamp-fan (the fan by SoC temperature), by its own install script
#   - sound, by the board's audio variant (the handoff's asound.conf.respeaker / .basic):
#     ReSpeaker: asound.conf, lampOS's ALSA names on the ReSpeaker Lite (card Lite).
#     Basic: a USB DAC drives the amp, found by dac.sh whatever its make (so far the AB17X,
#     001f:0b23) and named lamp_dac; asound-basic.conf puts lampOS's speaker on it; and
#     lamp-amp-auto watches Lite,lamp_dac (the handoff's own note)
#   - the microphones, found and heard by mics.py: lampOS's mic 1 (device_micro1, the room's) and
#     mic 2 (device_micro2, the voice's) on the cards it names
#   - gpiod for lamp-amp-auto and lamp-hatv2-reset: python3-libgpiod when the image has it, else
#     the kit's stand-in py/gpiod.py on their PYTHONPATH (lamp-1baa's image has none)
#   - lamp-controls on v2's lines and the privacy slide the lead's way, privacy ON at position 2:
#     hatv2-controls.sh, which factory-run.sh has already run once when it read the board. From lampOS
#     V2_PRIVACY_FROM_BUILD (19998, #9964) on lampOS's own way, with the board profile beside it
#     (/etc/autonomous/hardware-profile: pro-respeaker-lite on the ReSpeaker; basic has no lampOS
#     variant yet). Before it the dev way, whose drop-in replaces lamp-controls' ExecStart: lampOS's
#     updater refuses every round on that lamp, and it stays on its build until it is flashed again.
#   - lampOS renamed to pai-* (from 23970): its pai-controls reads v2's buttons, BT_3's reset and the slide
#     itself, from the one pins file in /etc/pai/controls, which hatv2-controls.sh writes in lampOS's own
#     form. The kit installs neither its BT_3 reader nor its privacy reader there (the rename set those a
#     lamp had aside, *.before-pai), and checks that pai-controls holds v2's lines. The rest is the same:
#     the amp and the fan stay the kit's own services, by their own names.
#   - the ring dark at power-off (lamp-ring-off, systemd's last step): v2 keeps the ring's power on while the lamp
#     is plugged in, so it held its last colour on a lamp that was off (the lead, 17 Dec)
#   - on the old names, the reset button, BT_3 (PL5): held 5 s and let go on a set-up lamp, a factory
#     reset, as v1's under lampOS (lamp-hatv2-reset)
#   - the USB DAC's level each time it appears (dac.sh), and its one drop off USB after a power-on brought forward to the
#     start, before the amp and the voice (lamp-dac-wake)
#   - a login on UART7, header pins 8 and 10 (serial-getty@ttyS7, serial-getty-uart7.conf; the lead, 25 Dec: on by
#     default, the connector is fitted on demand)
# The reset and lampOS updates keep all of it: reset-plan.json lists none of these files, and an
# update writes the image's files only with LAMP_UPDATE_IMAGE=on, keeping a lamp's own. The lamp's
# own files are kept as *.before-hatv2-dev*. Run again any time: it ends in the same state.
# LAMP_VOLUME (default 70): the lamp volume, the softvol over -30..0 dB as on v1.
set -uo pipefail
HERE=$(cd "$(dirname "$0")" && pwd)
. "$HERE/../lamp-names.sh" 2>/dev/null; [ -n "${PRE:-}" ] || { echo "RECORD HATV2_SETUP=FAIL: no lamp-names.sh in ${HERE%/*}: copy the kit again"; exit 1; }
SD=/etc/systemd/system; BOOT_ENV=/boot/orangepiEnv.txt
CTL_HOLD=/run/systemd/system/$PRE-controls.service.d/zz-factory-hat-v2.conf   # factory-run.sh's
OWN="lamp-amp-auto lamp-dev-privacy lamp-hatv2-reset"   # holders of v2's lines, held off in a factory run
LAMP_VOLUME=${LAMP_VOLUME:-70}
# factory-run.sh puts an aplay of its own first on PATH, with its own device_speaker: through it the check below opened
# that one, not /etc/asound.conf, and the lamp volume's control was never made on a new lamp (lamp-7873, 16 Dec).
PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
export V2_PRIVACY_FROM_BUILD=${V2_PRIVACY_FROM_BUILD-19998}   # hatv2-controls.sh's
fail() { echo "RECORD HATV2_SETUP=FAIL: $*"; exit 1; }
[ "$(id -u)" = 0 ] || fail "not root"
# an update, lamp-update's own switch, or the rename (which has a record of its own, 24 Dec) under way
for f in journal self migration-active; do [ -e /var/lib/lampos-update/$f.json ] && fail "a lampOS update is under way ($f.json): run it again after"; done
systemctl is-active -q lamp-product-migration.service && fail "the rename is under way (lamp-product-migration): run it again after"
# The audio variant: the ReSpeaker Lite, or basic (a USB DAC, found and named lamp_dac by dac.sh).
if [ -d /proc/asound/Lite ]; then
  VARIANT=respeaker; ASOUND=asound.conf; AMP_CARDS=Lite
else
  dac=$(bash "$HERE/dac.sh" 2>/tmp/hatv2-dac.err) || fail "no ReSpeaker Lite (card Lite), and $(tail -1 /tmp/hatv2-dac.err)"
  eval "$dac"
  VARIANT=basic; ASOUND=asound-basic.conf; AMP_CARDS=Lite,lamp_dac
fi
# Which card each mic is, both heard: mic 1 (device_micro1) the room's, mic 2 (device_micro2) the voice's.
mics=$(python3 "$HERE/mics.py" 2>/tmp/hatv2-mics.err) || fail "$(tail -1 /tmp/hatv2-mics.err)"
eval "$mics"
PYLIB=/usr/local/lib/lamp-hatv2/py
if python3 -c 'import gpiod' 2>/dev/null; then GPIOD=python3-libgpiod; else GPIOD="the kit's stand-in, $PYLIB/gpiod.py"; fi
WAY=$(bash "$HERE/hatv2-controls.sh" way) || fail "${WAY#RECORD PRIVACY_PINS=FAIL: }"
build=$(jq -r .installed.sequence /var/lib/lampos-update/state.json 2>/dev/null)
PROFILE=""; case $WAY$VARIANT in lamposrespeaker|pairespeaker) PROFILE=pro-respeaker-lite ;; esac

# 1. overlays
ov=$(BOOT_ENV=$BOOT_ENV bash "$HERE/overlays.sh") || fail "${ov#RECORD HATV2_SETUP=FAIL: }"   # hatv2/overlays.sh
echo "$ov"

# 2. files (nothing restarted yet)
install -m 644 "$HERE/code/config/udev-90-lamp-hat.rules" /etc/udev/rules.d/90-lamp-hat.rules || fail "udev rule"
voice_was=no; systemctl is-active -q $PRE-voice && voice_was=yes
# The voice before lamp-controls: one that listens on without it keeps its microphones closed, also after a restart (#2818).
systemctl stop $PRE-voice; systemctl stop $PRE-controls
systemctl is-active -q $PRE-controls && fail "$PRE-controls did not stop"
ctl=$(bash "$HERE/hatv2-controls.sh") || fail "$(sed -n 's/^RECORD PRIVACY_PINS=FAIL: //p' <<<"$ctl")"
echo "$ctl"
if [ $WAY != pai ]; then   # the renamed lampOS reads BT_3 itself
  # The reset button's holder, whichever way (a lamp first set up on lampOS's own way had none: f76a, 51e3).
  install -m 755 -D "$HERE/lamp-hatv2-reset.py" /usr/local/libexec/lamp-hatv2-reset.py || fail "lamp-hatv2-reset.py"
  install -m 644 "$HERE/lamp-hatv2-reset.service" $SD/lamp-hatv2-reset.service || fail "lamp-hatv2-reset.service"
fi
install -m 755 -D "$HERE/lamp-ring-off" /usr/lib/systemd/system-shutdown/lamp-ring-off || fail "lamp-ring-off"
if [ -n "$PROFILE" ]; then
  mkdir -p /etc/autonomous && printf '%s\n' "$PROFILE" > /etc/autonomous/hardware-profile || fail "the board profile"
fi
[ -f /etc/asound.conf.before-hatv2-dev ] || cp -p /etc/asound.conf /etc/asound.conf.before-hatv2-dev
# Each mic on the card mics.py found for it (the ReSpeaker's file names its own for mic 2).
sed -e "/^pcm.device_micro1 /,/^ctl.device_micro1 /s/card sndi2s4/card $MIC1_CARD/" \
    -e "/^pcm.device_micro2 /,/^ctl.device_micro2 /s/card device_micro2/card $MIC2_CARD/" \
    "$HERE/$ASOUND" > /etc/asound.conf && chmod 644 /etc/asound.conf || fail "$ASOUND"
if [ "$GPIOD" = python3-libgpiod ]; then rm -rf "$PYLIB"
else install -m 644 -D "$HERE/py/gpiod.py" "$PYLIB/gpiod.py" || fail "the gpiod stand-in"; fi
# The amp's service: the lead's unit (code/services/install_amp_auto.sh) with this board's cards and the stand-in's path in
# the unit itself. They were in a drop-in until 24 Dec, and lampOS's rename moves every drop-in of a lamp-* unit aside: from
# its next start the service had no gpiod, the amp stayed muted and the lamp was silent.
install -m 755 "$HERE/code/services/lamp_amp_auto.py" /usr/local/bin/lamp_amp_auto.py || fail "lamp_amp_auto.py"
unit=$SD/lamp-amp-auto.service; dropin=$unit.d/zz-hatv2.conf
sed -n "/<<'UNIT'\$/,/^UNIT\$/p" "$HERE/code/services/install_amp_auto.sh" | sed '1d;$d' |
  awk -v cards="$AMP_CARDS" -v lib="$([ -d "$PYLIB" ] && echo "$PYLIB")" '
    /^Environment=LAMP_AMP_CARDS=/ { print "Environment=LAMP_AMP_CARDS=" cards; if (lib != "") print "Environment=PYTHONPATH=" lib; next } { print }' > $unit.new
grep -qx "Environment=LAMP_AMP_CARDS=$AMP_CARDS" $unit.new && grep -q '^ExecStart=/usr/bin/python3 /usr/local/bin/lamp_amp_auto.py$' $unit.new &&
  { [ ! -d "$PYLIB" ] || grep -qx "Environment=PYTHONPATH=$PYLIB" $unit.new; } || fail "lamp-amp-auto's unit could not be made from install_amp_auto.sh"
chmod 644 $unit.new && mv $unit.new $unit || fail "lamp-amp-auto's unit"
# By the new names the drop-in is lampOS's own (from 25650 on, a file of its part hat-v2): left as it is. Until 30 Dec it was taken away
# here, and lampOS's updater does not write a file again that it has on record and does not find. From #13268 on it also names the amp's line.
if [ $WAY != pai ]; then
  rm -f $dropin $dropin.before-pai; rmdir $unit.d 2>/dev/null
  # the reset button's holder keeps its drop-in: the rename sets the holder itself aside
  mkdir -p $SD/lamp-hatv2-reset.service.d
  { echo "# hatv2-setup.sh ($VARIANT audio, gpiod: $GPIOD)"; echo "[Service]"
    if [ -d "$PYLIB" ]; then echo "Environment=PYTHONPATH=$PYLIB"; fi
  } > $SD/lamp-hatv2-reset.service.d/zz-hatv2.conf || fail "lamp-hatv2-reset's drop-in"
  rm -f $SD/lamp-hatv2-reset.service.d/zz-hatv2.conf.before-pai   # both names there and the rename leaves it as it is
fi
if [ $VARIANT = basic ]; then   # the USB DAC drops off once after each power-on: over before the lamp speaks (lamp-dac-wake)
  install -m 755 -D "$HERE/lamp-dac-wake" /usr/local/libexec/lamp-dac-wake && install -m 644 "$HERE/lamp-dac-wake.service" $SD/lamp-dac-wake.service || fail "lamp-dac-wake"
else rm -f $SD/lamp-dac-wake.service $SD/multi-user.target.wants/lamp-dac-wake.service /usr/local/libexec/lamp-dac-wake; fi
install -m 644 -D "$HERE/serial-getty-uart7.conf" $SD/serial-getty@ttyS7.service.d/uart7-115200.conf || fail "the login on UART7"
rm -f "$CTL_HOLD"
for u in $OWN; do rm -f /run/systemd/system/$u.service.d/zz-factory-hat-v2.conf; done
systemctl daemon-reload; udevadm control --reload-rules

# 3. the parts on the new files; the voice back only if it was running
systemctl is-active -q $PRE-voice && voice_was=yes   # or a reload brought it back (below)
systemctl stop $PRE-voice $PRE-controls
ctl_since=$(date '+%F %T')
[ $WAY != dev ] || systemctl restart lamp-dev-privacy.service || fail "lamp-dev-privacy did not start"
systemctl reset-failed $PRE-controls 2>/dev/null; systemctl start $PRE-controls || fail "$PRE-controls did not start"
systemctl reset-failed lamp-amp-auto 2>/dev/null
systemctl enable -q lamp-amp-auto.service && systemctl restart lamp-amp-auto || fail "lamp-amp-auto did not start"
[ $WAY = pai ] || { systemctl enable -q lamp-hatv2-reset.service && systemctl restart lamp-hatv2-reset.service; } || fail "lamp-hatv2-reset did not start"
# pwm5 is live (factory-run.sh stops a run without it, 23 Dec), so lamp-fan must run now
bash "$HERE/code/services/install_fan.sh" >/dev/null 2>&1 || fail "lamp-fan: install_fan.sh failed"
sleep 3; systemctl is-active -q lamp-fan || fail "lamp-fan is not running: $(systemctl show -p Result --value lamp-fan)"
fan=active
[ $VARIANT != basic ] || systemctl enable -q lamp-dac-wake.service || fail "lamp-dac-wake cannot be switched on"   # it runs at the next start
systemctl enable -q serial-getty@ttyS7.service || fail "the login on UART7 (serial-getty@ttyS7) cannot be switched on"
# not restarted: somebody may be logged in there. The run's own login (factory-run.sh, uart_login) gives the port back first
[ ! -e /dev/ttyS7 ] || { systemctl stop uart7-console.service 2>/dev/null; systemctl start serial-getty@ttyS7.service; }
# Each daemon-reload above has lampos-setup-done.path start what lampos.target wants again, on a
# lamp set up from the app: lamp-voice was back on the speaker within a second (lamp-fd08, 10 Dec).
systemctl stop $PRE-voice
# The speaker and the voice's microphone open in the formats lamp-voice asks for (24 kHz with
# 480/960-frame period and buffer: lampOS's pro-respeaker-lite dmix refused it on lamp-9e5f).
head -c 3840 /dev/zero | aplay -q -D device_speaker -t raw -f S16_LE -c 2 -r 24000 --period-size=480 --buffer-size=960 - 2>/tmp/hatv2-aplay.err \
  || fail "the speaker does not open as lamp-voice asks: $(tail -1 /tmp/hatv2-aplay.err)"
systemctl is-active -q $PRE-ears && ears_was=yes || ears_was=no   # it holds mic 1
systemctl stop $PRE-ears
for m in device_micro1 device_micro2; do
  arecord -q -D $m -f S16_LE -c 1 -r 16000 -d 1 /dev/null 2>/tmp/hatv2-arecord.err \
    || fail "the microphone $m does not open: $(tail -1 /tmp/hatv2-arecord.err)"
done
dac_level=""
if [ $VARIANT = basic ]; then   # the DAC's own level (dac.sh's pick, the AB17X's 'Headset', and what its make plays at); the lamp volume is the softvol
  if [ -n "$DAC_CTL" ]; then
    tries=0   # the AB17X can drop off USB for a second (lamp-17f0, 10 Dec)
    until amixer -q -c lamp_dac sset "$DAC_CTL" "$DAC_LEVEL"; do
      [ $((tries += 1)) -lt 20 ] || fail "the DAC's $DAC_CTL cannot be set to $DAC_LEVEL"
      sleep 0.5
    done
    # step, percent and dB: "111 [92%] [-4.50dB]". The card can have a microphone's level too
    dac_now() { amixer -c lamp_dac sget "$DAC_CTL" 2>/dev/null | grep -oE 'Playback [0-9]+ \[[0-9]+%\]( \[[-0-9.]+dB\])?' | head -1 | cut -d' ' -f2-; }
    dac_set=""; for tries in $(seq 20); do dac_set=$(dac_now); [ -z "$dac_set" ] || break; sleep 0.5; done
    [ -n "$dac_set" ] || fail "the DAC's $DAC_CTL cannot be read after $DAC_LEVEL was set"
    dac_level="$DAC_CTL $dac_set"
    # After a power-on this DAC comes back as a new card, at 100 %: its rule has to set the level again (dac.sh). Asked of the rule
    # here, from a quieter level, so that each lamp shows it. Not a FAIL yet: it was first tried on a lamp after 25 Dec.
    dac_rule="$dac_set again each time the card appears, by its rule (tried)"
    amixer -q -c lamp_dac sset "$DAC_CTL" 50%; udevadm trigger --action=change --subsystem-match=sound; udevadm settle -t 10
    for tries in $(seq 21); do [ "$(dac_now)" != "$dac_set" ] || break; sleep 0.5; done
    if [ "$(dac_now)" != "$dac_set" ]; then
      dac_rule="NOT set again by its rule: after a power-on it plays at its own level, 100 %"; amixer -q -c lamp_dac sset "$DAC_CTL" "$DAC_LEVEL"
    fi
    echo "RECORD HATV2_DAC_LEVEL=$dac_rule"
  else
    dac_level="no level of its own"
  fi
fi
# The room microphone's gain by its card's name (factory-run.sh says why), stored with the volume. It fails nobody, and a mixer that
# hangs holds nobody up. The record says how the lamp ships: also when the run could not set it before and it is set here.
gain_not=""
for c in L R; do
  timeout -k 1 3 amixer -q -c sndi2s4 cset name="ADC$c PGA Volume" 10 >/dev/null 2>&1
  timeout -k 1 3 amixer -c sndi2s4 cget name="ADC$c PGA Volume" 2>/dev/null | grep ': values=10$' >/dev/null || gain_not="$gain_not ADC$c"
done
if [ -n "$gain_not" ]; then echo "RECORD ROOM_MIC_GAIN=not set: card sndi2s4 does not take 10 for the PGA Volume of$gain_not in the lamp's setup"
elif ! grep -q '^ROOM_MIC_GAIN=10/10' /var/lib/lamp-test/factory.env 2>/dev/null; then echo "RECORD ROOM_MIC_GAIN=10/10 (set by the lamp's setup, not before)"; fi
amixer -q -c allwinnerhdmi cset name='Speaker Playback Volume' "$LAMP_VOLUME,$LAMP_VOLUME" && alsactl store \
  || fail "the lamp volume cannot be set to $LAMP_VOLUME"
[ $ears_was = yes ] && { systemctl reset-failed $PRE-ears 2>/dev/null; systemctl start $PRE-ears; }   # its start limit, 5 in 10 min
since=$(date '+%F %T')
[ $voice_was = yes ] && { systemctl reset-failed $PRE-voice 2>/dev/null; systemctl start $PRE-voice; }
sleep 30

# 4. checks
bad=""
# Who has the amp's mute: lamp-amp-auto, or from #13268 on lampOS's own speaker program (pai-voice, pai-sound), which stops that service and
# mutes the amp while it writes only silence.
amp=$(grep -E 'gpio-37 ' /sys/kernel/debug/gpio | grep -oE 'lamp-amp-auto|pai-[a-z]+' | head -1); amp_by="lamp-amp-auto on $AMP_CARDS"
parts="lamp-controls lamp-hatv2-reset"; [ $WAY = dev ] && parts="lamp-dev-privacy $parts"; [ $WAY = pai ] && parts=pai-controls
if [ $WAY = pai ] && [[ $amp == pai-* ]]; then amp_by="the amp's mute with lampOS's $amp"; else parts="$parts lamp-amp-auto"; fi
for u in $parts; do systemctl is-active -q $u || bad="$bad $u"; done
[ -z "$bad" ] || fail "not running:$bad"
[[ $amp_by != lamp-amp-auto* || $amp == lamp-amp-auto ]] || fail "line 37 (the amp's mute) is not lamp-amp-auto's"
if [ $WAY = pai ]; then   # pai-controls on v2's lines: its own start lines say which
  # journalctl -u takes the unit's own name: an alias of it finds nothing
  cl=$(journalctl -u pai-controls --since "$ctl_since" --no-pager -o cat)
  grep -q 'buttons on /dev/gpiochip1: primary line 12, reset line 5' <<<"$cl" || fail "pai-controls is not on v2's buttons (chip 1 lines 12, 5): $(grep -m1 -i buttons <<<"$cl")"
  grep -q 'privacy route on: /dev/gpiochip1 line 9' <<<"$cl" || fail "pai-controls is not on v2's slide (chip 1 line 9): $(grep -m1 -i privacy <<<"$cl")"
else
journalctl -u lamp-controls --since "$since" --no-pager -o cat | grep -qi 'reset pressed' && fail "lamp-controls reads reset presses"
fi
if [ $voice_was = yes ]; then
  systemctl is-active -q $PRE-voice || fail "$PRE-voice is not running"
  [ "$(systemctl show -p NRestarts --value $PRE-voice)" = 0 ] || fail "$PRE-voice restarted: $(journalctl -u $PRE-voice --since "$since" --no-pager -o cat | grep -iE 'ALSA|exited' | tail -1)"
fi
if [ $WAY = lampos ] || [ $WAY = pai ]; then
  privacy=$(tail -1 "$BUS/controls/state/latest" 2>/dev/null |
    jq -r '.privacy | if . == null then "" elif .fault then "fault " + (.fault|tostring) elif .muted then "closed" else "open" end' 2>/dev/null)
else
  privacy=$(cat /run/lamp-dev/privacy 2>/dev/null)
fi
[[ $privacy == open || $privacy == closed ]] || fail "the privacy slide reads '${privacy:-nothing}'"
uart="login from the next power-on (this boot has not read uart7's overlay)"
if [ -e /dev/ttyS7 ]; then
  uart_is=$(systemctl is-active serial-getty@ttyS7) uart_baud=$(stty -F /dev/ttyS7 speed 2>/dev/null)
  [ "$uart_is $uart_baud" = "active 115200" ] || fail "no login on UART7: serial-getty@ttyS7 is $uart_is, the port at ${uart_baud:-no} baud"
  uart="login on ttyS7 at 115200, header pins 8 (TX) and 10 (RX)"
fi
echo "RECORD HATV2_UART=$uart"
echo "RECORD HATV2_AUDIO=$VARIANT (asound: $ASOUND; $amp_by${dac_level:+; DAC $DAC_NAME $DAC_USBID, $dac_level})"
echo "RECORD HATV2_MICS=mic 1 (room): $MIC1; mic 2 (voice): $MIC2"
echo "RECORD HATV2_GPIOD=$GPIOD"
echo "RECORD HATV2_PRIVACY_NOW=$privacy (closed = privacy ON, slide position 2)"
if [ $WAY = pai ]; then
  echo "RECORD HATV2_PRIVACY_WAY=lampOS's own, renamed (lampOS $build: pai-controls on chip 1 line 9; profile ${PROFILE:-none, basic has no lampOS variant yet})"
elif [ $WAY = lampos ]; then
  echo "RECORD HATV2_PRIVACY_WAY=lampOS's own (lampOS $build: v2's section in the pins file; profile ${PROFILE:-none, basic has no lampOS variant yet})"
else
  echo "RECORD HATV2_PRIVACY_WAY=dev (lampOS $build is before $V2_PRIVACY_FROM_BUILD: --privacy-from; this lamp stays on its build until it is flashed again)"
fi
echo "RECORD HATV2_FAN=$fan"
if [ $WAY = pai ]; then
  # pai-controls takes its lines as "lampOS-controls" (lamp-bde1, 24 Dec)
  grep -q -E 'lampOS-controls|pai-controls' <(grep -E 'gpio-357 ' /sys/kernel/debug/gpio) || fail "BT_3 (chip 1 line 5) is not pai-controls'"
  echo "RECORD HATV2_RESET=BT_3 read by lampOS's pai-controls (chip 1 line 5; the kit's lamp-hatv2-reset is for the old names only)"
else
grep -q 'lamp-hatv2-reset' <(grep -E 'gpio-357 ' /sys/kernel/debug/gpio) || fail "BT_3 (chip 1 line 5) is not lamp-hatv2-reset's"
echo "RECORD HATV2_RESET=BT_3 held 5 s and let go (lamp-hatv2-reset; a lamp not set up resets nothing)"
fi
echo "RECORD HATV2_RING_OFF=installed (the ring goes dark as the lamp powers off; some LEDs can light again without a pull-down on the data line)"
echo "RECORD HATV2_VOLUME=$(amixer -c allwinnerhdmi cget name='Speaker Playback Volume' | sed -n 's/.*: values=\([0-9]*\).*/\1/p')"
echo "RECORD HATV2_SETUP=PASS (lampOS $(jq -r .installed.sequence /var/lib/lampos-update/state.json 2>/dev/null))"
