//! ClinGen dosage sensitivity curations of genes and regions (GRCh38 lists).

use std::time::Duration;

use serde::{Deserialize, Serialize};

const GENES: &str = "https://ftp.clinicalgenome.org/ClinGen_gene_curation_list_GRCh38.tsv";
const REGIONS: &str = "https://ftp.clinicalgenome.org/ClinGen_region_curation_list_GRCh38.tsv";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DosageEntry {
    /// Gene symbol, or ISCA ID of a region
    pub id: String,
    pub name: String,
    /// e.g. chr17:14194598-15519638
    pub location: String,
    /// ClinGen's codes: 3 sufficient evidence, 0 none; empty if not evaluated
    pub haplo_score: String,
    pub triplo_score: String,
    pub evaluated: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DosageLookup {
    pub retrieved: String,
    pub gene: Option<DosageEntry>,
    /// Curated regions that overlap the gene
    pub regions: Vec<DosageEntry>,
}

/// `chr17:100-200` as (chromosome, start, end)
pub fn parse_location(text: &str) -> Option<(&str, u64, u64)> {
    let (chr, range) = text.trim().split_once(':')?;
    let (start, end) = range.split_once('-')?;
    Some((chr, start.trim().parse().ok()?, end.trim().parse().ok()?))
}

/// The entries of a list; the columns are found by their names.
fn parse(text: &str, id_column: &str, name_column: &str) -> Result<Vec<DosageEntry>, String> {
    let mut lines = text.lines();
    let header: Vec<&str> = lines
        .find(|l| l.starts_with(id_column))
        .ok_or("The ClinGen list has an unexpected format")?
        .split('\t')
        .collect();
    let column = |name: &str| {
        header
            .iter()
            .position(|h| *h == name)
            .ok_or_else(|| format!("The ClinGen list has no column {name}"))
    };
    let [id, name, location, haplo, triplo, evaluated] = [
        column(id_column)?,
        column(name_column)?,
        column("Genomic Location")?,
        column("Haploinsufficiency Score")?,
        column("Triplosensitivity Score")?,
        column("Date Last Evaluated")?,
    ];
    Ok(lines
        .filter(|l| !l.starts_with('#'))
        .map(|line| {
            let cells: Vec<&str> = line.split('\t').collect();
            let cell = |i: usize| cells.get(i).map_or("", |c| c.trim()).to_string();
            DosageEntry {
                id: cell(id),
                name: cell(name),
                location: cell(location),
                haplo_score: cell(haplo),
                triplo_score: cell(triplo),
                evaluated: cell(evaluated),
            }
        })
        .collect())
}

fn select(symbol: &str, genes: &str, regions: &str, retrieved: String) -> Result<DosageLookup, String> {
    let gene = parse(genes, "#Gene Symbol", "#Gene Symbol")?
        .into_iter()
        .find(|g| g.id == symbol);
    let position = gene.as_ref().and_then(|g| parse_location(&g.location));
    let regions = parse(regions, "#ISCA ID", "ISCA Region Name")?
        .into_iter()
        .filter(|r| match (position, parse_location(&r.location)) {
            (Some((chr, start, end)), Some((c, s, e))) => c == chr && s <= end && start <= e,
            _ => false,
        })
        .collect();
    Ok(DosageLookup { retrieved, gene, regions })
}

pub async fn fetch(symbol: &str, retrieved: String) -> Result<DosageLookup, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .user_agent("acmg-curator")
        .build()
        .map_err(|e| e.to_string())?;
    let get = |url: &'static str| {
        let request = client.get(url).send();
        async move {
            request
                .await
                .and_then(|r| r.error_for_status())
                .map_err(|e| format!("Could not fetch the ClinGen dosage list: {e}"))?
                .text()
                .await
                .map_err(|e| format!("Unreadable ClinGen dosage list: {e}"))
        }
    };
    let genes = get(GENES).await?;
    let regions = get(REGIONS).await?;
    select(symbol, &genes, &regions, retrieved)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEADER: &str = "Genomic Location\tHaploinsufficiency Score\tTriplosensitivity Score\tDate Last Evaluated";

    #[test]
    fn finds_the_gene_and_overlapping_regions() {
        let genes = format!("#x\n#Gene Symbol\t{HEADER}\nPMP22\tchr17:15229779-15265326\t3\t0\t2012-07-12\n");
        let regions = format!(
            "#ISCA ID\tISCA Region Name\t{HEADER}\n\
             ISCA-37436\t17p12 recurrent\tchr17:14194598-15519638\t3\t3\t2025-09-12\n\
             ISCA-1\telsewhere\tchr1:1-100\t3\t3\t2020-01-01\n"
        );
        let found = select("PMP22", &genes, &regions, "today".into()).unwrap();
        assert_eq!(found.gene.unwrap().triplo_score, "0");
        assert_eq!(found.regions.len(), 1);
        assert_eq!(found.regions[0].triplo_score, "3");
    }

    #[test]
    #[ignore = "needs the network"]
    fn looks_up_pmp22() {
        let found = tauri::async_runtime::block_on(fetch("PMP22", "today".into())).unwrap();
        assert!(found.regions.iter().any(|r| r.id == "ISCA-37436" && r.triplo_score == "3"), "{found:?}");
    }
}
