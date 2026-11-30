//! Provider identity selected by application configuration.

use crate::domain::remote_id::ProviderId;
use std::str::FromStr;

/// An external system adapter registered by the application.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Local,
    Dataverse,
}

impl Provider {
    pub fn id(self) -> ProviderId {
        match self {
            Self::Local => ProviderId::new("local"),
            Self::Dataverse => ProviderId::new("dataverse"),
        }
    }
}

impl FromStr for Provider {
    type Err = UnsupportedProvider;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "local" => Ok(Self::Local),
            "dataverse" => Ok(Self::Dataverse),
            other => Err(UnsupportedProvider(other.to_owned())),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("unsupported provider '{0}'; supported providers: local, dataverse")]
pub struct UnsupportedProvider(pub String);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_registered_providers() {
        assert_eq!("local".parse(), Ok(Provider::Local));
        assert_eq!("dataverse".parse(), Ok(Provider::Dataverse));
    }

    #[test]
    fn rejects_unregistered_providers() {
        assert_eq!(
            "other".parse::<Provider>(),
            Err(UnsupportedProvider("other".into()))
        );
    }
}
