//! The lamp the answers read from, through the parts that own each thing:
//! the volume read from pai-sound (`volume/call`), its only writer, and changed
//! through `pai-act` (`act/ask`), the
//! microphones and health from the bus, the person's light asked of
//! `pai-act` as every act is, the build from `lamp-update`'s
//! state and status, the network and the host from `/proc` and `/sys`. Nothing here
//! needs root.
use crate::answer::{Lamp, Mic, PREVIEW_HOLDS, Volume};
use pai_bus::{Bus, Publisher, Subscriber, service::call_id};
use pai_ipc::{
    act_ask::{self, NotDone},
    volume_call,
};
use pai_msgs::{
    ActAskReply, ActFrom, ActRequest, ActionKind, ChatIn, ChatOut, Light, MessageOut, StepAction,
};
use serde_json::{Value, json};
use std::net::{Ipv4Addr, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How long the volume may take, asked and answered.
const VOLUME_WAIT: Duration = Duration::from_secs(2);
const NO_VOLUME: &str = "the lamp's volume control is unavailable";
/// The name `pai-cloud` asks under.
pub const SOURCE: &str = "cloud";
/// The only server `act/ask`'s answers are taken from.
const ACT_SERVER: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-act.service", "pai")];

/// The product's `act/ask` caller on `bus`, sending only to and taking answers only from [`ACT_SERVER`].
pub fn act_client(bus: &Bus) -> std::io::Result<pai_bus::service::Client> {
    let (name, stem) = (ActAskReply::SERVICE, ActAskReply::STEM);
    pai_bus::service::Client::new_private_from(bus, name, stem, SOURCE, ACT_SERVER)
}

/// How long an act asked has to be answered. `pai-light` waits 600 ms for the ring; the runtime
/// that waits also drives the broker's keepalive.
pub const ANSWERED_WITHIN: Duration = Duration::from_secs(1);
const NO_RING: &str = "the lamp's light is not running";

/// Kept while `pai-setup recover` runs with its switch on (#3020): the
/// same path as `pai_setup::recover::ON_FILE`, which a test holds equal.
pub const RECOVERY_ON: &str = "/run/pai-setup-recover/on";

/// Where each part is read.
#[derive(Clone, Debug)]
pub struct Places {
    /// How `pai-act`'s `act/ask` is asked for the light: [`act_client`]; a test's own names the
    /// server in the kernel's place.
    pub act: fn(&Bus) -> std::io::Result<pai_bus::service::Client>,
    /// `/proc`, `/sys` and `/etc`, as the host has them; a test's own.
    pub proc: PathBuf,
    pub sys: PathBuf,
    pub etc: PathBuf,
    /// `/run`, as the host has it; a test's own.
    pub run: PathBuf,
}

impl Default for Places {
    fn default() -> Self {
        Self {
            act: act_client,
            proc: "/proc".into(),
            sys: "/sys".into(),
            etc: "/etc".into(),
            run: "/run".into(),
        }
    }
}

pub struct Real {
    pub places: Places,
    pub bus: Option<Bus>,
    /// The backend's device id.
    pub device_id: String,
    /// The build the lamp runs ([`Running`]): `version` in every reply and
    /// the ping, the app's About and the reports say [`Real::build_now`].
    pub build: Running,
    /// The Wi-Fi's name, asked of `iw` within a bound and kept a while.
    pub wifi: Wifi,
    /// The light asked of the ring.
    pub ring: Ring,
    /// Texts from the app and the answers to them (#1673).
    pub texts: Texts,
    /// Health and crash reports, with `PAI_REPORTS=on` (#1683).
    pub reports: Option<std::sync::Arc<crate::reports::Shared>>,
    /// Where the app's skills page reads the skills, with
    /// The skills page (#1722).
    pub skills: Option<crate::skills::Places>,
    /// Names and the time zone changed after setup, with
    /// `PAI_SETTINGS_CHANGE=on` (#1959).
    pub changes: Option<std::sync::Arc<crate::settings::Changes>>,
    /// Where a face from the app's photo goes, with `PAI_PHOTO_FACES=on`
    /// (#1968, `crate::photos`).
    pub photos: Option<crate::photos::Place>,
    /// The eyes asked for the faces they know and to forget one, where
    /// pai-cloud has a bus to ask them on (#2192, `crate::faces`).
    pub faces: Option<crate::faces::Eyes>,
    /// The lamp's timers and reminders for the app (#2195,
    /// `crate::schedule`).
    pub schedule: Option<pai_schedule::door::Door>,
    /// The lamp's software update for the app
    /// (#2194, `crate::update`).
    pub update_page: bool,
    /// The app's checks for an update asked of lamp-update, with the same
    /// switch (#4153, `crate::update::Checks`), and its installs of a
    /// missing agent too (#6240).
    pub update_checks: crate::update::Checks,
    /// Setup's change helper's socket ([`crate::settings::SOCKET`]), asked
    /// to restart the lamp (#2193,
    /// `system.reboot`).
    pub restart: Option<PathBuf>,
    /// Setup's change helper asked to turn the lamp off, with
    /// `PAI_SHUTDOWN=on` (#3697, `system.shutdown`).
    pub shutdown: Option<Shutdown>,
    /// pai-tasks' app socket, for Harness signed in from the owner's app,
    /// and the backend the code is handed to over HTTPS, with
    /// `PAI_TASKS_SIGN_IN_APP=on` (#5198, `crate::harness_sign_in`).
    pub harness_sign_in: Option<crate::harness_sign_in::Place>,
    /// pai-tasks' skill-make socket, for a skill typed in the owner's app,
    /// with the skills page (#2813,
    /// `crate::make_skill`).
    pub make_skill: Option<PathBuf>,
    /// The Skills Store's owner upload, for a made skill sent there
    /// (with the skills page, fourteen-P13).
    pub share: Option<crate::share::Store>,
    /// The person's own services linked from the app, with
    /// `PAI_SERVICES=on` (Queue #4710, `crate::services`).
    pub services: Option<std::sync::Arc<crate::services::Services>>,
    /// A skill added from a file in the owner's app, with
    /// `PAI_SKILL_UPLOAD=on` and the skills page (`crate::upload`).
    pub upload: Option<std::sync::Arc<crate::upload::Uploads>>,
    /// A photo or a text from the owner's app for the spoken turn, with
    /// `PAI_ATTACHMENTS=on` (#7659, `crate::attach`).
    pub attachments: Option<std::sync::Arc<crate::attach::Attachments>>,
    /// pai-control's admin socket, for the developer door from the owner's
    /// app, with `--control-admin-socket` (#5299, `crate::control`).
    pub control: Option<crate::control::Door>,
    /// The owner's face expressions and room sounds yeses from the app,
    /// with `PAI_CLOUD=on` (#5500, `crate::consent`).
    pub consent: Option<crate::consent::Place>,
    /// The owner's desk noticing switch from the app (#6543, `crate::consent::DESK_KINDS`).
    pub desk_noticing: Option<crate::consent::Place>,
    /// The privacy light's look from the app, with
    /// `PAI_PRIVACY_LIGHT=on` on a lamp with a slide (#8696,
    /// `crate::privacy_light`).
    pub privacy_light: Option<crate::privacy_light::Place>,
    /// The owner's desk and Hydrate bottles through the cloud, with
    /// `PAI_DEVICES=on` (#7470, `crate::devices`).
    pub devices: Option<crate::devices::Link>,
    /// The owner's installed apps, with `PAI_STORE_APPS=on` (#7415 piece 4, `crate::apps`).
    pub apps: Option<std::sync::Arc<crate::apps::Apps>>,
}

/// The app's `system.shutdown` (#3697): setup's change helper's socket, and
/// its yes once given, with the moment it lapses ([`YES_KEPT`] on), so an
/// app that asks again before then is answered the same and the helper is
/// asked once.
#[derive(Debug, Default)]
pub struct Shutdown {
    pub socket: PathBuf,
    pub accepted: Option<(Value, Instant)>,
}

/// How long the helper's yes to a shutdown is kept: a lamp turns off well
/// within it. One still on after it was refused by the runner (an update
/// took the lock first), so the helper is asked again, and the app hears
/// why instead of a `success` that does nothing (the Reviewer-lead's P3 on
/// #3735).
pub const YES_KEPT: Duration = Duration::from_secs(60);

/// `on` takes the app's `system.shutdown` (#3697): `pai_setup::shutdown::SWITCH`,
/// named here as pai-cloud doesn't build `pai-setup`.
pub const SHUTDOWN_ENVIRONMENT: &str = "PAI_SHUTDOWN";

impl Shutdown {
    /// Asked on setup's change helper's socket, with `PAI_SHUTDOWN=on`.
    pub fn from_environment() -> Option<Self> {
        let value = pai_env::var(SHUTDOWN_ENVIRONMENT).ok();
        crate::reports::switched_on(value.as_deref()).then(|| Self {
            socket: crate::settings::SOCKET.into(),
            accepted: None,
        })
    }
}

/// One restart or shutdown request to setup's change helper, in its line
/// protocol (`pai_keeper::restart`'s requests).
fn ask_power(socket: &std::path::Path, request: &str) -> Result<Value, String> {
    crate::settings::ask(socket, request, RESTART_WAIT).map(Option::unwrap_or_default)
}

/// The helper reads one line and checks one lock before it answers: bounded
/// short, as the broker's loop waits on it (`crate::photos::DEADLINE`).
pub const RESTART_WAIT: Duration = Duration::from_secs(2);

/// Texts from the app (`crate::chat`, #1673): whether they are taken, the
/// bus's `chat/in` and `chat/out`, made at first use, and the runs waited
/// on.
#[derive(Default)]
pub struct Texts {
    pub on: bool,
    /// Skills' lines only (`PAI_SKILL_MESSAGES=on`, #1685): `messages/out`
    /// goes up with `on` off, and nothing else of the texts does.
    pub skill_lines: bool,
    input: Option<Publisher>,
    output: Option<Subscriber>,
    stream: crate::chat::Stream,
    /// The skills' lines for the phone (`messages/out`, `crate::unasked`),
    /// listened for from the start, and those waiting to go.
    unasked: Option<Subscriber>,
    outbox: crate::unasked::Outbox,
    /// The bus root the eyes are asked on (`eyes/who`, #10152) whether each
    /// one a named text names still said yes to being named as it goes
    /// (#2562). None: no text goes named.
    who_bus: Option<PathBuf>,
    /// How the eyes last answered that ask, a word for the journal.
    eyes_said: Option<&'static str>,
}

impl Texts {
    /// Taken, or not, as `PAI_MESSAGES` says (skills' lines with them).
    pub fn on(on: bool) -> Self {
        Self {
            on,
            ..Self::default()
        }
    }

    /// Skills' lines carried, or not, as `PAI_SKILL_MESSAGES` says: with
    /// texts not taken, only these go up.
    pub fn carrying_skill_lines(mut self, skill_lines: bool) -> Self {
        self.skill_lines = skill_lines;
        self
    }

    /// The bus root the eyes are asked on whether a named text may go named
    /// as it goes (pai-cloud's own); none, no text goes named.
    pub fn checking_names_at(mut self, who_bus: Option<PathBuf>) -> Self {
        self.who_bus = who_bus;
        self
    }
}

/// The preview the app shows: its ask's id, the same while a finger drags, and when it was last
/// asked. One id is one ask, so a light the person asks for at the lamp ends the whole drag.
#[derive(Default)]
pub struct Ring {
    previewing: Option<(String, Instant)>,
}

/// How long `iw` has to say the Wi-Fi's name: the runtime that asks also
/// drives the broker's keepalive, so a hung `iw` must not hold it (Fourth on
/// #1404).
pub const IW_WITHIN: Duration = Duration::from_millis(500);
/// How long a killed `iw` has to be gone before it is left for a later ask.
pub const KILL_GONE_WITHIN: Duration = Duration::from_millis(20);
/// How long a name `iw` said is kept before it is asked again.
pub const SSID_KEPT: Duration = Duration::from_secs(60);

/// The Wi-Fi's name, from `program` (`iw`), bounded by `within` and kept for
/// [`SSID_KEPT`] per interface.
#[derive(Debug)]
pub struct Wifi {
    pub program: PathBuf,
    pub within: Duration,
    kept: Option<(Instant, String, String)>,
    /// An `iw` killed but not yet gone. One asleep in the Wi-Fi driver
    /// (waiting on `rtnl_lock` or the wiphy mutex) cannot die until the
    /// driver lets it go, so it is never waited for: it is looked at again
    /// at each ask, and while it is there no other is started (the reviewer
    /// on #1423).
    stuck: Option<Child>,
}

impl Default for Wifi {
    fn default() -> Self {
        Self {
            program: "iw".into(),
            within: IW_WITHIN,
            kept: None,
            stuck: None,
        }
    }
}

impl Wifi {
    /// The name for `iface`: kept if asked within [`SSID_KEPT`], else asked
    /// again. An `iw` that does not answer in time is killed and the name is
    /// empty, and kept as such, so it is not asked again until then. Never
    /// waits past `within`: a killed `iw` still there is reaped at a later
    /// ask, and until then the name is empty and no `iw` is started.
    pub fn ssid(&mut self, iface: &str, now: Instant) -> String {
        if let Some(child) = self.stuck.as_mut()
            && !matches!(child.try_wait(), Ok(None))
        {
            self.stuck = None;
        }
        if let Some((at, kept_iface, name)) = &self.kept
            && kept_iface == iface
            && now.saturating_duration_since(*at) < SSID_KEPT
        {
            return name.clone();
        }
        if self.stuck.is_some() {
            return String::new();
        }
        let name = match ssid(&self.program, iface, self.within) {
            Ok(name) => name,
            Err(killed) => {
                self.stuck = Some(killed);
                String::new()
            }
        };
        self.kept = Some((now, iface.to_owned(), name.clone()));
        name
    }
}

/// The build from `lamp-update`'s `state.json`: `<sequence>+<commit>`, the
/// commit's first twelve; empty when there is none.
pub fn build(state: &str) -> String {
    let Ok(state) = serde_json::from_str::<Value>(state) else {
        return String::new();
    };
    let installed = &state["installed"];
    match (installed["sequence"].as_u64(), installed["commit"].as_str()) {
        (Some(sequence), Some(commit)) => said(sequence, commit),
        _ => String::new(),
    }
}

/// A build as `version` says it: `<sequence>+<commit>`, the commit's first
/// twelve.
fn said(sequence: u64, commit: &str) -> String {
    format!("{sequence}+{}", commit.get(..12).unwrap_or(commit))
}

/// The build `lamp-update`'s status says the lamp runs, said as [`build`]
/// says it; none when the status was said in another boot, cannot be read,
/// says a phase it could not have said, or names no build. A status that
/// has only gone quiet (older than its 180 s) still says what is installed:
/// only `lamp-update` changes that, and it says each change.
pub fn running_build(status: &pai_bus::Message, now: &pai_bus::Now<'_>) -> Option<String> {
    if status.header.stamp_clock(now) == pai_bus::StampClock::OtherBoot {
        return None;
    }
    let status = status.parse::<pai_msgs::UpdateStatus>().ok()?;
    if !pai_msgs::UpdateStatus::NOW.contains(&status.now.as_str()) {
        return None;
    }
    let running = status.running?;
    (!running.commit.is_empty()).then(|| said(running.sequence, &running.commit))
}

/// The build the lamp runs now (#8874, #8884), shared by the identity, the
/// app's About and the reports: the one `lamp-update` last said on
/// `update/status` in this boot, so an update shows without a restart of
/// pai-cloud. When what is on the bus now cannot be read, the last build
/// read this boot is kept; before any, the build in `state.json` when
/// pai-cloud started. `/run`, where the bus keeps its values, is emptied
/// at boot.
#[derive(Clone, Default)]
pub struct Running {
    bus: Option<Bus>,
    started: String,
    last: std::sync::Arc<std::sync::Mutex<Option<String>>>,
}

impl Running {
    pub fn new(bus: Option<Bus>, started: String) -> Self {
        Self {
            bus,
            started,
            last: Default::default(),
        }
    }

    /// The build as `version` says it, `<sequence>+<commit>`.
    pub fn now(&self) -> String {
        let said = self.bus.as_ref().and_then(|bus| {
            let status = bus.latest(pai_msgs::UpdateStatus::TOPIC).ok().flatten()?;
            running_build(&status, &bus.now())
        });
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(build) = said {
            last.replace(build.clone());
            return build;
        }
        last.clone().unwrap_or_else(|| self.started.clone())
    }
}

/// A build with no bus to look at: always the one given.
impl From<&str> for Running {
    fn from(started: &str) -> Self {
        Self::new(None, started.to_owned())
    }
}

/// Looks at `lamp` again every `every` and sends its [`Real::identity`]
/// on when it changed, for `info` and the ping; never ends.
pub async fn look(
    identity: tokio::sync::watch::Sender<crate::wire::Identity>,
    lamp: Real,
    every: Duration,
) {
    loop {
        tokio::time::sleep(every).await;
        identity.send_if_modified(|me| {
            let now = lamp.identity();
            let changed = *me != now;
            *me = now;
            changed
        });
    }
}

/// A lamp with only its places, bus, device id and the build it started
/// with, for tests.
#[cfg(test)]
pub(crate) fn bare(places: Places, bus: Option<Bus>, build: &str) -> Real {
    Real {
        places,
        build: Running::new(bus.clone(), build.into()),
        bus,
        device_id: "d-42".into(),
        wifi: Wifi::default(),
        ring: Ring::default(),
        texts: Texts::default(),
        reports: None,
        skills: None,
        changes: None,
        photos: None,
        faces: None,
        schedule: None,
        update_page: false,
        update_checks: Default::default(),
        restart: None,
        harness_sign_in: None,
        make_skill: None,
        share: None,
        services: None,
        control: None,
        consent: None,
        desk_noticing: None,
        privacy_light: None,
        devices: None,
        apps: None,
        upload: None,
        attachments: None,
        shutdown: None,
    }
}

/// The default route's interface and gateway, from `/proc/net/route`.
pub fn default_route(route: &str) -> Option<(String, Ipv4Addr)> {
    route.lines().skip(1).find_map(|line| {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let (iface, destination, gateway) = (fields.first()?, fields.get(1)?, fields.get(2)?);
        if *destination != "00000000" {
            return None;
        }
        let gateway = u32::from_str_radix(gateway, 16).ok()?;
        Some(((*iface).to_owned(), Ipv4Addr::from(gateway.swap_bytes())))
    })
}

/// The address the lamp reaches `gateway` from: a UDP socket connected to
/// it says which, and sends nothing.
fn source_for(gateway: Ipv4Addr) -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect((gateway, 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_unspecified() => Some(ip),
        _ => None,
    }
}

/// Whether `child` is gone within `within`, looking every millisecond and
/// never waiting past it: reaped if so, else handed back.
fn gone_within(mut child: Child, within: Duration) -> Result<(), Child> {
    let given_up = Instant::now() + within;
    loop {
        match child.try_wait() {
            Ok(None) if Instant::now() < given_up => std::thread::sleep(Duration::from_millis(1)),
            Ok(None) => return Err(child),
            _ => return Ok(()),
        }
    }
}

/// The Wi-Fi's name, as `program` (`iw`) says it within `within`; empty on
/// ethernet or without `iw`. One that does not answer in time is killed and
/// handed back unless it is already gone: it is not waited for.
fn ssid(program: &Path, iface: &str, within: Duration) -> Result<String, Child> {
    let Ok(mut child) = Command::new(program)
        .args(["dev", iface, "link"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return Ok(String::new());
    };
    let deadline = Instant::now() + within;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(5)),
            Ok(None) => {
                // A killed process is gone within a moment, unless the
                // driver holds it: that one is handed back, not waited for.
                let _ = child.kill();
                return gone_within(child, KILL_GONE_WITHIN).map(|()| String::new());
            }
            // Not known whether it is still there: killed, and handed back
            // to be looked at again (El on #1423).
            Err(_) => {
                let _ = child.kill();
                return Err(child);
            }
        }
    }
    let mut out = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = std::io::Read::read_to_string(&mut stdout, &mut out);
    }
    Ok(out
        .lines()
        .find_map(|line| line.trim().strip_prefix("SSID: ").map(str::to_owned))
        .unwrap_or_default())
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path)
        .map(|text| text.trim().to_owned())
        .unwrap_or_default()
}

