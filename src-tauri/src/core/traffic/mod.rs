mod owners;
mod store;

use super::{handle::Handle, owner_identity};
use crate::utils::dirs;
use anyhow::{Context, Result};
use chrono::Utc;
use owners::Owners;
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::Path,
    time::Duration,
};
use tauri_plugin_mihomo::models::{Connection, Connections};

#[derive(Debug, Default, Clone, Copy, Serialize, PartialEq)]
struct Usage {
    upload: u64,
    download: u64,
}

impl Usage {
    fn add(&mut self, other: Self) {
        self.upload = self.upload.saturating_add(other.upload);
        self.download = self.download.saturating_add(other.download);
    }

    fn since(self, previous: Self) -> Self {
        Self {
            upload: self.upload.checked_sub(previous.upload).unwrap_or(self.upload),
            download: self.download.checked_sub(previous.download).unwrap_or(self.download),
        }
    }
}

type Totals = BTreeMap<String, Usage>;

#[derive(Default, PartialEq, Serialize)]
struct Day {
    #[serde(skip)]
    changes: BTreeSet<(bool, String, String)>,
    unclassified: Usage,
    proxy: Totals,
    direct: Totals,
    #[serde(rename = "proxyHosts")]
    proxy_hosts: BTreeMap<String, Totals>,
    #[serde(rename = "directHosts")]
    direct_hosts: BTreeMap<String, Totals>,
}

// Retain only the hostname or literal IP, never a request path, credentials or query.
fn destination(c: &Connection) -> String {
    let meta = &c.metadata;
    for field in [
        &meta.host,
        &meta.sniff_host,
        &meta.destination_ip,
        &meta.remote_destination,
    ] {
        let value = field.trim().trim_end_matches('.');
        if value.is_empty() {
            continue;
        }
        if let Ok(ip) = value.trim_matches(['[', ']']).parse::<std::net::IpAddr>() {
            if !ip.is_unspecified() {
                return ip.to_canonical().to_string();
            }
            continue;
        }
        let authority = value.split_once("://").map_or(value, |(_, rest)| rest);
        if let Ok(url) = reqwest::Url::parse(&format!("http://{authority}"))
            && let Some(host) = url.host_str()
        {
            let normalized = host.trim_matches(['[', ']']).trim_end_matches('.');
            if !normalized.is_empty() && normalized.len() <= 253 {
                return normalized.to_ascii_lowercase();
            }
        }
    }
    "未识别地址".to_owned()
}

const UNKNOWN: &str = "未识别";

#[derive(Default)]
struct Baseline {
    usage: Usage,
    app: Option<String>,
    // Only bytes charged to UNKNOWN for this connection and day may move later.
    pending: Usage,
    host: String,
    proxy: bool,
    retry: u8,
}

impl Day {
    fn mark_changed(&mut self, proxy: bool, app: &str, host: &str) {
        self.changes.insert((proxy, app.to_owned(), String::new()));
        self.changes.insert((proxy, app.to_owned(), host.to_owned()));
    }

    fn charge(&mut self, proxy: bool, app: &str, host: &str, delta: Usage) {
        self.mark_changed(proxy, app, host);
        let (apps, hosts) = if proxy {
            (&mut self.proxy, &mut self.proxy_hosts)
        } else {
            (&mut self.direct, &mut self.direct_hosts)
        };
        apps.entry(app.to_owned()).or_default().add(delta);
        hosts
            .entry(app.to_owned())
            .or_default()
            .entry(host.to_owned())
            .or_default()
            .add(delta);
    }

