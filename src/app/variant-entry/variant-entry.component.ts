import { Component, computed, inject, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { NotificationService } from 'ng-hpo-uikit';
import { CurationPanelComponent } from '../curation-panel/curation-panel.component';
import { Gene } from '../models/curation';
import { CurationService } from '../services/curation-service';

@Component({
  selector: 'app-variant-entry',
  standalone: true,
  imports: [FormsModule, CurationPanelComponent],
  templateUrl: './variant-entry.component.html',
  styleUrl: './variant-entry.component.scss'
})
export class VariantEntryComponent {
  readonly curation = inject(CurationService);
  private notificationService = inject(NotificationService);

  symbol = '';
  transcript = '';
  allele = '';
  readonly gene = signal<Gene | null>(null);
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
