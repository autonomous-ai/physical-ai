"""Writes the lamp's body model, from the CAD study (lamp_mass_properties.json), in pai-lean's
schema (deploy/lamp-4ace/lean-first-software.json's), with and without the steel plate, and a
sidecar with what that schema has no field for yet (inertia, joint stops, the plate's place)."""
import json, pathlib
HERE = pathlib.Path(__file__).resolve().parent
OS = HERE.parent.parent
D = json.loads((HERE / 'lamp_mass_properties.json').read_text())
FIRST = json.loads((OS / 'deploy/lamp-4ace/lean-first-software.json').read_text())
CASE = 'carriers_al'          # the README: the servo carriers are aluminium, the rest printed
L = D['assembly_links'][CASE]
HALF = 0.0762                 # the four feet's centres, a 152.4 mm square on the yaw axis
FOOT = [[HALF, HALF], [-HALF, HALF], [-HALF, -HALF], [HALF, -HALF]]
LINK_OF = {'base_yaw': 'swivel', 'shoulder': 'lower_arm', 'elbow': 'upper_arm', 'head_pitch': 'neck', 'head_roll': 'head'}
PLATE_KG, PLATE_Z = 1.0, 0.003  # the largest 5 mm steel disc that fits inside the base, on its floor (assumed)

def model(plate):
    base_m = L['base']['mass_g'] / 1000; base_c = [x / 1000 for x in L['base']['com_mm_base_frame']]
    if plate:
        m = base_m + PLATE_KG
        base_c = [(base_m*base_c[0]) / m, (base_m*base_c[1]) / m, (base_m*base_c[2] + PLATE_KG*PLATE_Z) / m]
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
        'label': (f"Lamp CAD by volume (carriers Al 6061, rest printed 1.24, servos 55 g){', +1.0 kg plate (assumed)' if plate else ''}: "
                  f"{total:.2f} kg. Not weighed; electronics missing (#12610). Feet centres. docs/body-study.md"),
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
    'plate': {'mass_kg': PLATE_KG, 'com_m': [0.0, 0.0, PLATE_Z], 'note': 'assumed: the largest 5 mm disc inside the base; #12610'},
    'feet': {'centres_m': FOOT, 'pad_diameter_m': 0.008},
}
stops = HERE / 'stops.json'
if stops.exists():
    side['joint_stops_deg'] = json.loads(stops.read_text())
(OS / 'deploy/robots/lamp/body-study.json').write_text(json.dumps(side, indent=1) + '\n')
print('written')
