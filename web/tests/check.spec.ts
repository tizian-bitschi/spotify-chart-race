import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { chooseFile, download, goToStep, test } from './jobs';
import { login } from './login';

test('Vor dem Upload eine Ansicht korrigieren und beide CSV-Ordner prüfen', async ({ page }) => {
  await login(page, 'anna');
  const posts: string[] = [];
  page.on('request', request => { if (request.method() === 'POST') posts.push(request.url()); });
  await chooseFile(page, historyZip([
    wiedergabe('2024-01-01', 'West', 'Welle', 720000),
    wiedergabe('2024-01-01', 'Ost', 'Flut', 240000),
    wiedergabe('2024-01-01', 'Ost', 'Flut', 240000),
  ]));
  await goToStep(page, 'Charts');
  await page.getByRole('checkbox', { name: /Linien/ }).check();
  await goToStep(page, 'Prüfen');
  const edit = page.getByRole('button', { name: /Ändern.*Songs.*30/ });
  await page.getByRole('button', { name: 'Ändern · Datei' }).click();
  await expect(page.getByRole('heading', { name: 'Dein Hörverlauf' })).toBeFocused();
  await goToStep(page, 'Prüfen');
  await edit.press('Enter');
  const zone = page.getByRole('combobox', { name: 'Zeitzone' });
  await zone.fill('Ungültig');
  const save = page.getByRole('button', { name: 'Übernehmen' });
  await save.click();
  await expect(zone).toBeFocused();
  await expect(page.getByText(/Unbekannte Zeitzone/)).toBeVisible();
  await zone.fill(' UTC ');
  await page.getByRole('spinbutton').fill('5');
  await save.click();
  await expect(edit).toBeFocused();
  await page.getByRole('button', { name: /Ändern.*Ausgabe/ }).click();
  await page.getByRole('button', { name: 'Nur CSV' }).click();
  await goToStep(page, 'Prüfen');
  const summary = page.getByRole('region', { name: 'Zusammenfassung' });
  await expect(summary).toContainText('Zeitwertung · max. 5 Min. je Wiedergabe · UTC');
  await expect(summary).toContainText('Zeitwertung · Europe/Berlin · alle Plattformen');
  const preview = page.getByRole('complementary', { name: 'Vorschau' });
  await expect(preview.getByRole('group', { name: /Songs.*30/ })).toContainText(/CSV\s*Spitzenreiter/);
  await expect(preview.getByRole('group', { name: /Artists.*Linien/ })).toContainText(/CSV\s*Endstand/);
  await expect(preview).not.toContainText('MP4');
  expect(posts).toEqual([]);
  const accepted = page.waitForResponse('**/charts?*');
  await page.getByRole('button', { name: /ZIP hochladen und Auswertung starten/ }).dblclick();
  const files = await download(page, (await accepted).headers().location);
  expect(posts).toHaveLength(1);
  expect(Object.keys(files).sort()).toEqual(['artists-lines/Top-30.csv', 'songs-30/winners.csv']);
  expect(Buffer.from(files['songs-30/winners.csv']).toString()).toContain(';Ost;Flut;');
  expect(Buffer.from(files['artists-lines/Top-30.csv']).toString()).toMatch(/West[\s\S]*Ost/);
});
