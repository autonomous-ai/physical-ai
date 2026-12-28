#!/bin/bash
# senrec.sh ID — run on a lamp (bash -s -- ID) after /tmp/sen63c-check.py is copied: check the
# SEN63C, note it in factory.env, send it to the API, print one line SENREC|PASS, FAIL or NONE|text|sent
# NONE: no air sensor on the I2C bus at all, a normal lamp, as most are (the lead's standing order, 9 Dec). Noted (SEN63C_NOTE)
# and sent as partial, never as a pass. A sensor that answered and then gives nothing, or a wrong value, stays a FAIL, and so
# does the silence of one that passed on this lamp before (SEN63C_SEEN): that one is fitted.
ID=$1; P(){ echo orangepi | sudo -S -p "" "$@"; }
[ "$(hostname)" = "lamp-$ID" ] || { echo "SENREC|FAIL|wrong host $(hostname)|"; exit 0; }
E=/var/lib/lamp-test/factory.env
t0=$(date +%s); out=$(P python3 /tmp/sen63c-check.py 2>&1); rc=$?; t1=$(date +%s)
line=$(sed -n 's/^RECORD SEN63C=//p' <<<"$out" | tail -1); [ -n "$line" ] || line="FAIL check crashed: $(tail -1 <<<"$out" | cut -c1-120)"
g(){ P grep -m1 "^$1=" $E | cut -d= -f2-; }
seen=$(g SEN63C_SEEN); [[ $(g SEN63C) != PASS* ]] || { seen=yes; P bash /home/orangepi/factory-run.sh note "$ID" "SEN63C_SEEN=yes, it passed on this lamp before" >/dev/null 2>&1; }
P bash /home/orangepi/factory-run.sh note "$ID" "SEN63C=$line" >/dev/null 2>&1
P sed -i '/^SEN63C_NOTE=/d' $E 2>/dev/null
v=${line%% *}; ov=pass; [ "$v" = PASS ] && [ $rc = 0 ] || { ov=fail; v=FAIL; }
# lamp-air's and pai-air's words for one that never answered (watch.rs, NOT_FITTED in its health, ABSENT in its log), or the direct
# read's: the bus says that nobody is there
none='not fitted: no air sensor has answered since start|no air sensor answers on I2C bus [0-9]+|no answer at 0x6B on I2C bus [0-9]+: \[Errno (6|22|121)\]'
if [ $v = FAIL ] && [[ $line =~ $none ]] && [ -n "$seen" ]; then
  line="FAIL it passed on this lamp before, and now: ${line#* }"
elif [ $v = FAIL ] && [[ $line =~ $none ]]; then
  v=NONE; ov=partial; line="NONE no air sensor on the I2C bus: a normal lamp, by the lead's standing order of 9 Dec"
  P bash /home/orangepi/factory-run.sh note "$ID" "SEN63C_NOTE=${line#NONE }" >/dev/null 2>&1
fi
jq -nc --arg w "$(g MAC_WLAN0)" --arg e "$(g MAC_END0)" --arg b "$(g BUILD)" --arg r "$line" '{MAC_WLAN0:$w, MAC_END0:$e, BUILD:$b, result:$r}' > /tmp/sen.json
sent=$(P env DEVICE_TESTS_BUILD="$(g BUILD)" DEVICE_TESTS_ENDED=$t1 bash /tmp/dt.sh check sen63c $ov /tmp/sen.json $t0 2>&1 | tail -1 | cut -c1-60)
echo "SENREC|$v|${line#* }|$sent"
