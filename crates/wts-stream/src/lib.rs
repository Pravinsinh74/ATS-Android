//! World streaming.
//!
//! - [`pos`]: `f64` world positions, the sector grid and the one function that
//!   turns them into `f32` for the renderer, [`to_render_space`].
//! - [`index`]: which sectors of a map exist.
//! - [`streamer`]: decides every frame which sectors to load and unload.
//! - [`loader`]: the [`SectorLoader`] trait the real loading plugs into, a fake
//!   loader for tests and an adapter that runs a closure on `wts-jobs`.
//! - [`route`]: prefetch along the player's planned route (`Streamer::set_route`).
//! - [`memory`]: the budget that follows free RAM (`Streamer::set_adaptive_budget`).

pub mod index;
pub mod loader;
pub mod memory;
pub mod pos;
pub mod route;
pub mod streamer;

pub use index::SectorIndex;
pub use loader::{FakeLoader, JobsLoader, LoaderEvent, SectorLoader};
pub use memory::{AdaptiveBudget, MemoryProbe, MemoryStatus};
pub use pos::{SECTOR_SIZE, SectorId, WorldPos, to_render_space};
pub use route::RouteConfig;
pub use streamer::{SectorState, StreamConfig, StreamStats, Streamer};
