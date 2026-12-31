//! The lamp's sounds with no words: "hm?" to a tap on its head, another as it is woken, the breath it falls asleep with,
//! and the ring before the words of what somebody set. Made here.
use pai_msgs::{OwnSound, Ring};

/// The samples of `sound`, 24 kHz, one channel. Each `telling` is a little another one, as nobody says "hm?" twice alike.
pub fn samples(sound: OwnSound, telling: &str) -> Vec<i16> {
    let shape = match sound {
        OwnSound::Hm => &HM,
        OwnSound::Waking => &WAKING,
        OwnSound::Breath => &BREATH,
    };
    let mut samples = as_loud_as(&throat(shape, telling), DBFS);
    samples.resize(samples.len().div_ceil(CHUNK) * CHUNK, 0);
    samples
}

/// Speaker samples a second.
pub const RATE: u32 = 24_000;
/// Samples in one speaker chunk.
pub const CHUNK: usize = 240;
/// How loud while it sounds, as RMS.
pub const DBFS: f64 = OwnSound::DBFS;

/// A course over the sound: where along it, from 0 to 1, and how much there.
type Course = &'static [[f64; 2]];

/// A sound of a throat, by what can be measured on a person's. Two pure notes with a gap between them, as "hm?" was, are
/// a busy signal to a model that names sounds, and a tone from end to end is no breath (27 Dec 2026, #13006).
struct Shape {
    lasts_ms: u32,
    /// The pitch in Hz. The lamp's voice speaks around 250, from 200 to 360.
    pitch: Course,
    loud: Course,
    /// How much of it is air, from 0, all voice, to 1, all breath.
    air: Course,
    /// What the mouth lets through: the pitch of each place where it rings, how wide that is, and how much of it.
    mouth: &'static [[f64; 3]],
}

/// The lips nearly closed.
const HUMS: &[[f64; 3]] = &[
    [380.0, 90.0, 1.0],
    [1_150.0, 160.0, 0.35],
    [2_500.0, 250.0, 0.15],
    [3_500.0, 350.0, 0.06],
];
/// A little open, as somebody breathes out.
const BREATHES: &[[f64; 3]] = &[
    [620.0, 160.0, 1.0],
    [1_350.0, 220.0, 0.5],
    [2_700.0, 350.0, 0.25],
];

/// "Hm?": one breath, a small dip and then up, as a question. A person's is 0.27 s long (64 of 17 people).
const HM: Shape = Shape {
    lasts_ms: 360,
    pitch: &[[0.0, 262.0], [0.35, 222.0], [1.0, 330.0]],
    loud: &[[0.0, 0.0], [0.12, 0.8], [0.6, 1.0], [0.8, 0.8], [1.0, 0.0]],
    air: &[[0.0, 0.6], [0.15, 0.12], [0.8, 0.12], [1.0, 0.7]],
    mouth: HUMS,
};
/// "Mmm?" out of a sleep: lower, slower and with more air, and only its end asks.
const WAKING: Shape = Shape {
    lasts_ms: 620,
    pitch: &[[0.0, 205.0], [0.35, 185.0], [0.6, 188.0], [1.0, 250.0]],
    loud: &[[0.0, 0.0], [0.2, 0.7], [0.55, 1.0], [0.8, 0.7], [1.0, 0.0]],
    air: &[[0.0, 0.6], [0.3, 0.2], [0.75, 0.18], [1.0, 0.7]],
    mouth: HUMS,
};
/// The breath as a hand puts it to sleep: some voice as it begins to fall, and then air alone. A person's sigh is 0.76 s
/// long, there in 0.06 s and gone over 0.4, with a voice in a quarter of it (281 people).
const BREATH: Shape = Shape {
    lasts_ms: OwnSound::BREATH_MS,
    pitch: &[[0.0, 240.0], [0.4, 205.0], [1.0, 175.0]],
    loud: &[
        [0.0, 0.0],
        [0.09, 1.0],
        [0.25, 0.8],
        [0.6, 0.35],
        [1.0, 0.0],
    ],
    air: &[
        [0.0, 0.75],
        [0.12, 0.55],
        [0.3, 0.8],
        [0.5, 1.0],
        [1.0, 1.0],
    ],
    mouth: BREATHES,
};
/// How far one telling's pitch lies from another's at the most, and how much each period differs from the one before.
const TELLINGS_DIFFER: f64 = 0.05;
const PERIODS_DIFFER: f64 = 0.02;
/// The share of each period in which the throat is open.
const OPEN: f64 = 0.6;

/// How much of `course` there is at `along`, with no corner in it.
fn at(course: Course, along: f64) -> f64 {
    let next = course.iter().position(|[to, _]| *to >= along);
    let next = next.unwrap_or(course.len() - 1).max(1);
    let ([from, was], [to, will]) = (course[next - 1], course[next]);
    let share = ((along - from) / (to - from)).clamp(0.0, 1.0);
    was + (will - was) * (0.5 - 0.5 * (std::f64::consts::PI * share).cos())
}

