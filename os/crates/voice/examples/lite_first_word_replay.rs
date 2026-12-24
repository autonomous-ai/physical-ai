//! Lines the ReSpeaker Lite holds before admission (#12837), heard by the
//! product's own stream for them, [`RelayEars::for_lite_lines`]: for each
//! line, how long after its opening speech to text gives its first word,
//! whether that comes before the line ends, and what the line's finalize
//! says. A bench, run only when named. It opens a connection to the speech
//! to text the second route's configuration names (the Autonomous relay to
//! Deepgram on the product). Run it only on recordings made for the
//! purpose.
//!
//! ```text
//! lite_first_word_replay [--second-config /etc/pai/voice/second.json] \
//!     [--warmup-ms 3000] [--gap-ms 1000] [--final-cap-ms 5000] LIST.tsv ...
//! ```
//!
//! - `--second-config` is read as `stop_words_stt_replay` reads it: the
//!   voice unit's environment over it, the stop words as key terms as the
//!   voice asks ([`stop_words::with_key_terms`]). No key is printed.
//! - A `LIST.tsv` line is `id<TAB>wav<TAB>open_ms<TAB>end_ms<TAB>label`; a
//!   line that is not (a header) is passed over. `wav` is 16 kHz, one
//!   channel, 16-bit, relative to the list's folder unless absolute; it
//!   starts with what the hold keeps before the line (0.3 s), `open_ms` is
//!   where the line opens in it, `end_ms` where it ends.
//!
//! One stream for the whole run, readied and given `--warmup-ms` to connect
//! before the first line. Each line's audio, from its start to `end_ms`, is
//! fed in 10 ms blocks in real time, each dated when it is handed on, and
//! the results are read after every block. At `end_ms` the line is
//! finalized and its finalize's words waited for, at most `--final-cap-ms`;
//! then the line is forgotten, the stream readied again, and `--gap-ms`
//! later the next begins.
//!
//! On stdout, one line a line (times in ms from its opening):
//! `id label first_word_ms before_end first_words final_words verdict
//! end_ms`, the verdict `admit_on_word` (a word before the end),
//! `admit_on_final` (the first words after it), `room` (the finalize says
//! no words) or `no_answer` (nothing within the cap); then per label the
//! count, the verdicts, first_word_ms p50/p90/max and the share of lines
//! with a word before their end.
use pai_voice::{
    second_config,
    stop_words::{self, Ears, RelayEars, Said},
};
use std::{
    collections::BTreeMap,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, String>;

/// 10 ms, one capture block, as the coordinator hands them on.
const BLOCK: usize = 160;
const SAMPLES_PER_MS: u64 = 16;

const USAGE: &str = "usage: lite_first_word_replay [--second-config FILE] [--warmup-ms MS] [--gap-ms MS] [--final-cap-ms MS] LIST.tsv ...";

fn main() {
    if let Err(why) = run(std::env::args().skip(1).collect()) {
        eprintln!("lite_first_word_replay: {why}");
        std::process::exit(1);
    }
}

#[derive(Debug, PartialEq)]
struct Options {
    second_config: PathBuf,
    warmup_ms: u64,
    gap_ms: u64,
    final_cap_ms: u64,
    lists: Vec<PathBuf>,
}

fn options(args: &[String]) -> Result<Options> {
    let mut config = None;
    let (mut warmup_ms, mut gap_ms, mut final_cap_ms) = (3_000, 1_000, 5_000);
    let mut lists = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut ms = || -> Result<u64> {
            args.next()
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| format!("{arg} is whole milliseconds"))
        };
        match arg.as_str() {
            "--second-config" => {
                config = Some(PathBuf::from(args.next().ok_or(USAGE)?));
            }
            "--warmup-ms" => warmup_ms = ms()?,
            "--gap-ms" => gap_ms = ms()?,
            "--final-cap-ms" => final_cap_ms = ms()?,
            option if option.starts_with("--") => return Err(USAGE.to_owned()),
            list => lists.push(PathBuf::from(list)),
        }
    }
    if lists.is_empty() {
        return Err(USAGE.to_owned());
    }
    Ok(Options {
        second_config: config.unwrap_or_else(|| PathBuf::from(second_config::PRODUCT_PATH)),
        warmup_ms,
        gap_ms,
        final_cap_ms,
        lists,
    })
}

