mod cache;
mod domain;
mod error;
mod lookup;
mod record;
mod registry;
mod render;

use std::collections::BTreeMap;
use std::env;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;
use std::thread;

use clap::Parser;

use cache::Cache;
use domain::DomainName;
use error::Error;
use lookup::{Answer, Resolver};
use record::Record;
use registry::Registry;

/// TLDs tried for a bare word such as `example`.
const BARE_WORD_TLDS: [&str; 5] = ["com", "net", "org", "info", "us"];

/// Look up domain registrations over RDAP, with caching
#[derive(Parser)]
#[command(
    version,
    arg_required_else_help = true,
    after_help = format!("Supported TLDs: {}", registry::supported_tlds())
)]
struct Cli {
    /// Look up again even if a cached answer exists
    #[arg(short, long)]
    force_refresh: bool,

    /// Print the raw JSON response (takes precedence over --summary)
    #[arg(short, long)]
    json: bool,

    /// Print only registration and expiry dates, one line per domain
    #[arg(short, long)]
    summary: bool,

    /// Where to keep cached answers [default: $XDG_CACHE_HOME/rdap or ~/.cache/rdap]
    #[arg(long, env = "RDAP_CACHE_DIR", value_name = "DIR", hide_env_values = true)]
    cache_dir: Option<PathBuf>,

    /// Domain names; a word without a dot is summarized under .com, .net, .org, .info and .us
    #[arg(required = true, value_name = "DOMAIN")]
    domains: Vec<String>,
}

#[derive(Clone, Copy)]
enum Format {
    Json,
    Summary,
    Details,
}

struct Query {
    domain: DomainName,
    registry: &'static Registry,
    format: Format,
}

impl Query {
    fn new(name: &str, format: Format) -> Result<Self, Error> {
        let domain: DomainName = name.parse()?;
        let registry = Registry::for_domain(&domain)?;
        Ok(Self {
            domain,
            registry,
            format,
        })
    }

    fn run(&self, resolver: &Resolver) -> Result<Vec<u8>, Error> {
        let answer = resolver.resolve(&self.domain, self.registry)?;
        let mut out = Vec::new();
        let written = match (answer, self.format) {
            (Answer::Unregistered, Format::Summary) => {
                render::summary(&mut out, &self.domain, None)
            }
            (Answer::Unregistered, _) => return Err(Error::NotFound(self.domain.clone())),
            (Answer::Registered(json), Format::Json) => render::json(&mut out, &json),
            (Answer::Registered(json), format) => {
                let record = Record::from_json(&json).map_err(|source| Error::Malformed {
                    url: self.registry.domain_url(&self.domain),
                    source,
                })?;
                if let Format::Summary = format {
                    render::summary(&mut out, &self.domain, Some(&record))
                } else {
                    render::details(&mut out, &self.domain, &record)
                }
            }
        };
        written.expect("writing to a Vec cannot fail");
        Ok(out)
    }
}

impl Cli {
    fn queries(&self) -> Vec<Result<Query, Error>> {
        let format = match (self.json, self.summary) {
            (true, _) => Format::Json,
            (false, true) => Format::Summary,
            (false, false) => Format::Details,
        };
        let mut queries = Vec::new();
        for name in &self.domains {
            if name.contains('.') {
                queries.push(Query::new(name, format));
            } else {
                let format = if self.json { format } else { Format::Summary };
                queries.extend(
                    BARE_WORD_TLDS.map(|tld| Query::new(&format!("{name}.{tld}"), format)),
                );
            }
        }
        queries
    }
}

fn default_cache_dir() -> PathBuf {
    env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|dir| dir.is_absolute())
        .or_else(|| Some(env::home_dir()?.join(".cache")))
        .unwrap_or_else(env::temp_dir)
        .join("rdap")
}

/// Runs the queries with one thread per registry, so that registries are
/// queried in parallel but none sees more than one request at a time. Results
/// are printed in the order asked, each as soon as its turn comes.
///
/// Returns whether every query succeeded.
fn run(queries: Vec<Result<Query, Error>>, resolver: &Resolver) -> io::Result<bool> {
    let mut by_registry: BTreeMap<&str, Vec<(usize, Query)>> = BTreeMap::new();
    let (tx, rx) = mpsc::channel();
    for (index, query) in queries.into_iter().enumerate() {
        match query {
            Ok(query) => by_registry
                .entry(query.registry.base_url)
                .or_default()
                .push((index, query)),
            Err(error) => tx.send((index, Err(error))).expect("receiver is alive"),
        }
    }

    thread::scope(|scope| {
        for batch in by_registry.into_values() {
            let tx = tx.clone();
            scope.spawn(move || {
                for (index, query) in batch {
                    if tx.send((index, query.run(resolver))).is_err() {
                        break; // Output was closed; nobody wants the rest.
                    }
                }
            });
        }
        drop(tx);
        print_in_order(rx)
    })
}

fn print_in_order(results: mpsc::Receiver<(usize, Result<Vec<u8>, Error>)>) -> io::Result<bool> {
    let mut stdout = io::stdout().lock();
    let mut waiting = BTreeMap::new();
    let mut next = 0;
    let mut all_ok = true;
    for (index, result) in results {
        waiting.insert(index, result);
        while let Some(result) = waiting.remove(&next) {
            next += 1;
            match result {
                Ok(text) => {
                    stdout.write_all(&text)?;
                    stdout.flush()?;
                }
                Err(error) => {
                    all_ok = false;
                    eprintln!("rdap: {error}");
                }
            }
        }
    }
    Ok(all_ok)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let queries = cli.queries();
    let cache_dir = cli.cache_dir.unwrap_or_else(default_cache_dir);
    let cache = match Cache::open(cache_dir) {
        Ok(cache) => cache,
        Err(error) => {
            eprintln!("rdap: {error}");
            return ExitCode::FAILURE;
        }
    };

    match run(queries, &Resolver::new(cache, cli.force_refresh)) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("rdap: {error}");
            ExitCode::FAILURE
        }
    }
}
