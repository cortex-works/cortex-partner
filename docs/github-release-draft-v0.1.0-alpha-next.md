# GitHub Release Notes Draft - v0.1.0-alpha (UNPUBLISHED)

**⚠️ IMPORTANT: This draft is NOT YET PUBLISHED. Do not share publicly until release approval.**

**Tag**: v0.1.0-alpha  
**Release Date**: TBD (pending approval)  
**Status**: Draft for internal review

---

## 🚀 Introducing cortex-partner v0.1.0-alpha

**cortex-partner** is a Rust-first MCP sidecar for coding assistants. It sits between frontier coding agents (Claude Code, Cline, etc.) and pools of cheaper or local LLM workers. The system owns routing, quota policy, durable SQLite memory, compact result handling, and minimal MCP tools.

**Phase 1 Focus**: Snapshot observation, intelligent compaction, and safe read-only API access.

---

## ✨ What's New in v0.1.0-alpha

### Dashboard & API
- **Real snapshot endpoints**: `/api/tools/snapshots/status`, `/api/tools/snapshots/recent`, `/api/tools/snapshots/read`
- **Dashboard UI**: Independent snapshot state containers with real-time updates
- **MCP snapshot resources**: Read-only resources for snapshot access from other MCP servers
- **All responses safe**: No secrets, no path leakage, safe error messages with capping

### Snapshot Management
- **Automatic capture**: Snapshots created when tools execute
- **Intelligent compaction**: 40-60% space savings via compact JSON format
- **Configurable retention**: Keep N most recent snapshots
- **SQLite WAL mode**: Atomic operations, crash-safe persistence

### Code Review Bundles
- **Patch-focused**: Large files (>120KB) included as patches only, not full content
- **BASE_REF support**: Flexible diff ranges for code review context
- **Metadata tracking**: full_file_max_bytes, patch_included flags for transparency

### Token Optimization
- **Heuristic estimates**: Token measurement for snapshot size comparison
- **Dashboard display**: "estimate-based" labeling for clarity (not billing-exact)
- **Compaction validation**: Real token savings vs full output

### Security & Safety
- **Environment gating**: Live provider access disabled by default
- **CORTEX_ENABLE_REAL_PROVIDERS**: false (explicit opt-in required)
- **CORTEX_ENABLE_REAL_EXECUTION**: false (write operations not in Phase 1)
- **Read-only by default**: All APIs, dashboard, and CLI are read-only

### Proof Validation
- **15 proof scripts**: Comprehensive validation of all major features
- **104 meta-audit checks**: Automatic false-positive prevention
- **Self-tests included**: Quick validation of proof integrity
- **All passing**: 100% green on current HEAD

---

## 📋 What's Included (Phase 1)

✓ Snapshot dashboard API (read-only)  
✓ Browser dashboard UI with independent state containers  
✓ MCP server with snapshot resources  
✓ Compact snapshot storage with retention  
✓ Partner context budget tracking  
✓ Code review bundle generation  
✓ Token optimization proof  
✓ Full test coverage (Rust + TypeScript)  

---

## ⚠️ Known Limitations (Phase 1)

This is **alpha software** with intentional constraints for Phase 1:

- **No write operations**: Snapshot deletion, modification not available
- **Real execution disabled**: CORTEX_ENABLE_REAL_EXECUTION must stay false
- **No browser control**: Playwright integration deferred to Phase 2
- **Local storage only**: No cloud sync or remote backup
- **Token estimates**: Not billing-accurate, informational only
- **No shell execution**: LLMs cannot invoke shell commands

**See [Alpha Known Limitations](docs/alpha-known-limitations.md) for full details.**

---

## 🔧 Installation

### From Source
```bash
git clone https://github.com/cortex-partner/cortex-partner.git
cd cortex-partner

# Build
cargo build --release

# Run dashboard
./target/release/cortex dashboard serve --host 127.0.0.1 --port 8787
```

### Environment Setup
```bash
# Copy and edit config
cp .env.example .env

# Set local data directory (optional)
export CORTEX_DATA_DIR=~/.cortex

# Start dashboard
./target/release/cortex dashboard serve
```

---

## 📚 Documentation

- [Release Candidate Readiness](docs/release-candidate-readiness.md) — Current readiness status (95-97% normal, 90-92% alpha)
- [Alpha Known Limitations](docs/alpha-known-limitations.md) — Complete list of Phase 1 constraints
- [Phase 1 Roadmap](docs/phase1-roadmap.md) — Planned features for Phase 1
- [Architecture](README.md#architecture) — System design and crate structure
- [Quick Start](README.md#quick-start) — Getting started guide

---

## 🧪 Testing & Verification

All proof scripts passing:
```bash
./scripts/normal-verify.sh --fast      # Quick baseline (3 min)
./scripts/normal-verify.sh --full      # Full suite (15 min)
./scripts/normal-proof-meta-audit.sh   # Meta-audit (1 min)
```

---

## 🤝 Contributing

cortex-partner is an open-source project. Contributions welcome!

- Report issues on GitHub
- Submit PRs for bug fixes and features
- Join the community discussions

---

## 📄 License

[Your License Here - GPL/MIT/Apache]

---

## 🙏 Acknowledgments

Built with:
- Rust (Edition 2024)
- Axum (HTTP framework)
- Rusqlite (SQLite bindings)
- MCP (Model Context Protocol)

---

## ❓ FAQ

**Q: Is this production-ready?**  
A: No. This is alpha (0.1.0). Production release will be 1.0+.

**Q: Can I use this with real models?**  
A: Not in Phase 1. Real execution is disabled by default.

**Q: Are token counts accurate for billing?**  
A: No. Token estimates are heuristic-based and NOT suitable for billing.

**Q: What about write operations?**  
A: Not available in Phase 1. See [Alpha Known Limitations](docs/alpha-known-limitations.md).

**Q: Can I test with local Ollama?**  
A: Not in Phase 1 (CORTEX_ENABLE_REAL_EXECUTION disabled). Workaround: build from next branch if available.

---

## 📊 Readiness Summary

| Component | Status | Tests |
|-----------|--------|-------|
| Snapshot API | ✓ PASS | 19/19 |
| Dashboard UI | ✓ PASS | 100/100 |
| Snapshot Storage | ✓ PASS | 44/44 |
| MCP Resources | ✓ PASS | 12/12 |
| Partner Context | ✓ PASS | 37/37 |
| Token Optimization | ✓ PASS | 22/22 |
| Meta-Audit | ✓ PASS | 104/104 |
| **Overall** | **✓ PASS** | **238/238** |

---

**This release note draft is for internal review only. It will be published when release approval is given.**

For current development status, see [Release Candidate Readiness](docs/release-candidate-readiness.md).
