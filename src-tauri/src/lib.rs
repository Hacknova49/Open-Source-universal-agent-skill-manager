mod activity;
mod agents;
mod archive;
mod cli;
mod credentials;
mod editor;
mod git_backup;
mod global;
mod health;
mod integrations;
mod launcher;
mod library;
mod marketplace;
mod mcp;
mod models;
mod picker;
mod presets;
mod progress;
mod projects;
mod security;
mod sharing;
mod shortcuts;
mod skills;
mod sources;
mod startup;
mod storage;
mod tagging;
#[cfg(test)]
mod tests;
mod typing;
mod updates;

use activity::{record_activity, skill_tags};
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
use progress::{Progress, in_parallel, report_progress_to};
use reqwest::blocking::Client;
use rusqlite::{Connection, OptionalExtension, params};
use security::*;
use serde::{Deserialize, Serialize};
use shortcuts::*;
use skills::*;
use startup::*;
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
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};
use updates::{note_staged_origin, save_origin, skill_origins, staged_origin};
use zip::ZipArchive;

pub use cli::run_cli;

fn show_main<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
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
    let hidden = starts_hidden(&arguments);
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, arguments, _| {
            if !starts_hidden(&arguments) {
                show_main(app)
            }
        }))
        .plugin(tauri_plugin_autostart::Builder::new().arg(HIDDEN).build())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::Focused(false) = event {
                picker::picker_lost_focus(window);
            }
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
        .setup(move |app| {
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
            // The window is created hidden, so it does not flash at sign-in.
            if !hidden {
                show_main(app.handle());
            }
            prune_staging(None);
            report_progress_to(app.handle().clone());
            // Without the watcher the library still works; it just does not refresh itself.
            if let Err(error) = update_storage_watcher(app.handle()) {
                eprintln!("{error}");
            }
            start_global_sync(app.handle().clone());
            git_backup::start_git_backup(app.handle().clone());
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
            shortcuts::set_shortcut_typing,
            launcher::get_invocation_prompt,
            launcher::get_active_agent,
            picker::get_picker,
            picker::pick_skill,
            picker::close_picker,
            sharing::share_group,
            sharing::preview_shared_group,
            sources::get_skill_sources,
            sources::add_skill_source,
            sources::remove_skill_source,
            archive::preview_local_skill,
            archive::preview_local_archive,
            sources::preview_github_source,
            sources::preview_skill_archive,
            archive::install_staged_skill,
            archive::install_staged_skills,
            security::inspect_skill,
            security::get_security_reports,
            security::get_security_status,
            security::inspect_all_skills,
            security::set_security_review,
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
            global::set_auto_connect,
            marketplace::search_marketplace,
            marketplace::preview_marketplace_skill,
            presets::get_presets,
            presets::save_preset,
            presets::delete_preset,
            presets::apply_preset,
            presets::get_groups,
            presets::save_group,
            presets::delete_group,
            presets::apply_group,
            updates::check_skill_updates,
            updates::apply_skill_update,
            updates::read_skill_document,
            startup::get_start_at_login,
            startup::set_start_at_login,
            activity::get_activity,
            activity::set_skill_tags,
            health::get_skill_health,
            editor::open_skill_document,
            editor::save_skill_document,
            editor::create_skill,
            cli::get_cli_status,
            cli::install_cli_skill,
            projects::get_projects,
            projects::add_project,
            projects::forget_project,
            projects::get_project,
            projects::add_skills_to_project,
            projects::review_project_skill,
            projects::update_project_skill,
            projects::save_project_skill_to_library,
            projects::remove_project_skill,
            projects::write_team_manifest,
            projects::install_team_skills,
            git_backup::get_git_backup_status,
            git_backup::connect_git_backup,
            git_backup::disconnect_git_backup,
            git_backup::sync_git_backup,
            git_backup::set_git_backup_automatic,
            git_backup::resolve_git_backup_conflict,
            git_backup::approve_git_backup_skill,
            git_backup::get_git_backup_history,
            git_backup::get_git_backup_version,
            git_backup::restore_git_backup_skill,
            git_backup::restore_git_backup_library
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
