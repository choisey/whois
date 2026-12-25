use std::io;
use std::path::PathBuf;

use crate::domain::DomainName;
use crate::registry::supported_tlds;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("invalid domain name '{0}'")]
    InvalidDomain(String),

    #[error("no RDAP service known for '{0}' (supported: {list})", list = supported_tlds())]
    Unsupported(DomainName),

    #[error("{0}: domain not found")]
    NotFound(DomainName),

    #[error("{domain}: skipped, daily limit of {limit} '.{tld}' lookups reached", tld = domain.tld())]
    RateLimited { domain: DomainName, limit: usize },

    #[error("{url}: {source}")]
    Http {
        url: String,
        source: Box<ureq::Error>,
    },

    #[error("{url}: unexpected HTTP status {status}")]
    Status { url: String, status: u16 },

    #[error("{url}: malformed RDAP response: {source}")]
    Malformed {
        url: String,
        source: serde_json::Error,
    },

    #[error("cache {path}: {source}", path = path.display())]
    Cache { path: PathBuf, source: io::Error },
}
