import { Component, inject, input, output, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { openUrl } from '@tauri-apps/plugin-opener';
import { NotificationService } from 'ng-hpo-uikit';
import { CuratedVariant, PanelSummary, Specification } from '../models/curation';
import { CurationService } from '../services/curation-service';

interface ThresholdForm {
  ba1: number | null;
  bs1: number | null;
  pm2: number | null;
  pp3: number | null;
  bp4: number | null;
}

/** Removes the rounding noise of converting between percent and fraction. */
const scale = (x: number | null, factor: number) =>
  x === null ? null : Number((x * factor).toPrecision(10));

/** Import and check the expert panel rules for a gene. */
@Component({
  selector: 'app-specification',
  standalone: true,
  imports: [FormsModule],
  templateUrl: './specification.component.html',
  styleUrl: './specification.component.scss'
})
export class SpecificationComponent {
  private service = inject(CurationService);
  private notificationService = inject(NotificationService);

  readonly entry = input.required<CuratedVariant>();
  readonly spec = input<Specification>();
  readonly useGeneral = input(false);
  readonly useGeneralChange = output<boolean>();

  readonly busy = signal(false);
  readonly editing = signal(false);
  /** Search result for this gene; null until the curator has searched */
  readonly found = signal<PanelSummary[] | null>(null);
  readonly registry = 'https://cspec.genome.network/cspec/ui/svi/';
  address = '';
  form!: ThresholdForm;

  search(): Promise<void> {
    return this.run(async () => {
      this.found.set(await this.service.findSpecifications(this.entry().variant.symbol));
    });
  }

  importSpecification(address = this.address): Promise<void> {
    return this.run(async () => {
      await this.service.importSpecification(this.entry().variant.symbol, address);
      this.address = '';
    });
  }

  edit(spec: Specification): void {
    const t = spec.thresholds;
    this.form = {
      ba1: scale(t.ba1, 100),
      bs1: scale(t.bs1, 100),
      pm2: scale(t.pm2Max, 100),
      pp3: t.revelPp3Min,
      bp4: t.revelBp4Max
    };
    this.editing.set(true);
  }

  confirm(): Promise<void> {
    const f = this.form;
    return this.run(async () => {
      await this.service.confirmThresholds(this.entry().variant.symbol, {
        ba1: scale(f.ba1, 0.01),
        bs1: scale(f.bs1, 0.01),
        pm2Max: scale(f.pm2, 0.01),
        revelPp3Min: f.pp3,
        revelBp4Max: f.bp4
      });
      this.editing.set(false);
    });
  }

  remove(): Promise<void> {
    return this.run(() => this.service.removeSpecification(this.entry().variant.symbol));
  }

  open(url: string): void {
    openUrl(url).catch(error => this.notificationService.showError(String(error)));
  }

  private async run(task: () => Promise<void>): Promise<void> {
    this.busy.set(true);
    try {
      await task();
    } catch (error: unknown) {
      this.notificationService.showError(String(error));
    } finally {
      this.busy.set(false);
    }
  }
}
