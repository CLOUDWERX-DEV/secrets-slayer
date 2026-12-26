//! Masks secrets inside a database: all or nothing, checked before it's kept, and with the old pages cleared out.

use super::{Mark, blank, still_there};
use crate::json::same_shape;
use crate::scan::sqlite::{Row, condition, open, quote, read_cell, search_tables, tables};
use anyhow::{Result, bail};
use rusqlite::Connection;
use rusqlite::types::Value as Sql;
use serde_json::Value;
use std::path::Path;

pub struct CellMark {
    pub table: String,
    pub column: String,
    pub row: Row,
    pub mark: Mark,
}

/// What stayed, and a note when old copies may still be in the file's free space.
pub struct Outcome {
    pub stay: Vec<(usize, String)>,
    pub note: Option<String>,
}

pub fn wipe(path: &Path, marks: &[CellMark]) -> Result<Outcome> {
    let mut db = open(path, true)?;
    db.pragma_update(None, "secure_delete", true)?;
    let known = tables(&db)?;
    let mut stay = Vec::new();
    let mut changed = false;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let mut i = 0;
    while i < marks.len() {
        let same = |a: &CellMark, b: &CellMark| a.table == b.table && a.column == b.column && a.row == b.row;
        let n = marks[i..].iter().take_while(|m| same(m, &marks[i])).count();
        let (first, group) = (i, &marks[i..i + n]);
        i += n;
        let m = &group[0];
        let Some(t) = known.iter().find(|t| *t.name == *m.table && !t.login) else {
            stay.extend((first..first + n).map(|x| (x, "its table is gone".to_string())));
            continue;
        };
        let Ok((old, is_text)) = read_cell(&tx, t, &m.column, &m.row) else {
            stay.extend((first..first + n).map(|x| (x, "its row is gone".to_string())));
            continue;
        };
        let mut new = old.clone();
        for (k, g) in group.iter().enumerate() {
            let (a, b) = (g.mark.offset as usize, g.mark.offset as usize + g.mark.len);
            match old.get(a..b).filter(|now| still_there(&g.mark.secret, now)) {
                Some(now) => new[a..b].copy_from_slice(&blank(now)),
                None => stay.push((first + k, "the chat changed since the scan".into())),
            }
        }
        if new == old {
            continue;
        }
        if let Ok(before) = serde_json::from_slice::<Value>(&old)
            && !serde_json::from_slice::<Value>(&new).is_ok_and(|after| same_shape(&before, &after))
        {
            stay.extend((first..first + n).map(|x| (x, "masking it would break the record it's in".to_string())));
            continue;
        }
        let value = if is_text { Sql::Text(String::from_utf8(new)?) } else { Sql::Blob(new) };
        let (wher, mut values) = condition(t, &m.row, 2);
        values.insert(0, value);
        let sql = format!("UPDATE {} SET {} = ?1 WHERE {wher}", quote(&t.name), quote(&m.column));
        tx.execute(&sql, rusqlite::params_from_iter(values))?;
        changed = true;
    }
    if changed {
        let health: String = tx.query_row("PRAGMA quick_check(1)", [], |r| r.get(0))?;
        if health != "ok" {
            bail!("the database didn't pass its own check, so nothing in it was changed ({health})");
        }
    }
    tx.commit()?;
    Ok(Outcome { stay, note: scrub(&db).err().map(|e| format!("{e:#}")) })
}

/// Clears out the places a changed value can linger: the search index, free pages and the write-ahead log.
pub fn scrub(db: &Connection) -> Result<()> {
    for (t, _) in search_tables(db)? {
        db.execute_batch(&format!("INSERT INTO {0}({0}) VALUES('optimize')", quote(&t)))?;
    }
    db.execute_batch("VACUUM")?;
    let busy: i64 = db.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| r.get(0)).unwrap_or(0);
    if busy != 0 {
        bail!("another program is using it");
    }
    Ok(())
}
