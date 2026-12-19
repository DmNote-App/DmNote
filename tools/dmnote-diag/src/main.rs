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
const RUN_WAIT: Duration = Duration::from_secs(25);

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
            script,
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
    for name in [ADMIN_EXE, NO_ADMIN_EXE, "dmnote-diag.exe"] {
        let path = dir.join(name);
        if !path.exists() {
            log.line(&format!("{name}: MISSING"));
            continue;
        }
        let path_text = path.to_string_lossy().to_string();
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
        powershell(
            log,
            &format!("{name} signature"),
            &format!(
                "Get-AuthenticodeSignature -LiteralPath '{}' | Select-Object Status, StatusMessage | Format-List | Out-String -Width 400",
                path_text.replace('\'', "''")
            ),
        );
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
                "[CreateProcess] {name} still running after {} s (started OK)",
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

#[cfg(windows)]
fn test_shell_execute_runas(log: &mut Log, dir: &Path, name: &str) {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS,
        SHELLEXECUTEINFOW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
        text.encode_wide().chain(std::iter::once(0)).collect()
    }

    let path = dir.join(name);
    let verb = wide(std::ffi::OsStr::new("runas"));
    let file = wide(path.as_os_str());
    let directory = wide(dir.as_os_str());

    log.line(&format!(
        "[ShellExecute runas] {name} start (unix_ms {}) - approve the UAC prompt if it appears / 如出现 UAC 提示请点击\"是\"",
        unix_ms()
    ));
    let started = Instant::now();
    unsafe {
        let mut info: SHELLEXECUTEINFOW = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<SHELLEXECUTEINFOW>() as u32;
        info.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        info.lpVerb = verb.as_ptr();
        info.lpFile = file.as_ptr();
        info.lpDirectory = directory.as_ptr();
        info.nShow = SW_SHOWNORMAL;

        let ok = ShellExecuteExW(&mut info);
        let last_error = GetLastError();
        log.line(&format!(
            "[ShellExecute runas] returned ok={} after {} ms, GetLastError={last_error}, hInstApp={}, hProcess_null={}",
            ok != 0,
            started.elapsed().as_millis(),
            info.hInstApp as isize,
            info.hProcess.is_null()
        ));
        if ok == 0 || info.hProcess.is_null() {
            return;
        }
        let launched = Instant::now();
        let wait = WaitForSingleObject(info.hProcess, RUN_WAIT.as_millis() as u32);
        if wait == WAIT_OBJECT_0 {
            let mut code = 0u32;
            GetExitCodeProcess(info.hProcess, &mut code);
            log.line(&format!(
                "[ShellExecute runas] {name} EXITED after {} ms, code 0x{code:08X} {}",
                launched.elapsed().as_millis(),
                exit_code_note(code)
            ));
        } else {
            log.line(&format!(
                "[ShellExecute runas] {name} still running after {} s (wait result {wait}) - started OK, left running",
                RUN_WAIT.as_secs()
            ));
        }
        CloseHandle(info.hProcess);
    }
}

#[cfg(not(windows))]
fn test_shell_execute_runas(log: &mut Log, _dir: &Path, name: &str) {
    log.line(&format!(
        "[ShellExecute runas] {name} skipped (not Windows)"
    ));
}

fn collect_events(log: &mut Log) {
    log.section("EVENT LOGS (last 20 minutes)");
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

fn append_app_logs(log: &mut Log, dir: &Path) {
    log.section("APP LOG (dm-note-log.txt)");
    for path in [
        dir.join(APP_LOG_FILE_NAME),
        std::env::temp_dir().join(APP_LOG_FILE_NAME),
    ] {
        match std::fs::read(&path) {
            Ok(bytes) => log.raw(&format!("--- {}:\n{}", path.display(), decode(&bytes))),
            Err(err) => log.raw(&format!("--- {}: ({err})", path.display())),
        }
    }
}

fn main() {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let mut log = Log::open(&dir);

    log.line("DM NOTE startup diagnostics (issue #270) / DM NOTE 启动诊断");
    log.line("Please wait, this takes about 1-2 minutes. / 请稍候，大约需要 1-2 分钟。");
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
    // 1) 관리자 권한을 요구하지 않는 사본 - 성공하면 창을 닫고 다음 시험
    test_create_process(&mut log, &dir, NO_ADMIN_EXE, true);
    // 2) 관리자 권한 요구 본체를 일반 CreateProcess로 - 정상이면 740(권한 상승 필요)
    test_create_process(&mut log, &dir, ADMIN_EXE, true);
    // 3) 탐색기 더블클릭과 같은 경로(UAC 포함)
    test_shell_execute_runas(&mut log, &dir, ADMIN_EXE);

    collect_events(&mut log);
    append_app_logs(&mut log, &dir);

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
