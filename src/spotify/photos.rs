use super::{Spotify, save, valid_id, valid_ids, valid_key};
use crate::media::{self, IMAGE};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, fs, path::PathBuf, thread, time::Duration};

#[derive(clap::Args)]
pub struct Photos {
    manifest: PathBuf,
    #[arg(long)]
    out: PathBuf,
}

#[derive(Deserialize)]
struct Profile {
    name: String,
    ids: Vec<Value>,
}

impl Profile {
    fn portrait(&self, spotify: &Spotify) -> Result<(Vec<u8>, &'static str)> {
        let name = caseless::default_case_fold_str(&self.name);
        let ids: Vec<_> = valid_ids(&self.ids).take(3).collect();
        let key = media::artist_key(&serde_json::to_string(&(name, ids))?);
        let (bytes, _) = spotify.cached(format!("profile-{key}"), || {
            let id = self.resolve(spotify)?.context("Missing artist")?;
            Ok((id.into_bytes(), "id"))
        })?;
        let id = std::str::from_utf8(&bytes)?;
        ensure!(valid_id(id), "Invalid artist ID");
        spotify.cached_media("artist", id, Duration::ZERO)
    }

    fn resolve(&self, spotify: &Spotify) -> Result<Option<String>> {
        let name = caseless::default_case_fold_str(&self.name);
        for id in valid_ids(&self.ids).take(3) {
            if spotify.test_port.is_none() {
                thread::sleep(Duration::from_millis(350));
            }
            let track = match spotify.entity("track", id) {
                Ok(track) => track,
                Err(e)
                    if e.downcast_ref::<reqwest::Error>().and_then(|e| e.status())
                        == Some(reqwest::StatusCode::NOT_FOUND) =>
                {
                    continue;
                }
                Err(e) => return Err(e),
            };
            for artist in track["artists"].as_array().into_iter().flatten() {
                if artist["name"]
                    .as_str()
                    .is_some_and(|s| caseless::default_case_fold_str(s) == name)
                    && let Some(id) = artist["uri"]
                        .as_str()
                        .and_then(|s| s.strip_prefix("spotify:artist:"))
                        .filter(|id| valid_id(id))
                {
                    return Ok(Some(id.to_owned()));
                }
            }
        }
        Ok(None)
    }
}

impl Photos {
    pub fn run(&self) -> Result<()> {
        let profiles: BTreeMap<String, Profile> = serde_json::from_str(
            fs::read_to_string(&self.manifest)?.trim_start_matches('\u{feff}'),
        )?;
        for key in profiles.keys() {
            ensure!(valid_key(key), "Invalid artist key");
        }
        fs::create_dir_all(&self.out)?;
        let spotify = Spotify::new()?;
        let profiles: Vec<_> = profiles.into_iter().collect();
        let mut hits = 0;
        let mut processed = 0;
        for batch in profiles.chunks(10) {
            for group in batch.chunks(4) {
                let spotify = &spotify;
                let results = thread::scope(|scope| {
                    let jobs: Vec<_> = group
                        .iter()
                        .map(|(key, profile)| {
                            scope.spawn(move || self.download(spotify, key, profile))
                        })
                        .collect();
                    jobs.into_iter()
                        .map(|job| job.join().unwrap())
                        .collect::<Vec<_>>()
                });
                spotify.check()?;
                for result in results {
                    hits += usize::from(result?);
                }
            }
            processed += batch.len();
            println!("{processed}/{} · {hits} images", profiles.len());
        }
        Ok(())
    }

    fn download(&self, spotify: &Spotify, key: &str, profile: &Profile) -> Result<bool> {
        spotify.check()?;
        if media::find(&self.out, key, valid_ids(&profile.ids), IMAGE).is_some() {
            return Ok(true);
        }
        let image = profile.portrait(spotify);
        spotify.check()?;
        match image {
            Ok((bytes, ext)) => {
                save(&self.out.join(format!("{key}.{ext}")), &bytes)?;
                return Ok(true);
            }
            Err(error) => eprintln!("{key} {error}"),
        }
        println!("Missing {key} {}", profile.name);
        Ok(false)
    }
}
