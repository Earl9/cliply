use super::*;
use base64::{engine::general_purpose::STANDARD, Engine as _};
use std::io::Cursor;

fn fixture() -> (serde_json::Value, Vec<u8>) {
    let fixture: serde_json::Value =
        serde_json::from_str(include_str!("signed-fixture.json")).unwrap();
    let bytes = STANDARD
        .decode(fixture["payloadBase64"].as_str().unwrap())
        .unwrap();
    (fixture, bytes)
}

fn integrity(bytes: &[u8]) -> InstallerIntegrity {
    let (fixture, _) = fixture();
    InstallerIntegrity {
        sha256: format!("{:x}", Sha256::digest(bytes)),
        publisher: PublisherSignature::parse(
            fixture["publicKey"].as_str().unwrap(),
            fixture["signature"].as_str().unwrap(),
        )
        .unwrap(),
    }
}

#[test]
fn publisher_signature_accepts_signed_bytes_and_rejects_tampering() {
    let (_, bytes) = fixture();
    let proof = integrity(&bytes);
    proof.publisher.verify(&mut Cursor::new(&bytes)).unwrap();
    let mut altered = bytes.clone();
    altered[0] ^= 1;
    assert!(proof.publisher.verify(&mut Cursor::new(altered)).is_err());
    assert!(proof
        .publisher
        .verify(&mut Cursor::new(&bytes[..bytes.len() - 1]))
        .is_err());
}

#[test]
fn missing_invalid_wrong_key_and_production_mismatch_signatures_fail_closed() {
    let (fixture, bytes) = fixture();
    let key = fixture["publicKey"].as_str().unwrap();
    let signature = fixture["signature"].as_str().unwrap();
    for invalid in ["", "  ", "not-base64", "Zm9v"] {
        assert!(PublisherSignature::parse(key, invalid).is_err());
    }
    assert!(
        PublisherSignature::parse(fixture["otherPublicKey"].as_str().unwrap(), signature).is_err()
    );
    assert!(PublisherSignature::trusted(signature).is_err());
    let mut text = String::from_utf8(STANDARD.decode(signature).unwrap()).unwrap();
    let index =
        text.find("trusted comment: timestamp:").unwrap() + "trusted comment: timestamp:".len();
    text.replace_range(index..index + 1, "9");
    let modified = PublisherSignature::parse(key, &STANDARD.encode(text)).unwrap();
    assert!(modified.verify(&mut Cursor::new(bytes)).is_err());
}

#[cfg(windows)]
mod windows {
    use super::*;

    struct Sandbox(PathBuf);
    impl Sandbox {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "cliply-update-test-{} 中文 %literal% & ! ' [x]",
                uuid::Uuid::new_v4()
            ));
            fs::create_dir(&path).unwrap();
            Self(path.canonicalize().unwrap())
        }
    }
    impl Drop for Sandbox {
        fn drop(&mut self) {
            // Test-created UUID tree only; sessions/processes are dropped first.
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn receive(session: &DownloadSession, root: &Path, bytes: &[u8]) -> ModernUpdateDownloadResult {
        session
            .receive(
                root,
                "synthetic-modern-installer.exe",
                integrity(bytes),
                Cursor::new(bytes),
                Some(bytes.len() as u64),
                |_| {},
            )
            .unwrap()
    }

    #[test]
    fn only_registered_verified_downloads_can_launch_once_without_elevation() {
        let root = Sandbox::new();
        let session = DownloadSession::default();
        let (_, bytes) = fixture();
        let unregistered = root.0.join("fake-modern-installer.exe");
        fs::write(&unregistered, &bytes).unwrap();
        assert!(session
            .launch_with(&unregistered, &[], |_, _| panic!("must not launch"))
            .is_err());
        let download = receive(&session, &root.0, &bytes);
        let path = Path::new(&download.path);
        session
            .launch_with(path, &["--synthetic-test".into()], |path, args| {
                // Actual CreateProcess, synthetic asInvoker program, never production runas.
                let status = std::process::Command::new(path).args(args).status()?;
                assert!(status.success());
                Ok(())
            })
            .unwrap();
        assert!(session
            .launch_with(path, &[], |_, _| panic!("one-shot token"))
            .is_err());
    }

    #[test]
    fn file_and_ancestor_replacement_are_denied_until_creation_and_after_failure() {
        let root = Sandbox::new();
        let session = DownloadSession::default();
        let (_, bytes) = fixture();
        let download = receive(&session, &root.0, &bytes);
        let path = Path::new(&download.path);
        let assert_locked =
            || {
                std::thread::scope(|scope| {
                    scope.spawn(|| {
                    assert!(OpenOptions::new().write(true).open(path).is_err());
                    assert!(fs::rename(path, path.with_extension("replaced")).is_err());
                    let parent = path.parent().unwrap();
                    assert!(fs::rename(parent, parent.with_extension("replaced")).is_err());
                    assert!(fs::rename(&root.0, root.0.with_extension("replaced")).is_err());
                }).join().unwrap();
                });
            };
        assert_locked();
        assert!(session
            .launch_with(path, &[], |_, _| {
                assert_locked();
                Err(std::io::Error::other("synthetic launch failure"))
            })
            .is_err());
        assert_locked();
        session
            .launch_with(path, &[], |_, _| {
                assert_locked();
                Ok(())
            })
            .unwrap();
        assert!(OpenOptions::new().write(true).open(path).is_ok());
    }

    #[test]
    fn download_size_hash_and_signature_failure_never_registers_files() {
        let root = Sandbox::new();
        let session = DownloadSession::default();
        let (_, bytes) = fixture();
        for failure in 0..3 {
            let mut input = bytes.clone();
            let mut proof = integrity(&bytes);
            let mut size = Some(bytes.len() as u64);
            match failure {
                0 => size = Some(bytes.len() as u64 + 1),
                1 => input[0] ^= 1,
                _ => {
                    input[0] ^= 1;
                    proof.sha256 = format!("{:x}", Sha256::digest(&input));
                }
            }
            assert!(session
                .receive(
                    &root.0,
                    "bad-modern-installer.exe",
                    proof,
                    Cursor::new(input),
                    size,
                    |_| {}
                )
                .is_err());
            assert!(session.verified.lock().unwrap().is_empty());
            assert_eq!(fs::read_dir(&root.0).unwrap().count(), 0);
        }
    }

    #[test]
    fn launch_rechecks_content_and_revokes_tampered_registration() {
        let root = Sandbox::new();
        let session = DownloadSession::default();
        let (_, bytes) = fixture();
        let download = receive(&session, &root.0, &bytes);
        let path = PathBuf::from(&download.path);
        // Fault injection: bypass OS locks in the test, not a production entry point.
        let mut record = session.verified.lock().unwrap().remove(&path).unwrap();
        drop(record.file);
        fs::write(&path, b"tampered").unwrap();
        record.file = open_locked_installer(&path).unwrap();
        session
            .verified
            .lock()
            .unwrap()
            .insert(path.clone(), record);
        assert!(session
            .launch_with(&path, &[], |_, _| panic!("tampered bytes"))
            .is_err());
        assert!(session.verified.lock().unwrap().is_empty());
    }
}
