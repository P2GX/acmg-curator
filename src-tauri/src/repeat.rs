//! Repeat expansions, classified by the number of repeat units.

use std::time::Duration;

use serde::{Deserialize, Serialize};

const EFETCH: &str = "https://eutils.ncbi.nlm.nih.gov/entrez/eutils/efetch.fcgi";

/// Size ranges for one gene and disease.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepeatRanges {
    pub gene: String,
    pub disease_id: String,
    /// Largest normal size
    pub normal_max: u32,
    /// Largest premutation size, if the disorder has a premutation
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub premutation_max: Option<u32>,
    /// Smallest fully penetrant size; anything between is reduced penetrance
    pub pathogenic_min: u32,
    pub source: String,
}

impl RepeatRanges {
    pub fn validate(&self) -> Result<(), String> {
        let premutation = self.premutation_max.unwrap_or(self.normal_max);
        if self.premutation_max.is_some_and(|p| p <= self.normal_max)
            || self.pathogenic_min <= premutation
        {
            return Err("The ranges must increase: normal, premutation, full penetrance".to_string());
        }
        if self.source.trim().is_empty() {
            return Err("Give the source of the ranges".to_string());
        }
        Ok(())
    }

    fn category(&self, count: u32) -> RepeatClass {
        if count >= self.pathogenic_min {
            RepeatClass::Pathogenic
        } else if count <= self.normal_max {
            RepeatClass::Normal
        } else if self.premutation_max.is_some_and(|p| count <= p) {
            RepeatClass::Premutation
        } else {
            RepeatClass::ReducedPenetrance
        }
    }