    fn identify(&mut self, entry: &Baseline, app: &str) {
        let (apps, hosts) = if entry.proxy {
            (&mut self.proxy, &mut self.proxy_hosts)
        } else {
            (&mut self.direct, &mut self.direct_hosts)
        };
        let Some(by_host) = hosts.get_mut(UNKNOWN) else { return };
        let delta = entry.pending;
        let sufficient = |u: &Usage| u.upload >= delta.upload && u.download >= delta.download;
        if !apps.get(UNKNOWN).is_some_and(sufficient) || !by_host.get(&entry.host).is_some_and(sufficient) {
            return;
        }
        let remove = |table: &mut Totals, key: &str| {
            if let Some(row) = table.get_mut(key) {
                row.upload -= delta.upload;
                row.download -= delta.download;
                if *row == Usage::default() {
                    table.remove(key);
                }
            }
        };
        remove(apps, UNKNOWN);
        remove(by_host, &entry.host);
        if by_host.is_empty() {
            hosts.remove(UNKNOWN);
        }
        self.mark_changed(entry.proxy, UNKNOWN, &entry.host);
        self.charge(entry.proxy, app, &entry.host, delta);
    }
}

// Manager totals and tracker rows are read at slightly different instants.
// Reconcile the whole continuous segment, not positive gaps on each tick.
#[derive(Default)]
struct Segment {
    measured: Usage,
    attributed: Usage,
    opening: Usage,
}

#[derive(Default)]
struct Counter {
    previous: Option<HashMap<String, Baseline>>,
    core: Option<Usage>,
    segment: Segment,
}

impl Counter {
    fn new_day(&mut self, day: &Day) {
        self.segment = Segment {
            opening: day.unclassified,
            ..Segment::default()
        };
        if let Some(rows) = &mut self.previous {
            for row in rows.values_mut() {
                row.pending = Usage::default();
            }
        }
    }

    fn sample(&mut self, connections: Vec<Connection>, total: Usage, day: &mut Day) {
        if let Some(old) = self.core
            && total.upload >= old.upload
            && total.download >= old.download
        {
            self.segment.measured.add(total.since(old));
        } else {
            // First observation, reconnect or core counter reset: never import old sessions.
            self.previous = None;
            self.new_day(day);
        }
        self.core = Some(total);
        let mut next = HashMap::with_capacity(connections.len());
        let mut owners = Owners::default();
        for c in connections {
            if c.id.is_empty() || next.contains_key(&c.id) {
                continue;
            }
            let proxy = match c.chains.first().map(|s| s.trim().to_ascii_uppercase()).as_deref() {
                None | Some("" | "REJECT" | "REJECT-DROP" | "PASS" | "COMPATIBLE") => continue,
                Some("DIRECT") => false,
                Some(_) => true,
            };
            let mut row = self
                .previous
                .as_mut()
                .and_then(|map| map.remove(&c.id))
                .unwrap_or_default();
            let usage = Usage {
                upload: c.upload,
                download: c.download,
            };
            let delta = usage.since(row.usage);
            row.usage = usage;
            if row.app.is_none() {
                let mut name = [&c.metadata.process, &c.metadata.process_path]
                    .into_iter()
                    .find_map(|s| {
                        Path::new(s.trim())
                            .file_name()?
                            .to_str()
                            .filter(|n| !n.trim().is_empty() && *n != UNKNOWN)
                            .map(str::to_owned)
                    });
                if name.is_none() {
                    if row.retry == 0 {
                        name = owners.lookup(&c.metadata);
                        row.retry = 4;
                    } else {
                        row.retry -= 1;
                    }
                }
                if let Some(app) = name {
                    if row.pending != Usage::default() {
                        day.identify(&row, &app);
                        row.pending = Usage::default();
                    }
                    row.app = Some(app);
                }
            }
            if self.previous.is_some() && delta != Usage::default() {
                let host = destination(&c);
                if row.app.is_none() {
                    if row.host != host || row.proxy != proxy {
                        row.pending = Usage::default();
                        row.host.clone_from(&host);
                        row.proxy = proxy;
                    }
                    row.pending.add(delta);
                }
                day.charge(proxy, row.app.as_deref().unwrap_or(UNKNOWN), &host, delta);
                self.segment.attributed.add(delta);
            }
            next.insert(c.id, row);
        }
        self.previous = Some(next);
        let Segment {
            measured,
            attributed,
            opening,
        } = &self.segment;
        let mut gap = *opening;
        gap.add(Usage {
            upload: measured.upload.saturating_sub(attributed.upload),
            download: measured.download.saturating_sub(attributed.download),
        });
        day.unclassified = gap;
    }
}

