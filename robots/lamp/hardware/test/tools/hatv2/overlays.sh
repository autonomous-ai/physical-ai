#!/bin/bash
# overlays.sh (HAT v2, as root): the HAT's overlays in /boot/orangepiEnv.txt (uart7, pwm5 for the fan, ...),
# read at the next boot. Prints RECORD HATV2_OVERLAYS=<list>; exit 1 with RECORD HATV2_SETUP=FAIL: <why>.
# Used by hatv2-setup.sh and, at the start of a v2 run, by factory-run.sh (the fan test needs pwm5 live).
BOOT_ENV=${BOOT_ENV:-/boot/orangepiEnv.txt}
fail() { echo "RECORD HATV2_SETUP=FAIL: $*"; exit 1; }
WANT="spi3-cs0-cs1-spidev i2c0 uart7 pwm5"
BAD="i2c1 uart8 uart2 spwm2 pwm0 pwm2 pwm3 pwm4 pwm6 pwm7 i2c2 i2c3"
had=$(sed -n 's/^overlays=//p' "$BOOT_ENV")
new=""
for o in $had; do case " $BAD " in *" $o "*) ;; *) new="$new $o" ;; esac; done
for o in $WANT; do case " $new " in *" $o "*) ;; *) new="$new $o" ;; esac; done
new=$(echo $new)
if [ "$new" != "$had" ]; then
  cp -p "$BOOT_ENV" "$BOOT_ENV.before-hatv2-dev-$(date +%s)" || fail "$BOOT_ENV could not be kept"
  if grep -q '^overlays=' "$BOOT_ENV"; then sed -i "s/^overlays=.*/overlays=$new/" "$BOOT_ENV"
  else echo "overlays=$new" >> "$BOOT_ENV"; fi
fi
grep -qx "overlays=$new" "$BOOT_ENV" || fail "the overlays could not be written in $BOOT_ENV"
echo "RECORD HATV2_OVERLAYS=$new"
