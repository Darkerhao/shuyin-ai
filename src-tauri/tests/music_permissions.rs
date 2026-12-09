use tauri::ipc::Origin;

fn music_context() -> tauri::Context<tauri::Wry> {
    // Expand once: macOS embeds a uniquely named Info.plist symbol here.
    tauri::generate_context!()
}

#[test]
fn local_music_commands_are_allowed_in_main_window() {
    let mut context = music_context();
    let authority = context.runtime_authority_mut();
    for command in [
        "link_music_asset",
        "list_music_assets",
        "list_assets",
        "media_asset_path",
    ] {
        assert!(
            authority
                .resolve_access(command, "main", "main", &Origin::Local)
                .is_some(),
            "Command {command} not allowed by ACL in main window"
        );
    }
}

#[test]
fn local_music_linking_is_denied_outside_local_main_window() {
    let mut context = music_context();
    let authority = context.runtime_authority_mut();
    for window in ["audio-notebook", "douyin-publish"] {
        assert!(authority
            .resolve_access("list_music_assets", window, window, &Origin::Local)
            .is_none());
        assert!(authority
            .resolve_access("link_music_asset", window, window, &Origin::Local)
            .is_none());
    }
    let remote = Origin::Remote {
        url: "https://example.com".parse().unwrap(),
    };
    assert!(authority
        .resolve_access("list_music_assets", "main", "main", &remote)
        .is_none());
    assert!(authority
        .resolve_access("link_music_asset", "main", "main", &remote)
        .is_none());
}