    pub fn classify(&self, min: u32, max: u32) -> RepeatClass {
        let class = self.category(min);
        if class == self.category(max) {
            class
        } else {
            RepeatClass::Indeterminate
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum RepeatClass {
    Normal,
    Premutation,
    #[serde(rename = "Reduced penetrance")]
    ReducedPenetrance,
    Pathogenic,
    /// The reported size spans more than one range
    #[serde(rename = "Spans two ranges")]
    Indeterminate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepeatVariant {
    pub key: String,
    pub gene: String,
    pub hgnc_id: String,
    pub transcript: String,
    /// Normalised, e.g. c.*224_*283CTG[1000]
    pub hgvs: String,
    /// As the curator entered it
    pub published: String,
    pub unit: String,
    /// Uninterrupted units in the transcript; absent if it could not be checked
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_units: Option<u32>,
    pub count_min: u32,
    pub count_max: u32,
    /// Entered by the curator; empty if unknown
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub clinvar_id: String,
    /// One per disease
    #[serde(default)]
    pub curations: Vec<RepeatCuration>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RepeatCuration {
    pub disease_id: String,
    pub disease_label: String,
    /// The curator has completed this curation
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub finished: bool,
    /// Why the curator rejects it, whatever the classification; empty if not rejected
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rejection: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comment: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pmids: Vec<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub curator_orcid: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub date: String,
    /// Follows from the size ranges; absent until they are entered
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<RepeatClass>,
}

/// Set every verdict from the ranges for its gene and disease.
pub fn classify(variant: &mut RepeatVariant, ranges: &[RepeatRanges]) {
    for curation in &mut variant.curations {
        curation.verdict = ranges
            .iter()
            .find(|r| r.gene == variant.gene && r.disease_id == curation.disease_id)
            .map(|r| r.classify(variant.count_min, variant.count_max));
    }
}

/// A position in a transcript, counted from the coding sequence.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Position {
    /// c.-N
    Upstream(u64),
    /// c.N
    Coding(u64),
    /// c.*N
    Downstream(u64),
}

#[derive(Debug, PartialEq)]
pub struct Parsed {
    start: String,
    end: Option<String>,
    pub unit: String,
    pub count_min: u32,
    pub count_max: u32,
}

fn position(text: &str) -> Option<Position> {
    let number = |t: &str| t.parse::<u64>().ok().filter(|n| *n > 0);
    if let Some(rest) = text.strip_prefix('*') {
        number(rest).map(Position::Downstream)
    } else if let Some(rest) = text.strip_prefix('-') {
        number(rest).map(Position::Upstream)
    } else {
        number(text).map(Position::Coding)
    }
}

/// Accepts c.*224CTG[1000], c.*224_*283CTG[58] and ranges such as [50_80] or [(50_80)].
/// A missing closing bracket is an error, not guessed.
pub fn parse(hgvs: &str) -> Result<Parsed, String> {
    let error = || {
        "Enter the repeat as c.<position><unit>[<count>], for example c.*224CTG[1000]".to_string()
    };
    let rest = hgvs.trim().strip_prefix("c.").ok_or_else(error)?;
    let unit_start = rest.find(|c: char| "ACGT".contains(c)).ok_or_else(error)?;
    let (positions, rest) = rest.split_at(unit_start);
    let (unit, count) = rest.split_once('[').ok_or_else(error)?;
    let count = count.strip_suffix(']').ok_or_else(error)?;
    let count = count.trim_start_matches('(').trim_end_matches(')');
    let (min, max) = count.split_once('_').unwrap_or((count, count));
    let (count_min, count_max): (u32, u32) =
        (min.parse().map_err(|_| error())?, max.parse().map_err(|_| error())?);
    let (start, end) = match positions.split_once('_') {
        Some((start, end)) => (start, Some(end.to_string())),
        None => (positions, None),
    };
    let readable = position(start).is_some() && end.as_deref().is_none_or(|e| position(e).is_some());
    // intronic positions (with + or -) are kept, but cannot be checked
    let intronic = start.contains('+') || start.trim_start_matches('-').contains('-');
    if unit.is_empty() || !unit.bytes().all(|b| b"ACGT".contains(&b)) || count_min > count_max
        || !(readable || intronic)
    {
        return Err(error());
    }
    Ok(Parsed { start: start.to_string(), end, unit: unit.to_string(), count_min, count_max })
}

/// The transcript sequence and the 1-based first and last base of its coding sequence.
fn read_genbank(text: &str) -> Option<(Vec<u8>, u64, u64)> {
    let cds = text.lines().find_map(|l| l.trim().strip_prefix("CDS "))?;
    let (start, end) = cds.trim().split_once("..")?;
    let sequence: Vec<u8> = text
        .split_once("ORIGIN")?
        .1
        .bytes()
        .filter(u8::is_ascii_alphabetic)
        .map(|b| b.to_ascii_uppercase())
        .collect();
    Some((sequence, start.parse().ok()?, end.parse().ok()?))
}

/// Count the reference units and write the variant with its full reference range.
fn check(parsed: &Parsed, sequence: &[u8], cds_start: u64, cds_end: u64) -> Result<(String, u32), String> {
    let index = match position(&parsed.start) {
        Some(Position::Coding(n)) => cds_start + n - 1,
        Some(Position::Downstream(n)) => cds_end + n,
        Some(Position::Upstream(n)) => cds_start
            .checked_sub(n)
            .ok_or("The position lies before the transcript")?,
        None => return Err("Unreadable position".to_string()),
    };
    let unit = parsed.unit.as_bytes();
    let units = sequence
        .get((index as usize).saturating_sub(1)..)
        .unwrap_or_default()
        .chunks(unit.len())
        .take_while(|chunk| *chunk == unit)
        .count() as u32;
    if units == 0 {
        return Err(format!("The transcript has no {} at c.{}", parsed.unit, parsed.start));
    }
    let last = index + u64::from(units) * unit.len() as u64 - 1;
    let end = match position(&parsed.start) {
        Some(Position::Coding(_)) if last <= cds_end => (last - cds_start + 1).to_string(),
        Some(Position::Downstream(_)) => format!("*{}", last - cds_end),
        Some(Position::Upstream(_)) if last < cds_start => format!("-{}", cds_start - last),
        _ => return Err("The repeat crosses the boundary of the coding sequence".to_string()),
    };
    if parsed.end.as_ref().is_some_and(|given| *given != end) {
        return Err(format!(
            "The transcript has {units} {} units at c.{}_{end}, not up to c.{}",
            parsed.unit,
            parsed.start,
            parsed.end.as_deref().unwrap_or_default()
        ));
    }
    Ok((end, units))
}

/// Parse the variant and check it against the transcript at NCBI.
pub async fn build(
    gene: &str,
    hgnc_id: &str,
    transcript: &str,
    published: &str,
) -> Result<RepeatVariant, String> {
    let parsed = parse(published)?;
    let intronic = position(&parsed.start).is_none();
    let (mut end, mut reference_units) = (parsed.end.clone(), None);
    if !intronic {
        let text = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .user_agent("acmg-curator")
            .build()
            .map_err(|e| e.to_string())?
            .get(format!("{EFETCH}?db=nuccore&id={transcript}&rettype=gb&retmode=text"))
            .send()
            .await
            .and_then(|r| r.error_for_status())
            .map_err(|e| format!("Could not fetch {transcript} from NCBI: {e}"))?
            .text()
            .await
            .map_err(|e| format!("Unreadable transcript {transcript}: {e}"))?;
        if !text.contains(&format!("({gene})")) && !text.contains(&format!("/gene=\"{gene}\"")) {
            return Err(format!("{transcript} is not a transcript of {gene}"));
        }
        let (sequence, cds_start, cds_end) =
            read_genbank(&text).ok_or_else(|| format!("No coding sequence in {transcript}"))?;
        let (last, units) = check(&parsed, &sequence, cds_start, cds_end)?;
        end = Some(last);
        reference_units = Some(units);
    }
    let count = if parsed.count_min == parsed.count_max {
        parsed.count_min.to_string()
    } else {
        format!("({}_{})", parsed.count_min, parsed.count_max)
    };
    let range = end.map_or(parsed.start.clone(), |end| format!("{}_{end}", parsed.start));
    let hgvs = format!("c.{range}{}[{count}]", parsed.unit);
    Ok(RepeatVariant {
        key: format!("{gene}_{transcript}_{hgvs}"),
        gene: gene.to_string(),
        hgnc_id: hgnc_id.to_string(),
        transcript: transcript.to_string(),
        hgvs,
        published: published.trim().to_string(),
        unit: parsed.unit,
        reference_units,
        count_min: parsed.count_min,
        count_max: parsed.count_max,
        clinvar_id: String::new(),
        curations: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dm1() -> RepeatRanges {
        RepeatRanges {
            gene: "DMPK".into(),
            disease_id: "OMIM:160900".into(),
            normal_max: 34,
            premutation_max: Some(49),
            pathogenic_min: 50,
            source: "GeneReviews".into(),
        }
    }

    #[test]
    fn classifies_by_size() {
        use RepeatClass::*;
        let r = dm1();
        r.validate().unwrap();
        for (count, class) in [(5, Normal), (34, Normal), (35, Premutation), (49, Premutation), (50, Pathogenic)] {
            assert_eq!(r.classify(count, count), class, "{count}");
        }
        assert_eq!(r.classify(40, 60), Indeterminate);
        let huntington = RepeatRanges { normal_max: 26, premutation_max: Some(35), pathogenic_min: 40, ..dm1() };
        assert_eq!(huntington.classify(38, 38), ReducedPenetrance);
        assert!(RepeatRanges { pathogenic_min: 49, ..dm1() }.validate().is_err());
    }

    #[test]
    fn reads_the_notation() {
        let p = parse("c.*224CTG[1000]").unwrap();
        assert_eq!((p.start.as_str(), p.unit.as_str(), p.count_min, p.count_max), ("*224", "CTG", 1000, 1000));
        assert_eq!(parse("c.-128_-69CGG[(55_200)]").unwrap().count_max, 200);
        assert!(parse("c.*224CTG[1000").is_err());
        assert!(parse("c.*224CTG[80_50]").is_err());
        assert!(parse("c.165+25GAA[900]").is_ok());
    }

    #[test]
    fn checks_against_the_sequence() {
        // coding sequence is bases 1-6; three CTG units follow from c.*3
        let sequence = b"ATGTAAGGCTGCTGCTGAA";
        let parsed = parse("c.*3CTG[100]").unwrap();
        assert_eq!(check(&parsed, sequence, 1, 6).unwrap(), ("*11".to_string(), 3));
        assert!(check(&parse("c.*3_*8CTG[5]").unwrap(), sequence, 1, 6).is_err());
        assert!(check(&parse("c.*4CTG[5]").unwrap(), sequence, 1, 6).is_err());
    }

    #[test]
    #[ignore = "needs the network"]
    fn checks_the_dmpk_repeat() {
        let v = tauri::async_runtime::block_on(build("DMPK", "HGNC:2933", "NM_004409.5", "c.*224CTG[1000]"))
            .unwrap();
        assert_eq!((v.hgvs.as_str(), v.reference_units), ("c.*224_*283CTG[1000]", Some(20)));
    }
}
