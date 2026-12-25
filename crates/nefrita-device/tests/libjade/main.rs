mod socks_proxy;

use std::env;
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::slice;
use std::thread;
use std::time::{Duration, Instant};

use nefrita_device::{
    AllowedNetworks, CustomPinServer, DebugWalletKind, Device, DeviceError, HttpPinServer, Network,
    PinServer, PinServerError, PinServerPayload, PinServerRequest, UnlockOutcome,
};

use crate::socks_proxy::{HostAndPort, TestSocksProxy, closed_proxy_address};

const LIBJADE_ADDRESS_VARIABLE: &str = "NEFRITA_LIBJADE_ADDRESS";
const CUSTOM_PIN_SERVER_URL_VARIABLE: &str = "NEFRITA_CUSTOM_PIN_SERVER_URL";
const CUSTOM_PIN_SERVER_PUBLIC_KEY_FILE_VARIABLE: &str =
    "NEFRITA_CUSTOM_PIN_SERVER_PUBLIC_KEY_FILE";
const TLS_PIN_SERVER_URL_VARIABLE: &str = "NEFRITA_TLS_PIN_SERVER_URL";
const TLS_PIN_SERVER_PUBLIC_KEY_FILE_VARIABLE: &str = "NEFRITA_TLS_PIN_SERVER_PUBLIC_KEY_FILE";
const TLS_PIN_SERVER_ROOT_CERTIFICATE_FILE_VARIABLE: &str =
    "NEFRITA_TLS_PIN_SERVER_ROOT_CERTIFICATE_FILE";
const TLS_PIN_SERVER_ONION_HOST_NAME_VARIABLE: &str = "NEFRITA_TLS_PIN_SERVER_ONION_HOST_NAME";
const REPLY_TIMEOUT: Duration = Duration::from_secs(30);
const STARTUP_TIMEOUT: Duration = Duration::from_secs(120);
const RETRY_INTERVAL: Duration = Duration::from_secs(1);
const UNLOCK_NETWORK: Network = Network::XbtRegtest;
const PUBLIC_TEST_MNEMONIC: &str =
    "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";
const DEVELOPMENT_PIN_SERVER_URL: &str = "http://localhost:8096";
const UNREACHABLE_PIN_SERVER_URL: &str = "http://127.0.0.1:1";
const DEFAULT_PIN_TO_ENTER: u32 = 12345;
const WRONG_PIN_TO_ENTER: u32 = 111111;
const TEST_ONION_HOST_NAME: &str = "nefritatestpinserver.onion";
const DEFAULT_HTTP_PORT: u16 = 80;
const DEFAULT_HTTPS_PORT: u16 = 443;

struct RecordingHttpPinServer {
    http_pin_server: HttpPinServer,
    offered_urls: Vec<String>,
    offered_root_certificates: Vec<String>,
}

impl RecordingHttpPinServer {
    fn direct() -> Self {
        Self {
            http_pin_server: HttpPinServer::direct(),
            offered_urls: Vec::new(),
            offered_root_certificates: Vec::new(),
        }
    }

    fn through_tor(tor_socks_proxy_address: SocketAddr) -> Self {
        Self {
            http_pin_server: HttpPinServer::through_tor(tor_socks_proxy_address),
            offered_urls: Vec::new(),
            offered_root_certificates: Vec::new(),
        }
    }
}

impl PinServer for RecordingHttpPinServer {
    fn exchange(
        &mut self,
        pin_server_request: &PinServerRequest,
    ) -> Result<PinServerPayload, PinServerError> {
        self.offered_urls
            .extend(pin_server_request.urls.iter().cloned());
        self.offered_root_certificates
            .extend(pin_server_request.root_certificates.iter().cloned());
        self.http_pin_server.exchange(pin_server_request)
    }
}

fn required_environment_variable(variable_name: &str, target_description: &str) -> String {
    env::var(variable_name)
        .unwrap_or_else(|_| panic!("{variable_name} should point to {target_description}"))
}

