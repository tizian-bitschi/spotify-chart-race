#[cfg(target_os = "linux")]
#[path = "chart-web/supervise.rs"]
mod supervise;
use anyhow::{Result, ensure};
use std::{
    env,
    fs::File,
    io::{self, BufReader, Read, Seek, SeekFrom},
    path::Path,
    process::ExitCode,
};
use zip::{CompressionMethod, ZipArchive, ZipWriter, write::SimpleFileOptions};

const INVALID: &str =
    "Ungültiges ZIP. Wähle das unveränderte Spotify-ZIP mit deinem erweiterten Hörverlauf.";
const ENTRY: &str = "Unzulässiger Eintrag im Spotify-ZIP.";
const MISSING: &str = "Im ZIP fehlt der erweiterte Audio-Hörverlauf.";
const LARGE: &str = "Das ZIP darf entpackt höchstens 500 MB groß sein.";

fn main() -> ExitCode {
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd, raw, history] if cmd == "validate" => match validate(raw, Path::new(history)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                let message = error.downcast_ref::<&str>().copied().unwrap_or(INVALID);
                eprintln!("{message}");
                ExitCode::from(if message == LARGE { 3 } else { 2 })
            }
        },
        [cmd, root] if cmd == "split" => match chart_race::export::split_overall(Path::new(root)) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        },
        [cmd, output, files @ ..] if cmd == "pack" => match pack(Path::new(output), files) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{error}");
                ExitCode::FAILURE
            }
        },
        #[cfg(target_os = "linux")]
        [cmd, work, output] if cmd == "supervise" => {
            supervise::run(work, output).unwrap_or(ExitCode::FAILURE)
        }
        _ => ExitCode::FAILURE,
    }
}

fn pack(output: &Path, files: &[String]) -> Result<()> {
    ensure!(
        !files.is_empty() && files.len().is_multiple_of(2),
        "Dateiname und Quelle fehlen."
    );
    let temp = tempfile::NamedTempFile::new_in(output.parent().unwrap())?;
    let mut archive = ZipWriter::new(temp);
    for pair in files.chunks_exact(2) {
        let name = &pair[0];
        ensure!(safe_name(name), ENTRY);
        let mut source = File::open(&pair[1])?;
        let mut options =
            SimpleFileOptions::default().large_file(source.metadata()?.len() >= u32::MAX as u64);
        if name.ends_with(".mp4") {
            options = options.compression_method(CompressionMethod::Stored);
        }
        archive.start_file(name, options)?;
        io::copy(&mut source, &mut archive)?;
    }
    archive.finish()?.persist_noclobber(output)?;
    Ok(())
}

fn safe_name(name: &str) -> bool {
    !name.starts_with('/')
        && !name.contains(['\\', ':', '\0'])
        && !name.split('/').any(|s| s == "..")
}

fn validate(raw: &str, history: &Path) -> Result<()> {
    let mut archive = ZipArchive::new(BufReader::new(File::open(raw)?))?;
    let mut headers = BufReader::new(File::open(raw)?);
    let directory = archive.central_directory_start();
    headers.seek(SeekFrom::Start(directory))?;
    // The crate's pairwise overlap check is quadratic for many small entries.
    let mut ranges = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index)?;
        let end = entry.data_start().checked_add(entry.compressed_size());
        ensure!(end.is_some_and(|offset| offset <= directory), INVALID);
        ranges.push((entry.header_start(), end.unwrap()));
    }
    ranges.sort_unstable();
    ensure!(
        ranges.windows(2).all(|pair| pair[0].1 <= pair[1].0),
        INVALID
    );
    let temp = tempfile::NamedTempFile::new_in(history.parent().unwrap())?;
    let mut output = ZipWriter::new(temp);
    let mut budget = 500_000_000;
    let mut found = false;
    for index in 0..archive.len() {
        // ZipArchive merges duplicate names. Each exposed entry must correspond
        // to the next physical central directory header, with no gaps.
        let entry = archive.by_index_raw(index)?;
        ensure!(
            entry.central_header_start() == headers.stream_position()?,
            ENTRY
        );
        let mut header = [0; 46];
        headers.read_exact(&mut header)?;
        let variable: i64 = header[28..34]
            .chunks_exact(2)
            .map(|p| i64::from(u16::from_le_bytes([p[0], p[1]])))
            .sum();
        headers.seek_relative(variable)?;
        let kind = u16::from_le_bytes([header[40], header[41]]) & 0o170000;
        let name = entry.name();
        ensure!(
            safe_name(name)
                && matches!(kind, 0 | 0o100000 | 0o040000)
                && !entry.encrypted()
                && matches!(
                    entry.compression(),
                    CompressionMethod::Stored | CompressionMethod::Deflated
                ),
            ENTRY
        );
        let audio = chart_race::history::is_audio_history(name);
        drop(entry);
        let mut entry = archive.by_index(index)?;
        let target: &mut dyn io::Write = if audio {
            found = true;
            output.start_file(
                entry.name(),
                SimpleFileOptions::default().compression_method(CompressionMethod::Stored),
            )?;
            &mut output
        } else {
            &mut io::sink()
        };
        let size = io::copy(&mut entry.by_ref().take(budget + 1), target)?;
        ensure!(size <= budget, LARGE);
        ensure!(size == entry.size(), INVALID);
        budget -= size;
    }
    ensure!(found, MISSING);
    output.finish()?.persist_noclobber(history)?;
    Ok(())
}
