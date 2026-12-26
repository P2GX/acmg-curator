/**
 * The first residue named in a protein description, e.g. `Gln510` for
 * `NP_002825.3:p.(Gln510Arg)`. Undefined for non-coding variants and `p.?`.
 */
export function residue(pHgvs: string | null | undefined): string | undefined {
  return pHgvs?.match(/p\.\(?([A-Z][a-z]{2}\d+)/)?.[1];
}

/** A ClinVar text search for every variant of the gene that names the residue. */
export function clinvarResidueUrl(gene: string, position: string): string {
  const term = `${gene}[gene] AND ${position}`;
  return `https://www.ncbi.nlm.nih.gov/clinvar/?term=${encodeURIComponent(term)}`;
}
