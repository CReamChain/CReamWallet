use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use creamchain_cli::{Account, NetworkManifest, Transaction};
use slint::ComponentHandle;

use crate::{
    node_status::VerifiedBlocks,
    transfers::{self, Delivery, Draft, Outbox, SavedTransfer, Validator},
    AppWindow,
};

#[derive(Default)]
struct ViewState {
    snapshot: Option<Arc<VerifiedBlocks>>,
    draft: Option<Draft>,
    history_page: usize,
}

type Signer = dyn Fn(&Draft, &NetworkManifest, Account) -> Result<Transaction, String>;

pub fn install(
    window: &AppWindow,
    profile: PathBuf,
    sign: impl Fn(&Draft, &NetworkManifest, Account) -> Result<Transaction, String> + 'static,
) -> slint::Timer {
    let state = Arc::new(Mutex::new(ViewState::default()));
    let weak = window.as_weak();
    let refresh_state = state.clone();
    let refresh_profile = profile.clone();
    window.on_refresh_activity(move || {
        if let Some(window) = weak.upgrade() {
            refresh(&window, refresh_state.clone(), refresh_profile.clone());
        }
    });
    let timer = slint::Timer::default();
    let weak = window.as_weak();
    let timer_state = state.clone();
    let timer_profile = profile.clone();
    timer.start(
        slint::TimerMode::Repeated,
        Duration::from_secs(5),
        move || {
            if let Some(window) = weak.upgrade() {
                refresh(&window, timer_state.clone(), timer_profile.clone());
            }
        },
    );
    let weak = window.as_weak();
    let paging_state = state.clone();
    window.on_activity_page(move |next| {
        if let Some(window) = weak.upgrade() {
            let mut state = paging_state.lock().unwrap();
            if let Some(snapshot) = state.snapshot.clone() {
                state.history_page = if next {
                    state.history_page.saturating_add(1)
                } else {
                    state.history_page.saturating_sub(1)
                };
                show_history(&window, &snapshot, state.history_page);
            }
        }
    });
    let weak = window.as_weak();
    let review_state = state.clone();
    window.on_review_transfer(move |recipient, amount| {
        let Some(window) = weak.upgrade() else {
            return;
        };
        let mut state = review_state.lock().unwrap();
        state.draft = None;
        cancel(&window);
        let result = (|| {
            let (_, manifest, account) = current_account(&window, &state)?;
            let draft = Draft::new(
                manifest,
                window.get_account_address().as_str(),
                recipient.as_str(),
                amount.as_str(),
            )?;
            if draft.amount > account.balance {
                return Err("Insufficient confirmed funds.".into());
            }
            window.set_transfer_preview(
                format!(
                    "Network: {}\nRecipient: {}\nAmount: {} smallest units",
                    draft.network, draft.recipient, draft.amount
                )
                .into(),
            );
            state.draft = Some(draft);
            Ok(())
        })();
        show_error(&window, result);
    });
    let weak = window.as_weak();
    let cancel_state = state.clone();
    window.on_cancel_transfer(move || {
        cancel_state.lock().unwrap().draft = None;
        if let Some(window) = weak.upgrade() {
            cancel(&window);
        }
    });
    let weak = window.as_weak();
    let send_state = state.clone();
    let send_profile = profile.clone();
    window.on_confirm_transfer(move || {
        if let Some(window) = weak.upgrade() {
            let result = send_new(&window, &send_state, &send_profile, &sign);
            show_error(&window, result);
        }
    });
    let weak = window.as_weak();
    window.on_retry_transfer(move || {
        if let Some(window) = weak.upgrade() {
            let result = retry(&window, &state, &profile);
            show_error(&window, result);
        }
    });
    timer
}

pub fn cancel(window: &AppWindow) {
    window.set_transfer_preview("".into());
    window.set_transfer_error("".into());
}

