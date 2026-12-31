//! The pair's two models, run by ONNX Runtime.
//!
//! ONNX Runtime is a native library, loaded once for the program from the file `pai-hear`'s
//! package carries, by the same pin as in `pai-turn-end` ([`pai_turn_end::fast`]): checked before
//! it is loaded, so another file there is refused and the ear of today goes on alone. Its threads
//! sleep between two questions; the name's two cores are shared (#1608).
use crate::{
    pair::{Large, Limits, SEEN, STEP, Small},
    pinned::{Known, SHEET, files},
};
use ort::{
    environment::Environment,
    logging::LogLevel,
    session::{Session, SessionInputValue, builder::GraphOptimizationLevel},
    value::{DynValue, Tensor, TensorElementType, ValueType},
};
use std::{borrow::Cow, path::Path};

/// Threads the larger model reckons on: one for each of the lamp's two fast cores.
pub const THREADS: usize = 2;
/// Two seconds of silence, which the small model has heard before any sound.
const LEAD: usize = 25;

/// Why the pair can't be loaded.
pub enum Unusable {
    /// Its files, or the runtime's, aren't the pinned ones: another try is of no use.
    Files(String),
    /// It may pass, as too little memory does.
    Now(String),
}

impl std::fmt::Display for Unusable {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Files(why) | Self::Now(why) => to.write_str(why),
        }
    }
}

impl From<String> for Unusable {
    fn from(why: String) -> Self {
        Self::Now(why)
    }
}

fn sheet() -> Option<String> {
    std::env::var(SHEET).ok()
}

/// What of the pair isn't on this lamp, if anything: it hears without it then.
pub fn missing(folder: &Path, runtime: &Path) -> Option<String> {
    let files = match files(folder, sheet().as_deref()) {
        Ok(files) => files.map(|(name, ..)| folder.join(name)),
        Err(why) => return Some(why),
    };
    let mut all = files.into_iter().chain([runtime.to_owned()]);
    let gone = all.find(|file| !file.is_file())?;
    Some(gone.display().to_string())
}

fn said(what: &Path) -> impl Fn(&dyn std::fmt::Display) -> String {
    let what = what.display().to_string();
    move |why| format!("{what}: {why}")
}

/// The small model and the larger one, and their limits. ONNX Runtime can be loaded once a
/// process, so this can too.
pub fn load(
    folder: &Path,
    runtime: &Path,
    threads: usize,
) -> Result<(First, Second, Limits), Unusable> {
    // A computer that isn't a lamp has no pinned library: what is given there is a developer's own.
    if let Some(pinned) = &pai_turn_end::ONNX_RUNTIME {
        pai_turn_end::fast::verify_runtime(runtime, pinned)
            .map_err(|why| Unusable::Files(said(runtime)(&why)))?;
    }
    // Each is run from the bytes that were checked, never opened again by its path.
    let read = |(name, bytes, sha256): Known| {
        pai_turn_end::model::read_pinned(&folder.join(name), bytes, &sha256)
            .map_err(|why| Unusable::Files(why.to_string()))
    };
    let [first, second, limits] = files(folder, sheet().as_deref()).map_err(Unusable::Files)?;
    let limits = Limits::read(&read(limits)?).map_err(Unusable::Files)?;
    let (first, second) = (read(first)?, read(second)?);
    let environment = ort::init_from(runtime)
        .map_err(|why| said(runtime)(&why))?
        .with_name("pai-name")
        .with_telemetry(false)
        .build()
        .map_err(|why| said(runtime)(&why))?;
    environment.set_log_level(LogLevel::Error);
    let first = First::load(&first, &environment)?;
    let second = Second::load(&second, &environment, threads)?;
    Ok((first, second, limits))
}

fn session(
    what: &str,
    model: &[u8],
    environment: &Environment,
    threads: usize,
) -> Result<Session, String> {
    let open = || -> ort::Result<Session> {
        let builder = Session::builder(environment)?
            .with_log_level(LogLevel::Error)?
            .with_optimization_level(GraphOptimizationLevel::All)?
            .with_intra_threads(threads)?
            .with_inter_threads(1)?
            .with_parallel_execution(false)?
            .with_intra_op_spinning(false)?
            .with_inter_op_spinning(false)?;
        // An Intel processor without the 8-bit instructions rounds otherwise than a lamp's.
        #[cfg(target_arch = "x86_64")]
        let builder = builder.with_config_entry("session.x64quantprecision", "1")?;
        let mut builder = builder;
        builder.commit_from_memory(model)
    };
    open().map_err(|why| format!("{what}: {why}"))
}

/// One of the numbers the small model keeps, as it is before any sound.
#[derive(Clone, Debug)]
enum Kept {
    Floats(Vec<i64>, Vec<f32>),
    Whole(Vec<i64>, Vec<i64>),
}

impl Kept {
    /// Zeros for an input of the model's.
    fn zeros(of: &ValueType) -> Result<Self, String> {
        let ValueType::Tensor { ty, shape, .. } = of else {
            return Err("an input is no tensor".into());
        };
        let shape = shape.to_vec();
        let mut count = 1;
        for side in &shape {
            count *= usize::try_from(*side).map_err(|_| "an input has no fixed size")?;
        }
        match ty {
            TensorElementType::Float32 => Ok(Self::Floats(shape, vec![0.0; count])),
            TensorElementType::Int64 => Ok(Self::Whole(shape, vec![0; count])),
            other => Err(format!("an input is of {other:?}")),
        }
    }

