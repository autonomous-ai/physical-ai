//! Speech from a person's own Gradium or HeyGen voice: one request a
//! sentence or first clause, as the route asks any voice, `POST` to the
//! service's own speech address with the key in its header and the request
//! body `lamp_msgs::own_voice` gives (the keys helper's check asks the same
//! one). The answer is raw 16-bit mono PCM at 24 kHz, the rate the voice
//! plays, streamed as it is made and handed on in packets as it arrives.
//! Neither service takes streamed text in: one request per sentence
//! (Gradium's TTS POST page and HeyGen's text to speech page, read 18 Dec
//! 2026).
use super::{
    CHAT_POOL_IDLE, Error, Result, chunk, client_kept, refusal_head, send_post,
    tts::{Packets, Turn, WARM_AFTER, without_tags},
    warm_get,
};
use crate::second_config::PcmProvider;
use std::collections::VecDeque;
use std::io::{Read as _, Seek as _, Write as _};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{Semaphore, SemaphorePermit, watch};

/// At most this many requests in flight to one service at once, shared by
/// live speech and the speech cache: a small Gradium plan refuses a third
/// with HTTP 400 "Concurrency limit exceeded: 2 active sessions" (the
/// first real-key run, 21 Dec 2026). A piece waits for a free one.
const IN_FLIGHT: usize = 2;
static GRADIUM_GATE: Semaphore = Semaphore::const_new(IN_FLIGHT);
static HEYGEN_GATE: Semaphore = Semaphore::const_new(IN_FLIGHT);
/// HeyGen's documented limit: 30 requests a minute.
const HEYGEN_PER_MINUTE: usize = 30;
/// Where the last minute's requests to HeyGen are kept ([`Minute::kept`]).
#[cfg(not(test))]
const HEYGEN_ASKED: &str = "/run/lampos-voice/heygen-asked";
/// HeyGen's minute, shared by every request to it.
#[derive(Default)]
struct Minute {
    /// When each of the last minute's requests went.
    asked: Mutex<VecDeque<Instant>>,
    /// The file those times are kept in, one count for every process of the
    /// voice: the speech cache asks from one, the answers from another, and
    /// HeyGen counts both. Without it, this process's own count.
    kept: Option<PathBuf>,
    /// How many pieces of answers, and lines asked to say, are asking now or
    /// waiting to: a line made ahead of its need goes after them all.
    pieces: watch::Sender<usize>,
}

/// One of [`Minute::pieces`], till dropped.
struct Asking<'a>(&'a Minute);

impl<'a> Asking<'a> {
    fn on(minute: &'a Minute) -> Self {
        minute.pieces.send_modify(|pieces| *pieces += 1);
        Self(minute)
    }
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.0.pieces.send_modify(|pieces| *pieces -= 1);
    }
}

/// The voice's one count of them, shared by live speech and the speech
/// cache. In a test each voice has its own: the tests beside it, run at the
/// same time, would else use up its minute.
fn heygen_minute() -> Arc<Minute> {
    #[cfg(not(test))]
    {
        static ASKED: std::sync::LazyLock<Arc<Minute>> = std::sync::LazyLock::new(|| {
            Arc::new(Minute {
                kept: Some(HEYGEN_ASKED.into()),
                ..Minute::default()
            })
        });
        ASKED.clone()
    }
    #[cfg(test)]
    Arc::default()
}

/// The longest a piece waits on the service's own limit (a free slot, a
/// 429, Gradium's concurrency 400) before it is said in the lamp's own
/// voice instead; well inside the piece's first-sound window, so the lamp's
/// voice still has its time.
const LIMIT_WAIT: Duration = Duration::from_secs(2);
/// The wait before asking again after a limit, when the service names none;
/// twice as long each time after.
const LIMIT_RETRY: Duration = Duration::from_millis(300);
/// Of [`HEYGEN_PER_MINUTE`], the most a minute holds when a line is made
/// ahead ([`PcmTts::line_ahead`]): the other half stays for answers.
const HEYGEN_AHEAD_MOST: usize = HEYGEN_PER_MINUTE / 2;
/// One line made ahead at a time, so one of [`IN_FLIGHT`] stays for answers.
static AHEAD: Semaphore = Semaphore::const_new(1);
/// The error a piece fails with when the service's limit held it past its
/// wait: a limit, not a failure of the person's voice, so it
/// never counts toward giving way ([`super::super::services`]).
pub const LIMITED: &str = "the service's limit";

fn gate(provider: PcmProvider) -> &'static Semaphore {
    match provider {
        PcmProvider::Gradium => &GRADIUM_GATE,
        PcmProvider::HeyGen => &HEYGEN_GATE,
    }
}

/// The service's refusal: Gradium's `detail`, or HeyGen's `error.code` and
/// `error.message`, with the key replaced by `<key>` wherever it is, before
/// anything is cut ([`said_short`] cuts it for the journal).
fn refusal_reason(head: &[u8], key: &str) -> String {
    let said: serde_json::Value = serde_json::from_slice(head).unwrap_or_default();
    let error = &said["error"];
    let reason = match (
        said["detail"].as_str(),
        error["code"].as_str(),
        error["message"].as_str(),
    ) {
        (Some(detail), _, _) => detail.to_owned(),
        (None, Some(code), Some(message)) => format!("{code}: {message}"),
        (None, Some(code), None) => code.to_owned(),
        (None, None, Some(message)) => message.to_owned(),
        (None, None, None) => String::new(),
    };
    // Control characters dropped first, so a key split by one is whole
    // again before it is replaced (Builder 4's P3 on #12325).
    let reason: String = reason.chars().filter(|c| !c.is_control()).collect();
    if key.is_empty() {
        reason
    } else {
        reason.replace(key, "<key>")
    }
}

/// A refusal's reason ([`refusal_reason`], the key already hidden) cut to
/// 100 characters for the journal.
fn said_short(reason: &str) -> String {
    reason.chars().take(100).collect()
}

/// Whether a refusal is the service's limit for the key rather than a
/// fault: a 429, or Gradium's 400 for too many requests at once.
fn is_limit(status: u16, reason: &str) -> bool {
    status == 429 || (status == 400 && reason.to_ascii_lowercase().contains("concurrency limit"))
}

