import { execFileSync } from 'node:child_process';
import { expect, historyZip, wiedergabe } from '../../browser/fixture';
import { completeLogin, login } from './login';
import { layouts } from './acceptance';
import type { Page } from '@playwright/test';
import { cancelJob, chooseFile, download, goToStep, submit, submitData, upload, advance, test } from './jobs';
import { web } from './web';

function restart() {
  execFileSync('docker', ['compose', 'restart', 'web']);
}

test('Ben rückt nach und Anna lädt nach erneuter Anmeldung ihr Ergebnis herunter', async ({ browser, page }) => {
  const anna = await browser.newPage();
  await login(anna, 'anna');
  await login(page, 'ben');
  // Hold the real CLI at its entry point until both accounts see their status.
  web(`set -C
cat > /usr/local/sbin/chart-race <<'EOF'
#!/bin/sh
while [ -f /tmp/hold ]; do sleep 0.1; done
exec /usr/local/bin/chart-race "$@"
EOF
chmod +x /usr/local/sbin/chart-race
touch /tmp/hold`);
  let first: string;
  let second: string;
  try {
    first = await submitData(anna, historyZip([wiedergabe('2024-01-01', 'West', 'Welle')]));
    await expect(anna.getByText('Hörverlauf wird ausgewertet', { exact: false })).toBeVisible();
    const progress = anna.getByRole('progressbar');
    await expect(progress).toBeVisible();
    second = await submitData(page, historyZip([wiedergabe('2024-01-01', 'Ost', 'Flut')]));
    await expect(page.getByText('Warteschlange · Platz 1', { exact: false })).toBeVisible();
    const button = anna.getByRole('button', { name: 'Auftrag abbrechen' });
    await button.focus();
    for (let i = 0; i < 3; i++) {
      const response = await anna.waitForResponse('**/jobs');
      await response.finished();
      await expect(button).toBeFocused();
      await expect(progress).not.toHaveAttribute('value');
      await expect(anna.getByRole('listitem')).not.toContainText(/Film \d+ von|\d+ %/);
    }
  } finally {
    web('rm -f /tmp/hold /usr/local/sbin/chart-race');
  }
  await expect(anna.getByRole('link', { name: 'ZIP herunterladen' })).toBeVisible();
  await expect(anna.getByRole('listitem').getByRole('heading')).toBeFocused();
  await anna.close();
  expect(Buffer.from((await download(page, second))['songs-30/Songs.html']).toString()).toContain('Flut');
  const again = await browser.newPage();
  await login(again, 'anna');
  await again.getByRole('link', { name: 'Meine Aufträge' }).click();
  expect(Buffer.from((await download(again, first))['songs-30/Songs.html']).toString()).toContain('Welle');
  await again.close();
});

async function cancel(url: string) {
  return (await fetch(url, { method: 'DELETE' })).status;
}

const zip = historyZip([wiedergabe('2024-01-01', 'West', 'Welle')]);

function hold() {
  web(`set -C
cat > /usr/local/sbin/chart-race <<'EOF'
#!/bin/sh
mktemp > /tmp/scratch
mktemp "$HOME/profile.XXXXXX" >> /tmp/scratch
echo $$ > /tmp/child
exec sleep 180
EOF
chmod +x /usr/local/sbin/chart-race`);
}

function release() {
  web('rm -f /usr/local/sbin/chart-race /tmp/child /tmp/scratch');
}

