//! The speech embedding (`embedding_model.onnx`) worked out once a frame
//! for every grid ("Shared grids", `docs/name.md`).
//!
//! The model is twenty convolutions over the frames, each three frames or
//! one frame wide in time and taken without padding in time, and five
//! poolings, three of which halve time. So it gives one embedding every
//! eight frames, of the 76 frames up to it, and the eight grids of
//! `--step-ms 10`, a frame apart, are its eight phases: their windows
//! overlap by 68 to 75 frames of 76, and every layer's row for a frame is
//! the same whichever window it is part of. [`Shared`] works out each
//! layer's row once a frame, and each grid reads the embedding of the
//! frames up to its own step's last: the same sums as the model's for that
//! window, at about a twenty-sixth of the eight grids' work.
//!
//! The layers are read from the model file itself (its weights, its
//! activation and its poolings), and checked against the model run whole
//! on a test of frames before they are used ([`Layers::check`]): a file
//! of another shape is not streamed.
use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::Arc;
use tract_onnx::prelude::*;
use tract_onnx::tract_core::ops::binary::TypedBinOp;
use tract_onnx::tract_core::ops::cnn::{Conv, KernelFormat, MaxPool, PaddingSpec};
use tract_onnx::tract_core::ops::element_wise::ElementWiseOp;
use tract_onnx::tract_core::ops::nn::LeakyRelu;

/// Embeddings kept, of the newest frames: a grid takes its own as soon as
/// its frames are whole, so a few steps' worth is plenty.
const OUTPUTS_KEPT: usize = 256;

/// Bins of a convolution's row worked out together ([`Layer::row`]).
const BLOCK: usize = 4;

/// Frames kept to check a grid's window against ([`Shared::embedding`]):
/// a window, and as many steps more as a grid may keep embeddings for.
const FRAMES_KEPT: usize = 256;

/// The most a streamed embedding may differ from the model's own at the
/// check, against the largest number either gives: float sums in another
/// order differ in their last places only.
const CHECK_TOLERANCE: f32 = 1e-4;

#[derive(Debug, Clone)]
enum Kind {
    /// A convolution `kt` rows by `kf` bins, the bins padded to keep their
    /// count; weights as `[dt][df][in][out]`.
    Conv {
        kt: usize,
        kf: usize,
        weights: Vec<f32>,
        bias: Vec<f32>,
        /// Followed by the leaky ReLU and its floor.
        act: bool,
    },
    /// A max pooling of two bins, and of two rows when `time`.
    Pool { time: bool },
}

#[derive(Debug, Clone)]
struct Layer {
    kind: Kind,
    /// Frames between the rows it takes: 1 before the first pooling in
    /// time, doubled at each.
    lag: usize,
    /// Bins it gives, and channels it takes and gives.
    bins_out: usize,
    channels_in: usize,
    channels_out: usize,
}

impl Layer {
    /// Rows of its input it needs for one of its own.
    fn rows(&self) -> usize {
        match &self.kind {
            Kind::Conv { kt, .. } => (kt - 1) * self.lag + 1,
            Kind::Pool { time: true } => self.lag + 1,
            Kind::Pool { time: false } => 1,
        }
    }

