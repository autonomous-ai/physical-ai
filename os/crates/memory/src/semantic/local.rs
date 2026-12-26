//! The local backend (#9388): a sentence-embedding model on the lamp
//! (all-MiniLM-L6-v2 class, English), its vectors in the Days database.
//!
//! `semantic_vectors` holds a kept thing's row id, the model's tag and its
//! vector, never its words or its person: whose it is is read from
//! `entries` by the row id at every find, so a moved row (`adopt`) is found
//! as its new owner's and nobody else's. Each vector row references its
//! entry `ON DELETE CASCADE`, so every removal of a kept thing (one item, a
//! person's, everything, the days kept running out, any later path) removes
//! its vector in the same transaction; a factory reset wipes the file both
//! live in.
use super::Semantic;
use crate::{
    days::{Error, Result},
    store::Person,
};
use rusqlite::{Connection, OptionalExtension, params, types::ValueRef};
use std::{
    io::{Read, Write},
    os::{
        fd::{AsFd, BorrowedFd},
        unix::net::UnixStream,
    },
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc::{Receiver, RecvTimeoutError, SyncSender, channel, sync_channel},
    },
};
use tract_onnx::prelude::*;

const TABLE: &str = "CREATE TABLE IF NOT EXISTS semantic_vectors (
    rid INTEGER PRIMARY KEY REFERENCES entries(rid) ON DELETE CASCADE,
    model TEXT NOT NULL,
    vector BLOB NOT NULL
);";

/// The model's file and its tokenizer's, in the directory
/// `PAI_MEMORY_SEMANTIC_MODEL` names.
pub const MODEL_FILE: &str = "model.onnx";
pub const TOKENIZER_FILE: &str = "tokenizer.json";

/// Tokens a line is cut to. A shorter one is run at its own length: a question
/// has some ten, and a person waits for it.
pub const TOKENS: usize = 128;

/// Turns a line into a vector. The model's own, or a test's.
pub type Embed = Box<dyn FnMut(&str) -> std::result::Result<Vec<f32>, String> + Send>;

/// Kept things waiting to be embedded off the write (#9388): a fuller
/// queue drops and counts, and the next find makes what was dropped.
// ponytail: one embedding thread; a query p90 was ~179 ms on a lamp (7 Dec).
pub const QUEUE: usize = 64;

/// The most rows without a vector one find queues for the embedding thread.
pub const FILL_PER_FIND: usize = 16;

/// A question's vector on its way; nothing comes when it couldn't be made.
type Asked = Receiver<std::result::Result<Computed, &'static str>>;

/// An unused early result counts once, even if dropped before its worker
/// finishes. Only a real lookup writes timings to the journal.
struct Computed {
    vector: Vec<f32>,
    model_us: u128,
    unused: Option<Arc<AtomicU64>>,
    used: bool,
}

impl Drop for Computed {
    fn drop(&mut self) {
        if !self.used
            && let Some(unused) = &self.unused
        {
            unused.fetch_add(1, Ordering::Relaxed);
        }
    }
}

struct Lookup {
    vector: Vec<f32>,
    model_us: u128,
    source: &'static str,
}

/// A kept thing's row id and its words, and its vector if it was made.
type Made = (i64, String, Option<Vec<f32>>);

/// Only a fingerprint and the way back from the local model. Never a
/// person, any recalled lines or a copy of the words once the model is done.
type Pending = Arc<Mutex<Option<Prepared>>>;

#[derive(Clone)]
struct Prepared {
    key: [u8; 32],
    // Only the store waits on this lock. The watcher can drop or replace
    // its handle while the store is using the old one.
    answer: Arc<Mutex<Answer>>,
}

struct Answer {
    from_model: Asked,
    ready: Option<Computed>,
}

impl Prepared {
    fn new(key: [u8; 32], from_model: Asked) -> Self {
        Self {
            key,
            answer: Arc::new(Mutex::new(Answer {
                from_model,
                ready: None,
            })),
        }
    }

    /// Called only by the store, never by the watcher. A worker which
    /// lost the race for the model leaves the normal begin path available.
    fn available(&self) -> bool {
        let Ok(mut answer) = self.answer.lock() else {
            return false;
        };
        if answer.ready.is_some() {
            return true;
        }
        match answer.from_model.try_recv() {
            Ok(Ok(made)) => {
                answer.ready = Some(made);
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            _ => false,
        }
    }

    fn vector(&self) -> Option<Lookup> {
        let mut answer = self.answer.lock().ok()?;
        if answer.ready.is_none() {
            answer.ready = answer.from_model.recv().ok()?.ok();
        }
        let made = answer.ready.as_mut()?;
        let source = if made.used {
            "repeat"
        } else if made.unused.is_some() {
            "early"
        } else {
            "asked"
        };
        let model_us = if made.used { 0 } else { made.model_us };
        made.used = true;
        Some(Lookup {
            vector: made.vector.clone(),
            model_us,
            source,
        })
    }
}

fn fingerprint(words: &str) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    Sha256::digest(words.as_bytes()).into()
}

/// The line watcher can offer the current words to an idle model. It
/// never waits for the model or queues partial lines behind other work.
pub struct Early {
    foreground: Arc<Mutex<Embed>>,
    embed: Arc<Mutex<Embed>>,
    asking: Arc<AtomicBool>,
    running: Arc<AtomicBool>,
    pending: Pending,
    unused: Arc<AtomicU64>,
}

impl std::fmt::Debug for Early {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Early")
    }
}

impl Early {
    pub(crate) fn clear(&self) {
        if let Ok(mut pending) = self.pending.lock() {
            *pending = None;
        }
    }

