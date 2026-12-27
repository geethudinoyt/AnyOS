mod agent;
mod apps;
mod bootstrap;
mod catalog;
mod doctor;
mod keys;
mod packs;
mod profiles;
mod qemu;
mod safety;
mod seed;
mod settings;
mod store;
mod terminal;
mod vm;
mod vnc;

use std::sync::Mutex;
use tauri::Manager;

pub struct AppState {
    pub children: Mutex<std::collections::HashMap<String, std::process::Child>>,
    pub ws_ports: Mutex<std::collections::HashMap<String, vnc::VncBridge>>,
    pub terminals: terminal::Terminals,
}

pub fn run() {
    let builder = tauri::Builder::default();

    // One app, one window: a second launch focuses the first instead of
    // fighting over the same WebView2 profile (which crashes).
    #[cfg(desktop)]
    let builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }));

    builder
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
                }
            }
            // A release can ship QEMU inside the app; tell the locator where
            // Tauri unpacked resources so it finds that copy first.
            if let Ok(dir) = app.path().resource_dir() {
                qemu::set_resource_dir(Some(dir));
            }
            store::migrate_legacy_location();
            let _ = store::ensure_dirs();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            qemu::qemu_status,
            qemu::open_target,
            bootstrap::bootstrap_status,
            bootstrap::bootstrap_run,
            bootstrap::bootstrap_check_updates,
            bootstrap::bootstrap_install_update,
            doctor::doctor_check,
            doctor::doctor_repair,
            apps::list_apps,
            apps::install_app,
            packs::list_packs,
            packs::install_pack,
            safety::restore_point,
            safety::save_restore_point,
            safety::go_back,
            safety::reset_all,
            qemu::host_capacity,
            qemu::gl_attach,
            qemu::gl_detach,
            qemu::gl_resize,
            vm::list_vms,
            vm::get_vm,
            vm::create_vm,
            vm::create_workbench_vm,
            vm::start_vm,
            vm::stop_vm,
            vm::delete_vm,
            vm::vm_status,
            vm::provision_desktop,
            vm::sync_share,
            vm::suspend_vm,
            vm::resume_vm,
            agent::agent_health,
            agent::agent_notices,
            agent::agent_reinstall,
            catalog::add_custom_distro,
            catalog::remove_custom_distro,
            profiles::get_profiles,
            terminal::start_terminal,
            terminal::write_terminal,
            terminal::resize_terminal,
            terminal::close_terminal,
            vnc::vnc_ws_port,
            catalog::get_catalog,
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
