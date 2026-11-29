//! Bounded reading and explicit content conversion. Geometry is opt-in.

use crate::geometry;
use encoding_rs::SHIFT_JIS;
use std::{fs::File, io::Read, path::Path};

pub(crate) struct ContentOptions {
    pub max_size: u64,
    pub include_3d: bool,
    pub sample_limit: usize,
}

pub(crate) fn read(path: &Path, options: &ContentOptions) -> String {
    let Ok(file) = File::open(path) else {
        return "[Cannot decode file content]".to_string();
    };
    if file
        .metadata()
        .is_ok_and(|metadata| metadata.len() > options.max_size)
    {
        return "[File size exceeds limit; skipped]\n".to_string();
    }
    // Read at most limit+1, including if the file grows after metadata was read.
    let mut bytes = Vec::new();
    if file
        .take(options.max_size.saturating_add(1))
        .read_to_end(&mut bytes)
        .is_err()
    {
        return "[Cannot decode file content]".to_string();
    }
    if bytes.len() as u64 > options.max_size {
        return "[File size exceeds limit; skipped]\n".to_string();
    }
    if options.include_3d && geometry::is_supported(path) {
        return geometry::describe(path, &bytes, options.sample_limit);
    }
    if bytes.iter().take(1024).any(|byte| *byte == 0) {
        return "[Binary file skipped]\n".to_string();
    }
    match String::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => {
            let bytes = error.into_bytes();
            let (text, _, had_errors) = SHIFT_JIS.decode(&bytes);
            if had_errors {
                "[Cannot decode file content]".to_string()
            } else {
                text.into_owned()
            }
        }
    }
}
