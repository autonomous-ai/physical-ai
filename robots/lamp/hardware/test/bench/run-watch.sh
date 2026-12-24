# usage: run-watch.sh ID IP — says each new status of lamp-ID's factory run, until its PASS or FAIL; exit 1 when the run is gone
# without either (the plug pulled, or systemctl stop), or still not done after 90 min. However it ends, that its updates are held
D=$(cd "$(dirname "$0")" && pwd); last=; off=0; dark=0; end=$(( $(date +%s) + 5400 ))
while [ "$(date +%s)" -lt $end ]; do
  s=$(bash "$D/run-look.sh" "$1" "$2"); u=${s%%|*}; s=${s#*|}
  [ -n "$s" ] && [ "$s" != "$last" ] && { echo "$(date +%T) $s"; last=$s; }
  case $s in PASS*|FAIL*) bash "$D/run-look.sh" "$1" "$2" held; exit 0 ;; esac
  case $u in
    on) off=0; dark=0 ;;
    off) off=$((off + 1)); [ $off -lt 3 ] || { echo "STOPPED: lamp-$1's factory run is gone, its last word: ${s:-none} (the plug pulled, or a stop)"; bash "$D/run-look.sh" "$1" "$2" held; exit 1; } ;;
    *) dark=$((dark + 1)); [ $((dark % 20)) != 0 ] || echo "$(date +%T) lamp-$1 does not answer at $2" ;;
  esac
  sleep 4
done
echo "STOPPED: lamp-$1's factory run is not done after 90 min, its last word: ${last:-none}"; bash "$D/run-look.sh" "$1" "$2" held; exit 1
