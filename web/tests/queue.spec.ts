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
