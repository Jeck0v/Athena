// Integration tests entry point
// This file runs all integration tests

// Test helpers outside `#[test]` fns: failing loudly is their job, they are not an API
#![allow(
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::must_use_candidate
)]

mod integration;

// Re-export all integration test modules
pub use integration::*;
