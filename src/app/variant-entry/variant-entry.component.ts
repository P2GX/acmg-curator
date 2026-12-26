import { Component, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { NotificationService } from 'ng-hpo-uikit';
import { CurationPanelComponent } from '../curation-panel/curation-panel.component';
import { CnvPanelComponent } from '../cnv-panel/cnv-panel.component';
import { CnvKind, Gene } from '../models/curation';
import { RepeatPanelComponent } from '../repeat-panel/repeat-panel.component';
import { CurationService } from '../services/curation-service';

@Component({
  selector: 'app-variant-entry',
  standalone: true,
  imports: [FormsModule, CurationPanelComponent, CnvPanelComponent, RepeatPanelComponent],
  templateUrl: './variant-entry.component.html',
  styleUrl: './variant-entry.component.scss'
})
export class VariantEntryComponent {
  readonly curation = inject(CurationService);
  private notificationService = inject(NotificationService);

  symbol = '';
  transcript = '';
  allele = '';
  repeat = '';
  readonly repeats = computed(() => this.curation.file().repeatVariants ?? []);
  readonly selectedRepeat = computed(() =>
    this.repeats().find(v => v.key === this.curation.selectedRepeatKey()));
  cnvKind: CnvKind = 'DUP';
  cnvDescription = '';
  cnvChr = '';
  cnvStart: number | null = null;
  cnvEnd: number | null = null;
  readonly gene = signal<Gene | null>(null);
  readonly copyNumberVariants = computed(() => this.curation.file().copyNumberVariants ?? []);
  readonly selectedCnv = computed(() =>
    this.copyNumberVariants().find(v => v.variant.variantKey === this.curation.selectedCnvKey()));
  readonly busy = signal(false);
  readonly variants = computed(() => this.curation.file().variants);
  readonly selected = computed(() =>
    this.variants().find(v => v.variant.variantKey === this.curation.selectedKey()));
  readonly knownGenes = computed(() => Object.keys(this.curation.file().genes));

  onSymbolChange(): void {
    this.gene.set(null);
    this.transcript = '';
  }

  lookupGene(): Promise<void> {
    return this.run(async () => {
      const gene = await this.curation.lookupGene(this.symbol);
      this.symbol = gene.symbol;
      this.transcript = gene.maneSelect ?? '';
      this.gene.set(gene);
    });
  }

  addVariant(): Promise<void> {
    const gene = this.gene();
    if (!gene) return Promise.resolve();
    return this.run(async () => {
      await this.curation.addVariant(gene.symbol, this.transcript, this.allele);
      this.allele = '';
      this.notificationService.showSuccess('Variant validated and added');
    });
  }

  addRepeat(): Promise<void> {
    const gene = this.gene();
    if (!gene) return Promise.resolve();
    return this.run(async () => {
      await this.curation.addRepeat(gene.symbol, this.transcript, this.repeat);
      this.repeat = '';
    });
  }

  removeRepeat(key: string): Promise<void> {
    return this.run(() => this.curation.removeRepeat(key));
  }

  addCnv(): Promise<void> {
    const gene = this.gene();
    if (!gene) return Promise.resolve();
    return this.run(async () => {
      let coordinates = null;
      if (this.cnvChr.trim() || this.cnvStart !== null || this.cnvEnd !== null) {
        if (!this.cnvChr.trim() || this.cnvStart === null || this.cnvEnd === null) {
          throw new Error('Give chromosome, start and end, or leave all three empty');
        }
        const chr = `chr${this.cnvChr.trim().replace(/^chr/i, '').toUpperCase()}`;
        coordinates = { chr, start: this.cnvStart, end: this.cnvEnd };
      }
      await this.curation.addCnv(gene.symbol, this.cnvKind, this.cnvDescription, coordinates);
      this.cnvDescription = this.cnvChr = '';
      this.cnvStart = this.cnvEnd = null;
    });
  }

  removeCnv(key: string): Promise<void> {
    return this.run(() => this.curation.removeCnv(key));
  }

  openFile(): Promise<void> {
    return this.run(async () => {
      await this.curation.open();
      this.symbol = '';
      this.onSymbolChange();
    });
  }

  saveFile(): Promise<void> {
    return this.run(async () => {
      if (await this.curation.save()) {
        this.notificationService.showSuccess('Saved');
      }
    });
  }

  remove(key: string): Promise<void> {
    return this.run(() => this.curation.removeVariant(key));
  }

  /** One request at a time, with errors shown to the curator. */
  private async run(task: () => Promise<void>): Promise<void> {
    if (this.busy()) return;
    this.busy.set(true);
    try {
      await task();
    } catch (error: unknown) {
      this.notificationService.showError(error instanceof Error ? error.message : String(error));
    } finally {
      this.busy.set(false);
    }
  }
}
