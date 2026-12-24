# usage: offhot.sh ID — opidev1 joins lamp-ID hotspot and powers it off, unless ../tools/lamp-guard.sh says what stands in the way
S=$(cd "$(dirname "$0")" && pwd); L=${TMPDIR:-/tmp}/.opidev1.lock
until mkdir "$L" 2>/dev/null; do sleep 3; done; trap 'rmdir "$L"' EXIT
ID=$1; K="-o UserKnownHostsFile=$HOME/.factory-lamp/kh-force-update -o HostKeyAlias=192.168.111.176 -o StrictHostKeyChecking=accept-new -o ConnectTimeout=10"; J=orangepi@${OPIDEV1:-192.168.1.10}; [ -n "$OPIDEV1" ] || nc -z -G 3 192.168.1.10 22 2>/dev/null || J=orangepi@100.89.21.93  # opidev1: the wired link (the lead, 23 Dec), else Tailscale
for f in cam/lamp-off-run.sh cam/offnow.sh ../tools/lamp-guard.sh ../tools/lamp-names.sh; do sshpass -p orangepi ssh $K $J "cat > /tmp/${f##*/}" < $S/$f || { echo "cannot reach opidev1"; exit 1; }; done
sshpass -p orangepi ssh -n $K $J "rm -f /tmp/cam-$ID.jpg; echo orangepi | sudo -S -p '' sh -c 'rm -f /tmp/lamp-off.log; systemd-run --unit=lamp-off-$ID --collect /bin/bash /tmp/lamp-off-run.sh $ID'" >/dev/null 2>&1
sleep 20; for i in $(seq 40); do r=$(sshpass -p orangepi ssh -n $K -o ConnectTimeout=5 $J "grep -q '== back' /tmp/lamp-off.log && cat /tmp/lamp-off.log" 2>/dev/null) && [ -n "$r" ] && break; sleep 6; done
echo "${r:-opidev1 not back yet}"
! grep -q 'NOT powered off' <<<"$r"