struct Ledger {
    store: store::Store,
    dates: BTreeSet<String>,
    date: String,
    day: Day,
    saved_gap: Usage,
    counter: Counter,
    status: serde_json::Value,
    save_failed: bool,
}

impl Ledger {
    fn open(folder: &Path) -> Result<Self> {
        let store = store::Store::open(folder)?;
        Ok(Self {
            dates: store.dates()?,
            store,
            date: String::new(),
            day: Day::default(),
            saved_gap: Usage::default(),
            counter: Counter::default(),
            status: serde_json::Value::Null,
            save_failed: false,
        })
    }

    fn flush(&mut self) -> Result<()> {
        let gap_changed = self.saved_gap != self.day.unclassified;
        let result = self.store.save(&self.date, &mut self.day, gap_changed);
        self.save_failed = result.is_err();
        result?;
        self.saved_gap = self.day.unclassified;
        Ok(())
    }

    fn record(&mut self, date: String, connections: Vec<Connection>, total: Usage) -> Result<()> {
        if self.date != date {
            self.flush()?;
            self.day = self.store.read(&date)?;
            self.saved_gap = self.day.unclassified;
            self.dates.insert(date.clone());
            self.date = date;
            self.counter.new_day(&self.day);
        }
        self.counter.sample(connections, total, &mut self.day);
        Ok(())
    }

    fn read(&self, name: &str) -> Result<serde_json::Value> {
        if name == "status" {
            let mut status = self.status.clone();
            if self.save_failed {
                status["message"] = "统计保存失败，正在重试".into();
            }
            return Ok(status);
        }
        anyhow::ensure!(store::valid_date(name), "Invalid traffic date");
        if name == self.date {
            return Ok(serde_json::to_value(&self.day)?);
        }
        Ok(serde_json::to_value(self.store.read(name)?)?)
    }
}

static LEDGER: parking_lot::Mutex<Option<Ledger>> = parking_lot::Mutex::new(None);

pub(crate) fn read(name: &str) -> Result<serde_json::Value> {
    LEDGER
        .lock()
        .as_ref()
        .context("Traffic database unavailable")?
        .read(name)
}

pub(crate) fn shutdown() {
    if let Some(mut ledger) = LEDGER.lock().take() {
        let _ = ledger.flush();
    }
}

fn flush() {
    if let Some(ledger) = LEDGER.lock().as_mut() {
        let _ = ledger.flush();
    }
}

async fn persist() {
    let mut timer = tokio::time::interval(Duration::from_secs(5));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    timer.tick().await;
    loop {
        timer.tick().await;
        let _ = tauri::async_runtime::spawn_blocking(flush).await;
    }
}

