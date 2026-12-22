//! Static geographic, political, and reference metadata for Natural Earth countries,
//! zero-KB Unicode flag generation, and Apple Maps–inspired color themes.

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};

use crate::world_map::{COUNTRIES, distance_km};

/// Major world continent classification used for regional theming and filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// Curated static reference metadata for Natural Earth countries (zero daily-changing fields).
#[rustfmt::skip]
static COUNTRY_META_TABLE: &[CountryMeta] = &[
    CountryMeta { name: "Malaysia", iso2: "MY", iso3: "MYS", capital: "Kuala Lumpur", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "MYR", currency_symbol: "RM", dial_code: "+60", utc_offset: "UTC+08:00", area_km2: 330_803 },
    CountryMeta { name: "Pakistan", iso2: "PK", iso3: "PAK", capital: "Islamabad", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "PKR", currency_symbol: "₨", dial_code: "+92", utc_offset: "UTC+05:00", area_km2: 881_913 },
    CountryMeta { name: "India", iso2: "IN", iso3: "IND", capital: "New Delhi", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "INR", currency_symbol: "₹", dial_code: "+91", utc_offset: "UTC+05:30", area_km2: 3_287_263 },
    CountryMeta { name: "United States of America", iso2: "US", iso3: "USA", capital: "Washington, D.C.", continent: Continent::NorthAmerica, subregion: "Northern America", currency_code: "USD", currency_symbol: "$", dial_code: "+1", utc_offset: "UTC-05:00", area_km2: 9_833_520 },
    CountryMeta { name: "Brazil", iso2: "BR", iso3: "BRA", capital: "Brasília", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "BRL", currency_symbol: "R$", dial_code: "+55", utc_offset: "UTC-03:00", area_km2: 8_515_767 },
    CountryMeta { name: "United Kingdom", iso2: "GB", iso3: "GBR", capital: "London", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "GBP", currency_symbol: "£", dial_code: "+44", utc_offset: "UTC+00:00", area_km2: 242_495 },
    CountryMeta { name: "China", iso2: "CN", iso3: "CHN", capital: "Beijing", continent: Continent::Asia, subregion: "Eastern Asia", currency_code: "CNY", currency_symbol: "¥", dial_code: "+86", utc_offset: "UTC+08:00", area_km2: 9_596_961 },
    CountryMeta { name: "Japan", iso2: "JP", iso3: "JPN", capital: "Tokyo", continent: Continent::Asia, subregion: "Eastern Asia", currency_code: "JPY", currency_symbol: "¥", dial_code: "+81", utc_offset: "UTC+09:00", area_km2: 377_975 },
    CountryMeta { name: "Germany", iso2: "DE", iso3: "DEU", capital: "Berlin", continent: Continent::Europe, subregion: "Western Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+49", utc_offset: "UTC+01:00", area_km2: 357_588 },
    CountryMeta { name: "France", iso2: "FR", iso3: "FRA", capital: "Paris", continent: Continent::Europe, subregion: "Western Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+33", utc_offset: "UTC+01:00", area_km2: 551_695 },
    CountryMeta { name: "Canada", iso2: "CA", iso3: "CAN", capital: "Ottawa", continent: Continent::NorthAmerica, subregion: "Northern America", currency_code: "CAD", currency_symbol: "$", dial_code: "+1", utc_offset: "UTC-05:00", area_km2: 9_984_670 },
    CountryMeta { name: "Australia", iso2: "AU", iso3: "AUS", capital: "Canberra", continent: Continent::Oceania, subregion: "Australia & NZ", currency_code: "AUD", currency_symbol: "$", dial_code: "+61", utc_offset: "UTC+10:00", area_km2: 7_692_024 },
    CountryMeta { name: "Indonesia", iso2: "ID", iso3: "IDN", capital: "Jakarta", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "IDR", currency_symbol: "Rp", dial_code: "+62", utc_offset: "UTC+07:00", area_km2: 1_904_569 },
    CountryMeta { name: "Thailand", iso2: "TH", iso3: "THA", capital: "Bangkok", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "THB", currency_symbol: "฿", dial_code: "+66", utc_offset: "UTC+07:00", area_km2: 513_120 },
    CountryMeta { name: "Vietnam", iso2: "VN", iso3: "VNM", capital: "Hanoi", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "VND", currency_symbol: "₫", dial_code: "+84", utc_offset: "UTC+07:00", area_km2: 331_212 },
    CountryMeta { name: "Philippines", iso2: "PH", iso3: "PHL", capital: "Manila", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "PHP", currency_symbol: "₱", dial_code: "+63", utc_offset: "UTC+08:00", area_km2: 300_000 },
    CountryMeta { name: "United Arab Emirates", iso2: "AE", iso3: "ARE", capital: "Abu Dhabi", continent: Continent::Asia, subregion: "Western Asia", currency_code: "AED", currency_symbol: "د.إ", dial_code: "+971", utc_offset: "UTC+04:00", area_km2: 83_600 },
    CountryMeta { name: "Saudi Arabia", iso2: "SA", iso3: "SAU", capital: "Riyadh", continent: Continent::Asia, subregion: "Western Asia", currency_code: "SAR", currency_symbol: "﷼", dial_code: "+966", utc_offset: "UTC+03:00", area_km2: 2_149_690 },
    CountryMeta { name: "Turkey", iso2: "TR", iso3: "TUR", capital: "Ankara", continent: Continent::Asia, subregion: "Western Asia", currency_code: "TRY", currency_symbol: "₺", dial_code: "+90", utc_offset: "UTC+03:00", area_km2: 783_562 },
    CountryMeta { name: "South Korea", iso2: "KR", iso3: "KOR", capital: "Seoul", continent: Continent::Asia, subregion: "Eastern Asia", currency_code: "KRW", currency_symbol: "₩", dial_code: "+82", utc_offset: "UTC+09:00", area_km2: 100_210 },
    CountryMeta { name: "Russia", iso2: "RU", iso3: "RUS", capital: "Moscow", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "RUB", currency_symbol: "₽", dial_code: "+7", utc_offset: "UTC+03:00", area_km2: 17_098_246 },
    CountryMeta { name: "Italy", iso2: "IT", iso3: "ITA", capital: "Rome", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+39", utc_offset: "UTC+01:00", area_km2: 301_340 },
    CountryMeta { name: "Spain", iso2: "ES", iso3: "ESP", capital: "Madrid", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+34", utc_offset: "UTC+01:00", area_km2: 505_990 },
    CountryMeta { name: "Netherlands", iso2: "NL", iso3: "NLD", capital: "Amsterdam", continent: Continent::Europe, subregion: "Western Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+31", utc_offset: "UTC+01:00", area_km2: 41_850 },
    CountryMeta { name: "Switzerland", iso2: "CH", iso3: "CHE", capital: "Bern", continent: Continent::Europe, subregion: "Western Europe", currency_code: "CHF", currency_symbol: "CHF", dial_code: "+41", utc_offset: "UTC+01:00", area_km2: 41_285 },
    CountryMeta { name: "Sweden", iso2: "SE", iso3: "SWE", capital: "Stockholm", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "SEK", currency_symbol: "kr", dial_code: "+46", utc_offset: "UTC+01:00", area_km2: 450_295 },
    CountryMeta { name: "Norway", iso2: "NO", iso3: "NOR", capital: "Oslo", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "NOK", currency_symbol: "kr", dial_code: "+47", utc_offset: "UTC+01:00", area_km2: 385_207 },
    CountryMeta { name: "Poland", iso2: "PL", iso3: "POL", capital: "Warsaw", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "PLN", currency_symbol: "zł", dial_code: "+48", utc_offset: "UTC+01:00", area_km2: 312_696 },
    CountryMeta { name: "Mexico", iso2: "MX", iso3: "MEX", capital: "Mexico City", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "MXN", currency_symbol: "$", dial_code: "+52", utc_offset: "UTC-06:00", area_km2: 1_964_375 },
    CountryMeta { name: "Argentina", iso2: "AR", iso3: "ARG", capital: "Buenos Aires", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "ARS", currency_symbol: "$", dial_code: "+54", utc_offset: "UTC-03:00", area_km2: 2_780_400 },
    CountryMeta { name: "Colombia", iso2: "CO", iso3: "COL", capital: "Bogotá", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "COP", currency_symbol: "$", dial_code: "+57", utc_offset: "UTC-05:00", area_km2: 1_141_748 },
    CountryMeta { name: "Chile", iso2: "CL", iso3: "CHL", capital: "Santiago", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "CLP", currency_symbol: "$", dial_code: "+56", utc_offset: "UTC-04:00", area_km2: 756_102 },
    CountryMeta { name: "Peru", iso2: "PE", iso3: "PER", capital: "Lima", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "PEN", currency_symbol: "S/", dial_code: "+51", utc_offset: "UTC-05:00", area_km2: 1_285_216 },
    CountryMeta { name: "Egypt", iso2: "EG", iso3: "EGY", capital: "Cairo", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "EGP", currency_symbol: "£", dial_code: "+20", utc_offset: "UTC+02:00", area_km2: 1_002_450 },
    CountryMeta { name: "South Africa", iso2: "ZA", iso3: "ZAF", capital: "Pretoria", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "ZAR", currency_symbol: "R", dial_code: "+27", utc_offset: "UTC+02:00", area_km2: 1_221_037 },
    CountryMeta { name: "Nigeria", iso2: "NG", iso3: "NGA", capital: "Abuja", continent: Continent::Africa, subregion: "Western Africa", currency_code: "NGN", currency_symbol: "₦", dial_code: "+234", utc_offset: "UTC+01:00", area_km2: 923_768 },
    CountryMeta { name: "Kenya", iso2: "KE", iso3: "KEN", capital: "Nairobi", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "KES", currency_symbol: "KSh", dial_code: "+254", utc_offset: "UTC+03:00", area_km2: 580_367 },
    CountryMeta { name: "Morocco", iso2: "MA", iso3: "MAR", capital: "Rabat", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "MAD", currency_symbol: "د.م.", dial_code: "+212", utc_offset: "UTC+01:00", area_km2: 446_550 },
    CountryMeta { name: "Bangladesh", iso2: "BD", iso3: "BGD", capital: "Dhaka", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "BDT", currency_symbol: "৳", dial_code: "+880", utc_offset: "UTC+06:00", area_km2: 147_570 },
    CountryMeta { name: "Sri Lanka", iso2: "LK", iso3: "LKA", capital: "Sri Jayawardenepura Kotte", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "LKR", currency_symbol: "Rs", dial_code: "+94", utc_offset: "UTC+05:30", area_km2: 65_610 },
    CountryMeta { name: "New Zealand", iso2: "NZ", iso3: "NZL", capital: "Wellington", continent: Continent::Oceania, subregion: "Australia & NZ", currency_code: "NZD", currency_symbol: "$", dial_code: "+64", utc_offset: "UTC+12:00", area_km2: 268_021 },
    CountryMeta { name: "Qatar", iso2: "QA", iso3: "QAT", capital: "Doha", continent: Continent::Asia, subregion: "Western Asia", currency_code: "QAR", currency_symbol: "﷼", dial_code: "+974", utc_offset: "UTC+03:00", area_km2: 11_586 },
    CountryMeta { name: "Iran", iso2: "IR", iso3: "IRN", capital: "Tehran", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "IRR", currency_symbol: "﷼", dial_code: "+98", utc_offset: "UTC+03:30", area_km2: 1_648_195 },
    CountryMeta { name: "Kazakhstan", iso2: "KZ", iso3: "KAZ", capital: "Astana", continent: Continent::Asia, subregion: "Central Asia", currency_code: "KZT", currency_symbol: "₸", dial_code: "+7", utc_offset: "UTC+05:00", area_km2: 2_724_900 },
    CountryMeta { name: "Ukraine", iso2: "UA", iso3: "UKR", capital: "Kyiv", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "UAH", currency_symbol: "₴", dial_code: "+380", utc_offset: "UTC+02:00", area_km2: 603_550 },
    CountryMeta { name: "Ireland", iso2: "IE", iso3: "IRL", capital: "Dublin", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+353", utc_offset: "UTC+00:00", area_km2: 70_273 },
    CountryMeta { name: "Portugal", iso2: "PT", iso3: "PRT", capital: "Lisbon", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+351", utc_offset: "UTC+00:00", area_km2: 92_225 },
    CountryMeta { name: "Greece", iso2: "GR", iso3: "GRC", capital: "Athens", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+30", utc_offset: "UTC+02:00", area_km2: 131_957 },
    CountryMeta { name: "Antarctica", iso2: "AQ", iso3: "ATA", capital: "—", continent: Continent::Antarctica, subregion: "Antarctica", currency_code: "—", currency_symbol: "—", dial_code: "—", utc_offset: "UTC+00:00", area_km2: 14_200_000 },
    CountryMeta { name: "Greenland", iso2: "GL", iso3: "GRL", capital: "Nuuk", continent: Continent::NorthAmerica, subregion: "Northern America", currency_code: "DKK", currency_symbol: "kr", dial_code: "+299", utc_offset: "UTC-03:00", area_km2: 2_166_086 },
    CountryMeta { name: "Cambodia", iso2: "KH", iso3: "KHM", capital: "Phnom Penh", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "KHR", currency_symbol: "៛", dial_code: "+855", utc_offset: "UTC+07:00", area_km2: 181_035 },
    CountryMeta { name: "Singapore", iso2: "SG", iso3: "SGP", capital: "Singapore", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "SGD", currency_symbol: "S$", dial_code: "+65", utc_offset: "UTC+08:00", area_km2: 734 },
    CountryMeta { name: "Myanmar", iso2: "MM", iso3: "MMR", capital: "Naypyidaw", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "MMK", currency_symbol: "K", dial_code: "+95", utc_offset: "UTC+06:30", area_km2: 676_578 },
    CountryMeta { name: "Laos", iso2: "LA", iso3: "LAO", capital: "Vientiane", continent: Continent::Asia, subregion: "South-Eastern Asia", currency_code: "LAK", currency_symbol: "₭", dial_code: "+856", utc_offset: "UTC+07:00", area_km2: 236_800 },
    CountryMeta { name: "Nepal", iso2: "NP", iso3: "NPL", capital: "Kathmandu", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "NPR", currency_symbol: "₨", dial_code: "+977", utc_offset: "UTC+05:45", area_km2: 147_181 },
    CountryMeta { name: "Afghanistan", iso2: "AF", iso3: "AFG", capital: "Kabul", continent: Continent::Asia, subregion: "Southern Asia", currency_code: "AFN", currency_symbol: "؋", dial_code: "+93", utc_offset: "UTC+04:30", area_km2: 652_860 },
    CountryMeta { name: "Iraq", iso2: "IQ", iso3: "IRQ", capital: "Baghdad", continent: Continent::Asia, subregion: "Western Asia", currency_code: "IQD", currency_symbol: "ع.د", dial_code: "+964", utc_offset: "UTC+03:00", area_km2: 438_317 },
    CountryMeta { name: "Israel", iso2: "IL", iso3: "ISR", capital: "Jerusalem", continent: Continent::Asia, subregion: "Western Asia", currency_code: "ILS", currency_symbol: "₪", dial_code: "+972", utc_offset: "UTC+02:00", area_km2: 20_770 },
    CountryMeta { name: "Jordan", iso2: "JO", iso3: "JOR", capital: "Amman", continent: Continent::Asia, subregion: "Western Asia", currency_code: "JOD", currency_symbol: "د.ا", dial_code: "+962", utc_offset: "UTC+02:00", area_km2: 89_342 },
    CountryMeta { name: "Oman", iso2: "OM", iso3: "OMN", capital: "Muscat", continent: Continent::Asia, subregion: "Western Asia", currency_code: "OMR", currency_symbol: "﷼", dial_code: "+968", utc_offset: "UTC+04:00", area_km2: 309_500 },
    CountryMeta { name: "Kuwait", iso2: "KW", iso3: "KWT", capital: "Kuwait City", continent: Continent::Asia, subregion: "Western Asia", currency_code: "KWD", currency_symbol: "د.ك", dial_code: "+965", utc_offset: "UTC+03:00", area_km2: 17_818 },
    CountryMeta { name: "Mongolia", iso2: "MN", iso3: "MNG", capital: "Ulaanbaatar", continent: Continent::Asia, subregion: "Eastern Asia", currency_code: "MNT", currency_symbol: "₮", dial_code: "+976", utc_offset: "UTC+08:00", area_km2: 1_564_116 },
    CountryMeta { name: "Taiwan", iso2: "TW", iso3: "TWN", capital: "Taipei", continent: Continent::Asia, subregion: "Eastern Asia", currency_code: "TWD", currency_symbol: "NT$", dial_code: "+886", utc_offset: "UTC+08:00", area_km2: 36_197 },
    CountryMeta { name: "Uzbekistan", iso2: "UZ", iso3: "UZB", capital: "Tashkent", continent: Continent::Asia, subregion: "Central Asia", currency_code: "UZS", currency_symbol: "so'm", dial_code: "+998", utc_offset: "UTC+05:00", area_km2: 447_400 },
    CountryMeta { name: "Turkmenistan", iso2: "TM", iso3: "TKM", capital: "Ashgabat", continent: Continent::Asia, subregion: "Central Asia", currency_code: "TMT", currency_symbol: "m", dial_code: "+993", utc_offset: "UTC+05:00", area_km2: 488_100 },
    CountryMeta { name: "Kyrgyzstan", iso2: "KG", iso3: "KGZ", capital: "Bishkek", continent: Continent::Asia, subregion: "Central Asia", currency_code: "KGS", currency_symbol: "с", dial_code: "+996", utc_offset: "UTC+06:00", area_km2: 199_951 },
    CountryMeta { name: "Tajikistan", iso2: "TJ", iso3: "TJK", capital: "Dushanbe", continent: Continent::Asia, subregion: "Central Asia", currency_code: "TJS", currency_symbol: "SM", dial_code: "+992", utc_offset: "UTC+05:00", area_km2: 143_100 },
    CountryMeta { name: "Azerbaijan", iso2: "AZ", iso3: "AZE", capital: "Baku", continent: Continent::Asia, subregion: "Western Asia", currency_code: "AZN", currency_symbol: "₼", dial_code: "+994", utc_offset: "UTC+04:00", area_km2: 86_600 },
    CountryMeta { name: "Georgia", iso2: "GE", iso3: "GEO", capital: "Tbilisi", continent: Continent::Asia, subregion: "Western Asia", currency_code: "GEL", currency_symbol: "₾", dial_code: "+995", utc_offset: "UTC+04:00", area_km2: 69_700 },
    CountryMeta { name: "Armenia", iso2: "AM", iso3: "ARM", capital: "Yerevan", continent: Continent::Asia, subregion: "Western Asia", currency_code: "AMD", currency_symbol: "֏", dial_code: "+374", utc_offset: "UTC+04:00", area_km2: 29_743 },
    CountryMeta { name: "Austria", iso2: "AT", iso3: "AUT", capital: "Vienna", continent: Continent::Europe, subregion: "Western Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+43", utc_offset: "UTC+01:00", area_km2: 83_879 },
    CountryMeta { name: "Belgium", iso2: "BE", iso3: "BEL", capital: "Brussels", continent: Continent::Europe, subregion: "Western Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+32", utc_offset: "UTC+01:00", area_km2: 30_528 },
    CountryMeta { name: "Czechia", iso2: "CZ", iso3: "CZE", capital: "Prague", continent: Continent::Europe, subregion: "Central Europe", currency_code: "CZK", currency_symbol: "Kč", dial_code: "+420", utc_offset: "UTC+01:00", area_km2: 78_871 },
    CountryMeta { name: "Denmark", iso2: "DK", iso3: "DNK", capital: "Copenhagen", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "DKK", currency_symbol: "kr", dial_code: "+45", utc_offset: "UTC+01:00", area_km2: 43_094 },
    CountryMeta { name: "Finland", iso2: "FI", iso3: "FIN", capital: "Helsinki", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+358", utc_offset: "UTC+02:00", area_km2: 338_424 },
    CountryMeta { name: "Hungary", iso2: "HU", iso3: "HUN", capital: "Budapest", continent: Continent::Europe, subregion: "Central Europe", currency_code: "HUF", currency_symbol: "Ft", dial_code: "+36", utc_offset: "UTC+01:00", area_km2: 93_028 },
    CountryMeta { name: "Iceland", iso2: "IS", iso3: "ISL", capital: "Reykjavík", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "ISK", currency_symbol: "kr", dial_code: "+354", utc_offset: "UTC+00:00", area_km2: 103_000 },
    CountryMeta { name: "Romania", iso2: "RO", iso3: "ROU", capital: "Bucharest", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "RON", currency_symbol: "lei", dial_code: "+40", utc_offset: "UTC+02:00", area_km2: 238_397 },
    CountryMeta { name: "Bulgaria", iso2: "BG", iso3: "BGR", capital: "Sofia", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "BGN", currency_symbol: "лв", dial_code: "+359", utc_offset: "UTC+02:00", area_km2: 110_879 },
    CountryMeta { name: "Croatia", iso2: "HR", iso3: "HRV", capital: "Zagreb", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+385", utc_offset: "UTC+01:00", area_km2: 56_594 },
    CountryMeta { name: "Serbia", iso2: "RS", iso3: "SRB", capital: "Belgrade", continent: Continent::Europe, subregion: "Southern Europe", currency_code: "RSD", currency_symbol: "дин.", dial_code: "+381", utc_offset: "UTC+01:00", area_km2: 88_361 },
    CountryMeta { name: "Slovakia", iso2: "SK", iso3: "SVK", capital: "Bratislava", continent: Continent::Europe, subregion: "Central Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+421", utc_offset: "UTC+01:00", area_km2: 49_035 },
    CountryMeta { name: "Belarus", iso2: "BY", iso3: "BLR", capital: "Minsk", continent: Continent::Europe, subregion: "Eastern Europe", currency_code: "BYN", currency_symbol: "Br", dial_code: "+375", utc_offset: "UTC+03:00", area_km2: 207_600 },
    CountryMeta { name: "Lithuania", iso2: "LT", iso3: "LTU", capital: "Vilnius", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+370", utc_offset: "UTC+02:00", area_km2: 65_300 },
    CountryMeta { name: "Latvia", iso2: "LV", iso3: "LVA", capital: "Riga", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+371", utc_offset: "UTC+02:00", area_km2: 64_589 },
    CountryMeta { name: "Estonia", iso2: "EE", iso3: "EST", capital: "Tallinn", continent: Continent::Europe, subregion: "Northern Europe", currency_code: "EUR", currency_symbol: "€", dial_code: "+372", utc_offset: "UTC+02:00", area_km2: 45_228 },
    CountryMeta { name: "Algeria", iso2: "DZ", iso3: "DZA", capital: "Algiers", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "DZD", currency_symbol: "د.ج", dial_code: "+213", utc_offset: "UTC+01:00", area_km2: 2_381_741 },
    CountryMeta { name: "Tunisia", iso2: "TN", iso3: "TUN", capital: "Tunis", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "TND", currency_symbol: "د.ت", dial_code: "+216", utc_offset: "UTC+01:00", area_km2: 163_610 },
    CountryMeta { name: "Libya", iso2: "LY", iso3: "LBY", capital: "Tripoli", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "LYD", currency_symbol: "ل.د", dial_code: "+218", utc_offset: "UTC+02:00", area_km2: 1_759_540 },
    CountryMeta { name: "Ethiopia", iso2: "ET", iso3: "ETH", capital: "Addis Ababa", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "ETB", currency_symbol: "Br", dial_code: "+251", utc_offset: "UTC+03:00", area_km2: 1_104_300 },
    CountryMeta { name: "Tanzania", iso2: "TZ", iso3: "TZA", capital: "Dodoma", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "TZS", currency_symbol: "TSh", dial_code: "+255", utc_offset: "UTC+03:00", area_km2: 947_303 },
    CountryMeta { name: "Ghana", iso2: "GH", iso3: "GHA", capital: "Accra", continent: Continent::Africa, subregion: "Western Africa", currency_code: "GHS", currency_symbol: "₵", dial_code: "+233", utc_offset: "UTC+00:00", area_km2: 238_533 },
    CountryMeta { name: "Uganda", iso2: "UG", iso3: "UGA", capital: "Kampala", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "UGX", currency_symbol: "USh", dial_code: "+256", utc_offset: "UTC+03:00", area_km2: 241_550 },
    CountryMeta { name: "Angola", iso2: "AO", iso3: "AGO", capital: "Luanda", continent: Continent::Africa, subregion: "Middle Africa", currency_code: "AOA", currency_symbol: "Kz", dial_code: "+244", utc_offset: "UTC+01:00", area_km2: 1_246_700 },
    CountryMeta { name: "Sudan", iso2: "SD", iso3: "SDN", capital: "Khartoum", continent: Continent::Africa, subregion: "Northern Africa", currency_code: "SDG", currency_symbol: "ج.س.", dial_code: "+249", utc_offset: "UTC+02:00", area_km2: 1_886_068 },
    CountryMeta { name: "Mozambique", iso2: "MZ", iso3: "MOZ", capital: "Maputo", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "MZN", currency_symbol: "MT", dial_code: "+258", utc_offset: "UTC+02:00", area_km2: 801_590 },
    CountryMeta { name: "Madagascar", iso2: "MG", iso3: "MDG", capital: "Antananarivo", continent: Continent::Africa, subregion: "Eastern Africa", currency_code: "MGA", currency_symbol: "Ar", dial_code: "+261", utc_offset: "UTC+03:00", area_km2: 587_041 },
    CountryMeta { name: "Cameroon", iso2: "CM", iso3: "CMR", capital: "Yaoundé", continent: Continent::Africa, subregion: "Middle Africa", currency_code: "XAF", currency_symbol: "FCFA", dial_code: "+237", utc_offset: "UTC+01:00", area_km2: 475_442 },
    CountryMeta { name: "Côte d'Ivoire", iso2: "CI", iso3: "CIV", capital: "Yamoussoukro", continent: Continent::Africa, subregion: "Western Africa", currency_code: "XOF", currency_symbol: "CFA", dial_code: "+225", utc_offset: "UTC+00:00", area_km2: 322_463 },
    CountryMeta { name: "Dem. Rep. Congo", iso2: "CD", iso3: "COD", capital: "Kinshasa", continent: Continent::Africa, subregion: "Middle Africa", currency_code: "CDF", currency_symbol: "FC", dial_code: "+243", utc_offset: "UTC+01:00", area_km2: 2_344_858 },
    CountryMeta { name: "Zambia", iso2: "ZM", iso3: "ZMB", capital: "Lusaka", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "ZMW", currency_symbol: "ZK", dial_code: "+260", utc_offset: "UTC+02:00", area_km2: 752_618 },
    CountryMeta { name: "Zimbabwe", iso2: "ZW", iso3: "ZWE", capital: "Harare", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "ZWL", currency_symbol: "$", dial_code: "+263", utc_offset: "UTC+02:00", area_km2: 390_757 },
    CountryMeta { name: "Botswana", iso2: "BW", iso3: "BWA", capital: "Gaborone", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "BWP", currency_symbol: "P", dial_code: "+267", utc_offset: "UTC+02:00", area_km2: 581_730 },
    CountryMeta { name: "Namibia", iso2: "NA", iso3: "NAM", capital: "Windhoek", continent: Continent::Africa, subregion: "Southern Africa", currency_code: "NAD", currency_symbol: "$", dial_code: "+264", utc_offset: "UTC+02:00", area_km2: 825_615 },
    CountryMeta { name: "Cuba", iso2: "CU", iso3: "CUB", capital: "Havana", continent: Continent::NorthAmerica, subregion: "Caribbean", currency_code: "CUP", currency_symbol: "$", dial_code: "+53", utc_offset: "UTC-05:00", area_km2: 109_884 },
    CountryMeta { name: "Panama", iso2: "PA", iso3: "PAN", capital: "Panama City", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "PAB", currency_symbol: "B/.", dial_code: "+507", utc_offset: "UTC-05:00", area_km2: 75_417 },
    CountryMeta { name: "Costa Rica", iso2: "CR", iso3: "CRI", capital: "San José", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "CRC", currency_symbol: "₡", dial_code: "+506", utc_offset: "UTC-06:00", area_km2: 51_100 },
    CountryMeta { name: "Guatemala", iso2: "GT", iso3: "GTM", capital: "Guatemala City", continent: Continent::NorthAmerica, subregion: "Central America", currency_code: "GTQ", currency_symbol: "Q", dial_code: "+502", utc_offset: "UTC-06:00", area_km2: 108_889 },
    CountryMeta { name: "Ecuador", iso2: "EC", iso3: "ECU", capital: "Quito", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "USD", currency_symbol: "$", dial_code: "+593", utc_offset: "UTC-05:00", area_km2: 283_561 },
    CountryMeta { name: "Venezuela", iso2: "VE", iso3: "VEN", capital: "Caracas", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "VES", currency_symbol: "Bs.", dial_code: "+58", utc_offset: "UTC-04:00", area_km2: 916_445 },
    CountryMeta { name: "Bolivia", iso2: "BO", iso3: "BOL", capital: "Sucre", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "BOB", currency_symbol: "Bs.", dial_code: "+591", utc_offset: "UTC-04:00", area_km2: 1_098_581 },
    CountryMeta { name: "Uruguay", iso2: "UY", iso3: "URY", capital: "Montevideo", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "UYU", currency_symbol: "$U", dial_code: "+598", utc_offset: "UTC-03:00", area_km2: 176_215 },
    CountryMeta { name: "Paraguay", iso2: "PY", iso3: "PRY", capital: "Asunción", continent: Continent::SouthAmerica, subregion: "South America", currency_code: "PYG", currency_symbol: "₲", dial_code: "+595", utc_offset: "UTC-04:00", area_km2: 406_752 },
    CountryMeta { name: "Papua New Guinea", iso2: "PG", iso3: "PNG", capital: "Port Moresby", continent: Continent::Oceania, subregion: "Melanesia", currency_code: "PGK", currency_symbol: "K", dial_code: "+675", utc_offset: "UTC+10:00", area_km2: 462_840 },
    CountryMeta { name: "Fiji", iso2: "FJ", iso3: "FJI", capital: "Suva", continent: Continent::Oceania, subregion: "Melanesia", currency_code: "FJD", currency_symbol: "$", dial_code: "+679", utc_offset: "UTC+12:00", area_km2: 18_274 },
];

/// Looks up curated static metadata for a Natural Earth country name (case-insensitive).
pub fn country_meta(name: &str) -> Option<&'static CountryMeta> {
    COUNTRY_META_TABLE
        .iter()
        .find(|m| m.name.eq_ignore_ascii_case(name))
}

/// Resolves complete static + extensible [`CountryInfo`] for any of the 177 Natural Earth countries.
pub fn resolve_country_info(
    name: &str,
    metric_value: Option<f64>,
    custom_fields: Vec<(String, String)>,
) -> Option<CountryInfo> {
    let geom = COUNTRIES
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(name))?;
    if let Some(m) = country_meta(geom.name) {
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

/// Finds the nearest Natural Earth country coastline vertex to any `(lon, lat)` coordinate
/// and returns its name along with exact Haversine distance in kilometers.
pub fn nearest_country(lon: f64, lat: f64) -> Option<(&'static str, f64)> {
    if !lon.is_finite() || !lat.is_finite() {
        return None;
    }
    let cos_lat = lat.clamp(-90.0, 90.0).to_radians().cos();
    let mut best: Option<(&'static str, f64, f64, f64)> = None;

    for c in COUNTRIES {
        let mut consider = |vlon: f64, vlat: f64| {
            let mut dlon = vlon - lon;
            if dlon > 180.0 {
                dlon -= 360.0;
            } else if dlon < -180.0 {
                dlon += 360.0;
            }
            let dx = dlon * cos_lat;
            let dy = vlat - lat;
            let score = dx * dx + dy * dy;
            if score.is_finite() && best.is_none_or(|(_, b_score, _, _)| score < b_score) {
                best = Some((c.name, score, vlon, vlat));
            }
        };

        consider(c.centroid_lon, c.centroid_lat);
        for ring in c.rings {
            for &(vlon, vlat) in *ring {
                consider(vlon as f64, vlat as f64);
            }
        }
    }

    best.map(|(name, _, vlon, vlat)| (name, distance_km(lon, lat, vlon, vlat)))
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

        // Every single one of the 177 Natural Earth countries must resolve cleanly
        for c in COUNTRIES {
            let info = resolve_country_info(c.name, None, Vec::new()).unwrap();
            assert_eq!(info.name, c.name);
        }
    }

    #[test]
    fn nearest_country_lookup_matches_kl() {
        let (name, km) = nearest_country(101.6869, 3.139).unwrap();
        assert_eq!(name, "Malaysia");
        assert!(km < 250.0);
    }
}