fn current_account<'a>(
    window: &AppWindow,
    state: &'a ViewState,
) -> Result<(&'a VerifiedBlocks, &'a NetworkManifest, Account), String> {
    let snapshot = state
        .snapshot
        .as_deref()
        .ok_or("Refresh verified account data first.")?;
    let chain = snapshot.verified_chain();
    let account = chain
        .chain()
        .account(window.get_account_address().as_str())
        .ok_or("This network has no account balances.")?;
    Ok((snapshot, chain.manifest(), account))
}

fn refresh(window: &AppWindow, state: Arc<Mutex<ViewState>>, profile: PathBuf) {
    if window.get_activity_loading()
        || window.get_transfer_sending()
        || window.get_account_address().is_empty()
    {
        return;
    }
    let previous = state.lock().unwrap().snapshot.clone();
    window.set_activity_loading(true);
    let weak = window.as_weak();
    let worker = std::thread::Builder::new().spawn(move || {
        let result = VerifiedBlocks::fetch(previous.as_deref()).map(Arc::new);
        let _ = weak.upgrade_in_event_loop(move |window| {
            window.set_activity_loading(false);
            let mut state = state.lock().unwrap();
            match result {
                Ok(snapshot) => {
                    let new_tip = state.snapshot.as_ref().is_none_or(|old| {
                        let old_chain = old.verified_chain();
                        let new_chain = snapshot.verified_chain();
                        old_chain.chain().height() != new_chain.chain().height()
                            || old_chain.chain().tip().hash != new_chain.chain().tip().hash
                    });
                    if new_tip {
                        state.history_page = 0;
                        state.draft = None;
                        window.set_transfer_preview("".into());
                    }
                    state.snapshot = Some(snapshot);
                    window.set_activity_error("".into());
                }
                Err(error) => window
                    .set_activity_error(format!("Could not refresh verified data. {error}").into()),
            }
            if let Err(error) = render(&window, &state, &profile) {
                window.set_activity_error(error.into());
            }
        });
    });
    if let Err(error) = worker {
        window.set_activity_loading(false);
        window.set_activity_error(error.to_string().into());
    }
}

fn render(window: &AppWindow, state: &ViewState, profile: &Path) -> Result<(), String> {
    window.set_transfer_ready(false);
    window.set_transfer_retryable(false);
    let Some(snapshot) = &state.snapshot else {
        return Ok(());
    };
    let address = window.get_account_address();
    let chain = snapshot.verified_chain();
    let Some(account) = chain.chain().account(address.as_str()) else {
        window.set_activity_summary("This devnet has no account balances.".into());
        return Ok(());
    };
    window.set_activity_summary(
        format!(
            "Confirmed balance: {} | Last nonce: {} | Verified height: {}",
            account.balance,
            account.last_nonce,
            chain.chain().height()
        )
        .into(),
    );
    show_history(window, snapshot, state.history_page);
    let outbox = Outbox::open(profile, chain.manifest(), address.as_str())?;
    let saved = outbox.load(chain.manifest(), address.as_str())?;
    let saved = match saved {
        Some(saved) if saved.resolution(chain.chain(), account).is_some() => {
            outbox.clear()?;
            None
        }
        saved => saved,
    };
    let (notice, ready, retryable) = match saved {
        None => ("", true, false),
        Some(saved) => match saved.resolution(chain.chain(), account) {
            Some(notice) => (notice, true, false),
            None => match saved.delivery {
                Delivery::Unknown => (
                    "Delivery is unknown. Retry the same signed transfer.",
                    false,
                    true,
                ),
                Delivery::Pending => (
                    "Accepted by the validator. Waiting for a verified block.",
                    false,
                    true,
                ),
                Delivery::Rejected => ("The validator rejected the transfer.", true, false),
            },
        },
    };
    window.set_transfer_status(notice.into());
    window.set_transfer_ready(ready);
    window.set_transfer_retryable(retryable);
    Ok(())
}

fn show_history(window: &AppWindow, snapshot: &VerifiedBlocks, page: usize) {
    let (text, more) = transfers::history(
        snapshot.verified_chain().chain(),
        window.get_account_address().as_str(),
        page,
    );
    window.set_activity_history(text.into());
    window.set_activity_has_previous(page > 0);
    window.set_activity_has_next(more);
}

