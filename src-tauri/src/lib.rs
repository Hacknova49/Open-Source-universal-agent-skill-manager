mod agents;
mod archive;
mod credentials;
mod global;
mod integrations;
mod launcher;
mod library;
mod mcp;
mod models;
mod security;
mod shortcuts;
mod skills;
mod sources;
mod storage;
#[cfg(test)]
mod tests;

use agents::*;
use archive::*;
use credentials::*;
use global::*;
use integrations::*;
use jsonc_parser::{
    ParseOptions,
    cst::{CstInputValue, CstObject, CstRootNode},
};
use launcher::*;
use mcp::*;
use models::*;
use notify::{Config, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use reqwest::blocking::Client;
use rusqlite::{Connection, OptionalExtension, params};
use security::*;
use serde::{Deserialize, Serialize};
use shortcuts::*;
use skills::*;
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::{Read, Write},
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    path::{Component, Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{SystemTime, UNIX_EPOCH},
};
use storage::*;
use tauri::{
    Emitter, Manager,
    menu::{Menu, MenuItem},
    tray::TrayIconBuilder,
};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use zip::ZipArchive;

fn show_main(app: &tauri::AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let arguments = std::env::args_os()
        .skip(1)
        .map(|argument| argument.to_string_lossy().to_string())
        .collect::<Vec<_>>();
    if let Some(code) = run_credential_launcher(&arguments) {
        std::process::exit(code);
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show_main(app)
        }))
        .on_window_event(|window, event| {
            // Keep global shortcuts alive; Quit is in the tray menu.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                if window.app_handle().tray_by_id("main").is_some() && window.hide().is_ok() {
                    api.prevent_close();
                }
            }
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    handle_shortcut(app, *shortcut, event);
                })
                .build(),
        )
        .setup(|app| {
            let show = MenuItem::with_id(app, "show", "Open UASM", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let mut tray = TrayIconBuilder::with_id("main")
                .menu(&Menu::with_items(app, &[&show, &quit])?)
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "show" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            prune_staging(None);
            // Without the watcher the library still works; it just does not refresh itself.
            if let Err(error) = update_storage_watcher(app.handle()) {
                eprintln!("{error}");
            }
            start_global_sync(app.handle().clone());
            let settings = shortcut_settings(app.handle()).map_err(std::io::Error::other)?;
            let manager = app.global_shortcut();
            if let Err(error) = manager.register(settings.launcher_accelerator.as_str()) {
                eprintln!("UASM launcher shortcut is unavailable: {error}");
            }
            for binding in settings.skill_shortcuts {
                let registered = validate_accelerator(&binding.accelerator).and_then(|()| {
                    manager
                        .register(binding.accelerator.as_str())
                        .map_err(|error| error.to_string())
                });
                if let Err(error) = registered {
                    eprintln!(
                        "UASM skill shortcut '{}' is unavailable: {error}",
                        binding.accelerator
                    );
                }
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            archive::export_skill_zip,
            archive::export_skill_collection_zip,
            sources::get_github_auth_status,
            sources::set_github_token,
            sources::delete_github_token,
            library::get_app_state,
            library::set_storage_directory,
            library::move_storage_directory,
            library::create_storage_backup,
            library::restore_storage_backup,
            agents::set_agent_skill_directory,
            agents::register_custom_agent,
            agents::set_agent_presence,
            agents::remove_custom_agent,
            integrations::sync_skill,
            integrations::uninstall_skill,
            integrations::remove_skill,
            shortcuts::get_shortcut_settings,
            shortcuts::set_default_agent,
            shortcuts::set_skill_agent_target,
            shortcuts::set_launcher_shortcut,
            shortcuts::set_skill_shortcut,
            shortcuts::remove_skill_shortcut,
            launcher::get_invocation_prompt,
            launcher::get_active_agent,
            sources::get_skill_sources,
            sources::add_skill_source,
            sources::remove_skill_source,
            archive::preview_local_skill,
            archive::preview_local_archive,
            sources::preview_github_source,
            sources::preview_skill_archive,
            archive::install_staged_skill,
            security::inspect_skill,
            security::get_security_reports,
            library::set_skill_category,
            mcp::get_mcp_configurations,
            mcp::register_mcp_configuration,
            mcp::forget_mcp_configuration,
            mcp::add_mcp_server,
            mcp::update_mcp_server,
            mcp::remove_mcp_server,
            credentials::set_mcp_credential,
            credentials::delete_mcp_credential,
            integrations::get_capability_matrix,
            global::preview_global_switch,
            global::connect_agents_to_global,
            global::disconnect_agent_from_global,
            global::set_global_skill_enabled,
            global::set_global_link_style,
            global::sync_global_directory,
            global::set_auto_connect
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
