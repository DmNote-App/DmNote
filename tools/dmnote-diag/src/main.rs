//! 이슈 #270 진단 도구
//!
//! 관리자 권한 없이 실행되어 환경 정보를 모으고, 같은 폴더의 진단 빌드
//! (`dm-note-noadmin.exe`, `dm-note.exe`)를 여러 방식으로 실행해 결과를 `diag-log.txt`에 남긴다.

use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const LOG_FILE_NAME: &str = "diag-log.txt";
const APP_LOG_FILE_NAME: &str = "dm-note-log.txt";
const ADMIN_EXE: &str = "dm-note.exe";
const NO_ADMIN_EXE: &str = "dm-note-noadmin.exe";
const DIAG_EXE: &str = "dmnote-diag.exe";
const RUN_WAIT: Duration = Duration::from_secs(25);
#[cfg_attr(not(windows), allow(dead_code))]
const RUNAS_RETURN_WAIT: Duration = Duration::from_secs(180);

// 보안 프로그램 프로세스 이름 일부 (개인 정보를 줄이려고 전체 목록 대신 이 이름만 남긴다)
const SECURITY_PROCESS_HINTS: &[&str] = &[
    "qqpc",
    "tencent",
    "qqrepair",
    "360",
    "zhudongfangyu",
    "hips",
    "huorong",
    "wsctrl",
    "kxe",
    "kingsoft",
    "avast",
    "avg",
    "avp",
    "kaspersky",
    "ekrn",
    "mcafee",
    "norton",
    "bdagent",
    "bitdefender",
    "msmpeng",
    "sentinel",
    "sophos",
    "mbam",
];

struct Log {
    file: Option<File>,
    path: Option<PathBuf>,
}

impl Log {
    fn open(dir: &Path) -> Self {
        let candidates = [
            dir.join(LOG_FILE_NAME),
            std::env::temp_dir().join(LOG_FILE_NAME),
        ];
        for path in candidates {
            if let Ok(file) = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&path)
            {
                return Self {
                    file: Some(file),
                    path: Some(path),
                };
            }
        }
        Self {
            file: None,
            path: None,
        }
    }

    fn line(&mut self, text: &str) {
        println!("{text}");
        if let Some(file) = self.file.as_mut() {
            let _ = writeln!(file, "{text}");
            let _ = file.flush();
        }
    }

    // 파일에만 쓰는 긴 출력
    fn raw(&mut self, text: &str) {
        if let Some(file) = self.file.as_mut() {
            let _ = writeln!(file, "{}", text.trim_end());
            let _ = file.flush();
        }
    }

    fn section(&mut self, title: &str) {
        self.line("");
        self.line(&format!("===== {title} ====="));
    }
}

fn unix_ms() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

// 콘솔 코드 페이지와 무관하게 읽을 수 있도록 손실 변환
fn decode(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(text) => text.to_string(),
        Err(_) => decode_oem(bytes),
    }
}

