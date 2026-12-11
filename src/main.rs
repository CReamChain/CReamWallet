#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod node_status;

slint::include_modules!();

fn main() -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;
    let weak_window = window.as_weak();
    window.on_refresh(move || {
        let Some(window) = weak_window.upgrade() else {
            return;
        };
        window.set_loading(true);
        window.set_result("".into());

        let weak_window = window.as_weak();
        let worker = std::thread::Builder::new().spawn(move || {
            let result = node_status::read()
                .unwrap_or_else(|error| format!("Could not read node status\n{error}"));
            let _ = weak_window.upgrade_in_event_loop(move |window| {
                window.set_result(result.into());
                window.set_loading(false);
            });
        });
        if let Err(error) = worker {
            window.set_result(format!("Could not start status reader\n{error}").into());
            window.set_loading(false);
        }
    });
    window.invoke_refresh();
    window.run()
}
