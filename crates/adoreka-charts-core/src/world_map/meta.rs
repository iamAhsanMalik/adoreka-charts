//! Static geographic, political, and reference metadata for all 177 Natural Earth 1:110m
//! countries/territories, zero-KB Unicode flag generation, and Apple Maps–inspired color themes.

use std::collections::HashMap;
use std::sync::OnceLock;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use super::meta_table::COUNTRY_META_TABLE;
use crate::world_map::COUNTRIES;
use crate::world_map::geodesy::GeoLocation;
pub use crate::world_map::geodesy::nearest_country;

/// Major world continent classification used for regional theming and filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum Continent {
    Africa,
    Antarctica,
    Asia,
    Europe,
    NorthAmerica,
    Oceania,
    SouthAmerica,
}

impl Continent {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Africa => "Africa",
            Self::Antarctica => "Antarctica",
            Self::Asia => "Asia",
            Self::Europe => "Europe",
            Self::NorthAmerica => "North America",
            Self::Oceania => "Oceania",
            Self::SouthAmerica => "South America",
        }
    }

    pub const fn slug(self) -> &'static str {
        match self {
            Self::Africa => "africa",
            Self::Antarctica => "antarctica",
            Self::Asia => "asia",
            Self::Europe => "europe",
            Self::NorthAmerica => "north-america",
            Self::Oceania => "oceania",
            Self::SouthAmerica => "south-america",
        }
    }
}

/// Built-in colorful and headless map styling themes (including Apple Maps–inspired palettes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub enum MapTheme {
    /// Deep ocean navy with lush, muted Apple Maps dark-mode continent colors & globe halo.
    #[default]
    AppleDark,
    /// Bright sky-aqua ocean with crisp Apple Maps daytime pastel-biome continent colors.
    AppleLight,
    /// High-contrast 8-color political atlas where neighboring countries stand out clearly.
    Political,
    /// Warm editorial cartographic parchment atlas.
    Atlas,
    /// Strictly neutral monochrome slate driven by `--dx-map-*` CSS custom properties.
    Monochrome,
}

impl MapTheme {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AppleDark => "apple-dark",
            Self::AppleLight => "apple-light",
            Self::Political => "political",
            Self::Atlas => "atlas",
            Self::Monochrome => "monochrome",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::AppleDark => "Apple Dark",
            Self::AppleLight => "Apple Light",
            Self::Political => "Political",
            Self::Atlas => "Atlas",
            Self::Monochrome => "Monochrome",
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::AppleDark => Self::AppleLight,
            Self::AppleLight => Self::Political,
            Self::Political => Self::Atlas,
            Self::Atlas => Self::Monochrome,
            Self::Monochrome => Self::AppleDark,
        }
    }

    /// Ocean gradient `(center_color, edge_color)` for 3D Globe & Flat water surface.
    pub const fn ocean_colors(self) -> (&'static str, &'static str) {
        match self {
            Self::AppleDark => ("#102a49", "#071324"),
            Self::AppleLight => ("#d4efff", "#9dd5f7"),
            Self::Political => ("#0d1b2a", "#07111d"),
            Self::Atlas => ("#dce8ec", "#b8cfd8"),
            Self::Monochrome => (
                "var(--dx-map-ocean, #0b1220)",
                "var(--dx-map-ocean, #0b1220)",
            ),
        }
    }

    /// Border / coastline stroke color for unselected countries.
    pub const fn land_stroke(self) -> &'static str {
        match self {
            Self::AppleDark => "#2c4257",
            Self::AppleLight => "#94b5a6",
            Self::Political => "#0f172a",
            Self::Atlas => "#8d7b68",
            Self::Monochrome => "var(--dx-map-land-stroke, #475569)",
        }
    }

    /// Resolves a country's base land fill color under this theme.
    pub fn country_fill(self, continent: Continent, country_idx: usize) -> &'static str {
        match self {
            Self::AppleDark => match continent {
                Continent::NorthAmerica => "#26463d",
                Continent::SouthAmerica => "#284d3b",
                Continent::Europe => "#2d3f54",
                Continent::Africa => "#4a4332",
                Continent::Asia => "#2b4744",
                Continent::Oceania => "#4c3b36",
                Continent::Antarctica => "#334155",
            },
            Self::AppleLight => match continent {
                Continent::NorthAmerica => "#cde8c5",
                Continent::SouthAmerica => "#bfe3b4",
                Continent::Europe => "#d9e6c7",
                Continent::Africa => "#f0e5c2",
                Continent::Asia => "#d4e9c8",
                Continent::Oceania => "#eddcc2",
                Continent::Antarctica => "#eef4f8",
            },
            Self::Political => {
                const PALETTE: [&str; 8] = [
                    "#3b82f6", "#10b981", "#f59e0b", "#ec4899", "#8b5cf6", "#06b6d4", "#f97316",
                    "#84cc16",
                ];
                PALETTE[country_idx % PALETTE.len()]
            }
            Self::Atlas => match continent {
                Continent::NorthAmerica => "#e7d8b9",
                Continent::SouthAmerica => "#d8e2bd",
                Continent::Europe => "#e8cbb8",
                Continent::Africa => "#f0dfb6",
                Continent::Asia => "#dce3c5",
                Continent::Oceania => "#e5ccb8",
                Continent::Antarctica => "#f2f0ea",
            },
            Self::Monochrome => "var(--dx-map-land, #1e293b)",
        }
    }
}

