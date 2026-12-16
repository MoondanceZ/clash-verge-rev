use std::{
    collections::HashMap,
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    path::Path,
};
use tauri_plugin_mihomo::models::{ConnectionMetaData, Network};
use windows_sys::Win32::{
    Foundation::{CloseHandle, ERROR_INSUFFICIENT_BUFFER, INVALID_HANDLE_VALUE},
    NetworkManagement::IpHelper::{
        GetExtendedTcpTable, GetExtendedUdpTable, TCP_TABLE_OWNER_PID_ALL, UDP_TABLE_OWNER_PID,
    },
    System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    },
    System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
};

type Endpoint = (IpAddr, u16);

#[derive(Default)]
struct Table {
    local: HashMap<Endpoint, u32>,
    exact: HashMap<(Endpoint, Endpoint), u32>,
}

fn remember<K: Eq + std::hash::Hash>(map: &mut HashMap<K, u32>, key: K, pid: u32) {
    map.entry(key)
        .and_modify(|old| {
            if *old != pid {
                *old = 0;
            }
        })
        .or_insert(pid);
}

impl Table {
    fn owner(&self, local: Endpoint, remote: Option<Endpoint>, udp: bool) -> Option<u32> {
        let mut pid = remote
            .and_then(|peer| self.exact.get(&(local, peer)))
            .or_else(|| self.local.get(&local))
            .copied();
        if udp {
            let wildcard = if local.0.is_ipv6() {
                IpAddr::V6(Ipv6Addr::UNSPECIFIED)
            } else {
                IpAddr::V4(Ipv4Addr::UNSPECIFIED)
            };
            if let Some(&other) = self.local.get(&(wildcard, local.1)) {
                if pid.is_some_and(|p| p != other) {
                    return None;
                }
                pid = Some(other);
            }
        }
        pid.filter(|p| *p != 0)
    }
}

#[derive(Default)]
pub(super) struct Owners {
    tables: HashMap<(bool, bool), Table>,
    names: HashMap<u32, Option<String>>,
    processes: Option<HashMap<u32, String>>,
}

impl Owners {
    pub(super) fn lookup(&mut self, meta: &ConnectionMetaData) -> Option<String> {
        let udp = match meta.network {
            Network::TCP => false,
            Network::UDP => true,
            _ => return None,
        };
        let ip = meta.source_ip.parse::<IpAddr>().ok()?.to_canonical();
        let v6 = ip.is_ipv6();
        let port = meta.source_port.parse::<u16>().ok()?;
        let table = self.tables.entry((udp, v6)).or_insert_with(|| socket_table(udp, v6));
        let remote = meta
            .destination_ip
            .parse::<IpAddr>()
            .ok()
            .zip(meta.destination_port.parse::<u16>().ok())
            .map(|(addr, p)| (addr.to_canonical(), p));
        let pid = table.owner((ip, port), remote, udp)?;
        let direct = self.names.entry(pid).or_insert_with(|| process_name(pid));
        direct
            .clone()
            .or_else(|| self.processes.get_or_insert_with(process_list).get(&pid).cloned())
    }
}

// Some service processes deny direct image queries. The system process list
// supplies just a basename; the snapshot never survives this sampling pass.
fn process_list() -> HashMap<u32, String> {
    let mut names = HashMap::new();
    // SAFETY: PROCESSENTRY32W has its required size set and the snapshot is closed below.
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return names;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..std::mem::zeroed()
        };
        let mut valid = Process32FirstW(snapshot, &mut entry);
        while valid != 0 {
            let len = entry
                .szExeFile
                .iter()
                .position(|&ch| ch == 0)
                .unwrap_or(entry.szExeFile.len());
            if len > 0 {
                names.insert(entry.th32ProcessID, String::from_utf16_lossy(&entry.szExeFile[..len]));
            }
            valid = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
    }
    names
}