/// The header Gradium's key goes in.
const GRADIUM_KEY_HEADER: &str = "x-api-key";
/// The header HeyGen's key goes in.
const HEYGEN_KEY_HEADER: &str = "x-api-key";

/// The most audio one piece is read to: a minute at 24 kHz, 16-bit mono. A
/// service that keeps sending past it has the piece end there, so the
/// voice's memory stays bounded while the piece plays.
const PIECE_MOST_BYTES: usize = 60 * 24_000 * 2;

/// The most of a warming answer read (one voice's details), so its
/// connection goes back to the pool.
const WARM_BYTES: usize = 64 << 10;

/// A piece whose turn to be heard has come: every one before it was given
/// to the speaker whole, and that audio ends at `silent_at`.
#[derive(Clone, Copy)]
struct Reached {
    request: u64,
    piece: usize,
    silent_at: Instant,
}

/// The person's own Gradium or HeyGen voice.
pub struct PcmTts {
    client: reqwest::Client,
    provider: PcmProvider,
    url: String,
    /// HeyGen's address of this one voice, asked to open a connection
    /// ahead ([`Self::warm`]); none for Gradium.
    voice_url: Option<String>,
    key: String,
    voice: String,
    /// When a piece or a warming last went.
    used: Mutex<Option<Instant>>,
    /// The piece whose turn to be heard has come ([`Self::reaches`]).
    reached: watch::Sender<Option<Reached>>,
    /// HeyGen's minute ([`heygen_minute`]).
    minute: Arc<Minute>,
}

impl PcmTts {
    /// `voice` is the service's voice ID. The key is sent to `base_url`
    /// alone, which on a lamp is the service's own API
    /// ([`PcmProvider::base_url`]); a test's local server stands in for it.
    pub fn persons(provider: PcmProvider, base_url: &str, key: &str, voice: &str) -> Result<Self> {
        if !lamp_msgs::own_voice::fits_voice_id(provider.id(), voice) {
            return Err(Error::Url);
        }
        Ok(Self {
            // Idle connections kept a little over [`WARM_AFTER`], as the
            // chat's are, so a warmed one is still there for the piece.
            client: client_kept(Some(CHAT_POOL_IDLE))?,
            provider,
            url: match provider {
                PcmProvider::Gradium => lamp_msgs::own_voice::gradium_speech(base_url),
                PcmProvider::HeyGen => lamp_msgs::own_voice::heygen_speech(base_url),
            },
            voice_url: (provider == PcmProvider::HeyGen).then(|| {
                format!(
                    "{}/v3/models/audio/voices/{voice}",
                    base_url.trim_end_matches('/')
                )
            }),
            key: key.to_owned(),
            voice: voice.to_owned(),
            used: Mutex::new(None),
            reached: watch::Sender::new(None),
            minute: heygen_minute(),
        })
    }

