use std::io::ErrorKind;
use std::net::{SocketAddr, TcpListener};
use std::thread;

use nefrita_device::PinServerError;

use super::*;
use crate::app_settings::TorSettings;

const TEST_SERVER_ADDRESS: &str = "127.0.0.1";
const ONION_PIN_SERVER_BASE_URL: &str = "http://pinserver.onion";

fn listen_on_local_port() -> (TcpListener, u16) {
    let server_listener = TcpListener::bind((TEST_SERVER_ADDRESS, 0))
        .expect("the test server should listen on a local port");
    let server_port = server_listener
        .local_addr()
        .expect("the test server should have a local address")
        .port();
    (server_listener, server_port)
}

fn listen_without_blocking() -> (TcpListener, u16) {
    let (server_listener, server_port) = listen_on_local_port();
    server_listener
        .set_nonblocking(true)
        .expect("the test listener should stop blocking");
    (server_listener, server_port)
}

fn closed_local_address() -> SocketAddr {
    let (server_listener, _) = listen_on_local_port();
    server_listener
        .local_addr()
        .expect("the test listener should have a local address")
}

fn assert_never_contacted(normal_url_listener: &TcpListener) {
    let accept_attempt = normal_url_listener.accept();
    assert!(
        matches!(&accept_attempt, Err(accept_error) if accept_error.kind() == ErrorKind::WouldBlock),
        "expected no connection to the normal URL, got {accept_attempt:?}"
    );
}

fn local_base_url(server_port: u16) -> String {
    format!("http://{TEST_SERVER_ADDRESS}:{server_port}")
}

fn settings_with_tor_at(socks_proxy_address: SocketAddr) -> AppSettings {
    AppSettings {
        tor: TorSettings {
            enabled: true,
            socks_proxy_address,
        },
        ..AppSettings::default()
    }
}

#[test]
fn settings_with_tor_refuse_a_pin_server_without_an_onion_url_before_contacting_it() {
    let (normal_url_listener, normal_url_port) = listen_without_blocking();
    let pin_server_base_urls = vec![local_base_url(normal_url_port)];
    let settings_with_tor = settings_with_tor_at(closed_local_address());
    let reachability_check_attempt =
        pin_server_for(&settings_with_tor).check_reachability(&pin_server_base_urls, &[]);
    assert_eq!(
        reachability_check_attempt,
        Err(PinServerError::NoOnionUrl(pin_server_base_urls))
    );
    assert_never_contacted(&normal_url_listener);
}

#[test]
fn settings_with_tor_report_the_tor_proxy_down_without_contacting_the_normal_url() {
    let (normal_url_listener, normal_url_port) = listen_without_blocking();
    let tor_socks_proxy_address = closed_local_address();
    let pin_server_base_urls = [
        local_base_url(normal_url_port),
        ONION_PIN_SERVER_BASE_URL.to_owned(),
    ];
    let settings_with_tor = settings_with_tor_at(tor_socks_proxy_address);
    let reachability_check_attempt =
        pin_server_for(&settings_with_tor).check_reachability(&pin_server_base_urls, &[]);
    assert_eq!(
        reachability_check_attempt,
        Err(PinServerError::TorProxyUnreachable(tor_socks_proxy_address))
    );
    assert_never_contacted(&normal_url_listener);
}

#[test]
fn settings_without_tor_send_the_request_to_the_normal_url() {
    let (normal_url_listener, normal_url_port) = listen_on_local_port();
    let normal_url_server_thread = thread::spawn(move || normal_url_listener.accept().map(drop));
    let normal_base_url = local_base_url(normal_url_port);
    let reachability_check_attempt =
        pin_server_for(&AppSettings::default()).check_reachability(&[normal_base_url], &[]);
    assert!(
        matches!(
            reachability_check_attempt,
            Err(PinServerError::RequestFailed(_))
        ),
        "expected a failed request, got {reachability_check_attempt:?}"
    );
    normal_url_server_thread
        .join()
        .expect("the normal URL server thread should not panic")
        .expect("the normal URL should receive the request");
}
