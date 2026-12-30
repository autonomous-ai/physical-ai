#!/bin/bash
# lamp-guard.sh start|any|ship|pass — on the lamp, as root: what stands in the way of a factory reset, or of switching the lamp off.
# One line for each thing, "NO|<why>", then "GUARD|ok" or "GUARD|refused|" and all of them; exit 0 only for ok. It reads, and
# changes nothing. What only a stricter word asks for is "NOTE|<why>", so that a lamp reset on the lead's word shows what it did
# not pass. "lamp-guard.sh slide" says only how the privacy slide is, "SLIDE|open", for what may listen or look only then (measure.py).
#
# One place for every way the bench resets a lamp or switches it off: bench/remote/reset.sh (every mode), the self-test's
# own reset (factory-run.sh), the power-off checks (bench/*/lamp-okoff.sh) and the two power-offs without a check
# (bench/cam/offnow.sh, bench/lamp-plainoff-run.sh). A caller that cannot run it, or does not get GUARD|ok, does nothing.
#
# any    the lamp itself, in every mode, the lead's order for a lamp that did not pass included:
#   - an update or the rename under way. A reset or a power-off cuts it, and the third cut in a row refuses that build for good.
#     And a factory run, a servo benchmark, the wire test or a burn-in: the arm may be up.
#   - a build newer than the installed one refused, an install that was cut, or a mark a rename left behind: no factory reset
#     takes them away, and the lamp would not update again by itself. A run that stopped a part in the middle of the step to
#     21233 did this (24 Dec). By the old names only 21233 and the renamed builds count: the updater passes the others by.
#   - both the old and the renamed lampOS's target as units (lamp-names.sh, mixed): no update takes such a lamp.
#   - on the renamed lampOS, something at a moved store's old name that is not the move's own link, or an old settings folder that
#     is not a real one (lamp-names.sh, lamp_old_folders). Its factory reset takes the set-up marker away first, then refuses for
#     good: no hotspot, no voice (the updater's retire-rename).
#   - the privacy slide closed or read backwards, by the board that is there now, not the one in the record: the customer's lamp
#     would not hear, or would hear with privacy on.
# ship   for a lamp that goes to a customer on the lead's word (SHIP_VERDICT, noted after the last run), also what no word of
#        his covers: the lamp's colour said, a pro lamp's UART used, the CPU stress and the inputs passed, on HAT v2 also the fan and the board setup, all in the last run and on
#        this board (MAC_END0); a slide that can be read; the stable feed (lamp_feed); a HAT v2 on 21233 or later; and the stand of
#        the arm it has: a v2 arm on its own (by the old names with the kit's own body v2 on), and no arm on one that it cannot
#        reach. A PASS that is not this kit's needs his word as a run without one does.
# pass   and the whole record: PASS by a kit that says which one it is (KIT, frun.sh), and no self-test that failed since. On the
#        renamed lampOS the PASS is one given under it (LAMPOS_NAMES): the rename takes the speaker's level away from the unit
#        that a lamp made from an older image starts, and an earlier PASS says nothing of that.
# start  what a reset would refuse at the end of a run, asked at its beginning (factory-run.sh): the marks and the old names.
#
# lamp-names.sh beside it says by which names (units, folders, bus) this lamp is asked: whoever sends this file sends both.
# LAMP_GUARD_OWN is the unit the caller itself is in, not counted as a run that is on. LAMP_ROOT is a folder standing for / (a
# test's); LAMP_GPIO a program that reads chip 1 in place of the GPIO device, called as LINE:up|down..., printing one level each.
set -u
[ -f "$(dirname "$0")/lamp-names.sh" ] || { echo "GUARD|refused|no lamp-names.sh beside lamp-guard.sh: copy the kit again"; exit 1; }
. "$(dirname "$0")/lamp-names.sh"
X=${LAMP_ROOT:-}
U=$X/etc/systemd/system; R=$X/var/lib/lampos-update; E=$X/var/lib/lamp-test/factory.env
all=""
no() { echo "NO|$*"; all="${all:+$all; }$*"; }
ship() { case $ask in ship|pass) no "$*" ;; *) echo "NOTE|$*" ;; esac; }     # what a lamp to a customer needs, whoever says so
pass() { if [ $ask = pass ]; then no "$*"; else echo "NOTE|$*"; fi; }      # what only a pass asks for
get() { sed -n "s/^$1=//p" "$E" 2>/dev/null | tail -1; }
# Whether key $1 was written after key $2: factory-run.sh writes each at the end of the record.
after() { awk -F= -v a="$1" -v b="$2" '$1 == a { x = NR } $1 == b { y = NR } END { exit !(x > y) }' "$E" 2>/dev/null; }
renamed() { [ $PRE = pai ]; }

