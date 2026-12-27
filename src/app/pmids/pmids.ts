/**
 * The PMIDs in the text of a field, separated by commas or spaces and possibly
 * copied as "PMID: 12345678". Null if something else is in it.
 */
export function parsePmids(text: string): string[] | null {
  const pmids = text.replace(/PMID\s*:?\s*/gi, ' ').split(/[\s,;]+/).filter(Boolean);
  return pmids.every(p => /^\d+$/.test(p)) ? [...new Set(pmids)] : null;
}
