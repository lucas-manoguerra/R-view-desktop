use std::{collections::HashMap, sync::Arc};

use super::{binance_spot::BinanceSpotProvider, provider::MarketDataProvider};

#[derive(Debug, thiserror::Error)]
pub enum ProviderRegistryError {
    #[error("market data provider '{0}' is already registered")]
    DuplicateProvider(String),
}

/// Runtime registry that decouples consumers from concrete exchange adapters.
#[derive(Default)]
pub struct ProviderRegistry {
    providers: HashMap<String, Arc<dyn MarketDataProvider>>,
}

impl ProviderRegistry {
    /// Creates an empty registry for explicit provider composition.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a registry containing the built-in provider adapters.
    pub fn with_defaults() -> Self {
        let mut registry = Self::default();
        registry
            .register(Arc::new(BinanceSpotProvider::default()))
            .expect("default Binance provider ID must be unique");
        registry
    }

    pub fn register(
        &mut self,
        provider: Arc<dyn MarketDataProvider>,
    ) -> Result<(), ProviderRegistryError> {
        let provider_id = provider.id().to_owned();
        if self.providers.contains_key(&provider_id) {
            return Err(ProviderRegistryError::DuplicateProvider(provider_id));
        }
        self.providers.insert(provider_id, provider);
        Ok(())
    }

    pub fn get(&self, provider_id: &str) -> Option<Arc<dyn MarketDataProvider>> {
        self.providers.get(provider_id).cloned()
    }

    pub fn all(&self) -> Vec<Arc<dyn MarketDataProvider>> {
        let mut providers: Vec<_> = self.providers.values().cloned().collect();
        providers.sort_by_key(|provider| provider.id());
        providers
    }
}
