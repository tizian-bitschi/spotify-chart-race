import { execFileSync } from 'node:child_process';
import { expect, historyZip, test, wiedergabe } from '../../browser/fixture';
import { login } from './login';
import { download, submit } from './jobs';

function web(script: string) {
  execFileSync('docker', ['compose', 'exec', '-T', 'web', 'sh', '-ec', script]);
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
    first = await submit(anna, historyZip([wiedergabe('2024-01-01', 'West', 'Welle')]));
    await expect(anna.getByText('Hörverlauf wird ausgewertet', { exact: false })).toBeVisible();
    await anna.close();
    second = await submit(page, historyZip([wiedergabe('2024-01-01', 'Ost', 'Flut')]));
    await expect(page.getByText('Warteschlange · Platz 1', { exact: false })).toBeVisible();
  } finally {
    web('rm -f /tmp/hold /usr/local/sbin/chart-race');
  }
  expect(Buffer.from((await download(page, second))['songs-30/Songs.html']).toString()).toContain('Flut');
  const again = await browser.newPage();
  await login(again, 'anna');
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

function cleaned(job: string) {
  web(`test ! -e ${job}/work && test ! -e ${job}/Charts.zip`);
}

test('Ben bricht seinen wartenden Auftrag ab und Anna beendet die laufende Verarbeitung', async ({ browser, page }) => {
  const anna = await browser.newPage();
  await login(anna, 'anna');
  await login(page, 'ben');
  hold();
  try {
    const running = await submit(anna, zip);
    const waiting = await submit(page, zip);
    await expect(page.getByText(/Warteschlange · Platz 1/)).toBeVisible();
    expect(await anna.evaluate(cancel, waiting)).toBe(404);
    await page.getByRole('button', { name: 'Abbrechen' }).click();
    await expect(page.locator('li').first()).toContainText('Abgebrochen');
    cleaned(waiting);
    expect(await page.evaluate(async url => (await fetch(url + '/download')).status, waiting)).toBe(404);
    expect(await page.evaluate(cancel, running)).toBe(404);
    await anna.getByRole('button', { name: 'Abbrechen' }).click();
    await expect(anna.locator('li').first()).toContainText('Abgebrochen');
    cleaned(running);
    web('test -s /tmp/scratch; while read -r file; do test ! -e "$file"; done < /tmp/scratch');
    web('test -s /tmp/child && test ! -d /proc/$(cat /tmp/child)');
  } finally {
    release();
    await anna.close();
  }
  await download(page, await submit(page, zip));
});

for (const cause of ['Verarbeitungsfehler', 'Neustart']) {
  test(cause + ' erlaubt nach der Bereinigung einen neuen Auftrag', async ({ page }) => {
    await login(page, 'anna');
    hold();
    try {
      const job = await submit(page, zip);
      web('timeout 5 sh -c "until test -s /tmp/child; do sleep 0.1; done"');
      if (cause === 'Neustart') {
        execFileSync('docker', ['compose', 'restart', 'web']);
        await expect.poll(() => page.evaluate(async url => (await fetch(url)).status, job)).toBe(200);
        await page.reload();
      } else {
        web('kill $(cat /tmp/child)');
      }
      await expect(page.locator('li').first()).toContainText('fehlgeschlagen');
      cleaned(job);
    } finally {
      release();
    }
    await download(page, await submit(page, zip));
  });
}

test('Nach einem Neustart endet die Downloadfrist weiter eine Stunde nach Abschluss', async ({ page }) => {
  await login(page, 'anna');
  const job = await submit(page, zip);
  await download(page, job);
  web(`test ! -e ${job}/work`);
  const restart = () => execFileSync('docker', ['compose', 'restart', 'web']);
  try {
    web('echo 3592 > /tmp/clock-offset');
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
  } finally {
    web('rm -f /tmp/clock-offset');
    restart();
  }
});

test('Nur Anna hat mit bestätigter Identität Zugriff auf ihren Auftrag', async ({ browser, page }) => {
  await login(page, 'anna');
  const job = await submit(page, zip);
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
