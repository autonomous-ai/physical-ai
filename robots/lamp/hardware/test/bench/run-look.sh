# usage: run-look.sh ID IP — how lamp-ID's factory run stands, on one line: "on|<its status>" while its unit runs, "off|<its last status>"
# when it does not, nothing when the lamp does not answer. The status alone does not say it: a run that was stopped, or whose
# lamp lost its power, leaves its last RUNNING behind for good, and a launcher that waited for the next one waited for ever.
O="-n -o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"
sshpass -p orangepi ssh $O orangepi@$2 '[ "$(hostname)" = lamp-'$1' ] || exit; systemctl is-active -q factory-run && s=on || s=off; echo "$s|$(echo orangepi | sudo -S -p "" cat /var/lib/lamp-test/factory-run.status 2>/dev/null | head -1)"' 2>/dev/null
