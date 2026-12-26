//! The line with a place to turn, for where the lamp is and the language it speaks.

/// The care lines as shipped, kept by the safety reader
/// (`deploy/character/care-lines.json`): the lamp's fallback when its
/// installed copy is missing or broken.
pub const SHIPPED: &str = include_str!("../../../deploy/character/care-lines.json");

/// The care lines: each region's by language, and the default for a region
/// with no entry or not known.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct CareLines {
    regions: std::collections::BTreeMap<String, Region>,
    default: Region,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct Region {
    lines: std::collections::BTreeMap<String, String>,
}

impl CareLines {
    /// The lines in `text`, if it is a file of them with an English default.
    pub fn parse(text: &str) -> Option<Self> {
        let lines: Self = serde_json::from_str(text).ok()?;
        let usable = |line: &String| !line.trim().is_empty();
        (lines.default.lines.get("en").is_some_and(usable)
            && lines
                .regions
                .values()
                .all(|region| !region.lines.is_empty() && region.lines.values().all(usable)))
        .then_some(lines)
    }

    /// The lines as shipped.
    pub fn shipped() -> Self {
        Self::parse(SHIPPED).expect("the shipped care lines parse")
    }

    /// The lines in `text`, else the shipped ones: a broken or missing
    /// copy still gives a line.
    pub fn or_shipped(text: Option<&str>) -> Self {
        text.and_then(Self::parse).unwrap_or_else(Self::shipped)
    }

    /// The line for a lamp in `region` (as `/var/lib/pai-cloud/region`
    /// says it; `None` when not known) speaking `language` (`en`, `vi`,
    /// …). A known region's own line, in the language or else in English,
    /// is never replaced by the default; only a region with no entry gets
    /// the default, in the language or else in English.
    pub fn line(&self, region: Option<&str>, language: &str) -> &str {
        fn in_language<'a>(region: &'a Region, language: &str) -> Option<&'a str> {
            region
                .lines
                .get(language)
                .or_else(|| region.lines.get("en"))
                .or_else(|| region.lines.values().next())
                .map(String::as_str)
        }
        region
            .map(|region| region.trim().to_ascii_uppercase())
            .and_then(|region| self.regions.get(&region))
            .and_then(|region| in_language(region, language))
            .or_else(|| in_language(&self.default, language))
            .unwrap_or_default()
    }
}

/// The file pai-cloud keeps its placement in (`CN` or empty).
pub const REGION_FILE_ENVIRONMENT: &str = "PAI_REGION_FILE";

/// Sets the region by hand, two letters (`US`, `VN`, `CN`, …): before
/// anything else (the lamp's set time zone may not say where it is).
pub const REGION_ENVIRONMENT: &str = "PAI_CARE_REGION";

/// A copy of the lines to read in place of the shipped ones, kept by the
/// safety reader: a line corrected without a release. Missing or broken:
/// the shipped lines.
pub const FILE_ENVIRONMENT: &str = "PAI_CARE_LINES_FILE";

/// Where [`FILE_ENVIRONMENT`] points when unset.
pub const FILE: &str = "/etc/pai/voice/care-lines.json";

impl CareLines {
    /// The lines the lamp says: its installed copy ([`FILE_ENVIRONMENT`])
    /// if it is a good one, else the shipped ones.
    pub fn installed() -> Self {
        let path =
            pai_env::var_os(FILE_ENVIRONMENT).unwrap_or_else(|| std::ffi::OsString::from(FILE));
        Self::or_shipped_whole(std::fs::read_to_string(path).ok().as_deref())
    }

    /// [`Self::or_shipped`], and a copy that lacks a region the shipped
    /// lines have is not a good one: a US lamp is never given the default
    /// because a region went missing (the safety read's P3 on #7752).
    pub fn or_shipped_whole(text: Option<&str>) -> Self {
        let shipped = Self::shipped();
        text.and_then(Self::parse)
            .filter(|lines| {
                shipped
                    .regions
                    .keys()
                    .all(|region| lines.regions.contains_key(region))
            })
            .unwrap_or(shipped)
    }
}

