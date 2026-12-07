# Privacy And Logs

This document describes privacy expectations for logs and diagnostics.

## Rule Of Thumb

Logs should help debug Cliply behavior without exposing user clipboard content
or secrets.

## Provider Credential Storage And Migration

On Windows, active and cached WebDAV/FTP login passwords are protected with
current-user DPAPI in a versioned record (`credentialVersion: 1`). Plain passwords
are never written as a fallback. Reading or saving provider settings migrates all
legacy active/cached password records together in one SQLite transaction. A
protection, decryption, read or write error retains the previous logical records
and returns a generic error without credential values. Frontend provider status
continues to contain blank password fields, never protected blobs.

Leaving the login password blank reuses it only for the same normalized connection
identity: provider/protocol, server, effective port, exact username and TLS mode.
Changing identity requires a new password; unrelated active/cache credentials are
not borrowed. Changing only a remote folder does not change login identity.

DPAPI records are bound to the Windows account/profile; copying the database to
another account does not make those credentials portable. Migration guarantees
apply to **logical database records**, not historical backups, WAL files or disk
remnants. The regression suite uses synthetic databases and test passwords only;
do not run ad-hoc migration or cleanup against real user databases.

## Allowed In Logs

- Command names
- Item IDs
- Provider type
- Sync counts
- Snapshot counts
- Boolean state such as `enabled=true`
- Sanitized error categories
- Local operational paths when needed for diagnostics

## Not Allowed In Logs

- Clipboard body text
- Link or code body text copied by the user
- Image binary data
- Base64 image payloads
- Sync passwords
- Provider passwords
- Authorization headers
- Bearer tokens
- Access tokens
- Refresh tokens
- Private keys
- Encrypted payload fields
- Raw sync package payloads

## Redaction Markers

Log sanitization should redact messages containing markers such as:

- `password`
- `passwd`
- `authorization`
- `bearer`
- `private key`
- `private_key`
- `secret`
- `access_token`
- `refresh_token`
- `data_text`
- `preview_text`
- `normalized_text`
- `payload_json`
- `encrypted_payload`

Large secret-like tokens should be replaced with a redaction placeholder.

## Diagnostics

Diagnostics may include:

- App version
- Data directory
- Log directory
- Database path
- Database size
- History count
- Last synced time
- Sync status
- Sanitized recent error
- Sanitized last sync error

Diagnostics must not include clipboard body text, passwords, tokens,
Authorization headers, private keys, or raw payloads.

## Manual Log Scan

After release candidate manual testing, scan logs for:

```text
password
passwd
Authorization
Bearer
access_token
refresh_token
private key
secret
data_text
preview_text
normalized_text
payload_json
encrypted_payload
large base64-like tokens
```

Expected result: zero sensitive hits.
