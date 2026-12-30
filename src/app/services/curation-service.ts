import { inject, Injectable, signal, computed } from '@angular/core';
import { invoke, isTauri } from '@tauri-apps/api/core';
import { ask, open, save } from '@tauri-apps/plugin-dialog';
import { CnvCriterion, CnvKind, Coordinates, CopyNumberVariant, Curation, CurationFile, DosageLookup, RejectedEntry, GeneValidity, ValidityAssertion, ValidityEntry, RepeatRanges, RepeatVariant, Evidence, FrequencyRule, Gene, PanelSummary, Thresholds, Verdict } from '../models/curation';
import { knownDiseases } from '../disease-suggestions/disease-completion';
import { UnsavedChangesService } from './unsaved-changes-service';

const FILTERS = [{ name: 'Curation file', extensions: ['json'] }];

/** The Rust side holds the curation file; this keeps a copy for display. */
@Injectable({ providedIn: 'root' })
export class CurationService {
  private unsavedChanges = inject(UnsavedChangesService);

  readonly file = signal<CurationFile>({ schemaVersion: '1.0', genes: {}, variants: [] });
  readonly path = signal('');
  /** variantKey of the variant being curated */
  readonly selectedKey = signal('');
  /** variantKey of the copy number variant being curated */
  readonly selectedCnvKey = signal('');
  /** Diseases curated anywhere in the file, offered when adding one */
  readonly knownDiseases = computed(() => {
    const file = this.file();
    return knownDiseases([
      ...file.variants.flatMap(v => v.curations),
      ...(file.copyNumberVariants ?? []).flatMap(v => v.curations),
      ...(file.repeatVariants ?? []).flatMap(v => v.curations)
    ]);
  });
  readonly selectedRepeatKey = signal('');

  async open(): Promise<void> {
    if (this.unsavedChanges.hasUnsavedChanges()) {
      const discard = await ask('Discard your unsaved changes?', {
        title: 'Unsaved changes',
        kind: 'warning'
      });
      if (!discard) return;
    }
    const path = await open({ multiple: false, filters: FILTERS });
    if (!path) return;
    this.show(path, await invoke<CurationFile>('open_curation', { path }));
  }

  /** At startup, reopen the file used last time, if there was one. */
  async openLast(): Promise<void> {
    if (!isTauri() || this.path() || this.unsavedChanges.hasUnsavedChanges()) return;
    const last = await invoke<[string, CurationFile] | null>('open_last_curation');
    if (last) this.show(...last);
  }

  private show(path: string, file: CurationFile): void {
    this.file.set(file);
    this.path.set(path);
    this.selectedKey.set('');
    this.selectedCnvKey.set('');
    this.selectedRepeatKey.set('');
    this.unsavedChanges.markSaved();
  }

  /** Returns false if the curator cancelled. */
  async addRejected(entry: RejectedEntry): Promise<void> {
    await this.replaceFile(invoke<CurationFile>('add_rejected', { entry }));
  }

  async removeRejected(index: number): Promise<void> {
    const confirmed = await ask('Remove this entry from the rejected log?', {
      title: 'Remove entry',
      kind: 'warning'
    });
    if (!confirmed) return;
    await this.replaceFile(invoke<CurationFile>('remove_rejected', { index }));
  }

  /** False if the curator cancelled */
  async exportTsv(content: string): Promise<boolean> {
    const path = await save({ filters: [{ name: 'TSV', extensions: ['tsv'] }], defaultPath: 'curation.tsv' });
    if (!path) return false;
    await invoke('export_tsv', { path, content });
    return true;
  }

  async save(): Promise<boolean> {
    // a field that still has the focus stores its value when it loses it
    (document.activeElement as HTMLElement | null)?.blur();
    const path = this.path() || await save({ filters: FILTERS, defaultPath: 'curation.json' });
    if (!path) return false;
    await invoke('save_curation', { path });
    this.path.set(path);
    this.unsavedChanges.markSaved();
    return true;
  }

  /** Stores the curation for one disease of a variant. */
  async updateCuration(key: string, curation: Curation): Promise<void> {
    const stamped: Curation = {
      ...curation,
      curatorOrcid: localStorage.getItem('acmg-curator.orcid') ?? '',
      date: new Date().toLocaleDateString('sv-SE') // YYYY-MM-DD
    };
    const gene = this.file().variants.find(v => v.variant.variantKey === key)?.variant.symbol;
    const spec = gene ? this.file().specifications?.[gene] : undefined;
    stamped.specification = spec && !stamped.useGeneralRules ? `${spec.id} v${spec.version}` : undefined;
    this.setCurations(key, list => list.some(c => c.diseaseId === stamped.diseaseId)
      ? list.map(c => c.diseaseId === stamped.diseaseId ? stamped : c)
      : [...list, stamped]);
    this.unsavedChanges.markDirty();
    const verdict = await invoke<Verdict | null>('update_curation', { key, curation: stamped }) ?? undefined;
    this.setCurations(key, list => list.map(c => c.diseaseId === stamped.diseaseId
      && (c.verdict?.points !== verdict?.points || c.verdict?.classification !== verdict?.classification)
      ? { ...c, verdict }
      : c));
  }

