# usage: rst-park.sh ID IP — the lead's "reset and turn it off" for a lamp whose factory record is not PASS:
# the SEN63C gate (sengate.sh, as every reset: a failed SEN63C is not reset), a note in factory.env,
# factory reset, then rstoff-park (hotspot check, power off)
D=$(dirname "$0"); ID=$1; IP=$2; O="-n -o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"; H=orangepi@$IP
bash "$D/sengate.sh" $ID $IP || { echo "VERDICT: SEN63C FAIL, not reset"; exit 1; }
note(){ sshpass -p orangepi ssh $O $H 'P(){ echo orangepi | sudo -S -p "" "$@"; }; h=$(hostname); [ "$h" = lamp-'$ID' ] || { echo "wrong host $h"; exit 1; }; P bash /home/orangepi/factory-run.sh note '$ID' "RESET_OFF=$(date "+%F %T") '"$1"'" >/dev/null 2>&1; P grep -E "^RESULT_UNSET=" /var/lib/lamp-test/factory.env | cut -c1-120' 2>&1 | tail -1; }
note "reset and powered off on the lead order; factory record left as is"
bash "$D/reset-lamp.sh" $ID $IP any || { note "ordered by the lead, NOT done: the reset was refused"; exit 1; }
bash "$D/rstoff-park.sh" $ID $IP </dev/null || { echo "VERDICT: lamp-$ID reset, but its hotspot check or power-off FAILED (above). The reset is done: only rstoff-park.sh $ID $IP again"; exit 1; }
