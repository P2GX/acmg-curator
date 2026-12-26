/**
 * Help texts for the criteria: paraphrases of the ACMG/AMP 2015 standard and of the
 * ClinGen recommendations that refine it, as published by December 2026.
 * Gene-specific expert panel rules take precedence over everything here.
 */

export const GUIDANCE_DATE = 'December 2026';

export interface Source {
  label: string;
  url: string;
}

const pmc = (id: string) => `https://pmc.ncbi.nlm.nih.gov/articles/${id}/`;
const clingen = (page: string) => `https://clinicalgenome.org/docs/${page}/`;

const SOURCES = {
  acmg: { label: 'Richards et al. 2015, ACMG/AMP standard', url: pmc('PMC4544753') },
  pvs1: { label: 'Abou Tayoun et al. 2018, PVS1', url: pmc('PMC6185798') },
  splicing: { label: 'Walker et al. 2023, splicing', url: pmc('PMC10357475') },
  predictors: { label: 'Pejaver et al. 2022, PP3/BP4', url: pmc('PMC9748256') },
  functional: { label: 'Brnich et al. 2019, PS3/BS3', url: pmc('PMC6938631') },
  ba1: { label: 'Ghosh et al. 2018, BA1', url: pmc('PMC6188666') },
  ba1List: { label: 'ClinGen BA1 exception list', url: clingen('ba1-exception-list') },
  segregation: { label: 'Biesecker et al. 2024, PP1/BS4 and PP4', url: pmc('PMC10806742') },
  pm2: { label: 'ClinGen SVI, PM2 (2020)', url: clingen('pm2-recommendation-for-absence-rarity') },
  pm3: { label: 'ClinGen SVI, PM3 (2019)', url: clingen('pm3-recommendation-for-in-trans-criterion-pm3-version-1.0') },
  deNovo: {
    label: 'ClinGen SVI, PS2/PM6 v1.1 (2021)',
    url: clingen('ps2-pm6-recommendation-for-de-novo-ps2-and-pm6-acmg-amp-criteria-version-1.0')
  }
} satisfies Record<string, Source>;

export interface CriterionHelp {
  /** What the criterion means and when it applies */
  apply: string[];
  /** How to choose the strength */
  strength?: string[];
  /** Pitfalls and criteria that must not be counted twice */
  caution?: string[];
  sources: Source[];
}

const help = (sources: (keyof typeof SOURCES)[], texts: Omit<CriterionHelp, 'sources'>): CriterionHelp =>
  ({ ...texts, sources: sources.map(key => SOURCES[key]) });

const DE_NOVO_STRENGTH = [
  'Points per affected proband, parental relationships confirmed / unconfirmed: phenotype highly specific for the gene 2 / 1; consistent but not highly specific 1 / 0.5; consistent, not specific and genetically very heterogeneous 0.5 / 0.25 (at most 1 point in total from this row); not consistent 0.',
  'Total points: 0.5 Supporting, 1 Moderate, 2 Strong, 4 Very strong.',
  'No points if the parents have not been tested.'
];

const DE_NOVO_CAUTION = [
  'Confirmed or unconfirmed refers to the parental relationships (maternity and paternity), not to whether the variant is de novo.',
  'Autosomal recessive genes: without a second pathogenic or likely pathogenic variant, lower the strength by one level.',
  'Apparent germline mosaicism (affected siblings, neither parent carries the variant): parental relationships must be confirmed.',
  'X-linked: a variant de novo in an unaffected carrier mother can count if the family history fits.'
];

