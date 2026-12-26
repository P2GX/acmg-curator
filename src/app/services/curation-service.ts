import { inject, Injectable, signal } from '@angular/core';
import { invoke } from '@tauri-apps/api/core';
import { ask, open, save } from '@tauri-apps/plugin-dialog';
import { CurationFile, Gene } from '../models/curation';
import { UnsavedChangesService } from './unsaved-changes-service';

const FILTERS = [{ name: 'Curation file', extensions: ['json'] }];

/** The Rust side holds the curation file; this keeps a copy for display. */
@Injectable({ providedIn: 'root' })
export class CurationService {
  private unsavedChanges = inject(UnsavedChangesService);

  readonly file = signal<CurationFile>({ schemaVersion: '1.0', genes: {}, variants: [] });
  readonly path = signal('');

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
    this.unsavedChanges.markSaved();
  }

  /** Returns false if the curator cancelled. */
  async save(): Promise<boolean> {
    const path = this.path() || await save({ filters: FILTERS, defaultPath: 'curation.json' });
    if (!path) return false;
    await invoke('save_curation', { path });
    this.path.set(path);
    this.unsavedChanges.markSaved();
    return true;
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
