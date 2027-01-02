//! The air around the lamp (`pai-air`, `docs/air.md`): what the SEN63C
//! measures, and how the air would feel to a person at the desk.
use crate::Invalid;
use pai_bus::{Declaration, Kind};
use serde::{Deserialize, Serialize};
use std::time::Duration;

/// How stuffy the air is, from its carbon dioxide. People begin to feel a
/// room as stuffy, and to tire, from about 1,000 to 1,400 ppm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AirFeel {
    /// Under 800 ppm.
    Fresh,
    /// 800 to under 1,200 ppm.
    Fine,
    /// 1,200 to under 2,000 ppm: a window would help.
    Stuffy,
    /// 2,000 ppm or more.
    VeryStuffy,
    /// The sensor gave no carbon dioxide yet.
    Unknown,
}

impl AirFeel {
    /// How far under a feel's lower edge the CO2 falls before the air feels better: V1's CO2 comfort hysteresis
    /// (`robots/lamp/docs/environment-sensing.md`, `co2_ppm.comfort.hysteresis`). Stuffy from 1,200 ppm is fine again
    /// under 1,050. On Kai (lamp-52e6) on 29 Dec, readings every 5 s around 1,200 ppm flipped fine and stuffy within a
    /// minute.
    pub const BAND_PPM: u16 = 150;

    pub fn of_co2(ppm: Option<u16>) -> Self {
        match ppm {
            None => Self::Unknown,
            Some(p) if p < 800 => Self::Fresh,
            Some(p) if p < 1_200 => Self::Fine,
            Some(p) if p < 2_000 => Self::Stuffy,
            Some(_) => Self::VeryStuffy,
        }
    }

    /// The feel `ppm` gives after `before`, the feel told last: worse at once, better only [`Self::BAND_PPM`] under
    /// its edge.
    pub fn of_co2_after(ppm: Option<u16>, before: Option<Self>) -> Self {
        let eased = Self::of_co2(ppm.map(|ppm| ppm.saturating_add(Self::BAND_PPM)));
        if before == Some(eased) {
            eased
        } else {
            Self::of_co2(ppm)
        }
    }
}

/// What stands out about the fine dust alone (the bands in `docs/air.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AirDust {
    NotElevated,
    Dusty,
}

impl AirDust {
    /// Upper edge of the ordinary PM2.5 band in `docs/air.md`, in µg/m³.
    pub const DUSTY_ABOVE: f32 = 35.0;

    /// The present concentration as a multiple of the very same mark as the label.
    pub fn times_mark(ug_m3: Option<f32>) -> Option<f32> {
        ug_m3.map(|pm| pm / Self::DUSTY_ABOVE)
    }

    pub fn of_pm2_5(ug_m3: Option<f32>) -> Option<Self> {
        ug_m3.map(|pm| {
            if pm > Self::DUSTY_ABOVE {
                Self::Dusty
            } else {
                Self::NotElevated
            }
        })
    }
}

/// What the air sensor read last (`air/state`). Each value is absent while
/// the sensor says it does not know it yet (just after it starts).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct AirState {
    /// Mass concentration of airborne particles under 1 µm in diameter, in µg/m³.
    pub pm1_0: Option<f32>,
    /// Mass concentration of airborne particles under 2.5 µm in diameter, in µg/m³.
    pub pm2_5: Option<f32>,
    /// Mass concentration of airborne particles under 4 µm in diameter, in µg/m³.
    pub pm4_0: Option<f32>,
    /// Mass concentration of airborne particles under 10 µm in diameter, in µg/m³.
    pub pm10: Option<f32>,
    /// Relative humidity in percent at the sensor inside the base.
    pub humidity: Option<f32>,
    /// Air temperature in degrees Celsius inside the base, where heat from the robot can
    /// raise the reading above room temperature.
    pub temperature: Option<f32>,
    /// Carbon dioxide concentration in parts per million.
    pub co2_ppm: Option<u16>,
    /// How stuffy the air feels based on carbon dioxide alone, or `unknown` before the
    /// first reading.
    pub feel: AirFeel,
    /// `dusty` when `pm2_5` exceeds 35 and `not_elevated` otherwise, independent of CO₂.
    /// Absent before a reading or on older publishers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dust: Option<AirDust>,
    /// Ratio of `pm2_5` to the lamp's dust reference of 35, so a reading of 70 gives 2.
    /// Absent before a reading or on older publishers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pm2_5_times_dust_mark: Option<f32>,
}

impl AirState {
    pub const TYPE: &str = "pai_msgs/AirState";
    pub const VERSION: u32 = 1;
    pub const TOPIC: &str = "air/state";

