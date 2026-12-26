//! What the evidence suggests for one variant and disease, under the rules in force.

use serde::Serialize;

use crate::evidence::Suggestion;
use crate::model::{Criterion, CurationFile, Strength};

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionSet {
    pub suggestions: Vec<Suggestion>,
    /// Where the frequency thresholds came from; `None` for the general rules
    pub frequency_basis: Option<String>,
    pub bs1: Option<f64>,
}

fn criterion(code: &str) -> Option<Criterion> {
    serde_json::from_value(serde_json::Value::String(code.to_string())).ok()
}

pub fn suggest(file: &CurationFile, key: &str, disease_id: &str, use_general: bool) -> SuggestionSet {
    let Some(entry) = file.variants.iter().find(|v| v.variant.variant_key() == key) else {
        return SuggestionSet::default();
    };
    let gene = entry.variant.symbol();
    let spec = file.specifications.get(gene).filter(|_| !use_general);
    // thresholds the curator entered for this disease come before the panel's
    let rule = file
        .frequency_rules
        .iter()
        .find(|r| r.gene == gene && r.disease_id == disease_id)
        .cloned()
        .or_else(|| spec.and_then(|s| s.frequency_rule()));
    let mut set = SuggestionSet {
        frequency_basis: rule.as_ref().map(|r| r.source.clone()),
        bs1: rule.as_ref().and_then(|r| r.bs1_threshold()),
        ..Default::default()
    };
    let Some(evidence) = &entry.evidence else {
        return set;
    };
    set.suggestions = evidence.suggestions.clone();
    if let Some(rule) = &rule {
        set.suggestions
            .retain(|s| !["BA1", "BS1", "PM2"].contains(&s.code.as_str()));
        if let Some(check) = evidence.gnomad.as_ref().and_then(|g| rule.check(g)) {
            set.suggestions.extend(check.suggestions);
        }
    }
    let Some(spec) = spec else {
        return set;
    };
    // the panel's computational rule replaces the general calibration
    set.suggestions.retain(|s| s.code != "PP3" && s.code != "BP4");
    if let Some(score) = evidence.revel.as_ref().and_then(|r| r.score).filter(|_| spec.confirmed) {
        let t = &spec.thresholds;
        let call = if let Some(min) = t.revel_pp3_min.filter(|min| score >= *min) {
            Some(("PP3", format!("REVEL {score} is at least {min}")))
        } else {
            t.revel_bp4_max
                .filter(|max| score <= *max)
                .map(|max| ("BP4", format!("REVEL {score} is at most {max}")))
        };
        if let Some((code, reason)) = call {
            set.suggestions.push(Suggestion {
                code: code.to_string(),
                strength: Strength::Supporting,
                reason: format!("{reason} ({})", spec.label()),
            });
        }
    }
    set.suggestions
        .retain(|s| criterion(&s.code).is_some_and(|c| spec.allows(c, s.strength)));
    set
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evidence::{Evidence, Revel};
    use crate::model::CuratedVariant;
    use crate::specification::{SpecCriterion, Specification, Thresholds};
    use ga4ghphetools::dto::hgvs_variant::HgvsVariant;
    use std::collections::BTreeMap;

    #[test]
    fn the_panel_replaces_general_revel_thresholds() {
        let variant = HgvsVariant::new_from_parts(
            "hg38".into(), "chr12".into(), 112489105, "A".into(), "G".into(), "PTPN11".into(),
            "HGNC:9644".into(), "c.1529A>G".into(), "NM_002834.5".into(), String::new(),
        );
        let key = variant.variant_key();
        let evidence = Evidence {
            retrieved: "today".into(),
            gnomad: None,
            revel: Some(Revel { score: Some(0.959) }),
            clinvar: None,
            suggestions: vec![Suggestion {
                code: "PP3".into(),
                strength: Strength::Strong,
                reason: "general".into(),
            }],
            errors: Vec::new(),
        };
        let mut file = CurationFile::default();
        file.variants.push(CuratedVariant { variant, evidence: Some(evidence), curations: Vec::new() });
        let pp3 = SpecCriterion {
            applicable: true,
            strengths: vec![Strength::Supporting],
            ..Default::default()
        };
        file.specifications.insert("PTPN11".into(), Specification {
            id: "GN043".into(), gene: "PTPN11".into(), title: String::new(), version: "2.3".into(),
            approved_on: String::new(), url: String::new(), retrieved: String::new(),
            diseases: Vec::new(),
            criteria: BTreeMap::from([(Criterion::PP3, pp3)]),
            thresholds: Thresholds { revel_pp3_min: Some(0.7), ..Default::default() },
            confirmed: false,
        });
        assert!(suggest(&file, &key, "OMIM:1", false).suggestions.is_empty());
        file.specifications.get_mut("PTPN11").unwrap().confirmed = true;
        let set = suggest(&file, &key, "OMIM:1", false);
        assert_eq!(set.suggestions[0].strength, Strength::Supporting);
        let general = suggest(&file, &key, "OMIM:1", true);
        assert_eq!(general.suggestions[0].strength, Strength::Strong);
    }
}
