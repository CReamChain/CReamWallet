#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(windows)]
mod account;
#[cfg(windows)]
mod account_view;
#[cfg(windows)]
mod account_windows;
mod license_view;
mod node_status;
#[cfg(windows)]
mod transfer_view;
#[cfg(windows)]
mod transfers;

use std::rc::Rc;
use std::sync::{Arc, Mutex};

slint::include_modules!();

#[derive(Clone, Copy)]
enum View {
    Status,
    Blocks(usize),
}

enum Response {
    Status(String),
    Blocks(Arc<node_status::VerifiedBlocks>),
}

#[derive(Default)]
struct BlockNavigation {
    blocks: Option<Arc<node_status::VerifiedBlocks>>,
    next: Option<usize>,
}

fn main() -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;
    license_view::install(&window);
    let navigation = Arc::new(Mutex::new(BlockNavigation::default()));
    let weak_window = window.as_weak();
    let load = {
        let navigation = Arc::clone(&navigation);
        Rc::new(move |view| {
            if let Some(window) = weak_window.upgrade() {
                load_view(&window, Arc::clone(&navigation), view);
            }
        })
    };
    let show_blocks = Rc::clone(&load);
    window.on_show_blocks(move || show_blocks(View::Blocks(0)));
    let show_status = Rc::clone(&load);
    window.on_show_status(move || show_status(View::Status));
    let refresh = Rc::clone(&load);
    let weak_window = window.as_weak();
    window.on_refresh(move || {
        if let Some(window) = weak_window.upgrade() {
            refresh(if window.get_blocks_mode() {
                View::Blocks(0)
            } else {
                View::Status
            });
        }
    });
    let next_page = Rc::clone(&load);
    window.on_next_page(move || {
        let next = navigation.lock().unwrap().next;
        if let Some(start) = next {
            next_page(View::Blocks(start));
        }
    });
    #[cfg(windows)]
    {
        window.set_account_supported(true);
        let weak = window.as_weak();
        window.on_show_account(move || {
            if let Some(window) = weak.upgrade() {
                window.set_account_mode(true);
            }
        });
    }
    load(View::Status);
    #[cfg(windows)]
    return account_view::run(&window);
    #[cfg(not(windows))]
    window.run()
}

fn load_view(window: &AppWindow, navigation: Arc<Mutex<BlockNavigation>>, view: View) {
    if window.get_loading() {
        return;
    }
    let mut current = navigation.lock().unwrap();
    if let View::Blocks(start) = view {
        if start > 0 {
            if let Some(text) = current.show_page(start) {
                window.set_can_advance(current.next.is_some());
                window.set_result(text.into());
            }
            return;
        }
    }
    let blocks_mode = matches!(view, View::Blocks(_));
    let cached = if blocks_mode {
        current.show_page(0)
    } else {
        None
    };
    window.set_can_advance(blocks_mode && current.next.is_some());
    let previous = current.blocks.clone();
    drop(current);
    window.set_blocks_mode(blocks_mode);
    window.set_loading(true);
    window.set_update_error("".into());
    window.set_result(cached.unwrap_or_default().into());
    let weak_window = window.as_weak();
    let worker = std::thread::Builder::new().spawn(move || {
        let result = match view {
            View::Status => node_status::read().map(Response::Status),
            View::Blocks(_) => node_status::VerifiedBlocks::fetch(previous.as_deref())
                .map(Arc::new)
                .map(Response::Blocks),
        };
        let _ = weak_window.upgrade_in_event_loop(move |window| {
            let mut navigation = navigation.lock().unwrap();
            let message = match result {
                Ok(Response::Status(text)) => Ok(text),
                Ok(Response::Blocks(blocks)) => Ok(navigation.install(blocks)),
                Err(error) => Err(error),
            };
            match message {
                Ok(text) => window.set_result(text.into()),
                Err(error) => {
                    window.set_update_error(format!("Could not update devnet data. {error}").into())
                }
            }
            window.set_can_advance(blocks_mode && navigation.next.is_some());
            window.set_loading(false);
        });
    });
    if let Err(error) = worker {
        window.set_update_error(format!("Could not start network reader. {error}").into());
        window.set_loading(false);
    }
}

impl BlockNavigation {
    fn install(&mut self, blocks: Arc<node_status::VerifiedBlocks>) -> String {
        let (text, next) = blocks.page(0);
        self.next = next;
        self.blocks = Some(blocks);
        text
    }

    fn show_page(&mut self, start: usize) -> Option<String> {
        let (text, next) = self.blocks.as_ref()?.page(start);
        self.next = next;
        Some(text)
    }
}