/// Static geographic & political metadata that does not change daily.
///
/// Only derives `Serialize` (not `Deserialize`) under the `serde` feature because its fields
/// borrow static string slices from the bundled table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub struct CountryMeta {
    pub name: &'static str,
    pub iso2: &'static str,
    pub iso3: &'static str,
    pub capital: &'static str,
    pub continent: Continent,
    pub subregion: &'static str,
    pub currency_code: &'static str,
    pub currency_symbol: &'static str,
    pub dial_code: &'static str,
    pub utc_offset: &'static str,
    pub area_km2: u32,
}

/// Complete resolved country record exposed on click/hover and inside `world_map::CountryCard`.
/// Extensible via `custom_fields` so consumers can attach arbitrary domain data per country.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
pub struct CountryInfo {
    pub name: String,
    pub iso2: String,
    pub iso3: String,
    pub flag: String,
    pub capital: String,
    pub continent: Continent,
    pub subregion: String,
    pub currency_code: String,
    pub currency_symbol: String,
    pub dial_code: String,
    pub utc_offset: String,
    pub area_km2: Option<u32>,
    pub centroid_lon: f64,
    pub centroid_lat: f64,
    pub metric_value: Option<f64>,
    pub custom_fields: Vec<(String, String)>,
}

/// Converts a 2-letter ASCII ISO-3166 country code (e.g. `"MY"`, `"BR"`) into its Unicode flag emoji.
pub fn iso2_to_flag(iso2: &str) -> String {
    let bytes = iso2.as_bytes();
    if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1].is_ascii_alphabetic() {
        let a = char::from_u32(0x1F1E6 + (bytes[0].to_ascii_uppercase() - b'A') as u32);
        let b = char::from_u32(0x1F1E6 + (bytes[1].to_ascii_uppercase() - b'A') as u32);
        if let (Some(c1), Some(c2)) = (a, b) {
            let mut s = String::with_capacity(8);
            s.push(c1);
            s.push(c2);
            return s;
        }
    }
    "🌐".to_string()
}

/// Infers a coarse continent from `(lon, lat)` for countries without an explicit metadata entry.
pub fn infer_continent(lon: f64, lat: f64) -> Continent {
    if lat < -60.0 {
        Continent::Antarctica
    } else if lon < -30.0 {
        if lat >= 12.5 {
            Continent::NorthAmerica
        } else {
            Continent::SouthAmerica
        }
    } else if lon >= 112.0 && lat < -10.0 {
        Continent::Oceania
    } else if (-25.0..=52.0).contains(&lon) && lat < 35.0 {
        Continent::Africa
    } else if (-25.0..=45.0).contains(&lon) && lat >= 35.0 {
        Continent::Europe
    } else {
        Continent::Asia
    }
}

