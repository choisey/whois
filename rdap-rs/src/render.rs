use std::io::{self, Write};

use serde_json::{Map, Value};

use crate::domain::DomainName;
use crate::record::Record;

/// Width of the padded domain suffix, dot included, that lines up the dates of
/// the same name under different TLDs.
const SUFFIX_WIDTH: usize = 7;

pub fn json(out: &mut impl Write, json: &Map<String, Value>) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, json)?;
    writeln!(out)
}

/// One line per domain; `None` means the domain is unregistered.
pub fn summary(
    out: &mut impl Write,
    domain: &DomainName,
    record: Option<&Record>,
) -> io::Result<()> {
    let label_width = domain.as_str().len() - domain.suffix().len() - 1;
    let width = label_width + SUFFIX_WIDTH;
    match record {
        None => writeln!(out, "{domain:width$} *** available ***"),
        Some(record) => {
            let date = |action| record.event_date(action).unwrap_or("unknown");
            writeln!(
                out,
                "{domain:width$} {:10} {}",
                date("registration"),
                date("expiration")
            )
        }
    }
}

pub fn details(out: &mut impl Write, domain: &DomainName, record: &Record) -> io::Result<()> {
    let name = record.ldh_name.as_deref().unwrap_or(domain.as_str());
    writeln!(out, "Domain Name: {name}")?;
    if !record.status.is_empty() {
        writeln!(out, "Status: {}", record.status.join(", "))?;
    }

    let events = record
        .events
        .iter()
        .map(|e| format!("{}: {}", e.action, e.timestamp));
    section(out, "Important Dates", events)?;

    let nameservers = record.nameservers.iter().filter_map(|n| n.ldh_name.clone());
    section(out, "Name Servers", nameservers)?;

    let entities = record
        .entities
        .iter()
        .filter_map(|e| Some(format!("{}: {}", e.roles.join(", "), e.name()?)));
    section(out, "Entities", entities)
}

fn section(
    out: &mut impl Write,
    title: &str,
    lines: impl Iterator<Item = String>,
) -> io::Result<()> {
    let mut lines = lines.peekable();
    if lines.peek().is_some() {
        writeln!(out, "\n{title}:")?;
    }
    lines.try_for_each(|line| writeln!(out, "  {line}"))
}
