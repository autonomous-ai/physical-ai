# untester.sh ID — on lamp-ID as root (bash -s -- ID, with ../tools/lamp-names.sh in front): take the pad tester off, lampOS back on; refuses another lamp
ID=$1; [ "$(hostname)" = "lamp-$ID" ] || { echo "this is $(hostname), not lamp-$ID"; exit 1; }
[ -n "${PRE:-}" ] || { echo "lamp-names.sh was not sent in front of this: nothing changed"; exit 1; }
systemctl disable --now pad-tester 2>/dev/null
rm -f /etc/systemd/system/pad-tester.service; rm -rf /opt/pad-tester /tmp/padtest
for u in $PRE-voice $PRE-ears $PRE-controls; do rm -f /etc/systemd/system/$u.service.d/zz-pad-tester-off.conf; rmdir /etc/systemd/system/$u.service.d 2>/dev/null; done
systemctl daemon-reload
systemctl enable lamp-update 2>/dev/null
systemctl start $DONE_PATH $TARGET lamp-update
sleep 8
systemctl is-active pad-tester $PRE-voice $PRE-ears $PRE-controls lamp-update | paste -sd' '
ls /etc/systemd/system/*.d/ 2>/dev/null | grep -c pad-tester
sync
