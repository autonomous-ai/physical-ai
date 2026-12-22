#!/bin/bash
# On lamp-09c4, as root: the lead's ship note for 09c4. factory-run.sh note does not check the
# hostname itself, so this does, before anything is written: any other lamp is refused.
[ "$(hostname)" = lamp-09c4 ] || { echo "VERDICT: NOT noted: this is $(hostname), not lamp-09c4"; exit 1; }
/home/orangepi/factory-run.sh note 09c4 "BURN_IN_NOTE=PASS 76C was with outside airflow on the lamp (kyle-aus, 14 Nov 2026)" "SHIP=approved by kyle-aus 14 Nov 2026 despite the airflow-assisted heat pass" >/dev/null && grep -E "^(BURN_IN|SHIP)" /var/lib/lamp-test/factory.env
