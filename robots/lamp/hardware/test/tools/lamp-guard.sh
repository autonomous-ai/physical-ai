#!/bin/bash
# lamp-guard.sh state|pass — on the lamp, as root: what stands in the way of a factory reset, or of switching the lamp off.
# One line for each thing, "NO|<why>", then "GUARD|ok" or "GUARD|refused|" and all of them; exit 0 only for ok. It reads, and
# changes nothing.
# What only a pass asks for is "NOTE|<why>" with state, so that a lamp reset on the lead's word shows what it did not pass.
#
# One place for every way the bench resets a lamp or switches it off: bench/remote/reset.sh (every mode), the self-test's
# own reset (factory-run.sh), the power-off checks (bench/*/lamp-okoff.sh) and the two power-offs without a check
# (bench/cam/offnow.sh, bench/lamp-plainoff-run.sh). A caller that cannot run it, or does not get GUARD|ok, does nothing.
#
# state  the lamp itself, in every mode:
#   - an update or the rename under way. A reset or a power-off cuts it, and the third cut in a row refuses that build for good.
#   - a build newer than the installed one refused, or a mark a rename left behind: no factory reset takes them away, and the
#     lamp would never update again. A run that stopped a part in the middle of the step to 21233 did this (24 Dec).
#   - both the old and the renamed lampOS's target as units (lamp-names.sh, mixed): no update takes such a lamp.
#   - on the renamed lampOS, something at a moved store's old name that is not the move's own link. Its factory reset takes
#     the set-up marker away first, then refuses for good: no hotspot, no voice (the updater's retire-rename).
#   - the privacy slide closed, not readable, or (HAT v2) read backwards: the customer's lamp would not hear, or would hear
#     with privacy on.
# pass   and the factory record: PASS by a kit that says which one it is (KIT, frun.sh), on this board (MAC_END0), with the CPU
#        stress passed; on HAT v2 also the fan, the inputs and the board setup. HAT v1 has no fan test. On the renamed lampOS the
#        PASS is one given under it (LAMPOS_NAMES): the rename takes the speaker's level away from the unit that a lamp made
#        from an older image starts, and an earlier PASS says nothing of that.
#
# lamp-names.sh beside it says by which names (units, folders, bus) this lamp is asked: whoever sends this file sends both.
# LAMP_ROOT is a folder standing for / (a test's); LAMP_GPIO a program that reads chip 1 in place of the GPIO device,
# called as LINE:up|down..., printing one level each.
set -u
[ -f "$(dirname "$0")/lamp-names.sh" ] || { echo "GUARD|refused|no lamp-names.sh beside lamp-guard.sh: copy the kit again"; exit 1; }
. "$(dirname "$0")/lamp-names.sh"
X=${LAMP_ROOT:-}
U=$X/etc/systemd/system; R=$X/var/lib/lampos-update; E=$X/var/lib/lamp-test/factory.env
all=""
no() { echo "NO|$*"; all="${all:+$all; }$*"; }
short() { if [ "$ask" = pass ]; then no "$*"; else echo "NOTE|$*"; fi; }   # the record falls short
get() { sed -n "s/^$1=//p" "$E" 2>/dev/null | tail -1; }
renamed() { [ $PRE = pai ]; }

held=""   # said beside a wait that the bench's own hold would make endless
for f in $HELDS; do
  [ -e "$f" ] && held=" (its updates are held: lamp-updates.sh free, then switch it off and on, so that it can)"
done
under_way() {
  local f
  for f in journal self migration-active; do
    [ -e "$R/$f.json" ] && no "lampOS is updating itself ($f.json): wait until it is done$held"
  done
  [ -e "$U/.lampos-rename-fence" ] && no "the rename is under way (its fence is up): wait until it is done$held"
  systemctl is-active -q lamp-product-migration.service && no "the rename is under way (lamp-product-migration): wait until it is done"
}

