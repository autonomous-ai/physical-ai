#!/bin/bash
# Host test for steps-for.sh, with a GitHub of its own in a folder: no network, no lamp.   bash steps-for-test.sh
H=$(cd "$(dirname "$0")" && pwd); W=$(mktemp -d); trap 'rm -rf "$W"' EXIT; ok=yes; P=os/deploy/factory/steps.sh
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t KIT_WAIT=0
check() { local w=$1; shift; if "$@"; then echo "ok   $w"; else echo "FAIL $w: exit $rc, $out"; ok=no; fi; }
run() { out=$(STATE="$W/$1.state" bash "$W/$1/kit/tools/steps-for.sh" "$2" 2>&1); rc=$?; }
gives() { [ "$rc" = 0 ] && [ "$out" = "$W/$1.state/kit/steps/${2:0:12}/steps.sh" ] && [ -x "$out" ] && [ "$(cat "$out")" = "$3" ]; }
says() { [ "$rc" = 1 ] && [[ $out == *"$1"* ]]; }
unsaid() { [[ $out != *"$1"* ]]; }
build() { mkdir -p "$W/dev/${P%/*}"; echo "$1" > "$W/dev/$P"; git -C "$W/dev" add -A && git -C "$W/dev" commit -qm "$2" && git -C "$W/dev" push -q origin main && git -C "$W/dev" rev-parse HEAD; }
git init -q --bare "$W/hub"; git init -q "$W/dev" -b main; git -C "$W/dev" remote add origin "$W/hub"
mkdir -p "$W/dev/kit/tools"; cp "$H/steps-for.sh" "$W/dev/kit/tools/"
old=$(build "# /opt/lampOS/ only" old); one=$(build "# /opt/pai/ of build one" one)
for c in far here; do git clone -q -b main "$W/hub" "$W/$c"; done
two=$(build "# /opt/pai/ of build two" two); three=$(build "# /opt/pai/ of build three" three)
mv "$W/hub" "$W/gone"
run here "$one"; check "a build this clone has: its steps, GitHub not asked" gives here "$one" "# /opt/pai/ of build one"
run here "$two"; check "a build it does not have, GitHub not reached: said" says "GitHub was not reached: git fetch origin, then again"
mv "$W/gone" "$W/hub"; n=$(git -C "$W/here" rev-parse HEAD origin/main)
run here "$two"; check "a build it does not have: fetched by itself" gives here "$two" "# /opt/pai/ of build two"
check "   the clone's own branches are left as they were" [ "$(git -C "$W/here" rev-parse HEAD origin/main)" = "$n" ]
# a server that gives branches only (protocol 0), and a build behind the newest
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=protocol.version GIT_CONFIG_VALUE_0=0
check "   (such a server refuses the commit itself)" bash -c '! git -C "$1" fetch -q origin "$2" 2>/dev/null' _ "$W/far" "$two"
run far "$two"; check "a server that gives no commit by its number: main is fetched" gives far "$two" "# /opt/pai/ of build two"
unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0
none=$(printf 'a%.0s' {1..40}); run here "$none"; check "a build nobody has: no steps, and why" says "has no $P at aaaaaaaaaaaa"; check "   GitHub was reached, and it is not said otherwise" unsaid "not reached"
run here "$old"; check "a build with lampOS's old names: refused" says "old names"
run here "lost"; check "no commit at all: refused" says "does not say which build it has"
( run here "$three"; gives here "$three" "# /opt/pai/ of build three" ) & a=$!; run here "$three"; check "two lamps of one new build at once: both get it" gives here "$three" "# /opt/pai/ of build three"
wait $a; rc=$?; check "   the other too" [ "$rc" = 0 ]; check "   nothing half written is left" [ -z "$(ls "$W/here.state/kit/steps/${three:0:12}" | grep new)" ]
rm -rf "$W/hub" "$W/here/.git"; run here "$two"; check "one fetched before: kept, GitHub and the clone not needed" gives here "$two" "# /opt/pai/ of build two"
[ $ok = yes ] && echo PASS || { echo FAILED; exit 1; }