fn connect_to_libjade() -> Device<TcpStream> {
    let libjade_address =
        required_environment_variable(LIBJADE_ADDRESS_VARIABLE, "a running libjade_daemon");
    let startup_deadline = Instant::now() + STARTUP_TIMEOUT;
    loop {
        let connection_attempt = Device::connect_tcp(libjade_address.as_str(), REPLY_TIMEOUT)
            .and_then(|mut device| device.request_version_information().map(|_| device));
        match connection_attempt {
            Ok(device) => return device,
            Err(connection_error) if Instant::now() >= startup_deadline => {
                panic!("libjade_daemon did not answer at {libjade_address}: {connection_error}")
            }
            Err(_) => thread::sleep(RETRY_INTERVAL),
        }
    }
}

fn connect_to_clean_libjade() -> Device<TcpStream> {
    let mut device = connect_to_libjade();
    device
        .debug_clean_reset()
        .expect("libjade should accept a clean reset");
    device
}

fn required_custom_pin_server_url() -> String {
    required_environment_variable(CUSTOM_PIN_SERVER_URL_VARIABLE, "the custom PIN server")
}

fn required_file_bytes(variable_name: &str, file_description: &str) -> Vec<u8> {
    let file_path = required_environment_variable(variable_name, file_description);
    fs::read(&file_path)
        .unwrap_or_else(|read_error| panic!("{file_path} should be readable: {read_error}"))
}

fn custom_pin_server_at(pin_server_url: &str) -> CustomPinServer {
    let public_key_bytes = required_file_bytes(
        CUSTOM_PIN_SERVER_PUBLIC_KEY_FILE_VARIABLE,
        "the public key file of the custom PIN server",
    );
    CustomPinServer {
        url: pin_server_url.to_owned(),
        onion_url: None,
        public_key: public_key_bytes
            .try_into()
            .expect("the public key file should hold a compressed public key"),
        certificate: None,
    }
}

fn custom_pin_server_with_test_onion_at(pin_server_url: &str) -> CustomPinServer {
    CustomPinServer {
        onion_url: Some(format!("http://{TEST_ONION_HOST_NAME}")),
        ..custom_pin_server_at(pin_server_url)
    }
}

fn tls_pin_server_root_certificate() -> String {
    let root_certificate_bytes = required_file_bytes(
        TLS_PIN_SERVER_ROOT_CERTIFICATE_FILE_VARIABLE,
        "the root certificate file of the TLS PIN server",
    );
    String::from_utf8(root_certificate_bytes)
        .expect("the root certificate file should hold PEM text")
}

fn tls_pin_server_with(root_certificate: &str) -> CustomPinServer {
    let public_key_bytes = required_file_bytes(
        TLS_PIN_SERVER_PUBLIC_KEY_FILE_VARIABLE,
        "the public key file of the TLS PIN server",
    );
    CustomPinServer {
        url: required_environment_variable(TLS_PIN_SERVER_URL_VARIABLE, "the TLS PIN server"),
        onion_url: None,
        public_key: public_key_bytes
            .try_into()
            .expect("the public key file should hold a compressed public key"),
        certificate: Some(root_certificate.to_owned()),
    }
}

fn set_test_mnemonic(device: &mut Device<TcpStream>, wallet_kind: DebugWalletKind) {
    device
        .debug_set_mnemonic(PUBLIC_TEST_MNEMONIC, wallet_kind)
        .expect("libjade should accept the test mnemonic");
}

fn create_pin_wallet(device: &mut Device<TcpStream>, pin_server: &mut RecordingHttpPinServer) {
    set_test_mnemonic(device, DebugWalletKind::SavedWithPin);
    let unlock_outcome = device
        .unlock(UNLOCK_NETWORK, pin_server)
        .expect("the new PIN should be registered");
    assert_eq!(unlock_outcome, UnlockOutcome::Unlocked);
}

fn unlock_after_logout(device: &mut Device<TcpStream>, pin_server: &mut RecordingHttpPinServer) {
    device.logout().expect("libjade should log out");
    let unlock_outcome = device
        .unlock(UNLOCK_NETWORK, pin_server)
        .expect("the unlock should finish");
    assert_eq!(unlock_outcome, UnlockOutcome::Unlocked);
}