impl Real {
    /// What every reply and the ping say of the lamp: its build, address
    /// and zone as they are now.
    pub fn identity(&self) -> crate::wire::Identity {
        crate::wire::Identity {
            device: "lamp".into(),
            version: self.build_now(),
            id: self.device_id.clone(),
            mac: self.hostname(),
            timezone: self.timezone(),
            local_ip: self.local_ip(),
        }
    }

    /// The build the lamp runs now ([`Running::now`]).
    pub fn build_now(&self) -> String {
        self.build.now()
    }

    pub fn hostname(&self) -> String {
        read(&self.places.proc.join("sys/kernel/hostname"))
    }

    /// The lamp's name in the app: the one the person gave it after setup
    /// (`device.rename`, #1959), else the host's name, as before.
    pub fn device_name(&self) -> String {
        crate::settings::display_name(&read(&self.places.etc.join("pai/setup/display-name")))
            .unwrap_or_else(|| self.hostname())
    }

    pub fn timezone(&self) -> String {
        read(&self.places.etc.join("timezone"))
    }

    /// The owner's language (#4473), always said: `en` with none kept, so
    /// the app tells English from a lamp too old to say (Mobile on #4473).
    /// From setup's kept `setup/language` (#10709's A41), which the change
    /// helper publishes before it answers a `language.set`, so the app reads
    /// the new one at once. Read without a writer list: setup's writers are
    /// one-shots, so its kept value is the one there is.
    pub fn language(&self) -> &'static str {
        let kept = self
            .latest(pai_msgs::SetupLanguage::TOPIC)
            .and_then(|message| message.parse::<pai_msgs::SetupLanguage>().ok());
        crate::settings::language(kept.as_ref())
    }

    /// The default route's own address, for `local_ip`.
    pub fn local_ip(&self) -> String {
        default_route(&read(&self.places.proc.join("net/route")))
            .and_then(|(_, gateway)| source_for(gateway))
            .map(|ip| ip.to_string())
            .unwrap_or_default()
    }

    fn level(answer: &Value) -> Result<Volume, String> {
        serde_json::from_value::<Level>(answer["level"].clone())
            .map(|level| Volume {
                volume: level.volume,
                raw: level.raw,
                max_volume: level.max_volume,
            })
            .map_err(|_| "the lamp's volume can't be read".to_owned())
    }

    fn latest(&self, topic: &str) -> Option<pai_bus::Message> {
        self.bus.as_ref()?.latest(topic).ok().flatten()
    }

    /// What a new lamp has met (contract 0.212), kept on the bus: none on one set up before it.
    fn met(&self) -> Option<pai_msgs::SetupMeeting> {
        crate::by_the_world::MEETING.known(self.bus.as_ref())
    }

    /// Asks `pai-act` for one act of the person's, as `id`: its part's own answer.
    fn act(
        &self,
        id: &str,
        kind: ActionKind,
        what: &str,
        args: Value,
    ) -> Result<Option<Value>, String> {
        let args = args.as_object().cloned().unwrap_or_default();
        let request = ActRequest {
            id: id.to_owned(),
            at_us: pai_ipc::monotonic_us(),
            cause: None,
            asked_by: None,
            from: ActFrom::App,
            action: StepAction {
                kind,
                what: what.to_owned(),
                answers: None,
                args: args.into_iter().collect(),
            },
            when: None,
            withheld: None,
            forgot_us: None,
            drawn: None,
            piece: None,
            said_us: None,
            caller: None,
            task: None,
        };
        let bus = self.bus.as_ref().ok_or(NO_RING)?;
        let reply = (self.places.act)(bus)
            // A call of its own each time: a drag asks again under the one ask's id, and the bus
            // answers a call id it has seen by itself.
            .and_then(|mut act| act.call(&call_id(SOURCE), &json!(request), ANSWERED_WITHIN))
            .map_err(|_| NO_RING)?;
        let reply: ActAskReply =
            serde_json::from_value(reply).map_err(|_| "the lamp's light said nonsense")?;
        match reply.why {
            None => Ok(reply.result),
            // Its part's own words, where it gave any.
            Some(why) => {
                let said = reply
                    .result
                    .as_ref()
                    .and_then(|said| said["error"].as_str());
                Err(said.map_or(why, str::to_owned))
            }
        }
    }
}

