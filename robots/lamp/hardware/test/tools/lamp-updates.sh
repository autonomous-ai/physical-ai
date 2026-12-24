#!/bin/bash
# lamp-updates.sh hold|free|state — on the lamp, as root: lampOS's own updates wait while a factory run is on.
#
# Since 25181 went to stable (24 Dec 2026, 11:38) a lamp set up from the app climbs to 21233 and through the rename to
# pai-* by itself, about 10 min after its set-up, and no build's updater knows of a factory run. A lamp was taken through
# it in the middle of hatv2-setup.sh that morning. This kit writes the old names only: on a renamed lamp its lamp.env and
# pins reach nobody, and a real file it leaves at an old name stops that lamp's next factory reset for good
# (retire-rename refuses it after the set-up marker is gone).
#
# hold   what is under way is let finish (WAIT_S, 15 min), then lamp-update is stopped and kept off, over a reboot too
#        (the run's own, for the fan's overlay). Stopped in the middle of something it had just begun, it is started
#        again to put that right, and the wait goes on.
# free   the hold taken away. lamp-update is left stopped: the next boot, or the reset, starts it, so a lamp that has
#        just passed does not move before its reset.
# state  one word: renamed, busy <what>, held, or free.
#
# Exit 0 done; 2 the lamp has the renamed lampOS (pai.target is a unit file, the updater's own test); 1 anything else.
# The last line says why. Its files: HOLD and CONF below; bench/remote/reset.sh and the power-off checks look for HOLD.
set -u
R=${LAMP_RECORDS:-/var/lib/lampos-update}; U=${LAMP_UNITS:-/etc/systemd/system}
HOLD=${LAMP_HOLD:-/var/lib/lamp-test/updates-held}; CONF=$U/lamp-update.service.d/zz-factory-hold.conf
WAIT_S=${WAIT_S:-900}; STEP_S=${STEP_S:-1}
renamed() { [ -f "$U/pai.target" ] && [ ! -L "$U/pai.target" ]; }
busy() {   # says what is under way; nothing: 1
  local f
  for f in journal self migration-active; do [ -e "$R/$f.json" ] && { echo "$f.json"; return 0; }; done
  [ -e "$U/.lampos-rename-fence" ] && { echo "the rename's fence"; return 0; }
  systemctl is-active -q lamp-product-migration.service && { echo lamp-product-migration.service; return 0; }
  return 1
}
free() { rm -f "$HOLD" "$CONF"; }
case ${1:-} in
hold)
  # kept for a person to look at by the updater itself: it never ends by waiting
  [ -e "$R/migration-held.json" ] && { echo "a rename was left held for review (migration-held.json): not a lamp to test"; exit 1; }
  what=""; end=$(( $(date +%s) + WAIT_S ))
  while (( $(date +%s) < end )); do
    if b=$(busy); then
      [ "$b" = "$what" ] || { what=$b; echo "waiting for lampOS's own update: $b"; }
      sleep "$STEP_S"; continue
    fi
    renamed && { echo "renamed"; exit 2; }
    mkdir -p "${HOLD%/*}" "${CONF%/*}" && : > "$HOLD" || { echo "the hold file could not be written"; exit 1; }
    printf '%s\n' "# tools/lamp-updates.sh: lampOS's updates wait while a factory run is on; the run, or the reset, takes this away." \
      "[Unit]" "ConditionPathExists=!$HOLD" > "$CONF" || { free; echo "$CONF could not be written"; exit 1; }
    systemctl daemon-reload && systemctl stop lamp-update || { free; echo "lamp-update did not stop"; exit 1; }
    if b=$(busy); then
      free; systemctl daemon-reload; systemctl start lamp-update   # its next start first puts back what was cut
      what=$b; echo "lamp-update was at work ($b): started again to finish it"
      sleep "$STEP_S"; continue
    fi
    renamed && { free; echo "renamed"; exit 2; }
    echo "held: lamp-update stopped, off until the run or the reset takes the hold away"; exit 0
  done
  echo "lampOS's own update was still going after $WAIT_S s: ${what:-unknown}"; exit 1 ;;
free) free; echo "free: lamp-update starts with the next boot or reset" ;;
state) if renamed; then echo renamed; elif b=$(busy); then echo "busy $b"; elif [ -e "$HOLD" ]; then echo held; else echo free; fi ;;
*) sed -n '2p' "$0"; exit 1 ;;
esac
