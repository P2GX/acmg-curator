import { Component, input, output } from '@angular/core';

/** Whether a curation is complete, and whether the curator rejects it. */
@Component({
  selector: 'app-curation-status',
  standalone: true,
  template: `
    <label class="finished">
      <input #finished type="checkbox" [checked]="value().finished ?? false"
        (change)="changed.emit({ finished: finished.checked })" />
      Curation finished
    </label>
    <label class="rejection">Reason for rejecting (leave empty unless you reject it)
      <input #rejection [value]="value().rejection ?? ''" (input)="changed.emit({ rejection: rejection.value })" />
    </label>
  `,
  styles: `
    :host {
      display: block;
      margin: 0.75rem 0;
      padding: 0.75rem 1rem;
      border: 1px solid #e5e7eb;
      border-radius: 0.5rem;
      font-size: 0.875rem;
    }
    .finished {
      display: flex;
      align-items: center;
      gap: 0.5rem;
      margin-bottom: 0.5rem;
      font-weight: 600;
    }
    .rejection {
      display: flex;
      flex-direction: column;
      gap: 0.25rem;
      color: #4b5563;
    }
    .rejection input {
      padding: 0.4rem 0.6rem;
      border: 1px solid #d1d5db;
      border-radius: 0.375rem;
      font: inherit;
    }
  `
})
export class CurationStatusComponent {
  readonly value = input.required<{ finished?: boolean; rejection?: string }>();
  readonly changed = output<{ finished?: boolean; rejection?: string }>();
}
