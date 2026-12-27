/** A disease that already has a curation in the file. */
export interface KnownDisease {
  id: string;
  label: string;
}

export function knownDiseases(curations: { diseaseId: string; diseaseLabel: string }[]): KnownDisease[] {
  const byId = new Map(curations.map(c => [c.diseaseId, c.diseaseLabel]));
  return [...byId].map(([id, label]) => ({ id, label })).sort((a, b) => a.label.localeCompare(b.label));
}

/** Fills the disease name from the ID and the other way round. */
export class DiseaseCompletion {
  private filled = '';

  /**
   * What the other field should hold after `typed` was entered in one. A value
   * filled in earlier is cleared again when the typed text stops matching, so that
   * "Noonan syndrome 10" does not keep the ID of "Noonan syndrome 1".
   */
  other(known: KnownDisease[], from: keyof KnownDisease, typed: string, current: string): string {
    const wanted = typed.trim().toLowerCase();
    const match = known.find(d => d[from].toLowerCase() === wanted);
    if (match) {
      this.filled = from === 'id' ? match.label : match.id;
      return this.filled;
    }
    return current === this.filled ? '' : current;
  }
}
