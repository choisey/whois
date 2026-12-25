use std::time::Duration;

use serde_json::{Map, Value};
use ureq::Agent;

use crate::cache::Cache;
use crate::domain::DomainName;
use crate::error::Error;
use crate::registry::Registry;

const TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug)]
pub enum Answer {
    Registered(Map<String, Value>),
    Unregistered,
}

/// Answers domain queries from the cache, falling back to the registry.
pub struct Resolver {
    agent: Agent,
    cache: Cache,
    force_refresh: bool,
}

impl Resolver {
    pub fn new(cache: Cache, force_refresh: bool) -> Self {
        let agent = Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(TIMEOUT))
            .build()
            .into();
        Self {
            agent,
            cache,
            force_refresh,
        }
    }

    pub fn resolve(&self, domain: &DomainName, registry: &Registry) -> Result<Answer, Error> {
        if !self.force_refresh
            && let Some(answer) = self.cache.get(domain)
        {
            return Ok(answer);
        }

        if let Some(limit) = registry.daily_limit
            && self.cache.recent_lookups(domain.tld())? >= limit
        {
            return Err(Error::RateLimited {
                domain: domain.clone(),
                limit,
            });
        }

        let answer = self.fetch(registry.domain_url(domain))?;
        self.cache.put(domain, &answer)?;
        Ok(answer)
    }

    fn fetch(&self, url: String) -> Result<Answer, Error> {
        let result = self
            .agent
            .get(&url)
            .header("Accept", "application/rdap+json")
            .call()
            .and_then(|mut response| {
                let body = response.body_mut().read_to_vec()?;
                Ok((response.status().as_u16(), body))
            });

        match result {
            Ok((200, body)) => match serde_json::from_slice(&body) {
                Ok(json) => Ok(Answer::Registered(json)),
                Err(source) => Err(Error::Malformed { url, source }),
            },
            Ok((404, _)) => Ok(Answer::Unregistered),
            Ok((status, _)) => Err(Error::Status { url, status }),
            Err(source) => Err(Error::Http {
                url,
                source: Box::new(source),
            }),
        }
    }
}
