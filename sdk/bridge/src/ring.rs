//! A program's light: what it publishes on `light/request` is asked of `pai-act` (`act/ask`, kind
//! `light`, as `computer`, under the claim's own source), which alone asks `pai-light` beside the
//! lamp's own parts. A claim whose time has passed gives the light back (`settle`).
//!
//! One act id for each source while its light is held, so a renewal or a next frame is that act's
//! and takes no turn of its own. One ask at a time for a connection; of one source only the newest
//! waits, so a program that draws faster than it is answered loses frames, never order. What waits
//! when the connection ends is still asked: a light given back just before closing is given back.
use pai_ipc::act_ask;
use pai_msgs::{ActFrom, ActRequest, ActionKind, Claim, Drawn, LightRequest, StepAction};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::sync::Notify;

/// The bridge's name as it asks.
const SOURCE: &str = "bridge";
/// The verb that gives a light back.
const BACK: &str = "settle";
/// The most sources of one connection that wait at once, twice the ring's own places.
const MOST_WAITING: usize = 32;
/// The longest an ask is waited for, as a part waits for another's act.
const WITHIN: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Waiting {
    order: VecDeque<String>,
    newest: HashMap<String, LightRequest>,
    closed: bool,
}

#[derive(Default)]
struct Shared {
    waiting: Mutex<Waiting>,
    more: Notify,
}

/// One connection's lights on their way to `pai-act`.
pub(crate) struct Ring {
    shared: Arc<Shared>,
}

impl Ring {
    /// Starts the task that asks, on the bus at `root`. It ends once this is dropped and all that
    /// waits is asked.
    pub(crate) fn new(root: PathBuf) -> Self {
        let shared = Arc::new(Shared::default());
        tokio::spawn(asking(root, shared.clone()));
        Self { shared }
    }

    /// Takes one message of `light/request`, or says why it is none.
    pub(crate) fn take(&self, value: Value) -> Result<(), String> {
        let asked: LightRequest = serde_json::from_value(value).map_err(|why| why.to_string())?;
        asked.check().map_err(|why| why.0)?;
        let source = asked.claim.source.clone();
        if crate::names::under(&source).len() > Claim::SOURCE_MOST {
            return Err(format!(
                "{source} is a name of the lamp's, too long to pass on"
            ));
        }
        let mut waiting = locked(&self.shared);
        if !waiting.newest.contains_key(&source) {
            if waiting.order.len() >= MOST_WAITING {
                return Err(format!("{MOST_WAITING} lights wait already"));
            }
            waiting.order.push_back(source.clone());
        }
        waiting.newest.insert(source, asked);
        drop(waiting);
        self.shared.more.notify_one();
        Ok(())
    }
}

impl Drop for Ring {
    fn drop(&mut self) {
        locked(&self.shared).closed = true;
        self.shared.more.notify_one();
    }
}

fn locked(shared: &Shared) -> std::sync::MutexGuard<'_, Waiting> {
    shared
        .waiting
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// The act each source's light is held under, and until when.
type Held = HashMap<String, (String, u64)>;

async fn asking(root: PathBuf, shared: Arc<Shared>) {
    let mut held = Held::new();
    loop {
        let next = {
            let mut waiting = locked(&shared);
            match waiting.order.pop_front() {
                Some(source) => waiting.newest.remove(&source),
                None if waiting.closed => return,
                None => None,
            }
        };
        let Some(asked) = next else {
            shared.more.notified().await;
            continue;
        };
        let Some(clock) = pai_bus::kernel_boot_id() else {
            eprintln!("pai-bridge: a light not asked: this host names no boot");
            continue;
        };
        let request = act(&mut held, &asked, clock, pai_ipc::monotonic_us());
        let Some(request) = request else {
            eprintln!(
                "pai-bridge: a light of {} not asked: its claim doesn't hold on this clock",
                asked.claim.source
            );
            continue;
        };
        let root = root.clone();
        let done =
            tokio::task::spawn_blocking(move || act_ask::request(&root, SOURCE, &request, WITHIN))
                .await;
        match done {
            Ok(Ok(())) => {}
            Ok(Err(why)) => eprintln!("pai-bridge: a light not shown: {why:?}"),
            Err(why) => eprintln!("pai-bridge: the ask for a light was lost: {why}"),
        }
    }
}