export const HELP: Record<string, CriterionHelp> = {
  BA1: help(['ba1', 'ba1List', 'acmg'], {
    apply: [
      'Allele frequency above 5% in any general continental population dataset with at least 2,000 observed alleles.',
      'Stands alone: the variant is Benign without further evidence.',
      'Expert panels may set a lower threshold for a gene, based on prevalence, penetrance and heterogeneity.'
    ],
    caution: [
      'Check the exception list: a few common variants (for example in HFE, GJB2, BTD and MEFV) may still be pathogenic.',
      'Be careful with bottlenecked populations, where pathogenic alleles can reach high frequencies.'
    ]
  }),
  BS1: help(['acmg', 'ba1'], {
    apply: [
      'The allele frequency is higher than expected for the disorder.',
      'The threshold depends on prevalence, inheritance, penetrance and genetic and allelic heterogeneity. Use the expert panel value where there is one.'
    ],
    caution: ['Not for common, low-penetrance variants: the ACMG/AMP framework was not designed for them.']
  }),
  BS2: help(['acmg'], {
    apply: [
      'Observed in a healthy adult although full penetrance is expected at an early age: homozygous (recessive), heterozygous (dominant) or hemizygous (X-linked).'
    ],
    caution: ['Do not use it for disorders with reduced or age-dependent penetrance, or mild features that may go unnoticed.']
  }),
  PM2: help(['pm2', 'acmg'], {
    apply: ['Absent from population databases, or extremely rare for a recessive disorder.'],
    strength: [
      'Use Supporting, not Moderate (ClinGen): most variants are rare, so rarity says little.',
      'With this change, one Very strong plus one Supporting criterion (such as PVS1 and PM2) is enough for Likely pathogenic.'
    ],
    caution: ['Insertions and deletions may be poorly called in population data: check that the position is covered.']
  }),
  PS4: help(['acmg'], {
    apply: [
      'Significantly more frequent in affected individuals than in controls: relative risk or odds ratio above 5, with a confidence interval that excludes 1.'
    ],
    strength: [
      'For very rare variants without a significant case-control result, several unrelated patients with the same phenotype and absence from controls may count at Moderate.',
      'Expert panels often define how many probands give each strength.'
    ]
  }),

  PVS1: help(['pvs1', 'splicing', 'acmg'], {
    apply: [
      'Null variant (nonsense, frameshift, ±1 or 2 splice site, start codon, single or multi-exon deletion or duplication) in a gene where loss of function is an established disease mechanism.',
      'First check the mechanism and that the gene-disease relationship is strong or definitive.'
    ],
    strength: [
      'Nonsense or frameshift with nonsense-mediated decay (NMD) expected, in a biologically relevant exon: Very strong. NMD is not expected in the last exon or the last 50 bp of the penultimate exon.',
      'No NMD: Strong if the lost region is critical for function; otherwise Strong if more than 10% of the protein is removed and Moderate if less.',
      'Do not apply if the exon is missing from other relevant transcripts, or is enriched for common loss-of-function variants.',
      'Start codon: never Very strong or Strong. Not at all if another transcript uses a different start; Moderate if pathogenic variants lie upstream of the next in-frame methionine, otherwise Supporting.',
      'Splice sites: consider exon skipping and cryptic sites, and take the weakest of the possible outcomes. Experimental RNA results can be recorded under PVS1 as well.',
      'For duplications and other cases, follow the decision tree in the paper.'
    ],
    caution: [
      'Do not combine with PP3 (splicing prediction) or PM4 for the same effect.',
      'Genes with a gain-of-function mechanism: PVS1 does not apply; consider PM4.'
    ]
  }),
  PS1: help(['acmg', 'splicing'], {
    apply: [
      'The same amino acid change as an established pathogenic variant, caused by a different nucleotide change.',
      'ClinGen also uses PS1 when a variant has the same predicted effect on splicing as a known pathogenic variant.'
    ],
    caution: ['Make sure that neither variant really acts through splicing when you compare amino acid changes.']
  }),
  PM1: help(['acmg', 'predictors'], {
    apply: [
      'In a mutational hot spot, or a critical and well-established functional domain (such as an active site) without benign variation.'
    ],
    caution: ['Together, PM1 and PP3 should not count for more than Strong (4 points).']
  }),
  PM4: help(['acmg', 'pvs1'], {
    apply: ['The protein length changes through an in-frame deletion or insertion outside a repeat region, or through loss of the stop codon.'],
    caution: ['Do not use it for a variant where PVS1 is applied at any strength.']
  }),
  PM5: help(['acmg'], {
    apply: ['A new missense change at a residue where a different missense change is established as pathogenic.'],
    caution: ['Beware of variants that really act through splicing.']
  }),
  PP2: help(['acmg'], {
    apply: ['Missense variant in a gene with little benign missense variation, where missense variants are a common cause of disease.']
  }),
  PP3: help(['predictors', 'splicing'], {
    apply: [
      'Computational evidence for a damaging effect.',
      'Missense: choose one calibrated tool in advance and do not search several for the strongest result.',
      'Splicing (outside the ±1 or 2 sites): SpliceAI delta score of 0.2 or more; 0.1 to 0.2 is uninformative.'
    ],
    strength: [
      'REVEL: 0.644 or more Supporting, 0.773 or more Moderate, 0.932 or more Strong.',
      'For splicing predictions, use Supporting.'
    ],
    caution: [
      'PP3 plus PM1 should not exceed Strong.',
      'Do not use splicing prediction for a ±1 or 2 variant that already has PVS1.'
    ]
  }),
  BP1: help(['acmg'], {
    apply: ['Missense variant in a gene where mainly truncating variants cause disease.']
  }),
  BP3: help(['acmg'], {
    apply: ['In-frame deletion or insertion in a repetitive region without a known function.']
  }),
  BP4: help(['predictors', 'splicing'], {
    apply: [
      'Computational evidence for no effect.',
      'Missense: use the same single tool as for PP3.',
      'Splicing: SpliceAI delta score of 0.1 or less.'
    ],
    strength: [
      'REVEL: 0.290 or less Supporting, 0.183 or less Moderate, 0.016 or less Strong (0.003 or less Very strong).'
    ],
    caution: ['A benign missense score says nothing about splicing: check that separately.']
  }),
  BP7: help(['splicing', 'acmg'], {
    apply: [
      'Synonymous variant, or intronic variant, with no predicted effect on splicing.',
      'The 2015 standard also asked for a nucleotide that is not highly conserved.'
    ],
    strength: ['RNA data showing no effect on splicing: BP7 at Strong.']
  }),

  PS3: help(['functional', 'splicing'], {
    apply: [
      'A well-established functional study shows a damaging effect.',
      'Check, in this order: the disease mechanism, whether this class of assay reflects it, whether this particular assay is valid (controls, replicates), then the result for your variant.'
    ],
    strength: [
      'By odds of pathogenicity: above 2.1 Supporting, above 4.3 Moderate, above 18.7 Strong, above 350 Very strong.',
      'Without a rigorous statistical analysis, at least 11 pathogenic and benign control variants are needed to reach Moderate.'
    ],
    caution: [
      'Results from patient-derived material usually fit PP4 better.',
      'Record RNA splicing results under PVS1 or BP7, not PS3.'
    ]
  }),
  BS3: help(['functional', 'splicing'], {
    apply: ['A well-established functional study shows no damaging effect. Judge the assay as for PS3.'],
    strength: ['By odds of pathogenicity: below 0.48 Supporting, below 0.23 Moderate, below 0.053 Strong.'],
    caution: ['A normal result only counts if the assay captures the disease mechanism.']
  }),

  PP1: help(['segregation', 'acmg'], {
    apply: ['The variant co-segregates with the disease in the family, in a gene definitively known to cause it.'],
    strength: [
      'Points per co-segregating relative: autosomal dominant 1 (affected or unaffected); autosomal recessive 2 (affected) or 0.4 (unaffected); X-linked recessive males 1.',
      'PP1 and PP4 together are capped at 5 points. By total: 1 Supporting, 2 Moderate, 4 Strong.'
    ],
    caution: [
      'Co-segregation and phenotype specificity are linked: for a disorder with one known gene and a high diagnostic yield, use PP4 and not PP1.',
      'A variant in linkage disequilibrium also segregates, so look for variant-specific evidence as well.'
    ]
  }),
  BS4: help(['acmg', 'segregation'], {
    apply: ['The variant does not segregate with the disease in affected family members.'],
    caution: [
      'Rule out phenocopies, mild or late-onset disease in relatives thought unaffected, and a second pathogenic variant in the family.',
      'Confirm the family relationships.'
    ]
  }),
  PS2: help(['deNovo'], {
    apply: ['De novo in a patient whose phenotype fits the gene, with maternity and paternity confirmed.'],
    strength: DE_NOVO_STRENGTH,
    caution: [...DE_NOVO_CAUTION, 'PS2 and PM6 share one point total: apply only one code.']
  }),
  PM6: help(['deNovo'], {
    apply: ['Assumed de novo: both parents lack the variant, but maternity and paternity are not confirmed.'],
    strength: DE_NOVO_STRENGTH,
    caution: [...DE_NOVO_CAUTION, 'PS2 and PM6 share one point total: apply only one code.']
  }),

  PM3: help(['pm3'], {
    apply: ['Recessive disorder: found in an affected patient together with a pathogenic or likely pathogenic variant on the other allele.'],
    strength: [
      'Points per proband, confirmed in trans / phase unknown: other variant pathogenic 1 / 0.5; likely pathogenic 1 / 0.25; uncertain 0.25 / 0 (at most 0.5 in total).',
      'Homozygous occurrence: 0.5 points, at most 1 in total.',
      'Total points: 0.5 Supporting, 1 Moderate, 2 Strong, 4 Very strong.'
    ],
    caution: [
      'Both variants must be rare enough to meet PM2.',
      'The classification of the other variant must not depend on this one.',
      'If only one parent was tested and carries one of the two variants, they count as in trans.'
    ]
  }),
  BP2: help(['acmg'], {
    apply: [
      'Fully penetrant dominant disorder: observed in trans with a pathogenic variant.',
      'Any inheritance: observed in cis with a pathogenic variant.'
    ]
  }),

  PP4: help(['segregation', 'acmg'], {
    apply: ['The phenotype or family history is highly specific for the gene.'],
    strength: [
      'Based on the diagnostic yield of the gene for this phenotype, with a comparable testing method: the higher the yield, the more points. The paper has the conversion table (about 1 point at 20%, 4 at 68%).',
      'PP1 and PP4 together are capped at 5 points.'
    ],
    caution: [
      'Use with care for recessive disorders with many possible genes.',
      'Not enough on its own for Likely pathogenic: it needs evidence about this particular variant.'
    ]
  }),
  BP5: help(['acmg'], {
    apply: ['Found in a case that has another molecular explanation for the disease.']
  })
};
