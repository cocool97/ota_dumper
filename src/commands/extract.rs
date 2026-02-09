use anyhow::Result;
use std::{fs::File, path::Path};
use zip::ZipArchive;

pub fn extract_ota_image<P: AsRef<Path>>(
    ota_image_path: P,
    output_dir: P,
    index: Option<usize>,
) -> Result<()> {
    let image_file = File::open(ota_image_path)?;
    let mut zip = ZipArchive::new(image_file)?;

    std::fs::create_dir_all(&output_dir)?;

    match index {
        Some(zipfile_index) => {
            let mut zipfile = zip.by_index(zipfile_index)?;
            let output_zip_file = output_dir.as_ref().join(zipfile.name());

            // create transient (parent) directories if needed
            if let Some(parent) = output_zip_file.parent() {
                std::fs::create_dir_all(parent)?;
            }

            let mut output_file = File::create(output_zip_file)?;

            std::io::copy(&mut zipfile, &mut output_file)?;
        }
        None => {
            zip.extract(output_dir)?;
        }
    }

    Ok(())
}
