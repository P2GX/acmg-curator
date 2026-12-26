//! Points-based ACMG/AMP classification (Tavtigian et al.).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::model::{Criterion, Evaluation, Status, Strength};
use crate::specification::Specification;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Classification {
    #[serde(rename = "Pathogenic")]
    Pathogenic,
    #[serde(rename = "Likely pathogenic")]
    LikelyPathogenic,
    #[serde(rename = "Uncertain significance")]
    Uncertain,
    #[serde(rename = "Likely benign")]
    LikelyBenign,
    #[serde(rename = "Benign")]
    Benign,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Verdict {
    pub classification: Classification,
    pub points: i32,
}

/// None if no criterion has been evaluated.
pub fn verdict(criteria: &BTreeMap<Criterion, Evaluation>) -> Option<Verdict> {
    if criteria.is_empty() {
        return None;
    }
    let Assessment {
        classification,
        points,
        ..
    } = assess(criteria, None);
    Some(Verdict {
        classification,
        points,
    })
}

#[derive(Debug, Serialize)]
pub struct Assessment {
    pub points: i32,
    pub classification: Classification,
    pub warnings: Vec<String>,
}

fn points(strength: Strength) -> i32 {
    match strength {
        Strength::Supporting => 1,
        Strength::Moderate => 2,
        Strength::Strong => 4,
        Strength::VeryStrong | Strength::StandAlone => 8,
    }
}

fn is_benign(criterion: Criterion) -> bool {
    use Criterion::*;
    matches!(criterion, BA1 | BS1 | BS2 | BS3 | BS4 | BP1 | BP2 | BP3 | BP4 | BP5 | BP7)
}

pub fn assess(
    criteria: &BTreeMap<Criterion, Evaluation>,
    spec: Option<&Specification>,
) -> Assessment {
    let met: BTreeMap<Criterion, Strength> = criteria
        .iter()
        .filter_map(|(c, e)| match e.status {
            Status::Met(strength) => Some((*c, strength)),
            _ => None,
        })
        .collect();
    let total: i32 = met
        .iter()
        .map(|(c, s)| if is_benign(*c) { -points(*s) } else { points(*s) })
        .sum();
    let stand_alone = met.contains_key(&Criterion::BA1);
    let classification = match total {
        _ if stand_alone => Classification::Benign,
        10.. => Classification::Pathogenic,
        6..=9 => Classification::LikelyPathogenic,
        0..=5 => Classification::Uncertain,
        -6..=-1 => Classification::LikelyBenign,
        _ => Classification::Benign,
    };
    let mut warnings = Vec::new();
    if let Some(spec) = spec {
        for (criterion, strength) in &met {
            if !spec.allows(*criterion, *strength) {
                warnings.push(format!(
                    "{criterion:?} at {strength:?} is not allowed by {}",
                    spec.label()
                ));
            }
        }
    }
    if met.get(&Criterion::PM2).is_some_and(|s| *s != Strength::Supporting) {
        warnings.push("ClinGen recommends PM2 at Supporting only".to_string());
    }
    if met.contains_key(&Criterion::PP3) && met.contains_key(&Criterion::BP4) {
        warnings.push("PP3 and BP4 are both met".to_string());
    }
    if stand_alone && met.keys().any(|c| !is_benign(*c)) {
        warnings.push("BA1 is met together with pathogenic evidence".to_string());
    }
    Assessment {
        points: total,
        classification,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Criterion::*;
    use Strength::*;

    fn run(met: &[(Criterion, Strength)]) -> Assessment {
        let criteria = met
            .iter()
            .map(|(c, s)| {
                let evaluation = Evaluation {
                    status: Status::Met(*s),
                    comment: String::new(),
                    pmids: Vec::new(),
                };
                (*c, evaluation)
            })
            .collect();
        assess(&criteria, None)
    }

    #[test]
    fn thresholds() {
        let cases: &[(&[(Criterion, Strength)], i32, Classification)] = &[
            (&[], 0, Classification::Uncertain),
            (&[(PS3, Strong), (PM2, Supporting)], 5, Classification::Uncertain),
            (&[(PS3, Strong), (PM1, Moderate)], 6, Classification::LikelyPathogenic),
            (&[(PVS1, VeryStrong), (PM2, Supporting)], 9, Classification::LikelyPathogenic),
            (&[(PVS1, VeryStrong), (PM1, Moderate)], 10, Classification::Pathogenic),
            (&[(BP4, Supporting)], -1, Classification::LikelyBenign),
            (&[(BS1, Strong), (BS2, Strong)], -8, Classification::Benign),
            (&[(BA1, StandAlone)], -8, Classification::Benign),
        ];
        for (met, total, expected) in cases {
            let result = run(met);
            assert_eq!((result.points, result.classification), (*total, *expected), "{met:?}");
        }
    }

    #[test]
    fn no_verdict_without_criteria() {
        assert_eq!(verdict(&BTreeMap::new()), None);
    }

    #[test]
    fn warns() {
        assert_eq!(run(&[(PM2, Moderate)]).warnings.len(), 1);
        assert_eq!(run(&[(PP3, Supporting), (BP4, Supporting)]).warnings.len(), 1);
    }
}