/// `system.info`'s `reset` from the controls' pins at `pins` (#2937):
/// `hold` with a `reset` line (a product lamp), `none` without (a lamp moved
/// from V1, whose pins never carry one); none for a file that can't be read
/// as an object, so the app reads it as before.
fn reset_of(pins: &std::path::Path) -> Option<&'static str> {
    let pins: serde_json::Map<String, Value> =
        serde_json::from_str(&std::fs::read_to_string(pins).ok()?).ok()?;
    Some(if pins.contains_key("reset") {
        "hold"
    } else {
        "none"
    })
}

#[derive(serde::Deserialize)]
struct Level {
    volume: u8,
    raw: u8,
    max_volume: u8,
}

impl Lamp for Real {
    fn versions(&mut self) -> Value {
        // `firmware` is what the app's About reads (Fourth on #1404): the
        // build the lamp runs now, as `build` and the ping also say (#8884).
        let build = self.build_now();
        json!({"firmware": build, "build": build, "pai-cloud": env!("CARGO_PKG_VERSION")})
    }

    fn network(&mut self) -> Value {
        let route = default_route(&read(&self.places.proc.join("net/route")));
        let (iface, gateway) = route
            .clone()
            .map_or((String::new(), String::new()), |(i, g)| (i, g.to_string()));
        let mac = if iface.is_empty() {
            String::new()
        } else {
            read(
                &self
                    .places
                    .sys
                    .join("class/net")
                    .join(&iface)
                    .join("address"),
            )
        };
        json!({
            "private_ip": route.and_then(|(_, gateway)| source_for(gateway)).map(|ip| ip.to_string()).unwrap_or_default(),
            "interface": iface,
            "mac": mac,
            "ssid": if iface.is_empty() { String::new() } else { self.wifi.ssid(&iface, Instant::now()) },
            "gateway": gateway,
        })
    }

    fn host(&mut self) -> Value {
        let uptime = read(&self.places.proc.join("uptime"))
            .split_whitespace()
            .next()
            .and_then(|seconds| seconds.parse::<f64>().ok())
            .map_or(0, |seconds| seconds as u64);
        let hostname = self.hostname();
        json!({
            "hostname": hostname,
            "device_id": self.device_id,
            "device_name": self.device_name(),
            "uptime_seconds": uptime,
            "timezone": self.timezone(),
            "language": self.language(),
        })
    }

