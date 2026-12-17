import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import { join, parse } from 'node:path';

const zones = new Set(fs.readFileSync(new URL('./zones.txt', import.meta.url), 'utf8').trim().split(/\r?\n/));
const variants = {
  'songs-30': { command: 'songs', flags: ['--mode', 'data', '--window', '30'], html: 'Songs.html', csv: 'winners.csv' },
  'songs-7': { command: 'songs', flags: ['--mode', 'data', '--window', '7'], html: 'Songs.html', csv: 'winners.csv' },
  'artists-30': { command: 'artists', flags: ['--window', '30'], html: '30-Day-Artists.html', csv: 'Top-10.csv' },
  'artists-bars': { command: 'artists', flags: [], html: 'All-Time-Artists.html', csv: 'Top-30.csv' },
  'artists-lines': { command: 'artists', flags: ['--lines'], html: 'All-Time-Artists-Lines.html', csv: 'Top-30.csv' },
};

function options(name, params) {
  function setting(key, fallback = '') {
    const field = name + '.' + key;
    const values = params.getAll(field);
    params.delete(field);
    if (values.length > 1 || values[0]?.includes('\0')) throw new Error('Ungültige Einstellungen.');
    return values[0] ?? fallback;
  }

  const zone = setting('zone', 'Europe/Berlin');
  if (!zones.has(zone)) throw new Error('Unbekannte Zeitzone für ' + name + '. Gib zum Beispiel Europe/Berlin ein.');
  const args = ['--zone=' + zone];
  for (const platform of setting('exclude').split(/[\r\n]/)) {
    if (platform) args.push('--exclude-platform=' + platform);
  }
  if (variants[name].command === 'songs') {
    const ranking = setting('ranking', 'minutes');
    if (!['minutes', 'plays'].includes(ranking)) throw new Error('Ungültige Wertung.');
    args.push('--ranking=' + ranking);
    const cap = setting('cap');
    if (cap) {
      if (ranking !== 'minutes' || !/^\d{1,10}$/.test(cap) || Number(cap) < 1 || Number(cap) > 4294967295) {
        throw new Error('Nur die Zeitwertung erlaubt eine positive ganze Minutengrenze.');
      }
      args.push('--cap-minutes=' + Number(cap));
    }
  }
  return args;
}

export function parseViews(query) {
  const params = new URLSearchParams(query);
  const names = params.getAll('view');
  params.delete('view');
  if (!names.length) throw new Error('Wähle mindestens eine Ansicht.');
  if (new Set(names).size !== names.length || names.some(name => !Object.hasOwn(variants, name))) {
    throw new Error('Ungültige Auswahl.');
  }
  const outputs = params.getAll('output');
  params.delete('output');
  if (!outputs.length) throw new Error('Wähle mindestens eine Ausgabe.');
  if (new Set(outputs).size !== outputs.length || outputs.some(key => !['html', 'csv', 'film', 'years'].includes(key))) {
    throw new Error('Ungültige Ausgabe.');
  }
  const views = names.map(name => ({ name, ...variants[name], options: options(name, params) }));
  if (params.size) throw new Error('Diese Ansicht unterstützt die gewählten Einstellungen nicht.');
  return { views, outputs };
}

function phase(work, text) {
  fs.writeFileSync(join(work, 'phase.tmp'), text);
  fs.renameSync(join(work, 'phase.tmp'), join(work, 'phase'));
}

function readJson(folder, file) {
  return JSON.parse(fs.readFileSync(join(folder, file), 'utf8').replace(/^\uFEFF/, ''));
}

function run(...args) {
  execFileSync('chart-race', args, { stdio: 'ignore' });
}

function splitOverallFilm(folder, films) {
  const { date, year_cuts: cuts = [] } = readJson(folder, 'artists.json');
  let year = Number(date.slice(0, 4));
  const full = join(folder, 'full.mp4');
  fs.mkdirSync(films);
  if (!cuts.length) return fs.linkSync(full, join(films, year + '.mp4'));

  let first = 0;
  for (const end of [...cuts, null]) {
    const args = ['-v', 'error', '-ss', String(first / 30), '-i', full];
    // The final year includes the hold at the end of the film.
    if (end !== null) args.push('-t', String((end - first) / 30));
    execFileSync('ffmpeg', [...args, '-c:v', 'libx264', '-c:a', 'aac', join(films, year + '.mp4')]);
    first = end;
    year++;
  }
}

class MissingSoundtrack extends Error {}

