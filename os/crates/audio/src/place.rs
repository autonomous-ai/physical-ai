//! Where the lamp's echo lies in a microphone that jumps.
//!
//! Microphone 2 has a buffer of its own that now and then gives or takes a
//! block of 5.3 ms, every two or three seconds, and nothing tells the lamp.
//! An echo canceller must then find the echo anew, and until it has, a
//! person's "stop" over the lamp's voice is lost.
//!
//! But the jumps keep two beats: the chip gives a block every 3.3 s, and once
//! its buffer is full it takes two every 5.8 s. So a jump needn't be noticed
//! after it has come. Two things are known at any moment, from sound alone:
//!
//! - **where the echo lay 0.9 s ago**, nearly for certain: the delay at which
//!   the microphone matched the speaker best, through all the sound up to now
//!   ([`Matches`]).
//! - **the beats** those certain places have jumped to ([`Beat`]). With them
//!   the place now is known, and also through a pause in which the lamp is
//!   silent. Jumps that agree on no beat count for nothing: then the echo is
//!   followed as it is found, 0.9 s late.
//!
//! Nothing here reads a clock or does I/O. All memory is taken at the start.
use crate::{CAPTURE_SAMPLES, CaptureBlock, RENDER_SAMPLES, RenderBlock};
use rustfft::{Fft, FftPlanner, num_complex::Complex32};
use std::{collections::VecDeque, sync::Arc};

/// Capture samples in one block.
const B: usize = CAPTURE_SAMPLES;
/// The latest an echo is looked for: 150 ms after the speaker was given it.
pub const MOST_SAMPLES: usize = 2_400;
/// Blocks between two looks for the best match: 100 ms.
const HOP_BLOCKS: usize = 10;
/// Sound compared in one look: 400 ms.
const LOOK: usize = 40 * B;
/// Transform length: a look and the latest echo, with room.
const N: usize = 1 << 14;
/// Looks after a moment before its place is taken as sure.
const SURE_LOOKS: usize = 7;
/// What a jump costs a way through the looks, in units of the mean match, and
/// the most one look can say. A true echo stands 20 to 30 times above the mean.
const JUMP_COST: f32 = 60.0;
const MOST_MATCH: f32 = 30.0;
/// The speaker is silent below this RMS (-44 dBFS): a look says nothing.
const SILENT_RMS: f32 = 200.0;

/// The chip's own block in capture samples: 256 at 48 kHz, 5.3 ms.
const STEP: f64 = 256.0 / 3.0;
/// Its two beats in blocks of 10 ms, measured on four recordings of one lamp
/// (26 Dec 2026): it gives a block every 3.328 s, and once its buffer is full
/// takes two every 5.785 s.
const GIVES_EVERY: f64 = 332.8;
const TAKES_EVERY: f64 = 578.5;
/// How well the jumps seen must agree on a beat before it is believed: 1 is
/// exactly, 0 not at all. Four recordings give 0.99.
const AGREE: f64 = 0.8;
/// Jumps remembered for each beat: about two minutes of speech.
const JUMPS: usize = 32;
/// Looks whose middle place is the clock's slow drift: 2.5 s.
const DRIFT_LOOKS: usize = 25;
/// Looks in a row at another place that make it the place: a beat known to a
/// look or two may put a jump one look early or late.
const ANOTHER_PLACE: usize = 5;

/// Sound kept, by its number since the start.
struct Kept {
    ring: Vec<f32>,
    pushed: usize,
}
impl Kept {
    const LEN: usize = 1 << 15;
    fn new() -> Self {
        Self {
            ring: vec![0.0; Self::LEN],
            pushed: 0,
        }
    }
    fn reset(&mut self) {
        self.pushed = 0;
    }
    fn push(&mut self, sample: f32) {
        self.ring[self.pushed & (Self::LEN - 1)] = sample;
        self.pushed += 1;
    }
    /// Samples `from..from + out.len()` into `out`; what isn't there is silence.
    fn read(&self, from: isize, out: &mut [f32]) {
        for (index, out) in out.iter_mut().enumerate() {
            let at = from + index as isize;
            let there =
                at >= 0 && (at as usize) < self.pushed && self.pushed - at as usize <= Self::LEN;
            *out = if there {
                self.ring[at as usize & (Self::LEN - 1)]
            } else {
                0.0
            };
        }
    }
}

