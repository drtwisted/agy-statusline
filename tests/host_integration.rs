use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use agy_statusline::host::{
    CommandEnv, CommandFormatOptions, CommandStrategy, DiagnosticSeverity, HookError, HookKind,
    HookState, InstallHookRequest, StatusLineOptions, StatusLinePatch, UninstallHookRequest,
    configure_status_line, diagnose_host, diagnostic_codes, displaced_hooks_sidecar_path,
    format_hook_command, inspect_hooks, install_hook, resolve_host_settings_path_with_env,
    toggle_hook, uninstall_hook,
};
use serde_json::{Value, json};

static HOST_IT_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(label: &str) -> Self {
        let seq = HOST_IT_COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "agy_statusline_host_integration_{label}_{}_{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create integration temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn create_test_binary(dir: &Path, name: &str, executable: bool) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, b"#!/bin/sh\nexit 0\n").expect("write test binary");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if executable { 0o755 } else { 0o644 };
        fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("set binary mode");
    }
    let _ = executable;
    path
}

fn read_json(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).expect("read json file")).expect("parse json")
}

#[test]
fn end_to_end_host_lifecycle_diagnose_backup_rotation_and_restore_through_symlink() {
    let temp = TempDirGuard::new("full_lifecycle");
    let home = temp.path().join("home");
    let dotfiles_dir = temp.path().join("dotfiles");
    let config_dir = temp.path().join("agy-statusline-config");
    let bin_dir = temp.path().join("bin");

    fs::create_dir_all(home.join(".gemini/antigravity-cli")).expect("create agy dir");
    fs::create_dir_all(&dotfiles_dir).expect("create dotfiles dir");
    fs::create_dir_all(&config_dir).expect("create config dir");
    fs::create_dir_all(&bin_dir).expect("create bin dir");

    let binary_name = if cfg!(windows) {
        "agy-statusline.exe"
    } else {
        "agy-statusline"
    };
    let bin_path = create_test_binary(&bin_dir, binary_name, true);
    let _node_bin = create_test_binary(
        &bin_dir,
        if cfg!(windows) { "node.exe" } else { "node" },
        true,
    );

    let env = CommandEnv {
        path_env: Some(std::env::join_paths([&bin_dir]).expect("join PATH")),
        current_exe: Some(bin_path),
        is_windows: cfg!(windows),
    };

    // Resolve paths via injectable env lookup.
    let home_os = OsString::from(home.as_os_str());
    let settings_path = resolve_host_settings_path_with_env(
        None,
        |key| match key {
            "HOME" => Some(home_os.clone()),
            _ => None,
        },
        false,
    )
    .expect("resolve unix default settings path");
    assert_eq!(
        settings_path,
        home.join(".gemini/antigravity-cli/settings.json")
    );
    let sidecar_path = displaced_hooks_sidecar_path(&config_dir);

    let real_target = dotfiles_dir.join("agy-settings.json");
    let external_status_line = json!({
        "type": "command",
        "command": "node /Users/alice/custom-status.js --compact",
        "enabled": true,
        "padding": 1,
        "customMeta": { "owner": "alice", "tags": ["v1", "custom"] }
    });
    let initial_doc = json!({
        "theme": "kanagawa",
        "telemetry": false,
        "editor": { "fontSize": 14, "tabSize": 2 },
        "statusLine": external_status_line.clone()
    });
    fs::write(
        &real_target,
        serde_json::to_vec_pretty(&initial_doc).expect("serialize initial doc"),
    )
    .expect("write real target");

    // Seed a user-created .bak file that must remain untouched across backup rotation.
    let user_backup = dotfiles_dir.join("agy-settings.json.bak");
    let user_backup_bytes = b"{\"userBackup\":true}\n";
    fs::write(&user_backup, user_backup_bytes).expect("write user backup");

    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt, symlink};
        fs::set_permissions(&real_target, fs::Permissions::from_mode(0o600))
            .expect("set 0600 permissions");
        let rel_target = Path::new("../../../dotfiles/agy-settings.json");
        symlink(rel_target, &settings_path).expect("create relative symlink");
    }
    #[cfg(not(unix))]
    {
        fs::copy(&real_target, &settings_path).expect("copy settings on non-unix");
    }

    // 1. Inspect initial state: external statusLine, no displaced snapshot yet.
    let initial_inspect = inspect_hooks(&settings_path, &sidecar_path).expect("initial inspect");
    assert!(initial_inspect.settings_exists);
    assert!(matches!(
        initial_inspect.status_line.state,
        HookState::ExternalCommand { .. }
    ));
    assert!(!initial_inspect.status_line.has_displaced_snapshot);
    assert_eq!(initial_inspect.title.state, HookState::NotInstalled);

    // 2. Non-forced install over external hook refuses without modifying disk.
    let formatted_sl = format_hook_command(
        HookKind::StatusLine,
        &CommandFormatOptions {
            strategy: CommandStrategy::Auto,
            config_path: None,
        },
        &env,
    )
    .expect("format statusLine command");
    assert_eq!(formatted_sl, "agy-statusline");

    let before_conflict_bytes = fs::read(&real_target).expect("read target before conflict");
    let conflict_err = install_hook(
        &settings_path,
        &sidecar_path,
        InstallHookRequest::status_line(&formatted_sl, None, false),
    )
    .expect_err("non-forced install over external hook must fail");
    assert!(matches!(
        conflict_err,
        HookError::ExternalCommandConflict {
            hook: HookKind::StatusLine,
            ..
        }
    ));
    assert_eq!(
        fs::read(&real_target).expect("read target after conflict"),
        before_conflict_bytes
    );
    assert!(!sidecar_path.exists());

    // 3. Forced install displaces external hook into sidecar and installs statusLine + title.
    let forced_sl = install_hook(
        &settings_path,
        &sidecar_path,
        InstallHookRequest::status_line(
            &formatted_sl,
            Some(StatusLineOptions {
                enabled: true,
                padding: 1,
                stack_with_default: false,
            }),
            true,
        ),
    )
    .expect("forced statusLine install");
    assert!(forced_sl.changed);
    assert!(forced_sl.displaced_snapshot_saved);

    let formatted_title = format_hook_command(
        HookKind::Title,
        &CommandFormatOptions {
            strategy: CommandStrategy::Auto,
            config_path: None,
        },
        &env,
    )
    .expect("format title command");
    assert_eq!(formatted_title, "agy-statusline --title");

    let installed_title = install_hook(
        &settings_path,
        &sidecar_path,
        InstallHookRequest::title(&formatted_title, None, false),
    )
    .expect("install title");
    assert!(installed_title.changed);

    // 4. Configure and toggle hooks (also drives rotating backup count past MAX_HOST_BACKUPS = 5).
    configure_status_line(
        &settings_path,
        StatusLinePatch {
            enabled: None,
            padding: Some(2),
            stack_with_default: Some(true),
        },
    )
    .expect("configure statusLine");

    toggle_hook(&settings_path, HookKind::Title, false).expect("disable title");

    // Diagnose with healthy statusLine + disabled title + displaced snapshot available.
    let warn_report = diagnose_host(&settings_path, &sidecar_path, &env);
    assert!(!warn_report.has_errors());
    assert!(warn_report.has_warnings());
    assert_eq!(warn_report.overall_severity(), DiagnosticSeverity::Warn);
    assert!(warn_report.diagnostics.iter().any(|d| {
        d.code == diagnostic_codes::HOOK_INSTALLED && d.hook == Some(HookKind::StatusLine)
    }));
    assert!(warn_report.diagnostics.iter().any(|d| {
        d.code == diagnostic_codes::HOOK_COMMAND_OK && d.hook == Some(HookKind::StatusLine)
    }));
    assert!(warn_report.diagnostics.iter().any(|d| {
        d.code == diagnostic_codes::SIDECAR_DISPLACED_AVAILABLE
            && d.hook == Some(HookKind::StatusLine)
    }));
    assert!(
        warn_report.diagnostics.iter().any(|d| {
            d.code == diagnostic_codes::HOOK_DISABLED && d.hook == Some(HookKind::Title)
        })
    );

    // Re-enable title -> doctor reports Ok overall with zero errors/warnings.
    toggle_hook(&settings_path, HookKind::Title, true).expect("re-enable title");
    let ok_report = diagnose_host(&settings_path, &sidecar_path, &env);
    assert!(!ok_report.has_errors());
    assert!(!ok_report.has_warnings());
    assert_eq!(ok_report.overall_severity(), DiagnosticSeverity::Ok);

    // Drive several more updates so total writes exceed MAX_HOST_BACKUPS (5).
    for padding in [3, 4, 5, 6] {
        configure_status_line(
            &settings_path,
            StatusLinePatch {
                enabled: None,
                padding: Some(padding),
                stack_with_default: None,
            },
        )
        .expect("configure rotating write");
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        use agy_statusline::host::MAX_HOST_BACKUPS;

        assert!(
            fs::symlink_metadata(&settings_path)
                .expect("symlink metadata")
                .file_type()
                .is_symlink(),
            "settings.json must remain a symlink"
        );
        let mode = fs::metadata(&real_target)
            .expect("target metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600, "target must keep 0600 permissions");

        let backup_files: Vec<_> = fs::read_dir(&dotfiles_dir)
            .expect("read dotfiles dir")
            .filter_map(Result::ok)
            .filter(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.starts_with("agy-settings.json.agy-statusline.") && name.ends_with(".bak")
            })
            .collect();
        assert_eq!(
            backup_files.len(),
            MAX_HOST_BACKUPS,
            "bridge must retain at most MAX_HOST_BACKUPS rotating backups"
        );
        for backup in &backup_files {
            let bmode = backup
                .metadata()
                .expect("backup metadata")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(bmode, 0o600, "backups must preserve 0600 permissions");
        }
    }

    // User-created .bak file must remain untouched and no .tmp. files may linger.
    assert_eq!(
        fs::read(&user_backup).expect("read user backup"),
        user_backup_bytes
    );
    let leftover_temps: Vec<_> = fs::read_dir(&dotfiles_dir)
        .expect("read dotfiles dir for temps")
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().contains(".tmp."))
        .collect();
    assert!(leftover_temps.is_empty());

    // settings.json must not contain any foreign bridge metadata keys.
    let current_json = read_json(&settings_path);
    let current_obj = current_json.as_object().expect("root object");
    assert_eq!(current_obj.len(), 5);
    assert_eq!(current_obj.get("theme"), Some(&json!("kanagawa")));
    assert_eq!(current_obj.get("telemetry"), Some(&json!(false)));
    assert_eq!(
        current_obj.get("editor"),
        Some(&json!({ "fontSize": 14, "tabSize": 2 }))
    );

    // 5. Diagnose Error + circuit-breaker hint when PATH no longer contains agy-statusline.
    let empty_env = CommandEnv {
        path_env: None,
        current_exe: None,
        is_windows: cfg!(windows),
    };
    let bytes_before_diag = fs::read(&real_target).expect("read before empty_env diag");
    let err_report = diagnose_host(&settings_path, &sidecar_path, &empty_env);
    assert!(err_report.has_errors());
    assert_eq!(err_report.overall_severity(), DiagnosticSeverity::Error);
    assert!(err_report.diagnostics.iter().any(|d| {
        d.code == diagnostic_codes::HOOK_COMMAND_NOT_FOUND && d.hook == Some(HookKind::StatusLine)
    }));
    let breaker_hint = err_report
        .diagnostics
        .iter()
        .find(|d| {
            d.code == diagnostic_codes::HOOK_CIRCUIT_BREAKER_HINT
                && d.hook == Some(HookKind::StatusLine)
        })
        .expect("circuit breaker hint for statusLine");
    assert!(breaker_hint.message.contains("30"));
    assert!(
        breaker_hint
            .remediation
            .as_deref()
            .is_some_and(|r| r.contains("agy"))
    );
    // Doctor must never mutate disk.
    assert_eq!(
        fs::read(&real_target).expect("read after empty_env diag"),
        bytes_before_diag
    );

    // 6. Opt-in restore-previous recovers exact external statusLine block, and clean uninstall
    //    removes title.
    let restored = uninstall_hook(
        &settings_path,
        &sidecar_path,
        UninstallHookRequest {
            hook: HookKind::StatusLine,
            force: false,
            restore_previous: true,
        },
    )
    .expect("restore previous statusLine");
    assert!(restored.changed);
    assert!(restored.restored_from_sidecar);
    assert!(matches!(
        restored.state_after,
        HookState::ExternalCommand { .. }
    ));

    let removed_title = uninstall_hook(
        &settings_path,
        &sidecar_path,
        UninstallHookRequest::new(HookKind::Title),
    )
    .expect("clean uninstall title");
    assert!(removed_title.changed);
    assert_eq!(removed_title.state_after, HookState::NotInstalled);

    let final_json = read_json(&settings_path);
    assert_eq!(final_json.get("statusLine"), Some(&external_status_line));
    assert!(final_json.get("title").is_none());
    assert_eq!(final_json.get("theme"), Some(&json!("kanagawa")));
    assert_eq!(final_json.get("telemetry"), Some(&json!(false)));
    assert_eq!(
        final_json.get("editor"),
        Some(&json!({ "fontSize": 14, "tabSize": 2 }))
    );

    let final_inspect = inspect_hooks(&settings_path, &sidecar_path).expect("final inspect");
    assert!(!final_inspect.status_line.has_displaced_snapshot);
    assert!(matches!(
        final_inspect.status_line.state,
        HookState::ExternalCommand { .. }
    ));
    assert_eq!(final_inspect.title.state, HookState::NotInstalled);

    let final_report = diagnose_host(&settings_path, &sidecar_path, &env);
    assert!(!final_report.has_errors());
    assert!(!final_report.has_warnings());
    assert_eq!(final_report.overall_severity(), DiagnosticSeverity::Ok);
}