test('Statusausfall und abgelehnter Abbruch erhalten Entwurf und laufenden Auftrag', async ({ page }) => {
  await login(page, 'anna');
  hold();
  try {
    const job = await submitData(page, zip);
    const row = page.getByRole('listitem').first();
    await expect(row).toContainText('Hörverlauf wird ausgewertet');
    await chooseFile(page, zip);
    await goToStep(page, 'Charts');
    const choice = page.getByRole('checkbox', { name: /Song-Top-10 · 7 Tage/ });
    await choice.check();
    await expect(choice).toBeFocused();
    await page.getByRole('link', { name: 'Meine Aufträge' }).click();
    await page.context().clearCookies();
    await expect(page.getByText(/veraltet/)).toBeVisible();
    await expect(page.getByRole('link', { name: 'Erneut anmelden' })).toBeVisible();
    await expect(row).toContainText('Hörverlauf wird ausgewertet');
    await expect(page.getByRole('heading', { name: 'Meine Aufträge' })).toBeFocused();
    const opened = page.context().waitForEvent('page');
    await page.getByRole('link', { name: 'Erneut anmelden' }).click();
    const signIn = await opened;
    await completeLogin(signIn, 'anna');
    await signIn.close();
    await page.bringToFront();
    await expect(page.getByText(/veraltet/)).toBeHidden();
    await expect(page.getByRole('heading', { name: 'Meine Aufträge' })).toBeFocused();
    await goToStep(page, 'Charts');
    await expect(choice).toBeChecked();
    await goToStep(page, 'Hörverlauf');
    await expect(page.getByLabel('Spotify-ZIP ändern')).toHaveValue(/spotify\.zip$/);
    await page.getByRole('link', { name: 'Meine Aufträge' }).click();
    await page.route('**' + job, route => route.fulfill({ status: 409 }), { times: 1 });
    const button = row.getByRole('button', { name: 'Auftrag abbrechen' });
    await cancelJob(row);
    await expect(row.getByRole('alert')).toContainText('Abbruch fehlgeschlagen');
    await expect(button).toBeEnabled();
    await cancelJob(row);
    await expect(row).toContainText('Abgebrochen');
  } finally {
    release();
  }
});

function cleaned(job: string) {
  expect(web(`ls -A ${job}`).trim()).toBe('job.json');
}

for (const cause of ['Abbruch', 'Neustart']) {
  test(cause + ' beim Packen entfernt auch das angefangene ZIP', async ({ page }) => {
    await login(page, 'anna');
    // Block the real packer on a final entry after it has written the private charts.
    web(`set -C
cat > /usr/local/sbin/chart-web <<'EOF'
#!/bin/sh
if [ "$1" = pack ]; then
  mkfifo "$HOME/last"
  (touch "$HOME/packing"; exec sleep 180) > "$HOME/last" &
  set -- "$@" last "$HOME/last"
fi
exec /usr/local/bin/chart-web "$@"
EOF
chmod +x /usr/local/sbin/chart-web`);
    try {
      const job = await submitData(page, zip);
      web(`timeout 5 sh -c 'until test -e ${job}/work/packing; do sleep 0.1; done'`);
      if (cause === 'Neustart') {
        restart();
        await expect.poll(() => page.evaluate(async url => (await fetch(url)).status, job)).toBe(200);
        await page.reload();
        await expect(page.getByRole('listitem').first()).toContainText('fehlgeschlagen');
      } else {
        await cancelJob(page);
        await expect(page.getByRole('listitem').first()).toContainText('Abgebrochen');
      }
      cleaned(job);
      expect(await page.evaluate(async url => (await fetch(url + '/download')).status, job)).toBe(404);
    } finally {
      web('rm -f /usr/local/sbin/chart-web');
    }
  });
}

async function tryEscape(page: Page, state: string) {
  const button = page.getByRole('button', { name: 'Auftrag abbrechen' });
  await button.press('Enter');
  const dialog = page.getByRole('dialog', { name: 'Auftrag abbrechen?' });
  await expect(dialog.getByText('Weiterlaufen lassen')).toBeFocused();
  await expect(dialog).toContainText('Alle Ergebnisse gehen verloren');
  await expect(dialog).toContainText('Der Versuch zählt weiterhin');
  await page.keyboard.press('Enter');
  await expect(button).toBeFocused();
  await button.press('Enter');
  await page.keyboard.press('Escape');
  await expect(button).toBeFocused();
  await expect(page.getByRole('listitem').first()).toContainText(state);
}

