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

print('Seat results, all eight phases required per case')
for label in labels:
    group = [rows.values() for (_, _, k), rows in cases.items() if k == label]
    def count(predicate):
        return sum(all(predicate(row) for row in rows) for rows in group)
    print(label, 'open at end', count(lambda r: r['open'] == '1'),
          'retained throughout return', count(lambda r: r['missing'] == '0'),
          'fresh at end', count(lambda r: r['open'] == '1' and r['old'] == '0'),
          'ever open with old drink', count(lambda r: int(r['old_visible']) > 0))
    if label == 'different':
        resolved = [r for rows in group for r in rows if r['same_track'] == '0']
        print('World resolved', len(resolved), 'of 240 phase runs,',
              sum(r['old_after_split'] != '0' for r in resolved),
              'ever open with old drink after track changed')
        for (dx, gap, kind), phases in cases.items():
            if kind != label:
                continue
            failed = sum(r['open'] != '1' or r['old'] != '0' for r in phases.values())
            if failed:
                print('miss at end', dx, 'px,', gap, 'empty looks,', failed, 'phases')

print('Missing looks and final drink per placement, all phases required')
print('dx gap missing same_retained one_bad_retained replacement_fresh')
for dx, gap in sorted({(d, g) for d, g, _ in cases}):
    def success(k):
        return int(all(r['open'] == '1' and
                       (r['old'] == '0' if k == 'different' else r['missing'] == '0')
                       for r in cases[dx, gap, k].values()))
    print(dx, gap, int(gap > 0), *(success(k) for k in ('same', 'one_bad', 'different')))
