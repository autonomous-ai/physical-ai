#!/bin/bash
# Read-only lamp check (as root), with tools/lamp-names.sh beside it: the names lampOS goes by on this lamp.
. "$(dirname "$0")/lamp-names.sh"; [ -n "${PRE:-}" ] || { echo "no lamp-names.sh beside $0: nothing checked"; exit 1; }
echo "build: $(jq -r .installed.sequence /var/lib/lampos-update/state.json)  updater: $(readlink /opt/lampOS/update/current | cut -c1-12)  up: $(cut -d. -f1 /proc/uptime)s"
echo "usb: $(lsusb | grep -iv hub | cut -c24- | cut -d' ' -f1 | tr '\n' ' ')"
U="01da:5875 0d8c:0014 1a86:55d3 4c4a:4155"; grep -q '^HAT=v2' /var/lib/lamp-test/factory.env 2>/dev/null &&   # v2: the sound parts its run found
  U="01da:5875 1a86:55d3 $(grep -E '^(HAT_V2_AUDIO|HATV2_MICS)=' /var/lib/lamp-test/factory.env | grep -o -E '\b[0-9a-f]{4}:[0-9a-f]{4}\b' | sort -u | tr '\n' ' ')"
for id in $U; do lsusb | grep -q $id || echo "MISSING $id"; done
lamp_speaker   # SPK_UNIT, the unit that sets the speaker at a power-on, and SPK_DIR
echo "speaker: $(amixer -c device_cmedia sget Speaker 2>&1 | grep -o '\[[0-9]*%\]' | head -1) service $(systemctl show ${SPK_UNIT%.service} -p Result --value); drop-ins: $(ls $SPK_DIR 2>/dev/null | tr '\n' ' ')"
echo "body: $(systemctl is-active $PRE-body) lamp.env: $(test -f $ENV_FILE && echo yes || echo NO) body drop-ins: $(ls /etc/systemd/system/$PRE-body.service.d 2>/dev/null | tr '\n' ' ')"
echo "factory: $(cat /var/lib/lamp-test/factory-run.status 2>/dev/null || echo 'no record')"
grep -E "^(HEAD_PAD_LINES|CAMERA_4B|SPEAKER_LEVEL|SERVO_ACCEL_CAP|RESULT_UNSET|BUILD)=" /var/lib/lamp-test/factory.env 2>/dev/null | cut -c1-120
echo "set-up: $(test -e $SETUP_DONE && echo YES || echo no) wifi saved: $(grep -c ssid= /etc/wpa_supplicant/wpa_supplicant-wlan0.conf 2>/dev/null || echo 0)"
echo "temp: $(( $(cat /sys/class/thermal/thermal_zone0/temp)/1000 ))C"
# lamp-body held off while the servos are read: a runtime mask does not keep it stopped on these
# lamps (its unit is in /etc), a drop-in whose condition is a hold file does; the file goes after.
# The drop-in stays, till the next boot empties /run: a reload to be rid of it has systemd start
# every stopped part of a set-up lamp, lamp-body too, with the arm in someone's hands
BH=/run/systemd/system/$PRE-body.service.d/zz-bench-hold.conf; BF=/run/lamp-test/hold-body
had=; [ -e "$BF" ] && had=1   # a benchmark's or the wire test's, for hands on the arm: not this check's to take away
free_body(){ [ -n "$had" ] || rm -f "$BF"; }
if [ ! -e /dev/ttyACM0 ]; then echo "NO /dev/ttyACM0"
elif ! { mkdir -p "${BH%/*}" "${BF%/*}" && : >"$BF" && printf '[Unit]\nConditionPathExists=!%s\n' "$BF" >"$BH" &&
         systemctl daemon-reload && systemctl show -p DropInPaths --value $PRE-body | grep -q zz-bench-hold; }; then
  free_body; echo "servos NOT read: $PRE-body could not be held off"
else body_was=$(systemctl is-active $PRE-body); systemctl stop $PRE-body 2>/dev/null; python3 - <<'P'
import os, select, termios, time
fd=os.open("/dev/ttyACM0",os.O_RDWR|os.O_NOCTTY); t=termios.tcgetattr(fd); t[0]=0;t[1]=0;t[2]=termios.CS8|termios.CREAD|termios.CLOCAL;t[3]=0;t[4]=t[5]=termios.B1000000; termios.tcsetattr(fd,termios.TCSANOW,t)
def x(i,a,n):
    p=[0xFF,0xFF,i,4,2,a,n]; p.append((~sum(p[2:]))&0xFF); termios.tcflush(fd,termios.TCIOFLUSH); os.write(fd,bytes(p)); b=b""; e=time.time()+0.1
    while len(b)<6+n and time.time()<e:
        if select.select([fd],[],[],0.02)[0]: b+=os.read(fd,64)
    k=b.find(b"\xff\xff")
    if k<0 or len(b)<k+6+n: return None
    d=b[k+5:k+5+n]; return d[0]|(d[1]<<8) if n==2 else d[0]
for i in range(1,6):
    o=x(i,31,2); o=None if o is None else (-(o&0x7ff) if o&0x800 else o)
    print(f"servo {i}: pos {x(i,56,2)} offset {o} limits {x(i,9,2)}-{x(i,11,2)}")
P
# lamp-body back only if it ran before: a factory run leaves it stopped with torque off
free_body; [ "$body_was" = active ] && systemctl start $PRE-body 2>/dev/null; fi
