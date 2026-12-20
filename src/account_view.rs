use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use slint::ComponentHandle;

use crate::{
    account::{self, Seed},
    account_windows::{self, SessionWatch},
    AppWindow,
};

#[derive(Default)]
struct State {
    seed: Option<Seed>,
    recovery: Option<Vec<u8>>,
    generation: u64,
}

impl State {
    fn lock(&mut self) {
        self.seed = None;
        self.recovery = None;
        self.generation = self.generation.wrapping_add(1);
    }
}

pub fn run(window: &AppWindow) -> Result<(), slint::PlatformError> {
    let state = Arc::new(Mutex::new(State::default()));
    let path = account::profile_path();
    let _activity_timer = path
        .as_ref()
        .ok()
        .and_then(|path| path.parent())
        .map(|profile| {
            let state = state.clone();
            crate::transfer_view::install(
                window,
                profile.to_path_buf(),
                move |draft, manifest, account| {
                    let state = state.lock().unwrap();
                    let seed = state.seed.as_ref().ok_or("Unlock the account first.")?;
                    draft.sign(manifest, account, seed)
                },
            )
        });
    install_callbacks(window, &state, path);
    window.show()?;
    let watch = std::rc::Rc::new(std::cell::RefCell::new(None::<SessionWatch>));
    let keep_watch = watch.clone();
    let session_state = state.clone();
    let weak = window.as_weak();
    let timer = std::rc::Rc::new(slint::Timer::default());
    let stop_timer = std::rc::Rc::downgrade(&timer);
    let start = std::time::Instant::now();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_millis(100),
        move || {
            let Some(window) = weak.upgrade() else {
                return;
            };
            let handle = account_windows::hwnd(window.window());
            if handle.is_err() && start.elapsed() < Duration::from_secs(5) {
                return;
            }
            if let Some(timer) = stop_timer.upgrade() {
                timer.stop();
            }
            let weak = window.as_weak();
            let session_state = session_state.clone();
            match handle.and_then(|hwnd| {
                SessionWatch::new(hwnd, move |unlocked| {
                    if !unlocked {
                        session_state.lock().unwrap().lock();
                    }
                    let _ = weak.upgrade_in_event_loop(move |window| {
                        window.set_account_session_ready(unlocked);
                        if !unlocked {
                            show_locked(&window);
                        }
                    });
                })
            }) {
                Ok(monitor) => {
                    *keep_watch.borrow_mut() = Some(monitor);
                    window.set_account_session_ready(true);
                }
                Err(error) => window.set_account_error(error.into()),
            }
        },
    );
    let result = slint::run_event_loop();
    state.lock().unwrap().lock();
    drop(timer);
    drop(watch);
    result?;
    window.hide()
}

fn show_locked(window: &AppWindow) {
    window.set_account_unlocked(false);
    crate::transfer_view::cancel(window);
    window.set_activity_mode(false);
    window.set_recovery_address("".into());
}

fn report(window: &AppWindow, result: Result<(), String>) {
    window.set_account_error(result.err().unwrap_or_default().into());
}

fn install_callbacks(window: &AppWindow, state: &Arc<Mutex<State>>, path: Result<PathBuf, String>) {
    let path =
        match path.and_then(|path| account::account_exists(&path).map(|exists| (path, exists))) {
            Ok((path, exists)) => {
                window.set_account_present(exists);
                window.set_account_profile_ready(true);
                path
            }
            Err(error) => {
                report(window, Err(error));
                return;
            }
        };
    let weak = window.as_weak();
    let create_path = path.clone();
    window.on_create_account(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        let result = account::create(&create_path).map(|address| show_account(&window, address));
        refresh_presence(&window, &create_path);
        report(&window, result);
    });
    let weak = window.as_weak();
    let unlock_state = state.clone();
    let unlock_path = path.clone();
    window.on_unlock_account(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        if !window.get_account_session_ready() {
            return;
        }
        let result = account::unlock(&unlock_path).map(|seed| {
            show_account(&window, account::address(&seed));
            unlock_state.lock().unwrap().seed = Some(seed);
            window.set_account_unlocked(true);
        });
        report(&window, result);
    });
    let weak = window.as_weak();
    let lock_state = state.clone();
    window.on_lock_account(move || {
        lock_state.lock().unwrap().lock();
        if let Some(window) = weak.upgrade() {
            show_locked(&window);
            report(&window, Ok(()));
        }
    });
    let weak = window.as_weak();
    let export_state = state.clone();
    window.on_export_account(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        report(&window, start_export(&window, export_state.clone()));
    });
    let weak = window.as_weak();
    let recovery_state = state.clone();
    let recovery_path = path.clone();
    window.on_recover_account(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        refresh_presence(&window, &recovery_path);
        report(
            &window,
            start_recovery(&window, recovery_state.clone(), &recovery_path),
        );
    });
    let weak = window.as_weak();
    let confirm_state = state.clone();
    window.on_confirm_recovery(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        let Some(protected) = confirm_state.lock().unwrap().recovery.take() else {
            return;
        };
        let result = account::save_protected(&path, &protected).map(|()| {
            show_account(&window, window.get_recovery_address().to_string());
        });
        refresh_presence(&window, &path);
        window.set_recovery_address("".into());
        report(&window, result);
    });
}

