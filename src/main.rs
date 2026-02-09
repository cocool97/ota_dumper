mod commands;
mod models;

use anyhow::Result;
use clap::Parser;
use env_logger::Env;
use regex::Regex;
use tabled::{
    Table,
    settings::{Alignment, Style},
};

use crate::{
    commands::{dump, extract, list},
    models::{Opts, SubCommand},
};

#[allow(clippy::all, clippy::pedantic, clippy::restriction, clippy::nursery)]
pub mod google_protos {
    // OTA Manifest protobuf format
    include!(concat!(env!("OUT_DIR"), "/chromeos_update_engine.rs"));
}

pub mod built_info {
    // Various build information
    include!(concat!(env!("OUT_DIR"), "/built.rs"));
}

fn main() -> Result<()> {
    let opts = Opts::parse();

    env_logger::init_from_env(Env::new().default_filter_or("info"));

    log::info!("Starting OTA Dumper v{}", env!("CARGO_PKG_VERSION"));
    log::info!(
        "Commit hash: {}",
        built_info::GIT_COMMIT_HASH.unwrap_or("unknown")
    );

    match opts.command {
        SubCommand::List {
            ota_path: path,
            filter,
            json,
        } => {
            let file_regex = filter.map(|f| Regex::new(&f)).transpose()?;
            let zip_files = list::get_image_content(path, file_regex.as_ref())?;

            if json {
                serde_json::to_writer(std::io::stdout(), &zip_files)?;
            } else {
                let mut table = Table::new(&zip_files);
                table.with(Alignment::center());
                table.with(Style::modern());
                println!("{table}");
            }

            Ok(())
        }
        SubCommand::Extract {
            ota_path: path,
            output_dir,
            index,
        } => extract::extract_ota_image(path, output_dir, index),
        SubCommand::Dump {
            payload_bin_path,
            output_dir,
        } => dump::dump_payload_bin(payload_bin_path, output_dir),
    }
}
