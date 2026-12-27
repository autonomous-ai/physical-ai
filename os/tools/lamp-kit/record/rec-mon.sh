# rec-mon.sh NAME UNTIL_HHMM : the office day in pieces of 45 minutes that overlap by ten seconds, so that nothing falls between two; copied and packed while the next one runs
set -u; umask 077; N=$1; UNTIL=$2; X=${KIT:-$HOME/lamp-kit}/x; L=${3:-2700}; mkdir -p ~/lamp-sessions/$N
while [ $(date +%H%M) -lt $UNTIL ]; do zsh $X/rec-monp.sh $N $((L+10)) > ~/lamp-sessions/$N/piece-$(date +%H%M).txt 2>&1 & sleep $L; done; wait; date +"ended %T"
