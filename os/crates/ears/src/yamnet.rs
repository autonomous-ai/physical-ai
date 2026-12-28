//! YAMNet computed here, not under tract: the same weights, read from the
//! pinned files, in the order and shapes the pinned graph has them.
//!
//! The graph is MobileNet: one 3 x 3 convolution, thirteen pairs of a
//! depthwise 3 x 3 and a pointwise 1 x 1 convolution (each with a ReLU), the
//! mean over what is left of the picture, and one dense layer to 521 classes.
//! Values are kept channels-last, so a depthwise step works through its
//! channels four at a time and a pointwise step is a matrix product.
use crate::classes::{FRAMES, MELS};
use lanes::V;

/// Channels in and out of each depthwise + pointwise pair, and the stride.
const PAIRS: [(usize, usize, usize); 13] = [
    (32, 64, 1),
    (64, 128, 2),
    (128, 128, 1),
    (128, 256, 2),
    (256, 256, 1),
    (256, 512, 2),
    (512, 512, 1),
    (512, 512, 1),
    (512, 512, 1),
    (512, 512, 1),
    (512, 512, 1),
    (512, 1024, 2),
    (1024, 1024, 1),
];
const FIRST: usize = 32;
const LAST: usize = 1024;
/// Outputs worked at once in a matrix product: four registers.
const WIDE: usize = 16;

/// The number of weight tensors the graph's convolutions and dense layer
/// read: a weight and a bias each.
pub const TENSORS: usize = 2 * (1 + 2 * PAIRS.len() + 1);

pub struct Network {
    /// `[tap][FIRST]`
    first: Vec<f32>,
    first_bias: Vec<f32>,
    pairs: Vec<Pair>,
    dense: Dense,
}

struct Pair {
    stride: usize,
    /// `[tap][channels in]`
    depthwise: Vec<f32>,
    depthwise_bias: Vec<f32>,
    pointwise: Dense,
}

/// A matrix product with a bias: weights packed in blocks of [`WIDE`]
/// outputs, each block `[input][WIDE]`, the last one filled with zeros.
struct Dense {
    inputs: usize,
    outputs: usize,
    weights: Vec<f32>,
    bias: Vec<f32>,
}

impl Dense {
    /// `weights` as the file has them: `[output][input]`.
    fn new(inputs: usize, outputs: usize, weights: &[f32], bias: Vec<f32>) -> Self {
        let blocks = outputs.div_ceil(WIDE);
        let mut packed = vec![0.0; blocks * inputs * WIDE];
        for (output, row) in weights.chunks_exact(inputs).enumerate() {
            for (input, &weight) in row.iter().enumerate() {
                packed[(output / WIDE * inputs + input) * WIDE + output % WIDE] = weight;
            }
        }
        Self {
            inputs,
            outputs,
            weights: packed,
            bias,
        }
    }

    /// `from` is `[row][inputs]`; `to` is `[row][outputs]`.
    fn run(&self, from: &[f32], to: &mut [f32], relu: bool) {
        let rows = from.len() / self.inputs;
        assert_eq!(to.len(), rows * self.outputs);
        for (block, weights) in self.weights.chunks_exact(self.inputs * WIDE).enumerate() {
            let mut row = 0;
            while row + 4 <= rows {
                self.tile::<4>(from, to, row, block, weights, relu);
                row += 4;
            }
            while row < rows {
                self.tile::<1>(from, to, row, block, weights, relu);
                row += 1;
            }
        }
    }

    /// `R` rows by one block of outputs.
    #[inline(always)]
    fn tile<const R: usize>(
        &self,
        from: &[f32],
        to: &mut [f32],
        row: usize,
        block: usize,
        weights: &[f32],
        relu: bool,
    ) {
        let inputs: [&[f32]; R] =
            std::array::from_fn(|r| &from[(row + r) * self.inputs..][..self.inputs]);
        let mut sums = [[V::splat(0.0); 4]; R];
        for (input, weights) in weights.chunks_exact(WIDE).enumerate() {
            let weights: [V; 4] = std::array::from_fn(|part| V::load(&weights[part * 4..]));
            for (sums, values) in sums.iter_mut().zip(&inputs) {
                let value = V::splat(values[input]);
                for (sum, weight) in sums.iter_mut().zip(weights) {
                    *sum = sum.add_product(value, weight);
                }
            }
        }
        let first = block * WIDE;
        let kept = WIDE.min(self.outputs - first);
        for (r, sums) in sums.iter().enumerate() {
            let mut out = [0.0; WIDE];
            for (part, sum) in sums.iter().enumerate() {
                sum.store(&mut out[part * 4..]);
            }
            let to = &mut to[(row + r) * self.outputs + first..][..kept];
            for ((to, sum), bias) in to.iter_mut().zip(out).zip(&self.bias[first..]) {
                let value = sum + bias;
                *to = if relu { value.max(0.0) } else { value };
            }
        }
    }
}

