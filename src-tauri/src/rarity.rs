//! Allele frequency thresholds that depend on the gene and the disease.
//! All frequencies are fractions (0.0005 is 0.05%).

use serde::{Deserialize, Serialize};

use crate::evidence::{Gnomad, Suggestion};
use crate::model::Strength;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Inheritance {
    Dominant,
    Recessive,
}

/// Inputs for the maximum credible allele frequency (Whiffin et al. 2017).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Estimate {
    pub inheritance: Inheritance,
    /// The N in a prevalence of 1 in N people
    pub one_in: f64,
    /// Largest share of cases caused by this gene
    pub gene_share: f64,
    /// Largest share of this gene's disease alleles that are one variant
    pub allele_share: f64,
    pub penetrance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FrequencyRule {
    pub gene: String,
    pub disease_id: String,
    pub ba1: f64,
    /// Taken from an expert panel; ignored when there is an estimate
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bs1: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub estimate: Option<Estimate>,
    /// Highest allele frequency still counted as rare; 0 means absent only
    pub pm2_max: f64,
    /// Where the numbers come from
    pub source: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrequencyCheck {
    pub bs1: f64,
    pub suggestions: Vec<Suggestion>,
}

impl Estimate {
    pub fn max_credible_frequency(&self) -> f64 {
        let prevalence = 1.0 / self.one_in;
        match self.inheritance {
            Inheritance::Dominant => {
                prevalence * self.gene_share * self.allele_share / (2.0 * self.penetrance)
            }
            Inheritance::Recessive => {
                prevalence.sqrt() * self.allele_share * self.gene_share.sqrt()
                    / self.penetrance.sqrt()
            }
        }
    }
}

impl FrequencyRule {
    pub fn bs1_threshold(&self) -> Option<f64> {
        match &self.estimate {
            Some(estimate) => Some(estimate.max_credible_frequency()),
            None => self.bs1,
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        let fraction = |x: f64| x > 0.0 && x <= 1.0;
        if let Some(e) = &self.estimate {
            if !(e.one_in >= 1.0 && e.one_in.is_finite()) {
                return Err("Prevalence must be 1 in N, with N at least 1".to_string());
            }
            if ![e.gene_share, e.allele_share, e.penetrance].into_iter().all(fraction) {
                return Err("Shares and penetrance must be above 0 and at most 1".to_string());
            }
        }
        let bs1 = self
            .bs1_threshold()
            .ok_or("Enter a BS1 threshold or the numbers to estimate it")?;
        if !fraction(bs1) || !fraction(self.ba1) || !(0.0..=1.0).contains(&self.pm2_max) {
            return Err("Thresholds must be between 0 and 100%".to_string());
        }
        if bs1 >= self.ba1 {
            return Err("The BS1 threshold must be below the BA1 threshold".to_string());
        }
        if self.pm2_max >= bs1 {
            return Err("The PM2 limit must be below the BS1 threshold".to_string());
        }
        if self.source.trim().is_empty() {
            return Err("Say where the numbers come from".to_string());
        }
        Ok(())
    }

    /// What gnomAD implies for BA1, BS1 and PM2 under this rule.
    pub fn check(&self, gnomad: &Gnomad) -> Option<FrequencyCheck> {
        let bs1 = self.bs1_threshold()?;
        let percent = |x: f64| format!("{:.6}%", x * 100.0);
        let filtering = gnomad.faf95.unwrap_or(0.0);
        let mut suggestion = None;
        if filtering >= self.ba1 {
            suggestion = Some((
                "BA1",
                Strength::StandAlone,
                format!("filtering AF {} is at least {}", percent(filtering), percent(self.ba1)),
            ));
        } else if filtering >= bs1 {
            suggestion = Some((
                "BS1",
                Strength::Strong,
                format!("filtering AF {} is at least {}", percent(filtering), percent(bs1)),
            ));
        } else if !gnomad.found {
            if gnomad.exome_over_20.is_some_and(|c| c >= 0.9) {
                suggestion = Some((
                    "PM2",
                    Strength::Supporting,
                    "Absent from gnomAD v4; position well covered".to_string(),
                ));
            }
        } else if gnomad.allele_number > 0 {
            let frequency = gnomad.allele_count as f64 / gnomad.allele_number as f64;
            if frequency <= self.pm2_max {
                suggestion = Some((
                    "PM2",
                    Strength::Supporting,
                    format!("AF {} is within the limit of {}", percent(frequency), percent(self.pm2_max)),
                ));
            }
        }
        let suggestions = suggestion
            .map(|(code, strength, mut reason)| {
                reason = format!("{reason} ({})", self.source);
                if !gnomad.filters.is_empty() {
                    reason.push_str("; note that gnomAD quality filters failed");
                }
                Suggestion { code: code.to_string(), strength, reason }
            })
            .into_iter()
            .collect();
        Some(FrequencyCheck { bs1, suggestions })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule() -> FrequencyRule {
        FrequencyRule {
            gene: "PTPN11".into(),
            disease_id: "OMIM:163950".into(),
            ba1: 0.0005,
            bs1: Some(0.00025),
            estimate: None,
            pm2_max: 0.0,
            source: "RASopathy panel".into(),
        }
    }

    fn seen(faf95: f64) -> Gnomad {
        Gnomad {
            found: true,
            allele_count: 14,
            allele_number: 1_614_226,
            faf95: Some(faf95),
            ..Default::default()
        }
    }

    fn codes(rule: &FrequencyRule, gnomad: &Gnomad) -> Vec<String> {
        rule.check(gnomad).unwrap().suggestions.into_iter().map(|s| s.code).collect()
    }

    #[test]
    fn applies_thresholds() {
        assert_eq!(codes(&rule(), &seen(0.0006)), ["BA1"]);
        assert_eq!(codes(&rule(), &seen(0.0003)), ["BS1"]);
        assert!(codes(&rule(), &seen(0.00000542)).is_empty());
        let mut lenient = rule();
        lenient.pm2_max = 0.00001;
        assert_eq!(codes(&lenient, &seen(0.00000542)), ["PM2"]);
        let absent = Gnomad { exome_over_20: Some(1.0), ..Default::default() };
        assert_eq!(codes(&rule(), &absent), ["PM2"]);
    }

    #[test]
    fn estimates_the_published_examples() {
        // hypertrophic cardiomyopathy: 4.0e-5
        let mut estimate = Estimate {
            inheritance: Inheritance::Dominant,
            one_in: 500.0,
            gene_share: 1.0,
            allele_share: 0.02,
            penetrance: 0.5,
        };
        assert!((estimate.max_credible_frequency() - 4.0e-5).abs() < 1e-9);
        // primary ciliary dyskinesia: 2.42e-3
        estimate = Estimate {
            inheritance: Inheritance::Recessive,
            one_in: 10_000.0,
            gene_share: 0.09,
            allele_share: 0.57,
            penetrance: 0.5,
        };
        assert!((estimate.max_credible_frequency() - 2.42e-3).abs() < 1e-5);
    }

    #[test]
    fn rejects_inconsistent_rules() {
        assert!(rule().validate().is_ok());
        let mut bad = rule();
        bad.bs1 = Some(0.001);
        assert!(bad.validate().is_err());
        bad = rule();
        bad.source.clear();
        assert!(bad.validate().is_err());
    }
}