    /// The service's name, as the journal and the one notice say it.
    pub fn name(&self) -> &'static str {
        self.provider.name()
    }

    /// Which service this is.
    pub fn provider(&self) -> PcmProvider {
        self.provider
    }

    /// Whether `text` has anything to say: text in `[...]` is not spoken,
    /// as for the other voices.
    pub fn speaks(text: &str) -> bool {
        !without_tags(text).trim().is_empty()
    }

    /// The request body for `text`, or `None` when nothing would be said.
    pub(crate) fn body(&self, text: &str) -> Option<serde_json::Value> {
        let spoken = without_tags(text);
        let spoken = spoken.trim();
        (!spoken.is_empty()).then(|| match self.provider {
            PcmProvider::Gradium => lamp_msgs::own_voice::gradium_body(&self.voice, spoken),
            PcmProvider::HeyGen => lamp_msgs::own_voice::heygen_body(&self.voice, spoken),
        })
    }

    /// HeyGen's connection opened ahead as a line begins, when no piece or
    /// warming went in the last [`WARM_AFTER`]: a `GET` of the person's
    /// voice with their key, read whole, so the answer's first piece goes
    /// on a connection already made and only a first reply pays the
    /// handshake (1 to 3 s from a lamp, 21 Dec 2026). No text is sent, so
    /// nothing is billed, and it is not one of the minute's speech
    /// requests. Its status and how long it took; `None` for Gradium, when
    /// not due, or when it failed (the piece then connects as before).
    pub async fn warm(&self) -> Option<(u16, Duration)> {
        let url = self.voice_url.as_deref()?;
        let (status, took, ..) = warm_get(
            &self.client,
            &self.used,
            WARM_AFTER,
            url,
            &[(HEYGEN_KEY_HEADER, &self.key)],
            WARM_BYTES,
        )
        .await?;
        Some((status, took))
    }

    /// The turn of `request`'s `piece` to be heard has come: every piece
    /// before it was given to the speaker, whose audio ends at `silent_at`.
    pub fn reaches(&self, request: u64, piece: usize, silent_at: Instant) {
        self.reached.send_replace(Some(Reached {
            request,
            piece,
            silent_at,
        }));
    }

    /// Ready when a piece asked for at `asked` waits no longer on the
    /// service's limit. The first of an answer, which the person waits for:
    /// after [`LIMIT_WAIT`]. One after it: once its turn to be heard has come
    /// ([`Self::reaches`]) and the audio before it has run out, so the wait
    /// is never heard, and a long answer keeps one voice. Before, its fourth
    /// piece, behind two others, went to the lamp's own voice after 2 s
    /// though seconds of audio were still to be heard (24 Dec 2026).
    async fn patience_over(&self, asked: Instant, turn: Option<Turn>) {
        let mut until = asked + LIMIT_WAIT;
        if let Some(turn) = turn.filter(|turn| turn.piece > 1) {
            let mut reached = self.reached.subscribe();
            let came = reached
                .wait_for(|at| {
                    at.is_some_and(|at| at.request == turn.request && at.piece >= turn.piece)
                })
                .await;
            // The sender is this voice's own, so it is never gone here.
            if let Ok(Some(at)) = came.as_deref() {
                until = until.max(at.silent_at);
            }
        }
        tokio::time::sleep_until(until.into()).await;
    }

    /// Whether `wait` more on the limit is too long at once: for the first
    /// piece of an answer, one that ends past its [`LIMIT_WAIT`].
    fn too_long(wait: Duration, asked: Instant, turn: Option<Turn>) -> bool {
        turn.is_none_or(|turn| turn.piece <= 1) && Instant::now() + wait >= asked + LIMIT_WAIT
    }

    /// Start speaking `text`; its samples come from the stream as they
    /// arrive. Dropping the stream stops the download.
    pub async fn speak(&self, text: &str) -> Result<PcmSpeech> {
        self.speak_for(text, None, Duration::MAX)
            .await
            .map(|(speech, _)| speech)
    }

    /// [`Self::speak`] for a piece of `turn`'s answer, each asking given
    /// `within` to be answered, and how much of it is left for the first
    /// sound. The wait on the service's limit comes before, and is no part
    /// of it.
    pub async fn speak_for(
        &self,
        text: &str,
        turn: Option<Turn>,
        within: Duration,
    ) -> Result<(PcmSpeech, Duration)> {
        let Some(body) = self.body(text) else {
            return Ok((PcmSpeech::default(), within));
        };
        // Counted for the day, with LAMP_VOICE_DAY_TALLY=on (#7347).
        crate::day_tally::spoken(text);
        let body = body.to_string();
        let _asking = Asking::on(&self.minute);
        let asked = Instant::now();
        let limited = || {
            eprintln!(
                "lamp-voice second: {}'s limit held a piece past {:.1} s; the lamp's own voice says it, the person's voice stays",
                self.name(),
                asked.elapsed().as_secs_f32()
            );
            Error::Timeout(LIMITED)
        };
        let patience = self.patience_over(asked, turn);
        tokio::pin!(patience);
        let mut retry = LIMIT_RETRY;
        loop {
            let permit = tokio::select! {
                biased;
                permit = self.place(asked, turn) => permit.ok_or_else(limited)?,
                () = &mut patience => return Err(limited()),
            };
            let went = Instant::now();
            let retry_after = match self.ask(&body, within).await? {
                Asked::Speaks(response) => {
                    let left = within.saturating_sub(went.elapsed());
                    return Ok((PcmSpeech::read_whole(response, permit), left));
                }
                Asked::Limited(retry_after) => retry_after,
            };
            drop(permit);
            let wait = retry_after.unwrap_or(retry);
            retry *= 2;
            if Self::too_long(wait, asked, turn) {
                return Err(limited());
            }
            tokio::select! {
                () = tokio::time::sleep(wait) => {}
                () = &mut patience => return Err(limited()),
            }
        }
    }

    /// `text`, a line made ahead of its need, whole in the person's voice.
    /// Answers take HeyGen's minute first ([`Self::after_answers`]), and it is
    /// one line at a time. A refusal, the limit's too, is told at once: the
    /// caller asks again later. The request is given `within` to be answered.
    pub async fn line_ahead(&self, text: &str, within: Duration) -> Result<Vec<i16>> {
        let Some(body) = self.body(text) else {
            return Ok(Vec::new());
        };
        let _one = AHEAD.acquire().await.map_err(|_| Error::Timeout(LIMITED))?;
        if self.provider == PcmProvider::HeyGen {
            self.after_answers().await;
        }
        let permit = self
            .place(Instant::now(), None)
            .await
            .ok_or(Error::Timeout(LIMITED))?;
        crate::day_tally::spoken(text);
        let Asked::Speaks(response) = self.ask(&body.to_string(), within).await? else {
            return Err(Error::Timeout(LIMITED));
        };
        let mut speech = PcmSpeech::read_whole(response, permit);
        let mut samples = Vec::new();
        while let Some(packet) = speech.next().await? {
            samples.extend(packet);
        }
        Ok(samples)
    }

    /// Ready when a line made ahead may take a request of HeyGen's minute: no
    /// piece of an answer is asking or waiting to, and the minute holds fewer
    /// than [`HEYGEN_AHEAD_MOST`] requests of any kind, so the next answer
    /// finds the rest of it free.
    async fn after_answers(&self) {
        let mut pieces = self.minute.pieces.subscribe();
        loop {
            // The sender is this voice's own, so it is never gone here.
            let _ = pieces.wait_for(|pieces| *pieces == 0).await;
            let Some(wait) = asked_lately(&self.minute, |asked| room_in(asked, HEYGEN_AHEAD_MOST))
            else {
                return;
            };
            tokio::time::sleep(wait).await;
        }
    }

    /// A free slot of the service's own, and for HeyGen a place in its
    /// minute, waited for; `None` when that wait is known to be too long
    /// ([`Self::too_long`]).
    async fn place(&self, asked: Instant, turn: Option<Turn>) -> Option<SemaphorePermit<'static>> {
        let permit = gate(self.provider).acquire().await.ok()?;
        while self.provider == PcmProvider::HeyGen
            && let Some(wait) = minute_place(&self.minute)
        {
            if Self::too_long(wait, asked, turn) {
                return None;
            }
            tokio::time::sleep(wait).await;
        }
        Some(permit)
    }

    /// One request, `body`, given `within` to be answered.
    async fn ask(&self, body: &str, within: Duration) -> Result<Asked> {
        let header = match self.provider {
            PcmProvider::Gradium => GRADIUM_KEY_HEADER,
            PcmProvider::HeyGen => HEYGEN_KEY_HEADER,
        };
        if let Ok(mut used) = self.used.lock() {
            *used = Some(Instant::now());
        }
        let response = tokio::time::timeout(
            within,
            send_post(&self.client, &self.url, (header, &self.key), body, false),
        )
        .await
        .unwrap_or(Err(Error::Timeout("speech's first sound")))?;
        if response.status().is_success() {
            accepted_audio(self.provider, &response)?;
            return Ok(Asked::Speaks(response));
        }
        let status = response.status().as_u16();
        let retry_after = response
            .headers()
            .get("retry-after")
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.trim().parse::<u64>().ok())
            .map(Duration::from_secs);
        let reason = refusal_reason(&refusal_head(response).await, &self.key);
        eprintln!(
            "lamp-voice second: {} answered HTTP {status} ({})",
            self.name(),
            if reason.is_empty() {
                "no reason given".to_owned()
            } else {
                said_short(&reason)
            }
        );
        if is_limit(status, &reason) {
            Ok(Asked::Limited(retry_after))
        } else {
            Err(Error::Status(status))
        }
    }
}

