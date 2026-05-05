# Phase 1.21 — Browser Dashboard MVP + Frontend Safety QC

## Status

Phase 1.21 is complete.
Phase 1.21-QC is complete.

This phase delivers a minimal browser dashboard UI served by the local dashboard server.

## Command

```bash
cortex dashboard serve --host 127.0.0.1 --port 8787
```

Then open:

```text
http://127.0.0.1:8787
```

## Runtime Shape

- Browser UI is served at `/`
- API remains under `/api/*`
- Static assets are served from `apps/web/dist` when present
- If `apps/web/dist` is missing, `/` returns fallback HTML with build guidance

## Browser MVP Sections

- Overview
- Config
- Providers
- CLI Engines
- Tools
- Cache
- Safety

## API Coverage in Browser Client

- `GET /api/status`
- `GET /api/config/status`
- `GET /api/providers`
- `GET /api/cli-engines`
- `GET /api/cli-engines/validations`
- `GET /api/tools`
- `GET /api/cache/status`
- `POST /api/config/validate`
- `POST /api/cache/refresh`

## Safety Defaults

- no provider completion execution by default
- no CLI prompt execution by default
- no secret values displayed
- localhost default remains enforced unless `--allow-lan` is explicitly used
- desktop/Tauri path remains frozen as experimental

## Frontend Safety QC Outcomes

- Dynamic API values render through safe DOM text helpers.
- Dashboard rendering avoids dynamic `innerHTML` interpolation for API/user-provided values.
- Redaction and cap helpers are applied in render and API error paths.
- Frontend tests added via Vitest + jsdom for redaction, escaping, and render safety cases.
- Browser API client handles non-JSON errors, invalid JSON, and network failures with compact redacted messages.

## Web Smoke

Script:

```bash
./scripts/web-dashboard-smoke.sh
```

Behavior:

- skip by default unless `CORTEX_ENABLE_WEB_DASHBOARD_SMOKE=true`
- optional dependency installation only when `CORTEX_WEB_SMOKE_INSTALL=true`
- runs `npm run check` in `apps/web`
- verifies `/` HTML and `/api/status` JSON
- verifies no `SECRET_SHOULD_NOT_APPEAR` leakage
- enabled mode has been exercised in QC with install path:
	- `CORTEX_ENABLE_WEB_DASHBOARD_SMOKE=true CORTEX_WEB_SMOKE_INSTALL=true ./scripts/web-dashboard-smoke.sh`

## Next Phase

Phase 1.22 — Cache Layer MVP
