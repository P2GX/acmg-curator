import { Component, inject, input, output } from '@angular/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import { NotificationService } from 'ng-hpo-uikit';
import { parseClinvarId } from './clinvar-id';

/** The ClinVar variation ID of a variant that the app does not look up itself. */
@Component({
  selector: 'app-clinvar-id',
  standalone: true,
  template: `
    <label>ClinVar variation ID (optional)
      <input #field autocomplete="off" placeholder="e.g. 12345 or VCV000012345"
        [value]="value()" (change)="store(field)" />
    </label>
    @if (value()) {
      <button type="button" (click)="open()">Open in ClinVar</button>
    }
  `,
  styles: `
    :host { display: flex; flex-wrap: wrap; align-items: center; gap: 0.5rem; margin: 0.5rem 0; font-size: 0.875rem; }
    label { display: flex; align-items: center; gap: 0.5rem; }
    input { width: 16rem; padding: 0.35rem 0.6rem; border: 1px solid #d1d5db; border-radius: 0.375rem; font: inherit; }
    button { border: none; background: none; padding: 0; color: #2563eb; font: inherit; cursor: pointer; }
  `
})
export class ClinvarIdComponent {
  private notificationService = inject(NotificationService);

  readonly value = input('');
  readonly changed = output<string>();

  store(field: HTMLInputElement): void {
    const id = parseClinvarId(field.value);
    if (id === null) {
      this.notificationService.showError('Enter a ClinVar variation ID, a VCV accession or a ClinVar link. Not stored.');
      field.value = this.value();
      return;
    }
    field.value = id;
    this.changed.emit(id);
  }

  open(): void {
    openUrl(`https://www.ncbi.nlm.nih.gov/clinvar/variation/${this.value()}/`)
      .catch(error => this.notificationService.showError(String(error)));
  }
}