    fn of(value: &DynValue) -> Result<Self, String> {
        if let Ok((shape, floats)) = value.try_extract_tensor::<f32>() {
            return Ok(Self::Floats(shape.to_vec(), floats.to_vec()));
        }
        let (shape, whole) = value
            .try_extract_tensor::<i64>()
            .map_err(|why| why.to_string())?;
        Ok(Self::Whole(shape.to_vec(), whole.to_vec()))
    }

    fn value(&self) -> Result<DynValue, String> {
        match self.clone() {
            Self::Floats(shape, floats) => {
                Tensor::from_array((shape, floats)).map(Tensor::into_dyn)
            }
            Self::Whole(shape, whole) => Tensor::from_array((shape, whole)).map(Tensor::into_dyn),
        }
        .map_err(|why| why.to_string())
    }
}

/// The small model.
pub struct First {
    // Field order is drop order: the session goes before its environment.
    session: Session,
    _environment: Environment,
    words: Vec<(String, bool)>,
    /// The names of what it keeps, as inputs; its outputs after the scores are the same, in order.
    keeps: Vec<String>,
    fresh: Vec<Kept>,
}

impl First {
    fn load(model: &[u8], environment: &Environment) -> Result<Self, String> {
        let said = |why: &dyn std::fmt::Display| format!("the small model: {why}");
        let session = session("the small model", model, environment, 1)?;
        let (words, kinds) = {
            let about = session.metadata().map_err(|why| said(&why))?;
            let list = |key| {
                about
                    .custom(key)
                    .ok_or_else(|| said(&format!("it has no {key}")))
            };
            (list("words")?, list("kinds")?)
        };
        let words: Vec<(String, bool)> = words
            .split(',')
            .zip(kinds.split(','))
            .map(|(word, kind)| (word.to_owned(), kind == "order"))
            .collect();
        let sound = session
            .inputs()
            .first()
            .map(|input| input.name().to_owned());
        if sound.as_deref() != Some("chunk") || session.outputs().len() != session.inputs().len() {
            return Err(said(&"it takes other inputs than this program gives"));
        }
        // What it keeps comes out as it went in, each under its name.
        let kept = || session.inputs().iter().skip(1);
        let gives = session.outputs().iter().skip(1).map(|output| output.name());
        if !gives.eq(kept().map(|input| format!("{}_out", input.name()))) {
            return Err(said(&"what it keeps comes out in another order"));
        }
        let keeps = kept().map(|input| input.name().to_owned()).collect();
        let fresh = kept()
            .map(|input| Kept::zeros(input.dtype()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|why| said(&why))?;
        let mut first = Self {
            session,
            _environment: environment.clone(),
            words,
            keeps,
            fresh,
        };
        let mut state = first.fresh()?;
        for _ in 0..LEAD {
            let scores = first.step(&mut state, &[0.0; STEP])?;
            if scores.len() != first.words.len() {
                return Err(said(&"it scores other words than it names"));
            }
        }
        first.fresh = state.iter().map(Kept::of).collect::<Result<_, _>>()?;
        Ok(first)
    }
}

impl Small for First {
    type State = Vec<DynValue>;

    fn words(&self) -> &[(String, bool)] {
        &self.words
    }

    fn fresh(&self) -> Result<Self::State, String> {
        self.fresh.iter().map(Kept::value).collect()
    }

    fn step(&mut self, state: &mut Self::State, sound: &[f32]) -> Result<Vec<f32>, String> {
        let said = |why: ort::Error| format!("the small model: {why}");
        let sound = Tensor::from_array(([1, sound.len()], sound.to_vec())).map_err(said)?;
        let mut inputs: Vec<(Cow<'_, str>, SessionInputValue<'_>)> =
            vec![("chunk".into(), sound.into())];
        for (name, kept) in self.keeps.iter().zip(state.iter()) {
            inputs.push((name.as_str().into(), kept.into()));
        }
        let mut outputs = self.session.run(inputs).map_err(said)?.into_iter();
        let (_, scores) = outputs.next().ok_or("the small model gave nothing")?;
        let (_, scores) = scores.try_extract_tensor::<f32>().map_err(said)?;
        let scores = scores.to_vec();
        *state = outputs.map(|(_, kept)| kept).collect();
        finite(scores)
    }
}

/// Scores that are shares, or why not.
fn finite(scores: Vec<f32>) -> Result<Vec<f32>, String> {
    match scores.iter().all(|score| (0.0..=1.0).contains(score)) {
        true => Ok(scores),
        false => Err("a score isn't from 0 to 1".into()),
    }
}

/// The larger model.
pub struct Second {
    session: Session,
    _environment: Environment,
}

impl Second {
    fn load(model: &[u8], environment: &Environment, threads: usize) -> Result<Self, String> {
        let mut second = Self {
            session: session("the larger model", model, environment, threads)?,
            _environment: environment.clone(),
        };
        // The first run is slow.
        second.ask(vec![0.0; SEEN])?;
        Ok(second)
    }
}

impl Large for Second {
    fn ask(&mut self, sound: Vec<f32>) -> Result<Vec<f32>, String> {
        let said = |why: ort::Error| format!("the larger model: {why}");
        let sound = Tensor::from_array(([1, sound.len()], sound)).map_err(said)?;
        let outputs = self.session.run(ort::inputs![sound]).map_err(said)?;
        let (_, scores) = outputs[0].try_extract_tensor::<f32>().map_err(said)?;
        finite(scores.to_vec())
    }
}
