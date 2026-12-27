#!/usr/bin/env bash
# usage: run.sh OLD_ARTIFACT OLD_TREE OUT -- see README.md. On a throwaway ARM64 build machine only.
set -euo pipefail
[[ $(uname -sm) == 'Linux aarch64' ]]
here=$(cd "$(dirname "$0")" && pwd)
old=$(realpath "$1") old_tree=$(realpath "$2")
mkdir -p "$3"; out=$(realpath "$3")
work=$(mktemp -d)
openssl genpkey -algorithm ed25519 -outform DER | base64 -w0 > "$work/key"
commit() { git -C "$1" rev-parse HEAD; }
bash "$here/feed.sh" "$old" "$old_tree" 90001 "$(commit "$old_tree")" "$work/key" "$work/feed/old" /feed/old

docker build -q -t rehearsal-blank - <<'DOCKER'
FROM docker.io/library/debian:bookworm
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
    systemd-sysv dbus python3 libasound2 libstdc++6 libgomp1 ca-certificates tzdata iproute2 procps diffutils \
    && rm -rf /var/lib/apt/lists/* && truncate -s 0 /etc/machine-id && mkdir -p /etc/lampOS/update \
    && for g in i2c gpio; do groupadd -f -r $g; done
DOCKER
# install NAME FROM: the build's own installer, as the imager runs it. Its models come from the public store.
install() {
    docker rm -f "at-$1" >/dev/null 2>&1 || true
    docker run --name "at-$1" --hostname lamp-7071 -e SYSTEMD_OFFLINE=1 -v "$work/feed:/feed:ro" "$2" sh -c "
        install -m 0644 /feed/$1/key.pub /etc/lampOS/update/key.pub &&
        /feed/$1/lamp-update install --channel-url file:///feed/$1/ --channel rehearsal --setup on" 2>&1 | tee "$out/install-$1.log" | tail -25
    docker commit "at-$1" "rehearsal-$1" >/dev/null
}
install old rehearsal-blank
root=$work/lamp
sudo install -d -o root -g root -m 0755 "$root"
cid=$(docker create rehearsal-old /sbin/init)
docker export "$cid" | sudo tar --numeric-owner -xf - -C "$root"
docker rm "$cid" >/dev/null
echo lamp-7071 | sudo tee "$root/etc/hostname" >/dev/null
sudo mkdir "$root/rehearsal"
sudo cp "$here/interrupted.py" "$here/../brain-v3-arm/lamp_side.py" "$here/guest.py" "$here/standin.py" "$here/ready.py" "$root/rehearsal/"
sudo tee "$root/etc/systemd/system/rehearsal.service" >/dev/null <<UNIT
[Unit]
Description=The rehearsal
Requires=dbus.socket
Wants=basic.target
After=dbus.socket basic.target
FailureAction=poweroff
[Service]
Type=simple
RemainAfterExit=yes
ExecStart=/usr/bin/python3 -I -u /rehearsal/ready.py
StandardOutput=append:/rehearsal/console.log
StandardError=inherit
UNIT
guest() { sudo -n nsenter -t "$GUEST_PID" -m -p -u -i -n -r -- /bin/sh -c 'cd /; exec "$@"' sh "$@"; }
diagnose() {
    sudo tail -40 "$root/rehearsal/console.log" || true
    tail -40 "$out/boot.log" || true
    if [[ -n ${GUEST_PID:-} ]]; then
        guest systemctl --failed || true
        guest python3 -c 'import pathlib, json
for f in ("/var/lib/pai/voice/mute/record.json", "/var/lib/pai-gate/mute.json"):
 p=pathlib.Path(f)
 print(f, json.loads(p.read_bytes())["muted"] if p.exists() else "absent")' || true
    fi
}
trap diagnose ERR
boot() {
    sudo timeout -k 15s 1500s systemd-nspawn --directory="$root" --machine="rehearsal-lamp" --boot --settings=no \
        --register=no --private-network --resolv-conf=off --link-journal=no --console=pipe \
        systemd.unit=rehearsal.service > "$out/boot.log" 2>&1 &
    guest_job=$!
    GUEST_PID=$(sudo bash -c 'for round in {1..120}; do for f in /proc/[0-9]*/root; do
        if [[ $f -ef "$1" && -f $f/run/rehearsal-ready ]]; then p=${f%/root}; echo "${p#/proc/}"; exit; fi
        done; sleep 1; done; exit 1' _ "$root")
    export GUEST_PID
    guest systemctl is-active pai.target pai-body.service
    guest systemctl is-active --quiet pai-body.service
    guest cat /proc/sys/kernel/random/boot_id
}
stop() { guest systemctl poweroff; wait "$guest_job"; }
export PATH="$here:$PATH"
lamp=$here/../brain-v3-arm/on-my-lamp.sh
check() { "$lamp" check lamp-7071; }
trial() {
    if [[ ${1:-} == dropped ]]; then
        if printf 'yes\n' | DISCONNECT=yes "$lamp" on --newest lamp-7071; then return 1; fi
        guest test -f /run/rehearsal-dropped
        for tick in {1..120}; do
            if ! guest systemctl is-active --quiet pai-home-switch.service; then break; fi
            sleep 1
        done
        guest cat /run/pai-home-switch/result
    else
        printf 'yes\n' | "$lamp" on --newest lamp-7071
    fi
    sleep 35
    check
    guest test -f /run/pai-b-arm/placed
    for unit in pai-body.service lamp-update.service lamp-update-back.timer lamp-update-back.service; do
        guest systemctl show -p LoadState -p ActiveState "$unit"
        [[ $(guest systemctl show -p LoadState --value "$unit") == masked ]]
        [[ $(guest systemctl show -p ActiveState --value "$unit") == inactive ]]
    done
    guest tar -tf /var/backups/pai-brain-v3/before.tar > "$out/packed"
    for kept in pai-hermes/.hermes/memories pai-openclaw/state pai-tasks/.harness/auth pai/skills/handmade pai-tasks/.local/share/harness/cli/data; do
        grep -Fx "var/lib/$kept/rehearsal-proof" "$out/packed"
    done
    [[ $(grep -c /rehearsal-proof "$out/packed") == 5 ]]
    guest grep -Eq '"muted":[[:space:]]*true' /var/lib/pai-gate/mute.json
    guest cmp /var/lib/pai-rehearsal/withheld /opt/pai-brain-trial/shown/opt/eyes/models/face_detection_yunet_2023mar.onnx
    guest tar -xOf /var/backups/pai-brain-v3/before.tar var/lib/pai-rehearsal/memory | grep -x before
}
saved() { guest sha256sum /var/backups/pai-brain-v3/before.tar; }
boot
check
owner_mask=$(guest stat -c %i /run/systemd/system.control/lamp-update-back.service)
guest python3 -c 'import sys
sys.path.insert(0,"/rehearsal")
import lamp_side as m
print("archive estimate",m.archive_size())
try: m.run("on","wrong",str(1024**5))
except SystemExit as e:
    print(e)
    assert "Not enough space" in str(e)
