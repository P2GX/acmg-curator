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
  curations: unknown[];
}

export interface CurationFile {
  schemaVersion: string;
  genes: Record<string, Gene>;
  variants: CuratedVariant[];
}