    /// Its row for the newest of `history` (oldest first, [`Layer::rows`] long).
    fn row(&self, history: &VecDeque<Vec<f32>>, out: &mut Vec<f32>) {
        let newest = history.len() - 1;
        out.clear();
        match &self.kind {
            Kind::Conv {
                kt,
                kf,
                weights,
                bias,
                act,
            } => {
                let (cin, cout, bins) = (self.channels_in, self.channels_out, self.bins_out);
                let pad = (kf - 1) / 2;
                out.resize(bins * cout, 0.0);
                for o in out.chunks_exact_mut(cout) {
                    o.copy_from_slice(bias);
                }
                // [`BLOCK`] bins at a time, so each row of weights is read
                // once for them all; a bin off the edge is a zero.
                for first in (0..bins).step_by(BLOCK) {
                    let count = BLOCK.min(bins - first);
                    let mut block: [&mut [f32]; BLOCK] = Default::default();
                    for (slot, o) in block
                        .iter_mut()
                        .zip(out[first * cout..(first + count) * cout].chunks_exact_mut(cout))
                    {
                        *slot = o;
                    }
                    for dt in 0..*kt {
                        let row = &history[newest - (kt - 1 - dt) * self.lag];
                        for df in 0..*kf {
                            let w = &weights[(dt * kf + df) * cin * cout..][..cin * cout];
                            let bin = |j: usize| {
                                (first + j + df).checked_sub(pad).filter(|fi| *fi < bins)
                            };
                            let at: [Option<usize>; BLOCK] = std::array::from_fn(|j| {
                                (j < count).then(|| bin(j)).flatten().map(|fi| fi * cin)
                            });
                            if at.iter().all(Option::is_none) {
                                continue;
                            }
                            for (ci, wr) in w.chunks_exact(cout).enumerate() {
                                let x: [f32; BLOCK] = std::array::from_fn(|j| {
                                    at[j].map_or(0.0, |base| row[base + ci])
                                });
                                match &mut block {
                                    [a, b, c, d] if count == BLOCK => {
                                        for ((((wv, av), bv), cv), dv) in wr
                                            .iter()
                                            .zip(a.iter_mut())
                                            .zip(b.iter_mut())
                                            .zip(c.iter_mut())
                                            .zip(d.iter_mut())
                                        {
                                            *av += x[0] * wv;
                                            *bv += x[1] * wv;
                                            *cv += x[2] * wv;
                                            *dv += x[3] * wv;
                                        }
                                    }
                                    _ => {
                                        for (j, o) in block.iter_mut().take(count).enumerate() {
                                            for (ov, wv) in o.iter_mut().zip(wr) {
                                                *ov += x[j] * wv;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if *act {
                    for value in out.iter_mut() {
                        let leaky = if *value < 0.0 { 0.2 * *value } else { *value };
                        *value = leaky.max(-0.4);
                    }
                }
            }
            Kind::Pool { time } => {
                let c = self.channels_in;
                let rows: Vec<&Vec<f32>> = if *time {
                    vec![&history[newest - self.lag], &history[newest]]
                } else {
                    vec![&history[newest]]
                };
                out.resize(self.bins_out * c, f32::NEG_INFINITY);
                for (fo, o) in out.chunks_exact_mut(c).enumerate() {
                    for row in &rows {
                        for fi in [2 * fo, 2 * fo + 1] {
                            for (ov, v) in o.iter_mut().zip(&row[fi * c..(fi + 1) * c]) {
                                *ov = ov.max(*v);
                            }
                        }
                    }
                }
            }
        }
    }
}

/// The model's layers, read from its file.
#[derive(Debug)]
pub struct Layers {
    layers: Vec<Layer>,
    bins: usize,
    /// Frames of one window, and numbers in an embedding.
    pub frames: usize,
    pub embedding: usize,
}

fn konst(model: &TypedModel, outlet: OutletId) -> Option<Vec<f32>> {
    let fact = model.outlet_fact(outlet).ok()?;
    let tensor = fact.konst.as_ref()?;
    Some(
        tensor
            .to_plain_array_view::<f32>()
            .ok()?
            .iter()
            .copied()
            .collect(),
    )
}

impl Layers {
    /// The layers of the embedding model in `bytes`, frames of `bins`: an
    /// error for a model not made only of these convolutions, activations
    /// and poolings.
    pub fn read(bytes: &[u8], frames: usize, bins: usize) -> Result<Self, String> {
        let said = |error: TractError| format!("the embedding's layers: {error}");
        let model = tract_onnx::onnx()
            .with_ignore_value_info(true)
            .with_ignore_output_shapes(true)
            .model_for_read(&mut &bytes[..])
            .map_err(said)?
            .with_input_fact(0, f32::fact([1, frames, bins, 1]).into())
            .map_err(said)?
            .into_typed()
            .map_err(said)?
            .into_decluttered()
            .map_err(said)?;
        let order = model.eval_order().map_err(said)?;
        let mut layers: Vec<Layer> = Vec::new();
        let (mut lag, mut bins_now, mut channels) = (1usize, bins, 1usize);
        // After a convolution: 0 nothing yet, 1 its leaky ReLU seen.
        let mut act_seen = 0;
        for id in order {
            let node = model.node(id);
            let op: &dyn TypedOp = node.op.as_ref();
            if let Some(conv) = op.downcast_ref::<Conv>() {
                if act_seen == 1 {
                    return Err("a leaky ReLU without its floor".into());
                }
                act_seen = 0;
                let spec = &conv.pool_spec;
                if conv.kernel_fmt != KernelFormat::OIHW
                    || conv.group != 1
                    || conv.q_params.is_some()
                {
                    return Err(format!("{}: not a plain float convolution", node.name));
                }
                let (kt, kf) = match spec.kernel_shape.as_slice() {
                    [kt, kf] => (*kt, *kf),
                    _ => return Err(format!("{}: not two-dimensional", node.name)),
                };
                let ones = |values: &Option<TVec<usize>>| {
                    values
                        .as_ref()
                        .is_none_or(|values| values.iter().all(|v| *v == 1))
                };
                let pad = (kf - 1) / 2;
                let padded = match &spec.padding {
                    PaddingSpec::Explicit(before, after) => {
                        before.as_slice() == [0, pad] && after.as_slice() == [0, pad]
                    }
                    PaddingSpec::Valid => pad == 0,
                    _ => false,
                };
                if !ones(&spec.strides) || !ones(&spec.dilations) || !padded || kf % 2 == 0 {
                    return Err(format!(
                        "{}: not unpadded in time and kept in bins",
                        node.name
                    ));
                }
                let kernel = node
                    .inputs
                    .get(1)
                    .and_then(|input| konst(&model, *input))
                    .ok_or_else(|| format!("{}: no constant kernel", node.name))?;
                let cout = spec.output_channels;
                if spec.input_channels != channels || kernel.len() != cout * channels * kt * kf {
                    return Err(format!("{}: its channels do not follow on", node.name));
                }
                let bias = match node.inputs.get(2).and_then(|input| konst(&model, *input)) {
                    Some(bias) if bias.len() == cout => bias,
                    Some(bias) if bias.len() == 1 => vec![bias[0]; cout],
                    None if node.inputs.len() == 2 => vec![0.0; cout],
                    _ => return Err(format!("{}: no constant bias", node.name)),
                };
                // OIHW to [dt][df][in][out].
                let mut weights = vec![0f32; kernel.len()];
                for o in 0..cout {
                    for i in 0..channels {
                        for dt in 0..kt {
                            for df in 0..kf {
                                weights[((dt * kf + df) * channels + i) * cout + o] =
                                    kernel[((o * channels + i) * kt + dt) * kf + df];
                            }
                        }
                    }
                }
                layers.push(Layer {
                    kind: Kind::Conv {
                        kt,
                        kf,
                        weights,
                        bias,
                        act: false,
                    },
                    lag,
                    bins_out: bins_now,
                    channels_in: channels,
                    channels_out: cout,
                });
                channels = cout;
            } else if let Some(element) = op.downcast_ref::<ElementWiseOp>() {
                match element.0.downcast_ref::<LeakyRelu>() {
                    Some(leaky) if leaky.alpha == 0.2 && act_seen == 0 => act_seen = 1,
                    _ => return Err(format!("{}: not the leaky ReLU of 0.2", node.name)),
                }
                if !matches!(
                    layers.last().map(|l| &l.kind),
                    Some(Kind::Conv { act: false, .. })
                ) {
                    return Err(format!(
                        "{}: an activation not after a convolution",
                        node.name
                    ));
                }
            } else if let Some(binary) = op.downcast_ref::<TypedBinOp>() {
                let floor = node.inputs.get(1).and_then(|input| konst(&model, *input));
                if binary.0.name() != "Max" || floor.as_deref() != Some(&[-0.4]) || act_seen != 1 {
                    return Err(format!(
                        "{}: not the floor of -0.4 after a leaky ReLU",
                        node.name
                    ));
                }
                act_seen = 0;
                if let Some(Layer {
                    kind: Kind::Conv { act, .. },
                    ..
                }) = layers.last_mut()
                {
                    *act = true;
                }
            } else if let Some(pool) = op.downcast_ref::<MaxPool>() {
                if act_seen == 1 {
                    return Err("a leaky ReLU without its floor".into());
                }
                let spec = &pool.pool_spec;
                let kernel = spec.kernel_shape.as_slice();
                let strides = spec.strides.as_ref().map(|s| s.as_slice().to_vec());
                let time = match kernel {
                    [2, 2] => true,
                    [1, 2] => false,
                    _ => return Err(format!("{}: not a pooling of two", node.name)),
                };
                if strides.as_deref() != Some(kernel)
                    || !matches!(spec.padding, PaddingSpec::Valid)
                    || pool.with_index_outputs.is_some()
                    || bins_now % 2 != 0
                {
                    return Err(format!(
                        "{}: not a pooling of two without padding",
                        node.name
                    ));
                }
                layers.push(Layer {
                    kind: Kind::Pool { time },
                    lag,
                    bins_out: bins_now / 2,
                    channels_in: channels,
                    channels_out: channels,
                });
                bins_now /= 2;
                if time {
                    lag *= 2;
                }
            } else {
                // Only the input, constants and the axes moved around the
                // layers, which change no number.
                let name = op.name();
                if !matches!(name.as_ref(), "Source" | "Const" | "AddAxis" | "RmAxis") {
                    return Err(format!("{}: a {name}, not a layer this streams", node.name));
                }
            }
        }
        if act_seen == 1 {
            return Err("a leaky ReLU without its floor".into());
        }
        let window = layers.iter().map(|layer| layer.rows() - 1).sum::<usize>() + 1;
        if bins_now != 1 || window != frames || layers.is_empty() {
            return Err(format!(
                "the layers take {window} frames to {bins_now} bins, not {frames} to one"
            ));
        }
        Ok(Self {
            layers,
            bins,
            frames,
            embedding: channels,
        })
    }

    /// Whether the streamed embeddings are the model's own, on `count`
    /// windows of made-up frames run through `plan` whole: the largest
    /// difference against the largest number, or an error past
    /// [`CHECK_TOLERANCE`].
    pub fn check(
        self: &Arc<Self>,
        plan: &Arc<TypedRunnableModel>,
        count: usize,
    ) -> Result<f32, String> {
        let frames: Vec<Vec<f32>> = (0..self.frames + count - 1)
            .map(|t| {
                (0..self.bins)
                    .map(|bin| (((t * 131 + bin * 29) % 97) as f32 / 97.0) * 4.0 - 1.0)
                    .collect()
            })
            .collect();
        let mut shared = Shared::new(self.clone());
        for (t, frame) in frames.iter().enumerate() {
            shared.frame(t, frame);
        }
        let (mut most, mut scale) = (0f32, 0f32);
        for last in self.frames - 1..frames.len() {
            let flat: Vec<f32> = frames[last + 1 - self.frames..=last].concat();
            let input = Tensor::from_shape(&[1, self.frames, self.bins, 1], &flat)
                .map_err(|e| format!("the embedding's check: {e}"))?;
            let output = plan
                .run(tvec!(input.into()))
                .map_err(|e| format!("the embedding's check: {e}"))?;
            let whole: Vec<f32> = output[0]
                .to_plain_array_view::<f32>()
                .map_err(|e| format!("the embedding's check: {e}"))?
                .iter()
                .copied()
                .collect();
            let window = &frames[last + 1 - self.frames..=last];
            let streamed = shared
                .embedding(last + 1 - self.frames, window.iter().map(Vec::as_slice))
                .ok_or("the embedding's check: no streamed embedding")?;
            if streamed.len() != whole.len() {
                return Err("the embedding's check: another length".into());
            }
            for (a, b) in streamed.iter().zip(&whole) {
                most = most.max((a - b).abs());
                scale = scale.max(a.abs()).max(b.abs());
            }
        }
        let share = most / scale.max(1.0);
        if share > CHECK_TOLERANCE {
            return Err(format!(
                "the streamed embedding differs from the model's by {most} of {scale}"
            ));
        }
        Ok(share)
    }
}

/// The layers' rows of the newest frames: one row a frame for each, and
/// the embeddings of the newest frames.
#[derive(Clone)]
pub struct Shared {
    layers: Arc<Layers>,
    /// Each layer's input rows, the newest last, as many as it takes.
    history: Vec<VecDeque<Vec<f32>>>,
    /// The next frame to be worked out, and frames come early (another
    /// grid's, ahead of the ones before them), by their number from it.
    next: usize,
    early: VecDeque<Option<Vec<f32>>>,
    /// Embeddings by the number of their window's last frame.
    outputs: VecDeque<(usize, Vec<f32>)>,
    /// The frames worked out, the newest last: [`FRAMES_KEPT`] of them.
    inputs: VecDeque<Vec<f32>>,
    /// Embeddings given, and asked for with other frames (counted for the
    /// minute line and `check`).
    given: Cell<u64>,
    differed: Cell<u64>,
}

impl Shared {
    pub fn new(layers: Arc<Layers>) -> Self {
        let history = layers
            .layers
            .iter()
            .map(|layer| VecDeque::with_capacity(layer.rows() + 1))
            .collect();
        Self {
            layers,
            history,
            next: 0,
            early: VecDeque::new(),
            outputs: VecDeque::with_capacity(OUTPUTS_KEPT),
            inputs: VecDeque::with_capacity(FRAMES_KEPT),
            given: Cell::new(0),
            differed: Cell::new(0),
        }
    }

    /// Start again, as if no frame had come; the counts go on.
    pub fn forget(&mut self) {
        let (given, differed) = (self.given.get(), self.differed.get());
        *self = Self::new(self.layers.clone());
        self.given.set(given);
        self.differed.set(differed);
    }

    /// Embeddings given since the start, and those asked for with frames
    /// other than the ones worked out ([`Shared::embedding`]).
    pub fn counts(&self) -> (u64, u64) {
        (self.given.get(), self.differed.get())
    }

    /// Frame number `at` (from 0 at the last start): worked out at once
    /// when it is the next, kept until those before it come when it is
    /// early, and passed over when it came already (from another grid,
    /// the same numbers).
    pub fn frame(&mut self, at: usize, frame: &[f32]) {
        if at < self.next {
            return;
        }
        let ahead = at - self.next;
        if self.early.len() <= ahead {
            self.early.resize(ahead + 1, None);
        }
        if self.early[ahead].is_none() {
            self.early[ahead] = Some(frame.to_vec());
        }
        while let Some(Some(_)) = self.early.front() {
            let Some(Some(frame)) = self.early.pop_front() else {
                break;
            };
            self.work_out(frame);
        }
    }

    fn work_out(&mut self, frame: Vec<f32>) {
        let at = self.next;
        self.next += 1;
        if self.inputs.len() == FRAMES_KEPT {
            self.inputs.pop_front();
        }
        self.inputs.push_back(frame.clone());
        let mut row = frame;
        for (layer, history) in self.layers.layers.iter().zip(self.history.iter_mut()) {
            history.push_back(row);
            if history.len() > layer.rows() {
                history.pop_front();
            }
            if history.len() < layer.rows() {
                return;
            }
            let mut out = Vec::new();
            layer.row(history, &mut out);
            row = out;
        }
        if self.outputs.len() == OUTPUTS_KEPT {
            self.outputs.pop_front();
        }
        self.outputs.push_back((at, row));
    }

    /// The embedding of the window of `frames` from number `first`, once
    /// they have come, and only when they are the very frames it was
    /// worked out from: the first model scales each step's frames by that
    /// step's loudest (its floor is 80 dB under it), so a frame of quiet
    /// beside loud sound is not the same in every grid, and a grid whose
    /// frames are not the ones worked out takes the whole model's instead.
    pub fn embedding<'a>(
        &self,
        first: usize,
        frames: impl ExactSizeIterator<Item = &'a [f32]>,
    ) -> Option<&[f32]> {
        let count = frames.len();
        let last = (first + count).checked_sub(1)?;
        let embedding = self.output(last)?;
        let oldest = self.next.checked_sub(self.inputs.len())?;
        let from = first.checked_sub(oldest)?;
        if count != self.layers.frames || from + count > self.inputs.len() {
            return None;
        }
        let same = frames
            .zip(self.inputs.range(from..from + count))
            .all(|(theirs, ours)| theirs == ours.as_slice());
        if same {
            self.given.set(self.given.get() + 1);
            Some(embedding)
        } else {
            self.differed.set(self.differed.get() + 1);
            None
        }
    }

    /// The embedding of the window whose last frame is number `last`.
    fn output(&self, last: usize) -> Option<&[f32]> {
        let newest = self.outputs.back()?.0;
        let back = newest.checked_sub(last)?;
        let index = self.outputs.len().checked_sub(back + 1)?;
        let (at, embedding) = &self.outputs[index];
        (*at == last).then_some(embedding.as_slice())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Numbers from -1 to 1 that repeat only after a long while.
    fn numbers(count: usize, seed: u64) -> Vec<f32> {
        let mut state = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (0..count)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                ((state >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
            })
            .collect()
    }

    /// A convolution `[kt, kf, in, out]` on `bins`, made-up weights.
    fn conv(shape: [usize; 4], bins: usize, lag: usize, act: bool, seed: u64) -> Layer {
        let [kt, kf, cin, cout] = shape;
        Layer {
            kind: Kind::Conv {
                kt,
                kf,
                weights: numbers(kt * kf * cin * cout, seed),
                bias: numbers(cout, seed + 1),
                act,
            },
            lag,
            bins_out: bins,
            channels_in: cin,
            channels_out: cout,
        }
    }

    fn pool(time: bool, channels: usize, bins: usize, lag: usize) -> Layer {
        Layer {
            kind: Kind::Pool { time },
            lag,
            bins_out: bins / 2,
            channels_in: channels,
            channels_out: channels,
        }
    }

    /// A small model of the same kinds of layer: a 3 by 3 convolution, a
    /// pooling in time and bins, a convolution in time, a pooling in bins
    /// and a last convolution with no activation. Twelve frames of four
    /// bins to three numbers, one every two frames.
    fn small() -> Arc<Layers> {
        Arc::new(Layers {
            layers: vec![
                conv([3, 3, 1, 2], 4, 1, true, 1),
                pool(true, 2, 4, 1),
                conv([3, 1, 2, 3], 2, 2, true, 3),
                pool(false, 3, 2, 2),
                conv([3, 1, 3, 3], 1, 2, false, 5),
            ],
            bins: 4,
            frames: 12,
            embedding: 3,
        })
    }

    /// The model run on one window whole, as the file's model is: rows one
    /// after another, a pooling in time taking rows two by two.
    fn whole(layers: &Layers, window: &[Vec<f32>]) -> Vec<f32> {
        let mut rows: Vec<Vec<f32>> = window.to_vec();
        for layer in &layers.layers {
            let mut history = VecDeque::new();
            rows = match &layer.kind {
                Kind::Conv { kt, .. } => (0..=rows.len() - kt)
                    .map(|t| {
                        // A layer of lag 1 on rows next to each other.
                        let one = Layer {
                            lag: 1,
                            ..layer.clone()
                        };
                        history.clear();
                        history.extend(rows[t..t + kt].iter().cloned());
                        let mut out = Vec::new();
                        one.row(&history, &mut out);
                        out
                    })
                    .collect(),
                Kind::Pool { time: true } => (0..rows.len() / 2)
                    .map(|t| {
                        let one = Layer {
                            lag: 1,
                            ..layer.clone()
                        };
                        history.clear();
                        history.extend(rows[2 * t..2 * t + 2].iter().cloned());
                        let mut out = Vec::new();
                        one.row(&history, &mut out);
                        out
                    })
                    .collect(),
                Kind::Pool { time: false } => rows
                    .iter()
                    .map(|row| {
                        history.clear();
                        history.push_back(row.clone());
                        let mut out = Vec::new();
                        layer.row(&history, &mut out);
                        out
                    })
                    .collect(),
            };
        }
        assert_eq!(rows.len(), 1);
        rows.remove(0)
    }

    fn frames(count: usize) -> Vec<Vec<f32>> {
        (0..count).map(|t| numbers(4, 100 + t as u64)).collect()
    }

    /// Every window's embedding, worked out a frame at a time, is the
    /// model's on that window whole, at every place it can fall, both
    /// phases of the pooling in time.
    #[test]
    fn a_frame_at_a_time_is_the_whole_model_on_every_window() {
        let layers = small();
        let frames = frames(40);
        let mut shared = Shared::new(layers.clone());
        for (at, frame) in frames.iter().enumerate() {
            shared.frame(at, frame);
        }
        for last in 11..40 {
            let window = &frames[last - 11..=last];
            let streamed = shared
                .embedding(last - 11, window.iter().map(Vec::as_slice))
                .unwrap_or_else(|| panic!("no embedding for {last}"))
                .to_vec();
            let made = whole(&layers, window);
            for (a, b) in streamed.iter().zip(&made) {
                assert!((a - b).abs() < 1e-5, "{last}: {streamed:?} {made:?}");
            }
        }
        assert_eq!(shared.counts(), (29, 0));
    }

    /// Frames given out of order, from grids that start later, are worked
    /// out in order once those before them come; one that came already is
    /// passed over.
    #[test]
    fn frames_out_of_order_are_worked_out_in_order() {
        let layers = small();
        let frames = frames(30);
        let mut in_order = Shared::new(layers.clone());
        for (at, frame) in frames.iter().enumerate() {
            in_order.frame(at, frame);
        }
        let mut out_of_order = Shared::new(layers);
        // A later grid's first eight, then the first grid's, then both again.
        for at in (3..11).chain(0..8).chain(8..30).chain(0..30) {
            out_of_order.frame(at, &frames[at]);
        }
        for last in 11..30 {
            let window = || frames[last - 11..=last].iter().map(Vec::as_slice);
            assert_eq!(
                in_order.embedding(last - 11, window()),
                out_of_order.embedding(last - 11, window())
            );
        }
    }

    /// A window of frames other than those worked out, as the first model
    /// gives a quiet frame beside a loud one in another grid, gets none:
    /// that grid takes the whole model's. Nor does one not yet come, or
    /// one of another length. Forgetting keeps the counts.
    #[test]
    fn another_grids_frames_get_no_embedding() {
        let layers = small();
        let frames = frames(20);
        let mut shared = Shared::new(layers);
        for (at, frame) in frames.iter().enumerate() {
            shared.frame(at, frame);
        }
        let mut other = frames[4..16].to_vec();
        other[3][2] += 0.5;
        assert!(
            shared
                .embedding(4, other.iter().map(Vec::as_slice))
                .is_none()
        );
        assert!(
            shared
                .embedding(4, frames[4..16].iter().map(Vec::as_slice))
                .is_some()
        );
        // Not yet come; and eleven frames, not twelve.
        assert!(
            shared
                .embedding(9, frames[8..20].iter().map(Vec::as_slice))
                .is_none()
        );
        assert!(
            shared
                .embedding(5, frames[5..16].iter().map(Vec::as_slice))
                .is_none()
        );
        assert_eq!(shared.counts(), (1, 1));
        shared.forget();
        assert!(
            shared
                .embedding(4, frames[4..16].iter().map(Vec::as_slice))
                .is_none()
        );
        assert_eq!(shared.counts(), (1, 1));
    }
}
