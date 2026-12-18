import { chooseFile, goToStep } from './jobs';
import { readFileSync } from 'node:fs';
import { test, expect, type Page } from '@playwright/test';

const failed = {
  state: 'failed', url: '/jobs/' + 'a'.repeat(32),
  created: '2025-01-31T12:25:00Z', expiresInMs: 200_000, warnings: {},
};

test.beforeEach(async ({ page }) => {
  await page.route('https://charts.localhost:8443/', route => route.fulfill({
    contentType: 'text/html',
    body: readFileSync('web/index.html', 'utf8').replace('{{zones}}', '<option>Europe/Berlin</option><option>UTC</option>'),
  }));
});

test('Altauftrag ohne Tonspur öffnet eine gekennzeichnete Standardauswahl ohne Datei', async ({ page }) => {
  await page.route('**/jobs', route => route.fulfill({ json: [{ ...failed, missingSoundtrack: true }] }));
  await page.goto('/');
  await page.getByLabel('Spotify-ZIP').setInputFiles({
    name: 'anderer.zip', mimeType: 'application/zip', buffer: Buffer.from('zip'),
  });
  await goToStep(page, 'Charts');
  await page.getByRole('checkbox', { name: /Linien/ }).check();
  await goToStep(page, 'Ausgabe');
  await page.getByRole('checkbox', { name: /CSV/ }).check();
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  const retry = page.getByRole('button', { name: 'Ohne Film neu erstellen' });
  await expect(retry).toBeVisible();
  await retry.click();
  const dialog = page.getByRole('dialog');
  await expect(dialog.getByRole('button', { name: 'Entwurf behalten' })).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(retry).toBeFocused();
  await goToStep(page, 'Ausgabe');
  await expect(page.getByRole('checkbox', { name: /CSV/ })).toBeChecked();
  await goToStep(page, 'Hörverlauf');
  await expect(page.getByText(/anderer.zip/).filter({ visible: true })).toBeVisible();
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  await retry.click();
  await dialog.getByRole('button', { name: 'Entwurf ersetzen' }).click();
  await expect(page.getByText(/Standardauswahl/)).toBeVisible();
  await expect(page.getByLabel('Spotify-ZIP auswählen')).toBeFocused();
  await expect(page.getByText(/anderer.zip/)).toHaveCount(0);
  await chooseFile(page, Buffer.from('zip'));
  await goToStep(page, 'Charts');
  await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(1);
  await expect(page.getByRole('checkbox', { name: /Song.*30 Tage/ })).toBeChecked();
  await goToStep(page, 'Ausgabe');
  await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(1);
  await expect(page.getByRole('checkbox', { name: /HTML/ })).toBeChecked();
});

test('Bekannte Ansichten und CSV bleiben erhalten, individuelle Regeln entfallen', async ({ page }) => {
  await page.route('**/jobs', route => route.fulfill({ json: [{
    ...failed, missingSoundtrack: true, views: ['songs-7', 'artists-lines'], outputs: ['film', 'years', 'csv'],
  }] }));
  await page.goto('/');
  await chooseFile(page, Buffer.from('zip'));
  await goToStep(page, 'Charts');
  const week = page.getByRole('checkbox', { name: /Song.*7 Tage/ });
  await week.check();
  const settings = page.getByRole('button', { name: /Anpassen.*7 Tage/ });
  await settings.click();
  await page.getByRole('spinbutton').fill('5');
  await page.getByRole('combobox', { name: 'Wertung' }).selectOption('plays');
  await page.getByRole('combobox', { name: 'Zeitzone' }).fill('UTC');
  await page.getByRole('button', { name: 'Plattformen erkennen' }).click();
  await page.getByRole('textbox', { name: /Plattformen/ }).fill('web');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await week.uncheck();
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  await page.getByRole('button', { name: 'Ohne Film neu erstellen' }).click();
  await page.getByRole('button', { name: 'Entwurf ersetzen' }).click();
  await expect(page.getByText(/zurückgesetzt/)).toBeVisible();
  await chooseFile(page, Buffer.from('zip'));
  await goToStep(page, 'Charts');
  await expect(week).toBeChecked();
  await expect(page.getByRole('checkbox', { name: /Linien/ })).toBeChecked();
  await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(2);
  await settings.click();
  await expect(page.getByRole('combobox', { name: 'Wertung' })).toHaveValue('minutes');
  await expect(page.getByRole('spinbutton')).toHaveValue('');
  await expect(page.getByRole('combobox', { name: 'Zeitzone' })).toHaveValue('Europe/Berlin');
  await page.getByRole('button', { name: 'Plattformen erkennen' }).click();
  await expect(page.getByRole('textbox', { name: /Plattformen/ })).toHaveValue('');
  await page.getByRole('button', { name: 'Übernehmen' }).click();
  await goToStep(page, 'Ausgabe');
  await expect(page.getByRole('checkbox', { name: /CSV/ })).toBeChecked();
  await expect(page.getByRole('checkbox', { checked: true })).toHaveCount(1);
});

