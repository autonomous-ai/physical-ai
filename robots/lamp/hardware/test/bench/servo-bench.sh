#!/bin/bash
# servo-bench.sh ID IP [MINUTES=25] — the servo benchmark on one test lamp (README, "Servo benchmark"): yaw, roll and head
# pitch over their whole range, shoulder and elbow as in the v2 stress, every read logged and copied to this Mac.
ID=${1:?ID}; IP=${2:?IP}; MIN=${3:-25}; D=$(cd "$(dirname "$0")" && pwd); T=$D/../tools
O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=8"
on() { "$D/sshpass" -p orangepi ssh $O orangepi@"$IP" "$@"; }
h=$(on hostname) || { echo "lamp-$ID does not answer at $IP"; exit 1; }
[ "$h" = "lamp-$ID" ] || { echo "$IP is $h, not lamp-$ID: nothing done"; exit 1; }
on 'systemctl is-active -q servo-bench factory-run && echo busy' | grep -q busy && { echo "a run is already on"; exit 1; }
for f in "$T/servo-stress.py" "$T/lamp-names.sh" "$D/remote/servo-bench.sh"; do on "cat > /home/orangepi/$(basename "$f")" < "$f" || { echo "copy failed"; exit 1; }; done
on "echo orangepi | sudo -S -p '' systemd-run --unit=servo-bench --collect /bin/bash /home/orangepi/servo-bench.sh $ID $MIN" || exit 1
last=; end=$(( $(date +%s) + MIN * 60 + 600 ))
while [ "$(date +%s)" -lt $end ]; do
  sleep 15; s=$(on 'cat /var/lib/lamp-test/servo-bench/status; tail -1 /var/lib/lamp-test/servo-stress.log' 2>/dev/null) || continue
  [ "$s" != "$last" ] && { echo "$(date +%T) $(tr '\n' ' ' <<<"$s" | cut -c1-420)"; last=$s; }
  grep -q -E '^(DONE|STOPPED)' <<<"$s" && break
done
R=~/.factory-lamp/records/lamp-$ID/servo-bench; mkdir -p "$R"
on 'cd /var/lib/lamp-test/servo-bench && tar cz "$(readlink last | xargs basename)"' | tar xz -C "$R" && echo "logs: $R/$(ls -t "$R" | head -1)"
