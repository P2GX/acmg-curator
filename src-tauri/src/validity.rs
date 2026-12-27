//! ClinGen gene-disease validity classifications.

use std::time::Duration;

use serde::{Deserialize, Serialize};

const DOWNLOAD: &str = "https://search.clinicalgenome.org/kb/gene-validity/download";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidityEntry {
    pub disease_id: String,
    pub disease_label: String,
    /// Mode of inheritance, e.g. AD
    pub moi: String,
    /// Definitive, Strong, Moderate, Limited, Disputed, Refuted or No Known Disease Relationship
    pub classification: String,
    pub report: String,
    /// Date of the classification
    pub date: String,
}

/// An assertion the curator confirmed, as ClinGen gave it on the day it was retrieved
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ValidityAssertion {
    #[serde(flatten)]
    pub entry: ValidityEntry,
    pub retrieved: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub curator_orcid: String,
    pub confirmed: String,
}

/// Store the assertion, replacing an earlier one for the same disease and inheritance.
pub fn store(list: &mut Vec<ValidityAssertion>, assertion: ValidityAssertion) {
    let same = |a: &ValidityAssertion| {
        a.entry.disease_id == assertion.entry.disease_id && a.entry.moi == assertion.entry.moi
    };
    match list.iter_mut().find(|a| same(a)) {
        Some(existing) => *existing = assertion,
        None => list.push(assertion),
    }
}

/// What ClinGen says about a gene today; shown to the curator, not saved
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeneValidity {
    pub retrieved: String,
    /// Empty if ClinGen has not curated the gene
    pub entries: Vec<ValidityEntry>,
}

/// The cells of one line, in which every cell is quoted.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let inner = line.strip_prefix('"').and_then(|l| l.strip_suffix('"')).unwrap_or(line);
    inner.split("\",\"").map(|c| c.replace("\"\"", "\"")).collect()
}

/// The entries for one gene; the columns are found by their names.
fn parse(text: &str, hgnc_id: &str) -> Result<Vec<ValidityEntry>, String> {
    let mut lines = text.lines();
    let header = lines
        .by_ref()
        .map(cells)
        .find(|c| c.first().is_some_and(|c| c == "GENE SYMBOL"))
        .ok_or("The ClinGen validity list has an unexpected format")?;
    let column = |name: &str| {
        header
            .iter()
            .position(|h| h == name)
            .ok_or_else(|| format!("The ClinGen validity list has no column {name}"))
    };
    let gene = column("GENE ID (HGNC)")?;
    let [id, label, moi, classification, report, date] = [
        column("DISEASE ID (MONDO)")?,
        column("DISEASE LABEL")?,
        column("MOI")?,
        column("CLASSIFICATION")?,
        column("ONLINE REPORT")?,
        column("CLASSIFICATION DATE")?,
    ];
    Ok(lines
        .map(cells)
        .filter(|c| c.get(gene).is_some_and(|g| g == hgnc_id))
        .map(|c| {
            let cell = |i: usize| c.get(i).map_or("", |c| c.trim()).to_string();
            ValidityEntry {
                disease_id: cell(id),
                disease_label: cell(label),
                moi: cell(moi),
                classification: cell(classification),
                report: cell(report),
                date: cell(date).chars().take(10).collect(),
            }
        })
        .collect())
}

pub async fn fetch(hgnc_id: &str, retrieved: String) -> Result<GeneValidity, String> {
    let text = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("acmg-curator")
        .build()
        .map_err(|e| e.to_string())?
        .get(DOWNLOAD)
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("Could not fetch the ClinGen validity list: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Unreadable ClinGen validity list: {e}"))?;
    let entries = parse(&text, hgnc_id)?;
    Ok(GeneValidity { retrieved, entries })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_entries_of_one_gene() {
        let text = r#""CLINGEN GENE DISEASE VALIDITY CURATIONS","",""
"+++++","+++++","+++++"
"GENE SYMBOL","GENE ID (HGNC)","DISEASE LABEL","DISEASE ID (MONDO)","MOI","SOP","CLASSIFICATION","ONLINE REPORT","CLASSIFICATION DATE","GCEP"
"+++++","+++++","+++++"
"PMP22","HGNC:9118","neuropathy, ""liability""","MONDO:0008087","AD","SOP10","Definitive","https://x","2024-07-08T16:00:00.000Z","Panel"
"PMP2","HGNC:9117","other","MONDO:1","AD","SOP10","Limited","https://y","2024-01-01T00:00:00","Panel"
"#;
        let found = parse(text, "HGNC:9118").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].disease_label, "neuropathy, \"liability\"");
        assert_eq!(found[0].date, "2024-07-08");
        assert!(parse("nothing", "HGNC:1").is_err());
    }

    #[test]
    fn stores_one_assertion_for_each_disease() {
        let json = r#"{"diseaseId":"MONDO:0018997","diseaseLabel":"Noonan syndrome","moi":"AD",
            "classification":"Definitive","report":"https://x","date":"2018-07-24",
            "retrieved":"2026-12-27","curatorOrcid":"0000","confirmed":"2026-12-27"}"#;
        let first: ValidityAssertion = serde_json::from_str(json).unwrap();
        let mut list = Vec::new();
        store(&mut list, first.clone());
        let mut newer = first.clone();
        newer.entry.classification = "Strong".into();
        store(&mut list, newer);
        assert_eq!(list.len(), 1);
        let written = serde_json::to_value(&list[0]).unwrap();
        assert_eq!(written["classification"], "Strong");
        assert_eq!(written["curatorOrcid"], "0000");
    }

    #[test]
    #[ignore = "needs the network"]
    fn looks_up_ptpn11() {
        let found = tauri::async_runtime::block_on(fetch("HGNC:9644", "today".into())).unwrap();
        assert!(
            found.entries.iter().any(|e| e.disease_label == "Noonan syndrome" && e.classification == "Definitive"),
            "{found:?}"
        );
    }
}
