use std::thread;

pub mod commands;
pub mod control;
pub mod discovery;
pub mod network;
pub mod platform;
pub mod transfer;

pub fn start_host_daemon() {
    let hostname = match commands::hostname::get_hostname() {
        Ok(hostname) => hostname,
        Err(err) => {
            eprintln!("Failed to resolve hostname: {err}");
            return;
        }
    };

    let transfer_server = transfer::server::bind_server().ok();
    let transfer_port = transfer_server.as_ref().map(|(_, port)| *port);

    if let Err(err) = discovery::advertise::advertise(&hostname, transfer_port) {
        eprintln!("Failed to start mDNS advertisement: {err}");
    }

    if let Some((server, _port)) = transfer_server {
        thread::spawn(move || {
            transfer::server::run_server(server);
        });
    }

    let loop_hostname = hostname.clone();
    thread::spawn(move || {
        if let Err(err) = network::server::packet_loop(&loop_hostname) {
            eprintln!("UDP server exited: {err}");
        }
    });

    #[cfg(target_os = "windows")]
    {
        if let Err(err) = platform::startup::add_to_startup() {
            eprintln!("Failed to register startup entry: {err}");
        }
    }
}
