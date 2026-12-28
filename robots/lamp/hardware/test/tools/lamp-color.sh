#!/bin/bash
# lamp-color.sh ID [END0] — the lamp's colour for a run that is about to start. Never guessed (the hardware lead, 28 Dec: "remove the
# default color set on lamp factory env (charcoal) and asking me its color if i forgot"; a run without one recorded charcoal until
# then, and so a dune and a matcha lamp went into the database as charcoal). It prints, lower case, a space as "-":
#   what LAMP_COLOR says; else what the lead said for an earlier run of this lamp (this Mac's record of the same board);
#   else nothing, exit 1: the run does not start, and whoever starts it is told to ask the lead.
# LAMP_COLOR=ask: the lead is being asked and nobody waits. The run goes on, its record says "not said yet", bench/color.sh
# puts the answer in, and no lamp is reset before that (lamp-guard.sh). An older kit's charcoal may be its default, so it does
# not count without LAMP_COLOR_SAID; any other colour in a record was typed.
ID=$1; END0=${2:-}; E=${STATE:-$HOME/.factory-lamp}/records/lamp-$ID/lamp-test/factory.env
c=$(printf %s "${LAMP_COLOR:-}" | tr '[:upper:] ' '[:lower:]-' | tr -cd 'a-z0-9-')
[ -z "$c" ] || { echo "$c"; exit 0; }
get() { sed -n "s/^$1=//p" "$E" 2>/dev/null | tail -1; }
c=$(get LAMP_COLOR); said=$(get LAMP_COLOR_SAID); mac=$(get MAC_END0)
case $c in ""|"not said"*|ask|charcoal) [ -n "$said" ] || c= ;; esac
[ -z "$END0" ] || [ -z "$mac" ] || [ "$mac" = "$END0" ] || c=     # a name repeats: another board is another lamp
[ -z "$c" ] || { echo "lamp-$ID is $c, as the lead said for an earlier run" >&2; echo "$c"; exit 0; }
cat >&2 <<T
lamp-$ID NOT STARTED: nobody has said its colour, and the kit does not guess one.
  1. Ask the lead now: "What colour is lamp $ID? Charcoal, dune, white or matcha, and pro or not?"
  2. Do not wait for the answer: start it again with LAMP_COLOR=ask
  3. Then put the answer in, also while the run is on: bash bench/color.sh $ID IP COLOUR. It cannot be reset before that.
T
exit 1
