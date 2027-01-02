//! The time zone a person gave the lamp, on the bus (`setup/zone`), published where the owner's
//! language is ([`crate::language_topic`]): at each start of the lamp and after each change.
use crate::serve::{Config, ZONE_BY_A_PERSON};
use pai_bus::Bus;
use pai_msgs::SetupZone;
use std::fs;
use std::io;

/// The zone a person gave: what setup itself wrote into `zone.env`, while the system still goes
/// by it. None for the zone install wrote there from the image's.
pub fn read(config: &Config) -> SetupZone {
    let zone = fs::read_to_string(&config.zone_env).ok().and_then(|text| {
        if !text
            .lines()
            .any(|line| line.starts_with('#') && line.ends_with(ZONE_BY_A_PERSON))
        {
            return None;
        }
        let zone = text
            .lines()
            .find_map(|line| line.strip_prefix("PAI_ZONE="))?;
        let system = fs::read_to_string(&config.timezone_file).ok()?;
        (system.trim() == zone).then(|| zone.to_owned())
    });
    let said = SetupZone { zone };
    said.check()
        .map_or_else(|_| SetupZone::default(), |()| said)
}

/// Publish it on `bus`, kept; what was published.
pub fn publish(bus: &Bus, config: &Config) -> io::Result<SetupZone> {
    let zone = read(config);
    let mut publisher =
        bus.publisher_declared(SetupZone::TOPIC, &SetupZone::declaration(), "setup")?;
    publisher.publish_json(pai_ipc::monotonic_us(), &zone)?;
    Ok(zone)
}
