# stoplampos.sh ID — on the lamp, as root: stop lampOS (the updater first); refuses any other lamp
[ "$(hostname)" = "lamp-$1" ] || { echo "this is $(hostname), not lamp-$1"; exit 1; }
systemctl stop lamp-update
systemctl stop lampos-setup-done.path
systemctl stop lampos.target
for u in $(systemctl list-units --no-legend --plain 'lamp-*' 'lampos-*' | awk '{print $1}'); do systemctl stop "$u"; done
systemctl list-units --no-legend --plain --state=active 'lamp-*' 'lampos-*' | awk '{print "still:", $1}'
echo lampOS stopped