/// A line to hear, as its list gives it.
#[derive(Clone, Debug, PartialEq)]
struct Line {
    id: String,
    wav: PathBuf,
    open_ms: u64,
    end_ms: u64,
    label: String,
}

/// The list's lines; a line that is not one (a header) is passed over.
fn lines_of(text: &str, dir: &Path) -> Vec<Line> {
    text.lines()
        .filter_map(|line| {
            let columns: Vec<&str> = line.split('\t').map(str::trim).collect();
            let [id, wav, open, end, label] = columns.as_slice() else {
                return None;
            };
            let (open_ms, end_ms) = (open.parse().ok()?, end.parse().ok()?);
            (end_ms > open_ms).then(|| Line {
                id: (*id).to_owned(),
                wav: dir.join(wav),
                open_ms,
                end_ms,
                label: (*label).to_owned(),
            })
        })
        .collect()
}

fn run(args: Vec<String>) -> Result<()> {
    let options = options(&args)?;
    if std::env::var_os(stop_words::COUNTS_ENVIRONMENT).is_some() {
        return Err(format!(
            "{} is set: unset it for a replay",
            stop_words::COUNTS_ENVIRONMENT
        ));
    }
    let mut lines = Vec::new();
    for list in &options.lists {
        let text =
            fs::read_to_string(list).map_err(|error| format!("{}: {error}", list.display()))?;
        lines.extend(lines_of(&text, list.parent().unwrap_or(Path::new("."))));
    }
    if lines.is_empty() {
        return Err("no lines in the lists".to_owned());
    }
    // Every wav is read before the stream opens: a bad one stops the run
    // before anything is sent.
    let audio = lines
        .iter()
        .map(|line| wav_samples(&line.wav))
        .collect::<Result<Vec<_>>>()?;
    let config = second_config::load_from_path(&options.second_config)
        .and_then(|config| config.with_environment(|name| std::env::var_os(name)))
        .map(|config| stop_words::with_key_terms(config, true))
        .map_err(|error| format!("{}: {error}", options.second_config.display()))?;
    eprintln!(
        "lite_first_word_replay: {} lines, heard at {}, in real time",
        lines.len(),
        stop_words::where_heard(&config)
    );
    let mut ears = RelayEars::for_lite_lines(config).map_err(|error| error.to_string())?;
    ears.ready();
    // bench only: a fixed wait for the first stream to connect.
    std::thread::sleep(Duration::from_millis(options.warmup_ms));
    println!("id\tlabel\tfirst_word_ms\tbefore_end\tfirst_words\tfinal_words\tverdict\tend_ms");
    let mut outcomes = Vec::new();
    for (line, samples) in lines.iter().zip(&audio) {
        let outcome = hear_line(&mut ears, line, samples, options.final_cap_ms);
        println!("{}", row(line, &outcome));
        outcomes.push((line.label.clone(), outcome));
        ears.forget();
        ears.ready();
        // bench only: a fixed gap for the next stream to connect.
        std::thread::sleep(Duration::from_millis(options.gap_ms));
    }
    ears.rest();
    print!("{}", summary(&outcomes));
    Ok(())
}

/// What a line heard.
#[derive(Clone, Debug, Default, PartialEq)]
struct Outcome {
    /// When its first words came, in ms from the start of its audio.
    first_at_ms: Option<u64>,
    first_words: String,
    /// When its line was finalized, in ms from the start of its audio.
    finalized_at_ms: u64,
    /// Its finalize's words, `None` when they did not come in the cap.
    final_words: Option<String>,
    open_ms: u64,
}

impl Outcome {
    fn first_word_ms(&self) -> Option<i64> {
        self.first_at_ms.map(|at| {
            i64::try_from(at).unwrap_or(i64::MAX) - i64::try_from(self.open_ms).unwrap_or(0)
        })
    }
    fn before_end(&self) -> Option<bool> {
        self.first_at_ms.map(|at| at < self.finalized_at_ms)
    }
    fn verdict(&self) -> &'static str {
        match (self.before_end(), &self.final_words) {
            (Some(true), _) => "admit_on_word",
            (Some(false), _) => "admit_on_final",
            (None, Some(_)) => "room",
            (None, None) => "no_answer",
        }
    }
}

/// The results of one line, read as they come, and its finalize's words
/// told from the rest.
#[derive(Default)]
struct Reading {
    first: Option<(u64, String)>,
    /// The line's final results' words, a copy of the last passed over.
    finals: Vec<String>,
    /// The newest interim result's words.
    interim: Option<String>,
    finalized: bool,
    final_words: Option<String>,
}

