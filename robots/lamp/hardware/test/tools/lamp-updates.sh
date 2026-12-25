#!/bin/bash
# lamp-updates.sh hold [body]|free|state — on the lamp, as root: lampOS's own updates wait while a lamp is on the bench.
#
# Since 25181 went to stable (24 Dec 2026, 11:38) a lamp set up from the app climbs to 21233 and through the rename to
# pai-* by itself, about 10 min after its set-up, and no build's updater knows of a factory run. A lamp was taken through
# it in the middle of hatv2-setup.sh that morning. The rename changes the name of every unit and file the kit works with, so
# it must not come in the middle of a run; a lamp that has it already is held and tested by its new names (lamp-names.sh).
#
# hold   what is under way is let finish (WAIT_S, 15 min), then lamp-update is stopped and kept off, over every boot. The
#        hold stays on when the run ends, passed or not: a lamp switched off for a repair would otherwise rename itself at
#        its next power-on, before its second run. Stopped in the middle of something it had just begun, lamp-update is
#        started again to put that right, and the wait goes on. All of the hold is written or none of it, also when the
#        run is stopped meanwhile.
#        body: the lamp's body is kept from starting as well (BODY_OFF), from before the first daemon-reload. On a set-up
#        lamp a reload can have lampos-setup-done.path start every stopped part again (seen on a lamp, 10 Dec), and at a rerun
#        hands may still be in the arm. factory-run.sh takes BODY_OFF away when the body may run; a boot empties /run.
# free   the hold taken away: for a lamp that is kept in use without a reset. lamp-update is left stopped: the next power-on
#        starts it.
# state  one word: mixed, busy <what>, held, or free.
#
# HOLD is in /etc/lampOS/kit, an old folder nothing reads any more and every factory reset of 18890, 20540 and 21233
# empties (reset-plan.json), so any reset ends the hold: the bench's (bench/remote/reset.sh, which takes the drop-in away
# too), the lamp's own button, the app. The builds up to 17414 do not empty it, and there a customer's reset by the button would
# leave the updates held for good: hold asks the lamp's own plan, and holds nothing on such a lamp. On a renamed lamp it is /etc/pai/kit, which every reset from 23970 on empties the same
# way, and which is not one of the names the rename moved: a real file at one of those stops the lamp's next factory reset for
# good (retire-rename refuses it after the set-up marker is gone). lamp-update keeps its name there, so its drop-in too.
# OLD_HOLD is where the first kits kept it: no reset empties that, and it counts as held until a new hold, free or
# bench/remote/reset.sh.
#
# Exit 0 done; 2 the lamp has both the old and the renamed target (lamp-names.sh, mixed): nothing is held; 1 anything else.
# The last line says why. bench/remote/reset.sh and the power-off checks look for HOLD and OLD_HOLD.
set -u
R=${LAMP_RECORDS:-/var/lib/lampos-update}; U=${LAMP_UNITS:-/etc/systemd/system}; RU=${LAMP_RUN_UNITS:-/run/systemd/system}
OLD_HOLD=${LAMP_OLD_HOLD:-/var/lib/lamp-test/updates-held}
CONF=$U/lamp-update.service.d/zz-factory-hold.conf
BODY_OFF=${LAMP_BODY_OFF:-/run/lamp-test/factory-body-off}
WAIT_S=${WAIT_S:-900}; STEP_S=${STEP_S:-1}
[ -f "$(dirname "$0")/lamp-names.sh" ] || { echo "no lamp-names.sh beside lamp-updates.sh: copy the kit again"; exit 1; }
names() {   # asked again after every wait: the lamp may have renamed itself meanwhile
  . "$(dirname "$0")/lamp-names.sh"; HOLD=${LAMP_HOLD:-$HELD}; BODY_CONF=$RU/$PRE-body.service.d/zz-factory-hold.conf; [ $KIND != mixed ]
}
names
busy() {   # says what is under way; nothing: 1
  local f
  for f in journal self migration-active; do [ -e "$R/$f.json" ] && { echo "$f.json"; return 0; }; done
  [ -e "$U/.lampos-rename-fence" ] && { echo "the rename's fence"; return 0; }
  systemctl is-active -q lamp-product-migration.service && { echo lamp-product-migration.service; return 0; }
  # lampOS's settings writer, "activating" while it works. From 25457 on a new build's first round has it lower a v2 arm's stand in lamp.env
  # and start the body again, for up to 16 s, with none of the files above (updates.md, "The writer's host steps with no setting").
  case $(systemctl is-active lamp-update-apply.service) in active|activating) echo lamp-update-apply.service; return 0 ;; esac
  return 1
}
ends() {   # whether this lamp's own factory reset empties the hold's folder, and so ends the hold
  local dir=${HOLD%/*}; jq -e --arg d "${dir#"${LAMP_ROOT:-}"}" '.wipe | index($d) != null' "$RESET_PLAN" >/dev/null 2>&1
}
held() { local f; for f in "$HOLD" "$OLD_HOLD" $HELDS; do [ -e "$f" ] && return 0; done; return 1; }
free() { rm -f "$HOLD" "$OLD_HOLD" $HELDS "$CONF"; rmdir "${HOLD%/*}" "${CONF%/*}" 2>/dev/null; }
write_hold() {   # the switch of each (BODY_OFF, HOLD) last, so that a cut never leaves something said to be held that is not
  local f
  if [ "$body" = yes ]; then
    mkdir -p "${BODY_OFF%/*}" "${BODY_CONF%/*}" &&
      printf '%s\n' "# tools/lamp-updates.sh: the lamp's body is kept off by a factory run until it may move." \
        "[Unit]" "ConditionPathExists=!$BODY_OFF" > "$BODY_CONF" && : > "$BODY_OFF" || return 1
  fi
  mkdir -p "${HOLD%/*}" "${CONF%/*}" &&
    printf '%s\n' "# tools/lamp-updates.sh: lampOS's updates wait while the lamp is on the bench; a factory reset ends it." \
      "[Unit]" "ConditionPathExists=!$HOLD" > "$CONF" && : > "$HOLD" || return 1
  for f in "$OLD_HOLD" $HELDS; do [ "$f" -ef "$HOLD" ] || rm -f "$f"; done   # on a moved lamp /etc/lampOS/kit may be a link to /etc/pai/kit
}
loaded() { systemctl show -p DropInPaths --value "$1" | grep -qF "$2"; }
undo() {   # lampOS as it was found; but after a reload the body stays off until the next boot, as its start may be queued
  free; [ $reloaded = yes ] || rm -f "$BODY_OFF" "$BODY_CONF"
  case $was in active|activating) systemctl start lamp-update ;; esac
}
cut() {   # the run was stopped while the hold was being taken
  trap '' TERM INT HUP
  if [ -e "$HOLD" ]; then echo "stopped, with the updates held$([ $body = no ] || echo " and the lamp's body off until the next boot")"
  else undo; echo "stopped before the updates were held: nothing is held"; fi
  exit 1
}
give_up() { undo; [ $body$reloaded = yesyes ] && set -- "$* (the lamp's body stays off until the next boot)"; echo "$*"; exit 1; }
case ${1:-} in
hold)
  body=no; [ "${2:-}" = body ] && body=yes
  reloaded=no
  # kept for a person to look at by the updater itself: it never ends by waiting
  [ -e "$R/migration-held.json" ] && { echo "a rename was left held for review (migration-held.json): not a lamp to test"; exit 1; }
  what=""; end=$(( $(date +%s) + WAIT_S ))
  while (( $(date +%s) < end )); do
    if b=$(busy); then
      [ "$b" = "$what" ] || { what=$b; echo "waiting for lampOS's own update: $b"; }
      # Held, it could never finish. No daemon-reload: the condition systemd has loaded is on the file just removed.
      held && { free; systemctl start lamp-update; echo "an earlier hold taken away, so that lamp-update can finish it"; }
      sleep "$STEP_S"; continue
    fi
    names || { echo "mixed: $MIXED"; exit 2; }
    ends || { echo "this lampOS (build $(jq -r .installed.sequence "$R/state.json" 2>/dev/null)) is too old for a hold: its own factory reset would not end it (${HOLD%/*} is not in ${RESET_PLAN##*/}). Let it update itself first, set up and on the network, or flash it"; exit 1; }
    was=$(systemctl is-active lamp-update)
    trap cut TERM INT HUP
    # Stopped before anything is written, so that a hold never lands on an updater in the middle of something.
    systemctl stop lamp-update || { trap - TERM INT HUP; echo "lamp-update did not stop"; exit 1; }
    if b=$(busy); then
      systemctl start lamp-update; trap - TERM INT HUP   # its next start first puts back what was cut
      what=$b; echo "lamp-update was at work ($b): started again to finish it"
      sleep "$STEP_S"; continue
    fi
    names || { undo; echo "mixed: $MIXED"; exit 2; }
    write_hold || give_up "the hold could not be written ($HOLD, $CONF)"
    reloaded=yes; systemctl daemon-reload || give_up "systemd did not reload its units"
    loaded lamp-update "$CONF" || give_up "systemd did not take the hold on lamp-update"
    [ $body = no ] || loaded $PRE-body "$BODY_CONF" || give_up "systemd did not take the hold on $PRE-body"
    sync; trap - TERM INT HUP
    echo "held: lamp-update stopped, off until a factory reset or lamp-updates.sh free"; exit 0
  done
  echo "lampOS's own update was still going after $WAIT_S s: ${what:-unknown}"; exit 1 ;;
free) free; echo "free: lamp-update starts with the next power-on" ;;
state) if [ $KIND = mixed ]; then echo mixed; elif b=$(busy); then echo "busy $b"; elif held; then echo held; else echo free; fi ;;
*) sed -n '2p' "$0"; exit 1 ;;
esac
