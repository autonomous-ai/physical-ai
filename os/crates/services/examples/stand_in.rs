//! `pai-services` with an invented Google behind it: what the skills say of a calendar and a mailbox can be
//! played on a lamp with nobody's account. The links, the bus, the allow-lists, the reading and the
//! read-back before a change are the program's own; only what would go to Google is answered here, from
//! `invented.json` (or `--invented FILE`, the same form). Nothing leaves the lamp: a mail "sent" and an
//! event made, changed or cancelled is a line in `STORE/done.jsonl` and shows in the next read.
//!
//! On a lamp it takes the place of the unit's program, by a drop-in under `/run` with a store of its own,
//! so that no real link is opened: see `docs/services.md`, "An invented account".
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use jiff::{Timestamp, ToSpan as _, Zoned, civil::Weekday};
use pai_bus::{Bus, service::Client};
use pai_msgs::{ServicesReadReply, ServicesReadRequest};
use pai_services::{
    linked_asked,
    mail::{Failure, Mail, MailAsk, MailItem, Mails, Outgoing, Pick},
    net::{Call, Http, NotDone, Reply},
    read_asked,
    serve::{self, Services},
    store::{Entry, Store},
    tools,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead as _, Write as _},
    os::unix::{fs::PermissionsExt as _, net::UnixListener},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

const SCOPES: &[&str] = &[
    "https://www.googleapis.com/auth/calendar.events",
    "https://www.googleapis.com/auth/gmail.modify",
    "https://www.googleapis.com/auth/gmail.send",
];
const OWNER: &str = "owner@example.test";

/// Google, invented.
struct Google {
    events: Mutex<Vec<Value>>,
    mails: Vec<Value>,
    done: PathBuf,
}

/// The day `word` names, seen from now: today, tomorrow, the next of a weekday, or `+N` days.
fn day(word: &str, now: &Zoned) -> Option<Zoned> {
    let after = |days: i64| now.checked_add(days.days()).ok();
    let weekday = match word {
        "today" => return after(0),
        "tomorrow" => return after(1),
        "monday" => Weekday::Monday,
        "tuesday" => Weekday::Tuesday,
        "wednesday" => Weekday::Wednesday,
        "thursday" => Weekday::Thursday,
        "friday" => Weekday::Friday,
        "saturday" => Weekday::Saturday,
        "sunday" => Weekday::Sunday,
        days => return after(days.strip_prefix('+')?.parse().ok()?),
    };
    now.nth_weekday(1, weekday).ok()
}

