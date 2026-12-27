# pack.sh : finished text files over 5 MB in my recordings, one at a time; gzip keeps the plain one until the packed one is whole
cd ~/lamp-sessions || exit 1; n=0; bad=0
find 7u7d-7f7f540b8f 7v1-a3a77b0dc8 trial3-e8c26d8098 7t8q-c34cb3db44 . -type f \( -name '*.jsonl' -o -name '*.txt' -o -name '*.json' -o -name '*.log' \) -size +5M -mmin +5 2>/dev/null | sed 's#^\./##' | awk '!s[$0]++' > $1
while IFS= read -r f; do [ -e "$f.gz" ] && { echo "both there: $f"; continue; }; a=$(shasum -a 256 < "$f"); nice -n 15 gzip -6 -k "$f" && b=$(gzip -dc "$f.gz" | shasum -a 256) && [ "$a" = "$b" ] && { nice gzip -f -6 "$f"; n=$((n+1)); } || { echo "BAD $f"; bad=$((bad+1)); }; done < $1; echo "packed $n, bad $bad"