test('Ben bricht seinen wartenden Auftrag ab und Anna beendet die laufende Verarbeitung', async ({ browser, page }) => {
  const anna = await browser.newPage();
  await login(anna, 'anna');
  await login(page, 'ben');
  hold();
  try {
    const running = await submit(anna, zip);
    const waiting = await submitData(page, zip);
    await expect(page.getByText(/Warteschlange · Platz 1/)).toBeVisible();
    expect((await upload(page, zip)).status()).toBe(429);
    await page.getByRole('link', { name: 'Meine Aufträge' }).click();
    expect(await anna.evaluate(cancel, waiting)).toBe(404);
    await tryEscape(page, 'Platz 1');
    await expect(page.getByText(/als Nächstes dran/)).toBeVisible();
    await page.keyboard.press('Enter');
    await page.keyboard.press('Tab');
    await page.keyboard.press('Enter');
    await expect(page.getByRole('listitem').first()).toContainText('Abgebrochen');
    await expect(page.getByRole('link', { name: 'ZIP herunterladen' })).toHaveCount(0);
    cleaned(waiting);
    expect(await page.evaluate(async url => (await fetch(url + '/download')).status, waiting)).toBe(404);
    expect(await page.evaluate(cancel, running)).toBe(404);
    const next = await submitData(page, zip);
    await expect(page.getByText(/Warteschlange · Platz 1/)).toBeVisible();
    web('rm -f /usr/local/sbin/chart-race');
    await tryEscape(anna, 'Hörverlauf wird ausgewertet');
    await cancelJob(anna);
    await expect(anna.getByRole('listitem').first()).toContainText('Abgebrochen');
    await expect(anna.getByRole('link', { name: 'ZIP herunterladen' })).toHaveCount(0);
    cleaned(running);
    expect(Buffer.from((await download(page, next))['songs-30/Songs.html']).toString()).toContain('Welle');
    web('test -s /tmp/scratch; while read -r file; do test ! -e "$file"; done < /tmp/scratch');
    web('test -s /tmp/child && test ! -d /proc/$(cat /tmp/child)');
  } finally {
    release();
    await anna.close();
  }
  await download(page, await submitData(page, zip));
});

for (const cause of ['Verarbeitungsfehler', 'Neustart', 'Zeitlimit']) {
  test(cause + ' erlaubt nach der Bereinigung einen neuen Auftrag', async ({ page }) => {
    await login(page, 'anna');
    hold();
    try {
      if (cause === 'Zeitlimit') web('touch /tmp/short-timeout');
      const job = await submitData(page, zip);
      web('timeout 5 sh -c "until test -s /tmp/child; do sleep 0.1; done"');
      if (cause === 'Neustart') {
        restart();
        await expect.poll(() => page.evaluate(async url => (await fetch(url)).status, job)).toBe(200);
        await page.reload();
      } else if (cause === 'Verarbeitungsfehler') {
        web('kill $(cat /tmp/child)');
      }
      if (cause === 'Zeitlimit') await expect(page.getByRole('listitem').first()).toContainText('Zeitlimit');
      await expect(page.getByRole('listitem').first()).toContainText('fehlgeschlagen');
      cleaned(job);
    } finally {
      if (cause === 'Zeitlimit') web('rm -f /tmp/short-timeout');
      release();
    }
    await download(page, await submitData(page, zip));
  });
}

test('Erneute Anmeldung zeigt den nächsten Ablauf zuerst und den laufenden Auftrag darüber', async ({ page }) => {
  test.setTimeout(60_000);
  await login(page, 'anna');
  const first = await submitData(page, zip);
  await expect(page.getByRole('link', { name: 'ZIP herunterladen' })).toBeVisible();
  advance(600);
  await chooseFile(page, zip);
  await goToStep(page, 'Charts');
  await page.getByRole('checkbox', { name: /Song.*7 Tage/ }).check();
  await page.getByRole('checkbox', { name: /Song.*30 Tage/ }).uncheck();
  await submitData(page, zip);
  await expect(page.getByRole('link', { name: 'ZIP herunterladen' })).toHaveCount(2);
  const rows = page.getByRole('listitem');
  for (const viewport of Object.values(layouts)) {
    await page.setViewportSize(viewport);
    await page.context().clearCookies();
    await login(page, 'anna');
    await page.getByRole('link', { name: 'Meine Aufträge' }).click();
    await expect(rows.getByRole('heading')).toHaveText([/30 Tage.*HTML.*CSV/, /7 Tage.*HTML.*CSV/]);
    await expect(rows.first().getByRole('link')).toBeInViewport();
  }
  hold();
  try {
    await submitData(page, zip);
    await expect(rows.first()).toContainText('Hörverlauf wird ausgewertet');
    await expect(rows.nth(1).getByRole('heading')).toContainText('30 Tage');
    await expect(rows.nth(2).getByRole('heading')).toContainText('7 Tage');
    await expect(rows.nth(1).getByRole('link')).toHaveAttribute('href', first + '/download');
    const files = await download(page, first);
    expect(Object.keys(files).sort()).toEqual(['songs-30/Songs.html', 'songs-30/winners.csv']);
    expect(Buffer.from(files['songs-30/winners.csv']).toString()).toContain(';West;Welle;');
    await cancelJob(rows.first());
    await expect(rows.last()).toContainText('Abgebrochen');
  } finally {
    release();
  }
});