// Production and development services use different owner-scoped pipes. Only the collector
// can read the production pipe. Never send configuration or lifecycle commands to that core.
fn production_pipe() -> Option<String> {
    let key = clash_verge_service_ipc::owner_key(&owner_identity::current_owner_identity().ok()?);
    let names = [
        format!("verge-mihomo-production-{key}"),
        format!("verge-mihomo-sidecar-release-{key}"),
        "verge-mihomo".to_owned(),
    ];
    let pipes: Vec<_> = std::fs::read_dir(r"\\.\pipe\")
        .ok()?
        .flatten()
        .map(|entry| entry.file_name())
        .collect();
    names
        .into_iter()
        .find(|name| pipes.iter().any(|pipe| pipe == name.as_str()))
        .map(|name| format!(r"\\.\pipe\{name}"))
}

pub(crate) fn observing_existing_core() -> bool {
    cfg!(feature = "traffic-preview") && production_pipe().is_some()
}

enum Source {
    Internal,
    Existing(reqwest::Client),
}

impl Source {
    fn connect() -> Result<Self> {
        if cfg!(feature = "traffic-preview")
            && let Some(pipe) = production_pipe()
        {
            let client = reqwest::Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .windows_named_pipe(pipe)
                .timeout(Duration::from_secs(4))
                .build()?;
            return Ok(Self::Existing(client));
        }
        Ok(Self::Internal)
    }

    async fn sample(&self) -> Result<Connections> {
        match self {
            Self::Internal => Ok(Handle::mihomo().get_connections().await?),
            Self::Existing(client) => Ok(client
                .get("http://localhost/connections")
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?),
        }
    }
}

async fn collect() {
    let mut source = None;
    let mut last: Option<(std::time::Instant, u64, u64)> = None;
    let mut next_publish = std::time::Instant::now();
    loop {
        if Handle::global().is_exiting() {
            tokio::time::sleep(Duration::from_millis(250)).await;
            continue;
        }
        let result: Result<_> = async {
            if source.is_none() {
                source = Some(Source::connect()?);
            }
            let input = source.as_ref().context("No named pipe")?;
            let snapshot = tokio::time::timeout(Duration::from_secs(5), input.sample()).await??;
            Ok((snapshot, matches!(input, Source::Existing(_))))
        }
        .await;
        let delay = {
            let mut guard = LEDGER.lock();
            let Some(ledger) = guard.as_mut() else { return };
            let publish = std::time::Instant::now() >= next_publish;
            let mut active = 0;
            let mut live = None;
            let mut existing = false;
            let now = Utc::now();
            let message = match result {
                Ok((snapshot, attached)) => {
                    if attached && publish {
                        let instant = std::time::Instant::now();
                        let up = snapshot.upload_total;
                        let down = snapshot.download_total;
                        if let Some((time, prev_up, prev_down)) = last {
                            let seconds = instant.duration_since(time).as_secs_f64().max(0.001);
                            live = Some(serde_json::json!({
                                "up": (up.saturating_sub(prev_up) as f64 / seconds).round(),
                                "down": (down.saturating_sub(prev_down) as f64 / seconds).round(),
                                "upTotal": up, "downTotal": down, "inuse": snapshot.memory
                            }));
                        }
                        last = Some((instant, up, down));
                    }
                    let total = Usage {
                        upload: snapshot.upload_total,
                        download: snapshot.download_total,
                    };
                    let connections = snapshot.connections.unwrap_or_default();
                    existing = attached;
                    active = connections.len();
                    let date = (now + chrono::Duration::hours(8)).date_naive().to_string();
                    if ledger.record(date, connections, total).is_ok() {
                        ""
                    } else {
                        "统计文件读写失败，请检查目录权限和磁盘空间"
                    }
                }
                Err(_) => {
                    source = None;
                    last = None;
                    ledger.counter = Counter::default();
                    "等待本机内核，正在重连"
                }
            };
            if publish || !message.is_empty() {
                next_publish = std::time::Instant::now() + Duration::from_secs(1);
                ledger.status = serde_json::json!({"at": now.timestamp_millis(), "active":active, "message":message,"existing":existing, "dates":ledger.dates, "live":live});
            }
            // Increase resolution for short flows without multiplying disk writes.
            if !message.is_empty() {
                3000
            } else if active > 500 {
                500
            } else if active > 150 {
                250
            } else {
                125
            }
        };
        tokio::time::sleep(Duration::from_millis(delay)).await;
    }
}

pub(crate) fn start() -> Result<()> {
    let folder = dirs::app_home_dir()?.join("traffic");
    std::fs::create_dir_all(&folder)?;
    let ledger = Ledger::open(&folder)?;
    *LEDGER.lock() = Some(ledger);
    tauri::async_runtime::spawn(persist());
    tauri::async_runtime::spawn(collect());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(up: u64, down: u64) -> Vec<Connection> {
        ["Proxy", "DIRECT", "REJECT"]
            .map(|route| {
                let mut c = Connection {
                    id: route.to_owned(),
                    chains: vec![route.to_owned(), "Group".to_owned()],
                    upload: up,
                    download: down,
                    ..Connection::default()
                };
                c.metadata.process = "test.exe".to_owned();
                c.metadata.host = "Example.ORG.:443".to_owned();
                c
            })
            .into()
    }

    #[test]
    fn addresses_exclude_sensitive_url_parts_and_prior_totals() -> Result<()> {
        let mut day = Day::default();
        day.proxy.insert("test.exe".into(), bytes(200, 300));
        let mut counter = Counter::default();
        counter.sample(vec![], Usage::default(), &mut day);
        let mut flows = sample(7, 9);
        flows[0].metadata.host = "https://user:pass@Example.org/private?q=hidden".to_owned();
        flows[1].metadata.host.clear();
        flows[1].metadata.destination_ip = "2001:db8::1".to_owned();
        counter.sample(
            flows,
            Usage {
                upload: 14,
                download: 18,
            },
            &mut day,
        );
        assert_eq!(day.proxy["test.exe"].upload, 207);
        assert_eq!(day.proxy_hosts["test.exe"]["example.org"].upload, 7);
        assert_eq!(day.direct_hosts["test.exe"]["2001:db8::1"].download, 9);
        assert!(!serde_json::to_string(&day)?.contains("private"));
        Ok(())
    }

    fn bytes(upload: u64, download: u64) -> Usage {
        Usage { upload, download }
    }

    #[test]
    fn closed_flows_and_delayed_rows_reconcile_per_direction() {
        let mut d = Day::default();
        let mut c = Counter::default();
        c.sample(vec![], bytes(100, 200), &mut d);
        c.sample(vec![], bytes(131, 245), &mut d);
        assert_eq!(d.unclassified, bytes(31, 45));
        assert!(d.proxy.is_empty() && d.direct.is_empty());
        // A row can appear after its bytes were visible in the global count.
        c.sample(sample(10, 20), bytes(131, 245), &mut d);
        assert_eq!(d.unclassified, bytes(11, 5));
        c.sample(vec![], bytes(140, 250), &mut d);
        assert_eq!(d.unclassified, bytes(20, 10));
        // Core reset starts a fresh segment, preserving already recorded amounts.
        c.sample(sample(1, 1), bytes(2, 2), &mut d);
        c.sample(vec![], bytes(5, 6), &mut d);
        assert_eq!(d.unclassified, bytes(23, 14));
        let mut fresh = Day::default();
        c.new_day(&fresh);
        c.sample(vec![], bytes(7, 11), &mut fresh);
        assert_eq!(fresh.unclassified, bytes(2, 5));
    }

    #[test]
    fn late_owner_moves_only_its_own_day_and_connection() {
        let mut d = Day::default();
        let mut c = Counter::default();
        c.sample(vec![], Usage::default(), &mut d);
        let mut first = sample(4, 9);
        for row in &mut first {
            row.metadata.process.clear();
        }
        c.sample(first, bytes(8, 18), &mut d);
        assert_eq!(d.proxy[UNKNOWN], bytes(4, 9));
        let mut second = sample(5, 11);
        second[1].metadata.process.clear();
        c.sample(second, bytes(10, 22), &mut d);
        assert_eq!(d.proxy["test.exe"], bytes(5, 11));
        assert_eq!(d.proxy_hosts["test.exe"]["example.org"], bytes(5, 11));
        assert!(!d.proxy.contains_key(UNKNOWN) && !d.proxy_hosts.contains_key(UNKNOWN));
        assert_eq!(d.direct[UNKNOWN], bytes(5, 11));
        c.sample(sample(5, 11), bytes(10, 22), &mut d);
        assert_eq!(d.direct["test.exe"], bytes(5, 11));
        assert_eq!(d.unclassified, Usage::default());
    }

    #[test]
    fn restored_gap_and_new_usage_remain_separate() {
        let mut d = Day {
            unclassified: bytes(8, 2),
            ..Day::default()
        };
        let mut c = Counter::default();
        c.sample(sample(77, 12), bytes(3000, 4000), &mut d);
        c.sample(sample(78, 13), bytes(3002, 4005), &mut d);
        assert_eq!(d.unclassified, bytes(8, 5));
        assert_eq!(d.proxy["test.exe"], bytes(1, 1));
        assert_eq!(d.direct["test.exe"], bytes(1, 1));
    }

    #[cfg(not(feature = "verge-dev"))]
    #[tokio::test]
    #[ignore = "requires a running local Clash Verge service for the current user"]
    async fn service_pipe_read_only() -> Result<()> {
        use tauri_plugin_mihomo::{Mihomo, MihomoContext, models::Protocol};

        let path = dirs::sidecar_ipc_path()?;
        let path = dirs::path_to_str(&path)?.to_owned();
        let client = MihomoContext::build_client(&Protocol::LocalSocket, Some(&path))?;
        let core = Mihomo::new(MihomoContext::new(
            Protocol::LocalSocket,
            None,
            None,
            None,
            Some(path),
            Duration::from_secs(5),
            client,
        ));
        // Match the switch from the initial sidecar socket to service mode.
        core.update_socket_path(dirs::path_to_str(&dirs::ipc_path()?)?.to_owned())?;
        let mut counter = Counter::default();
        let mut day = Day::default();
        let mut first = None;
        for i in 0..=80 {
            let snapshot = tokio::time::timeout(Duration::from_secs(5), core.get_connections()).await??;
            first.get_or_insert(bytes(snapshot.upload_total, snapshot.download_total));
            counter.sample(
                snapshot.connections.unwrap_or_default(),
                Usage {
                    upload: snapshot.upload_total,
                    download: snapshot.download_total,
                },
                &mut day,
            );
            if i < 80 {
                tokio::time::sleep(Duration::from_millis(125)).await;
            }
        }
        let measured = counter
            .core
            .context("final snapshot")?
            .since(first.context("initial snapshot")?);
        let mut sum = day.unclassified;
        for u in day.proxy.values().chain(day.direct.values()) {
            sum.add(*u);
        }
        println!(
            "kernel {measured:?} accounted {sum:?} unclassified {:?}",
            day.unclassified
        );
        assert_eq!(sum, measured);
        for (apps, hosts) in [(&day.proxy, &day.proxy_hosts), (&day.direct, &day.direct_hosts)] {
            for (app, usage) in apps {
                let mut total = Usage::default();
                for value in hosts[app].values() {
                    total.add(*value);
                }
                assert_eq!(total, *usage);
            }
        }
        Ok(())
    }

    #[test]
    fn daily_deltas_and_restore() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("traffic-test-{}", nanoid::nanoid!()));
        std::fs::create_dir(&dir)?;
        let mut ledger = Ledger::open(&dir)?;
        let day1 = "2026-12-10";
        let day2 = "2026-12-11";
        ledger.record(
            day1.into(),
            sample(10, 15),
            Usage {
                upload: 20,
                download: 30,
            },
        )?;
        assert!(ledger.day.proxy.is_empty());
        ledger.record(
            day1.into(),
            sample(20, 18),
            Usage {
                upload: 40,
                download: 36,
            },
        )?;
        assert_eq!(
            ledger.day.proxy["test.exe"],
            Usage {
                upload: 10,
                download: 3
            }
        );
        assert_eq!(ledger.day.direct, ledger.day.proxy);
        assert_eq!(
            ledger.day.proxy_hosts["test.exe"]["example.org"],
            ledger.day.proxy["test.exe"]
        );
        assert_eq!(ledger.day.direct_hosts, ledger.day.proxy_hosts);
        ledger.record(
            day2.into(),
            sample(21, 22),
            Usage {
                upload: 42,
                download: 44,
            },
        )?;
        assert_eq!(ledger.day.proxy["test.exe"], Usage { upload: 1, download: 4 });
        ledger.flush()?;
        drop(ledger);
        let mut restored = Ledger::open(&dir)?;
        restored.record(
            day2.into(),
            sample(50, 66),
            Usage {
                upload: 100,
                download: 132,
            },
        )?;
        restored.record(
            day2.into(),
            sample(2, 70),
            Usage {
                upload: 104,
                download: 140,
            },
        )?;
        assert_eq!(restored.day.proxy["test.exe"], Usage { upload: 3, download: 8 });
        assert_eq!(
            restored.day.proxy_hosts["test.exe"]["example.org"],
            restored.day.proxy["test.exe"]
        );
        restored.flush()?;
        assert!(restored.store.read(day2)? == restored.day);
        assert_eq!(restored.store.read(day1)?.proxy["test.exe"], bytes(10, 3));
        drop(restored);
        std::fs::remove_file(dir.join("traffic.db"))?;
        std::fs::remove_dir(dir)?;
        Ok(())
    }
}
