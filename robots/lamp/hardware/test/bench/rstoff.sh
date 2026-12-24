# usage: rstoff.sh ID IP — factory reset over the office Wi-Fi, then opidev1 checks it over its hotspot and powers it off
L=${TMPDIR:-/tmp}/.opidev1.lock
until mkdir "$L" 2>/dev/null; do sleep 3; done; trap 'rmdir "$L"' EXIT
ID=$1; D=$(cd "$(dirname "$0")" && pwd); KIT=$D/off
O="-n -o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"; K="-o UserKnownHostsFile=$HOME/.factory-lamp/kh-force-update -o HostKeyAlias=192.168.111.176 -o StrictHostKeyChecking=accept-new -o StrictHostKeyChecking=accept-new -o ConnectTimeout=10"; J=orangepi@${OPIDEV1:-192.168.1.10}; [ -n "$OPIDEV1" ] || nc -z -G 3 192.168.1.10 22 2>/dev/null || J=orangepi@100.89.21.93  # opidev1: the wired link (the lead, 23 Dec), else Tailscale
# opidev1 is on Wi-Fi and drops out for a minute or so at a time.
# lamp-check.sh from chk/ (the kit's copy with lamp-body held off by a hold file while the servos are read)
for f in lamp-check.sh lamp-okoff.sh lamp-okoff-run.sh lamp-guard.sh lamp-names.sh; do
  src=$KIT/$f; case $f in lamp-check.sh) src=$D/chk/$f ;; lamp-guard.sh|lamp-names.sh) src=$D/../tools/$f ;; esac
  sent=; for t in 1 2 3 4 5 6 7 8; do sshpass -p orangepi ssh $K $J "cat > /tmp/$f" < $src && { sent=1; break; }; sleep 15; done
  [ -n "$sent" ] || { echo "cannot reach opidev1"; exit 1; }
done
seen=; for i in $(seq 25); do
  sshpass -p orangepi ssh -n $K $J 'P(){ echo orangepi | sudo -S -p "" "$@"; }; P wpa_cli -i wlan0 scan >/dev/null; sleep 7; P wpa_cli -i wlan0 scan_results' 2>/dev/null | grep -q "lamp-$ID\$" && { seen=1; break; }; sleep 3
done
[ -n "$seen" ] || { echo "no lamp-$ID hotspot after the reset"; exit 1; }
echo "lamp-$ID hotspot up"
sshpass -p orangepi ssh -n $K $J "echo orangepi | sudo -S -p '' sh -c 'rm -f /tmp/lamp-okoff.log; systemd-run --unit=lamp-okoff-$ID --collect /bin/bash /tmp/lamp-okoff-run.sh $ID'" >/dev/null 2>&1
sleep 20; for i in $(seq 40); do r=$(sshpass -p orangepi ssh -n $K -o ConnectTimeout=5 $J "grep -q '== back' /tmp/lamp-okoff.log && cat /tmp/lamp-okoff.log" 2>/dev/null) && [ -n "$r" ] && break; sleep 6; done
echo "${r:-opidev1 not back yet}"
# a lamp not reached, one whose check said NOT, or one still answering is a failure, never a quiet exit 0
grep -q '^VERDICT: ' <<<"$r" && ! grep -q '^VERDICT: NOT' <<<"$r" && grep -q "^lamp-$ID: off" <<<"$r" ||
  { echo "rstoff: lamp-$ID NOT checked and powered off"; exit 1; }
