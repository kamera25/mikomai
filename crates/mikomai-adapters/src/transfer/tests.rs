use super::*;
use super::serial::{validate_console_message, validate_serial_port, write_console_message};
use super::tftp::{packet_opcode, tftp_ack, tftp_data};
use super::validation::{save_download, validate_local_path, validate_transfer_request};
use std::io::Write;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::UdpSocket;
    use std::sync::{Arc, Mutex};

    fn request(
        protocol: TransferProtocol,
        direction: TransferDirection,
        host: String,
        port: u16,
        local_path: String,
        content: Option<Vec<u8>>,
    ) -> TransferRequest {
        TransferRequest {
            host,
            port,
            protocol,
            direction,
            username: None,
            password: None,
            remote_path: "test.bin".into(),
            local_path,
            content,
            mode: None,
            timeout_secs: 3,
        }
    }

    #[test]
    fn serial_command_writes_carriage_return_and_rejects_command_chains() {
        #[derive(Clone)]
        struct Capture(Arc<Mutex<Vec<u8>>>);
        impl Write for Capture {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let captured = Arc::new(Mutex::new(Vec::new()));
        assert_eq!(
            write_console_message(&mut Capture(captured.clone()), "show version").unwrap(),
            13
        );
        assert_eq!(&*captured.lock().unwrap(), b"show version\r");
        assert!(validate_console_message("show version\nreload").is_err());
        assert!(validate_serial_port("/dev/ttyUSB0;evil").is_err());
    }

    #[tokio::test]
    async fn tftp_download_and_upload_transfer_payload_over_loopback() {
        let download_socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let download_addr = download_socket.local_addr().unwrap();
        let download_server = tokio::spawn(async move {
            let mut buf = [0u8; 1024];
            let (_, client) = download_socket.recv_from(&mut buf).await.unwrap();
            assert_eq!(packet_opcode(&buf), Some(1));
            download_socket
                .send_to(&tftp_data(1, b"loopback payload"), client)
                .await
                .unwrap();
            let (n, _) = download_socket.recv_from(&mut buf).await.unwrap();
            assert_eq!(&buf[..n], &tftp_ack(1));
        });
        let tmp =
            std::env::temp_dir().join(format!("mikomai-tftp-download-{}", uuid::Uuid::new_v4()));
        let result = execute_file_transfer(request(
            TransferProtocol::Tftp,
            TransferDirection::Download,
            "127.0.0.1".into(),
            download_addr.port(),
            tmp.display().to_string(),
            None,
        ))
        .await
        .unwrap();
        assert_eq!(std::fs::read(&tmp).unwrap(), b"loopback payload");
        assert_eq!(result.bytes_transferred, 16);
        std::fs::remove_file(&tmp).unwrap();
        download_server.await.unwrap();

        let upload_socket = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let upload_addr = upload_socket.local_addr().unwrap();
        let upload_server = tokio::spawn(async move {
            let mut buf = [0u8; 1024];
            let (_, client) = upload_socket.recv_from(&mut buf).await.unwrap();
            assert_eq!(packet_opcode(&buf), Some(2));
            upload_socket.send_to(&tftp_ack(0), client).await.unwrap();
            let (n, client) = upload_socket.recv_from(&mut buf).await.unwrap();
            assert_eq!(packet_opcode(&buf[..n]), Some(3));
            assert_eq!(&buf[4..n], b"upload bytes");
            upload_socket.send_to(&tftp_ack(1), client).await.unwrap();
        });
        let source =
            std::env::temp_dir().join(format!("mikomai-tftp-upload-{}", uuid::Uuid::new_v4()));
        std::fs::write(&source, b"upload bytes").unwrap();
        let result = execute_file_transfer(request(
            TransferProtocol::Tftp,
            TransferDirection::Upload,
            "127.0.0.1".into(),
            upload_addr.port(),
            source.display().to_string(),
            None,
        ))
        .await
        .unwrap();
        assert_eq!(result.bytes_transferred, 12);
        std::fs::remove_file(&source).unwrap();
        upload_server.await.unwrap();
    }

    #[tokio::test]
    async fn ftp_upload_sends_file_through_loopback_server_without_exposing_credentials() {
        use tokio::net::TcpListener;
        let control_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let control_addr = control_listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (stream, _) = control_listener.accept().await.unwrap();
            let mut control = BufReader::new(stream);
            control
                .get_mut()
                .write_all(b"220 local test FTP\r\n")
                .await
                .unwrap();
            let mut passive: Option<TcpListener> = None;
            let mut line = String::new();
            let mut uploaded = Vec::new();
            loop {
                line.clear();
                if control.read_line(&mut line).await.unwrap() == 0 {
                    break;
                }
                if line.starts_with("USER ") {
                    control
                        .get_mut()
                        .write_all(b"331 password required\r\n")
                        .await
                        .unwrap();
                } else if line.starts_with("PASS ") {
                    assert_eq!(line.trim_end(), "PASS never-in-result");
                    control
                        .get_mut()
                        .write_all(b"230 logged in\r\n")
                        .await
                        .unwrap();
                } else if line.starts_with("TYPE I") {
                    control
                        .get_mut()
                        .write_all(b"200 binary\r\n")
                        .await
                        .unwrap();
                } else if line.starts_with("EPSV") {
                    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
                    let port = listener.local_addr().unwrap().port();
                    passive = Some(listener);
                    control
                        .get_mut()
                        .write_all(
                            format!("229 Entering Extended Passive Mode (|||{port}|)\r\n")
                                .as_bytes(),
                        )
                        .await
                        .unwrap();
                } else if line.starts_with("STOR test.bin") {
                    control
                        .get_mut()
                        .write_all(b"150 opening data\r\n")
                        .await
                        .unwrap();
                    let (mut data, _) = passive.take().unwrap().accept().await.unwrap();
                    data.read_to_end(&mut uploaded).await.unwrap();
                    control
                        .get_mut()
                        .write_all(b"226 transfer complete\r\n")
                        .await
                        .unwrap();
                    break;
                } else {
                    panic!("unexpected FTP command: {line:?}");
                }
            }
            uploaded
        });
        let source =
            std::env::temp_dir().join(format!("mikomai-ftp-upload-{}", uuid::Uuid::new_v4()));
        std::fs::write(&source, b"ftp loopback bytes").unwrap();
        let mut req = request(
            TransferProtocol::Ftp,
            TransferDirection::Upload,
            "127.0.0.1".into(),
            control_addr.port(),
            source.display().to_string(),
            None,
        );
        req.username = Some("test-user".into());
        req.password = Some("never-in-result".into());
        let result = execute_file_transfer(req).await.unwrap();
        let uploaded = server.await.unwrap();
        assert_eq!(uploaded, b"ftp loopback bytes");
        assert_eq!(result.bytes_transferred, uploaded.len());
        assert!(!result.output.contains("test-user"));
        assert!(!result.output.contains("never-in-result"));
        std::fs::remove_file(&source).unwrap();
    }

    #[tokio::test]
    async fn ftp_download_overwrites_regular_destination_with_binary_payload() {
        use tokio::net::TcpListener;
        let control_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let control_addr = control_listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (stream, _) = control_listener.accept().await.unwrap();
            let mut control = BufReader::new(stream);
            control
                .get_mut()
                .write_all(b"220 local test FTP\r\n")
                .await
                .unwrap();
            let mut passive: Option<TcpListener> = None;
            let mut line = String::new();
            loop {
                line.clear();
                if control.read_line(&mut line).await.unwrap() == 0 {
                    break;
                }
                if line.starts_with("USER ") {
                    control
                        .get_mut()
                        .write_all(b"230 logged in\r\n")
                        .await
                        .unwrap();
                } else if line.starts_with("TYPE I") {
                    control
                        .get_mut()
                        .write_all(b"200 binary\r\n")
                        .await
                        .unwrap();
                } else if line.starts_with("EPSV") {
                    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
                    let port = listener.local_addr().unwrap().port();
                    passive = Some(listener);
                    control
                        .get_mut()
                        .write_all(
                            format!("229 Entering Extended Passive Mode (|||{port}|)\r\n")
                                .as_bytes(),
                        )
                        .await
                        .unwrap();
                } else if line.starts_with("RETR test.bin") {
                    control
                        .get_mut()
                        .write_all(b"150 opening data\r\n")
                        .await
                        .unwrap();
                    let (mut data, _) = passive.take().unwrap().accept().await.unwrap();
                    data.write_all(&[0, 1, 255, 10, 13, 0]).await.unwrap();
                    data.shutdown().await.unwrap();
                    control
                        .get_mut()
                        .write_all(b"226 transfer complete\r\n")
                        .await
                        .unwrap();
                    break;
                } else {
                    panic!("unexpected FTP command: {line:?}");
                }
            }
        });
        let destination =
            std::env::temp_dir().join(format!("mikomai-ftp-download-{}", uuid::Uuid::new_v4()));
        std::fs::write(&destination, b"old contents").unwrap();
        let mut req = request(
            TransferProtocol::Ftp,
            TransferDirection::Download,
            "127.0.0.1".into(),
            control_addr.port(),
            destination.display().to_string(),
            None,
        );
        req.username = Some("download-user".into());
        req.password = Some("download-secret".into());
        let debug = format!("{req:?}");
        assert!(!debug.contains("download-user"));
        assert!(!debug.contains("download-secret"));
        let result = execute_file_transfer(req).await.unwrap();
        server.await.unwrap();
        assert_eq!(std::fs::read(&destination).unwrap(), [0, 1, 255, 10, 13, 0]);
        assert_eq!(result.bytes_transferred, 6);
        assert!(!result.output.contains("download-user"));
        assert!(!result.output.contains("download-secret"));
        std::fs::remove_file(&destination).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn download_destination_symlink_is_rejected() {
        let root =
            std::env::temp_dir().join(format!("mikomai-transfer-path-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let victim = root.join("victim.bin");
        std::fs::write(&victim, b"keep me").unwrap();
        let link = root.join("approved.bin");
        std::os::unix::fs::symlink(&victim, &link).unwrap();
        assert!(validate_local_path(link.to_str().unwrap(), TransferDirection::Download).is_err());
        assert!(save_download(link.to_str().unwrap(), b"replace me").is_err());
        assert_eq!(std::fs::read(&victim).unwrap(), b"keep me");
        std::fs::remove_file(link).unwrap();
        std::fs::remove_file(victim).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn transfer_validation_blocks_remote_traversal_credentials_for_tftp_and_large_timeouts() {
        let mut req = request(
            TransferProtocol::Tftp,
            TransferDirection::Upload,
            "localhost".into(),
            69,
            "/does/not/need/to/exist".into(),
            Some(vec![]),
        );
        req.remote_path = "../startup-config".into();
        assert!(validate_transfer_request(&req).is_err());
        req.remote_path = "startup-config".into();
        req.username = Some("unexpected".into());
        assert!(validate_transfer_request(&req).is_err());
        req.username = None;
        req.mode = Some("unsupported".into());
        assert!(validate_transfer_request(&req).is_err());
        req.mode = None;
        req.timeout_secs = 121;
        assert!(validate_transfer_request(&req).is_err());
    }
