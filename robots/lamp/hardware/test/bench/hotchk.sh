# usage: hotchk.sh ID — opidev1 joins lamp-ID's hotspot and runs chk/'s read-only check; the lamp is left on
D=$(cd "$(dirname "$0")" && pwd)  # this bench folder
L=${TMPDIR:-/tmp}/.opidev1.lock
until mkdir "$L" 2>/dev/null; do sleep 3; done; trap 'rmdir "$L"' EXIT
ID=$1; KIT=$D/chk
O="-n -o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"; K="-o UserKnownHostsFile=$HOME/.factory-lamp/kh-force-update -o HostKeyAlias=192.168.111.176 -o StrictHostKeyChecking=accept-new -o StrictHostKeyChecking=accept-new -o ConnectTimeout=10"; J=orangepi@${OPIDEV1:-192.168.1.10}; [ -n "$OPIDEV1" ] || nc -z -G 3 192.168.1.10 22 2>/dev/null || J=orangepi@100.89.21.93  # opidev1: the wired link (the lead, 23 Dec), else Tailscale
# opidev1 is on Wi-Fi and drops out for a minute or so at a time.
for f in lamp-check.sh lamp-okoff.sh lamp-okoff-run.sh lamp-guard.sh lamp-names.sh; do
  src=$KIT/$f; case $f in lamp-guard.sh|lamp-names.sh) src=$KIT/../../tools/$f ;; esac
  sent=; for t in 1 2 3 4 5 6 7 8; do sshpass -p orangepi ssh $K $J "cat > /tmp/$f" < $src && { sent=1; break; }; sleep 15; done
  [ -n "$sent" ] || { echo "cannot reach opidev1"; exit 1; }
done
sshpass -p orangepi ssh -n $K $J "echo orangepi | sudo -S -p '' sh -c 'rm -f /tmp/lamp-okoff.log; systemd-run --unit=lamp-chk-$ID --collect /bin/bash /tmp/lamp-okoff-run.sh $ID'" >/dev/null 2>&1
sleep 20; for i in $(seq 40); do r=$(sshpass -p orangepi ssh -n $K -o ConnectTimeout=5 $J "grep -q '== back' /tmp/lamp-okoff.log && cat /tmp/lamp-okoff.log" 2>/dev/null) && [ -n "$r" ] && break; sleep 6; done
echo "${r:-opidev1 not back yet}"
