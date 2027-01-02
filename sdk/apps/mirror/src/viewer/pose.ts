// Where the lamp's joints are, from its bus, as Lamp School's pose: what both of Mirror's pages draw and say.
//   body/joint_states   pai_msgs/JointState: each joint in radians from its servo's middle (count 2048), growing with
//                       its counts (crates/body/src/bus_out.rs `radians`)
//   body/limits         pai_msgs/BodyLimits: the shoulder's and the elbow's `folded` in counts, on a lamp that may stand
//
// The arm is measured from its fold, the one pose every lamp's arm has: it lies on its stops there. Where a lamp stands
// is its own: lamp body v1 stands tall, v2 low, its elbow still on the fold (crates/body/src/poses.rs), so a stand is a
// pose to draw and never the place to measure from. The head and the base have no fold; they are measured from the
// reference lamp's counts, as their servos are set alike on every lamp. A `home` is only where a lamp's head was found.

import { FOLDED_ARM, JOINTS, STAND, fromCounts, type Joint } from '../../../lamp-school/src/lamp/body.ts';

/** Each of lamp-school's joints by its name on the bus. */
const BUS_NAME: Record<Joint, string> = { pitch: 'head_pitch', roll: 'head_roll', yaw: 'base_yaw', shoulder: 'shoulder', elbow: 'elbow' };
const COUNTS_A_RADIAN = 4096 / (2 * Math.PI);
const MIDDLE = 2048;

export type JointStateMessage = { name?: unknown; position?: unknown };
export type LimitsMessage = { joints?: { name?: unknown; folded?: unknown }[] };

/** The counts at which this lamp is in the pose the model is drawn standing in (JOINTS' order), from its body/limits:
    the arm's are its own fold and the reference lamp's way up from there. What the message does not say stays `was`. */
export function zeroOf(message: LimitsMessage, was: readonly number[] = STAND): number[] {
  const zero = [...was];
  for (const joint of Array.isArray(message.joints) ? message.joints : []) {
    const i = JOINTS.findIndex((one) => BUS_NAME[one] === joint?.name);
    const fold = FOLDED_ARM[JOINTS[i]];
    if (fold !== undefined && typeof joint.folded === 'number' && joint.folded > 0 && joint.folded < 4096) zero[i] = joint.folded + STAND[i] - fold;
  }
  return zero;
}

/** Where the joints are, as lamp-school's pose (degrees from the reference lamp's stand, in body.ts JOINTS' order, its
    signs: the head's pitch up-positive, which is fewer counts), from a body/joint_states message, measured from `zero`
    (`zeroOf`). A joint the message does not carry is null. */
export function poseOf(message: JointStateMessage, zero: readonly number[] = STAND): (number | null)[] {
  const names = Array.isArray(message.name) ? message.name : [];
  const positions = Array.isArray(message.position) ? message.position : [];
  const counts = JOINTS.map((joint) => {
    const at = names.indexOf(BUS_NAME[joint]);
    const radians = at >= 0 ? positions[at] : undefined;
    return typeof radians === 'number' && Number.isFinite(radians) ? MIDDLE + radians * COUNTS_A_RADIAN : null;
  });
  const pose = fromCounts(counts.map((count, i) => (count === null ? 0 : count - zero[i])));
  return pose.map((degrees, i) => (counts[i] === null ? null : degrees));
}
