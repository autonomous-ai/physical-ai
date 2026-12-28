#!/bin/bash
# Host test for the lamp's colour (lamp-color.sh, the parts of factory-run.sh and lamp-guard.sh about it, bench/color.sh, bench/frun.sh):
# no default, the lead is asked, no reset without it. No network, no lamp.      bash lamp-color-test.sh
H=$(cd "$(dirname "$0")" && pwd); W=$(mktemp -d); trap 'rm -rf "$W"' EXIT; ok=yes; export STATE=$W/state; unset LAMP_COLOR
check() { local w=$1; shift; if "$@"; then echo "ok   $w"; else echo "FAIL $w: ${rc:-} ${out:-}"; ok=no; fi; }
R=$STATE/records/lamp-aa01/lamp-test; mkdir -p "$R"; A=02:00:00:00:00:01; B=02:00:00:00:00:02
mac() { printf 'MAC_END0=%s\n' $A; printf '%s\n' "$@"; }
color() { out=$(bash "$H/lamp-color.sh" "$@" 2>"$W/err"); rc=$?; }
is() { [ "$rc" = "$1" ] && [ "$out" = "$2" ]; }
color aa01 $A;                              check "no colour, no record: does not start" is 1 ""
check "   and says what to ask" grep -q 'What colour is lamp aa01' "$W/err"
LAMP_COLOR="Dune Pro" color aa01 $A;        check "given: lower case, a space as -" is 0 dune-pro
LAMP_COLOR=ask color aa01 $A;               check "ask: goes on" is 0 ask
mac LAMP_COLOR=charcoal > "$R/factory.env"; color aa01 $A; check "an older kit's charcoal may be its default: asked" is 1 ""
mac LAMP_COLOR=white > "$R/factory.env"; color aa01 $A;    check "an older kit's other colour was typed: taken" is 0 white
mac LAMP_COLOR=charcoal "LAMP_COLOR_SAID=2026-12-28" > "$R/factory.env"; color aa01 $A; check "said before: taken, not asked twice" is 0 charcoal
color aa01 $B;                              check "   another board of that name: asked" is 1 ""
mac "LAMP_COLOR=not said yet" > "$R/factory.env"; color aa01 $A; check "asked and never answered: asked again" is 1 ""

# factory-run.sh: its own rec, colour block and note
run() {   # the colour given, then the record before
  DIR=$W/lt; REC=$DIR/factory.env; mkdir -p "$DIR"; : > "$REC"; for l in "${@:2}"; do echo "$l" >> "$REC"; done
  DIR=$DIR REC=$REC LAMP_COLOR=$1 bash -c "$(sed -n '/^rec() {/,/^}/p; /^LAMP_COLOR=\$(printf/,/^esac/p' "$H/factory-run.sh")" 2>"$W/err"; out=$(tr '\n' ' ' < "$REC"); rc=$?
}
has() { grep -q "^$1" "$W/lt/factory.env"; }; hasnt() { ! has "$1"; }
run dune;                                   check "a run with a colour: kept, with when it was said" has LAMP_COLOR=dune; check "   its mark" has "LAMP_COLOR_SAID=20"
run "";                                     check "a run without one: no charcoal" has "LAMP_COLOR=not said yet"; check "   no mark" hasnt LAMP_COLOR_SAID
MODE=unset; export MODE; run charcoal-pro;    check "a pro lamp's run: its UART is still to be tested" has "UART_TEST=not run in this run"; run charcoal; check "   another lamp's: nothing of it" hasnt UART_TEST
run ask LAMP_COLOR=charcoal;                check "ask, over an older kit's default" has "LAMP_COLOR=not said yet"
run ask LAMP_COLOR=matcha "LAMP_COLOR_SAID=x"; check "ask, and the answer came in meanwhile: kept" has LAMP_COLOR=matcha
run "" LAMP_COLOR=white;                    check "none, an older kit's white: kept" has LAMP_COLOR=white
check "   the record holds each once" [ "$(grep -c '^LAMP_COLOR=' "$W/lt/factory.env")" = 1 ]

