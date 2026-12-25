# on the lamp: the three topics with the time each message was read here, and every 10 minutes what the bus could not deliver
B=/opt/pai-brain-trial/bin/pai-bus; END=$(date -d "2026-12-26 09:20:00" +%s)
for t in name/heard stop/heard controls/touch; do
  sudo -n timeout $((END-$(date +%s))) $B tap $t --name count100 2>&1 | python3 -I -u -c 'import sys,time
for l in iter(sys.stdin.readline,""): print("MSG",sys.argv[1],"%.4f"%time.time(),l.rstrip(),flush=True)' $t &
done
while [ $(date +%s) -lt $END ]; do for t in name/heard stop/heard controls/touch; do sudo -n timeout 5 $B drops $t 2>/dev/null | sed "s|^|DROPS $(date +%s) |"; done; sleep 600; done; wait
