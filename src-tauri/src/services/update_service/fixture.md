# Signed synthetic updater fixture

`signed-fixture.json` contains **test-only public keys**, a Tauri CLI Minisign signature,
and base64 bytes of an inert .NET Framework `asInvoker` executable. No private keys
are committed; neither test key is trusted by the application.

Source compiled with Windows .NET Framework 4 `csc /target:exe`:

```csharp
public static class SyntheticUpdater {
    public static int Main(string[] args) {
        return args.Length == 1 && args[0] == "--synthetic-test" ? 0 : 42;
    }
}
```

The program has no file/network/installation behavior. Windows Rust tests decode
it into a unique temporary directory, verify its signature and SHA-256, and use
`Command` (not `runas`) to exercise process creation while file/directory locks are
held. Recreate with a new **nonproduction** `tauri signer generate --ci` key and
`tauri signer sign`; replace all public fixture fields together. Do not use release
secrets. Run filesystem tests with TEMP, TMP, APPDATA and LOCALAPPDATA redirected
to an isolated test tree.