# lamp-guard.sh: only what it says of the colour
guard() { mkdir -p "$W/root/var/lib/lamp-test"; printf '%s\n' "${@:2}" > "$W/root/var/lib/lamp-test/factory.env"; out=$(LAMP_ROOT=$W/root bash "$H/lamp-guard.sh" "$1" 2>/dev/null | grep "this lamp's colour" | cut -d'|' -f1 | sort -u); rc=; }
g() { [ "$out" = "$1" ]; }
guard pass "LAMP_COLOR=not said yet";       check "a reset without a colour: refused" g "$(printf "GUARD\nNO")"
guard ship LAMP_COLOR=charcoal;             check "   an older kit's charcoal, on the lead's ship word: refused" g "$(printf "GUARD\nNO")"
guard any LAMP_COLOR=charcoal;              check "   on the lead's order (any): only noted" g NOTE
guard pass LAMP_COLOR=charcoal LAMP_COLOR_SAID=x; check "said: nothing about it" g ""
guard pass LAMP_COLOR=dune;                 check "   an older kit's dune: nothing about it" g ""
uart() { mkdir -p "$W/root/var/lib/lamp-test"; printf '%s\n' LAMP_COLOR_SAID=x "${@:2}" > "$W/root/var/lib/lamp-test/factory.env"; out=$(LAMP_ROOT=$W/root bash "$H/lamp-guard.sh" "$1" 2>/dev/null | grep "pro lamp whose UART" | cut -d'|' -f1 | sort -u); rc=; }
uart pass LAMP_COLOR=charcoal-pro;          check "a pro lamp without a UART test: no reset" g "$(printf "GUARD\nNO")"
uart pass LAMP_COLOR=pro-matcha "UART_TEST=not run in this run"; check "   not run in this run: no reset" g "$(printf "GUARD\nNO")"
uart ship LAMP_COLOR=matcha-pro "UART_TEST=FAIL: nothing comes through the cable"; check "   failed, on the lead's ship word: no reset" g "$(printf "GUARD\nNO")"
uart pass LAMP_COLOR=matcha-pro "UART_TEST=PASS: logged in"; check "   passed: nothing about it" g ""
uart pass LAMP_COLOR=matcha;                check "   not a pro lamp: nothing about it" g ""

# frun.sh and color.sh against a lamp that is a script: every scp and ssh is written down
mkdir -p "$W/bin" "$W/home/.factory-lamp/kit/prompts" "$W/lamp"; touch "$W/home/.factory-lamp/kit/prompts/factory_inputs_touch_all.wav" "$W/home/.factory-lamp/kit/prompts/factory_restart.wav" "$W/home/.factory-lamp/kit/steps.sh"
cat > "$W/bin/sshpass" <<S
#!/bin/bash
echo "\$*" >> "$W/calls"
case "\$*" in *" scp "*) exit 1 ;; *"LAMP_COLOR"*"note"*|*"note"*"LAMP_COLOR"*) cat "$W/answer" ;; *"bash -s -- aa01"*) cat >/dev/null; echo "end0 $A"; echo "lampos old abc" ;; esac
S
chmod +x "$W/bin/sshpass"; printf '#!/bin/bash\nexit 0\n' > "$W/bin/true0"; chmod +x "$W/bin/true0"
start() { : > "$W/calls"; out=$(HOME=$W/home PATH=$W/bin:$PATH FRUN_AFTER_REBOOT=1 STEPS=$W/home/.factory-lamp/kit/steps.sh bash "$H/../bench/frun.sh" aa01 192.0.2.1 2>&1 </dev/null); rc=$?; }
nocopy() { ! grep -q " scp " "$W/calls"; }; copy() { grep -q " scp " "$W/calls"; }; says() { [[ $out == *"$1"* ]]; }
rm -rf "$STATE"; start;                     check "frun.sh without a colour: says to ask the lead" says "What colour is lamp aa01"; check "   and copies nothing to the lamp" nocopy; check "   exit 1" [ "$rc" = 1 ]
LAMP_COLOR=ask start;                       check "frun.sh with LAMP_COLOR=ask: goes on to copy the kit" copy
put() { : > "$W/calls"; echo "$1" > "$W/answer"; out=$(PATH=$W/bin:$PATH bash "$H/../bench/color.sh" aa01 192.0.2.1 "${@:2}" 2>&1); rc=$?; }
put RUN-ON Matcha Pro;                      check "color.sh while the run is on: noted" says "lamp-aa01 is matcha-pro: in its record"; check "   the words that went to the lamp" grep -q 'LAMP_COLOR=matcha-pro' "$W/calls"
put "this is lamp-bb02, not lamp-aa01" dune; check "color.sh at another lamp's address: said, exit 1" says "colour NOT saved: this is lamp-bb02"; check "   exit 1" [ "$rc" = 1 ]
put NOTED;                                  check "color.sh without a colour: how to use it" says "usage: color.sh"
[ $ok = yes ] && echo PASS || { echo FAILED; exit 1; }