#[test]
#[ignore = "needs libjade_daemon built with XBT, listening at NEFRITA_LIBJADE_ADDRESS"]
fn xbt_libjade_reports_the_xbt_chain() {
    let mut device = connect_to_libjade();
    let version_information = device
        .require_xbt_firmware()
        .expect("libjade_daemon should be an XBT build");
    assert_eq!(version_information.chain.as_deref(), Some("XBT"));
}

#[test]
#[ignore = "needs libjade_daemon built with XBT, listening at NEFRITA_LIBJADE_ADDRESS"]
fn xbt_libjade_allows_every_network() {
    let mut device = connect_to_libjade();
    let version_information = device
        .require_xbt_firmware()
        .expect("libjade_daemon should be an XBT build");
    assert_eq!(
        version_information.allowed_networks,
        Some(AllowedNetworks::All)
    );
}

#[test]
#[ignore = "needs libjade_daemon built with XBT and the development PIN server"]
fn pin_wallet_is_created_and_unlocked_with_the_development_pin_server() {
    let mut device = connect_to_clean_libjade();
    let mut pin_server = RecordingHttpPinServer::direct();
    create_pin_wallet(&mut device, &mut pin_server);
    unlock_after_logout(&mut device, &mut pin_server);
    assert_eq!(
        pin_server.offered_urls,
        [
            format!("{DEVELOPMENT_PIN_SERVER_URL}/set_pin"),
            format!("{DEVELOPMENT_PIN_SERVER_URL}/get_pin"),
        ]
    );
}

#[test]
#[ignore = "needs libjade_daemon built with XBT and the development PIN server"]
fn pin_wallet_is_created_and_unlocked_on_a_device_without_a_wallet() {
    let mut device = connect_to_clean_libjade();
    let mut pin_server = RecordingHttpPinServer::direct();
    let creation_outcome = device
        .unlock(UNLOCK_NETWORK, &mut pin_server)
        .expect("the wallet creation should finish");
    assert_eq!(creation_outcome, UnlockOutcome::Unlocked);
    unlock_after_logout(&mut device, &mut pin_server);
    assert_eq!(
        pin_server.offered_urls,
        [
            format!("{DEVELOPMENT_PIN_SERVER_URL}/set_pin"),
            format!("{DEVELOPMENT_PIN_SERVER_URL}/get_pin"),
        ]
    );
}

#[test]
#[ignore = "needs libjade_daemon built with XBT and the development PIN server"]
fn wrong_pin_is_refused_and_the_right_pin_unlocks() {
    let mut device = connect_to_clean_libjade();
    let mut pin_server = RecordingHttpPinServer::direct();
    create_pin_wallet(&mut device, &mut pin_server);
    device.logout().expect("libjade should log out");
    device
        .debug_set_pin_to_enter(WRONG_PIN_TO_ENTER)
        .expect("libjade should accept the wrong PIN to enter");
    let wrong_pin_outcome = device
        .unlock(UNLOCK_NETWORK, &mut pin_server)
        .expect("the unlock with the wrong PIN should finish");
    assert_eq!(wrong_pin_outcome, UnlockOutcome::Refused);
    device
        .debug_set_pin_to_enter(DEFAULT_PIN_TO_ENTER)
        .expect("libjade should accept the right PIN to enter");
    let right_pin_outcome = device
        .unlock(UNLOCK_NETWORK, &mut pin_server)
        .expect("the unlock with the right PIN should finish");
    assert_eq!(right_pin_outcome, UnlockOutcome::Unlocked);
}

#[test]
#[ignore = "needs libjade_daemon built with XBT and the custom PIN server"]
fn pin_wallet_is_created_and_unlocked_with_the_custom_pin_server() {
    let custom_pin_server_url = required_custom_pin_server_url();
    let mut device = connect_to_clean_libjade();
    device
        .set_custom_pin_server(&custom_pin_server_at(&custom_pin_server_url))
        .expect("libjade should accept the custom PIN server");
    let mut pin_server = RecordingHttpPinServer::direct();
    create_pin_wallet(&mut device, &mut pin_server);
    unlock_after_logout(&mut device, &mut pin_server);
    assert_eq!(
        pin_server.offered_urls,
        [
            format!("{custom_pin_server_url}/set_pin"),
            format!("{custom_pin_server_url}/get_pin"),
        ]
    );
}