impl Reading {
    fn take(&mut self, at_ms: u64, said: Said) {
        if !said.words.trim().is_empty() && self.first.is_none() {
            self.first = Some((at_ms, said.words.clone()));
        }
        if self.finalized && self.final_words.is_none() && self.is_finished(&said) {
            self.final_words = Some(said.words);
            return;
        }
        if said.decides {
            if self.finals.last() != Some(&said.words) {
                self.finals.push(said.words);
            }
            self.interim = None;
        } else {
            self.interim = Some(said.words);
        }
    }

    /// Whether `said`, come after the finalize, is the stream's finished
    /// words: empty (a result with no words is never given otherwise), or
    /// its finals joined, with the pending interim if there is one, as the
    /// stream joins them.
    // ponytail: told by text; a late final equal to the pending interim
    // with no finals before it is taken for the finish (same words in all
    // seen cases). A finish signal from `Ears` would make it exact.
    fn is_finished(&self, said: &Said) -> bool {
        if said.words.is_empty() {
            return true;
        }
        if !said.decides {
            return false;
        }
        let joined = self.finals.join(" ");
        let with_interim = self
            .finals
            .iter()
            .chain(self.interim.as_ref())
            .cloned()
            .collect::<Vec<_>>()
            .join(" ");
        said.words == joined || said.words == with_interim
    }
}

fn hear_line(ears: &mut dyn Ears, line: &Line, samples: &[i16], cap_ms: u64) -> Outcome {
    let end = usize::try_from(line.end_ms * SAMPLES_PER_MS)
        .unwrap_or(usize::MAX)
        .min(samples.len());
    let mut reading = Reading::default();
    let began = Instant::now();
    let ms = |began: Instant| u64::try_from(began.elapsed().as_millis()).unwrap_or(u64::MAX);
    let poll = |ears: &mut dyn Ears, reading: &mut Reading| {
        while let Some(said) = ears.result() {
            reading.take(ms(began), said);
        }
    };
    for (k, block) in samples[..end].chunks(BLOCK).enumerate() {
        // A block is handed on once its newest sample has been "read".
        let due = began + Duration::from_millis((k as u64 + 1) * 10);
        if let Some(wait) = due.checked_duration_since(Instant::now()) {
            std::thread::sleep(wait);
        }
        ears.hear(pai_ipc::monotonic_us(), block);
        poll(ears, &mut reading);
    }
    let finalized_at_ms = ms(began);
    ears.finalize();
    reading.finalized = true;
    // bench only: the finalize's words waited for, at most the cap.
    let cap = Instant::now() + Duration::from_millis(cap_ms);
    while reading.final_words.is_none() && Instant::now() < cap {
        std::thread::sleep(Duration::from_millis(10));
        poll(ears, &mut reading);
    }
    let (first_at_ms, first_words) = reading
        .first
        .map_or((None, String::new()), |(at, words)| (Some(at), words));
    Outcome {
        first_at_ms,
        first_words,
        finalized_at_ms,
        final_words: reading.final_words,
        open_ms: line.open_ms,
    }
}

/// A cell's words: tabs and line breaks as spaces, `-` for none.
fn cell(words: &str) -> String {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() {
        "-".to_owned()
    } else {
        words
    }
}

fn row(line: &Line, outcome: &Outcome) -> String {
    format!(
        "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        line.id,
        line.label,
        outcome
            .first_word_ms()
            .map_or_else(|| "-".to_owned(), |ms| ms.to_string()),
        outcome
            .before_end()
            .map_or("-", |before| if before { "y" } else { "n" }),
        cell(&outcome.first_words),
        outcome
            .final_words
            .as_deref()
            .map_or_else(|| "?".to_owned(), cell),
        outcome.verdict(),
        line.end_ms,
    )
}

