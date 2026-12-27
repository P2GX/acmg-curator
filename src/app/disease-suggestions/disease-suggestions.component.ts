import { Component, inject } from '@angular/core';
import { CurationService } from '../services/curation-service';

/** The lists behind the Disease ID and Disease name fields. */
@Component({
  selector: 'app-disease-suggestions',
  standalone: true,
  template: `
    <datalist id="known-disease-ids">
      @for (known of service.knownDiseases(); track known.id) {
        <option [value]="known.id">{{ known.label }}</option>
      }
    </datalist>
    <datalist id="known-disease-names">
      @for (known of service.knownDiseases(); track known.id) {
        <option [value]="known.label">{{ known.id }}</option>
      }
    </datalist>
  `
})
export class DiseaseSuggestionsComponent {
  readonly service = inject(CurationService);
}