for (const [result, reason] of [
  [{ timedOut: true }, /Zeitlimit.*weniger Ansichten/],
  [{}, /ZIP.*Wertung/],
  [{ state: 'cancelled' }, /Abgebrochen/],
] as const) {
  test('Erneute Dateiauswahl nach ' + reason, async ({ page }) => {
    const job = { ...failed, views: ['songs-30'], outputs: ['film'], ...result };
    await page.route('**/jobs', route => route.fulfill({ json: [] }));
    await page.goto('/');
    await page.route('**/jobs', route => route.fulfill({ json: [job] }));
    await page.route('**/charts?**', route => route.fulfill({ status: 202, headers: { Location: job.url } }));
    await page.getByLabel('Spotify-ZIP').setInputFiles({
      name: 'spotify.zip', mimeType: 'application/zip', buffer: Buffer.from('zip'),
    });
    await goToStep(page, 'Prüfen');
    await page.getByRole('button', { name: /Film starten/ }).click();
    const row = page.getByRole('listitem');
    await expect(row).toContainText(reason);
    await expect(row).toContainText(/ZIP erneut/);
    await expect(row.getByRole('link')).toHaveCount(0);
    const retry = 'timedOut' in result ? 'Ohne Film neu erstellen' : 'Zur Dateiauswahl';
    await row.getByRole('button', { name: retry }).press('Enter');
    if ('timedOut' in result) await expect(page.getByText(/Neuer Entwurf ohne Film mit HTML/)).toBeVisible();
    await expect(page.getByLabel('Spotify-ZIP auswählen')).toBeFocused();
    await expect(page.getByLabel('Spotify-ZIP auswählen')).toHaveValue('');
  });
}

function delayResponse() {
  let release!: () => void;
  const delayed = new Promise<void>(resolve => { release = resolve; });
  return { delayed, release };
}

async function startUpload(page: Page, extras = false) {
  const picker = page.getByLabel('Spotify-ZIP');
  await picker.setInputFiles({ name: 'musik.zip', mimeType: 'application/zip', buffer: Buffer.from('zip') });
  if (extras) {
    await goToStep(page, 'Charts');
    await page.getByRole('checkbox', { name: /Song.*7 Tage/ }).check();
    await goToStep(page, 'Ausgabe');
    await page.getByRole('checkbox', { name: /CSV/ }).check();
  }
  await goToStep(page, 'Prüfen');
  const start = page.getByRole('button', { name: /starten/ });
  await start.click();
  return { picker, start };
}

test('Zeitüberschreitung der ZIP-Prüfung erhält Datei und Auswahl', async ({ page }) => {
  await page.route('**/jobs', route => route.fulfill({ json: [] }));
  const reason = 'Die ZIP-Prüfung hat zu lange gedauert. Bitte erneut versuchen.';
  await page.route('**/charts?**', route => route.fulfill({
    status: 503, headers: { 'X-Chart-Rejected': '1' }, contentType: 'text/plain', body: reason,
  }));
  await page.goto('/');
  const { picker, start } = await startUpload(page, true);
  await expect(page.getByText(reason, { exact: true })).toBeVisible();
  await expect(picker).toHaveValue(/musik\.zip$/);
  await expect(start).toBeEnabled();
  await goToStep(page, 'Ausgabe');
  await expect(page.getByRole('checkbox', { name: /CSV/ })).toBeChecked();
  await goToStep(page, 'Charts');
  await expect(page.getByRole('checkbox', { name: /Song.*7 Tage/ })).toBeChecked();
});

