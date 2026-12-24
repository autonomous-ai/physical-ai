#!/bin/bash
# steps-for.sh COMMIT — on the Mac: lampOS's own factory steps (steps.sh) for a lamp with the renamed lampOS. Prints the path of
# a file named steps.sh; exit 1 with the reason when there is none.
# steps.sh is lampOS's, os/deploy/factory/steps.sh, and names its programs, units and files itself, so it goes with the build on
# the lamp: it is taken out of this clone at the commit the lamp says it has installed, and kept in ~/.factory-lamp/kit/steps.
# The one in ~/.factory-lamp/kit is for lampOS's old names (up to 21233), whose lamps get it as before.
HERE=$(cd "$(dirname "$0")" && pwd); C=${1:-}
no() { echo "no steps.sh for this lamp: $*. STEPS=<file> gives another" >&2; exit 1; }
[[ $C =~ ^[0-9a-f]{40}$ ]] || no "it does not say which build it has ('$C')"
D=${STATE:-$HOME/.factory-lamp}/kit/steps/${C:0:12}
if [ ! -s "$D/steps.sh" ]; then
  t=$(git -C "$HERE" show "$C:os/deploy/factory/steps.sh" 2>/dev/null) && [ -n "$t" ] || no "this clone has no os/deploy/factory/steps.sh at ${C:0:12} (git fetch origin, then again)"
  # a name of its own: two lamps of one build, started together, wrote the same one
  mkdir -p "$D" && n=$(mktemp "$D/new.XXXXXX") && printf '%s\n' "$t" > "$n" && chmod 755 "$n" && mv "$n" "$D/steps.sh" || no "$D could not be written"
fi
grep -q /opt/pai/ "$D/steps.sh" || no "the one of ${C:0:12} is for lampOS's old names"
echo "$D/steps.sh"
