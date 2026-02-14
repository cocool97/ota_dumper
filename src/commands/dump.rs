use anyhow::{Result, anyhow, bail};
use bzip2::write::BzDecoder;
use indicatif::{MultiProgress, ProgressBar, ProgressStyle};
use prost::Message;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{BufWriter, Read, Seek, SeekFrom, Write},
    path::Path,
};
use xz::write::XzDecoder;

use crate::google_protos::{self, install_operation::Type};

const PAYLOAD_BIN_MAGIC: &[u8] = b"CrAU";
const PAYLOAD_BIN_MAGIC_SIZE: usize = PAYLOAD_BIN_MAGIC.len();

pub fn dump_payload_bin<P: AsRef<Path>>(payload_bin_path: P, output_dir: P) -> Result<()> {
    log::trace!("payload.bin: {}", payload_bin_path.as_ref().display());

    let mut payload_bin = File::open(&payload_bin_path)?;

    // Structure: <https://android.googlesource.com/platform/system/update_engine/#update-payload-file-specification>

    let mut magic = [0u8; PAYLOAD_BIN_MAGIC_SIZE];
    payload_bin.read_exact(&mut magic)?;

    if magic != PAYLOAD_BIN_MAGIC {
        bail!(
            "invalid payload.bin magic number: expected {:?}, got {:?}",
            PAYLOAD_BIN_MAGIC,
            magic
        )
    }

    let mut major_version_bytes = [0u8; size_of::<u64>()];
    payload_bin.read_exact(&mut major_version_bytes)?;
    let major_version = u64::from_be_bytes(major_version_bytes);

    log::info!("version: {major_version}");

    let mut manifest_size_bytes = [0u8; size_of::<u64>()];
    payload_bin.read_exact(&mut manifest_size_bytes)?;
    let manifest_size = u64::from_be_bytes(manifest_size_bytes);

    log::info!("manifest length: {manifest_size}");

    let mut manifest_signature_size_bytes = [0u8; size_of::<u32>()];
    payload_bin.read_exact(&mut manifest_signature_size_bytes)?;
    let manifest_signature_size = u32::from_be_bytes(manifest_signature_size_bytes);

    log::info!("manifest signature length: {manifest_signature_size}");

    let mut manifest_bytes = vec![0u8; usize::try_from(manifest_size)?];
    payload_bin.read_exact(&mut manifest_bytes)?;

    let mut manifest_signature = vec![0u8; manifest_signature_size as usize];
    payload_bin.read_exact(&mut manifest_signature)?;
    drop(payload_bin);

    let manifest = google_protos::DeltaArchiveManifest::decode(manifest_bytes.as_ref())?;

    let base_data_offset: usize = PAYLOAD_BIN_MAGIC_SIZE
        + size_of::<u64>()  // Major version
        + size_of::<u64>()  // Manifest size
        + size_of::<u32>()  // Manifest signature size
        + usize::try_from(manifest_size)?
        + manifest_signature_size as usize;

    log::info!("found {} partitions", manifest.partitions.len());
    std::fs::create_dir_all(&output_dir)?;

    let progress = MultiProgress::new();
    let mut dumps = Vec::new();
    for partition in manifest.partitions {
        let output_filename = output_dir.as_ref().join(&partition.partition_name);
        let progress = progress.clone();
        let payload_bin_path = payload_bin_path.as_ref().to_path_buf();
        let res = std::thread::spawn(move || -> Result<()> {
            let mut payload_bin = File::open(payload_bin_path)?;

            let partition_size = partition
                .operations
                .iter()
                .fold(0, |acc, op| acc + op.data_length());

            let progress_bar = progress.add(
                ProgressBar::new(partition_size)
                    .with_style(
                        ProgressStyle::default_bar()
                            .template("{msg} [{wide_bar}] {percent}%")?
                            .progress_chars("##-"),
                    )
                    .with_message(format!(
                        "{} ({})",
                        partition.partition_name,
                        humansize::format_size(partition_size, humansize::DECIMAL)
                    )),
            );

            let mut output_partition_file = BufWriter::new(File::create(output_filename)?);
            for operation in partition.operations {
                payload_bin.seek(SeekFrom::Start(
                    (base_data_offset + usize::try_from(operation.data_offset())?) as u64,
                ))?;

                let mut data = vec![0u8; usize::try_from(operation.data_length())?];
                payload_bin.read_exact(&mut data)?;

                let hash = Sha256::new_with_prefix(&data).finalize();
                if !hash.as_slice().eq(operation.data_sha256_hash()) {
                    bail!("hash mismatch for partition {}", partition.partition_name)
                }

                match operation.r#type() {
                    Type::ReplaceXz => {
                        let mut decompressor = XzDecoder::new(&mut output_partition_file);
                        decompressor.write_all(&data)?;
                        decompressor.finish()?;
                    }
                    Type::ReplaceBz => {
                        let mut decompressor = BzDecoder::new(&mut output_partition_file);
                        decompressor.write_all(&data)?;
                        decompressor.finish()?;
                    }
                    Type::Replace => {
                        output_partition_file.write_all(&data)?;
                    }
                    t => unimplemented!("type {t:?} unimplemented..."),
                }

                progress_bar.inc(operation.data_length());
            }
            progress_bar.finish();

            Ok(())
        });

        dumps.push(res);
    }

    for thread in dumps {
        thread
            .join()
            .map_err(|e| anyhow!("cannot join thread {e:?}"))??;
    }

    // let mut payload_signature_size_bytes = [0u8; size_of::<u64>()];
    // payload_bin.read_exact(&mut payload_signature_size_bytes)?;
    // let payload_signature_size = u64::from_be_bytes(payload_signature_size_bytes);

    // log::trace!("got payload signature size {payload_signature_size}");

    // DeltaArchiveManifest (protobuf)
    //
    // Blobs de données (images/diffs)
    //
    // Signature du blob complet + éventuellement plusieurs signatures

    log::info!("dump finished");

    Ok(())
}