test('Schreibfehler verzögert die Freigabe und verlängert die Downloadfrist nicht', async ({ page }) => {
  await login(page, 'anna');
  web(`set -C
cat > /usr/local/sbin/chart-race <<'EOF'
#!/bin/sh
mkdir -p "$HOME/../job.tmp"
exec /usr/local/bin/chart-race "$@"
EOF
chmod +x /usr/local/sbin/chart-race`);
  let job: string;
  const get = (url: string) => page.evaluate(async path => (await fetch(path)).status, url);
  try {
    web('touch /jobs/clock-frozen');
    job = await submitData(page, zip);
    await expect(page.getByRole('listitem').first()).toContainText('Auftragsstatus wird gespeichert');
    await expect(page.getByRole('button', { name: 'Auftrag abbrechen' })).toHaveCount(0);
    await expect(page.getByRole('link', { name: 'ZIP herunterladen' })).toHaveCount(0);
    expect(await get(job + '/download')).toBe(404);
    web(`test ! -e ${job}/work`);
    advance(1800);
    web(`rmdir ${job}/job.tmp`);
    await download(page, job);
    restart();
    await expect.poll(() => get(job + '/download')).toBe(200);
    advance(1799);
    const files = await download(page, job);
    expect(Buffer.from(files['songs-30/Songs.html']).toString()).toContain('Welle');
    advance(1);
    expect(await get(job + '/download')).toBe(404);
    await page.evaluate(() => document.dispatchEvent(new Event('visibilitychange')));
    await expect(page.getByRole('link', { name: 'ZIP herunterladen' })).toHaveCount(0);
    await expect(page.getByText(/Downloadfrist abgelaufen/)).toContainText('erneut hoch');
    await page.context().clearCookies();
    await login(page, 'anna');
    await page.getByRole('link', { name: 'Meine Aufträge' }).click();
    await expect(page.getByText('Keine Aufträge vorhanden.')).toBeVisible();
    await expect(page.getByText(/Downloadfrist abgelaufen/)).toHaveCount(0);
  } finally {
    web('rm -f /usr/local/sbin/chart-race /jobs/clock-frozen');
  }
});

test('Nach einem Neustart endet die Downloadfrist weiter eine Stunde nach Abschluss', async ({ page }) => {
  await login(page, 'anna');
  const job = await submitData(page, zip);
  await download(page, job);
  web(`test ! -e ${job}/work`);
  advance(3592);
  restart();
  const get = (url: string) => page.evaluate(async path => (await fetch(path)).status, url);
  await expect.poll(() => get(job + '/download')).toBe(200);
  await page.reload();
  const link = page.locator(`a[href="${job}/download"]`);
  await expect(link).toBeVisible();
  await expect(link).toHaveCount(0, { timeout: 10000 });
  web(`timeout 10 sh -c 'while test -e ${job}; do sleep 0.1; done'`);
  expect(await get(job + '/download')).toBe(404);
  expect(await get(job)).toBe(404);
  expect(await page.evaluate(cancel, job)).toBe(404);
  const jobs = await page.evaluate(async () => (await fetch('/jobs')).json());
  expect(jobs).not.toContainEqual(expect.objectContaining({ url: job }));
});

test('Nur Anna hat mit bestätigter Identität Zugriff auf ihren Auftrag', async ({ browser, page }) => {
  await login(page, 'anna');
  const job = await submitData(page, zip);
  await download(page, job);
  const other = await browser.newPage();
  try {
    // Serve an empty same-origin page to exercise fetch without a session.
    await other.route('**/empty', route => route.fulfill({ contentType: 'text/html', body: '<html></html>' }));
    await other.goto('/empty');
    for (const signedIn of [false, true]) {
      if (signedIn) await login(other, 'ben');
      const attempts = await other.evaluate(async url => {
        const headers = { 'Remote-User': 'anna' };
        async function attempt(path: string, method = 'GET') {
          const response = await fetch(path, { headers, method, redirect: 'manual' });
          return response.type === 'opaqueredirect' ? 'login' : response.status;
        }
        return [await attempt(url), await attempt(url, 'DELETE'), await attempt(url + '/download')];
      }, job);
      expect(attempts).toEqual(signedIn ? [404, 404, 404] : ['login', 'login', 'login']);
    }
    const jobs = await other.evaluate(async () => (await fetch('/jobs')).json());
    expect(jobs).not.toContainEqual(expect.objectContaining({ url: job }));
    expect(await page.evaluate(async url => (await fetch(url)).status, job)).toBe(200);
    await download(page, job);
  } finally {
    await other.close();
  }
});

