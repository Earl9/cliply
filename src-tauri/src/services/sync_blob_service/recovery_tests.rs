use super::*;
use std::cell::Cell;

fn database_with_blobs(count: usize) -> Connection {
    let connection = super::tests::setup_image_blob_connection();
    for index in 0..count {
        connection
            .execute(
                "INSERT INTO sync_blobs (id, item_id, blob_type, remote_path, hash, created_at)
             VALUES (?1, 'synthetic', 'original', 'remote', 'hash', '2026-11-05')",
                [format!("blob-{index:04}")],
            )
            .unwrap();
    }
    connection
}

#[test]
fn failed_first_batch_does_not_starve_later_blobs_and_is_retried() {
    let connection = database_with_blobs(DOWNLOAD_SCAN_LIMIT + 5);
    let first = recover_missing_local_blobs(
        &connection,
        || Ok(()),
        |_| Err(CliplyError::Sync("synthetic provider failure".into())),
    )
    .unwrap();
    assert_eq!(first.failed, DOWNLOAD_SCAN_LIMIT);
    let mut next = Vec::new();
    let later = recover_missing_local_blobs(
        &connection,
        || Ok(()),
        |record| {
            next.push(record.id.clone());
            Ok(true)
        },
    )
    .unwrap();
    assert_eq!(later.downloaded, 5);
    assert_eq!(next.first().unwrap(), "blob-0200");
    let mut retried = Vec::new();
    let recovered = recover_missing_local_blobs(
        &connection,
        || Ok(()),
        |record| {
            retried.push(record.id.clone());
            Ok(true)
        },
    )
    .unwrap();
    assert_eq!(recovered.downloaded, DOWNLOAD_SCAN_LIMIT);
    assert_eq!(retried.first().unwrap(), "blob-0000");
}

#[test]
fn unavailable_first_batch_also_advances_and_wraps() {
    let connection = database_with_blobs(DOWNLOAD_SCAN_LIMIT + 1);
    assert_eq!(
        recover_missing_local_blobs(&connection, || Ok(()), |_| Ok(false))
            .unwrap()
            .unavailable,
        DOWNLOAD_SCAN_LIMIT
    );
    assert_eq!(
        recover_missing_local_blobs(&connection, || Ok(()), |_| Ok(true))
            .unwrap()
            .downloaded,
        1
    );
    assert_eq!(
        recover_missing_local_blobs(&connection, || Ok(()), |_| Ok(true))
            .unwrap()
            .downloaded,
        DOWNLOAD_SCAN_LIMIT
    );
}

#[test]
fn cancellation_and_deadline_stop_immediately_without_losing_cursor_progress() {
    for reason in ["cancelled", "deadline exceeded"] {
        let connection = database_with_blobs(DOWNLOAD_SCAN_LIMIT + 1);
        let stopped = Cell::new(false);
        let attempts = Cell::new(0);
        let result = recover_missing_local_blobs(
            &connection,
            || {
                if stopped.get() {
                    Err(CliplyError::Sync(reason.into()))
                } else {
                    Ok(())
                }
            },
            |_| {
                attempts.set(attempts.get() + 1);
                stopped.set(true);
                Err(CliplyError::Sync("simultaneous network failure".into()))
            },
        );
        assert!(result.unwrap_err().to_string().contains(reason));
        assert_eq!(attempts.get(), 1);
        let mut resumed = Vec::new();
        recover_missing_local_blobs(
            &connection,
            || Ok(()),
            |record| {
                resumed.push(record.id.clone());
                Ok(false)
            },
        )
        .unwrap();
        assert_eq!(resumed.first().unwrap(), "blob-0001");
        assert_eq!(resumed.len(), DOWNLOAD_SCAN_LIMIT);
        assert!(recover_missing_local_blobs(
            &connection,
            || Err(CliplyError::Sync(reason.into())),
            |_| panic!("must not attempt")
        )
        .is_err());
    }
}
