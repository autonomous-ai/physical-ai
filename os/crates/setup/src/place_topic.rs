//! The area a person set in the app, on the bus (`setup/place`), published where the time zone is
//! ([`crate::zone_topic`]): its name alone, never the position.
use crate::serve::Config;
use pai_bus::Bus;
use pai_msgs::{SetupPlace, owner_place};
use std::io;

/// The area kept now ([`owner_place::read`]).
pub fn read(config: &Config) -> SetupPlace {
    let kept = owner_place::read(&owner_place::beside_name(&config.name));
    SetupPlace {
        name: kept.map(|place| place.name),
    }
}

/// Publish it on `bus`, kept.
pub fn publish(bus: &Bus, config: &Config) -> io::Result<()> {
    let mut publisher =
        bus.publisher_declared(SetupPlace::TOPIC, &SetupPlace::declaration(), "setup")?;
    publisher.publish_json(pai_ipc::monotonic_us(), &read(config))?;
    Ok(())
}
