import { Component, computed, inject, input } from '@angular/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import { NotificationService } from 'ng-hpo-uikit';
import { CopyNumberVariant, CuratedVariant, RejectedEntry, RepeatVariant } from '../models/curation';
import { CurationService } from '../services/curation-service';
import { COLUMNS, isSetAside, resultRows, toTsv } from './results-rows';

/** All curation results in one table; read only. */
@Component({
  selector: 'app-results-table',
  standalone: true,
  templateUrl: './results-table.component.html',
  styleUrl: './results-table.component.scss'
})
export class ResultsTableComponent {
  private curation = inject(CurationService);
  private notificationService = inject(NotificationService);

  readonly variants = input.required<CuratedVariant[]>();
  readonly cnvs = input.required<CopyNumberVariant[]>();
  readonly repeats = input.required<RepeatVariant[]>();
  readonly rejected = input.required<RejectedEntry[]>();
  readonly columns = COLUMNS;
  readonly rows = computed(() =>
    resultRows(this.curation.file().genes, this.variants(), this.cnvs(), this.repeats(), this.rejected()));
  readonly sections = computed(() => [
    { title: 'Results', rows: this.rows().filter(r => !isSetAside(r)) },
    { title: 'Not P/LP and rejected', rows: this.rows().filter(isSetAside) }
  ].filter(s => s.rows.length));

  ids(joined: string): string[] {
    return joined ? joined.split(';') : [];
  }

  openClinvar(id: string): void {
    openUrl(`https://www.ncbi.nlm.nih.gov/clinvar/variation/${id}/`)
      .catch(error => this.notificationService.showError(String(error)));
  }

  /** The log keeps file order, which the filtered and sorted list does not */
  remove(entry: RejectedEntry): Promise<void> {
    const index = this.curation.file().rejectedEntries?.indexOf(entry) ?? -1;
    return index < 0 ? Promise.resolve() : this.curation.removeRejected(index)
      .catch(error => this.notificationService.showError(String(error)));
  }

  /** Exports the rows that are shown, so a gene filter applies */
  async exportTsv(): Promise<void> {
    try {
      if (await this.curation.exportTsv(toTsv(this.rows()))) {
        this.notificationService.showSuccess(`Exported ${this.rows().length} rows`);
      }
    } catch (error: unknown) {
      this.notificationService.showError(String(error));
    }
  }
}
