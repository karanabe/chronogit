//! Core repository values and application-specific semantic navigation types.

mod source;

pub use chronogit_core::domain::*;
pub use source::{
    DocumentSymbol, DocumentSymbolKind, NavigationTarget, RepositoryLocation,
    SemanticNavigationKind, SourcePosition, SourceRange,
};
