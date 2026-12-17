use anyhow::Result;
use indexmap::IndexMap;
use std::{env, fs, io::Write, path::PathBuf, sync::Mutex, time::SystemTime};

type Media = (Vec<u8>, &'static str);

// One active job runs one import process at a time. Portrait workers share this index.
pub(super) struct Cache {
    folder: PathBuf,
    limit: u64,
    used: u64,
    files: IndexMap<PathBuf, u64>,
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
            used: entries.iter().map(|e| e.2).sum(),
            files: entries
                .into_iter()
                .map(|(_, path, size)| (path, size))
                .collect(),
        };
        cache.make_room(0)?;
        Ok(Some(Mutex::new(cache)))
    }

    fn make_room(&mut self, size: u64) -> Result<()> {
        while self.used + size > self.limit {
            let (path, len) = self.files.first().unwrap();
            fs::remove_file(path)?;
            self.used -= len;
            self.files.shift_remove_index(0);
        }
        Ok(())
    }

    fn get(&mut self, key: &str) -> Result<Option<Media>> {
        for ext in ["jpg", "png", "webp", "mp3", "id"] {
            let path = self.folder.join(format!("spotify-{key}.{ext}"));
            if let Some(&size) = self.files.get(&path) {
                let bytes = fs::read(&path)?;
                fs::File::options()
                    .write(true)
                    .open(&path)?
                    .set_modified(SystemTime::now())?;
                self.files.shift_remove(&path);
                self.files.insert(path, size);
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
        if self.files.contains_key(&path) {
            return Ok(());
        }
        self.make_room(size)?;
        let mut file = tempfile::Builder::new()
            .prefix("spotify-")
            .suffix(".part")
            .tempfile_in(&self.folder)?;
        file.write_all(bytes)?;
        file.persist(&path)?;
        self.files.insert(path, size);
        self.used += size;
        Ok(())
    }
}

#[test]
fn duplicate_worker_result_counts_only_once() {
    let dir = tempfile::tempdir().unwrap();
    let mut cache = Cache {
        folder: dir.path().to_owned(),
        limit: 6,
        used: 0,
        files: IndexMap::new(),
    };
    let image = (vec![1, 2, 3], "jpg");
    cache.put("portrait", &image).unwrap();
    cache.put("portrait", &image).unwrap();
    cache.put("cover", &image).unwrap();
    assert_eq!(cache.used, 6);
    assert_eq!(cache.files.len(), 2);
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