/// What a service answered one request with.
enum Asked {
    Speaks(reqwest::Response),
    /// Its limit, and how long it says to wait, if it does.
    Limited(Option<Duration>),
}

/// `edit` on the last minute's requests to HeyGen, those older let go: as
/// [`Minute::kept`] has them, no other process changing them meanwhile, and
/// what `edit` changes kept there.
fn asked_lately<T>(minute: &Minute, edit: impl FnOnce(&mut VecDeque<Instant>) -> T) -> T {
    let mut asked = minute
        .asked
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    // Locked till dropped.
    let mut kept = minute.kept.as_ref().and_then(|path| {
        std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path)
            .and_then(|file| file.lock().map(|()| file))
            .ok()
    });
    let (now, now_ms) = (Instant::now(), monotonic_ms());
    let mut text = String::new();
    if let Some(file) = &mut kept
        && file.read_to_string(&mut text).is_ok()
    {
        *asked = text
            .lines()
            .filter_map(|at| now_ms.checked_sub(at.parse().ok()?))
            .filter_map(|ago| now.checked_sub(Duration::from_millis(ago)))
            .collect();
    }
    asked.retain(|at| now.duration_since(*at) < Duration::from_secs(60));
    let before = asked.len();
    let edited = edit(&mut asked);
    if let Some(file) = &mut kept
        && asked.len() != before
    {
        let text: String = asked
            .iter()
            .map(|at| {
                let ago = u64::try_from(now.duration_since(*at).as_millis()).unwrap_or(u64::MAX);
                format!("{}\n", now_ms.saturating_sub(ago))
            })
            .collect();
        // Not kept: this process's own count goes on.
        let _ = file
            .set_len(0)
            .and_then(|()| file.rewind())
            .and_then(|()| file.write_all(text.as_bytes()));
    }
    edited
}

/// Milliseconds on the clock every process of one boot shares.
fn monotonic_ms() -> u64 {
    let now = rustix::time::clock_gettime(rustix::time::ClockId::Monotonic);
    u64::try_from(now.tv_sec).unwrap_or_default() * 1_000
        + u64::try_from(now.tv_nsec).unwrap_or_default() / 1_000_000
}

/// `None` while fewer than `most` requests went in the last minute, else how
/// long until that is so.
fn room_in(asked: &VecDeque<Instant>, most: usize) -> Option<Duration> {
    let over = asked.len().checked_sub(most)?;
    Some((asked[over] + Duration::from_secs(60)).saturating_duration_since(Instant::now()))
}

/// A place in HeyGen's minute taken now (`None`), or how long until one is
/// free.
fn minute_place(minute: &Minute) -> Option<Duration> {
    asked_lately(minute, |asked| {
        let wait = room_in(asked, HEYGEN_PER_MINUTE);
        if wait.is_none() {
            asked.push_back(Instant::now());
        }
        wait
    })
}

/// Whether the answer's head says the audio is what the voice plays: a body
/// that says it is JSON or text is not audio, and HeyGen names its rate and
/// channels in `X-Audio-Sample-Rate` and `X-Audio-Channels`, either of which
/// other than 24 kHz mono is refused, never played at the wrong speed.
fn accepted_audio(provider: PcmProvider, response: &reqwest::Response) -> Result<()> {
    let header = |name: &str| {
        response
            .headers()
            .get(name)
            .and_then(|value| value.to_str().ok())
            .map(|value| value.trim().to_ascii_lowercase())
    };
    let kind = header("content-type").unwrap_or_default();
    let wrong_rate = provider == PcmProvider::HeyGen
        && header("x-audio-sample-rate")
            .is_some_and(|rate| rate != lamp_msgs::own_voice::HEYGEN_SAMPLE_RATE.to_string());
    let wrong_channels =
        provider == PcmProvider::HeyGen && header("x-audio-channels").is_some_and(|n| n != "1");
    if kind.contains("json") || kind.starts_with("text/") || wrong_rate || wrong_channels {
        eprintln!(
            "lamp-voice second: {}'s speech came as {:?}, not 24 kHz 16-bit mono PCM",
            provider.name(),
            kind.chars().take(60).collect::<String>()
        );
        return Err(Error::Protocol("speech audio format"));
    }
    Ok(())
}

#[derive(Default)]
pub struct PcmSpeech {
    /// The answer's audio as a task of its own reads it: to its end at the
    /// network's pace, not the voice's, holding the service's slot
    /// ([`IN_FLIGHT`]) only till then. On the first real-key run (21 Dec
    /// 2026) a slot held while its piece played kept the next pieces of a
    /// long answer waiting past [`LIMIT_WAIT`], so the lamp's own voice
    /// said them.
    audio: Option<tokio::sync::mpsc::UnboundedReceiver<Result<Option<Vec<u8>>>>>,
    packets: Packets,
    ready: VecDeque<Vec<i16>>,
}

impl PcmSpeech {
    /// `response` read to its end by a task of its own, `permit` freed
    /// then. Dropping the speech stops the reading.
    fn read_whole(mut response: reqwest::Response, permit: SemaphorePermit<'static>) -> Self {
        let (sender, audio) = tokio::sync::mpsc::unbounded_channel();
        tokio::spawn(async move {
            let _slot = permit;
            let mut read_so_far = 0;
            loop {
                let mut read = tokio::select! {
                    read = chunk(&mut response) => read,
                    () = sender.closed() => break,
                };
                if let Ok(Some(bytes)) = &mut read {
                    let left = PIECE_MOST_BYTES - read_so_far;
                    if bytes.len() >= left {
                        bytes.truncate(left);
                        eprintln!(
                            "lamp-voice second: a piece of the person's own voice reached {} s of audio; it ends there",
                            PIECE_MOST_BYTES / (24_000 * 2)
                        );
                        let _ = sender.send(read);
                        let _ = sender.send(Ok(None));
                        break;
                    }
                    read_so_far += bytes.len();
                }
                let more = matches!(read, Ok(Some(_)));
                if sender.send(read).is_err() || !more {
                    break;
                }
            }
        });
        Self {
            audio: Some(audio),
            ..Self::default()
        }
    }

