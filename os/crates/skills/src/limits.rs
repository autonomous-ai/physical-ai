//! One bounded background client for the output ceilings of the lamp's night and of skills that declare some.
//! The volume's service (`volume/call`) is the durable authority. Its accepted snapshot is read after a
//! restart, so exact tokens are removed and a timed restriction is never
//! confused with a previous person's mixer setting.
use crate::{
    Skill,
    daily::{Moment, Window},
    facts,
    routine::Limits,
};
use pai_ipc::{
    private_call,
    volume_call::{SERVER, TYPE, VOLUME_CALL},
};
use pai_local_time::{LocalTime, QuietWindow, UNSET_NIGHT};
use pai_msgs::{LightShow, OutputCap, ScheduleDue};
use serde_json::{Value, json};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, mpsc},
    time::{Duration, Instant, SystemTime},
};

/// The name this program's calls go under.
const SOURCE: &str = "skills";
const MOST: usize = 8;
const INTERVAL: Duration = Duration::from_secs(1);
const TIMEOUT: Duration = Duration::from_secs(3);
/// The skill that had the night until contract 0.534. Somebody who turned it off has none until they set one.
pub const ITS_SKILL: &str = "bedtime-morning";
/// Two fifths of the day's 30 (`pai-light.service`).
const NIGHT_LIGHT: u16 = 12;
const NIGHT_VOLUME: u8 = 35;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Definition {
    source: String,
    limits: Limits,
    // Captured with the accepted definition; checked again at caps_put.
    output_limits: bool,
}
type Definitions = Vec<Definition>;

#[derive(Default)]
struct Latest {
    generation: Arc<()>,
    pending: Option<Definitions>,
    /// Somebody turned [`ITS_SKILL`] off.
    no_night: bool,
}

/// The lamp's own limits, for as long as `night` is.
fn of_the_night(night: QuietWindow) -> io::Result<Definition> {
    Ok(Definition {
        source: OutputCap::NIGHT.into(),
        limits: Limits {
            during: Window::parse(&night.from_hhmm(), &night.to_hhmm())?,
            light_channel_max: Some(NIGHT_LIGHT),
            volume_raw_max: Some(NIGHT_VOLUME),
        },
        output_limits: true,
    })
}

struct Batch {
    definitions: Definitions,
    no_night: bool,
    fence: Fence,
}

impl Batch {
    /// When the light and the voice are low, by what the owner `set`.
    fn night(&self, set: Option<Option<QuietWindow>>) -> Option<QuietWindow> {
        set.unwrap_or_else(|| (!self.no_night).then_some(UNSET_NIGHT))
    }
}

struct Fence {
    shared: Arc<Mutex<Latest>>,
    generation: Arc<()>,
}

impl Fence {
    fn acquire(&self) -> io::Result<MutexGuard<'_, Latest>> {
        let latest = self
            .shared
            .lock()
            .map_err(|_| io::Error::other("output limit definitions are unavailable"))?;
        if !Arc::ptr_eq(&latest.generation, &self.generation) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "output limit definitions changed",
            ));
        }
        Ok(latest)
    }
}

pub fn source(skill: &str) -> Result<String, String> {
    let name = format!("skill-{skill}");
    if name.len() > 64
        || !name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
    {
        return Err("a skill with limits needs a lowercase ASCII name of at most 58 bytes".into());
    }
    Ok(name)
}

/// Latest definitions replace earlier ones; there is no unbounded reload
/// queue. The bus's and the mixer's delays stay off the Skills observation loop.
#[derive(Clone)]
pub struct Client(Arc<Mutex<Latest>>);

impl Client {
    /// Asking on the bus at `root`.
    pub fn start(root: PathBuf, local: Arc<LocalTime>) -> io::Result<Self> {
        Self::start_with_clock_trust(root, local, false)
    }

    /// The override is explicit development input, as `--trust-clock` is
    /// for Schedule. Production requires the established kernel predicate.
    pub fn start_with_clock_trust(
        root: PathBuf,
        local: Arc<LocalTime>,
        trust_clock: bool,
    ) -> io::Result<Self> {
        let client = Self(Arc::default());
        let worker = client.clone();
        std::thread::Builder::new()
            .name("skill-limits".into())
            .spawn(move || {
                let (_send, wait) = mpsc::channel::<()>();
                let mut batch = None;
                let mut last_error = None;
                loop {
                    if let Some(new) = worker.take() {
                        batch = Some(new);
                    }
                    if let Some(batch) = &batch {
                        let now = SystemTime::now()
                            .duration_since(SystemTime::UNIX_EPOCH)
                            .map_or(0, |time| time.as_millis() as u64);
                        let now = crate::daily::trusted_unix_ms(
                            now,
                            if trust_clock {
                                Some(true)
                            } else {
                                pai_ipc::clock_synced()
                            },
                        )
                        .unwrap_or(0);
                        let night = batch.night(pai_local_time::quiet_setting());
                        let result = reconcile(&root, batch, night, &local, now);
                        let error = result.err().map(|error| error.to_string());
                        if error != last_error
                            && let Some(error) = &error
                        {
                            eprintln!("pai-skills: output limits: {error}");
                        }
                        last_error = error;
                    }
                    let _ = wait.recv_timeout(INTERVAL);
                }
            })?;
        Ok(client)
    }

