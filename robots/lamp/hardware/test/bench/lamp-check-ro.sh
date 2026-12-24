#!/bin/bash
# Read-only lamp check (as root), with tools/lamp-names.sh beside it: the names lampOS goes by on this lamp.
. "$(dirname "$0")/lamp-names.sh"; [ -n "${PRE:-}" ] || { echo "no lamp-names.sh beside $0: nothing checked"; exit 1; }
echo "build: $(jq -r .installed.sequence /var/lib/lampos-update/state.json)  updater: $(readlink /opt/lampOS/update/current | cut -c1-12)  up: $(cut -d. -f1 /proc/uptime)s"
echo "usb: $(lsusb | grep -iv hub | cut -c24- | cut -d' ' -f1 | tr '\n' ' ')"
for id in 01da:5875 0d8c:0014 1a86:55d3 4c4a:4155; do lsusb | grep -q $id || echo "MISSING $id"; done
lamp_speaker   # SPK_UNIT, the unit that sets the speaker at a power-on, and SPK_DIR
echo "speaker: $(amixer -c device_cmedia sget Speaker 2>&1 | grep -o '\[[0-9]*%\]' | head -1) service $(systemctl show ${SPK_UNIT%.service} -p Result --value); drop-ins: $(ls $SPK_DIR 2>/dev/null | tr '\n' ' ')"
echo "body: $(systemctl is-active $PRE-body) lamp.env: $(test -f $ENV_FILE && echo yes || echo NO) body drop-ins: $(ls /etc/systemd/system/$PRE-body.service.d 2>/dev/null | tr '\n' ' ')"
echo "factory: $(cat /var/lib/lamp-test/factory-run.status 2>/dev/null || echo 'no record')"
grep -E "^(HEAD_PAD_LINES|CAMERA_4B|SPEAKER_LEVEL|SERVO_ACCEL_CAP|RESULT_UNSET|BUILD)=" /var/lib/lamp-test/factory.env 2>/dev/null | cut -c1-120
echo "set-up: $(test -e $SETUP_DONE && echo YES || echo no) wifi saved: $(grep -c ssid= /etc/wpa_supplicant/wpa_supplicant-wlan0.conf 2>/dev/null || echo 0)"
echo "temp: $(( $(cat /sys/class/thermal/thermal_zone0/temp)/1000 ))C"
