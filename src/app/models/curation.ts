/** These match the structures in src-tauri/src/model.rs */
export interface Gene {
  symbol: string;
  hgncId: string;
  maneSelect?: string;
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
  curations: Curation[];
}

export interface CurationFile {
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
  criteria: Record<string, Evaluation>;
  comment?: string;
  curatorOrcid?: string;
  date?: string;
}

export interface Assessment {
  points: number;
  classification: string;
  warnings: string[];
}
