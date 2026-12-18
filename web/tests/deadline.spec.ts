import { readFileSync } from 'node:fs';
import { test, expect } from '@playwright/test';
import { chooseFile, goToStep } from './jobs';

test.use({ timezoneId: 'Europe/Berlin' });

const result = {
  url: '/jobs/' + 'a'.repeat(32), created: '2025-01-31T12:25:00Z',
  views: ['songs-30'], outputs: ['csv'], state: 'done', warnings: {},
};

test.beforeEach(async ({ page }) => {
  const body = readFileSync('web/index.html', 'utf8').replace('{{zones}}', '<option value="Europe/Berlin">');
  await page.route('https://charts.localhost:8443/', route => route.fulfill({ body, contentType: 'text/html' }));
});

test('Die Löschung richtet sich nach dem Abschluss um 13:42, nicht nach der Annahme um 13:25', async ({ page }) => {
  await page.clock.setFixedTime(new Date('2025-01-31T13:04:00Z'));
  await page.route('**/jobs', route => route.fulfill({ json: [{ ...result, expiresInMs: 2_280_000 }] }));
  await page.goto('/#jobs');
  const row = page.getByRole('listitem');
  await expect(row).toContainText('13:25');
  await expect(row).toContainText('Löschung um 14:42 Uhr · noch 38 Minuten');
  await expect(row.getByRole('status')).toHaveText('Fertig');
  await expect(row.getByRole('link')).toBeInViewport();
  await expect(page.getByRole('banner').getByRole('link', { name: /Zum Entwurf/ })).toBeVisible();
});

test('Am Abend ist das Löschdatum sichtbar, bei Ablauf entfällt der Link auch offline', async ({ page }) => {
  await page.clock.install({ time: new Date('2025-01-31T22:29:00Z') });
  await page.clock.pauseAt(new Date('2025-01-31T22:30:00Z'));
  await page.route('**/jobs', route => route.fulfill({ json: [{ ...result, expiresInMs: 3_600_000 }] }), { times: 1 });
  await page.goto('/#jobs');
  const row = page.getByRole('listitem');
  await expect(row).toContainText('Löschung am 1.2.2025 um 00:30 Uhr · noch 60 Minuten');
  await page.route('**/jobs', route => route.fulfill({ status: 503 }));
  const link = row.getByRole('link');
  await link.focus();
  await page.clock.fastForward(3_599_000);
  await expect(row).toContainText('noch weniger als eine Minute');
  await expect(link).toBeFocused();
  await page.clock.fastForward(1000);
  await expect(link).toHaveCount(0);
  await expect(row.getByRole('heading')).toBeFocused();
  await expect(row).toContainText('Lade deinen Hörverlauf erneut hoch');
  await expect(row).not.toContainText(/Song-Top-10|CSV|Angenommen am/);
  await row.getByRole('button', { name: 'Zur Dateiauswahl' }).press('Enter');
  await expect(page.getByLabel('Spotify-ZIP auswählen')).toBeFocused();
});

test('Beim Abschluss bleibt der Fokus beim vorher aktiven Auftrag', async ({ page }) => {
  let running = true;
  await page.route('**/jobs', route => route.fulfill({ json: [
    running ? { ...result, state: 'running' } : { ...result, expiresInMs: 600_000 },
  ] }));
  await page.goto('/');
  await chooseFile(page, Buffer.from('zip'));
  await goToStep(page, 'Prüfen');
  const link = page.getByRole('link', { name: 'Status des aktiven Auftrags' });
  await link.focus();
  running = false;
  await expect(link).toBeHidden();
  await expect(page.getByRole('listitem').getByRole('heading')).toBeFocused();
});

test('Nach langer Abwesenheit wechselt der Fokus vom Abbruch zum Ablaufhinweis', async ({ page }) => {
  let running = true;
  await page.route('**/jobs', route => route.fulfill({ json: running ? [{ ...result, state: 'running' }] : [] }));
  await page.goto('/#jobs');
  const cancel = page.getByRole('button', { name: 'Auftrag abbrechen' });
  await cancel.focus();
  running = false;
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(cancel).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Auftrag abgelaufen' })).toBeFocused();
  await expect(page.getByRole('listitem')).toContainText('Lade deinen Hörverlauf erneut hoch');
});

