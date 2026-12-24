#!/bin/bash
# reset.sh ID MODE — run on a lamp over ssh (bash -s -- ID MODE): factory reset, the one way every
# bench reset goes. MODE pass: factory record PASS; ship: PASS or the lead's ship verdict; any: the
# lead's order for a lamp that is not PASS. As tools/factory-run.sh does, the path unit and every
# lampOS part must stop first (a part writing as it stops wrote back into what the reset had just
# emptied, lamp-29e7 on 26 Oct); if one does not, nothing is reset. Prints one RESET| line, and in the
# modes ship and any a NOTE| line for each thing a pass would have asked for.
# What stands in the way in every mode, and what a pass needs, is tools/lamp-guard.sh's to say, and by which names lampOS goes
# on this lamp tools/lamp-names.sh's: bench/reset-lamp.sh sends both in front of this script, as GUARD_B64 and NAMES_B64.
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
g=$(mktemp -d) && trap 'rm -rf "$g"' EXIT && base64 -d <<<"${GUARD_B64:-}" > "$g/lamp-guard.sh" && base64 -d <<<"${NAMES_B64:-}" > "$g/lamp-names.sh" &&
  [ -s "$g/lamp-guard.sh" ] && [ -s "$g/lamp-names.sh" ] || no "lamp-guard.sh and lamp-names.sh did not come with this script: reset through bench/reset-lamp.sh"
said=$(P bash "$g/lamp-guard.sh" $ask); . "$g/lamp-names.sh"
grep '^NOTE|' <<<"$said"
why=$(tail -1 <<<"$said"); [ "$why" = "GUARD|ok" ] || no "${why#GUARD|refused|}"
parts=$(systemctl show -p ConsistsOf --value $TARGET) || no "lampOS parts could not be read to stop them"
P test -x $SETUP_BIN || no "no $SETUP_BIN: nothing stopped, not reset"
# No daemon-reload here: on a set-up lamp it can have the path unit start lamp-body, with torque on, after a run let it go.
P systemctl stop $DONE_PATH || no "$DONE_PATH did not stop: not reset"
# shellcheck disable=SC2086  # the parts are a space-separated unit list
P systemctl stop $TARGET $parts || no "lampOS did not stop: not reset"
P systemctl reset-failed $WIPE_UNIT 2>/dev/null
P systemd-run --no-block --collect --unit=$WIPE_UNIT --property=Type=oneshot \
  $SETUP_BIN reset-now --plan $RESET_PLAN --enable >/dev/null 2>&1 \
  || no "the reset unit did not start: hold the button 5 s"
# The bench's hold on lampOS's updates (tools/lamp-updates.sh) ends with every factory reset, by the lamp's own button too:
# its file is in a folder the reset empties. That file is left to it: a name that goes while the reset empties its folder
# stops the reset half way. Here its drop-in goes, which a customer's lamp has no use for, and the files at the other places a
# hold can be, which this reset does not reach.
P bash -c '. "$1"; rm -f $(lamp_old_holds) /etc/systemd/system/lamp-update.service.d/zz-factory-hold.conf' _ "$g/lamp-names.sh"
P rm -f /run/lamp-test/factory-body-off   # a cut run's: the lamp's body may start at the next set-up
# Only a boot starts the path unit again: a lamp reset here and set up without being switched off had no voice, body or
# app (23 Dec). Started once the wipe is over, it waits for the next set-up.
P systemd-run --collect --on-active=180 --unit=factory-path-again /usr/bin/systemctl start $DONE_PATH >/dev/null 2>&1
echo "RESET|started|$h"
