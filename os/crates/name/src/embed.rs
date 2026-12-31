//! The speech embedding (`embedding_model.onnx`) worked out once a frame
//! for every grid ("Shared grids", `docs/name.md`).
//!
//! The model is twenty convolutions over the frames, each three frames or
//! one frame wide in time and taken without padding in time, and five
//! poolings, three of which halve time. So it gives one embedding every
//! eight frames, of the 76 frames up to it, and the eight grids of
//! `--step-ms 10`, a frame apart, are its eight phases: their windows
//! overlap by 68 to 75 frames of 76, and a layer's row is the same in
//! every window whose frames under it are. So each grid has a [`Net`], the
//! model streamed: a frame in, and only the rows that are new worked out.
//! And all of them have one [`Shared`], which keeps each row with the very
//! rows it was worked out from: a grid that comes with the same ones takes
//! that row, and one that comes with others works out its own.
//!
//! The grids' frames do differ at times: the first model scales a step's
//! frames by that step's loudest (its floor is 80 dB under it), so a frame
//! of quiet beside loud sound isn't the same in every grid. Then only the
//! rows over such a frame are worked out again, not the whole window.
//!
//! The layers are read from the model file itself (its weights, its
//! activation and its poolings), and checked against the model run whole
//! on a test of frames before they are used ([`Layers::check`]): a file
//! of another shape is not streamed.
use std::collections::VecDeque;
use std::sync::Arc;
use tract_onnx::prelude::*;
use tract_onnx::tract_core::ops::binary::TypedBinOp;
use tract_onnx::tract_core::ops::cnn::{Conv, KernelFormat, MaxPool, PaddingSpec};
use tract_onnx::tract_core::ops::element_wise::ElementWiseOp;
use tract_onnx::tract_core::ops::nn::LeakyRelu;

/// Embeddings a grid keeps: it takes each as soon as its frames are whole,
/// so a few are plenty.
const OUTPUTS_KEPT: usize = 64;

/// Frames whose rows are kept for the other grids, which come with the
/// same frame within two steps of eight.
const FRAMES_KEPT: usize = 32;

/// Bins of a convolution's row worked out together ([`Layer::row`]).
const BLOCK: usize = 4;

/// The most a streamed embedding may differ from the model's own at the
/// check, against the largest number either gives: float sums in another
/// order differ in their last places only.
const CHECK_TOLERANCE: f32 = 1e-4;

/// A layer's row for a frame, `[bin][channel]`, shared by the grids.
type Row = Arc<[f32]>;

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
    /// Rows of its input it takes for one of its own, each [`Layer::lag`]
    /// frames after the one before.
    fn takes(&self) -> usize {
        match &self.kind {
            Kind::Conv { kt, .. } => *kt,
            Kind::Pool { time: true } => 2,
            Kind::Pool { time: false } => 1,
        }
    }

    /// Its row from the [`Layer::takes`] rows in `taken`, oldest first.
    fn row(&self, taken: &[Row]) -> Row {
        let mut out: Vec<f32> = Vec::new();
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
                        let row = &taken[dt];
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
            Kind::Pool { .. } => {
                let c = self.channels_in;
                out.resize(self.bins_out * c, f32::NEG_INFINITY);
                for (fo, o) in out.chunks_exact_mut(c).enumerate() {
                    for row in taken {
                        for fi in [2 * fo, 2 * fo + 1] {
                            for (ov, v) in o.iter_mut().zip(&row[fi * c..(fi + 1) * c]) {
                                *ov = ov.max(*v);
                            }
                        }
                    }
                }
            }
        }
        out.into()
    }
}

