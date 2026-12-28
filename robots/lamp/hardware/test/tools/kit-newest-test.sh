#!/bin/bash
# Host test for kit-newest.sh, with a GitHub of its own in a folder: no network, no lamp.   bash kit-newest-test.sh
H=$(cd "$(dirname "$0")" && pwd); W=$(mktemp -d); trap 'rm -rf "$W"' EXIT; ok=yes
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@t GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@t KIT_WAIT=0
unset KIT_ANY KIT_BRANCH
check() { local w=$1; shift; if "$@"; then echo "ok   $w"; else echo "FAIL $w: exit $rc, $out"; ok=no; fi; }
is() { [ "$rc" = "$1" ] && [[ $out == *"$2"* ]]; }
run() { out=$(bash "$1/kit/tools/kit-newest.sh" 2>&1); rc=$?; }
q() { git -C "$1" "${@:2}" >/dev/null 2>&1; }
at() { git -C "$1" rev-parse HEAD; }
q "$W" init -q --bare hub; git init -q "$W/dev" -b hw-first/kit-hat-v2; mkdir -p "$W/dev/kit/tools"; cp "$H/kit-newest.sh" "$W/dev/kit/tools/"
git init -q --bare "$W/hub"; q "$W/dev" remote add origin "$W/hub"
echo 1 > "$W/dev/kit/run.sh"; q "$W/dev" add -A; q "$W/dev" commit -m one; q "$W/dev" push origin hw-first/kit-hat-v2
for c in old mine dirty loose far away; do git clone -q -b hw-first/kit-hat-v2 "$W/hub" "$W/$c" 2>/dev/null; done
run "$W/old"; check "the newest: goes on, and says nothing" is 0 ""; check "   nothing said" [ -z "$out" ]
echo 2 > "$W/dev/kit/run.sh"; q "$W/dev" commit -am two; echo 3 > "$W/dev/kit/run.sh"; q "$W/dev" commit -am three; q "$W/dev" push origin hw-first/kit-hat-v2
run "$W/old"; check "two behind: brought up, start again" is 3 "2 commit(s) behind"; check "   its files are the new ones" [ "$(cat "$W/old/kit/run.sh")" = 3 ]
run "$W/old"; check "   and the second start goes on" is 0 ""
q "$W/far" checkout --detach; run "$W/far"; check "behind, on no branch (a scratch copy)" is 3 "now the newest"
echo x > "$W/mine/kit/own.sh"; q "$W/mine" add -A; q "$W/mine" commit -m own; h=$(at "$W/mine")
run "$W/mine"; check "behind, with a commit of its own: stops" is 1 "misses 2 commit(s)"; check "   and is left as it was" [ "$(at "$W/mine")" = "$h" ]
KIT_ANY=yes run "$W/mine"; check "   KIT_ANY=yes goes on, and says it" is 0 "KIT_ANY=yes"
q "$W/mine" merge origin/hw-first/kit-hat-v2; run "$W/mine"; check "   the newest and more of its own: goes on" is 0 ""
echo mine > "$W/dirty/kit/run.sh"; run "$W/dirty"; check "behind, a changed file in the way: stops" is 1 "changed files of its own"; check "   the changed file is kept" [ "$(cat "$W/dirty/kit/run.sh")" = mine ]
echo mine > "$W/loose/kit/note.txt"; run "$W/loose"; check "behind, a new file not in the way: brought up" is 3 "now the newest"
mv "$W/hub" "$W/gone"; run "$W/away"; check "GitHub not reached: said, and goes on" is 0 "WARN GitHub was not reached"
rm -rf "$W/away/.git"; run "$W/away"; check "outside git: left to kit-id.sh" is 0 ""
# every script that starts a run or a reset asks it, before anything is copied to a lamp
for f in bench/fenv.sh bench/frun.sh bench/frun50.sh bench/reset-lamp.sh tools/factory-lamp.sh; do
  check "$f asks it" grep -q 'kit-newest.sh' "$H/../$f"
done
[ $ok = yes ] && echo PASS || { echo FAILED; exit 1; }
