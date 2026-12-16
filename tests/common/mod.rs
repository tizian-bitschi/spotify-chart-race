use serde_json::Value;
use std::{fs::File, path::Path};
use zip::{ZipWriter, write::SimpleFileOptions};

pub fn write_history(path: impl AsRef<Path>, history: &Value) {
    let mut zip = ZipWriter::new(File::create(path).unwrap());
    zip.start_file("Streaming_History_Audio.json", SimpleFileOptions::default())
        .unwrap();
    serde_json::to_writer(&mut zip, history).unwrap();
    zip.finish().unwrap();
}
