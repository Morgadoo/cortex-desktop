//! The profile the app acts as. Connector config and secrets are namespaced by its id, a
//! folder name under `accounts/` (the hosted web app's Proton user ids once; now one local
//! profile).

use log::error;
use tokio::sync::watch;

const MAX_LEN: usize = 128;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountId(String);

impl AccountId {
    /// Accepts base64url plus `=` padding, which covers Proton user ids while excluding path
    /// separators, `.`, whitespace, control bytes, and anything non-ASCII.
    pub fn parse(raw: &str) -> Result<Self, String> {
        if raw.is_empty() || raw.len() > MAX_LEN {
            return Err(format!(
                "account id has an unexpected length: {}",
                raw.len()
            ));
        }
        if let Some(bad) = raw
            .chars()
            .find(|c| !matches!(c, 'A'..='Z' | 'a'..='z' | '0'..='9' | '-' | '_' | '='))
        {
            return Err(format!(
                "account id contains an unexpected character: {bad:?}"
            ));
        }
        Ok(Self(raw.to_string()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub struct ActiveAccount(watch::Sender<Option<AccountId>>);

impl Default for ActiveAccount {
    fn default() -> Self {
        Self(watch::channel(None).0)
    }
}

impl ActiveAccount {
    pub fn get(&self) -> Option<AccountId> {
        self.0.borrow().clone()
    }

    /// Returns whether the held account changed.
    pub fn set(&self, next: Option<AccountId>) -> bool {
        self.0.send_if_modified(|held| {
            if *held == next {
                return false;
            }
            *held = next;
            true
        })
    }
}

/// Acts as the one local profile the native chat app runs under.
pub fn seed_local_account(active: &ActiveAccount) {
    match AccountId::parse(crate::chat::LOCAL_ACCOUNT) {
        Ok(account) => {
            active.set(Some(account));
        }
        Err(e) => error!("local account is not usable: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{AccountId, ActiveAccount, MAX_LEN};

    fn account(raw: &str) -> AccountId {
        AccountId::parse(raw).expect("should be a valid account id")
    }

    #[test]
    fn a_proton_user_id_round_trips() {
        assert_eq!(account("Ic1kL9m-_==").as_str(), "Ic1kL9m-_==");
    }

    #[test]
    fn ids_that_are_unsafe_in_a_path_are_rejected() {
        for raw in [
            "",
            "..",
            "1234/5678",
            "1234\\5678",
            "12.34",
            "12 34",
            &"a".repeat(MAX_LEN + 1),
        ] {
            assert!(AccountId::parse(raw).is_err(), "{raw:?} should be rejected");
        }
    }

    #[test]
    fn only_a_real_change_is_reported() {
        let active = ActiveAccount::default();
        assert_eq!(active.get(), None);

        assert!(active.set(Some(account("1234"))));
        assert!(!active.set(Some(account("1234"))));
        assert!(active.set(Some(account("5678"))));
        assert_eq!(active.get(), Some(account("5678")));

        assert!(active.set(None));
        assert!(!active.set(None));
    }
}