#[test]
#[ignore = "needs libjade_daemon built with XBT and the TLS PIN server of docs/custom-pin-server.md"]
fn pin_wallet_is_created_and_unlocked_with_the_tls_pin_server() {
    let root_certificate = tls_pin_server_root_certificate();
    let tls_pin_server = tls_pin_server_with(&root_certificate);
    HttpPinServer::direct()
        .check_reachability(
            slice::from_ref(&tls_pin_server.url),
            slice::from_ref(&root_certificate),
        )
        .expect("the TLS PIN server should answer through TLS");
    let mut device = connect_to_clean_libjade();
    device
        .set_custom_pin_server(&tls_pin_server)
        .expect("libjade should accept the TLS PIN server with its root certificate");
    let mut pin_server = RecordingHttpPinServer::direct();
    create_pin_wallet(&mut device, &mut pin_server);
    unlock_after_logout(&mut device, &mut pin_server);
    assert_eq!(
        pin_server.offered_urls,
        [
            format!("{}/set_pin", tls_pin_server.url),
            format!("{}/get_pin", tls_pin_server.url),
        ]
    );
    assert_eq!(
        pin_server.offered_root_certificates,
        [root_certificate.clone(), root_certificate]
    );
}

#[test]
#[ignore = "needs libjade_daemon built with XBT and the TLS PIN server of docs/custom-pin-server.md with an onion in its server certificate"]
fn pin_wallet_is_created_and_unlocked_through_tor_with_the_tls_pin_server() {
    let root_certificate = tls_pin_server_root_certificate();
    let onion_host_name = required_environment_variable(
        TLS_PIN_SERVER_ONION_HOST_NAME_VARIABLE,
        "the onion of the TLS PIN server",
    );
    let onion_url = format!("https://{onion_host_name}");
    let tls_pin_server = CustomPinServer {
        onion_url: Some(onion_url.clone()),
        ..tls_pin_server_with(&root_certificate)
    };
    let test_socks_proxy = TestSocksProxy::forwarding_to(&tls_pin_server.url);
    HttpPinServer::through_tor(test_socks_proxy.address)
        .check_reachability(
            &[tls_pin_server.url.clone(), onion_url.clone()],
            slice::from_ref(&root_certificate),
        )
        .expect("the TLS PIN server should answer through its onion and TLS");
    let mut device = connect_to_clean_libjade();
    device
        .set_custom_pin_server(&tls_pin_server)
        .expect("libjade should accept the TLS PIN server with an onion URL");
    let mut pin_server = RecordingHttpPinServer::through_tor(test_socks_proxy.address);
    create_pin_wallet(&mut device, &mut pin_server);
    unlock_after_logout(&mut device, &mut pin_server);
    assert_eq!(
        pin_server.offered_urls,
        [
            format!("{}/set_pin", tls_pin_server.url),
            format!("{onion_url}/set_pin"),
            format!("{}/get_pin", tls_pin_server.url),
            format!("{onion_url}/get_pin"),
        ]
    );
    assert_eq!(
        pin_server.offered_root_certificates,
        [root_certificate.clone(), root_certificate]
    );
    let onion_connect_target = HostAndPort {
        host_name: onion_host_name,
        port: DEFAULT_HTTPS_PORT,
    };
    assert_eq!(
        test_socks_proxy.connect_targets(),
        vec![onion_connect_target; 3]
    );
}

#[test]
#[ignore = "needs libjade_daemon built with XBT and the custom PIN server"]
fn pin_wallet_is_created_and_unlocked_through_tor_with_the_custom_pin_server() {
    let custom_pin_server_url = required_custom_pin_server_url();
    let test_socks_proxy = TestSocksProxy::forwarding_to(&custom_pin_server_url);
    let mut device = connect_to_clean_libjade();
    device
        .set_custom_pin_server(&custom_pin_server_with_test_onion_at(
            &custom_pin_server_url,
        ))
        .expect("libjade should accept the custom PIN server with an onion URL");
    let mut pin_server = RecordingHttpPinServer::through_tor(test_socks_proxy.address);
    create_pin_wallet(&mut device, &mut pin_server);
    unlock_after_logout(&mut device, &mut pin_server);
    let test_onion_url = format!("http://{TEST_ONION_HOST_NAME}");
    assert_eq!(
        pin_server.offered_urls,
        [
            format!("{custom_pin_server_url}/set_pin"),
            format!("{test_onion_url}/set_pin"),
            format!("{custom_pin_server_url}/get_pin"),
            format!("{test_onion_url}/get_pin"),
        ]
    );
    let onion_connect_target = HostAndPort {
        host_name: TEST_ONION_HOST_NAME.to_owned(),
        port: DEFAULT_HTTP_PORT,
    };
    assert_eq!(
        test_socks_proxy.connect_targets(),
        [onion_connect_target.clone(), onion_connect_target]
    );
}

