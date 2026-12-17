use nefrita_device::HttpPinServer;

use crate::app_settings::AppSettings;

pub(crate) fn pin_server_for(app_settings: &AppSettings) -> HttpPinServer {
    if app_settings.tor.enabled {
        HttpPinServer::through_tor(app_settings.tor.socks_proxy_address)
    } else {
        HttpPinServer::direct()
    }
}

#[cfg(test)]
mod tests;