/// `shape` as a throat makes it: a pulse for each period, no two of them quite alike, and air, through the mouth.
fn throat(shape: &Shape, telling: &str) -> Vec<f64> {
    use std::f64::consts::{PI, TAU};
    let rate = f64::from(RATE);
    let length = (RATE * shape.lasts_ms / 1_000) as usize;
    // Chance that is the same for the same telling (FNV, then xorshift).
    let mut state = (telling.bytes()).fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| {
        (sum ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
    }) | 1;
    let mut chance = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as f64 / (1_u64 << 53) as f64 * 2.0 - 1.0
    };
    let higher = 1.0 + TELLINGS_DIFFER * chance();
    // Of each place where the mouth rings: what it keeps of its last two samples, and those.
    let mut rings: Vec<([f64; 3], [f64; 2])> = (shape.mouth.iter())
        .map(|[hertz, wide, _]| {
            let keeps = (-PI * wide / rate).exp();
            let (one, two) = (2.0 * keeps * (TAU * hertz / rate).cos(), -keeps * keeps);
            ([1.0 - one - two, one, two], [0.0; 2])
        })
        .collect();
    let (mut phase, mut pulse) = (0.0_f64, 0.0_f64);
    let (mut differs, mut louder) = (1.0, 1.0);
    let mut made = Vec::with_capacity(length);
    for n in 0..length {
        let along = n as f64 / length as f64;
        let hertz = at(shape.pitch, along) * higher * differs;
        phase += hertz / rate;
        if phase >= 1.0 {
            phase -= 1.0;
            differs = 1.0 + PERIODS_DIFFER * chance();
            louder = 1.0 + 4.0 * PERIODS_DIFFER * chance();
        }
        let is_open = phase < OPEN;
        let was = std::mem::replace(
            &mut pulse,
            if is_open {
                (PI * phase / OPEN).sin().powi(2)
            } else {
                0.0
            },
        );
        let voice = (pulse - was) * rate / hertz / 6.0 * louder;
        let breath = chance() * 0.87 * if is_open { 1.0 } else { 0.35 };
        let air = at(shape.air, along);
        let given = voice * (1.0 - air) + breath * air;
        let mut sample = 0.0;
        for (([takes, one, two], last), [.., much]) in rings.iter_mut().zip(shape.mouth) {
            let now = *takes * given + *one * last[0] + *two * last[1];
            *last = [now, last[0]];
            sample += much * now;
        }
        made.push(sample * at(shape.loud, along));
    }
    made
}

/// A ring, and where each telling of it ends: it may end early at any of these places, and at no other.
pub struct Rung {
    pub samples: Vec<i16>,
    pub ends: Vec<u64>,
}

/// How soft a wake-up call begins: hardly there.
const WAKES_FROM_DBFS: f64 = -42.0;
/// It has grown to the full after this long, and rings on for as long as one more telling.
const GROWS_S: f64 = 30.0;
/// From one telling to the next, at its beginning and once it has grown.
const APART_S: [f64; 2] = [5.0, 2.4];

/// The samples of `ring`, 24 kHz, one channel.
pub fn ring(ring: Ring) -> Rung {
    let mut rung = Rung {
        samples: Vec::new(),
        ends: Vec::new(),
    };
    let mut at_s = 0.0;
    loop {
        let grown = match ring {
            Ring::Timer => 1.0,
            Ring::WakeUp => (at_s / GROWS_S).min(1.0),
        };
        let dbfs = WAKES_FROM_DBFS + (DBFS - WAKES_FROM_DBFS) * grown;
        rung.samples.extend(as_loud_as(&telling(grown), dbfs));
        rung.ends.push(rung.samples.len() as u64);
        if grown >= 1.0 {
            return rung;
        }
        at_s += APART_S[0] + (APART_S[1] - APART_S[0]) * grown;
        let next = (at_s * f64::from(RATE)) as usize;
        rung.samples.resize(next.div_ceil(CHUNK) * CHUNK, 0);
    }
}

/// One telling of the ring: two warm notes, the second lower, as one calls somebody by name. `grown`, from 0 to 1: soft
/// ones have fewer overtones, as a voice has. Another ring is another function in its place.
fn telling(grown: f64) -> Vec<f64> {
    use std::f64::consts::{PI, TAU};
    /// When each begins, in seconds, how long it lasts, from what pitch to what, and how much it wavers.
    const NOTES: [[f64; 5]; 2] = [
        [0.0, 0.20, 587.0, 580.0, 0.0],
        [0.24, 0.42, 494.0, 488.0, 0.006],
    ];
    let rate = f64::from(RATE);
    let bright = 0.4 + 0.6 * grown;
    let mut told = vec![0.0; (RATE as usize * 4 / 5).div_ceil(CHUNK) * CHUNK];
    for [begins_s, lasts_s, from_hz, to_hz, wavers] in NOTES {
        let (first, length) = ((begins_s * rate) as usize, (lasts_s * rate) as usize);
        let edge = |within_s: f64, n: usize| {
            let share = n as f64 / (within_s * rate);
            0.5 - 0.5 * (PI * share.min(1.0)).cos()
        };
        let mut phase = 0.0_f64;
        for (n, sample) in told[first..first + length].iter_mut().enumerate() {
            let along = n as f64 / length as f64;
            let waver = 1.0 + wavers * along * (TAU * 5.2 * n as f64 / rate).sin();
            phase += TAU * from_hz * (to_hz / from_hz).powf(along) * waver / rate;
            let gain = edge(0.04, n) * edge(0.11, length - 1 - n);
            for (k, loud) in [1.0, 0.35 * bright, 0.12 * bright, 0.05 * bright]
                .into_iter()
                .enumerate()
            {
                *sample += gain * loud * ((k + 1) as f64 * phase).sin();
            }
        }
    }
    told
}

