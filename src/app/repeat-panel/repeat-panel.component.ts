import { ChangeDetectorRef, Component, computed, inject, input, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { invoke } from '@tauri-apps/api/core';
import { NotificationService } from 'ng-hpo-uikit';
import { RepeatCuration, RepeatVariant } from '../models/curation';
import { CurationService } from '../services/curation-service';
import { CurationStatusComponent } from '../curation-status/curation-status.component';
import { parsePmids } from '../pmids/pmids';
import { ClinvarIdComponent } from '../clinvar-id/clinvar-id.component';
import { DiseaseCompletion, KnownDisease } from '../disease-suggestions/disease-completion';
import { DiseaseSuggestionsComponent } from '../disease-suggestions/disease-suggestions.component';

/** Curation of a repeat expansion: the verdict follows from its size. */
@Component({
  selector: 'app-repeat-panel',
  standalone: true,
  imports: [FormsModule, DiseaseSuggestionsComponent, CurationStatusComponent, ClinvarIdComponent],
  templateUrl: './repeat-panel.component.html',
  styleUrl: './repeat-panel.component.scss'
})
export class RepeatPanelComponent {
  private service = inject(CurationService);
  private notificationService = inject(NotificationService);
  private changeDetector = inject(ChangeDetectorRef);

  readonly entry = input.required<RepeatVariant>();
  readonly diseaseId = signal('');
  readonly editing = signal(false);
  newDiseaseId = '';
  newDiseaseLabel = '';
  private completion = new DiseaseCompletion();
  form = this.emptyForm();

  readonly curation = computed(() => {
    const list = this.entry().curations;
    return list.find(c => c.diseaseId === this.diseaseId()) ?? list[0];
  });

  readonly ranges = computed(() => this.service.file().repeatRanges?.find(r =>
    r.gene === this.entry().gene && r.diseaseId === this.curation()?.diseaseId));

  select(diseaseId: string): void {
    this.diseaseId.set(diseaseId);
    this.editing.set(false);
  }

  edit(): void {
    const r = this.ranges();
    this.form = r
      ? { normalMax: r.normalMax, premutationMax: r.premutationMax ?? null, pathogenicMin: r.pathogenicMin, source: r.source }
      : this.emptyForm();
    this.editing.set(true);
  }

  async saveRanges(): Promise<void> {
    const curation = this.curation();
    const { normalMax, premutationMax, pathogenicMin, source } = this.form;
    if (!curation) return;
    if (normalMax === null || pathogenicMin === null) {
      this.showError('Give the largest normal size and the smallest fully penetrant size');
      return;
    }
    try {
      await this.service.setRepeatRanges({
        gene: this.entry().gene,
        diseaseId: curation.diseaseId,
        normalMax,
        premutationMax: premutationMax ?? undefined,
        pathogenicMin,
        source: source.trim()
      });
      this.editing.set(false);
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
    if (curation) this.change(change);
  }

  async addDisease(): Promise<void> {
    const diseaseId = this.newDiseaseId.trim();
    const diseaseLabel = this.newDiseaseLabel.trim();
    if (!/^[A-Za-z]+:\d+$/.test(diseaseId) || !diseaseLabel) {
      this.showError('Enter a disease ID such as OMIM:160900 and its name');
      return;
    }
    if (this.entry().curations.some(c => c.diseaseId === diseaseId)) {
      this.showError('This variant already has a curation for that disease');
      return;
    }
    const added: RepeatCuration = { diseaseId, diseaseLabel, ...this.stamp() };
    await this.store({ ...this.entry(), curations: [...this.entry().curations, added] });
    this.select(diseaseId);
    this.newDiseaseId = '';
    this.newDiseaseLabel = '';
  }

  async onOmimPaste(event: ClipboardEvent): Promise<void> {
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

  setComment(comment: string): void {
    this.change({ comment });
  }

  setPmids(text: string): void {
    const pmids = parsePmids(text);
    if (!pmids) {
      this.showError('PMIDs must be numbers, separated by commas. Not stored.');
      return;
    }
    this.change({ pmids });
  }

  private change(change: Partial<RepeatCuration>): void {
    const curation = this.curation();
    if (!curation) return;
    this.store({
      ...this.entry(),
      curations: this.entry().curations.map(c => c.diseaseId === curation.diseaseId
        ? { ...c, ...change, ...this.stamp() }
        : c)
    });
  }

  private stamp() {
    return {
      curatorOrcid: localStorage.getItem('acmg-curator.orcid') ?? '',
      date: new Date().toLocaleDateString('sv-SE')
    };
  }

  private emptyForm() {
    return {
      normalMax: null as number | null,
      premutationMax: null as number | null,
      pathogenicMin: null as number | null,
      source: ''
    };
  }

  private async store(entry: RepeatVariant): Promise<void> {
    try {
      await this.service.updateRepeat(entry);
    } catch (error: unknown) {
      this.showError(error);
    }
  }

  setClinvarId(clinvarId: string): void {
    this.store({ ...this.entry(), clinvarId: clinvarId || undefined });
  }

  private showError(error: unknown): void {
    this.notificationService.showError(String(error));
  }
}
