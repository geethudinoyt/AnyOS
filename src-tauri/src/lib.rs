mod agent;
mod agent_connect;
mod apps;
mod audit;
mod automation;
mod backups;
mod bootstrap;
pub mod builder;
mod catalog;
mod clipboard;
mod clock;
mod display;
mod doctor;
mod editors;
mod fileshare;
mod gpu;
mod health;
mod imagelib;
mod insight;
mod keys;
mod onboarding;
mod packs;
mod planner;
mod power;
mod profiles;
mod qemu;
mod recipes;
mod safety;
mod scheduled;
mod screenshots;
mod seed;
mod selftest;
mod settings;
mod single_instance;
mod storage;
mod store;
mod templates;
mod terminal;
mod tools;
mod updates;
mod vm;
mod vmmgmt;
mod vnc;

use std::sync::Mutex;
use tauri::Manager;

pub struct AppState {
    pub children: Mutex<std::collections::HashMap<String, std::process::Child>>,
    pub ws_ports: Mutex<std::collections::HashMap<String, vnc::VncBridge>>,
    pub terminals: terminal::Terminals,
}

/// Fit the initial window inside the monitor's logical work area. On a
/// 1366x768 laptop at 125% scaling, or a 1080p screen at 150%, the default
/// 1320x787 window would otherwise open larger than the visible desktop.
/// This keeps the same size on roomy screens and shrinks gracefully on
/// high-DPI ones, with the CSS breakpoints taking over below 1020px.
fn fit_window_to_screen(window: &tauri::WebviewWindow) {
    let Ok(Some(monitor)) = window.current_monitor() else {
        return;
    };
    let scale = monitor.scale_factor().max(1.0);
    let logical_w = monitor.size().width as f64 / scale;
    let logical_h = monitor.size().height as f64 / scale;
    // Leave room for the Windows taskbar and window frame.
    let avail_w = (logical_w - 32.0).max(640.0);
    let avail_h = (logical_h - 96.0).max(480.0);
    let min_w = 900.0_f64.min(avail_w);
    let min_h = 560.0_f64.min(avail_h);
    let want_w = 1320.0_f64.min(avail_w).max(min_w);
    let want_h = 787.0_f64.min(avail_h).max(min_h);
    let _ = window.set_min_size(Some(tauri::LogicalSize::new(min_w, min_h)));
    let _ = window.set_size(tauri::LogicalSize::new(want_w, want_h));
    let _ = window.center();
}

