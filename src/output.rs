use anyhow::Result;
use std::{fs::File, io::Write, path::Path};

pub struct Csv(csv::Writer<File>);

impl Csv {
    pub fn create(path: &Path) -> Result<Self> {
        let mut file = File::create(path)?;
        file.write_all(b"\xef\xbb\xbf")?;
        Ok(Self(
            csv::WriterBuilder::new()
                .delimiter(b';')
                .terminator(csv::Terminator::CRLF)
                .from_writer(file),
        ))
    }
    pub fn row<'a>(&mut self, fields: impl IntoIterator<Item = &'a str>) -> Result<()> {
        for field in fields {
            if field.starts_with(['=', '+', '-', '@']) {
                self.0.write_field(format!("'{field}"))?;
            } else {
                self.0.write_field(field)?;
            }
        }
        self.0.write_record(None::<&str>)?;
        Ok(())
    }
    pub fn finish(mut self) -> Result<()> {
        self.0.flush()?;
        Ok(())
    }
}

// Escape opening tags so the same JSON can be embedded in a script element.
pub(crate) fn script_data(value: impl serde::Serialize) -> Result<String> {
    Ok(serde_json::to_string(&value)?.replace('<', "\\u003c"))
}

pub(crate) fn write_json(path: impl AsRef<Path>, data: &impl serde::Serialize) -> Result<()> {
    let json = script_data(data)?;
    std::fs::write(path, json)?;
    Ok(())
}
