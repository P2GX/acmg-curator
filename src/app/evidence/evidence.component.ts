import { Component, inject, input, signal } from '@angular/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import { NotificationService } from 'ng-hpo-uikit';
import { CuratedVariant } from '../models/curation';
import { CurationService } from '../services/curation-service';

@Component({
  selector: 'app-evidence',
  standalone: true,
  templateUrl: './evidence.component.html',
  styleUrl: './evidence.component.scss'
})
export class EvidenceComponent {
  private service = inject(CurationService);
  private notificationService = inject(NotificationService);

  readonly entry = input.required<CuratedVariant>();
  readonly busy = signal(false);

  async fetch(): Promise<void> {
    this.busy.set(true);
    try {
      await this.service.fetchEvidence(this.entry().variant.variantKey);
    } catch (error: unknown) {
      this.notificationService.showError(String(error));
    } finally {
      this.busy.set(false);
    }
  }

  frequency(count: number, total: number): string {
    return total ? (count / total).toExponential(2) : 'no data';
  }

  percent(fraction: number): string {
    return `${Number((fraction * 100).toPrecision(3))}% (${fraction.toExponential(2)})`;
  }

  openGnomad(variantId: string): void {
    this.open(`https://gnomad.broadinstitute.org/variant/${variantId}?dataset=gnomad_r4`);
  }

  openClinvar(id: string): void {
    this.open(`https://www.ncbi.nlm.nih.gov/clinvar/variation/${id}/`);
  }

  private open(url: string): void {
    openUrl(url).catch(error => this.notificationService.showError(String(error)));
  }
}
