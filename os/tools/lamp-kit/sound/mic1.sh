# mic1.sh on MINUTES | off : pai-ears says mic1/audio on the bus (a setting under /run; the lamp takes it back by itself after MINUTES)
S=~/lamp-tools/dbda-ssh.sh; OFF='rm -f /run/systemd/system/pai-ears.service.d/zz-pipe-own.conf; systemctl daemon-reload; systemctl restart pai-ears'
case $1 in
on) $S "sudo -n sh -c 'systemctl stop zz-pipe-pm-guard.timer 2>/dev/null; systemd-run -q --unit=zz-pipe-pm-guard --on-active=$(($2*60)) sh -c \"$OFF\" && mkdir -p /run/systemd/system/pai-ears.service.d && printf \"[Service]\nEnvironment=PAI_BUS_AUDIO=on\n\" > /run/systemd/system/pai-ears.service.d/zz-pipe-own.conf && systemctl daemon-reload && systemctl restart pai-ears && sleep 3 && systemctl is-active pai-ears; timeout 4 /opt/pai-brain-trial/bin/pai-bus topics | grep -E \"^mic[12]/audio\"'";;
off) $S "sudo -n sh -c '$OFF; systemctl stop zz-pipe-pm-guard.timer; sleep 3; systemctl is-active pai-ears; systemctl show -p Environment --value pai-ears | grep -c PAI_BUS_AUDIO=on'";;
esac
