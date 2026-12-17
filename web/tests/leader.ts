import { execFileSync } from 'node:child_process';
import { expect } from '@playwright/test';

export function expectFilm(path: string, frames: number) {
  const info = execFileSync('ffprobe', ['-v', 'error', '-select_streams', 'v:0',
    '-show_entries', 'stream=width,height,avg_frame_rate,nb_frames', '-of', 'json', path]);
  expect(JSON.parse(info.toString()).streams[0]).toMatchObject({
    width: 1080, height: 1920, avg_frame_rate: '30/1', nb_frames: String(frames),
  });
}

// The synthetic server pairs red West with 440 Hz and blue Ost with 880 Hz.
export function expectLeader(path: string, time: string, crop: string, leader: 'West' | 'Ost') {
  const [channel, hz] = leader === 'West' ? [0, 440] : [2, 880];
  const read = (...args: string[]) => execFileSync('ffmpeg', ['-v', 'error', '-ss', time, '-i', path, ...args, '-']);
  const pixel = read('-frames:v', '1', '-vf', 'crop=8:8:' + crop, '-pix_fmt', 'rgb24', '-f', 'rawvideo');
  expect(pixel[channel]).toBeGreaterThan(220);
  expect(pixel[2 - channel]).toBeLessThan(30);
  const samples = read('-t', '0.1', '-ac', '1', '-ar', '24000', '-f', 's16le');
  let crossings = 0;
  for (let i = 2; i < samples.length; i += 2)
    if (samples.readInt16LE(i - 2) <= 0 && samples.readInt16LE(i) > 0) crossings++;
  expect(Math.abs(crossings * 10 - hz)).toBeLessThanOrEqual(10);
}
