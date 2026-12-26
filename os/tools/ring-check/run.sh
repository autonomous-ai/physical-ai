#!/usr/bin/env bash
# Every light of the ring, once: `run.sh TARGET_DIR RING_DEVICE`, as root, on a machine that is no lamp. It makes the
# user `pai`, /run/pai-bus, /var/lib/pai/light and pai-light's own unit, and leaves them there.
set -euo pipefail
cd "$(dirname "$0")/../.."
built=$(realpath "$1") device=$(realpath "$2") bin=/opt/pai-brain-trial/bin work=$(mktemp -d)
[ ! -e /dev/spidev3.0 ] || { echo "this machine has a ring" >&2; exit 1; }
chmod 755 "$work"
id pai > /dev/null 2>&1 || useradd --system pai
install -D -t $bin "$built/pai-light" "$built/examples/every_light"
install -d -o pai -g pai -m 0750 /run/pai-bus
install -d -m 0700 /var/lib/pai/light /var/lib/pai-setup
touch /var/lib/pai-setup/done
echo '{"on":true,"colour":"blue","level":3}' > /var/lib/pai/light/person.json
chmod 600 /var/lib/pai/light/person.json
echo start > "$work/scene"
systemd-run --quiet --unit ring_device "$device" "$work/film"
for _ in $(seq 50); do [ -e /dev/spidev3.0 ] && break; sleep 0.1; done
[ -c /dev/spidev3.0 ]
for role in gate sound rest; do
  unit=$role; [ $role = rest ] || unit=pai-$role
  systemd-run --quiet --unit "$unit" -p User=pai -p Group=pai $bin/every_light /run/pai-bus $role "$work/scene"
done
python3 -B -c "import sys; sys.path.insert(0, 'tools/brain-v3-arm'); import arm; print(arm.taking_over(arm.ROOT, 'pai-light'))" \
  > /etc/systemd/system/pai-light.service
systemctl daemon-reload
systemctl start pai-light
systemctl is-active pai-light
echo "the film: $work/film"
python3 -B -u tools/ring-check/every_light.py "$work/scene" "$work/film"
