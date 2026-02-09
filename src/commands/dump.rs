use anyhow::{Result, bail};
use prost::Message;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
};

use crate::google_protos;

const MAGIC: &[u8] = b"CrAU";
const MAGIC_SIZE: usize = MAGIC.len();

pub fn dump_payload_bin<P: AsRef<Path>>(payload_bin_path: P, output_dir: P) -> Result<()> {
    log::trace!(
        "dumping payload.bin from {}",
        payload_bin_path.as_ref().display()
    );

    let mut payload_bin = File::open(payload_bin_path)?;

    // Structure: <https://android.googlesource.com/platform/system/update_engine/#update-payload-file-specification>

    let mut magic = [0u8; MAGIC_SIZE];
    payload_bin.read_exact(&mut magic)?;

    if magic != MAGIC {
        bail!(
            "invalid payload.bin magic number: expected {:?}, got {:?}",
            MAGIC,
            magic
        )
    }

    let mut major_version_bytes = [0u8; size_of::<u64>()];
    payload_bin.read_exact(&mut major_version_bytes)?;
    let major_version = u64::from_be_bytes(major_version_bytes);

    log::trace!("got major version {major_version}");

    let mut manifest_size_bytes = [0u8; size_of::<u64>()];
    payload_bin.read_exact(&mut manifest_size_bytes)?;
    let manifest_size = u64::from_be_bytes(manifest_size_bytes);

    log::trace!("got manifest size {manifest_size}");

    let mut manifest_signature_size_bytes = [0u8; size_of::<u32>()];
    payload_bin.read_exact(&mut manifest_signature_size_bytes)?;
    let manifest_signature_size = u32::from_be_bytes(manifest_signature_size_bytes);

    log::trace!("got manifest signature size {manifest_signature_size}");

    let mut manifest_bytes = vec![0u8; usize::try_from(manifest_size)?];
    payload_bin.read_exact(&mut manifest_bytes)?;

    let mut manifest_signature = vec![0u8; manifest_signature_size as usize];
    payload_bin.read_exact(&mut manifest_signature)?;

    let manifest = google_protos::DeltaArchiveManifest::decode(manifest_bytes.as_ref())?;

    let base_data_offset: usize = MAGIC_SIZE
        + size_of::<u64>()  // Major version
        + size_of::<u64>()  // Manifest size
        + size_of::<u32>()  // Manifest signature size
        + usize::try_from(manifest_size)?
        + manifest_signature_size as usize;

    log::info!("found {} partitions", manifest.partitions.len());
    std::fs::create_dir_all(&output_dir)?;

    for partition in manifest.partitions {
        let mut partition_file = File::create(output_dir.as_ref().join(&partition.partition_name))?;
        log::debug!("dumping partition {}", partition.partition_name);
        for operation in partition.operations {
            payload_bin.seek(SeekFrom::Start(
                (base_data_offset + usize::try_from(operation.data_offset())?) as u64,
            ))?;

            let mut data = vec![0u8; usize::try_from(operation.data_length())?];
            payload_bin.read_exact(&mut data)?;
            partition_file.write_all(&data)?;

            let hash = Sha256::new_with_prefix(&data).finalize();
            if !hash.as_slice().eq(operation.data_sha256_hash()) {
                bail!("hash mismatch for partition {}", partition.partition_name)
            }
        }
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
