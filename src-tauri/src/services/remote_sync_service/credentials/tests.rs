use super::*;
use std::cell::Cell;

const SECRET: &str = "synthetic-login-secret";

// Reversible test-only transform, deliberately not a production fallback.
#[derive(Default)]
struct FakeProtector {
    calls: Cell<usize>,
    fail_protect_at: Option<usize>,
    fail_unprotect: bool,
}
impl Protector for FakeProtector {
    fn protect(&self, value: &[u8]) -> Result<Vec<u8>, CliplyError> {
        let call = self.calls.get() + 1;
        self.calls.set(call);
        if self.fail_protect_at == Some(call) {
            return Err(CliplyError::Sync(SECRET.into()));
        }
        Ok(std::iter::once(0x5a)
            .chain(value.iter().map(|byte| byte ^ 0xa5))
            .collect())
    }
    fn unprotect(&self, value: &[u8]) -> Result<Vec<u8>, CliplyError> {
        if self.fail_unprotect || value.first() != Some(&0x5a) {
            return Err(CliplyError::Sync(SECRET.into()));
        }
        Ok(value[1..].iter().map(|byte| byte ^ 0xa5).collect())
    }
}

fn database() -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    connection.execute_batch(
        "CREATE TABLE sync_state (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at TEXT NOT NULL)",
    ).unwrap();
    connection
}

fn webdav(url: &str, username: &str, password: &str) -> SyncProviderConfig {
    SyncProviderConfig::Webdav {
        url: url.into(),
        username: username.into(),
        password: password.into(),
        remote_path: "sync".into(),
    }
}
fn ftp(host: &str, port: u16, username: &str, secure: bool, password: &str) -> SyncProviderConfig {
    SyncProviderConfig::Ftp {
        host: host.into(),
        port,
        username: username.into(),
        password: password.into(),
        secure,
        remote_path: "sync".into(),
    }
}
fn raw(connection: &Connection) -> Vec<(String, String)> {
    connection
        .prepare("SELECT key, value FROM sync_state ORDER BY key")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}
fn seed(connection: &Connection, key: &str, config: &SyncProviderConfig) {
    set_sync_state_value(connection, key, &serde_json::to_string(config).unwrap()).unwrap();
}
fn seed_legacy(connection: &Connection) {
    let dav = webdav("https://example.test", "user", SECRET);
    seed(connection, CONFIG_KEY, &dav);
    seed(connection, WEBDAV_CONFIG_KEY, &dav);
    seed(
        connection,
        FTP_CONFIG_KEY,
        &ftp("example.test", 21, "user", true, SECRET),
    );
}

#[test]
fn same_normalized_identity_reuses_active_and_cached_passwords() {
    for cached in [false, true] {
        for (original, mut requested) in [
            (
                webdav("https://Example.TEST:443/a", "user", SECRET),
                webdav(" https://example.test/b/ ", "user", ""),
            ),
            (
                ftp(" Example.TEST ", 21, "user", true, SECRET),
                ftp("example.test", 21, "user", true, ""),
            ),
            (
                ftp("2001:0db8::1", 21, "user", true, SECRET),
                ftp("2001:db8::1", 21, "user", true, ""),
            ),
        ] {
            let connection = database();
            let protector = FakeProtector::default();
            save_with(&connection, original, &protector).unwrap();
            if cached {
                save_with(&connection, SyncProviderConfig::Disabled, &protector).unwrap();
            }
            match &mut requested {
                SyncProviderConfig::Webdav { remote_path, .. }
                | SyncProviderConfig::Ftp { remote_path, .. } => {
                    *remote_path = "other-folder".into()
                }
                _ => unreachable!(),
            }
            assert_eq!(
                password(&save_with(&connection, requested, &protector).unwrap()),
                Some(SECRET)
            );
        }
    }
}

