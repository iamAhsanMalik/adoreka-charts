//! Static geographic, political, and reference metadata for all 177 Natural Earth 1:110m
//! countries/territories, zero-KB Unicode flag generation, and Apple Maps–inspired color themes.

use std::collections::HashMap;
use std::sync::OnceLock;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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
static COUNTRY_META_TABLE: &[CountryMeta] = &[
    // Asia
    CountryMeta { name: "Afghanistan", iso2: "AF", iso3: "AFG", capital: "Kabul", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "AFN", currency_symbol: "؋", dial_code: "+93", utc_offset: "UTC+04:30", area_km2: 652_860 },
    CountryMeta { name: "Armenia", iso2: "AM", iso3: "ARM", capital: "Yerevan", continent: Continent::Asia, subregion: "Western Asia", currency_code: "AMD", currency_symbol: "֏", dial_code: "+374", utc_offset: "UTC+04:00", area_km2: 29_743 },
    CountryMeta { name: "Azerbaijan", iso2: "AZ", iso3: "AZE", capital: "Baku", continent: Continent::Asia, subregion: "Western Asia", currency_code: "AZN", currency_symbol: "₼", dial_code: "+994", utc_offset: "UTC+04:00", area_km2: 86_600 },
    CountryMeta { name: "Bangladesh", iso2: "BD", iso3: "BGD", capital: "Dhaka", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "BDT", currency_symbol: "৳", dial_code: "+880", utc_offset: "UTC+06:00", area_km2: 147_570 },
    CountryMeta { name: "Bhutan", iso2: "BT", iso3: "BTN", capital: "Thimphu", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "BTN", currency_symbol: "Nu.", dial_code: "+975", utc_offset: "UTC+06:00", area_km2: 38_394 },
    CountryMeta { name: "Brunei", iso2: "BN", iso3: "BRN", capital: "Bandar Seri Begawan", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "BND", currency_symbol: "$", dial_code: "+673", utc_offset: "UTC+08:00", area_km2: 5_765 },
    CountryMeta { name: "Cambodia", iso2: "KH", iso3: "KHM", capital: "Phnom Penh", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "KHR", currency_symbol: "៛", dial_code: "+855", utc_offset: "UTC+07:00", area_km2: 181_035 },
    CountryMeta { name: "China", iso2: "CN", iso3: "CHN", capital: "Beijing", continent: Continent::Asia, subregion: "Eastern Asia", currency_code: "CNY", currency_symbol: "¥", dial_code: "+86", utc_offset: "UTC+08:00", area_km2: 9_596_961 },
    CountryMeta { name: "Cyprus", iso2: "CY", iso3: "CYP", capital: "Nicosia", continent: Continent::Asia, subregion: "Western Asia", currency_code: "EUR", currency_symbol: "€", dial_code: "+357", utc_offset: "UTC+02:00", area_km2: 9_251 },
    CountryMeta { name: "Northern Cyprus", iso2: "CY", iso3: "CYN", capital: "North Nicosia", continent: Continent::Asia, subregion: "Western Asia", currency_code: "TRY", currency_symbol: "₺", dial_code: "+90", utc_offset: "UTC+02:00", area_km2: 3_355 },
    CountryMeta { name: "Georgia", iso2: "GE", iso3: "GEO", capital: "Tbilisi", continent: Continent::Asia, subregion: "Western Asia", currency_code: "GEL", currency_symbol: "₾", dial_code: "+995", utc_offset: "UTC+04:00", area_km2: 69_700 },
    CountryMeta { name: "India", iso2: "IN", iso3: "IND", capital: "New Delhi", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "INR", currency_symbol: "₹", dial_code: "+91", utc_offset: "UTC+05:30", area_km2: 3_287_263 },
    CountryMeta { name: "Indonesia", iso2: "ID", iso3: "IDN", capital: "Jakarta", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "IDR", currency_symbol: "Rp", dial_code: "+62", utc_offset: "UTC+07:00", area_km2: 1_904_569 },
    CountryMeta { name: "Iran", iso2: "IR", iso3: "IRN", capital: "Tehran", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "IRR", currency_symbol: "﷼", dial_code: "+98", utc_offset: "UTC+03:30", area_km2: 1_648_195 },
    CountryMeta { name: "Iraq", iso2: "IQ", iso3: "IRQ", capital: "Baghdad", continent: Continent::Asia, subregion: "Western Asia", currency_code: "IQD", currency_symbol: "ع.د", dial_code: "+964", utc_offset: "UTC+03:00", area_km2: 438_317 },
    CountryMeta { name: "Israel", iso2: "IL", iso3: "ISR", capital: "Jerusalem", continent: Continent::Asia, subregion: "Western Asia", currency_code: "ILS", currency_symbol: "₪", dial_code: "+972", utc_offset: "UTC+02:00", area_km2: 20_770 },
    CountryMeta { name: "Japan", iso2: "JP", iso3: "JPN", capital: "Tokyo", continent: Continent::Asia, subregion: "Eastern Asia", currency_code: "JPY", currency_symbol: "¥", dial_code: "+81", utc_offset: "UTC+09:00", area_km2: 377_975 },
    CountryMeta { name: "Jordan", iso2: "JO", iso3: "JOR", capital: "Amman", continent: Continent::Asia, subregion: "Western Asia", currency_code: "JOD", currency_symbol: "د.ا", dial_code: "+962", utc_offset: "UTC+03:00", area_km2: 89_342 },
    CountryMeta { name: "Kazakhstan", iso2: "KZ", iso3: "KAZ", capital: "Astana", continent: Continent::Asia, subregion: "Central Asia", currency_code: "KZT", currency_symbol: "₸", dial_code: "+7", utc_offset: "UTC+05:00", area_km2: 2_724_900 },
    CountryMeta { name: "Kuwait", iso2: "KW", iso3: "KWT", capital: "Kuwait City", continent: Continent::Asia, subregion: "Western Asia", currency_code: "KWD", currency_symbol: "د.ك", dial_code: "+965", utc_offset: "UTC+03:00", area_km2: 17_818 },
    CountryMeta { name: "Kyrgyzstan", iso2: "KG", iso3: "KGZ", capital: "Bishkek", continent: Continent::Asia, subregion: "Central Asia", currency_code: "KGS", currency_symbol: "с", dial_code: "+996", utc_offset: "UTC+06:00", area_km2: 199_951 },
    CountryMeta { name: "Laos", iso2: "LA", iso3: "LAO", capital: "Vientiane", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "LAK", currency_symbol: "₭", dial_code: "+856", utc_offset: "UTC+07:00", area_km2: 236_800 },
    CountryMeta { name: "Lebanon", iso2: "LB", iso3: "LBN", capital: "Beirut", continent: Continent::Asia, subregion: "Western Asia", currency_code: "LBP", currency_symbol: "ل.ل", dial_code: "+961", utc_offset: "UTC+02:00", area_km2: 10_452 },
    CountryMeta { name: "Malaysia", iso2: "MY", iso3: "MYS", capital: "Kuala Lumpur", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "MYR", currency_symbol: "RM", dial_code: "+60", utc_offset: "UTC+08:00", area_km2: 330_803 },
    CountryMeta { name: "Mongolia", iso2: "MN", iso3: "MNG", capital: "Ulaanbaatar", continent: Continent::Asia, subregion: "Eastern Asia", currency_code: "MNT", currency_symbol: "₮", dial_code: "+976", utc_offset: "UTC+08:00", area_km2: 1_564_116 },
    CountryMeta { name: "Myanmar", iso2: "MM", iso3: "MMR", capital: "Naypyidaw", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "MMK", currency_symbol: "K", dial_code: "+95", utc_offset: "UTC+06:30", area_km2: 676_578 },
    CountryMeta { name: "Nepal", iso2: "NP", iso3: "NPL", capital: "Kathmandu", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "NPR", currency_symbol: "₨", dial_code: "+977", utc_offset: "UTC+05:45", area_km2: 147_181 },
    CountryMeta { name: "North Korea", iso2: "KP", iso3: "PRK", capital: "Pyongyang", continent: Continent::Asia, subregion: "Eastern Asia", currency_code: "KPW", currency_symbol: "₩", dial_code: "+850", utc_offset: "UTC+09:00", area_km2: 120_538 },
    CountryMeta { name: "Oman", iso2: "OM", iso3: "OMN", capital: "Muscat", continent: Continent::Asia, subregion: "Western Asia", currency_code: "OMR", currency_symbol: "﷼", dial_code: "+968", utc_offset: "UTC+04:00", area_km2: 309_500 },
    CountryMeta { name: "Pakistan", iso2: "PK", iso3: "PAK", capital: "Islamabad", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "PKR", currency_symbol: "₨", dial_code: "+92", utc_offset: "UTC+05:00", area_km2: 881_913 },
    CountryMeta { name: "Palestine", iso2: "PS", iso3: "PSE", capital: "Ramallah", continent: Continent::Asia, subregion: "Western Asia", currency_code: "ILS", currency_symbol: "₪", dial_code: "+970", utc_offset: "UTC+02:00", area_km2: 6_020 },
    CountryMeta { name: "Philippines", iso2: "PH", iso3: "PHL", capital: "Manila", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "PHP", currency_symbol: "₱", dial_code: "+63", utc_offset: "UTC+08:00", area_km2: 300_000 },
    CountryMeta { name: "Qatar", iso2: "QA", iso3: "QAT", capital: "Doha", continent: Continent::Asia, subregion: "Western Asia", currency_code: "QAR", currency_symbol: "﷼", dial_code: "+974", utc_offset: "UTC+03:00", area_km2: 11_586 },
    CountryMeta { name: "Saudi Arabia", iso2: "SA", iso3: "SAU", capital: "Riyadh", continent: Continent::Asia, subregion: "Western Asia", currency_code: "SAR", currency_symbol: "﷼", dial_code: "+966", utc_offset: "UTC+03:00", area_km2: 2_149_690 },
    CountryMeta { name: "Singapore", iso2: "SG", iso3: "SGP", capital: "Singapore", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "SGD", currency_symbol: "S$", dial_code: "+65", utc_offset: "UTC+08:00", area_km2: 734 },
    CountryMeta { name: "South Korea", iso2: "KR", iso3: "KOR", capital: "Seoul", continent: Continent::Asia, subregion: "Eastern Asia", currency_code: "KRW", currency_symbol: "₩", dial_code: "+82", utc_offset: "UTC+09:00", area_km2: 100_210 },
    CountryMeta { name: "Sri Lanka", iso2: "LK", iso3: "LKA", capital: "Sri Jayawardenepura Kotte", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "LKR", currency_symbol: "Rs", dial_code: "+94", utc_offset: "UTC+05:30", area_km2: 65_610 },
    CountryMeta { name: "Syria", iso2: "SY", iso3: "SYR", capital: "Damascus", continent: Continent::Asia, subregion: "Western Asia", currency_code: "SYP", currency_symbol: "£", dial_code: "+963", utc_offset: "UTC+03:00", area_km2: 185_180 },
    CountryMeta { name: "Taiwan", iso2: "TW", iso3: "TWN", capital: "Taipei", continent: Continent::Asia, subregion: "Eastern Asia", currency_code: "TWD", currency_symbol: "NT$", dial_code: "+886", utc_offset: "UTC+08:00", area_km2: 36_197 },
    CountryMeta { name: "Tajikistan", iso2: "TJ", iso3: "TJK", capital: "Dushanbe", continent: Continent::Asia, subregion: "Central Asia", currency_code: "TJS", currency_symbol: "SM", dial_code: "+992", utc_offset: "UTC+05:00", area_km2: 143_100 },
    CountryMeta { name: "Thailand", iso2: "TH", iso3: "THA", capital: "Bangkok", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "THB", currency_symbol: "฿", dial_code: "+66", utc_offset: "UTC+07:00", area_km2: 513_120 },
    CountryMeta { name: "Timor-Leste", iso2: "TL", iso3: "TLS", capital: "Dili", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "USD", currency_symbol: "$", dial_code: "+670", utc_offset: "UTC+09:00", area_km2: 14_874 },
    CountryMeta { name: "Turkey", iso2: "TR", iso3: "TUR", capital: "Ankara", continent: Continent::Asia, subregion: "Western Asia", currency_code: "TRY", currency_symbol: "₺", dial_code: "+90", utc_offset: "UTC+03:00", area_km2: 783_562 },
    CountryMeta { name: "Turkmenistan", iso2: "TM", iso3: "TKM", capital: "Ashgabat", continent: Continent::Asia, subregion: "Central Asia", currency_code: "TMT", currency_symbol: "m", dial_code: "+993", utc_offset: "UTC+05:00", area_km2: 488_100 },
    CountryMeta { name: "United Arab Emirates", iso2: "AE", iso3: "ARE", capital: "Abu Dhabi", continent: Continent::Asia, subregion: "Western Asia", currency_code: "AED", currency_symbol: "د.إ", dial_code: "+971", utc_offset: "UTC+04:00", area_km2: 83_600 },
    CountryMeta { name: "Uzbekistan", iso2: "UZ", iso3: "UZB", capital: "Tashkent", continent: Continent::Asia, subregion: "Central Asia", currency_code: "UZS", currency_symbol: "so'm", dial_code: "+998", utc_offset: "UTC+05:00", area_km2: 447_400 },
    CountryMeta { name: "Vietnam", iso2: "VN", iso3: "VNM", capital: "Hanoi", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "VND", currency_symbol: "₫", dial_code: "+84", utc_offset: "UTC+07:00", area_km2: 331_212 },
    CountryMeta { name: "Yemen", iso2: "YE", iso3: "YEM", capital: "Sana'a", continent: Continent::Asia, subregion: "Western Asia", currency_code: "YER", currency_symbol: "﷼", dial_code: "+967", utc_offset: "UTC+03:00", area_km2: 527_968 },

    // Europe
    CountryMeta { name: "Albania", iso2: "AL", iso3: "ALB", capital: "Tirana", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "ALL", currency_symbol: "L", dial_code: "+355", utc_offset: "UTC+01:00", area_km2: 28_748 },
    CountryMeta { name: "Austria", iso2: "AT", iso3: "AUT", capital: "Vienna", continent: Continent::Europe, subregion: "Western Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+43", utc_offset: "UTC+01:00", area_km2: 83_879 },
    CountryMeta { name: "Belarus", iso2: "BY", iso3: "BLR", capital: "Minsk", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "BYN", currency_symbol: "Br", dial_code: "+375", utc_offset: "UTC+03:00", area_km2: 207_600 },
    CountryMeta { name: "Belgium", iso2: "BE", iso3: "BEL", capital: "Brussels", continent: Continent::Europe, subregion: "Western Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+32", utc_offset: "UTC+01:00", area_km2: 30_528 },
    CountryMeta { name: "Bosnia and Herzegovina", iso2: "BA", iso3: "BIH", capital: "Sarajevo", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "BAM", currency_symbol: "KM", dial_code: "+387", utc_offset: "UTC+01:00", area_km2: 51_209 },
    CountryMeta { name: "Bulgaria", iso2: "BG", iso3: "BGR", capital: "Sofia", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+359", utc_offset: "UTC+02:00", area_km2: 110_879 },
    CountryMeta { name: "Croatia", iso2: "HR", iso3: "HRV", capital: "Zagreb", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+385", utc_offset: "UTC+01:00", area_km2: 56_594 },
    CountryMeta { name: "Czechia", iso2: "CZ", iso3: "CZE", capital: "Prague", continent: Continent::Europe, subregion: "Central Europe", currency_code: "CZK", currency_symbol: "Kč", dial_code: "+420", utc_offset: "UTC+01:00", area_km2: 78_871 },
    CountryMeta { name: "Denmark", iso2: "DK", iso3: "DNK", capital: "Copenhagen", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "DKK", currency_symbol: "kr", dial_code: "+45", utc_offset: "UTC+01:00", area_km2: 43_094 },
    CountryMeta { name: "Estonia", iso2: "EE", iso3: "EST", capital: "Tallinn", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+372", utc_offset: "UTC+02:00", area_km2: 45_228 },
    CountryMeta { name: "Finland", iso2: "FI", iso3: "FIN", capital: "Helsinki", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+358", utc_offset: "UTC+02:00", area_km2: 338_424 },
    CountryMeta { name: "France", iso2: "FR", iso3: "FRA", capital: "Paris", continent: Continent::Europe, subregion: "Western Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+33", utc_offset: "UTC+01:00", area_km2: 551_695 },
    CountryMeta { name: "Germany", iso2: "DE", iso3: "DEU", capital: "Berlin", continent: Continent::Europe, subregion: "Western Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+49", utc_offset: "UTC+01:00", area_km2: 357_588 },
    CountryMeta { name: "Greece", iso2: "GR", iso3: "GRC", capital: "Athens", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+30", utc_offset: "UTC+02:00", area_km2: 131_957 },
    CountryMeta { name: "Hungary", iso2: "HU", iso3: "HUN", capital: "Budapest", continent: Continent::Europe, subregion: "Central Europe", currency_code: "HUF", currency_symbol: "Ft", dial_code: "+36", utc_offset: "UTC+01:00", area_km2: 93_028 },
    CountryMeta { name: "Iceland", iso2: "IS", iso3: "ISL", capital: "Reykjavík", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "ISK", currency_symbol: "kr", dial_code: "+354", utc_offset: "UTC+00:00", area_km2: 103_000 },
    CountryMeta { name: "Ireland", iso2: "IE", iso3: "IRL", capital: "Dublin", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+353", utc_offset: "UTC+00:00", area_km2: 70_273 },
    CountryMeta { name: "Italy", iso2: "IT", iso3: "ITA", capital: "Rome", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+39", utc_offset: "UTC+01:00", area_km2: 301_340 },
    CountryMeta { name: "Kosovo", iso2: "XK", iso3: "XKX", capital: "Pristina", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+383", utc_offset: "UTC+01:00", area_km2: 10_887 },
    CountryMeta { name: "Latvia", iso2: "LV", iso3: "LVA", capital: "Riga", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+371", utc_offset: "UTC+02:00", area_km2: 64_589 },
    CountryMeta { name: "Lithuania", iso2: "LT", iso3: "LTU", capital: "Vilnius", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+370", utc_offset: "UTC+02:00", area_km2: 65_300 },
    CountryMeta { name: "Luxembourg", iso2: "LU", iso3: "LUX", capital: "Luxembourg", continent: Continent::Europe, subregion: "Western Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+352", utc_offset: "UTC+01:00", area_km2: 2_586 },
    CountryMeta { name: "Moldova", iso2: "MD", iso3: "MDA", capital: "Chișinău", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "MDL", currency_symbol: "L", dial_code: "+373", utc_offset: "UTC+02:00", area_km2: 33_846 },
    CountryMeta { name: "Montenegro", iso2: "ME", iso3: "MNE", capital: "Podgorica", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+382", utc_offset: "UTC+01:00", area_km2: 13_812 },
    CountryMeta { name: "Netherlands", iso2: "NL", iso3: "NLD", capital: "Amsterdam", continent: Continent::Europe, subregion: "Western Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+31", utc_offset: "UTC+01:00", area_km2: 41_850 },
    CountryMeta { name: "North Macedonia", iso2: "MK", iso3: "MKD", capital: "Skopje", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "MKD", currency_symbol: "ден", dial_code: "+389", utc_offset: "UTC+01:00", area_km2: 25_713 },
    CountryMeta { name: "Norway", iso2: "NO", iso3: "NOR", capital: "Oslo", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "NOK", currency_symbol: "kr", dial_code: "+47", utc_offset: "UTC+01:00", area_km2: 385_207 },
    CountryMeta { name: "Poland", iso2: "PL", iso3: "POL", capital: "Warsaw", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "PLN", currency_symbol: "zł", dial_code: "+48", utc_offset: "UTC+01:00", area_km2: 312_696 },
    CountryMeta { name: "Portugal", iso2: "PT", iso3: "PRT", capital: "Lisbon", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+351", utc_offset: "UTC+00:00", area_km2: 92_225 },
    CountryMeta { name: "Romania", iso2: "RO", iso3: "ROU", capital: "Bucharest", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "RON", currency_symbol: "lei", dial_code: "+40", utc_offset: "UTC+02:00", area_km2: 238_397 },
    CountryMeta { name: "Russia", iso2: "RU", iso3: "RUS", capital: "Moscow", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "RUB", currency_symbol: "₽", dial_code: "+7", utc_offset: "UTC+03:00", area_km2: 17_098_246 },
    CountryMeta { name: "Serbia", iso2: "RS", iso3: "SRB", capital: "Belgrade", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "RSD", currency_symbol: "дин.", dial_code: "+381", utc_offset: "UTC+01:00", area_km2: 88_361 },
    CountryMeta { name: "Slovakia", iso2: "SK", iso3: "SVK", capital: "Bratislava", continent: Continent::Europe, subregion: "Central Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+421", utc_offset: "UTC+01:00", area_km2: 49_035 },
    CountryMeta { name: "Slovenia", iso2: "SI", iso3: "SVN", capital: "Ljubljana", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+386", utc_offset: "UTC+01:00", area_km2: 20_273 },
    CountryMeta { name: "Spain", iso2: "ES", iso3: "ESP", capital: "Madrid", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+34", utc_offset: "UTC+01:00", area_km2: 505_990 },
    CountryMeta { name: "Sweden", iso2: "SE", iso3: "SWE", capital: "Stockholm", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "SEK", currency_symbol: "kr", dial_code: "+46", utc_offset: "UTC+01:00", area_km2: 450_295 },
    CountryMeta { name: "Switzerland", iso2: "CH", iso3: "CHE", capital: "Bern", continent: Continent::Europe, subregion: "Western Europe", currency_code: "CHF", currency_symbol: "CHF", dial_code: "+41", utc_offset: "UTC+01:00", area_km2: 41_285 },
    CountryMeta { name: "Ukraine", iso2: "UA", iso3: "UKR", capital: "Kyiv", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "UAH", currency_symbol: "₴", dial_code: "+380", utc_offset: "UTC+02:00", area_km2: 603_550 },
    CountryMeta { name: "United Kingdom", iso2: "GB", iso3: "GBR", capital: "London", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "GBP", currency_symbol: "£", dial_code: "+44", utc_offset: "UTC+00:00", area_km2: 242_495 },

    // Africa
    CountryMeta { name: "Algeria", iso2: "DZ", iso3: "DZA", capital: "Algiers", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "DZD", currency_symbol: "د.ج", dial_code: "+213", utc_offset: "UTC+01:00", area_km2: 2_381_741 },
    CountryMeta { name: "Angola", iso2: "AO", iso3: "AGO", capital: "Luanda", continent: Continent::Africa, subregion: "Middle Africa", currency_code: "AOA", currency_symbol: "Kz", dial_code: "+244", utc_offset: "UTC+01:00", area_km2: 1_246_700 },
    CountryMeta { name: "Benin", iso2: "BJ", iso3: "BEN", capital: "Porto-Novo", continent: Continent::Africa, subregion: "Western Africa", currency_code: "XOF", currency_symbol: "CFA", dial_code: "+229", utc_offset: "UTC+01:00", area_km2: 114_763 },
    CountryMeta { name: "Botswana", iso2: "BW", iso3: "BWA", capital: "Gaborone", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "BWP", currency_symbol: "P", dial_code: "+267", utc_offset: "UTC+02:00", area_km2: 581_730 },
    CountryMeta { name: "Burkina Faso", iso2: "BF", iso3: "BFA", capital: "Ouagadougou", continent: Continent::Africa, subregion: "Western Africa", currency_code: "XOF", currency_symbol: "CFA", dial_code: "+226", utc_offset: "UTC+00:00", area_km2: 274_200 },
    CountryMeta { name: "Burundi", iso2: "BI", iso3: "BDI", capital: "Gitega", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "BIF", currency_symbol: "FBu", dial_code: "+257", utc_offset: "UTC+02:00", area_km2: 27_834 },
    CountryMeta { name: "Cameroon", iso2: "CM", iso3: "CMR", capital: "Yaoundé", continent: Continent::Africa, subregion: "Middle Africa", currency_code: "XAF", currency_symbol: "FCFA", dial_code: "+237", utc_offset: "UTC+01:00", area_km2: 475_442 },
    CountryMeta { name: "Central African Republic", iso2: "CF", iso3: "CAF", capital: "Bangui", continent: Continent::Africa, subregion: "Middle Africa", currency_code: "XAF", currency_symbol: "FCFA", dial_code: "+236", utc_offset: "UTC+01:00", area_km2: 622_984 },
    CountryMeta { name: "Chad", iso2: "TD", iso3: "TCD", capital: "N'Djamena", continent: Continent::Africa, subregion: "Middle Africa", currency_code: "XAF", currency_symbol: "FCFA", dial_code: "+235", utc_offset: "UTC+01:00", area_km2: 1_284_000 },
    CountryMeta { name: "Congo", iso2: "CG", iso3: "COG", capital: "Brazzaville", continent: Continent::Africa, subregion: "Middle Africa", currency_code: "XAF", currency_symbol: "FCFA", dial_code: "+242", utc_offset: "UTC+01:00", area_km2: 342_000 },
    CountryMeta { name: "Côte d'Ivoire", iso2: "CI", iso3: "CIV", capital: "Yamoussoukro", continent: Continent::Africa, subregion: "Western Africa", currency_code: "XOF", currency_symbol: "CFA", dial_code: "+225", utc_offset: "UTC+00:00", area_km2: 322_463 },
    CountryMeta { name: "Dem. Rep. Congo", iso2: "CD", iso3: "COD", capital: "Kinshasa", continent: Continent::Africa, subregion: "Middle Africa", currency_code: "CDF", currency_symbol: "FC", dial_code: "+243", utc_offset: "UTC+01:00", area_km2: 2_344_858 },
    CountryMeta { name: "Djibouti", iso2: "DJ", iso3: "DJI", capital: "Djibouti", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "DJF", currency_symbol: "Fdj", dial_code: "+253", utc_offset: "UTC+03:00", area_km2: 23_200 },
    CountryMeta { name: "Egypt", iso2: "EG", iso3: "EGY", capital: "Cairo", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "EGP", currency_symbol: "£", dial_code: "+20", utc_offset: "UTC+02:00", area_km2: 1_002_450 },
    CountryMeta { name: "Equatorial Guinea", iso2: "GQ", iso3: "GNQ", capital: "Malabo", continent: Continent::Africa, subregion: "Middle Africa", currency_code: "XAF", currency_symbol: "FCFA", dial_code: "+240", utc_offset: "UTC+01:00", area_km2: 28_051 },
    CountryMeta { name: "Eritrea", iso2: "ER", iso3: "ERI", capital: "Asmara", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "ERN", currency_symbol: "Nfk", dial_code: "+291", utc_offset: "UTC+03:00", area_km2: 117_600 },
    CountryMeta { name: "Eswatini", iso2: "SZ", iso3: "SWZ", capital: "Mbabane", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "SZL", currency_symbol: "L", dial_code: "+268", utc_offset: "UTC+02:00", area_km2: 17_364 },
    CountryMeta { name: "Ethiopia", iso2: "ET", iso3: "ETH", capital: "Addis Ababa", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "ETB", currency_symbol: "Br", dial_code: "+251", utc_offset: "UTC+03:00", area_km2: 1_104_300 },
    CountryMeta { name: "Gabon", iso2: "GA", iso3: "GAB", capital: "Libreville", continent: Continent::Africa, subregion: "Middle Africa", currency_code: "XAF", currency_symbol: "FCFA", dial_code: "+241", utc_offset: "UTC+01:00", area_km2: 267_668 },
    CountryMeta { name: "Gambia", iso2: "GM", iso3: "GMB", capital: "Banjul", continent: Continent::Africa, subregion: "Western Africa", currency_code: "GMD", currency_symbol: "D", dial_code: "+220", utc_offset: "UTC+00:00", area_km2: 11_295 },
    CountryMeta { name: "Ghana", iso2: "GH", iso3: "GHA", capital: "Accra", continent: Continent::Africa, subregion: "Western Africa", currency_code: "GHS", currency_symbol: "₵", dial_code: "+233", utc_offset: "UTC+00:00", area_km2: 238_533 },
    CountryMeta { name: "Guinea", iso2: "GN", iso3: "GIN", capital: "Conakry", continent: Continent::Africa, subregion: "Western Africa", currency_code: "GNF", currency_symbol: "FG", dial_code: "+224", utc_offset: "UTC+00:00", area_km2: 245_857 },
    CountryMeta { name: "Guinea-Bissau", iso2: "GW", iso3: "GNB", capital: "Bissau", continent: Continent::Africa, subregion: "Western Africa", currency_code: "XOF", currency_symbol: "CFA", dial_code: "+245", utc_offset: "UTC+00:00", area_km2: 36_125 },
    CountryMeta { name: "Kenya", iso2: "KE", iso3: "KEN", capital: "Nairobi", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "KES", currency_symbol: "KSh", dial_code: "+254", utc_offset: "UTC+03:00", area_km2: 580_367 },
    CountryMeta { name: "Lesotho", iso2: "LS", iso3: "LSO", capital: "Maseru", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "LSL", currency_symbol: "L", dial_code: "+266", utc_offset: "UTC+02:00", area_km2: 30_355 },
    CountryMeta { name: "Liberia", iso2: "LR", iso3: "LBR", capital: "Monrovia", continent: Continent::Africa, subregion: "Western Africa", currency_code: "LRD", currency_symbol: "$", dial_code: "+231", utc_offset: "UTC+00:00", area_km2: 111_369 },
    CountryMeta { name: "Libya", iso2: "LY", iso3: "LBY", capital: "Tripoli", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "LYD", currency_symbol: "ل.د", dial_code: "+218", utc_offset: "UTC+02:00", area_km2: 1_759_540 },
    CountryMeta { name: "Madagascar", iso2: "MG", iso3: "MDG", capital: "Antananarivo", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "MGA", currency_symbol: "Ar", dial_code: "+261", utc_offset: "UTC+03:00", area_km2: 587_041 },
    CountryMeta { name: "Malawi", iso2: "MW", iso3: "MWI", capital: "Lilongwe", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "MWK", currency_symbol: "MK", dial_code: "+265", utc_offset: "UTC+02:00", area_km2: 118_484 },
    CountryMeta { name: "Mali", iso2: "ML", iso3: "MLI", capital: "Bamako", continent: Continent::Africa, subregion: "Western Africa", currency_code: "XOF", currency_symbol: "CFA", dial_code: "+223", utc_offset: "UTC+00:00", area_km2: 1_240_192 },
    CountryMeta { name: "Mauritania", iso2: "MR", iso3: "MRT", capital: "Nouakchott", continent: Continent::Africa, subregion: "Western Africa", currency_code: "MRU", currency_symbol: "UM", dial_code: "+222", utc_offset: "UTC+00:00", area_km2: 1_030_700 },
    CountryMeta { name: "Morocco", iso2: "MA", iso3: "MAR", capital: "Rabat", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "MAD", currency_symbol: "د.م.", dial_code: "+212", utc_offset: "UTC+01:00", area_km2: 446_550 },
    CountryMeta { name: "Mozambique", iso2: "MZ", iso3: "MOZ", capital: "Maputo", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "MZN", currency_symbol: "MT", dial_code: "+258", utc_offset: "UTC+02:00", area_km2: 801_590 },
    CountryMeta { name: "Namibia", iso2: "NA", iso3: "NAM", capital: "Windhoek", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "NAD", currency_symbol: "$", dial_code: "+264", utc_offset: "UTC+02:00", area_km2: 825_615 },
    CountryMeta { name: "Niger", iso2: "NE", iso3: "NER", capital: "Niamey", continent: Continent::Africa, subregion: "Western Africa", currency_code: "XOF", currency_symbol: "CFA", dial_code: "+227", utc_offset: "UTC+01:00", area_km2: 1_267_000 },
    CountryMeta { name: "Nigeria", iso2: "NG", iso3: "NGA", capital: "Abuja", continent: Continent::Africa, subregion: "Western Africa", currency_code: "NGN", currency_symbol: "₦", dial_code: "+234", utc_offset: "UTC+01:00", area_km2: 923_768 },
    CountryMeta { name: "Rwanda", iso2: "RW", iso3: "RWA", capital: "Kigali", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "RWF", currency_symbol: "FRw", dial_code: "+250", utc_offset: "UTC+02:00", area_km2: 26_338 },
    CountryMeta { name: "Senegal", iso2: "SN", iso3: "SEN", capital: "Dakar", continent: Continent::Africa, subregion: "Western Africa", currency_code: "XOF", currency_symbol: "CFA", dial_code: "+221", utc_offset: "UTC+00:00", area_km2: 196_722 },
    CountryMeta { name: "Sierra Leone", iso2: "SL", iso3: "SLE", capital: "Freetown", continent: Continent::Africa, subregion: "Western Africa", currency_code: "SLE", currency_symbol: "Le", dial_code: "+232", utc_offset: "UTC+00:00", area_km2: 71_740 },
    CountryMeta { name: "Somalia", iso2: "SO", iso3: "SOM", capital: "Mogadishu", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "SOS", currency_symbol: "Sh", dial_code: "+252", utc_offset: "UTC+03:00", area_km2: 637_657 },
    CountryMeta { name: "Somaliland", iso2: "SO", iso3: "SOL", capital: "Hargeisa", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "SLS", currency_symbol: "Sh", dial_code: "+252", utc_offset: "UTC+03:00", area_km2: 177_000 },
    CountryMeta { name: "South Africa", iso2: "ZA", iso3: "ZAF", capital: "Pretoria", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "ZAR", currency_symbol: "R", dial_code: "+27", utc_offset: "UTC+02:00", area_km2: 1_221_037 },
    CountryMeta { name: "South Sudan", iso2: "SS", iso3: "SSD", capital: "Juba", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "SSP", currency_symbol: "£", dial_code: "+211", utc_offset: "UTC+02:00", area_km2: 644_329 },
    CountryMeta { name: "Sudan", iso2: "SD", iso3: "SDN", capital: "Khartoum", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "SDG", currency_symbol: "ج.س.", dial_code: "+249", utc_offset: "UTC+02:00", area_km2: 1_886_068 },
    CountryMeta { name: "Tanzania", iso2: "TZ", iso3: "TZA", capital: "Dodoma", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "TZS", currency_symbol: "TSh", dial_code: "+255", utc_offset: "UTC+03:00", area_km2: 947_303 },
    CountryMeta { name: "Togo", iso2: "TG", iso3: "TGO", capital: "Lomé", continent: Continent::Africa, subregion: "Western Africa", currency_code: "XOF", currency_symbol: "CFA", dial_code: "+228", utc_offset: "UTC+00:00", area_km2: 56_785 },
    CountryMeta { name: "Tunisia", iso2: "TN", iso3: "TUN", capital: "Tunis", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "TND", currency_symbol: "د.ت", dial_code: "+216", utc_offset: "UTC+01:00", area_km2: 163_610 },
    CountryMeta { name: "Uganda", iso2: "UG", iso3: "UGA", capital: "Kampala", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "UGX", currency_symbol: "USh", dial_code: "+256", utc_offset: "UTC+03:00", area_km2: 241_550 },
    CountryMeta { name: "Western Sahara", iso2: "EH", iso3: "ESH", capital: "Laayoune", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "MAD", currency_symbol: "د.م.", dial_code: "+212", utc_offset: "UTC+01:00", area_km2: 266_000 },
    CountryMeta { name: "Zambia", iso2: "ZM", iso3: "ZMB", capital: "Lusaka", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "ZMW", currency_symbol: "ZK", dial_code: "+260", utc_offset: "UTC+02:00", area_km2: 752_618 },
    CountryMeta { name: "Zimbabwe", iso2: "ZW", iso3: "ZWE", capital: "Harare", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "ZWG", currency_symbol: "ZiG", dial_code: "+263", utc_offset: "UTC+02:00", area_km2: 390_757 },

    // North America
    CountryMeta { name: "Bahamas", iso2: "BS", iso3: "BHS", capital: "Nassau", continent: Continent::NorthAmerica, subregion: "Caribbean", currency_code: "BSD", currency_symbol: "$", dial_code: "+1", utc_offset: "UTC-05:00", area_km2: 13_878 },
    CountryMeta { name: "Belize", iso2: "BZ", iso3: "BLZ", capital: "Belmopan", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "BZD", currency_symbol: "$", dial_code: "+501", utc_offset: "UTC-06:00", area_km2: 22_966 },
    CountryMeta { name: "Canada", iso2: "CA", iso3: "CAN", capital: "Ottawa", continent: Continent::NorthAmerica, subregion: "Northern America", currency_code: "CAD", currency_symbol: "$", dial_code: "+1", utc_offset: "UTC-05:00", area_km2: 9_984_670 },
    CountryMeta { name: "Costa Rica", iso2: "CR", iso3: "CRI", capital: "San José", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "CRC", currency_symbol: "₡", dial_code: "+506", utc_offset: "UTC-06:00", area_km2: 51_100 },
    CountryMeta { name: "Cuba", iso2: "CU", iso3: "CUB", capital: "Havana", continent: Continent::NorthAmerica, subregion: "Caribbean", currency_code: "CUP", currency_symbol: "$", dial_code: "+53", utc_offset: "UTC-05:00", area_km2: 109_884 },
    CountryMeta { name: "Dominican Republic", iso2: "DO", iso3: "DOM", capital: "Santo Domingo", continent: Continent::NorthAmerica, subregion: "Caribbean", currency_code: "DOP", currency_symbol: "$", dial_code: "+1", utc_offset: "UTC-04:00", area_km2: 48_671 },
    CountryMeta { name: "El Salvador", iso2: "SV", iso3: "SLV", capital: "San Salvador", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "USD", currency_symbol: "$", dial_code: "+503", utc_offset: "UTC-06:00", area_km2: 21_041 },
    CountryMeta { name: "Greenland", iso2: "GL", iso3: "GRL", capital: "Nuuk", continent: Continent::NorthAmerica, subregion: "Northern America", currency_code: "DKK", currency_symbol: "kr", dial_code: "+299", utc_offset: "UTC-03:00", area_km2: 2_166_086 },
    CountryMeta { name: "Guatemala", iso2: "GT", iso3: "GTM", capital: "Guatemala City", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "GTQ", currency_symbol: "Q", dial_code: "+502", utc_offset: "UTC-06:00", area_km2: 108_889 },
    CountryMeta { name: "Haiti", iso2: "HT", iso3: "HTI", capital: "Port-au-Prince", continent: Continent::NorthAmerica, subregion: "Caribbean", currency_code: "HTG", currency_symbol: "G", dial_code: "+509", utc_offset: "UTC-05:00", area_km2: 27_750 },
    CountryMeta { name: "Honduras", iso2: "HN", iso3: "HND", capital: "Tegucigalpa", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "HNL", currency_symbol: "L", dial_code: "+504", utc_offset: "UTC-06:00", area_km2: 112_492 },
    CountryMeta { name: "Jamaica", iso2: "JM", iso3: "JAM", capital: "Kingston", continent: Continent::NorthAmerica, subregion: "Caribbean", currency_code: "JMD", currency_symbol: "$", dial_code: "+1", utc_offset: "UTC-05:00", area_km2: 10_991 },
    CountryMeta { name: "Mexico", iso2: "MX", iso3: "MEX", capital: "Mexico City", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "MXN", currency_symbol: "$", dial_code: "+52", utc_offset: "UTC-06:00", area_km2: 1_964_375 },
    CountryMeta { name: "Nicaragua", iso2: "NI", iso3: "NIC", capital: "Managua", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "NIO", currency_symbol: "C$", dial_code: "+505", utc_offset: "UTC-06:00", area_km2: 130_375 },
    CountryMeta { name: "Panama", iso2: "PA", iso3: "PAN", capital: "Panama City", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "PAB", currency_symbol: "B/.", dial_code: "+507", utc_offset: "UTC-05:00", area_km2: 75_417 },
    CountryMeta { name: "Puerto Rico", iso2: "PR", iso3: "PRI", capital: "San Juan", continent: Continent::NorthAmerica, subregion: "Caribbean", currency_code: "USD", currency_symbol: "$", dial_code: "+1", utc_offset: "UTC-04:00", area_km2: 9_104 },
    CountryMeta { name: "Trinidad and Tobago", iso2: "TT", iso3: "TTO", capital: "Port of Spain", continent: Continent::NorthAmerica, subregion: "Caribbean", currency_code: "TTD", currency_symbol: "$", dial_code: "+1", utc_offset: "UTC-04:00", area_km2: 5_131 },
    CountryMeta { name: "United States of America", iso2: "US", iso3: "USA", capital: "Washington, D.C.", continent: Continent::NorthAmerica, subregion: "Northern America", currency_code: "USD", currency_symbol: "$", dial_code: "+1", utc_offset: "UTC-05:00", area_km2: 9_833_520 },

    // South America
    CountryMeta { name: "Argentina", iso2: "AR", iso3: "ARG", capital: "Buenos Aires", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "ARS", currency_symbol: "$", dial_code: "+54", utc_offset: "UTC-03:00", area_km2: 2_780_400 },
    CountryMeta { name: "Bolivia", iso2: "BO", iso3: "BOL", capital: "Sucre", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "BOB", currency_symbol: "Bs.", dial_code: "+591", utc_offset: "UTC-04:00", area_km2: 1_098_581 },
    CountryMeta { name: "Brazil", iso2: "BR", iso3: "BRA", capital: "Brasília", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "BRL", currency_symbol: "R$", dial_code: "+55", utc_offset: "UTC-03:00", area_km2: 8_515_767 },
    CountryMeta { name: "Chile", iso2: "CL", iso3: "CHL", capital: "Santiago", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "CLP", currency_symbol: "$", dial_code: "+56", utc_offset: "UTC-04:00", area_km2: 756_102 },
    CountryMeta { name: "Colombia", iso2: "CO", iso3: "COL", capital: "Bogotá", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "COP", currency_symbol: "$", dial_code: "+57", utc_offset: "UTC-05:00", area_km2: 1_141_748 },
    CountryMeta { name: "Ecuador", iso2: "EC", iso3: "ECU", capital: "Quito", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "USD", currency_symbol: "$", dial_code: "+593", utc_offset: "UTC-05:00", area_km2: 283_561 },
    CountryMeta { name: "Falkland Islands", iso2: "FK", iso3: "FLK", capital: "Stanley", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "FKP", currency_symbol: "£", dial_code: "+500", utc_offset: "UTC-03:00", area_km2: 12_173 },
    CountryMeta { name: "Guyana", iso2: "GY", iso3: "GUY", capital: "Georgetown", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "GYD", currency_symbol: "$", dial_code: "+592", utc_offset: "UTC-04:00", area_km2: 214_969 },
    CountryMeta { name: "Paraguay", iso2: "PY", iso3: "PRY", capital: "Asunción", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "PYG", currency_symbol: "₲", dial_code: "+595", utc_offset: "UTC-03:00", area_km2: 406_752 },
    CountryMeta { name: "Peru", iso2: "PE", iso3: "PER", capital: "Lima", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "PEN", currency_symbol: "S/", dial_code: "+51", utc_offset: "UTC-05:00", area_km2: 1_285_216 },
    CountryMeta { name: "Suriname", iso2: "SR", iso3: "SUR", capital: "Paramaribo", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "SRD", currency_symbol: "$", dial_code: "+597", utc_offset: "UTC-03:00", area_km2: 163_820 },
    CountryMeta { name: "Uruguay", iso2: "UY", iso3: "URY", capital: "Montevideo", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "UYU", currency_symbol: "$U", dial_code: "+598", utc_offset: "UTC-03:00", area_km2: 176_215 },
    CountryMeta { name: "Venezuela", iso2: "VE", iso3: "VEN", capital: "Caracas", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "VES", currency_symbol: "Bs.", dial_code: "+58", utc_offset: "UTC-04:00", area_km2: 916_445 },

    // Oceania
    CountryMeta { name: "Australia", iso2: "AU", iso3: "AUS", capital: "Canberra", continent: Continent::Oceania, subregion: "Australia & NZ", currency_code: "AUD", currency_symbol: "$", dial_code: "+61", utc_offset: "UTC+10:00", area_km2: 7_692_024 },
    CountryMeta { name: "Fiji", iso2: "FJ", iso3: "FJI", capital: "Suva", continent: Continent::Oceania, subregion: "Melanesia", currency_code: "FJD", currency_symbol: "$", dial_code: "+679", utc_offset: "UTC+12:00", area_km2: 18_274 },
    CountryMeta { name: "New Caledonia", iso2: "NC", iso3: "NCL", capital: "Nouméa", continent: Continent::Oceania, subregion: "Melanesia", currency_code: "XPF", currency_symbol: "₣", dial_code: "+687", utc_offset: "UTC+11:00", area_km2: 18_575 },
    CountryMeta { name: "New Zealand", iso2: "NZ", iso3: "NZL", capital: "Wellington", continent: Continent::Oceania, subregion: "Australia & NZ", currency_code: "NZD", currency_symbol: "$", dial_code: "+64", utc_offset: "UTC+12:00", area_km2: 268_021 },
    CountryMeta { name: "Papua New Guinea", iso2: "PG", iso3: "PNG", capital: "Port Moresby", continent: Continent::Oceania, subregion: "Melanesia", currency_code: "PGK", currency_symbol: "K", dial_code: "+675", utc_offset: "UTC+10:00", area_km2: 462_840 },
    CountryMeta { name: "Solomon Islands", iso2: "SB", iso3: "SLB", capital: "Honiara", continent: Continent::Oceania, subregion: "Melanesia", currency_code: "SBD", currency_symbol: "$", dial_code: "+677", utc_offset: "UTC+11:00", area_km2: 28_896 },
    CountryMeta { name: "Vanuatu", iso2: "VU", iso3: "VUT", capital: "Port Vila", continent: Continent::Oceania, subregion: "Melanesia", currency_code: "VUV", currency_symbol: "VT", dial_code: "+678", utc_offset: "UTC+11:00", area_km2: 12_189 },

    // Antarctica & Southern Ocean
    CountryMeta { name: "Antarctica", iso2: "AQ", iso3: "ATA", capital: "—", continent: Continent::Antarctica, subregion: "Antarctica", currency_code: "—", currency_symbol: "—", dial_code: "—", utc_offset: "UTC+00:00", area_km2: 14_200_000 },
    CountryMeta { name: "French Southern and Antarctic Lands", iso2: "TF", iso3: "ATF", capital: "Port-aux-Français", continent: Continent::Antarctica, subregion: "Subantarctic", currency_code: "EUR", currency_symbol: "€", dial_code: "+262", utc_offset: "UTC+05:00", area_km2: 7_747 },
];

/// Looks up curated static metadata for any Natural Earth country name in O(1) time
/// (case-insensitive, with automatic `ADMIN`/`NAME` alias normalization).
pub fn country_meta(name: &str) -> Option<&'static CountryMeta> {
    meta_index()
        .get(&name.to_lowercase())
        .map(|&idx| &COUNTRY_META_TABLE[idx])
}

/// O(1) lookup of a [`COUNTRIES`] geometry index by name, canonical name, or alias
/// (case-insensitive).
pub(crate) fn country_geom_index(name: &str) -> Option<usize> {
    geom_index().get(&name.to_lowercase()).copied()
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
