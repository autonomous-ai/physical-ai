#!/bin/bash
# arm-stand.sh ID look|set — on the lamp, as root: whether lampOS stands this lamp the way its arm needs, and with "set" puts a v2 arm
# on its own stand. bench/stand.sh sends it there. HANDS OFF the lamp for set: the arm folds, and stands up again.
#
# New lamps ship with lamp body v2 (the hardware lead, 30 Dec 2026: "from now on hw team ship body v2 by default"), and factory env writes
# its stand by itself on every lampOS that holds it. A lamp that was tested on an older card and has updated itself since stands on the v1
# stand, its head to the table (lamp-0a1f, 30 Dec): lampOS puts that right only with the update after the one that renamed it
# (migration/host/body_v2.rs, give_low_stand). This does it in half a minute, without a new run. For a lamp that ships, factory env again
# is the way: it writes the stand and gives the PASS.
#
# It does a v1 arm no harm (the lead, the same day): which arm it is, the servos themselves say, read here with the body stopped, not out of
# a record. A v1 arm is never given a v2 stand, which it misses by 357 counts at the least, and a v2 arm only when its head servo holds the
# stand with 20 counts to spare, as lampOS's own body asks. A body that is not well on it gets the old lamp.env back.
#
# Says one line: "STAND|ok|...", "STAND|wrong|..." (look only) or "STAND|no|<why>" (nothing changed, or all of it put back), and RECORD
# KEY=value lines for the lamp's record. Exit 0 only for ok. LAMP_ROOT is a folder standing for / (a test's).
set -u
ID=${1:-}; DO=${2:-}; HERE=$(cd "$(dirname "$0")" && pwd); X=${LAMP_ROOT:-}
LOWER_SHOULDER=431 LOWER_ELBOW=1 LOWER_PITCH=-994   # the lower stand from rest, posed by the hardware lead (14 Dec 2026)
end() { echo "STAND|$1|$2"; [ "$1" = ok ]; exit; }
[[ $ID =~ ^[0-9a-f]{4}$ && $DO =~ ^(look|set)$ ]] || { sed -n '2,3p' "$0"; exit 2; }
[ "$(hostname)" = "lamp-$ID" ] || end no "this lamp is $(hostname), not lamp-$ID"
[ -f "$HERE/lamp-names.sh" ] || end no "no lamp-names.sh beside arm-stand.sh: copy the kit again"
. "$HERE/lamp-names.sh" || end no "$MIXED"
BODY=$PRE-body
stand() { grep '^BODY_POSES=' "$ENV_FILE" | grep -oE -- '--stand [0-9,]+' | head -1 | cut -d' ' -f2; }
# by the last calibration in the record: enough to look, and to leave a lamp alone that is right
lim=$(lamp_head_limits "$(sed -n 's/^SERVO_CAL=//p' "$X/var/lib/lamp-test/factory.env" 2>/dev/null | tail -1)")
is=$(lamp_stand_is "$lim")
if [ $PRE != pai ]; then
  [ -f "$X/etc/systemd/system/lamp-body.service.d/zz-hw-body-v2.conf" ] && end ok "the kit's own body v2 is on (tools/body-v2), and holds a v2 arm's stand"
  [ "$is" = fits ] && end ok "a $(lamp_arm "$lim") arm on its own stand ($(stand))"
  end no "lampOS by its old names knows no v2 arm: on 21233 factory env puts the kit's own body v2 on; an older card is flashed again, or the lamp updates itself first"
fi
case $is in
  fits) if [ $DO = look ] || systemctl is-active -q $BODY; then end ok "a $(lamp_arm "$lim") arm on its own stand already ($(stand)): nothing changed"; fi ;;
  v1-stand) [ $DO = set ] || end wrong "a v2 arm on the v1 stand ($(stand)), its head to the table" ;;
  too-far) [ $DO = set ] || end wrong "a stand ($(stand)) that this $(lamp_arm "$lim") arm cannot reach (head pitch servo $lim): factory env again" ;;
  none) end no "no poses in $ENV_FILE: factory env comes first" ;;
  *) [ $DO = set ] || end no "the record does not say which arm this is" ;;
esac

[ "$(id -u)" = 0 ] || end no "run as root"
for u in factory-run servo-bench servo-bench-loop wire-test lamp-burn-in; do systemctl is-active -q $u && end no "$u is on: let it end first"; done
[ ! -e "$X/run/lamp-test/hold-body" ] || end no "the lamp's body is held off (a benchmark, the wire test, or hands on the arm): switch the lamp off and on first"
for f in journal self migration-active; do [ ! -e "$X/var/lib/lampos-update/$f.json" ] || end no "lampOS is updating itself ($f.json): wait until it is done"; done
for u in lamp-update-apply pai-settings-stage; do case $(systemctl is-active $u.service) in active|activating) end no "lampOS is writing a build's settings ($u): wait a minute" ;; esac; done
bin=$(systemctl show -p ExecStart --value $BODY | grep -o 'path=[^ ;]*' | head -1 | cut -d= -f2)
[[ -x $bin && $("$bin" --help 2>&1) == *'--body v2'* ]] || end no "this lampOS's body has no --body v2: let the lamp update itself first"