/// The act `asked` is at `now_us`: its light under the source's held id, or the give-back of a
/// claim whose time has passed. `None` for a claim that holds on no clock of this lamp.
fn act(held: &mut Held, asked: &LightRequest, clock: &str, now_us: u64) -> Option<ActRequest> {
    let claim = &asked.claim;
    let source = crate::names::under(&claim.source);
    let holds = claim.holds_at(clock, now_us);
    if !(holds || claim.clock_id == clock && claim.until_us <= now_us) {
        return None;
    }
    let mut args = BTreeMap::from([(ActRequest::SOURCE.to_owned(), json!(source))]);
    let (id, what) = if holds {
        // The same act while its claim still holds: a renewal, or the next frame.
        let id = asked.id.clone().unwrap_or_else(|| {
            held.get(&source)
                .filter(|(_, until_us)| *until_us > now_us)
                .map_or_else(
                    || pai_ipc::actions_call::call_id(SOURCE),
                    |(id, _)| id.clone(),
                )
        });
        held.retain(|_, (_, until_us)| *until_us > now_us);
        held.insert(source, (id.clone(), claim.until_us));
        args.insert(ActRequest::PRIORITY.into(), json!(claim.priority));
        args.insert("level".into(), json!(asked.light.level));
        args.insert(
            "lasts_ms".into(),
            json!((claim.until_us - now_us).div_ceil(1_000)),
        );
        if let Some(pattern) = &asked.pattern {
            args.insert("pattern".into(), json!(pattern));
        }
        if let Some(fade_ms) = asked.fade_ms {
            args.insert("fade_ms".into(), json!(fade_ms));
        }
        if let Some(pixels) = &asked.pixels {
            args.insert("pixels".into(), json!(pixels));
        }
        let colour = asked.light.colour.clone();
        (id, if asked.light.on { colour } else { "off".into() })
    } else {
        held.remove(&source);
        (pai_ipc::actions_call::call_id(SOURCE), BACK.to_owned())
    };
    Some(ActRequest {
        id,
        at_us: now_us.max(1),
        cause: asked.cause.clone().filter(|_| holds),
        asked_by: None,
        from: ActFrom::Computer,
        withheld: None,
        forgot_us: None,
        action: StepAction {
            kind: ActionKind::Light,
            what,
            answers: None,
            args,
        },
        when: None,
        drawn: asked.drawn.clone().filter(|_| holds).map(Drawn::Light),
        work: None,
        piece: None,
        said_us: None,
        caller: None,
        task: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLOCK: &str = "boot";

    fn light(source: &str, colour: &str, until_us: u64) -> LightRequest {
        serde_json::from_value(json!({
            "claim": {"source": source, "priority": "person", "clock_id": CLOCK, "until_us": until_us},
            "light": {"on": true, "colour": colour, "level": 3},
        }))
        .unwrap()
    }

    #[test]
    fn a_light_keeps_one_act_while_it_is_held_and_is_given_back_by_settle() {
        let mut held = Held::new();
        let first = act(
            &mut held,
            &light("skill:a", "red", 9_000_000),
            CLOCK,
            1_000_000,
        )
        .unwrap();
        assert_eq!(first.check(), Ok(()));
        assert_eq!(first.from, ActFrom::Computer);
        assert_eq!(first.action.kind, ActionKind::Light);
        assert_eq!(first.action.what, "red");
        assert_eq!(
            json!(first.action.args),
            json!({"source": "skill:a", "priority": "person", "level": 3, "lasts_ms": 8_000})
        );
        let next = act(
            &mut held,
            &light("skill:a", "blue", 9_500_000),
            CLOCK,
            2_000_000,
        )
        .unwrap();
        assert_eq!(next.id, first.id);
        let other = act(
            &mut held,
            &light("skill:b", "blue", 9_000_000),
            CLOCK,
            2_000_000,
        )
        .unwrap();
        assert_ne!(other.id, first.id);
        let back = act(
            &mut held,
            &light("skill:a", "blue", 3_000_000),
            CLOCK,
            3_000_000,
        )
        .unwrap();
        assert_eq!(back.check(), Ok(()));
        assert_eq!(back.action.what, BACK);
        assert_eq!(json!(back.action.args), json!({"source": "skill:a"}));
        let after = act(
            &mut held,
            &light("skill:a", "red", 9_000_000),
            CLOCK,
            4_000_000,
        )
        .unwrap();
        assert_ne!(after.id, first.id);
    }

    #[test]
    fn a_source_that_names_the_lamp_is_asked_under_the_bridges_name() {
        let mut held = Held::new();
        let asked = act(
            &mut held,
            &light("agent:7", "red", 9_000_000),
            CLOCK,
            1_000_000,
        )
        .unwrap();
        assert_eq!(asked.check(), Ok(()));
        assert_eq!(asked.action.args["source"], "kit:agent:7");
    }

    #[test]
    fn a_claim_of_another_clock_or_too_far_ahead_is_not_asked() {
        let mut held = Held::new();
        assert!(act(&mut held, &light("skill:a", "red", 9_000_000), "other", 1).is_none());
        assert!(act(&mut held, &light("skill:a", "red", 90_000_000), CLOCK, 1).is_none());
    }
}
