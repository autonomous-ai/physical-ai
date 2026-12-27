//! V1's setup routes over `axum`: `POST /api/device/setup`,
//! `GET /api/device/setup/status`, `GET /api/network`, and, with `page`, this
//! crate's page and 204 answers to the phones' sign-in checks.

use crate::{
    scan::Network,
    serve::{Accepted, Config, Phase, SetupRequest, Status, check, failure, success},
};
use axum::{
    Router,
    body::Bytes,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use std::sync::{Arc, Mutex};

pub const PAGE: &str = include_str!("page.html");

type Start = dyn Fn(Accepted) + Send + Sync;
type Scan = dyn Fn() -> std::io::Result<Vec<Network>> + Send + Sync;

pub struct Shared {
    pub config: Config,
    pub status: Arc<Mutex<Status>>,
    /// Begin a setup run in the background (V1: after a 2 s pause).
    pub start: Box<Start>,
    pub scan: Box<Scan>,
    /// One scan at a time, and its list kept for a few seconds.
    pub scanned: Mutex<Option<(std::time::Instant, Vec<Network>)>>,
    /// The last list a scan gave, the one made before the hotspot among
    /// them: answered when the radio refuses a scan while it is the hotspot
    /// (lamp-06c1, 2026-10-16: "Could not look for networks" until a few
    /// tries; V1 scans in station mode only).
    pub last_good: Mutex<Option<Vec<Network>>>,
}

/// The networks around: a list scanned within [`SCAN_KEPT`], else a new
/// scan, else the last list a scan gave. One scan at a time: a second asker
/// waits for this one's list instead of starting the radio again.
pub fn list_networks(shared: &Shared) -> std::io::Result<Vec<Network>> {
    let mut kept = shared.scanned.lock().unwrap();
    if let Some((at, list)) = kept.as_ref()
        && at.elapsed() < SCAN_KEPT
    {
        return Ok(list.clone());
    }
    match (shared.scan)() {
        Ok(list) if !list.is_empty() => {
            *kept = Some((std::time::Instant::now(), list.clone()));
            *shared.last_good.lock().unwrap() = Some(list.clone());
            Ok(list)
        }
        // Some radios as the hotspot answer with no networks rather than a
        // refusal (the fifth on #1045): a list seen before still answers.
        // Kept for SCAN_KEPT like any answer (the reviewer on #1064): a radio
        // that always answers empty is not scanned again at every poll.
        Ok(empty) => {
            let answer = shared.last_good.lock().unwrap().clone().unwrap_or(empty);
            *kept = Some((std::time::Instant::now(), answer.clone()));
            Ok(answer)
        }
        Err(error) => shared.last_good.lock().unwrap().clone().ok_or(error),
    }
}

/// Scan while nobody has asked yet, at most `tries` times `every` apart,
/// until one scan made as the hotspot works, so the page's first ask finds
/// a fresh list. Whether one did.
pub fn warm(shared: &Shared, tries: usize, every: std::time::Duration) -> bool {
    for attempt in 0..tries {
        if attempt > 0 {
            std::thread::sleep(every);
        }
        let mut kept = shared.scanned.lock().unwrap();
        // An ask already had a list scanned as the hotspot.
        if kept.as_ref().is_some_and(|(_, list)| !list.is_empty()) {
            return true;
        }
        if let Ok(list) = (shared.scan)()
            && !list.is_empty()
        {
            *kept = Some((std::time::Instant::now(), list.clone()));
            *shared.last_good.lock().unwrap() = Some(list);
            return true;
        }
    }
    false
}

/// The recovery hotspot's refusals of a request without the lamp's own key
/// (#3020): an open hotspot can be asked many times a second and the journal
/// is in RAM, so the first is said, then at most one line a minute with the
/// count since the last line (Reviewer-two on #4180). Never the key.
#[derive(Default)]
pub struct Refusals {
    said: Option<std::time::Instant>,
    unsaid: u64,
}

impl Refusals {
    pub const fn new() -> Self {
        Self {
            said: None,
            unsaid: 0,
        }
    }

    /// Count one refusal at `now`; the journal line to write, if one is due.
    pub fn refused(&mut self, now: std::time::Instant) -> Option<String> {
        self.unsaid += 1;
        if self
            .said
            .is_some_and(|said| now.duration_since(said) < REFUSALS_SAID_EVERY)
        {
            return None;
        }
        let count = std::mem::take(&mut self.unsaid);
        let first = self.said.replace(now).is_none();
        Some(if first {
            "a request without this lamp's own key was refused".into()
        } else {
            format!(
                "{count} {} without this lamp's own key refused since the last line",
                if count == 1 { "request" } else { "requests" }
            )
        })
    }
}

/// At most one refusal line this often.
pub const REFUSALS_SAID_EVERY: std::time::Duration = std::time::Duration::from_secs(60);

static REFUSALS: Mutex<Refusals> = Mutex::new(Refusals::new());

/// How long one scan's list answers before the radio is asked again.
pub const SCAN_KEPT: std::time::Duration = std::time::Duration::from_secs(5);

fn json(code: StatusCode, body: serde_json::Value) -> Response {
    (
        code,
        [(header::CACHE_CONTROL, "no-store")],
        axum::Json(body),
    )
        .into_response()
}

async fn status(State(shared): State<Arc<Shared>>) -> Response {
    let status = shared.status.lock().unwrap().clone();
    let mut answer = serde_json::to_value(&status).unwrap();
    if status.set_up_completed && status.phase == Phase::Connected {
        // Keep V1's runtime_phase. It controls a redirect to a server this lamp doesn't run.
        let start = tokio::task::spawn_blocking(|| {
            let bus = pai_bus::Bus::from_environment().ok()?;
            let world = bus.latest(pai_msgs::WorldState::TOPIC).ok()??;
            first_start(&world)
        })
        .await
        .ok()
        .flatten();
        if let Some(start) = start {
            answer["first_start"] = serde_json::json!(start);
        }
    }
    json(StatusCode::OK, success(answer))
}

/// The public setup page gets just these facts. Never copy a world snapshot to the phone.
fn first_start(message: &pai_bus::Message) -> Option<pai_msgs::FirstStart> {
    if message.expired || message.header.source != pai_msgs::WorldState::SOURCE {
        return None;
    }
    let world = message.parse::<pai_msgs::WorldView>().ok()?;
    world.check().ok()?;
    let lamp = world.lamp?;
    if lamp.meeting.is_some() {
        let mut start = lamp.first_start?;
        // The page and the lamp's own hello go by one fact: that a call is heard and can be answered (contract 0.442).
        if lamp.ready == Some(false) && start.hearing == pai_msgs::FirstHearing::Listening {
            start.hearing = pai_msgs::FirstHearing::Starting;
        }
        return Some(start);
    }
    // It has met its person: somebody called it, and it heard them. The page may be opened again after that.
    let hearing = match world.signals?.eyes_shut.map(|shut| shut.why) {
        Some(pai_msgs::EyesShutBy::Slide) => pai_msgs::FirstHearing::Slide,
        Some(pai_msgs::EyesShutBy::Mute) => pai_msgs::FirstHearing::Muted,
        _ => pai_msgs::FirstHearing::Listening,
    };
    Some(pai_msgs::FirstStart {
        hearing,
        update: None,
    })
}

async fn setup(State(shared): State<Arc<Shared>>, body: Bytes) -> Response {
    if body.len() > 16_384 {
        return json(StatusCode::BAD_REQUEST, failure("the request is too large"));
    }
    let Ok(request) = serde_json::from_slice::<SetupRequest>(&body) else {
        return json(
            StatusCode::BAD_REQUEST,
            failure("the request is not valid JSON"),
        );
    };
    // The recovery hotspot is open (#3020): only the owner's key moves a
    // set-up lamp onto another network, checked before anything else.
    let recovering = shared.status.lock().unwrap().runtime_phase == crate::recover::RECOVERING;
    if recovering
        && !crate::serve::recovery_key_matches(&request.llm_api_key, &shared.config.credential)
    {
        let line = REFUSALS.lock().unwrap().refused(std::time::Instant::now());
        if let Some(line) = line {
            eprintln!("pai-setup: recover: {line}");
        }
        return json(
            StatusCode::FORBIDDEN,
            failure("this lamp's own key is needed to set its Wi-Fi again"),
        );
    }
    let accepted = match check(&request, &shared.config) {
        Ok(accepted) => accepted,
        Err(why) => return json(StatusCode::BAD_REQUEST, failure(&why)),
    };
    // A link named but not kept leaves a line to read (Third on #1401), with
    // the fields' names only.
    if let Err(fields) = crate::serve::backend_link(&request)
        && !fields.is_empty()
    {
        eprintln!(
            "pai-setup: the request named a backend link, but {} {} missing or not valid; setup goes on without it",
            fields.join(", "),
            if fields.len() == 1 { "is" } else { "are" }
        );
    }
    {
        let mut status = shared.status.lock().unwrap();
        if status.phase == Phase::Connecting {
            return json(StatusCode::CONFLICT, failure("setup is already running"));
        }
        if status.set_up_completed {
            return json(StatusCode::CONFLICT, failure("this lamp is already set up"));
        }
        // Visible at once, before the background run begins. A last run's
        // address must not send V1's page to the wrong place.
        status.phase = Phase::Connecting;
        status.error.clear();
        status.lan_ip.clear();
    }
    (shared.start)(accepted);
    json(StatusCode::OK, success(serde_json::Value::Bool(true)))
}

async fn networks(State(shared): State<Arc<Shared>>) -> Response {
    let scan = Arc::clone(&shared);
    let listed = tokio::task::spawn_blocking(move || list_networks(&scan)).await;
    match listed {
        Ok(Ok(list)) => json(StatusCode::OK, success(serde_json::to_value(list).unwrap())),
        _ => json(
            StatusCode::SERVICE_UNAVAILABLE,
            failure("the lamp could not look for networks"),
        ),
    }
}

async fn page() -> Response {
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        PAGE,
    )
        .into_response()
}

