use crate::domain::DomainName;
use crate::error::Error;

/// The RDAP service responsible for a set of top-level domains.
#[derive(Debug, PartialEq, Eq)]
pub struct Registry {
    pub base_url: &'static str,
    pub tlds: &'static [&'static str],
    /// Maximum lookups per TLD in 24 hours, where the registry blocks heavy users.
    pub daily_limit: Option<usize>,
}

const fn registry(base_url: &'static str, tlds: &'static [&'static str]) -> Registry {
    Registry {
        base_url,
        tlds,
        daily_limit: None,
    }
}

static REGISTRIES: &[Registry] = &[
    registry("https://rdap.verisign.com/com/v1", &["com"]),
    registry("https://rdap.verisign.com/net/v1", &["net"]),
    Registry {
        daily_limit: Some(200),
        ..registry("https://rdap.publicinterestregistry.org/rdap", &["org"])
    },
    registry(
        "https://rdap.identitydigital.services/rdap",
        &["info", "mobi", "ai", "io", "bz"],
    ),
    registry("https://rdap.nic.biz", &["biz"]),
    registry("https://rdap.nic.us", &["us"]),
    registry("https://rdap.nominet.uk/uk", &["uk"]),
    registry("https://rdap.nic.gov/rdap", &["gov"]),
    registry("https://rdap.nic.tv", &["tv"]),
    registry("https://rdap.website.ws", &["ws"]),
    Registry {
        daily_limit: Some(200),
        ..registry("https://rdap.nic.or.kr", &["kr"])
    },
];

/// Zones run separately from their parent TLD, whose registry would wrongly
/// report every name in them as unregistered.
const UNSERVED_ZONES: &[&str] = &["ac.uk"];

impl Registry {
    pub fn for_domain(domain: &DomainName) -> Result<&'static Self, Error> {
        REGISTRIES
            .iter()
            .find(|r| r.tlds.contains(&domain.tld()))
            .filter(|_| !UNSERVED_ZONES.iter().any(|zone| domain.is_within(zone)))
            .ok_or_else(|| Error::Unsupported(domain.clone()))
    }

    pub fn domain_url(&self, domain: &DomainName) -> String {
        format!("{}/domain/{domain}", self.base_url)
    }
}

/// Supported TLDs as a display list: `.com, .net, ...`
pub fn supported_tlds() -> String {
    let tlds: Vec<_> = REGISTRIES
        .iter()
        .flat_map(|r| r.tlds)
        .map(|tld| format!(".{tld}"))
        .collect();
    tlds.join(", ")
}
