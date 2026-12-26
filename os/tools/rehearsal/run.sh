#!/usr/bin/env bash
# usage: run.sh OLD_ARTIFACT OLD_TREE NEW_ARTIFACT NEW_TREE OUT -- see README.md. On a throwaway ARM64 build machine only.
set -euo pipefail
[[ $(uname -sm) == 'Linux aarch64' ]]
here=$(cd "$(dirname "$0")" && pwd)
old=$(realpath "$1") old_tree=$(realpath "$2") new=$(realpath "$3") new_tree=$(realpath "$4")
mkdir -p "$5"; out=$(realpath "$5")
work=$(mktemp -d)
trap 'sudo rm -rf --one-file-system -- "$work"' EXIT
openssl genpkey -algorithm ed25519 -outform DER | base64 -w0 > "$work/key"
commit() { git -C "$1" rev-parse HEAD; }
bash "$here/feed.sh" "$old" "$old_tree" 90001 "$(commit "$old_tree")" "$work/key" "$work/feed/old" /feed/old
bash "$here/feed.sh" "$new" "$new_tree" 90002 "$(commit "$new_tree")" "$work/key" "$work/feed/new" /feed/new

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
install new rehearsal-old

leg() { # leg NAME IMAGE
    local root=$work/$1 cid status=0
    sudo install -d -o root -g root -m 0755 "$root"
    cid=$(docker create "$2" /sbin/init)
    docker export "$cid" | sudo tar --numeric-owner -xf - -C "$root"
    docker rm "$cid" >/dev/null
    echo lamp-7071 | sudo tee "$root/etc/hostname" >/dev/null
    sudo mkdir "$root/rehearsal"
    sudo cp "$here/guest.py" "$here/standin.py" "$root/rehearsal/"
    if [[ $1 == switch ]]; then
        sudo mkdir -p "$root/opt/pai-brain-trial"
        sudo cp -r "$new/." "$root/opt/pai-brain-trial/"
    fi
    sudo tee "$root/etc/systemd/system/rehearsal.service" >/dev/null <<UNIT
[Unit]
Description=The rehearsal ($1)
Requires=dbus.socket
Wants=basic.target
After=dbus.socket basic.target
FailureAction=poweroff
SuccessAction=poweroff
[Service]
Type=simple
ExecStart=/usr/bin/python3 -I -u /rehearsal/guest.py $1
StandardOutput=append:/rehearsal/console.log
StandardError=inherit
UNIT
    sudo timeout -k 15s 1500s systemd-nspawn --directory="$root" --machine="rehearsal-$1" --boot --settings=no \
        --register=no --private-network --resolv-conf=off --link-journal=no --console=pipe \
        systemd.unit=rehearsal.service > "$out/$1-boot.log" 2>&1 || status=$?
    echo "== $1: guest ended with $status"
    sudo cat "$root/rehearsal/console.log" | tee "$out/$1.log" | tail -150
    for f in notes.json journal.txt; do sudo cat "$root/rehearsal/$f" > "$out/$1-$f" || true; done
    sudo test -f "$root/rehearsal/whole" || echo "== $1: NOT WHOLE"
    sudo rm -rf --one-file-system -- "$root"
}
# The switch as it is made for a lamp; ARM_ARGS adds to it (--take, --leave).
# shellcheck disable=SC2086
python3 -I "$here/../brain-v3-arm/arm.py" "$new" --root "$new_tree" ${ARM_ARGS:-} --out "$new/barm-steps.sh"
leg switch rehearsal-old
leg product rehearsal-new
python3 -I "$here/table.py" "$out" | tee "$out/table.md"