test('Von zwei gleichzeitigen Starts nimmt die Anwendung nur einen an', async ({ page }) => {
  await login(page, 'anna');
  const other = await page.context().newPage();
  await other.goto('/');
  hold();
  try {
    const responses = await Promise.all([upload(page, zip), upload(other, zip)]);
    expect(responses.map(r => r.status()).sort()).toEqual([202, 429]);
    const rejected = responses[0].status() === 429 ? page : other;
    await expect(rejected.getByText(/Dein Auftrag wartet noch oder läuft|Dein Upload läuft noch/)).toBeVisible();
    await page.goto('/#jobs');
    await page.reload();
    await expect(page.getByRole('listitem')).toHaveCount(1);
    await cancelJob(page);
    await expect(page.getByRole('listitem')).toContainText('Abgebrochen');
  } finally {
    release();
    await other.close();
  }
});

test('Annas sechster Auftrag ist erst eine Stunde nach der ersten Annahme möglich', async ({ browser, page }) => {
  await login(page, 'anna');
  test.setTimeout(60_000);
  expect((await upload(page, Buffer.from('kaputt'))).status()).toBe(400);
  hold();
  try {
    const first = await submitData(page, zip);
    const status = page.getByRole('link', { name: 'Status des aktiven Auftrags' });
    await expect(page.getByRole('listitem')).toBeVisible();
    await goToStep(page, 'Hörverlauf');
    await expect(page.getByLabel('Spotify-ZIP auswählen')).toHaveValue('');
    await chooseFile(page, zip);
    await goToStep(page, 'Charts');
    const extra = page.getByRole('checkbox', { name: /Song.*7 Tage/ });
    await extra.check();
    await goToStep(page, 'Prüfen');
    await expect(status).toHaveAttribute('href', '#' + first);
    expect((await upload(page, zip)).status()).toBe(429);
    await expect(page.getByText(/Dein Auftrag wartet noch oder läuft/)).toBeVisible();
    await expect(page.getByRole('region', { name: 'Zusammenfassung' }).getByText(/spotify.zip/)).toBeVisible();
    await status.click();
    await expect(page.getByRole('listitem').getByRole('heading')).toBeFocused();
    await cancelJob(page);
    await expect(page.getByText('Abgebrochen', { exact: true })).toBeVisible();
    await goToStep(page, 'Charts');
    await expect(extra).toBeChecked();
    await goToStep(page, 'Prüfen');
    await expect(status).toBeHidden();
    advance(1200);
    web('rm -f /tmp/child');
    await page.getByRole('button', { name: /starten/ }).click();
    web('timeout 5 sh -c "until test -s /tmp/child; do sleep 0.1; done"');
    web('kill $(cat /tmp/child)');
    await expect(page.getByText(/Auswertung fehlgeschlagen/)).toBeVisible();
  } finally {
    release();
  }
  for (let i = 0; i < 3; i++) await download(page, await submitData(page, zip));
  restart();
  await expect.poll(() => page.evaluate(async () => (await fetch('/jobs')).status)).toBe(200);
  expect((await upload(page, Buffer.from('kaputt'))).status()).toBe(429);
  await expect(page.getByText(/fünf Aufträge in den letzten 60 Minuten/)).toBeVisible();
  await page.reload();
  await page.getByRole('link', { name: 'Meine Aufträge' }).click();
  await expect(page.getByRole('listitem')).toHaveCount(5);
  const ben = await browser.newPage();
  await login(ben, 'ben');
  await download(ben, await submitData(ben, zip));
  await ben.close();
  advance(2500);
  await download(page, await submitData(page, zip));
  expect((await upload(page, zip)).status()).toBe(429);
});
