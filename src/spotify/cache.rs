use anyhow::Result;
use std::collections::{BTreeMap, HashMap};
use std::{env, fs, io::Write, path::PathBuf, sync::Mutex, time::SystemTime};

type Media = (Vec<u8>, &'static str);

// One active job runs one import process at a time. Portrait workers share this index.
pub(super) struct Cache {
    folder: PathBuf,
    limit: u64,
    used: u64,
    sequence: u64,
    last_access: HashMap<PathBuf, u64>,
    by_access: BTreeMap<u64, (PathBuf, u64)>,
}

impl Cache {
    pub fn open() -> Result<Option<Mutex<Self>>> {
        let Some(folder) = env::var_os("CHART_RACE_CACHE") else {
            return Ok(None);
        };
        let limit = env::var("CHART_RACE_CACHE_BYTES")
            .unwrap_or_else(|_| "10000000000".into())
            .parse()?;
        fs::create_dir_all(&folder)?;
        let mut entries = Vec::new();
        for entry in fs::read_dir(&folder)? {
            let path = entry?.path();
            if !path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with("spotify-")
            {
                continue;
            }
            if path.extension().is_some_and(|ext| ext == "part") {
                fs::remove_file(path)?;
                continue;
            }
            let meta = path.metadata()?;
            entries.push((meta.modified()?, path, meta.len()));
        }
        entries.sort_unstable();
        let mut cache = Self {
            folder: folder.into(),
            limit,
            used: 0,
            sequence: 0,
            last_access: HashMap::with_capacity(entries.len()),
            by_access: BTreeMap::new(),
        };
        for (_, path, size) in entries {
            cache.record_access(path, size);
        }
        cache.make_room(0)?;
        Ok(Some(Mutex::new(cache)))
    }

    fn record_access(&mut self, path: PathBuf, size: u64) {
        self.sequence += 1;
        if let Some(previous) = self.last_access.insert(path.clone(), self.sequence) {
            self.by_access.remove(&previous);
        } else {
            self.used += size;
        }
        self.by_access.insert(self.sequence, (path, size));
    }

    fn make_room(&mut self, size: u64) -> Result<()> {
        while self.used + size > self.limit {
            let oldest = self.by_access.first_entry().unwrap();
            let (path, len) = oldest.get();
            fs::remove_file(path)?;
            self.used -= len;
            self.last_access.remove(path);
            oldest.remove();
        }
        Ok(())
    }

    fn get(&mut self, key: &str) -> Result<Option<Media>> {
        for ext in ["jpg", "png", "webp", "mp3", "id"] {
            let path = self.folder.join(format!("spotify-{key}.{ext}"));
            if let Some(access) = self.last_access.get(&path) {
                let bytes = fs::read(&path)?;
                fs::File::options()
                    .write(true)
                    .open(&path)?
                    .set_modified(SystemTime::now())?;
                self.record_access(path, self.by_access[access].1);
                return Ok(Some((bytes, ext)));
            }
        }
        Ok(None)
    }

    fn put(&mut self, key: &str, (bytes, ext): &Media) -> Result<()> {
        let size = bytes.len() as u64;
        if size > self.limit {
            return Ok(());
        }
        let path = self.folder.join(format!("spotify-{key}.{ext}"));
        // Another worker may have stored the same response during the download.
        if self.last_access.contains_key(&path) {
            return Ok(());
        }
        self.make_room(size)?;
        let mut file = tempfile::Builder::new()
            .prefix("spotify-")
            .suffix(".part")
            .tempfile_in(&self.folder)?;
        file.write_all(bytes)?;
        file.persist(&path)?;
        self.record_access(path, size);
        Ok(())
    }
}

impl super::Spotify {
    pub(super) fn cached(
        &self,
        key: String,
        fetch: impl FnOnce() -> Result<Media>,
    ) -> Result<Media> {
        anyhow::ensure!(
            key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'),
            "Invalid media key"
        );
        let Some(cache) = &self.cache else {
            return fetch();
        };
        if let Some(media) = cache.lock().unwrap().get(&key)? {
            return Ok(media);
        }
        let media = fetch()?;
        cache.lock().unwrap().put(&key, &media)?;
        Ok(media)
    }
}
