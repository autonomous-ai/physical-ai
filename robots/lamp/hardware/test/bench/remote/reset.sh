#!/bin/bash
# reset.sh ID MODE — run on a lamp over ssh (bash -s -- ID MODE): factory reset, the one way every
# bench reset goes. MODE pass: factory record PASS; ship: PASS or the lead's ship verdict; any: the
# lead's order for a lamp that is not PASS. As tools/factory-run.sh does, the path unit and every
# lampOS part must stop first (a part writing as it stops wrote back into what the reset had just
# emptied, lamp-29e7 on 26 Oct); if one does not, nothing is reset. Prints one RESET| line, and in the
# modes ship and any a NOTE| line for each thing a pass would have asked for.
# What stands in the way in every mode, and what a pass needs, is tools/lamp-guard.sh's to say:
# bench/reset-lamp.sh sends it in front of this script, as GUARD_B64.
ID=$1; MODE=$2; E=/var/lib/lamp-test/factory.env
P(){ echo orangepi | sudo -S -p "" "$@"; }
no(){ echo "RESET|refused|$*"; exit 1; }
h=$(hostname); [ "$h" = "lamp-$ID" ] || no "wrong host $h, not lamp-$ID"
case $MODE in
  pass) ask=pass;;
  ship) ask=state; P grep -q '^RESULT_UNSET=PASS' $E || P grep -q '^SHIP_VERDICT=lead ships' $E || no "not PASS and no ship verdict";;
  any) ask=state;;
  *) no "unknown mode '$MODE'";;
esac
g=$(mktemp) && base64 -d <<<"${GUARD_B64:-}" > "$g" && [ -s "$g" ] || no "lamp-guard.sh did not come with this script: reset through bench/reset-lamp.sh"
said=$(P bash "$g" $ask); rm -f "$g"
grep '^NOTE|' <<<"$said"
why=$(tail -1 <<<"$said"); [ "$why" = "GUARD|ok" ] || no "${why#GUARD|refused|}"
# The installed names: the renamed build's when pai.target is a unit file (the updater's own test), else the old ones.
U=/etc/systemd/system
if [ -f $U/pai.target ] && [ ! -L $U/pai.target ]; then T=pai; SETUP=/opt/pai/setup/current/pai-setup; ETC=/etc/pai
else T=lampos; SETUP=/opt/lampOS/setup/current/lamp-setup; ETC=/etc/lampOS; fi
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
