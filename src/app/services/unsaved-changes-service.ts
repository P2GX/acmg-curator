import { Injectable, signal } from '@angular/core';

@Injectable({ providedIn: 'root' })
export class UnsavedChangesService {
  private readonly dirty = signal(false);
  readonly hasUnsavedChanges = this.dirty.asReadonly();

  markDirty(): void {
    this.dirty.set(true);
  }

  markSaved(): void {
    this.dirty.set(false);
  }
}