//! Lints and the levels that `#![allow]` and `#![deny]` set.

/// A finding that is allowed but suspicious.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lint {
    /// A skill that no win proves.
    DeadCode,
    /// Uncovered months nobody explained.
    Gap,
    /// A claim well below its evidence.
    Underclaim,
    /// A declared gap that is not a gap.
    UnfulfilledLintExpectations,
    /// An `unsafe win` that has a metric.
    UnusedUnsafe,
}

impl Lint {
    /// Every lint.
    pub const ALL: [Self; 5] = [
        Self::DeadCode,
        Self::Gap,
        Self::Underclaim,
        Self::UnfulfilledLintExpectations,
        Self::UnusedUnsafe,
    ];

    /// The name used in source and in diagnostics.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::DeadCode => "dead_code",
            Self::Gap => "gap",
            Self::Underclaim => "underclaim",
            Self::UnfulfilledLintExpectations => "unfulfilled_lint_expectations",
            Self::UnusedUnsafe => "unused_unsafe",
        }
    }
}

/// What to do with a lint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// Say nothing.
    Allow,
    /// Report a warning.
    Warn,
    /// Report an error.
    Deny,
}

/// What a level attribute applies to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Every lint, spelled `warnings`.
    Warnings,
    /// One lint.
    One(Lint),
}

impl Target {
    /// The target with this name, if there is one.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        if name == "warnings" {
            return Some(Self::Warnings);
        }
        Lint::ALL
            .into_iter()
            .find(|lint| lint.name() == name)
            .map(Self::One)
    }

    /// Every name a target may have.
    pub fn names() -> impl Iterator<Item = &'static str> {
        Lint::ALL.into_iter().map(Lint::name).chain(["warnings"])
    }
}

/// The level of `lint` under `attributes`. A specific lint outranks `warnings`,
/// and a later attribute outranks an earlier one.
#[must_use]
pub fn level(lint: Lint, attributes: &[(Target, Level)]) -> Level {
    let last = |wanted: Target| {
        attributes
            .iter()
            .rev()
            .find(|(target, _)| *target == wanted)
            .map(|(_, level)| *level)
    };
    last(Target::One(lint))
        .or_else(|| last(Target::Warnings))
        .unwrap_or(Level::Warn)
}