#[test]
fn changed_identity_requires_password_for_active_and_cache() {
    let dav = webdav("https://example.test", "user", SECRET);
    let ftp_original = ftp("example.test", 21, "user", true, SECRET);
    let cases = [
        (dav.clone(), webdav("https://other.test", "user", "")),
        (dav.clone(), webdav("https://example.test:444", "user", "")),
        (dav.clone(), webdav("http://example.test", "user", "")),
        (dav.clone(), webdav("https://example.test", "User", "")),
        (dav.clone(), webdav("https://example.test", "user ", "")),
        (dav, ftp("example.test", 443, "user", true, "")),
        (
            ftp_original.clone(),
            ftp("other.test", 21, "user", true, ""),
        ),
        (
            ftp_original.clone(),
            ftp("example.test", 22, "user", true, ""),
        ),
        (
            ftp_original.clone(),
            ftp("example.test", 21, "other", true, ""),
        ),
        (
            ftp_original.clone(),
            ftp("example.test", 21, "user", false, ""),
        ),
        (ftp_original, webdav("https://example.test:21", "user", "")),
    ];
    for cached in [false, true] {
        for (original, requested) in &cases {
            let connection = database();
            let protector = FakeProtector::default();
            save_with(&connection, original.clone(), &protector).unwrap();
            if cached {
                save_with(&connection, SyncProviderConfig::Disabled, &protector).unwrap();
            }
            let before = raw(&connection);
            assert!(save_with(&connection, requested.clone(), &protector).is_err());
            assert_eq!(raw(&connection), before);
            let mut explicit = requested.clone();
            *password_mut(&mut explicit).unwrap() = "new-login-secret".into();
            assert_eq!(
                password(&save_with(&connection, explicit, &protector).unwrap()),
                Some("new-login-secret")
            );
        }
    }
}

#[test]
fn matching_cache_is_used_instead_of_unrelated_active_credentials() {
    let connection = database();
    let protector = FakeProtector::default();
    seed(
        &connection,
        CONFIG_KEY,
        &webdav("https://other.test", "user", "wrong-secret"),
    );
    seed(
        &connection,
        WEBDAV_CONFIG_KEY,
        &webdav("https://example.test", "user", SECRET),
    );
    let result = save_with(
        &connection,
        webdav("https://example.test", "user", ""),
        &protector,
    )
    .unwrap();
    assert_eq!(password(&result), Some(SECRET));
}

#[test]
fn all_legacy_records_migrate_atomically_and_reread_without_reencryption() {
    let connection = database();
    seed_legacy(&connection);
    let protector = FakeProtector::default();
    let loaded = load_all(&connection, &protector).unwrap();
    assert_eq!(loaded.len(), 3);
    assert!(loaded
        .iter()
        .all(|(_, config)| password(config) == Some(SECRET)));
    let protected = raw(&connection);
    assert!(protected
        .iter()
        .all(|(_, value)| !value.contains(SECRET) && value.contains("protectedPassword")));
    assert_eq!(load_all(&connection, &protector).unwrap(), loaded);
    assert_eq!(raw(&connection), protected);
    assert_eq!(protector.calls.get(), 3);
    for (_, config) in loaded {
        let wire = serde_json::to_string(&super::super::redact_provider_password(config)).unwrap();
        assert!(!wire.contains(SECRET));
        assert!(!wire.contains("protectedPassword"));
        assert!(wire.contains("\"password\":\"\""));
    }
}

#[test]
fn encryption_or_decryption_failure_never_loses_or_falls_back_to_plaintext() {
    let connection = database();
    seed_legacy(&connection);
    let before = raw(&connection);
    let failing = FakeProtector {
        fail_protect_at: Some(2),
        ..Default::default()
    };
    let error = load_all(&connection, &failing).unwrap_err().to_string();
    assert!(!error.contains(SECRET));
    assert_eq!(raw(&connection), before);
    let protector = FakeProtector::default();
    load_all(&connection, &protector).unwrap();
    let protected = raw(&connection);
    let failing = FakeProtector {
        fail_unprotect: true,
        ..Default::default()
    };
    assert!(!load_all(&connection, &failing)
        .unwrap_err()
        .to_string()
        .contains(SECRET));
    assert!(save_with(
        &connection,
        webdav("https://new.test", "user", "new-secret"),
        &failing
    )
    .is_err());
    assert_eq!(raw(&connection), protected);
    assert_eq!(load_all(&connection, &protector).unwrap().len(), 3);
}

