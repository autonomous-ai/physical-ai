# stoplampos.sh ID — on the lamp, as root, with ../tools/lamp-names.sh beside it: stop lampOS (the updater first); refuses any other lamp,
# and one whose update or rename is under way (exit 1, nothing stopped): a cut step is put back, and the third in a row refuses that build for good
[ "$(hostname)" = "lamp-$1" ] || { echo "this is $(hostname), not lamp-$1"; exit 1; }
. "$(dirname "$0")/lamp-names.sh"; [ -n "${PRE:-}" ] || { echo "no lamp-names.sh beside $0: nothing stopped"; exit 1; }
busy() {
  for f in journal self migration-active; do [ -e /var/lib/lampos-update/$f.json ] && { echo "$f.json"; return 0; }; done
  [ -e /etc/systemd/system/.lampos-rename-fence ] && { echo "the rename's fence"; return 0; }
  systemctl is-active -q lamp-product-migration.service && echo lamp-product-migration
}
b=$(busy) && { echo "lampOS is updating itself ($b): nothing stopped, wait until it is done"; exit 1; }
u=$(systemctl is-active lamp-update); systemctl stop lamp-update
b=$(busy) && { [ "$u" = active ] && systemctl start lamp-update; echo "lampOS has just begun to update itself ($b): nothing stopped, wait until it is done"; exit 1; }
systemctl stop $DONE_PATH
systemctl stop $TARGET
all="lamp-* ${TARGET%.target}-*"; set -f   # its parts, whichever names they have, and the kit's own services
for u in $(systemctl list-units --no-legend --plain $all | awk '{print $1}'); do systemctl stop "$u"; done
systemctl list-units --no-legend --plain --state=active $all | awk '{print "still:", $1}'
echo lampOS stopped
