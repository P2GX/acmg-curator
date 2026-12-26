//! Evidence from online services, shown beside the criteria.

use std::time::Duration;

use ga4ghphetools::dto::hgvs_variant::HgvsVariant;
use reqwest::{Client, StatusCode, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::model::Strength;

const GNOMAD_API: &str = "https://gnomad.broadinstitute.org/api";
const MYVARIANT_API: &str = "https://myvariant.info/v1/variant";
const EUTILS_API: &str = "https://eutils.ncbi.nlm.nih.gov/entrez/eutils";

/// What the services reported. A `None` source failed and is listed in `errors`,
/// which is different from a service that answered "nothing found".
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub retrieved: String,
    pub gnomad: Option<Gnomad>,
    pub revel: Option<Revel>,
    pub clinvar: Option<Vec<ClinvarRecord>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub suggestions: Vec<Suggestion>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub errors: Vec<String>,
}

/// gnomAD v4, exomes and genomes combined.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gnomad {
    pub variant_id: String,
    pub found: bool,
    pub allele_count: u64,
    pub allele_number: u64,
    pub homozygotes: u64,
    pub hemizygotes: u64,
    /// Filtering allele frequency (95% confidence, highest population)
    pub faf95: Option<f64>,
    pub faf95_population: Option<String>,
    /// Quality filters that failed
    pub filters: Vec<String>,
    /// For absent variants: fraction of exome samples with at least 20 reads here
    pub exome_over_20: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Revel {
    /// Highest score over transcripts; absent for variants that are not missense
    pub score: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClinvarRecord {
    pub id: String,
    pub accession: String,
    pub name: String,
    pub classification: String,
    pub review_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Suggestion {
    pub code: String,
    pub strength: Strength,
    pub reason: String,
}

pub async fn fetch(variant: &HgvsVariant, retrieved: String) -> Result<Evidence, String> {
    let client = Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent("acmg-curator")
        .build()
        .map_err(|e| e.to_string())?;
    let mut errors = Vec::new();
    let gnomad = fetch_gnomad(&client, variant)
        .await
        .map_err(|e| errors.push(format!("gnomAD: {e}")))
        .ok();
    let revel = fetch_revel(&client, variant)
        .await
        .map_err(|e| errors.push(format!("REVEL: {e}")))
        .ok();
    let clinvar = fetch_clinvar(&client, variant)
        .await
        .map_err(|e| errors.push(format!("ClinVar: {e}")))
        .ok();
    let suggestions = suggest(gnomad.as_ref(), revel.as_ref());
    Ok(Evidence {
        retrieved,
        gnomad,
        revel,
        clinvar,
        suggestions,
        errors,
    })
}

async fn get_json(request: reqwest::RequestBuilder) -> Result<Value, String> {
    request
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())
}

/// Append percent-encoded query parameters.
fn with_params(url: &str, params: &[(&str, &str)]) -> Result<Url, String> {
    Url::parse_with_params(url, params).map_err(|e| e.to_string())
}

fn gnomad_id(variant: &HgvsVariant) -> String {
    format!(
        "{}-{}-{}-{}",
        variant.chr().trim_start_matches("chr"),
        variant.position(),
        variant.ref_allele(),
        variant.alt_allele()
    )
}

async fn gnomad_query(client: &Client, query: &str, variables: Value) -> Result<Value, String> {
    let body = json!({ "query": query, "variables": variables });
    get_json(client.post(GNOMAD_API).json(&body)).await
}

async fn fetch_gnomad(client: &Client, variant: &HgvsVariant) -> Result<Gnomad, String> {
    let id = gnomad_id(variant);
    let query = "query($id: String!) { variant(variantId: $id, dataset: gnomad_r4) {
        joint { ac an homozygote_count hemizygote_count faf95 { popmax popmax_population } }
        exome { filters } genome { filters } } }";
    let response = gnomad_query(client, query, json!({ "id": id })).await?;
    if let Some(gnomad) = parse_gnomad(&id, &response)? {
        return Ok(gnomad);
    }
    // Absent: check that the position was sequenced well enough to mean something
    let query = "query($chrom: String!, $pos: Int!) {
        region(chrom: $chrom, start: $pos, stop: $pos, reference_genome: GRCh38) {
            coverage(dataset: gnomad_r4) { exome { pos over_20 } } } }";
    let variables = json!({
        "chrom": variant.chr().trim_start_matches("chr"),
        "pos": variant.position()
    });
    let response = gnomad_query(client, query, variables).await?;
    let exome_over_20 = response["data"]["region"]["coverage"]["exome"]
        .as_array()
        .and_then(|sites| {
            sites
                .iter()
                .find(|s| s["pos"].as_u64() == Some(u64::from(variant.position())))
        })
        .and_then(|s| s["over_20"].as_f64());
    Ok(Gnomad {
        variant_id: id,
        exome_over_20,
        ..Default::default()
    })
}