#[test]
#[ignore = "needs libjade_daemon built with XBT, listening at NEFRITA_LIBJADE_ADDRESS"]
fn temporary_wallet_unlocks_without_the_pin_server() {
    let mut device = connect_to_clean_libjade();
    set_test_mnemonic(&mut device, DebugWalletKind::Temporary);
    let mut pin_server = RecordingHttpPinServer::direct();
    let unlock_outcome = device
        .unlock(UNLOCK_NETWORK, &mut pin_server)
        .expect("the unlock should finish");
    assert_eq!(unlock_outcome, UnlockOutcome::Unlocked);
    assert!(pin_server.offered_urls.is_empty());
}

#[test]
#[ignore = "needs libjade_daemon built with XBT and the public key file of the custom PIN server"]
fn unreachable_custom_pin_server_fails_the_unlock() {
    let mut device = connect_to_clean_libjade();
    device
        .set_custom_pin_server(&custom_pin_server_at(UNREACHABLE_PIN_SERVER_URL))
        .expect("libjade should accept the custom PIN server");
    set_test_mnemonic(&mut device, DebugWalletKind::SavedWithPin);
    let unlock_attempt = device.unlock(UNLOCK_NETWORK, &mut HttpPinServer::direct());
    let Err(DeviceError::PinServerFailed(pin_server_error)) = unlock_attempt else {
        panic!("expected a failed PIN server exchange, got {unlock_attempt:?}");
    };
    assert!(
        matches!(pin_server_error, PinServerError::RequestFailed(_)),
        "expected a failed PIN server request, got {pin_server_error:?}"
    );
}

#[test]
#[ignore = "needs libjade_daemon built with XBT, the development PIN server and the public key file of the custom PIN server"]
fn reset_returns_to_the_development_pin_server() {
    let mut device = connect_to_clean_libjade();
    device
        .set_custom_pin_server(&custom_pin_server_at(UNREACHABLE_PIN_SERVER_URL))
        .expect("libjade should accept the custom PIN server");
    device
        .reset_pin_server()
        .expect("libjade should accept the reset");
    let mut pin_server = RecordingHttpPinServer::direct();
    create_pin_wallet(&mut device, &mut pin_server);
    assert_eq!(
        pin_server.offered_urls,
        [format!("{DEVELOPMENT_PIN_SERVER_URL}/set_pin")]
    );
}

#[test]
#[ignore = "needs libjade_daemon built with XBT and the custom PIN server"]
fn unreachable_tor_proxy_fails_the_unlock_without_contacting_the_normal_url() {
    let custom_pin_server_url = required_custom_pin_server_url();
    let tor_socks_proxy_address = closed_proxy_address();
    let mut device = connect_to_clean_libjade();
    device
        .set_custom_pin_server(&custom_pin_server_with_test_onion_at(
            &custom_pin_server_url,
        ))
        .expect("libjade should accept the custom PIN server with an onion URL");
    set_test_mnemonic(&mut device, DebugWalletKind::SavedWithPin);
    let unlock_attempt = device.unlock(
        UNLOCK_NETWORK,
        &mut HttpPinServer::through_tor(tor_socks_proxy_address),
    );
    let Err(DeviceError::PinServerFailed(pin_server_error)) = unlock_attempt else {
        panic!("expected a failed PIN server exchange, got {unlock_attempt:?}");
    };
    assert_eq!(
        pin_server_error,
        PinServerError::TorProxyUnreachable(tor_socks_proxy_address)
    );
}