    pub(crate) fn heard(&self, line: &pai_msgs::HearingLine) {
        let Some(words) = line.said_aloud().filter(|_| !line.care && !line.harm) else {
            self.clear();
            return;
        };
        let Ok(mut pending) = self.pending.lock() else {
            return;
        };
        let key = fingerprint(words);
        if pending.as_ref().is_some_and(|prior| prior.key == key) {
            return;
        }
        *pending = None;
        // On closing, only keep a matching head start. The talk may
        // have already taken it during the pause.
        if line.r#final
            || self.foreground.try_lock().is_err()
            || self.asking.load(Ordering::Acquire)
            || self.running.swap(true, Ordering::AcqRel)
        {
            return;
        }
        let running = Lowered(self.running.clone());
        let unused = self.unused.clone();
        let (embed, asking, words) = (self.embed.clone(), self.asking.clone(), words.to_owned());
        let (done, answer) = sync_channel(1);
        let started = std::thread::Builder::new()
            .name("early-meaning".into())
            .spawn(move || {
                let Ok(mut model) = embed.try_lock() else {
                    return;
                };
                if asking.load(Ordering::Acquire) {
                    return;
                }
                let start = std::time::Instant::now();
                let result = model(&words).map_err(|_| "the words could not be embedded");
                let us = start.elapsed().as_micros();
                drop(model);
                drop(running);
                let _ = done.send(result.map(|vector| Computed {
                    vector,
                    model_us: us,
                    unused: Some(unused),
                    used: false,
                }));
            });
        if started.is_ok() {
            *pending = Some(Prepared::new(key, answer));
        }
    }
}

pub struct Local {
    /// Which model made a vector: one of another model is never compared,
    /// and is made again at the next find.
    model: String,
    /// Shared with the embedding thread; a find's question waits for it.
    embed: Arc<Mutex<Embed>>,
    /// A question is waiting for the model: the embedding thread starts no
    /// new line until it has had it, so it waits one line at most.
    asking: Arc<AtomicBool>,
    /// A [`Self::vector_within`] thread is running: a run of late embeds
    /// never piles up threads.
    within_running: Arc<AtomicBool>,
    /// To the embedding thread, bounded: `index` never waits on it.
    queue: SyncSender<(i64, String)>,
    /// Its vectors, written by the request's own thread ([`Self::settle`]).
    made: Receiver<Made>,
    /// Kept things dropped from a full queue since the start.
    dropped: u64,
    /// Rows queued and not yet back: a find never queues one twice.
    pending: std::collections::HashSet<i64>,
    /// Exchanges' `heard` are indexed and
    /// found too, not only kept things.
    exchanges: bool,
    /// With `exchanges`, vectors made and not yet written: a find reads
    /// them and the next keep or exchange writes them in its own
    /// transaction, so a find never commits (each commit is a full sync,
    /// and with exchanges a line is made every turn).
    held: Vec<Made>,
    /// A byte comes when the embedding thread has nothing left to do
    /// ([`Semantic::made`]).
    rested: Option<UnixStream>,
    /// Some lines had no vector at the last look ([`Semantic::idle`]), or one
    /// was dropped since.
    behind: bool,
    /// Lines the model failed on: a find tries one again, the backlog doesn't.
    failed: std::collections::HashSet<i64>,
    /// The question begun last and its vector on its way ([`Semantic::begin`]).
    begun: Option<Prepared>,
    early: Pending,
    unused: Arc<AtomicU64>,
    /// Separate entry to the same immutable model. A changed final question
    /// can start even if the model is finishing an obsolete prefix.
    early_embed: Arc<Mutex<Embed>>,
}

impl Local {
    pub fn new(model: impl Into<String>, embed: Embed) -> Self {
        Self::with_queue(model, embed, QUEUE)
    }

