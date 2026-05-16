use std::path::PathBuf;

use chrono::DateTime;
use clap::Parser;
use colored::Colorize;
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;

#[derive(Parser)]
#[command(name = "oc-search", about = "Search OpenCode session history")]
struct Cli {
    /// The search term to look for
    query: String,

    /// Number of results to display
    #[arg(short, long, default_value_t = 10)]
    num: usize,

    /// Path to the OpenCode database
    #[arg(short, long)]
    db: Option<PathBuf>,
}

#[derive(Debug, Deserialize)]
struct PartData {
    #[allow(dead_code)]
    #[serde(rename = "type")]
    kind: String,
    text: Option<String>,
}

#[derive(Debug)]
struct SearchResult {
    session_id: String,
    session_title: String,
    directory: String,
    timestamp_ms: i64,
    snippet: String,
}

fn default_db_path() -> PathBuf {
    dirs::home_dir()
        .expect("could not determine home directory")
        .join(".local/share/opencode/opencode.db")
}

fn build_snippet(text: &str, query: &str, context_chars: usize) -> String {
    let lower_text = text.to_lowercase();
    let lower_query = query.to_lowercase();

    let Some(pos) = lower_text.find(&lower_query) else {
        return String::new();
    };

    let start = pos.saturating_sub(context_chars);
    let end = (pos + query.len() + context_chars).min(text.len());

    // Snap to char boundaries
    let start = text.floor_char_boundary(start);
    let end = text.ceil_char_boundary(end);

    let mut snippet = String::new();
    if start > 0 {
        snippet.push_str("...");
    }
    snippet.push_str(&text[start..end]);
    if end < text.len() {
        snippet.push_str("...");
    }

    // Collapse internal whitespace runs to a single space
    let collapsed: String = snippet.split_whitespace().collect::<Vec<_>>().join(" ");

    collapsed
}

fn highlight(text: &str, query: &str) -> String {
    let lower = text.to_lowercase();
    let lower_query = query.to_lowercase();
    let mut result = String::with_capacity(text.len());
    let mut cursor = 0;

    while let Some(pos) = lower[cursor..].find(&lower_query) {
        let abs_pos = cursor + pos;
        result.push_str(&text[cursor..abs_pos]);
        let matched = &text[abs_pos..abs_pos + query.len()];
        result.push_str(&matched.yellow().bold().to_string());
        cursor = abs_pos + query.len();
    }
    result.push_str(&text[cursor..]);
    result
}

fn search(
    db_path: &PathBuf,
    query: &str,
    limit: usize,
) -> Result<Vec<SearchResult>, Box<dyn std::error::Error>> {
    let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;

    // Use LIKE for case-insensitive search on the JSON text field.
    // We join part -> message -> session to get session metadata.
    let sql = r#"
        SELECT
            s.id,
            s.title,
            s.directory,
            p.time_created,
            p.data
        FROM part p
        JOIN message m ON p.message_id = m.id
        JOIN session s ON m.session_id = s.id
        WHERE json_extract(p.data, '$.type') = 'text'
          AND json_extract(p.data, '$.text') LIKE '%' || ?1 || '%'
        ORDER BY p.time_created DESC
    "#;

    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([query], |row| {
        Ok((
            row.get::<_, String>(0)?,
            row.get::<_, String>(1)?,
            row.get::<_, String>(2)?,
            row.get::<_, i64>(3)?,
            row.get::<_, String>(4)?,
        ))
    })?;

    let mut seen_sessions = std::collections::HashSet::new();
    let mut results = Vec::new();

    for row in rows {
        let (session_id, title, directory, timestamp_ms, data_json) = row?;

        // Deduplicate by session: show one match per session
        if !seen_sessions.insert(session_id.clone()) {
            continue;
        }

        let part_data: PartData = serde_json::from_str(&data_json)?;
        let text = part_data.text.unwrap_or_default();
        let snippet = build_snippet(&text, query, 80);

        results.push(SearchResult {
            session_id,
            session_title: title,
            directory,
            timestamp_ms,
            snippet,
        });

        if results.len() >= limit {
            break;
        }
    }

    Ok(results)
}

fn format_timestamp(ms: i64) -> String {
    DateTime::from_timestamp_millis(ms)
        .map(|dt| {
            dt.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|| "unknown".into())
}

fn main() {
    let cli = Cli::parse();
    let db_path = cli.db.unwrap_or_else(default_db_path);

    if !db_path.exists() {
        eprintln!(
            "{} database not found at {}",
            "error:".red().bold(),
            db_path.display()
        );
        std::process::exit(1);
    }

    match search(&db_path, &cli.query, cli.num) {
        Ok(results) => {
            if results.is_empty() {
                println!("No results found for {:?}", cli.query);
                return;
            }

            println!(
                "{} result(s) for {}\n",
                results.len().to_string().bold(),
                cli.query.yellow().bold()
            );

            for (i, r) in results.iter().enumerate() {
                println!(
                    "{}  {}  {}",
                    format!("[{}]", i + 1).dimmed(),
                    format_timestamp(r.timestamp_ms).cyan(),
                    r.session_title.bold(),
                );
                println!("    {}  {}", "session:".dimmed(), r.session_id,);
                println!("    {}      {}", "dir:".dimmed(), r.directory,);
                if !r.snippet.is_empty() {
                    println!(
                        "    {}    {}",
                        "match:".dimmed(),
                        highlight(&r.snippet, &cli.query),
                    );
                }
                println!();
            }
        }
        Err(e) => {
            eprintln!("{} {}", "error:".red().bold(), e);
            std::process::exit(1);
        }
    }
}
