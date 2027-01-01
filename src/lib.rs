//! Edition-2 AsciiUnits structural parsing through Parsanol.
mod ffi;
#[cfg(feature = "models")]
#[rustfmt::skip]
pub mod generated;
mod mapper;
#[cfg(feature = "models")]
pub mod typed;

use parsanol::{PargArtifact, PargError};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

pub const ARTIFACT: &str = include_str!("../artifacts/unitsml.json");
pub const ARTIFACT_SHA256: &str =
    "f8492fc10cde058421497c03d755c0b429cfc2252f50f15aed8a4943d1ba1c37";
const ENTRY: &str = "expression";

#[derive(Debug, Serialize)]
#[serde(tag = "category", rename_all = "snake_case")]
pub enum Error {
    Syntax {
        byte_offset: usize,
        line: usize,
        column: usize,
        expected: Vec<String>,
    },
    RecursionLimit {
        depth: usize,
        max_depth: usize,
    },
    CallDepthLimit {
        depth: usize,
        max_depth: usize,
    },
    Artifact {
        message: String,
    },
    Runtime {
        message: String,
    },
    InvalidArgument {
        message: String,
    },
}

impl std::fmt::Display for Error {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Syntax {
                byte_offset,
                expected,
                ..
            } => write!(
                formatter,
                "syntax refusal at byte {byte_offset}: {expected:?}"
            ),
            Self::RecursionLimit { depth, max_depth }
            | Self::CallDepthLimit { depth, max_depth } => {
                write!(formatter, "parser depth {depth} exceeds budget {max_depth}")
            }
            Self::Artifact { message }
            | Self::Runtime { message }
            | Self::InvalidArgument { message } => formatter.write_str(message),
        }
    }
}
impl std::error::Error for Error {}

impl From<PargError> for Error {
    fn from(error: PargError) -> Self {
        match error {
            PargError::ParseWire {
                offset,
                line,
                column,
                expected,
                ..
            } => Self::Syntax {
                byte_offset: offset,
                line,
                column,
                expected,
            },
            PargError::RecursionLimitExceeded { depth, max_depth } => {
                Self::RecursionLimit { depth, max_depth }
            }
            PargError::CallDepthLimitExceeded { depth, max_depth } => {
                Self::CallDepthLimit { depth, max_depth }
            }
            other => Self::Runtime {
                message: other.to_string(),
            },
        }
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn pinned_artifact() -> Result<&'static PargArtifact, Error> {
    static PINNED: OnceLock<Result<PargArtifact, String>> = OnceLock::new();
    PINNED
        .get_or_init(|| {
            if sha256_hex(ARTIFACT.as_bytes()) != ARTIFACT_SHA256 {
                return Err("AsciiUnits artifact does not match the pinned bytes".into());
            }
            PargArtifact::from_json(ARTIFACT).map_err(|error| error.to_string())
        })
        .as_ref()
        .map_err(|message| Error::Artifact {
            message: message.clone(),
        })
}

pub struct Parser {
    artifact: &'static PargArtifact,
}

impl Parser {
    /// Build a parser over the pinned, embedded AsciiUnits artifact.
    ///
    /// The verified artifact is decoded once per process and shared by every
    /// parser; constructing a `Parser` afterwards only takes a reference.
    pub fn new() -> Result<Self, Error> {
        Ok(Self {
            artifact: pinned_artifact()?,
        })
    }

    /// Accept only the pinned producer artifact, including its exact bytes.
    pub fn from_artifact(source: &str) -> Result<Self, Error> {
        if sha256_hex(source.as_bytes()) != ARTIFACT_SHA256 {
            return Err(Error::Artifact {
                message: "AsciiUnits artifact does not match the pinned bytes".into(),
            });
        }
        Self::new()
    }

    pub fn parse_shape(&self, input: &str) -> Result<Value, Error> {
        self.artifact.parse_shape(ENTRY, input).map_err(Error::from)
    }

    /// Structural model in the producer's JSON field format, including raw fallback maps.
    pub fn parse(&self, input: &str) -> Result<Value, Error> {
        self.parse_shape(input).map(mapper::map_tree)
    }

    pub fn artifact_test_failures(&self) -> Vec<String> {
        self.artifact.run_tests()
    }
}
