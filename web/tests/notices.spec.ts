import { test, expect } from '@playwright/test';

test('Medienhinweise bleiben bei Statusabrufen offen und verschwinden mit dem Download', async ({ page }) => {
  await page.setViewportSize({ width: 360, height: 800 });
  await page.route('https://charts.localhost:8443/', route => route.fulfill({ path: 'web/index.html' }));
  const job = {
    created: '2025-01-31T12:25:00Z', state: 'done', outputs: ['film'],
    views: ['songs-30', 'songs-7', 'artists-bars'], expiresInMs: 600_000,
  };
  const running = { ...job, url: '/jobs/c', state: 'running', expiresInMs: null };
  await page.route('**/jobs', route => route.fulfill({ json: [
    running,
    { ...job, url: '/jobs/a', warnings: {
      'songs-30': [
        { kind: 'missingCover', name: 'Nord – Schnee' },
        { kind: 'missingPreview', name: 'Nord – Schnee' },
        { kind: 'shortPreview', name: 'Ost – Flut' },
      ],
      'artists-bars': [{ kind: 'missingPortrait', name: 'Süd' }],
    } },
    { ...job, url: '/jobs/b', expiresInMs: 900_000, warnings: { 'songs-30': ['Cover fehlt · Süd – Sonne'] } },
  ] }));
  await page.clock.install();
  await page.goto('/#jobs');
  const row = page.getByRole('listitem').nth(1);
  const songs = row.getByRole('region', { name: /30 Tage/ });
  await expect(songs).toContainText('3 Hinweise');
  await expect(songs).toContainText('Ersatzgrafik');
  await expect(songs).toContainText('stille Musikeinsätze');
  await expect(songs.getByText(/Schnee/).first()).toBeHidden();
  await expect(row.getByRole('region', { name: /7 Tage/ })).toHaveCount(0);
  await expect(row.getByRole('region', { name: /Balken/ })).toContainText('Porträt fehlt · Süd');
  await row.getByRole('link').focus();
  await page.keyboard.press('Tab');
  const toggle = songs.getByText('Alle Hinweise anzeigen');
  await expect(toggle).toBeFocused();
  await page.keyboard.press('Enter');
  for (let i = 0; i < 3; i++) {
    const refresh = page.waitForResponse('**/jobs');
    await page.clock.fastForward(5000);
    await (await refresh).finished();
    await expect(toggle).toBeFocused();
    await expect(songs.getByText(/Cover fehlt/)).toBeVisible();
    await expect(songs.getByRole('group').getByRole('paragraph')).toHaveText([
      'Cover fehlt · Nord – Schnee. Der Film zeigt eine Ersatzgrafik.',
      'Hörprobe fehlt · Nord – Schnee. Der gesamte Musikeinsatz bleibt still.',
      'Hörprobe zu kurz · Ost – Flut. Der gesamte Musikeinsatz bleibt still.',
    ]);
  }
  await expect(row).not.toContainText('Sonne');
  await page.route('**/jobs', route => route.fulfill({ json: [running] }));
  await page.clock.fastForward(600_000);
  await expect(row.getByRole('region')).toHaveCount(0);
  await expect(row.getByRole('heading')).toBeFocused();
});

test('Ältere Aufträge zeigen Textmeldungen und unbekannte Ansichten mit ihrem Schlüssel', async ({ page }) => {
  await page.route('https://charts.localhost:8443/', route => route.fulfill({ path: 'web/index.html' }));
  await page.route('**/jobs', route => route.fulfill({ json: [{
    url: '/jobs/legacy', created: '2025-01-31T12:25:00Z', state: 'done', outputs: ['film'],
    views: ['songs-14'], expiresInMs: 600_000,
    warnings: { 'songs-14': ['Cover fehlt · Nord – Schnee', 'Hörprobe zu kurz · Ost – Flut'] },
  }] }));
  await page.goto('/#jobs');
  const row = page.getByRole('listitem');
  await expect(row.getByRole('heading')).toHaveText('songs-14 · MP4-Gesamtfilm');
  const notes = row.getByRole('region', { name: /songs-14/ });
  await expect(notes.getByRole('paragraph')).toHaveText([
    'Cover fehlt · Nord – Schnee. Der Film zeigt eine Ersatzgrafik.',
    'Hörprobe zu kurz · Ost – Flut. Der gesamte Musikeinsatz bleibt still.',
  ]);
});
