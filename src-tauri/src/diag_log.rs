//! 이슈 #270 진단용 파일 로그 - `diag-log` feature 빌드에서만 동작, 그 외에는 빈 함수
//!
//! 실행 파일 옆 `dm-note-log.txt`(쓰기 불가 시 임시 폴더)에 기동 단계·패닉·일반 로그를 남긴다.
//! 로거 초기화 전에도 쓸 수 있게 단계 기록은 파일에 직접 덧붙인다.

#[cfg(feature = "diag-log")]
mod imp {
    use std::fs::OpenOptions;
    use std::io::Write;
    use std::path::PathBuf;
    use std::sync::OnceLock;
    use std::time::{Instant, SystemTime, UNIX_EPOCH};

    const LOG_FILE_NAME: &str = "dm-note-log.txt";

    static START: OnceLock<Instant> = OnceLock::new();
    static PATH: OnceLock<Option<PathBuf>> = OnceLock::new();

    fn can_append(path: &PathBuf) -> bool {
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .is_ok()
    }

    pub fn log_path() -> Option<PathBuf> {
        PATH.get_or_init(|| {
            let beside_exe = std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(|dir| dir.join(LOG_FILE_NAME)));
            if let Some(path) = beside_exe.filter(can_append) {
                return Some(path);
            }
            let fallback = std::env::temp_dir().join(LOG_FILE_NAME);
            can_append(&fallback).then_some(fallback)
        })
        .clone()
    }

    pub fn mark(stage: &str) {
        let elapsed = START.get_or_init(Instant::now).elapsed().as_millis();
        let unix_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis())
            .unwrap_or(0);
        let Some(path) = log_path() else {
            return;
        };
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(
                file,
                "[diag][unix_ms {unix_ms}][+{elapsed}ms][pid {}] {stage}",
                std::process::id()
            );
        }
    }

    #[cfg(windows)]
    fn is_elevated() -> Option<bool> {
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::Security::{
            GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY,
        };
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

        unsafe {
            let mut token = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token).ok()?;
            let mut elevation = TOKEN_ELEVATION::default();
            let mut size = 0u32;
            let result = GetTokenInformation(
                token,
                TokenElevation,
                Some(&mut elevation as *mut _ as *mut _),
                std::mem::size_of::<TOKEN_ELEVATION>() as u32,
                &mut size,
            );
            let _ = CloseHandle(token);
            result.ok()?;
            Some(elevation.TokenIsElevated != 0)
        }
    }

    #[cfg(not(windows))]
    fn is_elevated() -> Option<bool> {
        None
    }

    pub fn start() {
        START.get_or_init(Instant::now);
        mark(&format!(
            "process start version={} exe={:?} args={:?} elevated={:?} cwd={:?}",
            env!("CARGO_PKG_VERSION"),
            std::env::current_exe().ok(),
            std::env::args().collect::<Vec<_>>(),
            is_elevated(),
            std::env::current_dir().ok(),
        ));

        // 기본 훅(표준 오류 출력)은 유지하고 앞에 파일 기록만 더한다
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let thread = std::thread::current();
            mark(&format!(
                "PANIC thread={:?}: {info}",
                thread.name().unwrap_or("<unnamed>")
            ));
            previous(info);
        }));
    }
}

#[cfg(feature = "diag-log")]
pub use imp::{log_path, mark, start};

#[cfg(not(feature = "diag-log"))]
#[inline(always)]
pub fn mark(_stage: &str) {}

#[cfg(not(feature = "diag-log"))]
#[inline(always)]
pub fn start() {}

#[cfg(not(feature = "diag-log"))]
#[inline(always)]
pub fn log_path() -> Option<std::path::PathBuf> {
    None
}
