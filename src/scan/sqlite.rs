//! Reads every text and binary cell of an app's database, whatever its tables are called in this version.

use crate::apps::is_login_table;
use anyhow::{Context, Result};
use rusqlite::types::{Value, ValueRef};
use rusqlite::{Connection, OpenFlags, params_from_iter};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// How to find a row again.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Id(i64),
    /// For tables without row numbers: the values of the primary key.
    Key(Vec<Value>),
}

#[derive(Clone, Debug)]
pub struct Table {
    pub name: Arc<str>,
    pub columns: Vec<Arc<str>>,
    /// Keys, and columns that point at other rows. They're read, but changing one would lose the row.
    pub fixed: Vec<Arc<str>>,
    /// Empty when rows have a number.
    pub key: Vec<String>,
    /// The app's own logins: read to count copies, never changed or shown.
    pub login: bool,
}

pub struct Cell<'a> {
    pub table: &'a Table,
    pub column: &'a Arc<str>,
    pub row: &'a Row,
    pub bytes: &'a [u8],
    pub is_text: bool,
    pub fixed: bool,
}

pub fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

pub fn open(path: &Path, write: bool) -> Result<Connection> {
    let flags = if write { OpenFlags::SQLITE_OPEN_READ_WRITE } else { OpenFlags::SQLITE_OPEN_READ_ONLY };
    let db = Connection::open_with_flags(path, flags | OpenFlags::SQLITE_OPEN_NO_MUTEX)?;
    db.busy_timeout(Duration::from_secs(4))?;
    // Everything is read once from front to back, so there's no use in keeping much of it.
    db.execute_batch("PRAGMA cache_size = -256")?;
    Ok(db)
}

/// The full-text search tables, and whether each keeps its own copy of the text.
pub fn search_tables(db: &Connection) -> Result<Vec<(String, bool)>> {
    let mut q = db.prepare("SELECT name, sql FROM sqlite_master WHERE type = 'table' AND sql LIKE 'CREATE VIRTUAL TABLE%'")?;
    let rows = q.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    let all: Vec<_> = rows.collect::<Result<_, _>>()?;
    Ok(all
        .into_iter()
        .filter(|(_, sql)| sql.to_lowercase().contains("using fts5"))
        .map(|(n, sql)| (n, !sql.replace(' ', "").contains("content=")))
        .collect())
}