async fn no_content() -> StatusCode {
    StatusCode::NO_CONTENT
}

pub fn router(shared: Arc<Shared>) -> Router {
    let mut router = Router::new()
        .route("/api/device/setup", post(setup))
        .route("/api/device/setup/status", get(status))
        .route("/api/network", get(networks));
    if shared.config.page {
        router = router
            .route("/", get(page))
            .route("/setup", get(page))
            // As V1's nginx: the phones' sign-in checks get 204, so no
            // sign-in sheet fights the page.
            .route("/generate_204", get(no_content))
            .route("/gen_204", get(no_content))
            .route("/hotspot-detect.html", get(no_content))
            .route("/ncsi.txt", get(no_content))
            .route("/connecttest.txt", get(no_content));
    }
    router.with_state(shared)
}

#[cfg(test)]
mod tests {
    use super::PAGE;

    #[test]
    fn first_start_only_exposes_the_live_startup_facts() {
        use pai_msgs::WorldState;
        use serde_json::json;
        let mut snapshot = json!({"people_in_view":0, "known_in_view":0,"facing_lamp":0,
            "someone_talking":false,"talking_to":"unknown","voices_recent":0,
            "conversation_open":false,"window_left_ms":0,"tasks_running":0,
            "privacy":"open","muted":false,"quiet_hours":false,"room":"quiet",
            "at_ms":1,"seq":1,"self":{"meeting":{"updating":true},
                "first_start":{"hearing":"listening","update":"checking"}},
            "news":"Private words"});
        let mut message = pai_bus::Message {
            header: pai_bus::Header {
                topic: WorldState::TOPIC.into(),
                kind: pai_bus::Kind::Latest,
                enc: pai_bus::JSON.into(),
                type_name: Some(WorldState::TYPE.into()),
                source: WorldState::SOURCE.into(),
                boot: "0123456789abcdef".into(),
                seq: 1,
                at_us: 1_000,
                at_unix_ms: 1,
                expires_ms: None,
                clock: None,
            },
            payload: serde_json::to_vec(&snapshot).unwrap(),
            gap: 0,
            publisher_restarted: false,
            expired: false,
        };
        assert_eq!(
            json!(super::first_start(&message)),
            snapshot["self"]["first_start"]
        );
        // Its microphone is open and it can't be called yet: the phone waits as its own hello does.
        for (ready, hearing) in [(false, "starting"), (true, "listening")] {
            snapshot["self"]["ready"] = json!(ready);
            message.payload = serde_json::to_vec(&snapshot).unwrap();
            let told = json!(super::first_start(&message));
            assert_eq!(told, json!({"hearing": hearing, "update": "checking"}));
        }
        message.expired = true;
        assert!(super::first_start(&message).is_none());
        message.expired = false;
        message.header.source = "other".into();
        assert!(super::first_start(&message).is_none());
        message.header.source = WorldState::SOURCE.into();
        // All of the meeting is over, and the page is opened again: it isn't told to wait.
        snapshot["self"]["meeting"] = serde_json::Value::Null;
        for (signals, hearing) in [
            (json!({"camera": true}), Some("listening")),
            (
                json!({"camera": false, "eyes_shut": {"why": "slide", "since_us": 1}}),
                Some("slide"),
            ),
            (serde_json::Value::Null, None),
        ] {
            snapshot["signals"] = signals;
            message.payload = serde_json::to_vec(&snapshot).unwrap();
            let told = super::first_start(&message).map(|start| json!(start)["hearing"].clone());
            assert_eq!(told, hearing.map(|hearing| json!(hearing)));
        }
    }

