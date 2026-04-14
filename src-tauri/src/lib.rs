mod commands;
mod config;
mod parser;
mod state;
mod types;
mod watcher;

use commands::resolve_claude_path;
use state::new_shared;
use tauri::Emitter;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let shared_state = new_shared();
    let state_for_watcher = shared_state.clone();

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .manage(shared_state.clone())
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::set_config,
            commands::move_conversation,
            commands::search_conversations,
            commands::get_projects,
            commands::open_in_terminal,
            commands::open_in_editor,
            commands::refresh,
        ])
        .setup(move |app| {
            let app_handle = app.handle().clone();

            // Start file watcher
            let cfg = config::load();
            let claude_path = resolve_claude_path(&cfg.claude_code_path);
            let projects_path = claude_path.join("projects");

            if projects_path.exists() {
                let mut rx = watcher::start(projects_path);
                let watch_app = app_handle.clone();
                let watch_state = state_for_watcher.clone();

                tokio::spawn(async move {
                    while let Some(event) = rx.recv().await {
                        match event {
                            watcher::WatchEvent::Changed(path) => {
                                if let Some(conv) = parser::parse_file(&path) {
                                    let id = conv.id.clone();
                                    let mut st =
                                        watch_state.lock().unwrap_or_else(|e| e.into_inner());
                                    st.upsert(conv);
                                    if let Some(final_conv) = st.get(&id).cloned() {
                                        drop(st);
                                        let _ = watch_app
                                            .emit("van-claude://conversation-updated", &final_conv);
                                    }
                                }
                            }
                            watcher::WatchEvent::Deleted(path) => {
                                let id = path
                                    .file_stem()
                                    .and_then(|s| s.to_str())
                                    .unwrap_or("")
                                    .to_string();
                                if !id.is_empty() {
                                    let mut st =
                                        watch_state.lock().unwrap_or_else(|e| e.into_inner());
                                    st.remove(&id);
                                    drop(st);
                                    let _ = watch_app
                                        .emit("van-claude://conversations-removed", vec![id]);
                                }
                            }
                        }
                    }
                });
            }

            // Trigger initial scan in background
            let scan_app = app_handle.clone();
            let scan_state = shared_state.clone();
            tokio::spawn(async move {
                commands::run_refresh(scan_app, scan_state).await;
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