else: raise AssertionError()
assert not m.BACKUP.exists() and not m.TRIAL.exists()'
trial
first=$(saved)
echo "First trial and mute passed"
guest sh -c 'echo changed >/var/lib/pai-rehearsal/memory'
printf 'yes\n' | "$lamp" back lamp-7071
sleep 15
check
guest test ! -e /run/pai-b-arm/placed
guest grep -q changed /var/lib/pai-rehearsal/memory
guest grep -Eq '"muted":[[:space:]]*true' /var/lib/pai-gate/mute.json
guest systemctl is-active --quiet lamp-update.service
guest systemctl is-active --quiet lamp-update-back.timer
[[ $(guest stat -c %i /run/systemd/system.control/lamp-update-back.service) == "$owner_mask" ]]
[[ $(guest systemctl show -p LoadState --value pai-body.service) == masked ]]
echo "Back passed, updater resumed, previous mask preserved"
trial dropped
[[ $(saved) == "$first" ]]
stop
echo 'Boot the same lamp again'
boot
check
guest test ! -e /run/pai-b-arm/placed
guest test ! -e /run/pai-home-trial
guest grep -q changed /var/lib/pai-rehearsal/memory
guest grep -Eq '"muted":[[:space:]]*true' /var/lib/pai-gate/mute.json
[[ $(saved) == "$first" ]]
stop
echo 'Passed explicit back and restart, backup unchanged and mute held'