/// The country of a lamp whose clock is set to `zone` (an IANA name, as
/// setup's time zone sets it), for the regions with a line of their own:
/// none for any other zone.
pub fn country_of_zone(zone: &str) -> Option<&'static str> {
    const US: &[&str] = &[
        "America/New_York",
        "America/Chicago",
        "America/Denver",
        "America/Los_Angeles",
        "America/Phoenix",
        "America/Anchorage",
        "America/Adak",
        "America/Juneau",
        "America/Sitka",
        "America/Metlakatla",
        "America/Nome",
        "America/Yakutat",
        "America/Boise",
        "America/Detroit",
        "America/Menominee",
        "Pacific/Honolulu",
    ];
    // Old names of US zones, and Puerto Rico, which 988 serves.
    const US_ALSO: &[&str] = &[
        "America/Indianapolis",
        "America/Fort_Wayne",
        "America/Louisville",
        "America/Knox_IN",
        "America/Puerto_Rico",
    ];
    const US_PREFIXES: &[&str] = &[
        "America/Indiana/",
        "America/Kentucky/",
        "America/North_Dakota/",
        "US/",
    ];
    let zone = zone.trim();
    if US.contains(&zone)
        || US_ALSO.contains(&zone)
        || US_PREFIXES.iter().any(|prefix| zone.starts_with(prefix))
    {
        Some("US")
    } else if ["Asia/Ho_Chi_Minh", "Asia/Saigon"].contains(&zone) {
        Some("VN")
    } else if [
        "Asia/Shanghai",
        "Asia/Urumqi",
        "Asia/Chongqing",
        "Asia/Chungking",
        "Asia/Harbin",
        "PRC",
    ]
    .contains(&zone)
    {
        Some("CN")
    } else {
        None
    }
}

/// The zone the lamp's images ship set to (`robots/lamp/imager`), kept by
/// setup when the app sends none it knows: it may never have been set.
pub const IMAGE_ZONE: &str = "America/New_York";

/// Where the lamp is, for its line: the hand-set region
/// ([`REGION_ENVIRONMENT`]), else pai-cloud's placement when it says
/// `CN`, else the country of the lamp's set time zone (`zone`). The
/// images' own zone ([`IMAGE_ZONE`]) counts only for an owner who speaks
/// English (`language`): a lamp never set up with a zone is not told 988 in
/// another language (the safety read's P2 on #7752). None when none says:
/// the default line, which is never a wrong number.
pub fn region_from(
    set: Option<&str>,
    placement: Option<&str>,
    zone: Option<&str>,
    language: &str,
) -> Option<String> {
    let two = |value: &str| {
        let value = value.trim().to_ascii_uppercase();
        (value.len() == 2 && value.chars().all(|c| c.is_ascii_uppercase())).then_some(value)
    };
    set.and_then(two)
        .or_else(|| placement.and_then(two).filter(|region| region == "CN"))
        .or_else(|| {
            zone.filter(|zone| zone.trim() != IMAGE_ZONE || language == "en")
                .and_then(country_of_zone)
                .map(str::to_owned)
        })
}

/// Where this lamp is, for an owner who speaks `language`: [`region_from`] of what this program is told
/// ([`REGION_ENVIRONMENT`], [`REGION_FILE_ENVIRONMENT`]) and the lamp's own time zone.
pub fn region_here(language: &str) -> Option<String> {
    let zone = pai_local_time::LocalTime::zone("system").ok();
    let placement = pai_env::var_os(REGION_FILE_ENVIRONMENT)
        .and_then(|file| std::fs::read_to_string(file).ok());
    region_from(
        pai_env::var(REGION_ENVIRONMENT).ok().as_deref(),
        placement.as_deref(),
        zone.and_then(|zone| zone.name()).as_deref(),
        language,
    )
}

/// The line this lamp says now to an owner who speaks `language`.
pub fn line_here(language: &str) -> String {
    let region = region_here(language);
    CareLines::installed()
        .line(region.as_deref(), language)
        .to_owned()
}
