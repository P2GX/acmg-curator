import { Component, inject, signal } from '@angular/core';
import { MatDialog } from '@angular/material/dialog';
import { MatIcon } from '@angular/material/icon';
import { openUrl } from '@tauri-apps/plugin-opener';
import { NotificationService, OrcidDialogComponent } from 'ng-hpo-uikit';
import { VariantEntryComponent } from '../variant-entry/variant-entry.component';

const ORCID_KEY = 'acmg-curator.orcid';

@Component({
  selector: 'app-home',
  standalone: true,
  imports: [MatIcon, VariantEntryComponent],
  templateUrl: './home.component.html',
  styleUrl: './home.component.scss'
})
export class HomeComponent {
  private dialog = inject(MatDialog);
  private notificationService = inject(NotificationService);

  biocuratorOrcid = signal(localStorage.getItem(ORCID_KEY) ?? '');

  setBiocuratorOrcid(): void {
    const dialogRef = this.dialog.open(OrcidDialogComponent, {
      width: '500px',
      disableClose: true,
      data: { currentOrcid: this.biocuratorOrcid() }
    });

    // open the ORCID website in the system browser
    dialogRef.componentInstance.externalLinkClicked.subscribe((url: string) => {
      openUrl(url);
    });

    dialogRef.afterClosed().subscribe((result: string | undefined) => {
      if (!result) {
        return; // cancelled: keep the current ORCID
      }
      this.biocuratorOrcid.set(result);
      localStorage.setItem(ORCID_KEY, result);
      this.notificationService.showSuccess(`Set curator ORCID to ${result}.`);
    });
  }
}
