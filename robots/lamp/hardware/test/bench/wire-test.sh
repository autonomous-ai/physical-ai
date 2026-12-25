#!/bin/bash
# wire-test.sh ID IP [quick] — looks for a loose servo wire on one lamp, from this Mac: one servo at a time, slow and at the
# test's speed (procedures/servo-wire-test.md). About 10 min, 12 with a loose wire, "quick" 4. The lamp folded, hands off, 40 cm free around it.
# Logs: ~/.factory-lamp/records/lamp-ID/wire-test/. Afterwards the arm is folded with torque off, and the lamp's own body,
# voice, controls and updates stay off until the next boot.
ID=${1:?ID}; IP=${2:?IP}; HOW=${3:-full}; D=$(cd "$(dirname "$0")" && pwd); T=$D/../tools
O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=8"
on() { "$D/sshpass" -p orangepi ssh $O orangepi@"$IP" "$@"; }
h=$(on hostname) || { echo "lamp-$ID does not answer at $IP"; exit 1; }
[ "$h" = "lamp-$ID" ] || { echo "$IP is $h, not lamp-$ID: nothing done"; exit 1; }
u=$(on 'for u in wire-test servo-bench servo-bench-loop factory-run lamp-burn-in; do systemctl is-active -q $u && echo $u; done'); [ -z "$u" ] || { echo "lamp-$ID: $(echo $u) is on already, nothing started"; exit 1; }
for f in "$T/wire-slow.py" "$D/remote/bench-hold.sh" "$D/remote/wire-test.sh"; do on "cat > /home/orangepi/$(basename "$f")" < "$f" || { echo "copy failed"; exit 1; }; done
on "echo orangepi | sudo -S -p '' systemd-run --unit=wire-test --collect /bin/bash /home/orangepi/wire-test.sh $ID $HOW" || exit 1
B=/var/lib/lamp-test/wire-test; R=~/.factory-lamp/records/lamp-$ID/wire-test; mkdir -p "$R"; n=0; end=$(($(date +%s) + 2400)); sleep 4
while [ "$(date +%s)" -lt $end ]; do
  s=$(on "cat $B/last/test.log; echo; cat $B/status" 2>/dev/null) || { sleep 10; continue; }
  k=$(wc -l <<<"$s"); [ "$k" -gt $((n + 2)) ] && { tail -n +$((n + 1)) <<<"$s" | sed '$d' | sed '$d' | cut -c1-260; n=$((k - 2)); }
  st=$(tail -1 <<<"$s"); [ "$st" = RUNNING ] || break; sleep 8
done
on "cd $B && tar cz \"\$(basename \"\$(readlink last)\")\"" | tar xz -C "$R" && L=$R/$(ls -t "$R" | head -1)
echo; awk -F, 'BEGIN {split("base yaw,shoulder,elbow,wrist roll,head pitch",N,","); printf "%-24s %14s %8s   %s\n","servo moving alone","degrees a s","drops","where"}
  NR>1 {split($7,a," "); w=""; for (i in a) w=w (w?", ":"") a[i] "°"; printf "%-24s %14.0f %8s   %s\n", N[$1] " (" $1 ")", $2*360/4096, ($4+$6) "/" ($3+$5), w}' "$L/result.csv"
echo; echo "$st"; echo "logs: $L"; bash "$D/save.sh" "$ID" "$IP"
