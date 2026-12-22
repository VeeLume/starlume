//! The in-game friends list with who is online (`ContactsService`).
//!
//! The one read here that is **polled** (decision 01a29e31): the backend
//! pushes no presence, so who is online is only known by asking. To keep that
//! cheap, [`FriendsReader`] keeps the minted login in memory between reads,
//! so a check is two small gRPC calls instead of a launcher login as well.
//! The login is a bearer secret: never logged, never written to disk. The
//! connection is not kept; between checks nothing is open.
//!
//! How often to ask is the shell's call (`scfriends.rs`), and so is the gate:
//! `AppState::require_unofficial("friends")` before every [`FriendsReader::read`].
//!
//! Nothing is cached on disk: presence is stale within minutes, and the list
//! is about other people.

use std::time::{Duration, Instant};

use sc_dossier::auth::{Env, MintOptions, Session, mint_session};
use sc_dossier::friends::Activity;
use sc_dossier::store::read_credentials;
use sc_dossier::{Dossier, Result};
use tokio::sync::Mutex;

/// A kept login is renewed after this, well inside the token's 30 hours: a
/// game patch moves the endpoint, and an old one should not be asked for long.
const LOGIN_MAX_AGE: Duration = Duration::from_secs(12 * 60 * 60);

/// Where an online friend is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// At the main menu.
    Menu,
    /// In the persistent universe.
    Universe,
    /// Online, in something the client doesn't name (Arena Commander, …).
    Other,
}

/// One friend, as last read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Friend {
    /// RSI account id, the stable key.
    pub account_id: u32,
    /// RSI handle.
    pub handle: String,
    /// Display name; the handle when the account has none.
    pub name: String,
    /// `None` = offline.
    pub place: Option<Place>,
}

impl From<sc_dossier::Friend> for Friend {
    fn from(f: sc_dossier::Friend) -> Self {
        let name = match f.display_name.trim() {
            "" => f.nickname.clone(),
            n => n.to_string(),
        };
        Self {
            account_id: f.account_id,
            handle: f.nickname,
            name,
            place: f.presence.map(|p| match p.activity {
                Activity::Menu => Place::Menu,
                Activity::Universe => Place::Universe,
                _ => Place::Other,
            }),
        }
    }
}

struct Login {
    session: Session,
    /// The launcher session it was minted from: signing in to another account
    /// (or out) there must not leave Starlume reading the old one.
    launcher_token: String,
    minted: Instant,
}

/// Reads the friends list, keeping one login between reads.
#[derive(Default)]
pub struct FriendsReader {
    login: Mutex<Option<Login>>,
}

impl FriendsReader {
    /// Read the list live.
    ///
    /// **Gated:** the caller must have passed `require_unofficial("friends")`
    /// first (see the crate's module contract).
    pub async fn read(&self, user_agent: &str) -> anyhow::Result<Vec<Friend>> {
        let mut login = self.login.lock().await;
        // Read each time: a sign-out or an account switch in the launcher
        // counts from the next check on.
        let creds = match read_credentials() {
            Ok(c) => c,
            Err(e) => {
                *login = None;
                return Err(e.into());
            }
        };
        if let Some(kept) = login.take_if(|l| {
            l.launcher_token == creds.session_token && l.minted.elapsed() < LOGIN_MAX_AGE
        }) {
            match ask(&kept.session, user_agent).await {
                Ok(friends) => {
                    *login = Some(kept);
                    return Ok(friends);
                }
                // An expired token or a moved endpoint: once more, freshly
                // signed in.
                Err(e) => tracing::debug!("friends: the kept login failed: {e}"),
            }
        }
        *login = None;
        let session =
            mint_session(&creds, &MintOptions::from_credentials(&creds, Env::Live)).await?;
        let friends = ask(&session, user_agent).await?;
        *login = Some(Login {
            session,
            launcher_token: creds.session_token,
            minted: Instant::now(),
        });
        Ok(friends)
    }

    /// Drop the kept login (the feature went off).
    pub async fn forget(&self) {
        *self.login.lock().await = None;
    }
}

/// What went wrong with a read, in words for the page: what the user can do
/// where there is something, the client's own message otherwise.
pub fn explain(e: &anyhow::Error) -> String {
    use sc_dossier::Error;
    match e.downcast_ref::<Error>() {
        Some(Error::Mint { .. } | Error::StoreNotFound(_) | Error::MissingCredential { .. }) => {
            "The RSI launcher is not signed in, or its sign-in has run out. \
             Open the launcher, sign in, then check again."
                .into()
        }
        Some(Error::NoCurrentPlayer) => {
            "This account has no character in the game yet, so it has no friends list.".into()
        }
        _ => format!("{e:#}"),
    }
}

async fn ask(session: &Session, user_agent: &str) -> Result<Vec<Friend>> {
    let dossier = Dossier::from_session(session.clone(), user_agent).await?;
    Ok(dossier
        .friends()
        .await?
        .into_iter()
        .map(Friend::from)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sc_dossier::Presence;
    use sc_dossier::friends::Status;

    fn raw(display: &str, activity: Option<Activity>) -> sc_dossier::Friend {
        sc_dossier::Friend {
            nickname: "FluxDrifter".into(),
            display_name: display.into(),
            account_id: 7,
            player_id: None,
            since_ms: None,
            presence: activity.map(|activity| Presence {
                status: Status::Activity,
                activity,
                details: String::new(),
            }),
        }
    }

    #[test]
    fn a_friend_without_a_display_name_goes_by_the_handle() {
        assert_eq!(Friend::from(raw(" ", None)).name, "FluxDrifter");
        assert_eq!(Friend::from(raw("Flux_Drifter", None)).name, "Flux_Drifter");
    }

    #[test]
    fn a_stale_launcher_sign_in_says_what_to_do() {
        let stale = sc_dossier::Error::Mint {
            step: "games/claims",
            success: 0,
            code: None,
        };
        assert!(explain(&stale.into()).starts_with("The RSI launcher is not signed in"));
        assert_eq!(explain(&anyhow::anyhow!("no route")), "no route");
    }

    #[test]
    fn no_presence_is_offline_and_an_unknown_activity_still_online() {
        assert_eq!(Friend::from(raw("F", None)).place, None);
        let place = |a| Friend::from(raw("F", Some(a))).place;
        assert_eq!(place(Activity::Menu), Some(Place::Menu));
        assert_eq!(place(Activity::Universe), Some(Place::Universe));
        assert_eq!(place(Activity::Other("arena".into())), Some(Place::Other));
    }
}