/// Known Natural Earth `ADMIN` / `NAME` and common-name alias pairs `(alias, canonical)`.
static COUNTRY_ALIASES: &[(&str, &str)] = &[
    ("United Republic of Tanzania", "Tanzania"),
    ("Democratic Republic of the Congo", "Dem. Rep. Congo"),
    ("Republic of the Congo", "Congo"),
    ("Republic of Serbia", "Serbia"),
    ("Czech Republic", "Czechia"),
    ("eSwatini", "Eswatini"),
    ("Swaziland", "Eswatini"),
    ("Macedonia", "North Macedonia"),
    ("The Bahamas", "Bahamas"),
    ("Falkland Is.", "Falkland Islands"),
    ("Falkland Islands / Malvinas", "Falkland Islands"),
    ("W. Sahara", "Western Sahara"),
    (
        "Fr. S. Antarctic Lands",
        "French Southern and Antarctic Lands",
    ),
    ("Bosnia and Herz.", "Bosnia and Herzegovina"),
    ("Central African Rep.", "Central African Republic"),
    ("Dominican Rep.", "Dominican Republic"),
    ("Eq. Guinea", "Equatorial Guinea"),
    ("Solomon Is.", "Solomon Islands"),
    ("S. Sudan", "South Sudan"),
    ("N. Cyprus", "Northern Cyprus"),
    ("East Timor", "Timor-Leste"),
    ("Ivory Coast", "Côte d'Ivoire"),
    ("Dem. Rep. Korea", "North Korea"),
    ("Korea", "South Korea"),
    ("Republic of Korea", "South Korea"),
    ("Lao PDR", "Laos"),
    ("Brunei Darussalam", "Brunei"),
    ("Viet Nam", "Vietnam"),
    ("Russian Federation", "Russia"),
    ("Syrian Arab Republic", "Syria"),
    ("Islamic Republic of Iran", "Iran"),
    ("United States", "United States of America"),
    ("Guinea Bissau", "Guinea-Bissau"),
    ("The Gambia", "Gambia"),
    ("Republic of Moldova", "Moldova"),
    ("Slovak Republic", "Slovakia"),
    ("Palestine", "Palestine"),
    ("West Bank", "Palestine"),
];

/// Lazy O(1) index mapping lowercased canonical names and alias keys to `COUNTRY_META_TABLE`.
fn meta_index() -> &'static HashMap<String, usize> {
    static META_INDEX: OnceLock<HashMap<String, usize>> = OnceLock::new();
    META_INDEX.get_or_init(|| {
        let mut map = HashMap::with_capacity(COUNTRY_META_TABLE.len() + COUNTRY_ALIASES.len());
        for (idx, meta) in COUNTRY_META_TABLE.iter().enumerate() {
            map.insert(meta.name.to_lowercase(), idx);
        }
        for &(alias, canonical) in COUNTRY_ALIASES {
            if let Some(&idx) = map.get(&canonical.to_lowercase()) {
                map.insert(alias.to_lowercase(), idx);
            }
        }
        map
    })
}

/// Lazy O(1) index mapping lowercased Natural Earth names, canonical names, and aliases to
/// indices inside [`COUNTRIES`]. Exact dataset names always take precedence.
fn geom_index() -> &'static HashMap<String, usize> {
    static GEOM_INDEX: OnceLock<HashMap<String, usize>> = OnceLock::new();
    GEOM_INDEX.get_or_init(|| {
        let m_index = meta_index();
        let mut map = HashMap::with_capacity(COUNTRIES.len() + COUNTRY_ALIASES.len());
        let mut meta_to_geom: HashMap<usize, usize> = HashMap::with_capacity(COUNTRIES.len());

        // Pass 1: exact Natural Earth names always win.
        for (idx, c) in COUNTRIES.iter().enumerate() {
            let lower = c.name.to_lowercase();
            map.insert(lower.clone(), idx);
            if let Some(&m_idx) = m_index.get(&lower) {
                meta_to_geom.entry(m_idx).or_insert(idx);
            }
        }
        // Pass 2: canonical metadata names.
        for (&m_idx, &g_idx) in &meta_to_geom {
            let canon_key = COUNTRY_META_TABLE[m_idx].name.to_lowercase();
            map.entry(canon_key).or_insert(g_idx);
        }
        // Pass 3: aliases.
        for &(alias, canonical) in COUNTRY_ALIASES {
            if let Some(&m_idx) = m_index.get(&canonical.to_lowercase())
                && let Some(&g_idx) = meta_to_geom.get(&m_idx)
            {
                map.entry(alias.to_lowercase()).or_insert(g_idx);
            }
        }
        map
    })
}

/// Lazy O(1) table mapping each `COUNTRIES` index directly to its `COUNTRY_META_TABLE` index.
fn geom_meta_table() -> &'static [Option<usize>] {
    static GEOM_META: OnceLock<Vec<Option<usize>>> = OnceLock::new();
    GEOM_META.get_or_init(|| {
        let m_index = meta_index();
        COUNTRIES
            .iter()
            .map(|c| m_index.get(&c.name.to_lowercase()).copied())
            .collect()
    })
}

