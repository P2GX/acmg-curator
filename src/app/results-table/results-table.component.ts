import { Component, computed, inject, input } from '@angular/core';
import { NotificationService } from 'ng-hpo-uikit';
import { CopyNumberVariant, CuratedVariant, RepeatVariant } from '../models/curation';
import { CurationService } from '../services/curation-service';
import { COLUMNS, resultRows, toTsv } from './results-rows';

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
  readonly columns = COLUMNS;
  readonly rows = computed(() =>
    resultRows(this.curation.file().genes, this.variants(), this.cnvs(), this.repeats()));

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