    /// The next packet of at most [`super::PACKET_SAMPLES`]; `None` at the
    /// end. Played at its own level, as Gemini's own voice is.
    pub async fn next(&mut self) -> Result<Option<Vec<i16>>> {
        loop {
            if let Some(packet) = self.ready.pop_front() {
                return Ok(Some(packet));
            }
            let Some(audio) = &mut self.audio else {
                return Ok(None);
            };
            match audio.recv().await {
                Some(Ok(Some(bytes))) => self.ready.extend(self.packets.push(&bytes)),
                Some(Ok(None)) => {
                    self.audio = None;
                    self.ready.extend(self.packets.finish());
                }
                Some(Err(error)) => {
                    self.audio = None;
                    return Err(error);
                }
                None => {
                    self.audio = None;
                    return Err(Error::Transport("response"));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    fn gradium(base: &str) -> PcmTts {
        PcmTts::persons(PcmProvider::Gradium, base, "gd-key", "NoJdNY6JTz-VJLwz").unwrap()
    }

    fn heygen(base: &str) -> PcmTts {
        PcmTts::persons(
            PcmProvider::HeyGen,
            base,
            "hg-key",
            "83548de556df48ba8c09c42a57c51d85",
        )
        .unwrap()
    }

    /// One request read whole (its head and as much body as `Content-Length`
    /// says), then `reply` written and the connection closed.
    async fn serve_once(reply: Vec<u8>) -> (String, tokio::task::JoinHandle<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut buffer = [0; 4096];
            loop {
                let n = socket.read(&mut buffer).await.unwrap();
                request.extend_from_slice(&buffer[..n]);
                let text = String::from_utf8_lossy(&request).into_owned();
                if let Some((head, body)) = text.split_once("\r\n\r\n") {
                    let length = head
                        .to_ascii_lowercase()
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length: ")?.trim().parse().ok())
                        .unwrap_or(0usize);
                    if body.len() >= length {
                        break;
                    }
                }
            }
            socket.write_all(&reply).await.unwrap();
            String::from_utf8(request).unwrap()
        });
        (format!("http://{address}"), server)
    }

    fn pcm_reply(extra_headers: &str, samples: &[i16]) -> Vec<u8> {
        let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        let mut reply = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: audio/pcm\r\n{extra_headers}content-length: {}\r\nconnection: close\r\n\r\n",
            bytes.len()
        )
        .into_bytes();
        reply.extend(bytes);
        reply
    }

    async fn all(mut speech: PcmSpeech) -> Result<Vec<Vec<i16>>> {
        let mut packets = Vec::new();
        while let Some(packet) = speech.next().await? {
            packets.push(packet);
        }
        Ok(packets)
    }

    /// Each reply in turn to one connection each, then the requests seen.
    async fn serve_each(replies: Vec<Vec<u8>>) -> (String, tokio::task::JoinHandle<usize>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let mut seen = 0;
            for reply in replies {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut buffer = [0; 8192];
                let _ = socket.read(&mut buffer).await.unwrap();
                socket.write_all(&reply).await.unwrap();
                seen += 1;
            }
            seen
        });
        (format!("http://{address}"), server)
    }

    fn refusal(status: &str, body: &str) -> Vec<u8> {
        format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        )
        .into_bytes()
    }

    /// Gradium's 400 for too many at once is its limit, not a fault: the
    /// piece is asked again and spoken.
    #[tokio::test]
    async fn gradiums_concurrency_refusal_is_asked_again() {
        let samples: Vec<i16> = (0..600).map(|i| i as i16).collect();
        let (base, server) = serve_each(vec![
            refusal(
                "400 Bad Request",
                r#"{"detail":"Concurrency limit exceeded: 2 active sessions"}"#,
            ),
            pcm_reply("", &samples),
        ])
        .await;
        let tts = gradium(&format!("{base}/api"));
        let packets = all(tts.speak("Hello.").await.unwrap()).await.unwrap();
        assert_eq!(packets.concat(), samples);
        assert_eq!(server.await.unwrap(), 2);
    }

    /// A piece's audio is read to its end as it comes, so its slot is free
    /// while the piece still plays: a third piece of a long answer starts
    /// though the first two are not yet played (the first real-key run,
    /// 21 Dec 2026: held slots kept such pieces past the wait).
    #[tokio::test]
    async fn a_slot_is_free_once_its_audio_came_though_not_yet_played() {
        let samples: Vec<i16> = (0..600).map(|i| i as i16).collect();
        let (base, server) = serve_each(vec![
            pcm_reply("", &samples),
            pcm_reply("", &samples),
            pcm_reply("", &samples),
        ])
        .await;
        let tts = gradium(&format!("{base}/api"));
        let first = tts.speak("One.").await.unwrap();
        let second = tts.speak("Two.").await.unwrap();
        let third = tts.speak("Three.").await.unwrap();
        for speech in [first, second, third] {
            assert_eq!(all(speech).await.unwrap().concat(), samples);
        }
        assert_eq!(server.await.unwrap(), 3);
    }

    /// HeyGen's connection is opened ahead with a `GET` of the person's
    /// voice and their key, no text sent; Gradium's never is.
    #[tokio::test]
    async fn heygens_connection_is_opened_ahead_with_the_voice_not_text() {
        let body = r#"{"data":{"voice_id":"83548de556df48ba8c09c42a57c51d85"}}"#;
        let reply = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        );
        let (base, server) = serve_once(reply.into_bytes()).await;
        let (status, _) = heygen(&base).warm().await.unwrap();
        assert_eq!(status, 200);
        let request = server.await.unwrap();
        assert!(
            request.starts_with("GET /v3/models/audio/voices/83548de556df48ba8c09c42a57c51d85 "),
            "{request}"
        );
        assert!(
            request.to_ascii_lowercase().contains("x-api-key: hg-key"),
            "{request}"
        );
        assert!(gradium("https://x.invalid").warm().await.is_none());
    }

    /// A 429 that holds past the wait is a limit (`LIMITED`), never a
    /// status that would give the person's voice way.
    #[tokio::test]
    async fn a_limit_that_holds_is_limited() {
        let busy = || {
            refusal(
                "429 Too Many Requests",
                r#"{"error":{"code":"rate_limit_exceeded"}}"#,
            )
        };
        let (base, _server) = serve_each((0..20).map(|_| busy()).collect()).await;
        let tts = heygen(&base);
        let started = std::time::Instant::now();
        let error = tts.speak("Hello.").await.err().unwrap();
        assert!(matches!(error, Error::Timeout(LIMITED)), "{error}");
        assert!(started.elapsed() < LIMIT_WAIT + Duration::from_secs(1));
    }

    fn turn(request: u64, piece: usize) -> Option<Turn> {
        Some(Turn {
            request,
            heard_at: Instant::now(),
            piece,
        })
    }

    /// How long a piece waits on the limit: 2 s, with no turn or the first of
    /// an answer; one after it till its own turn to be heard has come and the
    /// audio before it has run out, however long ago it was asked. Another
    /// answer's pieces and an earlier one's turn count nothing.
    #[tokio::test]
    async fn a_later_piece_waits_till_its_turn_to_be_heard() {
        let tts = gradium("https://x.invalid");
        let now = Instant::now();
        let long_ago = now.checked_sub(Duration::from_secs(60)).unwrap();
        let over = async |asked, turn| {
            tokio::time::timeout(Duration::from_millis(50), tts.patience_over(asked, turn))
                .await
                .is_ok()
        };
        assert!(!over(now, None).await);
        assert!(!over(now, turn(7, 1)).await);
        assert!(over(long_ago, None).await);
        assert!(over(long_ago, turn(7, 1)).await);
        assert!(!over(long_ago, turn(7, 3)).await, "its turn has not come");
        tts.reaches(7, 2, long_ago);
        assert!(!over(long_ago, turn(7, 3)).await, "the one before it is on");
        tts.reaches(8, 3, long_ago);
        assert!(!over(long_ago, turn(7, 3)).await, "another answer's");
        tts.reaches(7, 3, Instant::now() + Duration::from_secs(5));
        assert!(!over(long_ago, turn(7, 3)).await, "audio is left before it");
        tts.reaches(7, 3, long_ago);
        assert!(over(long_ago, turn(7, 3)).await);
        assert!(!over(Instant::now(), turn(7, 3)).await, "never under 2 s");
    }

    /// A line made ahead leaves half of HeyGen's minute to answers: it waits
    /// for the oldest request to leave the minute, HeyGen not asked till then,
    /// and an answer's piece has its place meanwhile.
    #[tokio::test]
    async fn a_line_made_ahead_leaves_half_of_heygens_minute_to_answers() {
        let samples = [1i16, 2, 3];
        let (base, server) = serve_once(pcm_reply("", &samples)).await;
        let tts = heygen(&base);
        let leaves = Duration::from_millis(400);
        let oldest = Instant::now()
            .checked_sub(Duration::from_secs(60) - leaves)
            .unwrap();
        tts.minute.asked.lock().unwrap().extend(
            std::iter::repeat_n(oldest, 1)
                .chain(std::iter::repeat_n(Instant::now(), HEYGEN_AHEAD_MOST - 1)),
        );
        let began = Instant::now();
        let answers = async {
            tokio::time::sleep(leaves / 4).await;
            assert!(!server.is_finished(), "not asked yet");
            // Taken by an answer: the line still waits for the same one.
            assert!(minute_place(&tts.minute).is_none());
            tts.minute.asked.lock().unwrap().pop_back();
        };
        let (made, ()) = tokio::join!(tts.line_ahead("Hold on.", Duration::from_secs(5)), answers);
        assert_eq!(made.unwrap(), samples);
        assert!(began.elapsed() >= leaves / 2, "{:?}", began.elapsed());
        assert_eq!(tts.minute.asked.lock().unwrap().len(), HEYGEN_AHEAD_MOST);
    }

    /// The speech cache and the answers ask from two processes: what either
    /// asked counts in the other, and in one that starts again, so together
    /// they never pass HeyGen's minute, and a line made ahead in one leaves
    /// the other's answers their half.
    #[test]
    fn heygens_minute_is_one_for_every_process_of_the_voice() {
        let dir = std::env::temp_dir().join(format!("heygen-asked-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let process = || Minute {
            kept: Some(dir.join("asked")),
            ..Minute::default()
        };
        let ahead = |of: &Minute| asked_lately(of, |asked| room_in(asked, HEYGEN_AHEAD_MOST));
        let (cache, answers) = (process(), process());
        for _ in 0..7 {
            assert!(minute_place(&cache).is_none());
        }
        for _ in 7..HEYGEN_AHEAD_MOST {
            assert!(ahead(&answers).is_none());
            assert!(minute_place(&answers).is_none());
        }
        for each in [&cache, &answers, &process()] {
            let wait = ahead(each).expect("half of the minute is used");
            assert!(wait > Duration::from_secs(50) && wait <= Duration::from_secs(60));
        }
        for _ in HEYGEN_AHEAD_MOST..HEYGEN_PER_MINUTE {
            assert!(minute_place(&answers).is_none());
        }
        assert!(minute_place(&cache).is_some());
        // Those over a minute old, and those of an earlier boot, are let go.
        let now = monotonic_ms();
        let old = format!("{}\n{}\n", now.saturating_sub(60_001), now + 60_000);
        std::fs::write(dir.join("asked"), old).unwrap();
        assert_eq!(asked_lately(&cache, |asked| asked.len()), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A line made ahead goes after every piece of an answer that is asking or
    /// waiting to, though the minute has room.
    #[tokio::test]
    async fn a_line_made_ahead_goes_after_the_answers_pieces() {
        let (base, server) = serve_once(pcm_reply("", &[1, 2, 3])).await;
        let tts = heygen(&base);
        let (first, second) = (Asking::on(&tts.minute), Asking::on(&tts.minute));
        let line = tts.line_ahead("Hold on.", Duration::from_secs(5));
        tokio::pin!(line);
        let mut waits = async || {
            tokio::time::timeout(Duration::from_millis(50), &mut line)
                .await
                .is_err()
        };
        assert!(waits().await, "two pieces ask");
        drop(first);
        assert!(waits().await, "one still does");
        assert!(tts.minute.asked.lock().unwrap().is_empty());
        assert!(!server.is_finished());
        drop(second);
        assert_eq!(line.await.unwrap(), [1, 2, 3]);
        // A piece counts from its asking till it is answered.
        let piece = tts.speak_for("Hello.", turn(7, 1), Duration::MAX);
        assert_eq!(*tts.minute.pieces.borrow(), 0);
        let _ = piece.await;
        assert_eq!(*tts.minute.pieces.borrow(), 0);
    }

    /// HeyGen's 31st request in a minute has no place: the first piece of an
    /// answer goes to the lamp's own voice at once, and HeyGen is not asked.
    #[tokio::test]
    async fn heygens_31st_request_in_a_minute_is_limited() {
        let tts = heygen("http://127.0.0.1:9");
        for _ in 0..HEYGEN_PER_MINUTE {
            assert!(minute_place(&tts.minute).is_none());
        }
        assert!(minute_place(&tts.minute).is_some());
        let asked = Instant::now();
        let said = tts.speak_for("Hello.", turn(7, 1), Duration::MAX).await;
        assert!(matches!(said.err(), Some(Error::Timeout(LIMITED))));
        assert!(asked.elapsed() < LIMIT_WAIT);
    }

    /// A limit that holds past 2 s: a later piece is said in the person's
    /// voice once it lifts, while its turn to be heard has not come or audio
    /// is left before it; the first of an answer goes to the lamp's own voice
    /// as before, and so does a later one once there is nothing left to hear.
    #[tokio::test]
    async fn a_limit_past_2_s_keeps_a_later_pieces_voice_till_it_is_to_be_heard() {
        let samples: Vec<i16> = (0..600).map(|i| i as i16).collect();
        let lifts = Duration::from_millis(3_000);
        // Whether its turn comes: when, and when the audio before it ends, in ms.
        for (piece, comes, kept) in [
            (3, None, true),
            (3, Some((500, 9_000)), true),
            (1, None, false),
            (3, Some((500, 2_300)), false),
            (3, Some((2_300, 1_000)), false),
        ] {
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let base = format!("http://{}", listener.local_addr().unwrap());
            let asked = Instant::now();
            let spoken = pcm_reply("", &samples);
            let server = tokio::spawn(async move {
                loop {
                    let (mut socket, _) = listener.accept().await.unwrap();
                    let mut buffer = [0; 8192];
                    let _ = socket.read(&mut buffer).await.unwrap();
                    let reply = if asked.elapsed() < lifts {
                        refusal(
                            "400 Bad Request",
                            r#"{"detail":"Concurrency limit exceeded: 2 active sessions"}"#,
                        )
                    } else {
                        spoken.clone()
                    };
                    socket.write_all(&reply).await.unwrap();
                }
            });
            let tts = gradium(&format!("{base}/api"));
            let telling = async {
                if let Some((when, silent_at)) = comes {
                    tokio::time::sleep(Duration::from_millis(when)).await;
                    tts.reaches(7, piece, asked + Duration::from_millis(silent_at));
                }
            };
            let within = Duration::from_secs(1);
            let (said, ()) = tokio::join!(tts.speak_for("Hello.", turn(7, piece), within), telling);
            let case = format!("piece {piece}, its turn {comes:?}");
            if kept {
                let (speech, left) = said.unwrap_or_else(|error| panic!("{case}: {error}"));
                assert!(left > Duration::ZERO, "{case}: the wait is no part of it");
                assert_eq!(all(speech).await.unwrap().concat(), samples, "{case}");
            } else {
                assert!(
                    matches!(said.err(), Some(Error::Timeout(LIMITED))),
                    "{case}"
                );
                assert!(asked.elapsed() < lifts, "{case}: {:?}", asked.elapsed());
            }
            server.abort();
        }
    }

    /// Any other refusal is the service's status, as before.
    #[tokio::test]
    async fn another_refusal_is_its_status() {
        let (base, _server) = serve_each(vec![refusal(
            "400 Bad Request",
            r#"{"error":{"code":"invalid_parameter","message":"Voice not found"}}"#,
        )])
        .await;
        let error = heygen(&base).speak("Hello.").await.err().unwrap();
        assert!(matches!(error, Error::Status(400)), "{error}");
    }

    #[test]
    fn a_refusal_is_said_in_a_few_words_never_the_key() {
        assert_eq!(
            refusal_reason(
                br#"{"detail":"Concurrency limit exceeded: 2 active sessions"}"#,
                "k1"
            ),
            "Concurrency limit exceeded: 2 active sessions"
        );
        assert_eq!(
            refusal_reason(
                br#"{"error":{"code":"unauthorized","message":"bad key k1"}}"#,
                "k1"
            ),
            "unauthorized: bad key <key>"
        );
        assert_eq!(refusal_reason(b"not json", "k1"), "");
        assert!(is_limit(429, ""));
        assert!(is_limit(
            400,
            "Concurrency limit exceeded: 2 active sessions"
        ));
        assert!(!is_limit(400, "Voice not found"));
    }

    /// The key is hidden before the reason is cut, so a key that straddles
    /// the 100th character leaves none of itself in the journal; and a
    /// limit is read on the whole reason (Builder 4's and Reviewer 4's P2
    /// on #12325).
    #[test]
    fn the_key_is_hidden_before_the_reason_is_cut() {
        let key = "sk_straddling_the_cut_0123456789";
        // The key begins at character 96 and runs past the cut at 100.
        let detail = format!("{}{key} after", "x".repeat(96));
        let reason = refusal_reason(format!(r#"{{"detail":"{detail}"}}"#).as_bytes(), key);
        let said = said_short(&reason);
        assert_eq!(said.chars().count(), 100);
        assert!(!said.contains("sk_straddling"), "{said}");
        assert!(!said.contains("sk_"), "{said}");
        assert_eq!(&said[96..], "<key");
        let long = format!("{} concurrency limit exceeded", "y".repeat(120));
        let reason = refusal_reason(format!(r#"{{"detail":"{long}"}}"#).as_bytes(), key);
        assert!(is_limit(400, &reason));
        let split = r#"{"detail":"bad key sk_straddling_the_cut_\n0123456789"}"#;
        assert_eq!(refusal_reason(split.as_bytes(), key), "bad key <key>");
    }

    /// A piece whose audio runs past a minute ends there.
    #[tokio::test]
    async fn a_piece_ends_at_a_minute_of_audio() {
        let samples = vec![7i16; PIECE_MOST_BYTES / 2 + 24_000];
        let (base, server) = serve_once(pcm_reply("", &samples)).await;
        let tts = gradium(&format!("{base}/api"));
        let packets = all(tts.speak("Hello.").await.unwrap()).await.unwrap();
        assert_eq!(packets.concat().len(), PIECE_MOST_BYTES / 2);
        // The server may still be writing the rest when the piece ends.
        server.abort();
    }

    #[test]
    fn a_voice_id_that_is_not_the_services_shape_is_refused() {
        assert!(PcmTts::persons(PcmProvider::Gradium, "https://x.invalid", "k", "../x").is_err());
        assert!(PcmTts::persons(PcmProvider::HeyGen, "https://x.invalid", "k", "a-b").is_err());
        assert!(PcmTts::persons(PcmProvider::Gradium, "https://x.invalid", "k", "a-b_c").is_ok());
        assert!(!PcmTts::speaks("[sigh]"));
        assert!(PcmTts::speaks("Hi."));
        assert_eq!(gradium("https://x.invalid").body(" [sigh] "), None);
    }

    /// Gradium: a sentence is one `POST /speech/tts`, the key in `x-api-key`,
    /// the voice, raw 24 kHz audio and only the audio asked for; tags are not
    /// spoken. The samples come out whole, in packets, the rest last.
    #[tokio::test]
    async fn gradium_speech_is_asked_as_documented_and_read_in_packets() {
        let samples: Vec<i16> = (0..1_500).map(|i| i as i16).collect();
        let (base, server) = serve_once(pcm_reply("", &samples)).await;
        let tts = gradium(&format!("{base}/api"));
        let packets = all(tts.speak("Hello [laughs] there.").await.unwrap())
            .await
            .unwrap();
        assert_eq!(
            packets.iter().map(Vec::len).collect::<Vec<_>>(),
            [960, 540],
            "whole packets of 40 ms, the rest last"
        );
        assert_eq!(packets.concat(), samples);
        let request = server.await.unwrap();
        let lower = request.to_lowercase();
        assert!(
            lower.starts_with("post /api/speech/tts http/1.1"),
            "{request}"
        );
        assert!(lower.contains("x-api-key: gd-key"), "{request}");
        assert!(!lower.contains("authorization"), "{request}");
        let body: serde_json::Value =
            serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(
            body,
            serde_json::json!({
                "text": "Hello  there.",
                "voice_id": "NoJdNY6JTz-VJLwz",
                "output_format": "pcm_24000",
                "only_audio": true,
            })
        );
    }

    /// HeyGen: one `POST /v3/models/audio/tts/stream`, the key in
    /// `X-Api-Key`, the voice, the paid model and raw PCM at 24 kHz as an
    /// `output_format` object; no language is sent. An odd byte between
    /// chunks is kept for the next.
    #[tokio::test]
    async fn heygen_speech_is_asked_as_documented_and_read_in_packets() {
        let samples: Vec<i16> = (0..1_100).map(|i| (i as i16).wrapping_mul(3)).collect();
        let (base, server) = serve_once(pcm_reply(
            "x-audio-sample-rate: 24000\r\nx-audio-channels: 1\r\n",
            &samples,
        ))
        .await;
        let packets = all(heygen(&base).speak("Hello there.").await.unwrap())
            .await
            .unwrap();
        assert_eq!(packets.concat(), samples);
        let request = server.await.unwrap();
        let lower = request.to_lowercase();
        assert!(
            lower.starts_with("post /v3/models/audio/tts/stream http/1.1"),
            "{request}"
        );
        assert!(lower.contains("x-api-key: hg-key"), "{request}");
        assert!(!lower.contains("authorization"), "{request}");
        let body: serde_json::Value =
            serde_json::from_str(request.split_once("\r\n\r\n").unwrap().1).unwrap();
        assert_eq!(
            body,
            serde_json::json!({
                "model": "heygen-voice-1",
                "voice_id": "83548de556df48ba8c09c42a57c51d85",
                "text": "Hello there.",
                "output_format": {"encoding": "pcm", "sample_rate_hertz": 24_000},
            })
        );
    }

    /// Audio HeyGen says is at another rate, or not mono, is refused before
    /// a sample is played, so it is never heard at the wrong speed; so is a
    /// JSON answer to an audio request. A 200 with no rate named is taken as
    /// the 24 kHz asked for.
    #[tokio::test]
    async fn audio_at_another_rate_or_a_json_answer_is_refused() {
        for (headers, kind) in [
            ("x-audio-sample-rate: 44100\r\n", "audio/pcm"),
            ("x-audio-channels: 2\r\n", "audio/pcm"),
            ("", "application/json"),
            ("", "text/event-stream"),
        ] {
            let mut reply = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: {kind}\r\n{headers}content-length: 4\r\nconnection: close\r\n\r\n"
            )
            .into_bytes();
            reply.extend([1, 0, 2, 0]);
            let (base, server) = serve_once(reply).await;
            assert_eq!(
                heygen(&base).speak("Hi.").await.err(),
                Some(Error::Protocol("speech audio format")),
                "{headers}{kind}"
            );
            server.await.unwrap();
        }
        let (base, server) = serve_once(pcm_reply("", &[7; 10])).await;
        let packets = all(heygen(&base).speak("Hi.").await.unwrap())
            .await
            .unwrap();
        assert_eq!(packets.concat(), [7; 10]);
        server.await.unwrap();
    }

    /// 401 and 403 reach the caller as statuses it reads as the key refused;
    /// 400 and 402 are plain statuses, a failure it asks again and then gives
    /// way on. A 429 is the service's limit (`a_limit_that_holds_is_limited`).
    #[tokio::test]
    async fn a_refusal_is_its_plain_status() {
        for status in [400u16, 401, 402, 403] {
            let reply = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: application/json\r\ncontent-length: 2\r\nconnection: close\r\n\r\n{{}}"
            );
            let (base, server) = serve_once(reply.into_bytes()).await;
            assert_eq!(
                gradium(&base).speak("Hi.").await.err(),
                Some(Error::Status(status)),
                "{status}"
            );
            server.await.unwrap();
        }
    }

    /// Nothing is asked of a service for a sentence that is only tags.
    #[tokio::test]
    async fn a_sentence_of_tags_alone_asks_nothing() {
        let tts = heygen("http://127.0.0.1:9");
        assert!(
            all(tts.speak("[sigh]").await.unwrap())
                .await
                .unwrap()
                .is_empty()
        );
    }
}
