# send-lean.sh NAME : what prep-lean.sh made, onto the lamp's disk; switches nothing
set -u
N=$1; X=${KIT:-$HOME/lamp-kit}/builds; K=$X/pipeline-$N-lamp; D=/home/orangepi/barm-$N; SSH=~/lamp-tools/dbda-ssh.sh
[[ -e $K/barm-steps.sh ]] || { echo "not prepared"; exit 1; }
$SSH "test -e $D" && { echo "$D is on the lamp already"; exit 1; }
# test programs stay here (the PM, 27 Dec): only a file that the switch never names and whose name is a test program's
SKIP=(); for f in $(ls $K | grep -E '(^pai-sim$|-fixtures?$|-bench$|-probe$|-replay$|^replay_cost$)'); do grep -q -- "$f" $K/barm-steps.sh || SKIP+=($f); done; EX=(--exclude=./SHA256SUMS); for f in $SKIP; do EX+=(--exclude=./$f); done; echo "left out: $SKIP"
grep -vE "^[0-9a-f]{64} [ *](\\./)?($(echo ${(j:|:)SKIP}))\$" $K/SHA256SUMS > $K-sums.txt; echo "sums $(wc -l < $K/SHA256SUMS) -> $(wc -l < $K-sums.txt)"
[ "${DRY:-}" = 1 ] && { COPYFILE_DISABLE=1 tar --no-xattrs $EX -C $K -cf - . | tar -tf - | wc -l; exit 0; }
COPYFILE_DISABLE=1 tar --no-xattrs $EX -C $K -czf - . | python3 -I -B $X/../x/slow.py 1500000 | $SSH "mkdir $D && nice -n 19 ionice -c 3 tar -C $D -xzf - "; $SSH "cat > $D/SHA256SUMS" < $K-sums.txt
$SSH "cd $D && echo bad on lamp \$(nice -n 19 sha256sum -c SHA256SUMS 2>&1 | grep -vc ': OK\$') of \$(wc -l < SHA256SUMS); sha256sum barm-steps.sh | cut -c1-16; df -h /home/orangepi | tail -1"
echo "$(date +%T) staged $D"