/// The speaker's 24 kHz at the microphone's 16 kHz.
struct ToCapture {
    /// The last block and this one.
    held: [f32; 2 * RENDER_SAMPLES],
    /// For an output on a render sample, and for one between two.
    low: [[f32; Self::LEN]; 2],
}
impl ToCapture {
    const LEN: usize = 48;
    /// How many capture samples late its output is.
    const LATE: isize = 16;
    fn new() -> Self {
        let low = std::array::from_fn(|half| {
            let tap = |index: usize| {
                let x = index as f64 - 23.0 - half as f64 * 0.5;
                let sinc = if x == 0.0 {
                    1.0
                } else {
                    (std::f64::consts::PI * x * 0.62).sin() / (std::f64::consts::PI * x * 0.62)
                };
                sinc * (0.54 + 0.46 * (std::f64::consts::PI * x / 25.0).cos())
            };
            let sum: f64 = (0..Self::LEN).map(tap).sum();
            std::array::from_fn(|index| (tap(index) / sum) as f32)
        });
        Self {
            held: [0.0; 2 * RENDER_SAMPLES],
            low,
        }
    }
    fn block(&mut self, samples: &RenderBlock, out: &mut Kept) {
        self.held.copy_within(RENDER_SAMPLES.., 0);
        for (held, &sample) in self.held[RENDER_SAMPLES..].iter_mut().zip(samples) {
            *held = f32::from(sample);
        }
        for index in 0..B {
            // The point 24 render samples before output `index`'s own.
            let twice = 3 * index;
            let first = RENDER_SAMPLES + twice / 2 - 24 - 23;
            let taps = &self.low[twice % 2];
            out.push(
                self.held[first..first + Self::LEN]
                    .iter()
                    .zip(taps)
                    .map(|(a, b)| a * b)
                    .sum(),
            );
        }
    }
}