/// A picture of `height` by `width` with `channels` values at each place,
/// padded with a row and a column of zeros on the sides a 3 x 3 step needs.
struct Padded {
    values: Vec<f32>,
    width: usize,
}

/// `before` rows and columns of zeros go first, one goes last.
fn pad(from: &[f32], height: usize, width: usize, channels: usize, before: usize) -> Padded {
    let wide = width + before + 1;
    let mut values = vec![0.0; (height + before + 1) * wide * channels];
    for y in 0..height {
        let at = ((y + before) * wide + before) * channels;
        values[at..at + width * channels]
            .copy_from_slice(&from[y * width * channels..][..width * channels]);
    }
    Padded {
        values,
        width: wide,
    }
}

/// One 3 x 3 filter for each channel, then its bias and ReLU. `channels` is a
/// multiple of 16.
fn depthwise(
    from: &Padded,
    (height, width): (usize, usize),
    stride: usize,
    weights: &[f32],
    bias: &[f32],
    to: &mut [f32],
) {
    let channels = bias.len();
    assert_eq!(channels % WIDE, 0);
    assert_eq!(to.len(), height * width * channels);
    for (place, to) in to.chunks_exact_mut(channels).enumerate() {
        let (y, x) = (place / width, place % width);
        let taps: [&[f32]; 9] = std::array::from_fn(|tap| {
            let at = ((y * stride + tap / 3) * from.width + x * stride + tap % 3) * channels;
            &from.values[at..at + channels]
        });
        for (block, to) in to.chunks_exact_mut(WIDE).enumerate() {
            let first = block * WIDE;
            let mut sums: [V; 4] = std::array::from_fn(|part| V::load(&bias[first + part * 4..]));
            for (tap, values) in taps.iter().enumerate() {
                let weights = &weights[tap * channels + first..][..WIDE];
                for (part, sum) in sums.iter_mut().enumerate() {
                    *sum = sum.add_product(
                        V::load(&values[first + part * 4..]),
                        V::load(&weights[part * 4..]),
                    );
                }
            }
            for (part, sum) in sums.into_iter().enumerate() {
                sum.relu().store(&mut to[part * 4..]);
            }
        }
    }
}

impl Network {
    /// `tensors`: every weight and bias in the graph's order, each with its
    /// shape.
    pub fn new(tensors: Vec<(Vec<usize>, Vec<f32>)>) -> Result<Self, String> {
        if tensors.len() != TENSORS {
            return Err(format!(
                "the graph has {} weight tensors, not {TENSORS}",
                tensors.len()
            ));
        }
        let mut tensors = tensors.into_iter();
        let mut next = |shape: &[usize]| -> Result<Vec<f32>, String> {
            let (has, values) = tensors.next().ok_or("a weight is missing")?;
            if has != shape || values.len() != shape.iter().product::<usize>() {
                return Err(format!("a weight of shape {has:?}, not {shape:?}"));
            }
            Ok(values)
        };
        // `[out][1][3][3]` as the file has it, to `[tap][out]`.
        let by_tap = |weights: Vec<f32>, channels: usize| -> Vec<f32> {
            (0..9 * channels)
                .map(|at| weights[at % channels * 9 + at / channels])
                .collect()
        };
        let first = by_tap(next(&[FIRST, 1, 3, 3])?, FIRST);
        let first_bias = next(&[FIRST])?;
        let mut pairs = Vec::with_capacity(PAIRS.len());
        for (inputs, outputs, stride) in PAIRS {
            let depthwise = by_tap(next(&[inputs, 1, 3, 3])?, inputs);
            let depthwise_bias = next(&[inputs])?;
            let weights = next(&[outputs, inputs, 1, 1])?;
            let pointwise = Dense::new(inputs, outputs, &weights, next(&[outputs])?);
            pairs.push(Pair {
                stride,
                depthwise,
                depthwise_bias,
                pointwise,
            });
        }
        let classes = crate::classes::CLASSES;
        let weights = next(&[classes, LAST])?;
        let dense = Dense::new(LAST, classes, &weights, next(&[classes])?);
        Ok(Self {
            first,
            first_bias,
            pairs,
            dense,
        })
    }