test('Aktive Aufträge stehen vor den Downloads mit der kürzesten Restdauer', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 });
  await page.route('**/jobs', route => route.fulfill({ json: [
    { ...result, expiresInMs: 3_600_000 },
    { ...result, url: '/jobs/b', expiresInMs: 600_000, views: ['songs-7'] },
    { ...result, url: '/jobs/c', state: 'saving', expiresInMs: 3_500_000, outputs: ['html'] },
  ] }));
  await page.goto('/#jobs');
  const rows = page.getByRole('listitem');
  await expect(rows.getByRole('heading')).toHaveText([/30 Tage.*HTML/, /7 Tage.*CSV/, /30 Tage.*CSV/]);
  await expect(rows.first()).toBeInViewport();
  await expect(rows.first().getByRole('progressbar')).toBeVisible();
  await expect(rows.first().getByRole('progressbar')).not.toHaveAttribute('value');
  await expect(rows.first().getByRole('link')).toHaveCount(0);
});

test('Nach Abbruch führt der Weg vom Entwurf zum Auftrag', async ({ page }) => {
  await page.route('**/jobs', route => route.fulfill({ json: [{ ...result, state: 'cancelled', expiresInMs: 200_000 }] }));
  await page.goto('/');
  const hint = page.getByRole('link', { name: 'Meine Aufträge' });
  await expect(hint).toBeInViewport();
  await expect(page.getByLabel('Spotify-ZIP')).toBeInViewport();
  await hint.click();
  await expect(page.getByText('Abgebrochen', { exact: true })).toBeInViewport();
});

test('Eine späte Antwort unterbricht die Eingabe nicht', async ({ page }) => {
  let release!: () => void;
  const pending = new Promise<void>(resolve => { release = resolve; });
  await page.route('**/jobs', async route => {
    await pending;
    await route.fulfill({ json: [{ ...result, expiresInMs: 600_000 }] });
  });
  await page.goto('/');
  const picker = page.getByLabel('Spotify-ZIP');
  await picker.focus();
  const response = page.waitForResponse('**/jobs');
  release();
  await (await response).finished();
  await expect(picker).toBeFocused();
  await expect(picker).toBeInViewport();
  await expect(page.getByRole('link', { name: 'ZIP herunterladen' })).not.toBeInViewport();
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  await expect(page.getByText(/Entpacke die ZIP/)).toContainText(/Ordner.*privat/);
});

test('Fehler und Abbruch verlieren bei Statusausfall ihre Angaben und Aktionen zum Ablauf', async ({ page }) => {
  await page.clock.install({ time: new Date('2025-01-31T12:29:00Z') });
  await page.clock.pauseAt(new Date('2025-01-31T12:30:00Z'));
  await page.route('**/jobs', route => route.fulfill({ status: 503 }));
  await page.route('**/jobs', route => route.fulfill({ json: [
    { ...result, state: 'failed', missingSoundtrack: true, expiresInMs: 1000 },
    { ...result, url: '/jobs/b', state: 'cancelled', expiresInMs: 2000 },
  ] }), { times: 1 });
  await page.goto('/#jobs');
  const rows = page.getByRole('listitem');
  const retry = page.getByRole('button', { name: 'Ohne Film neu erstellen' });
  await retry.focus();
  await page.clock.fastForward(1000);
  await expect(retry).toHaveCount(0);
  await expect(rows.first().getByRole('heading')).toBeFocused();
  await expect(rows.last()).toContainText('Abgebrochen');
  await page.clock.fastForward(1000);
  await expect(rows.getByRole('heading')).toHaveText(['Auftrag abgelaufen', 'Auftrag abgelaufen']);
  await expect(page.getByRole('list')).not.toContainText(/CSV|Angenommen am/);
});

test('Bei vorzeitig gemeldetem Ablauf wechselt der Fokus vom erneuten Start zur Überschrift', async ({ page }) => {
  await page.route('**/jobs', route => route.fulfill({ json: [] }));
  await page.route('**/jobs', route => route.fulfill({ json: [
    { ...result, state: 'failed', missingSoundtrack: true, expiresInMs: 60_000 },
  ] }), { times: 1 });
  await page.goto('/#jobs');
  const retry = page.getByRole('button', { name: 'Ohne Film neu erstellen' });
  await retry.focus();
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(retry).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Auftrag abgelaufen' })).toBeFocused();
});