/// Normalizes known Natural Earth `ADMIN` / `NAME` spelling variants to canonical keys in `COUNTRY_META_TABLE`.
#[cfg(test)]
fn canonical_country_name(name: &str) -> &str {
    match meta_index().get(&name.to_lowercase()) {
        Some(&idx) => COUNTRY_META_TABLE[idx].name,
        None => name,
    }
}

/// Complete static reference metadata for all 177 Natural Earth 1:110m countries & territories.
#[rustfmt::skip]

/// Runs `f` with an ASCII-lowercased copy of `name`, using a stack buffer for typical country
/// names (<= 64 bytes) and falling back to heap allocation only for long/non-ASCII input.
#[inline]
fn with_lower<R>(name: &str, f: impl FnOnce(&str) -> R) -> R {
    if name.is_ascii() && name.len() <= 64 {
        let mut buf = [0u8; 64];
        for (dst, src) in buf.iter_mut().zip(name.bytes()) {
            *dst = src.to_ascii_lowercase();
        }
        // SAFETY: input was verified ASCII and ASCII lowercasing preserves valid UTF-8.
        let lower = std::str::from_utf8(&buf[..name.len()]).unwrap_or(name);
        f(lower)
    } else {
        let lower = name.to_lowercase();
        f(&lower)
    }
}

/// Looks up curated static metadata for any Natural Earth country name in O(1) time
/// (case-insensitive, with automatic `ADMIN`/`NAME` alias normalization).
pub fn country_meta(name: &str) -> Option<&'static CountryMeta> {
    with_lower(name, |lower| {
        meta_index()
            .get(lower)
            .map(|&idx| &COUNTRY_META_TABLE[idx])
    })
}

/// O(1) lookup of a [`COUNTRIES`] geometry index by name, canonical name, or alias
/// (case-insensitive).
pub(crate) fn country_geom_index(name: &str) -> Option<usize> {
    with_lower(name, |lower| geom_index().get(lower).copied())
}

/// O(1) zero-allocation lookup of [`CountryMeta`] by [`COUNTRIES`] slice index.
#[inline]
pub(crate) fn country_meta_by_geom_index(index: usize) -> Option<&'static CountryMeta> {
    geom_meta_table()
        .get(index)
        .and_then(|opt| opt.map(|m_idx| &COUNTRY_META_TABLE[m_idx]))
}

/// Returns the approximate centroid [`GeoLocation`] of a bundled Natural Earth country by name
/// or alias (case-insensitive, O(1) lookup).
pub fn country_center(name: &str) -> Option<GeoLocation> {
    let idx = country_geom_index(name)?;
    let c = &COUNTRIES[idx];
    Some(GeoLocation::new(c.name, c.centroid_lon, c.centroid_lat))
}

/// Returns all 177 bundled Natural Earth country names in dataset order.
pub fn country_names() -> Vec<&'static str> {
    COUNTRIES.iter().map(|c| c.name).collect()
}

/// Built-in major international logistics and maritime/air hub presets.
pub fn port_presets() -> Vec<GeoLocation> {
    vec![
        GeoLocation::new("Port Klang (MY)", 101.3928, 3.0005),
        GeoLocation::new("Singapore (SG)", 103.8198, 1.2644),
        GeoLocation::new("Rotterdam (NL)", 4.4777, 51.9244),
        GeoLocation::new("Shanghai (CN)", 121.4737, 31.2304),
        GeoLocation::new("Los Angeles (US)", -118.2437, 33.7405),
        GeoLocation::new("Dubai Jebel Ali (AE)", 55.0273, 24.9857),
        GeoLocation::new("Karachi (PK)", 67.0011, 24.8607),
        GeoLocation::new("Mumbai Nhava Sheva (IN)", 72.9492, 18.9499),
        GeoLocation::new("London (GB)", -0.1276, 51.5072),
        GeoLocation::new("Tokyo (JP)", 139.6917, 35.6895),
    ]
}