/// The model's layers, read from its file.
#[derive(Debug)]
pub struct Layers {
    layers: Vec<Layer>,
    bins: usize,
    /// Frames of one window, frames between two, and numbers in an
    /// embedding.
    pub frames: usize,
    pub step: usize,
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
        let window = layers
            .iter()
            .map(|layer| (layer.takes() - 1) * layer.lag)
            .sum::<usize>()
            + 1;
        if bins_now != 1 || window != frames || layers.is_empty() {
            return Err(format!(
                "the layers take {window} frames to {bins_now} bins, not {frames} to one"
            ));
        }
        Ok(Self {
            layers,
            bins,
            frames,
            step: lag,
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
        // A grid for each window's place, as `--step-ms 10` has them.
        let mut shared = Shared::new(self.clone());
        let mut nets: Vec<Net> = (0..count).map(Net::new).collect();
        for (t, frame) in frames.iter().enumerate() {
            for net in nets.iter_mut().filter(|net| t >= net.first) {
                shared.frame(net, frame);
            }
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
            let streamed = nets[last + 1 - self.frames]
                .embedding(0)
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

/// One grid's own run of the model: the rows each layer takes next, and the
/// newest embeddings. A layer's rows are only those this grid's windows
/// have: every frame's before the first pooling in time, every second after
/// it, and so on.
#[derive(Clone, Debug)]
pub struct Net {
    /// The number of its first frame among the first grid's.
    first: usize,
    /// Frames it has had.
    had: usize,
    /// Each layer's newest input rows, the newest last, under
    /// [`Layer::takes`] of them.
    taken: Vec<Vec<Row>>,
    /// Its embeddings by their number, from 0.
    outputs: VecDeque<(usize, Row)>,
}

impl Net {
    pub fn new(first: usize) -> Self {
        Self {
            first,
            had: 0,
            taken: Vec::new(),
            outputs: VecDeque::new(),
        }
    }

    /// Embedding `number` of this grid, once its frames have come.
    pub fn embedding(&self, number: usize) -> Option<&[f32]> {
        self.outputs
            .iter()
            .rev()
            .find(|(at, _)| *at == number)
            .map(|(_, row)| &**row)
    }
}

/// A row, and the rows it was worked out from. Those are held as long as
/// it is, so another row never has the place of one of them in memory.
#[derive(Clone, Debug)]
struct Made {
    from: Vec<Row>,
    row: Row,
}

/// The newest frames and every layer's rows for them, for the other grids.
#[derive(Clone)]
pub struct Shared {
    layers: Arc<Layers>,
    /// By the frame's number modulo [`FRAMES_KEPT`]: that number, the frame
    /// as each grid gave it, and each layer's rows.
    kept: Vec<(usize, Vec<Row>, Vec<Vec<Made>>)>,
    worked: u64,
    reused: u64,
}

impl Shared {
    pub fn new(layers: Arc<Layers>) -> Self {
        let none = (
            usize::MAX,
            Vec::new(),
            vec![Vec::new(); layers.layers.len()],
        );
        Self {
            layers,
            kept: vec![none; FRAMES_KEPT],
            worked: 0,
            reused: 0,
        }
    }

    /// Start again, as if no frame had come; the counts go on.
    pub fn forget(&mut self) {
        let (worked, reused) = (self.worked, self.reused);
        *self = Self::new(self.layers.clone());
        self.keep_counts((worked, reused));
    }

    /// Rows worked out since the program started, and rows a grid took
    /// that another had worked out.
    pub fn counts(&self) -> (u64, u64) {
        (self.worked, self.reused)
    }

    /// The counts of before, for a copy put back in its place.
    pub fn keep_counts(&mut self, (worked, reused): (u64, u64)) {
        (self.worked, self.reused) = (worked, reused);
    }

    /// The next frame of `net`'s grid: every row that is new with it.
    pub fn frame(&mut self, net: &mut Net, frame: &[f32]) {
        let layers = self.layers.clone();
        net.taken.resize(layers.layers.len(), Vec::new());
        let (at, own) = (net.first + net.had, net.had);
        net.had += 1;
        let (kept_at, frames, made) = &mut self.kept[at % FRAMES_KEPT];
        if *kept_at != at {
            *kept_at = at;
            frames.clear();
            made.iter_mut().for_each(Vec::clear);
        }
        let mut row: Row = match frames.iter().find(|kept| kept[..] == *frame) {
            Some(kept) => kept.clone(),
            None => {
                frames.push(frame.into());
                frames[frames.len() - 1].clone()
            }
        };
        // Its windows end on this frame's place in the last layer's step.
        let last = layers.frames - 1;
        for (number, layer) in layers.layers.iter().enumerate() {
            let taken = &mut net.taken[number];
            taken.push(row);
            // Frames between two rows of its own: the next layer's lag.
            let step = layers
                .layers
                .get(number + 1)
                .map_or(layers.step, |next| next.lag);
            if taken.len() < layer.takes() {
                return;
            }
            if own % step != last % step {
                taken.remove(0);
                return;
            }
            let same = |made: &&Made| {
                made.from
                    .iter()
                    .zip(&*taken)
                    .all(|(a, b)| Arc::ptr_eq(a, b))
            };
            row = match made[number].iter().find(same) {
                Some(made) => {
                    self.reused += 1;
                    made.row.clone()
                }
                None => {
                    self.worked += 1;
                    let row = layer.row(taken);
                    made[number].push(Made {
                        from: taken.clone(),
                        row: row.clone(),
                    });
                    row
                }
            };
            taken.remove(0);
        }
        if net.outputs.len() == OUTPUTS_KEPT {
            net.outputs.pop_front();
        }
        net.outputs.push_back(((own - last) / layers.step, row));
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
            step: 2,
            embedding: 3,
        })
    }

    /// The model run on one window whole, as the file's model is: rows one
    /// after another, a pooling in time taking rows two by two.
    fn whole(layers: &Layers, window: &[Vec<f32>]) -> Vec<f32> {
        let mut rows: Vec<Row> = window.iter().map(|row| row[..].into()).collect();
        for layer in &layers.layers {
            rows = match &layer.kind {
                Kind::Conv { kt, .. } => rows.windows(*kt).map(|taken| layer.row(taken)).collect(),
                Kind::Pool { time: true } => {
                    rows.chunks_exact(2).map(|taken| layer.row(taken)).collect()
                }
                Kind::Pool { time: false } => {
                    rows.chunks_exact(1).map(|taken| layer.row(taken)).collect()
                }
            };
        }
        assert_eq!(rows.len(), 1);
        rows[0].to_vec()
    }

    fn frames(count: usize) -> Vec<Vec<f32>> {
        (0..count).map(|t| numbers(4, 100 + t as u64)).collect()
    }

    /// Two grids a frame apart, each given its frames eight at a time as
    /// [`crate::hear`] does, the second's changed by `other`.
    fn two_grids(frames: &[Vec<f32>], other: &[Vec<f32>]) -> (Shared, [Net; 2]) {
        let mut shared = Shared::new(small());
        let mut nets = [Net::new(0), Net::new(1)];
        for step in (0..frames.len()).step_by(8) {
            for (net, mine) in nets.iter_mut().zip([frames, other]) {
                for frame in mine.iter().skip(net.first + step).take(8) {
                    shared.frame(net, frame);
                }
            }
        }
        (shared, nets)
    }

    fn are_the_whole_models(net: &Net, frames: &[Vec<f32>], count: usize) {
        let layers = small();
        for number in 0..count {
            let from = net.first + 2 * number;
            let made = whole(&layers, &frames[from..from + 12]);
            let streamed = net.embedding(number).expect("an embedding");
            assert_eq!(streamed, made, "{number} of the grid from {}", net.first);
        }
        assert!(net.embedding(count).is_none());
    }

    /// Each grid's embeddings are the model's on its windows whole, and of
    /// two grids with the same frames the second works out only the rows
    /// that are its own.
    #[test]
    fn each_grids_embeddings_are_the_whole_models() {
        let frames = frames(41);
        let (shared, [first, second]) = two_grids(&frames, &frames);
        are_the_whole_models(&first, &frames, 15);
        are_the_whole_models(&second, &frames, 15);
        // Two grids of one phase each: only the rows before the pooling in
        // time are both's, a row a frame of one layer.
        assert_eq!(shared.counts().1, 38);
        let (alone, both) = (two_grids(&frames, &[]).0.counts().0, shared.counts().0);
        assert!(both < 2 * alone, "{both} rows for two, {alone} for one");
    }

    /// A frame that is another in one grid, as the first model gives quiet
    /// beside loud sound: both grids' embeddings are still the whole
    /// model's on their own frames, and only the rows over that frame are
    /// worked out twice.
    #[test]
    fn a_grid_with_another_frame_works_out_only_the_rows_over_it() {
        let frames = frames(41);
        let mut other = frames.clone();
        other[20][2] += 0.5;
        let (same, _) = two_grids(&frames, &frames);
        let (shared, [first, second]) = two_grids(&frames, &other);
        are_the_whole_models(&first, &frames, 15);
        are_the_whole_models(&second, &other, 15);
        // The one shared layer takes three frames: three rows are over it.
        assert_eq!(shared.counts().1, same.counts().1 - 3);
        assert_eq!(shared.counts().0, same.counts().0 + 3);
    }

    /// A slot is cleared as the next frame takes its place: however long the
    /// grids run, it holds no more than one frame and one row a layer for
    /// each.
    #[test]
    fn the_kept_slots_stay_bounded() {
        let frames = frames(5 * FRAMES_KEPT);
        let other: Vec<_> = frames
            .iter()
            .map(|frame| frame.iter().map(|x| x + 0.5).collect())
            .collect();
        let (shared, nets) = two_grids(&frames, &other);
        for (_, frames, made) in &shared.kept {
            assert!(frames.len() <= nets.len(), "{} frames", frames.len());
            for rows in made {
                assert!(rows.len() <= nets.len(), "{} rows", rows.len());
            }
        }
    }

    /// After a start again nothing of before is taken, and the counts go on.
    #[test]
    fn nothing_of_before_a_start_is_taken() {
        let frames = frames(24);
        let (mut shared, _) = two_grids(&frames, &frames);
        let before = shared.counts();
        shared.forget();
        let mut net = Net::new(0);
        for frame in &frames {
            shared.frame(&mut net, frame);
        }
        assert_eq!(shared.counts().1, before.1);
        assert!(shared.counts().0 > before.0);
        are_the_whole_models(&net, &frames, 7);
    }
}
