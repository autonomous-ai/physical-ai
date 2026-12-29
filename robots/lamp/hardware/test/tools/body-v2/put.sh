#!/bin/bash
# put.sh ID IP on|off|status — from the Mac: lamp body v2 on a lamp on the network. on copies the v2 lamp-body kept on this
# Mac, checked against lamp-body.sha256, with install.sh, and runs it. HANDS OFF the lamp: the arm moves.
# The lamp must have been through the factory run and run the lampOS in lamp-body.commit.
# put.sh file — only says where that lamp-body is on this Mac, checked, downloaded first when it is not there (bench/frun.sh sends it with the kit), or why not (exit 1).
set -u
HERE=$(cd "$(dirname "$0")" && pwd); ID=${1:-}; IP=${2:-}; DO=${3:-}
own_file() {   # the v2 lamp-body, built once from the source branch hw-first/lamp-body-v2-21233 and kept on this Mac for every agent; a Mac without it gets it by itself
  local want at b u; read -r want at < "$HERE/lamp-body.sha256"; b=$HOME/.factory-lamp/body-v2/$at
  is_it() { [ "$(LC_ALL=C shasum -a 256 "$1" | cut -d' ' -f1)" = "$want" ]; }
  if [ ! -f "$b" ]; then   # another Mac (29 Dec, lamp-1591): from the release of the 21233 card image, which it belongs to
    u=${BODY_V2_URL:-https://github.com/autonomous-ai/physical-ai/releases/download/lamp-v2-image-21233/lamp-body-v2-${at%%/*}}
    mkdir -p "${b%/*}" && curl -fsSL --retry 2 -m 180 -o "$b.new.$$" "$u" 2>/dev/null && is_it "$b.new.$$" && chmod 755 "$b.new.$$" && mv "$b.new.$$" "$b" \
      || { rm -f "$b.new.$$"; echo "no $b, and it did not come from $u: copy it from the bench Mac"; return 1; }
  fi
  is_it "$b" || { echo "$b is not the lamp-body this kit was tested with (lamp-body.sha256)"; return 1; }
  echo "$b"
}
[ "$ID" != file ] || { own_file; exit; }
case $DO in on|off|status) ;; *) sed -n '2,5p' "$0"; exit 2 ;; esac
command -v sshpass >/dev/null || { [ -x "$HERE/../../bench/sshpass" ] && PATH=$HERE/../../bench:$PATH; }
command -v sshpass >/dev/null && P="sshpass -p ${LAMP_PASS:-orangepi}" || P=""   # none: ssh asks for the password
O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=8"; H=orangepi@$IP
files="$HERE/install.sh"
if [ "$DO" = on ]; then
  B=$(own_file) || { echo "$B"; exit 1; }
  files="$files $B $HERE/lamp-body.commit"
fi
$P ssh $O "$H" 'rm -rf /tmp/body-v2 && mkdir /tmp/body-v2' && $P scp -q $O $files "$H:/tmp/body-v2/" \
  && $P ssh $O "$H" "echo ${LAMP_PASS:-orangepi} | sudo -S -p '' bash /tmp/body-v2/install.sh $ID $DO"
