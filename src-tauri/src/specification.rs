//! Expert panel (VCEP) specifications from the ClinGen CSpec Registry.

use std::collections::BTreeMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::{Criterion, Strength};
use crate::rarity::FrequencyRule;

const REGISTRY_API: &str = "https://cspec.genome.network/cspec/SequenceVariantInterpretation/id";
const REGISTRY_PAGE: &str = "https://cspec.genome.network/cspec/ui/svi/doc";
const REGISTRY_GENES: &str = "https://cspec.genome.network/cspec/Gene/id";

/// The rules of one panel for one gene.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Specification {
    pub id: String,
    pub gene: String,
    pub title: String,
    pub version: String,
    pub approved_on: String,
    pub url: String,
    pub retrieved: String,
    /// Diseases and modes of inheritance the panel wrote these rules for
    pub diseases: Vec<String>,
    pub criteria: BTreeMap<Criterion, SpecCriterion>,
    pub thresholds: Thresholds,
    /// The thresholds were read from free text; they are only used once checked
    #[serde(default)]
    pub confirmed: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpecCriterion {
    pub applicable: bool,
    pub strengths: Vec<Strength>,
    pub instructions: String,
    pub comments: String,
    pub strength_rules: Vec<StrengthRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrengthRule {
    pub strength: Strength,
    pub text: String,
}

/// Frequencies are fractions.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Thresholds {
    pub ba1: Option<f64>,
    pub bs1: Option<f64>,
    pub pm2_max: Option<f64>,
    pub revel_pp3_min: Option<f64>,
    pub revel_bp4_max: Option<f64>,
}

impl Specification {
    pub fn label(&self) -> String {
        format!("{} v{}", self.id, self.version)
    }

    pub fn allows(&self, criterion: Criterion, strength: Strength) -> bool {
        self.criteria
            .get(&criterion)
            .is_none_or(|c| c.applicable && c.strengths.contains(&strength))
    }

    /// The panel's thresholds as a frequency rule, once confirmed.
    pub fn frequency_rule(&self) -> Option<FrequencyRule> {
        let t = &self.thresholds;
        if !self.confirmed {
            return None;
        }
        Some(FrequencyRule {
            gene: self.gene.clone(),
            disease_id: String::new(),
            ba1: t.ba1?,
            bs1: Some(t.bs1?),
            estimate: None,
            pm2_max: t.pm2_max.unwrap_or(0.0),
            source: self.label(),
        })
    }
}

impl Thresholds {
    pub fn validate(&self) -> Result<(), String> {
        let ok = |x: Option<f64>| x.is_none_or(|x| (0.0..=1.0).contains(&x));
        if ![self.ba1, self.bs1, self.pm2_max, self.revel_pp3_min, self.revel_bp4_max]
            .into_iter()
            .all(ok)
        {
            return Err("Frequencies must be 0–100% and REVEL scores 0–1".to_string());
        }
        if matches!((self.bs1, self.ba1), (Some(bs1), Some(ba1)) if bs1 >= ba1) {
            return Err("The BS1 threshold must be below the BA1 threshold".to_string());
        }
        if matches!((self.revel_bp4_max, self.revel_pp3_min), (Some(b), Some(p)) if b >= p) {
            return Err("The BP4 score must be below the PP3 score".to_string());
        }
        Ok(())
    }
}

/// Accepts `GN043` or the address of the specification page.
pub fn parse_id(input: &str) -> Result<String, String> {
    input
        .split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::to_ascii_uppercase)
        .find(|part| {
            part.strip_prefix("GN")
                .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        })
        .ok_or_else(|| "Enter a specification ID such as GN043, or its web address".to_string())
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent("acmg-curator")
        .build()
        .map_err(|e| e.to_string())
}

/// A specification that the registry lists for a gene.
#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelSummary {
    pub id: String,
    pub title: String,
    pub version: String,
    pub approved_on: String,
    pub state: String,
    pub url: String,
}

/// The current specifications for a gene; empty if no panel has published one.
pub async fn find(gene: &str) -> Result<Vec<PanelSummary>, String> {
    if gene.is_empty() || !gene.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return Err(format!("Not a gene symbol: {gene}"));
    }
    let failed = |e| format!("Could not search the registry for {gene}: {e}");
    let response = client()?
        .get(format!("{REGISTRY_GENES}/{gene}"))
        .send()
        .await
        .map_err(failed)?;
    // the registry does not know the gene at all
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(Vec::new());
    }
    let value: Value = response
        .error_for_status()
        .map_err(failed)?
        .json()
        .await
        .map_err(failed)?;
    Ok(summaries(&value))
}

