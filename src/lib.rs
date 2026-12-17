//! Energy Balance: food and sport log with an eaten-vs-burnt day chart, stored in a Google Sheet.
//! Everything except `web` is plain Rust and is tested with `cargo test`.

pub mod chart;
pub mod ciqual;
pub mod energy;
pub mod food_icons;
pub mod html;
pub mod labeltext;
pub mod model;
pub mod off;
pub mod sport_icons;
pub mod state;
pub mod time;
pub mod view;

#[cfg(target_arch = "wasm32")]
mod web;
