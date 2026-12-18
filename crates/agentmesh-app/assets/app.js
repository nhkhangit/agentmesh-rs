(function () {
  const esc = (s) =>
    String(s ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;');

  const md = (s) =>
    esc(s)
      .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
      .replace(/`([^`]+)`/g, '<code style="color:var(--cyan)">$1</code>');

  const BASE = window.location.pathname.startsWith('/agentmesh') ? '/agentmesh' : '';
  const apiGet = (p) => fetch(`${BASE}${p}`).then((r) => r.json());
  const apiPost = (p, body) =>
    fetch(`${BASE}${p}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body),
    }).then((r) => r.json());

  // Clone desktop nav items into mobile popover drawer
  const deskList = document.getElementById('desktop-nav-list');
  const mobList = document.getElementById('mobile-nav-list');
  if (deskList && mobList) {
    mobList.innerHTML = deskList.innerHTML;
  }

  function switchView(viewName) {
    document.querySelectorAll('.view').forEach((v) => v.classList.remove('active'));
    const target = document.getElementById(`view-${viewName}`);
    if (target) target.classList.add('active');
    document.querySelectorAll('.nav-item').forEach((btn) => {
      btn.classList.toggle('active', btn.dataset.view === viewName);
    });
    const drawer = document.getElementById('mobile-nav');
    if (drawer && drawer.matches(':popover-open')) drawer.hidePopover();
  }

  document.querySelectorAll('.nav-item').forEach((btn) => {
    btn.addEventListener('click', () => switchView(btn.dataset.view));
  });
  document.querySelectorAll('[data-jump]').forEach((btn) => {
    btn.addEventListener('click', () => switchView(btn.dataset.jump));
  });

  // Theme Toggle (Obsidian <-> Daylight)
  const themeBtn = document.getElementById('theme-toggle-btn');
  themeBtn.addEventListener('click', () => {
    const html = document.documentElement;
    html.dataset.theme = html.dataset.theme === 'dark' ? 'light' : 'dark';
  });

  // Command Palette (<dialog>)
  const cmdDialog = document.getElementById('cmd-palette');
  const cmdFilter = document.getElementById('cmd-filter');
  const cmdItems = document.getElementById('cmd-items');
  const commands = [
    { label: 'Overview Command Deck', view: 'overview' },
    { label: 'A2A v1.0 Multi-Agent Studio', view: 'a2a' },
    { label: 'Durable Workflow DAG & HITL Queue', view: 'workflows' },
    { label: 'Trace Waterfall Inspector', view: 'traces' },
    { label: 'MCP 2025-03-26 Chatbot Hub (26 Tools)', view: 'mcp' },
    { label: 'Enterprise Adapters (CRM/ERP/RAG/SQL)', view: 'adapters' },
    { label: 'Full-Duplex Voice AI Studio', view: 'voice' },
    { label: 'Governance Audit Chain & Rust SDK', view: 'governance' },
  ];

  function renderCmdList(q = '') {
    const ql = q.toLowerCase();
    cmdItems.innerHTML = commands
      .filter((c) => c.label.toLowerCase().includes(ql))
      .map((c) => `<button type="button" class="row-card nav-jump" data-v="${c.view}"><strong>${c.label}</strong></button>`)
      .join('');
    cmdItems.querySelectorAll('.nav-jump').forEach((b) => {
      b.addEventListener('click', () => {
        switchView(b.dataset.v);
        cmdDialog.close();
      });
    });
  }

  document.getElementById('open-cmd-btn').addEventListener('click', () => {
    renderCmdList();
    cmdDialog.showModal();
  });
  cmdFilter.addEventListener('input', () => renderCmdList(cmdFilter.value));

  document.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
      e.preventDefault();
      renderCmdList();
      cmdDialog.showModal();
    } else if (!e.ctrlKey && !e.metaKey && document.activeElement?.tagName !== 'INPUT' && document.activeElement?.tagName !== 'TEXTAREA') {
      const map = { '1': 'overview', '2': 'a2a', '3': 'workflows', '4': 'traces', '5': 'mcp', '6': 'adapters', '7': 'voice', '8': 'governance' };
      if (map[e.key]) switchView(map[e.key]);
    }
  });

  // MCP Config Modal
  const mcpDlg = document.getElementById('mcp-config-dialog');
  async function openMcpConfigModal() {
    const cfg = await apiGet('/api/v1/mcp/configs');
    document.getElementById('mcp-config-json').textContent = JSON.stringify(cfg, null, 2);
    mcpDlg.showModal();
  }
  document.getElementById('open-mcp-modal-btn').addEventListener('click', openMcpConfigModal);
  document.getElementById('mcp-modal-btn-2').addEventListener('click', openMcpConfigModal);
  const copyBtn = document.getElementById('copy-mcp-cfg-btn');
  copyBtn.addEventListener('click', () => {
    navigator.clipboard?.writeText(document.getElementById('mcp-config-json').textContent);
    copyBtn.textContent = 'Copied!';
    setTimeout(() => { copyBtn.textContent = 'Copy JSON'; }, 1800);
  });

  // Install Local Dialog
  const installDlg = document.getElementById('install-local-dialog');
  function openInstallModal() {
    const baseUrl = `${window.location.origin}${BASE}`;
    document.getElementById('install-ps-cmd').textContent = `irm ${baseUrl}/install.ps1 | iex`;
    document.getElementById('install-sh-cmd').textContent = `curl -fsSL ${baseUrl}/install.sh | sh`;
    const drawer = document.getElementById('mobile-nav');
    if (drawer && drawer.matches(':popover-open')) drawer.hidePopover();
    installDlg?.showModal();
  }
  document.getElementById('open-install-modal-btn')?.addEventListener('click', openInstallModal);
  document.getElementById('overview-install-btn')?.addEventListener('click', openInstallModal);
  document.getElementById('mobile-install-btn')?.addEventListener('click', openInstallModal);
  document.getElementById('copy-install-ps-btn')?.addEventListener('click', (e) => {
    navigator.clipboard?.writeText(document.getElementById('install-ps-cmd').textContent);
    e.currentTarget.textContent = 'Copied!';
    const btn = e.currentTarget;
    setTimeout(() => { btn.textContent = 'Copy PowerShell'; }, 1800);
  });
  document.getElementById('copy-install-sh-btn')?.addEventListener('click', (e) => {
    navigator.clipboard?.writeText(document.getElementById('install-sh-cmd').textContent);
    e.currentTarget.textContent = 'Copied!';
    const btn = e.currentTarget;
    setTimeout(() => { btn.textContent = 'Copy Bash'; }, 1800);
  });

  // State refreshers
  let allMcpTools = [];

  async function refreshAll() {
    const [health, roi, hitl, mcpInsp, audit, traces, wfs, tools, adapters, calls, feats] =
      await Promise.all([
        apiGet('/health'),
        apiGet('/api/v1/roi/summary'),
        apiGet('/api/v1/hitl'),
        apiGet('/api/v1/mcp/inspector'),
        apiGet('/api/v1/audit/recent'),
        apiGet('/api/v1/traces'),
        apiGet('/api/v1/workflows'),
        apiGet('/api/v1/mcp/tools'),
        apiGet('/api/v1/adapters'),
        apiGet('/api/v1/voice/calls'),
        apiGet('/api/v1/features'),
      ]);

    document.getElementById('status-pill-text').textContent = `${health.features_enabled}/50 Features · ${health.mcp_tools} MCP`;

    const roiPct = Number(roi.net_roi_percent || 0);
    const valUsd = Number(roi.total_value_usd || 0);
    const mult = roiPct / 100;
    document.getElementById('kpi-value').textContent = `$${valUsd.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
    document.getElementById('kpi-roi').textContent = roiPct >= 1000 ? `${Math.round(mult).toLocaleString('en-US')}x` : `${roiPct.toFixed(0)}%`;
    document.getElementById('kpi-hours').textContent = `${Number(roi.total_hours_saved || 0).toFixed(1)} h`;
    document.getElementById('kpi-cost').textContent = `$${Number(roi.total_llm_cost_usd || 0).toFixed(4)}`;

    // Overview HITL & MCP & Audit
    const hitlItems = hitl.items || [];
    document.getElementById('overview-hitl-list').innerHTML = hitlItems.slice(0, 3).map((i) =>
      `<div class="row-card"><div class="row-top"><strong>${esc(i.item_id)}</strong><span class="badge-chip badge-amber">${esc(i.state)}</span></div><div class="row-meta">${esc(i.title)}</div></div>`
    ).join('');

    const mcpCalls = mcpInsp.calls || [];
    document.getElementById('overview-mcp-list').innerHTML = (mcpCalls.slice(0, 3).map((c) =>
      `<div class="row-card"><div class="row-top"><code>${esc(c.tool_or_uri)}</code><span class="badge-chip">${esc(c.client_profile)} · ${c.duration_ms}ms</span></div><div class="row-meta">${esc(c.method)}</div></div>`
    ).join('')) || '<div class="row-meta">No external chatbot calls recorded yet.</div>';

    document.getElementById('overview-chain-badge').textContent = audit.chain_valid ? `SHA-256 Intact (${audit.total_entries})` : 'Tamper Detected';
    document.getElementById('overview-audit-list').innerHTML = (audit.events || []).slice(0, 3).map((e) =>
      `<div class="row-card"><div class="row-top"><strong>${esc(e.actor)}</strong><span class="badge-chip badge-green">${esc(e.outcome)}</span></div><div class="row-meta">${esc(e.action)} → ${esc(e.target)} · PII masked: ${e.pii_redactions}</div></div>`
    ).join('');

    // Latest hops on Overview
    const latestTask = (traces.tasks || [])[0];
    if (latestTask) {
      const hops = (latestTask.metadata && latestTask.metadata.delegationTrace) || [];
      document.getElementById('overview-latest-hops').innerHTML = hops.map((h) =>
        `<span class="badge-chip">${esc(h.toAgent)} (${h.latencyMs}ms · ${esc((h.mcpToolsUsed || []).join(', '))})</span>`
      ).join('');
    }

    // Workflows + HITL full view
    document.getElementById('wf-list-box').innerHTML = (wfs.runs || []).map((r) => `
      <div class="row-card">
        <div class="row-top"><strong>${esc(r.workflow_name)} (${esc(r.run_id)})</strong><span class="badge-chip">${esc(r.status)} · cp ${r.current_checkpoint}/4</span></div>
        <div class="chip-row">${(r.steps || []).map((s) => `<span class="badge-chip">${esc(s.id)}: ${esc(s.status)}</span>`).join('')}</div>
        ${r.status !== 'completed' ? `<div class="action-row"><button type="button" class="btn-primary wf-steer-btn" data-run="${esc(r.run_id)}">Inject Operator Steer &amp; Resume</button></div>` : ''}
      </div>
    `).join('');
    document.querySelectorAll('.wf-steer-btn').forEach((b) => {
      b.addEventListener('click', async () => {
        await apiPost(`/api/v1/workflows/${b.dataset.run}/steer`, { instruction: 'CTO approved credit via Control Plane', hitl_id: 'HITL-101' });
        refreshAll();
      });
    });

    document.getElementById('hitl-queue-box').innerHTML = hitlItems.map((i) => `
      <div class="row-card">
        <div class="row-top"><strong>${esc(i.item_id)} · ${esc(i.priority)}</strong><span class="badge-chip">${esc(i.state)}</span></div>
        <div class="row-meta">${esc(i.title)}</div>
        <pre class="code-surface mono">${esc(JSON.stringify(i.diff_preview, null, 2))}</pre>
        <div class="action-row">
          <button type="button" class="btn-primary hitl-act" data-id="${esc(i.item_id)}" data-dec="approved">Approve</button>
          <button type="button" class="btn-warn hitl-act" data-id="${esc(i.item_id)}" data-dec="rejected">Reject</button>
        </div>
      </div>
    `).join('');
    document.querySelectorAll('.hitl-act').forEach((b) => {
      b.addEventListener('click', async () => {
        await apiPost(`/api/v1/hitl/${b.dataset.id}/decide`, { decision: b.dataset.dec, note: `Decided (${b.dataset.dec}) from UI` });
        refreshAll();
      });
    });

    // Trace Waterfall
    document.getElementById('trace-waterfall-box').innerHTML = (traces.spans || []).map((s) => `
      <div class="row-card">
        <div class="row-top"><strong>${esc(s.name)}</strong><span class="mono">${s.duration_ms}ms · ${s.tokens} tok</span></div>
        <div class="span-bar-track"><div class="span-bar-fill" style="width:${Math.min(100, Math.max(12, s.duration_ms * 4))}%"></div></div>
        <div class="row-meta mono">${esc(s.trace_id)}</div>
      </div>
    `).join('');

    // MCP Tools
    allMcpTools = tools.tools || [];
    renderMcpTools(document.getElementById('mcp-search-input').value);
    const sel = document.getElementById('mcp-tool-select');
    if (sel.options.length === 0) {
      sel.innerHTML = allMcpTools.map((t) => `<option value="${esc(t.name)}">${esc(t.name)}</option>`).join('');
    }
    document.getElementById('mcp-feed-box').innerHTML = mcpCalls.slice(0, 8).map((c) =>
      `<div class="row-card"><div class="row-top"><code>${esc(c.tool_or_uri)}</code><span class="badge-chip">${c.ok ? 'ok' : 'denied'} · ${c.duration_ms}ms</span></div><div class="row-meta">${esc(c.client_profile)}</div></div>`
    ).join('');

    // Adapters
    const telMap = {};
    (adapters.telemetry || []).forEach((t) => (telMap[t.adapter_id] = t));
    document.getElementById('adapter-cards-box').innerHTML = (adapters.adapters || []).map((a) => {
      const m = telMap[a.id] || { calls: 0, p95_ms: 2 };
      return `<div class="row-card"><div class="row-top"><strong>${esc(a.id)}</strong><span class="badge-chip badge-green">healthy · p95 ${m.p95_ms}ms</span></div><div class="row-meta">${esc(a.description)}</div></div>`;
    }).join('');

    // Voice calls
    document.getElementById('voice-calls-box').innerHTML = ((calls.calls || []).map((c) =>
      `<div class="row-card"><div class="row-top"><strong>${esc(c.session_id)}</strong><span class="badge-chip">${esc(c.sentiment)}</span></div><div class="row-meta">${esc(c.transcript)}</div></div>`
    ).join('')) || '<div class="row-meta">Trigger a Voice turn to archive transcripts.</div>';

    // Audit table & 50 features
    document.getElementById('gov-chain-status').textContent = audit.chain_valid ? `Intact (${audit.total_entries} rows)` : 'Invalid';
    document.getElementById('audit-table-body').innerHTML = (audit.events || []).slice(0, 12).map((e) =>
      `<tr><td class="mono">${e.seq}</td><td>${esc(e.actor)}</td><td><code>${esc(e.action)}</code></td><td>${esc(e.target)}</td><td>${e.pii_redactions}</td><td class="mono">${e.latency_ms}</td></tr>`
    ).join('');

    document.getElementById('feat-count-label').textContent = feats.enabled;
    document.getElementById('feature-catalog-box').innerHTML = (feats.features || []).map((f) =>
      `<div class="feat-item"><span>#${f.id} ${esc(f.name)}</span><span class="badge-chip badge-green">${f.enabled ? 'ON' : 'OFF'}</span></div>`
    ).join('');
  }

  function renderMcpTools(q = '') {
    const ql = q.toLowerCase();
    const box = document.getElementById('mcp-tools-list');
    box.innerHTML = allMcpTools
      .filter((t) => t.name.toLowerCase().includes(ql) || t.description.toLowerCase().includes(ql))
      .map((t) => `<button type="button" class="tool-card" data-tool="${esc(t.name)}"><strong>${esc(t.name)}</strong><span>${esc(t.description)}</span></button>`)
      .join('');
    box.querySelectorAll('.tool-card').forEach((card) => {
      card.addEventListener('click', () => {
        document.getElementById('mcp-tool-select').value = card.dataset.tool;
      });
    });
  }
  document.getElementById('mcp-search-input').addEventListener('input', (e) => renderMcpTools(e.target.value));

  document.getElementById('mcp-exec-btn').addEventListener('click', async () => {
    const name = document.getElementById('mcp-tool-select').value;
    let args = {};
    try { args = JSON.parse(document.getElementById('mcp-args-input').value || '{}'); } catch (_) {}
    const res = await apiPost('/mcp', { jsonrpc: '2.0', id: Date.now(), method: 'tools/call', params: { name, arguments: args } });
    document.getElementById('mcp-result-pre').textContent = JSON.stringify(res.result || res, null, 2);
    refreshAll();
  });

  // A2A actions
  document.querySelectorAll('[data-preset]').forEach((b) => {
    b.addEventListener('click', () => {
      document.getElementById('a2a-prompt').value = b.dataset.preset;
    });
  });

  async function dispatchA2A() {
    const text = document.getElementById('a2a-prompt').value;
    const res = await apiPost('/a2a/jsonrpc', {
      jsonrpc: '2.0',
      id: Date.now(),
      method: 'message/send',
      params: { message: { role: 'ROLE_USER', parts: [{ text }] } },
    });
    const task = res.result || {};
    const reply = task.history?.[1]?.parts?.[0]?.text || JSON.stringify(res);
    const rbox = document.getElementById('a2a-reply-box');
    if (rbox) rbox.innerHTML = md(reply);
    const hops = task.metadata?.delegationTrace || [];
    document.getElementById('a2a-hops-box').innerHTML = hops.map((h) =>
      `<div class="row-card"><div class="row-top"><strong>${esc(h.fromAgent)} → ${esc(h.toAgent)}</strong><span class="badge-chip">${h.latencyMs}ms</span></div><div class="row-meta">${esc(h.summary)} · Tools: <code>${esc((h.mcpToolsUsed || []).join(', '))}</code></div></div>`
    ).join('');
    refreshAll();
  }

  document.getElementById('a2a-send-btn').addEventListener('click', dispatchA2A);
  document.getElementById('quick-dispatch-btn').addEventListener('click', async () => {
    await dispatchA2A();
    switchView('a2a');
  });
  document.getElementById('refresh-all-btn').addEventListener('click', refreshAll);

  document.getElementById('a2a-eval-btn').addEventListener('click', async () => {
    const text = document.getElementById('a2a-reply-box').textContent;
    const ev = await apiPost('/api/v1/evals/run', { case_name: 'ui-eval', output: text });
    document.getElementById('a2a-eval-badge').textContent = ev.passed ? `PASS (${ev.groundedness_score})` : `CHECK (${ev.groundedness_score})`;
  });

  document.getElementById('wf-start-paused-btn').addEventListener('click', async () => {
    await apiPost('/api/v1/workflows/start', { name: 'interactive-sla-playbook', pause_at_step: 2 });
    refreshAll();
  });

  document.getElementById('adapter-search-btn').addEventListener('click', async () => {
    const q = encodeURIComponent(document.getElementById('adapter-query-input').value || '');
    const [crm, rag] = await Promise.all([
      apiGet(`/api/v1/crm/accounts?q=${q}`),
      apiGet(`/api/v1/rag/query?q=${q}`),
    ]);
    document.getElementById('adapter-query-pre').textContent = JSON.stringify({ crm, rag }, null, 2);
  });

  // Voice Wave + Turn
  function drawWave(activeAmp = 0.25) {
    const canvas = document.getElementById('voice-wave-canvas');
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    const w = canvas.width;
    const h = canvas.height;
    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = '#38bdf8';
    const bars = 48;
    const step = w / bars;
    for (let i = 0; i < bars; i++) {
      const mag = (Math.sin(i * 0.42 + Date.now() * 0.005) * 0.5 + 0.5) * activeAmp;
      const bh = Math.max(8, mag * (h - 20));
      ctx.fillRect(i * step + 3, (h - bh) / 2, step - 6, bh);
    }
  }
  drawWave(0.45);

  async function runVoiceTurn(barge) {
    const transcript = document.getElementById('voice-transcript-input').value;
    drawWave(0.85);
    const res = await apiPost('/api/v1/voice/turn', {
      sessionId: 'web-voice-1',
      transcript,
      bargeInAfterChunks: barge ? 1 : null,
    });
    document.getElementById('voice-state-badge').textContent = `State: ${res.state} (interrupted=${res.metrics.interrupted})`;
    document.getElementById('voice-latency-badge').textContent = `STT ${res.metrics.sttLatencyMs}ms · A2A ${res.metrics.agentLatencyMs}ms · Chunks ${res.metrics.audioChunksEmitted}`;
    document.getElementById('voice-reply-box').innerHTML = md(res.reply);
    refreshAll();
  }
  document.getElementById('voice-turn-btn').addEventListener('click', () => runVoiceTurn(false));
  document.getElementById('voice-barge-btn').addEventListener('click', () => runVoiceTurn(true));

  document.getElementById('verify-chain-btn').addEventListener('click', async () => {
    const res = await apiPost('/api/v1/audit/verify', {});
    document.getElementById('gov-chain-status').textContent = res.chain_valid ? `Intact (${res.entries_verified} verified)` : 'Invalid';
  });

  // URL ?view= and ?theme= deep-link & initial load
  const qs = new URLSearchParams(window.location.search);
  const initialTheme = qs.get('theme');
  if (initialTheme === 'light' || initialTheme === 'dark') {
    document.documentElement.dataset.theme = initialTheme;
  }
  const initialView = qs.get('view');
  if (initialView) switchView(initialView);
  refreshAll();
})();
