# Changelog

All minor versions (`v0.1.0` through `v0.100.0`) follow strict GitFlow (`feature/*` -> `develop` -> `release/v*` -> `main` + annotated tag -> back-merge `develop`).

## [v0.112.3] - 2026-12-18
- Close 8 SVG upload sanitizer bypass vectors (XML namespace-prefixed `<s:script>`/`<s:foreignObject>`, numeric/named character entity `&#106;avascript:`, quote-adjacent `onload=`, nested `data:image/svg+xml`, `<!DOCTYPE`/`<!ENTITY`, and CSS `@import`)
- Support atomic partial updates on `POST /api/v1/workspace/profile` (`patch_profile`) and update `#ws-profile-save-btn` to send only edited fields (`shop_name`, `hotline`), preventing multi-tab stale-cache overwrites and automatically syncing the old shop name inside preserved preset greetings when renamed
- Serve WebVTT captions with `text/vtt` MIME type in `deploy/nginx/agentmesh-subdomain.conf`

## [v0.112.2] - 2026-12-18
- Harden SVG upload sanitizer (block event handlers, `<animate>`, `<foreignObject>`, `href="javascript:"`) and add `Content-Security-Policy: sandbox` + `X-Content-Type-Options: nosniff` on `/uploads/:file_id`
- Enforce order quantity bounds (`1..=999`), show `N ×` quantity badge in Owner Inbox, escape HTML attribute quotes, and preserve existing `tagline`/`greeting`/`accent_color` when saving Shop Name & Hotline
- Fix context-aware & empty-catalog-safe `/chat` chips, non-blocking `#chat-notice` inline errors, persisted `active_preset`, Engineer mode reload default view, clean HITL `[REDACTED_PHONE]` truncation, Landing video SVG fallback + KPI/widget clearance, English docs + Guide Widget tab sync, and Dark Mode contrast + toast cap (`fix/full-qa-security-ux-hardening`)

