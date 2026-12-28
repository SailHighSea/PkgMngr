//! PkgMngr updating itself: what the About page and the idle screen say, and the button.

use pkgmngr_core::i18n::{tr, trf};
use std::rc::Rc;

use pkgmngr_backend::api::{self, Item};
use pkgmngr_core::{selfupdate, Action};

use crate::{state::Page, App, Ui};

#[derive(Debug, PartialEq)]
pub struct Card {
    pub title: String,
    pub detail: String,
    /// Empty for no button.
    pub button: String,
    pub enabled: bool,
}

/// `state` and `detail` are what the last check found; `picked` when the update is in the
/// terminal already.
pub fn card(state: &str, detail: &str, picked: bool, running: bool) -> Card {
    let (title, under) = match state {
        "current" => (tr("PkgMngr is up to date"), String::new()),
        "available" => (trf("Update available: {}", &[&detail]), String::new()),
        "updated" => (trf("Updated to {}", &[&detail]), tr("Restart to use it")),
        "failed" => (tr("Could not check for updates"), detail.to_string()),
        _ => (tr("Checking for updates…"), String::new()),
    };
    let (button, enabled) = match state {
        "available" if picked => (tr("Press Run to update"), false),
        "available" => (tr("Update PkgMngr"), !running),
        "updated" => (tr("Restart PkgMngr"), !running),
        _ => (tr("Check again"), !running),
    };
    Card { title, detail: under, button, enabled }
}

/// The notification's text: PkgMngr's own update is named apart from the packages'.
pub fn notice(own: Option<&str>, others: usize) -> String {
    let mut parts: Vec<String> = own.map(|v| format!("PkgMngr {v}")).into_iter().collect();
    if others > 0 {
        parts.push(if others == 1 { tr("1 package update") } else { trf("{} package updates", &[&others]) });
    }
    trf("{}. Click to see them.", &[&parts.join(&tr(" and "))])
}

fn item() -> Item {
    Item {
        action: Action::Upgrade,
        id: selfupdate::REPO.into(),
        source: "github".into(),
        everyone: false,
        name: Some("PkgMngr".into()),
        from: String::new(),
        to: String::new(),
        reopen: false,
        options: None,
    }
}

impl Ui {
    fn own_card(&self) -> (&'static str, Card) {
        let status = api::self_status();
        let picked = self.state.borrow().picked.iter().any(|(_, i)| i.source == "github" && selfupdate::is_self(&i.id));
        (status.state, card(status.state, &status.detail, picked, self.run.borrow().active()))
    }

    pub fn own(&self, app: &App) {
        let (state, card) = self.own_card();
        app.set_update_note(card.title.into());
        app.set_update_detail(card.detail.into());
        app.set_update_new(state == "available");
        app.set_update_button(card.button.as_str().into());
        app.set_update_enabled(card.enabled);
        // The idle screen only has the button while there is something to do.
        app.set_idle_update(if matches!(state, "available" | "updated") { card.button.into() } else { Default::default() });
    }
}

/// The button: like any package the update only goes into the terminal; Run starts it.
pub fn press(ui: &Rc<Ui>) {
    if ui.run.borrow().active() {
        return;
    }
    match api::self_status().state {
        "available" => {
            ui.state.borrow_mut().pick(item());
            ui.run.borrow_mut().changed();
            ui.redraw();
        }
        "updated" => match api::restart_self() {
            Ok(()) => drop(slint::quit_event_loop()),
            Err(error) => {
                ui.run.borrow_mut().say(error);
                ui.terminal();
            }
        },
        _ => ui.load(Page::Updates),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_card_says_what_was_found() {
        let found = card("available", "v2", false, false);
        assert_eq!((found.title.as_str(), found.button.as_str(), found.enabled), ("Update available: v2", "Update PkgMngr", true));
        assert_eq!(card("available", "v2", true, false).button, "Press Run to update");
        assert!(!card("available", "v2", false, true).enabled, "not while commands run");
        assert_eq!(card("updated", "v2", false, false).button, "Restart PkgMngr");
        assert_eq!(card("failed", "no network", false, false).detail, "no network");
        assert_eq!(card("unchecked", "", false, false).button, "Check again");
    }

    #[test]
    fn its_own_update_is_named_in_the_notification() {
        assert_eq!(notice(None, 1), "1 package update. Click to see them.");
        assert_eq!(notice(Some("v2"), 0), "PkgMngr v2. Click to see them.");
        assert_eq!(notice(Some("v2"), 3), "PkgMngr v2 and 3 package updates. Click to see them.");
    }
}
