import { execFileSync } from 'node:child_process';
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { expect, historyZip, test, wiedergabe } from '../../browser/fixture';
import { submit, download } from './jobs';
import { login } from './login';

function inspect(script: string) {
  return execFileSync('docker', ['compose', 'exec', '-T', 'web', 'sh', '-ec', script], { encoding: 'utf8' });
}

test('Abbruch beim Rendering entfernt Film, Arbeitsdateien und Renderprozesse', async ({ page }) => {
  test.setTimeout(90_000);
  inspect('test -f /app/media.py');
  await login(page, 'anna');
  const resources = () => inspect('cat /proc/[0-9]*/comm; find /tmp /root /dev/shm').trim().split('\n').sort();
  const before = resources();
  await page.getByLabel(/MP4/).check();
  const job = await submit(page, historyZip([
    wiedergabe('2024-01-01', 'West', 'Welle', 60000, 'a'.repeat(22)),
    wiedergabe('2024-01-31', 'Ost', 'Flut', 120000, 'b'.repeat(22)),
  ]));
  const row = page.getByRole('listitem').first();
  await expect(row).toContainText('Rendering', { timeout: 15000 });
  await expect.poll(() => inspect(
    'grep -al -- "--type=[r]enderer" /proc/[0-9]*/cmdline 2>/dev/null || true'
  ), { timeout: 45000 }).not.toBe('');
  await row.getByRole('button', { name: 'Abbrechen' }).click();
  await expect(row).toContainText('Abgebrochen');
  expect(inspect(`ls -A ${job}`)).toBe('job.json\n');
  expect(resources()).toEqual(before);
});

test('Songfilm wechselt Cover und Hörprobe zum Jahreswechsel', async ({ page, folder }) => {
  test.setTimeout(300_000);
  // Never send synthetic requests to Spotify.
  execFileSync('docker', ['compose', 'exec', '-T', 'web', 'test', '-f', '/app/media.py']);
  await login(page, 'anna');
  await page.getByLabel(/MP4/).check({ timeout: 5000 });
  const job = await submit(page, historyZip([
    wiedergabe('2023-12-31', 'West', 'Welle', 60000, 'a'.repeat(22)),
    wiedergabe('2024-01-01', 'Ost', 'Flut', 120000, 'b'.repeat(22)),
  ]));
  const row = page.getByRole('listitem').first();
  await expect(row).toContainText('Medien', { timeout: 15000 });
  await expect(row).toContainText('Rendering', { timeout: 15000 });
  await expect(row).toContainText(/Fertig|fehlgeschlagen/, { timeout: 240_000 });
  const files = await download(page, job);
  const path = join(folder, 'film.mp4');
  writeFileSync(path, files['songs-30/Gesamtfilm.mp4']);
  // 13 frames per year. Rounded container durations must not change the frame rate.
  const info = execFileSync('ffprobe', ['-v', 'error', '-select_streams', 'v:0',
    '-show_entries', 'stream=width,height,avg_frame_rate,nb_frames', '-of', 'json', path]);
  expect(JSON.parse(info.toString()).streams[0]).toMatchObject({
    width: 1080, height: 1920, avg_frame_rate: '30/1', nb_frames: '26',
  });
  for (const [time, channel, hz] of [['0.2', 0, 440], ['0.65', 2, 880]] as const) {
    const read = (...args: string[]) => execFileSync('ffmpeg', ['-v', 'error', '-ss', time, '-i', path, ...args, '-']);
    const pixel = read('-frames:v', '1', '-vf', 'crop=8:8:260:520', '-pix_fmt', 'rgb24', '-f', 'rawvideo');
    expect(pixel[channel]).toBeGreaterThan(220);
    expect(pixel[2 - channel]).toBeLessThan(30);
    const samples = read('-t', '0.1', '-ac', '1', '-ar', '24000', '-f', 's16le');
    let crossings = 0;
    for (let i = 2; i < samples.length; i += 2)
      if (samples.readInt16LE(i - 2) <= 0 && samples.readInt16LE(i) > 0) crossings++;
    expect(Math.abs(crossings * 10 - hz)).toBeLessThanOrEqual(10);
  }
});