    #[test]
    fn the_phone_explains_where_to_get_a_missing_voice_key() {
        assert!(PAGE.contains(r#"aria-describedby="key-hint""#));
        assert!(PAGE.contains("Open your setup link again"));
        assert!(PAGE.contains("autonomous.ai account"));
        assert!(PAGE.contains(r#"e.message === "the lamp needs its voice key""#));
        assert!(PAGE.contains(r#"? $("key-hint").textContent"#));
        assert!(PAGE.contains(r#"if (params.get("llm_api_key")) $("key-row").hidden = true;"#));
    }

    /// #2862, #8642: the lamp's own setup page asks about reports. The box
    /// starts ticked (reports are on by default, the product owner, 25 Nov
    /// 2026), then shows what the lamp kept, read from setup's status. It
    /// sends `share_reports` only when the person changed the box, so a kept
    /// no is never turned into a yes by a box shown before the lamp answered.
    #[test]
    fn the_setup_page_starts_from_the_kept_answer_and_sends_only_a_change() {
        assert!(PAGE.contains("<input id=\"reports\" type=\"checkbox\" checked>"));
        assert!(PAGE.contains("Send health and crash reports"));
        assert!(PAGE.contains(
            "$(\"reports\").addEventListener(\"change\", () => { reportsTouched = true; });"
        ));
        assert!(PAGE.contains("$(\"reports\").checked = status.share_reports;"));
        assert!(
            PAGE.contains("share_reports: reportsTouched ? $(\"reports\").checked : undefined,")
        );
        assert_eq!(PAGE.matches("share_reports").count(), 3);
    }
}
