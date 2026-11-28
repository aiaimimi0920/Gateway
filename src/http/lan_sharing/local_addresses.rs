//! Ask the OS for assigned interface addresses; do not infer ownership from private CIDRs or DNS.
use parking_lot::Mutex;
use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const INTERFACE_CACHE_TTL: Duration = Duration::from_secs(5);

pub(super) fn contains(ip: IpAddr) -> bool {
    static CACHE: OnceLock<Mutex<Option<(Instant, HashSet<IpAddr>)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(None));
    {
        let guard = cache.lock();
        if let Some((captured_at, ref addrs)) = *guard {
            if captured_at.elapsed() < INTERFACE_CACHE_TTL {
                return addrs.contains(&ip);
            }
        }
    }
    if let Some(addrs) = collect_interface_ips() {
        let hit = addrs.contains(&ip);
        *cache.lock() = Some((Instant::now(), addrs));
        hit
    } else {
        false
    }
}

#[cfg(windows)]
fn collect_interface_ips() -> Option<HashSet<IpAddr>> {
    use windows_sys::Win32::{
        NetworkManagement::IpHelper::{
            FreeMibTable, GetUnicastIpAddressTable, MIB_UNICASTIPADDRESS_TABLE,
        },
        Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC},
    };
    struct Table(*mut MIB_UNICASTIPADDRESS_TABLE);
    impl Drop for Table {
        fn drop(&mut self) {
            unsafe {
                FreeMibTable(self.0.cast());
            }
        }
    }
    let mut table = std::ptr::null_mut();
    // The API allocates the complete variable-length table; the guard frees it on every return.
    unsafe {
        if GetUnicastIpAddressTable(AF_UNSPEC, &mut table) != 0 || table.is_null() {
            return None;
        }
        let table = Table(table);
        let rows =
            std::slice::from_raw_parts((*table.0).Table.as_ptr(), (*table.0).NumEntries as usize);
        let mut out = HashSet::with_capacity(rows.len());
        for row in rows {
            match row.Address.si_family {
                AF_INET => {
                    out.insert(IpAddr::V4(Ipv4Addr::from(
                        row.Address.Ipv4.sin_addr.S_un.S_addr.to_ne_bytes(),
                    )));
                }
                AF_INET6 => {
                    out.insert(IpAddr::V6(Ipv6Addr::from(
                        row.Address.Ipv6.sin6_addr.u.Byte,
                    )));
                }
                _ => {}
            }
        }
        Some(out)
    }
}

#[cfg(unix)]
fn collect_interface_ips() -> Option<HashSet<IpAddr>> {
    struct Interfaces(*mut libc::ifaddrs);
    impl Drop for Interfaces {
        fn drop(&mut self) {
            unsafe {
                libc::freeifaddrs(self.0);
            }
        }
    }
    let mut head = std::ptr::null_mut();
    // getifaddrs owns this trusted OS list; inspect the family before casting each address.
    unsafe {
        if libc::getifaddrs(&mut head) != 0 {
            return None;
        }
        let _guard = Interfaces(head);
        let mut out = HashSet::new();
        let mut cursor = head;
        while let Some(entry) = cursor.as_ref() {
            if let Some(address) = entry.ifa_addr.as_ref() {
                match address.sa_family as i32 {
                    libc::AF_INET => {
                        out.insert(IpAddr::V4(Ipv4Addr::from(
                            (*(entry.ifa_addr as *const libc::sockaddr_in))
                                .sin_addr
                                .s_addr
                                .to_ne_bytes(),
                        )));
                    }
                    libc::AF_INET6 => {
                        out.insert(IpAddr::V6(Ipv6Addr::from(
                            (*(entry.ifa_addr as *const libc::sockaddr_in6))
                                .sin6_addr
                                .s6_addr,
                        )));
                    }
                    _ => {}
                }
            }
            cursor = entry.ifa_next;
        }
        Some(out)
    }
}

#[cfg(not(any(windows, unix)))]
fn collect_interface_ips() -> Option<HashSet<IpAddr>> {
    None
}