// 중국어 로캘 등에서 콘솔 도구는 OEM 코드 페이지(예: 936)로 출력한다
#[cfg(windows)]
fn decode_oem(bytes: &[u8]) -> String {
    use windows_sys::Win32::Globalization::{MultiByteToWideChar, CP_OEMCP};
    if bytes.is_empty() || bytes.len() > i32::MAX as usize {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    unsafe {
        let needed = MultiByteToWideChar(
            CP_OEMCP,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            std::ptr::null_mut(),
            0,
        );
        if needed <= 0 {
            return String::from_utf8_lossy(bytes).into_owned();
        }
        let mut wide = vec![0u16; needed as usize];
        let written = MultiByteToWideChar(
            CP_OEMCP,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            wide.as_mut_ptr(),
            needed,
        );
        String::from_utf16_lossy(&wide[..written.max(0) as usize])
    }
}

#[cfg(not(windows))]
fn decode_oem(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn run_capture(program: &str, args: &[&str]) -> String {
    match Command::new(program).args(args).output() {
        Ok(output) => {
            let mut text = decode(&output.stdout);
            let stderr = decode(&output.stderr);
            if !stderr.trim().is_empty() {
                text.push_str("\n[stderr] ");
                text.push_str(&stderr);
            }
            format!("[exit {:?}]\n{}", output.status.code(), text.trim_end())
        }
        Err(err) => format!("[spawn failed] {err}"),
    }
}

fn log_command(log: &mut Log, label: &str, program: &str, args: &[&str]) {
    log.raw(&format!("--- {label}: {program} {}", args.join(" ")));
    let output = run_capture(program, args);
    log.raw(&output);
}

fn powershell(log: &mut Log, label: &str, script: &str) {
    log_command(
        log,
        label,
        "powershell.exe",
        &[
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &format!("[Console]::OutputEncoding = [Text.Encoding]::UTF8; {script}"),
        ],
    );
}

fn exit_code_note(code: u32) -> &'static str {
    match code {
        0 => "normal exit",
        1 => "error exit (code 1)",
        0xC000_0409 => "STATUS_STACK_BUFFER_OVERRUN / fail-fast (Rust panic=abort)",
        0xC000_0005 => "STATUS_ACCESS_VIOLATION",
        0xC000_0135 => "STATUS_DLL_NOT_FOUND",
        0xC000_0139 => "STATUS_ENTRYPOINT_NOT_FOUND",
        0xC000_0142 => "STATUS_DLL_INIT_FAILED",
        0xC000_007B => "STATUS_INVALID_IMAGE_FORMAT",
        0xC000_0022 => "STATUS_ACCESS_DENIED",
        0xC000_041D => "STATUS_FATAL_USER_CALLBACK_EXCEPTION",
        0x4001_0004 => "DBG_TERMINATE_PROCESS (killed by debugger/other process)",
        _ => "",
    }
}

fn collect_environment(log: &mut Log) {
    log.section("ENVIRONMENT");
    log_command(log, "windows version", "cmd.exe", &["/c", "ver"]);
    log_command(
        log,
        "os info",
        "reg.exe",
        &[
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "/v",
            "DisplayVersion",
        ],
    );
    log_command(
        log,
        "os build",
        "reg.exe",
        &[
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "/v",
            "CurrentBuild",
        ],
    );
    log_command(
        log,
        "os edition",
        "reg.exe",
        &[
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
            "/v",
            "EditionID",
        ],
    );
    powershell(
        log,
        "current user elevation",
        "$id=[Security.Principal.WindowsIdentity]::GetCurrent(); \
         $p=New-Object Security.Principal.WindowsPrincipal($id); \
         'IsAdminRoleActive=' + $p.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator); \
         whoami /groups /fo csv | Select-String -Pattern 'S-1-5-32-544|S-1-16-'",
    );
    log_command(
        log,
        "UAC policy",
        "reg.exe",
        &[
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System",
        ],
    );
    log_command(
        log,
        "Smart App Control",
        "reg.exe",
        &[
            "query",
            r"HKLM\SYSTEM\CurrentControlSet\Control\CI\Policy",
            "/v",
            "VerifiedAndReputablePolicyState",
        ],
    );

    log.section("WEBVIEW2");
    for key in [
        r"HKLM\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        r"HKLM\SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
        r"HKCU\Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}",
    ] {
        log_command(
            log,
            "webview2 version",
            "reg.exe",
            &["query", key, "/v", "pv"],
        );
    }
    powershell(
        log,
        "webview2 folders",
        "foreach($d in @(\"${env:ProgramFiles(x86)}\\Microsoft\\EdgeWebView\\Application\", \
         \"$env:ProgramFiles\\Microsoft\\EdgeWebView\\Application\", \
         \"$env:LOCALAPPDATA\\Microsoft\\EdgeWebView\\Application\")) { \
         if (Test-Path $d) { \"$d :\"; Get-ChildItem $d -Directory | ForEach-Object { '  ' + $_.Name } } \
         else { \"$d : (missing)\" } }",
    );
    log_command(
        log,
        "webview2 policies",
        "reg.exe",
        &[
            "query",
            r"HKLM\SOFTWARE\Policies\Microsoft\Edge\WebView2",
            "/s",
        ],
    );
    powershell(
        log,
        "webview2 env vars",
        "Get-ChildItem env: | Where-Object Name -like 'WEBVIEW2*' | Format-Table -AutoSize | Out-String -Width 400",
    );

    log.section("EXECUTION POLICIES");
    log_command(
        log,
        "IFEO Debugger entries",
        "reg.exe",
        &[
            "query",
            r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options",
            "/s",
            "/v",
            "Debugger",
        ],
    );
    for name in [ADMIN_EXE, NO_ADMIN_EXE, "DM.NOTE.exe", "dmnote-diag.exe"] {
        log_command(
            log,
            "IFEO for exe",
            "reg.exe",
            &[
                "query",
                &format!(
                    r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\{name}"
                ),
                "/s",
            ],
        );
    }
    for key in [
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Policies\Explorer",
        r"HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\Explorer",
        r"HKLM\SOFTWARE\Policies\Microsoft\Windows\Safer\CodeIdentifiers",
        r"HKLM\SOFTWARE\Policies\Microsoft\Windows\SrpV2",
    ] {
        log_command(log, "policy key", "reg.exe", &["query", key, "/s"]);
    }

    log.section("SECURITY SOFTWARE");
    powershell(
        log,
        "SecurityCenter2 antivirus",
        "Get-CimInstance -Namespace root/SecurityCenter2 -ClassName AntivirusProduct | \
         Select-Object displayName, productState, pathToSignedProductExe | Format-List | Out-String -Width 400",
    );
    match Command::new("tasklist.exe")
        .args(["/fo", "csv", "/nh"])
        .output()
    {
        Ok(output) => {
            let text = decode(&output.stdout);
            let mut matched: Vec<String> = text
                .lines()
                .filter_map(|line| line.split(',').next())
                .map(|name| name.trim_matches('"').to_string())
                .filter(|name| {
                    let lower = name.to_lowercase();
                    SECURITY_PROCESS_HINTS
                        .iter()
                        .any(|hint| lower.contains(hint))
                })
                .collect();
            matched.sort();
            matched.dedup();
            log.raw(&format!("--- security-related processes: {matched:?}"));
        }
        Err(err) => log.raw(&format!("--- tasklist failed: {err}")),
    }
    log_command(
        log,
        "filter drivers (needs admin)",
        "fltmc.exe",
        &["filters"],
    );
}

fn collect_files(log: &mut Log, dir: &Path) {
    log.section("FILES");
    log.line(&format!("folder: {}", dir.display()));
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
            log.raw(&format!(
                "  {} ({size} bytes)",
                entry.file_name().to_string_lossy()
            ));
        }
    }
    for name in [ADMIN_EXE, NO_ADMIN_EXE, DIAG_EXE] {
        if !dir.join(name).exists() {
            log.line(&format!("{name}: MISSING"));
        }
    }
    let mut exes = vec![
        ADMIN_EXE.to_string(),
        NO_ADMIN_EXE.to_string(),
        DIAG_EXE.to_string(),
    ];
    exes.extend(original_exes(dir));
    for name in exes {
        let path = dir.join(&name);
        if !path.exists() {
            continue;
        }
        let path_text = path.to_string_lossy().to_string();
        let signer_cert = std::env::temp_dir().join("dmnote-diag-signer.cer");
        let _ = std::fs::remove_file(&signer_cert);
        log_command(
            log,
            "sha256",
            "certutil.exe",
            &["-hashfile", &path_text, "SHA256"],
        );
        let zone_path = format!("{path_text}:Zone.Identifier");
        match std::fs::read_to_string(&zone_path) {
            Ok(text) => log.raw(&format!("--- {name} Zone.Identifier:\n{text}")),
            Err(_) => log.raw(&format!("--- {name} Zone.Identifier: (none)")),
        }
        // 서명된 파일이면 인증서 체인·폐기 확인(CRL/OCSP)까지 - UAC 확인 단계가 같은 검사를 한다
        powershell(
            log,
            &format!("{name} signature"),
            &format!(
                "$s = Get-AuthenticodeSignature -LiteralPath '{}'; \
                 $s | Select-Object Status, StatusMessage | Format-List | Out-String -Width 400; \
                 if ($s.SignerCertificate) {{ \
                   [IO.File]::WriteAllBytes('{}', $s.SignerCertificate.RawData) }}",
                path_text.replace('\'', "''"),
                signer_cert.to_string_lossy().replace('\'', "''")
            ),
        );
        if signer_cert.exists() {
            let started = Instant::now();
            log_command(
                log,
                &format!("{name} signer certificate chain + revocation (urlfetch)"),
                "certutil.exe",
                &["-urlfetch", "-verify", &signer_cert.to_string_lossy()],
            );
            log.raw(&format!(
                "--- {name} urlfetch verify took {} ms",
                started.elapsed().as_millis()
            ));
            let _ = std::fs::remove_file(&signer_cert);
        }
    }
}