held=""   # said beside a wait that the bench's own hold would make endless
for f in $HELDS; do
  [ -e "$f" ] && held=" (its updates are held: lamp-updates.sh free, then switch it off and on, so that it can)"
done
under_way() {
  local f u
  for u in factory-run servo-bench servo-bench-loop wire-test lamp-burn-in; do
    [ $u != "${LAMP_GUARD_OWN:-}" ] && systemctl is-active -q $u && no "$u is on, and the arm may be up: let it end, or systemctl stop $u"
  done
  for f in journal self migration-active; do
    [ -e "$R/$f.json" ] && no "lampOS is updating itself ($f.json): wait until it is done$held"
  done
  [ -e "$U/.lampos-rename-fence" ] && no "the rename is under way (its fence is up): wait until it is done$held"
  systemctl is-active -q lamp-product-migration.service && no "the rename is under way (lamp-product-migration): wait until it is done"
  case $(systemctl is-active lamp-update-apply.service) in active|activating) no "lampOS is writing a build's settings (lamp-update-apply): wait a minute" ;; esac
}

left_behind() {
  local said bad once cut past f b began back how
  [ $KIND != mixed ] || no "$MIXED"
  # Builds at or below the installed one do no harm. A record that cannot be read is no answer. The updater tries again by itself,
  # once, a build refused because a part was held still ("held", records.rs, lapse_held), and on the renamed lampOS one whose
  # part did not start, while that try is armed (retry_for). By the old names it also refuses the rename for good while an
  # install that was cut has left work open (migration/job.rs, ready_for). There it goes to 21233 from any build before it, and from
  # there to the renamed ones, all above 21525 (job/automatic.rs): only their refusals stop it.
  said=$(jq -er --argjson renamed $(renamed && echo true || echo false) 'if (.installed.sequence | type) != "number" then error("no installed build") else . end
    | . as $s | .installed.sequence as $on | (.held_retried // []) as $again
    | [(.refused // [])[] | select(.sequence > $on) | .sequence as $n
        | {said: "\(.sequence) (\(.why // .kind // "no reason"))", stops: ($renamed or $n == 21233 or $n > 21525), once: (.retried != true and
            ((.kind == "held" and ($again | index($n)) == null) or ($renamed and .kind == "part_unwell"
              and $s.startup.armed == true and $s.startup.target.sequence == $n and ($s.spent_through // 0) < $n)))}]
    | (map(select(.stops and (.once | not))), map(select(.stops and .once)) | map(.said) | join(", ")),
      (if ($renamed | not) and ($s.systemd_owed == true or ($s.settings_writing // {}) != {} or $s.startup != null) then "cut" else "" end),
      (map(select(.stops | not) | .said) | join(", "))' \
    "$R/state.json" 2>/dev/null) || no "the updater's record (state.json) cannot be read"
  { read -r bad; read -r once; read -r cut; read -r past; } <<<"$said"
  [ -z "${past:-}" ] || echo "NOTE|lampOS refused $past and goes on past it, to 21233: nothing to do"
  # its owner's retry in the app (update.check, retry) takes a refusal back: records.rs, forget_refusal
  if [ -n "${bad:-}" ] && renamed; then no "lampOS refused an update, and a reset keeps that: $bad. It takes a newer build by itself, or this one when the app asks it to try again$held; or flash the lamp again"
  elif [ -n "${bad:-}" ]; then no "lampOS refused an update, and a reset keeps that: $bad. It takes it only when the app asks it to try again$held; or flash the lamp again"; fi
  [ -n "${once:-}" ] && no "lampOS put an update back and tries it once more after a reboot: $once. Let it do that first$held"
  [ -n "${cut:-}" ] && no "an install of lampOS was cut and has left work open in state.json: this lamp would never take the rename. Flash it again"
  # A new lamp-update put back on another boot than it began on is taken once more (own.rs, refused_for_good): a pulled plug does that.
  how=once
  while read -r b || [ -n "$b" ]; do
    began=$(awk -v b="$b" '$1 == b { print $2 }' "$R/self-began" 2>/dev/null); back=$(awk -v b="$b" '$1 == b { print $2 }' "$R/self-put-back" 2>/dev/null)
    if grep -qxF -- "$b" "$R/self-retried" 2>/dev/null || [ -z "$began" ] || [ -z "$back" ] || [ "$began" = "$back" ]; then how=never; fi
  done < <(cat "$R/self-refused" 2>/dev/null)
  if [ -s "$R/self-refused" ]; then
    if [ $how = once ]; then no "a new lamp-update was put back at a power cut, and is taken once more: let the lamp update itself first$held"
    else no "a new lamp-update was put back for good (self-refused in the updater's folder). Flash the lamp again"; fi
  fi
  [ -e "$R/migration-held.json" ] && no "a rename was left behind for a person to look at (migration-held.json): the lamp would never update again. Flash it again"
  # On a lamp that has moved, migration-kept.json is the receipt, and an earlier try that was put back counts for nothing any more.
  if renamed && [ -e "$R/migration-kept.json" ]; then return; fi
  [ -e "$R/migration-reversed.json" ] && no "a rename was put back (migration-reversed.json): lampOS tries it again after 6 hours if it had stopped nothing yet, else never. Let the lamp try$held, or flash it again"
  ! renamed && [ -e "$R/migration-kept.json" ] && no "a rename was left behind (migration-kept.json): the lamp would never update again. Flash it again"
}

old_names() {   # the renamed lampOS only: every old name is the lamp's own on the others
  python3 - "${X:-/}" <<'PY'
# STORES in the updater's private_stores.rs, the same 62 names in 23970 and 25181, and its own test of them
# (remaining_originals, is_pointer, present): only nothing, or root's relative link to the new name, lets a reset through.
import json, os, re, stat, sys
root = sys.argv[1]
state = """actions locks memory eyes seen policy peek schedule tasks skills-state cloud services control bridge apps-state
 apps-staging output-caps body agents hermes hermes.old hermes.new hermes-gateway openclaw openclaw.old openclaw.next
 openclaw.interrupted openclaw.interrupted-id codex claude setup/done setup/first-update""".split()
data = "voice light consent skills skills-dev selftest".split()
etc = """body/lamp.env person voice policy/jev.key skills/store.env zone.env setup/backend.json setup/display-name setup/voice
 setup/character setup/energy setup/language setup/quiet-hours setup/reports.json setup/wifi-setup.json sysstat-on
 skills/store-key.pub robot.toml ROBOT.md""".split()
UNITS = "etc/systemd/system/"
dropins = ["peek.service.d/monitor.conf", "cmedia-speaker.service.d/zz-factory-speaker.conf",
           "cmedia-speaker.service.d/zzz-loudness-boost.conf"]
pairs = [(f"var/lib/lampos-{n}", f"var/lib/pai-{n}") for n in state] + \
        [(f"var/lib/lampOS/{n}", f"var/lib/pai/{n}") for n in data] + \
        [(f"etc/lampOS/{n}", f"etc/pai/{n}") for n in etc] + \
        [("opt/lampOS/apps", "opt/pai/apps"), ("etc/lampos/decisions.key", "etc/pai/decisions.key")] + \
        [(f"{UNITS}lamp-{n}", f"{UNITS}pai-{n}") for n in dropins]


def on(name):
    return os.path.join(root, name)


def moves_link(old, new):
    """The link the move left: root's, relative, exactly this text. Never for a unit's drop-in."""
    try:
        return not old.startswith(UNITS) and stat.S_ISLNK(os.lstat(on(old)).st_mode) and \
            os.lstat(on(old)).st_uid == os.geteuid() and os.readlink(on(old)) == os.path.relpath(new, os.path.dirname(old))
    except OSError:
        return False


def there(old):
    """What is at the old name, or None. A link or a file on the way there counts too: the updater refuses both."""
    at = root
    for part in old.split("/"):
        at = os.path.join(at, part)
        try:
            mode = os.lstat(at).st_mode
        except FileNotFoundError:
            return None
        except OSError as e:
            return f"not readable ({e.strerror})"
        if stat.S_ISLNK(mode):
            return "another link" if at == on(old) else f"below a link ({at})"
    return "a real folder" if stat.S_ISDIR(mode) else "a real file"


def usable_pair():
    """An old robot profile the new lampOS cannot use was left there by the move, and stops nothing."""
    try:
        if not all(stat.S_ISREG(os.lstat(on(f"etc/lampOS/{n}")).st_mode) for n in ("robot.toml", "ROBOT.md")):
            return False
        text = open(on("etc/lampOS/robot.toml"), errors="replace").read()
    except OSError:
        return False
    parts = set(re.findall(r"^\s*\[(\w+)\]", text, re.M))
    return bool(re.search(r"^\s*id\s*=\s*[\"']lamp[\"']", text, re.M)) and \
        parts >= {"voice", "ears", "eyes", "body", "light", "air", "expression", "controls"}


if not usable_pair():
    pairs = [p for p in pairs if p[0] not in ("etc/lampOS/robot.toml", "etc/lampOS/ROBOT.md")]
try:
    apps = [n for n in os.listdir(on("var/lib/private")) if n.startswith("lampapp-")]
except OSError:
    apps = []
pairs += [(f"var/lib/private/{n}", f"var/lib/private/paiapp-{n[8:]}") for n in apps]
for old, new in pairs:
    what = None if moves_link(old, new) else there(old)
    if what:   # what lies below a link is not the thing to move: the folder is (below, or lamp_old_folders)
        print(f"{what} at the old name /{old} would stop the reset half way, for good" + ("" if what.startswith("below") else ": move it away"))
for name in sorted(n for n in os.listdir(on("var/lib")) if n.startswith(".pai-rename")):
    print(f"the rename's work folder /var/lib/{name} was left behind: a reset would stop half way, for good")
receipt = on("var/lib/lampos-update/rename-data.json")
if os.path.lexists(receipt):
    try:
        phase = json.load(open(receipt))["phase"]
    except (OSError, ValueError, KeyError, TypeError):
        phase = "not readable"
    if phase != "Committed":
        print(f"the rename's receipt says {phase}, not Committed: a reset would stop half way, for good")
PY
}

levels() {   # chip 1's lines, as inputs: "9:up 4:up" prints a level each; nothing when one cannot be read within 3 s
  if [ -n "${LAMP_GPIO:-}" ]; then "$LAMP_GPIO" "$@"; return; fi
  python3 - "$@" 2>/dev/null <<'PY'
import fcntl, os, struct, sys, time


def iowr(nr, size):
    return (3 << 30) | (size << 16) | (0xB4 << 8) | nr


def level(line, pull):
    req = bytearray(592)                                        # struct gpio_v2_line_request
    struct.pack_into("<I", req, 0, line)
    req[256:266] = b"lamp-guard"
    struct.pack_into("<Q", req, 288, 1 << 2 | (1 << 8 if pull == "up" else 1 << 9))    # an input, never driven
    struct.pack_into("<I", req, 560, 1)
    chip = os.open("/dev/gpiochip1", os.O_RDWR)
    try:
        fcntl.ioctl(chip, iowr(0x07, 592), req)
    finally:
        os.close(chip)
    fd = struct.unpack_from("<i", req, 588)[0]
    try:
        time.sleep(0.005)
        vals = bytearray(struct.pack("<QQ", 0, 1))
        fcntl.ioctl(fd, iowr(0x0E, 16), vals)
        return struct.unpack_from("<Q", vals, 0)[0] & 1
    finally:
        os.close(fd)


out, end = [], time.monotonic() + 3
for arg in sys.argv[1:]:
    line, pull = arg.split(":")
    while True:
        try:
            out.append(level(int(line), pull))
            break
        except OSError:                                         # another program has the line for a moment
            if time.monotonic() > end:
                sys.exit(1)
            time.sleep(0.1)
print(*out)
PY
}

slide() {   # BOARD: the one that is there now; SLIDE: open, closed, backwards, or what it says instead
  local s="" a b
  # PL4 holds its level on a HAT v2 and follows the pull on a v1: a HAT, or a card, can have been changed since the record. The
  # early way's reader holds the line (HAT v2); then, and wherever it cannot be read, the record says it.
  read -r a b < <(levels 4:up 4:down)
  if [ -n "${b:-}" ]; then BOARD=v1; [ "$a" = "$b" ] && BOARD=v2; else BOARD=$(get HAT); BOARD=${BOARD%% *}; fi
  case $BOARD in v1|v2) ;; *) SLIDE="the board cannot be told"; return ;; esac
  # each board's wiring reads the other's slide the wrong way round
  if [ $BOARD = v2 ]; then lamp_slide_v2 || { SLIDE=backwards; return; }
  elif lamp_slide_v2; then SLIDE=backwards; return; fi
  if systemctl is-active -q lamp-dev-privacy; then
    s=$(cat "$X/run/lamp-dev/privacy" 2>/dev/null)
  elif systemctl is-active -q $PRE-controls; then
    s=$(tail -1 "$BUS/controls/state/latest" 2>/dev/null |
      jq -r '.privacy | if . == null then "no slide" elif .fault then "a fault: " + (.fault | tostring) elif .muted then "closed" else "open" end' 2>/dev/null)
  elif [ $BOARD = v2 ]; then   # the slide's two ends: PL9 high is privacy on, between the positions too; both low is a short
    read -r a b < <(levels 9:up 4:up); case ${a:-}${b:-} in 1?) s=closed ;; 01) s=open ;; 00) s="a short, both ends low" ;; *) s="" ;; esac
  else
    read -r a < <(levels 9:up); case ${a:-} in 0) s=closed ;; 1) s=open ;; *) s="" ;; esac
  fi
  SLIDE=${s:-nothing}
}

# Whether the kit's own body v2 (tools/body-v2) is on this lamp and can start: its drop-in, its program, and poses of the calibration that
# lamp.env has, which a run writes again after a new one.
own_body_on() {
  local b=$X/opt/hw-first/body-v2
  [ -f "$U/lamp-body.service.d/zz-hw-body-v2.conf" ] && [ -x "$b/lamp-body" ] && [ -s "$b/stand.env" ] &&
    [ "$(sed -E 's/--stand [0-9,]+//' "$b/stand.env")" = "$(grep '^BODY_POSES=' "$ENV_FILE" 2>/dev/null | sed -E 's/--stand [0-9,]+//')" ]
}

# ship: the lead's word is for the result he was told of, so it counts only when it was noted after it.
lead_since() {
  [ $ask != ship ] || { [[ $(get SHIP_VERDICT) == "lead ships"* ]] && after SHIP_VERDICT $1; } ||
    no "the lead has given no ship verdict since that result (SHIP_VERDICT=lead ships ...)"
}

record() {
  local r v at kit mac now
  # An internal lamp never goes to a customer, whatever it passed and whoever asks (the hardware lead, 25 Dec, lamp-a024).
  # The colour goes to the database with the lamp: the lead's word for it, never an older kit's default (28 Dec, lamp-color.sh).
  v=$(get LAMP_COLOR); case ${v:-none} in
    none|"not said"*|ask|charcoal) [ -n "$(get LAMP_COLOR_SAID)" ] || ship "nobody has said this lamp's colour (the record: ${v:-none}): ask the lead, then bench/color.sh ID IP COLOUR" ;; esac
  # A pro lamp has the UART connector: its login was used through the cable (the hardware lead, 28 Dec, bench/uart-test.sh).
  case $(get LAMP_COLOR) in *pro*) v=$(get UART_TEST); v=${v:-none}
    [[ $v == PASS* ]] || ship "a pro lamp whose UART has not passed (${v:0:90}): the cable on pins 8, 10 and GND, then bench/uart-test.sh ID IP" ;; esac
  v=$(get INTERNAL_USE); [ -z "$v" ] || ship "marked in its record as an internal lamp, it never ships (${v:0:120})"
  r=$(get RESULT_UNSET); at=$(get RESULT_UNSET_AT); kit=$(get KIT)
  # The kit that gave the PASS, not one named by another run: an older copy of the kit says nothing of itself.
  if [ "$r" != PASS ]; then
    pass "the factory record is not PASS (${r:-no run in it})"; lead_since RESULT_UNSET_AT
  elif ! [[ $kit =~ ^[0-9a-f]{7,40}(\+changed)?$ && $(get RESULT_UNSET_KIT) == "$kit $at" ]]; then
    pass "the record does not say which kit gave this PASS (KIT): run factory env again with this kit (bench/frun.sh)"; lead_since RESULT_UNSET_AT
  fi
  r=$(get RESULT_SELFTEST)
  if [[ $r == FAIL* ]] && after RESULT_SELFTEST RESULT_UNSET_AT; then
    pass "the self-test since that run did not pass (${r:0:120}): run it, or factory env, again"; lead_since RESULT_SELFTEST_AT
  fi
  if renamed && [ -z "$(get LAMPOS_NAMES)" ]; then pass "the record is from before this lamp renamed itself: run factory env again"; fi
  v=$(get SERVO_STRESS_CPU_RESULT); v=${v:-none}
  [[ $v == PASS* ]] || ship "no CPU stress PASS in the record (${v:0:80}): run factory env again"
  for r in INPUTS $([ "$BOARD" = v2 ] && echo FAN_TEST HATV2_SETUP); do
    v=$(get $r); v=${v:-none}
    [[ $v == PASS* ]] || ship "no $r=PASS in the record (${v:0:80}): run factory env again"
  done
  v=$(get HAT); case $BOARD in v1|v2) [ "${v%% *}" = "$BOARD" ] || ship "the record is of a HAT ${v:-that no run has read}, and this lamp has a HAT $BOARD: run factory env again" ;; esac
  if [ "$BOARD" = v2 ] && ! renamed; then      # as the run refuses it at its start
    v=$(jq -r .installed.sequence "$R/state.json" 2>/dev/null)
    [ "$v" -ge 21233 ] 2>/dev/null || ship "a HAT v2 lamp ships on 21233 or later, and this one is on ${v:-an unknown build}. It needs no new card: sudo bash /home/orangepi/lamp-updates.sh free, then off and on, and it updates itself in about 10 minutes. Then factory env once more"
  fi
  if ! renamed && [[ $(get ARM) == v2* ]] && ! own_body_on; then   # no lampOS by the old names holds its stand
    ship "this lamp has a v2 arm, lampOS by its old names stands it with the head to the table, and the kit's own body v2, which holds it on 21233, is not on or has no poses of this calibration: hands off, then tools/body-v2/put.sh ID IP on"
  fi
  # Body v2 is what new lamps ship with (the lead, 30 Dec). One that was tested on an older card and has updated itself since stands on
  # the v1 stand, its head to the table (lamp-0a1f), and nothing else says so.
  v=$(lamp_head_limits "$(get SERVO_CAL)")
  case $(lamp_stand_is "$v") in
    v1-stand) ! renamed || ship "this lamp has a v2 arm and stands on the v1 stand, its head to the table: hands off, then bench/stand.sh ID IP, or factory env again" ;;
    too-far) ship "the stand in lamp.env is out of the reach of this $(lamp_arm "$v") arm (head pitch servo $v), so another arm's: run factory env again, which measures its own" ;;
  esac
  [[ $(get ARM) != v1* ]] || echo "NOTE|a v1 arm: new lamps ship with body v2"
  mac=$(get MAC_END0); now=$(cat "$X/sys/class/net/end0/address" 2>/dev/null)
  if [ -z "$now" ]; then ship "this board's end0 address cannot be read, so nothing says that the record is its own"
  elif [ -z "$mac" ]; then ship "the record does not say which board it is of (MAC_END0): run factory env again"
  elif [ "$mac" != "$now" ]; then ship "the record is of another board ($mac), this one is $now: run factory env again"; fi
  v=$(lamp_feed); [ -z "$v" ] || ship "$v"
  v=$(get SERVO_RELEASED); [[ $v != NO* ]] || echo "NOTE|the last run did not let the servos go (${v:0:120}): they may be holding, and hot"
}