/// `sound` with `dbfs` RMS over its loudest tenth of a second.
fn as_loud_as(sound: &[f64], dbfs: f64) -> Vec<i16> {
    let window = (RATE / 10) as usize;
    let power = |start: usize| {
        let sum: f64 = sound[start..start + window].iter().map(|v| v * v).sum();
        sum / window as f64
    };
    let starts = (0..=sound.len() - window).step_by(CHUNK);
    let loudest = starts.map(power).fold(0.0_f64, f64::max).sqrt();
    let scale = 32_767.0 * 10f64.powf(dbfs / 20.0) / loudest;
    (sound.iter().map(|value| (value * scale).round() as i16)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudest_dbfs(samples: &[i16]) -> f64 {
        let power = |part: &[i16]| {
            part.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / part.len() as f64
        };
        let parts = samples.windows((RATE / 10) as usize).step_by(CHUNK);
        20.0 * (parts.map(power).fold(0.0, f64::max).sqrt() / 32_767.0).log10()
    }

    const ALL: [OwnSound; 3] = [OwnSound::Hm, OwnSound::Waking, OwnSound::Breath];

    /// As loud as the others, with no click at either end and no hole within, and gone once it says so.
    #[test]
    fn each_is_one_sound_from_its_begin_to_its_end() {
        for sound in ALL {
            let told = samples(sound, "a-1");
            assert_eq!(told.len() % CHUNK, 0);
            assert!((loudest_dbfs(&told) - DBFS).abs() < 0.1, "{sound:?}");
            let ends = told[..24].iter().chain(&told[told.len() - 24..]);
            assert!(ends.clone().all(|one| one.unsigned_abs() < 40), "{sound:?}");
            // Its middle, in pieces of 20 ms.
            let middle = &told[told.len() / 10..told.len() * 4 / 5];
            for piece in middle.chunks_exact(480) {
                let most = piece.iter().map(|one| one.unsigned_abs()).max();
                assert!(most > Some(300), "{sound:?}: {most:?}");
            }
        }
        let breath = samples(OwnSound::Breath, "a-1").len();
        assert_eq!(breath, (OwnSound::BREATH_MS * RATE / 1_000) as usize);
    }

    /// The same ask sounds the same if it is made again, and no other ask does.
    #[test]
    fn no_two_tellings_are_the_same() {
        for sound in ALL {
            assert_eq!(samples(sound, "a-1"), samples(sound, "a-1"));
            assert_ne!(samples(sound, "a-1"), samples(sound, "a-2"));
        }
    }

    /// Who waits for the end of the words counts on this.
    #[test]
    fn no_ring_is_longer_than_it_says() {
        for one in [Ring::Timer, Ring::WakeUp] {
            let most = one.at_most_s() * u64::from(RATE);
            assert!(ring(one).samples.len() as u64 <= most, "{one:?}");
        }
    }

    /// Short, as loud as its other sounds, and with no click at either end.
    #[test]
    fn a_timer_rings_once() {
        let rung = ring(Ring::Timer);
        assert_eq!(rung.ends, [rung.samples.len() as u64]);
        assert_eq!(rung.samples.len(), RATE as usize * 4 / 5);
        assert!((loudest_dbfs(&rung.samples) - DBFS).abs() < 0.1);
        assert_eq!((rung.samples[0], rung.samples.last()), (0, Some(&0)));
    }

    /// Each telling is louder than the one before and comes sooner, and each ends in silence.
    #[test]
    fn a_wake_up_call_grows_to_the_full() {
        let rung = ring(Ring::WakeUp);
        let mut from = 0;
        let mut told = Vec::new();
        for end in &rung.ends {
            let part = &rung.samples[from..*end as usize];
            assert_eq!(part.last(), Some(&0));
            told.push(loudest_dbfs(part));
            from = *end as usize;
        }
        assert!(told.is_sorted(), "{told:?}");
        assert!(
            (told[0] - WAKES_FROM_DBFS).abs() < 0.5 && (told.last().unwrap() - DBFS).abs() < 0.1
        );
        let apart: Vec<u64> = rung.ends.windows(2).map(|two| two[1] - two[0]).collect();
        assert!(apart.is_sorted_by(|a, b| a >= b), "{apart:?}");
        let lasts_s = rung.samples.len() as f64 / f64::from(RATE);
        assert!((GROWS_S..GROWS_S + 5.0).contains(&lasts_s), "{lasts_s}");
    }
}
