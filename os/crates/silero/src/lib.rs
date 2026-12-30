//! Silero VAD v6 (`models/speech/SOURCE.md`): how likely it is that somebody speaks, for each 32 ms of 16 kHz sound. For
//! `pai-hear`, whose open lines go on by it. [`network`] is a copy of `pai-eyes`' `own_speech::silero`, which stays where it is
//! so that `pai-eyes` is the same program as before: whoever mends one mends both, until the two are one again.
use sha2::{Digest, Sha256};
use std::{fs::File, io::Read, path::Path, sync::Arc};

pub mod network;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

/// Where the product's eyes models are.
pub const MODEL_FILE: &str = "/opt/pai/eyes/models/silero_vad_16k_op15.onnx";
/// The pinned model's size: the silero-vad 6.3 wheel's
/// `silero_vad/data/silero_vad_16k_op15.onnx` (MIT), `models/speech/SOURCE.md`.
pub const MODEL_BYTES: u64 = 1_250_932;
/// The pinned model's SHA-256. A new pin must also pass the three tests
/// ignored in CI with the new file in `os/.cache/speech/` (against ONNX
/// Runtime, against tract, and the study's gate and bursts), its
/// `pai-eyes`' `tests/fixtures/own_speech/reference.json` made again by
/// `make_reference.py`, and [`network::GRAPH`], the graph's nodes, set to the
/// new file's: [`network`] computes the graph it knows, and a file whose
/// graph is another is refused at load.
pub const MODEL_SHA256: &str = "59892301a48e373121ff29ef512598b4e5ff7ebba1a461e05d490fb3c21b354b";
/// The sound's rate.
pub const RATE: u32 = 16_000;
/// A window the model reads: 32 ms.
pub const WINDOW: usize = 512;
/// The samples before a window the model reads with it.
pub const CONTEXT: usize = 64;

// The network takes a window and the context before it.
const _: () = assert!(CONTEXT + WINDOW == network::INPUT);

/// Silero VAD, its state carried from window to window: the network
/// computed here in plain Rust ([`network`]) from the pinned file's numbers.
pub struct Vad {
    net: Arc<network::Net>,
    /// What it carries from window to window.
    pub state: network::State,
    context: [f32; CONTEXT],
    input: [f32; CONTEXT + WINDOW],
    work: network::Work,
}

impl Vad {
    /// Loads the model at `path`, its exact pinned bytes checked before the
    /// ONNX parser sees them.
    pub fn load(path: &Path) -> Result<Self> {
        let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
        if file.metadata()?.len() != MODEL_BYTES {
            return Err(format!("{} has an unexpected size", path.display()).into());
        }
        let mut bytes = Vec::with_capacity(MODEL_BYTES as usize);
        file.take(MODEL_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 != MODEL_BYTES {
            return Err(format!("{} changed while it was read", path.display()).into());
        }
        let digest = Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        if digest != MODEL_SHA256 {
            return Err(format!("{} does not match the pinned SHA256", path.display()).into());
        }
        Ok(Self::with_net(Arc::new(network::Net::from_onnx(&bytes)?)))
    }

    /// A detector on `net`, started afresh.
    pub fn with_net(net: Arc<network::Net>) -> Self {
        Self {
            net,
            state: network::State::default(),
            context: [0.0; CONTEXT],
            input: [0.0; CONTEXT + WINDOW],
            work: network::Work::default(),
        }
    }

    /// The probability that `window`, -1 to 1, is speech.
    pub fn speaks(&mut self, window: &[f32; WINDOW]) -> f32 {
        self.input[..CONTEXT].copy_from_slice(&self.context);
        self.input[CONTEXT..].copy_from_slice(window);
        let probability = self.net.step(&self.input, &mut self.state, &mut self.work);
        self.passed(window);
        probability
    }

    /// `window` is left unread: the state is kept, and the context moves on to its last [`CONTEXT`] samples.
    pub fn passed(&mut self, window: &[f32; WINDOW]) {
        self.context.copy_from_slice(&window[WINDOW - CONTEXT..]);
    }

    /// Forget what came before: the next window follows nothing.
    pub fn forget(&mut self) {
        self.state = network::State::default();
        self.context = [0.0; CONTEXT];
    }
}
