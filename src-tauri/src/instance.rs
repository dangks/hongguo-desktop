use std::path::Path;

const SAME_BUILD_TOLERANCE_MS: u64 = 1_000;

fn normalized_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(&raw);
    stripped.replace('/', "\\").to_ascii_lowercase()
}

fn same_executable_path(left: &Path, right: &Path) -> bool {
    normalized_path(left) == normalized_path(right)
}

fn should_replace_existing(
    old_path: Option<&Path>,
    old_created_ms: Option<u64>,
    current_path: &Path,
    current_mtime_ms: Option<u64>,
) -> bool {
    let Some(old_path) = old_path else {
        return false;
    };
    if !same_executable_path(old_path, current_path) {
        return true;
    }
    match (old_created_ms, current_mtime_ms) {
        (Some(created), Some(mtime)) => mtime > created.saturating_add(SAME_BUILD_TOLERANCE_MS),
        _ => false,
    }
}

#[cfg(target_os = "windows")]
mod windows {
    use super::{should_replace_existing, Path};
    use std::time::{Duration, UNIX_EPOCH};

    type Handle = isize;

    const WM_QUIT: u32 = 0x0012;
    const PROCESS_TERMINATE: u32 = 0x0001;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const SYNCHRONIZE: u32 = 0x0010_0000;
    const WAIT_OBJECT_0: u32 = 0;
    const WINDOW_POLL_ATTEMPTS: usize = 50;
    const WINDOW_POLL_INTERVAL: Duration = Duration::from_millis(25);
    const QUIT_WAIT_MS: u32 = 2_500;
    const TERMINATE_WAIT_MS: u32 = 1_500;
    const REMOTE_THREAD_WAIT_ATTEMPTS: usize = 100;

