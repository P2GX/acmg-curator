/** These match the structures in src-tauri/src/model.rs */
export interface Gene {
  symbol: string;
  hgncId: string;
  maneSelect?: string;
  validityAssertions?: ValidityAssertion[];
}

/** Matches src-tauri/src/validity.rs */
export interface ValidityEntry {
  diseaseId: string;
  diseaseLabel: string;
  moi: string;
  classification: string;
  report: string;
  date: string;
}

/** An assertion the curator confirmed and stored */
export interface ValidityAssertion extends ValidityEntry {
  retrieved: string;
  curatorOrcid?: string;
  confirmed: string;
}

export interface GeneValidity {
  retrieved: string;
  entries: ValidityEntry[];
}

/** HgvsVariant from ga4ghphetools */
export interface HgvsVariant {
  assembly: string;
  chr: string;
  position: number;
  refAllele: string;
  altAllele: string;
  symbol: string;
  hgncId: string;
  hgvs: string;
  transcript: string;
  gHgvs: string;
  pHgvs: string | null;
  variantKey: string;
}

export interface CuratedVariant {
  variant: HgvsVariant;
  evidence?: Evidence;
  curations: Curation[];
}

export type CnvKind = 'DEL' | 'DUP';

export interface Coordinates {
  chr: string;
  start: number;
  end: number;
}

/** Matches src-tauri/src/dosage.rs */
export interface DosageEntry {
  id: string;
  name: string;
  location: string;
  haploScore: string;
  triploScore: string;
  evaluated: string;
}

export interface DosageLookup {
  retrieved: string;
  gene: DosageEntry | null;
  regions: DosageEntry[];
}

/** Matches src-tauri/src/cnv.rs */
export interface AssumedRegion {
  id: string;
  name: string;
  location: string;
  haploScore: string;
  triploScore: string;
  reason: string;
  curatorOrcid?: string;
  date: string;
}

export interface CnvEvidence {
  points: number;
  comment?: string;
  pmids?: string[];
}

export interface CnvCuration {
  diseaseId: string;
  diseaseLabel: string;
  finished?: boolean;
  rejection?: string;
  evidence: Record<string, CnvEvidence>;
  comment?: string;
  curatorOrcid?: string;
  date?: string;
  verdict?: Verdict;
}

export interface CopyNumberVariant {
  variant: {
    label: string;
    geneSymbol: string;
    transcript: string;
    hgncId: string;
    svType: string;
    chromosome: string;
    variantKey: string;
  };
  kind: CnvKind;
  coordinates?: Coordinates;
  assumedRegion?: AssumedRegion;
  dosage?: DosageLookup;
  clinvarId?: string;
  curations: CnvCuration[];
}

export interface CnvCriterion {
  code: string;
  section: number;
  text: string;
  default: number;
  min: number;
  max: number;
}

/** Matches src-tauri/src/repeat.rs */
export interface RepeatRanges {
  gene: string;
  diseaseId: string;
  normalMax: number;
  premutationMax?: number;
  pathogenicMin: number;
  source: string;
}

export interface RepeatCuration {
  diseaseId: string;
  diseaseLabel: string;
  finished?: boolean;
  rejection?: string;
  comment?: string;
  pmids?: string[];
  curatorOrcid?: string;
  date?: string;
  verdict?: string;
}

export interface RepeatVariant {
  key: string;
  gene: string;
  hgncId: string;
  transcript: string;
  hgvs: string;
  published: string;
  unit: string;
  referenceUnits?: number;
  countMin: number;
  countMax: number;
  clinvarId?: string;
  curations: RepeatCuration[];
}

/** A variant that was dropped before it could be curated */
export interface RejectedEntry {
  gene: string;
  description: string;
  reason: string;
  pmids?: string[];
  curatorOrcid?: string;
  date?: string;
}

export interface CurationFile {
  rejectedEntries?: RejectedEntry[];
  repeatVariants?: RepeatVariant[];
  repeatRanges?: RepeatRanges[];
  copyNumberVariants?: CopyNumberVariant[];
  specifications?: Record<string, Specification>;
  frequencyRules?: FrequencyRule[];
  schemaVersion: string;
  genes: Record<string, Gene>;
  variants: CuratedVariant[];
}

export type Strength = 'supporting' | 'moderate' | 'strong' | 'veryStrong' | 'standAlone';

export type Status = 'notMet' | 'notApplicable' | { met: Strength };

export interface Evaluation {
  status: Status;
  comment?: string;
  pmids?: string[];
}

export interface Curation {
  diseaseId: string;
  diseaseLabel: string;
  finished?: boolean;
  rejection?: string;
  criteria: Record<string, Evaluation>;
  comment?: string;
  curatorOrcid?: string;
  date?: string;
  useGeneralRules?: boolean;
  specification?: string;
  /** Calculated by the Rust side from the criteria */
  verdict?: Verdict;
}

export interface Verdict {
  points: number;
  classification: string;
}

export interface Assessment {
  points: number;
  classification: string;
  warnings: string[];
}

/** Matches src-tauri/src/evidence.rs. A null source could not be reached. */
export interface Evidence {
  retrieved: string;
  gnomad: {
    variantId: string;
    found: boolean;
    alleleCount: number;
    alleleNumber: number;
    homozygotes: number;
    hemizygotes: number;
    faf95: number | null;
    faf95Population: string | null;
    filters: string[];
    exomeOver20: number | null;
  } | null;
  revel: { score: number | null } | null;
  clinvar: {
    id: string;
    accession: string;
    name: string;
    classification: string;
    reviewStatus: string;
  }[] | null;
  suggestions?: Suggestion[];
  errors?: string[];
}

export interface Suggestion {
  code: string;
  strength: Strength;
  reason: string;
}

/** Matches src-tauri/src/rarity.rs. Frequencies are fractions. */
export interface FrequencyRule {
  gene: string;
  diseaseId: string;
  ba1: number;
  bs1?: number;
  estimate?: {
    inheritance: 'dominant' | 'recessive';
    oneIn: number;
    geneShare: number;
    alleleShare: number;
    penetrance: number;
  };
  pm2Max: number;
  source: string;
}

export interface SuggestionSet {
  suggestions: Suggestion[];
  /** null when the general rules apply */
  frequencyBasis: string | null;
  bs1: number | null;
}

export interface PanelSummary {
  id: string;
  title: string;
  version: string;
  approvedOn: string;
  state: string;
  url: string;
}

/** Matches src-tauri/src/specification.rs */
export interface Specification {
  id: string;
  gene: string;
  title: string;
  version: string;
  approvedOn: string;
  url: string;
  retrieved: string;
  diseases: string[];
  criteria: Record<string, SpecCriterion>;
  thresholds: Thresholds;
  confirmed: boolean;
}

export interface SpecCriterion {
  applicable: boolean;
  strengths: Strength[];
  instructions: string;
  comments: string;
  strengthRules: { strength: Strength; text: string }[];
}

export interface Thresholds {
  ba1: number | null;
  bs1: number | null;
  pm2Max: number | null;
  revelPp3Min: number | null;
  revelBp4Max: number | null;
}
