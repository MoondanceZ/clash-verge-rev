use super::{Day, Usage};
use anyhow::{Result, ensure};
use rusqlite::{Connection, Transaction, params};
use std::{collections::BTreeSet, path::Path, time::Duration};

pub(super) struct Store(Connection);

pub(super) fn valid_date(key: &str) -> bool {
    key.len() == 10 && chrono::NaiveDate::parse_from_str(key, "%Y-%m-%d").is_ok()
}

impl Store {
    pub(super) fn open(folder: &Path) -> Result<Self> {
        let mut db = Connection::open(folder.join("traffic.db"))?;
        db.busy_timeout(Duration::from_millis(250))?;
        db.pragma_update_and_check(None, "journal_mode", "WAL", |row| row.get::<_, String>(0))?;
        db.pragma_update(None, "synchronous", "FULL")?;
        let version: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
        ensure!(version <= 1, "Unsupported traffic database version");
        if version == 0 {
            let tx = db.transaction()?;
            // An empty host denotes an app total.
            // Route 2 stores bytes that could not be attributed to either route.
            tx.execute_batch(
                "CREATE TABLE usage (
                    day TEXT NOT NULL, route INTEGER NOT NULL, app TEXT NOT NULL, host TEXT NOT NULL,
                    upload INTEGER NOT NULL, download INTEGER NOT NULL,
                    PRIMARY KEY(day, route, app, host)
                ) WITHOUT ROWID;",
            )?;
            tx.pragma_update(None, "user_version", 1)?;
            tx.commit()?;
        }
        Ok(Self(db))
    }

    pub(super) fn dates(&self) -> Result<BTreeSet<String>> {
        let mut query = self.0.prepare("SELECT DISTINCT day FROM usage")?;
        Ok(query
            .query_map([], |row| row.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }

    pub(super) fn read(&self, date: &str) -> Result<Day> {
        load(&self.0, date)
    }

    pub(super) fn save(&mut self, date: &str, day: &mut Day, gap_changed: bool) -> Result<()> {
        if day.changes.is_empty() && !gap_changed {
            return Ok(());
        }
        let tx = self.0.transaction()?;
        write(&tx, date, day, gap_changed)?;
        tx.commit()?;
        day.changes.clear();
        Ok(())
    }
}

fn write(tx: &Transaction<'_>, date: &str, day: &Day, gap_changed: bool) -> Result<()> {
    let mut upsert = tx.prepare_cached(
        "INSERT INTO usage(day, route, app, host, upload, download) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(day, route, app, host) DO UPDATE SET upload=excluded.upload, download=excluded.download
         WHERE upload != excluded.upload OR download != excluded.download",
    )?;
    if gap_changed {
        upsert.execute(params![
            date,
            2,
            "",
            "",
            day.unclassified.upload,
            day.unclassified.download
        ])?;
    }
    for (proxy, app, host) in &day.changes {
        let (apps, hosts) = if *proxy {
            (&day.proxy, &day.proxy_hosts)
        } else {
            (&day.direct, &day.direct_hosts)
        };
        let value = if host.is_empty() {
            apps.get(app)
        } else {
            hosts.get(app).and_then(|rows| rows.get(host))
        };
        if let Some(usage) = value {
            upsert.execute(params![date, proxy, app, host, usage.upload, usage.download])?;
        } else {
            // A late process match can move the last bytes away from UNKNOWN.
            tx.execute(
                "DELETE FROM usage WHERE day=?1 AND route=?2 AND app=?3 AND host=?4",
                params![date, proxy, app, host],
            )?;
        }
    }
    Ok(())
}

fn load(db: &Connection, date: &str) -> Result<Day> {
    let mut day = Day::default();
    let mut query = db.prepare_cached("SELECT route, app, host, upload, download FROM usage WHERE day=?1")?;
    let mut rows = query.query([date])?;
    while let Some(row) = rows.next()? {
        let usage = Usage {
            upload: row.get(3)?,
            download: row.get(4)?,
        };
        let (apps, hosts) = match row.get::<_, u8>(0)? {
            0 => (&mut day.direct, &mut day.direct_hosts),
            1 => (&mut day.proxy, &mut day.proxy_hosts),
            2 => {
                day.unclassified = usage;
                continue;
            }
            _ => anyhow::bail!("Invalid traffic route"),
        };
        let app = row.get::<_, String>(1)?;
        let host = row.get::<_, String>(2)?;
        if host.is_empty() {
            apps.insert(app, usage);
        } else {
            hosts.entry(app).or_default().insert(host, usage);
        }
    }
    Ok(day)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::traffic::{Baseline, UNKNOWN};

    #[test]
    fn incremental_retry_and_reopen() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("traffic-db-{}", nanoid::nanoid!()));
        std::fs::create_dir(&dir)?;
        let date = "2026-12-10";
        let mut store = Store::open(&dir)?;
        assert!(store.dates()?.is_empty());
        let mut day = store.read(date)?;
        let before = store.0.total_changes();
        store.save(date, &mut day, false)?;
        assert_eq!(store.0.total_changes(), before);

        let pending = Usage { upload: 7, download: 9 };
        day.charge(true, UNKNOWN, "host", pending);
        store.0.pragma_update(None, "query_only", true)?;
        assert!(store.save(date, &mut day, false).is_err());
        assert!(!day.changes.is_empty());
        store.0.pragma_update(None, "query_only", false)?;
        store.save(date, &mut day, false)?;
        assert_eq!(store.0.total_changes(), before + 2);
        day.identify(
            &Baseline {
                pending,
                proxy: true,
                host: "host".into(),
                ..Baseline::default()
            },
            "found.exe",
        );
        store.save(date, &mut day, false)?;
        assert_eq!(store.0.total_changes(), before + 6);
        drop(store);

        let restored = Store::open(&dir)?;
        assert!(restored.read(date)? == day);
        drop(restored);
        std::fs::remove_file(dir.join("traffic.db"))?;
        std::fs::remove_dir(dir)?;
        Ok(())
    }
}
