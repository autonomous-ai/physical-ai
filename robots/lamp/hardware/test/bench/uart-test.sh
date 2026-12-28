#!/bin/bash
# usage: uart-test.sh ID IP — the UART of a lamp pro, used through its cable as a person uses it: a tmux session on this Mac (uart-lamp) reads the USB
# serial adapter, and the keys are sent to it with tmux. The login line has to be this lamp's, the login has to work, 64 random characters have to reach
# the lamp unchanged, and 200 lines have to come back unchanged. The hardware lead, 28 Dec: "every run with lamp pro need add a step to test uart
# session, create tmux and test by tmux send key". bench/frun.sh starts it beside the run of a lamp whose colour has "pro" in it, so it takes no time of
# its own. The cable: the adapter's RX on pin 8, TX on pin 10, GND on any GND, 3.3 V. Without the adapter, or with the cable on another lamp, it says so
# on this Mac (say) once a minute. The result goes into the lamp's record (UART_TEST); no pro lamp is reset without a PASS (../tools/lamp-guard.sh).
#   watch it: tmux attach -t uart-lamp        UART_WAIT=15 minutes to wait for the lamp's login line, UART_QUIET=yes: nothing spoken
ID=${1:?ID}; IP=${2:?IP}; D=$(cd "$(dirname "$0")" && pwd); S=${UART_SESSION:-uart-lamp}; N=lamp-$ID; WAIT=${UART_WAIT_S:-$(( ${UART_WAIT:-15} * 60 ))}; PASSWORD=${LAMP_PASS:-orangepi}
export PATH=$D:/opt/homebrew/bin:$PATH; [[ $ID =~ ^[0-9a-f]{4}$ ]] || { echo "not a lamp ID: $ID"; exit 1; }
O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"
say_it() { echo "$(date +%T) $1"; [ -n "$UART_QUIET" ] || say "$1" 2>/dev/null; }
spell() { sed 's/./& /g' <<<"$ID"; }
pane() { tmux capture-pane -p -J -t "$S" -S -500 2>/dev/null; }
end() { pane | grep -v '^ *$' | tail -1; }                    # the last line with something on it
keys() { tmux send-keys -t "$S" -l -- "$1"; tmux send-keys -t "$S" Enter; }
until_end() { local i; for i in $(seq $(( $2 * 4 ))); do [[ $(end) =~ $1 ]] && return 0; sleep 0.25; done; return 1; }   # REGEX SECONDS
adapter() { if [ -n "$UART_DEV" ]; then [ ! -e "$UART_DEV" ] || echo "$UART_DEV"; else ls -t /dev/cu.* 2>/dev/null | grep -viE 'Bluetooth|debug-console' | head -1; fi; }   # UART_DEV: a test's own
finish() {   # the result, into the lamp's record; with no run on, onto this Mac and to the API at once (a run sends its whole record at its end)
  local out; set -- "$(tr -d '"`$\\' <<<"$1")"; echo "UART_TEST=$1"
  out=$(sshpass -p "$PASSWORD" ssh -n $O orangepi@"$IP" '[ "$(hostname)" = '$N' ] || { echo "this is $(hostname), not '$N'"; exit 1; }
    P(){ echo '"$PASSWORD"' | sudo -S -p "" "$@"; }; P bash /home/orangepi/factory-run.sh note '$ID' "UART_TEST='"$1"'" >/dev/null && P grep -q "^UART_TEST='"${1%%:*}"'" /var/lib/lamp-test/factory.env && echo NOTED
    systemctl is-active -q factory-run && echo RUN-ON' 2>/dev/null)
  case $out in *NOTED*) ;; *) echo "$N: NOT in its record: ${out:-no answer from $IP}. Again: bash $0 $ID $IP"; exit 1 ;; esac
  case $out in *RUN-ON*) echo "in $N's record; its run sends it at its end" ;; *) bash "$D/save.sh" "$ID" "$IP" ;; esac
  [[ $1 == PASS* ]]; exit
}
command -v tmux >/dev/null && command -v tio >/dev/null || finish "NOT RUN: no tmux or no tio on the bench Mac (brew install tmux tio)"
# one lamp at a time has the adapter; a second pro lamp waits here
K=${STATE:-$HOME/.factory-lamp}/uart.lock; mkdir -p "${K%/*}"
until mkdir "$K" 2>/dev/null; do p=$(cat "$K/pid" 2>/dev/null); [ -n "$p" ] && ! kill -0 "$p" 2>/dev/null && { rm -rf "$K"; continue; }; [ -n "$told" ] || echo "waiting: another lamp's UART test has the adapter"; told=yes; sleep 5; done
echo $$ > "$K/pid"; trap 'rm -rf "$K"' EXIT

READ="$D/uart-read.sh"; [ -z "$UART_DEV" ] || READ="UART_DEV=$UART_DEV UART_LOG=$UART_LOG $READ"
# the session: there already with its reader on (somebody may be looking at it), or made now
tmux has-session -t "$S" 2>/dev/null || tmux new-session -d -s "$S" -x 200 -y 50 "$READ"
end_at=$(( $(date +%s) + WAIT )); spoken=0; why="no login line"
while :; do
  now=$(date +%s); a=$(adapter); l=$(end)
  if [ -z "$a" ]; then why="no USB serial adapter on this Mac"; ask="Please plug the serial adapter into this Mac, and its cable into lamp $(spell)"
  else
    who=$(lsof -t "$a" "/dev/tty.${a#/dev/cu.}" 2>/dev/null | head -1); tty=$(tmux list-panes -t "$S" -F '#{pane_tty}' | head -1)
    if [ -z "$who" ]; then tmux respawn-pane -k -t "$S" "$READ"; sleep 2; continue; fi
    if [ "/dev/$(ps -o tty= -p "$who" | tr -d ' ')" != "$tty" ]; then why="the adapter is held by another program: $(ps -o args= -p "$who" | cut -c1-80)"; ask="The serial adapter is in use by another program on this Mac"
    elif [[ $l =~ $N\ login:\ *$ || $l =~ @$N:[^$]*\$\ *$ ]]; then break
    elif [[ $l =~ (lamp-[0-9a-f]{4})\ login:\ *$ || $l =~ @(lamp-[0-9a-f]{4}):[^$]*\$\ *$ ]]; then
      why="the cable is on ${BASH_REMATCH[1]}"; ask="The serial cable is on another lamp. Please put it on lamp $(spell)"; tmux send-keys -t "$S" Enter
    else why="nothing comes through the cable"; ask="Please put the serial cable on lamp $(spell)"; tmux send-keys -t "$S" Enter; fi
  fi
  [ "$now" -lt $end_at ] || finish "FAIL: $why, in $(( WAIT / 60 )) min (cable on pins 8, 10 and GND? the adapter's RX and TX crossed over? the UART part?)"
  # a lamp in its first minutes has no login yet, as its run restarts it for the fan: asked for aloud from the third minute on, no adapter at once
  if [ $(( now - spoken )) -ge 60 ] && { [ -z "$a" ] || [ $(( end_at - now )) -le $(( WAIT - ${UART_GRACE:-180} )) ]; }; then say_it "$ask"; spoken=$now; fi
  sleep 3
done

# in, as orangepi; somebody who is logged in already stays so
mine=; if [[ $(end) =~ login:\ *$ ]]; then
  mine=yes; keys orangepi; until_end 'Password: *$' 15 || finish "FAIL: no question for the password after the name"
  keys "$PASSWORD"; until_end "@$N:[^\$]*\\\$ *\$" 40 || finish "FAIL: the login did not end at a prompt: $(end | tr -cd 'A-Za-z0-9 .:@-' | cut -c1-60)"
fi
tag=$(openssl rand -hex 4); t=$(openssl rand -hex 32); want=$(printf %s "$t" | shasum -a 256 | cut -c1-32)
keys " stty cols 180; printf %s $t | sha256sum | cut -c1-32"; there=no; for i in $(seq 40); do pane | grep -qx "$want" && { there=yes; break; }; sleep 0.25; done
r=ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789
keys " for i in \$(seq 200); do echo $tag-\$i-$r; done; echo END-$tag-\$((40+2))"; until_line=no
for i in $(seq 80); do pane | grep -qx "END-$tag-42" && { until_line=yes; break; }; sleep 0.25; done
back=$(pane | grep -xE "$tag-[0-9]+-$r" | sort -u | wc -l | tr -d ' ')
[ -z "$mine" ] || { keys " exit"; until_end "$N login: *\$" 15 || out_bad="; the login line did not come back after the logout"; }
if [ $there = yes ] && [ $until_line = yes ] && [ "$back" = 200 ] && [ -z "$out_bad" ]; then
  finish "PASS: logged in to $N through the cable at 115200, 64 characters there and 200 lines back without an error ($(date '+%F %T %z'))"
fi
finish "FAIL: logged in to $N, but 64 characters there: $([ $there = yes ] && echo right || echo wrong), lines back: $back of 200$out_bad"