/// The delay at which the microphone matches the speaker best, look by look.
struct Matches {
    forward: Arc<dyn Fft<f32>>,
    back: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    both: Vec<Complex32>,
    match_of: Vec<Complex32>,
    scratch: Vec<Complex32>,
    sound: Vec<f32>,
    /// Whether the lamp sounded in this look.
    sounds: bool,
    best: Vec<f32>,
    next: Vec<f32>,
    matched: Vec<f32>,
    /// For each look, where each place came from.
    from: VecDeque<Vec<u16>>,
}
impl Matches {
    fn new() -> Self {
        let mut planner = FftPlanner::new();
        let (forward, back) = (planner.plan_fft_forward(N), planner.plan_fft_inverse(N));
        let scratch = forward
            .get_inplace_scratch_len()
            .max(back.get_inplace_scratch_len());
        let zero = Complex32::default();
        Self {
            forward,
            back,
            window: (0..LOOK)
                .map(|i| {
                    (std::f32::consts::PI * i as f32 / (LOOK - 1) as f32)
                        .sin()
                        .powi(2)
                })
                .collect(),
            both: vec![zero; N],
            match_of: vec![zero; N],
            sounds: false,
            scratch: vec![zero; scratch],
            sound: vec![0.0; MOST_SAMPLES + LOOK],
            best: vec![0.0; MOST_SAMPLES],
            next: vec![0.0; MOST_SAMPLES],
            matched: vec![0.0; MOST_SAMPLES],
            from: (0..=SURE_LOOKS).map(|_| vec![0; MOST_SAMPLES]).collect(),
        }
    }
    fn reset(&mut self) {
        self.best.fill(0.0);
        for from in &mut self.from {
            from.fill(0);
        }
    }
    /// First third of a look, at the newest [`LOOK`] samples. A look takes three
    /// blocks, so that none of them is long: its answer is of 0.9 s ago anyway.
    fn hear(&mut self, heard: &Kept, played: &Kept) {
        let start = heard.pushed as isize - LOOK as isize;
        let first = start - MOST_SAMPLES as isize + ToCapture::LATE;
        played.read(first, &mut self.sound);
        let loud = self.sound.iter().map(|x| x * x).sum::<f32>() / self.sound.len() as f32;
        self.sounds = start >= 0 && loud > SILENT_RMS * SILENT_RMS;
        if !self.sounds {
            return;
        }
        // Two real sounds in one transform: the microphone, and the speaker beside it.
        self.both.fill(Complex32::default());
        for (to, &sample) in self.both.iter_mut().zip(&self.sound) {
            to.im = sample;
        }
        heard.read(start, &mut self.sound[..LOOK]);
        for ((to, &sample), &window) in self.both.iter_mut().zip(&self.sound).zip(&self.window) {
            to.re = sample * window;
        }
        self.forward
            .process_with_scratch(&mut self.both, &mut self.scratch);
    }
    /// Second third: how well the two match at each delay.
    fn compare(&mut self) {
        self.matched.fill(0.0);
        if !self.sounds {
            return;
        }
        self.match_of.fill(Complex32::default());
        // 200 Hz to 5 kHz, each frequency nearly alike whatever its strength.
        for bin in N * 200 / 16_000 + 1..N * 5_000 / 16_000 {
            let (up, down) = (self.both[bin], self.both[N - bin].conj());
            // The microphone is (up + down) / 2, the speaker (up - down) / 2i.
            let heard = up + down;
            let played = (up - down) * Complex32::new(0.0, -1.0);
            let match_of = heard * played.conj();
            let even = match_of / (match_of.norm().powf(0.8) + 1e-9);
            self.match_of[bin] = even;
            self.match_of[N - bin] = even.conj();
        }
        self.back
            .process_with_scratch(&mut self.match_of, &mut self.scratch);
        // Bin -k is the match with the speaker's sound k samples after the span's
        // start, so MOST - k late.
        for late in 0..MOST_SAMPLES {
            self.matched[late] = self.match_of[(N - (MOST_SAMPLES - late)) % N].norm();
        }
        let mean = self.matched.iter().sum::<f32>() / MOST_SAMPLES as f32;
        self.matched
            .iter_mut()
            .for_each(|value| *value = (*value / mean.max(1e-12)).min(MOST_MATCH));
    }
    /// Last third. Returns the sure place of the middle of the look
    /// [`SURE_LOOKS`] ago, and whether this one heard the lamp.
    fn settle(&mut self) -> (usize, bool) {
        let top = (0..MOST_SAMPLES).fold(0, |a, b| if self.best[b] > self.best[a] { b } else { a });
        let far = self.best[top] - JUMP_COST;
        let mut from = self
            .from
            .pop_front()
            .unwrap_or_else(|| vec![0; MOST_SAMPLES]);
        for (place, from) in from.iter_mut().enumerate() {
            // A clock's slow drift: 3 samples a look at most.
            let (low, high) = (place.saturating_sub(3), (place + 3).min(MOST_SAMPLES - 1));
            let near =
                (low..=high).fold(low, |a, b| if self.best[b] > self.best[a] { b } else { a });
            let (value, source) = if self.best[near] >= far {
                (self.best[near], near)
            } else {
                (far, top)
            };
            self.next[place] = value + self.matched[place];
            *from = source as u16;
        }
        self.from.push_back(from);
        std::mem::swap(&mut self.best, &mut self.next);
        let mut place =
            (0..MOST_SAMPLES).fold(0, |a, b| if self.best[b] > self.best[a] { b } else { a });
        // Only differences count; kept small so that f32 stays exact enough.
        let top = self.best[place];
        self.best.iter_mut().for_each(|value| *value -= top);
        for from in self.from.iter().rev().take(SURE_LOOKS) {
            place = usize::from(from[place]);
        }
        (place, self.sounds)
    }
}