    #[repr(C)]
    struct FileTime {
        low: u32,
        high: u32,
    }

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class_name: *const u16, window_name: *const u16) -> Handle;
        fn GetWindowThreadProcessId(window: Handle, process_id: *mut u32) -> u32;
        fn PostThreadMessageW(thread_id: u32, msg: u32, w_param: usize, l_param: isize) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn OpenMutexW(desired_access: u32, inherit_handle: i32, name: *const u16) -> Handle;
        fn OpenProcess(desired_access: u32, inherit_handle: i32, process_id: u32) -> Handle;
        fn QueryFullProcessImageNameW(
            process: Handle,
            flags: u32,
            exe_name: *mut u16,
            size: *mut u32,
        ) -> i32;
        fn GetProcessTimes(
            process: Handle,
            creation_time: *mut FileTime,
            exit_time: *mut FileTime,
            kernel_time: *mut FileTime,
            user_time: *mut FileTime,
        ) -> i32;
        fn WaitForSingleObject(handle: Handle, milliseconds: u32) -> u32;
        fn TerminateProcess(process: Handle, exit_code: u32) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn find_existing_window(class_name: &[u16], window_name: &[u16], mutex_name: &[u16]) -> Handle {
        let mutex = unsafe { OpenMutexW(SYNCHRONIZE, 0, mutex_name.as_ptr()) };
        if mutex == 0 {
            return 0;
        }
        unsafe {
            CloseHandle(mutex);
        }
        for attempt in 0..WINDOW_POLL_ATTEMPTS {
            let window = unsafe { FindWindowW(class_name.as_ptr(), window_name.as_ptr()) };
            if window != 0 {
                return window;
            }
            if attempt + 1 < WINDOW_POLL_ATTEMPTS {
                std::thread::sleep(WINDOW_POLL_INTERVAL);
            }
        }
        0
    }

    fn query_process_path(process: Handle) -> Option<std::path::PathBuf> {
        let mut buffer = vec![0u16; 32_768];
        let mut size = buffer.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut size) };
        if ok == 0 || size == 0 {
            return None;
        }
        buffer.truncate(size as usize);
        Some(std::path::PathBuf::from(String::from_utf16_lossy(&buffer)))
    }

    fn filetime_to_unix_ms(time: &FileTime) -> Option<u64> {
        let ticks = ((time.high as u64) << 32) | time.low as u64;
        let unix_100ns = ticks.checked_sub(116_444_736_000_000_000)?;
        Some(unix_100ns / 10_000)
    }

    fn query_process_creation_ms(process: Handle) -> Option<u64> {
        let mut creation = FileTime { low: 0, high: 0 };
        let mut exit = FileTime { low: 0, high: 0 };
        let mut kernel = FileTime { low: 0, high: 0 };
        let mut user = FileTime { low: 0, high: 0 };
        let ok =
            unsafe { GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) };
        if ok == 0 {
            return None;
        }
        filetime_to_unix_ms(&creation)
    }

    fn exe_mtime_ms(path: &Path) -> Option<u64> {
        let modified = std::fs::metadata(path).ok()?.modified().ok()?;
        let duration = modified.duration_since(UNIX_EPOCH).ok()?;
        u64::try_from(duration.as_millis()).ok()
    }

    fn wait_for_exit(process: Handle, milliseconds: u32) -> bool {
        unsafe { WaitForSingleObject(process, milliseconds) == WAIT_OBJECT_0 }
    }

    fn poll_window_closed(class_name: &[u16], window_name: &[u16]) -> bool {
        for attempt in 0..REMOTE_THREAD_WAIT_ATTEMPTS {
            if unsafe { FindWindowW(class_name.as_ptr(), window_name.as_ptr()) } == 0 {
                return true;
            }
            if attempt + 1 < REMOTE_THREAD_WAIT_ATTEMPTS {
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        false
    }

    pub fn replace_old_instance(identifier: &str) {
        let class_name = wide(&format!("{identifier}-sic"));
        let window_name = wide(&format!("{identifier}-siw"));
        let mutex_name = wide(&format!("{identifier}-sim"));

        let window = find_existing_window(&class_name, &window_name, &mutex_name);
        if window == 0 {
            return;
        }

        let mut process_id = 0u32;
        let thread_id = unsafe { GetWindowThreadProcessId(window, &mut process_id) };
        if thread_id == 0 || process_id == 0 {
            return;
        }

        let Ok(current_exe) = std::env::current_exe() else {
            return;
        };
        let current_mtime_ms = exe_mtime_ms(&current_exe);

        let process = unsafe {
            OpenProcess(
                SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_TERMINATE,
                0,
                process_id,
            )
        };
        if process == 0 {
            return;
        }

        let old_path = query_process_path(process);
        let old_created_ms = query_process_creation_ms(process);
        if !should_replace_existing(
            old_path.as_deref(),
            old_created_ms,
            &current_exe,
            current_mtime_ms,
        ) {
            unsafe {
                CloseHandle(process);
            }
            return;
        }

        let posted = unsafe { PostThreadMessageW(thread_id, WM_QUIT, 0, 0) } != 0;
        let mut exited = posted && wait_for_exit(process, QUIT_WAIT_MS);
        if !exited {
            unsafe {
                TerminateProcess(process, 1);
            }
            exited = wait_for_exit(process, TERMINATE_WAIT_MS);
        }
        if !exited && posted {
            poll_window_closed(&class_name, &window_name);
        }
        unsafe {
            CloseHandle(process);
        }
    }
}

pub fn replace_old_instance(identifier: &str) {
    #[cfg(target_os = "windows")]
    windows::replace_old_instance(identifier);
    #[cfg(not(target_os = "windows"))]
    {
        let _ = identifier;
    }
}

#[cfg(test)]
mod tests {
    use super::should_replace_existing;
    use std::path::Path;

    #[test]
    fn replaces_existing_instance_from_a_different_executable() {
        assert!(should_replace_existing(
            Some(Path::new(r"C:\old\release\v1.0.0\app.exe")),
            Some(1_000_000),
            Path::new(r"C:\new\release\v2.0.0\app.exe"),
            Some(2_000_000),
        ));
    }

    #[test]
    fn replaces_running_binary_when_same_path_was_rebuilt() {
        assert!(should_replace_existing(
            Some(Path::new(r"C:\app\release\v2.0.0\app.exe")),
            Some(2_000_000),
            Path::new(r"C:\app\release\v2.0.0\app.exe"),
            Some(2_005_000),
        ));
    }

    #[test]
    fn keeps_same_build_running_even_with_case_differences() {
        assert!(!should_replace_existing(
            Some(Path::new(r"\\?\c:\APP\release\v2.0.0\APP.exe")),
            Some(2_005_000),
            Path::new(r"C:\app\release\v2.0.0\app.exe"),
            Some(2_000_000),
        ));
        assert!(!should_replace_existing(
            Some(Path::new(r"C:\app\release\v2.0.0\app.exe")),
            Some(2_004_500),
            Path::new(r"C:\app\release\v2.0.0\app.exe"),
            Some(2_005_000),
        ));
    }

    #[test]
    fn does_not_replace_without_old_path() {
        assert!(!should_replace_existing(
            None,
            Some(1_000_000),
            Path::new(r"C:\new\app.exe"),
            Some(2_000_000),
        ));
    }
}
