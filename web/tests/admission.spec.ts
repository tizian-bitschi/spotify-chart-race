import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { test } from './jobs';
import { login } from './login';

const file = {
  name: 'musik.zip', mimeType: 'application/zip',
  buffer: historyZip([wiedergabe('2024-01-01', 'West', 'Welle')]),
};

for (const action of ['Doppelklick', 'Enter']) {
  test(action + ' startet nur einen Auftrag und öffnet ihn erst nach der Annahme', async ({ page }) => {
    await login(page, 'anna');
    const order = page.getByRole('region', { name: 'Zusammenfassung' });
    await expect(order).toContainText('ein wartender oder laufender Auftrag');
    await expect(order).toContainText('fünf angenommene Aufträge in 60 Minuten');
    await page.getByLabel('Spotify-ZIP').setInputFiles(file);
    await page.getByLabel(/CSV/).check();
    await page.getByLabel(/Gesamtfilm/).uncheck();
    await expect(page.getByText('Keine Aufträge vorhanden.')).toBeVisible();
    let posts = 0;
    let release!: () => void;
    const pending = new Promise<void>(resolve => { release = resolve; });
    await page.route('**/charts?*', async route => {
      posts++;
      await pending;
      await route.continue();
    });
    const start = order.getByRole('button', { name: /starten/ });
    const accepted = page.waitForResponse('**/charts?*');
    if (action === 'Doppelklick') await start.dblclick();
    else await start.press('Enter');
    await expect(order.getByRole('status')).toContainText('Lass die Seite geöffnet', { timeout: 400 });
    await expect(start).toBeDisabled();
    await expect(page.getByRole('listitem')).toHaveCount(0);
    let showJobs!: () => void;
    const delayed = new Promise<void>(resolve => { showJobs = resolve; });
    await page.route('**/jobs', async route => {
      await delayed;
      await route.continue();
    });
    release();
    const response = await accepted;
    expect(response.status()).toBe(202);
    await expect(page.getByText(/musik.zip/)).toHaveCount(0);
    await page.getByLabel('Spotify-ZIP').setInputFiles(file);
    await expect(start).toBeDisabled();
    await page.locator('form').evaluate(form => (form as HTMLFormElement).requestSubmit());
    showJobs();
    await expect(page.getByRole('listitem')).toHaveCount(1);
    const heading = page.getByRole('heading', { name: /Song.*30 Tage.*CSV/ });
    await expect(heading).toBeFocused();
    await expect(start).toBeEnabled();
    await expect(page).toHaveURL(new RegExp('#' + response.headers().location + '$'));
    await expect(page.getByText(/Du kannst die Seite schließen/)).toBeVisible();
    expect(posts).toBe(1);
  });
}

for (const interruption of ['vor Annahme', 'nach Annahme', 'mit Statusausfall']) {
  test('Unterbrechung ' + interruption + ' prüft die Liste ohne zweiten Upload', async ({ page }) => {
    await login(page, 'anna');
    await expect(page.getByText('Keine Aufträge vorhanden.')).toBeVisible();
    await page.getByLabel('Spotify-ZIP').setInputFiles(file);
    await page.getByLabel(/CSV/).check();
    await page.getByLabel(/Gesamtfilm/).uncheck();
    let posts = 0;
    let offline = interruption === 'mit Statusausfall';
    const arrived = interruption === 'nach Annahme';
    await page.route('**/jobs', route => offline ? route.abort() : route.continue());
    if (arrived) {
      // Der Server nimmt den Auftrag an, der Browser verliert die Antwort.
      await page.evaluate(() => {
        const send = window.fetch;
        window.fetch = async (...args) => {
          const response = await send(...args);
          if (response.status === 202) throw new TypeError('Verbindung unterbrochen');
          return response;
        };
      });
    }
    await page.route('**/charts?*', route => {
      posts++;
      return arrived ? route.continue() : route.abort();
    });
    const check = page.waitForRequest('**/jobs', { timeout: 5000 });
    const start = page.getByRole('button', { name: /starten/ });
    await start.click();
    await check;
    if (offline) {
      await expect(page.getByText(/Ausgang ungeklärt/)).toBeVisible();
      await expect(start).toBeDisabled();
      await page.getByRole('checkbox', { name: /Song.*7 Tage/ }).check();
      await expect(start).toBeDisabled();
      offline = false;
      await page.getByRole('button', { name: 'Erneut prüfen' }).click();
      await expect(page.getByRole('checkbox', { name: /Song.*7 Tage/ })).toBeChecked();
    }
    await expect(page.getByText(arrived ? /Neuer Auftrag sichtbar/ : /Kein neuer Auftrag sichtbar/)).toBeVisible();
    await expect(page.getByRole('listitem')).toHaveCount(arrived ? 1 : 0);
    if (arrived) await expect(page.getByRole('listitem')).toContainText('Fertig');
    await expect(start).toBeEnabled();
    if (arrived) await expect(page.getByLabel('Spotify-ZIP auswählen')).toHaveValue('');
    else await expect(page.getByText(/musik.zip/)).toBeVisible();
    expect(posts).toBe(1);
  });
}

for (const state of ['failed', 'cancelled']) {
  test('Verlorene Antwort und ' + state + ' entfernen nur die hochgeladene Datei', async ({ page }) => {
    await login(page, 'anna');
    await expect(page.getByText('Keine Aufträge vorhanden.')).toBeVisible();
    const picker = page.getByLabel('Spotify-ZIP');
    await picker.setInputFiles(file);
    let uploadId: string;
    await page.route('**/charts?*', route => {
      uploadId = route.request().headers()['x-chart-upload'];
      return route.abort();
    });
    let release!: () => void;
    const pending = new Promise<void>(resolve => { release = resolve; });
    await page.route('**/jobs', async route => {
      await pending;
      await route.fulfill({ json: [{ url: '/jobs/test', uploadId, state, created: new Date().toISOString() }] });
    });
    await page.getByRole('button', { name: /starten/ }).click();
    await expect(page.getByText(/Ausgang ungeklärt/)).toBeVisible();
    if (state === 'cancelled') await picker.setInputFiles({ ...file, name: 'neu.zip' });
    release();
    await expect(page.getByText(/Neuer Auftrag sichtbar/)).toBeVisible();
    await expect(page.getByRole('listitem')).toContainText(/ZIP erneut/);
    if (state === 'cancelled') await expect(picker).toHaveValue(/neu\.zip$/);
    else await expect(picker).toHaveValue('');
  });
}

test('Bei zwei laufenden Uploads bleiben Datei und Auswahl für den nächsten Start erhalten', async ({ page }) => {
  await login(page, 'anna');
  await page.getByLabel('Spotify-ZIP').setInputFiles(file);
  await page.getByLabel(/CSV/).check();
  await page.getByLabel(/Gesamtfilm/).uncheck();
  await page.route('**/charts?*', route => route.fulfill({
    status: 429, contentType: 'text/plain', body: 'Es laufen bereits zwei Uploads. Versuche es gleich noch einmal.',
  }), { times: 1 });
  const start = page.getByRole('button', { name: /starten/ });
  await start.click();
  await expect(page.getByText(/Es laufen bereits zwei Uploads/)).toBeVisible();
  await expect(page.getByLabel(/CSV/)).toBeChecked();
  await expect(page.getByText(/musik.zip/)).toBeVisible();
  await start.click();
  await expect(page.getByRole('listitem')).toContainText('Fertig');
  await expect(page.getByRole('listitem')).toContainText('CSV');
});
