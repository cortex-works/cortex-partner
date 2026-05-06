# Alpha Troubleshooting

## "db: not accessible" in doctor check

The database directory may not exist yet. Run:
```bash
mkdir -p ~/.local/share/cortex
cortex alpha doctor
```

## "config: failed to load" in doctor check

Ensure `CORTEX_CONFIG_PATH` points to a valid config file, or use the bundled default:
```bash
export CORTEX_CONFIG_PATH=config/default-providers.json
cortex alpha doctor
```

## Dashboard won't start

Check that port 8787 is not in use:
```bash
lsof -i :8787
```

If in use, use a different port:
```bash
cortex dashboard serve --port 9090
```

## Demo data not seeding

Run with debug output:
```bash
cortex alpha seed-demo-data
# Expected: seeded >= 3 on first run, seeded: 0 on subsequent runs (idempotent)
```

## Alpha report says mock-only

This is expected behavior.

- Real provider execution is intentionally not implemented.
- CLI prompt execution is intentionally not implemented.

## All tests failing after build

Run the full verification:
```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --all
cd apps/web && npm test
```

## "execution_mode is not mock_only"

This should never happen — if you see this in a test or API response, file a bug.
The alpha hardcodes `execution_mode: "mock_only"` everywhere.