on=no; case $(systemctl is-active $BODY) in active|activating|reloading) on=yes ;; esac     # on, or just coming up
up() { [ $on = no ] || { systemctl reset-failed $BODY 2>/dev/null; systemctl start $BODY; }; }   # as it was found
systemctl stop $BODY
case $(systemctl is-active $BODY) in inactive|failed) ;; *) up; end no "$BODY did not stop: the servos were not read" ;; esac
out=$(python3 "$HERE/servo-calibrate.py" check 2>&1); rc=$?
lim=$(sed -n 's/^servo-calibrate: limits .*head pitch \([0-9]*-[0-9]*\).*/\1/p' <<<"$out" | tail -1); arm=$(lamp_arm "$lim"); is=$(lamp_stand_is "$lim")
if [ $is = too-far ]; then     # not started again: lampOS's body refuses such a stand by itself, and nothing here sends the arm there
  end no "a stand ($(stand)) that this $arm arm cannot reach (head pitch servo $lim), so another arm's: its body is left off. Factory env measures this arm's own"
fi
if [ $rc = 3 ]; then up; end no "the servos ask for a calibration: $(sed -n 's/^RECORD SERVO_CAL_NEEDED=yes (\(.*\))$/\1/p' <<<"$out"). Factory env again"; fi
[ $rc = 0 ] && [ $arm != unknown ] || { up; end no "the servos did not say which arm this is (head pitch servo ${lim:-not read}): $(tail -1 <<<"$out")"; }
echo "RECORD ARM=$arm (head pitch servo $lim)"
[ $is = v1-stand ] || { up; end ok "a $arm arm on its own stand ($(stand)): nothing changed"; }

E=$(readlink -f "$ENV_FILE")   # the file itself, when a link leads to it
get() { grep '^BODY_POSES=' "$E" | grep -oE -- "--$1 [0-9,]+" | head -1 | cut -d' ' -f2; }
IFS=, read -r pitch _ _ <<<"$(get home)"; IFS=, read -r shoulder elbow <<<"$(get folded-arm)"; IFS=, read -r _ roll yaw _ <<<"$(get stand)"
for v in "${pitch:-}" "${roll:-}" "${yaw:-}" "${shoulder:-}" "${elbow:-}"; do [[ $v =~ ^[0-9]{1,4}$ ]] || { up; end no "no --home, --folded-arm and --stand in $E"; }; done
new=$((pitch + LOWER_PITCH)),$roll,$yaw,$((shoulder + LOWER_SHOULDER)),$((elbow + LOWER_ELBOW))
(( pitch + LOWER_PITCH >= ${lim%-*} + 20 )) || { up; end no "its own stand wants the head at $((pitch + LOWER_PITCH)), and its servo goes $lim: factory env with CALIBRATE=yes, the head moved all the way up"; }
old=$E.before-v2-stand-$(date +%Y%m%d%H%M%S)
cp -p "$E" "$old" || { up; end no "$old could not be written"; }
back() { cp -p "$old" "$E"; [ ! -e "$old.pending" ] || mv "$old.pending" "$E.v2-stand-pending"; up; end no "$1. The old lamp.env is back"; }
# lampOS's note of a stand it has just lowered holds the lamp.env of before, and an update could put that one back over this
[ ! -e "$E.v2-stand-pending" ] || mv "$E.v2-stand-pending" "$old.pending"
cp -p "$old" "$E.new" && sed -E -e "/^BODY_POSES=/s/--stand [0-9,]+/--stand $new/" -e '/^BODY_POSES=.* --body v2/!s/^(BODY_POSES=".*)"$/\1 --body v2"/' "$old" >"$E.new" && mv "$E.new" "$E" || back "lamp.env could not be written"
[ "$(lamp_stand_is "$lim") $(stand)" = "fits $new" ] || back "lamp.env did not take the stand $new"
if [ $on = yes ]; then
  since=$(date '+%F %T'); up
  n=$(systemctl show $BODY -p NRestarts --value)
  for i in $(seq "${WELL_S:-30}"); do      # on its feet after 10 s at the latest, and from then on without a break
    sleep 1; now=$(systemctl is-active $BODY)
    why=$(journalctl -u $BODY --since "$since" -o cat --no-pager 2>/dev/null | grep -m1 -E 'stand pitch [0-9]+ is (under the head|outside its head pitch servo)')
    [ -z "$why" ] && { [ "$now" = active ] || { [ "$now" = activating ] && [ "$i" -le 10 ]; }; } && [ "$(systemctl show $BODY -p NRestarts --value)" = "$n" ] ||
      back "$BODY was not well on the stand $new (${why:-$now; see journalctl -u $BODY})"
  done
fi
echo "RECORD BODY_V2_STAND=$new (the lower stand, head pitched up; --body v2), given by arm-stand.sh $(date '+%F %T %z')"
echo "RECORD $(grep '^BODY_POSES=' "$E")"
end ok "a v2 arm, on its own stand now ($new)$([ $on = yes ] || echo ": its body is off, as it was, and takes it at its next start")"
