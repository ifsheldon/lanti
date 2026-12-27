//! Every call fails: a build without the network.

use super::{DownloadOptions, Downloaded, Downloader, NetError, NetErrorKind, Recognized, Recognizer, RecognizerInput, Resolved, Resolver};
use crate::ids::Identifier;
use std::path::Path;

pub struct Unavailable;

const NO_NET: &str = "this build has no network";

impl Recognizer for Unavailable {
    fn recognize(&self, _: &RecognizerInput) -> Result<Option<Recognized>, NetError> {
        Err(NetError::new(NetErrorKind::Unavailable, NO_NET))
    }
}

impl Resolver for Unavailable {
    fn resolve(&self, _: &Identifier) -> Result<Resolved, NetError> {
        Err(NetError::new(NetErrorKind::Unavailable, NO_NET))
    }
}

impl Downloader for Unavailable {
    fn download(&self, _: &str, _: &DownloadOptions, _: &Path) -> Result<Downloaded, NetError> {
        Err(NetError::new(NetErrorKind::Unavailable, NO_NET))
    }
}
