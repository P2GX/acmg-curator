import { inject, Injectable, signal } from '@angular/core';
import { invoke } from '@tauri-apps/api/core';
import { ask, open, save } from '@tauri-apps/plugin-dialog';
import { Curation, CurationFile, Evidence, FrequencyRule, Gene, PanelSummary, Thresholds, Verdict } from '../models/curation';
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
    this.file.set(await invoke<CurationFile>('open_curation', { path }));
    this.path.set(path);
    this.selectedKey.set('');
    this.unsavedChanges.markSaved();
  }

  /** Returns false if the curator cancelled. */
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