fn is_dm_note_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    ["dm-note", "dm.note", "dm note", "dmnote"]
        .iter()
        .any(|needle| lower.contains(needle))
        && !lower.contains("diag")
}

// 진단 빌드 외의 DM NOTE exe - 사용자가 넣어 둔 원래 실행 파일 (최대 2개)
fn original_exes(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .flatten()
                .map(|entry| entry.file_name().to_string_lossy().to_string())
                .filter(|name| {
                    let lower = name.to_lowercase();
                    lower.ends_with(".exe")
                        && is_dm_note_name(name)
                        && ![ADMIN_EXE, NO_ADMIN_EXE, DIAG_EXE]
                            .iter()
                            .any(|known| lower == known.to_lowercase())
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names.truncate(2);
    names
}

// DM NOTE 관련 프로세스 (이름 (pid))
fn related_processes() -> Vec<String> {
    let Ok(output) = Command::new("tasklist.exe")
        .args(["/fo", "csv", "/nh"])
        .output()
    else {
        return Vec::new();
    };
    decode(&output.stdout)
        .lines()
        .filter_map(|line| {
            let mut fields = line.split("\",\"");
            let name = fields.next()?.trim_matches('"').to_string();
            let pid = fields.next()?.trim_matches('"').to_string();
            let lower = name.to_lowercase();
            let related = is_dm_note_name(&name);
            (related || lower == "msedgewebview2.exe").then(|| format!("{name} ({pid})"))
        })
        .collect()
}

fn is_app_process(entry: &str) -> bool {
    !entry.to_lowercase().starts_with("msedgewebview2")
}

// 앞 시험의 앱 프로세스가 사라질 때까지 잠시 기다린다 - 웹뷰 폴더·단일 인스턴스 경합 방지
fn wait_for_app_exit(log: &mut Log, limit: Duration) {
    let started = Instant::now();
    loop {
        let processes = related_processes();
        let apps: Vec<&String> = processes.iter().filter(|p| is_app_process(p)).collect();
        if apps.is_empty() || started.elapsed() >= limit {
            log.line(&format!(
                "[processes] after {} ms: {processes:?}",
                started.elapsed().as_millis()
            ));
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

fn read_pipe<R: Read + Send + 'static>(pipe: Option<R>) -> std::thread::JoinHandle<String> {
    std::thread::spawn(move || {
        let mut buffer = Vec::new();
        if let Some(mut pipe) = pipe {
            let _ = pipe.read_to_end(&mut buffer);
        }
        decode(&buffer)
    })
}

// 일반 권한 CreateProcess 실행 - 표준 출력(앱 로그)까지 받는다
fn test_create_process(log: &mut Log, dir: &Path, name: &str, kill_after: bool) {
    let path = dir.join(name);
    log.line(&format!(
        "[CreateProcess] {name} start (unix_ms {})",
        unix_ms()
    ));
    let started = Instant::now();
    let mut child = match Command::new(&path)
        .current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(child) => child,
        Err(err) => {
            log.line(&format!(
                "[CreateProcess] {name} spawn FAILED: {err} (os error {:?})",
                err.raw_os_error()
            ));
            return;
        }
    };
    log.line(&format!("[CreateProcess] {name} pid {}", child.id()));
    let stdout = read_pipe(child.stdout.take());
    let stderr = read_pipe(child.stderr.take());

    let mut exited = None;
    while started.elapsed() < RUN_WAIT {
        if let Ok(Some(status)) = child.try_wait() {
            exited = Some(status);
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    match exited {
        Some(status) => {
            let code = status.code().unwrap_or(-1) as u32;
            log.line(&format!(
                "[CreateProcess] {name} EXITED after {} ms, code 0x{code:08X} {}",
                started.elapsed().as_millis(),
                exit_code_note(code)
            ));
        }
        None => {
            log.line(&format!(
                "[CreateProcess] {name} did not exit within {} s (check APP LOG for startup stages)",
                RUN_WAIT.as_secs()
            ));
            if kill_after {
                let _ = child.kill();
                let _ = child.wait();
                log.line(&format!("[CreateProcess] {name} closed by diag tool"));
            }
        }
    }
    // 앱이 띄운 자식(키보드 데몬)이 파이프를 들고 있을 수 있어 기다림에 상한을 둔다
    for (label, handle) in [("stdout", stdout), ("stderr", stderr)] {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !handle.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(100));
        }
        if handle.is_finished() {
            let text = handle.join().unwrap_or_default();
            log.raw(&format!("--- {name} {label}:\n{text}"));
        } else {
            log.raw(&format!("--- {name} {label}: (pipe still open)"));
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
enum RunasOutcome {
    Finished,
    NoReturn,
}

#[cfg(windows)]
struct RunasResult {
    ok: bool,
    last_error: u32,
    inst_app: isize,
    process: usize,
}

#[cfg(windows)]
fn shell_execute_runas(path: &Path, dir: &Path) -> RunasResult {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::GetLastError;
    use windows_sys::Win32::System::Com::{
        CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
    };
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS,
        SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        text.encode_wide().chain(std::iter::once(0)).collect()
    }

    let verb = wide(std::ffi::OsStr::new("runas"));
    let file = wide(path.as_os_str());
    let directory = wide(dir.as_os_str());
    unsafe {
        CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        );
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpDirectory = directory.as_ptr();
        info.nShow = SW_SHOWNORMAL;
        let ok = ShellExecuteExW(&mut info) != 0;
        let last_error = GetLastError();
        RunasResult {
            ok,
            last_error,
            inst_app: info.hInstApp as isize,
            process: info.hProcess as usize,
        }
    }
}

// 탐색기 더블클릭과 같은 경로(UAC 포함). UAC 단계가 멈추면 ShellExecuteExW가 돌아오지 않으므로
// 별도 스레드에서 부르고 반환을 상한까지만 기다린다
#[cfg(windows)]
fn test_shell_execute_runas(log: &mut Log, dir: &Path, name: &str) -> RunasOutcome {
    use windows_sys::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, TerminateProcess, WaitForSingleObject,
    };

    let path = dir.join(name);
    let thread_dir = dir.to_path_buf();
    log.line(&format!(
        "[ShellExecute runas] {name} start (unix_ms {})",
        unix_ms()
    ));
    log.line("  If a UAC prompt appears, click \"Yes\". If nothing appears, just wait (up to 3 minutes).");
    log.line("  如出现 UAC 提示请点击\"是\"。如果没有任何提示，请耐心等待（最多 3 分钟）。");
    let started = Instant::now();
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(shell_execute_runas(&path, &thread_dir));
    });
    let result = match receiver.recv_timeout(RUNAS_RETURN_WAIT) {
        Ok(result) => result,
        Err(_) => {
            log.line(&format!(
                "[ShellExecute runas] {name} ShellExecuteExW did NOT return within {} s (UAC/elevation step stuck)",
                RUNAS_RETURN_WAIT.as_secs()
            ));
            return RunasOutcome::NoReturn;
        }
    };
    log.line(&format!(
        "[ShellExecute runas] {name} returned ok={} after {} ms, GetLastError={}, hInstApp={}, hProcess_null={}",
        result.ok,
        started.elapsed().as_millis(),
        result.last_error,
        result.inst_app,
        result.process == 0
    ));
    if !result.ok || result.process == 0 {
        return RunasOutcome::Finished;
    }
    let process = result.process as windows_sys::Win32::Foundation::HANDLE;
    let launched = Instant::now();
    unsafe {
        let wait = WaitForSingleObject(process, RUN_WAIT.as_millis() as u32);
        if wait == WAIT_OBJECT_0 {
            let mut code = 0u32;
            GetExitCodeProcess(process, &mut code);
            log.line(&format!(
                "[ShellExecute runas] {name} EXITED after {} ms, code 0x{code:08X} {}",
                launched.elapsed().as_millis(),
                exit_code_note(code)
            ));
        } else {
            log.line(&format!(
                "[ShellExecute runas] {name} did not exit within {} s (wait result {wait})",
                RUN_WAIT.as_secs()
            ));
            let terminated = TerminateProcess(process, 1) != 0;
            log.line(&format!(
                "[ShellExecute runas] {name} terminate by diag tool: {terminated}"
            ));
            if !terminated {
                log.line(
                    "  Please quit DM NOTE (tray icon -> Quit), then press Enter to continue.",
                );
                log.line("  请退出 DM NOTE（托盘图标 -> 退出），然后按回车键继续。");
                let _ = std::io::stdin().read_line(&mut String::new());
            }
        }
        CloseHandle(process);
    }
    RunasOutcome::Finished
}

#[cfg(not(windows))]
fn test_shell_execute_runas(log: &mut Log, _dir: &Path, name: &str) -> RunasOutcome {
    log.line(&format!(
        "[ShellExecute runas] {name} skipped (not Windows)"
    ));
    RunasOutcome::Finished
}

fn collect_events(log: &mut Log, title: &str) {
    log.section(&format!("EVENT LOGS (last 20 minutes) - {title}"));
    let recent = "*[System[TimeCreated[timediff(@SystemTime) <= 1200000]]]";
    let app_query = "*[System[(Provider[@Name='Application Error'] or Provider[@Name='Windows Error Reporting'] or Provider[@Name='Application Hang'] or Provider[@Name='SideBySide']) and TimeCreated[timediff(@SystemTime) <= 1200000]]]";
    log_command(
        log,
        "Application crashes",
        "wevtutil.exe",
        &[
            "qe",
            "Application",
            &format!("/q:{app_query}"),
            "/f:text",
            "/rd:true",
            "/c:30",
        ],
    );
    for channel in [
        "Microsoft-Windows-CodeIntegrity/Operational",
        "Microsoft-Windows-AppLocker/EXE and DLL",
        "Microsoft-Windows-Security-Mitigations/UserMode",
        "Microsoft-Windows-Security-Mitigations/KernelMode",
        "Microsoft-Windows-SmartScreen/Debug",
    ] {
        log_command(
            log,
            channel,
            "wevtutil.exe",
            &[
                "qe",
                channel,
                &format!("/q:{recent}"),
                "/f:text",
                "/rd:true",
                "/c:30",
            ],
        );
    }
}

fn append_app_logs(log: &mut Log, dir: &Path, title: &str) {
    log.section(&format!("APP LOG (dm-note-log.txt) - {title}"));
    let mut combined = String::new();
    for path in [
        dir.join(APP_LOG_FILE_NAME),
        std::env::temp_dir().join(APP_LOG_FILE_NAME),
    ] {
        match std::fs::read(&path) {
            Ok(bytes) => {
                let text = decode(&bytes);
                combined.push_str(&text);
                log.raw(&format!("--- {}:\n{text}", path.display()));
            }
            Err(err) => log.raw(&format!("--- {}: ({err})", path.display())),
        }
    }
    let count = |needle: &str| combined.matches(needle).count();
    log.line(&format!(
        "[app log summary] process start={} setup start={} main window built={} main page finished={} ready={} panic={} single-instance forward={}",
        count("] process start"),
        count("] setup start"),
        count("build_main_window done"),
        count("page load Finished label=main"),
        count("run event: Ready"),
        count("PANIC"),
        count("single instance:"),
    ));
}

fn main() {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let mut log = Log::open(&dir);

    log.line("DM NOTE startup diagnostics (issue #270) / DM NOTE 启动诊断");
    log.line("Please wait, this usually takes 2-5 minutes. / 请稍候，通常需要 2-5 分钟。");
    log.line(&format!(
        "tool {} | unix_ms {} | exe {}",
        env!("CARGO_PKG_VERSION"),
        unix_ms(),
        exe.display()
    ));
    match &log.path {
        Some(path) => log.line(&format!("log file: {}", path.display())),
        None => println!("WARNING: could not create log file"),
    }

    // 이전 실행의 앱 로그가 섞이지 않게 비운다
    let _ = std::fs::remove_file(dir.join(APP_LOG_FILE_NAME));
    let _ = std::fs::remove_file(std::env::temp_dir().join(APP_LOG_FILE_NAME));

    collect_environment(&mut log);
    collect_files(&mut log, &dir);

    log.section("LAUNCH TESTS");
    let before = related_processes();
    log.line(&format!("[processes] before tests: {before:?}"));
    if before.iter().any(|p| is_app_process(p)) {
        log.line("WARNING: DM NOTE is already running. Results may be affected. / DM NOTE 已在运行，可能影响结果。");
    }
    // 1) 관리자 권한을 요구하지 않는 사본 - 끝나면 닫고 다음 시험
    test_create_process(&mut log, &dir, NO_ADMIN_EXE, true);
    wait_for_app_exit(&mut log, Duration::from_secs(15));
    // 2) 관리자 권한 요구 본체를 일반 CreateProcess로 - 정상이면 740(권한 상승 필요)
    test_create_process(&mut log, &dir, ADMIN_EXE, true);
    wait_for_app_exit(&mut log, Duration::from_secs(15));

    // UAC 시험이 멈춰도 남도록 중간 결과를 먼저 기록
    collect_events(&mut log, "before UAC tests");
    append_app_logs(&mut log, &dir, "before UAC tests");

    // 3) 진단 빌드(서명 없음), 4) 사용자가 넣어 둔 원래 실행 파일(서명됨) - 탐색기 더블클릭과 같은 경로(UAC 포함)
    // 진단 빌드에서 멈추면 권한 상승 경로 자체가 막힌 것이라 나머지는 건너뛴다
    let mut runas_targets = vec![ADMIN_EXE.to_string()];
    runas_targets.extend(original_exes(&dir));
    for name in runas_targets {
        if !dir.join(&name).exists() {
            continue;
        }
        if let RunasOutcome::NoReturn = test_shell_execute_runas(&mut log, &dir, &name) {
            log.line("[ShellExecute runas] remaining UAC tests skipped (elevation step is stuck)");
            break;
        }
        wait_for_app_exit(&mut log, Duration::from_secs(15));
    }

    collect_events(&mut log, "final");
    append_app_logs(&mut log, &dir, "final");

    log.section("DONE");
    if let Some(path) = log.path.clone() {
        log.line(&format!(
            "Please attach this file to the GitHub issue / 请将此文件上传到 GitHub issue:\n{}",
            path.display()
        ));
        let _ = Command::new("explorer.exe")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    println!("Press Enter to close. / 按回车键关闭。");
    let _ = std::io::stdin().read_line(&mut String::new());
}
