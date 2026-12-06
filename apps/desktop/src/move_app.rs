//! ordin moves itself to the person's Applications folder (OrdinDesktop.md DSK-MOVE-1 to DSK-MOVE-5;
//! plan 08 Phase 19). macOS only: elsewhere ordin counts as installed and nothing is moved. The rule
//! and the move are functions of paths and of a [`MoveTools`], so both are testable without a Mac
//! bundle; [`SystemTools`] runs the real `ditto`, `xattr` and `open`.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The longest any one tool may run (DSK-MOVE-2).
pub const TOOL_LIMIT: Duration = Duration::from_secs(120);

/// Launch Services' registration tool (DSK-MOVE-5).
pub const LSREGISTER: &str = "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister";

/// Why a move failed (DSK-MOVE-3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveError {
    /// The folder, the older copy or the copy itself: `DSK_MOVE_COPY_FAILED`, retryable.
    CopyFailed,
    /// The detached start of the copy: `DSK_MOVE_START_FAILED`.
    StartFailed,
}

/// The system tools a move runs.
pub trait MoveTools {
    /// Runs `program` with `args` to its end within [`TOOL_LIMIT`]; `Err` carries the exit code, or
    /// -1 when it could not start or ran too long.
    fn run(&self, program: &str, args: &[&OsStr]) -> Result<(), i32>;
    /// Starts a detached `/bin/sh` that waits until process `pid` has ended, then opens `target`.
    fn open_after_exit(&self, pid: u32, target: &Path) -> std::io::Result<()>;
}

/// The `.app` bundle holding `exe` (`<bundle>.app/Contents/MacOS/<exe>`), or `None`.
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    let contents = macos.parent()?;
    let bundle = contents.parent()?;
    let is_bundle = macos.file_name().is_some_and(|n| n == "MacOS")
        && contents.file_name().is_some_and(|n| n == "Contents")
        && bundle.extension().is_some_and(|e| e == "app");
    is_bundle.then(|| bundle.to_path_buf())
}

/// DSK-MOVE-1: whether `bundle` sits directly in `/Applications` or `<home>/Applications`, both
/// compared after resolving links. A bundle elsewhere (a mounted disk image, Downloads, a translocated
/// copy) is not installed.
// spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-1
pub fn is_installed(bundle: &Path, home: &Path) -> bool {
    let real = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let Some(folder) = bundle.parent() else {
        return false;
    };
    let folder = real(folder);
    [PathBuf::from("/Applications"), home.join("Applications")]
        .iter()
        .any(|applications| real(applications) == folder)
}

/// The main Applications folder (DSK-MOVE-6).
pub const SYSTEM_APPLICATIONS: &str = "/Applications";

/// DSK-MOVE-6: the Applications folder the copy goes to: `system` (the main `/Applications`) when the
/// person's account can write to it (`/bin/test -w`), else `<home>/Applications`.
// spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-6
pub fn applications_folder(system: &Path, home: &Path, tools: &dyn MoveTools) -> PathBuf {
    if writable(system, tools) {
        system.to_path_buf()
    } else {
        home.join("Applications")
    }
}

/// DSK-MOVE-1, DSK-MOVE-6: where the copy goes, `<folder>/<bundle's name>`.
pub fn target_of(bundle: &Path, folder: &Path) -> Option<PathBuf> {
    Some(folder.join(bundle.file_name()?))
}

fn writable(folder: &Path, tools: &dyn MoveTools) -> bool {
    tools
        .run("/bin/test", &[OsStr::new("-w"), folder.as_os_str()])
        .is_ok()
}

/// The copy of this bundle in whichever of the two Applications folders the move does not write to,
/// when one exists and is not the running bundle.
fn other_copy(bundle: &Path, system: &Path, home: &Path, folder: &Path) -> Option<PathBuf> {
    let name = bundle.file_name()?;
    let other_folder = if folder == system {
        home.join("Applications")
    } else {
        system.to_path_buf()
    };
    let other = other_folder.join(name);
    (other.exists() && other != bundle).then_some(other)
}

