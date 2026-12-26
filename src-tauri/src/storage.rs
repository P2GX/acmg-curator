//! Reading and writing curation files.

use std::fs;

use crate::cnv;
use crate::repeat;
use crate::model::{CurationFile, SCHEMA_VERSION};
use crate::scoring;

pub fn read(path: &str) -> Result<CurationFile, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Could not read {path}: {e}"))?;
    let mut file: CurationFile =
        serde_json::from_str(&text).map_err(|e| format!("Not a curation file: {e}"))?;
    if file.schema_version != SCHEMA_VERSION {
        return Err(format!("Unsupported schema version {}", file.schema_version));
    }
    // never trust a stored verdict: it follows from the criteria
    for curation in file.variants.iter_mut().flat_map(|v| &mut v.curations) {
        curation.verdict = scoring::verdict(&curation.criteria);
    }
    for variant in &mut file.copy_number_variants {
        cnv::finish(variant)?;
    }
    for variant in &mut file.repeat_variants {
        repeat::classify(variant, &file.repeat_ranges);
    }
    Ok(file)
}

/// Write to a temporary file first, so a failure cannot truncate existing work.
pub fn write(path: &str, file: &CurationFile) -> Result<(), String> {
    let json = serde_json::to_string_pretty(file).map_err(|e| e.to_string())?;
    let temporary = format!("{path}.tmp");
    fs::write(&temporary, json)
        .and_then(|()| fs::rename(&temporary, path))
        .map_err(|e| format!("Could not save {path}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_and_reads_a_file() {
        let path = std::env::temp_dir().join(format!("acmg-test-{}.json", std::process::id()));
        let path = path.to_str().unwrap();
        write(path, &CurationFile::default()).unwrap();
        assert_eq!(read(path).unwrap().schema_version, SCHEMA_VERSION);
        fs::remove_file(path).unwrap();
    }
}
