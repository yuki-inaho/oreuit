//! Directory snapshots with optional, bounded text descriptions of 3D assets.

mod app;
mod cli;
mod config;
mod content;
mod defaults;
mod filter;
mod geometry;
mod help;
mod report;
mod scan;

use clap::Parser;

/// Parse command-line arguments and run the application.
pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    app::run(cli::Args::parse())
}
