use std::fmt;
use std::str::FromStr;

use crate::error::Error;

/// A syntactically valid, lowercase domain name with at least two labels.
///
/// Labels contain only alphanumerics and hyphens, so the name is also safe to
/// use as a file name or a URL path segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainName(String);

impl DomainName {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn tld(&self) -> &str {
        self.0.rsplit_once('.').map_or("", |(_, tld)| tld)
    }

    /// Everything after the first label, e.g. `co.kr` for `example.co.kr`.
    pub fn suffix(&self) -> &str {
        self.0.split_once('.').map_or("", |(_, suffix)| suffix)
    }

    /// Whether the name equals `zone` or lies below it.
    pub fn is_within(&self, zone: &str) -> bool {
        self.0
            .strip_suffix(zone)
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    }
}

impl FromStr for DomainName {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        if s.len() <= 253 && s.contains('.') && s.split('.').all(is_label) {
            Ok(Self(s.to_ascii_lowercase()))
        } else {
            Err(Error::InvalidDomain(s.to_owned()))
        }
    }
}

impl fmt::Display for DomainName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

fn is_label(label: &str) -> bool {
    (1..=63).contains(&label.len())
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
