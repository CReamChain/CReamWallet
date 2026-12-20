use std::path::PathBuf;

use slint::ComponentHandle;

use crate::AppWindow;

pub fn install(window: &AppWindow) {
    window.set_license_text(load("wallet").into());
    let weak = window.as_weak();
    window.on_show_licenses(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        window.set_licenses_mode(true);
        window.set_license_text(load("wallet").into());
    });
    let weak = window.as_weak();
    window.on_select_license(move |kind| {
        if let Some(window) = weak.upgrade() {
            window.set_license_text(load(kind.as_str()).into());
        }
    });
}

fn load(kind: &str) -> String {
    let name = match kind {
        "notice" => "NOTICE",
        "third-party" => "THIRD-PARTY-LICENSES.txt",
        _ => "LICENSE",
    };
    std::fs::read_to_string(data_path(name)).unwrap_or_else(|_| match name {
        "LICENSE" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/LICENSE")).to_string(),
        "NOTICE" => include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/NOTICE")).to_string(),
        _ => include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/THIRD-PARTY-LICENSES.txt"
        ))
        .to_string(),
    })
}

fn data_path(name: &str) -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|executable| executable.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
        .join(name)
}

#[cfg(test)]
mod tests {
    use super::load;

    #[test]
    fn bundled_license_documents_are_readable() {
        assert!(load("wallet").contains("GNU GENERAL PUBLIC LICENSE"));
        assert!(load("notice").contains("CReamChainCLI"));
        let dependencies = load("third-party");
        assert!(dependencies.contains("CReamChainCLI: v0.1.2"));
        assert!(dependencies.contains("MIT License"));
    }
}