/// `Ok(None)` means that gnomAD does not have the variant.
fn parse_gnomad(id: &str, response: &Value) -> Result<Option<Gnomad>, String> {
    if let Some(message) = response["errors"][0]["message"].as_str() {
        return if message == "Variant not found" {
            Ok(None)
        } else {
            Err(message.to_string())
        };
    }
    let data = &response["data"]["variant"];
    let joint = &data["joint"];
    let (Some(ac), Some(an)) = (joint["ac"].as_u64(), joint["an"].as_u64()) else {
        return Err("no combined frequency in the response".to_string());
    };
    let mut filters: Vec<String> = ["exome", "genome"]
        .iter()
        .filter_map(|set| data[set]["filters"].as_array())
        .flatten()
        .filter_map(|f| f.as_str().map(str::to_string))
        .collect();
    filters.sort();
    filters.dedup();
    Ok(Some(Gnomad {
        variant_id: id.to_string(),
        found: true,
        allele_count: ac,
        allele_number: an,
        homozygotes: joint["homozygote_count"].as_u64().unwrap_or(0),
        hemizygotes: joint["hemizygote_count"].as_u64().unwrap_or(0),
        faf95: joint["faf95"]["popmax"].as_f64(),
        faf95_population: joint["faf95"]["popmax_population"].as_str().map(str::to_string),
        filters,
        exome_over_20: None,
    }))
}

async fn fetch_revel(client: &Client, variant: &HgvsVariant) -> Result<Revel, String> {
    if variant.ref_allele().len() != 1 || variant.alt_allele().len() != 1 {
        return Ok(Revel { score: None });
    }
    let url = format!(
        "{MYVARIANT_API}/{}:g.{}{}>{}",
        variant.chr(),
        variant.position(),
        variant.ref_allele(),
        variant.alt_allele()
    );
    let url = with_params(&url, &[("assembly", "hg38"), ("fields", "dbnsfp.revel")])?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if response.status() == StatusCode::NOT_FOUND {
        return Ok(Revel { score: None });
    }
    let value: Value = response
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    Ok(Revel {
        score: highest_number(&value["dbnsfp"]["revel"]),
    })
}

/// The response may hold one score or a list, one for each transcript.
fn highest_number(value: &Value) -> Option<f64> {
    match value {
        Value::Array(items) => items.iter().filter_map(highest_number).reduce(f64::max),
        Value::Object(map) => map.get("score").and_then(highest_number),
        other => other.as_f64(),
    }
}

async fn fetch_clinvar(client: &Client, variant: &HgvsVariant) -> Result<Vec<ClinvarRecord>, String> {
    let term = format!("{}:{}", variant.transcript(), variant.hgvs());
    let url = with_params(
        &format!("{EUTILS_API}/esearch.fcgi"),
        &[("db", "clinvar"), ("retmode", "json"), ("term", &term)],
    )?;
    let search = get_json(client.get(url)).await?;
    let ids: Vec<&str> = search["esearchresult"]["idlist"]
        .as_array()
        .ok_or("unexpected search response")?
        .iter()
        .filter_map(Value::as_str)
        .collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let url = with_params(
        &format!("{EUTILS_API}/esummary.fcgi"),
        &[("db", "clinvar"), ("retmode", "json"), ("id", &ids.join(","))],
    )?;
    let summary = get_json(client.get(url)).await?;
    Ok(ids
        .iter()
        .filter_map(|id| parse_clinvar(id, &summary["result"][*id], variant))
        .collect())
}

/// The search is a text search, so keep only records that name this variant.
fn same_variant(name: &str, transcript: &str, hgvs: &str) -> bool {
    let accession = transcript.split('.').next().unwrap_or(transcript);
    let wanted = format!(":{hgvs}");
    name.starts_with(&format!("{accession}."))
        && name.match_indices(&wanted).any(|(i, _)| {
            let rest = &name[i + wanted.len()..];
            rest.is_empty() || rest.starts_with(' ')
        })
}

fn parse_clinvar(id: &str, record: &Value, variant: &HgvsVariant) -> Option<ClinvarRecord> {
    let name = record["title"].as_str()?;
    if !same_variant(name, variant.transcript(), variant.hgvs()) {
        return None;
    }
    let germline = &record["germline_classification"];
    Some(ClinvarRecord {
        id: id.to_string(),
        accession: record["accession"].as_str().unwrap_or_default().to_string(),
        name: name.to_string(),
        classification: germline["description"].as_str().unwrap_or_default().to_string(),
        review_status: germline["review_status"].as_str().unwrap_or_default().to_string(),
    })
}