/// The value at `share` (0 to 1) of sorted `values`, nearest rank.
fn rank(sorted: &[i64], share: f64) -> i64 {
    let index = ((share * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len()) - 1;
    sorted[index]
}

fn summary(outcomes: &[(String, Outcome)]) -> String {
    let mut labels: BTreeMap<&str, Vec<&Outcome>> = BTreeMap::new();
    for (label, outcome) in outcomes {
        labels.entry(label).or_default().push(outcome);
    }
    let mut out = String::from(
        "\n# label\tlines\tadmit_on_word\tadmit_on_final\troom\tno_answer\tfirst_word_ms p50/p90/max\tbefore_end\n",
    );
    for (label, outcomes) in labels {
        let count = |verdict: &str| outcomes.iter().filter(|o| o.verdict() == verdict).count();
        let mut firsts: Vec<i64> = outcomes.iter().filter_map(|o| o.first_word_ms()).collect();
        firsts.sort_unstable();
        let ranks = match firsts.last() {
            Some(max) => format!("{}/{}/{max}", rank(&firsts, 0.5), rank(&firsts, 0.9)),
            None => "-".to_owned(),
        };
        let before = count("admit_on_word");
        let _ = writeln!(
            out,
            "# {label}\t{}\t{before}\t{}\t{}\t{}\t{ranks}\t{before}/{} ({:.0}%)",
            outcomes.len(),
            count("admit_on_final"),
            count("room"),
            count("no_answer"),
            outcomes.len(),
            100.0 * before as f64 / outcomes.len() as f64,
        );
    }
    out
}

/// A 16 kHz, one-channel, 16-bit WAV's samples, as the voice reads one.
fn wav_samples(path: &Path) -> Result<Vec<i16>> {
    let bad = |why: String| format!("{}: {why}", path.display());
    let mut reader = hound::WavReader::open(path).map_err(|error| bad(error.to_string()))?;
    let spec = reader.spec();
    if (
        spec.sample_rate,
        spec.channels,
        spec.bits_per_sample,
        spec.sample_format,
    ) != (16_000, 1, 16, hound::SampleFormat::Int)
    {
        return Err(bad("not 16 kHz, one channel, 16-bit PCM".to_owned()));
    }
    reader
        .samples::<i16>()
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|error| bad(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(words: &str, decides: bool) -> Said {
        Said {
            words: words.to_owned(),
            decides,
        }
    }

    #[test]
    fn a_list_reads_its_lines_and_passes_a_header_over() {
        let text = "id\twav\topen_ms\tend_ms\tlabel\na1\twav/a1.wav\t300\t2100\task alba\nbad\tx.wav\t300\t200\tempty\n";
        let lines = lines_of(text, Path::new("/fw"));
        assert_eq!(
            lines,
            vec![Line {
                id: "a1".to_owned(),
                wav: PathBuf::from("/fw/wav/a1.wav"),
                open_ms: 300,
                end_ms: 2100,
                label: "ask alba".to_owned(),
            }]
        );
    }

    #[test]
    fn the_finalize_s_words_are_told_from_a_late_final() {
        let mut reading = Reading::default();
        reading.take(400, said("what", false));
        reading.take(600, said("what time", true));
        reading.finalized = true;
        // A final segment come after the finalize is not its words.
        reading.take(900, said("is it", true));
        assert_eq!(reading.final_words, None);
        reading.take(950, said("what time is it", true));
        assert_eq!(reading.final_words.as_deref(), Some("what time is it"));
        assert_eq!(reading.first, Some((400, "what".to_owned())));
    }

    #[test]
    fn an_empty_finalize_is_the_room_s() {
        let mut reading = Reading {
            finalized: true,
            ..Reading::default()
        };
        reading.take(200, said("", true));
        let outcome = Outcome {
            first_at_ms: None,
            final_words: reading.final_words,
            finalized_at_ms: 1_500,
            open_ms: 300,
            ..Outcome::default()
        };
        assert_eq!(outcome.verdict(), "room");
    }

    #[test]
    fn a_word_before_the_end_admits_on_it() {
        let outcome = Outcome {
            first_at_ms: Some(900),
            finalized_at_ms: 1_500,
            open_ms: 300,
            ..Outcome::default()
        };
        assert_eq!(
            (
                outcome.first_word_ms(),
                outcome.before_end(),
                outcome.verdict()
            ),
            (Some(600), Some(true), "admit_on_word")
        );
        let late = Outcome {
            first_at_ms: Some(1_700),
            ..outcome
        };
        assert_eq!(late.verdict(), "admit_on_final");
    }

    #[test]
    fn ranks_are_nearest() {
        assert_eq!(rank(&[1, 2, 3, 4, 5, 6, 7, 8, 9, 10], 0.9), 9);
        assert_eq!(rank(&[5], 0.5), 5);
    }
}
