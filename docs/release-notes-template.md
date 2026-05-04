# Desktop Release Notes Template

## Version

- Release version: `<vX.Y.Z>`
- Release date (UTC): `<YYYY-MM-DD>`
- Commit SHA: `<sha>`

## Platform Artifacts

| Platform | Artifact | Path | Size |
|---|---|---|---|
| macos-arm64 | `<name>` | `<path>` | `<size>` |
| macos-x64 | `<name>` | `<path>` | `<size>` |
| linux-x64 | `<name>` | `<path>` | `<size>` |
| windows-x64 | `<name>` | `<path>` | `<size>` |

## Checksums

Use local tooling only:

```bash
./scripts/checksum-artifacts.sh <artifact-dir>
cat SHA256SUMS
```

Paste checksums:

```text
<sha256>  <artifact-path>
```

## Install Notes

- macOS: `<notes>`
- Linux: `<notes>`
- Windows: `<notes>`

## Safety Notes

- Setup wizard remains read-only.
- Provider completion execution is not enabled by default.
- CLI prompt execution is not enabled by default.
- No API key values are displayed in UI output.
- Signing/notarization are not required in default packaging smoke.

## Known Limitations

- Packaging is env-gated and manual by design.
- Signing and notarization are future work.
- Workflow dispatch is manual-only.

## Validation Commands

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all
./scripts/desktop-package-smoke.sh
./scripts/desktop-release-manifest.sh
./scripts/checksum-artifacts.sh <artifact-dir>
```

## No Secrets Reminder

- Do not include API keys, tokens, signing credentials, or any secret values in release notes.
- Use only redacted/safe metadata (artifact names, paths, sizes, hashes).