    /// [`Self::new`] with a queue of `capacity`.
    pub fn with_queue(model: impl Into<String>, embed: Embed, capacity: usize) -> Self {
        let embed = Arc::new(Mutex::new(embed));
        let (queue, waiting) = sync_channel::<(i64, String)>(capacity);
        let (done, made) = channel();
        let embedder = embed.clone();
        let asking = Arc::new(AtomicBool::new(false));
        let asked = asking.clone();
        // Neither end waits: a byte that finds no room says nothing new.
        let (rested, rests) = UnixStream::pair()
            .and_then(|(read, write)| {
                read.set_nonblocking(true)?;
                write.set_nonblocking(true)?;
                Ok((read, write))
            })
            .ok()
            .unzip();
        // Ends when `Local` (the queue's only sender) is dropped.
        std::thread::spawn(move || {
            let mut next = waiting.recv().ok();
            while let Some((rid, text)) = next {
                while asked.load(Ordering::Acquire) {
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                // A panicking embed skips its line, never ends this thread:
                // its row stays pending until settled, then a later find
                // queues it again, as one whose embedding failed.
                let vector = match embed_caught(&embedder, &text) {
                    Some(made) => made.ok(),
                    None => {
                        eprintln!("pai-memory: backlog embed panicked, item skipped");
                        None
                    }
                };
                if done.send((rid, text, vector)).is_err() {
                    return;
                }
                next = waiting.try_recv().ok().or_else(|| {
                    if let Some(mut rests) = rests.as_ref() {
                        let _ = rests.write(&[1]);
                    }
                    waiting.recv().ok()
                });
            }
        });
        Self {
            model: model.into(),
            early_embed: embed.clone(),
            embed,
            asking,
            within_running: Arc::new(AtomicBool::new(false)),
            queue,
            made,
            dropped: 0,
            pending: Default::default(),
            exchanges: false,
            held: Vec::new(),
            rested,
            behind: true,
            failed: Default::default(),
            begun: None,
            early: Pending::default(),
            unused: Arc::default(),
        }
    }

    /// With `on`, a person's exchanges are found by their `heard` too.
    pub fn with_exchanges(mut self, on: bool) -> Self {
        self.exchanges = on;
        self
    }

    /// Kept things dropped from a full queue since the start.
    pub fn dropped(&self) -> u64 {
        self.dropped
    }

    /// Writes the vectors the embedding thread made, each only while its
    /// row still holds the words it was made from: a row forgotten
    /// meanwhile, or its id taken again, gets none.
    pub(crate) fn settle(&mut self, db: &Connection) -> Result<()> {
        let mut made = std::mem::take(&mut self.held);
        made.extend(self.made.try_iter());
        if made.is_empty() {
            return Ok(());
        }
        // One write for them all: each commit is a sync on the lamp's
        // storage. A savepoint, so it also runs inside a keep's own
        // transaction.
        db.execute_batch("SAVEPOINT semantic_settle")?;
        let written = (|| -> Result<()> {
            for (rid, text, vector) in made {
                self.pending.remove(&rid);
                // One whose embedding failed is queued again by a later find.
                let Some(vector) = vector else {
                    self.failed.insert(rid);
                    continue;
                };
                self.failed.remove(&rid);
                let blob: Vec<u8> = vector.iter().flat_map(|x| x.to_le_bytes()).collect();
                db.execute(
                    "INSERT OR REPLACE INTO semantic_vectors(rid,model,vector) SELECT ?1,?2,?3 WHERE EXISTS(SELECT 1 FROM entries WHERE rid=?1 AND (text=?4 OR (kind='exchange' AND heard=?4)))",
                    params![rid, self.model, blob, text],
                )?;
            }
            Ok(())
        })();
        if written.is_err() {
            let _ = db.execute_batch("ROLLBACK TO semantic_settle");
        }
        db.execute_batch("RELEASE semantic_settle")?;
        written
    }

    /// What the embedding thread made, held for the next write; one whose
    /// embedding failed is queued again by a later find.
    fn hold(&mut self) {
        for made in self.made.try_iter() {
            if made.2.is_some() {
                self.held.push(made);
            } else {
                self.pending.remove(&made.0);
                self.failed.insert(made.0);
            }
        }
    }

    /// The model in `dir`, refused unless both files have their pinned
    /// SHA-256.
    pub fn open(
        dir: &Path,
        model_sha256: &str,
        tokenizer_sha256: &str,
    ) -> std::result::Result<Self, String> {
        let model = Model::open(dir, model_sha256, tokenizer_sha256)?;
        Ok(Self::with_shared_model(
            model_sha256.get(..16).unwrap_or(model_sha256),
            move |text| model.embed(text),
        ))
    }

    /// One model and tokenizer, independent runs. At most one speculative
    /// run, and never a backlog of them. The foreground never waits on it
    /// unless the query matches.
    fn with_shared_model(
        name: &str,
        embed: impl Fn(&str) -> std::result::Result<Vec<f32>, String> + Send + Sync + 'static,
    ) -> Self {
        let early = Arc::new(embed);
        let real = early.clone();
        let mut local = Self::new(name, Box::new(move |text| real(text)));
        local.early_embed = Arc::new(Mutex::new(Box::new(move |text| early(text))));
        local
    }

    /// A find's question, before any line the embedding thread has queued.
    /// One begun already ([`Semantic::begin`]) is waited for, not made twice.
    fn vector(&mut self, text: &str) -> Result<Vec<f32>> {
        Ok(self.lookup(text)?.vector)
    }

    fn lookup(&mut self, text: &str) -> Result<Lookup> {
        if let Some(begun) = self.begun.take_if(|begun| begun.key == fingerprint(text))
            && let Some(vector) = begun.vector()
        {
            return Ok(vector);
        }
        self.asking.store(true, Ordering::Release);
        let _asking = Lowered(self.asking.clone());
        // On the server's own thread: a panic here would end pai-memory.
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut model = lock_model(&self.embed);
            let started = std::time::Instant::now();
            model(text).ok().map(|vector| Lookup {
                vector,
                model_us: started.elapsed().as_micros(),
                source: "direct",
            })
        }))
        .ok()
        .flatten()
        .ok_or_else(|| Error::new("semantic", "the words could not be embedded"))
    }

    /// [`Self::vector`] waited on at most `within` (a turn's hits): the
    /// question is embedded on its own thread, none when it is not done by
    /// then. One such thread at a time: while a cut one still runs, none
    /// is started and the answer is none at once, as a cut.
    /// ponytail: a cut one runs on to its end holding the model, so the
    /// next full find waits for it; a way to stop tract mid-run if that
    /// wait shows on a lamp.
    fn vector_within(
        &mut self,
        text: &str,
        within: std::time::Duration,
    ) -> Result<Option<Vec<f32>>> {
        let Some(vector) = self.start(text) else {
            return Ok(None);
        };
        match vector.recv_timeout(within) {
            Ok(vector) => vector
                .map(|mut made| Some(std::mem::take(&mut made.vector)))
                .map_err(|why| Error::new("semantic", why)),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => Err(Error::new("semantic", "the model is gone")),
        }
    }

    /// The question's vector, made on its own thread; none while one asked
    /// before still has the model.
    fn start(&mut self, text: &str) -> Option<Asked> {
        if self.within_running.swap(true, Ordering::AcqRel) {
            eprintln!("pai-memory: hits meaning embed busy, none started");
            return None;
        }
        let (embed, text) = (self.embed.clone(), text.to_owned());
        self.asking.store(true, Ordering::Release);
        // Owned by the thread, so both are let go when its embed ends or
        // panics (#9771, RL): a stuck `asking` would stall the embedding
        // thread's backlog, a stuck `within_running` every later cut find.
        let lowered = (
            Lowered(self.asking.clone()),
            Lowered(self.within_running.clone()),
        );
        let (done, vector) = sync_channel(1);
        std::thread::spawn(move || {
            let mut model = lock_model(&embed);
            let start = std::time::Instant::now();
            let vector = model(&text).map_err(|_| "the words could not be embedded");
            let us = start.elapsed().as_micros();
            drop(model);
            drop(lowered);
            let _ = done.send(vector.map(|vector| Computed {
                vector,
                model_us: us,
                unused: None,
                used: false,
            }));
        });
        Some(vector)
    }

    /// `rid` for the embedding thread, never waited on: a full queue drops
    /// it, counted. False when dropped.
    fn enqueue(&mut self, rid: i64, text: &str) -> bool {
        if self.pending.contains(&rid) {
            return true;
        }
        if self.queue.try_send((rid, text.to_owned())).is_ok() {
            self.pending.insert(rid);
            return true;
        }
        self.dropped += 1;
        self.behind = true;
        if self.dropped.is_power_of_two() {
            eprintln!(
                "pai-memory: semantic index queue full: {} dropped, queued again by a later find",
                self.dropped
            );
        }
        false
    }
}