#[test]
fn doctor_reports_boolean_misconfiguration_and_auto_repair_restores_health() {
    let temp = TempDirGuard::new("boolean_repair");
    let bin_dir = temp.path().join("bin");
    fs::create_dir_all(&bin_dir).expect("create bin dir");
    let binary_name = if cfg!(windows) {
        "agy-statusline.exe"
    } else {
        "agy-statusline"
    };
    let bin_path = create_test_binary(&bin_dir, binary_name, true);
    let env = CommandEnv {
        path_env: Some(std::env::join_paths([&bin_dir]).expect("join PATH")),
        current_exe: Some(bin_path),
        is_windows: cfg!(windows),
    };

    let settings = temp.path().join("settings.json");
    let sidecar = temp.path().join("host-displaced-hooks.json");

    fs::write(
        &settings,
        serde_json::to_vec_pretty(&json!({
            "statusLine": true,
            "title": false
        }))
        .expect("serialize boolean misconfiguration"),
    )
    .expect("write settings");

    let broken = diagnose_host(&settings, &sidecar, &env);
    assert!(broken.has_errors());
    assert!(broken.diagnostics.iter().any(|d| {
        d.code == diagnostic_codes::HOOK_BOOLEAN_MISCONFIGURATION
            && d.hook == Some(HookKind::StatusLine)
    }));
    assert!(broken.diagnostics.iter().any(|d| {
        d.code == diagnostic_codes::HOOK_BOOLEAN_MISCONFIGURATION && d.hook == Some(HookKind::Title)
    }));
    assert!(broken.diagnostics.iter().any(|d| {
        d.code == diagnostic_codes::HOOK_CIRCUIT_BREAKER_HINT
            && d.hook == Some(HookKind::StatusLine)
    }));

    // Auto-repair without force works for boolean misconfigurations.
    install_hook(
        &settings,
        &sidecar,
        InstallHookRequest::status_line("agy-statusline", None, false),
    )
    .expect("auto-repair statusLine");
    install_hook(
        &settings,
        &sidecar,
        InstallHookRequest::title("agy-statusline --title", None, false),
    )
    .expect("auto-repair title");

    let repaired = diagnose_host(&settings, &sidecar, &env);
    assert!(!repaired.has_errors());
    assert!(!repaired.has_warnings());
    assert_eq!(repaired.overall_severity(), DiagnosticSeverity::Ok);
}

