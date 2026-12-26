import { Component, inject, input, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { NotificationService } from 'ng-hpo-uikit';
import { CuratedVariant, FrequencyRule, SuggestionSet } from '../models/curation';
import { CurationService } from '../services/curation-service';

interface RuleForm {
  mode: 'panel' | 'estimate';
  ba1Percent: number | null;
  bs1Percent: number | null;
  pm2Percent: number | null;
  inheritance: 'dominant' | 'recessive';
  oneIn: number | null;
  geneShare: number | null;
  alleleShare: number | null;
  penetrance: number | null;
  source: string;
}

/** Removes the rounding noise of converting between percent and fraction. */
const tidy = (x: number) => Number(x.toPrecision(10));

/** Frequency thresholds for one gene and disease. */
@Component({
  selector: 'app-rarity',
  standalone: true,
  imports: [FormsModule],
  templateUrl: './rarity.component.html',
  styleUrl: './rarity.component.scss'
})
export class RarityComponent {
  private service = inject(CurationService);
  private notificationService = inject(NotificationService);

  readonly entry = input.required<CuratedVariant>();
  readonly diseaseId = input.required<string>();
  readonly rule = input<FrequencyRule>();
  readonly set = input<SuggestionSet | null>(null);
  readonly editing = signal(false);
  form!: RuleForm;

  frequencyMet(): boolean {
    return !!this.set()?.suggestions.some(s => ['BA1', 'BS1', 'PM2'].includes(s.code));
  }

  percent(fraction: number): string {
    return `${Number((fraction * 100).toPrecision(3))}%`;
  }

  edit(): void {
    const rule = this.rule();
    const estimate = rule?.estimate;
    this.form = {
      mode: estimate ? 'estimate' : 'panel',
      ba1Percent: tidy((rule?.ba1 ?? 0.05) * 100),
      bs1Percent: rule?.bs1 === undefined ? null : tidy(rule.bs1 * 100),
      pm2Percent: tidy((rule?.pm2Max ?? 0) * 100),
      inheritance: estimate?.inheritance ?? 'dominant',
      oneIn: estimate?.oneIn ?? null,
      geneShare: estimate?.geneShare ?? 1,
      alleleShare: estimate?.alleleShare ?? 1,
      penetrance: estimate?.penetrance ?? 0.5,
      source: rule?.source ?? ''
    };
    this.editing.set(true);
  }

  async submit(): Promise<void> {
    const f = this.form;
    const estimate = f.mode === 'estimate';
    const rule: FrequencyRule = {
      gene: this.entry().variant.symbol,
      diseaseId: this.diseaseId(),
      ba1: tidy((f.ba1Percent ?? 0) / 100),
      bs1: estimate || f.bs1Percent === null ? undefined : tidy(f.bs1Percent / 100),
      estimate: estimate ? {
        inheritance: f.inheritance,
        oneIn: f.oneIn ?? 0,
        geneShare: f.geneShare ?? 0,
        alleleShare: f.alleleShare ?? 0,
        penetrance: f.penetrance ?? 0
      } : undefined,
      pm2Max: tidy((f.pm2Percent ?? 0) / 100),
      source: f.source.trim()
    };
    try {
      await this.service.setFrequencyRule(rule);
      this.editing.set(false);
    } catch (error: unknown) {
      this.notificationService.showError(String(error));
    }
  }
}
