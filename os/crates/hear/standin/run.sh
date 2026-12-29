#!/bin/sh
# The dropped network, in a container with no network of its own (needs Docker; uses the host's /usr, so ip and nft).
# usage: run.sh SLOW_S CUT_S LABEL TEST_BINARY [test name, default gone_drop_talk]; one test name per container.
set -e
dir=$(mktemp -d)
cp "$4" "$dir/t"
chmod 755 "$dir" "$dir/t"
docker rm -f "deaf-$3" >/dev/null 2>&1 || true
docker run -d --name "deaf-$3" --network none --cap-add NET_ADMIN --cpus 4 -v /usr:/usr:ro -v /lib64:/lib64:ro \
  -v "$dir":/w:ro -e SLOW_S="$1" -e CUT_S="$2" --entrypoint /bin/sh ubuntu:24.04 \
  -c "ip link set lo up; ulimit -n 65536; cd /tmp; /w/t ${5:-gone_drop_talk} --nocapture 2>&1"