    /// The newest reading replaces the one before, every five seconds.
    pub fn declaration() -> Declaration {
        Declaration::new(Self::TYPE, Self::VERSION, Kind::Latest).every(Duration::from_secs(5))
    }

    pub fn check(&self) -> Result<(), Invalid> {
        for (name, value, high) in [
            ("pm1_0", self.pm1_0, 1_000.0),
            ("pm2_5", self.pm2_5, 1_000.0),
            ("pm4_0", self.pm4_0, 1_000.0),
            ("pm10", self.pm10, 1_000.0),
            ("humidity", self.humidity, 100.0),
        ] {
            if let Some(v) = value
                && !(v.is_finite() && (0.0..=high).contains(&v))
            {
                return Err(Invalid(format!("{name} is {v}: from 0 to {high}")));
            }
        }
        if let Some(t) = self.temperature
            && !(t.is_finite() && (-40.0..=125.0).contains(&t))
        {
            return Err(Invalid(format!("temperature is {t}: from -40 to 125")));
        }
        if self.pm2_5_times_dust_mark.is_some()
            && self.pm2_5_times_dust_mark != AirDust::times_mark(self.pm2_5)
        {
            return Err(Invalid(
                "pm2_5_times_dust_mark does not follow pm2_5".into(),
            ));
        }
        if self.dust.is_some() && self.dust != AirDust::of_pm2_5(self.pm2_5) {
            return Err(Invalid("dust does not follow pm2_5".into()));
        }
        // Its band or, still within [`AirFeel::BAND_PPM`] under that one's edge, the one above it.
        let eased = (self.co2_ppm).map(|ppm| ppm.saturating_add(AirFeel::BAND_PPM));
        if self.feel != AirFeel::of_co2(self.co2_ppm) && self.feel != AirFeel::of_co2(eased) {
            return Err(Invalid("feel does not follow co2_ppm".into()));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_air_is_its_readings_and_how_it_feels() {
        let air = AirState {
            pm1_0: Some(88.8),
            pm2_5: Some(92.5),
            pm4_0: Some(92.5),
            pm10: Some(92.5),
            humidity: Some(31.7),
            temperature: Some(33.0),
            co2_ppm: Some(1_931),
            feel: AirFeel::Stuffy,
            dust: Some(AirDust::Dusty),
            pm2_5_times_dust_mark: AirDust::times_mark(Some(92.5)),
        };
        let text = serde_json::to_string(&air).unwrap();
        assert!(text.contains("\"feel\":\"stuffy\""), "{text}");
        assert_eq!(serde_json::from_str::<AirState>(&text).unwrap(), air);
        assert_eq!(air.check(), Ok(()));
        let wrong_dust = AirState {
            dust: Some(AirDust::NotElevated),
            ..air
        };
        assert!(wrong_dust.check().is_err());
        let wrong = AirState {
            feel: AirFeel::Fresh,
            ..air
        };
        assert!(wrong.check().is_err());
        // Still stuffy within the band under its edge, and no further.
        let held = |co2_ppm| AirState {
            co2_ppm: Some(co2_ppm),
            ..air
        };
        assert_eq!(held(1_051).check(), Ok(()));
        assert!(held(1_049).check().is_err());
        let odd = AirState {
            humidity: Some(140.0),
            ..air
        };
        assert!(odd.check().unwrap_err().0.contains("humidity"));
        let declared = AirState::declaration();
        assert_eq!(
            (declared.kind, declared.period()),
            (Kind::Latest, Some(Duration::from_secs(5)))
        );
    }

    #[test]
    fn stuffiness_follows_carbon_dioxide() {
        assert_eq!(AirFeel::of_co2(None), AirFeel::Unknown);
        assert_eq!(AirFeel::of_co2(Some(450)), AirFeel::Fresh);
        assert_eq!(AirFeel::of_co2(Some(800)), AirFeel::Fine);
        assert_eq!(AirFeel::of_co2(Some(1_200)), AirFeel::Stuffy);
        assert_eq!(AirFeel::of_co2(Some(2_000)), AirFeel::VeryStuffy);
        let stuffy = Some(AirFeel::Stuffy);
        assert_eq!(AirFeel::of_co2_after(Some(1_051), stuffy), AirFeel::Stuffy);
        assert_eq!(AirFeel::of_co2_after(Some(1_049), stuffy), AirFeel::Fine);
        assert_eq!(
            AirFeel::of_co2_after(Some(1_199), Some(AirFeel::Fine)),
            AirFeel::Fine
        );
        assert_eq!(
            AirFeel::of_co2_after(Some(1_200), Some(AirFeel::Fine)),
            AirFeel::Stuffy
        );
        assert_eq!(AirFeel::of_co2_after(None, stuffy), AirFeel::Unknown);
    }
}