#[test]
fn failed_migration_write_rolls_back_every_record() {
    let connection = database();
    seed_legacy(&connection);
    let before = raw(&connection);
    connection
        .execute_batch(&format!(
        "CREATE TRIGGER fail_migration BEFORE UPDATE ON sync_state WHEN NEW.key = '{FTP_CONFIG_KEY}'
         BEGIN SELECT RAISE(ABORT, '{SECRET}'); END;"
    ))
        .unwrap();
    assert!(!load_all(&connection, &FakeProtector::default())
        .unwrap_err()
        .to_string()
        .contains(SECRET));
    assert_eq!(raw(&connection), before);
}

#[test]
fn failed_cache_write_or_protection_rolls_back_active_config() {
    for fail_protection in [false, true] {
        let connection = database();
        let protector = FakeProtector::default();
        save_with(
            &connection,
            webdav("https://example.test", "user", SECRET),
            &protector,
        )
        .unwrap();
        let before = raw(&connection);
        if !fail_protection {
            connection.execute_batch(&format!(
                "CREATE TRIGGER fail_cache BEFORE UPDATE ON sync_state WHEN NEW.key = '{WEBDAV_CONFIG_KEY}'
                 BEGIN SELECT RAISE(ABORT, '{SECRET}'); END;"
            )).unwrap();
        }
        let failing = FakeProtector {
            fail_protect_at: fail_protection.then_some(1),
            ..Default::default()
        };
        assert!(!save_with(
            &connection,
            webdav("https://new.test", "user", "new-secret"),
            &failing
        )
        .unwrap_err()
        .to_string()
        .contains(SECRET));
        assert_eq!(raw(&connection), before);
    }
}

#[test]
fn malformed_records_and_read_failures_preserve_data_without_disclosing_values() {
    for corrupt in [
        format!("{{\"type\":\"{SECRET}\"}}"),
        format!("{{\"credentialVersion\":99,\"protectedPassword\":\"{SECRET}\"}}"),
        format!("{{\"config\":\"{SECRET}\"}}"),
    ] {
        let connection = database();
        seed_legacy(&connection);
        set_sync_state_value(&connection, FTP_CONFIG_KEY, &corrupt).unwrap();
        let before = raw(&connection);
        assert!(!load_all(&connection, &FakeProtector::default())
            .unwrap_err()
            .to_string()
            .contains(SECRET));
        assert_eq!(raw(&connection), before);
    }
    let connection = database();
    seed_legacy(&connection);
    let before = raw(&connection);
    connection
        .execute_batch("ALTER TABLE sync_state RENAME TO held_sync_state")
        .unwrap();
    assert!(load_all(&connection, &FakeProtector::default()).is_err());
    connection
        .execute_batch("ALTER TABLE held_sync_state RENAME TO sync_state")
        .unwrap();
    assert_eq!(raw(&connection), before);
}

#[test]
fn embedded_url_credentials_are_rejected_without_leaking_them() {
    let connection = database();
    let result = save_with(
        &connection,
        webdav(
            "https://user:synthetic-login-secret@example.test",
            "user",
            SECRET,
        ),
        &FakeProtector::default(),
    );
    assert!(!result.unwrap_err().to_string().contains(SECRET));
    assert!(raw(&connection).is_empty());
}

#[cfg(target_os = "windows")]
#[test]
fn actual_dpapi_roundtrip_protects_active_and_cached_configs() {
    let connection = database();
    seed_legacy(&connection);
    let loaded = load_all(&connection, &Dpapi).unwrap();
    assert!(raw(&connection)
        .iter()
        .all(|(_, value)| !value.contains(SECRET)));
    assert_eq!(load_all(&connection, &Dpapi).unwrap(), loaded);
    let result = save(&connection, webdav("https://example.test", "user", "")).unwrap();
    assert_eq!(password(&result), Some(SECRET));
}
