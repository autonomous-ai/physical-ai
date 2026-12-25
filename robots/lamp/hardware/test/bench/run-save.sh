#!/bin/bash
# run-save.sh ID IP — waits for the end of a factory run that nobody watches and saves its results (save.sh). frun.sh leaves it behind;
# its words are in ~/.factory-lamp/runs/save-ID.log.
D=$(cd "$(dirname "$0")" && pwd); bash "$D/run-watch.sh" "$1" "$2"; bash "$D/save.sh" "$1" "$2"
