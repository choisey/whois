# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Project Overview

This repository contains two bash-based domain lookup tools with caching support:
- **whois**: Traditional WHOIS protocol lookup using raw TCP connections (port 43)
- **rdap**: Modern RDAP (Registration Data Access Protocol) lookup using HTTPS/JSON

Both tools provide domain name registration information with support for multiple TLDs and intelligent caching to reduce redundant queries.

## Commands

### Running the WHOIS Tool
```bash
./whois [options] <domain-name> [<domain-name> ...]
```

**Options:**
- `-f, --force-refresh`: Force a new lookup bypassing cached data
- `-r, --registrar`: Query registrar's whois server (.com and .net only)
- `-s, --summary`: Show only registration and expiry dates (brief output)
- `-h, --help`: Display help message

**Examples:**
```bash
./whois example.com                     # Show full WHOIS data
./whois -s example.com example.org      # Show summary for multiple domains
./whois -frs example.com                # Combine flags: force refresh, registrar, summary
```

### Running the RDAP Tool
```bash
./rdap [options] <domain-name> [<domain-name> ...]
```

**Options:**
- `-f, --force-refresh`: Force a new lookup bypassing cached data
- `-j, --json`: Output raw JSON response
- `-s, --summary`: Show only registration and expiry dates (brief output)
- `-h, --help`: Display help message

**Examples:**
```bash
./rdap example.com                      # Show formatted RDAP data
./rdap -j example.com                   # Show raw JSON response
./rdap -s example.com example.org       # Show summary for multiple domains
./rdap -fjs example.com                 # Combine flags: force refresh, json, summary
```

## Architecture

### Main Components

**whois script** (`/whois`): Single bash script for traditional WHOIS lookups with these key sections:

1. **Argument Parsing** (lines 32-77): Converts long options to short options, processes flags using getopts
2. **Configuration** (lines 89-133): Associative arrays defining:
   - `WHOIS_SERVERS`: Maps TLDs to their authoritative WHOIS servers
   - `QUERY_PREFIXES`: Special query prefixes (e.g., "=" for .com/.net thick whois)
   - `RATE_LIMITS`: Daily query limits per TLD (e.g., .kr=200, .org=200)
3. **Domain Processing Loop** (lines 144-355): Main logic for each domain
4. **Cache Management** (`~/.cache/whois/`): Stores raw WHOIS responses as files named after domains

**rdap script** (`/rdap`): Modern RDAP implementation querying via HTTPS/JSON:

1. **Argument Parsing**: Similar structure to whois but with `-j/--json` option instead of `-r/--registrar`
2. **Configuration**: Associative arrays defining:
   - `RDAP_SERVERS`: Maps TLDs to their RDAP base URLs (e.g., https://rdap.verisign.com/com/v1)
   - `RATE_LIMITS`: Same rate limiting structure as whois
3. **Protocol Difference**: Uses `curl` with HTTPS GET requests to RDAP endpoints instead of raw TCP
4. **Response Format**: JSON responses parsed with `jq` for formatted output or date extraction
5. **Cache Management** (`~/.cache/rdap/` by default; override with `--cache-dir` or `RDAP_CACHE_DIR`): Stores JSON responses as files named after domains

### Key Features

#### Shared Features (both tools)

**Auto-query for words without TLD**: When a domain has no dot, automatically queries .com, .net, .org, and .us with summary mode.

**Multi-level TLD Support**: Handles complex TLDs like .ac.uk, .gov.uk, .co.kr by detecting second-level domain patterns.

**Rate Limiting**: Prevents blocking by counting cached queries per day for TLDs with limits. Uses `find` with `-ctime -1` to count recent queries.

#### WHOIS-Specific Features

**Registrar Lookup** (whois lines 229-259): For .com/.net domains, extracts "Registrar WHOIS Server" from registry response and optionally performs secondary lookup with `-r` flag. Creates subdirectory `registrar-<server>-cache/` for registrar-specific caches.

**Date Parsing** (whois lines 262-304): TLD-specific regex patterns extract registration and expiry dates from varied WHOIS response formats:
- .com/.net: "Creation Date:" and "Registry Expiry Date:"
- .edu: "Domain record activated:" and "Domain expires:" with month name conversion
- .uk: "Registered on:" and "Expiry date:" with ordinal suffix removal
- .kr: Korean format with ". " separators

#### RDAP-Specific Features

**JSON Response Handling**: RDAP returns structured JSON, making parsing more reliable than text-based WHOIS. Uses `jq` for JSON processing when available.

**Formatted Output** (`format_rdap_json` function): Extracts and displays key information from JSON in human-readable format including domain status, important dates, nameservers, and entity information.

**Date Extraction** (`extract_date_from_json` function): Extracts dates from standardized RDAP event objects (e.g., "registration", "expiration") which are consistent across TLDs unlike WHOIS.

**Raw JSON Output**: The `-j/--json` flag outputs the complete RDAP response, useful for programmatic processing or debugging.

### Cache Structure

**WHOIS caching:**
- Primary cache: `~/.cache/whois/<domain>` - stores raw registry WHOIS response (plain text)
- Registrar cache: `~/.cache/whois/registrar-<server>-cache/<domain>` - stores optional registrar-specific response

**RDAP caching:**
- Primary cache: `~/.cache/rdap/<domain>` - stores JSON RDAP response
- No secondary registrar lookup needed (RDAP responses are comprehensive)

Cache files are named by domain and persist until manually deleted or force-refreshed with `-f` flag.

### Supported TLDs

Core TLDs: .com, .net, .org, .biz, .us, .uk, .gov, .edu, .kr, .mobi, .tv, .ai, .io, .ws, .bz

Multi-level TLDs: .ac.uk, .gov.uk, .co.kr, .or.kr, .ne.kr, .pe.kr, .go.kr, .re.kr, .ac.kr, .hs.kr, .ms.kr, .es.kr, .sc.kr, .kg.kr, .mil.kr

## Implementation Notes

### Adding New TLD Support

**For WHOIS (`/whois`):**
1. Add WHOIS server to `WHOIS_SERVERS` array (line 90)
2. Add query prefix to `QUERY_PREFIXES` if needed (line 124)
3. Add rate limit to `RATE_LIMITS` if registry has restrictions (line 130)
4. Add date parsing logic in summary mode (lines 266-304) and update help text (line 26)

**For RDAP (`/rdap`):**
1. Add RDAP base URL to `RDAP_SERVERS` array
2. Add rate limit to `RATE_LIMITS` if registry has restrictions
3. RDAP date extraction is standardized (uses "registration" and "expiration" events)
4. Update help text to reflect new TLD support

### Date Parsing Complexity

**WHOIS:** Each TLD registry returns dates in different formats. When adding new TLD support, examine cached response format and add appropriate sed/grep patterns to extract dates in YYYY-MM-DD format. The `convert_month_to_number()` helper function (lines 136-142) converts three-letter month names to numbers.

**RDAP:** Date parsing is standardized across TLDs. RDAP responses use JSON with consistent event structures containing ISO 8601 timestamps. The `extract_date_from_json()` function handles all TLDs uniformly by looking for "registration" and "expiration" event types.

### Protocol Differences

**WHOIS:**
- Uses raw TCP connection to port 43 via `nc` (netcat)
- Sends domain query with optional prefix (e.g., "=example.com")
- Receives unstructured plain text response
- Requires TLD-specific parsing patterns

**RDAP:**
- Uses HTTPS GET requests via `curl`
- URL format: `{BASE_URL}/domain/{domain}` (e.g., https://rdap.verisign.com/com/v1/domain/example.com)
- Receives structured JSON response with standardized fields
- Uses `jq` for JSON parsing (gracefully degrades if not available)

### Error Handling

Both scripts validate at multiple levels:
- Domain name format validation
- TLD support check
- Rate limit enforcement
- Empty response detection
- Network failure handling

All errors are written to stderr with descriptive messages that explain the issue and suggest resolution.