impl Semantic for Local {
    fn name(&self) -> &'static str {
        "local"
    }

    fn open(&mut self, db: &Connection) -> Result<()> {
        db.execute_batch(TABLE)?;
        Ok(())
    }

    /// Queued for the embedding thread, never embedded here: a keep is
    /// never held by the model. A full queue drops it, counted; the next
    /// find makes it.
    fn index(&mut self, db: &Connection, person: &Person, id: u64, text: &str) -> Result<()> {
        self.settle(db)?;
        let rid: Option<i64> = db
            .query_row(
                "SELECT rid FROM entries WHERE person=?1 AND id=?2 AND (kind='kept' OR (?3 AND kind='exchange'))",
                params![person.as_str(), id, self.exchanges],
                |r| r.get(0),
            )
            .optional()?;
        let Some(rid) = rid else {
            return Ok(());
        };
        self.enqueue(rid, text);
        Ok(())
    }

    /// Nothing left to do: the vectors went with their entries, by the
    /// cascade, in the transaction that removed them.
    fn forget(&mut self, _: &Connection, _: &Person, _: &[u64]) -> Result<()> {
        Ok(())
    }

    fn find(
        &mut self,
        db: &Connection,
        person: &Person,
        query: &str,
        k: usize,
        exchanges: bool,
    ) -> Result<Vec<(u64, f32)>> {
        Ok(self
            .found(db, person, query, k, exchanges, None)?
            .unwrap_or_default())
    }

    fn find_within(
        &mut self,
        db: &Connection,
        person: &Person,
        query: &str,
        k: usize,
        exchanges: bool,
        within: std::time::Duration,
    ) -> Result<Option<Vec<(u64, f32)>>> {
        self.found(db, person, query, k, exchanges, Some(within))
    }

    fn find_in(
        &mut self,
        db: &Connection,
        scopes: &[&Person],
        query: &str,
        days: Option<(&str, &str)>,
        k: usize,
    ) -> Result<Vec<Vec<(u64, f32)>>> {
        let started = std::time::Instant::now();
        let lookup = self.lookup(query)?;
        let wait = started.elapsed().as_micros();
        let scan = std::time::Instant::now();
        let found = (scopes.iter())
            .map(|scope| self.closest(db, scope, &lookup.vector, days, k, true))
            .collect();
        eprintln!(
            "pai-memory: local recall source={} model_us={} vector_wait_us={wait} scan_us={} unused={}",
            lookup.source,
            lookup.model_us,
            scan.elapsed().as_micros(),
            self.unused.swap(0, Ordering::Relaxed)
        );
        found
    }

    fn begin(&mut self, query: &str) {
        let key = fingerprint(query);
        if self.begun.as_ref().is_some_and(|begun| begun.key == key) {
            return;
        }
        // An unchanged pause may be asked for again on the final reading.
        // Keep only that local vector, never a search result or a person.
        let early = self.early.lock().ok().and_then(|mut pending| {
            pending.take_if(|prior| prior.key != key || !prior.available());
            pending.clone()
        });
        self.begun = early.or_else(|| self.start(query).map(|rx| Prepared::new(key, rx)));
    }

    fn early(&self) -> Option<Early> {
        Some(Early {
            foreground: self.embed.clone(),
            embed: self.early_embed.clone(),
            asking: self.asking.clone(),
            running: Arc::new(AtomicBool::new(false)),
            pending: self.early.clone(),
            unused: self.unused.clone(),
        })
    }

    fn made(&self) -> Option<BorrowedFd<'_>> {
        self.rested.as_ref().map(AsFd::as_fd)
    }

    /// While lines are missing, what was made is written and the queue filled
    /// again. With none missing, the line of a turn stays held, as ever.
    fn idle(&mut self, db: &Connection, scopes: &[Person]) -> Result<()> {
        if let Some(mut rested) = self.rested.take() {
            let mut bytes = [0; 64];
            let read = loop {
                match rested.read(&mut bytes) {
                    Ok(read) if read == bytes.len() => {}
                    read => break read,
                }
            };
            // At its end the embedding thread is gone, and nothing more comes.
            if !matches!(read, Ok(0)) {
                self.rested = Some(rested);
            }
        }
        if !self.behind {
            return Ok(());
        }
        self.settle(db)?;
        // Those on their way are written at a later look, not left for the next line said.
        self.behind = !self.pending.is_empty();
        for scope in scopes {
            let room = QUEUE.saturating_sub(self.pending.len());
            if room == 0 {
                self.behind = true;
                break;
            }
            for (rid, text) in self.missing(db, scope, room, false)? {
                self.behind = true;
                self.enqueue(rid, &text);
            }
        }
        Ok(())
    }
}

