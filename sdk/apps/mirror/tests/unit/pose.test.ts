// The drawn lamp's pose from the bus, on lamps of both bodies: counts as crates/body/src/poses.rs has them.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { DEG, FOLDED_ARM, HOME, STAND, tilt } from '../../../lamp-school/src/lamp/body.ts';
import { poseOf, zeroOf } from '../../src/viewer/pose.ts';

const NAMES = ['head_pitch', 'head_roll', 'base_yaw', 'shoulder', 'elbow'];
type Lamp = { folded: [number, number]; stand: [number, number] };
const V1: Lamp = { folded: [2050, 2059], stand: [2657, 2602] };  // (tall: absolute counts)
const V2: Lamp = { folded: [2042, 2049], stand: [2473, 2050] };  // (low: 431 and 1 up from its own fold)
const limits = ({ folded, stand }: Lamp) => ({ joints: [
  { name: 'shoulder', folded: folded[0], stand: stand[0] }, { name: 'elbow', folded: folded[1], stand: stand[1] },
  { name: 'head_pitch', home: 1772 }, { name: 'head_roll', home: 2044 }, { name: 'base_yaw', home: 2015 }] });
const said = (counts: number[]) => ({ name: NAMES, position: counts.map((count) => ((count - 2048) * 2 * Math.PI) / 4096) });
const drawn = (lamp: Lamp, counts: number[]) => poseOf(said(counts), zeroOf(limits(lamp))) as number[];
const close = (a: number[], b: number[], by: number, what: string) =>
  a.forEach((value, i) => assert.ok(Math.abs(value - b[i]) <= by, `${what}, ${NAMES[i]}: ${value.toFixed(1)} is not ${b[i]}`));
const FOLD = [(FOLDED_ARM.shoulder! - STAND[3]) * DEG, (FOLDED_ARM.elbow! - STAND[4]) * DEG];

test('a customer\'s v2 lamp (#13140) is drawn bent, as it stands, and not straight up', () => {
  // The page said pitch 82.0, roll -1.3, yaw 1.2, shoulder -1.1, elbow 0.2, the arm's two from its own low stand.
  const from = [STAND[0], STAND[1], STAND[2], ...V2.stand];
  const counts = [82.0, -1.3, 1.2, -1.1, 0.2].map((degrees, i) => from[i] + ((i ? 1 : -1) * degrees) / DEG);
  const pose = drawn(V2, counts);
  close(pose, [82.0, -1.3, 1.2, -12.7, -45.9], 0.1, 'the customer\'s pose');
  // Straight up, its head would point 82 degrees over where a tall lamp's does: the bent elbow takes much of it back.
  assert.ok(tilt(pose) - tilt(HOME) < 55, `the head is ${(tilt(pose) - tilt(HOME)).toFixed(0)} degrees over a tall lamp's`);
});

test('folded is one picture on both bodies', () => {
  for (const [name, lamp] of Object.entries({ V1, V2 })) close(drawn(lamp, [1900, 2044, 2015, ...lamp.folded]), [0, 0, 0, ...FOLD], 0.01, name);
});

test('a v2 lamp stands low: its shoulder part of the way up, its elbow still on the fold', () => {
  close(drawn(V2, [1018, 2044, 2015, ...V2.stand]), [77.5, 0, 0, FOLD[0] + 431 * DEG, FOLD[1] + DEG], 0.05, 'the low stand');
});

test('a v1 lamp stands tall, within a few degrees of the model, and its head is where its counts say', () => {
  close(drawn(V1, [1772, 2044, 2015, ...V1.stand]), [11.25, 0, 0, 0, 0], 4, 'the tall stand');
  // (the reference lamp's own: exactly the model)
  close(drawn({ folded: [2076, 2045], stand: [2639, 2570] }, STAND), HOME, 1e-6, 'the reference lamp');
});

test('a lamp that names no fold, or no number, is measured from the reference lamp', () => {
  assert.deepEqual(zeroOf({}), STAND);
  assert.deepEqual(zeroOf({ joints: [{ name: 'shoulder' }, { name: 'elbow', folded: 'x' }, { name: 'head_pitch', folded: 1000 }] }), STAND);
  assert.deepEqual(poseOf({ name: ['elbow'], position: [0] }).map((value) => value === null), [true, true, true, true, false]);
});
