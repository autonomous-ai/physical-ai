#!/bin/bash
# On a lamp, until END (unix seconds): how many messages came on each of the page's topics and how many were missed, every ten minutes, and what
# each publisher could not give each reader. `pai-bus hz` alone listens: it counts, and keeps and prints nothing of what a message says. It
# starts nothing: no camera opens and no microphone is unmuted for it.
#
#   sudo -n bash lamp.sh END [PAI_BUS] > bus-lamp.tsv        then: count.py --lamp bus-lamp.tsv [--sum count-*.json]
END=$1; B=${2:-pai-bus}; STEP=600
case "$END" in ''|*[!0-9]*) echo "usage: lamp.sh END [PAI_BUS]" >&2; exit 2;; esac
TOPICS="camera/image mic1/audio mic2/audio humans/faces/tracked ears/classes hearing/line name/heard stop/heard controls/touch
controls/touch_state air/state body/posture schedule/due world/state memory/today memory/week tasks/request tasks/progress act/request act/progress"
listen() {  # TOPIC NAME: a person's own topic is told by the row's name, never by theirs
  while now=$(date +%s); [ "$now" -lt "$END" ]; do
    left=$((END - now)); [ "$left" -gt "$STEP" ] && left=$STEP
    answer=$("$B" hz "$1" --seconds "$left" 2>&1)
    said=$(sed -n 's/^[^ ]* messages=\([0-9]*\) .* gap_max_ms=\([^ ]*\) age_mean_ms=\([^ ]*\) missed=\([0-9]*\) .*/\1\t\4\t\3\t\2/p' <<< "$answer")
    if [ -n "$said" ]; then
      printf 'HZ\t%s\t%s\t%s\t%s\n' "$now" "$(date +%s)" "$2" "$said"
    else  # It never listened: said as that, never as "nothing came", and asked again a little later.
      answer=${answer##*$'\n'}; answer=${answer//"$1"/$2}
      sleep $((left < 10 ? left : 10))
      printf 'NO ANSWER\t%s\t%s\t%s\t%s\n' "$now" "$(date +%s)" "$2" "${answer//$'\t'/ }"
    fi
  done
}
for topic in $TOPICS; do listen "$topic" "$topic" & done
people=$("$B" topics 2>/dev/null | awk '$1 ~ /^memory\/people\// {print $1}')
[ -z "$people" ] && printf 'NO ANSWER\t%s\t%s\tmemory/people/\tno person had a topic when this began\n' "$(date +%s)" "$END"
for topic in $people; do listen "$topic" memory/people/ & done
while :; do  # As it begins, every ten minutes, and as it ends.
  now=$(date +%s); lost=$("$B" drops 2>/dev/null); printf 'LOOKED\t%s\t%s\n' "$now" $?
  awk -v at="$now" '{n = $1; sub(/^memory\/people\/.*/, "memory/people/", n); sub(/^dropped=/, "", $3); if ($3 > 0) printf "DROPS\t%s\t%s\t%s\t%s\n", at, n, $2, $3}' <<< "$lost"
  left=$((END - now)); [ "$left" -le 0 ] && break
  sleep $((left < STEP ? left : STEP))
done
wait