    fn take(&self) -> Option<Batch> {
        let mut latest = self.0.lock().ok()?;
        Some(Batch {
            definitions: latest.pending.take()?,
            no_night: latest.no_night,
            fence: Fence {
                shared: Arc::clone(&self.0),
                generation: Arc::clone(&latest.generation),
            },
        })
    }

    /// The limits of `skills`, but of none that somebody turned off, for good or until tomorrow, as `stopped` says of its name.
    pub fn replace(&self, skills: &[Skill], stopped: impl Fn(&str) -> bool) -> Result<(), String> {
        let definitions = skills
            .iter()
            .filter(|skill| skill.enabled && !stopped(&skill.name))
            .filter_map(|skill| {
                skill.limits.as_ref().map(|limits| {
                    if let Some(why) = skill.permissions.refuses_output_limits() {
                        return Err(why);
                    }
                    Ok(Definition {
                        source: source(&skill.name)?,
                        limits: limits.clone(),
                        output_limits: skill.permissions.output_limits,
                    })
                })
            })
            .collect::<Result<Definitions, _>>()?;
        if definitions.len() > MOST {
            return Err("at most eight skills may own output limits".into());
        }
        let mut latest = self
            .0
            .lock()
            .map_err(|_| "output limit definitions are unavailable")?;
        latest.generation = Arc::new(());
        latest.pending = Some(definitions);
        latest.no_night = stopped(ITS_SKILL);
        Ok(())
    }
}

/// End at the first real minute outside this occurrence. Sampling the zone
/// at each candidate keeps a repeated/skipped hour from inventing a second
/// window. Work is bounded to 1,440 samples and a maximum 24-hour lease.
fn end(limits: &Limits, local: &LocalTime, now: u64) -> Option<u64> {
    let moment = Moment::at(local, now).ok()?;
    let day = limits.during.occurrence_day(moment.day, moment.minute)?;
    let next_minute = now.checked_sub(now % 60_000)?.checked_add(60_000)?;
    for minutes in 0..1440_u64 {
        let at = next_minute.checked_add(minutes * 60_000)?;
        let next = Moment::at(local, at).ok()?;
        if limits.during.occurrence_day(next.day, next.minute) != Some(day) {
            return Some(at);
        }
    }
    None
}

/// When somebody last asked for the most light there is (`light/show`, contract 0.510).
fn more_light_at(root: &Path) -> Option<u64> {
    let bus = pai_bus::Bus::new(root).ok()?;
    let show = bus.latest(LightShow::TOPIC).ok().flatten();
    let asked_ms = show.and_then(|show| show.parse::<LightShow>().ok()?.more_at_ms);
    let world = facts::world(&bus);
    facts::beside(
        facts::MOST_LIGHT,
        asked_ms,
        world.as_ref(),
        facts::most_light_ms,
    )
}

/// Whether a wake-up call that somebody set is due, and nobody has been told of it yet.
fn wakes_somebody(root: &Path) -> bool {
    let due = || {
        let bus = pai_bus::Bus::new(root).ok()?;
        let due = bus.latest(ScheduleDue::TOPIC).ok()??;
        let due = (!due.expired).then(|| due.parse::<ScheduleDue>().ok())??;
        due.oldest
    };
    let wakes = due().is_some_and(|notice| notice.wake);
    let world = pai_bus::Bus::new(root).ok();
    let world = world.and_then(|bus| facts::world(&bus));
    facts::beside(facts::WAKES, wakes, world.as_ref(), facts::wakes)
}

/// `limits` as they hold now: their newest word wins, so a limit they asked past in this very window (`more_light_ms`) is
/// none until the next.
fn as_asked(limits: &Limits, local: &LocalTime, now: u64, more_light_ms: Option<u64>) -> Limits {
    let window = |at: u64| {
        let at = Moment::at(local, at).ok()?;
        limits.during.occurrence_day(at.day, at.minute)
    };
    let past = more_light_ms.is_some_and(|at| window(at).is_some() && window(at) == window(now));
    Limits {
        light_channel_max: limits.light_channel_max.filter(|_| !past),
        ..limits.clone()
    }
}

