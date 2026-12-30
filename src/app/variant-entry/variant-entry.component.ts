import { Component, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { openUrl } from '@tauri-apps/plugin-opener';
import { NotificationService } from 'ng-hpo-uikit';
import { CurationPanelComponent } from '../curation-panel/curation-panel.component';
import { CnvPanelComponent } from '../cnv-panel/cnv-panel.component';
import { CnvKind, Gene, ValidityAssertion, ValidityEntry } from '../models/curation';
import { RepeatPanelComponent } from '../repeat-panel/repeat-panel.component';
import { ResultsTableComponent } from '../results-table/results-table.component';
import { CurationService } from '../services/curation-service';
import { compareHgvs, matchingGenes } from './variant-order';
import { parsePmids } from '../pmids/pmids';

@Component({
  selector: 'app-variant-entry',
  standalone: true,
  imports: [FormsModule, CurationPanelComponent, CnvPanelComponent, RepeatPanelComponent, ResultsTableComponent],
  templateUrl: './variant-entry.component.html',
  styleUrl: './variant-entry.component.scss'
})
export class VariantEntryComponent {
  readonly curation = inject(CurationService);
  private notificationService = inject(NotificationService);

  readonly showResults = signal(false);
  rejectedGene = '';
  rejectedDescription = '';
  rejectedReason = '';
  rejectedPmids = '';
  symbol = '';
  transcript = '';
  allele = '';
  repeat = '';
  /** What is typed in the gene field; the lists show only matching genes */
  readonly geneFilter = signal('');
  private readonly shownGenes = computed(() => matchingGenes(
    [...new Set([...this.knownGenes(), ...(this.curation.file().rejectedEntries ?? []).map(e => e.gene)])],
    this.geneFilter()));
  readonly repeats = computed(() => this.shown(this.curation.file().repeatVariants ?? [], v => v.gene)
    .sort((a, b) => a.gene.localeCompare(b.gene) || compareHgvs(a.hgvs, b.hgvs)));
  readonly selectedRepeat = computed(() =>
    this.repeats().find(v => v.key === this.curation.selectedRepeatKey()));
  cnvKind: CnvKind = 'DUP';
  cnvDescription = '';
  cnvChr = '';
  cnvStart: number | null = null;
  cnvEnd: number | null = null;
  readonly gene = signal<Gene | null>(null);
  /** ClinGen's list for the gene that was looked up, if it was fetched */
  readonly validity = computed(() => this.curation.validityLookups()[this.gene()?.symbol ?? '']);
  private readonly stored = computed(() =>
    this.curation.file().genes[this.gene()?.symbol ?? '']?.validityAssertions ?? []);
  /** ClinGen's assertions with what the file holds for each, then stored ones no longer listed */
  readonly assertions = computed(() => {
    const stored = this.stored();
    const listed = this.validity()?.entries ?? [];
    const same = (a: ValidityEntry, b: ValidityEntry) => a.diseaseId === b.diseaseId && a.moi === b.moi;
    const rows: { entry: ValidityEntry; saved?: ValidityAssertion }[] =
      listed.map(entry => ({ entry, saved: stored.find(s => same(s, entry)) }));
    return [...rows, ...stored.filter(s => !listed.some(e => same(e, s))).map(s => ({ entry: s, saved: s }))];
  });
  readonly copyNumberVariants = computed(() =>
    this.shown(this.curation.file().copyNumberVariants ?? [], v => v.variant.geneSymbol)
      .sort((a, b) => a.variant.geneSymbol.localeCompare(b.variant.geneSymbol)
        || (a.coordinates?.start ?? 0) - (b.coordinates?.start ?? 0)
        || a.variant.label.localeCompare(b.variant.label)));
  readonly selectedCnv = computed(() =>
    this.copyNumberVariants().find(v => v.variant.variantKey === this.curation.selectedCnvKey()));
  readonly busy = signal(false);
  readonly variants = computed(() => this.shown(this.curation.file().variants, v => v.variant.symbol)
    .sort((a, b) => a.variant.symbol.localeCompare(b.variant.symbol)
      || compareHgvs(a.variant.hgvs, b.variant.hgvs)));
  readonly rejected = computed(() => this.shown(this.curation.file().rejectedEntries ?? [], e => e.gene));
  /** Variants of other genes that the filter leaves out */
  readonly hidden = computed(() => {
    const file = this.curation.file();
    const total = file.variants.length + (file.copyNumberVariants?.length ?? 0) + (file.repeatVariants?.length ?? 0)
      + (file.rejectedEntries?.length ?? 0);
    return total - this.variants().length - this.copyNumberVariants().length - this.repeats().length
      - this.rejected().length;
  });
  readonly selected = computed(() =>
    this.variants().find(v => v.variant.variantKey === this.curation.selectedKey()));
  readonly knownGenes = computed(() => Object.keys(this.curation.file().genes));

  constructor() {
    this.run(() => this.curation.openLast());
  }

  showAllGenes(): void {
    this.symbol = '';
    this.onSymbolChange();
  }

  onSymbolChange(): void {
    this.geneFilter.set(this.symbol);
    this.gene.set(null);
    this.transcript = '';
  }

  lookupGene(): Promise<void> {
    return this.run(async () => {
      const gene = await this.curation.lookupGene(this.symbol);
      this.symbol = gene.symbol;
      this.geneFilter.set(gene.symbol);
      this.transcript = gene.maneSelect ?? '';
      this.gene.set(gene);
      if (!this.curation.file().genes[gene.symbol]?.validityAssertions?.length) {
        await this.curation.fetchValidity(gene.symbol);
      }
    });
  }

  refreshValidity(symbol: string): Promise<void> {
    return this.run(() => this.curation.fetchValidity(symbol));
  }

  confirmValidity(symbol: string, entry: ValidityEntry): Promise<void> {
    const retrieved = this.validity()?.retrieved;
    if (!retrieved) return Promise.resolve();
    return this.run(() => this.curation.confirmValidity(symbol, entry, retrieved));
  }

  removeValidity(symbol: string, entry: ValidityEntry): Promise<void> {
    return this.run(() => this.curation.removeValidity(symbol, entry));
  }

  openReport(url: string): void {
    if (url.startsWith('https://search.clinicalgenome.org/')) {
      openUrl(url);
    }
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

  addRejected(): Promise<void> {
    return this.run(async () => {
      const pmids = parsePmids(this.rejectedPmids);
      if (!pmids) throw new Error('PMIDs must be numbers, separated by commas');
      const typed = (this.rejectedGene || this.symbol).trim();
      const known = this.knownGenes().find(g => g.toUpperCase() === typed.toUpperCase());
      await this.curation.addRejected({
        gene: known ?? typed,
        description: this.rejectedDescription.trim(),
        reason: this.rejectedReason.trim(),
        pmids,
        curatorOrcid: localStorage.getItem('acmg-curator.orcid') ?? '',
        date: new Date().toLocaleDateString('sv-SE')
      });
      this.rejectedGene = this.rejectedDescription = this.rejectedReason = this.rejectedPmids = '';
      this.notificationService.showSuccess('Added to the rejected log');
    });
  }

  openFile(): Promise<void> {
    return this.run(async () => {
      await this.curation.open();
      this.showAllGenes();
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

  private shown<T>(list: T[], gene: (item: T) => string): T[] {
    const genes = this.shownGenes();
    return genes ? list.filter(item => genes.has(gene(item))) : [...list];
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