fn process_name(pid: u32) -> Option<String> {
    let mut buf = vec![0u16; 32768];
    let mut len = buf.len() as u32;
    // SAFETY: only query access is requested, the buffer length is in WCHARs.
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let result = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut len);
        CloseHandle(handle);
        if result == 0 {
            return None;
        }
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    Some(Path::new(&path).file_name()?.to_string_lossy().into_owned())
}

fn socket_table(udp: bool, v6: bool) -> Table {
    let mut table = Table::default();
    let family = if v6 { 23 } else { 2 };
    let query = |ptr, len: &mut u32| unsafe {
        // The first call requests the buffer size. The second uses a DWORD-aligned buffer.
        if udp {
            GetExtendedUdpTable(ptr, len, 0, family, UDP_TABLE_OWNER_PID, 0)
        } else {
            GetExtendedTcpTable(ptr, len, 0, family, TCP_TABLE_OWNER_PID_ALL, 0)
        }
    };
    let mut size = 0;
    if query(std::ptr::null_mut(), &mut size) != ERROR_INSUFFICIENT_BUFFER {
        return table;
    }
    size = size.saturating_add(4096);
    let mut buffer = vec![0u32; (size as usize).div_ceil(4)];
    if query(buffer.as_mut_ptr().cast(), &mut size) != 0 {
        return table;
    }
    // MIB_{TCP,UDP}[6]ROW_OWNER_PID fields are DWORDs, with network-order ports.
    let (stride, start, port) = match (udp, v6) {
        (false, false) => (6, 1, 2),
        (false, true) => (14, 0, 5),
        (true, false) => (3, 0, 1),
        (true, true) => (7, 0, 5),
    };
    for row in buffer[1..].chunks_exact(stride).take(buffer[0] as usize) {
        let address = |row: &[u32]| {
            if v6 {
                let mut octets = [0u8; 16];
                for (bytes, value) in octets.chunks_exact_mut(4).zip(row) {
                    bytes.copy_from_slice(&value.to_ne_bytes());
                }
                IpAddr::V6(Ipv6Addr::from(octets))
            } else {
                IpAddr::V4(Ipv4Addr::from(row[0].to_ne_bytes()))
            }
        };
        let key = (address(&row[start..]), u16::from_be(row[port] as u16));
        let pid = row[stride - 1];
        if pid == 0 {
            continue;
        } // TIME_WAIT rows no longer have an owner.
        remember(&mut table.local, key, pid);
        if !udp {
            let peer = (
                address(&row[port + 1..]),
                u16::from_be(row[if v6 { 11 } else { 4 }] as u16),
            );
            remember(&mut table.exact, (key, peer), pid);
        }
    }
    table
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguous_ports_need_the_remote_endpoint() {
        let local = (IpAddr::V4(Ipv4Addr::LOCALHOST), 55000);
        let remote = (IpAddr::V4(Ipv4Addr::LOCALHOST), 443);
        let mut table = Table::default();
        remember(&mut table.local, local, 18);
        remember(&mut table.local, local, 22);
        remember(&mut table.exact, (local, remote), 18);
        assert_eq!(table.owner(local, None, false), None);
        assert_eq!(table.owner(local, Some(remote), false), Some(18));
        remember(&mut table.exact, (local, remote), 22);
        assert_eq!(table.owner(local, Some(remote), false), None);
    }

    #[test]
    fn local_tcp_and_udp_owners() -> std::io::Result<()> {
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        let tcp = std::net::TcpStream::connect(listener.local_addr()?)?;
        let udp = std::net::UdpSocket::bind("0.0.0.0:0")?;
        let expected = process_name(std::process::id());
        assert!(expected.is_some());
        assert_eq!(process_list().get(&std::process::id()), expected.as_ref());
        for (network, addr) in [(Network::TCP, tcp.local_addr()?), (Network::UDP, udp.local_addr()?)] {
            let meta = ConnectionMetaData {
                network,
                source_ip: "127.0.0.1".into(),
                source_port: addr.port().to_string(),
                ..ConnectionMetaData::default()
            };
            assert_eq!(Owners::default().lookup(&meta), expected);
        }
        Ok(())
    }
}