fn reconcile(
    root: &Path,
    batch: &Batch,
    night: Option<QuietWindow>,
    local: &LocalTime,
    now: u64,
) -> io::Result<()> {
    let deadline = Instant::now() + TIMEOUT;
    let answer = exchange(root, &json!({"op":"caps_get"}), deadline)?;
    // A reload can complete while caps_get is waiting. Only the accepted
    // generation may act on its answer, including exact-token removals.
    drop(batch.fence.acquire()?);
    let more_light_ms = more_light_at(root);
    let wakes = wakes_somebody(root);
    let as_asked = |definition: &Definition| {
        let limits = as_asked(&definition.limits, local, now, more_light_ms);
        // The call is as loud as they have the lamp by day: they asked for just that.
        let night = definition.source == OutputCap::NIGHT;
        Definition {
            limits: Limits {
                volume_raw_max: limits.volume_raw_max.filter(|_| !(night && wakes)),
                ..limits
            },
            ..definition.clone()
        }
    };
    let limits_any = |one: &Definition| {
        one.limits.light_channel_max.is_some() || one.limits.volume_raw_max.is_some()
    };
    let night = night.map(of_the_night).transpose()?;
    let definitions: Definitions = (batch.definitions.iter().chain(&night).map(as_asked))
        .filter(limits_any)
        .collect();
    let definitions = &definitions;
    let active: Vec<OutputCap> =
        serde_json::from_value(answer["snapshot"]["active"].clone()).map_err(io::Error::other)?;
    if active.len() > MOST || active.iter().any(|cap| cap.check().is_err()) {
        return Err(io::Error::other("invalid accepted cap snapshot"));
    }
    let moment = Moment::at(local, now).ok();
    // One mutation per iteration bounds time even with eight sources. A
    // restart sees the exact accepted token; a lost reply needs no guess.
    let ours =
        |cap: &&OutputCap| cap.source == OutputCap::NIGHT || cap.source.starts_with("skill-");
    for cap in active.iter().filter(ours) {
        let definition = definitions
            .iter()
            .find(|definition| definition.output_limits && definition.source == cap.source);
        let remove = definition.is_none()
            || definition.is_some_and(|definition| {
                now >= cap.issued_unix_ms
                    && moment
                        .is_some_and(|moment| !definition.limits.during.contains(moment.minute))
            });
        if remove {
            mutate(
                root,
                &json!({"op":"caps_remove","source":cap.source,"token":cap.token}),
                deadline,
                &batch.fence,
            )?;
            return Ok(());
        }
    }
    for definition in definitions {
        let Definition {
            source,
            limits,
            output_limits,
        } = definition;
        if moment.is_none_or(|moment| !limits.during.contains(moment.minute)) {
            continue;
        }
        if !*output_limits {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "caps_put requires output_limits permission",
            ));
        }
        // The durable end is sufficient while this same limit remains
        // active. Recompute only on entry/replacement, not 1,440 zone
        // samples every second. The token says by which window that end is:
        // a changed one has another, and what is told of it is right at once.
        let window = limits.during.to_string().replace([' ', ':'], "-");
        if active.iter().any(|cap| {
            cap.source == *source
                && cap.token.starts_with(&window)
                && cap.valid_until_unix_ms > now
                && cap.light_channel_max == limits.light_channel_max
                && cap.volume_raw_max == limits.volume_raw_max
        }) {
            continue;
        }
        let Some(until) = end(limits, local, now) else {
            continue;
        };
        let cap = OutputCap {
            source: source.clone(),
            token: format!("{window}-{now}"),
            issued_unix_ms: now,
            valid_until_unix_ms: until,
            light_channel_max: limits.light_channel_max,
            volume_raw_max: limits.volume_raw_max,
        };
        cap.check().map_err(io::Error::other)?;
        mutate(
            root,
            &json!({"op":"caps_put","cap":cap}),
            deadline,
            &batch.fence,
        )?;
        return Ok(());
    }
    Ok(())
}

/// One operation asked of the volume's service, within what is left of the deadline. No model
/// text, public tool name or presentation permission enters.
fn exchange(root: &Path, request: &Value, deadline: Instant) -> io::Result<Value> {
    let left = deadline.saturating_duration_since(Instant::now());
    accepted(private_call::ask(
        root,
        VOLUME_CALL,
        TYPE,
        SERVER,
        SOURCE,
        request,
        left,
    )?)
}

