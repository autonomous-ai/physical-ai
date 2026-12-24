#!/bin/bash
# reset.sh ID MODE — run on a lamp over ssh (bash -s -- ID MODE): factory reset, the one way every
# bench reset goes. MODE pass: factory record PASS; ship: PASS or the lead's ship verdict; any: the
# lead's order for a lamp that is not PASS. As tools/factory-run.sh does, the path unit and every
# lampOS part must stop first (a part writing as it stops wrote back into what the reset had just
# emptied, lamp-29e7 on 26 Oct); if one does not, nothing is reset. Prints one RESET| line.
ID=$1; MODE=$2; E=/var/lib/lamp-test/factory.env
P(){ echo orangepi | sudo -S -p "" "$@"; }
no(){ echo "RESET|refused|$*"; exit 1; }
h=$(hostname); [ "$h" = "lamp-$ID" ] || no "wrong host $h, not lamp-$ID"
case $MODE in
  # from 23 Dec (kyle-aus: "need test fan, fan speed, cpu stress test, pass, before ship") a PASS
  # from before the CPU verdict, or a v2 one without the fan test, is not enough
  pass) P grep -q '^RESULT_UNSET=PASS' $E || no "factory record not PASS"
        P grep -q '^SERVO_STRESS_CPU_RESULT=PASS' $E || no "no CPU stress PASS in the record: run factory env again"
        P grep -q '^HAT=v2' $E && { P grep -q '^FAN_TEST=PASS' $E || no "HAT v2 with no fan test PASS in the record: run factory env again"; }
        k=$(P sed -n 's/^KIT=//p' $E); [[ $k =~ ^[0-9a-f]{7,40}(\+changed)?$ ]] && P grep -qF "RESULT_UNSET_KIT=$k $(P sed -n 's/^RESULT_UNSET_AT=//p' $E)" $E ||
          no "the record does not say which kit gave this PASS (KIT): run factory env again with this kit (bench/frun.sh)";;
  ship) P grep -q '^RESULT_UNSET=PASS' $E || P grep -q '^SHIP_VERDICT=lead ships' $E || no "not PASS and no ship verdict";;
  any) ;;
  *) no "unknown mode '$MODE'";;
esac
# The installed names: the renamed build's when pai.target is a unit file (the updater's own test), else the old ones.
U=/etc/systemd/system; R=/var/lib/lampos-update
if [ -f $U/pai.target ] && [ ! -L $U/pai.target ]; then T=pai; SETUP=/opt/pai/setup/current/pai-setup; ETC=/etc/pai
  # The renamed reset takes the set-up marker away first, then refuses while a real file is at a moved store's old name
  # (the updater's retire-rename): set-up fails on it every 20 s, with no hotspot (24 Dec). The move leaves links there,
  # or nothing; a kit run on a renamed lamp left real files.
  old="/etc/lampOS/body/lamp.env $U/lamp-cmedia-speaker.service.d/zz-factory-speaker.conf $U/lamp-cmedia-speaker.service.d/zzz-loudness-boost.conf $U/lamp-peek.service.d/monitor.conf"
  for n in actions locks memory eyes seen policy peek schedule tasks skills-state cloud services control bridge body agents hermes openclaw codex claude setup/done setup/first-update; do old="$old /var/lib/lampos-$n"; done
  for n in voice light consent skills selftest; do old="$old /var/lib/lampOS/$n"; done
  for n in person voice zone.env setup/language setup/backend.json; do old="$old /etc/lampOS/$n"; done
  for f in $old; do P test -e "$f" && ! P test -L "$f" && no "a real file at an old name would stop the reset half way, for good: $f"; done
else T=lampos; SETUP=/opt/lampOS/setup/current/lamp-setup; ETC=/etc/lampOS; fi
# An update or the rename under way: a reset cuts it (the third cut in a row refuses that build for good).
for f in journal self migration-active; do P test -e $R/$f.json && no "lampOS is updating itself ($f.json): wait until it is done"; done
systemctl is-active -q lamp-product-migration.service && no "the rename is under way: wait until it is done"
parts=$(systemctl show -p ConsistsOf --value $T.target) || no "lampOS parts could not be read to stop them"
P test -x $SETUP || no "no $SETUP: nothing stopped, not reset"
# No daemon-reload here: on a set-up lamp it can have the path unit start lamp-body, with torque on, after a run let it go.
P systemctl stop $T-setup-done.path || no "$T-setup-done.path did not stop: not reset"
# shellcheck disable=SC2086  # the parts are a space-separated unit list
P systemctl stop $T.target $parts || no "lampOS did not stop: not reset"
P systemctl reset-failed lamp-setup-wipe 2>/dev/null
P systemd-run --no-block --collect --unit=lamp-setup-wipe --property=Type=oneshot \
  $SETUP reset-now --plan $ETC/setup/reset-plan.json --enable >/dev/null 2>&1 \
  || no "the reset unit did not start: hold the button 5 s"
# The bench's hold on lampOS's updates (tools/lamp-updates.sh) ends with every factory reset, by the lamp's own button too:
# its file is in a folder the reset empties. That file is left to it: a name that goes while the reset empties its folder
# stops the reset half way. Here its drop-in goes, which a customer's lamp has no use for, and the file of kits before this
# one, which no reset reaches.
P rm -f /var/lib/lamp-test/updates-held $U/lamp-update.service.d/zz-factory-hold.conf
[ $T = pai ] && P rm -f /etc/lampOS/kit/updates-held   # the renamed reset empties the folder's new name
P rm -f /run/lamp-test/factory-body-off   # a cut run's: the lamp's body may start at the next set-up
# Only a boot starts the path unit again: a lamp reset here and set up without being switched off had no voice, body or
# app (23 Dec). Started once the wipe is over, it waits for the next set-up.
P systemd-run --collect --on-active=180 --unit=factory-path-again /usr/bin/systemctl start $T-setup-done.path >/dev/null 2>&1
echo "RESET|started|$h"
