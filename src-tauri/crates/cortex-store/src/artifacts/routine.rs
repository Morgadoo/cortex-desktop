//! Publish execution evidence in the same manifest write as the resulting content.

use super::*;
use cortex_artifacts::{Invocation, RunOutput};

pub const REPORT: &str = "run-report";

pub(super) struct Publication<'a> {
    invocation: &'a Invocation,
    file_name: Option<&'a str>,
    classification: Classification,
}

impl ArtifactStore {
    /// A report is identified by its subtype; a kept file by its original name.
    /// A rerun never retitles a report, replaces its birth record or lowers its class.
    pub fn put_run_output(
        &self,
        existing: Option<&Uuid7>,
        new: Create,
        invocation: &Invocation,
        report: bool,
        message: String,
    ) -> Result<Envelope, StoreError> {
        let title = new.title.clone();
        let publication = Publication {
            invocation,
            file_name: (!report).then_some(title.as_str()),
            classification: new.classification,
        };
        let Some(id) = existing else {
            return self.create_from(new, None, Vec::new(), Some(publication));
        };
        let save = Save {
            source: new.source,
            files: new.files,
            author: new.author,
            message: Some(message),
            title: None,
        };
        self.save_from(id, save, Some(publication)).map(|(e, _)| e)
    }
}

impl Publication<'_> {
    pub(super) fn begin(&self, e: &mut Envelope) -> Result<(), StoreError> {
        e.provenance.origin = Some(Origin {
            chat_id: Some(self.invocation.chat_id.clone()),
            agent_run: Some(self.invocation.agent_run.clone()),
            ..Origin::default()
        });
        if self.file_name.is_none() {
            e.subtype = Some(REPORT.try_into().map_err(invalid)?);
        }
        self.bind(e);
        Ok(())
    }

    /// Recheck the selection under the writer lock. True is an exact retry, even if a
    /// subsequent edit moved the head; it must not restore the older content.
    pub(super) fn check(
        &self,
        e: &Envelope,
        id: &Uuid7,
        hash: &ContentHash,
    ) -> Result<bool, StoreError> {
        let report = e.subtype.as_ref().is_some_and(|s| s.as_str() == REPORT);
        if e.id != *id
            || report != self.file_name.is_none()
            || self.file_name.is_some_and(|n| n != e.title)
        {
            return Err(invalid("routine output target changed"));
        }
        let run = &self.invocation.agent_run;
        let Some(previous) = e
            .provenance
            .run_outputs
            .iter()
            .flatten()
            .find(|o| o.invocation.agent_run.run_id == run.run_id)
        else {
            return Ok(false);
        };
        if &previous.invocation != self.invocation
            || !e
                .version(&previous.version_id)
                .is_some_and(|v| &v.content_hash == hash)
        {
            return Err(invalid("conflicting output for the same invocation"));
        }
        Ok(true)
    }

    pub(super) fn protect(&self, e: &mut Envelope) -> bool {
        use Classification::*;
        let old = e.classification;
        e.classification = match (old, self.classification) {
            (Restricted, _) | (_, Restricted) => Restricted,
            (Confidential, _) | (_, Confidential) => Confidential,
            (Internal, _) | (_, Internal) => Internal,
            _ => Public,
        };
        old != e.classification
    }

    pub(super) fn bind(&self, e: &mut Envelope) {
        self.protect(e);
        e.provenance
            .run_outputs
            .get_or_insert_with(Vec::new)
            .push(RunOutput {
                invocation: self.invocation.clone(),
                version_id: e.head,
            });
    }
}
