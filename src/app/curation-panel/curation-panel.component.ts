import { ChangeDetectorRef, Component, computed, effect, inject, input, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import { NotificationService } from 'ng-hpo-uikit';
import { Assessment, CuratedVariant, Curation, Evaluation, Status, Strength, Suggestion, SuggestionSet } from '../models/curation';
import { EvidenceComponent } from '../evidence/evidence.component';
import { SpecificationComponent } from '../specification/specification.component';
import { RarityComponent } from '../rarity/rarity.component';
import { CurationService } from '../services/curation-service';
import { CurationStatusComponent } from '../curation-status/curation-status.component';
import { parsePmids } from '../pmids/pmids';
import { DiseaseCompletion, KnownDisease } from '../disease-suggestions/disease-completion';
import { DiseaseSuggestionsComponent } from '../disease-suggestions/disease-suggestions.component';
import { CriterionInfo, GROUPS } from './criteria';
import { GUIDANCE_DATE, HELP } from './help';
import { clinvarResidueUrl, residue } from './residue';

const STRENGTH_LABELS: Record<Strength, string> = {
  supporting: 'Supporting',
  moderate: 'Moderate',
  strong: 'Strong',
  veryStrong: 'Very strong',
  standAlone: 'Stand-alone'
};

interface StatusOption {
  value: string;
  label: string;
  note?: string;
  met?: boolean;
  firstMet?: boolean;
}

@Component({
  selector: 'app-curation-panel',
  standalone: true,
  imports: [FormsModule, EvidenceComponent, RarityComponent, SpecificationComponent, DiseaseSuggestionsComponent, CurationStatusComponent],
  templateUrl: './curation-panel.component.html',
  styleUrl: './curation-panel.component.scss'
})
export class CurationPanelComponent {
  private service = inject(CurationService);
  private notificationService = inject(NotificationService);
  private changeDetector = inject(ChangeDetectorRef);

  readonly entry = input.required<CuratedVariant>();
  readonly groups = GROUPS;
  readonly help = HELP;
  readonly guidanceDate = GUIDANCE_DATE;
  readonly groupIndex = signal(0);
  readonly diseaseId = signal('');
  readonly assessment = signal<Assessment | null>(null);
  readonly suggestions = signal<SuggestionSet | null>(null);
  newDiseaseId = '';
  newDiseaseLabel = '';
  private completion = new DiseaseCompletion();

  /** e.g. Gln510; undefined if the variant does not change the protein */
  readonly residue = computed(() => residue(this.entry().variant.pHgvs));

  openSource(url: string): void {
    openUrl(url).catch(error => this.showError(error));
  }

  openResidueSearch(position: string): void {
    openUrl(clinvarResidueUrl(this.entry().variant.symbol, position))
      .catch(error => this.showError(error));
  }

  readonly curation = computed(() => {
    const list = this.entry().curations;
    return list.find(c => c.diseaseId === this.diseaseId()) ?? list[0];
  });

  /** The thresholds the curator entered for this gene and disease. */
  readonly rule = computed(() => this.service.file().frequencyRules?.find(r =>
    r.gene === this.entry().variant.symbol && r.diseaseId === this.curation()?.diseaseId));

  readonly importedSpec = computed(() =>
    this.service.file().specifications?.[this.entry().variant.symbol]);

  /** The panel rules, unless this curation opts out of them. */
  readonly spec = computed(() =>
    this.curation()?.useGeneralRules ? undefined : this.importedSpec());

  constructor() {
    effect(() => {
      const key = this.entry().variant.variantKey;
      const curation = this.curation();
      // run again when the evidence, the thresholds or the panel rules change
      this.entry().evidence;
      this.rule();
      this.spec();
      if (!curation) {
        this.suggestions.set(null);
        return;
      }
      invoke<SuggestionSet>('suggest', {
        key,
        diseaseId: curation.diseaseId,
        useGeneral: !!curation.useGeneralRules
      })
        .then(result => {
          if (this.curation() === curation) this.suggestions.set(result);
        })
        .catch(error => this.showError(error));
    });
    effect(() => {
      const curation = this.curation();
      const criteria = curation?.criteria;
      const gene = this.entry().variant.symbol;
      this.spec();
      if (!curation || !criteria) {
        this.assessment.set(null);
        return;
      }
      invoke<Assessment>('assess', { criteria, gene, useGeneral: !!curation.useGeneralRules })
        .then(result => {
          // ignore a late answer for criteria that have changed since
          if (this.curation()?.criteria === criteria) this.assessment.set(result);
        })
        .catch(error => this.showError(error));
    });
  }

  /** Fill the disease fields from text copied from OMIM. */
  async onOmimPaste(event: ClipboardEvent): Promise<void> {
    // read the clipboard here, because a text field would drop line breaks
    event.preventDefault();
    const text = event.clipboardData?.getData('text/plain') ?? '';
    try {
      const disease = await invoke<{ diseaseId: string; diseaseLabel: string }>('parse_omim', { text });
      this.newDiseaseId = disease.diseaseId;
      this.newDiseaseLabel = disease.diseaseLabel;
      this.changeDetector.markForCheck();
    } catch (error: unknown) {
      this.showError(error);
    }
  }

  onDiseaseTyped(from: keyof KnownDisease): void {
    const known = this.service.knownDiseases();
    if (from === 'id') {
      this.newDiseaseLabel = this.completion.other(known, from, this.newDiseaseId, this.newDiseaseLabel);
    } else {
      this.newDiseaseId = this.completion.other(known, from, this.newDiseaseLabel, this.newDiseaseId);
    }
  }

  setCurationStatus(change: { finished?: boolean; rejection?: string }): void {
    const curation = this.curation();
    if (curation) this.store({ ...curation, ...change });
  }

  async addDisease(): Promise<void> {
    const diseaseId = this.newDiseaseId.trim();
    const diseaseLabel = this.newDiseaseLabel.trim();
    if (!/^[A-Za-z]+:\d+$/.test(diseaseId) || !diseaseLabel) {
      this.showError('Enter a disease ID such as OMIM:163950 and its name');
      return;
    }
    if (this.entry().curations.some(c => c.diseaseId === diseaseId)) {
      this.showError('This variant already has a curation for that disease');
      return;
    }
    await this.store({ diseaseId, diseaseLabel, criteria: {} });
    this.diseaseId.set(diseaseId);
    this.newDiseaseId = '';
    this.newDiseaseLabel = '';
  }

  async removeDisease(diseaseId: string): Promise<void> {
    try {
      await this.service.removeCuration(this.entry().variant.variantKey, diseaseId);
    } catch (error: unknown) {
      this.showError(error);
    }
  }

  options(info: CriterionInfo): StatusOption[] {
    const panel = this.spec()?.criteria[info.code];
    let strengths: Strength[] = info.code === 'BA1' ? ['standAlone']
      : info.code.startsWith('B') ? ['supporting', 'moderate', 'strong']
      : ['supporting', 'moderate', 'strong', 'veryStrong'];
    if (panel) strengths = panel.applicable ? panel.strengths : [];
    // keep showing an earlier choice that the rules do not allow
    const chosen = this.statusValue(info.code);
    const extra = chosen && chosen !== 'notMet' && chosen !== 'notApplicable'
      && !strengths.includes(chosen as Strength) ? [chosen as Strength] : [];
    const met: StatusOption[] = [
      ...extra.map(s => ({ value: s, label: STRENGTH_LABELS[s], note: 'not allowed' })),
      ...strengths.map(s => ({
        value: s,
        label: STRENGTH_LABELS[s],
        note: !panel && s === info.defaultStrength ? 'default' : undefined
      }))
    ];
    return [
      { value: '', label: 'Not evaluated' },
      { value: 'notMet', label: 'Not met' },
      { value: 'notApplicable', label: 'Not applicable' },
      ...met.map((option, i) => ({ ...option, met: true, firstMet: i === 0 }))
    ];
  }

  evaluation(code: string): Evaluation | undefined {
    return this.curation()?.criteria[code];
  }

  suggestion(code: string): Suggestion | undefined {
    return this.suggestions()?.suggestions.find(s => s.code === code);
  }

  setUseGeneralRules(useGeneralRules: boolean): void {
    const curation = this.curation();
    if (curation) this.store({ ...curation, useGeneralRules });
  }

  strengthLabel(strength: Strength): string {
    return STRENGTH_LABELS[strength];
  }

  /** Takes over a suggestion, keeping any comment the curator already wrote. */
  accept(suggestion: Suggestion): void {
    const curation = this.curation();
    if (!curation) return;
    const previous = curation.criteria[suggestion.code];
    const evaluation: Evaluation = {
      ...previous,
      status: { met: suggestion.strength },
      comment: previous?.comment || `${suggestion.reason} (retrieved ${this.entry().evidence?.retrieved})`
    };
    this.store({ ...curation, criteria: { ...curation.criteria, [suggestion.code]: evaluation } });
  }

  statusValue(code: string): string {
    const status = this.evaluation(code)?.status;
    if (!status) return '';
    return typeof status === 'string' ? status : status.met;
  }

  evaluated(groupIndex: number): number {
    return this.groups[groupIndex].criteria.filter(c => this.evaluation(c.code)).length;
  }

  setStatus(code: string, value: string): void {
    const curation = this.curation();
    if (!curation) return;
    const criteria = { ...curation.criteria };
    if (value === '') {
      delete criteria[code];
    } else {
      const status: Status = value === 'notMet' || value === 'notApplicable'
        ? value
        : { met: value as Strength };
      criteria[code] = { ...criteria[code], status };
    }
    this.store({ ...curation, criteria });
  }

  setCriterionComment(code: string, comment: string): void {
    this.changeEvaluation(code, { comment });
  }

  setPmids(code: string, text: string): void {
    const pmids = parsePmids(text);
    if (!pmids) {
      this.showError('PMIDs must be numbers, separated by commas. Not stored.');
      return;
    }
    this.changeEvaluation(code, { pmids });
  }

  setComment(comment: string): void {
    const curation = this.curation();
    if (curation) this.store({ ...curation, comment });
  }

  markDirty(): void {
    this.service.markDirty();
  }

  private changeEvaluation(code: string, change: Partial<Evaluation>): void {
    const curation = this.curation();
    const evaluation = curation?.criteria[code];
    if (!curation || !evaluation) return;
    this.store({ ...curation, criteria: { ...curation.criteria, [code]: { ...evaluation, ...change } } });
  }

  private async store(curation: Curation): Promise<void> {
    try {
      await this.service.updateCuration(this.entry().variant.variantKey, curation);
    } catch (error: unknown) {
      this.showError(error);
    }
  }

  private showError(error: unknown): void {
    this.notificationService.showError(String(error));
  }
}