test('Nach Statusausfall und Ablauf des angenommenen Auftrags ist ein neuer Upload möglich', async ({ page }) => {
  await page.route('**/jobs', route => route.fulfill({ json: [] }));
  await page.goto('/');
  await expect(page.getByText('Keine Aufträge vorhanden.')).not.toHaveAttribute('hidden');
  await page.route('**/charts?**', route => route.fulfill({ status: 202, headers: { Location: failed.url } }));
  await page.route('**/jobs', route => route.fulfill({ status: 503 }), { times: 1 });
  const { picker, start } = await startUpload(page);
  await expect(start).toBeDisabled();
  await page.getByRole('button', { name: 'Erneut prüfen' }).click();
  await expect(page.getByText(/Lade deinen Hörverlauf erneut hoch/)).toBeVisible();
  await expect(picker).toHaveValue('');
  await expect(picker).toBeVisible();
  await expect(picker).toBeEnabled();
});

for (const { source, other } of [
  { source: 'anderer Tab', other: true },
  { source: 'Altauftrag bei verspäteter erster Liste', other: false },
]) {
  test('Unterbrochener Upload behält die Datei bei neu sichtbarem Auftrag: ' + source, async ({ page }) => {
    const job = { ...failed, uploadId: other ? '20ffbb11-9291-4f61-aeb1-b186382ec401' : undefined };
    await page.route('**/jobs', route => route.fulfill({ json: [job] }));
    const { delayed, release } = delayResponse();
    await page.route('**/jobs', async route => {
      if (!other) await delayed;
      await route.fulfill({ json: other ? [] : [job] });
    }, { times: 1 });
    await page.goto('/');
    if (other) await expect(page.getByText('Keine Aufträge vorhanden.')).not.toHaveAttribute('hidden');
    await page.route('**/charts?**', route => route.abort());
    const { picker } = await startUpload(page);
    await expect(page.getByText(/Kein neuer Auftrag sichtbar/)).toBeVisible();
    await page.getByRole('link', { name: 'Meine Aufträge' }).click();
    await expect(page.getByRole('listitem')).toContainText('fehlgeschlagen');
    release();
    await goToStep(page, 'Hörverlauf');
    await expect(picker).toHaveValue(/musik\.zip$/);
    await expect(page.getByText(/Kein neuer Auftrag sichtbar/)).toBeVisible();
  });
}

test('Bei Gruppenfehlern bleibt die fokussierte Auswahl am unteren Bildschirmrand sichtbar', async ({ page }) => {
  await page.setViewportSize({ width: 640, height: 360 });
  await page.route('**/jobs', route => route.fulfill({ json: [] }));
  await page.goto('/');
  await chooseFile(page, Buffer.from('zip'));
  for (const [step, name] of [['Charts', /Song.*30 Tage/], ['Ausgabe', /Gesamtfilm/]] as const) {
    await goToStep(page, step);
    const choice = page.getByRole('checkbox', { name });
    await choice.focus();
    await choice.evaluate(input => input.scrollIntoView({ block: 'end' }));
    await page.keyboard.press('Space');
    await expect(choice).not.toBeChecked();
    await expect(choice).toBeFocused();
    await expect(choice).toBeInViewport({ ratio: 1 });
    await choice.check();
  }
});

