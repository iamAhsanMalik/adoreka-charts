//! Headless composable `world_map::*` primitives (`Root`, `Canvas`, `CountryCard`,
//! `Controls`, `Legend`, `Tooltip`) powered by the 177-country Natural Earth 1:110m
//! dataset:
//! - `Memo<Rc<ProjectedWorldScene>>` so hovering countries never re-projects any geometry
//! - Isolated `WorldMapSelectionOverlay` with pin-style selection callout on clicked countries
//! - Floating cursor-following hover `world_map::Tooltip` (`TooltipMode::Cursor | Inline | Off`)
//! - Apple Maps-inspired colorful palettes (`MapTheme::AppleDark`, `AppleLight`, `Political`, `Atlas`, `Monochrome`)
//! - Click-anywhere support: country clicks resolve full static `CountryInfo`; ocean clicks
//!   unproject `(lon, lat)` + nearest country
//! - Respects `prefers-reduced-motion: reduce` on 3D Globe auto-rotation.

mod canvas;
mod components;
mod context;
mod root;

pub use canvas::Canvas;
pub use components::{Controls, CountryCard, Legend, Tooltip};
pub use context::{
    CountryClickEvent, InspectorPlacement, MapClickEvent, WorldMapContext, use_world_map,
};
pub use root::Root;