/// DSK-MOVE-6: the copy in the other Applications folder that the move cannot send to the Bin, because
/// the person's account cannot write to its folder; `None` when there is none or it can be removed.
// spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-6
pub fn older_copy_that_stays(
    bundle: &Path,
    system: &Path,
    home: &Path,
    tools: &dyn MoveTools,
) -> Option<PathBuf> {
    let folder = applications_folder(system, home, tools);
    let other = other_copy(bundle, system, home, &folder)?;
    (!writable(other.parent()?, tools)).then_some(other)
}

/// The Bin's name for an older copy: `<product> <yyyy-mm-dd hh.mm.ss>.app`.
pub fn bin_name(bundle_name: &OsStr, stamp: &str) -> PathBuf {
    let name = Path::new(bundle_name);
    let product = name
        .file_stem()
        .map_or_else(|| "ordin".into(), |s| s.to_string_lossy());
    PathBuf::from(format!("{product} {stamp}.app"))
}

fn log_step(step: &'static str, outcome: &'static str, code: Option<i32>) {
    match code {
        Some(code) => tracing::warn!(component = "desktop", step, outcome, code, "move.step"),
        None => tracing::info!(component = "desktop", step, outcome, "move.step"),
    }
}

/// DSK-MOVE-2, DSK-MOVE-3 and DSK-MOVE-6: copies `bundle` into the folder [`applications_folder`]
/// chooses (`system` when writable, else `<home>/Applications`); an older copy there is first moved to
/// `<home>/.Trash` as `stamp` names it; the quarantine attribute is removed from the copy only; the
/// copy in the other Applications folder, when its folder is writable, is unregistered and moved to the
/// Bin, so one copy remains; then the copy is opened once process `pid` has ended. Returns the copy's
/// path. A failed copy leaves no partial copy.
// spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-2
// spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-3
// spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-6
pub fn move_bundle(
    bundle: &Path,
    system: &Path,
    home: &Path,
    stamp: &str,
    pid: u32,
    tools: &dyn MoveTools,
) -> Result<PathBuf, MoveError> {
    let folder = applications_folder(system, home, tools);
    let target = target_of(bundle, &folder).ok_or(MoveError::CopyFailed)?;
    if std::fs::create_dir_all(&folder).is_err() {
        log_step("folder", "failed", None);
        return Err(MoveError::CopyFailed);
    }
    let bin = home.join(".Trash");
    if target.exists() {
        let older = bin.join(bin_name(target.file_name().unwrap_or_default(), stamp));
        if std::fs::create_dir_all(&bin).is_err() || std::fs::rename(&target, &older).is_err() {
            log_step("older_copy", "failed", None);
            return Err(MoveError::CopyFailed);
        }
        log_step("older_copy", "moved_to_bin", None);
    }
    if let Err(code) = tools.run("/usr/bin/ditto", &[bundle.as_os_str(), target.as_os_str()]) {
        log_step("copy", "failed", Some(code));
        let _ = std::fs::remove_dir_all(&target);
        return Err(MoveError::CopyFailed);
    }
    log_step("copy", "done", None);
    // The copy runs without it; a failure here is logged and the move goes on.
    match tools.run(
        "/usr/bin/xattr",
        &[
            OsStr::new("-dr"),
            OsStr::new("com.apple.quarantine"),
            target.as_os_str(),
        ],
    ) {
        Ok(()) => log_step("quarantine", "removed", None),
        Err(code) => log_step("quarantine", "failed", Some(code)),
    }
    register(bundle, &target, tools);
    other_copy_to_bin(bundle, system, home, &folder, stamp, tools);
    if tools.open_after_exit(pid, &target).is_err() {
        log_step("start", "failed", None);
        return Err(MoveError::StartFailed);
    }
    log_step("start", "after_exit", None);
    Ok(target)
}

