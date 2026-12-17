use super::*;

#[test]
fn allowed_networks_become_their_fixed_networks() {
    let fixed_networks_by_allowed_networks = [
        (Some(AllowedNetworks::Main), Some(SettingsNetwork::Xbt)),
        (
            Some(AllowedNetworks::Test),
            Some(SettingsNetwork::XbtTestnet4),
        ),
        (Some(AllowedNetworks::All), None),
        (None, None),
    ];
    for (allowed_networks, expected_fixed_network) in fixed_networks_by_allowed_networks {
        assert_eq!(
            fixed_network(allowed_networks),
            expected_fixed_network,
            "{allowed_networks:?}"
        );
    }
}

#[test]
fn a_board_with_a_fixed_network_unlocks_on_it_whatever_the_settings_network() {
    let unlock_networks_by_allowed_networks = [
        (AllowedNetworks::Main, Network::Xbt),
        (AllowedNetworks::Test, Network::XbtTestnet4),
    ];
    for (allowed_networks, expected_unlock_network) in unlock_networks_by_allowed_networks {
        for settings_network in [SettingsNetwork::Xbt, SettingsNetwork::XbtTestnet4] {
            assert_eq!(
                unlock_network(Some(allowed_networks), settings_network),
                expected_unlock_network,
                "{allowed_networks:?} with {settings_network:?} in the settings"
            );
        }
    }
}

#[test]
fn a_board_without_a_fixed_network_unlocks_on_the_settings_network() {
    for allowed_networks in [Some(AllowedNetworks::All), None] {
        for settings_network in [SettingsNetwork::Xbt, SettingsNetwork::XbtTestnet4] {
            assert_eq!(
                unlock_network(allowed_networks, settings_network),
                Network::from(settings_network),
                "{allowed_networks:?} with {settings_network:?} in the settings"
            );
        }
    }
}
