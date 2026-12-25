//! The backend the model worker runs: Turtle AI cloud for the features the person sent there,
//! the local llama.cpp model for everything else and whenever the cloud can't answer.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use ceevee_core::{Error, Result};
use chrono::Utc;

use super::{CloudClient, CloudError, Fallback, Feature};
use crate::backend::{GenerateRequest, LlmBackend};

/// Makes the local engine the first time it is needed, so a person on cloud never loads (or even
/// downloads) the local model unless the cloud fails.
pub type LocalFactory = Box<dyn FnMut() -> Result<Box<dyn LlmBackend>> + Send>;

pub struct RoutedBackend {
    cloud: Arc<CloudClient>,
    make_local: LocalFactory,
    local: Option<Box<dyn LlmBackend>>,
    /// Made on the worker thread on first cloud use; the worker thread is not inside a runtime.
    rt: Option<tokio::runtime::Runtime>,
}

impl RoutedBackend {
    pub fn new(cloud: Arc<CloudClient>, make_local: LocalFactory) -> Self {
        Self {
            cloud,
            make_local,
            local: None,
            rt: None,
        }
    }

    fn local(&mut self) -> Result<&mut Box<dyn LlmBackend>> {
        if self.local.is_none() {
            self.local = Some((self.make_local)()?);
        }
        let local = self.local.as_mut().expect("just set");
        if !local.is_loaded() {
            local.load()?;
        }
        Ok(local)
    }

    fn try_cloud(
        &mut self,
        req: &GenerateRequest,
        cancel: &AtomicBool,
        on_token: &mut dyn FnMut(&str),
    ) -> std::result::Result<super::client::Answer, CloudError> {
        if self.rt.is_none() {
            self.rt = Some(
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|_| CloudError::Fallback(Fallback::Unreachable))?,
            );
        }
        let rt = self.rt.as_ref().expect("just set");
        // `on_token` is not `Send`; the runtime is single-threaded and polled right here, so the
        // pieces are collected and handed over as they arrive through a channel instead.
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        let mut forward = move |piece: &str| {
            let _ = tx.send(piece.to_owned());
        };
        let cloud = self.cloud.clone();
        let result = rt.block_on(cloud.answer(
            req.task.as_deref(),
            &req.prompt,
            req.schema.as_ref(),
            cancel,
            &mut forward,
        ));
        drop(forward);
        // Only a finished answer is passed on, so a stream that breaks halfway and falls back to
        // the local model never shows the person two half-answers.
        if result.is_ok() {
            for piece in rx.try_iter() {
                on_token(&piece);
            }
        }
        result
    }
}

impl LlmBackend for RoutedBackend {
    fn load(&mut self) -> Result<()> {
        // Nothing to load up front: the cloud needs nothing, and the local model is loaded the
        // first time a request needs it.
        Ok(())
    }

    fn unload(&mut self) {
        if let Some(l) = self.local.as_mut() {
            l.unload();
        }
    }

    fn is_loaded(&self) -> bool {
        self.local.as_ref().is_some_and(|l| l.is_loaded())
    }

    fn generate(
        &mut self,
        req: &GenerateRequest,
        cancel: &AtomicBool,
        on_token: &mut dyn FnMut(&str),
    ) -> Result<String> {
        let feature = Feature::of_task(req.task.as_deref());
        let fallback = match self.cloud.decide(feature, Utc::now()) {
            Ok(()) => match self.try_cloud(req, cancel, on_token) {
                Ok(a) => {
                    self.cloud.record(feature, true, None, a.credits);
                    return Ok(a.text);
                }
                Err(CloudError::Cancelled) => return Err(Error::Cancelled),
                Err(CloudError::Fallback(f)) => Some(f),
                Err(CloudError::Reauth) => Some(Fallback::Refused),
            },
            Err(f) => f,
        };
        let local = match self.local() {
            Ok(l) => l,
            Err(e) => {
                return Err(match fallback {
                    Some(f) => {
                        self.cloud.record(feature, false, Some(f), 0);
                        let status = self.cloud.status();
                        let resets = status
                            .out_until
                            .or(status.credits.and_then(|c| c.resets_at));
                        Error::Other(format!(
                            "{} The local AI isn't installed yet, so CeeVee couldn't answer. Download it in Settings, AI.",
                            f.reason(resets.as_deref())
                        ))
                    }
                    None => e,
                })
            }
        };
        let text = local.generate(req, cancel, on_token)?;
        self.cloud.record(feature, false, fallback, 0);
        Ok(text)
    }
}