for (const status of [502, 504]) {
  test('Gateway-Fehler ' + status + ' nach Annahme prüft den Upload vor einem neuen Start', async ({ page }) => {
    let uploadId: string;
    let posts = 0;
    await page.route('**/jobs', route => route.fulfill({ json: uploadId ? [{ ...failed, uploadId }] : [] }));
    await page.goto('/');
    await expect(page.getByText('Keine Aufträge vorhanden.')).not.toHaveAttribute('hidden');
    await page.route('**/charts?**', route => {
      posts++;
      uploadId = route.request().headers()['x-chart-upload'];
      return route.fulfill({ status, contentType: 'text/plain', body: 'Gateway error' });
    });
    const { picker } = await startUpload(page);
    await expect(page.getByText(/Neuer Auftrag sichtbar/)).toBeVisible();
    await expect(picker).toHaveValue('');
    await goToStep(page, 'Hörverlauf');
    await expect(picker).toBeEnabled();
    await chooseFile(page, Buffer.from('zip'));
    await goToStep(page, 'Prüfen');
    await expect(page.getByRole('button', { name: /starten/ })).toBeEnabled();
    expect(posts).toBe(1);
  });
}

for (const change of ['Auswahl', 'Wertung', 'Regel im offenen Dialog']) {
  test('Späte Annahme schützt die inzwischen geänderte ' + change + ' vor dem Ersetzen', async ({ page }) => {
    let uploadId: string;
    const { delayed, release } = delayResponse();
    await page.route('**/jobs', async route => {
      if (!uploadId) return route.fulfill({ json: [] });
      await delayed;
      await route.fulfill({ json: [{ ...failed, uploadId, missingSoundtrack: true }] });
    });
    await page.route('**/charts?**', route => {
      uploadId = route.request().headers()['x-chart-upload'];
      return route.abort();
    });
    await page.goto('/');
    const { picker } = await startUpload(page);
    await expect(page.getByText(/Ausgang ungeklärt/)).toBeVisible();
    await goToStep(page, 'Charts');
    const lines = page.getByRole('checkbox', { name: /Linien/ });
    const settings = page.getByRole('button', { name: /Anpassen.*30 Tage/ });
    const ranking = page.getByRole('combobox', { name: 'Wertung' });
    const platforms = page.getByRole('textbox', { name: /Plattformen/ });
    if (change === 'Regel im offenen Dialog') {
      await settings.click();
      await page.getByRole('button', { name: 'Plattformen erkennen' }).click();
      await platforms.fill('Android');
    } else if (change === 'Wertung') {
      await settings.click();
      await ranking.selectOption('plays');
      await page.getByRole('button', { name: 'Übernehmen' }).click();
    } else {
      await lines.check();
    }
    release();
    if (change === 'Regel im offenen Dialog') {
      await expect(page.getByText('Ohne Film neu erstellen')).toBeAttached();
      await expect(platforms).toHaveValue('Android');
      await expect(platforms).toBeFocused();
      await ranking.selectOption('plays');
      await page.getByRole('button', { name: 'Übernehmen' }).click();
    }
    await expect(page.getByRole('listitem').getByRole('heading')).toBeFocused();
    await page.getByRole('button', { name: 'Ohne Film neu erstellen' }).click();
    await page.getByRole('button', { name: 'Entwurf behalten' }).click();
    await goToStep(page, 'Hörverlauf');
    await expect(picker).toHaveValue('');
    await chooseFile(page, Buffer.from('zip'));
    await goToStep(page, 'Charts');
    if (change !== 'Auswahl') {
      await settings.click();
      await expect(ranking).toHaveValue('plays');
    } else {
      await expect(lines).toBeChecked();
    }
  });
}

test('Während des Uploads ist die Wiederholung ohne Film gesperrt', async ({ page }) => {
  await page.route('**/jobs', route => route.fulfill({ json: [{ ...failed, missingSoundtrack: true }] }));
  const { delayed, release } = delayResponse();
  await page.route('**/charts?**', async route => {
    await delayed;
    await route.abort();
  });
  await page.goto('/');
  await startUpload(page);
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  const retry = page.getByRole('button', { name: 'Ohne Film neu erstellen' });
  await expect(retry).toBeDisabled();
  release();
  await expect(retry).toBeEnabled();
});