ask=${1:-}; BOARD=""; SLIDE=""
case $ask in start|any|ship|pass) ;; slide) slide; echo "SLIDE|$SLIDE"; exit 0 ;; *) sed -n '2p' "$0"; echo "GUARD|refused|not asked for start, any, ship or pass"; exit 1 ;; esac
[ $ask = start ] || under_way
left_behind
if renamed; then
  old=$(old_names) || no "the old names could not be read"
  while IFS= read -r l; do [ -z "$l" ] || no "$l"; done <<<"$old"
  for l in $(lamp_old_folders); do
    no "$l is not a folder of its own: after lampOS's next update the lamp's factory reset would stop half way, for good. Factory env and a bench reset put it right, or by hand: sudo bash lamp-names.sh mend"
  done
fi
if [ $ask != start ]; then
  slide
  case $SLIDE in
    open) ;;
    closed) no "the privacy slide is closed: open it (HAT v2: position 1), or the lamp does not hear" ;;
    backwards) no "this HAT $BOARD lamp reads its privacy slide backwards ($([ $BOARD = v2 ] && echo v1 || echo v2)'s wiring): run factory env again" ;;
    *) ship "the privacy slide cannot be told ($SLIDE)" ;;
  esac
  record
fi
[ -z "$all" ] || { echo "GUARD|refused|$all"; exit 1; }
echo "GUARD|ok"
