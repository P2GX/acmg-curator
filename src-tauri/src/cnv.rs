//! Copy number variants, scored with the ACMG/ClinGen technical standards
//! (Riggs et al. 2020, PMID 31690835).

use std::collections::BTreeMap;

use ga4ghphetools::dto::structural_variant::{StructuralVariant, SvType};
use serde::{Deserialize, Serialize};

use crate::dosage::DosageLookup;
use crate::scoring::Classification;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum CnvKind {
    #[serde(rename = "DEL")]
    Deletion,
    #[serde(rename = "DUP")]
    Duplication,
}

/// GRCh38
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Coordinates {
    pub chr: String,
    pub start: u64,
    pub end: u64,
}

/// The curator's decision to treat a variant reported without coordinates
/// as a known recurrent region.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssumedRegion {
    pub id: String,
    pub name: String,
    pub location: String,
    pub haplo_score: String,
    pub triplo_score: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub curator_orcid: String,
    pub date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CopyNumberVariant {
    /// Gene and description as published; its label is the description
    pub variant: StructuralVariant,
    pub kind: CnvKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinates: Option<Coordinates>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assumed_region: Option<AssumedRegion>,
    /// What the ClinGen dosage lists said when last looked up
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dosage: Option<DosageLookup>,
    /// Entered by the curator; empty if unknown
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub clinvar_id: String,
    /// One per disease
    #[serde(default)]
    pub curations: Vec<CnvCuration>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CnvCuration {
    pub disease_id: String,
    pub disease_label: String,
    /// The curator has completed this curation
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub finished: bool,
    /// Why the curator rejects it, whatever the classification; empty if not rejected
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rejection: String,
    /// Keyed by the criterion code of the standard, such as "2A"
    #[serde(default)]
    pub evidence: BTreeMap<String, CnvEvidence>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comment: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub curator_orcid: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// Calculated from the evidence; absent until a criterion has been applied
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<CnvVerdict>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CnvEvidence {
    pub points: f64,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comment: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pmids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CnvVerdict {
    pub classification: Classification,
    pub points: f64,
}

/// One row of the scoring tables. Points are in hundredths, to add exactly.
#[derive(Debug, Clone, Copy)]
struct Row {
    code: &'static str,
    section: u8,
    text: &'static str,
    default: i32,
    min: i32,
    max: i32,
}

const fn row(code: &'static str, section: u8, default: i32, min: i32, max: i32, text: &'static str) -> Row {
    Row { code, section, text, default, min, max }
}

const CONTENT: [Row; 2] = [
    row("1A", 1, 0, 0, 0, "Contains protein-coding or other known functionally important elements"),
    row("1B", 1, -60, -60, -60, "Contains no protein-coding or known functionally important elements"),
];

const DELETION_OVERLAP: [Row; 12] = [
    row("2A", 2, 100, 100, 100, "Complete overlap of an established haploinsufficient (HI) gene or region"),
    row("2B", 2, 0, 0, 0, "Partial overlap of an established HI region, without its causative gene or critical region"),
    row("2C-1", 2, 90, 45, 100, "Removes the 5' end of an established HI gene, coding sequence involved"),
    row("2C-2", 2, 0, 0, 45, "Removes only the 5' UTR of an established HI gene"),
    row("2D-1", 2, 0, 0, 0, "Removes only the 3' UTR of an established HI gene"),
    row("2D-2", 2, 90, 45, 90, "Removes only the last exon; other pathogenic variants are reported in it"),
    row("2D-3", 2, 30, 0, 45, "Removes only the last exon; no other pathogenic variants are reported in it"),
    row("2D-4", 2, 90, 45, 100, "Removes the last and other exons; nonsense-mediated decay expected"),
    row("2E", 2, 90, 0, 90, "Both breakpoints within one gene: score with the PVS1 rules"),
    row("2F", 2, -100, -100, -100, "Completely contained within an established benign CNV region"),
    row("2G", 2, 0, 0, 0, "Overlaps an established benign CNV but includes more material"),
    row("2H", 2, 15, 0, 15, "Two or more HI predictors suggest that a gene in the interval is haploinsufficient"),
];

const DUPLICATION_OVERLAP: [Row; 12] = [
    row("2A", 2, 100, 100, 100, "Fully contains an established triplosensitive (TS) gene or critical region"),
    row("2B", 2, 0, 0, 0, "Partial overlap of an established TS region, without its causative gene or critical region"),
    row("2C", 2, -100, -100, -100, "Same gene content as an established benign gain"),
    row("2D", 2, -100, -100, -100, "Smaller than a benign gain, breakpoints do not interrupt coding genes"),
    row("2E", 2, 0, 0, 0, "Smaller than a benign gain, a breakpoint may interrupt a coding gene"),
    row("2F", 2, -100, -100, 0, "Larger than a benign gain, with no additional coding genes"),
    row("2G", 2, 0, 0, 0, "Overlaps a benign gain but includes more material"),
    row("2H", 2, 0, 0, 0, "Fully contains an established HI gene"),
    row("2I", 2, 90, 0, 90, "Both breakpoints within one HI gene: score with the PVS1 rules"),
    row("2J", 2, 0, 0, 0, "One breakpoint within an HI gene; phenotype unknown or not that of its loss of function"),
    row("2K", 2, 45, 45, 45, "One breakpoint within an HI gene; phenotype highly specific for its loss of function"),
    row("2L", 2, 0, 0, 0, "Breakpoints within genes of no established clinical significance"),
];

const DELETION_GENES: [Row; 3] = [
    row("3A", 3, 0, 0, 0, "0 to 24 protein-coding genes"),
    row("3B", 3, 45, 45, 45, "25 to 34 protein-coding genes"),
    row("3C", 3, 90, 90, 90, "35 or more protein-coding genes"),
];

const DUPLICATION_GENES: [Row; 3] = [
    row("3A", 3, 0, 0, 0, "0 to 34 protein-coding genes"),
    row("3B", 3, 45, 45, 45, "35 to 49 protein-coding genes"),
    row("3C", 3, 90, 90, 90, "50 or more protein-coding genes"),
];

/// Sections 4 and 5 are the same for losses and gains, except 5H.
const CASES: [Row; 15] = [
    row("4A", 4, 45, 0, 90, "De novo, phenotype highly specific and unique (0.45 confirmed, 0.30 assumed, per case)"),
    row("4B", 4, 30, 0, 90, "De novo, phenotype highly specific, not unique (0.30 confirmed, 0.15 assumed, per case)"),
    row("4C", 4, 15, 0, 90, "De novo, phenotype consistent, not specific or heterogeneous (0.15 confirmed, 0.10 assumed)"),
    row("4D", 4, 0, -30, 0, "Phenotype not consistent with the gene or region"),
    row("4E", 4, 10, 0, 30, "Highly specific phenotype, inheritance unknown (0.10 per case)"),
    row("4F", 4, 15, 0, 45, "3 to 4 segregations among similarly affected relatives"),
    row("4G", 4, 30, 0, 45, "5 to 6 segregations"),
    row("4H", 4, 45, 0, 45, "7 or more segregations"),
    row("4I", 4, -45, -90, 0, "Not found in an affected relative (-0.45 per family)"),
    row("4J", 4, -30, -90, 0, "Found in an unaffected relative, specific phenotype (-0.30 per family)"),
    row("4K", 4, -15, -30, 0, "Found in an unaffected relative, non-specific phenotype (-0.15 per family)"),
    row("4L", 4, 45, 0, 45, "Significantly more frequent in cases with a specific phenotype than in controls"),
    row("4M", 4, 30, 0, 45, "Significantly more frequent in cases (non-specific or unknown phenotype) than in controls"),
    row("4N", 4, -90, -90, 0, "No significant difference between cases and controls"),
    row("4O", 4, -100, -100, 0, "Overlaps common population variation"),
];

const FAMILY: [Row; 7] = [
    row("5A", 5, 45, 0, 45, "This patient: de novo (score as in 4A-4D)"),
    row("5B", 5, -30, -45, 0, "Specific phenotype, no family history, inherited from an unaffected parent"),
    row("5C", 5, -15, -30, 0, "Non-specific phenotype, no family history, inherited from an unaffected parent"),
    row("5D", 5, 15, 0, 45, "Segregates with the phenotype in this family (score as in 4F-4H)"),
    row("5E", 5, -45, -45, 0, "Does not segregate in this family (score as in 4I-4K)"),
    row("5F", 5, 0, 0, 0, "Inheritance unavailable or uninformative"),
    row("5G", 5, 10, 0, 15, "Inheritance uninformative; non-specific phenotype consistent with similar cases"),
];

/// Criteria that share one maximum total
const SHARED_MAXIMUM: [(&[&str], i32); 3] = [
    (&["4A", "4B", "4C"], 90),
    (&["4F", "4G", "4H"], 45),
    (&["4L", "4M"], 45),
];

fn rows(kind: CnvKind) -> Vec<Row> {
    let (overlap, genes, last) = match kind {
        CnvKind::Deletion => (
            &DELETION_OVERLAP,
            &DELETION_GENES,
            row("5H", 5, 30, 0, 30, "Inheritance uninformative; highly specific phenotype consistent with similar cases"),
        ),
        CnvKind::Duplication => (
            &DUPLICATION_OVERLAP,
            &DUPLICATION_GENES,
            row("5H", 5, 15, 0, 30, "Inheritance uninformative; highly specific phenotype consistent with similar cases"),
        ),
    };
    let mut all: Vec<Row> = CONTENT.to_vec();
    all.extend_from_slice(overlap);
    all.extend_from_slice(genes);
    all.extend_from_slice(&CASES);
    all.extend_from_slice(&FAMILY);
    all.push(last);
    all
}

fn hundredths(points: f64) -> i32 {
    (points * 100.0).round() as i32
}

/// A scoring criterion, for display.
#[derive(Debug, Serialize)]
pub struct CnvCriterion {
    pub code: &'static str,
    pub section: u8,
    pub text: &'static str,
    pub default: f64,
    pub min: f64,
    pub max: f64,
}

pub fn criteria(kind: CnvKind) -> Vec<CnvCriterion> {
    let points = |x: i32| f64::from(x) / 100.0;
    rows(kind)
        .into_iter()
        .map(|r| CnvCriterion {
            code: r.code,
            section: r.section,
            text: r.text,
            default: points(r.default),
            min: points(r.min),
            max: points(r.max),
        })
        .collect()
}

/// None if nothing has been applied. Fails on an unknown code or points out of range.
pub fn verdict(
    kind: CnvKind,
    evidence: &BTreeMap<String, CnvEvidence>,
) -> Result<Option<CnvVerdict>, String> {
    if evidence.is_empty() {
        return Ok(None);
    }
    let rows = rows(kind);
    let mut total = 0;
    for (code, e) in evidence {
        let row = rows
            .iter()
            .find(|r| r.code == code)
            .ok_or_else(|| format!("Unknown criterion {code}"))?;
        let points = hundredths(e.points);
        if !(row.min..=row.max).contains(&points) {
            return Err(format!(
                "{code} allows {:.2} to {:.2} points",
                f64::from(row.min) / 100.0,
                f64::from(row.max) / 100.0
            ));
        }
        total += points;
    }
    for (codes, most) in SHARED_MAXIMUM {
        let sum: i32 = codes
            .iter()
            .filter_map(|c| evidence.get(*c))
            .map(|e| hundredths(e.points))
            .sum();
        total -= (sum - most).max(0);
    }
    let classification = match total {
        99.. => Classification::Pathogenic,
        90..=98 => Classification::LikelyPathogenic,
        -89..=89 => Classification::Uncertain,
        -98..=-90 => Classification::LikelyBenign,
        _ => Classification::Benign,
    };
    Ok(Some(CnvVerdict {
        classification,
        points: f64::from(total) / 100.0,
    }))
}

pub fn new_variant(
    description: &str,
    gene: &str,
    hgnc_id: &str,
    transcript: &str,
    kind: CnvKind,
    chromosome: String,
) -> Result<StructuralVariant, String> {
    let sv_type = match kind {
        CnvKind::Deletion => SvType::Del,
        CnvKind::Duplication => SvType::Dup,
    };
    StructuralVariant::new(
        description.to_string(),
        gene.to_string(),
        transcript.to_string(),
        hgnc_id.to_string(),
        sv_type,
        chromosome,
    )
}

/// The entry of the same gene and type with this label, ignoring case and
/// punctuation, as MGD Reviewer does when it matches labels.
pub fn called<'a>(
    variants: impl IntoIterator<Item = &'a CopyNumberVariant>,
    gene: &str,
    kind: CnvKind,
    label: &str,
) -> Option<&'a CopyNumberVariant> {
    let plain = |text: &str| -> String {
        text.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_lowercase()
    };
    variants.into_iter().find(|v| {
        v.kind == kind && v.variant.gene_symbol() == gene && plain(v.variant.label()) == plain(label)
    })
}

/// Change how a variant is described. Its key stays, as it identifies the entry.
pub fn rename(
    variants: &mut [CopyNumberVariant],
    key: &str,
    label: &str,
) -> Result<CopyNumberVariant, String> {
    let label = label.trim();
    if label.is_empty() {
        return Err("The label must not be empty".to_string());
    }
    let index = variants
        .iter()
        .position(|v| v.variant.variant_key() == key)
        .ok_or("The variant is no longer in the file")?;
    let entry = &variants[index];
    let others = variants.iter().filter(|v| v.variant.variant_key() != key);
    if called(others, entry.variant.gene_symbol(), entry.kind, label).is_some() {
        return Err(format!("Another variant is already called \"{label}\""));
    }
    // the fields of StructuralVariant are private, so change the label through JSON
    let mut json = serde_json::to_value(&entry.variant).map_err(|e| e.to_string())?;
    json["label"] = label.into();
    variants[index].variant = serde_json::from_value(json).map_err(|e| e.to_string())?;
    Ok(variants[index].clone())
}

/// Check the curations and calculate their verdicts.
pub fn finish(variant: &mut CopyNumberVariant) -> Result<(), String> {
    for curation in &mut variant.curations {
        if curation.disease_id.trim().is_empty() || curation.disease_label.trim().is_empty() {
            return Err("Disease ID and name are required".to_string());
        }
        curation.verdict = verdict(variant.kind, &curation.evidence)?;
    }
    if variant.assumed_region.as_ref().is_some_and(|r| r.reason.trim().is_empty()) {
        return Err("Say why the variant is assumed to be this region".to_string());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn score(kind: CnvKind, applied: &[(&str, f64)]) -> CnvVerdict {
        let evidence = applied
            .iter()
            .map(|(code, points)| {
                let e = CnvEvidence { points: *points, comment: String::new(), pmids: Vec::new() };
                (code.to_string(), e)
            })
            .collect();
        verdict(kind, &evidence).unwrap().unwrap()
    }

    #[test]
    fn thresholds() {
        use Classification::*;
        use CnvKind::Duplication as Dup;
        let cases: &[(&[(&str, f64)], f64, Classification)] = &[
            (&[("1A", 0.0), ("2A", 1.0), ("3A", 0.0)], 1.0, Pathogenic),
            (&[("4A", 0.9)], 0.9, LikelyPathogenic),
            (&[("2K", 0.45), ("4E", 0.3)], 0.75, Uncertain),
            (&[("4N", -0.9)], -0.9, LikelyBenign),
            (&[("2C", -1.0)], -1.0, Benign),
        ];
        for (applied, total, expected) in cases {
            let v = score(Dup, applied);
            assert_eq!((v.points, v.classification), (*total, *expected), "{applied:?}");
        }
    }

    #[test]
    fn shared_maximum_and_ranges() {
        let v = score(CnvKind::Deletion, &[("4A", 0.9), ("4B", 0.3)]);
        assert_eq!(v.points, 0.9);
        let too_much = BTreeMap::from([(
            "4E".to_string(),
            CnvEvidence { points: 0.5, comment: String::new(), pmids: Vec::new() },
        )]);
        assert!(verdict(CnvKind::Deletion, &too_much).is_err());
        assert_eq!(verdict(CnvKind::Deletion, &BTreeMap::new()).unwrap(), None);
    }

    /// Field names as the screen sends them, saved and read back
    #[test]
    fn reads_what_the_screen_sends() {
        let variant = new_variant(
            "PMP22 duplication", "PMP22", "HGNC:9118", "NM_000304.4",
            CnvKind::Duplication, String::new(),
        )
        .unwrap();
        let mut json = serde_json::json!({
            "variant": serde_json::to_value(&variant).unwrap(),
            "kind": "DUP",
            "assumedRegion": {"id": "ISCA-37436", "name": "17p12", "location": "chr17:1-2",
                "haploScore": "3", "triploScore": "3", "reason": "no coordinates", "date": "2026-12-26"},
            "dosage": {"retrieved": "2026-12-26", "gene": null, "regions": []},
            "curations": [{"diseaseId": "OMIM:118220", "diseaseLabel": "CMT1A",
                "evidence": {"2A": {"points": 1}}}]
        });
        assert_eq!(json["variant"]["geneSymbol"], "PMP22");
        assert!(json["variant"]["variantKey"].is_string());
        let mut entry: CopyNumberVariant = serde_json::from_value(json.take()).unwrap();
        finish(&mut entry).unwrap();
        let mut file = crate::model::CurationFile::default();
        file.copy_number_variants.push(entry);
        let path = std::env::temp_dir().join(format!("acmg-cnv-{}.json", std::process::id()));
        let path = path.to_str().unwrap();
        crate::storage::write(path, &file).unwrap();
        let read = crate::storage::read(path).unwrap();
        std::fs::remove_file(path).unwrap();
        let verdict = read.copy_number_variants[0].curations[0].verdict.unwrap();
        assert_eq!(verdict.classification, Classification::Pathogenic);
    }

    #[test]
    fn renames_and_keeps_the_key() {
        let entry = |description: &str| CopyNumberVariant {
            variant: new_variant(
                description, "PMP22", "HGNC:9118", "NM_000304.4",
                CnvKind::Duplication, String::new(),
            )
            .unwrap(),
            kind: CnvKind::Duplication,
            coordinates: None,
            assumed_region: None,
            dosage: None,
            clinvar_id: String::new(),
            curations: Vec::new(),
        };
        let mut variants = [entry("duplication of the PMP-22 gene"), entry("1.5 Mb duplication")];
        let key = variants[0].variant.variant_key().to_string();
        let renamed = rename(&mut variants, &key, " PMP22 duplication ").unwrap();
        assert_eq!(renamed.variant.label(), "PMP22 duplication");
        assert_eq!(variants[0].variant.label(), "PMP22 duplication");
        assert_eq!(renamed.variant.variant_key(), key);
        assert!(rename(&mut variants, &key, "  ").is_err());
        assert!(rename(&mut variants, &key, "1.5-Mb Duplication").is_err());
        assert!(rename(&mut variants, "missing", "x").is_err());
        // a change of punctuation only is not a clash with itself
        assert!(rename(&mut variants, &key, "PMP-22 duplication").is_ok());
    }

    #[test]
    fn every_default_is_in_range() {
        for kind in [CnvKind::Deletion, CnvKind::Duplication] {
            for r in rows(kind) {
                assert!((r.min..=r.max).contains(&r.default), "{}", r.code);
            }
        }
    }
}
