import { execFileSync } from 'node:child_process';
import { expect, wiedergabe } from '../../browser/fixture';

export function expectFilm(path: string, frames: number) {
  const info = execFileSync('ffprobe', ['-v', 'error', '-select_streams', 'v:0',
    '-show_entries', 'stream=width,height,avg_frame_rate,nb_frames', '-of', 'json', path]);
  expect(JSON.parse(info.toString()).streams[0]).toMatchObject({
    width: 1080, height: 1920, avg_frame_rate: '30/1', nb_frames: String(frames),
  });
}

function read(path: string, time: string, ...args: string[]) {
  return execFileSync('ffmpeg', ['-v', 'error', '-ss', time, '-i', path, ...args, '-']);
}

function expectCover(path: string, time: string, crop: string, artist: 'West' | 'Ost') {
  const channel = artist === 'West' ? 0 : 2;
  const pixel = read(path, time, '-frames:v', '1', '-vf', 'crop=8:8:' + crop, '-pix_fmt', 'rgb24', '-f', 'rawvideo');
  expect(pixel[channel]).toBeGreaterThan(220);
  expect(pixel[1]).toBeLessThan(30);
  expect(pixel[2 - channel]).toBeLessThan(30);
}

// The synthetic server pairs red West with 440 Hz and blue Ost with 880 Hz.
export function expectLeader(path: string, time: string, crop: string, leader: 'West' | 'Ost') {
  expectCover(path, time, crop, leader);
  const hz = leader === 'West' ? 440 : 880;
  const samples = read(path, time, '-t', '0.1', '-ac', '1', '-ar', '24000', '-f', 's16le');
  let crossings = 0;
  for (let i = 2; i < samples.length; i += 2)
    if (samples.readInt16LE(i - 2) <= 0 && samples.readInt16LE(i) > 0) crossings++;
  expect(Math.abs(crossings * 10 - hz)).toBeLessThanOrEqual(10);
}

export const yearChangeHistory = [
  wiedergabe('2023-12-31', 'West', 'Welle', 60000, 'a'.repeat(22)),
  wiedergabe('2024-01-01', 'Ost', 'Flut', 120000, 'b'.repeat(22)),
];

export function expectYearChangeFilm(path: string, name: 'Gesamtfilm' | '2023' | '2024') {
  expectFilm(path, name === 'Gesamtfilm' ? 26 : 13);
  expectLeader(path, '0.2', '260:520', name === '2024' ? 'Ost' : 'West');
  if (name === 'Gesamtfilm') expectLeader(path, '0.65', '260:520', 'Ost');
  // After the transition West must still occupy rank two in both January views.
  if (name !== '2023') expectCover(path, name === 'Gesamtfilm' ? '0.7' : '0.3', '214:828', 'West');
}
