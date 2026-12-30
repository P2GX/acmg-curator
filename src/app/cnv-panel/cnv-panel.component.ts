import { ChangeDetectorRef, Component, computed, effect, inject, input, signal } from '@angular/core';
import { FormsModule } from '@angular/forms';
import { invoke } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import { NotificationService } from 'ng-hpo-uikit';
import {
  CnvCriterion, CnvCuration, CnvEvidence, CopyNumberVariant, DosageEntry
} from '../models/curation';
import { CurationService } from '../services/curation-service';
import { CurationStatusComponent } from '../curation-status/curation-status.component';
import { parsePmids } from '../pmids/pmids';
import { ClinvarIdComponent } from '../clinvar-id/clinvar-id.component';
import { DiseaseCompletion, KnownDisease } from '../disease-suggestions/disease-completion';
import { DiseaseSuggestionsComponent } from '../disease-suggestions/disease-suggestions.component';

const SECTIONS = [
  'Genomic content', 'Dosage sensitive genes and regions', 'Number of genes',
  'Published cases', 'This patient'
];

/** In these sections only one criterion can apply. */
const SINGLE_CHOICE = [1, 3, 5];

const SCORES: Record<string, string> = {
  '0': 'no evidence', '1': 'little evidence', '2': 'emerging evidence', '3': 'sufficient evidence',
  '30': 'autosomal recessive phenotype', '40': 'dosage sensitivity unlikely'
};

const STANDARD = 'https://pmc.ncbi.nlm.nih.gov/articles/PMC7313390/';

/** Scoring of a copy number variant with the ACMG/ClinGen technical standards. */
@Component({
  selector: 'app-cnv-panel',
  standalone: true,
  imports: [FormsModule, DiseaseSuggestionsComponent, CurationStatusComponent, ClinvarIdComponent],
  templateUrl: './cnv-panel.component.html',
  styleUrl: './cnv-panel.component.scss'
})
export class CnvPanelComponent {
  private service = inject(CurationService);
  private notificationService = inject(NotificationService);
  private changeDetector = inject(ChangeDetectorRef);

  readonly entry = input.required<CopyNumberVariant>();
  readonly sections = SECTIONS;
  readonly section = signal(1);
  readonly criteria = signal<CnvCriterion[]>([]);
  readonly diseaseId = signal('');
  readonly busy = signal(false);
  /** the region the curator is about to assume */
  readonly pending = signal<DosageEntry | null>(null);
  reason = '';
  readonly editingLabel = signal(false);
  labelDraft = '';
  newDiseaseId = '';
  newDiseaseLabel = '';
  private completion = new DiseaseCompletion();

  readonly isGain = computed(() => this.entry().kind === 'DUP');
  readonly sensitivity = computed(() => this.isGain() ? 'triplosensitivity' : 'haploinsufficiency');

  readonly curation = computed(() => {
    const list = this.entry().curations;
    return list.find(c => c.diseaseId === this.diseaseId()) ?? list[0];
  });

  /** Why 2A applies, if the dosage curations show that it does. */
  readonly suggestion = computed(() => {
    const { assumedRegion, coordinates, dosage } = this.entry();
    const sensitive = (x: { haploScore: string; triploScore: string }) =>
      (this.isGain() ? x.triploScore : x.haploScore) === '3';
    if (assumedRegion && sensitive(assumedRegion)) {
      return `assumed to be ${assumedRegion.name} (${assumedRegion.id}), which has ${this.sensitivity()} score 3`;
    }
    if (!coordinates || !dosage) return null;
    const inside = [...dosage.regions, ...(dosage.gene ? [dosage.gene] : [])].find(item => {
      const match = /^(\w+):(\d+)-(\d+)$/.exec(item.location);
      return !!match && sensitive(item) && match[1] === coordinates.chr
        && coordinates.start <= Number(match[2]) && coordinates.end >= Number(match[3]);
    });
    return inside ? `fully contains ${inside.name}, which has ${this.sensitivity()} score 3` : null;
  });

  constructor() {
    effect(() => {
      this.service.cnvCriteria(this.entry().kind)
        .then(list => this.criteria.set(list))
        .catch(error => this.showError(error));
    });
  }

  editLabel(): void {
    this.labelDraft = this.entry().variant.label;
    this.editingLabel.set(true);
  }

  async saveLabel(): Promise<void> {
    try {
      await this.service.renameCnv(this.entry().variant.variantKey, this.labelDraft);
      this.editingLabel.set(false);
    } catch (error: unknown) {
      this.showError(error);
    }
  }

  score(entry: DosageEntry): string {
    const code = this.isGain() ? entry.triploScore : entry.haploScore;
    return SCORES[code] ? `${code} (${SCORES[code]})` : code || 'not evaluated';
  }

  canAssume(region: DosageEntry): boolean {
    return !this.entry().coordinates && !this.entry().assumedRegion
      && (this.isGain() ? region.triploScore : region.haploScore) === '3';
  }

