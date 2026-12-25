//! The paired computers' mute (`listen.set`, docs/control.md, "Turns and listening"), which `pai-gate`
//! keeps beside a person's own: asked on `gate/mute` as a computer's, so its lift lifts no more than that.
//! It holds while any computer holds it, and goes with the last one: a computer gone never leaves the lamp
//! deaf. A person's hand at the lamp lifts it, and each computer that held it is told.
use crate::parts::{Events, MUTE_BEING_TAKEN, NO_MUTE};
use crate::protocol::{Error, ErrorCode};
use crate::session::Reply;
use pai_bus::{Bus, Subscriber, service::Client};
use pai_msgs::{GateMuteBy, GateMuteReply, GateMuteRequest, VoiceMute};
use serde_json::json;
use std::{
    collections::HashMap,
    io,
    sync::{Arc, Mutex},
    thread,
};

const NAME: &str = "control";
/// Why a computer's mute ended without its asking.
pub const LIFTED: &str = "lifted at the lamp";

/// A computer's mute.
struct Hold {
    /// The `listen.set` that asked for it.
    re: u64,
    /// The gate has answered it.
    taken: bool,
}

#[derive(Default)]
struct State {
    holds: HashMap<String, Hold>,
    /// The last computer went, and the gate has not lifted the mute yet.
    let_go: bool,
    /// The gate has said the computers' mute since it was last asked for.
    said: bool,
}

#[derive(Clone)]
pub struct ComputersMute {
    bus: Bus,
    state: Arc<Mutex<State>>,
    /// One ask at a time, in the order they came: the lock is held until the gate has answered.
    asking: Arc<Mutex<u64>>,
}

impl ComputersMute {
    /// Asked of the gate on `bus`; `said` is `gate/muted`, read by a thread of its own.
    pub fn start(bus: &Bus, said: Subscriber, events: Events) -> io::Result<Self> {
        let mute = Self {
            bus: bus.clone(),
            state: Arc::default(),
            asking: Arc::default(),
        };
        let watching = mute.clone();
        thread::Builder::new()
            .name("computers-mute".into())
            .spawn(move || watching.watch(said, &events))?;
        Ok(mute)
    }

    /// `listen.set`: `false` holds `client`'s mute, answered once the gate has it; `true` lets it go, and
    /// asks the lift when no other computer holds one.
    pub fn listen(&self, client: &str, re: u64, on: bool) -> Result<Reply, Error> {
        let mut state = self.state.lock().expect("computers' mute");
        match state.holds.get(client).map(|hold| hold.taken) {
            Some(false) => return Err(Error::new(ErrorCode::Busy, MUTE_BEING_TAKEN)),
            Some(true) if !on => return Ok(Reply::Now(json!({"mute": "held"}))),
            Some(true) => {
                state.holds.remove(client);
                if !state.holds.is_empty() {
                    return Ok(Reply::Now(json!({"mute": "lifted"})));
                }
            }
            // One an earlier run of this program held is still there: this lifts it.
            None if on && (state.holds.is_empty() && self.computers_now()) => {}
            None if on => return Ok(Reply::Now(json!({"mute": "nothing_held"}))),
            None => {
                state
                    .holds
                    .insert(client.to_owned(), Hold { re, taken: false });
                state.let_go = false;
                drop(state);
                let (mute, client) = (self.clone(), client.to_owned());
                return Ok(Reply::Later(Box::new(move || mute.take(&client, re))));
            }
        }
        state.let_go = true;
        drop(state);
        let mute = self.clone();
        Ok(Reply::Later(Box::new(move || {
            mute.let_go().map_err(refused)?;
            Ok(json!({"mute": "lifted"}))
        })))
    }

    /// `client` is gone, and its mute with it.
    pub fn gone(&self, client: &str) {
        let mut state = self.state.lock().expect("computers' mute");
        if state.holds.remove(client).is_none() || !state.holds.is_empty() {
            return;
        }
        state.let_go = true;
        drop(state);
        let mute = self.clone();
        thread::spawn(move || {
            if let Err(error) = mute.let_go() {
                eprintln!(
                    "pai-control: the mute of {NAME}'s computers can't be let go yet: {error}"
                );
            }
        });
    }