  async removeCuration(key: string, diseaseId: string): Promise<boolean> {
    const confirmed = await ask('Remove the curation for this disease?', {
      title: 'Remove curation',
      kind: 'warning'
    });
    if (!confirmed) return false;
    await invoke('remove_curation', { key, diseaseId });
    this.setCurations(key, list => list.filter(c => c.diseaseId !== diseaseId));
    this.unsavedChanges.markDirty();
    return true;
  }

  cnvCriteria(kind: CnvKind): Promise<CnvCriterion[]> {
    return invoke<CnvCriterion[]>('cnv_criteria', { kind });
  }

  async addCnv(symbol: string, kind: CnvKind, description: string, coordinates: Coordinates | null): Promise<void> {
    const before = this.file().copyNumberVariants ?? [];
    this.file.set(await invoke<CurationFile>('add_cnv', { symbol, kind, description, coordinates }));
    const added = this.file().copyNumberVariants?.[before.length];
    if (added) this.selectCnv(added.variant.variantKey);
    this.unsavedChanges.markDirty();
  }

  selectRepeat(key: string): void {
    this.selectedKey.set('');
    this.selectedCnvKey.set('');
    this.selectedRepeatKey.set(key);
  }

  async addRepeat(symbol: string, transcript: string, hgvs: string): Promise<void> {
    const before = this.file().repeatVariants?.length ?? 0;
    this.file.set(await invoke<CurationFile>('add_repeat', { symbol, transcript, hgvs }));
    const added = this.file().repeatVariants?.[before];
    if (added) this.selectRepeat(added.key);
    this.unsavedChanges.markDirty();
  }

  async removeRepeat(key: string): Promise<void> {
    const confirmed = await ask('Remove this variant and its curations?', {
      title: 'Remove variant',
      kind: 'warning'
    });
    if (!confirmed) return;
    this.file.set(await invoke<CurationFile>('remove_repeat', { key }));
    this.unsavedChanges.markDirty();
  }

  async updateRepeat(entry: RepeatVariant): Promise<void> {
    this.setRepeat(entry.key, () => entry);
    this.unsavedChanges.markDirty();
    const stored = await invoke<RepeatVariant>('update_repeat', { entry });
    // take only the verdicts: the curator may have typed more in the meantime
    this.setRepeat(entry.key, current => ({
      ...current,
      curations: current.curations.map(c => ({
        ...c,
        verdict: stored.curations.find(s => s.diseaseId === c.diseaseId)?.verdict
      }))
    }));
  }

  async setRepeatRanges(ranges: RepeatRanges): Promise<void> {
    await this.replaceFile(invoke<CurationFile>('set_repeat_ranges', { ranges }));
  }

  private setRepeat(key: string, change: (entry: RepeatVariant) => RepeatVariant): void {
    this.file.update(file => ({
      ...file,
      repeatVariants: file.repeatVariants?.map(v => v.key === key ? change(v) : v)
    }));
  }

  selectCnv(key: string): void {
    this.selectedRepeatKey.set('');
    this.selectedKey.set('');
    this.selectedCnvKey.set(key);
  }

  selectVariant(key: string): void {
    this.selectedRepeatKey.set('');
    this.selectedCnvKey.set('');
    this.selectedKey.set(key);
  }

  async removeCnv(key: string): Promise<void> {
    const confirmed = await ask('Remove this variant and its curations?', {
      title: 'Remove variant',
      kind: 'warning'
    });
    if (!confirmed) return;
    this.file.set(await invoke<CurationFile>('remove_cnv', { key }));
    this.unsavedChanges.markDirty();
  }

  /** Stores a copy number variant; the Rust side adds the verdicts. */
  async updateCnv(entry: CopyNumberVariant): Promise<void> {
    const key = entry.variant.variantKey;
    this.setCnv(key, () => entry);
    this.unsavedChanges.markDirty();
    const stored = await invoke<CopyNumberVariant>('update_cnv', { entry });
    // take only the verdicts: the curator may have typed more in the meantime
    this.setCnv(key, current => ({
      ...current,
      curations: current.curations.map(c => ({
        ...c,
        verdict: stored.curations.find(s => s.diseaseId === c.diseaseId)?.verdict
      }))
    }));
  }

  /** Changes the label only once the Rust side has accepted it. */
  async renameCnv(key: string, label: string): Promise<void> {
    const stored = await invoke<CopyNumberVariant>('rename_cnv', { key, label });
    this.setCnv(key, current => ({ ...current, variant: stored.variant }));
    this.unsavedChanges.markDirty();
  }

