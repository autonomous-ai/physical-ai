#!/bin/bash
# Trial only, as root under systemd: one lamp's mute through both builds. NEW: the folder with pai-gate, gate_ask and pai-gate.service; OLD: old_mute.
# The way back is `systemctl disable --now` with the unit still there, as lamp-update does it; the way in again a start.
set -uo pipefail
NEW=$1; OLD=$2; R=/var/lib/pai/voice/mute/record.json; BUS=/run/pai-bus; U=/etc/systemd/system; bad=0
reset() {
  systemctl stop pai-gate 2>/dev/null; rm -rf /var/lib/pai-gate /var/lib/pai/voice $BUS /run/trial-old-bus; systemctl reset-failed pai-gate 2>/dev/null
  install -d -m 755 /var/lib/pai/voice; install -d -m 700 /var/lib/pai/voice/mute; install -d -o pai -g pai -m 770 $BUS
}
new() { systemctl start pai-gate || { journalctl -u pai-gate -n 20 --no-pager; exit 1; }; sleep 1
  local kept; for _ in 1 2 3 4 5 6 7 8 9 10; do journalctl --sync
  kept=$(journalctl _SYSTEMD_INVOCATION_ID="$(systemctl show -p InvocationID --value pai-gate)" --no-pager -o cat | sed -n "s/.*a person's mute, as kept: //p" | tail -1)
  [ -n "$kept" ] && break; sleep 0.5; done
  if [ -z "$kept" ]; then { systemctl status pai-gate --no-pager -l; journalctl -u pai-gate -n 30 --no-pager; ls -la $BUS; } >&2; exit 1; fi
  echo "$kept"; }
ask() { sudo -u pai "$NEW/gate_ask" $BUS "$1" || { echo "ask $1 failed"; bad=1; }; }
back() { systemctl disable --now pai-gate 2>/dev/null; }
old() { "$OLD" $R /run/trial-old-bus "$1" 2>/dev/null; true; }
is() { if [ "$2" = "$3" ]; then echo "  as it should: $1: $2"; else echo "  WRONG: $1: $2, and it should be $3"; bad=1; fi; }
id pai >/dev/null 2>&1 || useradd --system pai
install -d /opt/pai/gate/current /var/lib/pai-setup $U/pai-gate.service.d; touch /var/lib/pai-setup/done
install -m 755 "$NEW/pai-gate" /opt/pai/gate/current/pai-gate; install -m 644 "$NEW/pai-gate.service" $U/pai-gate.service
# The driver asks from no unit of the product's.
printf '[Service]\nEnvironment=LAMPOS_CONTAINER=1\n' > $U/pai-gate.service.d/trial.conf; systemctl daemon-reload
chmod -R a+rX "$NEW"

echo "1. muted by the button, back, in again"
reset; old look >/dev/null; new >/dev/null || exit 1; ask mute; back; is "back" "$(old look)" muted; is "in again" "$(new)" Muted
echo "2. muted there, in again"
reset; old look >/dev/null; new >/dev/null || exit 1; back; is "back" "$(old sleep)" listens; is "in again" "$(new)" PutToSleep
echo "3. muted before, lifted here, back, in again"
reset; old sleep >/dev/null; is "in" "$(new)" PutToSleep; ask lift; back; is "back" "$(old look)" listens; is "in again" "$(new)" Open
echo "4. asleep, back, in again"
reset; old look >/dev/null; new >/dev/null || exit 1; ask sleep; back; is "back" "$(old look)" asleep; is "in again" "$(new)" PutToSleep
echo "5. asleep and muted by a computer: begun anew, back, in again"
reset; old look >/dev/null; new >/dev/null || exit 1; ask sleep; ask computer; systemctl stop pai-gate; is "begun anew" "$(new)" PutToSleepAndMuted
back; is "back" "$(old look)" muted; is "in again" "$(new)" PutToSleepAndMuted
echo "6. the old voice killed while it listens, in again"
reset; old look >/dev/null; new >/dev/null || exit 1; back; is "back" "$(old killed)" listens; is "in again" "$(new)" Open
echo "7. muted and the gate killed, begun anew; then a mute lifted and killed"
reset; old look >/dev/null; new >/dev/null || exit 1; ask mute; systemctl kill -s KILL pai-gate; sleep 4; systemctl stop pai-gate; is "begun anew" "$(new)" Muted
ask lift; systemctl kill -s KILL pai-gate; sleep 4; systemctl stop pai-gate; is "begun anew" "$(new)" Open
reset; journalctl -u pai-gate --no-pager -o cat | grep -c "left for an older build" || true
echo "wrong: $bad"; exit $bad
