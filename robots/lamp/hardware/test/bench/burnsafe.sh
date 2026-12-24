# usage: burnsafe.sh ID IP — stop lampOS, burn-in; reset + off only if memory and storage PASS (heat-only fail accepted)
D=$(dirname "$0"); ID=$1; IP=$2; O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=8"
# the hostname first, before anything is copied or stopped: a wrong IP must never reach another lamp
h=$(sshpass -p orangepi ssh -n $O orangepi@$IP hostname 2>/dev/null); [ "$h" = "lamp-$ID" ] || { echo "at $IP: '${h:-no answer}', not lamp-$ID; not started"; exit 1; }
sshpass -p orangepi scp $O "$D/stoplampos.sh" "$D/../tools/lamp-names.sh" orangepi@$IP:/home/orangepi/ && s=$(sshpass -p orangepi ssh -n $O orangepi@$IP "echo orangepi | sudo -S -p '' bash /home/orangepi/stoplampos.sh $ID"); rc=$?
tail -2 <<<"$s"; [ $rc = 0 ] || { echo "NOT SAFE: lampOS was not stopped: no burn-in, left on, not reset"; exit 1; }
echo "temp before: $(sshpass -p orangepi ssh -n $O orangepi@$IP 'echo $(( $(cat /sys/class/thermal/thermal_zone0/temp)/1000 ))') C"
out=$(bash "$D/burn.sh" $ID $IP 2>&1); echo "$out" | grep -E "PASS|FAIL|STOPPED|parsed|usb" | tail -8
j=$(echo "$out" | grep '^{"verdict"' | tail -1); u=$(echo "$out" | grep -c '^usb: 4/4')
if [[ $j == *'"memory":"PASS"'* && $j == *'"storage":"PASS"'* && $u -ge 1 ]] && { [[ $j == '{"verdict":"PASS"'* ]] || [[ $j == *'"thermal":{"status":"FAIL"'* ]]; }; then
  echo "SAFE: resetting and powering off"; bash "$D/rst.sh" $ID $IP 2>&1 | tail -6
  [ "${PIPESTATUS[0]}" = 0 ] || { echo "rst.sh FAILED for lamp-$ID (above)"; exit 1; }
else echo "NOT SAFE: left on, not reset"; exit 1; fi