#[test]
fn stale_binary_detection_and_absolute_path_refresh_restore_ok_severity() {
    let temp = TempDirGuard::new("stale_binary_refresh");
    let old_dir = temp.path().join("old_bin");
    let new_dir = temp.path().join("new_bin");
    fs::create_dir_all(&old_dir).expect("create old_bin");
    fs::create_dir_all(&new_dir).expect("create new_bin");

    let binary_name = if cfg!(windows) {
        "agy-statusline.exe"
    } else {
        "agy-statusline"
    };
    let old_bin = create_test_binary(&old_dir, binary_name, true);
    let new_bin = new_dir.join(binary_name);
    fs::write(
        &new_bin,
        b"#!/bin/sh\n# rebuilt binary with extra payload\nexit 0\n",
    )
    .expect("write new binary");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&new_bin, fs::Permissions::from_mode(0o755)).expect("chmod new binary");
    }

    let env = CommandEnv {
        path_env: Some(std::env::join_paths([&old_dir]).expect("join PATH")),
        current_exe: Some(new_bin.clone()),
        is_windows: cfg!(windows),
    };

    let settings = temp.path().join("settings.json");
    let sidecar = temp.path().join("host-displaced-hooks.json");

    // 1. Bare `agy-statusline` resolves to `old_bin` on PATH, differing from `current_exe` (`new_bin`).
    install_hook(
        &settings,
        &sidecar,
        InstallHookRequest::status_line("agy-statusline", None, false),
    )
    .expect("install bare statusLine");
    install_hook(
        &settings,
        &sidecar,
        InstallHookRequest::title("agy-statusline --title", None, false),
    )
    .expect("install bare title");

    let stale_report = diagnose_host(&settings, &sidecar, &env);
    assert!(!stale_report.has_errors());
    assert!(stale_report.has_warnings());
    assert_eq!(stale_report.overall_severity(), DiagnosticSeverity::Warn);
    let canon_old = fs::canonicalize(&old_bin).expect("canon old");
    let canon_new = fs::canonicalize(&new_bin).expect("canon new");

    for hook in [HookKind::StatusLine, HookKind::Title] {
        let diag = stale_report
            .diagnostics
            .iter()
            .find(|d| d.code == diagnostic_codes::HOOK_COMMAND_STALE && d.hook == Some(hook))
            .expect("stale warning for hook");
        assert!(diag.message.contains(&canon_old.display().to_string()));
        assert!(diag.message.contains(&canon_new.display().to_string()));
    }

    // 2. Refresh both hooks using `CommandStrategy::AbsolutePath(new_bin)` -> clears `hook.command_stale`.
    let refreshed_sl = format_hook_command(
        HookKind::StatusLine,
        &CommandFormatOptions {
            strategy: CommandStrategy::AbsolutePath(new_bin.clone()),
            config_path: None,
        },
        &env,
    )
    .expect("format refreshed statusLine");
    let refreshed_title = format_hook_command(
        HookKind::Title,
        &CommandFormatOptions {
            strategy: CommandStrategy::AbsolutePath(new_bin),
            config_path: None,
        },
        &env,
    )
    .expect("format refreshed title");

    install_hook(
        &settings,
        &sidecar,
        InstallHookRequest::status_line(refreshed_sl, None, false),
    )
    .expect("refresh statusLine");
    install_hook(
        &settings,
        &sidecar,
        InstallHookRequest::title(refreshed_title, None, false),
    )
    .expect("refresh title");

    let clean_report = diagnose_host(&settings, &sidecar, &env);
    assert!(!clean_report.has_errors());
    assert!(!clean_report.has_warnings());
    assert_eq!(clean_report.overall_severity(), DiagnosticSeverity::Ok);
}
