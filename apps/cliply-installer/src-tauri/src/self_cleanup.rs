//! Self-cleanup has no IPC/CLI entry accepting a deletion path. Only the running
//! uninstall.exe can schedule it. The fixed script receives paths as data, never
//! interpolates them into code, and uses literal .NET file APIs (no cmd/globbing).
use std::{io, path::Path};

#[cfg(windows)]
const CLEANUP_SCRIPT: &str = r#"
$ErrorActionPreference = 'Stop'
function Assert-NoReparsePoint([string] $entry) {
    while ($entry) {
        if (([IO.File]::GetAttributes($entry) -band [IO.FileAttributes]::ReparsePoint) -ne 0) { exit 4 }
        $entry = [IO.Path]::GetDirectoryName($entry)
    }
}
try {
    $target = [Environment]::GetEnvironmentVariable('CLIPLY_CLEANUP_EXE')
    $parentId = [int][Environment]::GetEnvironmentVariable('CLIPLY_CLEANUP_PID')
    if ([IO.Path]::GetFileName($target) -ine 'uninstall.exe') { exit 2 }
    $parent = [Diagnostics.Process]::GetProcessById($parentId)
    $handle = $parent.Handle
    $actual = $parent.MainModule.FileName
    if (![String]::Equals($actual, $target, [StringComparison]::OrdinalIgnoreCase)) { exit 3 }
    Assert-NoReparsePoint $target
    [Console]::Out.WriteLine('READY')
    [Console]::Out.Flush()
    $parent.WaitForExit()
    $parent.Dispose()
    $directory = [IO.Path]::GetDirectoryName($target)
    # Check again after waiting; never follow a redirected cleanup target.
    Assert-NoReparsePoint $target
    $deleted = $false
    for ($attempt = 0; $attempt -lt 40; $attempt++) {
        try { [IO.File]::Delete($target); $deleted = $true; break }
        catch { Start-Sleep -Milliseconds 250 }
    }
    if (!$deleted) { exit 5 }
    # Never recursive: unrelated files and subdirectories remain untouched.
    try { [IO.Directory]::Delete($directory, $false) } catch { }
    exit 0
} catch { exit 1 }
"#;

pub(crate) fn schedule(current_exe: &Path) -> io::Result<()> {
    #[cfg(windows)]
    {
        let actual = std::env::current_exe()?;
        if current_exe != actual
            || !current_exe
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("uninstall.exe"))
        {
            return Err(io::Error::other("只能清理当前运行的卸载器"));
        }
        spawn_cleanup(current_exe, std::process::id()).map(|_| ())
    }
    #[cfg(not(windows))]
    {
        let _ = current_exe;
        Err(io::Error::other("卸载器自清理仅支持 Windows"))
    }
}

#[cfg(windows)]
fn powershell_path() -> io::Result<std::path::PathBuf> {
    // Resolve the system directory through Win32 rather than PATH or an environment override.
    use windows::Win32::System::SystemInformation::GetSystemDirectoryW;
    let mut buffer = [0u16; 32768];
    let length = unsafe { GetSystemDirectoryW(Some(&mut buffer)) } as usize;
    if length == 0 || length >= buffer.len() {
        return Err(io::Error::last_os_error());
    }
    use std::os::windows::ffi::OsStringExt;
    Ok(
        std::path::PathBuf::from(std::ffi::OsString::from_wide(&buffer[..length]))
            .join(r"WindowsPowerShell\v1.0\powershell.exe"),
    )
}

