//! Whether what is asked for is done, or only worked out.

/// A dry run checks and reports all that the real one would, and writes nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Dry,
    Real,
}

impl Run {
    /// For a caller that has it as a switch (`--dry-run`).
    pub fn dry_if(dry_run: bool) -> Run {
        if dry_run { Run::Dry } else { Run::Real }
    }

    pub(crate) fn is_real(self) -> bool {
        self == Run::Real
    }
}