impl Local {
    /// `person`'s newest lines without a vector of this model, at most
    /// `most`, but for those on their way and, unless `failed` too, those the
    /// model failed on.
    fn missing(
        &self,
        db: &Connection,
        person: &Person,
        most: usize,
        failed: bool,
    ) -> Result<Vec<(i64, String)>> {
        let mut rows = db.prepare("SELECT e.rid,CASE WHEN e.kind='kept' THEN e.text ELSE e.heard END FROM entries e WHERE e.person=?1 AND (e.kind='kept' OR (?3 AND e.kind='exchange' AND e.heard!='')) AND e.active=1 AND NOT EXISTS (SELECT 1 FROM semantic_vectors v WHERE v.rid=e.rid AND v.model=?2) ORDER BY e.rid DESC")?;
        let mut missing = Vec::new();
        for row in rows.query_map(params![person.as_str(), self.model, self.exchanges], |r| {
            Ok((r.get::<_, i64>(0)?, r.get(1)?))
        })? {
            let row = row?;
            if missing.len() == most {
                break;
            }
            if !self.pending.contains(&row.0) && (failed || !self.failed.contains(&row.0)) {
                missing.push(row);
            }
        }
        Ok(missing)
    }

    /// [`Semantic::find`]; with `within`, none when the question's vector
    /// is not made by then ([`Self::vector_within`]).
    fn found(
        &mut self,
        db: &Connection,
        person: &Person,
        query: &str,
        k: usize,
        exchanges: bool,
        within: Option<std::time::Duration>,
    ) -> Result<Option<Vec<(u64, f32)>>> {
        let asked = match within {
            None => self.vector(query)?,
            Some(within) => match self.vector_within(query, within)? {
                Some(asked) => asked,
                None => {
                    self.take_made(db)?;
                    let missing = self.missing(db, person, FILL_PER_FIND, true)?;
                    self.fill(&missing);
                    return Ok(None);
                }
            },
        };
        self.closest(db, person, &asked, None, k, exchanges)
            .map(Some)
    }

    /// What was made since the last find.
    fn take_made(&mut self, db: &Connection) -> Result<()> {
        if self.exchanges {
            self.hold();
            Ok(())
        } else {
            self.settle(db)
        }
    }

    /// What has no vector of this model yet: kept before the switch was on,
    /// moved to this person, dropped from a full queue or still in it, or
    /// one whose embedding failed. Never embedded here: at most
    /// [`FILL_PER_FIND`] are queued for the embedding thread, and this find
    /// answers from the vectors there are (a backlog of 200 at ~179 ms each
    /// on a lamp, 7 Dec, would hold memory half a minute).
    fn fill(&mut self, missing: &[(i64, String)]) {
        if missing.is_empty() {
            return;
        }
        let queued = (missing.iter())
            .filter(|(rid, text)| self.enqueue(*rid, text))
            .count();
        // Counts only, never a line's words.
        eprintln!(
            "pai-memory: semantic_missing queued={queued} pending={}",
            self.pending.len()
        );
    }

    /// `person`'s lines closest to `asked`, a question's vector, of the `days`
    /// from the first to the last when there are any. Every line of
    /// theirs is read once, and what has no vector yet is found on the way:
    /// a person waits for this in every answer.
    fn closest(
        &mut self,
        db: &Connection,
        person: &Person,
        asked: &[f32],
        days: Option<(&str, &str)>,
        k: usize,
        exchanges: bool,
    ) -> Result<Vec<(u64, f32)>> {
        self.take_made(db)?;
        let asked = Question::new(asked);
        // ponytail: every vector of one scope compared, none left out: a
        // lamp's year is some ten thousand lines. An ANN index only if a
        // scope ever holds far more.
        let mut found = Vec::new();
        let mut missing = Vec::new();
        let mut lines = db.prepare_cached("SELECT e.rid,e.id,e.kind='kept',v.vector,v.vector IS NULL AND (e.kind='kept' OR e.heard!='') FROM entries e LEFT JOIN semantic_vectors v ON v.rid=e.rid AND v.model=?2 WHERE e.person=?1 AND (e.kind='kept' OR (?3 AND e.kind='exchange')) AND e.active=1 AND (?4 IS NULL OR e.day BETWEEN ?4 AND ?5)")?;
        let (first, last) = days.unzip();
        let mut lines = lines.query(params![
            person.as_str(),
            self.model,
            self.exchanges,
            first,
            last
        ])?;
        while let Some(line) = lines.next()? {
            if let ValueRef::Blob(vector) = line.get_ref(3)? {
                // Exchanges are compared only when asked for.
                if exchanges || line.get(2)? {
                    found.push((line.get(1)?, asked.cosine(vector)));
                }
            } else if line.get(4)? {
                let rid: i64 = line.get(0)?;
                if !self.pending.contains(&rid) {
                    missing.push(rid);
                }
            }
        }
        // ponytail: one lookup per held vector, a turn's line or a find's
        // fill (at most QUEUE) until the next write.
        let exchanges = self.exchanges && exchanges;
        let mut held = db.prepare_cached("SELECT id FROM entries WHERE rid=?1 AND person=?2 AND active=1 AND (kind='kept' OR (?4 AND kind='exchange')) AND (text=?3 OR (kind='exchange' AND heard=?3)) AND (?5 IS NULL OR day BETWEEN ?5 AND ?6)")?;
        for (rid, text, vector) in &self.held {
            if let (Some(vector), Some(id)) = (
                vector,
                held.query_row(
                    params![rid, person.as_str(), text, exchanges, first, last],
                    |r| r.get::<_, u64>(0),
                )
                .optional()?,
            ) {
                found.push((id, asked.cosine(&bytes_of(vector))));
            }
        }
        // The newest first, as [`Self::missing`] has them.
        missing.sort_unstable_by(|a, b| b.cmp(a));
        missing.truncate(FILL_PER_FIND);
        let mut words = db.prepare_cached(
            "SELECT CASE WHEN kind='kept' THEN text ELSE heard END FROM entries WHERE rid=?1",
        )?;
        let missing: Vec<(i64, String)> = (missing.into_iter())
            .map(|rid| Ok((rid, words.query_row([rid], |r| r.get(0))?)))
            .collect::<Result<_>>()?;
        self.fill(&missing);
        found.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        found.truncate(k);
        Ok(found)
    }
}