/// Jumps that come at even intervals.
struct Beat {
    every: f64,
    /// When they were seen, in blocks.
    seen: VecDeque<f64>,
    /// A moment at which one came, once enough of them agree.
    at: Option<f64>,
}
impl Beat {
    fn new(every: f64) -> Self {
        Self {
            every,
            seen: VecDeque::with_capacity(JUMPS + 1),
            at: None,
        }
    }
    fn reset(&mut self) {
        self.seen.clear();
        self.at = None;
    }
    fn saw(&mut self, block: f64) {
        self.seen.push_back(block);
        if self.seen.len() > JUMPS {
            self.seen.pop_front();
        }
        let (mut across, mut up) = (0.0, 0.0);
        for block in &self.seen {
            let angle = std::f64::consts::TAU * block / self.every;
            across += angle.cos() / self.seen.len() as f64;
            up += angle.sin() / self.seen.len() as f64;
        }
        // One jump alone agrees with itself, and says nothing.
        self.at = (self.seen.len() > 1 && f64::hypot(across, up) > AGREE)
            .then(|| up.atan2(across) / std::f64::consts::TAU * self.every);
    }
    /// How many came up to `block`, from a moment that stays the same.
    fn count(&self, block: f64) -> f64 {
        self.at
            .map_or(0.0, |at| ((block - at) / self.every).floor())
    }
}

/// What the beats have added and taken up to `block`, in samples.
fn jumped(gives: &Beat, takes: &Beat, block: f64) -> f64 {
    STEP * (gives.count(block) - 2.0 * takes.count(block))
}

/// The middle one of `values`, of which there is one at least.
fn middle_of(values: impl Iterator<Item = f64>, sorted: &mut Vec<f64>) -> f64 {
    sorted.clear();
    sorted.extend(values);
    sorted.sort_unstable_by(f64::total_cmp);
    sorted[sorted.len() / 2]
}

/// How late the echo lies, block by block.
pub struct EchoPlace {
    to_capture: ToCapture,
    heard: Kept,
    played: Kept,
    matches: Matches,
    blocks: usize,
    /// Whether each of the last looks heard the lamp, newest last.
    heard_it: VecDeque<bool>,
    /// The sure places of moments the lamp was heard in, with their blocks.
    sure: VecDeque<(f64, usize)>,
    /// The place sure last, and whether the lamp was heard there.
    last: Option<(usize, bool)>,
    gives: Beat,
    takes: Beat,
    /// The place less what the beats have added and taken.
    rest: Option<f64>,
    sorted: Vec<f64>,
}

impl Default for EchoPlace {
    fn default() -> Self {
        Self::new()
    }
}

impl EchoPlace {
    pub fn new() -> Self {
        Self {
            to_capture: ToCapture::new(),
            heard: Kept::new(),
            played: Kept::new(),
            matches: Matches::new(),
            blocks: 0,
            heard_it: VecDeque::with_capacity(SURE_LOOKS + 2),
            sure: VecDeque::with_capacity(DRIFT_LOOKS + 1),
            last: None,
            gives: Beat::new(GIVES_EVERY),
            takes: Beat::new(TAKES_EVERY),
            rest: None,
            sorted: Vec::with_capacity(DRIFT_LOOKS),
        }
    }

    /// Forget everything, wherever the canceller is reset.
    pub fn reset(&mut self) {
        self.to_capture = ToCapture::new();
        self.heard.reset();
        self.played.reset();
        self.matches.reset();
        self.blocks = 0;
        self.heard_it.clear();
        self.sure.clear();
        self.last = None;
        self.gives.reset();
        self.takes.reset();
        self.rest = None;
    }

    /// One block as the speaker was given it, before the capture block of the
    /// same moment.
    pub fn render(&mut self, samples: &RenderBlock) {
        self.to_capture.block(samples, &mut self.played);
    }

    /// How many capture samples after the speaker was given it the echo now
    /// lies in the microphone. `None` until it has been found.
    pub fn place(&self) -> Option<f64> {
        self.place_in(0.0)
    }