/// An event as Google sends one, with all that makes it long.
fn event(n: usize, said: &Value, now: &Zoned) -> Option<Value> {
    let text = |key: &str| said[key].as_str().unwrap_or_default();
    let (hour, minute) = text("at").split_once(':')?;
    let start = day(text("day"), now)?
        .with()
        .hour(hour.parse().ok()?)
        .minute(minute.parse().ok()?)
        .second(0)
        .subsec_nanosecond(0)
        .build()
        .ok()?;
    let end = start
        .checked_add(said["minutes"].as_i64()?.minutes())
        .ok()?;
    let id = format!("invented{n:04}");
    let mut description = text("text").to_owned();
    if said["zoom"] == true {
        description.push_str(
            "Join Zoom Meeting\nhttps://zoom.example.test/j/88712345678?pwd=Qm9vdGhzVGVzdEludmVudGVk\n\n\
             Meeting ID: 887 1234 5678\nPasscode: 482913\n\nOne tap mobile\n+13125550100,,88712345678# US\n",
        );
    }
    let who = |name: &str| json!({"email": format!("{}@example.test", name.to_lowercase()), "displayName": name, "responseStatus": "accepted"});
    let guests: Vec<Value> = said["with"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(who)
        .collect();
    let mut event = json!({
        "kind": "calendar#event", "etag": format!("\"{n:016}\""), "id": id, "status": "confirmed",
        "htmlLink": format!("https://www.google.com/calendar/event?eid={}", URL_SAFE_NO_PAD.encode(format!("{id} {OWNER}"))),
        "created": "2026-12-01T08:00:00.000Z", "updated": "2026-12-01T08:00:00.000Z",
        "summary": text("title"),
        "creator": {"email": OWNER, "self": true}, "organizer": {"email": OWNER, "self": true},
        "start": at(&start), "end": at(&end),
        "iCalUID": format!("{id}@google.com"), "sequence": 0, "reminders": {"useDefault": true}, "eventType": "default",
    });
    if !guests.is_empty() {
        event["attendees"] = json!(guests);
    }
    for (key, value) in [("location", text("where")), ("description", &description)] {
        if !value.is_empty() {
            event[key] = json!(value);
        }
    }
    Some(event)
}

fn at(time: &Zoned) -> Value {
    json!({
        "dateTime": time.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        "timeZone": time.time_zone().iana_name().unwrap_or("UTC"),
    })
}

fn mail(n: usize, said: &Value, now: &Zoned) -> Option<Value> {
    let text = |key: &str| said[key].as_str().unwrap_or_default();
    let sent = now.checked_sub(said["hours_ago"].as_i64()?.hours()).ok()?;
    let mut labels = vec!["INBOX"];
    if said["read"] != true {
        labels.push("UNREAD");
    }
    Some(json!({
        "id": format!("{:016x}", 0x18c2_f3a4_0000_0000_u64 + n as u64), "labelIds": labels,
        "snippet": text("text").chars().take(180).collect::<String>(),
        "payload": {"mimeType": "text/plain", "headers": [
            {"name": "From", "value": text("from")},
            {"name": "Subject", "value": text("subject")},
            {"name": "Date", "value": sent.strftime("%a, %d %b %Y %H:%M:%S %z").to_string()},
        ], "body": {"data": URL_SAFE_NO_PAD.encode(text("text"))}},
    }))
}

/// Whether `mail` is one that Gmail's search `query` finds, as far as people's questions go: `from:`,
/// `subject:`, `is:unread`, and every other word anywhere in it. `newer_than:` and the like let all through.
fn finds(mail: &Value, query: &str) -> bool {
    let all = mail.to_string().to_lowercase();
    let header = |name: &str| {
        let headers = mail["payload"]["headers"].as_array();
        let one = headers
            .into_iter()
            .flatten()
            .find(|one| one["name"] == name);
        one.and_then(|one| one["value"].as_str())
            .unwrap_or_default()
            .to_lowercase()
    };
    query.to_lowercase().split_whitespace().all(|word| {
        let word = word.trim_matches(['"', '(', ')']);
        match word.split_once(':') {
            Some(("from", who)) => header("From").contains(who),
            Some(("subject", what)) => header("Subject").contains(what),
            Some(("is", "unread")) => all.contains("\"unread\""),
            Some(("is", "read")) => !all.contains("\"unread\""),
            Some(_) => true,
            None => word == "or" || all.contains(word),
        }
    })
}

/// The first `most` of `all` under `name`, and Google's word that there are more.
fn page(name: &str, all: Vec<Value>, most: usize) -> Value {
    let more = all.len() > most;
    let mut page = json!({name: all.into_iter().take(most).collect::<Vec<_>>()});
    if more {
        page["nextPageToken"] = json!("invented-next");
    }
    page
}

impl Google {
    fn new(invented: &Value, done: PathBuf) -> Self {
        // The lamp's own zone, as the reads have it.
        let zone = pai_local_time::LocalTime::zone("system");
        let now = zone.map_or_else(
            |_| Zoned::now(),
            |zone| Timestamp::now().to_zoned(zone.time_zone()),
        );
        let of = |key: &str| invented[key].as_array().cloned().unwrap_or_default();
        let events = of("events");
        let mails = of("mails");
        Self {
            events: Mutex::new(
                (events.iter().enumerate())
                    .filter_map(|(n, said)| event(n, said, &now))
                    .collect(),
            ),
            mails: (mails.iter().enumerate())
                .filter_map(|(n, said)| mail(n, said, &now))
                .collect(),
            done,
        }
    }

    fn done(&self, what: &str, of: &Value) {
        let line = json!({"at": Timestamp::now().to_string(), "what": what, "of": of});
        let kept = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.done);
        if let Err(error) = kept.and_then(|mut file| writeln!(file, "{line}")) {
            eprintln!("stand-in: not written down: {error}");
        }
    }

    fn answer(&self, call: &Call) -> (u16, Value) {
        let Ok(url) = reqwest::Url::parse(&call.url) else {
            return (400, json!({}));
        };
        let asked = |key: &str| {
            let mut pairs = url.query_pairs();
            pairs
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.into_owned())
        };
        let most = asked("maxResults")
            .and_then(|n| n.parse().ok())
            .unwrap_or(10);
        let body: Value = (call.body.as_deref())
            .and_then(|body| serde_json::from_slice(body).ok())
            .unwrap_or_default();
        let path: Vec<&str> = url.path().trim_matches('/').split('/').collect();
        let gone = || (404, json!({"error": {"code": 404, "message": "Not Found"}}));
        match (call.method.as_str(), &path[..]) {
            ("GET", ["calendar", "v3", "calendars", _, "events"]) => {
                let time = |value: &str| value.parse::<Timestamp>().ok();
                let (from, to) = (asked("timeMin"), asked("timeMax"));
                let from = from.as_deref().and_then(time);
                let to = to.as_deref().and_then(time);
                let words = asked("q").unwrap_or_default().to_lowercase();
                let of = |event: &Value, end: &str| event[end]["dateTime"].as_str().and_then(time);
                let events = self.events.lock().expect("events");
                let mut found: Vec<Value> = (events.iter())
                    .filter(|event| from.is_none_or(|from| of(event, "end") > Some(from)))
                    .filter(|event| to.is_none_or(|to| of(event, "start") < Some(to)))
                    .filter(|event| {
                        let all = event.to_string().to_lowercase();
                        words.split_whitespace().all(|word| all.contains(word))
                    })
                    .cloned()
                    .collect();
                found.sort_by_key(|event| of(event, "start"));
                (200, page("items", found, most))
            }
            ("POST", ["calendar", "v3", "calendars", _, "events"]) => {
                let mut events = self.events.lock().expect("events");
                let mut made = body;
                made["id"] = json!(format!("invented{:04}", events.len()));
                made["status"] = json!("confirmed");
                self.done("event made", &made);
                events.push(made.clone());
                (200, made)
            }
            (method, ["calendar", "v3", "calendars", _, "events", id]) => {
                let mut events = self.events.lock().expect("events");
                let Some(at) = events.iter().position(|event| event["id"] == *id) else {
                    return gone();
                };
                match method {
                    "PATCH" | "PUT" => {
                        for (key, value) in body.as_object().into_iter().flatten() {
                            events[at][key] = value.clone();
                        }
                        self.done("event changed", &events[at]);
                        (200, events[at].clone())
                    }
                    "DELETE" => {
                        self.done("event cancelled", &events[at]);
                        events.remove(at);
                        (204, Value::Null)
                    }
                    _ => (200, events[at].clone()),
                }
            }
            ("GET", ["gmail", "v1", "users", "me", "profile"]) => {
                (200, json!({"emailAddress": OWNER}))
            }
            ("GET", ["gmail", "v1", "users", "me", "messages"]) => {
                let query = asked("q").unwrap_or_default();
                let found = self.mails.iter().filter(|mail| finds(mail, &query));
                let ids: Vec<Value> = found.map(|mail| json!({"id": mail["id"]})).collect();
                (200, page("messages", ids, most))
            }
            ("GET", ["gmail", "v1", "users", "me", "messages", id]) => {
                let one = self.mails.iter().find(|mail| mail["id"] == *id);
                one.map_or_else(gone, |mail| (200, mail.clone()))
            }
            ("POST", ["gmail", "v1", "users", "me", "messages", "send"]) => {
                let raw = body["raw"]
                    .as_str()
                    .and_then(|raw| URL_SAFE_NO_PAD.decode(raw).ok());
                let raw = String::from_utf8_lossy(&raw.unwrap_or_default()).into_owned();
                self.done("mail sent", &json!(raw));
                (200, json!({"id": "18c2f3a4ffffffff", "labelIds": ["SENT"]}))
            }
            _ => {
                eprintln!(
                    "stand-in: nothing invented for {} {}",
                    call.method.as_str(),
                    url.path()
                );
                gone()
            }
        }
    }
}

