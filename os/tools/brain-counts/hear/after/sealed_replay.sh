#!/bin/sh
# The new ear's program in a box: no network, writes nowhere, sees nobody's folders but this one's and the test's own sound. NEW_EAR = the program.
exec /usr/bin/sandbox-exec -p '(version 1)(allow default)(deny network*)(deny file-write*)(allow file-write* (literal "/dev/null") (literal "/dev/stdout") (literal "/dev/stderr"))(deny file-read* (subpath "/Users/autonomous/lamp-camera") (subpath "/Users/autonomous/lamp-sessions") (subpath "/Users/autonomous/.config") (subpath "/Users/autonomous/.ssh") (subpath "/Users/autonomous/Library"))' "$NEW_EAR" "$@"
