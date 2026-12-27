//! Gene lookup with the HGNC REST service.

use std::time::Duration;

use serde_json::Value;

use crate::model::Gene;

pub async fn fetch_gene(symbol: &str) -> Result<Gene, String> {
    // The symbol becomes part of the URL
    if symbol.is_empty() || !symbol.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(format!("'{symbol}' is not a gene symbol"));
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?;
    let response = client
        .get(format!("https://rest.genenames.org/fetch/symbol/{symbol}"))
        .header(reqwest::header::ACCEPT, "application/json")
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|e| format!("HGNC request failed: {e}"))?;
    let body = response.text().await.map_err(|e| e.to_string())?;
    parse_gene(symbol, &body)
}

fn parse_gene(symbol: &str, json: &str) -> Result<Gene, String> {
    let value: Value = serde_json::from_str(json).map_err(|e| format!("Bad HGNC response: {e}"))?;
    let doc = &value["response"]["docs"][0];
    let (Some(approved), Some(hgnc_id)) = (doc["symbol"].as_str(), doc["hgnc_id"].as_str()) else {
        return Err(format!(
            "HGNC has no approved symbol '{symbol}'. It may be an older symbol."
        ));
    };
    let mane_select = doc["mane_select"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .find(|id| id.starts_with("NM_"))
        .map(str::to_string);
    Ok(Gene {
        symbol: approved.to_string(),
        hgnc_id: hgnc_id.to_string(),
        mane_select,
        validity_assertions: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_gene() {
        let json = r#"{"response":{"docs":[{"symbol":"BRAF","hgnc_id":"HGNC:1097",
            "mane_select":["ENST00000646891.2","NM_004333.6"]}]}}"#;
        let gene = parse_gene("BRAF", json).unwrap();
        assert_eq!(gene.hgnc_id, "HGNC:1097");
        assert_eq!(gene.mane_select.as_deref(), Some("NM_004333.6"));
    }

    #[test]
    fn reports_an_unknown_symbol() {
        assert!(parse_gene("XYZ", r#"{"response":{"docs":[]}}"#).is_err());
    }

    #[tokio::test]
    #[ignore = "calls HGNC and VariantValidator"]
    async fn live_lookup() {
        let gene = fetch_gene("PTPN11").await.unwrap();
        println!("{gene:?}");
        let transcript = gene.mane_select.clone().unwrap();
        let validate = |allele: &'static str| {
            let (gene, transcript) = (gene.clone(), transcript.clone());
            tokio::task::spawn_blocking(move || crate::validate(&gene, &transcript, allele))
        };
        let good = validate("c.1529A>G").await.unwrap().unwrap();
        println!("{}", serde_json::to_string(&good).unwrap());
        let bad = validate("c.1529T>G").await.unwrap();
        println!("{bad:?}");
        assert!(bad.is_err());
    }
}
