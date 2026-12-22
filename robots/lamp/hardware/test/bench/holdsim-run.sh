# usage: holdsim-run.sh ID IP — wait for the factory result, then the hold simulation
D=$(cd "$(dirname "$0")" && pwd)  # this bench folder
ID=$1; IP=$2; O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=8"; H=orangepi@$IP
P(){ sshpass -p orangepi ssh -n $O $H "echo orangepi | sudo -S -p '' sh -c '$1'" 2>/dev/null; }
host(){ h=$(sshpass -p orangepi ssh -n $O $H hostname 2>/dev/null); [ "$h" = "lamp-$ID" ] || { echo "at $IP: '${h:-no answer}', not lamp-$ID"; exit 1; }; }
host
last=
while :; do s=$(P "cat /var/lib/lamp-test/factory-run.status"); [ -n "$s" ] && [ "$s" != "$last" ] && { echo "$(date +%T) $s"; last=$s; }; case "$s" in PASS*|FAIL*) break;; esac; sleep 10; done
P "grep -E \"^(SERVO_STRESS|FACTORY_4H|RESULT_UNSET)\" /var/lib/lamp-test/factory.env"
case "$s" in PASS*) ;; *) echo "factory not PASS: no hold simulation"; exit 1;; esac
host  # again before anything is written: the factory run takes a while
echo "$(date +%T) letting the stress-test heat settle: 2 min"; sleep 120
sshpass -p orangepi scp -q $O $D/hold-sim.py $H:/tmp/hold-sim.py || { echo "hold-sim.py not copied"; exit 1; }
# The runner on the lamp. lamp-body is held off by a drop-in whose condition is a hold file (a runtime
# mask does not keep it stopped on these lamps), then the simulation runs, then the hold is taken
# away and lamp-body started again.
sshpass -p orangepi ssh $O $H 'cat > /tmp/hold-sim-run.sh' <<'R' || { echo "the runner not copied"; exit 1; }
BH=/run/systemd/system/lamp-body.service.d/zz-bench-hold.conf; BF=/run/lamp-test/hold-body
free_body(){ rm -f "$BH" "$BF"; rmdir "${BH%/*}" 2>/dev/null; systemctl daemon-reload; }
mkdir -p "${BH%/*}" "${BF%/*}" && : >"$BF" && printf '[Unit]\nConditionPathExists=!%s\n' "$BF" >"$BH" &&
  systemctl daemon-reload && systemctl show -p DropInPaths --value lamp-body | grep -q zz-bench-hold ||
  { free_body; echo "lamp-body could not be held off: no hold simulation" >>/var/tmp/hold-sim.log; exit 1; }
systemctl stop lamp-body
python3 /var/tmp/hold-sim.py "$1" 90 62
free_body; systemctl reset-failed lamp-body; systemctl start lamp-body
R
P "cp /tmp/hold-sim.py /tmp/hold-sim-run.sh /var/tmp/; : > /var/tmp/hold-sim.log; systemctl reset-failed hold-sim 2>/dev/null; systemd-run --unit=hold-sim --collect /bin/bash /var/tmp/hold-sim-run.sh $ID"
n=0
while :; do
  out=$(P "cat /var/tmp/hold-sim.log"); new=$(echo "$out" | tail -n +$((n+1))); [ -n "$new" ] && echo "$new"; n=$(echo "$out" | grep -c .)
  P "systemctl is-active -q hold-sim" || break
  sleep 20
done
echo "body: $(P "systemctl is-active lamp-body")"
