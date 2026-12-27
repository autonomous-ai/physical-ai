# stage6.sh COMMIT RUN NAME AT : from AT (HHMM) every 3 minutes for the artifact; prepares it, adds --judge talk only if the commit's unit lacks it; looks, sends. Switches nothing
set -u; X=${KIT:-$HOME/lamp-kit}/x; B=${KIT:-$HOME/lamp-kit}/builds; C=$1; R=$2; N=$3; cd ${REPO:-$HOME/lamp-kit/repo}; git fetch -q origin $C || exit 1
J=talk; git show $C:os/deploy/product/pai-mind.service | grep -q '^ExecStart=/opt/pai/mind/current/pai-mind .*--judge talk' && J=""; echo "the commit's own unit has --judge talk: $([ -z "$J" ] && echo yes || echo no)"
while [ $(date +%H%M) -lt $4 ]; do sleep 5; done
got=0; for i in {1..12}; do gh api repos/autonomous-ai/physical-ai/actions/runs/$R/artifacts --jq '.artifacts[]|.name' | grep -q lampos-arm64-$C && { got=1; break; }; sleep 180; done; [ $got = 1 ] || { echo "NO ARTIFACT"; exit 1; }
TAKE="" JUDGE=$J zsh $X/prep7.sh $C $R $N 2>&1 | tail -5 | cut -c1-300
K=$B/pipeline-$N-lamp; j=$(tar -xOf $K/carried.tar units/pai-mind.service units/pai-mind.service.d/zz-b-arm.conf | grep -c '^ExecStart=.*--judge talk$'); b=$(tar -tf $K/carried.tar | grep -c '^units/pai-body.service$'); s=$(tar -xOf $K/carried.tar units/pai-mind.service | grep -c '^LoadCredential=second:/etc/pai/voice/second.json$')
echo "judge lines $j (2 wanted), body units $b (0 wanted), the lamp's own settings $s (1 wanted)"
[[ $j == 2 && $b == 0 && $s == 1 ]] && zsh $X/send-lean.sh $N; echo "stage end $(date +%T)"
