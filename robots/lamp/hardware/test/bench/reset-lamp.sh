# usage: reset-lamp.sh ID IP MODE — the factory reset over ssh through remote/reset.sh (MODE pass, ship or any);
# exit 0 only when the lamp says its reset unit started. ../tools/lamp-guard.sh goes with it and says what stands in the
# way, and ../tools/lamp-names.sh by which names lampOS goes there. Gates (SEN63C, burn-in) are the caller's. Its test results are saved first (../tools/results.py); a lamp whose
# results did not reach this Mac is not reset. Names repeat, and this wipes a lamp: the board at IP has to be the one whose
# results this Mac saved last under that name. END0=<its end0 address> says that another one of the name is meant.
D=$(cd "$(dirname "$0")" && pwd); ID=$1; IP=$2; MODE=$3
bash "$D/../tools/kit-newest.sh"; case $? in 3) exec bash "$0" "$@" ;; 0) ;; *) echo "lamp-$ID not reset"; exit 1 ;; esac   # the newest kit on GitHub, always
O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"
G=$(base64 < "$D/../tools/lamp-guard.sh" | tr -d '\n'); N=$(base64 < "$D/../tools/lamp-names.sh" | tr -d '\n')
[ -n "$G" ] && [ -n "$N" ] || { echo "lamp-$ID not reset: no ../tools/lamp-guard.sh or lamp-names.sh here"; exit 1; }
read -r h e <<<"$(sshpass -p orangepi ssh -n $O orangepi@$IP 'echo "$(hostname) $(cat /sys/class/net/end0/address)"' 2>/dev/null)"
[ "$h" = "lamp-$ID" ] || { echo "lamp-$ID not reset: at $IP is '${h:-no answer}'"; exit 1; }
known=${END0:-$(sed -n 's/^MAC_END0=//p' "${STATE:-$HOME/.factory-lamp}/records/lamp-$ID/lamp-test/factory.env" 2>/dev/null | tail -1)}
[ -z "$known" ] || [ "$e" = "$known" ] || { echo "lamp-$ID not reset: the one at $IP is another board of that name, its end0 is ${e:-not readable} and $([ -n "$END0" ] && echo "END0 says" || echo "this Mac's last results are of") $known. If it is the one: END0=$e and again"; exit 1; }
# A lamp for internal use never goes to a customer. Its own record says so (INTERNAL_USE, lamp-guard.sh), and this list by the
# board, as a new card has no record: one line each, its end0 address first. any, the lead's word for a reset, goes on.
IL=${STATE:-$HOME/.factory-lamp}/lists/internal-lamps.txt
if [ "$MODE" != any ] && [ -n "$e" ] && w=$(grep -m1 -i "^$e " "$IL" 2>/dev/null); then echo "lamp-$ID not reset: it is on this Mac's list of internal lamps, which never ship ($w)"; exit 1; fi
bash "$D/save.sh" "$ID" "$IP"
# The lamp, this Mac and the API must all have them (the hardware lead, 25 Dec: MUST; until then the API could get them later). 3, no
# record on the lamp, is refused in every mode: a lamp with nothing saved is never reset, the lead's order (any) included
case $? in 0) ;; 3) echo "lamp-$ID not reset: it has no test record to save"; exit 1;; *) echo "lamp-$ID not reset: its test results are not on this Mac and in the API, both"; exit 1;; esac
out=$({ echo "GUARD_B64=$G NAMES_B64=$N"; cat "$D/remote/reset.sh"; } | sshpass -p orangepi ssh $O orangepi@$IP "bash -s -- $ID $MODE" 2>/dev/null)
IFS='|' read -r _ k why <<<"$(grep '^RESET|' <<<"$out" | tail -1)"
[ "$k" = started ] || { echo "lamp-$ID not reset: ${why:-no answer from $IP}"; exit 1; }
sed -n "s/^NOTE|/lamp-$ID, not a pass: /p; s/^SAID|/lamp-$ID: /p" <<<"$out"
echo "$why reset-started (its updates start at its next power-on)"