  fetchDosage(symbol: string): Promise<DosageLookup> {
    const date = new Date().toLocaleDateString('sv-SE');
    return invoke<DosageLookup>('fetch_dosage', { symbol, date });
  }

  private setCnv(key: string, change: (entry: CopyNumberVariant) => CopyNumberVariant): void {
    this.file.update(file => ({
      ...file,
      copyNumberVariants: file.copyNumberVariants?.map(v => v.variant.variantKey === key ? change(v) : v)
    }));
  }

  async fetchEvidence(key: string): Promise<void> {
    const date = new Date().toLocaleDateString('sv-SE');
    const evidence = await invoke<Evidence>('fetch_evidence', { key, date });
    this.file.update(file => ({
      ...file,
      variants: file.variants.map(v => v.variant.variantKey === key ? { ...v, evidence } : v)
    }));
    this.unsavedChanges.markDirty();
  }

  async setFrequencyRule(rule: FrequencyRule): Promise<void> {
    const frequencyRules = await invoke<FrequencyRule[]>('set_frequency_rule', { rule });
    this.file.update(file => ({ ...file, frequencyRules }));
    this.unsavedChanges.markDirty();
  }

  findSpecifications(gene: string): Promise<PanelSummary[]> {
    return invoke<PanelSummary[]>('find_specifications', { gene });
  }

  async importSpecification(gene: string, input: string): Promise<void> {
    const date = new Date().toLocaleDateString('sv-SE');
    await this.replaceFile(invoke<CurationFile>('import_specification', { gene, input, date }));
  }

  async confirmThresholds(gene: string, thresholds: Thresholds): Promise<void> {
    await this.replaceFile(invoke<CurationFile>('confirm_thresholds', { gene, thresholds }));
  }

  async removeSpecification(gene: string): Promise<void> {
    const confirmed = await ask(`Remove the panel rules for ${gene}?`, {
      title: 'Remove specification',
      kind: 'warning'
    });
    if (!confirmed) return;
    await this.replaceFile(invoke<CurationFile>('remove_specification', { gene }));
  }

  private async replaceFile(changed: Promise<CurationFile>): Promise<void> {
    this.file.set(await changed);
    this.unsavedChanges.markDirty();
  }

  /** Called while typing, so that closing the window warns. */
  markDirty(): void {
    this.unsavedChanges.markDirty();
  }

  private setCurations(key: string, change: (list: Curation[]) => Curation[]): void {
    this.file.update(file => ({
      ...file,
      variants: file.variants.map(v => v.variant.variantKey === key
        ? { ...v, curations: change(v.curations) }
        : v)
    }));
  }

  async lookupGene(input: string): Promise<Gene> {
    const nGenes = Object.keys(this.file().genes).length;
    const file = await invoke<CurationFile>('lookup_gene', { symbol: input });
    this.file.set(file);
    if (Object.keys(file.genes).length > nGenes) {
      this.unsavedChanges.markDirty();
    }
    const wanted = input.trim().toLowerCase();
    const gene = Object.values(file.genes).find(g => g.symbol.toLowerCase() === wanted);
    if (!gene) {
      throw new Error(`Gene ${input} was not found`);
    }
    return gene;
  }

  /** ClinGen's lists as looked up in this session; only confirmed assertions go into the file */
  readonly validityLookups = signal<Record<string, GeneValidity>>({});

  async fetchValidity(symbol: string): Promise<void> {
    const date = new Date().toLocaleDateString('sv-SE');
    const found = await invoke<GeneValidity>('fetch_validity', { symbol, date });
    this.validityLookups.update(all => ({ ...all, [symbol]: found }));
  }

  async confirmValidity(symbol: string, entry: ValidityEntry, retrieved: string): Promise<void> {
    const assertion: ValidityAssertion = {
      ...entry,
      retrieved,
      curatorOrcid: localStorage.getItem('acmg-curator.orcid') ?? '',
      confirmed: new Date().toLocaleDateString('sv-SE')
    };
    this.file.set(await invoke<CurationFile>('confirm_validity', { symbol, assertion }));
    this.unsavedChanges.markDirty();
  }

  async removeValidity(symbol: string, entry: ValidityEntry): Promise<void> {
    this.file.set(await invoke<CurationFile>('remove_validity',
      { symbol, diseaseId: entry.diseaseId, moi: entry.moi }));
    this.unsavedChanges.markDirty();
  }

  async addVariant(symbol: string, transcript: string, allele: string): Promise<void> {
    this.file.set(await invoke<CurationFile>('add_variant', { symbol, transcript, allele }));
    this.unsavedChanges.markDirty();
  }

  async removeVariant(key: string): Promise<void> {
    const confirmed = await ask('Remove this variant and its curations?', {
      title: 'Remove variant',
      kind: 'warning'
    });
    if (!confirmed) return;
    this.file.set(await invoke<CurationFile>('remove_variant', { key }));
    this.unsavedChanges.markDirty();
  }
}