fn show_account(window: &AppWindow, address: String) {
    window.set_account_present(true);
    window.set_account_address(address.into());
    window.set_account_mode(true);
    window.invoke_refresh_activity();
}

fn refresh_presence(window: &AppWindow, path: &std::path::Path) {
    if let Ok(exists) = account::account_exists(path) {
        window.set_account_present(exists);
    }
}

fn start_export(window: &AppWindow, state: Arc<Mutex<State>>) -> Result<(), String> {
    let generation = state.lock().unwrap().generation;
    let owner = account_windows::hwnd(window.window())?;
    let Some(path) = account_windows::choose_backup(owner, true)? else {
        return Ok(());
    };
    let Some(password) =
        account_windows::backup_password(owner, "Enter a password for this backup.")?
    else {
        return Ok(());
    };
    let Some(confirm) = account_windows::backup_password(owner, "Re-enter the backup password.")?
    else {
        return Ok(());
    };
    if *password != *confirm {
        return Err("The backup passwords do not match.".into());
    }
    drop(confirm);
    let seed_state = state.clone();
    spawn(window, state, generation, move || {
        let encoded = account::encode_backup(&password, |buffer| {
            let state = seed_state.lock().unwrap();
            let seed = state
                .seed
                .as_ref()
                .filter(|_| state.generation == generation)
                .ok_or("Unlock the account first.")?;
            buffer.copy_from_slice(seed.as_ref());
            Ok(())
        })?;
        Ok(BackupResult::Export(path, encoded))
    })
}

fn start_recovery(
    window: &AppWindow,
    state: Arc<Mutex<State>>,
    path: &std::path::Path,
) -> Result<(), String> {
    if account::account_exists(path)? {
        return Err("This profile already has an account.".into());
    }
    let generation = state.lock().unwrap().generation;
    let owner = account_windows::hwnd(window.window())?;
    let Some(path) = account_windows::choose_backup(owner, false)? else {
        return Ok(());
    };
    let Some(password) =
        account_windows::backup_password(owner, "Enter the password for the selected backup.")?
    else {
        return Ok(());
    };
    spawn(window, state, generation, move || {
        let (address, protected) = account::prepare_recovery(&path, &password)?;
        Ok(BackupResult::Recovery(address, protected))
    })
}

enum BackupResult {
    Export(PathBuf, [u8; account::BACKUP_SIZE]),
    Recovery(String, Vec<u8>),
}

fn spawn(
    window: &AppWindow,
    state: Arc<Mutex<State>>,
    generation: u64,
    task: impl FnOnce() -> Result<BackupResult, String> + Send + 'static,
) -> Result<(), String> {
    window.set_account_notice("".into());
    window.set_account_busy(true);
    let weak = window.as_weak();
    let worker = std::thread::Builder::new().spawn(move || {
        let result = task();
        let _ = weak.upgrade_in_event_loop(move |window| {
            window.set_account_busy(false);
            let mut state = state.lock().unwrap();
            if state.generation != generation {
                return;
            }
            let result = result.and_then(|result| match result {
                BackupResult::Export(path, bytes) => {
                    account::export(&path, &bytes)?;
                    window.set_account_notice("Encrypted backup saved.".into());
                    Ok(())
                }
                BackupResult::Recovery(address, protected) => {
                    state.recovery = Some(protected);
                    window.set_recovery_address(address.into());
                    Ok(())
                }
            });
            report(&window, result);
        });
    });
    if let Err(error) = worker {
        window.set_account_busy(false);
        return Err(format!("Could not start the backup worker. {error}"));
    }
    Ok(())
}
