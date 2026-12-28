//! Changes to the curations of a variant.

use crate::model::{Curation, CurationFile};
use crate::scoring::{self, Verdict};

fn curations<'a>(file: &'a mut CurationFile, key: &str) -> Result<&'a mut Vec<Curation>, String> {
    file.variants
        .iter_mut()
        .find(|v| v.variant.variant_key() == key)
        .map(|v| &mut v.curations)
        .ok_or_else(|| "The variant is no longer in the file".to_string())
}

/// Replace the curation for the same disease, or add it. Returns its new verdict.
pub fn upsert(
    file: &mut CurationFile,
    key: &str,
    mut curation: Curation,
) -> Result<Option<Verdict>, String> {
    if curation.disease_id.trim().is_empty() || curation.disease_label.trim().is_empty() {
        return Err("Disease ID and name are required".to_string());
    }
    let verdict = scoring::verdict(&curation.criteria);
    curation.verdict = verdict;
    let list = curations(file, key)?;
    match list.iter_mut().find(|c| c.disease_id == curation.disease_id) {
        Some(existing) => *existing = curation,
        None => list.push(curation),
    }
    Ok(verdict)
}

pub fn remove(file: &mut CurationFile, key: &str, disease_id: &str) -> Result<(), String> {
    curations(file, key)?.retain(|c| c.disease_id != disease_id);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CuratedVariant;
    use ga4ghphetools::dto::hgvs_variant::HgvsVariant;

    #[test]
    fn upserts_by_disease() {
        let variant = HgvsVariant::new_from_parts(
            "hg38".into(), "chr12".into(), 112489105, "A".into(), "G".into(), "PTPN11".into(),
            "HGNC:9644".into(), "c.1529A>G".into(), "NM_002834.5".into(),
            "NC_000012.12:g.112489105A>G".into(),
        );
        let key = variant.variant_key();
        let mut file = CurationFile::default();
        file.variants.push(CuratedVariant { variant, evidence: None, curations: Vec::new() });
        let mut curation = Curation {
            disease_id: "OMIM:163950".into(),
            disease_label: "Noonan syndrome 1".into(),
            ..Default::default()
        };
        upsert(&mut file, &key, curation.clone()).unwrap();
        curation.comment = "checked".into();
        curation.finished = true;
        curation.rejection = "weak patient data".into();
        let json = serde_json::to_value(&curation).unwrap();
        assert_eq!((json["finished"].as_bool(), json["rejection"].as_str()), (Some(true), Some("weak patient data")));
        upsert(&mut file, &key, curation).unwrap();
        assert_eq!(file.variants[0].curations.len(), 1);
        assert_eq!(file.variants[0].curations[0].comment, "checked");
        remove(&mut file, &key, "OMIM:163950").unwrap();
        assert!(file.variants[0].curations.is_empty());
        assert!(upsert(&mut file, "missing", Curation::default()).is_err());
    }
}