fn summaries(value: &Value) -> Vec<PanelSummary> {
    items(&value["data"]["ldFor"]["SequenceVariantInterpretation"])
        .filter_map(|entry| {
            let content = &entry["entContent"];
            // old versions that a newer specification replaced
            if content["hideFlag"] == true || content["legacyReplaced"] == true {
                return None;
            }
            let id = text(&entry["entId"]);
            Some(PanelSummary {
                title: text(&content["title"]),
                version: text(&content["version"]),
                approved_on: text(&content["approvedOn"]).chars().take(10).collect(),
                state: items(&content["states"])
                    .find(|s| s["current"] == true)
                    .map(|s| text(&s["name"]))
                    .unwrap_or_default(),
                url: format!("{REGISTRY_PAGE}/{id}"),
                id,
            })
        })
        .collect()
}

pub async fn fetch(id: &str, gene: &str, retrieved: String) -> Result<Specification, String> {
    let value: Value = client()?
        .get(format!("{REGISTRY_API}/{id}"))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("Could not fetch {id}: {e}"))?
        .json()
        .await
        .map_err(|e| format!("Unreadable specification {id}: {e}"))?;
    parse(id, gene, retrieved, &value)
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().replace('\\', "").trim().to_string()
}

fn items(value: &Value) -> impl Iterator<Item = &Value> {
    value.as_array().into_iter().flatten()
}

fn strength(name: &str) -> Option<Strength> {
    match name {
        "Supporting" => Some(Strength::Supporting),
        "Moderate" => Some(Strength::Moderate),
        "Strong" => Some(Strength::Strong),
        "Very Strong" => Some(Strength::VeryStrong),
        "Stand Alone" => Some(Strength::StandAlone),
        _ => None,
    }
}

/// The number that follows `≥`, `≤` and the like; a percentage becomes a fraction.
fn number_after(text: &str, markers: &[&str]) -> Option<f64> {
    let (start, marker) = markers
        .iter()
        .filter_map(|m| text.find(m).map(|i| (i, m)))
        .min_by_key(|(i, _)| *i)?;
    let rest = text[start + marker.len()..].trim_start();
    let end = rest
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(rest.len());
    let number: f64 = rest[..end].trim_end_matches('.').parse().ok()?;
    Some(if rest[end..].trim_start().starts_with('%') {
        // avoid rounding noise such as 0.00025000000000000001
        format!("{:e}", number / 100.0).parse().ok()?
    } else {
        number
    })
}

/// A first reading of the free text, for the curator to check.
fn guess_thresholds(criteria: &BTreeMap<Criterion, SpecCriterion>) -> Thresholds {
    let instructions = |c| {
        criteria
            .get(&c)
            .filter(|s| s.applicable)
            .map_or("", |s| s.instructions.as_str())
    };
    let above = ["≥", ">=", ">"];
    let below = ["≤", "<=", "<"];
    let after_revel = |t: &str, markers: &[&str]| {
        t.find("REVEL").and_then(|i| number_after(&t[i..], markers))
    };
    let pm2 = instructions(Criterion::PM2);
    Thresholds {
        ba1: number_after(instructions(Criterion::BA1), &above),
        bs1: number_after(instructions(Criterion::BS1), &above),
        pm2_max: if pm2.to_lowercase().contains("absent") {
            Some(0.0)
        } else {
            number_after(pm2, &below)
        },
        revel_pp3_min: after_revel(instructions(Criterion::PP3), &above),
        revel_bp4_max: after_revel(instructions(Criterion::BP4), &below),
    }
}

