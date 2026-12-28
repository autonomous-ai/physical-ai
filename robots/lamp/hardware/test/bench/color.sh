#!/bin/bash
# usage: color.sh ID IP COLOUR — the lamp's colour, as the lead says it, into the lamp's record, onto this Mac and to the API; also while
# its factory run is on. color.sh ID off COLOUR for a lamp that is switched off: this Mac's record and the API. The kit guesses no
# colour and asks the lead (../tools/lamp-color.sh, 28 Dec)
D=$(cd "$(dirname "$0")" && pwd); ID=$1; IP=$2; shift 2; C=$(printf %s "$*" | tr '[:upper:] ' '[:lower:]-' | tr -cd 'a-z0-9-')
[[ $ID =~ ^[0-9a-f]{4}$ && -n $IP ]] || C=
case $C in ""|ask) sed -n '2,4p' "$0"; exit 1 ;; esac
at=$(date '+%F %T %z')
if [ "$IP" = off ]; then
  E=${STATE:-$HOME/.factory-lamp}/records/lamp-$ID/lamp-test/factory.env
  [ -s "$E" ] || { echo "lamp-$ID: this Mac has no record of it, nothing written"; exit 1; }
  { grep -v '^LAMP_COLOR=\|^LAMP_COLOR_SAID=' "$E"; echo "LAMP_COLOR=$C"; echo "LAMP_COLOR_SAID=$at"; } > "$E.new" && mv "$E.new" "$E" || exit 1
  python3 "$D/../tools/results.py" save "$ID" || { echo "lamp-$ID: $C is on this Mac, not in the API yet"; exit 1; }
  echo "lamp-$ID is $C: on this Mac and in the API. Its own record gets it when it is on"; exit 0
fi
O="-n -o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"
# the colour's own mark goes with it: a lamp can still have an older factory-run.sh, whose note does not write it
out=$(sshpass -p orangepi ssh $O orangepi@$IP '[ "$(hostname)" = lamp-'$ID' ] || { echo "this is $(hostname), not lamp-'$ID'"; exit 1; }
  P(){ echo orangepi | sudo -S -p "" "$@"; }; [ -f /home/orangepi/factory-run.sh ] || { echo "no factory run has been on it"; exit 1; }
  P bash /home/orangepi/factory-run.sh note '$ID' "LAMP_COLOR='$C'" "LAMP_COLOR_SAID='"$at"'" >/dev/null
  P grep -qx "LAMP_COLOR='$C'" /var/lib/lamp-test/factory.env || { echo "its record did not take it"; exit 1; }
  systemctl is-active -q factory-run && echo RUN-ON || echo NOTED' 2>/dev/null)
case $C$out in *pro*NOTED|*pro*RUN-ON) echo "a pro lamp: its UART has to pass too, with the cable on it: bash $D/uart-test.sh $ID $IP" ;; esac
case $out in
  *RUN-ON) echo "lamp-$ID is $C: in its record, and it goes out with the result of the run that is on" ;;
  *NOTED) bash "$D/save.sh" "$ID" "$IP" && echo "lamp-$ID is $C: on the lamp, on this Mac and in the API" ;;
  *) echo "lamp-$ID: colour NOT saved: ${out:-no answer from $IP}"; exit 1 ;;
esac
