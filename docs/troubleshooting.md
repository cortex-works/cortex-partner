# Troubleshooting

## Dashboard shows "Loading..."

The web bundle might not be built. Run:
```bash
cd apps/web && npm install && npm run build
```

A fallback HTML page is served if the bundle is missing. API still works.

## Provider shows "Missing key"

Set the environment variable for that provider. Run:
```bash
source .env
cortex provider free-doctor
```

## Ollama not responding

Start Ollama:
```bash
ollama serve
```

Pull a model:
```bash
ollama pull qwen3.5:4b
```

## Port 8787 already in use

Use a different port:
```bash
cortex dashboard serve --port 8788
```

Or kill the existing process:
```bash
pkill -f "dashboard serve"
```

## "CORTEX_ENABLE_REAL_PROVIDERS must be set to true"

Real provider calls require explicit opt-in:
```bash
export CORTEX_ENABLE_REAL_PROVIDERS=true
export CORTEX_ENABLE_REAL_EXECUTION=true
```

## "Provider not found" in probe

Run `cortex config validate` to check config. Check that the provider exists in `config/default-providers.json`.

## Database errors

The data directory may be corrupted or permissions may be wrong:
```bash
# Reset data
rm -rf ~/.cortex/
```

Or use a different directory:
```bash
export CORTEX_DATA_DIR=/tmp/cortex-test
```

## Rate limited / quota exhausted

Free provider tiers have quotas. Use `cortex provider health` to check latest probe status. Try a different provider or wait.

## Getting help

- Run `cortex alpha guide` for the alpha user guide
- Run `cortex exec policy` for safety policy status
- Run `cortex provider health` for provider status
- Check `docs/` for more documentation