    /// The classes' logits for one patch of `FRAMES` x `MELS` features.
    pub fn logits(&self, features: &[f32]) -> Result<Vec<f32>, String> {
        if features.len() != FRAMES * MELS {
            return Err(format!("{} features, not a patch", features.len()));
        }
        let (mut height, mut width) = (FRAMES / 2, MELS / 2);
        let mut values = vec![0.0; height * width * FIRST];
        first(features, &self.first, &self.first_bias, &mut values);
        let mut channels = FIRST;
        for pair in &self.pairs {
            // A stride of 1 is padded on all sides, of 2 (on an even side)
            // at the end only.
            let padded = pad(&values, height, width, channels, 2 - pair.stride);
            (height, width) = (height / pair.stride, width / pair.stride);
            let mut filtered = vec![0.0; height * width * channels];
            depthwise(
                &padded,
                (height, width),
                pair.stride,
                &pair.depthwise,
                &pair.depthwise_bias,
                &mut filtered,
            );
            channels = pair.pointwise.outputs;
            values = vec![0.0; height * width * channels];
            pair.pointwise.run(&filtered, &mut values, true);
        }
        let places = height * width;
        let mut mean = vec![0.0; channels];
        for place in values.chunks_exact(channels) {
            for (mean, value) in mean.iter_mut().zip(place) {
                *mean += value / places as f32;
            }
        }
        let mut logits = vec![0.0; self.dense.outputs];
        self.dense.run(&mean, &mut logits, false);
        Ok(logits)
    }
}

/// The first convolution: one channel in, 3 x 3, stride 2, padded at the end.
fn first(features: &[f32], weights: &[f32], bias: &[f32], to: &mut [f32]) {
    let padded = pad(features, FRAMES, MELS, 1, 0);
    for (place, to) in to.chunks_exact_mut(FIRST).enumerate() {
        let (y, x) = (place / (MELS / 2), place % (MELS / 2));
        let mut sums: [V; FIRST / 4] = std::array::from_fn(|part| V::load(&bias[part * 4..]));
        for tap in 0..9 {
            let at = (y * 2 + tap / 3) * padded.width + x * 2 + tap % 3;
            let value = V::splat(padded.values[at]);
            for (part, sum) in sums.iter_mut().enumerate() {
                *sum = sum.add_product(value, V::load(&weights[tap * FIRST + part * 4..]));
            }
        }
        for (part, sum) in sums.into_iter().enumerate() {
            sum.relu().store(&mut to[part * 4..]);
        }
    }
}

/// Four floats at once: NEON's own instructions on the lamp (aarch64), plain
/// arrays elsewhere.
#[cfg(all(target_arch = "aarch64", target_feature = "neon"))]
#[allow(unsafe_code)]
mod lanes {
    use std::arch::aarch64::{
        float32x4_t, vdupq_n_f32, vfmaq_f32, vld1q_f32, vmaxq_f32, vst1q_f32,
    };

    #[derive(Clone, Copy)]
    pub struct V(float32x4_t);

    impl V {
        #[inline(always)]
        pub fn splat(value: f32) -> Self {
            Self(vdupq_n_f32(value))
        }

        #[inline(always)]
        pub fn load(from: &[f32]) -> Self {
            let four = &from[..4];
            // SAFETY: `four` is four floats.
            Self(unsafe { vld1q_f32(four.as_ptr()) })
        }

        #[inline(always)]
        pub fn store(self, to: &mut [f32]) {
            let four = &mut to[..4];
            // SAFETY: `four` is four floats.
            unsafe { vst1q_f32(four.as_mut_ptr(), self.0) }
        }

        #[inline(always)]
        pub fn add_product(self, a: Self, b: Self) -> Self {
            Self(vfmaq_f32(self.0, a.0, b.0))
        }

        #[inline(always)]
        pub fn relu(self) -> Self {
            Self(vmaxq_f32(self.0, vdupq_n_f32(0.0)))
        }
    }
}

#[cfg(not(all(target_arch = "aarch64", target_feature = "neon")))]
mod lanes {
    #[derive(Clone, Copy)]
    pub struct V([f32; 4]);

    impl V {
        #[inline(always)]
        pub fn splat(value: f32) -> Self {
            Self([value; 4])
        }

        #[inline(always)]
        pub fn load(from: &[f32]) -> Self {
            Self(std::array::from_fn(|at| from[at]))
        }

        #[inline(always)]
        pub fn store(self, to: &mut [f32]) {
            to[..4].copy_from_slice(&self.0);
        }

        #[inline(always)]
        pub fn add_product(self, a: Self, b: Self) -> Self {
            Self(std::array::from_fn(|at| self.0[at] + a.0[at] * b.0[at]))
        }

        #[inline(always)]
        pub fn relu(self) -> Self {
            Self(self.0.map(|value| value.max(0.0)))
        }
    }
}

#[cfg(test)]
mod tests;
