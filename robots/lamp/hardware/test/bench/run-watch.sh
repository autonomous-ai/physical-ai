# usage: run-watch.sh ID IP — says each new status of lamp-ID's factory run, until its PASS or FAIL, and then that its updates are
# held; exit 1 when the run is gone without either (the plug pulled, or systemctl stop), or still not done after 90 min
D=$(cd "$(dirname "$0")" && pwd); last=; off=0; dark=0; end=$(( $(date +%s) + 5400 ))
while [ "$(date +%s)" -lt $end ]; do
  s=$(bash "$D/run-look.sh" "$1" "$2"); u=${s%%|*}; s=${s#*|}
  [ -n "$s" ] && [ "$s" != "$last" ] && { echo "$(date +%T) $s"; last=$s; }
  case $s in PASS*|FAIL*)
    # The hold outlives the run and every power-on, and nothing else says so to who keeps the lamp in use.
    h=$(sshpass -p orangepi ssh -n -o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6 orangepi@$2 'echo orangepi | sudo -S -p "" bash /home/orangepi/lamp-updates.sh state' 2>/dev/null)
    [ "$h" != held ] || echo "lamp-$1's updates are held until a factory reset. Kept in use without one, it needs: sudo bash /home/orangepi/lamp-updates.sh free, then off and on"
    exit 0 ;;
  esac
  case $u in
    on) off=0; dark=0 ;;
    off) off=$((off + 1)); [ $off -lt 3 ] || { echo "STOPPED: lamp-$1's factory run is gone, its last word: ${s:-none} (the plug pulled, or a stop)"; exit 1; } ;;
    *) dark=$((dark + 1)); [ $((dark % 20)) != 0 ] || echo "$(date +%T) lamp-$1 does not answer at $2" ;;
  esac
  sleep 4
done
echo "STOPPED: lamp-$1's factory run is not done after 90 min, its last word: ${last:-none}"; exit 1