/// [`exchange`] of a cap change, sent only while `fence` holds, checked just before the call.
// ponytail: the fence is checked, not held, through the send (a call is one send and its wait, and
// holding it would keep a reload waiting on the answer), so a reload landing between the check and
// the send lets one put or removal from the old definitions go; the next round, INTERVAL (1 s)
// later, reads the snapshot and undoes that stale op; a send hook on `pai_bus::service::Calls` if
// that matters.
fn mutate(root: &Path, request: &Value, deadline: Instant, fence: &Fence) -> io::Result<Value> {
    drop(fence.acquire()?);
    exchange(root, request, deadline)
}

fn accepted(answer: Value) -> io::Result<Value> {
    if answer["ok"] != true {
        return Err(io::Error::other(
            "the volume did not accept the cap operation",
        ));
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::daily::Window;

    /// A bus of the test's own.
    fn bus() -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix("caps-")
            .tempdir_in("/tmp")
            .unwrap()
    }

    /// The volume's service at `root`, answering `calls` calls of `pai-skills`.
    fn volume(
        root: &Path,
        calls: usize,
        mut answer: impl FnMut(&Value) -> Value + Send + 'static,
    ) -> std::thread::JoinHandle<Vec<Value>> {
        let unit = "pai-skills.service";
        private_call::fake_server(root, (VOLUME_CALL, TYPE), unit, calls, move |body| {
            Some(answer(body))
        })
    }

    /// Its answers while `active` are the accepted limits.
    fn answering(active: Vec<OutputCap>) -> impl FnMut(&Value) -> Value + Send + 'static {
        move |body| match body["op"].as_str() {
            Some("caps_get") => json!({"ok":true,"snapshot":{"active":active}}),
            _ => json!({"ok":true,"accepted":true}),
        }
    }
    fn limits(from: &str, to: &str) -> Limits {
        Limits {
            during: Window::parse(from, to).unwrap(),
            light_channel_max: Some(24),
            volume_raw_max: Some(35),
        }
    }

    fn definition(source: &str) -> Definition {
        Definition {
            source: source.into(),
            limits: limits("22:00", "06:00"),
            output_limits: true,
        }
    }

    fn capped_skill() -> Skill {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("routine");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(
            folder.join("SKILL.md"),
            "---\nname: routine\ndescription: A bounded cap fixture.\n---\n",
        )
        .unwrap();
        std::fs::write(
            folder.join("skill.toml"),
            "[trigger]\ntopic = \"voice/state\"\nfield = \"state\"\nequals = \"resting\"\n[ask]\npolicy = \"nudge\"\n[permissions]\ntopics = [\"voice/state\"]\nbody = true\noutput_limits = true\n[limits]\nduring = { from = \"22:00\", to = \"06:00\" }\nlight_channel_max = 24\nvolume_raw_max = 35\n[[do]]\nrest = { op = \"cancel\" }\n",
        )
        .unwrap();
        let mut skill = crate::load(&folder).unwrap();
        // This client installs only caps: it does not borrow the separate
        // presentation grants that validated the fixture's Rest step.
        skill.permissions = crate::Permissions {
            output_limits: true,
            ..crate::Permissions::default()
        };
        skill
    }

    #[test]
    fn rejected_batches_preserve_the_accepted_definitions_and_generation() {
        let client = Client(Arc::default());
        let mut skill = capped_skill();
        client.replace(&[skill.clone()], |_| false).unwrap();
        let accepted = client.0.lock().unwrap().pending.clone();
        let generation = Arc::clone(&client.0.lock().unwrap().generation);
        assert_eq!(accepted, Some(vec![definition("skill-routine")]));
        let mut refused = skill.clone();
        refused.name = "other".into();
        refused.permissions.output_limits = false;
        assert!(
            client
                .replace(&[skill.clone(), refused], |_| false)
                .unwrap_err()
                .contains("output_limits = true")
        );
        let too_many = (0..=MOST)
            .map(|index| {
                let mut skill = skill.clone();
                skill.name = format!("cap-{index}");
                skill
            })
            .collect::<Vec<_>>();
        assert!(
            client
                .replace(&too_many, |_| false)
                .unwrap_err()
                .contains("eight")
        );
        {
            let latest = client.0.lock().unwrap();
            assert_eq!(latest.pending, accepted);
            assert!(Arc::ptr_eq(&latest.generation, &generation));
        }
        let batch = client.take().unwrap();
        assert!(batch.fence.acquire().is_ok());
        // Explicit disable removes the accepted definition even when its
        // old grant has been revoked; the worker can clean up its token.
        skill.enabled = false;
        skill.permissions.output_limits = false;
        client.replace(&[skill], |_| false).unwrap();
        assert_eq!(client.0.lock().unwrap().pending, Some(vec![]));
        assert_eq!(
            batch.fence.acquire().err().unwrap().kind(),
            io::ErrorKind::PermissionDenied
        );
    }
    #[test]
    fn end_is_exclusive_and_unknown_time_creates_no_cap() {
        let local = LocalTime::Offset(0);
        let midnight = 1_767_225_600_000;
        let limit = limits("22:00", "06:00");
        assert_eq!(end(&limit, &local, 0), None);
        assert_eq!(end(&limit, &local, midnight + 21 * 3_600_000), None);
        assert_eq!(
            end(&limit, &local, midnight + 23 * 3_600_000),
            Some(midnight + 30 * 3_600_000)
        );
        assert_eq!(end(&limit, &local, midnight + 6 * 3_600_000), None);
    }
    #[test]
    fn spring_and_autumn_windows_end_in_local_time() {
        let local = LocalTime::zone("America/New_York").unwrap();
        let limit = limits("00:00", "04:00");
        // 2026-03-08 00:00 EST; 04:00 EDT is three real hours later.
        let spring = 1_772_946_000_000;
        assert_eq!(end(&limit, &local, spring), Some(spring + 3 * 3_600_000));
        // 2026-11-01 00:00 EDT; 04:00 EST is five real hours later.
        let autumn = 1_793_505_600_000;
        assert_eq!(end(&limit, &local, autumn), Some(autumn + 5 * 3_600_000));
    }

    fn round(
        active: Vec<OutputCap>,
        definitions: Definitions,
        now: u64,
        mutations: usize,
    ) -> Vec<Value> {
        let (requests, result) = round_result(active, definitions, now, mutations);
        result.unwrap();
        requests
    }

    fn round_result(
        active: Vec<OutputCap>,
        definitions: Definitions,
        now: u64,
        mutations: usize,
    ) -> (Vec<Value>, io::Result<()>) {
        let root = bus();
        let server = volume(root.path(), 1 + mutations, answering(active));
        let client = Client(Arc::new(Mutex::new(Latest {
            pending: Some(definitions),
            ..Latest::default()
        })));
        let result = reconcile(
            root.path(),
            &client.take().unwrap(),
            None,
            &LocalTime::Offset(0),
            now,
        );
        (server.join().unwrap(), result)
    }

    fn restored() -> OutputCap {
        OutputCap {
            source: "skill-routine".into(),
            token: "between-22-00-and-06-00-1".into(),
            issued_unix_ms: 1_767_225_600_000 + 23 * 3_600_000,
            valid_until_unix_ms: 1_767_225_600_000 + 30 * 3_600_000,
            light_channel_max: Some(24),
            volume_raw_max: Some(35),
        }
    }

    /// The night is a share of the day. Whoever makes the day brighter or darker comes by here.
    #[test]
    fn the_night_is_two_fifths_of_the_days_light() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let read = |file: &str| std::fs::read_to_string(repo.join(file)).unwrap();
        let unit = read("os/deploy/product/pai-light.service");
        let day = unit.split_once("--draws ").unwrap().1;
        let day: u16 = day.split_whitespace().next().unwrap().parse().unwrap();
        assert_eq!(NIGHT_LIGHT, day * 2 / 5);
    }

    /// The owner's night is the lamp's: until they set one it is from nine to six, a changed one takes the place of the
    /// limit that stands, and switched off there is none, be it in the middle of the night.
    #[test]
    fn the_lamps_light_and_voice_are_low_in_the_owners_night() {
        let (day, hour) = (1_767_225_600_000_u64, 3_600_000);
        let file = tempfile::NamedTempFile::new().unwrap();
        let turned_off = std::cell::Cell::new(false);
        let after = |setting: Option<&str>, active: Option<&OutputCap>, now: u64, more: usize| {
            let at = file.path();
            let set = setting.and_then(|setting| {
                std::fs::write(at, setting).unwrap();
                pai_local_time::quiet_setting_in(at)
            });
            let root = bus();
            let active = active.cloned().into_iter().collect();
            let server = volume(root.path(), 1 + more, answering(active));
            let client = Client(Arc::default());
            client.replace(&[], |_| turned_off.get()).unwrap();
            let batch = client.take().unwrap();
            let night = batch.night(set);
            reconcile(root.path(), &batch, night, &LocalTime::Offset(0), now).unwrap();
            server.join().unwrap().pop().unwrap()
        };
        let put = |request: Value| -> OutputCap {
            assert_eq!(request["op"], "caps_put", "{request}");
            serde_json::from_value(request["cap"].clone()).unwrap()
        };
        let at = day + 22 * hour;
        let first = put(after(None, None, at, 1));
        assert_eq!(
            (first.source.as_str(), first.valid_until_unix_ms),
            (OutputCap::NIGHT, day + 30 * hour)
        );
        assert_eq!(
            (first.light_channel_max, first.volume_raw_max),
            (Some(12), Some(35))
        );
        let stands =
            |setting, now| assert_eq!(after(setting, Some(&first), now, 0)["op"], "caps_get");
        stands(None, at);
        // Theirs begins later than the one that stands: it goes, and comes at eleven.
        let gone = after(Some("23:00-08:00"), Some(&first), at, 1);
        assert_eq!(
            (&gone["op"], &gone["token"]),
            (&json!("caps_remove"), &json!(first.token))
        );
        assert_eq!(after(Some("23:00-08:00"), None, at, 0)["op"], "caps_get");
        // Both hold: the new end is told at once.
        let longer = put(after(Some("23:00-08:00"), Some(&first), day + 24 * hour, 1));
        assert_eq!(longer.valid_until_unix_ms, day + 32 * hour);
        // Off, and nothing is a night any more; a line that is no setting is none they made.
        assert_eq!(after(Some("off"), Some(&first), at, 1)["op"], "caps_remove");
        assert_eq!(after(Some("off"), None, at, 0)["op"], "caps_get");
        stands(Some("at ten"), at);
        // Their "turn it off" of before counts on, until they set a night.
        turned_off.set(true);
        assert_eq!(after(None, Some(&first), at, 1)["op"], "caps_remove");
        stands(Some("21:00-06:00"), at);
    }

    /// "Brighter" at the brightest, at ten: the light's limit goes for this night, the volume's stays, and it is back the next.
    #[test]
    fn more_light_than_the_night_allows_is_theirs_for_that_night() {
        let (day, hour) = (1_767_225_600_000_u64, 3_600_000);
        let night = limits("21:00", "06:00");
        let limit = |now, asked| as_asked(&night, &LocalTime::Offset(0), now, asked);
        let free = Limits {
            light_channel_max: None,
            ..night.clone()
        };
        let asked = day + 22 * hour;
        // From the word on, past midnight, to the end of the window.
        for now in [asked, day + 26 * hour, day + 29 * hour] {
            assert_eq!(limit(now, Some(asked)), free, "{now}");
        }
        // The next evening, or asked by day, or never: the night is as it was.
        for (now, asked) in [
            (day + 46 * hour, Some(asked)),
            (day + 22 * hour, Some(day + 20 * hour)),
            (day + 22 * hour, None),
        ] {
            assert_eq!(limit(now, asked), night, "{now} {asked:?}");
        }
    }

    /// The same through the round: the word is read from `light/show`, and the kept limit gives way to one of the volume alone.
    #[test]
    fn the_kept_limit_is_replaced_as_they_ask_for_more_light() {
        let cap = restored();
        let now = cap.issued_unix_ms + 60_000;
        let root = bus();
        let bus = pai_bus::Bus::new(root.path()).unwrap();
        let show = LightShow::declaration();
        let mut show = bus
            .publisher_declared(LightShow::TOPIC, &show, "light")
            .unwrap();
        show.publish_json(1, &json!({"more_at_ms": now})).unwrap();
        let server = volume(root.path(), 2, answering(vec![cap.clone()]));
        let client = Client(Arc::new(Mutex::new(Latest {
            pending: Some(vec![definition(&cap.source)]),
            ..Latest::default()
        })));
        let batch = client.take().unwrap();
        reconcile(root.path(), &batch, None, &LocalTime::Offset(0), now).unwrap();
        let put = server.join().unwrap().pop().unwrap();
        assert_eq!(put["op"], "caps_put", "{put}");
        assert_eq!(put["cap"]["volume_raw_max"], 35);
        assert!(put["cap"].get("light_channel_max").is_none(), "{put}");
    }

    /// A wake-up call that somebody set is due inside their night: its volume goes for as long as the call isn't told, its light
    /// stays, and then the night is as before. A reminder is as low as all else, and a skill's own limit is the skill's.
    #[test]
    fn a_wake_up_call_is_as_loud_as_by_day() {
        let (day, hour) = (1_767_225_600_000_u64, 3_600_000);
        let night = Some(UNSET_NIGHT);
        for (what, wake, source, loud) in [
            ("a wake-up call", Some(true), OutputCap::NIGHT, None),
            ("a reminder", Some(false), OutputCap::NIGHT, Some(35)),
            ("nothing is due", None, OutputCap::NIGHT, Some(35)),
            ("a skill's limit", Some(true), "skill-routine", Some(35)),
        ] {
            let root = bus();
            let bus = pai_bus::Bus::new(root.path()).unwrap();
            let mut due = bus
                .publisher_declared(ScheduleDue::TOPIC, &ScheduleDue::declaration(), "schedule")
                .unwrap();
            let oldest = wake.map(|wake| {
                json!({"id": 1, "delivery": 1, "due_unix_ms": 1, "late": false, "wake": wake})
            });
            let at_us = pai_bus::monotonic_us();
            let says = json!({"stamp": {"clock_id": "b", "at_us": at_us, "sequence": 1},
                "store_id": "0123456789abcdef0123456789abcdef", "revision": 1, "enabled": true, "ready": true,
                "pending": u32::from(oldest.is_some()), "waiting_for_clock": 0, "oldest": oldest});
            due.publish_json(at_us, &says).unwrap();
            let server = volume(root.path(), 2, answering(vec![]));
            let (skills, night) = if source == OutputCap::NIGHT {
                (vec![], night)
            } else {
                (vec![definition(source)], None)
            };
            let client = Client(Arc::new(Mutex::new(Latest {
                pending: Some(skills),
                ..Latest::default()
            })));
            let batch = client.take().unwrap();
            reconcile(
                root.path(),
                &batch,
                night,
                &LocalTime::Offset(0),
                day + 23 * hour,
            )
            .unwrap();
            let put = server.join().unwrap().pop().unwrap();
            assert_eq!(put["cap"]["source"], source, "{what}: {put}");
            assert_eq!(put["cap"]["volume_raw_max"].as_u64(), loud, "{what}");
            assert!(put["cap"]["light_channel_max"].is_u64(), "{what}: {put}");
        }
    }

    #[test]
    fn restart_recovers_the_exact_token_and_unknown_or_older_time_keeps_it() {
        let cap = restored();
        let definitions = vec![definition(&cap.source)];
        for now in [
            0,
            cap.issued_unix_ms - 4 * 3_600_000,
            cap.issued_unix_ms + 1,
        ] {
            assert_eq!(
                round(vec![cap.clone()], definitions.clone(), now, 0).len(),
                1
            );
        }
        let request = round(vec![cap.clone()], vec![], 0, 1).pop().unwrap();
        assert_eq!(
            request,
            json!({"op":"caps_remove","source":cap.source,"token":cap.token}),
            "explicit disable works with unknown clock"
        );
    }

    #[test]
    fn unsynchronized_plausible_time_cannot_create_or_expire_a_window_cap() {
        let cap = restored();
        let definitions = vec![definition(&cap.source)];
        for synchronized in [None, Some(false)] {
            let unknown =
                crate::daily::trusted_unix_ms(cap.issued_unix_ms, synchronized).unwrap_or(0);
            assert_eq!(
                round(vec![], definitions.clone(), unknown, 0),
                [json!({"op":"caps_get"})]
            );
            let unknown_end =
                crate::daily::trusted_unix_ms(cap.valid_until_unix_ms, synchronized).unwrap_or(0);
            assert_eq!(
                round(vec![cap.clone()], definitions.clone(), unknown_end, 0),
                [json!({"op":"caps_get"})]
            );
            let removed = round(vec![cap.clone()], vec![], unknown_end, 1);
            assert_eq!(
                removed.last().unwrap(),
                &json!({"op":"caps_remove","source":cap.source,"token":cap.token}),
                "explicit disable still owns exact-token cleanup"
            );
        }
        let known = crate::daily::trusted_unix_ms(cap.issued_unix_ms, Some(true)).unwrap();
        assert_eq!(
            round(vec![], definitions, known, 1).last().unwrap()["op"],
            "caps_put"
        );
    }

    #[test]
    fn window_end_removes_only_its_owned_token_and_entry_uses_private_put() {
        let cap = restored();
        let definitions = vec![definition(&cap.source)];
        let request = round(
            vec![cap.clone()],
            definitions.clone(),
            cap.valid_until_unix_ms,
            1,
        )
        .pop()
        .unwrap();
        assert_eq!(request["op"], "caps_remove");
        assert_eq!(request["token"], cap.token);
        let request = round(vec![], definitions, cap.issued_unix_ms, 1)
            .pop()
            .unwrap();
        assert_eq!(request["op"], "caps_put");
        assert_eq!(
            request["cap"]["valid_until_unix_ms"],
            cap.valid_until_unix_ms
        );
        assert_eq!(request["cap"]["volume_raw_max"], 35);
    }

    #[test]
    fn the_final_cap_boundary_refuses_a_revoked_put_but_keeps_exact_token_cleanup() {
        let cap = restored();
        let mut revoked = definition(&cap.source);
        revoked.output_limits = false;
        let (requests, result) = round_result(vec![], vec![revoked.clone()], cap.issued_unix_ms, 0);
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(requests, [json!({"op":"caps_get"})]);
        let cleanup = round(vec![cap.clone()], vec![revoked], 0, 1);
        assert_eq!(
            cleanup.last().unwrap(),
            &json!({"op":"caps_remove","source":cap.source,"token":cap.token})
        );
    }

    /// A reload finishes while the old get is still waiting, and the old batch then acts on nothing
    /// it answers: neither a put nor a removal.
    #[test]
    fn reload_while_caps_get_is_held_fences_both_put_and_remove() {
        let skill = capped_skill();
        let cap = restored();
        for (before, after, active) in [
            (vec![skill.clone()], vec![], vec![]),
            (vec![], vec![skill.clone()], vec![cap.clone()]),
        ] {
            let root = bus();
            let (arrived, on_arrival) = mpsc::channel();
            let (go, wait) = mpsc::channel::<()>();
            let mut answer = answering(active);
            let served = volume(root.path(), 1, move |body| {
                arrived.send(()).unwrap();
                wait.recv().unwrap();
                answer(body)
            });
            let client = Client(Arc::default());
            client.replace(&before, |_| false).unwrap();
            let batch = client.take().unwrap();
            let (at, now) = (root.path().to_path_buf(), cap.issued_unix_ms);
            let worker = std::thread::spawn(move || {
                reconcile(&at, &batch, None, &LocalTime::Offset(0), now)
            });
            on_arrival.recv_timeout(Duration::from_secs(5)).unwrap();

            // A lock held across the exchange fails this bound.
            let (send, receive) = mpsc::sync_channel(1);
            let reload = client.clone();
            let reloader = std::thread::spawn(move || {
                send.send(reload.replace(&after, |_| false)).unwrap();
            });
            receive
                .recv_timeout(Duration::from_secs(1))
                .expect("reload waited for the call under way")
                .unwrap();
            reloader.join().unwrap();
            go.send(()).unwrap();
            assert_eq!(
                worker.join().unwrap().unwrap_err().kind(),
                io::ErrorKind::PermissionDenied
            );
            assert_eq!(served.join().unwrap(), [json!({"op":"caps_get"})]);
            assert!(client.take().unwrap().fence.acquire().is_ok());
        }
    }

    /// A reload that lands before a cap change keeps the old definitions' change from being sent at
    /// all.
    #[test]
    fn a_reload_before_a_cap_change_sends_nothing() {
        let root = bus();
        let served = volume(root.path(), 1, answering(vec![]));
        let client = Client(Arc::default());
        client.replace(&[capped_skill()], |_| false).unwrap();
        let batch = client.take().unwrap();
        client.replace(&[], |_| false).unwrap();
        let deadline = Instant::now() + TIMEOUT;
        let put = json!({"op":"caps_put","cap":restored()});
        let error = mutate(root.path(), &put, deadline, &batch.fence).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        // The service's one call is the next one asked, never the put.
        exchange(root.path(), &json!({"op":"caps_get"}), deadline).unwrap();
        assert_eq!(served.join().unwrap(), [json!({"op":"caps_get"})]);
    }

    /// Turned off by somebody, the night's limit goes too, though it is still night; turned on again, it is back.
    #[test]
    fn a_skill_somebody_turned_off_limits_nothing() {
        let cap = restored();
        let now = cap.issued_unix_ms;
        let client = Client(Arc::default());
        for (off, active, asked) in [
            (true, vec![cap.clone()], "caps_remove"),
            (false, vec![], "caps_put"),
        ] {
            let root = bus();
            let served = volume(root.path(), 2, answering(active));
            (client.replace(&[capped_skill()], |name| off && name == capped_skill().name)).unwrap();
            let batch = client.take().unwrap();
            reconcile(root.path(), &batch, None, &LocalTime::Offset(0), now).unwrap();
            assert_eq!(served.join().unwrap()[1]["op"], asked);
        }
    }
}
