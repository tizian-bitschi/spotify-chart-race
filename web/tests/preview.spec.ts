import type { Page } from '@playwright/test';
import { zipSync } from 'fflate';
import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { download, submit, submitData, test } from './jobs';
import { login } from './login';

for (const width of [1366, 360]) {
  test(width + ' · Tagesstand vor der Dateiwahl per Tastatur steuern', async ({ page }) => {
    await page.setViewportSize({ width, height: 900 });
    await login(page, 'anna');
    const example = page.getByRole('region', { name: /Erfundenes Beispiel/ });
    const slider = example.getByRole('slider', { name: 'Tag im Januar' });
    await expect(slider).toHaveValue('24', { timeout: 1000 });
    await expect(example.getByRole('listitem')).toHaveText([
      '1 Schnee 467 Min.', '2 Echo 420 Min.', '3 Komet 392 Min.', '4 Tau 312 Min.', '5 Flut 311 Min.',
    ]);
    const button = example.getByRole('button', { name: 'Abspielen' });
    await page.clock.install({ time: new Date('2026-01-01T10:00:00Z') });
    await page.clock.pauseAt(new Date('2026-01-01T10:00:10Z'));
    await button.press('Enter');
    const pause = example.getByRole('button', { name: 'Pause' });
    await expect(pause).toBeVisible({ timeout: 500 });
    await page.clock.runFor(680);
    await expect(example).toContainText('25. Januar');
    await expect(example.getByRole('listitem').last()).toHaveText('5 Tau 320 Min.');
    await pause.press('Space');
    await page.clock.runFor(1400);
    await expect(slider).toHaveValue('25');
    await slider.press('ArrowLeft');
    await expect(example.getByRole('listitem').last()).toHaveText('5 Flut 311 Min.');
    await slider.press('Home');
    await expect(slider).toHaveValue('1');
    await slider.press('End');
    await expect(slider).toHaveValue('31');
    await button.press('Space');
    await expect(slider).toHaveValue('1');
    await slider.press('End');
    await expect(button).toBeVisible();
    if (width === 360) {
      await page.getByRole('button', { name: /Zurück zur Auswahl/ }).press('Enter');
      await expect(page.getByRole('heading', { name: 'Dein Hörverlauf' })).toBeFocused();
    }
    await chooseZip(page);
    await expect(page.getByRole('checkbox', { checked: true })).toHaveAccessibleName(/Song.*30 Tage/);
    await expect(slider).toHaveValue('31');
  });
}

async function chooseZip(page: Page) {
  await page.getByLabel('Spotify-ZIP').setInputFiles({
    name: 'musik.zip', mimeType: 'application/zip',
    buffer: Buffer.from(zipSync({ 'Streaming_History_Audio_0.json': Buffer.from('[]') })),
  });
  await page.getByRole('button', { name: 'Charts', exact: true }).press('Enter');
}

async function openCharts(page: Page) {
  await login(page, 'anna');
  await chooseZip(page);
  const example = page.getByRole('region', { name: /Erfundenes Beispiel/ });
  await example.getByRole('slider').press('End');
  return example;
}

for (const width of [1280, 320]) {
  test(width + ' · Beispiel per Tastatur vergleichen, ohne die Auswahl zu ändern', async ({ page }) => {
    await page.setViewportSize({ width, height: 720 });
    await page.emulateMedia({ reducedMotion: 'reduce' });
    const example = await openCharts(page);
    const rows = example.getByRole('listitem');
    await expect(rows).toHaveText([
      '1 Echo 560 Min.', '2 Komet 508 Min.', '3 Schnee 503 Min.', '4 Flut 471 Min.', '5 Tau 376 Min.',
    ]);
    await page.getByRole('button', { name: /Beispiel ansehen.*Song.*7 Tage/ }).press('Enter');
    await expect(example).toBeVisible({ timeout: 400 });
    await expect(example.getByRole('heading', { name: 'Songs · 7 Tage' })).toBeFocused();
    await expect(example).toContainText('Filter und Minutenlimits gelten erst für deine Datei.');
    await expect(example).toContainText('31. Januar');
    await expect(rows).toHaveText([
      '1 Flut 168 Min.', '2 Echo 164 Min.', '3 Komet 132 Min.', '4 Tau 84 Min.', '5 Mond 56 Min.',
    ]);
    await expect(page.getByRole('group', { name: 'Ansichten' }).getByRole('checkbox', { checked: true }))
      .toHaveAccessibleName(/Song.*30 Tage/);
    await example.getByRole('slider').press('ArrowLeft');
    expect(await example.evaluate(el => el.getAnimations({ subtree: true }).length)).toBe(0);
    await example.getByRole('slider').press('End');
    if (width === 320) {
      const next = page.getByRole('button', { name: 'Weiter zur Ausgabe', exact: false });
      expect((await example.boundingBox())!.y).toBeGreaterThan((await next.boundingBox())!.y);
      expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(width);
    }
    await page.getByRole('button', { name: /Anpassen.*Song.*30 Tage/ }).click();
    await page.getByRole('combobox', { name: 'Wertung' }).selectOption('plays');
    await page.getByRole('button', { name: 'Übernehmen' }).click();
    await expect(example.getByRole('heading')).toHaveText('Songs · 30 Tage');
    await expect(rows.first()).toHaveText('1 Echo 140 Wiedergaben');
  });
}

