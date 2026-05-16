# oc-search

A command-line tool for searching [OpenCode](https://opencode.ai) session history. Queries the local SQLite database where OpenCode stores conversation data, returning results grouped by session with highlighted matching snippets.

## Requirements

- Rust toolchain (install via [rustup](https://rustup.rs/))

## Installation

```bash
cargo install --path .
```

This builds and installs the `oc-search` binary.

## Usage

```
oc-search <QUERY> [OPTIONS]
```

### Options

| Flag | Description | Default |
|---|---|---|
| `-n, --num <N>` | Number of results to display | 10 |
| `-d, --db <PATH>` | Path to OpenCode SQLite database | `~/.local/share/opencode/opencode.db` |

### Examples

```bash
oc-search "terraform module"          # Search for a term
oc-search -n 5 "database migration"   # Limit to 5 results
oc-search --db /other/path.db "query" # Use a different database
```

The database is opened read-only, so it is safe to run against a live OpenCode instance.

## License

This project is licensed under either of

 * MIT license ([LICENSE-MIT](LICENSE-MIT) or
   https://opensource.org/licenses/MIT)
 * Apache License, Version 2.0, ([LICENSE-APACHE](LICENSE-APACHE) or
   https://www.apache.org/licenses/LICENSE-2.0)