pub fn run() {
    // One app, one window: a second launch focuses the first instead of
    // fighting over the same WebView2 profile (which crashes). Held for the
    // whole lifetime of `run`, so the OS lock is released when AnyOS exits.
    let _instance = single_instance::acquire();

    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState {
            children: Mutex::new(Default::default()),
            ws_ports: Mutex::new(Default::default()),
            terminals: Default::default(),
        })
        // Closing the window pauses every running machine instead of killing
        // it, so the next launch comes back to the same desktop in about a
        // second rather than a cold boot.
        .on_window_event(|_window, event| {
            if let tauri::WindowEvent::CloseRequested { .. } = event {
                vm::suspend_all();
            }
        })
        .setup(|app| {
            #[cfg(target_os = "windows")]
            {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window_vibrancy::apply_mica(&window, Some(true));
                    fit_window_to_screen(&window);
                }
            }
            // A release can ship QEMU inside the app; tell the locator where
            // Tauri unpacked resources so it finds that copy first.
            if let Ok(dir) = app.path().resource_dir() {
                qemu::set_resource_dir(Some(dir));
            }
            store::migrate_legacy_location();
            let _ = store::ensure_dirs();
            storage::spawn_watcher(app.handle().clone());
            power::spawn_watcher(app.handle().clone());
            scheduled::spawn_watcher();
            automation::init(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            qemu::qemu_status,
            qemu::open_target,
            clipboard::clipboard_read_text,
            clipboard::clipboard_write_text,
            clipboard::clipboard_history,
            clipboard::clipboard_clear_history,
            fileshare::guest_list_dir,
            fileshare::guest_read_file,
            fileshare::guest_mkdir,
            fileshare::guest_rename,
            fileshare::guest_delete,
            fileshare::guest_upload_file,
            fileshare::guest_download_file,
            fileshare::list_share_files,
            fileshare::transfer_share_files,
            fileshare::share_health,
            fileshare::repair_share_folder,
            agent::sync_activity,
            agent::sync_now,
            vm::set_vm_offline,
            vm::set_vm_ephemeral,
            vm::reset_vm_now,
            vm::set_sync_controls,
            bootstrap::bootstrap_status,
            bootstrap::bootstrap_run,
            bootstrap::bootstrap_prepare_engine,
            bootstrap::setup_choice,
            bootstrap::save_setup_choice,
            bootstrap::bootstrap_check_updates,
            bootstrap::bootstrap_install_update,
            bootstrap::bootstrap_rollback_info,
            bootstrap::bootstrap_rollback_content,
            updates::check_app_update,
            updates::install_app_update,
            updates::update_signing_info,
            updates::update_history,
            doctor::doctor_check,
            doctor::doctor_repair,
            doctor::doctor_check_one,
            doctor::doctor_fix,
            insight::vm_metrics,
            insight::list_guest_processes,
            insight::kill_guest_process,
            insight::storage_dashboard,
            insight::disk_check,
            insight::repair_disk,
            insight::vm_benchmark,
            health::list_vm_health,
            health::why_is_it_slow,
            selftest::run_self_test,
            selftest::repair_component,
            storage::storage_report,
            storage::snooze_storage_alert,
            onboarding::apply_role_preset,
            onboarding::list_role_presets,
            onboarding::skip_welcome,
            vm::create_tutorial_vm,
            vm::set_share_permissions,
            scheduled::maintenance_status,
            scheduled::run_scheduled_snapshot_now,
            scheduled::run_scheduled_backup_now,
            screenshots::export_screenshots_now,
            screenshots::screenshots_folder,
            editors::editor_status,
            editors::remote_ssh_info,
            editors::write_remote_ssh_config,
            editors::install_editor_remote_extension,
            editors::open_in_editor,
            planner::plan_request,
            planner::execute_action_plan,
            gpu::gpu_status,
            gpu::gpu_app_guidance,
            gpu::gpu_install_runtime,
            gpu::gpu_test,
            gpu::gpu_list_scripts,
            gpu::gpu_run_script,
            gpu::gpu_add_example,
            apps::list_apps,
            apps::list_installed_apps,
            apps::install_app,
            apps::update_app,
            apps::uninstall_app,
            apps::flatpak_status,
            apps::setup_flatpak,
            apps::launch_app,
            apps::preview_app_install,
            apps::check_app_catalog,
            packs::list_packs,
            packs::list_installed_packs,
            packs::install_pack,
            packs::update_pack,
            packs::uninstall_pack,
            safety::restore_point,
            safety::save_restore_point,
            safety::go_back,
            safety::list_restore_points,
            safety::create_restore_point,
            safety::restore_to_point,
            safety::delete_restore_point,
            backups::list_vm_backups,
            backups::create_vm_backup,
            backups::restore_vm_backup,
            backups::delete_vm_backup,
            backups::backups_folder,
            safety::reset_all,
            qemu::host_capacity,
            qemu::recommended_resources,
            qemu::perf_preset,
            power::power_status,
            power::guest_audio_status,
            power::set_guest_audio,
            qemu::gl_attach,
            qemu::gl_detach,
            qemu::gl_resize,
            qemu::gl_fit,
            vm::list_vms,
            vm::get_vm,
            vm::create_vm,
            vm::create_workbench_vm,
            vm::start_vm,
            vm::stop_vm,
            vm::crash_report,
            vm::dismiss_crash,
            vm::delete_vm,
            vm::vm_status,
            vm::provision_desktop,
            vm::update_vm_resources,
            vm::set_vm_gpu_mode,
            vm::extend_vm_storage,
            display::fit_guest_display,
            vm::add_port_forward,
            vm::remove_port_forward,
            vm::sync_share,
            vm::share_demo_push,
            vm::share_demo_pull,
            vm::suspend_vm,
            vm::resume_vm,
            agent::list_share_trash,
            agent::restore_share_trash,
            agent::delete_share_trash_entry,
            agent::clear_share_trash,
            agent::list_share_conflicts,
            agent::read_conflict_pair,
            agent::resolve_conflict,
            vmmgmt::rename_vm,
            vmmgmt::clone_vm,
            vmmgmt::export_vm_archive,
            vmmgmt::import_vm_archive,
            vmmgmt::export_vm_ova,
            vmmgmt::export_vm_preset,
            vmmgmt::read_vm_preset,
            vmmgmt::create_vm_from_preset,
            templates::list_project_templates,
            templates::create_vm_project,
            recipes::export_setup_recipe,
            recipes::read_setup_recipe_file,
            recipes::fetch_setup_recipe,
            recipes::apply_setup_recipe,
            automation::automation_status,
            automation::automation_recent,
            automation::set_automation_enabled,
            automation::regenerate_automation_token,
            agent::agent_health,
            agent::agent_notices,
            agent::agent_reinstall,
            agent::rotate_agent_token,
            audit::list_audit,
            audit::clear_audit,
            tools::list_guest_ports,
            tools::backup_home,
            tools::compact_vm_disk,
            tools::cleanup_scan,
            tools::cleanup_delete,
            imagelib::list_image_library,
            imagelib::verify_cached_image,
            imagelib::rename_cached_image,
            imagelib::delete_cached_image,
            imagelib::download_preflight,
            tools::create_diagnostics,
            tools::export_config,
            tools::import_config,
            tools::privacy_report,
            tools::learning_milestones,
            catalog::add_custom_distro,
            catalog::remove_custom_distro,
            profiles::get_profiles,
            terminal::start_terminal,
            terminal::write_terminal,
            terminal::resize_terminal,
            terminal::close_terminal,
            vnc::vnc_ws_port,
            catalog::get_catalog,
            catalog::cached_images,
            catalog::prepare_image,
            settings::get_settings,
            settings::save_settings,
            settings::share_root,
            settings::vm_share_dir,
            settings::data_dir,
        ])
        .run(tauri::generate_context!())
        .expect("error while running AnyOS");
}
