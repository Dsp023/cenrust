use crate::indexer::AppEntry;
use std::collections::HashSet;

#[cfg(windows)]
fn process_name_for_pid(pid: u32) -> String {
    use std::path::Path;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
        QueryFullProcessImageNameW,
    };
    use windows::core::PWSTR;

    struct ProcessGuard(HANDLE);
    impl Drop for ProcessGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    if pid == 0 {
        return "System Idle".to_string();
    }
    if pid == 4 {
        return "System".to_string();
    }

    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return format!("PID {pid}");
        };
        let guard = ProcessGuard(handle);
        let mut buf = vec![0u16; 512];
        let mut len = buf.len() as u32;
        if QueryFullProcessImageNameW(
            guard.0,
            PROCESS_NAME_WIN32,
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok()
        {
            let full = String::from_utf16_lossy(&buf[..len as usize]);
            if let Some(name) = Path::new(&full).file_name().and_then(|n| n.to_str()) {
                return name.to_string();
            }
        }
    }
    format!("PID {pid}")
}

#[cfg(windows)]
fn collect_listening_ports() -> Vec<(u16, u32)> {
    use windows::Win32::NetworkManagement::IpHelper::{
        GetExtendedTcpTable, MIB_TCP6TABLE_OWNER_PID, MIB_TCPTABLE_OWNER_PID,
        TCP_TABLE_OWNER_PID_LISTENER,
    };
    use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6};

    let mut found = Vec::new();
    let mut seen = HashSet::new();

    // IPv4 listeners
    let mut size = 0u32;
    unsafe {
        let _ = GetExtendedTcpTable(
            None,
            &mut size,
            true,
            AF_INET.0 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        );
    }
    if size > 0 {
        let mut buf = vec![0u8; size as usize];
        let status = unsafe {
            GetExtendedTcpTable(
                Some(buf.as_mut_ptr() as *mut _),
                &mut size,
                true,
                AF_INET.0 as u32,
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            )
        };
        if status == 0 {
            let table = unsafe { &*(buf.as_ptr() as *const MIB_TCPTABLE_OWNER_PID) };
            let rows = unsafe {
                std::slice::from_raw_parts(table.table.as_ptr(), table.dwNumEntries as usize)
            };
            for row in rows {
                let port = u16::from_be((row.dwLocalPort & 0xFFFF) as u16);
                let pid = row.dwOwningPid;
                if seen.insert((port, pid)) {
                    found.push((port, pid));
                }
            }
        }
    }

    // IPv6 listeners (catches Vite / Next.js / dev servers on [::1])
    let mut size6 = 0u32;
    unsafe {
        let _ = GetExtendedTcpTable(
            None,
            &mut size6,
            true,
            AF_INET6.0 as u32,
            TCP_TABLE_OWNER_PID_LISTENER,
            0,
        );
    }
    if size6 > 0 {
        let mut buf6 = vec![0u8; size6 as usize];
        let status = unsafe {
            GetExtendedTcpTable(
                Some(buf6.as_mut_ptr() as *mut _),
                &mut size6,
                true,
                AF_INET6.0 as u32,
                TCP_TABLE_OWNER_PID_LISTENER,
                0,
            )
        };
        if status == 0 {
            let table = unsafe { &*(buf6.as_ptr() as *const MIB_TCP6TABLE_OWNER_PID) };
            let rows = unsafe {
                std::slice::from_raw_parts(table.table.as_ptr(), table.dwNumEntries as usize)
            };
            for row in rows {
                let port = u16::from_be((row.dwLocalPort & 0xFFFF) as u16);
                let pid = row.dwOwningPid;
                if seen.insert((port, pid)) {
                    found.push((port, pid));
                }
            }
        }
    }

    found.sort_by_key(|(port, pid)| (*port, *pid));
    found
}

#[cfg(windows)]
pub fn search_listening_ports(query: &str, max_results: usize) -> Vec<AppEntry> {
    let filter = query.trim().to_lowercase();
    let ports = collect_listening_ports();
    let mut results = Vec::new();

    for (port, pid) in ports {
        let proc_name = process_name_for_pid(pid);
        let port_str = port.to_string();
        if !filter.is_empty()
            && !port_str.contains(&filter)
            && !proc_name.to_lowercase().contains(&filter)
            && !pid.to_string().contains(&filter)
        {
            continue;
        }

        results.push(AppEntry {
            id: format!("port:{port}:{pid}"),
            name: format!(":{port} — {proc_name}"),
            subtitle: format!("TCP LISTENING · PID {pid} · Press Enter twice to terminate"),
            launch_target: format!("{pid}|{proc_name}|{port}"),
            entry_type: "port_kill".to_string(),
            icon_png: None,
        });

        if results.len() >= max_results {
            break;
        }
    }

    if results.is_empty() {
        results.push(AppEntry {
            id: "port:empty".to_string(),
            name: if filter.is_empty() {
                "No listening TCP ports found".to_string()
            } else {
                format!("No listening port matching '{}'", query.trim())
            },
            subtitle: "Try typing 'port 3000' or 'kill 5173'".to_string(),
            launch_target: String::new(),
            entry_type: "port_kill".to_string(),
            icon_png: None,
        });
    }

    results
}

#[cfg(not(windows))]
pub fn search_listening_ports(_query: &str, _max_results: usize) -> Vec<AppEntry> {
    Vec::new()
}

#[cfg(windows)]
pub fn terminate_port_process(target: &str) -> Result<String, String> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_TERMINATE, TerminateProcess};

    struct ProcessGuard(HANDLE);
    impl Drop for ProcessGuard {
        fn drop(&mut self) {
            unsafe {
                let _ = CloseHandle(self.0);
            }
        }
    }

    let mut parts = target.splitn(3, '|');
    let pid: u32 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| "Invalid PID".to_string())?;
    let name = parts.next().unwrap_or("process");
    let port = parts.next().unwrap_or("?");

    if pid <= 4 {
        return Err("Refusing to terminate protected Windows system process.".to_string());
    }

    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, false, pid)
            .map_err(|err| format!("Access denied opening PID {pid} ({name}): {err}"))?;
        let guard = ProcessGuard(handle);
        TerminateProcess(guard.0, 1)
            .map_err(|err| format!("Failed to terminate PID {pid} ({name}): {err}"))?;
    }

    Ok(format!("Terminated {name} (PID {pid}) on port {port}"))
}

#[cfg(not(windows))]
pub fn terminate_port_process(_target: &str) -> Result<String, String> {
    Err("Port killer is only supported on Windows".to_string())
}
