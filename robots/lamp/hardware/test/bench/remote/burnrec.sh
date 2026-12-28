#!/bin/bash
# burnrec.sh ID — run on a lamp (bash -s -- ID): note burn-in in factory.env, send it to the API, print one line
ID=$1; P(){ echo orangepi | sudo -S -p "" "$@"; }
[ "$(hostname)" = "lamp-$ID" ] || { echo "BURNREC|none|wrong host $(hostname)"; exit 0; }
J=/var/lib/autonomous/burn-in.json; E=/var/lib/lamp-test/factory.env
P test -s $J || { echo "BURNREC|none"; exit 0; }
v=$(P jq -r '.verdict' $J); m=$(P jq -r '.memory.status' $J); mm=$(P jq -r '.memory.mismatches // 0' $J)
s=$(P jq -r '.storage.status' $J); t=$(P jq -r '.thermal.status' $J); pk=$(P jq -r '.thermal.peak_c' $J)
kind=other
if [ "$v" = PASS ]; then kind=pass
elif [ "$t" = FAIL ] && [ "$s" = PASS ] && { [ "$m" = PASS ] || [ "$m" = STOPPED ]; } && [ "$mm" = 0 ]; then kind=heat; fi
P bash /home/orangepi/factory-run.sh note "$ID" "BURN_IN=$v" "BURN_IN_PEAK_C=$pk" "BURN_IN_DETAIL=memory $m ($mm), storage $s, thermal $t" >/dev/null 2>&1
g(){ P grep -m1 "^$1=" $E | cut -d= -f2-; }
P jq -c --arg w "$(g MAC_WLAN0)" --arg e "$(g MAC_END0)" --arg b "$(g BUILD)" '{MAC_WLAN0:$w, MAC_END0:$e, BUILD:$b, mode:"quick", verdict, memory:.memory.status, mismatches:.memory.mismatches, storage:.storage.status, thermal}' $J > /tmp/bi.json
ov=pass; [ "$v" = PASS ] || ov=fail
# its own start and end (started_at from 28 Dec on; before that only its end is known)
t1=$(P jq -r '.finished_at // empty' $J); t1=$(date -d "${t1:-now}" +%s); t0=$(P jq -r '.started_at // empty' $J); t0=$(date -d "${t0:-@$t1}" +%s)
sent=$(P env DEVICE_TESTS_BUILD="$(g BUILD)" DEVICE_TESTS_ENDED=$t1 bash /tmp/dt.sh check burn-in $ov /tmp/bi.json $t0 2>&1 | tail -1 | cut -c1-60)
echo "BURNREC|$kind|$v|$pk|$m|$s|$t|$sent"