#[cfg(windows)]
fn spawn_cleanup(target: &Path, parent_pid: u32) -> io::Result<std::process::Child> {
    use std::{
        io::BufRead,
        os::windows::process::CommandExt,
        process::{Command, Stdio},
    };
    let target = target
        .to_str()
        .ok_or_else(|| io::Error::other("卸载器路径编码无效"))?;
    crate::install_path::validate_install_dir(target).map_err(io::Error::other)?;
    // MainModule.FileName uses the ordinary DOS/UNC spelling. No path expansion.
    let target = if let Some(unc) = target.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{unc}")
    } else {
        target.strip_prefix(r"\\?\").unwrap_or(target).to_string()
    };
    let mut child = Command::new(powershell_path()?)
        .args([
            "-NoLogo",
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            CLEANUP_SCRIPT,
        ])
        .env("CLIPLY_CLEANUP_EXE", target)
        .env("CLIPLY_CLEANUP_PID", parent_pid.to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x08000000)
        .spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("清理进程未提供握手管道"))?;
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        let mut line = String::new();
        let ready =
            io::BufReader::new(stdout).read_line(&mut line).is_ok() && line.trim() == "READY";
        let _ = send.send(ready);
    });
    if receive.recv_timeout(std::time::Duration::from_secs(15)) != Ok(true) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(io::Error::other("无法确认卸载器清理进程已就绪"));
    }
    Ok(child)
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::{
        fs,
        io::Read,
        os::windows::process::CommandExt,
        path::PathBuf,
        process::{Child, Command, Stdio},
        sync::atomic::{AtomicU64, Ordering},
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };

    // Copy the Rust test harness, not powershell.exe: a renamed PowerShell host
    // cannot reliably find its assemblies. libtest's main never starts the app.
    #[test]
    #[ignore = "isolated child process, invoked only by the cleanup regression"]
    fn cleanup_test_child() {
        let ready = std::env::var_os("CLIPLY_CLEANUP_TEST_READY")
            .expect("this test must only run in the isolated child");
        fs::write(ready, b"ready").unwrap();
        let _ = io::stdin().read(&mut [0u8]);
    }

    struct TestChild(Child);

    impl Drop for TestChild {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    fn test_root() -> PathBuf {
        assert_eq!(
            std::env::var("CLIPLY_INSTALLER_TEST_MANIFEST").as_deref(),
            Ok("1")
        );
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        create_test_root(&std::env::temp_dir(), unique)
    }

    fn create_test_root(parent: &Path, timestamp: u128) -> PathBuf {
        static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);
        loop {
            let sequence = NEXT_ROOT.fetch_add(1, Ordering::Relaxed);
            let root = parent.join(format!(
                "cliply-cleanup-{}-{timestamp}-{sequence}",
                std::process::id()
            ));
            match fs::create_dir(&root) {
                Ok(()) => return root,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create isolated test directory: {error}"),
            }
        }
    }

    #[test]
    fn test_roots_are_unique_with_identical_timestamps() {
        let parent = test_root();
        let roots = std::thread::scope(|scope| {
            let workers = (0..16)
                .map(|_| scope.spawn(|| create_test_root(&parent, 0)))
                .collect::<Vec<_>>();
            workers
                .into_iter()
                .map(|worker| worker.join().unwrap())
                .collect::<Vec<_>>()
        });
        assert_eq!(
            roots.iter().collect::<std::collections::HashSet<_>>().len(),
            16
        );
        for root in roots {
            fs::remove_dir(root).unwrap();
        }
        fs::remove_dir(parent).unwrap();
    }

    fn dummy_process(exe: &Path, ready: &Path) -> TestChild {
        fs::copy(std::env::current_exe().unwrap(), exe).unwrap();
        let mut child = TestChild(
            Command::new(exe)
                .args([
                    "--exact",
                    "self_cleanup::tests::cleanup_test_child",
                    "--ignored",
                    "--nocapture",
                ])
                .env("CLIPLY_CLEANUP_TEST_READY", ready)
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(0x08000000)
                .spawn()
                .unwrap(),
        );
        let deadline = Instant::now() + Duration::from_secs(15);
        while !ready.exists() {
            assert!(
                child.0.try_wait().unwrap().is_none(),
                "dummy exited before becoming ready"
            );
            assert!(Instant::now() < deadline, "dummy readiness timed out");
            std::thread::sleep(Duration::from_millis(25));
        }
        child
    }

    fn wait_for_cleanup(child: &mut TestChild) {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            if let Some(status) = child.0.try_wait().unwrap() {
                assert!(status.success(), "cleanup failed: {status}");
                break;
            }
            assert!(Instant::now() < deadline, "cleanup timed out");
            std::thread::sleep(Duration::from_millis(25));
        }
    }

    #[test]
    fn literal_cleanup_waits_for_only_the_designated_process_and_keeps_neighbors() {
        let root = test_root();
        for keep_neighbor in [false, true] {
            let dir = root.join(format!(
                "中文 %USERNAME% & ! (安装) ' [目录] $x ` ; = , {keep_neighbor}"
            ));
            fs::create_dir(&dir).unwrap();
            let exe = dir.join("uninstall.exe");
            let neighbor = dir.join("keep.txt");
            let nested = dir.join("neighbor");
            if keep_neighbor {
                fs::write(&neighbor, b"keep").unwrap();
                fs::create_dir(&nested).unwrap();
                fs::write(nested.join("keep.txt"), b"nested").unwrap();
            }
            let mut parent = dummy_process(&exe, &root.join(format!("ready-{keep_neighbor}")));
            let mut cleanup = TestChild(spawn_cleanup(&exe, parent.0.id()).unwrap());
            std::thread::sleep(Duration::from_millis(300));
            assert!(cleanup.0.try_wait().unwrap().is_none());
            assert!(exe.exists(), "must wait for this exact process handle");
            drop(parent.0.stdin.take()); // Let only the designated dummy exit.
            assert!(parent.0.wait().unwrap().success());
            wait_for_cleanup(&mut cleanup);
            assert!(!exe.exists());
            if keep_neighbor {
                assert_eq!(fs::read(&neighbor).unwrap(), b"keep");
                assert_eq!(fs::read(nested.join("keep.txt")).unwrap(), b"nested");
            } else {
                assert!(!dir.exists());
            }
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn wrong_process_wrong_image_and_missing_process_fail_closed() {
        let root = test_root();
        let unrelated = root.join("uninstall.exe");
        fs::write(&unrelated, b"not a process").unwrap();
        assert!(spawn_cleanup(&unrelated, std::process::id()).is_err());
        assert!(spawn_cleanup(&unrelated, u32::MAX).is_err());
        assert!(schedule(&unrelated).is_err());
        assert_eq!(fs::read(&unrelated).unwrap(), b"not a process");

        let wrong_name = root.join("not-an-uninstaller.exe");
        let mut parent = dummy_process(&wrong_name, &root.join("ready"));
        assert!(spawn_cleanup(&wrong_name, parent.0.id()).is_err());
        assert!(parent.0.try_wait().unwrap().is_none());
        assert!(wrong_name.exists());
        drop(parent);
        fs::remove_dir_all(root).unwrap();
    }
}
