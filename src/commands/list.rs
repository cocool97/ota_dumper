use anyhow::Result;
use regex::Regex;
use serde::Serialize;
use std::{fs::File, path::Path};
use tabled::Tabled;

use zip::ZipArchive;

#[derive(Tabled, Serialize)]
pub struct InnerZipFile {
    index: usize,
    filename: String,
    file_size: String,
    last_modified: String,
    comment: String,
}

/// List the contents of an OTA image.
pub fn get_image_content<P: AsRef<Path>>(
    ota_image_path: P,
    filename_regex: Option<&Regex>,
) -> Result<Vec<InnerZipFile>> {
    let image_file = File::open(ota_image_path)?;
    let mut zip = ZipArchive::new(image_file)?;

    let mut elements = vec![];
    for index in 0..zip.len() {
        let file = zip.by_index(index)?;
        if let Some(regex) = filename_regex
            && !regex.is_match(file.name())
        {
            continue;
        }

        elements.push(InnerZipFile {
            index,
            filename: file.name().to_string(),
            file_size: humansize::format_size(file.size(), humansize::DECIMAL),
            last_modified: file
                .last_modified()
                .map(|dt| dt.to_string())
                .unwrap_or_default(),
            comment: file.comment().to_string(),
        });
    }

    Ok(elements)
}