left_behind() {
  local said bad once f
  [ $KIND != mixed ] || no "$MIXED"
  # Builds at or below the installed one do no harm. A record that cannot be read is no answer. A refusal because a part was
  # held still ("held") is dropped by the updater itself after a reboot, once; every other one stays (records.rs, lapse_held).
  said=$(jq -er 'if (.installed.sequence | type) != "number" then error("no installed build") else . end
    | .installed.sequence as $on | (.held_retried // []) as $again
    | [(.refused // [])[] | select(.sequence > $on)
        | {said: "\(.sequence) (\(.why // .kind // "no reason"))", once: (.kind == "held" and .retried != true and (.sequence as $s | $again | index($s)) == null)}]
    | (map(select(.once | not)), map(select(.once))) | map(.said) | join(", ")' "$R/state.json" 2>/dev/null) || no "the updater's record (state.json) cannot be read"
  { read -r bad; read -r once; } <<<"$said"
  [ -n "${bad:-}" ] && no "lampOS refused an update for good, and a reset keeps that: $bad. Flash the lamp again"
  [ -n "${once:-}" ] && no "lampOS put an update back and tries it once more after a reboot: $once. Let it do that first$held"
  [ -s "$R/self-refused" ] && no "a new updater was put back (self-refused in the updater's folder). Flash the lamp again"
  for f in held reversed kept; do
    # a lamp that has moved keeps migration-kept.json: that is its receipt
    [ $f = kept ] && renamed && continue
    [ -e "$R/migration-$f.json" ] && no "a rename was left behind (migration-$f.json): the lamp would never update again. Flash it again"
  done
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
    if what:
        print(f"{what} at the old name /{old} would stop the reset half way, for good: move it away")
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

slide() {   # open, closed, or what it says instead
  local s hat a b
  hat=$(get HAT); hat=${hat%% *}
  if [ "$hat" != v1 ] && [ "$hat" != v2 ]; then   # no run has read the board: PL4 holds its level on v2, follows the pull on v1
    read -r a b < <(levels 4:up 4:down); [ -n "${b:-}" ] || { echo "the board cannot be told"; return; }
    hat=v1; [ "$a" = "$b" ] && hat=v2
  fi
  # The early way's drop-in reads the slide right on the old names only: the rename sets it aside, with its reader.
  if [ $hat = v2 ] && { renamed || [ ! -e "$U/lamp-controls.service.d/zz-hatv2-dev.conf" ]; } &&
     ! jq -e '.privacy.active_low == false' "$PINS" >/dev/null 2>&1; then echo backwards; return; fi
  if systemctl is-active -q lamp-dev-privacy; then
    s=$(cat "$X/run/lamp-dev/privacy" 2>/dev/null)
  elif systemctl is-active -q $PRE-controls; then
    s=$(tail -1 "$BUS/controls/state/latest" 2>/dev/null |
      jq -r '.privacy | if . == null then "no slide" elif .fault then "a fault: " + (.fault | tostring) elif .muted then "closed" else "open" end' 2>/dev/null)
  elif [ $hat = v2 ]; then   # the slide's two ends: PL9 high is privacy on, between the positions too; both low is a short
    read -r a b < <(levels 9:up 4:up); case ${a:-}${b:-} in 1?) s=closed ;; 01) s=open ;; 00) s="a short, both ends low" ;; *) s="" ;; esac
  else
    read -r a < <(levels 9:up); case ${a:-} in 0) s=closed ;; 1) s=open ;; *) s="" ;; esac
  fi
  echo "${s:-nothing}"
}

record() {
  local r v at kit mac now
  r=$(get RESULT_UNSET); at=$(get RESULT_UNSET_AT)
  [ "$r" = PASS ] || short "the factory record is not PASS (${r:-no run in it})"
  if renamed && [ -z "$(get LAMPOS_NAMES)" ]; then short "the record is from before this lamp renamed itself: run factory env again"; fi
  [[ $(get SERVO_STRESS_CPU_RESULT) == PASS* ]] || short "no CPU stress PASS in the record: run factory env again"
  if [[ $(get HAT) == v2* ]]; then
    for r in FAN_TEST INPUTS HATV2_SETUP; do
      v=$(get $r); v=${v:-none}
      [[ $v == PASS* ]] || short "HAT v2 without $r=PASS in the record (${v:0:80}): run factory env again"
    done
  fi
  # The kit that gave this PASS, not one named by another run: an older copy of the kit says nothing of itself.
  kit=$(get KIT)
  [[ $kit =~ ^[0-9a-f]{7,40}(\+changed)?$ && $(get RESULT_UNSET_KIT) == "$kit $at" ]] ||
    short "the record does not say which kit gave this PASS (KIT): run factory env again with this kit (bench/frun.sh)"
  mac=$(get MAC_END0); now=$(cat "$X/sys/class/net/end0/address" 2>/dev/null)
  [ -z "$mac" ] || [ -z "$now" ] || [ "$mac" = "$now" ] || short "the record is of another board ($mac), this one is $now: run factory env again"
}

ask=${1:-}
case $ask in state|pass) ;; *) sed -n '2p' "$0"; echo "GUARD|refused|not asked for state or pass"; exit 1 ;; esac
under_way; left_behind
if renamed; then
  old=$(old_names) || no "the old names could not be read"
  while IFS= read -r l; do [ -z "$l" ] || no "$l"; done <<<"$old"
fi
s=$(slide)
case $s in
  open) ;;
  closed) no "the privacy slide is closed: open it (HAT v2: position 1), or the lamp does not hear" ;;
  backwards) no "this HAT v2 lamp reads its privacy slide backwards (v1's wiring): run factory env again" ;;
  *) no "the privacy slide cannot be told ($s)" ;;
esac
record
[ -z "$all" ] || { echo "GUARD|refused|$all"; exit 1; }
echo "GUARD|ok"
