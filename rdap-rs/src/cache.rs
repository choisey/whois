use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde_json::{Map, Value};

use crate::domain::DomainName;
use crate::error::Error;
use crate::lookup::Answer;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// One JSON file per domain. An empty object records an unregistered domain.
pub struct Cache {
    dir: PathBuf,
}

impl Cache {
    pub fn open(dir: PathBuf) -> Result<Self, Error> {
        fs::create_dir_all(&dir).map_err(|e| cache_error(&dir, e))?;
        Ok(Self { dir })
    }

    /// Returns `None` for a missing entry, and for an unreadable one so that
    /// it gets replaced by a fresh lookup.
    pub fn get(&self, domain: &DomainName) -> Option<Answer> {
        let bytes = fs::read(self.path(domain)).ok()?;
        let json: Map<String, Value> = serde_json::from_slice(&bytes).ok()?;
        Some(if json.is_empty() {
            Answer::Unregistered
        } else {
            Answer::Registered(json)
        })
    }

    /// Writes to a temporary file first, so an interrupted run never leaves a
    /// truncated entry behind.
    pub fn put(&self, domain: &DomainName, answer: &Answer) -> Result<(), Error> {
        let json = match answer {
            Answer::Registered(json) => Value::from(json.clone()).to_string(),
            Answer::Unregistered => "{}".to_owned(),
        };
        let path = self.path(domain);
        let tmp = self
            .dir
            .join(format!(".{domain}.{}.tmp", std::process::id()));
        fs::write(&tmp, json)
            .and_then(|()| fs::rename(&tmp, &path))
            .map_err(|e| cache_error(&path, e))
    }

    /// Number of entries under `tld` written in the last 24 hours.
    pub fn recent_lookups(&self, tld: &str) -> Result<usize, Error> {
        let entries = fs::read_dir(&self.dir).map_err(|e| cache_error(&self.dir, e))?;
        Ok(entries
            .flatten()
            .filter(|entry| Path::new(&entry.file_name()).extension() == Some(tld.as_ref()))
            .filter_map(|entry| entry.metadata().ok()?.modified().ok())
            .filter(|&modified| {
                // A timestamp in the future counts as recent.
                SystemTime::now()
                    .duration_since(modified)
                    .map_or(true, |age| age < DAY)
            })
            .count())
    }

    fn path(&self, domain: &DomainName) -> PathBuf {
        self.dir.join(domain.as_str())
    }
}

fn cache_error(path: &Path, source: io::Error) -> Error {
    Error::Cache {
        path: path.to_owned(),
        source,
    }
}
