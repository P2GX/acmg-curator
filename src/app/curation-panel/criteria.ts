import { Strength } from '../models/curation';

export interface CriterionInfo {
  code: string;
  text: string;
  defaultStrength: Strength;
}

export interface CriterionGroup {
  name: string;
  criteria: CriterionInfo[];
}

const c = (code: string, defaultStrength: Strength, text: string): CriterionInfo =>
  ({ code, defaultStrength, text });

/** Short reminders of the ACMG/AMP 2015 definitions, not the full wording. */
export const GROUPS: CriterionGroup[] = [
  {
    name: 'Population data',
    criteria: [
      c('BA1', 'standAlone', 'Stand-alone benign frequency: above 5%, or lower if an expert panel says so'),
      c('BS1', 'strong', 'Allele frequency higher than expected for the disorder'),
      c('BS2', 'strong', 'Seen in healthy adults although full penetrance is expected early'),
      c('PM2', 'supporting', 'Absent or extremely rare in population databases'),
      c('PS4', 'strong', 'Significantly more frequent in affected individuals than in controls')
    ]
  },
  {
    name: 'Variant effect and prediction',
    criteria: [
      c('PVS1', 'veryStrong', 'Null variant where loss of function causes the disease'),
      c('PS1', 'strong', 'Same amino acid change as an established pathogenic variant'),
      c('PM1', 'moderate', 'In a mutational hot spot or critical functional domain'),
      c('PM4', 'moderate', 'Protein length change (in-frame indel or stop loss)'),
      c('PM5', 'moderate', 'New missense change at a residue with a known pathogenic missense'),
      c('PP2', 'supporting', 'Missense in a gene where benign missense variation is rare'),
      c('PP3', 'supporting', 'Computational evidence supports a deleterious effect'),
      c('BP1', 'supporting', 'Missense in a gene where truncating variants cause disease'),
      c('BP3', 'supporting', 'In-frame indel in a repeat region without known function'),
      c('BP4', 'supporting', 'Computational evidence suggests no impact'),
      c('BP7', 'supporting', 'Synonymous variant with no predicted splice impact')
    ]
  },
  {
    name: 'Functional data',
    criteria: [
      c('PS3', 'strong', 'Well-established functional studies show a damaging effect'),
      c('BS3', 'strong', 'Well-established functional studies show no damaging effect')
    ]
  },
  {
    name: 'Segregation and de novo',
    criteria: [
      c('PP1', 'supporting', 'Cosegregates with disease in affected family members'),
      c('BS4', 'strong', 'Lack of segregation in affected family members'),
      c('PS2', 'strong', 'De novo, with maternity and paternity confirmed'),
      c('PM6', 'moderate', 'Assumed de novo, without confirmed parentage')
    ]
  },
  {
    name: 'Allelic data',
    criteria: [
      c('PM3', 'moderate', 'Recessive disorder: in trans with a pathogenic variant'),
      c('BP2', 'supporting', 'In trans (dominant) or in cis with a pathogenic variant')
    ]
  },
  {
    name: 'Phenotype and other',
    criteria: [
      c('PP4', 'supporting', 'Phenotype or family history highly specific for the gene'),
      c('BP5', 'supporting', 'Found in a case with another molecular cause of disease')
    ]
  }
];
