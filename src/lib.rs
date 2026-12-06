// Mine — Library surface for the finance manager (used by the binary and tests)

pub mod chart;
pub mod db;
pub mod error;
pub mod export;
pub mod filter;
pub mod migrate;
pub mod models;
pub mod theme;
pub mod util;
pub mod validation;

// app is iced UI; kept binary-only via main.rs to avoid pulling GUI into all tests.
// Unit tests for domain layers live in their modules.