    fn volume(&mut self) -> Result<Volume, String> {
        let bus = self.bus.as_ref().ok_or(NO_VOLUME)?;
        let answer = pai_ipc::private_call::ask(
            bus.root(),
            volume_call::VOLUME_CALL,
            volume_call::TYPE,
            volume_call::SERVER,
            SOURCE,
            &json!({"op": "call", "name": volume_call::LEVEL, "args": {}}),
            VOLUME_WAIT,
        )
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::TimedOut => "the lamp's volume control did not answer",
            _ => NO_VOLUME,
        })?;
        match answer["ok"] == true {
            true => Self::level(&answer["result"]),
            false => Err(answer["error"].as_str().unwrap_or("not done").to_owned()),
        }
    }

    fn set_volume(&mut self, volume: u8) -> Result<Volume, String> {
        let bus = self.bus.as_ref().ok_or(NO_VOLUME)?;
        let args = json!({"volume": volume});
        act_ask::call(
            bus.root(),
            SOURCE,
            pai_msgs::ActFrom::App,
            None,
            ("volume_to", &args),
            VOLUME_WAIT,
        )
        .map_err(|not| match not {
            NotDone::Said(why) => why,
            NotDone::NotAsked(why) => format!("the lamp can't change its volume now: {why}"),
            NotDone::Unknown => "the lamp did not say whether its volume changed".to_owned(),
        })
        .and_then(|result| Self::level(&result))
    }

    /// Asked of the gate, which keeps a person's mute (`gate/mute`), as the app's: a sleep or any
    /// other mute ends, and the privacy slide stays as it is. Refused when the lift can't be kept.
    fn clear_mute(&mut self) -> Result<(), String> {
        let bus = self.bus.as_ref().ok_or("the lamp's bus is not here")?;
        let ask = pai_msgs::GateMuteRequest {
            muted: false,
            reason: None,
            muted_by: None,
            by: pai_msgs::GateMuteBy::App,
        };
        let (name, stem) = (
            pai_msgs::GateMuteRequest::SERVICE,
            pai_msgs::GateMuteRequest::STEM,
        );
        pai_bus::service::Client::new_private(bus, name, stem, SOURCE)
            .and_then(|mut gate| gate.call(&call_id(SOURCE), &json!(ask), ANSWERED_WITHIN))
            .map_err(|error| format!("the lamp is still muted: {error}"))
            .and_then(|now| match now["muted"] == true {
                true => Err("the lamp's privacy slide is closed".to_owned()),
                false => Ok(()),
            })
    }

    fn mic(&mut self) -> Result<Mic, String> {
        let senses = self
            .latest(pai_msgs::GateSenses::TOPIC)
            .filter(|message| !message.expired)
            .and_then(|message| message.parse::<pai_msgs::GateSenses>().ok())
            .filter(|senses| senses.check().is_ok());
        // The gate's own word, as the slide beside it: whoever has just muted or unmuted looks here right after.
        let mute = self
            .latest(pai_msgs::VoiceMute::GATE_TOPIC)
            .and_then(|message| message.parse::<pai_msgs::VoiceMute>().ok())
            .filter(|mute| mute.muted);
        // Who or what muted it (#4332), only while muted; a voice before
        // `muted_by` still says a sleep's reason.
        let muted_by = mute.and_then(|mute| {
            mute.muted_by
                .or(mute.asleep().then_some(pai_msgs::MutedBy::Sleep))
        });
        Ok(Mic {
            muted: mute.is_some(),
            hw_switch_muted: senses.as_ref().and_then(|senses| match senses.slide() {
                pai_msgs::SlideState::Closed => Some(true),
                pai_msgs::SlideState::Open => Some(false),
                pai_msgs::SlideState::Unknown => None,
            }),
            // The gate says it once a second while it runs.
            available: senses.is_some(),
            muted_by,
            // A sleep that still listens for its name (migrate-P2): said
            // only by a voice whose `gate/muted` checks.
            hears_name: mute.is_some_and(|mute| mute.hears_name && mute.check().is_ok()),
        })
    }

    fn light(&mut self) -> Result<Light, String> {
        // The ring's own word, in its order: the next change is built on it, and the "try" page asks what changed.
        self.latest(Light::TOPICS[1])
            .filter(|message| !message.expired)
            .ok_or(NO_RING)?
            .parse::<Light>()
            .map_err(|_| "the lamp's light said something unreadable".to_owned())
    }

    /// The light whole, as the model's `light` is asked with one word of it. It ends a preview
    /// still shown, as any light of the person's does.
    fn set_light(&mut self, light: &Light) -> Result<Light, String> {
        self.ring.previewing = None;
        let args = json!({ "light": light });
        self.act(&call_id(SOURCE), ActionKind::Call, "light", args)?;
        Ok(light.clone())
    }

    /// A light with a claim, renewed as the finger drags.
    fn preview_light(&mut self, light: &Light) -> Result<(), String> {
        let going = (self.ring.previewing.take()).filter(|(_, at)| at.elapsed() < PREVIEW_HOLDS);
        let id = going.map_or_else(|| call_id(SOURCE), |(id, _)| id);
        let what = if light.on {
            light.colour.as_str()
        } else {
            "off"
        };
        let args = json!({"level": light.level, "lasts_ms": PREVIEW_HOLDS.as_millis() as u64});
        self.act(&id, ActionKind::Light, what, args)?;
        self.ring.previewing = Some((id, Instant::now()));
        Ok(())
    }

    fn health(&mut self) -> Result<Value, String> {
        let message = self
            .latest(pai_msgs::Health::TOPIC)
            .ok_or("pai-health is not reporting")?;
        let health = message
            .parse::<pai_msgs::Health>()
            .map_err(|_| "pai-health said something unreadable".to_owned())?;
        Ok(json!({
            "level": health.level,
            "message": health.message,
            "stale": message.expired,
            // Every part, worst first, and the parts never heard from, for
            // the app's Lamp health page (#7447).
            "items": health.items,
            "missing": health.missing,
        }))
    }

    fn air(&mut self) -> Result<Value, String> {
        let bus = self.bus.as_ref().ok_or("the lamp's bus is not open")?;
        let now = bus.now();
        let reading = crate::by_the_world::AIR.known(Some(bus)).map(|air| {
            let age_ms = now.monotonic_us.saturating_sub(air.at_us) / 1_000;
            (air.it, now.unix_ms.saturating_sub(age_ms), age_ms)
        });
        let health = self
            .latest(pai_msgs::Health::TOPIC)
            .and_then(|message| message.parse::<pai_msgs::Health>().ok());
        let item = health
            .as_ref()
            .and_then(|health| health.items.iter().find(|item| item.name == "air"));
        crate::air::status(
            reading.as_ref().map(|(air, at, age)| (air, *at, *age)),
            item,
        )
    }

    fn recovery(&self) -> bool {
        self.places
            .run
            .join(RECOVERY_ON.trim_start_matches("/run/"))
            .exists()
    }

    fn reset(&self) -> Option<&'static str> {
        reset_of(&self.places.etc.join("pai/controls/controls-pins.json"))
    }

    fn texting(&self) -> bool {
        self.texts.on && self.bus.is_some()
    }

    fn skill_lines(&self) -> bool {
        (self.texts.on || self.texts.skill_lines) && self.bus.is_some()
    }

    fn offline_will(&self) -> bool {
        true
    }

    fn reports(&self) -> Option<std::sync::Arc<crate::reports::Shared>> {
        self.reports.clone()
    }

    fn skills(&self) -> Option<crate::skills::Places> {
        let mut places = self.skills.clone()?;
        // Markers apply even before the first health message. The legacy
        // setting only controls the app's additional health-based check.
        let health = pai_env::var(pai_skills::NEEDS_ENVIRONMENT)
            .is_ok_and(|value| value == "on")
            .then(|| self.latest(pai_msgs::Health::TOPIC))
            .flatten()
            .and_then(|message| message.parse::<pai_msgs::Health>().ok());
        places.parts =
            pai_skills::Parts::read(std::path::Path::new(pai_skills::PARTS_DIR), health.as_ref());
        Some(places)
    }

    fn changes(&self) -> Option<std::sync::Arc<crate::settings::Changes>> {
        self.changes.clone()
    }

    fn photos(&self) -> Option<crate::photos::Place> {
        self.photos.clone()
    }

    fn faces(&self) -> Option<crate::faces::Eyes> {
        self.faces.clone()
    }

    fn schedule(&self) -> Option<&pai_schedule::door::Door> {
        self.schedule.as_ref()
    }

    fn update_page(&self) -> bool {
        self.update_page
    }

    fn restarts(&self) -> bool {
        self.restart.is_some()
    }

    fn shuts_down(&self) -> bool {
        self.shutdown.is_some()
    }

    fn harness_sign_in(&self) -> Option<crate::harness_sign_in::Place> {
        self.harness_sign_in.clone()
    }

    fn onboarding(&self) -> Option<u64> {
        match self.met() {
            Some(met) => met.ended_ms,
            None => crate::onboarding_done::acked_at(&self.onboarding_done()?),
        }
    }

    fn onboarding_done(&self) -> Option<PathBuf> {
        crate::onboarding_done::kept_in()
    }

    fn onboarding_steps(&self) -> Option<(u64, Vec<pai_msgs::OnboardingStepEnded>)> {
        let met = self.met()?;
        Some((met.began_ms?, met.steps_ended()))
    }

    fn onboarding_page(&mut self, data: &Value) -> Result<Value, String> {
        let light = self.light().ok();
        // The installed skills, read for an Add page's taps only (#6353).
        let catalogue = (data["page"] == "add")
            .then(|| self.skills())
            .flatten()
            .and_then(|places| crate::skills::list(&places).ok());
        let seen = crate::onboarding_page::Seen {
            light: light.as_ref(),
            ..Default::default()
        };
        let mut pages = crate::onboarding_page::PAGES
            .lock()
            .map_err(|_| "the page cannot be kept".to_owned())?;
        let opened = pages.open(data, seen, |id| {
            crate::onboarding_page::name_in(catalogue.as_ref()?, id)
        })?;
        pages.listen();
        Ok(opened)
    }

    fn onboarding_page_done(&mut self) -> Option<Value> {
        // No bus read on a tick with no page open.
        if !crate::onboarding_page::PAGES.lock().ok()?.is_open() {
            return None;
        }
        let light = self.light().ok();
        let (data, line) = crate::onboarding_page::PAGES
            .lock()
            .ok()?
            .due(light.as_ref(), self.bus.as_ref())?;
        if !line.is_empty() {
            crate::onboarding_page::say(self.bus.as_ref(), &line, self.language() == "en");
        }
        data
    }

    fn make_skill(&self) -> Option<PathBuf> {
        self.make_skill.clone()
    }

    fn make_skill_ready(&self) -> bool {
        crate::make_skill::is_ready()
    }

    fn services(&self) -> Option<std::sync::Arc<crate::services::Services>> {
        self.services.clone()
    }

    fn skill_secrets(&self) -> Option<std::path::PathBuf> {
        crate::skill_secrets::product()
    }

    fn share(&self) -> Option<crate::share::Store> {
        self.share.clone()
    }

    fn owner_language(&self) -> &'static str {
        self.language()
    }

    fn upload(&self) -> Option<std::sync::Arc<crate::upload::Uploads>> {
        self.upload.clone()
    }

    fn attachments(&self) -> Option<std::sync::Arc<crate::attach::Attachments>> {
        self.attachments.clone()
    }

    fn control(&self) -> Option<crate::control::Door> {
        self.control.clone()
    }

    fn consent(&self) -> Option<crate::consent::Place> {
        self.consent.clone()
    }
    fn desk_noticing(&self) -> Option<crate::consent::Place> {
        self.desk_noticing.clone()
    }
    fn privacy_light(&self) -> Option<crate::privacy_light::Place> {
        self.privacy_light.clone()
    }

    fn apps(&self) -> Option<std::sync::Arc<crate::apps::Apps>> {
        self.apps.clone()
    }

    fn update_status(&self) -> Option<pai_bus::Message> {
        self.latest(pai_msgs::UpdateStatus::TOPIC)
    }

    fn update_events(&self) -> Option<PathBuf> {
        crate::update_events::kept_in()
    }

    fn check_update(&mut self, now: Instant, retry: Option<u64>) -> Result<(), String> {
        self.update_checks.ask(self.bus.as_ref(), now, retry)
    }

    fn update_now_page(&self) -> bool {
        self.update_page && self.update_checks.now()
    }

    fn ask_update_now(&mut self, now: Instant) -> Result<(), String> {
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_millis() as u64);
        self.update_checks.ask_now(self.bus.as_ref(), now, at)
    }

    fn walk_under_way(&self) -> bool {
        self.met().is_some_and(|met| met.talking())
    }

    fn engines_page(&self) -> bool {
        self.update_page && self.update_checks.engines()
    }

    fn tasks_app(&self) -> crate::engine_default::Tasks {
        match &self.bus {
            Some(bus) => crate::engine_default::Tasks::on_bus(bus),
            None => crate::engine_default::Tasks::Socket(crate::harness_sign_in::SOCKET.into()),
        }
    }

    fn install_engine(&mut self, engine: &str, now: Instant) -> Result<(), String> {
        self.update_checks
            .ask_install(self.bus.as_ref(), engine, now)
    }

    fn restart(&mut self) -> Result<Value, String> {
        let socket = self
            .restart
            .as_deref()
            .ok_or_else(|| crate::wire::not_here("system.reboot"))?;
        ask_power(socket, pai_keeper::restart::REQUEST)
    }

    fn shut_down(&mut self) -> Result<Value, String> {
        let shutdown = self
            .shutdown
            .as_mut()
            .ok_or_else(|| crate::wire::not_here("system.shutdown"))?;
        if let Some((accepted, until)) = &shutdown.accepted
            && Instant::now() < *until
        {
            return Ok(accepted.clone());
        }
        let accepted = ask_power(&shutdown.socket, pai_keeper::restart::SHUTDOWN_REQUEST)?;
        shutdown.accepted = Some((accepted.clone(), Instant::now() + YES_KEPT));
        Ok(accepted)
    }

    fn new_run(&mut self, now_ms: u64) -> String {
        self.texts.stream.new_run(now_ms)
    }

    fn send_text(&mut self, text: &ChatIn, now_ms: u64) -> Result<(), String> {
        // Skills' lines alone (#1685) take no text: as `answer`'s switch says.
        if !self.texts.on {
            return Err(crate::wire::not_here("chat.send"));
        }
        let bus = self.bus.as_ref().ok_or(crate::chat::NOBODY)?;
        // Listened for before the text goes, so no piece of its answer is
        // missed.
        if self.texts.output.is_none() {
            self.texts.output = Some(
                bus.subscribe_typed(ChatOut::TOPIC, SOURCE, ChatOut::TYPE)
                    .map_err(|_| crate::chat::NOBODY.to_owned())?,
            );
        }
        let input = match &mut self.texts.input {
            Some(input) => input,
            empty => empty.insert(
                bus.publisher_declared(ChatIn::TOPIC, &ChatIn::declaration(), SOURCE)
                    .map_err(|_| crate::chat::NOBODY.to_owned())?,
            ),
        };
        let published = input
            .publish_json(pai_ipc::monotonic_us(), text)
            .map_err(|_| crate::chat::NOBODY.to_owned())?;
        // Nobody listening: the app is told at once, not after a minute.
        if published.delivered == 0 {
            return Err(crate::chat::NOBODY.to_owned());
        }
        self.texts.stream.acked(text, now_ms);
        Ok(())
    }

    fn unasked(&mut self, now_ms: u64, give: bool) -> crate::unasked::Heard {
        if !self.texts.on && !self.texts.skill_lines {
            return crate::unasked::Heard::default();
        }
        if self.texts.unasked.is_none()
            && let Some(bus) = self.bus.as_ref()
        {
            self.texts.unasked = bus
                .subscribe_typed(MessageOut::TOPIC, SOURCE, MessageOut::TYPE)
                .ok();
        }
        let mut heard = crate::unasked::Heard::default();
        let texts = &mut self.texts;
        if let Some(input) = texts.unasked.as_mut() {
            while let Ok(Some(message)) = input.recv(Duration::ZERO) {
                let Ok(out) = message.parse::<MessageOut>() else {
                    continue;
                };
                let header = &message.header;
                let stream = &mut texts.stream;
                let taken = texts.outbox.take(
                    (&header.source, &header.boot, header.seq),
                    &out,
                    now_ms,
                    |text| stream.unasked(text, now_ms),
                );
                heard.lines.extend(crate::unasked::dropped_line(
                    &crate::unasked::skill_of(&out.from),
                    &taken,
                ));
            }
        }
        if give {
            // Asked now, as it goes on to the broker: a yes taken back while
            // the text waited on the bus names nobody (#2562).
            let socket = texts.who_bus.as_deref();
            let said = std::cell::Cell::new(None);
            heard.due = texts.outbox.due_checked(|named| {
                let (yes, how) = crate::unasked::still_tellable(socket, named);
                said.set(Some(how));
                yes
            });
            // How the eyes answered, once each change: never a name.
            if let Some(how) = said.get()
                && texts.eyes_said != Some(how)
            {
                texts.eyes_said = Some(how);
                heard.lines.push(format!(
                    "the eyes' who service is {how} for a yes to being named"
                ));
            }
        } else {
            // The broker is away: what waits is held, with no name (#2562).
            texts.outbox.hold();
        }
        heard
            .lines
            .extend(texts.outbox.held_lines().into_iter().map(str::to_owned));
        heard
    }

    fn owe_unasked(&mut self, pieces: Vec<crate::unasked::Piece>) {
        self.texts.outbox.owe(pieces);
    }

    fn unasked_sent(&mut self) -> u64 {
        self.texts.outbox.sent()
    }

    fn devices_on(&self) -> bool {
        self.devices.is_some()
    }

    fn devices(&mut self, now_ms: u64, connected: bool) -> crate::devices::Polled {
        match (self.devices.as_mut(), self.bus.as_ref()) {
            (Some(link), Some(bus)) => link.poll(bus, now_ms, connected),
            _ => crate::devices::Polled::default(),
        }
    }

    fn devices_unsent(&mut self, req_id: &str) {
        if let Some(link) = self.devices.as_mut() {
            link.unsent(req_id);
        }
    }

    fn devices_down(&mut self, kind: &str, data: &Value) -> bool {
        match (self.devices.as_mut(), self.bus.as_ref()) {
            (Some(link), Some(bus)) => {
                link.down(bus, kind, data);
                true
            }
            _ => false,
        }
    }

    fn chat_events(&mut self, now_ms: u64) -> Vec<Value> {
        // Skills' lines alone (#1685): `chat/out`, the answers and the
        // voice's task news, is never listened for.
        if !self.texts.on {
            return Vec::new();
        }
        // Task news comes with no text asked first: listened for from the
        // start.
        if self.texts.output.is_none()
            && let Some(bus) = self.bus.as_ref()
        {
            self.texts.output = bus
                .subscribe_typed(ChatOut::TOPIC, SOURCE, ChatOut::TYPE)
                .ok();
        }
        let mut sent = Vec::new();
        if let Some(output) = self.texts.output.as_mut() {
            while let Ok(Some(message)) = output.recv(Duration::ZERO) {
                if let Ok(out) = message.parse::<ChatOut>()
                    && out.check().is_ok()
                {
                    sent.extend(self.texts.stream.piece(&out, now_ms));
                }
            }
        }
        sent.extend(self.texts.stream.due(now_ms));
        sent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_build_and_the_default_route_are_read_as_written() {
        assert_eq!(
            build(
                r#"{"installed":{"sequence":812,"commit":"460a1a1aa2b3c4d5e6f7"},"previous":null}"#
            ),
            "812+460a1a1aa2b3"
        );
        assert_eq!(build("{}"), "");
        assert_eq!(build("nonsense"), "");
        let route = "Iface\tDestination\tGateway \tFlags\tRefCnt\tUse\tMetric\tMask\n\
            wlan0\t0001A8C0\t00000000\t0001\t0\t0\t600\t00FFFFFF\n\
            wlan0\t00000000\t0101A8C0\t0003\t0\t0\t600\t00000000\n";
        assert_eq!(
            default_route(route),
            Some(("wlan0".into(), Ipv4Addr::new(192, 168, 1, 1)))
        );
        assert_eq!(default_route("Iface\tDestination\n"), None);
    }

    fn places(name: &str) -> (Places, PathBuf) {
        let root = PathBuf::from(format!("/tmp/lcl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in ["proc/sys/kernel", "proc/net", "sys/class/net/wlan0", "etc"] {
            std::fs::create_dir_all(root.join(dir)).unwrap();
        }
        std::fs::write(root.join("proc/sys/kernel/hostname"), "lamp-7f72\n").unwrap();
        std::fs::write(root.join("proc/uptime"), "86400.52 1000.0\n").unwrap();
        std::fs::write(root.join("etc/timezone"), "Asia/Ho_Chi_Minh\n").unwrap();
        (
            Places {
                act: named_act,
                proc: root.join("proc"),
                sys: root.join("sys"),
                etc: root.join("etc"),
                run: root.join("run"),
            },
            root,
        )
    }

    /// Contract 0.212: a new lamp's first talk is told to the app from what the lamp has met.
    #[test]
    fn a_first_talk_is_told_from_what_the_lamp_has_met() {
        let (places, root) = places("met");
        let bus_root = root.join("bus");
        std::fs::create_dir_all(&bus_root).unwrap();
        let bus = Bus::new(&bus_root).unwrap();
        let lamp = bare(places, Some(Bus::new(&bus_root).unwrap()), "812");
        assert!(!lamp.walk_under_way(), "a lamp set up before 0.212");
        let mut out = bus
            .publisher_declared(
                pai_msgs::SetupMeeting::TOPIC,
                &pai_msgs::SetupMeeting::declaration(),
                "setup",
            )
            .unwrap();
        let mut met = pai_msgs::SetupMeeting {
            seen_ms: Some(5),
            ..Default::default()
        };
        out.publish_json(1, &met).unwrap();
        assert!(!lamp.walk_under_way(), "nobody has talked with it");
        assert_eq!(lamp.onboarding_steps(), None);
        met.began_ms = Some(10);
        out.publish_json(2, &met).unwrap();
        assert!(lamp.walk_under_way());
        assert_eq!(lamp.onboarding(), None);
        let (walk_id, steps) = lamp.onboarding_steps().unwrap();
        assert_eq!((walk_id, steps.len()), (10, 1));
        met.ended_ms = Some(20);
        out.publish_json(3, &met).unwrap();
        // Its publisher ends once all is met: what it said stays.
        drop(out);
        assert!(!lamp.walk_under_way());
        assert_eq!(lamp.onboarding(), Some(20));
        assert_eq!(lamp.onboarding_steps().unwrap().1.len(), 4);
        let _ = std::fs::remove_dir_all(root);
    }

    /// #3020: `recovery` while `pai-setup recover` runs with its switch on,
    /// which keeps its file in its runtime folder; not otherwise.
    #[test]
    fn recovery_is_read_from_setups_file() {
        let (places, root) = places("recovery");
        let lamp = Real {
            places: places.clone(),
            bus: None,
            device_id: "d-42".into(),
            build: "812+460a1a1aa2b3".into(),
            wifi: Wifi::default(),
            ring: Ring::default(),
            texts: Texts::default(),
            reports: None,
            skills: None,
            changes: None,
            photos: None,
            faces: None,
            schedule: None,
            update_page: false,
            update_checks: Default::default(),
            restart: None,
            harness_sign_in: None,
            make_skill: None,
            share: None,
            services: None,
            control: None,
            consent: None,
            desk_noticing: None,
            privacy_light: None,
            devices: None,
            apps: None,
            upload: None,
            attachments: None,
            shutdown: None,
        };
        assert!(!lamp.recovery());
        let on = places.run.join("pai-setup-recover/on");
        std::fs::create_dir_all(on.parent().unwrap()).unwrap();
        std::fs::write(&on, "").unwrap();
        assert!(lamp.recovery());
        let _ = std::fs::remove_dir_all(root);
        assert_eq!(RECOVERY_ON, pai_setup::recover::ON_FILE);
        assert_eq!(SHUTDOWN_ENVIRONMENT, pai_setup::shutdown::SWITCH);
    }

    /// #2937: the reset the app is told, from the controls' pins: `hold`
    /// with a reset line, `none` without one (a lamp moved from V1), and
    /// nothing when the pins can't be read.
    #[test]
    fn the_reset_is_read_from_the_controls_pins() {
        let (places, root) = places("reset");
        let pins = places.etc.join("pai/controls/controls-pins.json");
        assert_eq!(reset_of(&pins), None);
        std::fs::create_dir_all(pins.parent().unwrap()).unwrap();
        std::fs::write(
            &pins,
            "{\"chip\":\"/dev/gpiochip0\",\"reset\":{\"name\":\"reset\",\"line\":100}}",
        )
        .unwrap();
        assert_eq!(reset_of(&pins), Some("hold"));
        std::fs::write(&pins, "{\"chip\":\"/dev/gpiochip0\",\"legacy_head\":true}").unwrap();
        assert_eq!(reset_of(&pins), Some("none"));
        std::fs::write(&pins, "[1]").unwrap();
        assert_eq!(reset_of(&pins), None);
        let _ = std::fs::remove_dir_all(root);
    }

    /// The caller on `act/ask` with each answer named as `pai-act`'s own in the kernel's place,
    /// `pai-act` as root here (`pai` is no user on a test machine).
    fn named_act(bus: &Bus) -> std::io::Result<pai_bus::service::Client> {
        const SERVER: &[pai_bus::Writer] = &[pai_bus::Writer::new("pai-act.service", "root")];
        named(bus, ActAskReply::SERVICE, ActAskReply::STEM, SERVER)
    }

    fn named(
        bus: &Bus,
        service: &str,
        stem: &str,
        server: &'static [pai_bus::Writer],
    ) -> std::io::Result<pai_bus::service::Client> {
        let named = move |_: Option<&pai_bus::service::Caller>| {
            Some(pai_bus::service::Caller {
                pid: 1,
                uid: 0,
                unit: Some(server[0].unit.into()),
            })
        };
        pai_bus::service::Client::new_private_from_naming(
            bus,
            service,
            stem,
            SOURCE,
            server,
            Box::new(named),
        )
    }

    /// A stand-in for the part that serves `(service, stem)` as `name`: a call for each of
    /// `answers`, its body kept.
    fn fake(
        root: &Path,
        (service, stem, name): (&str, &str, &str),
        answers: Vec<Value>,
    ) -> std::thread::JoinHandle<Vec<Value>> {
        use pai_bus::service::{Caller, Server, Writer};
        let bus = Bus::new(root).unwrap();
        let mut part = Server::bind_private_for_test(
            &bus,
            service,
            stem,
            name,
            &[Writer::new("pai-cloud.service", "root")],
            Caller {
                pid: 1,
                uid: 0,
                unit: Some("pai-cloud.service".into()),
            },
        )
        .unwrap();
        std::thread::spawn(move || {
            let mut asked = Vec::new();
            for answer in answers {
                let call = part
                    .recv(Duration::from_secs(20))
                    .unwrap()
                    .expect("a call within 20 s");
                asked.push(call.body.clone());
                part.reply(call, Ok(answer)).unwrap();
            }
            asked
        })
    }

    /// The level is read of the sound, and a change asked of the action layer as the person's
    /// own; with neither there, a plain reason.
    #[test]
    fn the_volume_is_read_of_the_sound_changed_through_the_action_layer_and_the_host_read_from_proc()
     {
        let (places, root) = places("vol");
        let bus_root = root.join("bus");
        std::fs::create_dir_all(&bus_root).unwrap();
        let level = json!({"volume": 35, "raw": 35, "max_volume": 100});
        let answer = json!({"ok": true, "result": {"level": level}});
        let sound = pai_ipc::private_call::fake_server(
            &bus_root,
            (volume_call::VOLUME_CALL, volume_call::TYPE),
            "pai-cloud.service",
            1,
            move |_| Some(answer.clone()),
        );
        let given = json!({"turn": "given", "result": {"level": level}});
        let act = pai_ipc::private_call::fake_server(
            &bus_root,
            (pai_msgs::ActAskReply::SERVICE, pai_msgs::ActAskReply::STEM),
            "pai-cloud.service",
            1,
            move |_| Some(given.clone()),
        );
        let mut lamp = Real {
            places: places.clone(),
            bus: Some(Bus::new(&bus_root).unwrap()),
            device_id: "d-42".into(),
            build: "812+460a1a1aa2b3".into(),
            wifi: Wifi::default(),
            ring: Ring::default(),
            texts: Texts::default(),
            reports: None,
            skills: None,
            changes: None,
            photos: None,
            faces: None,
            schedule: None,
            update_page: false,
            update_checks: Default::default(),
            restart: None,
            harness_sign_in: None,
            make_skill: None,
            share: None,
            services: None,
            control: None,
            consent: None,
            desk_noticing: None,
            privacy_light: None,
            devices: None,
            apps: None,
            upload: None,
            attachments: None,
            shutdown: None,
        };
        let level = Volume {
            volume: 35,
            raw: 35,
            max_volume: 100,
        };
        assert_eq!(lamp.volume(), Ok(level));
        assert_eq!(lamp.set_volume(35), Ok(level));
        assert_eq!(sound.join().unwrap()[0]["name"], "volume_level");
        let asked = act.join().unwrap();
        assert_eq!(asked[0]["from"], "app");
        assert_eq!(
            asked[0]["action"],
            json!({"kind": "call", "what": "volume_to", "args": {"volume": 35}})
        );
        assert_eq!(lamp.volume(), Err(NO_VOLUME.into()));
        assert!(lamp.set_volume(35).is_err());
        let host = lamp.host();
        assert_eq!(
            host,
            json!({"hostname": "lamp-7f72", "device_id": "d-42", "device_name": "lamp-7f72",
                "uptime_seconds": 86400, "timezone": "Asia/Ho_Chi_Minh", "language": "en"})
        );
        // The lamp's name in the app, once the person gave it one (#1959):
        // only `device_name`; the host's own name stays.
        std::fs::create_dir_all(places.etc.join("pai/setup")).unwrap();
        std::fs::write(places.etc.join("pai/setup/display-name"), "Bàn học\n").unwrap();
        let host = lamp.host();
        assert_eq!(
            (&host["device_name"], &host["hostname"]),
            (&json!("Bàn học"), &json!("lamp-7f72"))
        );
        std::fs::write(places.etc.join("pai/setup/display-name"), "\n").unwrap();
        assert_eq!(lamp.host()["device_name"], "lamp-7f72");
        assert_eq!(lamp.versions()["build"], "812+460a1a1aa2b3");
        // The app's About reads `firmware` (Fourth on #1404).
        assert_eq!(lamp.versions()["firmware"], "812+460a1a1aa2b3");
        // No bus: the microphones are unknown, health not reporting.
        assert_eq!(
            lamp.mic(),
            Ok(Mic {
                muted: false,
                hw_switch_muted: None,
                available: false,
                muted_by: None,
                hears_name: false,
            })
        );
        assert!(lamp.health().is_err());
        let _ = std::fs::remove_dir_all(root);
    }

    /// #4473: `host.language` is always said, `en` with no file (Mobile's
    /// ask 1), and `system.info` and `mic.get` are answered while the voice
    /// restarts after a new one (ask 2): neither asks the voice, only files
    /// and what the bus kept, so with the voice down on its bus both answer,
    /// the microphones as not available.
    #[test]
    fn system_info_and_the_mic_are_answered_with_the_voice_down() {
        let (places, root) = places("language");
        let bus_root = root.join("bus");
        std::fs::create_dir_all(&bus_root).unwrap();
        let mut lamp = Real {
            places: places.clone(),
            bus: Some(Bus::new(&bus_root).unwrap()),
            device_id: "d-42".into(),
            build: "812+460a1a1aa2b3".into(),
            wifi: Wifi::default(),
            ring: Ring::default(),
            texts: Texts::default(),
            reports: None,
            skills: None,
            changes: None,
            photos: None,
            faces: None,
            schedule: None,
            update_page: false,
            update_checks: Default::default(),
            restart: None,
            harness_sign_in: None,
            make_skill: None,
            share: None,
            services: None,
            control: None,
            consent: None,
            desk_noticing: None,
            privacy_light: None,
            devices: None,
            apps: None,
            upload: None,
            attachments: None,
            shutdown: None,
        };
        // A lift is the gate's to answer: with the slide closed the lamp is muted still, and says why.
        let muted = |muted| json!({"muted": muted, "kept": true});
        let (service, stem) = (
            pai_msgs::GateMuteRequest::SERVICE,
            pai_msgs::GateMuteRequest::STEM,
        );
        let gate = fake(
            &bus_root,
            (service, stem, "gate"),
            vec![muted(false), muted(true)],
        );
        assert_eq!(lamp.clear_mute(), Ok(()));
        assert_eq!(
            lamp.clear_mute(),
            Err("the lamp's privacy slide is closed".into())
        );
        let asked = json!({"muted": false, "by": "app"});
        assert_eq!(gate.join().unwrap(), [asked.clone(), asked]);
        // A retained backup must not supply the current lamp's settings.
        let backup = places.etc.join("lampOS");
        std::fs::create_dir_all(backup.join("setup")).unwrap();
        std::fs::create_dir_all(backup.join("controls")).unwrap();
        std::fs::write(backup.join("setup/display-name"), "Previous").unwrap();
        std::fs::write(backup.join("setup/language"), "vi").unwrap();
        std::fs::write(
            backup.join("controls/controls-pins.json"),
            r#"{"chip":"/dev/gpiochip0","legacy_head":true}"#,
        )
        .unwrap();
        assert_eq!(lamp.device_name(), "lamp-7f72");
        assert_eq!(lamp.reset(), None);
        let pins = places.etc.join("pai/controls/controls-pins.json");
        std::fs::create_dir_all(pins.parent().unwrap()).unwrap();
        std::fs::write(
            pins,
            r#"{"chip":"/dev/gpiochip0","reset":{"name":"reset","line":100}}"#,
        )
        .unwrap();
        assert_eq!(lamp.reset(), Some("hold"));
        let info = crate::answer::answer(&mut lamp, "system.info", &Value::Null)
            .unwrap()
            .unwrap();
        assert_eq!(info["host"]["language"], "en");
        assert_eq!(info["host"]["timezone"], "Asia/Ho_Chi_Minh");
        // Setup's kept `setup/language` (#10709's A41), not the file: a
        // file alone says nothing.
        let file = root.join(pai_setup::keys::LANGUAGE_FILE.trim_start_matches('/'));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, "ja\n").unwrap();
        assert_eq!(lamp.host()["language"], "en");
        pai_setup::language_topic::publish(lamp.bus.as_ref().unwrap(), &file).unwrap();
        let info = crate::answer::answer(&mut lamp, "system.info", &Value::Null)
            .unwrap()
            .unwrap();
        assert_eq!(info["host"]["language"], "ja");
        std::fs::write(&file, "de\n").unwrap();
        pai_setup::language_topic::publish(lamp.bus.as_ref().unwrap(), &file).unwrap();
        assert_eq!(lamp.host()["language"], "en");
        assert_eq!(
            crate::answer::answer(&mut lamp, "mic.get", &Value::Null),
            Ok(Some(
                json!({"muted": false, "hw_switch_muted": null, "available": false})
            ))
        );
        // The privacy switch as the gate tells it: a mute alone closes none.
        let mut gate = (lamp.bus.as_ref().unwrap())
            .publisher_declared(
                pai_msgs::GateSenses::TOPIC,
                &pai_msgs::GateSenses::declaration(),
                "gate",
            )
            .unwrap();
        for (why, switch) in [
            ("slide", json!(true)),
            ("muted", json!(false)),
            ("controls_gone", Value::Null),
        ] {
            gate.publish_json(1, &json!({"open": false, "why": why}))
                .unwrap();
            let mic = crate::answer::answer(&mut lamp, "mic.get", &Value::Null);
            let mic = mic.unwrap().unwrap();
            assert_eq!(mic["hw_switch_muted"], switch, "{why}");
            assert_eq!(mic["available"], true, "{why}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    /// The app's Light row on the person's light (the first builder's 10:2x on #705), asked of
    /// `pai-act` as every act is. Saved, it is the light whole, and stays. Previewed, it is a light
    /// with a claim, one ask while the finger drags and another after a save. What `pai-act`
    /// refuses is said, and so is a `pai-act` that isn't there.
    #[test]
    fn the_persons_light_and_its_preview_are_asked_of_pai_act() {
        let (places, root) = places("light");
        let bus_root = root.join("bus");
        std::fs::create_dir_all(&bus_root).unwrap();
        let mut lamp = Real {
            places,
            bus: Some(Bus::new(&bus_root).unwrap()),
            device_id: "d-42".into(),
            build: Running::default(),
            wifi: Wifi::default(),
            ring: Ring::default(),
            texts: Texts::default(),
            reports: None,
            skills: None,
            changes: None,
            photos: None,
            faces: None,
            schedule: None,
            update_page: false,
            update_checks: Default::default(),
            restart: None,
            harness_sign_in: None,
            make_skill: None,
            share: None,
            services: None,
            control: None,
            consent: None,
            desk_noticing: None,
            privacy_light: None,
            devices: None,
            apps: None,
            upload: None,
            attachments: None,
            shutdown: None,
        };
        let blue = Light::new(true, "blue", 3).unwrap();
        let pink = Light::new(true, "pink", 1).unwrap();
        let dark = Light::new(false, "pink", 1).unwrap();
        // Nobody there to ask.
        assert_eq!(lamp.light(), Err(NO_RING.to_owned()));
        assert_eq!(lamp.preview_light(&blue), Err(NO_RING.to_owned()));
        assert_eq!(lamp.set_light(&blue), Err(NO_RING.to_owned()));
        let given = json!({"turn": "given"});
        let refused = json!({"turn": "refused", "why": "refused",
            "result": {"error": "not confirmed"}});
        let act = (ActAskReply::SERVICE, ActAskReply::STEM, "act");
        let answers = vec![given.clone(), given.clone(), given.clone(), given, refused];
        let serving = fake(&bus_root, act, answers);
        assert_eq!(lamp.preview_light(&pink), Ok(()));
        assert_eq!(lamp.preview_light(&dark), Ok(()));
        assert_eq!(lamp.set_light(&blue), Ok(blue.clone()));
        assert_eq!(lamp.preview_light(&pink), Ok(()));
        assert_eq!(lamp.set_light(&blue), Err("not confirmed".to_owned()));
        let asked: Vec<ActRequest> = (serving.join().unwrap().into_iter())
            .map(|body| serde_json::from_value(body).unwrap())
            .collect();
        for request in &asked {
            request.check().unwrap();
            assert_eq!(request.from, ActFrom::App);
        }
        let of = |n: usize| {
            let action = &asked[n].action;
            (action.kind, action.what.as_str(), json!(action.args))
        };
        let lapses = json!({"level": 1, "lasts_ms": 10_000});
        assert_eq!(of(0), (ActionKind::Light, "pink", lapses.clone()));
        assert_eq!(of(1), (ActionKind::Light, "off", lapses));
        assert_eq!(of(2), (ActionKind::Call, "light", json!({ "light": blue })));
        assert_eq!(asked[0].id, asked[1].id, "one drag");
        assert_ne!(asked[1].id, asked[3].id, "a new one after a save");
        let _ = std::fs::remove_dir_all(root);
    }

    /// A stand-in `iw`: a script in a folder of its own that says `said`
    /// after `sleep` seconds.
    fn fake_iw(name: &str, said: &str, sleep: &str) -> PathBuf {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("lamp-cloud-iw-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("iw");
        std::fs::write(&path, format!("#!/bin/sh\nsleep {sleep}\necho '{said}'\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    /// Fourth on #1404: `iw` is asked within a bound, so a hung one cannot
    /// hold the runtime that drives the keepalive; it is killed, the name is
    /// empty, and nothing is asked again until the kept minute ends.
    #[test]
    fn the_wifis_name_is_asked_within_a_bound_and_kept_a_minute() {
        // An answering `iw` is given far more than the bound, so a loaded
        // machine starting the stand-in's shell slowly never fails it (El on
        // #1423: one unexplained failure in 27 runs on a busy Mac).
        let roomy = Duration::from_secs(10);
        let answering = fake_iw("answering", "\tSSID: Example Home", "0");
        assert_eq!(
            ssid(&answering, "wlan0", roomy).ok().unwrap(),
            "Example Home"
        );
        let hung = fake_iw("hung", "\tSSID: Never", "5");
        let began = Instant::now();
        let said = ssid(&hung, "wlan0", IW_WITHIN);
        assert!(said.as_ref().is_err() || said.as_ref().is_ok_and(String::is_empty));
        if let Err(mut killed) = said {
            let _ = killed.wait();
        }
        assert!(
            began.elapsed() < Duration::from_secs(2),
            "{:?}",
            began.elapsed()
        );
        assert_eq!(
            ssid(Path::new("/nonexistent/iw"), "wlan0", IW_WITHIN)
                .ok()
                .unwrap(),
            ""
        );
        // Kept a minute per interface: a hung `iw` is not asked again then.
        let mut wifi = Wifi {
            program: answering.clone(),
            within: roomy,
            ..Wifi::default()
        };
        let now = Instant::now();
        assert_eq!(wifi.ssid("wlan0", now), "Example Home");
        wifi.program = hung.clone();
        // The bound itself is shown above: here only that the name is
        // empty, at a test's 50 ms, not 500 (#1806).
        wifi.within = Duration::from_millis(50);
        // Kept: the hung `iw`, asked, would have said nothing.
        assert_eq!(
            wifi.ssid("wlan0", now + SSID_KEPT - Duration::from_secs(1)),
            "Example Home"
        );
        assert_eq!(wifi.ssid("wlan0", now + SSID_KEPT), "");
        // The killed stand-in is reaped at an ask once it is gone, and no
        // other is started while it is there: asked until it answers, not
        // after a fixed 200 ms (#1806).
        wifi.program = answering.clone();
        wifi.within = roomy;
        // Well short of the stand-in's own `sleep 5`, so one never killed
        // fails here.
        let until = Instant::now() + Duration::from_secs(2);
        while wifi.ssid("wlan1", now + SSID_KEPT).is_empty() {
            assert!(Instant::now() < until, "the killed stand-in never went");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(wifi.stuck.is_none());
        for path in [answering, hung] {
            std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
        }
    }

    /// The reviewer on #1423: after the kill, `ssid()` looks for the child
    /// for `KILL_GONE_WITHIN` and no longer. One still there (a `sleep 30`
    /// never killed stands for an `iw` asleep in the driver) is handed back
    /// in about that time, not waited for; one gone is reaped.
    #[test]
    fn a_child_still_there_after_the_kill_is_handed_back_not_waited_for() {
        let living = Command::new("sleep").arg("30").spawn().unwrap();
        let began = Instant::now();
        let mut living = gone_within(living, KILL_GONE_WITHIN).unwrap_err();
        let took = began.elapsed();
        assert!(
            took >= KILL_GONE_WITHIN && took < Duration::from_millis(500),
            "{took:?}"
        );
        assert!(matches!(living.try_wait(), Ok(None)));
        living.kill().unwrap();
        assert_eq!(gone_within(living, Duration::from_secs(5)).ok(), Some(()));
    }

    /// The reviewer on #1423: an `iw` asleep in the driver outlives its
    /// kill. It is never waited for: while it is there the name is empty at
    /// once and no other `iw` is started, and once it is gone it is reaped
    /// and `iw` is asked again. (No process here can ignore a kill, so one
    /// left running stands for it.)
    #[test]
    fn a_killed_iw_that_will_not_die_is_never_waited_for() {
        let answering = fake_iw("after-stuck", "\tSSID: Example Home", "0");
        let mut wifi = Wifi {
            program: answering.clone(),
            within: Duration::from_secs(10),
            ..Wifi::default()
        };
        wifi.stuck = Some(Command::new("sleep").arg("30").spawn().unwrap());
        let now = Instant::now();
        let began = Instant::now();
        // Not kept, not asked: empty at once, the stuck one still there.
        assert_eq!(wifi.ssid("wlan0", now), "");
        assert!(
            began.elapsed() < Duration::from_millis(100),
            "{:?}",
            began.elapsed()
        );
        assert!(wifi.stuck.is_some());
        // Gone: reaped, and `iw` is asked again.
        wifi.stuck.as_mut().unwrap().kill().unwrap();
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!(
            wifi.ssid("wlan0", now + Duration::from_secs(1)),
            "Example Home"
        );
        assert!(wifi.stuck.is_none());
        std::fs::remove_dir_all(answering.parent().unwrap()).unwrap();
    }

    /// #8874: until lamp-update says a build, and whenever what it says
    /// cannot be read, the identity names the build pai-cloud started with.
    #[test]
    fn the_identity_names_the_started_build_until_a_readable_status() {
        let (places, root) = places("started-build");
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let lamp = bare(places, Some(bus.clone()), "812+460a1a1aa2b3");
        assert_eq!(lamp.identity().version, "812+460a1a1aa2b3");
        let mut says = bus
            .publisher_declared(
                pai_msgs::UpdateStatus::TOPIC,
                &pai_msgs::UpdateStatus::declaration(),
                "update",
            )
            .unwrap();
        for unreadable in [
            json!({"running": null, "now": "idle", "last": null}),
            json!({"running": {"sequence": 813}, "now": "idle", "last": null}),
            json!({"running": {"sequence": "813", "commit": "9f00aa11bb22cc33"}, "now": "idle", "last": null}),
            json!({"running": {"sequence": 813, "commit": ""}, "now": "idle", "last": null}),
            json!({"running": {"sequence": 813, "commit": "9f00aa11bb22cc33"}, "now": "elsewhere", "last": null}),
            json!("nonsense"),
        ] {
            says.publish_json(pai_ipc::monotonic_us(), &unreadable)
                .unwrap();
            assert_eq!(lamp.identity().version, "812+460a1a1aa2b3", "{unreadable}");
        }
        let _ = std::fs::remove_dir_all(root);
    }

    /// #9608: the app's air readout from the newest `air/state`, in V1's
    /// shape; before any reading, V1's snapshot with every value null (a
    /// lamp with no sensor answers V1's `environment capability not
    /// declared` instead: `crate::air::NO_SENSOR`, tested in `air.rs`).
    #[test]
    fn the_apps_air_readout_is_the_newest_air_state_in_v1s_shape() {
        let (places, root) = places("air-readout");
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let mut lamp = bare(places, Some(bus.clone()), "812+460a1a1aa2b3");
        let asked = |lamp: &mut Real| {
            crate::answer::answer(lamp, "environment.status", &Value::Null)
                .unwrap()
                .unwrap()
        };
        let before = asked(&mut lamp);
        assert_eq!(before["state"], "starting", "{before}");
        assert_eq!(before["sample"]["co2_ppm"], Value::Null);
        bus.publisher_declared(
            pai_msgs::AirState::TOPIC,
            &pai_msgs::AirState::declaration(),
            "air",
        )
        .unwrap()
        .publish_json(
            pai_ipc::monotonic_us(),
            &json!({"pm1_0": 6.1, "pm2_5": 12.3, "pm4_0": 14.0, "pm10": 15.2, "humidity": 38.4,
                "temperature": 33.9, "co2_ppm": 812, "feel": "fine"}),
        )
        .unwrap();
        let now = asked(&mut lamp);
        assert_eq!(now["state"], "ready", "{now}");
        assert_eq!(now["stale"], false);
        assert_eq!(now["sample"]["pm2_5_ug_m3"], 12.3);
        assert_eq!(now["sample"]["co2_ppm"], 812.0);
        assert!(now["age_s"].as_f64().is_some_and(|age| age < 15.0), "{now}");
        let _ = std::fs::remove_dir_all(root);
    }

    /// Whoever has just muted or unmuted it sees that, though the world still has the word before (Reviewer 6's cases).
    #[test]
    fn the_mute_is_the_gates_newest_word_whatever_the_world_still_says() {
        let (places, root) = places("mute-order");
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let mut lamp = bare(places, Some(bus.clone()), "812+460a1a1aa2b3");
        let mute = |muted: bool| -> pai_msgs::VoiceMute {
            serde_json::from_value(json!({"muted": muted})).unwrap()
        };
        let mut gate = bus
            .publisher_declared(
                pai_msgs::VoiceMute::GATE_TOPIC,
                &pai_msgs::VoiceMute::declaration(),
                "gate",
            )
            .unwrap();
        let (topic, kind) = (
            pai_msgs::WorldState::TOPIC,
            pai_msgs::WorldState::declaration(),
        );
        let mut world = bus.publisher_declared(topic, &kind, "lamp_world").unwrap();
        for now in [false, true] {
            let at_us = pai_ipc::monotonic_us();
            let mut view = pai_world::World::new().view(at_us, false);
            view.signals.as_mut().unwrap().mute = Some(mute(!now));
            world.publish_json(at_us, &view).unwrap();
            gate.publish_json(at_us, &mute(now)).unwrap();
            assert_eq!(lamp.mic().unwrap().muted, now);
        }
        let _ = std::fs::remove_dir_all(root);
    }

    /// What the "try" page counts is what the ring did, in its order (Rooms A's cases): a world that is a word behind as the page
    /// opens, and catches up, is no light that somebody turned on; and a light turned after it opened is one, whatever the world
    /// says yet.
    #[test]
    fn the_try_page_sees_what_the_ring_did_and_not_the_world_catching_up() {
        let light = |colour: &str| Light {
            on: true,
            colour: colour.into(),
            level: 5,
        };
        for (ring_before, ring_after, world_at_open, world_after, is_done) in [
            ("blue", None, "red", "blue", false),
            ("blue", Some("blue"), "red", "blue", false),
            ("red", Some("blue"), "blue", "blue", true),
            ("red", Some("blue"), "red", "red", true),
            ("blue", Some("blue"), "blue", "blue", false),
        ] {
            let (places, root) = places("try-order");
            let dir = tempfile::tempdir().unwrap();
            let bus = Bus::new(dir.path()).unwrap();
            let mut lamp = bare(places, Some(bus.clone()), "812+460a1a1aa2b3");
            let mut ring = bus
                .publisher_declared(Light::TOPICS[1], &Light::declaration(), "ring")
                .unwrap();
            let (topic, kind) = (
                pai_msgs::WorldState::TOPIC,
                pai_msgs::WorldState::declaration(),
            );
            let mut world = bus.publisher_declared(topic, &kind, "lamp_world").unwrap();
            let mut says = |colour: &str| {
                let at_us = pai_ipc::monotonic_us();
                let mut view = pai_world::World::new().view(at_us, false);
                let it = light(colour);
                view.signals.as_mut().unwrap().now.light_kept =
                    Some(pai_msgs::SaidAt { at_us, it });
                world.publish_json(at_us, &view).unwrap();
            };
            let mut shows =
                |colour: &str| ring.publish_json(pai_ipc::monotonic_us(), &light(colour));
            shows(ring_before).unwrap();
            says(world_at_open);
            let mut pages = crate::onboarding_page::Pages::default();
            let shown = lamp.light().unwrap();
            let seen = crate::onboarding_page::Seen {
                light: Some(&shown),
                ..Default::default()
            };
            pages.open(&json!({"page": "try"}), seen, |_| None).unwrap();
            pages.listen();
            if let Some(colour) = ring_after {
                shows(colour).unwrap();
            }
            says(world_after);
            let shown = lamp.light().unwrap();
            let due = pages.due(Some(&shown), Some(&bus));
            assert_eq!(
                due.is_some(),
                is_done,
                "{ring_before} {ring_after:?} {world_at_open} {world_after}"
            );
            let _ = std::fs::remove_dir_all(root);
        }
    }

    /// #8884: the app's About (`firmware`, and `build` beside it) names the
    /// build the lamp runs now, said as the ping says it, not the one
    /// pai-cloud started with.
    #[test]
    fn the_apps_versions_name_the_build_the_lamp_runs_now() {
        let (places, root) = places("versions-now");
        let dir = tempfile::tempdir().unwrap();
        let bus = Bus::new(dir.path()).unwrap();
        let mut lamp = bare(places, Some(bus.clone()), "812+460a1a1aa2b3");
        assert_eq!(lamp.versions()["firmware"], "812+460a1a1aa2b3");
        bus.publisher_declared(
            pai_msgs::UpdateStatus::TOPIC,
            &pai_msgs::UpdateStatus::declaration(),
            "update",
        )
        .unwrap()
        .publish_json(
            pai_ipc::monotonic_us(),
            &json!({"running": {"sequence": 813, "commit": "9f00aa11bb22cc33dd44"}, "now": "idle", "last": null}),
        )
        .unwrap();
        let versions = lamp.versions();
        assert_eq!(versions["firmware"], "813+9f00aa11bb22", "{versions}");
        assert_eq!(versions["build"], "813+9f00aa11bb22", "{versions}");
        assert_eq!(versions["build"], lamp.identity().version.as_str());
        let _ = std::fs::remove_dir_all(root);
    }

    /// #8884: a status said in another boot is never taken: the build
    /// pai-cloud started with is said until lamp-update says one in this
    /// boot.
    #[test]
    fn a_status_from_another_boot_is_not_the_running_build() {
        let (places, root) = places("other-boot");
        let dir = tempfile::tempdir().unwrap();
        let before = Bus::new(dir.path()).unwrap().boot_id(Some("boot-a"));
        let mut says = before
            .publisher_declared(
                pai_msgs::UpdateStatus::TOPIC,
                &pai_msgs::UpdateStatus::declaration(),
                "update",
            )
            .unwrap();
        assert!(says.stamp_monotonic_clock());
        says.publish_json(
            pai_ipc::monotonic_us(),
            &json!({"running": {"sequence": 813, "commit": "9f00aa11bb22cc33dd44"}, "now": "idle", "last": null}),
        )
        .unwrap();
        let now = Bus::new(dir.path()).unwrap().boot_id(Some("boot-b"));
        let lamp = bare(places, Some(now), "812+460a1a1aa2b3");
        assert_eq!(lamp.identity().version, "812+460a1a1aa2b3");
        let _ = std::fs::remove_dir_all(root);
    }
}