    /// Where it will lie `ahead` blocks after the last sample heard, by the beats known now.
    pub fn place_in(&self, ahead: f64) -> Option<f64> {
        let at = self.blocks as f64 + ahead;
        self.rest
            .map(|rest| rest + jumped(&self.gives, &self.takes, at))
    }

    /// One microphone block before cancellation.
    pub fn capture(&mut self, raw: &CaptureBlock) {
        for &sample in raw {
            self.heard.push(f32::from(sample));
        }
        self.blocks += 1;
        match self.blocks % HOP_BLOCKS {
            0 => self.matches.hear(&self.heard, &self.played),
            1 if self.blocks > HOP_BLOCKS => self.matches.compare(),
            2 if self.blocks > HOP_BLOCKS => self.settle(self.blocks - 2),
            _ => {}
        }
    }

    /// The look taken at block `looked` is done.
    fn settle(&mut self, looked: usize) {
        let (place, heard) = self.matches.settle();
        self.heard_it.push_back(heard);
        if self.heard_it.len() <= SURE_LOOKS {
            return;
        }
        let heard = self.heard_it.pop_front().unwrap_or(false);
        // The middle of the look that is sure now, if there was sound before it.
        let Some(block) = looked.checked_sub(LOOK / B / 2 + SURE_LOOKS * HOP_BLOCKS) else {
            return;
        };
        let block = block as f64;
        if let (Some((before, true)), true) = (self.last, heard) {
            let jump = (place as f64 - before as f64) / STEP;
            let between = block - HOP_BLOCKS as f64 / 2.0;
            // Both beats together leave one block less.
            match jump.round() as i32 {
                _ if (jump - jump.round()).abs() > 0.25 => {}
                1 => self.gives.saw(between),
                -2 => self.takes.saw(between),
                -1 => {
                    self.gives.saw(between);
                    self.takes.saw(between);
                }
                _ => {}
            }
        }
        self.last = Some((place, heard));
        if heard {
            self.sure.push_back((block, place));
            if self.sure.len() > DRIFT_LOOKS {
                self.sure.pop_front();
            }
        }
        if self.sure.is_empty() {
            return;
        }
        // A jump the beats don't know: once the newest looks agree on another
        // place than the ones before, those before say nothing any more.
        let (gives, takes) = (&self.gives, &self.takes);
        let rest = |&(block, place): &(f64, usize)| place as f64 - jumped(gives, takes, block);
        let middle = middle_of(self.sure.iter().map(rest), &mut self.sorted);
        let other = |look: &(f64, usize)| f64::abs(rest(look) - middle) > STEP / 2.0;
        let others = self
            .sure
            .iter()
            .rev()
            .take_while(|look| other(look))
            .count();
        if others >= ANOTHER_PLACE {
            self.sure.drain(..self.sure.len() - others);
        }
        self.rest = Some(middle_of(self.sure.iter().map(rest), &mut self.sorted));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lamp that hisses and its microphone, whose echo lies `late` seconds behind at each moment.
    struct Room {
        place: EchoPlace,
        played: Vec<f32>,
        seed: u32,
        block: usize,
    }
    impl Room {
        fn new() -> Self {
            Self {
                place: EchoPlace::new(),
                played: Vec::new(),
                seed: 7,
                block: 0,
            }
        }
        /// One block; what the program makes of it and what is true at its end, both in samples.
        fn hear(&mut self, sounds: bool, late: impl Fn(f64) -> f64) -> (Option<f64>, f64) {
            let mut render = [0i16; RENDER_SAMPLES];
            for sample in &mut render {
                self.seed ^= self.seed << 13;
                self.seed ^= self.seed >> 17;
                self.seed ^= self.seed << 5;
                let noise = (self.seed >> 18) as f32 - 8_192.0;
                *sample = if sounds { noise as i16 } else { 0 };
                self.played.push(f32::from(*sample));
            }
            self.place.render(&render);
            let first = self.block * B;
            let heard: CaptureBlock = std::array::from_fn(|index| {
                let t = (first + index) as f64 / 16_000.0;
                let at = (t - late(t)) * 24_000.0;
                if at < 0.0 {
                    return 0;
                }
                let part = at.fract() as f32;
                let one = self.played.get(at as usize).copied().unwrap_or(0.0);
                let two = self.played.get(at as usize + 1).copied().unwrap_or(0.0);
                ((one + (two - one) * part) * 0.5) as i16
            });
            self.place.capture(&heard);
            self.block += 1;
            let now = self.block as f64 / 100.0;
            (self.place.place(), late(now) * 16_000.0)
        }
        /// The share of blocks from `from` to `to` seconds in which the place was right to 1 ms.
        fn right(
            &mut self,
            from: f64,
            to: f64,
            sounds: impl Fn(f64) -> bool,
            late: impl Fn(f64) -> f64,
        ) -> f64 {
            let (mut right, mut all) = (0.0, 0.0);
            while (self.block as f64) < to * 100.0 {
                let t = self.block as f64 / 100.0;
                let (says, is) = self.hear(sounds(t), &late);
                if t >= from && sounds(t) {
                    all += 1.0;
                    right += f64::from(says.is_some_and(|says| (says - is).abs() < 16.0));
                }
            }
            right / all
        }
    }
    /// The delay of a microphone that gives a block at each of its beats, from `first` on.
    fn beating(first: f64) -> impl Fn(f64) -> f64 {
        move |t| 0.050 + 256.0 / 48_000.0 * ((t - first) / 3.328 + 1.0).floor().max(0.0)
    }

    #[test]
    fn a_microphone_that_jumps_on_its_beat_is_known_beforehand() {
        let mut room = Room::new();
        let right = room.right(12.0, 30.0, |_| true, beating(2.0));
        assert!(right > 0.97, "{right}");
    }

    #[test]
    fn a_microphone_that_keeps_no_beat_is_followed_as_it_is_found() {
        // Jumps at moments that agree on nothing: each is seen 0.9 s later, and none is made up.
        const AT: [f64; 7] = [3.0, 7.9, 9.7, 14.3, 17.8, 23.1, 24.9];
        let late =
            |t: f64| 0.050 + 256.0 / 48_000.0 * AT.iter().filter(|&&at| t >= at).count() as f64;
        let mut room = Room::new();
        let mut moves = 0;
        let mut last = None;
        let (mut right, mut all) = (0.0, 0.0);
        while room.block < 2_800 {
            let (says, is) = room.hear(true, late);
            if room.block > 200 {
                all += 1.0;
                right += f64::from(says.is_some_and(|says| (says - is).abs() < 16.0));
            }
            if let (Some(before), Some(now)) = (last, says)
                && f64::abs(now - before) > 16.0
            {
                moves += 1;
            }
            last = says;
        }
        assert_eq!(room.place.gives.at, None);
        assert_eq!(moves, AT.len());
        assert!(right / all > 0.5, "{}", right / all);
    }

    #[test]
    fn after_a_pause_the_place_is_right_from_the_first_word() {
        let mut room = Room::new();
        let speaks = |t: f64| !(16.0..26.0).contains(&t);
        room.right(0.0, 26.0, speaks, beating(2.0));
        // Three jumps came while it was silent, and nobody could hear them.
        let right = room.right(26.0, 26.5, speaks, beating(2.0));
        assert!(right > 0.95, "{right}");
    }

    #[test]
    fn a_microphone_that_stands_still_stays_where_it_is() {
        let mut room = Room::new();
        assert!(room.right(2.0, 10.0, |_| true, |_| 0.0634) > 0.99);
    }

    #[test]
    fn one_jump_is_no_beat_and_jumps_that_disagree_are_none() {
        let mut beat = Beat::new(GIVES_EVERY);
        beat.saw(100.0);
        assert_eq!(beat.at, None);
        beat.saw(100.0 + GIVES_EVERY);
        assert_eq!(
            beat.count(100.0 + 3.5 * GIVES_EVERY) - beat.count(100.0 - 0.5),
            4.0
        );
        beat.saw(100.0 + 1.5 * GIVES_EVERY);
        beat.saw(100.0 + 2.5 * GIVES_EVERY);
        assert_eq!(beat.at, None);
    }
}