fn parse(id: &str, gene: &str, retrieved: String, response: &Value) -> Result<Specification, String> {
    let data = &response["data"];
    let content = &data["entContent"];
    let genes: Vec<&Value> = items(&data["ld"]["RuleSet"])
        .flat_map(|set| items(&set["entContent"]["genes"]))
        .collect();
    let mut diseases = Vec::new();
    for entry in genes.iter().filter(|g| g["gene"] == gene) {
        for disease in items(&entry["diseases"]) {
            let line = format!(
                "{} ({})",
                text(&disease["preferredTitle"]),
                text(&disease["preferredModeOfInheritance"])
            );
            if !diseases.contains(&line) {
                diseases.push(line);
            }
        }
    }
    if !genes.iter().any(|g| g["gene"] == gene) {
        let covered: Vec<String> = genes.iter().map(|g| text(&g["gene"])).collect();
        return Err(format!("{id} covers {}, not {gene}", covered.join(", ")));
    }

    let mut criteria = BTreeMap::new();
    for code in items(&data["ld"]["CriteriaCode"]) {
        let entry = &code["entContent"];
        let for_gene = entry["gene"].as_array().is_none_or(|g| g.iter().any(|g| g == gene));
        // PP5 and BP6 are not offered at all
        let Ok(criterion) = serde_json::from_value::<Criterion>(entry["label"].clone()) else {
            continue;
        };
        if !for_gene {
            continue;
        }
        let strength_rules: Vec<StrengthRule> = items(&entry["strengthDescriptor"])
            .filter(|s| s["applicability"] == "Applicable")
            .filter_map(|s| {
                Some(StrengthRule {
                    strength: strength(s["strength"].as_str()?)?,
                    text: text(&s["text"]),
                })
            })
            .collect();
        criteria.insert(
            criterion,
            SpecCriterion {
                applicable: entry["applicability"] == "Applicable",
                strengths: strength_rules.iter().map(|r| r.strength).collect(),
                instructions: text(&entry["instructionsToUse"]),
                comments: text(&entry["additionalComments"]),
                strength_rules,
            },
        );
    }
    if criteria.is_empty() {
        return Err(format!("{id} has no criteria that this app can read"));
    }
    let thresholds = guess_thresholds(&criteria);
    Ok(Specification {
        id: id.to_string(),
        gene: gene.to_string(),
        title: text(&content["title"]),
        version: text(&content["version"]),
        approved_on: text(&content["approvedOn"]).chars().take(10).collect(),
        url: format!("{REGISTRY_PAGE}/{id}"),
        retrieved,
        diseases,
        criteria,
        thresholds,
        confirmed: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_current_specifications() {
        let value = serde_json::json!({"data": {"ldFor": {"SequenceVariantInterpretation": [
            {"entId": "GN004", "entContent": {"hideFlag": true, "legacyReplaced": true}},
            {"entId": "GN043", "entContent": {
                "title": "PTPN11 rules", "version": "2.3", "approvedOn": "2024-12-03T02:44:48Z",
                "states": [{"current": false, "name": "Pilot Rules In Prep"},
                           {"current": true, "name": "Released"}]}}
        ]}}});
        let found = summaries(&value);
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].id.as_str(), found[0].approved_on.as_str()), ("GN043", "2024-12-03"));
        assert_eq!(found[0].state, "Released");
        assert!(summaries(&serde_json::json!({"data": {}})).is_empty());
    }

    #[test]
    #[ignore = "needs the network"]
    fn finds_the_panel_for_a_gene() {
        let found = tauri::async_runtime::block_on(find("PTPN11")).unwrap();
        assert!(found.iter().any(|p| p.id == "GN043"), "{found:?}");
        assert!(tauri::async_runtime::block_on(find("NOTAGENE")).unwrap().is_empty());
        assert!(tauri::async_runtime::block_on(find("A1BG")).unwrap().is_empty());
    }
    use serde_json::json;

    #[test]
    fn reads_ids() {
        assert_eq!(parse_id("gn043").unwrap(), "GN043");
        assert_eq!(parse_id("https://cspec.genome.network/cspec/ui/svi/doc/GN043").unwrap(), "GN043");
        assert!(parse_id("PTPN11").is_err());
    }

    #[test]
    fn reads_numbers() {
        assert_eq!(number_after("frequency ≥0.025%.", &["≥"]), Some(0.00025));
        assert_eq!(number_after("REVEL ≥ 0.7. For splicing", &["≥"]), Some(0.7));
        assert_eq!(number_after("no number", &["≥"]), None);
    }

    fn response() -> Value {
        json!({"data": {
            "entContent": {"title": "T", "version": "2.3", "approvedOn": "2024-12-03T02:44:48Z"},
            "ld": {
                "RuleSet": [{"entContent": {"genes": [{"gene": "PTPN11", "diseases": [
                    {"preferredTitle": "RASopathy", "preferredModeOfInheritance": "Autosomal dominant inheritance"}]}]}}],
                "CriteriaCode": [
                    {"entContent": {"label": "PP3", "gene": ["PTPN11"], "applicability": "Applicable",
                        "instructionsToUse": "For missense variants: REVEL ≥ 0.7.",
                        "strengthDescriptor": [
                            {"applicability": "Applicable", "strength": "Supporting", "text": "x"},
                            {"applicability": "Not applicable", "strength": "Strong", "text": ""}]}},
                    {"entContent": {"label": "PVS1", "applicability": "Not applicable"}},
                    {"entContent": {"label": "PP5", "applicability": "Not Applicable for this VCEP"}}
                ]
            }
        }})
    }

    #[test]
    fn reads_a_specification() {
        let spec = parse("GN043", "PTPN11", "today".into(), &response()).unwrap();
        assert_eq!(spec.label(), "GN043 v2.3");
        assert_eq!(spec.criteria.len(), 2);
        assert!(spec.allows(Criterion::PP3, Strength::Supporting));
        assert!(!spec.allows(Criterion::PP3, Strength::Strong));
        assert!(!spec.allows(Criterion::PVS1, Strength::VeryStrong));
        assert_eq!(spec.thresholds.revel_pp3_min, Some(0.7));
        assert!(!spec.confirmed);
        assert!(parse("GN043", "NF1", "today".into(), &response()).is_err());
    }

    #[tokio::test]
    #[ignore = "calls the CSpec Registry"]
    async fn live_specification() {
        let spec = fetch("GN043", "PTPN11", "today".into()).await.unwrap();
        println!("{} {:?}", spec.label(), spec.diseases);
        println!("{}", serde_json::to_string(&spec.thresholds).unwrap());
        for (criterion, c) in &spec.criteria {
            println!("{criterion:?} {} {:?}", c.applicable, c.strengths);
        }
        println!("{}", serde_json::to_string(&spec).unwrap().len());
    }
}