/// Tables and the columns worth reading. Keys and columns other rows point at stay out, they're how rows find each other.
pub fn tables(db: &Connection) -> Result<Vec<Table>> {
    let search = search_tables(db)?;
    let mut q = db.prepare("SELECT name, COALESCE(sql, '') FROM sqlite_master WHERE type = 'table'")?;
    let all: Vec<(String, String)> = q.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<Result<_, _>>()?;
    let mut out = Vec::new();
    for (name, sql) in all {
        let virt = sql.to_uppercase().starts_with("CREATE VIRTUAL");
        let shadow = search
            .iter()
            .any(|(s, _)| name.strip_prefix(s.as_str()).is_some_and(|r| ["_data", "_idx", "_content", "_docsize", "_config"].contains(&r)));
        let own_text = search.iter().any(|(s, own)| *s == name && *own);
        if name.starts_with("sqlite_") || shadow || (virt && !own_text) {
            continue;
        }
        let cols: Vec<(String, i64)> =
            db.prepare(&format!("PRAGMA table_info({})", quote(&name)))?.query_map([], |r| Ok((r.get(1)?, r.get(5)?)))?.collect::<Result<_, _>>()?;
        let mut fixed: Vec<String> = cols.iter().filter(|c| c.1 > 0).map(|c| c.0.clone()).collect();
        let uniques: Vec<String> = db
            .prepare(&format!("PRAGMA index_list({})", quote(&name)))?
            .query_map([], |r| Ok((r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))?
            .filter_map(Result::ok)
            .filter(|i| i.1 == 1)
            .map(|i| i.0)
            .collect();
        for u in uniques {
            fixed.extend(
                db.prepare(&format!("PRAGMA index_info({})", quote(&u)))?
                    .query_map([], |r| r.get::<_, Option<String>>(2))?
                    .filter_map(|c| c.ok().flatten()),
            );
        }
        fixed.extend(
            db.prepare(&format!("PRAGMA foreign_key_list({})", quote(&name)))?.query_map([], |r| r.get::<_, String>(3))?.filter_map(Result::ok),
        );
        let numbered = db.prepare(&format!("SELECT rowid FROM {} LIMIT 0", quote(&name))).is_ok();
        let key = if numbered { vec![] } else { cols.iter().filter(|c| c.1 > 0).map(|c| c.0.clone()).collect() };
        let columns: Vec<Arc<str>> = cols.iter().filter(|c| !fixed.contains(&c.0)).map(|c| Arc::from(c.0.as_str())).collect();
        let fixed = cols.iter().filter(|c| fixed.contains(&c.0)).map(|c| Arc::from(c.0.as_str())).collect();
        out.push(Table { login: is_login_table(&name), name: name.into(), columns, fixed, key });
    }
    Ok(out)
}

/// The share of a table that part `n` of `of` reads: a range of row numbers. None when it isn't this part's turn. All
/// parts together read every row once.
fn share(db: &Connection, t: &Table, at: usize, n: i64, of: i64) -> Option<(i64, i64)> {
    const ALL: (i64, i64) = (i64::MIN, i64::MAX);
    let ends = |what: &str| db.query_row(&format!("SELECT {what}(rowid) FROM {}", quote(&t.name)), [], |r| r.get::<_, Option<i64>>(0)).ok().flatten();
    let numbered = of > 1 && t.key.is_empty();
    let (first, last) = if numbered { (ends("min").unwrap_or(0), ends("max").unwrap_or(0)) } else { (0, 0) };
    let step = last.saturating_sub(first) / of + 1;
    if step < 16 {
        // Not worth cutting up: the whole table goes to one of the parts.
        return (at as i64 % of == n).then_some(ALL);
    }
    // The first and the last part have no end, for rows that are added while this is reading.
    let from = if n == 0 { ALL.0 } else { first.saturating_add(n * step) };
    let to = if n + 1 == of { ALL.1 } else { first.saturating_add((n + 1) * step - 1) };
    Some((from, to))
}

/// Calls `f` for every cell with text or bytes in it, in part `n` of `of`. `f` says whether to go on.
pub fn cells(db: &Connection, (n, of): (i64, i64), mut f: impl FnMut(Cell) -> bool) -> Result<Vec<String>> {
    let mut trouble = Vec::new();
    for (at, t) in tables(db)?.into_iter().enumerate() {
        let Some(range) = share(db, &t, at, n, of) else { continue };
        let ids = if t.key.is_empty() { "rowid".to_string() } else { t.key.iter().map(|k| quote(k)).collect::<Vec<_>>().join(", ") };
        let all: Vec<&Arc<str>> = t.columns.iter().chain(&t.fixed).collect();
        let cols = all.iter().map(|c| quote(c)).collect::<Vec<_>>().join(", ");
        let read = (|| -> Result<bool> {
            let part = if range == (i64::MIN, i64::MAX) { "" } else { " WHERE rowid BETWEEN ?1 AND ?2" };
            let mut q = db.prepare(&format!("SELECT {ids}, {cols} FROM {}{part}", quote(&t.name)))?;
            let mut rows = if part.is_empty() { q.query([])? } else { q.query([range.0, range.1])? };
            let skip = t.key.len().max(1);
            while let Some(r) = rows.next()? {
                let row = if t.key.is_empty() { Row::Id(r.get(0)?) } else { Row::Key((0..skip).map(|i| r.get(i)).collect::<Result<_, _>>()?) };
                for (i, column) in all.iter().enumerate() {
                    let (bytes, is_text) = match r.get_ref(skip + i)? {
                        ValueRef::Text(b) => (b, true),
                        ValueRef::Blob(b) => (b, false),
                        _ => continue,
                    };
                    if bytes.len() >= 4 && !f(Cell { table: &t, column, row: &row, bytes, is_text, fixed: i >= t.columns.len() }) {
                        return Ok(false);
                    }
                }
            }
            Ok(true)
        })();
        match read {
            Ok(true) => {}
            Ok(false) => break,
            Err(e) => trouble.push(format!("table {}: {e:#}", t.name)),
        }
    }
    Ok(trouble)
}

/// One cell as it is right now, and whether it's text.
pub fn read_cell(db: &Connection, table: &Table, column: &str, row: &Row) -> Result<(Vec<u8>, bool)> {
    let (wher, values) = condition(table, row, 1);
    db.query_row(&format!("SELECT {} FROM {} WHERE {wher}", quote(column), quote(&table.name)), params_from_iter(values), |r| {
        Ok(match r.get_ref(0)? {
            ValueRef::Text(b) => (b.to_vec(), true),
            ValueRef::Blob(b) => (b.to_vec(), false),
            _ => (vec![], true),
        })
    })
    .with_context(|| format!("reading {}.{column}", table.name))
}

/// The WHERE part that picks one row, with its values numbered from `first`.
pub fn condition(table: &Table, row: &Row, first: usize) -> (String, Vec<Value>) {
    match row {
        Row::Id(n) => (format!("rowid = ?{first}"), vec![Value::Integer(*n)]),
        Row::Key(v) => {
            (table.key.iter().enumerate().map(|(i, k)| format!("{} IS ?{}", quote(k), first + i)).collect::<Vec<_>>().join(" AND "), v.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_parts_of_a_database_together_are_all_of_it() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE big(id INTEGER PRIMARY KEY, t TEXT); CREATE TABLE tiny(t TEXT); CREATE TABLE odd(k TEXT PRIMARY KEY, t TEXT) WITHOUT ROWID;
             CREATE TABLE none(t TEXT); CREATE VIRTUAL TABLE words USING fts5(t);
             WITH RECURSIVE n(i) AS (SELECT -500 UNION ALL SELECT i + 7 FROM n WHERE i < 9000) INSERT INTO big SELECT i, 'big number ' || i FROM n;
             INSERT INTO big VALUES(9223372036854775807, 'the last one'); INSERT INTO tiny VALUES('tiny one'); INSERT INTO odd VALUES('a key', 'odd one');
             INSERT INTO words SELECT t FROM big;",
        )
        .unwrap();
        let read = |n, of| {
            let mut out = Vec::new();
            cells(&db, (n, of), |c| {
                out.push(format!("{} {:?} {} {}", c.table.name, c.row, c.column, String::from_utf8_lossy(c.bytes)));
                true
            })
            .unwrap();
            out
        };
        let mut whole = read(0, 1);
        whole.sort();
        assert!(whole.len() > 2500);
        for of in [2, 3, 7] {
            let mut parts: Vec<String> = (0..of).flat_map(|n| read(n, of)).collect();
            parts.sort();
            assert_eq!(parts, whole);
        }
    }
}
