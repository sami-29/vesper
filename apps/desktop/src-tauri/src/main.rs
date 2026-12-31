#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::Arc;

use tauri::Manager;
use vesper_server::{AppState, DEFAULT_BIND_ADDR, build_router};
use vesper_storage::{OsKeychain, Vault, VaultMode};

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .unwrap_or_else(|_| PathBuf::from("data/vesper"));

            let keychain = OsKeychain::default();
            let vault = Vault::open_with_keystore(&data_dir, VaultMode::Primary, &keychain)
                .map_err(|e| std::io::Error::other(e.to_string()))?;
            let state = Arc::new(AppState::with_default_http(vault));
            let router = build_router(state, None);

            tauri::async_runtime::spawn(async move {
                if let Ok(listener) = tokio::net::TcpListener::bind(DEFAULT_BIND_ADDR).await {
                    let _ = axum::serve(listener, router).await;
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Vesper desktop application");
}