/// A question's vector and its length, measured once.
struct Question<'a> {
    vector: &'a [f32],
    length: f32,
}

impl<'a> Question<'a> {
    fn new(vector: &'a [f32]) -> Self {
        let length = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
        Self { vector, length }
    }

    /// Its cosine with a stored vector, read where it lies. Summed side by
    /// side, as a processor adds several at once only when told that their
    /// order doesn't matter.
    fn cosine(&self, stored: &[u8]) -> f32 {
        const ABREAST: usize = 8;
        let (stored, rest) = stored.as_chunks::<4>();
        if stored.len() != self.vector.len() || !rest.is_empty() {
            return 0.0;
        }
        let (mut dots, mut squares) = ([0f32; ABREAST], [0f32; ABREAST]);
        for (ours, theirs) in (self.vector.chunks(ABREAST)).zip(stored.chunks(ABREAST)) {
            for (at, (x, y)) in ours.iter().zip(theirs).enumerate() {
                let y = f32::from_le_bytes(*y);
                dots[at] += x * y;
                squares[at] += y * y;
            }
        }
        let both = self.length * squares.iter().sum::<f32>().sqrt();
        if both == 0.0 {
            0.0
        } else {
            dots.iter().sum::<f32>() / both
        }
    }
}

/// Lowers its flag when dropped, on a panic too.
struct Lowered(Arc<AtomicBool>);

impl Drop for Lowered {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// The model, also after an embed panicked holding it: the panic poisons
/// the lock, and refusing it then would end the embedding thread and fail
/// every later find. An embed keeps no state a panic can leave half-done.
fn lock_model(embed: &Mutex<Embed>) -> std::sync::MutexGuard<'_, Embed> {
    embed
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// One embed on a thread that must outlive it; none when it panicked.
fn embed_caught(embed: &Mutex<Embed>, text: &str) -> Option<std::result::Result<Vec<f32>, String>> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (lock_model(embed))(text))).ok()
}

