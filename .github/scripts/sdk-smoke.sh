#!/usr/bin/env bash
# The SDK release's clean-install smoke (the Mirror PM's order, 21 Dec): installs WHAT (a wheel's path,
# or physical-ai-sdk==VERSION from PyPI) into a new virtual environment, with an empty home and no
# environments folder named, as an outside developer has, then:
#   pai env ls shows 15; dj-club opens; a fork of it renders and passes its check.
set -euo pipefail
what=$1
work=$(mktemp -d)
python3 -m venv "$work/venv"
"$work/venv/bin/python" -m pip install -q --upgrade pip
"$work/venv/bin/python" -m pip install -q "$what"
export PATH="$work/venv/bin:$PATH" HOME="$work/home"
unset PAI_ENVIRONMENTS
mkdir -p "$HOME" "$work/dev"
cd "$work/dev"
echo "installed: $(pai --version)"

n=$(pai env ls --json | python -c 'import json, sys; print(len(json.load(sys.stdin)))')
pai env ls
[ "$n" = 15 ] || { echo "::error::pai env ls shows $n environments, not 15"; exit 1; }

timeout 300 pai env open dj-club --no-open
[ -f dj-club/.pai-env.json ] && [ -f dj-club/main.py ] || { echo "::error::dj-club did not open a working folder"; exit 1; }

pai env new my-club --from dj-club --directory "$work/dev"
timeout 900 pai env check "$work/dev/my-club" --require-render
echo "smoke passed: 15 environments, dj-club opened, the fork rendered"
