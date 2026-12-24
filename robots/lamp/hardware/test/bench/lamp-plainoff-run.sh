#!/bin/bash
# On opidev1, with ../tools/lamp-guard.sh and lamp-names.sh beside it in /tmp: power off without the hotspot check, but never past what lamp-guard.sh refuses
exec >/tmp/lamp-plainoff.log 2>&1
KH=/tmp/lamp-off-kh; L="orangepi@192.168.100.1"; O="-o UserKnownHostsFile=$KH -o StrictHostKeyChecking=accept-new -o ConnectTimeout=8"
for id in "$@"; do
  echo "== lamp-$id $(date +%T)"; rm -f $KH
  wpa_cli -i wlan0 remove_network all >/dev/null; n=$(wpa_cli -i wlan0 add_network | tail -1)
  wpa_cli -i wlan0 set_network $n ssid "\"lamp-$id\"" >/dev/null; wpa_cli -i wlan0 set_network $n key_mgmt NONE >/dev/null; wpa_cli -i wlan0 select_network $n >/dev/null
  ok=""; for i in $(seq 40); do timeout 2 bash -c '</dev/tcp/192.168.100.1/22' 2>/dev/null && { ok=1; break; }; sleep 2; done
  [ -n "$ok" ] || { echo "lamp-$id: no ssh on 192.168.100.1"; continue; }
  h=$(sshpass -p orangepi ssh $O $L hostname 2>/dev/null)
  [ "$h" = "lamp-$id" ] || { echo "lamp-$id: hostname is '$h', skipped"; continue; }
  sshpass -p orangepi scp -q $O /tmp/lamp-guard.sh /tmp/lamp-names.sh $L:/tmp/ || { echo "lamp-$id: NOT powered off: lamp-guard.sh and lamp-names.sh could not be sent"; continue; }
  sshpass -p orangepi ssh $O $L 'echo orangepi | sudo -S -p "" bash -c "cat /var/lib/lamp-test/factory-run.status; . /tmp/lamp-names.sh; test -e \$SETUP_DONE && echo SETUP-DONE; bash /tmp/lamp-guard.sh state && systemctl poweroff || echo NOT powered off"'
  for i in $(seq 20); do timeout 2 bash -c '</dev/tcp/192.168.100.1/22' 2>/dev/null || break; sleep 2; done
  timeout 2 bash -c '</dev/tcp/192.168.100.1/22' 2>/dev/null && echo "lamp-$id: still answering" || echo "lamp-$id: off"
done
wpa_cli -i wlan0 reconfigure >/dev/null
for i in $(seq 30); do wpa_cli -i wlan0 status | grep -q "ssid=Autonomous" && ip -4 a show wlan0 | grep -q "inet 192.168.111" && break; sleep 2; done
echo "== back: $(wpa_cli -i wlan0 status | grep ^ssid) $(date +%T)"