/// A vector as it is stored.
fn bytes_of(vector: &[f32]) -> Vec<u8> {
    vector.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// The on-lamp model: a BERT-style sentence encoder in ONNX, run by tract,
/// with its Hugging Face tokenizer. A line's vector is the mean of its
/// tokens' last hidden states (or the model's own pooled output, when it
/// gives one), unit length.
pub struct Model {
    plan: Arc<TypedRunnableModel>,
    /// The model's inputs by name, in order: `input_ids`,
    /// `attention_mask`, `token_type_ids`, as the export has them.
    inputs: Vec<String>,
    tokenizer: tokenizers::Tokenizer,
}

/// Whether `bytes` have the SHA-256 `expected` (lower-case hex), as the
/// other model crates check theirs.
fn has_sha256(bytes: &[u8], expected: &str, whose: &str) -> std::result::Result<(), String> {
    use sha2::{Digest, Sha256};
    let digest: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if digest == expected {
        Ok(())
    } else {
        Err(format!(
            "{whose}: SHA-256 {digest}, not the pinned {expected}"
        ))
    }
}

impl Model {
    /// `dir`'s [`MODEL_FILE`] and [`TOKENIZER_FILE`], each refused unless
    /// it has its pinned SHA-256, and run from the bytes that were hashed.
    pub fn open(
        dir: &Path,
        model_sha256: &str,
        tokenizer_sha256: &str,
    ) -> std::result::Result<Self, String> {
        let read = |name: &str| {
            let path = dir.join(name);
            std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
        };
        let bytes = read(MODEL_FILE)?;
        has_sha256(&bytes, model_sha256, MODEL_FILE)?;
        let words = read(TOKENIZER_FILE)?;
        has_sha256(&words, tokenizer_sha256, TOKENIZER_FILE)?;
        let tokenizer = tokenizers::Tokenizer::from_bytes(&words)
            .map_err(|error| format!("{TOKENIZER_FILE}: {error}"))?;
        let said = |error: TractError| format!("{MODEL_FILE}: {error}");
        let mut model = tract_onnx::onnx()
            .with_ignore_output_shapes(true)
            .model_for_read(&mut &bytes[..])
            .map_err(said)?;
        let inputs: Vec<String> = model
            .input_outlets()
            .map_err(said)?
            .iter()
            .map(|outlet| model.node(outlet.node).name.clone())
            .collect();
        // One plan for a line of any length.
        let shape = [1.to_dim(), model.symbols.sym("tokens").to_dim()];
        for input in 0..inputs.len() {
            model
                .set_input_fact(input, i64::fact(&shape).into())
                .map_err(said)?;
        }
        let plan = model
            .into_optimized()
            .map_err(said)?
            .into_runnable()
            .map_err(said)?;
        let this = Self {
            plan,
            inputs,
            tokenizer,
        };
        // A model that gives no vector is refused at the start, not at the
        // first kept thing.
        this.embed("ready")?;
        Ok(this)
    }

    /// `text`'s vector, unit length.
    pub fn embed(&self, text: &str) -> std::result::Result<Vec<f32>, String> {
        let encoding = self
            .tokenizer
            .encode(text, true)
            .map_err(|error| format!("{TOKENIZER_FILE}: {error}"))?;
        // Its own tokens, without those the tokenizer pads it with: the mask
        // keeps them out of the vector, so they only cost time.
        let ids: Vec<i64> = (encoding.get_ids().iter())
            .zip(encoding.get_attention_mask())
            .filter(|(_, on)| **on == 1)
            .map(|(id, _)| i64::from(*id))
            .take(TOKENS)
            .collect();
        let (mask, types) = (vec![1i64; ids.len()], vec![0i64; ids.len()]);
        let said = |error: TractError| format!("{MODEL_FILE}: {error}");
        let shape = [1, ids.len()];
        let inputs: TVec<TValue> = self
            .inputs
            .iter()
            .map(|name| {
                let values = match name.as_str() {
                    "attention_mask" => &mask,
                    "token_type_ids" => &types,
                    _ => &ids,
                };
                Tensor::from_shape(&shape, &values[..]).map(TValue::from)
            })
            .collect::<TractResult<_>>()
            .map_err(said)?;
        let output = self.plan.run(inputs).map_err(said)?;
        let first = output
            .first()
            .ok_or_else(|| format!("{MODEL_FILE}: no output"))?;
        let view = first.to_plain_array_view::<f32>().map_err(said)?;
        let mut vector = match view.shape() {
            // Hidden states, [1, tokens, width]: their mean, which its length
            // below makes of their sum.
            [1, tokens, width] if *tokens == ids.len() => {
                let mut sum = vec![0f32; *width];
                for row in (view.as_slice().unwrap_or_default()).chunks_exact(*width) {
                    sum.iter_mut().zip(row).for_each(|(s, x)| *s += x);
                }
                sum
            }
            // Already pooled, [1, width].
            [1, _] => view.iter().copied().collect(),
            _ => return Err(format!("{MODEL_FILE}: an output of an unknown shape")),
        };
        let norm = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
        if !norm.is_finite() || norm == 0.0 {
            return Err(format!("{MODEL_FILE}: an empty vector"));
        }
        vector.iter_mut().for_each(|x| *x /= norm);
        Ok(vector)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    /// Hang guards only: a working build passes these waits in ms.
    const HANG: Duration = Duration::from_secs(10);

    /// Waits until `done` holds, failing instead of hanging.
    fn wait_for(what: &str, done: impl Fn() -> bool) {
        let until = Instant::now() + HANG;
        while !done() {
            assert!(Instant::now() < until, "never: {what}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn partial(words: &str) -> pai_msgs::HearingLine {
        serde_json::from_value(serde_json::json!({
            "line":"test","start_us":1,"final":false,"called":{"open":false},"words":words
        }))
        .unwrap()
    }

    #[test]
    fn early_meaning_is_made_once_for_identical_pause_and_final_words() {
        let (began, started) = channel();
        let (release, held) = channel();
        let mut local = Local::new(
            "test",
            Box::new(move |words| {
                began.send(words.to_owned()).unwrap();
                held.recv_timeout(HANG).unwrap();
                Ok(vec![1.0])
            }),
        );
        let early = local.early().unwrap();
        let mut line = partial("where are the keys");
        early.heard(&line);
        assert_eq!(
            started.recv_timeout(HANG).unwrap(),
            line.words.as_deref().unwrap()
        );
        early.heard(&line);
        line.r#final = true;
        early.heard(&line);
        local.begin(line.words.as_deref().unwrap());
        assert!(early.pending.lock().unwrap().is_some());
        release.send(()).unwrap();
        assert_eq!(local.vector(line.words.as_deref().unwrap()).unwrap(), [1.0]);
        local.begin(line.words.as_deref().unwrap());
        assert_eq!(local.vector(line.words.as_deref().unwrap()).unwrap(), [1.0]);
        assert!(started.try_recv().is_err());
    }

    #[test]
    fn early_meaning_does_not_queue_prefixes_or_answer_with_old_words() {
        let (began, started) = channel();
        let (release, held) = channel();
        let held = Mutex::new(held);
        let mut local = Local::with_shared_model("test", move |words| {
            began.send(words.to_owned()).unwrap();
            if words == "one" {
                held.lock().unwrap().recv_timeout(HANG).unwrap();
            }
            Ok(vec![words.len() as f32])
        });
        let early = local.early().unwrap();
        early.heard(&partial("one"));
        assert_eq!(started.recv_timeout(HANG).unwrap(), "one");
        for s in ["one two", "one two three"] {
            early.heard(&partial(s));
        }
        let query = "one two three four";
        local.begin(query);
        assert_eq!(local.vector(query).unwrap(), [query.len() as f32]);
        assert_eq!(started.recv_timeout(HANG).unwrap(), query);
        assert!(started.try_recv().is_err());
        release.send(()).unwrap();
        wait_for("old prefix released", || {
            !early.running.load(Ordering::Acquire)
        });
        early.heard(&partial("five"));
        assert_eq!(started.recv_timeout(HANG).unwrap(), "five");
        local.begin("six");
        assert_eq!(local.vector("six").unwrap(), [3.0]);
        assert_eq!(started.recv_timeout(HANG).unwrap(), "six");
    }

    #[test]
    fn early_meaning_clears_on_care_mute_forget_and_expiry() {
        let local = Local::new("test", Box::new(|_| Ok(vec![1.0])));
        let mut kept = crate::ahead::Kept::default();
        kept.early = local.early();
        for reason in ["care", "mute", "forget", "expiry"] {
            kept.open("test", None, 1);
            let early = kept.early.as_ref().unwrap();
            let mut line = partial("question");
            early.heard(&line);
            wait_for("question done", || !early.running.load(Ordering::Acquire));
            assert!(local.early.lock().unwrap().is_some());
            match reason {
                "care" => {
                    line.care = true;
                    early.heard(&line);
                }
                "mute" => {
                    line.words = None;
                    early.heard(&line);
                }
                "forget" => kept.forget(),
                _ => assert!(kept.expire(1 + crate::ahead::KEPT_FOR_US)),
            }
            assert!(local.early.lock().unwrap().is_none());
        }
    }

    #[test]
    fn early_meaning_counts_only_unused_results_and_retries_a_failed_offer() {
        let mut local = Local::new("test", Box::new(|s| Ok(vec![s.len() as f32])));
        let early = local.early().unwrap();
        early.heard(&partial("old"));
        wait_for("done", || !early.running.load(Ordering::Acquire));
        early.heard(&partial("new"));
        wait_for("old dropped", || local.unused.load(Ordering::Relaxed) == 1);
        local.begin("new");
        assert_eq!(local.lookup("new").unwrap().source, "early");
        local.begin("new");
        assert_eq!(local.lookup("new").unwrap().source, "repeat");
        early.clear();
        assert_eq!(local.unused.load(Ordering::Relaxed), 1);
        let (failed, rx) = sync_channel(1);
        drop(failed);
        *early.pending.lock().unwrap() = Some(Prepared::new(fingerprint("again"), rx));
        local.begin("again");
        assert_eq!(local.lookup("again").unwrap().source, "asked");
        assert_eq!(local.unused.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn early_meaning_gives_way_to_a_busy_model() {
        let mut local = Local::new("test", Box::new(|s| Ok(vec![s.len() as f32])));
        let early = local.early().unwrap();
        let held = lock_model(&local.embed);
        early.heard(&partial("waiting"));
        wait_for("speculation yielded", || {
            !early.running.load(Ordering::Acquire)
        });
        drop(held);
        local.begin("waiting");
        assert_eq!(local.vector("waiting").unwrap(), [7.0]);
    }

    /// A find's question goes ahead of the queued fill (#9388), by order
    /// alone: with fill line 1 held in the model and line 2 queued,
    /// `vector` raises `asking` before it waits for the model, and once
    /// line 1 ends the question runs before line 2 starts.
    /// A question's likeness to a stored vector is their cosine, however many numbers they have.
    #[test]
    fn the_likeness_is_the_cosine_at_any_width() {
        for width in [1usize, 7, 8, 64, 383, 384] {
            let of = |seed: usize| -> Vec<f32> {
                (0..width)
                    .map(|n| ((n * seed + seed) % 13) as f32 - 6.5)
                    .collect()
            };
            let (a, b) = (of(5), of(11));
            let sum = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(x, y)| x * y).sum::<f32>();
            let is = sum(&a, &b) / (sum(&a, &a).sqrt() * sum(&b, &b).sqrt());
            let told = Question::new(&a).cosine(&bytes_of(&b));
            assert!((told - is).abs() < 1e-5, "{width}: {told} {is}");
            // Another model's width, half a number, or nothing at all is like nothing.
            let stored = bytes_of(&b);
            assert_eq!(Question::new(&a).cosine(&stored[..stored.len() - 4]), 0.0);
            assert_eq!(Question::new(&a).cosine(&stored[..stored.len() - 1]), 0.0);
            assert_eq!(Question::new(&a).cosine(&bytes_of(&vec![0.0; width])), 0.0);
        }
    }

    #[test]
    fn a_question_starts_before_the_next_queued_line() {
        let started: Arc<Mutex<Vec<String>>> = Default::default();
        let log = started.clone();
        let (gate, held) = channel::<()>();
        let mut local = Local::new(
            "fake",
            Box::new(move |text: &str| {
                log.lock().unwrap().push(text.to_owned());
                if text != "question" {
                    // Fill lines wait for the gate; dropping it opens it.
                    let _ = held.recv();
                }
                Ok(vec![1.0])
            }),
        );
        assert!(local.enqueue(1, "line 1"));
        assert!(local.enqueue(2, "line 2"));
        let order = || started.lock().unwrap().clone();
        wait_for("line 1 started", || order() == ["line 1"]);
        let asking = local.asking.clone();
        // Not scoped: a broken build may never return from `vector`, and
        // the test must fail rather than wait for it. The question's thread
        // hands `local` back with its answer, never drops it: dropped, its
        // `made` receiver goes, and an embedding thread that had not yet
        // sent line 1's vector when the question ended would end there,
        // never starting line 2 (#9674: "never: all three started", 7 runs
        // on 10 Dec, 4 on 9-11 Dec's ARM64).
        let (asked, answered) = channel();
        std::thread::spawn(move || {
            let ok = local.vector("question").is_ok();
            let _ = asked.send((ok, local));
        });
        wait_for("the question raised asking", || {
            asking.load(Ordering::Acquire)
        });
        drop(gate);
        wait_for("all three started", || order().len() == 3);
        assert_eq!(order(), ["line 1", "question", "line 2"]);
        let (ok, _local) = answered.recv_timeout(HANG).unwrap();
        assert!(ok);
    }

    /// While `asking` is set the embedding thread starts no queued line,
    /// and it starts the line once the flag is cleared. This covers the
    /// embedding thread's wait. In the test above, the lock may go to the
    /// question even without the wait. A working build never starts the
    /// line in the 300 ms window, so load cannot fail this test. A build
    /// without the wait starts it within microseconds, and only a thread
    /// stalled for 300 ms could hide that.
    #[test]
    fn a_queued_line_waits_while_a_question_is_asking() {
        let (started, starts) = channel();
        let mut local = Local::new(
            "fake",
            Box::new(move |text: &str| {
                let _ = started.send(text.to_owned());
                Ok(vec![1.0])
            }),
        );
        local.asking.store(true, Ordering::Release);
        assert!(local.enqueue(1, "kept thing"));
        assert!(
            starts.recv_timeout(Duration::from_millis(300)).is_err(),
            "a line started while a question was asking"
        );
        local.asking.store(false, Ordering::Release);
        assert_eq!(starts.recv_timeout(HANG).unwrap(), "kept thing");
    }
}
