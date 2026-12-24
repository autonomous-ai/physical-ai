# usage: sengate.sh ID IP — SEN63C check before every reset (kyle-aus, 3 Dec: "check sen63c everytime");
# notes SEN63C in factory.env and sends it to the API; exit 1 (no reset) when it fails. A lamp without one is a normal lamp
# (remote/senrec.sh, NONE): said, noted, and it goes on
D=$(cd "$(dirname "$0")" && pwd); ID=$1; IP=$2
T=${KIT_TOOLS:-$D/../tools}
O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"; H=orangepi@$IP
# the hostname first, before the check or the key is copied: a wrong IP must never reach another lamp
h=$(sshpass -p orangepi ssh -n $O $H hostname 2>/dev/null); [ "$h" = "lamp-$ID" ] || { echo "SEN63C $ID: at $IP: '${h:-no answer}', not lamp-$ID"; exit 1; }
sshpass -p orangepi scp -q $O $T/sen63c-check.py $T/lamp-names.sh $H:/tmp/ && sshpass -p orangepi scp -q $O $T/device-tests.sh $H:/tmp/dt.sh || { echo "SEN63C $ID: cannot copy the check to $IP"; exit 1; }
if [ -f $HOME/.factory-lamp/device-tests.key ]; then
  sshpass -p orangepi scp -q $O $HOME/.factory-lamp/device-tests.key $H:/dev/shm/dtk &&
  sshpass -p orangepi ssh -n $O $H 'echo orangepi | sudo -S -p "" sh -c "mkdir -p /run/lamp-test && chmod 700 /run/lamp-test && mv /dev/shm/dtk /run/lamp-test/device-tests.key && chmod 600 /run/lamp-test/device-tests.key"'
fi
r=$(sshpass -p orangepi ssh $O $H "bash -s -- $ID" < $D/remote/senrec.sh 2>/dev/null | grep '^SENREC|' | tail -1)
IFS='|' read -r _ v text sent <<<"$r"
echo "SEN63C $ID: ${v:-no result} $text; $sent"
[ "$v" = PASS ] || [ "$v" = NONE ]
