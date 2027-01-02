"""Writes the lamp's body model, from the CAD study (lamp_mass_properties.json), in pai-lean's
schema (deploy/lamp-4ace/lean-first-software.json's), with and without the steel plate, and a
sidecar with what that schema has no field for yet (inertia, joint stops, the plate's place)."""
import json, pathlib, sys
HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
OS = HERE.parent.parent
D = json.loads((HERE / 'lamp_mass_properties.json').read_text())
FIRST = json.loads((OS / 'deploy/lamp-4ace/lean-first-software.json').read_text())
CASE = 'carriers_al'          # the README: the servo carriers are aluminium, the rest printed
L = D['assembly_links'][CASE]
HALF = 0.0762                 # the four feet's centres, a 152.4 mm square on the yaw axis
FOOT = [[HALF, HALF], [-HALF, HALF], [-HALF, -HALF], [HALF, -HALF]]
LINK_OF = {'base_yaw': 'swivel', 'shoulder': 'lower_arm', 'elbow': 'upper_arm', 'head_pitch': 'neck', 'head_roll': 'head'}
from safety import OTHER_KG, OTHER_Z, PLATE_KG, PLATE_Z   # the spec's 7 kg (the PM's 14:0x)

def model(plate):
    base_m = L['base']['mass_g'] / 1000; base_c = [x / 1000 for x in L['base']['com_mm_base_frame']]
    adds = [(OTHER_KG, OTHER_Z)] + ([(PLATE_KG, PLATE_Z)] if plate else [])
    for mass, z in adds:
        m = base_m + mass
        base_c = [(base_m*base_c[0]) / m, (base_m*base_c[1]) / m, (base_m*base_c[2] + mass*z) / m]
        base_m = m
    links = []
    for first in FIRST['links']:
        link = dict(first); src = L[LINK_OF[first['joint']]]
        link['mass_kg'] = round(src['mass_g'] / 1000, 6)
        link['com_m'] = [round(x, 6) for x in src['com_m_link_frame_at_fitted_q']]
        links.append(link)
    total = base_m + sum(l['mass_kg'] for l in links)
    return {
        'schema_version': 1,
        'measurement': 'stand_in',
        'label': (f"Lamp CAD (carriers Al, rest printed) + {OTHER_KG:.2f} kg unmodelled low in the base{' + 3 kg plate' if plate else ''}: "
                  f"{total:.2f} kg, from the spec's 7 kg. Not weighed (#12610). Feet centres. docs/body-study.md"),
        'footprint_m': FOOT,
        'margin_m': 0.0,
        'base': {'mass_kg': round(base_m, 6), 'com_m': [round(x, 6) for x in base_c]},
        'links': links,
    }

for plate, name in ((False, 'lean-cad.json'), (True, 'lean-cad-plate.json')):
    (OS / 'deploy/robots/lamp' / name).write_text(json.dumps(model(plate), indent=1) + '\n')
side = {
    'schema': 'body-study sidecar 1',
    'source': 'docs/body-study.md',
    'inertia_about_com_kg_m2_link_axes': {j: L[LINK_OF[j]]['inertia_about_com_kg_m2_link_axes'] for j in LINK_OF},
    'base_inertia_about_com_kg_m2': L['base']['inertia_about_com_kg_m2_link_axes'],
    'plate': {'mass_kg': PLATE_KG, 'com_m': [0.0, 0.0, PLATE_Z], 'note': "components.md's 3 kg, on the base floor; a 5 mm disc that heavy is ~312 mm across, wider than the base (#12610)"},
    'unmodelled': {'mass_kg': round(OTHER_KG, 3), 'com_m': [0.0, 0.0, OTHER_Z], 'note': "the spec's 7 kg less the plate and the CAD: speaker, fan, camera, mics, HAT, wiring, screws"},
    'feet': {'centres_m': FOOT, 'pad_diameter_m': 0.008},
}
stops = HERE / 'results' / 'stops.json'
if stops.exists():
    side['joint_stops_deg'] = json.loads(stops.read_text())
(OS / 'deploy/robots/lamp/body-study.json').write_text(json.dumps(side, indent=1) + '\n')
print('written')
