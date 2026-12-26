import { Component, inject, OnInit, signal } from '@angular/core';
import { getVersion } from '@tauri-apps/api/app';
import { FooterComponent } from 'ng-hpo-uikit';
import { RouterOutlet } from '@angular/router';
import { openUrl } from '@tauri-apps/plugin-opener';
import { isTauri } from '@tauri-apps/api/core';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { ask } from '@tauri-apps/plugin-dialog';
import { UnsavedChangesService } from './services/unsaved-changes-service';


@Component({
  selector: 'app-root',
  standalone: true,
  templateUrl: './app.component.html',
  styleUrls: ['./app.component.css', '../styles.scss'],
  imports: [
    FooterComponent,
    RouterOutlet,

]
})
export class AppComponent implements OnInit {
  private unsavedChanges = inject(UnsavedChangesService);
  readonly appVersion = signal('');

  async ngOnInit(): Promise<void> {
    if (!isTauri()) return;
    this.appVersion.set(await getVersion());
    await getCurrentWindow().onCloseRequested(async (event) => {
      if (!this.unsavedChanges.hasUnsavedChanges()) {
        return;
      }
      const quit = await ask("Unsaved changes!: Quit anyway?", {
          title: 'Unsaved changes',
          kind: 'warning',
          okLabel: 'Quit',
          cancelLabel: 'Keep editing'
      });
      if (!quit) {
        event?.preventDefault();
      }
    })
  }


  handleHelpNavigation() {
    this.handleExternalNavigation("https://github.com/P2GX/acmg-curator");
  }


  private async handleExternalNavigation(url: string): Promise<void> {
    try {
      await openUrl(url);
    } catch (error) {
      console.warn('Tauri environment missing, falling back to standard web navigation.', error);
      window.open(url, '_blank', 'noopener,noreferrer');
    }
  }
}
