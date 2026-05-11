# Artifact Upload Audit: v0.1.0-alpha.3

Last updated: 2026-05-11

## Audited Files

| File | Size (bytes) | SHA-256 | Integrity |
|---|---:|---|---|
| `cortex-partner-v0.1.0-alpha.3-source.zip` | `849142` | `476883036ba8338c09594eebb7228d2fb43030c53e4b2633bb064e845835afbe` | `unzip -tq` passed |
| `cortex-partner-phase1.70-review-artifacts.zip` | `1460743` | `3fd5601fbcce18554472101e475e3ee6f0aad2ffbef8ec0b0ac23d1ceb9b1c10` | `unzip -tq` passed |
| `cortex-partner-code-review-04362ba.zip` | `20984` | `bb8e81140cfaf3b820a77bc366d8ece8c2b66ff39ae96470ad40591415062389` | `unzip -tq` passed |

## Cleanliness Findings

- No `__MACOSX`, `.DS_Store`, `.git/`, `node_modules/`, or `target/` paths were present in any audited zip.
- No real `.env` files were present in any audited zip.
- The source archive contains `.env.example`, which is expected and allowed.

## Expected Content Markers

### Source Archive

- Root files present: `Cargo.toml`, `README.md`, `RELEASE_NOTES.md`
- Workspace content present: `cortex-core/`, `cortex-cli/`, `cortex-mcp/`, `scripts/`
- Entry count: `308`

### Review Artifact Zip

- Screenshot manifest present: `artifacts/ui-overview/screenshot-manifest.json`
- Safe dogfood logs present:
  - `artifacts/logs/phase1.70-safe-dogfood.log`
  - `artifacts/logs/phase1.70-safe-dogfood.json`
- Release-readiness docs present:
  - `docs/release-candidate-report.md`
  - `docs/release-readiness-report.md`
- Entry count: `25`

### Release Code-Review Bundle

- Manifest present: `REVIEW_MANIFEST.md`
- Git-truth files present:
  - `git_truth/diff.patch`
  - `git_truth/changed_files.txt`
  - `git_truth/base_ref.txt`
  - `git_truth/head.txt`
- Changed-file payload present under `changed_files/`
- Entry count: `22`

## Bundle Reference Check

- Review bundle base ref: `5e12a531bee2c2ab0c4b47c14cfe65b2107d0123`
- Review bundle head ref: `04362ba553f18f1e6b0c092476ba85b55c554a4c`

## Conclusion

The three uploaded release assets were present locally at audit time, passed zip-integrity checks, contained the expected high-value contents, and showed no excluded-path contamination. The published alpha.3 asset set is internally consistent with the tagged release record.