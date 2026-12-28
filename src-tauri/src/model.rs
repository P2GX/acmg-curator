//! The contents of a curation file (JSON).

use std::collections::BTreeMap;

use ga4ghphetools::dto::hgvs_variant::HgvsVariant;
use serde::{Deserialize, Serialize};

use crate::cnv::CopyNumberVariant;
use crate::evidence::Evidence;
use crate::rarity::FrequencyRule;
use crate::repeat::{RepeatRanges, RepeatVariant};
use crate::validity::ValidityAssertion;
use crate::scoring::Verdict;
use crate::specification::Specification;

pub const SCHEMA_VERSION: &str = "1.0";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CurationFile {
    pub schema_version: String,
    /// Keyed by gene symbol
    #[serde(default)]
    pub genes: BTreeMap<String, Gene>,
    #[serde(default)]
    pub variants: Vec<CuratedVariant>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub copy_number_variants: Vec<CopyNumberVariant>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repeat_variants: Vec<RepeatVariant>,
    /// Variants that were dropped before they could be curated
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rejected_entries: Vec<RejectedEntry>,
    /// At most one for each gene and disease
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repeat_ranges: Vec<RepeatRanges>,
    /// At most one for each gene and disease
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub frequency_rules: Vec<FrequencyRule>,
    /// Expert panel rules, keyed by gene symbol
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub specifications: BTreeMap<String, Specification>,
}

/// A variant that did not get as far as a curation, and why
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RejectedEntry {
    pub gene: String,
    /// The variant as the publication gives it
    pub description: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pmids: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub curator_orcid: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
}

impl RejectedEntry {
    pub fn validate(&self) -> Result<(), String> {
        if [&self.gene, &self.description, &self.reason].iter().any(|t| t.trim().is_empty()) {
            return Err("Give the gene, the variant and the reason".to_string());
        }
        Ok(())
    }
}

impl Default for CurationFile {
    fn default() -> Self {
        Self {
            schema_version: SCHEMA_VERSION.to_string(),
            genes: BTreeMap::new(),
            variants: Vec::new(),
            copy_number_variants: Vec::new(),
            repeat_variants: Vec::new(),
            repeat_ranges: Vec::new(),
            rejected_entries: Vec::new(),
            frequency_rules: Vec::new(),
            specifications: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gene {
    pub symbol: String,
    pub hgnc_id: String,
    /// Absent for genes without a MANE Select transcript
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mane_select: Option<String>,
    /// ClinGen gene-disease validity assertions that the curator confirmed
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub validity_assertions: Vec<ValidityAssertion>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CuratedVariant {
    pub variant: HgvsVariant,
    /// What the online services reported when it was last fetched
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Evidence>,
    /// One per disease
    #[serde(default)]
    pub curations: Vec<Curation>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Curation {
    pub disease_id: String,
    pub disease_label: String,
    /// The curator has completed this curation
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub finished: bool,
    /// Why the curator rejects it, whatever the classification; empty if not rejected
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rejection: String,
    /// A missing criterion has not been evaluated yet
    #[serde(default)]
    pub criteria: BTreeMap<Criterion, Evaluation>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comment: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub curator_orcid: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// Ignore the gene's expert panel rules for this disease
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub use_general_rules: bool,
    /// The expert panel rules in force at the last change, e.g. "GN043 v2.3"
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub specification: String,
    /// Calculated from the criteria; absent until one has been evaluated
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evaluation {
    pub status: Status,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comment: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pmids: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    NotMet,
    NotApplicable,
    Met(Strength),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Strength {
    Supporting,
    Moderate,
    Strong,
    VeryStrong,
    StandAlone,
}

/// ACMG/AMP criteria. PP5 and BP6 are retired and left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Criterion {
    PVS1,
    PS1, PS2, PS3, PS4,
    PM1, PM2, PM3, PM4, PM5, PM6,
    PP1, PP2, PP3, PP4,
    BA1,
    BS1, BS2, BS3, BS4,
    BP1, BP2, BP3, BP4, BP5, BP7,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_fields_are_left_out_and_read_back() {
        let evaluation = Evaluation {
            status: Status::Met(Strength::Supporting),
            comment: String::new(),
            pmids: Vec::new(),
        };
        let json = serde_json::to_string(&BTreeMap::from([(Criterion::PM2, evaluation)])).unwrap();
        assert_eq!(json, r#"{"PM2":{"status":{"met":"supporting"}}}"#);
        let read: BTreeMap<Criterion, Evaluation> = serde_json::from_str(&json).unwrap();
        assert!(read[&Criterion::PM2].pmids.is_empty());
    }
}