/// Resolves complete static + extensible [`CountryInfo`] for any of the 177 Natural Earth
/// countries (case-insensitive, with automatic alias resolution such as `"United States"`).
pub fn resolve_country_info(
    name: &str,
    metric_value: Option<f64>,
    custom_fields: Vec<(String, String)>,
) -> Option<CountryInfo> {
    let idx = country_geom_index(name)?;
    let geom = &COUNTRIES[idx];
    if let Some(m) = country_meta_by_geom_index(idx) {
        Some(CountryInfo {
            name: geom.name.to_string(),
            iso2: m.iso2.to_string(),
            iso3: m.iso3.to_string(),
            flag: iso2_to_flag(m.iso2),
            capital: m.capital.to_string(),
            continent: m.continent,
            subregion: m.subregion.to_string(),
            currency_code: m.currency_code.to_string(),
            currency_symbol: m.currency_symbol.to_string(),
            dial_code: m.dial_code.to_string(),
            utc_offset: m.utc_offset.to_string(),
            area_km2: Some(m.area_km2),
            centroid_lon: geom.centroid_lon,
            centroid_lat: geom.centroid_lat,
            metric_value,
            custom_fields,
        })
    } else {
        let continent = infer_continent(geom.centroid_lon, geom.centroid_lat);
        Some(CountryInfo {
            name: geom.name.to_string(),
            iso2: "—".to_string(),
            iso3: "—".to_string(),
            flag: "🌐".to_string(),
            capital: "—".to_string(),
            continent,
            subregion: continent.as_str().to_string(),
            currency_code: "—".to_string(),
            currency_symbol: "—".to_string(),
            dial_code: "—".to_string(),
            utc_offset: format!("UTC{:+03}:00", (geom.centroid_lon / 15.0).round() as i32),
            area_km2: None,
            centroid_lon: geom.centroid_lon,
            centroid_lat: geom.centroid_lat,
            metric_value,
            custom_fields,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_generation_and_country_info_resolution() {
        assert_eq!(iso2_to_flag("MY"), "🇲🇾");
        assert_eq!(iso2_to_flag("br"), "🇧🇷");
        assert_eq!(iso2_to_flag("PK"), "🇵🇰");
        assert_eq!(iso2_to_flag("??"), "🌐");

        let br = resolve_country_info("Brazil", Some(42.0), vec![("Tier".into(), "A".into())])
            .expect("Brazil must resolve");
        assert_eq!(br.iso2, "BR");
        assert_eq!(br.capital, "Brasília");
        assert_eq!(br.currency_code, "BRL");
        assert_eq!(br.dial_code, "+55");
        assert_eq!(br.continent, Continent::SouthAmerica);
        assert_eq!(br.custom_fields.len(), 1);

        assert_eq!(country_meta("Jordan").unwrap().utc_offset, "UTC+03:00");
        assert_eq!(country_meta("Paraguay").unwrap().utc_offset, "UTC-03:00");
        assert_eq!(country_meta("Bulgaria").unwrap().currency_code, "EUR");
        assert_eq!(country_meta("Zimbabwe").unwrap().currency_code, "ZWG");
    }

    #[test]
    fn case_insensitive_alias_lookup() {
        let us_meta = country_meta("united states").expect("lowercase alias must resolve");
        assert_eq!(us_meta.iso2, "US");
        assert_eq!(us_meta.name, "United States of America");
        assert_eq!(
            canonical_country_name("UNITED STATES"),
            "United States of America"
        );

        let us_info =
            resolve_country_info("United States", Some(123.0), Vec::new()).expect("US alias");
        assert_eq!(us_info.iso2, "US");
        assert_eq!(us_info.name, "United States of America");

        assert!(country_center("united states").is_some());
        assert!(country_center("russian federation").is_some());
        assert!(country_meta("ivory coast").is_some_and(|m| m.iso2 == "CI"));
        assert!(country_meta("viet nam").is_some_and(|m| m.iso2 == "VN"));
    }

    #[test]
    fn all_177_countries_have_real_iso_and_flag() {
        let mut missing = Vec::new();
        for c in COUNTRIES {
            match country_meta(c.name) {
                Some(m) => {
                    assert_ne!(m.iso2, "—", "missing iso2 for {}", c.name);
                    assert_ne!(m.iso3, "—", "missing iso3 for {}", c.name);
                    let info = resolve_country_info(c.name, None, Vec::new()).unwrap();
                    assert_ne!(info.flag, "🌐", "fallback flag for {}", c.name);
                }
                None => missing.push(c.name),
            }
        }
        assert!(
            missing.is_empty(),
            "Countries in COUNTRIES missing from COUNTRY_META_TABLE ({}): {:?}",
            missing.len(),
            missing
        );
    }

    #[test]
    fn nearest_country_lookup_matches_kl() {
        let (name, km) = nearest_country(101.6869, 3.139).unwrap();
        assert_eq!(name, "Malaysia");
        assert!(km < 250.0);
    }
}
