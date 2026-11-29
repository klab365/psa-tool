//! Provider-scoped identity for a remote record.

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProviderId(String);

impl ProviderId {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProviderRemoteId {
    pub space_id: String,
    pub provider: ProviderId,
    pub value: String,
}

impl ProviderRemoteId {
    pub fn new(
        space_id: impl Into<String>,
        provider: ProviderId,
        value: impl Into<String>,
    ) -> Self {
        Self {
            space_id: space_id.into(),
            provider,
            value: value.into(),
        }
    }
}