/// DSK-MOVE-6: the copy in the other Applications folder is unregistered and moved to the Bin when its
/// folder is writable, so the Dock and Spotlight cannot open it; otherwise it stays and is logged
/// `left`. A failure is logged and the move goes on.
// spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-6
fn other_copy_to_bin(
    bundle: &Path,
    system: &Path,
    home: &Path,
    folder: &Path,
    stamp: &str,
    tools: &dyn MoveTools,
) {
    let Some(other) = other_copy(bundle, system, home, folder) else {
        return;
    };
    if !other.parent().is_some_and(|parent| writable(parent, tools)) {
        log_step("other_copy", "left", None);
        return;
    }
    let _ = tools.run(LSREGISTER, &[OsStr::new("-u"), other.as_os_str()]);
    let bin = home.join(".Trash");
    let name = other.file_name().unwrap_or_default();
    let binned = bin.join(bin_name(name, &format!("{stamp} 2")));
    if std::fs::create_dir_all(&bin).is_ok() && std::fs::rename(&other, &binned).is_ok() {
        log_step("other_copy", "moved_to_bin", None);
    } else {
        log_step("other_copy", "failed", None);
    }
}

/// DSK-MOVE-5: registers the copy with Launch Services, so the Dock, Spotlight and Finder open it, then
/// removes the old copy's registration when its folder is writable (a mounted disk image is not). The
/// old copy's files are not touched. A failure is logged as `move.register` and the move goes on.
// spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-5
fn register(bundle: &Path, target: &Path, tools: &dyn MoveTools) {
    let logged = |step: &'static str, result: Result<(), i32>| match result {
        Ok(()) => tracing::info!(
            component = "desktop",
            step,
            outcome = "done",
            "move.register"
        ),
        Err(code) => {
            tracing::warn!(
                component = "desktop",
                step,
                outcome = "failed",
                code,
                "move.register"
            )
        }
    };
    logged(
        "register_copy",
        tools.run(LSREGISTER, &[OsStr::new("-f"), target.as_os_str()]),
    );
    let writable = bundle.parent().is_some_and(|folder| {
        tools
            .run("/bin/test", &[OsStr::new("-w"), folder.as_os_str()])
            .is_ok()
    });
    if writable {
        logged(
            "unregister_old",
            tools.run(LSREGISTER, &[OsStr::new("-u"), bundle.as_os_str()]),
        );
    }
}

/// The real tools.
pub struct SystemTools;