impl Http for Google {
    async fn send(&self, call: Call) -> Result<Reply, NotDone> {
        let (status, body) = self.answer(&call);
        Ok(Reply {
            status,
            body: match body {
                Value::Null => Vec::new(),
                body => body.to_string().into_bytes(),
            },
            headers: Vec::new(),
        })
    }
}

/// The link is a Google sign-in, so its mail goes by Gmail's own API, above. An app password has nothing here.
struct NoImap;

impl Mail for NoImap {
    async fn login(&self, _: &str, _: &str) -> Result<(), Failure> {
        Err(Failure::Unreached)
    }
    async fn read(&self, _: &str, _: &str, _: &MailAsk) -> Result<Mails, Failure> {
        Err(Failure::Unreached)
    }
    async fn send(&self, _: &str, _: &str, _: &Outgoing) -> Result<(), Failure> {
        Err(Failure::Unreached)
    }
    async fn attachment(
        &self,
        _: &str,
        _: &str,
        _: &str,
        _: &Pick,
    ) -> Result<Option<MailItem>, Failure> {
        Err(Failure::Unreached)
    }
    async fn draft(&self, _: &str, _: &str, _: &Outgoing) -> Result<Option<u32>, Failure> {
        Err(Failure::Unreached)
    }
    async fn edit_draft(
        &self,
        _: &str,
        _: &str,
        _: u32,
        _: Option<&Outgoing>,
    ) -> Result<Option<u32>, Failure> {
        Err(Failure::Unreached)
    }
}

