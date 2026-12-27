//! What a hand on the head or the button asks of a person's mute, which `pai-gate` keeps: asked on
//! `gate/mute` (contract 0.19), by the mute as `gate/muted` says it when the hand came.
use pai_bus::{
    Bus,
    service::{Client, call_id},
};
use pai_msgs::{
    GateMuteBy, GateMuteReply, GateMuteRequest, MuteReason, MutedBy, TouchEvent, TouchGesture,
    TouchIntent, TouchSource, VoiceMute,
};
use std::{
    io,
    sync::mpsc::{Receiver, Sender, TryRecvError, channel},
    thread,
    time::Duration,
};

const NAME: &str = "controls";

/// What `event` asks, of a lamp whose mute was `stood` as the contact came. A short press lifts
/// any mute, a tap any but sleep: that one is no wish for its company, and gets a little light (`pai-expression`,
/// `night_light`). A hand kept on the head a second lifts sleep, or a computer's mute. A long hold
/// puts a lamp that nobody muted to sleep, also while the gate has said nothing yet: a mute is never
/// lost for that (contract 0.19).
pub fn asked(event: &TouchEvent, stood: Option<&VoiceMute>) -> Option<GateMuteRequest> {
    const UNSAID: VoiceMute = VoiceMute {
        muted: false,
        reason: None,
        muted_by: None,
        control: false,
        hears_name: false,
    };
    let stood = stood.unwrap_or(&UNSAID);
    let by = match event.source {
        TouchSource::Head => GateMuteBy::Head,
        TouchSource::Primary => GateMuteBy::Button,
        TouchSource::Reset | TouchSource::Strip => return None,
    };
    let computers_alone = stood.control && stood.muted_by.is_none() && !stood.asleep();
    let lift = match (event.source, event.gesture, event.when_quiet) {
        (TouchSource::Primary, _, TouchIntent::Stop) => stood.muted,
        (_, TouchGesture::Tap, TouchIntent::Attend) => stood.muted && !stood.asleep(),
        (TouchSource::Head, TouchGesture::Stroke, _) => stood.asleep() || computers_alone,
        _ => false,
    };
    let sleep = (!stood.muted || computers_alone)
        && matches!(
            event.when_quiet,
            TouchIntent::Sleep | TouchIntent::SoftwareMute
        );
    (event.enabled && (lift || sleep)).then(|| GateMuteRequest {
        muted: sleep,
        reason: sleep.then_some(MuteReason::Sleep),
        muted_by: sleep.then_some(MutedBy::Sleep),
        by,
    })
}

/// An ask, and the mute the hand found.
type Ask = (GateMuteRequest, Option<VoiceMute>);

/// Asks the gate, on a thread of its own: reading the hands never waits for it.
pub struct Asker {
    bus: Bus,
    /// The contact felt now, and the mute as it stood when it came: none while the gate has said none.
    contact: Option<(TouchSource, u64, Option<VoiceMute>)>,
    asks: Sender<Ask>,
}

impl Asker {
    pub fn start(bus: &Bus) -> io::Result<Self> {
        let (asks, taken) = channel();
        let of = bus.clone();
        thread::Builder::new()
            .name("mute-ask".into())
            .spawn(move || ask_each(&of, &taken))?;
        Ok(Self {
            bus: bus.clone(),
            contact: None,
            asks,
        })
    }

    /// `ask`, whatever the mute is: a hand played by a scene.
    pub fn ask(&self, ask: GateMuteRequest) {
        let _ = self.asks.send((ask, None));
    }

    /// One event of the hands.
    pub fn felt(&mut self, event: &TouchEvent) {
        let contact = (event.source, event.contact_id);
        if (self.contact.as_ref()).is_none_or(|(source, id, _)| (*source, *id) != contact) {
            let said = self.bus.latest(VoiceMute::GATE_TOPIC).ok().flatten();
            self.contact = Some((contact.0, contact.1, said.as_ref().and_then(read)));
        }
        if let Some((_, _, stood)) = &self.contact
            && let Some(ask) = asked(event, stood.as_ref())
        {
            let _ = self.asks.send((ask, *stood));
        }
    }
}

fn read(said: &pai_bus::Message) -> Option<VoiceMute> {
    (said.parse::<VoiceMute>().ok()).filter(|said| said.check().is_ok())
}

/// Asks what waits, the newest alone when several do. One the gate didn't take is asked again when the
/// gate next says its mute: a mute until it is taken, a lift only while the mute is the one the hand
/// found.
fn ask_each(bus: &Bus, asks: &Receiver<Ask>) {
    // How long the gate's word is good for: silent for longer, it is taken as gone.
    let good_for = VoiceMute::declaration()
        .lifespan()
        .expect("gate/muted is good for a time");
    let mut client: Option<Client> = None;
    while let Ok(ask) = asks.recv() {
        let (mut ask, mut stood) = asks.try_iter().last().unwrap_or(ask);
        loop {
            match ask_gate(bus, &mut client, &ask, good_for) {
                Ok(reply) => {
                    eprintln!(
                        "pai-controls: {:?} asked muted={}: the gate has muted={}{}",
                        ask.by,
                        ask.muted,
                        reply.muted,
                        if reply.kept {
                            ""
                        } else {
                            ", not on the disk yet"
                        }
                    );
                    break;
                }
                Err(error) => {
                    client = None;
                    eprintln!(
                        "pai-controls: {:?} asked muted={}, not taken: {error}",
                        ask.by, ask.muted
                    );
                }
            }
            let now = next_word(bus, good_for);
            let mut newer = None;
            loop {
                match asks.try_recv() {
                    Ok(ask) => newer = Some(ask),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => return,
                }
            }
            match newer {
                Some(newer) => (ask, stood) = newer,
                None if !ask.muted && stood.is_some() && now.is_some() && now != stood => break,
                None => {}
            }
        }
    }
}

/// The gate's mute as it next says it; none when it is silent for as long as its word is good.
fn next_word(bus: &Bus, good_for: Duration) -> Option<VoiceMute> {
    let mut said = bus
        .subscribe_typed(VoiceMute::GATE_TOPIC, NAME, VoiceMute::TYPE)
        .ok()?;
    let _ = said.latest();
    said.recv(good_for).ok().flatten().as_ref().and_then(read)
}

fn ask_gate(
    bus: &Bus,
    client: &mut Option<Client>,
    ask: &GateMuteRequest,
    limit: Duration,
) -> io::Result<GateMuteReply> {
    let client = match client {
        Some(client) => client,
        None => client.insert(Client::new_private(
            bus,
            GateMuteRequest::SERVICE,
            GateMuteRequest::STEM,
            NAME,
        )?),
    };
    let reply = client.call(&call_id(NAME), &serde_json::to_value(ask)?, limit)?;
    Ok(serde_json::from_value(reply)?)
}

#[cfg(test)]
mod tests;