/// Only rules that do not depend on the disease. REVEL thresholds are the
/// ClinGen calibration of Pejaver et al. 2022.
fn suggest(gnomad: Option<&Gnomad>, revel: Option<&Revel>) -> Vec<Suggestion> {
    let mut suggestions = Vec::new();
    let mut add = |code: &str, strength, reason: String| {
        suggestions.push(Suggestion {
            code: code.to_string(),
            strength,
            reason,
        })
    };
    if let Some(g) = gnomad {
        if let Some(faf) = g.faf95.filter(|f| *f > 0.05) {
            add("BA1", Strength::StandAlone, format!("gnomAD v4 filtering allele frequency {faf:.3}"));
        }
        if !g.found && g.exome_over_20.is_some_and(|c| c >= 0.9) {
            add("PM2", Strength::Supporting, "Absent from gnomAD v4; position well covered".to_string());
        }
    }
    if let Some(score) = revel.and_then(|r| r.score) {
        use Strength::*;
        let call = if score >= 0.932 {
            Some(("PP3", Strong))
        } else if score >= 0.773 {
            Some(("PP3", Moderate))
        } else if score >= 0.644 {
            Some(("PP3", Supporting))
        } else if score <= 0.016 {
            // Very strong is not offered for benign criteria
            Some(("BP4", Strong))
        } else if score <= 0.183 {
            Some(("BP4", Moderate))
        } else if score <= 0.290 {
            Some(("BP4", Supporting))
        } else {
            None
        };
        if let Some((code, strength)) = call {
            add(code, strength, format!("REVEL {score}"));
        }
    }
    suggestions
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_from_revel() {
        let of = |score| {
            suggest(None, Some(&Revel { score: Some(score) }))
                .first()
                .map(|s| (s.code.clone(), s.strength))
        };
        assert_eq!(of(0.959), Some(("PP3".into(), Strength::Strong)));
        assert_eq!(of(0.644), Some(("PP3".into(), Strength::Supporting)));
        assert_eq!(of(0.5), None);
        assert_eq!(of(0.29), Some(("BP4".into(), Strength::Supporting)));
    }

    #[test]
    fn pm2_needs_coverage() {
        let absent = |exome_over_20| Gnomad { exome_over_20, ..Default::default() };
        assert_eq!(suggest(Some(&absent(Some(0.99))), None).len(), 1);
        assert!(suggest(Some(&absent(Some(0.2))), None).is_empty());
        assert!(suggest(Some(&absent(None)), None).is_empty());
    }

    #[test]
    fn matches_clinvar_names_exactly() {
        let name = "NM_002834.5(PTPN11):c.1529A>G (p.Gln510Arg)";
        assert!(same_variant(name, "NM_002834.5", "c.1529A>G"));
        assert!(!same_variant(name, "NM_002834.5", "c.1529A>C"));
        assert!(!same_variant(name, "NM_000138.5", "c.1529A>G"));
        assert!(!same_variant("NM_1.1(X):c.12dupA", "NM_1.1", "c.12dup"));
    }

    #[test]
    fn absent_is_not_an_error() {
        let response = json!({"errors": [{"message": "Variant not found"}]});
        assert!(parse_gnomad("x", &response).unwrap().is_none());
        assert!(parse_gnomad("x", &json!({"errors": [{"message": "rate limit"}]})).is_err());
    }

    #[test]
    fn takes_the_highest_score() {
        assert_eq!(highest_number(&json!([{"score": 0.2}, {"score": 0.7}])), Some(0.7));
        assert_eq!(highest_number(&json!({"score": [0.1, 0.3]})), Some(0.3));
        assert_eq!(highest_number(&Value::Null), None);
    }

    #[tokio::test]
    #[ignore = "calls gnomAD, myvariant.info and ClinVar"]
    async fn live_evidence() {
        for (hgvs, pos, reference, alt) in [
            ("c.1529A>G", 112489105, "A", "G"),
            ("c.1529A>C", 112489105, "A", "C"),
        ] {
            let variant = HgvsVariant::new_from_parts(
                "hg38".into(), "chr12".into(), pos, reference.into(), alt.into(), "PTPN11".into(),
                "HGNC:9644".into(), hgvs.into(), "NM_002834.5".into(), String::new(),
            );
            let evidence = fetch(&variant, "today".into()).await.unwrap();
            println!("{}", serde_json::to_string(&evidence).unwrap());
            assert!(evidence.errors.is_empty());
        }
    }
}
