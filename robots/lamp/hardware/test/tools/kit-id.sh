#!/bin/bash
# kit-id.sh — on the Mac: which kit this folder is, as the factory run records it (KIT): the commit it stands at, "+changed" when
# a file of the kit differs from it, "unknown" outside git. The bench scripts that start a run send it; the pass-mode reset
# asks for it (lamp-guard.sh), as a copy of an older kit still passed lamps on 24 Dec and nothing said which kit it was.
D=$(cd "$(dirname "$0")/.." && pwd)
c=$(git -C "$D" rev-parse --short=10 HEAD 2>/dev/null) || { echo unknown; exit 0; }
git -C "$D" diff --quiet HEAD -- . 2>/dev/null || c=$c+changed
echo "$c"
