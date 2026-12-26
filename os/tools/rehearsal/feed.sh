#!/usr/bin/env bash
# One build as a channel in a folder, by its own lamp-update, signed with a key made here and kept nowhere.
# usage: feed.sh ARTIFACT TREE SEQUENCE COMMIT KEY FEED   (FEED is the folder's path in the guest, /feed/<name>, and here)
set -euo pipefail
art=$1 tree=$2 seq=$3 commit=$4 key=$5 out=$6 there=$7
(cd "$art" && sha256sum -c --quiet SHA256SUMS)
mkdir -p "$out"
python3 -I - "$art" "$tree" "$out" <<'PY'
import json, pathlib, shutil, sys
art, tree, out = map(pathlib.Path, sys.argv[1:])
lists = json.loads((tree / "os/deploy/package-binaries.json").read_text())
for name in sorted(set(lists["core"] + lists["optional"] + lists["provisioning"])):
    if (art / name).is_file():
        shutil.copyfile(art / name, out / name)
        (out / name).chmod(0o755)
    else:
        print("not in the artifact:", name)
PY
"$out/lamp-update" manifest --binaries "$out" --deploy "$tree/os/deploy" --skills "$tree/skills" --channel rehearsal \
    --sequence "$seq" --commit "$commit" --files-url "file://$there/"
"$out/lamp-update" sign --key-file "$key" --manifest "$out/manifest.json" --out "$out/lampos-manifest.json"
"$out/lamp-update" public-key --key-file "$key" > "$out/key.pub"
