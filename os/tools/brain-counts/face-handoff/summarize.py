"""Summarize count.rs, keeping phases of a single case together."""
import csv
from collections import defaultdict
from itertools import product
import sys

cases = defaultdict(dict)
for row in csv.DictReader(sys.stdin):
    key = int(row['dx']), int(row['gap']), row['label']
    phase = int(row['phase'])
    if phase in cases[key]:
        raise ValueError('duplicate trial')
    cases[key][phase] = row

labels = ['none', 'same', 'different', 'one_bad']
expected = set(product([0, 80, 150], [0, 1, 3, 5, 6, 7, 11, 15, 23, 43], labels))
if set(cases) != expected or any(set(phases) != set(range(8)) for phases in cases.values()):
    raise ValueError('need all 30 cases per label and eight phase offsets')

print('Cases with a yes at every phase (out of 30 per row)')
fields = 'new_id follows again unlike same_track same_visit same_face same_at_first'.split()
print('label', *fields)
for label in labels:
    group = [rows.values() for (_, _, k), rows in cases.items() if k == label]
    print(label, *(sum(all(r[f] == '1' for r in rows) for rows in group) for f in fields))

splits = []
for (dx, gap, label), phases in cases.items():
    if label != 'different':
        continue
    kept = sum(row['same_visit'] == '1' for row in phases.values())
    if kept:
        print('replacement kept old visit', dx, 'px,', gap, 'empty looks,', kept, 'phases')
    splits.extend(int(row['separate_ms']) for row in phases.values() if row['separate_ms'])
if splits:
    print(len(splits), 'splits after', min(splits), 'to', max(splits), 'ms')
