# stoplampos.sh ID — on the lamp, as root, with ../tools/lamp-names.sh beside it: stop lampOS (the updater first); refuses any other lamp
[ "$(hostname)" = "lamp-$1" ] || { echo "this is $(hostname), not lamp-$1"; exit 1; }
. "$(dirname "$0")/lamp-names.sh"; [ -n "${PRE:-}" ] || { echo "no lamp-names.sh beside $0: nothing stopped"; exit 1; }
systemctl stop lamp-update
systemctl stop $DONE_PATH
systemctl stop $TARGET
all="lamp-* ${TARGET%.target}-*"; set -f   # its parts, whichever names they have, and the kit's own services
for u in $(systemctl list-units --no-legend --plain $all | awk '{print $1}'); do systemctl stop "$u"; done
systemctl list-units --no-legend --plain --state=active $all | awk '{print "still:", $1}'
echo lampOS stopped