## [v0.112.1] - 2026-12-18
- Fix XML escaping (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&apos;`) inside `svg_card(...)` so `size-chart.svg`, `cafe-menu.svg`, and `spa-guide.svg` render cleanly across Workspace, Omnichannel simulators, and `/chat` (`fix/svg-xml-escaping`)

## [v0.112.0] - 2026-12-18
- Add visual consultation & rich-media image support across Product Catalog, Knowledge Base/Size Charts, PNG/JPG/WEBP/SVG image uploads, Customer Chat Lightbox + customer photo upload, and Zalo/Messenger/Telegram image delivery, plus auto-redirect from /agentmesh to https://agentmesh.geometal.store on SSL activation (`feature/visual-media-consultation-and-subdomain-redirect`)

## [v0.111.1] - 2026-12-18
- Polish mobile topbar switcher fit (390px), single-line video chrome bar, live green dot preservation on i18n, and single-row hero CTAs (`feature/ui-visual-audit-polish-v111-1`)

## [v0.111.0] - 2026-12-18
- Redesign UI/UX across Landing, Control Plane, Boutique Customer Chat, Docs & Widget (`Space Grotesk` + `Plus Jakarta Sans` + `JetBrains Mono`, aurora mesh Daylight & Obsidian themes, fix badge stretching & top-right toast placement, single-row branded channel tabs) and add dedicated subdomain Nginx blueprint `agentmesh.geometal.store` (`feature/dedicated-subdomain-and-expert-ui-redesign`)

## [v0.110.0] - 2026-12-18
- Add native Telegram Bot (@BotFather auto-setWebhook + sendMessage) and Facebook Messenger (Meta Graph v21.0 verify + X-Hub-Signature-256 + Send API) alongside Zalo OA (`feature/omnichannel-telegram-facebook-messenger-zalo-hub`)

## [v0.109.0] - 2026-12-18
- Add Zalo Personal + Zalo OA Webhook v3 simulator/connector and 1-click installable WordPress Plugin (.zip) generator (`feature/zalo-oa-webhook-and-wordpress-plugin-zip`)

## [v0.108.0] - 2026-12-18
- Overhaul UI/UX/use-cases: Dual-mode Role Switcher, White-label /chat with inline ordering, Owner Inbox & Chat Logs, Precision Vietnamese search, Humanized HITL, and inline delete controls (`feature/critique-overhaul-white-label-inbox-precision-and-modes`)

## [v0.107.1] - 2026-12-18
- Fix embed tab [hidden] visibility, toast position above guide widget, and embedded chat bubble fit (`feature/fix-embed-tab-hidden-toast-and-widget-fit`)

## [v0.107.0] - 2026-12-18
- Add 3-click setup wizard, embeddable floating widget.js, Zalo/QR destination picker, and interactive Guide Chatbot (`feature/three-click-embed-wizard-widget-and-guide-bot`)

## [v0.106.0] - 2026-12-18
- Add Vietnamese Workspace CSV/FAQ persistence, /chat embeddable customer widget, dynamic SSRF-guarded REST-to-MCP studio, and BYOK LLM gateway (`feature/real-workspace-csv-chat-and-dynamic-mcp`)

## [v0.105.0] - 2026-12-18
- Switch default theme to bright Daylight across Landing/App/Docs and rewrite UI copy & navigation for Business Units and Business Owners (`feature/bright-human-bu-bo-design`)

## [v0.104.1] - 2026-12-18
- Remove underlines on link buttons, refine mobile topbar CTA sizing, and show exact 67s video duration (`feature/landing-button-polish`)

## [v0.104.0] - 2026-12-18
- Add dedicated Product Landing Page (/), Step-by-Step Docs Portal (/docs), /app Control Plane route, Vietnamese/English guides, and Nginx video media proxy (`feature/landing-page-docs-and-video`)

## [v0.103.0] - 2026-12-18
- Add plain-language VI/EN onboarding hero, 3 guided 1-click scenarios, in-place results, and plain nav labels (`feature/first-time-user-onboarding-vi-en`)

## [v0.102.0] - 2026-12-18
- Fix 9 real-user QA issues across MCP playground, light-mode contrast, live WS voice streaming, feature toggles, A2A eval keywords, and installer guards (`feature/real-user-ux-polish-and-ws`)

## [v0.101.2] - 2026-12-18
- Build Linux release binary on ubuntu-22.04 for broad GLIBC compatibility and add --version CLI flag (`feature/ubuntu22-glibc-and-cli-version`)

## [v0.101.1] - 2026-12-18
- Copy scripts directory into Docker builder image so embedded installers compile cleanly in CI (`feature/docker-copy-scripts`)

## [v0.101.0] - 2026-12-18
- Add /agentmesh subpath support, Install Local dialog & endpoints, --open flag, and VPS deploy templates (`feature/subpath-hosting-and-local-installer`)

## [v0.100.0] - 2026-12-18
- Cut 100th GitFlow minor release v0.100.0 GA for Pure-Rust Enterprise AI Fabric (`feature/release-v0-100-0-ga`)

## [v0.99.0] - 2026-12-18
- Publish flagship README with UI gallery, measured benchmarks, and Quickstart (`feature/flagship-readme-polish`)

## [v0.98.0] - 2026-12-18
- Verify rustfmt, clippy, 8 test suites, SDK examples, and zero-NDA scan (`feature/full-stack-e2e-verification`)

## [v0.97.0] - 2026-12-18
- Add CTO architecture, 50-feature matrix, MCP chatbot, SDK, and GitFlow docs (`feature/cto-architecture-docs`)

## [v0.96.0] - 2026-12-18
- Add multi-OS Rust CI (fmt, clippy, test, examples, docker) and binary release workflows (`feature/github-actions-rust-ci`)

## [v0.95.0] - 2026-12-18
- Add live release throughput and latency benchmarks (10,659 A2A/s, 42,449 MCP/s) (`feature/rust-benchmark-suite`)

## [v0.94.0] - 2026-12-18
- Add visually verified 1440px Desktop & 390px Mobile UI screenshots (`feature/ui-visual-screenshot-audit`)

## [v0.93.0] - 2026-12-18
- Expand UI accessibility and responsive CSS assertions in ui_tests (`feature/ui-responsive-theme-polish`)

## [v0.92.0] - 2026-12-18
- Enhance native dialog Command Palette with keyboard shortcut guidance (`feature/ui-command-palette-shortcuts`)

## [v0.91.0] - 2026-12-18
- Harden DOM guards across A2A and Code SDK panel rendering (`feature/ui-code-sdk-panel`)

## [v0.90.0] - 2026-12-18
- Add accessible focus-visible outlines across controls and audit table (`feature/ui-governance-audit-ledger`)

## [v0.89.0] - 2026-12-18
- Add live readout announcements to Full-Duplex Voice AI Studio (`feature/ui-voice-ai-studio`)

## [v0.88.0] - 2026-12-18
- Polish Enterprise Adapter Hub interactive CRM and RAG search input (`feature/ui-enterprise-adapter-hub`)

## [v0.87.0] - 2026-12-18
- Reset MCP config copy button feedback automatically after copy (`feature/ui-mcp-chatbot-center`)

## [v0.86.0] - 2026-12-18
- Add accessible live region updates for Linear-style HITL Triage Inbox (`feature/ui-linear-hitl-triage`)

## [v0.85.0] - 2026-12-18
- Add polite aria-live status announcements to Temporal Workflow DAG list (`feature/ui-temporal-workflow-dag`)

## [v0.84.0] - 2026-12-18
- Add embedded UI & trace/OpenAPI HTTP verification suite (`feature/ui-langfuse-trace-waterfall`)

## [v0.83.0] - 2026-12-18
- Add interactive Control Plane JS runtime for all 8 enterprise views (`feature/ui-a2a-agent-studio`)

## [v0.82.0] - 2026-12-18
- Embed Control Plane HTML shell, A2A SVG topology, and asset routes (`feature/ui-executive-overview`)

## [v0.81.0] - 2026-12-18
- Add Obsidian/Daylight light-dark() CSS design system and 390px mobile layout (`feature/ui-design-system-shell`)

## [v0.80.0] - 2026-12-18
- Verify live HTTP, Rust SDK, MCP, Workflow, HITL, Voice & metrics E2E suite (`feature/sdk-cli-e2e-tests`)

## [v0.79.0] - 2026-12-18
- Add multi-stage Dockerfile, docker-compose, Prometheus, and OS installers (`feature/packaging-docker-installers`)

## [v0.78.0] - 2026-12-18
- Add Rust SDK embedded, HTTP client, custom adapter, and MCP chatbot examples (`feature/sdk-integration-examples`)

## [v0.77.0] - 2026-12-18
- Add packaged agentmesh CLI (serve, mcp-stdio, doctor, call, benchmark) (`feature/software-cli-commands`)

## [v0.76.0] - 2026-12-18
- Enable WS /ws/voice/{session_id} and WS /ws/events streaming (`feature/websocket-voice-and-events`)

## [v0.75.0] - 2026-12-18
- Verify Prometheus OpenMetrics /metrics endpoint and Cargo.lock (`feature/prometheus-metrics-endpoint`)

## [v0.74.0] - 2026-12-18
- Add Axum HTTP/REST/SSE router and OpenAPI 3.1 spec endpoint (`feature/axum-http-openapi-server`)

## [v0.73.0] - 2026-12-18
- Add MCP client calls and zero-hop EmbeddedAgentMesh Rust library mode (`feature/rust-sdk-mcp-and-embedded`)

## [v0.72.0] - 2026-12-18
- Add typed A2A, Durable Workflow, HITL, Voice, and Adapter SDK methods (`feature/rust-sdk-a2a-workflow-hitl`)

## [v0.71.0] - 2026-12-18
- Add AgentMeshClient, ClientConfig, health, and catalog SDK APIs (`feature/rust-sdk-client-core`)

## [v0.70.0] - 2026-12-18
- Verify full-duplex Voice VAD, Barge-In, and AgentMeshRuntime tests (`feature/voice-runtime-test-suite`)

## [v0.69.0] - 2026-12-18
- Add AgentMeshRuntime wiring all 50 enterprise features and demo seeder (`feature/unified-agentmesh-runtime`)

## [v0.68.0] - 2026-12-18
- Add call transcript archive, sentiment tagger, and warm transfer (`feature/voice-transcript-handoff`)

## [v0.67.0] - 2026-12-18
- Add typed WebSocket Voice protocol frame contracts (`feature/voice-ws-protocol-frames`)

## [v0.66.0] - 2026-12-18
- Add VAD -> STT -> A2A -> TTS chunks voice turn pipeline (`feature/voice-turn-pipeline`)

## [v0.65.0] - 2026-12-18
- Add pluggable STT/TTS traits and deterministic speech engine (`feature/voice-stt-tts-providers`)

## [v0.64.0] - 2026-12-18
- Add sub-frame Barge-In interruption and TTS cancellation controller (`feature/voice-barge-in-controller`)

## [v0.63.0] - 2026-12-18
- Add full-duplex Voice session state machine and RMS VAD (`feature/voice-session-fsm-vad`)

## [v0.62.0] - 2026-12-18
- Verify MCP 2025-03-26 conformance, 26 tools, RBAC, and Stdio loop (`feature/mcp-conformance-suite`)

## [v0.61.0] - 2026-12-18
- Add programmatic Stdio MCP session harness (`feature/mcp-stdio-harness`)

## [v0.60.0] - 2026-12-18
- Add dual Streamable HTTP and Stdio MCP server transports (`feature/mcp-dual-transports`)

## [v0.59.0] - 2026-12-18
- Add Claude Desktop, Cursor, Antigravity, and Windsurf MCP config generator (`feature/mcp-client-config-generator`)

## [v0.58.0] - 2026-12-18
- Add JSON-RPC 2.0 batch request dispatcher for MCP (`feature/mcp-batch-execution`)

## [v0.57.0] - 2026-12-18
- Add MCP resources/subscribe and unsubscribe tracker (`feature/mcp-resource-subscriptions`)

## [v0.56.0] - 2026-12-18
- Add live MCP chatbot intervention call log and replay inspector (`feature/mcp-intervention-inspector`)

## [v0.55.0] - 2026-12-18
- Add per-chatbot MCP RBAC scope profiles (`feature/mcp-chatbot-scope-guard`)

## [v0.54.0] - 2026-12-18
- Add 6 live MCP resources and 6 enterprise prompt templates (`feature/mcp-resources-prompts`)

## [v0.53.0] - 2026-12-18
- Add 14 MCP orchestration control and chatbot intervention tools (`feature/mcp-orchestration-control-tools`)

## [v0.52.0] - 2026-12-18
- Add 12 MCP enterprise data tools for CRM, ERP, RAG, SQL, and Helpdesk (`feature/mcp-enterprise-data-tools`)

## [v0.51.0] - 2026-12-18
- Add MCP 2025-03-26 JSON-RPC 2.0 handshake and schema types (`feature/mcp-jsonrpc-core`)

## [v0.50.0] - 2026-12-18
- Verify A2A v1.0, Durable DAG, HITL, Evals, and SSE tests (Features 33-45) (`feature/a2a-workflow-e2e-tests`)

## [v0.49.0] - 2026-12-18
- Add A2A JSON-RPC dispatcher and message/stream SSE generator (`feature/a2a-sse-streaming`)

## [v0.48.0] - 2026-12-18
- Add Langfuse-style nested trace waterfall span collector (`feature/nested-trace-waterfall`)

## [v0.47.0] - 2026-12-18
- Add multi-provider LLM router and cost/latency fallback chain (`feature/multi-provider-llm-router`)

## [v0.46.0] - 2026-12-18
- Add autonomous event-driven SLA and churn-save playbooks (`feature/autonomous-playbooks-engine`)

## [v0.45.0] - 2026-12-18
- Add automated agent evals for groundedness and PII safety (`feature/agent-evals-harness`)

## [v0.44.0] - 2026-12-18
- Add semver prompt template registry with variable interpolation (`feature/prompt-template-registry`)

## [v0.43.0] - 2026-12-18
- Add live operator steering and mid-flight workflow takeover (`feature/live-agent-steering`)

## [v0.42.0] - 2026-12-18
- Add Linear-style HITL triage and structured diff approval queue (`feature/hitl-triage-approval-queue`)

## [v0.41.0] - 2026-12-18
- Add Temporal-style durable DAG workflow checkpoints and resume (`feature/durable-dag-workflow-engine`)

## [v0.40.0] - 2026-12-18
- Add cycle-safe multi-agent delegation router and fan-out (`feature/multi-agent-delegation-router`)

## [v0.39.0] - 2026-12-18
- Add 5 specialist enterprise agents wired to adapters (`feature/specialist-agent-fleet`)

## [v0.38.0] - 2026-12-18
- Add idempotent messageId A2A TaskStore backed by WAL (`feature/a2a-idempotent-task-store`)

## [v0.37.0] - 2026-12-18
- Add A2A v1.0 AgentCard, Task, Message, and Artifact schemas (`feature/a2a-v1-protocol-core`)

## [v0.36.0] - 2026-12-18
- Verify enterprise adapter SDK and failure-injection suite (Features 20-32) (`feature/adapters-integration-tests`)

## [v0.35.0] - 2026-12-18
- Add per-adapter P50/P95/P99 latency histogram telemetry (`feature/adapter-latency-histograms`)

## [v0.34.0] - 2026-12-18
- Add adapter dry-run mutation preview and structured JSON diff (`feature/adapter-dryrun-diff`)

## [v0.33.0] - 2026-12-18
- Add tenant-scoped TTL response cache with hit-rate telemetry (`feature/semantic-response-cache`)

## [v0.32.0] - 2026-12-18
- Add business ROI, USD value, hours saved, and LLM spend engine (`feature/business-roi-attribution`)

## [v0.31.0] - 2026-12-18
- Add enterprise helpdesk ticketing and P0 escalation adapter (`feature/helpdesk-ticketing-adapter`)

## [v0.30.0] - 2026-12-18
- Add HMAC-signed Slack/Teams/Webhook outbound notifier (`feature/outbound-webhook-notifier`)

## [v0.29.0] - 2026-12-18
- Add read-only analytical SQL sandbox with mutation rejection (`feature/sql-readonly-sandbox`)

## [v0.28.0] - 2026-12-18
- Add SSRF-guarded OpenAPI REST connector with Circuit Breaker (`feature/openapi-http-connector`)

## [v0.27.0] - 2026-12-18
- Add Markdown document chunker and live RAG citation indexer (`feature/document-chunker-indexer`)

## [v0.26.0] - 2026-12-18
- Add ACL-isolated Hybrid Knowledge RAG (BM25 + trigram RRF) (`feature/hybrid-rag-engine`)

## [v0.25.0] - 2026-12-18
- Add ERP orders, inventory reservation, and SLA adapter (`feature/erp-order-fulfillment-adapter`)

## [v0.24.0] - 2026-12-18
- Add CRM Customer 360 enterprise adapter with PII redaction (`feature/crm-customer-360-adapter`)

## [v0.23.0] - 2026-12-18
- Add uniform EnterpriseAdapter async trait and AdapterRegistry (`feature/adapter-trait-sdk`)

## [v0.22.0] - 2026-12-18
- Verify governance, security, FinOps, and audit tests (Features 9-19) (`feature/governance-security-tests`)

## [v0.21.0] - 2026-12-18
- Add GDPR/SOC2 data residency and export sanitization gate (`feature/compliance-residency-gate`)

## [v0.20.0] - 2026-12-18
- Add scoped API key manager with SHA-256 hashing and revocation (`feature/scoped-api-key-auth`)

## [v0.19.0] - 2026-12-18
- Add HMAC-SHA256 webhook signer and replay verifier (`feature/hmac-webhook-security`)

## [v0.18.0] - 2026-12-18
- Add tamper-evident SHA-256 hash-chained audit ledger (`feature/hash-chained-audit-ledger`)

## [v0.17.0] - 2026-12-18
- Add FinOps token metering and tenant hard budget guard (`feature/finops-budget-guard`)

## [v0.16.0] - 2026-12-18
- Add exponential backoff retry policy and replayable DLQ (`feature/retry-dlq-engine`)

## [v0.15.0] - 2026-12-18
- Add three-state Closed/Open/HalfOpen circuit breaker (`feature/three-state-circuit-breaker`)

## [v0.14.0] - 2026-12-18
- Add per-tenant token-bucket adaptive rate limiter (`feature/adaptive-rate-limiter`)

## [v0.13.0] - 2026-12-18
- Add prompt injection and jailbreak heuristic firewall (`feature/prompt-injection-firewall`)

## [v0.12.0] - 2026-12-18
- Add bidirectional PII, Luhn PAN, JWT, and API secret redaction (`feature/bidirectional-pii-guardrail`)

## [v0.11.0] - 2026-12-18
- Add RBAC + ABAC policy engine with wildcard scopes (`feature/rbac-abac-policy-engine`)

## [v0.10.0] - 2026-12-18
- Verify Core Kernel integration test suite (Features 1-8) (`feature/kernel-integration-suite`)

## [v0.9.0] - 2026-12-18
- Add health probe controller and graceful drain coordinator (`feature/health-graceful-shutdown`)

## [v0.8.0] - 2026-12-18
- Add dynamic 50-feature capability registry and live toggles (`feature/capability-plugin-registry`)

## [v0.7.0] - 2026-12-18
- Add W3C traceparent correlation and monotonic ID generator (`feature/w3c-trace-correlation`)

## [v0.6.0] - 2026-12-18
- Add tokio broadcast event bus and replay ring buffer (`feature/distributed-event-bus`)

## [v0.5.0] - 2026-12-18
- Add AES-256-GCM encrypted credential vault (`feature/aes-gcm-secret-vault`)

## [v0.4.0] - 2026-12-18
- Add layered ENV/JSON runtime configuration and reload manager (`feature/layered-config-loader`)

## [v0.3.0] - 2026-12-18
- Add append-only JSONL WAL and atomic snapshot persistence (`feature/durable-wal-persistence`)

## [v0.2.0] - 2026-12-18
- Add multi-tenant context, workspace scoping, and tier quotas (`feature/multi-tenant-context`)

## [v0.1.0] - 2026-12-18
- Initialize Rust 3-crate Cargo workspace and GitFlow pipeline (`feature/workspace-bootstrap`)
