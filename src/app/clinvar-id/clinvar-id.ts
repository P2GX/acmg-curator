/**
 * The variation ID from what a curator may paste: the number, a VCV accession
 * or the address of the ClinVar record. null if it is none of these.
 */
export function parseClinvarId(text: string): string | null {
  const trimmed = text.trim();
  if (!trimmed) return '';
  const match = /^(?:VCV0*)?([1-9]\d*)(?:\.\d+)?$/i.exec(trimmed)
    ?? /ncbi\.nlm\.nih\.gov\/clinvar\/variation\/([1-9]\d*)\/?/i.exec(trimmed);
  return match ? match[1] : null;
}
