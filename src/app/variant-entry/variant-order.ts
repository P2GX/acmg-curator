/** Order and filtering of the variant lists. */

/** Where an HGVS c. (or n.) description starts: 5' UTR, coding, 3' UTR; then position and intronic offset. */
export function hgvsPosition(hgvs: string): [number, number, number] {
  const match = /^[cn]\.([*-]?)(\d+)([+-]\d+)?/.exec(hgvs);
  if (!match) return [3, 0, 0];
  const [, prefix, position, offset] = match;
  const region = prefix === '-' ? 0 : prefix === '*' ? 2 : 1;
  return [region, prefix === '-' ? -Number(position) : Number(position), Number(offset ?? 0)];
}

export function compareHgvs(a: string, b: string): number {
  const x = hgvsPosition(a);
  const y = hgvsPosition(b);
  return x[0] - y[0] || x[1] - y[1] || x[2] - y[2] || a.localeCompare(b);
}

/**
 * The genes to show for what is typed in the gene field: an exact match alone,
 * otherwise all that start with it. Null means no filtering.
 */
export function matchingGenes(genes: string[], typed: string): Set<string> | null {
  const wanted = typed.trim().toUpperCase();
  if (!wanted) return null;
  const exact = genes.filter(g => g.toUpperCase() === wanted);
  return new Set(exact.length ? exact : genes.filter(g => g.toUpperCase().startsWith(wanted)));
}