function buildFilm(work, folder, view, command, years) {
  const charts = join(folder, 'charts.json');
  const media = join(folder, 'media');
  const films = join(folder, 'films');
  const songs = view.command === 'songs';
  const project = songs ? join(films, 'build/master') : join(folder, 'film');
  const soundtrack = join(project, 'assets/mix.wav');
  run(...command, ...songs ? [] : ['--prepare']);
  phase(work, 'Medien werden geladen …');
  if (songs) {
    run('spotify-import', charts, '--weeks', '0', '--media', media);
  } else {
    run('artist-photos', join(folder, 'profiles.json'), '--out', join(folder, 'portraits'));
    run(...command, '--media', media, '--import-previews');
    if (!fs.existsSync(soundtrack)) throw new MissingSoundtrack();
  }
  phase(work, 'Rendering läuft …');
  if (['artists-bars', 'artists-lines'].includes(view.name)) {
    const full = join(folder, 'full');
    fs.renameSync(project, full);
    run('render', folder, '--allow-missing');
    if (years) splitOverallFilm(folder, films);
    return { movie: full + '.mp4', project: full };
  }
  try {
    run('export', charts, '--media', media, '--allow-missing', '--out', films);
  } catch (error) {
    if (songs && fs.existsSync(join(films, 'Musikeinsaetze.csv')) && !fs.existsSync(soundtrack)) {
      throw new MissingSoundtrack();
    }
    throw error;
  }
  const movies = fs.readdirSync(films).filter(file => /^Chart-Race-.*\.mp4$/.test(file));
  if (movies.length !== 1) throw new Error('Gesamtfilm fehlt.');
  return { movie: join(films, movies[0]), project };
}

function mediaGaps(folder, view, project) {
  const gaps = new Set();
  const images = new Set(fs.readdirSync(join(project, 'assets')).map(file => parse(file).name));
  function preview(status, name) {
    gaps.add('Hörprobe ' + (status === 'missing' ? 'fehlt' : 'zu kurz') + ' · ' + name);
  }
  if (view.command === 'songs') {
    const { weeks, tracks } = readJson(folder, 'charts.json');
    for (const day of weeks) {
      for (const { k } of day.rows) {
        if (!images.has(k)) gaps.add('Cover fehlt · ' + tracks[k].artist + ' – ' + tracks[k].title);
      }
    }
  } else {
    for (const [key, profile] of Object.entries(readJson(folder, 'profiles.json'))) {
      if (!images.has(key)) gaps.add('Porträt fehlt · ' + profile.name);
    }
    for (const [artist, status] of Object.entries(readJson(folder, 'silent-artists.json'))) {
      preview(status, artist);
    }
  }
  for (const cue of Object.values(readJson(project, 'preview-gaps.json'))) {
    preview(cue.status, cue.artist + ' – ' + cue.title);
  }
  return [...gaps].sort();
}

function buildCharts(work, output) {
  const { views, outputs } = parseViews(fs.readFileSync(join(work, 'settings.txt'), 'utf8'));
  const warnings = {};
  const entries = [];
  for (const view of views) {
    const folder = join(work, view.name);
    const add = (name, path) => entries.push(view.name + '/' + name, path);
    phase(work, 'Hörverlauf wird ausgewertet …');
    const command = [view.command, join(work, 'history.zip'), ...view.flags, ...view.options, '--out', folder];
    if (outputs.includes('film') || outputs.includes('years')) {
      const { movie, project } = buildFilm(work, folder, view, command, outputs.includes('years'));
      const gaps = mediaGaps(folder, view, project);
      if (gaps.length) warnings[view.name] = gaps;
      if (outputs.includes('film')) add('Gesamtfilm.mp4', movie);
      if (outputs.includes('years')) {
        const films = join(folder, 'films');
        for (const file of fs.readdirSync(films).sort()) {
          if (/^\d{4}\.mp4$/.test(file)) add(file, join(films, file));
        }
      }
    } else {
      run(...command);
    }
    for (const key of ['html', 'csv']) {
      if (outputs.includes(key)) add(view[key], join(folder, view[key]));
    }
  }
  // The packer creates its temporary file beside the archive. Keep both in work until complete.
  const archive = join(work, 'Charts.zip');
  execFileSync('chart-web', ['pack', archive, ...entries], { stdio: 'ignore' });
  fs.writeFileSync(join(work, 'warnings.json'), JSON.stringify(warnings));
  fs.renameSync(archive, output);
}

if (import.meta.main) {
  try {
    buildCharts(process.argv[2], process.argv[3]);
  } catch (error) {
    process.exitCode = error instanceof MissingSoundtrack ? 22 : 1;
  }
}
