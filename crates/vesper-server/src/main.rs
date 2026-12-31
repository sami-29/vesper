use std::path::PathBuf;
use std::sync::Arc;

use vesper_server::{AppState, DEFAULT_BIND_ADDR, build_router};
use vesper_storage::{OsKeychain, Vault, VaultMode};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = std::env::var("VESPER_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("data/vesper"));
    let web_dist = std::env::var("VESPER_WEB_DIST")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from("apps/web/dist"));
    let bind_addr =
        std::env::var("VESPER_BIND_ADDR").unwrap_or_else(|_| DEFAULT_BIND_ADDR.to_string());

    let keychain = OsKeychain::default();
    let vault = Vault::open_with_keystore(&data_dir, VaultMode::Primary, &keychain)?;
    let state = Arc::new(AppState::with_default_http(vault));
    let app = build_router(state, Some(web_dist));

    let listener = tokio::net::TcpListener::bind(&bind_addr).await?;
    println!("Vesper local server listening on http://{bind_addr}");
    axum::serve(listener, app).await?;
    Ok(())
}
