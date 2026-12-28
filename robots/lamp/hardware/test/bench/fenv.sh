# usage: fenv.sh ID IP — factory env only, watched to PASS or FAIL, its results saved (../tools/results.py); exit 1 when the run did not start,
# or was gone before its PASS or FAIL
D=$(dirname "$0")
bash "$D/../tools/kit-newest.sh"; case $? in 3) exec bash "$0" "$@" ;; 0) ;; *) echo "nothing started"; exit 1 ;; esac   # the newest kit on GitHub, always
O="-n -o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"; H=orangepi@$2
h=$(sshpass -p orangepi ssh $O $H hostname 2>/dev/null); [ "$h" = "lamp-$1" ] || { echo "at $2: '${h:-no answer}', not lamp-$1; not started"; exit 1; }
SAVES=caller bash "$D/frun.sh" "$1" "$2" </dev/null || { echo "STOPPED: the factory run did not start, or not go on (above; no result read)"; exit 1; }
bash "$D/run-watch.sh" "$1" "$2"; gone=$?
sshpass -p orangepi ssh $O $H 'P(){ echo orangepi | sudo -S -p "" "$@"; }; P grep -E "^(LAMP_COLOR|UART_TEST|HEAD_PAD_LINES|SPEAKER_LEVEL|INPUTS|HEAD_REST|CAMERA_4B|USB_HAT|SERVO_ACCEL_CAP|BUILD)=" /var/lib/lamp-test/factory.env | cut -c1-160; B=$(bash /home/orangepi/lamp-names.sh | sed -n "s/^PRE=//p")-body; echo "body: $(systemctl is-active $B)"; P journalctl -u $B -n 60 --no-pager -o cat | tail -1 | cut -c1-180'; rc=$?
bash "$D/save.sh" "$1" "$2"
[ $gone = 0 ] || exit 1
exit $rc
