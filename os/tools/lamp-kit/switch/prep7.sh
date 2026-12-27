# prep7.sh COMMIT RUN NAME : a build 7 for the test lamp with the NEW switch (arm.py of the commit itself): everything of the build but the body. Switches nothing
set -u; C=$1; RUN=$2; N=$3; G=${KIT:-$HOME/lamp-kit}; B=$G/builds; R=${REPO:-$HOME/lamp-kit/repo}; A=$B/pipeline-$N; W=$A-src; ST=$A-steps.sh; K=$A-lamp
[[ -e $A/TREE ]] || gh run download $RUN -R autonomous-ai/physical-ai -n lampos-arm64-$C -D $A || { echo "no artifact"; exit 1; }
[[ $(cat $A/TREE) == $(git -C $R rev-parse "$C^{tree}") ]] || { echo "TREE DIFFERS"; exit 1; }
echo "$(date +%T) files $(ls $A | wc -l | tr -d ' '), bad $(cd $A && shasum -a 256 -c SHA256SUMS 2>&1 | grep -vc ': OK$')"
mkdir -p $W $K; git -C $R archive -o $A.tar $C os sdk robots skills && tar -C $W -xf $A.tar && rm $A.tar
[[ -z ${JUDGE:-} ]] || { u=$W/os/deploy/product/pai-mind.service; python3 -I - $u $JUDGE <<'E' || exit 1
import sys,re
s=open(sys.argv[1]).read(); L=[l for l in s.split("\n") if l.startswith("ExecStart=/opt/pai/mind/current/pai-mind ")]
assert len(L)==1 and "--judge" not in L[0]; e=L[0]
assert not e.endswith("\\"); open(sys.argv[1],"w").write(s.replace(e,e+" --judge "+sys.argv[2]))
E
grep '^ExecStart=' $u; }
( cd $W && python3 -I -B os/tools/brain-v3-arm/arm.py $A --root $W ${=TAKE:-} --out $ST ) || exit 1; sh -n $ST || exit 1
cp -c $A/* $K/ && cp $ST $K/barm-steps.sh; echo "$(ls $K | wc -l | tr -d ' ') files, $(du -sh $K | cut -f1), not ARM64: $(cd $K && for n in *; do file $n | grep -q ELF && ! file $n | grep -q aarch64 && echo $n; done | tr '\n' ' ')"
echo "$(date +%T) prepared $K, nothing sent"