fn bind(path: &Path) -> io::Result<UnixListener> {
    let _ = fs::remove_file(path);
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o660))?;
    Ok(listener)
}

/// One read as `pai-control` asks it for the lamp's agent: over the bus, from the unit of that name.
fn over_the_bus(read: Value) -> Result<Value, Box<dyn std::error::Error>> {
    let bus = Bus::from_environment()?;
    let (service, stem) = (ServicesReadRequest::SERVICE, ServicesReadRequest::STEM);
    let writers = ServicesReadReply::WRITERS;
    let mut asker = Client::new_private_from(&bus, service, stem, "control", writers)?;
    let ask = ServicesReadRequest {
        line: "l-stand-in".into(),
        args: read,
        lamps_own: true,
    };
    let call = format!("stand-in-{}", std::process::id());
    Ok(asker.call(&call, &json!(ask), Duration::from_secs(45))?)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut store, mut run, mut invented) = (None, None, None);
    let mut for_skills = false;
    let mut asked = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--ask" {
            asked = args.next();
            continue;
        }
        // With no units to tell a skill's program by, as on the virtual lamp: the tools' door answers as it does `pai-skills` alone.
        if arg == "--for-skills" {
            for_skills = true;
            continue;
        }
        if arg == "--ask-bus" {
            let read = serde_json::from_str(&args.next().ok_or("a flag without its value")?)?;
            println!("{:#}", over_the_bus(read)?);
            return Ok(());
        }
        let place = match arg.as_str() {
            "--store" => &mut store,
            "--run" => &mut run,
            "--invented" => &mut invented,
            _ => {
                return Err(
                    "usage: stand_in --store DIR (--run DIR | --ask READ) [--invented FILE]".into(),
                );
            }
        };
        *place = Some(PathBuf::from(
            args.next().ok_or("a flag without its value")?,
        ));
    }
    let store = store.ok_or("--store is needed")?;
    // The real links lie there, and this would write its own over them.
    if store == Path::new(pai_services::store::DIR) {
        return Err("a store of its own, not the lamp's".into());
    }
    let invented: Value = match invented {
        Some(file) => serde_json::from_slice(&fs::read(file)?)?,
        None => serde_json::from_str(include_str!("invented.json"))?,
    };
    let links = Store(store.clone());
    for code in ["google_calendar", "gmail"] {
        let link = json!({"connector": code, "auth_type": "oauth", "access_token": "invented",
            "scopes": SCOPES, "user_email": OWNER, "credentials": {"email": OWNER}});
        links.keep(&Entry::from_set(code, &link, Timestamp::now().as_second())?)?;
    }
    let google = Google::new(&invented, store.join("done.jsonl"));
    let services = Arc::new(
        Services::new(links, google, NoImap, None)
            .in_private_room(true)
            .with_skill_reads(true),
    );
    // One read by hand, to see what comes of it: `--ask '{"service": "gmail", "what": "recent"}'`.
    if let Some(read) = asked {
        let read: Value = serde_json::from_str(&read)?;
        let call = json!({"op": "call", "name": tools::READ, "args": read}).to_string();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        println!("{:#}", runtime.block_on(services.tool(&call)));
        return Ok(());
    }
    let run = run.ok_or("--run is needed")?;
    let doors = run.join("tools");
    fs::create_dir_all(&doors)?;
    fs::set_permissions(&doors, fs::Permissions::from_mode(0o755))?;
    let calls = bind(&doors.join(tools::CALL_SOCKET))?;
    tools::write(&doors)?;
    eprintln!("stand-in: AN INVENTED ACCOUNT answers in {}", run.display());
    if for_skills {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        for stream in calls.incoming() {
            let stream = stream?;
            let mut line = String::new();
            io::BufReader::new(&stream).read_line(&mut line)?;
            let answer = runtime.block_on(services.skill_tool(&line));
            eprintln!(
                "stand-in: a skill asked {} and was told {answer}",
                line.trim()
            );
            writeln!(&stream, "{answer}")?;
        }
        return Ok(());
    }
    linked_asked::start(services.clone(), true);
    read_asked::start(services.clone(), true);
    serve::serve(calls, services, serve::Door::Tools);
    Ok(())
}