  async lookUp(): Promise<void> {
    this.busy.set(true);
    try {
      const dosage = await this.service.fetchDosage(this.entry().variant.geneSymbol);
      await this.store({ ...this.entry(), dosage });
    } catch (error: unknown) {
      this.showError(error);
    } finally {
      this.busy.set(false);
    }
  }

  propose(region: DosageEntry): void {
    this.reason = `Reported as "${this.entry().variant.label}" without coordinates; `
      + `assumed to be the ${region.name} at ${region.location} (GRCh38).`;
    this.pending.set(region);
  }

  async assume(): Promise<void> {
    const region = this.pending();
    if (!region || !this.reason.trim()) return;
    await this.store({
      ...this.entry(),
      assumedRegion: {
        id: region.id,
        name: region.name,
        location: region.location,
        haploScore: region.haploScore,
        triploScore: region.triploScore,
        reason: this.reason.trim(),
        curatorOrcid: this.orcid(),
        date: this.today()
      }
    });
    this.pending.set(null);
  }

  removeAssumption(): void {
    this.store({ ...this.entry(), assumedRegion: undefined });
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
    if (curation) this.storeCuration({ ...curation, ...change });
  }

  async addDisease(): Promise<void> {
    const diseaseId = this.newDiseaseId.trim();
    const diseaseLabel = this.newDiseaseLabel.trim();
    if (!/^[A-Za-z]+:\d+$/.test(diseaseId) || !diseaseLabel) {
      this.showError('Enter a disease ID such as OMIM:118220 and its name');
      return;
    }
    if (this.entry().curations.some(c => c.diseaseId === diseaseId)) {
      this.showError('This variant already has a curation for that disease');
      return;
    }
    const added: CnvCuration = { diseaseId, diseaseLabel, evidence: {}, curatorOrcid: this.orcid(), date: this.today() };
    await this.store({ ...this.entry(), curations: [...this.entry().curations, added] });
    this.diseaseId.set(diseaseId);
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

  inSection(section: number): CnvCriterion[] {
    return this.criteria().filter(c => c.section === section);
  }

  applied(section: number): number {
    const evidence = this.curation()?.evidence ?? {};
    return this.inSection(section).filter(c => evidence[c.code]).length;
  }

  evidence(code: string): CnvEvidence | undefined {
    return this.curation()?.evidence[code];
  }

  toggle(criterion: CnvCriterion, on: boolean): void {
    const curation = this.curation();
    if (!curation) return;
    const evidence = { ...curation.evidence };
    if (on) {
      if (SINGLE_CHOICE.includes(criterion.section)) {
        this.inSection(criterion.section).forEach(c => delete evidence[c.code]);
      }
      evidence[criterion.code] = { points: criterion.default };
    } else {
      delete evidence[criterion.code];
    }
    this.storeCuration({ ...curation, evidence });
  }

  setPoints(criterion: CnvCriterion, field: HTMLInputElement): void {
    const points = Number(field.value);
    if (field.value === '' || !(points >= criterion.min && points <= criterion.max)) {
      this.showError(`${criterion.code} allows ${criterion.min} to ${criterion.max} points`);
      field.value = String(this.evidence(criterion.code)?.points ?? criterion.default);
      return;
    }
    this.change(criterion.code, { points: Math.round(points * 100) / 100 });
  }

  setEvidenceComment(code: string, comment: string): void {
    this.change(code, { comment });
  }

  setPmids(code: string, text: string): void {
    const pmids = parsePmids(text);
    if (!pmids) {
      this.showError('PMIDs must be numbers, separated by commas. Not stored.');
      return;
    }
    this.change(code, { pmids });
  }

  setComment(comment: string): void {
    const curation = this.curation();
    if (curation) this.storeCuration({ ...curation, comment });
  }

  openStandard(): void {
    openUrl(STANDARD).catch(error => this.showError(error));
  }

  private change(code: string, change: Partial<CnvEvidence>): void {
    const curation = this.curation();
    const evidence = curation?.evidence[code];
    if (!curation || !evidence) return;
    this.storeCuration({ ...curation, evidence: { ...curation.evidence, [code]: { ...evidence, ...change } } });
  }

  private storeCuration(curation: CnvCuration): void {
    const stamped = { ...curation, curatorOrcid: this.orcid(), date: this.today() };
    this.store({
      ...this.entry(),
      curations: this.entry().curations.map(c => c.diseaseId === stamped.diseaseId ? stamped : c)
    });
  }

  private async store(entry: CopyNumberVariant): Promise<void> {
    try {
      await this.service.updateCnv(entry);
    } catch (error: unknown) {
      this.showError(error);
    }
  }

  private orcid(): string {
    return localStorage.getItem('acmg-curator.orcid') ?? '';
  }

  private today(): string {
    return new Date().toLocaleDateString('sv-SE');
  }

  setClinvarId(clinvarId: string): void {
    this.store({ ...this.entry(), clinvarId: clinvarId || undefined });
  }

  private showError(error: unknown): void {
    this.notificationService.showError(String(error));
  }
}
