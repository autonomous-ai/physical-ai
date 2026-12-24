//! The ring over the voice's worker sockets: the voice's commands as the ring knows them, and what the ring says as the
//! voice's events. The one place the two meet, so the ring's own code names nothing of the voice's.
use crate::{
    ring_wire::{RingControl, RingEvent, RingFrame},
    ring_worker::RingLink,
    transport::WorkerChannels,
    wire::{Control, WorkerEvent},
};
use std::io;

// The ring's own ceiling holds the longest directed run, and 30 s more.
const _: () = assert!(
    crate::ring_worker::MAX_RUNTIME_US
        == (crate::coordinator::MAX_DIRECTED_SECONDS + 30) * 1_000_000
);

/// Whether a ring starts held dark until the coordinator holds or releases it: the walk's switch, read at each start.
pub fn capture_barrier() -> bool {
    crate::onboarding::walk_v2::on()
}

/// The person's light while the voice waits muted ([`crate::ring_light::while_muted_from_environment`]), on the bus the
/// voice's environment names.
pub fn light_while_muted(ring: bool) -> Option<crate::ring_light::RingLight> {
    let flags = crate::bus_out::worker_arguments_from_environment();
    let root = crate::bus_out::take_root(&flags).ok()?.0;
    crate::ring_light::while_muted_from_environment(ring, root.as_deref())
}

impl From<Control> for RingControl {
    fn from(control: Control) -> Self {
        match control {
            Control::Authority { snapshot } => Self::Authority { snapshot },
            Control::RingHold { token, held } => Self::RingHold { token, held },
            Control::Stop => Self::Stop,
            Control::StartCapture
            | Control::ConnectReference { .. }
            | Control::ProviderOutputCapacity { .. }
            | Control::CheckLink
            | Control::AirSaid { .. } => Self::Foreign,
        }
    }
}

impl From<RingEvent> for WorkerEvent {
    fn from(event: RingEvent) -> Self {
        match event {
            RingEvent::Ready => Self::Ready,
            RingEvent::Ring { report } => Self::Ring { report },
            RingEvent::RingHeld {
                token,
                held,
                finished_at_us,
            } => Self::RingHeld {
                token,
                held,
                finished_at_us,
            },
            RingEvent::Fault { code } => Self::Fault { code },
        }
    }
}

impl RingLink for WorkerChannels {
    fn receive_control(&mut self) -> io::Result<Option<RingControl>> {
        Ok(self.control.receive::<Control>()?.map(Into::into))
    }
    fn receive_frame(&mut self) -> io::Result<Option<RingFrame>> {
        self.data.receive()
    }
    fn publish(&mut self, event: RingEvent) -> io::Result<()> {
        self.control.send(WorkerEvent::from(event))
    }
}
