//! Headless composable `world_map::*` primitives (`Root`, `Canvas`, `CountryCard`,
//! `Controls`, `Legend`, `Tooltip`) powered by the 177-country Natural Earth 1:110m dataset.

mod a11y;
mod canvas;
mod components;
mod context;
mod overlay;
mod root;

pub use canvas::Canvas;
pub use components::{Controls, CountryCard, Legend, Tooltip};
pub use context::{
    CountryClickEvent, HoveredMapTarget, InspectorPlacement, MapClickEvent, MapContextMenuEvent,
    MapContextTarget, MarkerClickEvent, WorldMapContext, use_world_map,
};
pub use root::Root;
