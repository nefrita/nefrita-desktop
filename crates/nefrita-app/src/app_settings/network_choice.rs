use nefrita_device::{AllowedNetworks, Network};

use crate::app_settings::SettingsNetwork;

pub(crate) fn fixed_network(allowed_networks: Option<AllowedNetworks>) -> Option<SettingsNetwork> {
    match allowed_networks {
        Some(AllowedNetworks::Main) => Some(SettingsNetwork::Xbt),
        Some(AllowedNetworks::Test) => Some(SettingsNetwork::XbtTestnet4),
        Some(AllowedNetworks::All) | None => None,
    }
}

pub(crate) fn unlock_network(
    allowed_networks: Option<AllowedNetworks>,
    settings_network: SettingsNetwork,
) -> Network {
    Network::from(fixed_network(allowed_networks).unwrap_or(settings_network))
}

#[cfg(test)]
mod tests;