impl MoveTools for SystemTools {
    fn run(&self, program: &str, args: &[&OsStr]) -> Result<(), i32> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| -1)?;
        let started = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(()),
                Ok(Some(status)) => return Err(status.code().unwrap_or(-1)),
                Ok(None) if started.elapsed() >= TOOL_LIMIT => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(-1);
                }
                Ok(None) => std::thread::sleep(Duration::from_millis(100)),
                Err(_) => return Err(-1),
            }
        }
    }

    fn open_after_exit(&self, pid: u32, target: &Path) -> std::io::Result<()> {
        // `$1` is the process to wait for, `$2` the copy: neither is ever part of the script's text.
        const SCRIPT: &str = "i=0; while kill -0 \"$1\" 2>/dev/null && [ $i -lt 300 ]; do sleep 0.2; i=$((i+1)); done; exec /usr/bin/open \"$2\"";
        Command::new("/bin/sh")
            .arg("-c")
            .arg(SCRIPT)
            .arg("ordin-move")
            .arg(pid.to_string())
            .arg(target)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    struct Dir(PathBuf);
    impl Dir {
        fn new(tag: &str) -> Dir {
            let path = std::env::temp_dir().join(format!(
                "ordin-move-{tag}-{}-{}",
                std::process::id(),
                uuid::Uuid::now_v7()
            ));
            std::fs::create_dir_all(&path).unwrap();
            Dir(path)
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A bundle at `<root>/<folder>/ordin.app` with its executable.
    fn bundle(root: &Path, folder: &str) -> PathBuf {
        let app = root.join(folder).join("ordin.app");
        std::fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
        std::fs::write(app.join("Contents/MacOS/ordin"), b"new").unwrap();
        app
    }

    fn copy_tree(from: &Path, to: &Path) {
        std::fs::create_dir_all(to).unwrap();
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            let dest = to.join(entry.file_name());
            if entry.file_type().unwrap().is_dir() {
                copy_tree(&entry.path(), &dest);
            } else {
                std::fs::copy(entry.path(), dest).unwrap();
            }
        }
    }

    /// Copies as `ditto` does, or fails part-way as told; records every call.
    #[derive(Default)]
    struct FakeTools {
        ditto_fails: bool,
        start_fails: bool,
        /// The running bundle's folder is not writable, as a mounted disk image is not.
        read_only: bool,
        /// The main Applications folder (`<root>/system/Applications` in tests) is writable.
        system_writable: bool,
        register_fails: bool,
        calls: RefCell<Vec<String>>,
        lsregister: RefCell<Vec<(String, PathBuf)>>,
        opened: RefCell<Option<(u32, PathBuf)>>,
    }

    impl MoveTools for FakeTools {
        fn run(&self, program: &str, args: &[&OsStr]) -> Result<(), i32> {
            self.calls.borrow_mut().push(program.to_owned());
            if program == "/bin/test" {
                let system = Path::new(args[1]).ends_with("system/Applications");
                let ok = if system {
                    self.system_writable
                } else {
                    !self.read_only
                };
                return if ok { Ok(()) } else { Err(1) };
            }
            if program == LSREGISTER {
                self.lsregister.borrow_mut().push((
                    args[0].to_string_lossy().into_owned(),
                    PathBuf::from(args[1]),
                ));
                return if self.register_fails { Err(5) } else { Ok(()) };
            }
            if program == "/usr/bin/ditto" {
                let (from, to) = (Path::new(args[0]), Path::new(args[1]));
                if self.ditto_fails {
                    std::fs::create_dir_all(to.join("Contents")).unwrap();
                    return Err(1);
                }
                copy_tree(from, to);
            }
            Ok(())
        }

        fn open_after_exit(&self, pid: u32, target: &Path) -> std::io::Result<()> {
            if self.start_fails {
                return Err(std::io::Error::other("no shell"));
            }
            *self.opened.borrow_mut() = Some((pid, target.to_path_buf()));
            Ok(())
        }
    }

    /// The main Applications folder of a test: `<home>/../system/Applications`.
    fn system_of(home: &Path) -> PathBuf {
        home.parent().unwrap().join("system/Applications")
    }

    fn mv(
        app: &Path,
        home: &Path,
        stamp: &str,
        pid: u32,
        tools: &FakeTools,
    ) -> Result<PathBuf, MoveError> {
        move_bundle(app, &system_of(home), home, stamp, pid, tools)
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-1
    #[test]
    fn table_is_it_installed() {
        let root = Dir::new("installed");
        let home = root.0.join("home");
        let cases = [
            (bundle(&home, "Applications"), true),
            (bundle(&root.0, "Volumes/ordin"), false),
            (bundle(&home, "Downloads"), false),
            (bundle(&home, "Applications/Tools"), false),
        ];
        for (app, installed) in cases {
            assert_eq!(is_installed(&app, &home), installed, "{}", app.display());
        }
        assert!(is_installed(Path::new("/Applications/ordin.app"), &home));
        let exe = home.join("Downloads/ordin.app/Contents/MacOS/ordin");
        assert_eq!(bundle_of(&exe), Some(home.join("Downloads/ordin.app")));
        assert_eq!(bundle_of(Path::new("/usr/local/bin/ordin")), None);
    }

    // Scenario: Happy path — opened from the disk image
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-2
    #[test]
    fn happy_path_opened_from_the_disk_image() {
        let root = Dir::new("happy");
        let home = root.0.join("home");
        std::fs::create_dir_all(&home).unwrap();
        let app = bundle(&root.0, "Volumes/ordin");
        let tools = FakeTools {
            read_only: true,
            ..FakeTools::default()
        };
        let target = mv(&app, &home, "2026-02-12 18.00.00", 42, &tools).unwrap();
        assert_eq!(target, home.join("Applications/ordin.app"));
        assert_eq!(
            std::fs::read(target.join("Contents/MacOS/ordin")).unwrap(),
            b"new"
        );
        assert_eq!(
            *tools.calls.borrow(),
            [
                "/bin/test",
                "/usr/bin/ditto",
                "/usr/bin/xattr",
                LSREGISTER,
                "/bin/test"
            ]
        );
        assert_eq!(*tools.opened.borrow(), Some((42, target)));
    }

    // Scenario: Edge — ordin opened again after the move is the moved copy (DSK-MOVE-5)
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-5
    #[test]
    fn edge_the_copy_is_registered_and_the_old_copy_unregistered() {
        let root = Dir::new("register");
        let home = root.0.join("home");
        let app = bundle(&home, "Downloads");
        let tools = FakeTools::default();
        let target = mv(&app, &home, "s", 9, &tools).unwrap();
        assert_eq!(
            *tools.lsregister.borrow(),
            [
                ("-f".to_owned(), target.clone()),
                ("-u".to_owned(), app.clone())
            ]
        );
        assert!(app.exists(), "the old copy's files are not touched");
        assert_eq!(*tools.opened.borrow(), Some((9, target)));
    }

    // Scenario: Edge — opened from the disk image, only the copy is registered (DSK-MOVE-5)
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-5
    #[test]
    fn edge_a_disk_image_copy_is_never_unregistered() {
        let root = Dir::new("register-dmg");
        let home = root.0.join("home");
        let app = bundle(&root.0, "Volumes/ordin");
        let tools = FakeTools {
            read_only: true,
            ..FakeTools::default()
        };
        let target = mv(&app, &home, "s", 9, &tools).unwrap();
        assert_eq!(*tools.lsregister.borrow(), [("-f".to_owned(), target)]);
    }

    // Scenario: Error — registering fails and the move goes on (DSK-MOVE-5)
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-5
    #[test]
    fn error_a_failed_registration_is_logged_and_the_move_goes_on() {
        let root = Dir::new("register-fails");
        let home = root.0.join("home");
        let app = bundle(&home, "Downloads");
        let tools = FakeTools {
            register_fails: true,
            ..FakeTools::default()
        };
        let target = mv(&app, &home, "s", 3, &tools).unwrap();
        assert_eq!(tools.lsregister.borrow().len(), 2, "both steps are tried");
        assert_eq!(*tools.opened.borrow(), Some((3, target)));
    }

    // Scenario: Edge case — an older copy is there
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-2
    #[test]
    fn edge_an_older_copy_goes_to_the_bin() {
        let root = Dir::new("older");
        let home = root.0.join("home");
        let older = bundle(&home, "Applications");
        std::fs::write(older.join("Contents/MacOS/ordin"), b"old").unwrap();
        let app = bundle(&home, "Downloads");
        mv(&app, &home, "2026-02-12 18.00.00", 7, &FakeTools::default()).unwrap();
        let binned = home.join(".Trash/ordin 2026-02-12 18.00.00.app/Contents/MacOS/ordin");
        assert_eq!(std::fs::read(binned).unwrap(), b"old");
        assert_eq!(
            std::fs::read(home.join("Applications/ordin.app/Contents/MacOS/ordin")).unwrap(),
            b"new"
        );
    }

    // Scenario: Error path — the copy fails
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-3
    #[test]
    fn error_path_a_failed_copy_leaves_no_partial_copy() {
        let root = Dir::new("copy-fails");
        let home = root.0.join("home");
        let app = bundle(&root.0, "Volumes/ordin");
        let tools = FakeTools {
            ditto_fails: true,
            ..FakeTools::default()
        };
        assert_eq!(
            mv(&app, &home, "s", 1, &tools),
            Err(MoveError::CopyFailed)
        );
        assert!(!home.join("Applications/ordin.app").exists());
        assert!(tools.opened.borrow().is_none());
    }

    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-3
    #[test]
    fn error_path_the_copy_cannot_be_started() {
        let root = Dir::new("start-fails");
        let home = root.0.join("home");
        let app = bundle(&root.0, "Volumes/ordin");
        let tools = FakeTools {
            start_fails: true,
            ..FakeTools::default()
        };
        assert_eq!(
            mv(&app, &home, "s", 1, &tools),
            Err(MoveError::StartFailed)
        );
        assert!(
            home.join("Applications/ordin.app").exists(),
            "the copy stays"
        );
    }

    // Scenario: Happy path — the main Applications folder is writable (DSK-MOVE-6)
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-6
    #[test]
    fn happy_path_the_copy_goes_to_the_main_applications_folder() {
        let root = Dir::new("system");
        let home = root.0.join("home");
        let older = bundle(&home, "Applications");
        std::fs::write(older.join("Contents/MacOS/ordin"), b"old").unwrap();
        let app = bundle(&home, "Downloads");
        let tools = FakeTools {
            system_writable: true,
            ..FakeTools::default()
        };
        let target = mv(&app, &home, "2026-12-06 17.00.00", 4, &tools).unwrap();
        assert_eq!(target, system_of(&home).join("ordin.app"));
        assert_eq!(
            std::fs::read(target.join("Contents/MacOS/ordin")).unwrap(),
            b"new"
        );
        assert!(!older.exists(), "the copy in ~/Applications goes to the Bin");
        let binned = home.join(".Trash/ordin 2026-12-06 17.00.00 2.app/Contents/MacOS/ordin");
        assert_eq!(std::fs::read(binned).unwrap(), b"old");
        assert!(tools
            .lsregister
            .borrow()
            .contains(&("-u".to_owned(), older.clone())));
        assert_eq!(
            older_copy_that_stays(&app, &system_of(&home), &home, &tools),
            None
        );
        assert_eq!(*tools.opened.borrow(), Some((4, target)));
    }

    // Scenario: Edge — the main Applications folder is not writable and holds an older copy (DSK-MOVE-6)
    // spec: ordin-desktop/components/OrdinDesktop#DSK-MOVE-6
    #[test]
    fn edge_an_older_copy_in_an_unwritable_main_folder_stays_and_is_named() {
        let root = Dir::new("system-locked");
        let home = root.0.join("home");
        let stays = bundle(&root.0, "system/Applications");
        let app = bundle(&home, "Downloads");
        let tools = FakeTools::default();
        assert_eq!(
            older_copy_that_stays(&app, &system_of(&home), &home, &tools),
            Some(stays.clone())
        );
        let target = mv(&app, &home, "s", 5, &tools).unwrap();
        assert_eq!(target, home.join("Applications/ordin.app"));
        assert!(stays.exists(), "a folder ordin cannot write keeps its copy");
        assert!(!tools
            .lsregister
            .borrow()
            .contains(&("-u".to_owned(), stays.clone())));
    }

    #[test]
    fn the_bin_name_carries_the_product_and_the_time() {
        assert_eq!(
            bin_name(OsStr::new("ordin.app"), "2026-02-12 18.00.00"),
            PathBuf::from("ordin 2026-02-12 18.00.00.app")
        );
    }

    // The real tools: a tool's exit code comes back, and a missing one is -1.
    #[cfg(unix)]
    #[test]
    fn system_tools_report_the_exit_code() {
        assert_eq!(
            SystemTools.run("/bin/sh", &[OsStr::new("-c"), OsStr::new("exit 0")]),
            Ok(())
        );
        assert_eq!(
            SystemTools.run("/bin/sh", &[OsStr::new("-c"), OsStr::new("exit 3")]),
            Err(3)
        );
        assert_eq!(SystemTools.run("/no/such/tool", &[]), Err(-1));
    }
}
