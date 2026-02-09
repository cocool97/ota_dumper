use std::path::PathBuf;

use clap::Parser;

#[derive(Debug, Parser)]
pub struct Opts {
    #[clap(subcommand)]
    pub command: SubCommand,
}

#[derive(Debug, Parser)]
pub enum SubCommand {
    /// List OTA image content.
    List {
        /// Path to OTA image.
        ota_path: PathBuf,
        /// Optional regex to filter files.
        filter: Option<String>,
        /// Output in JSON format.
        #[clap(long, default_value_t = false)]
        json: bool,
    },
    /// Extract OTA image content (partial or full)
    Extract {
        /// Path to OTA image.
        ota_path: PathBuf,
        /// Output directory.
        output_dir: PathBuf,
        /// Extract only the specified file. If not specified, extract all files.
        index: Option<usize>,
    },
    /// Dump OTA image content (partial or full)
    Dump {
        /// Path to payload.bin.
        payload_bin_path: PathBuf,
        /// Output directory.
        output_dir: PathBuf,
    },
}
