"""What the real pai-world makes of what the real pai-ears says: world.py RUN. Each short `ears/sudden`, and its entry in `heard.sudden`: how soon it is there, how soon it has names, whether they are the ones of the windows it began in, and whether the joints' speed is the one the body told."""
import json, sys
from pathlib import Path
rows, good = [], [0, 0, 0, 0]
for f in sorted(Path(sys.argv[1]).glob('*.jsonl')):
    L = [json.loads(l) for l in open(f)]; W = [m for m in L if m['topic'] == 'world/state']
    C = [(m['at_s'] - (m['body']['window']['end_us'] - m['body']['window']['start_us']) / 1e6, m['at_s'], m['body']) for m in L if m['topic'] == 'ears/classes' and m['body']['status'] == 'scored']
    for s in (m for m in L if m['topic'] == 'ears/sudden' and m['body']['short']):
        began = s['at_s'] - s['body']['ago_ms'] / 1e3; mine = [(w['came_s'], e) for w in W for e in w['body'] or [] if abs(w['at_s'] - e['ms_ago'] / 1e3 - began) < .02]
        want = {}
        for a, z, b in C:
            if a <= began <= z and b['own_voice'] != 'present':
                for k in b['kinds']: want[k['name']] = max(want.get(k['name'], 0), k['score'])
        want = {n for n, v in sorted(want.items(), key=lambda q: -q[1])[:5] if round(v * 100)}
        named = [m for m in mine if m[1].get('sounded_like')]; last = mine[-1][1] if mine else {}; got = [g['name'] for g in last.get('sounded_like', [])]
        turn = 57 if int((began * 50 + 1) // 500) % 2 else 0; joints = last.get('my_joints_deg_s'); edge = min(began % 10, 10 - began % 10) < .5
        good = [good[0] + 1, good[1] + bool(mine), good[2] + (set(got) == want), good[3] + (joints == turn or edge)]
        rows.append(f"| {f.stem} {began:.2f} | {mine[0][0] - s['came_s']:.3f} | {named[0][0] - s['came_s']:.3f} | {', '.join(f'{g['name']} {g['sure_percent']}' for g in last.get('sounded_like', []))} | {joints} ({turn}) |" if named else f"| {f.stem} {began:.2f} | {'there' if mine else 'missing'} | no name | {sorted(want)} | {joints} ({turn}) |")
print('| Sound | In the list after, s | Named after, s | Sounded like | Joints, degrees a second (told) |\n|---|---:|---:|---|---:|'); print(*rows, sep='\n')
print(f'\n{good[0]} short sudden sounds: {good[1]} in the list, {good[2]} with the names of their own windows, {good[3]} with the right speed')
