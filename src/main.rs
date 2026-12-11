#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod node_status;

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
    Blocks(Box<node_status::BlockPage>),
}

#[derive(Default)]
struct BlockNavigation {
    snapshot: Option<node_status::ChainSnapshot>,
    next: Option<usize>,
}

fn main() -> Result<(), slint::PlatformError> {
    let window = AppWindow::new()?;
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
    load(View::Status);
    window.run()
}

fn load_view(window: &AppWindow, navigation: Arc<Mutex<BlockNavigation>>, view: View) {
    if window.get_loading() {
        return;
    }
    if matches!(view, View::Status | View::Blocks(0)) {
        *navigation.lock().unwrap() = BlockNavigation::default();
        window.set_can_advance(false);
    }
    window.set_blocks_mode(matches!(view, View::Blocks(_)));
    window.set_loading(true);
    window.set_result("".into());
    let weak_window = window.as_weak();
    let worker = std::thread::Builder::new().spawn(move || {
        let result = match view {
            View::Status => node_status::read().map(Response::Status),
            View::Blocks(start) => node_status::read_blocks(start)
                .map(Box::new)
                .map(Response::Blocks),
        };
        let _ = weak_window.upgrade_in_event_loop(move |window| {
            let mut navigation = navigation.lock().unwrap();
            let message = match result {
                Ok(Response::Status(text)) => text,
                Ok(Response::Blocks(page)) => navigation.apply_page(*page),
                Err(error) => format!("Could not read devnet data\n{error}"),
            };
            window.set_can_advance(navigation.next.is_some());
            window.set_result(message.into());
            window.set_loading(false);
        });
    });
    if let Err(error) = worker {
        window.set_result(format!("Could not start network reader\n{error}").into());
        window.set_loading(false);
    }
}

impl BlockNavigation {
    fn apply_page(&mut self, page: node_status::BlockPage) -> String {
        if self
            .snapshot
            .as_ref()
            .is_some_and(|snapshot| snapshot != &page.snapshot)
        {
            *self = Self::default();
            return "The observer's chain changed. Refresh to start from the first page.".into();
        }
        self.snapshot = Some(page.snapshot);
        self.next = page.next;
        page.text
    }
}
