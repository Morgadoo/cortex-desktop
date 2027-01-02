//! What only a person can let into a project (design D7 and D8 of `trusted-packages`). There are
//! no cards yet (task 4.5): until then each of these is a refusal.

use chrono::{DateTime, Utc};
use cortex_packages::rules::{self, outside, Decision, WAIT};
use cortex_packages::Ecosystem;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Question {
    /// The key of the project that it is for. An answer holds for no other.
    #[allow(dead_code, reason = "the cards of task 4.5 keep the answer by it")]
    pub(super) project: String,
    pub(super) ecosystem: Ecosystem,
    pub(super) name: String,
    /// `None`: about the package.
    pub(super) version: Option<String>,
    pub(super) why: Why,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Why {
    /// The package was first published a short time ago, or nobody says when.
    IsNew,
    /// The version waits until then; `None` when nobody says when it was published.
    Waits(Option<DateTime<Utc>>),
    /// The project asked for many packages in a day that nothing brought.
    ManyNames,
}

impl Why {
    /// Why `decision` leaves it to a person; `None` when it does not.
    pub(super) fn of(decision: &Decision, published: Option<DateTime<Utc>>) -> Option<Self> {
        match decision {
            Decision::Ask(rules::Question::IsNew) => Some(Self::IsNew),
            Decision::Waits => Some(Self::Waits(
                published.and_then(|at| at.checked_add_signed(WAIT)),
            )),
            Decision::Allowed { .. } | Decision::Refused(_) => None,
        }
    }
}

impl Question {
    /// Its package, by the one form of its name.
    pub(super) fn key(&self) -> (Ecosystem, String) {
        let name = self.ecosystem.normal(&self.name);
        (self.ecosystem, name.unwrap_or_default())
    }

    /// What it is about, and why it is left to a person.
    pub(super) fn about(&self) -> String {
        let version = self.version.iter().map(|version| format!(" {version}"));
        let package = outside(&(self.name.clone() + &version.collect::<String>()));
        let why = match &self.why {
            Why::IsNew => "the package is less than 30 days old, or nobody says how old".to_owned(),
            Why::Waits(Some(until)) => format!("waits until {}", until.format("%F %H:%M UTC")),
            Why::Waits(None) => "waits, as nobody says when it was published".to_owned(),
            Why::ManyNames => "this project asked for many other new packages today".to_owned(),
        };
        format!("{package} ({why})")
    }

    pub(super) fn sentence(&self) -> String {
        format!("Cortex did not let in {}. {ONLY_A_PERSON}", self.about())
    }
}

pub(super) const ONLY_A_PERSON: &str = "Only a person can allow it, and that cannot be done yet. \
    Use another version or another package, or tell the person; do not look for a way round it.";
