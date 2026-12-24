# usage: run-look.sh ID IP — how lamp-ID's factory run stands, on one line: "on|<its status>" while its unit runs, "off|<its last status>"
# when it does not, nothing when the lamp does not answer. The status alone does not say it: a run that was stopped, or whose
# lamp lost its power, leaves its last RUNNING behind for good, and a launcher that waited for the next one waited for ever.
# run-look.sh ID IP held — says that the lamp's updates are held, when they are. The hold outlives the run, however that ended, and
# every power-on, and nothing else says so to who keeps the lamp in use.
O="-n -o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"
if [ "$3" = held ]; then
  h=$(sshpass -p orangepi ssh $O orangepi@$2 'echo orangepi | sudo -S -p "" bash /home/orangepi/lamp-updates.sh state' 2>/dev/null)
  [ "$h" != held ] || echo "lamp-$1's updates are held until a factory reset. Kept in use without one, it needs: sudo bash /home/orangepi/lamp-updates.sh free, then off and on"
  exit 0
fi
sshpass -p orangepi ssh $O orangepi@$2 '[ "$(hostname)" = lamp-'$1' ] || exit; systemctl is-active -q factory-run && s=on || s=off; echo "$s|$(echo orangepi | sudo -S -p "" cat /var/lib/lamp-test/factory-run.status 2>/dev/null | head -1)"' 2>/dev/null
