#!/bin/sh
# Run from anywhere inside or outside the checkout.
set -eu
exec python3 -IB "$(dirname "$0")/on_my_lamp.py" "$@"