test('Artists summieren ihre Songs im Wertungsfenster und über den gesamten Hörverlauf', async ({ page }) => {
  await page.setViewportSize({ width: 320, height: 800 });
  const example = await openCharts(page);
  await page.getByRole('button', { name: /Beispiel ansehen.*Artist-Top/ }).click();
  const rows = example.getByRole('listitem');
  await expect(rows).toHaveText([
    '1 West 847 Min.', '2 Nord 560 Min.', '3 Süd 508 Min.', '4 Ost 503 Min.', '5 Mitte 232 Min.',
  ]);
  await page.getByRole('checkbox', { name: /Balken/ }).press('Space');
  await expect(rows).toHaveText([
    '1 West 875 Min.', '2 Nord 584 Min.', '3 Süd 524 Min.', '4 Ost 515 Min.', '5 Mitte 236 Min.',
  ]);
  await expect(example).toContainText('Tau 396 + Flut 479');
  await page.getByRole('button', { name: /Beispiel ansehen.*Linien/ }).press('Enter');
  const chart = example.getByRole('img');
  await expect(chart).toHaveAccessibleName(/1\. West.*28, 48, .*875 Minuten.*2\. Nord.*24, 44, .*584 Minuten/);
  await expect(rows.first()).toHaveText('1 West 875 Min.');
  await expect(rows.nth(1)).toHaveText('2 Nord 584 Min.');
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBe(320);
});

test('Nur gewählte Beispiele wechseln und als Song- und Artist-Charts herunterladen', async ({ page }) => {
  const example = await openCharts(page);
  const switcher = example.getByRole('combobox', { name: 'Beispiel wechseln' });
  await expect(switcher).toBeHidden();
  await page.getByRole('checkbox', { name: /Linien/ }).check();
  await expect(switcher.getByRole('option')).toHaveText(['Songs · 30 Tage', 'Artists · Linien'], { timeout: 400 });
  await switcher.selectOption({ label: 'Songs · 30 Tage' });
  await expect(example.getByRole('heading')).toHaveText('Songs · 30 Tage');
  await switcher.selectOption({ label: 'Artists · Linien' });
  await expect(example.getByRole('img')).toBeVisible();
  await expect(example.getByRole('slider')).toHaveValue('31');
  await page.getByRole('button', { name: /Beispiel ansehen.*Song.*7 Tage/ }).click();
  const files = await download(page, await submitData(page, historyZip([wiedergabe('2024-01-01', 'West', 'Welle')])));
  expect(Object.keys(files)).toEqual([
    'songs-30/Songs.html', 'songs-30/winners.csv',
    'artists-lines/All-Time-Artists-Lines.html', 'artists-lines/Top-30.csv',
  ]);
});

test('Linien ansehen, auswählen und per Tastatur wieder entfernen', async ({ page }) => {
  const example = await openCharts(page);
  const lines = page.getByRole('checkbox', { name: /Linien/ });
  await page.getByRole('button', { name: /Beispiel ansehen.*Linien/ }).press('Enter');
  await expect(example).toContainText('Nicht ausgewählt', { timeout: 400 });
  await expect(lines).not.toBeChecked();
  await lines.press('Space');
  await expect(lines).toBeFocused();
  await expect(example).not.toContainText('Nicht ausgewählt');
  await expect(example.getByRole('img')).toBeVisible();
  await lines.press('Space');
  await expect(example.getByRole('heading')).toHaveText('Songs · 30 Tage');
  await expect(example.getByRole('slider')).toHaveValue('31');
  await page.getByRole('checkbox', { name: /Song.*30 Tage/ }).press('Space');
  await expect(example.getByRole('slider')).toBeHidden();
  await expect(example).toContainText('Keine Ansicht ausgewählt');
  await expect(page.getByText('Wähle mindestens eine Ansicht.')).toBeVisible();
  const next = page.getByRole('button', { name: /Weiter zur Ausgabe/ });
  await expect(next).toBeDisabled();
  await lines.press('Space');
  await expect(example.getByRole('slider')).toHaveValue('31');
  for (let i = 0; i < 6 && !(await next.evaluate(el => el.matches(':focus'))); i++) await page.keyboard.press('Tab');
  await expect(next).toBeFocused();
});

test('Wiederholung eines Song-Auftrags entfernt die Linien aus dem Beispielmenü', async ({ page }) => {
  await login(page, 'anna');
  await submit(page, historyZip([
    wiedergabe('2024-01-01', 'Nord', 'Schnee', 60_000, 'n'.repeat(22)),
    wiedergabe('2024-01-03', 'Nord', 'Schnee', 60_000, 'n'.repeat(22)),
  ]));
  const retry = page.getByRole('button', { name: 'Ohne Film neu erstellen' });
  await expect(retry).toBeVisible({ timeout: 30_000 });
  await page.getByRole('link', { name: /Zurück zum Entwurf/ }).click();
  await chooseZip(page);
  await page.getByRole('checkbox', { name: /Linien/ }).check();
  const switcher = page.getByRole('combobox', { name: 'Beispiel wechseln' });
  await expect(switcher).toBeVisible();
  await page.getByRole('link', { name: 'Meine Aufträge', exact: true }).click();
  await retry.click();
  await page.getByRole('button', { name: 'Entwurf ersetzen' }).click();
  await expect(page.getByRole('heading', { name: 'Songs · 30 Tage' })).toBeVisible();
  await expect(switcher).toBeHidden({ timeout: 400 });
});