    fn take(&self, client: &str, re: u64) -> Result<serde_json::Value, Error> {
        let mut number = self.asking.lock().expect("one ask at a time");
        self.state.lock().expect("computers' mute").said = false;
        let asked = self.ask(&mut number, true);
        let mut state = self.state.lock().expect("computers' mute");
        let ours = (state.holds.get_mut(client)).filter(|hold| hold.re == re && !hold.taken);
        match (asked, ours) {
            (Ok(_), Some(hold)) => {
                hold.taken = true;
                Ok(json!({"mute": "held"}))
            }
            (Ok(_), None) => {
                // Gone while the gate took it.
                state.let_go = state.holds.is_empty();
                drop(state);
                drop(number);
                let _ = self.let_go();
                Err(Error::new(
                    ErrorCode::Refused,
                    "this computer went as its mute was taken",
                ))
            }
            (Err(error), ours) => {
                if ours.is_some() {
                    state.holds.remove(client);
                }
                Err(refused(error))
            }
        }
    }

    /// The lift, unless a computer holds a mute again.
    fn let_go(&self) -> io::Result<()> {
        let mut number = self.asking.lock().expect("one ask at a time");
        if !self.state.lock().expect("computers' mute").let_go {
            return Ok(());
        }
        self.ask(&mut number, false)?;
        self.state.lock().expect("computers' mute").let_go = false;
        Ok(())
    }

    fn ask(&self, number: &mut u64, muted: bool) -> io::Result<GateMuteReply> {
        *number += 1;
        let ask = GateMuteRequest {
            muted,
            reason: None,
            muted_by: None,
            by: GateMuteBy::Computer,
        };
        // Silent for longer than its word is good, the gate is taken as gone.
        let good_for =
            (VoiceMute::declaration().lifespan()).expect("gate/muted is good for a time");
        let mut client = Client::new_private(
            &self.bus,
            GateMuteRequest::SERVICE,
            GateMuteRequest::STEM,
            NAME,
        )?;
        let reply = client.call(&number.to_string(), &serde_json::to_value(ask)?, good_for)?;
        Ok(serde_json::from_value(reply)?)
    }

    /// Whether the gate says a computer's mute now.
    fn computers_now(&self) -> bool {
        (self.bus.latest(VoiceMute::GATE_TOPIC).ok().flatten())
            .and_then(|said| said.parse::<VoiceMute>().ok())
            .is_some_and(|said| said.check().is_ok() && said.control)
    }

    /// The gate's mute, each time it is said: a lift nobody here asked is told to the computers that
    /// held it, and a mute let go that still stands is let go again.
    fn watch(&self, mut said: Subscriber, events: &Events) {
        let good_for =
            (VoiceMute::declaration().lifespan()).expect("gate/muted is good for a time");
        loop {
            let message = match said.recv(good_for) {
                Ok(Some(message)) => message,
                Ok(None) => continue,
                Err(error) => {
                    eprintln!("pai-control: gate/muted can't be read: {error}");
                    return;
                }
            };
            let Some(now) = (message.parse::<VoiceMute>().ok()).filter(|said| said.check().is_ok())
            else {
                continue;
            };
            let mut state = self.state.lock().expect("computers' mute");
            if now.control {
                state.said = true;
                if state.let_go {
                    drop(state);
                    let _ = self.let_go();
                }
                continue;
            }
            if !std::mem::take(&mut state.said) {
                continue;
            }
            let told: Vec<(String, u64)> = (state.holds.iter())
                .filter(|(_, hold)| hold.taken)
                .map(|(client, hold)| (client.clone(), hold.re))
                .collect();
            state.holds.retain(|_, hold| !hold.taken);
            drop(state);
            for (client, re) in told {
                eprintln!("pai-control: {client}'s mute was {LIFTED}");
                events(
                    &client,
                    json!({"ev": "done", "re": re, "how": "cut_short", "why": LIFTED}),
                );
            }
        }
    }
}

fn refused(error: io::Error) -> Error {
    Error::new(ErrorCode::Refused, format!("{NO_MUTE}: {error}"))
}

#[cfg(test)]
mod tests;
