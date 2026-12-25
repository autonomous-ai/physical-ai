#!/bin/bash
# api-key.sh ID IP — the Device Tests API's key onto the lamp, in memory only (/run/lamp-test, gone at its next boot and at a reset), so
# that the lamp sends each result itself, also when this Mac is not there at the end. Never shown, never in a file on the card.
D=$(cd "$(dirname "$0")" && pwd); K=${STATE:-$HOME/.factory-lamp}/device-tests.key; H=orangepi@$2
O="-o UserKnownHostsFile=/dev/null -o StrictHostKeyChecking=no -o LogLevel=ERROR -o ConnectTimeout=6"
[ -s "$K" ] || { echo "WARN no API key on this Mac ($K): lamp-$1 cannot send its results itself"; exit 1; }
sshpass -p orangepi ssh $O $H '[ "$(hostname)" = lamp-'"$1"' ] || exit 1; echo orangepi | sudo -S -p "" true 2>/dev/null; umask 077; cat > /dev/shm/dtk && echo orangepi | sudo -S -p "" sh -c "mkdir -p /run/lamp-test && chmod 700 /run/lamp-test && mv /dev/shm/dtk /run/lamp-test/device-tests.key && chown root:root /run/lamp-test/device-tests.key && chmod 600 /run/lamp-test/device-tests.key"' < "$K" ||
  { echo "WARN the API key did not reach lamp-$1: this Mac sends its results"; exit 1; }