fn send_new(
    window: &AppWindow,
    state: &Arc<Mutex<ViewState>>,
    profile: &Path,
    sign: &Signer,
) -> Result<(), String> {
    if window.get_activity_loading()
        || window.get_transfer_sending()
        || !window.get_account_unlocked()
        || window.get_transfer_preview().is_empty()
        || !window.get_activity_error().is_empty()
    {
        return Err("Unlock the account and review the transfer first.".into());
    }
    if !window.get_activity_error().is_empty() {
        return Err("Refresh verified account data before signing a new transfer.".into());
    }
    if !window.get_account_unlocked() {
        return Err("Unlock the account before signing a transfer.".into());
    }
    let mut state_guard = state.lock().unwrap();
    let (snapshot, manifest, account) = current_account(window, &state_guard)?;
    let address = window.get_account_address();
    let outbox = Outbox::open(profile, manifest, address.as_str())?;
    if outbox
        .load(manifest, address.as_str())?
        .is_some_and(|saved| {
            saved.delivery != Delivery::Rejected
                && saved
                    .resolution(snapshot.verified_chain().chain(), account)
                    .is_none()
        })
    {
        return Err("Resolve the saved transfer before signing another one.".into());
    }
    let validator = Validator::load()?;
    let draft = state_guard
        .draft
        .as_ref()
        .ok_or("Review the transfer first.")?;
    let transaction = sign(draft, manifest, account)?;
    if transaction.from != address.as_str() {
        return Err("The unlocked account changed. Review the transfer again.".into());
    }
    let saved = SavedTransfer {
        transaction,
        delivery: Delivery::Unknown,
    };
    outbox.save(&saved)?;
    state_guard.draft = None;
    drop(state_guard);
    cancel(window);
    submit(
        window,
        state.clone(),
        profile.into(),
        (validator, outbox, saved),
        false,
    )
}

fn retry(window: &AppWindow, state: &Arc<Mutex<ViewState>>, profile: &Path) -> Result<(), String> {
    if window.get_activity_loading() || window.get_transfer_sending() {
        return Err("Wait for the current operation to finish.".into());
    }
    if !window.get_activity_error().is_empty() {
        return Err("Refresh verified account data before retrying.".into());
    }
    let state_guard = state.lock().unwrap();
    let (snapshot, manifest, account) = current_account(window, &state_guard)?;
    let outbox = Outbox::open(profile, manifest, window.get_account_address().as_str())?;
    let saved = outbox
        .load(manifest, window.get_account_address().as_str())?
        .ok_or("No saved transfer to retry.")?;
    if saved.delivery == Delivery::Rejected
        || saved
            .resolution(snapshot.verified_chain().chain(), account)
            .is_some()
    {
        return Err("This transfer no longer needs a retry.".into());
    }
    let validator = Validator::load()?;
    drop(state_guard);
    submit(
        window,
        state.clone(),
        profile.into(),
        (validator, outbox, saved),
        true,
    )
}

fn submit(
    window: &AppWindow,
    state: Arc<Mutex<ViewState>>,
    profile: PathBuf,
    submission: (Validator, Outbox, SavedTransfer),
    retry: bool,
) -> Result<(), String> {
    let (validator, outbox, mut saved) = submission;
    window.set_transfer_sending(true);
    let weak = window.as_weak();
    let worker = std::thread::Builder::new().spawn(move || {
        let response = validator.submit(&saved.transaction);
        saved.record_response(response, retry);
        let saved = outbox.save(&saved);
        drop(outbox);
        let _ = weak.upgrade_in_event_loop(move |window| {
            window.set_transfer_sending(false);
            let result = saved.and(render(&window, &state.lock().unwrap(), &profile));
            show_error(&window, result);
            refresh(&window, state, profile);
        });
    });
    if let Err(error) = worker {
        window.set_transfer_sending(false);
        return Err(format!("Could not start the network worker. {error}"));
    }
    Ok(())
}

fn show_error(window: &AppWindow, result: Result<(), String>) {
    window.set_transfer_error(result.err().unwrap_or_default().into());
}
