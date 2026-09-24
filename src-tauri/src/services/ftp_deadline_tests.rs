use super::*;
use crate::services::sync_control::SyncCancellation;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{mpsc, Arc};
use std::thread::{self, JoinHandle};
use std::time::Instant;

#[derive(Clone, Copy, PartialEq)]
enum Stall {
    Greeting,
    Login,
    Control,
    Data,
    Tls,
    None,
}

struct Server {
    address: SocketAddr,
    stop: mpsc::Sender<()>,
    worker: Option<JoinHandle<()>>,
    commands: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn new(stall: Stall) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = mpsc::channel();
        let commands = Arc::new(Mutex::new(Vec::new()));
        let recorded = commands.clone();
        let worker = thread::spawn(move || {
            listener.set_nonblocking(true).unwrap();
            let until = Instant::now() + Duration::from_secs(3);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        if stopped.try_recv().is_ok() || Instant::now() >= until {
                            return;
                        }
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("{error}"),
                }
            };
            // Windows accepts inherit the listener's nonblocking mode.
            socket.set_nonblocking(false).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            socket
                .set_write_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            if stall == Stall::Greeting {
                let _ = stopped.recv_timeout(Duration::from_secs(3));
                return;
            }
            socket.write_all(b"220 Ready\r\n").unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut passive = None;
            loop {
                let mut line = String::new();
                if !matches!(reader.read_line(&mut line), Ok(count) if count > 0) {
                    break;
                }
                let command = line.split_whitespace().next().unwrap().to_string();
                recorded.lock().unwrap().push(command.clone());
                match command.as_str() {
                    "USER" if stall == Stall::Login => {
                        let _ = stopped.recv_timeout(Duration::from_secs(3));
                        break;
                    }
                    "USER" => socket.write_all(b"230 Logged in\r\n").unwrap(),
                    "AUTH" => {
                        socket.write_all(b"234 Proceed with TLS\r\n").unwrap();
                        let _ = stopped.recv_timeout(Duration::from_secs(3));
                        break;
                    }
                    "SIZE" if stall == Stall::Control => {
                        let _ = stopped.recv_timeout(Duration::from_secs(3));
                        break;
                    }
                    "SIZE" => socket.write_all(b"213 4\r\n").unwrap(),
                    "PASV" => {
                        let data = TcpListener::bind("127.0.0.1:0").unwrap();
                        let port = data.local_addr().unwrap().port();
                        write!(
                            socket,
                            "227 Passive (127,0,0,1,{},{})\r\n",
                            port / 256,
                            port % 256
                        )
                        .unwrap();
                        passive = Some(data);
                    }
                    "RETR" | "STOR" => {
                        let listener = passive.take().unwrap();
                        listener.set_nonblocking(true).unwrap();
                        let until = Instant::now() + Duration::from_secs(2);
                        let data = loop {
                            match listener.accept() {
                                Ok((data, _)) => break data,
                                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                                    if stopped.try_recv().is_ok() || Instant::now() >= until {
                                        return;
                                    }
                                    thread::sleep(Duration::from_millis(5));
                                }
                                Err(error) => panic!("{error}"),
                            }
                        };
                        socket.write_all(b"150 Data connection open\r\n").unwrap();
                        let _ = stopped.recv_timeout(Duration::from_secs(3));
                        drop(data);
                        break;
                    }
                    "NOOP" => socket.write_all(b"200 OK\r\n").unwrap(),
                    "QUIT" => {
                        let _ = stopped.recv_timeout(Duration::from_secs(3));
                        break;
                    }
                    _ => socket.write_all(b"200 OK\r\n").unwrap(),
                }
            }
        });
        Self {
            address,
            stop,
            worker: Some(worker),
            commands,
        }
    }

    fn provider(&self, secure: bool) -> FtpSyncProvider {
        let mut provider = FtpSyncProvider::new(
            "127.0.0.1".into(),
            self.address.port(),
            "user".into(),
            "password".into(),
            secure,
            "".into(),
        );
        provider.timeout = Duration::from_millis(150);
        provider
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        self.worker.take().unwrap().join().unwrap();
    }
}

#[test]
fn ftp_greeting_login_control_and_tls_handshake_have_deadlines() {
    for (stall, secure) in [
        (Stall::Greeting, false),
        (Stall::Greeting, true),
        (Stall::Login, false),
        (Stall::Control, false),
        (Stall::Tls, true),
    ] {
        let server = Server::new(stall);
        let provider = server.provider(secure);
        let start = Instant::now();
        assert!(
            provider.exists("blob").is_err(),
            "a timeout must not be reported as an absent file"
        );
        assert!(start.elapsed() < Duration::from_secs(2));
        let commands = server.commands.lock().unwrap().clone();
        let expected = match stall {
            Stall::Login => Some("USER"),
            Stall::Control => Some("SIZE"),
            Stall::Tls => Some("AUTH"),
            _ => None,
        };
        if let Some(expected) = expected {
            assert!(commands.iter().any(|command| command == expected));
        }
    }
}

#[test]
fn ftp_passive_data_read_has_a_deadline() {
    let server = Server::new(Stall::Data);
    let provider = server.provider(false);
    let start = Instant::now();
    let result = provider.read("blob");
    assert!(result.is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
    let commands = server.commands.lock().unwrap().clone();
    assert!(
        commands.iter().any(|command| command == "RETR"),
        "result={result:?} commands={commands:?}"
    );
}

#[test]
fn ftp_passive_data_write_has_a_deadline() {
    let server = Server::new(Stall::Data);
    let provider = server.provider(false);
    let bytes = vec![0; 16 * 1024 * 1024];
    let start = Instant::now();
    assert!(provider.write("blob", &bytes).is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(server
        .commands
        .lock()
        .unwrap()
        .iter()
        .any(|command| command == "STOR"));
}

#[test]
fn cancelled_cycle_stops_cached_session_and_drop_never_waits_for_quit() {
    let server = Server::new(Stall::None);
    let cancellation = SyncCancellation::default();
    let provider = server
        .provider(false)
        .with_control(SyncControl::new(cancellation.clone()));
    let result = provider.exists("blob");
    assert!(
        matches!(result, Ok(true)),
        "result={result:?} commands={:?}",
        server.commands.lock().unwrap()
    );
    cancellation.cancel();
    assert!(provider.exists("blob").is_err());
    let start = Instant::now();
    drop(provider);
    assert!(start.elapsed() < Duration::from_millis(100));
    let commands = server.commands.lock().unwrap().clone();
    assert!(!commands
        .iter()
        .any(|command| command == "NOOP" || command == "QUIT"));
}
