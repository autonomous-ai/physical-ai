#!/bin/bash
# kit-newest.sh — on the Mac: a factory run and a reset start with the newest kit on GitHub, whoever starts them (the lead,
# 28 Dec 2026: "commit push the kit, make sure all hw agent use it"). The bench scripts ask it first:
#   exit 0  this copy is the newest, or has all of it and more of its own; GitHub not reached is said, and it goes on
#   exit 3  this copy was only older and has just been brought up to it, forward only: start again, with the new files
#   exit 1  it misses commits and could not be brought up (commits or changed files of its own): stop.
#           KIT_ANY=yes goes on all the same; the record says which kit it was (kit-id.sh)
B=${KIT_BRANCH:-hw-first/kit-hat-v2}; O=refs/remotes/origin/$B
D=$(cd "$(dirname "$0")/.." && pwd); g() { git -C "$D" "$@"; }
g rev-parse -q --verify HEAD >/dev/null 2>&1 || exit 0      # outside git: kit-id.sh says so, and the callers stop on it
export GIT_TERMINAL_PROMPT=0
ask() { g -c http.lowSpeedLimit=500 -c http.lowSpeedTime=10 fetch -q origin "+refs/heads/$B:$O" >/dev/null 2>&1; }
ask || { sleep "${KIT_WAIT:-2}"; ask; } || echo "WARN GitHub was not reached: this kit is compared with the newest one this Mac knew"
g rev-parse -q --verify "$O" >/dev/null || exit 0
g merge-base --is-ancestor "$O" HEAD && exit 0
n=$(g rev-list --count "HEAD..$O")
if g merge-base --is-ancestor HEAD "$O"; then
  for i in 1 2; do   # twice: another run may be bringing the same copy up right now
    g merge -q --ff-only "$O" >/dev/null 2>&1
    g merge-base --is-ancestor "$O" HEAD && { echo "this kit was $n commit(s) behind GitHub and is now the newest: $(g rev-parse --short=10 HEAD)"; exit 3; }
    sleep "${KIT_WAIT:-2}"
  done
fi
[ "${KIT_ANY:-}" = yes ] && { echo "WARN this kit misses $n commit(s) of GitHub's (KIT_ANY=yes: it goes on)"; exit 0; }
echo "this kit misses $n commit(s) of GitHub's $B and has commits or changed files of its own: git -C $D merge origin/$B first"
exit 1
