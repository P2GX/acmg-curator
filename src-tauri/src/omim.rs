//! Reading disease data that the curator copied from an OMIM page.

use serde::Serialize;

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Disease {
    pub disease_id: String,
    pub disease_label: String,
}

fn disease(number: &str, label: &str) -> Disease {
    Disease {
        disease_id: format!("OMIM:{number}"),
        disease_label: label.trim().to_string(),
    }
}

/// The six digits of a MIM number, which may carry a prefix such as `#`.
fn mim_number(cell: &str) -> Option<&str> {
    let digits = cell.trim_start_matches(['#', '%', '+', '*']).trim();
    (digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_digit())).then_some(digits)
}

/// Accepts a row of an OMIM phenotype table (name, then number), the number
/// followed by the name in separate cells, or a title such as
/// `# 163950 NOONAN SYNDROME 1; NS1`.
pub fn parse(text: &str) -> Result<Disease, String> {
    let cells: Vec<&str> = text
        .split(['\t', '\n', '\r'])
        .map(str::trim)
        .filter(|c| !c.is_empty())
        .collect();
    let is_name = |cell: &&&str| cell.chars().filter(|c| c.is_alphabetic()).count() > 2;
    if let Some((i, number)) = cells
        .iter()
        .enumerate()
        .find_map(|(i, c)| mim_number(c).map(|n| (i, n)))
    {
        // A cytogenetic location such as 12q24.13 is not a name
        let before = i
            .checked_sub(1)
            .and_then(|j| cells.get(j))
            .filter(is_name);
        if let Some(label) = before.or_else(|| cells.get(i + 1).filter(is_name)) {
            return Ok(disease(number, label));
        }
    }
    for cell in &cells {
        let title = cell.trim_start_matches(['#', '%', '+', '*']).trim();
        if let Some((first, rest)) = title.split_once(' ') {
            if let Some(number) = mim_number(first) {
                // drop the abbreviation after the semicolon
                let label = rest.split(';').next().unwrap_or(rest);
                return Ok(disease(number, label));
            }
        }
    }
    Err("Could not find a six-digit OMIM number and a disease name".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_supported_layouts() {
        let expected = disease("163950", "Noonan syndrome 1");
        for text in [
            "12q24.13\tNoonan syndrome 1\t163950\tAD\t3\tPTPN11\t176876",
            "Noonan syndrome 1\t163950\tAD\t3",
            "163950\tNoonan syndrome 1",
            "163950\nNoonan syndrome 1\n",
            "# 163950 Noonan syndrome 1; NS1",
        ] {
            assert_eq!(parse(text).unwrap(), expected, "{text:?}");
        }
    }

    #[test]
    fn rejects_other_text() {
        assert!(parse("Noonan syndrome").is_err());
        assert!(parse("163950").is_err());
    }
}
