(function () {
  const esc = (s) =>
    String(s ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');

  const md = (s) =>
    esc(s)
      .replace(/\*\*([^*]+)\*\*/g, '<strong>$1</strong>')
      .replace(/(^|\s)_([^_\n]+)_/g, '$1<em>$2</em>')
      .replace(/`([^`]+)`/g, '<code style="color:var(--cyan)">$1</code>');

  const BASE = window.location.pathname.startsWith('/agentmesh') ? '/agentmesh' : '';

  async function copyTextSafe(text) {
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
        return true;
      }
    } catch (_) {}
    try {
      const ta = document.createElement('textarea');
      ta.value = text;
      ta.style.cssText = 'position:fixed;left:-9999px;top:0;opacity:0;';
      document.body.appendChild(ta);
      ta.select();
      document.execCommand('copy');
      ta.remove();
      return true;
    } catch (_) {
      return false;
    }
  }

  function openWsLightbox(src, title, caption) {
    const dlg = document.getElementById('ws-img-lightbox');
    const img = document.getElementById('ws-lb-img');
    const ttl = document.getElementById('ws-lb-title');
    const cap = document.getElementById('ws-lb-caption');
    if (!dlg || !img || !src) return;
    img.src = src;
    img.alt = title || 'Xem rõ hình ảnh';
    if (ttl) ttl.textContent = title || 'Xem rõ hình ảnh';
    if (cap) cap.textContent = caption || '';
    dlg.showModal();
  }

  function resolveUiImg(raw) {
    const t = String(raw || '').trim();
    if (!t) return '';
    if (/^https?:\/\//i.test(t)) return t;
    const clean = t.replace(/^\./, '');
    return `${BASE}${clean.startsWith('/') ? clean : `/${clean}`}`;
  }

  function uploadImageFile(file) {
    return new Promise((resolve, reject) => {
      if (file && file.size > 3 * 1024 * 1024) {
        reject(new Error('Ảnh quá lớn (tối đa 3 MB). Vui lòng chọn ảnh nhẹ hơn.'));
        return;
      }
      const reader = new FileReader();
      reader.onerror = () => reject(new Error('Không đọc được file ảnh'));
      reader.onload = async () => {
        try {
          const res = await apiPost('/api/v1/workspace/media/upload', {
            filename: file.name || 'image.png',
            content_type: file.type || 'image/png',
            data_base64: String(reader.result || ''),
          });
          resolve(res);
        } catch (err) {
          reject(err);
        }
      };
      reader.readAsDataURL(file);
    });
  }

  function renderSimMedia(containerId, attachments) {
    const box = document.getElementById(containerId);
    if (!box) return;
    const list = Array.isArray(attachments) ? attachments : [];
    box.innerHTML = list.map((a) => `
      <div class="sim-media-card">
        <img class="sim-media-thumb zoomable-thumb" src="${esc(resolveUiImg(a.url))}" alt="${esc(a.title)}" data-title="${esc(a.title)}" data-cap="${esc(a.caption || '')}" loading="lazy" />
        <strong>${esc(a.title)}</strong>
        <span class="row-meta">${esc(a.caption || '')}</span>
      </div>
    `).join('');
    box.querySelectorAll('.zoomable-thumb').forEach((img) => {
      img.addEventListener('click', () => openWsLightbox(img.src, img.dataset.title, img.dataset.cap));
    });
  }

  function showToast(msg, tone = 'info') {
    const region = document.getElementById('toast-region');
    if (!region) return;
    while (region.children.length >= 3) {
      region.firstElementChild?.remove();
    }
    const el = document.createElement('div');
    el.className = `toast toast-${tone}`;
    el.textContent = msg;
    region.appendChild(el);
    setTimeout(() => { el.remove(); }, 3200);
  }

  async function apiGet(p) {
    const r = await fetch(`${BASE}${p}`);
    const data = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(data.error || `HTTP ${r.status}`);
    return data;
  }

  async function apiPost(p, body, extraHeaders = {}) {
    const r = await fetch(`${BASE}${p}`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', ...extraHeaders },
      body: JSON.stringify(body),
    });
    const data = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(data.error || `HTTP ${r.status}`);
    return data;
  }

  async function apiDelete(p) {
    const r = await fetch(`${BASE}${p}`, { method: 'DELETE' });
    const data = await r.json().catch(() => ({}));
    if (!r.ok) throw new Error(data.error || `HTTP ${r.status}`);
    return data;
  }

  const MCP_SAMPLE_ARGS = {
    crm_lookup_account: { account_id: 'ACC-901' },
    crm_search_accounts: { query: 'Nova' },
    crm_upsert_account: { account_id: 'ACC-909', company_name: 'Acme Cloud Corp', tier: 'Enterprise', arr_usd: 180000 },
    erp_lookup_order: { order_id: 'ORD-1001' },
    erp_list_orders: {},
    erp_reserve_inventory: { sku: 'ENT-SEAT-100', qty: 10 },
    rag_hybrid_search: { query: 'SLA credit policy', role: 'research_analyst', top_k: 3 },
    rag_ingest_markdown: { doc_prefix: 'SLA-NOTE', markdown: '# SLA Policy\nProactive 10% credit on >12h customs delay.' },
    sql_readonly_query: { sql: 'SELECT * FROM accounts', limit: 5 },
    helpdesk_create_ticket: { account_id: 'ACC-901', subject: 'Investigate ORD-1001 customs delay', priority: 'P1' },
    helpdesk_escalate_ticket: { ticket_id: 'TKT-501', assignee: 'VP Customer Success' },
    notifier_dispatch_webhook: { channel: 'slack', destination: '#ops-escalations', summary: 'ORD-1001 SLA alert mitigated' },
    a2a_dispatch: { prompt: 'Check order ORD-1001 SLA and Nova Retail upgrade' },
    a2a_get_task: { task_id: 'task-1' },
    a2a_cancel_task: { task_id: 'task-1' },
    workflow_start: { name: 'sla-credit-mitigation', pause_at_step: 2 },
    workflow_pause: { run_id: 'wf-1', reason: 'Operator inspection' },
    workflow_steer_resume: { run_id: 'wf-1', instruction: 'Approve 10% credit', hitl_id: 'HITL-101' },
    workflow_list: {},
    hitl_list_queue: {},
    hitl_approve_item: { item_id: 'HITL-101', note: 'Approved via MCP Playground' },
    hitl_reject_item: { item_id: 'HITL-102', note: 'Deferred pending review' },
    audit_verify_chain: {},
    roi_get_summary: {},
    eval_run_check: { case_name: 'mcp-eval', output: 'Order ORD-1001 for Nova Retail reviewed.', keywords: ['ORD-1001', 'Nova Retail'] },
    feature_list_catalog: {},
  };

  function sampleArgsForTool(tool) {
    if (MCP_SAMPLE_ARGS[tool.name]) return MCP_SAMPLE_ARGS[tool.name];
    const out = {};
    const props = (tool.inputSchema && tool.inputSchema.properties) || {};
    const req = (tool.inputSchema && tool.inputSchema.required) || [];
    for (const k of req) {
      const t = props[k]?.type;
      out[k] = t === 'integer' || t === 'number' ? 1 : `sample-${k}`;
    }
    return out;
  }

  // Clone desktop nav items into mobile popover drawer (strip duplicate element IDs)
  const deskList = document.getElementById('desktop-nav-list');
  const mobList = document.getElementById('mobile-nav-list');
  if (deskList && mobList) {
    mobList.innerHTML = deskList.innerHTML.replace(/\sid="[^"]+"/g, '');
  }

  const ENG_VIEWS = ['mcp', 'a2a', 'adapters', 'traces', 'governance', 'voice'];

  function switchView(viewName) {
    if (ENG_VIEWS.includes(viewName) && document.body.dataset.appMode !== 'engineer') {
      applyAppMode('engineer');
    }
    document.querySelectorAll('.view').forEach((v) => v.classList.remove('active'));
    const target = document.getElementById(`view-${viewName}`);
    if (target) target.classList.add('active');
    document.querySelectorAll('.nav-item').forEach((btn) => {
      btn.classList.toggle('active', btn.dataset.view === viewName);
    });
    const drawer = document.getElementById('mobile-nav');
    if (drawer && drawer.matches(':popover-open')) drawer.hidePopover();
  }

  function activateEmbedTab(tabKey) {
    const normalized = (tabKey === 'embed-iframe' || tabKey === 'embed-mcp') ? 'embed-web' : tabKey;
    const tabs = Array.from(document.querySelectorAll('[data-embed-tab]'));
    tabs.forEach((t) => {
      const active = t.dataset.embedTab === normalized;
      t.setAttribute('aria-selected', active ? 'true' : 'false');
      if (active) {
        try { t.scrollIntoView({ block: 'nearest', inline: 'nearest' }); } catch (_) {}
      }
      const panel = document.getElementById(`panel-${t.dataset.embedTab}`);
      if (panel) panel.hidden = !active;
    });
  }

  window.agentmeshJumpView = function (viewName, trigger) {
    switchView(viewName);
    if (viewName === 'workspace' && trigger) {
      if (['embed-web', 'embed-wp', 'embed-social', 'embed-messenger', 'embed-telegram', 'embed-iframe', 'embed-mcp'].includes(trigger)) {
        activateEmbedTab(trigger);
        document.getElementById('ws-step-2')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
      } else {
        document.getElementById('ws-step-1')?.scrollIntoView({ behavior: 'smooth', block: 'start' });
      }
    }
  };

  document.querySelectorAll('.nav-item').forEach((btn) => {
    btn.addEventListener('click', () => switchView(btn.dataset.view));
  });
  document.querySelectorAll('[data-jump]').forEach((btn) => {
    btn.addEventListener('click', () => switchView(btn.dataset.jump));
  });

  // Theme Toggle (Daylight <-> Obsidian) with persistence
  function applyAppTheme(t) {
    const next = t === 'dark' ? 'dark' : 'light';
    document.documentElement.dataset.theme = next;
    try { localStorage.setItem('am_theme', next); } catch (_) {}
  }
  const themeBtn = document.getElementById('theme-toggle-btn');
  themeBtn.addEventListener('click', () => {
    applyAppTheme(document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark');
  });

  // Command Palette (<dialog>)
  const cmdDialog = document.getElementById('cmd-palette');
  const cmdFilter = document.getElementById('cmd-filter');
  const cmdItems = document.getElementById('cmd-items');
  const commands = [
    { label: 'Thiết lập Shop & Bot (Workspace · Presets · Omnichannel)', view: 'workspace' },
    { label: 'Đơn khách đặt & Lịch sử Chat (Orders Inbox)', view: 'inbox' },
    { label: 'Chờ bạn duyệt (HITL Approvals & Durable Workflow DAG)', view: 'workflows' },
    { label: 'Kịch bản mẫu (Overview Command Deck)', view: 'overview' },
    { label: 'REST-to-MCP Studio & 26 MCP Tools', view: 'mcp' },
    { label: 'Phòng lab Đa Agent (A2A v1.0 Studio)', view: 'a2a' },
    { label: 'Tổng đài Voice AI Studio (WebSocket & Barge-In)', view: 'voice' },
    { label: 'Dữ liệu Doanh nghiệp & Hybrid RAG (Adapters)', view: 'adapters' },
    { label: 'Trace Waterfall Inspector (W3C Spans)', view: 'traces' },
    { label: 'Bảo mật SHA-256, 50 Tính năng & Rust SDK', view: 'governance' },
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
    } else if (!e.ctrlKey && !e.metaKey && !['INPUT', 'TEXTAREA', 'SELECT'].includes(document.activeElement?.tagName)) {
      const map = { '1': 'overview', '2': 'a2a', '3': 'workflows', '4': 'traces', '5': 'mcp', '6': 'adapters', '7': 'voice', '8': 'governance', '9': 'workspace' };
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
  copyBtn.addEventListener('click', async () => {
    await copyTextSafe(document.getElementById('mcp-config-json').textContent);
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
  document.getElementById('copy-install-ps-btn')?.addEventListener('click', async (e) => {
    const btn = e.currentTarget;
    await copyTextSafe(document.getElementById('install-ps-cmd').textContent);
    btn.textContent = 'Copied!';
    setTimeout(() => { btn.textContent = 'Copy PowerShell'; }, 1800);
  });
  document.getElementById('copy-install-sh-btn')?.addEventListener('click', async (e) => {
    const btn = e.currentTarget;
    await copyTextSafe(document.getElementById('install-sh-cmd').textContent);
    btn.textContent = 'Copied!';
    setTimeout(() => { btn.textContent = 'Copy Bash'; }, 1800);
  });

  // State refreshers
  let allMcpTools = [];
  let selectedMcpTool = 'erp_lookup_order';
  let hasDispatchedA2A = false;
  let waveAnimHandle = null;

  function syncMcpSelection(toolName, updateArgs = true) {
    selectedMcpTool = toolName;
    const sel = document.getElementById('mcp-tool-select');
    if (sel) sel.value = toolName;
    const tool = allMcpTools.find((t) => t.name === toolName);
    if (tool) {
      const meta = document.getElementById('mcp-tool-meta');
      const req = (tool.inputSchema && tool.inputSchema.required && tool.inputSchema.required.join(', ')) || 'none';
      if (meta) meta.textContent = `Scope: ${tool.requiredScope || 'read:*'} · Required: ${req}`;
      if (updateArgs) {
        const box = document.getElementById('mcp-args-input');
        if (box) box.value = JSON.stringify(sampleArgsForTool(tool), null, 2);
      }
    }
    document.querySelectorAll('#mcp-tools-list .tool-card').forEach((c) => {
      c.classList.toggle('selected', c.dataset.tool === toolName);
    });
  }

  async function refreshAll() {
    const [health, roi, hitl, mcpInsp, audit, traces, wfs, tools, adapters, calls, feats, catalogRes, kbRes, ctRes, llmRes, profileRes, ordersRes, logsRes, zaloRes, tgRes, fbRes] =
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
        apiGet('/api/v1/workspace/catalog'),
        apiGet('/api/v1/workspace/kb'),
        apiGet('/api/v1/custom-tools'),
        apiGet('/api/v1/llm/config'),
        apiGet('/api/v1/workspace/profile'),
        apiGet('/api/v1/workspace/orders'),
        apiGet('/api/v1/workspace/chat-logs'),
        apiGet('/api/v1/integrations/zalo'),
        apiGet('/api/v1/integrations/telegram'),
        apiGet('/api/v1/integrations/facebook'),
      ]);

    document.getElementById('status-pill-text').textContent = currentLang === 'vi'
      ? `Hoạt động tốt · ${health.features_enabled}/50 tính năng`
      : `Live Ready · ${health.features_enabled}/50 features`;

    const roiPct = Number(roi.net_roi_percent || 0);
    const valUsd = Number(roi.total_value_usd || 0);
    const mult = roiPct / 100;
    document.getElementById('kpi-value').textContent = `$${valUsd.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
    document.getElementById('kpi-roi').textContent = roiPct >= 1000 ? `${Math.round(mult).toLocaleString('en-US')}x` : `${roiPct.toFixed(0)}%`;
    document.getElementById('kpi-hours').textContent = `${Number(roi.total_hours_saved || 0).toFixed(1)} h`;
    document.getElementById('kpi-cost').textContent = `$${Number(roi.total_llm_cost_usd || 0).toFixed(4)}`;

    const sdkEl = document.getElementById('rust-sdk-snippet');
    if (sdkEl) {
      const publicUrl = `${window.location.origin}${BASE}`;
      sdkEl.textContent =
`use agentmesh_sdk::{AgentMeshClient, EmbeddedAgentMesh};

// Zero-hop in-process Rust library mode
let mesh = EmbeddedAgentMesh::boot(true)?;
let res = mesh.ask_agents("Check ORD-1001 SLA")?;

// Remote HTTP/SSE/WS client
let client = AgentMeshClient::connect("${publicUrl}");
let tools = client.list_mcp_tools().await?;`;
    }

    // Overview HITL & MCP & Audit
    const hitlItems = hitl.items || [];
    const hitlBadgeClass = (st) => st === 'approved' ? 'badge-green' : st === 'rejected' ? 'badge-red' : 'badge-amber';
    document.getElementById('overview-hitl-list').innerHTML = hitlItems.slice(0, 3).map((i) =>
      `<div class="row-card"><div class="row-top"><strong>${esc(i.item_id)}</strong><span class="badge-chip ${hitlBadgeClass(i.state)}">${esc(i.state)}</span></div><div class="row-meta">${esc(i.title)}</div></div>`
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
    const firstPendingHitl = hitlItems.find((i) => i.state === 'needs_approval')?.item_id || null;
    document.getElementById('wf-list-box').innerHTML = (wfs.runs || []).map((r) => `
      <div class="row-card">
        <div class="row-top"><strong>${esc(r.workflow_name)} (${esc(r.run_id)})</strong><span class="badge-chip ${r.status === 'completed' ? 'badge-green' : 'badge-amber'}">${esc(r.status)} · cp ${r.current_checkpoint}/4</span></div>
        <div class="chip-row">${(r.steps || []).map((s) => `<span class="badge-chip">${esc(s.id)}: ${esc(s.status)}</span>`).join('')}</div>
        ${r.status !== 'completed' ? `<div class="action-row"><button type="button" class="btn-primary wf-steer-btn" data-run="${esc(r.run_id)}">Inject Operator Steer &amp; Resume</button></div>` : ''}
      </div>
    `).join('');
    document.querySelectorAll('.wf-steer-btn').forEach((b) => {
      b.addEventListener('click', async () => {
        b.disabled = true;
        try {
          await apiPost(`/api/v1/workflows/${b.dataset.run}/steer`, {
            instruction: 'Operator approved resume via Control Plane',
            hitl_id: firstPendingHitl,
          });
          showToast(`Workflow ${b.dataset.run} steered & resumed`, 'ok');
          await refreshAll();
        } catch (err) {
          showToast(`Workflow steer failed: ${err.message}`, 'err');
        } finally {
          b.disabled = false;
        }
      });
    });

    const hitlStateLabel = (st) => st === 'approved' ? 'Đã đồng ý' : st === 'rejected' ? 'Đã từ chối' : 'Chờ bạn duyệt';
    const pendingHitlCount = hitlItems.filter((i) => i.state === 'needs_approval').length;
    document.querySelectorAll('[data-view="workflows"] .nav-badge').forEach((el) => { el.textContent = pendingHitlCount; });

    document.getElementById('hitl-queue-box').innerHTML = hitlItems.map((i) => `
      <div class="row-card">
        <div class="row-top">
          <strong>${esc(i.title)}</strong>
          <span class="badge-chip ${hitlBadgeClass(i.state)}">${hitlStateLabel(i.state)}</span>
        </div>
        <div class="row-meta">Mã phiếu: <code>${esc(i.item_id)}</code> · Nguồn: ${esc(i.agent_name || 'Trợ lý Shop')} · Mức độ: ${esc(i.priority)}</div>
        <details class="disclosure-box">
          <summary>Xem chi tiết dữ liệu (JSON)</summary>
          <pre class="code-surface mono" style="margin-top:8px;">${esc(JSON.stringify(i.diff_preview, null, 2))}</pre>
        </details>
        ${i.state === 'needs_approval'
          ? `<div class="action-row">
               <button type="button" class="btn-primary hitl-act" data-id="${esc(i.item_id)}" data-dec="approved">✓ Đồng ý duyệt</button>
               <button type="button" class="btn-warn hitl-act" data-id="${esc(i.item_id)}" data-dec="rejected">✕ Từ chối</button>
             </div>`
          : `<div class="row-meta">Kết quả xử lý: <strong>${hitlStateLabel(i.state)}</strong></div>`}
      </div>
    `).join('') || '<div class="row-meta">Chưa có yêu cầu nào đang chờ duyệt.</div>';
    document.querySelectorAll('.hitl-act').forEach((b) => {
      b.addEventListener('click', async () => {
        b.disabled = true;
        try {
          await apiPost(`/api/v1/hitl/${b.dataset.id}/decide`, { decision: b.dataset.dec, note: `Decided (${b.dataset.dec}) from UI` });
          showToast(`${b.dataset.id} marked ${b.dataset.dec}`, 'ok');
          await refreshAll();
        } catch (err) {
          showToast(`HITL update failed: ${err.message}`, 'err');
        } finally {
          b.disabled = false;
        }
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
    const cntLbl = document.getElementById('mcp-tools-count-label');
    if (cntLbl) cntLbl.textContent = allMcpTools.length;
    const sel = document.getElementById('mcp-tool-select');
    const prevSel = sel.value || selectedMcpTool;
    sel.innerHTML = allMcpTools.map((t) => `<option value="${esc(t.name)}">${esc(t.name)}</option>`).join('');
    if (allMcpTools.some((t) => t.name === prevSel)) {
      syncMcpSelection(prevSel, false);
    } else if (allMcpTools.some((t) => t.name === 'erp_lookup_order')) {
      syncMcpSelection('erp_lookup_order', false);
    } else if (allMcpTools[0]) {
      syncMcpSelection(allMcpTools[0].name, false);
    }
    renderMcpTools(document.getElementById('mcp-search-input').value);
    document.getElementById('mcp-feed-box').innerHTML = mcpCalls.slice(0, 8).map((c) =>
      `<div class="row-card"><div class="row-top"><code>${esc(c.tool_or_uri)}</code><span class="badge-chip ${c.ok ? 'badge-green' : 'badge-red'}">${c.ok ? 'ok' : 'denied'} · ${c.duration_ms}ms</span></div><div class="row-meta">${esc(c.client_profile)}</div></div>`
    ).join('');

    // Workspace Embed Snippets, QR, Zalo (Personal + OA) & WordPress Snippet
    const pubBase = `${window.location.origin}${BASE}`;
    const widgetEl = document.getElementById('ws-widget-code');
    const wpSnipEl = document.getElementById('ws-wp-snippet');
    const chatUrlEl = document.getElementById('ws-chat-url');
    const iframeEl = document.getElementById('ws-iframe-code');
    const qrImg = document.getElementById('ws-qr-img');
    const qrDl = document.getElementById('ws-qr-download');
    const zaloQuick = document.getElementById('ws-zalo-quick-reply');
    const zaloHook = document.getElementById('ws-zalo-webhook-url');
    const zaloStat = document.getElementById('ws-zalo-status');
    const zaloOaIn = document.getElementById('ws-zalo-oa-id');
    const shopNameNow = (profileRes && profileRes.shop_name) || 'Shop';
    const snip = `<script src="${pubBase}/widget.js" data-label="Chat với ${esc(shopNameNow)}" defer></` + 'script>';
    if (widgetEl) widgetEl.textContent = snip;
    if (wpSnipEl) wpSnipEl.textContent = snip;
    if (chatUrlEl) chatUrlEl.textContent = `${pubBase}/chat`;
    if (iframeEl) iframeEl.textContent = `<iframe src="${pubBase}/chat?embed=1" width="100%" height="560" style="border:0;border-radius:14px;"></iframe>`;
    if (qrImg) qrImg.src = `${BASE}/api/v1/workspace/qr.svg?url=${encodeURIComponent(`${pubBase}/chat`)}`;
    if (qrDl) qrDl.href = `${BASE}/api/v1/workspace/qr.svg?url=${encodeURIComponent(`${pubBase}/chat`)}`;
    if (zaloQuick) {
      zaloQuick.textContent = `Dạ ${shopNameNow} chào anh/chị ạ! Để xem bảng giá, size còn hàng & bấm giữ đơn tự động 24/7, anh/chị bấm link này nhé: ${pubBase}/chat`;
    }
    if (zaloHook) zaloHook.textContent = `${pubBase}/api/v1/webhooks/zalo`;
    if (zaloStat && zaloRes && zaloRes.config) {
      zaloStat.textContent = zaloRes.config.has_access_token
        ? `Zalo OA Live (${zaloRes.config.token_hint})`
        : 'Chưa gắn Token OA (Đang bật giả lập)';
      zaloStat.className = `badge-chip ${zaloRes.config.has_access_token ? 'badge-green' : ''}`;
      if (zaloOaIn && document.activeElement !== zaloOaIn && zaloRes.config.oa_id) {
        zaloOaIn.value = zaloRes.config.oa_id;
      }
    }

    // Facebook Messenger & Telegram Configs
    const fbHook = document.getElementById('ws-fb-webhook-url');
    const fbVer = document.getElementById('ws-fb-verify-token');
    const fbStat = document.getElementById('ws-fb-status');
    const fbPid = document.getElementById('ws-fb-page-id');
    if (fbHook) fbHook.textContent = `${pubBase}/api/v1/webhooks/facebook`;
    if (fbVer && fbRes && fbRes.config) fbVer.textContent = fbRes.config.verify_token || 'agentmesh-fb-verify';
    if (fbStat && fbRes && fbRes.config) {
      fbStat.textContent = fbRes.config.has_page_token
        ? `Messenger Live (${fbRes.config.token_hint})`
        : 'Chưa gắn Page Token (Đang bật giả lập)';
      fbStat.className = `badge-chip ${fbRes.config.has_page_token ? 'badge-green' : ''}`;
      if (fbPid && document.activeElement !== fbPid && fbRes.config.page_id) {
        fbPid.value = fbRes.config.page_id;
      }
    }

    const tgHook = document.getElementById('ws-tg-webhook-url');
    const tgStat = document.getElementById('ws-tg-status');
    if (tgHook) tgHook.textContent = `${pubBase}/api/v1/webhooks/telegram`;
    if (tgStat && tgRes && tgRes.config) {
      tgStat.textContent = tgRes.config.has_bot_token
        ? `Telegram Live (${tgRes.config.token_hint})`
        : 'Chưa gắn Bot Token (Đang bật giả lập)';
      tgStat.className = `badge-chip ${tgRes.config.has_bot_token ? 'badge-green' : ''}`;
    }

    // Shop Profile, Active Preset Detection, Catalog (with lightbox + delete), KB (full list + lightbox + delete), Orders & Chat Logs Inbox
    if (profileRes) {
      window.__amShopProfile = profileRes;
    }
    const snInput = document.getElementById('ws-shop-name');
    const shInput = document.getElementById('ws-shop-hotline');
    if (snInput && profileRes && document.activeElement !== snInput) snInput.value = profileRes.shop_name || '';
    if (shInput && profileRes && document.activeElement !== shInput) shInput.value = profileRes.hotline || '';

    const catalogItems = catalogRes.items || [];
    const catCnt = document.getElementById('ws-catalog-count');
    if (catCnt) catCnt.textContent = catalogItems.length;

    // Prefer persisted active_preset from ShopProfile so empty/custom catalogs preserve preset highlight
    const skusUpper = catalogItems.map((c) => String(c.sku || '').toUpperCase());
    const detectedPreset = (profileRes && profileRes.active_preset)
      ? profileRes.active_preset
      : skusUpper.some((s) => s.startsWith('CF-') || s.startsWith('TS-'))
      ? 'coffee_shop'
      : skusUpper.some((s) => s.startsWith('SPA-'))
      ? 'spa_clinic'
      : skusUpper.some((s) => s.startsWith('ENT-') || s.startsWith('SME-'))
      ? 'b2b_enterprise'
      : 'fashion_shop';
    window.__amActivePreset = detectedPreset;
    document.querySelectorAll('.ws-preset-btn').forEach((btn) => {
      btn.classList.toggle('is-selected', btn.dataset.presetId === detectedPreset);
    });

    // Keep Omnichannel Simulator test inputs synced to the actual active product!
    const defaultSimPrompt = catalogItems.length
      ? `${catalogItems[0].name} giá bao nhiêu?`
      : 'Cho mình xem bảng giá sản phẩm của shop nhé!';
    ['ws-zalo-sim-input', 'ws-fb-sim-input', 'ws-tg-sim-input'].forEach((id) => {
      const inp = document.getElementById(id);
      if (!inp) return;
      if (!inp.value || inp.dataset.autoPrompt === inp.value) {
        inp.value = defaultSimPrompt;
        inp.dataset.autoPrompt = defaultSimPrompt;
      }
    });

    const catBody = document.getElementById('ws-catalog-body');
    if (catBody) {
      catBody.innerHTML = catalogItems.map((p) => {
        const imgSrc = resolveUiImg(p.image_url);
        const imgCell = imgSrc
          ? `<img class="prod-thumb zoomable-thumb" src="${esc(imgSrc)}" alt="${esc(p.name)}" data-title="${esc(p.name)}" data-cap="${esc(p.sku + ' · ' + Number(p.price_vnd).toLocaleString('vi-VN') + 'đ · ' + (p.notes || ''))}" />`
          : `<span class="prod-thumb" style="display:inline-flex;align-items:center;justify-content:center;font-size:10px;color:var(--muted);">No img</span>`;
        return `<tr>
          <td><div class="thumb-cell">${imgCell}<label class="upload-pill-btn" title="Đổi ảnh sản phẩm">📷<input type="file" class="ws-row-img-file" data-sku="${esc(p.sku)}" accept="image/*" hidden /></label></div></td>
          <td class="prod-name-cell"><strong>${esc(p.name)}</strong><span class="mono prod-sku-sub">${esc(p.sku)}</span></td>
          <td class="mono tabular accent-cyan"><strong>${Number(p.price_vnd).toLocaleString('vi-VN')}đ</strong></td>
          <td class="tabular">${p.stock}</td>
          <td><button type="button" class="btn-xs-del ws-del-item" data-sku="${esc(p.sku)}" aria-label="Xóa ${esc(p.name)}">Xóa</button></td>
        </tr>`;
      }).join('');
      catBody.querySelectorAll('.zoomable-thumb').forEach((img) => {
        img.addEventListener('click', () => openWsLightbox(img.src, img.dataset.title, img.dataset.cap));
      });
      catBody.querySelectorAll('.ws-row-img-file').forEach((inp) => {
        inp.addEventListener('change', async (e) => {
          const f = e.target.files?.[0];
          if (!f) return;
          try {
            showToast(`Đang tải ảnh lên cho ${inp.dataset.sku}...`, 'info');
            const up = await uploadImageFile(f);
            await apiPost(`/api/v1/workspace/catalog/${encodeURIComponent(inp.dataset.sku)}/image`, { image_url: up.path });
            showToast(`Đã gắn ảnh mới cho ${inp.dataset.sku}!`, 'ok');
            await refreshAll();
          } catch (err) {
            showToast(err.message, 'err');
          }
        });
      });
      catBody.querySelectorAll('.ws-del-item').forEach((b) => {
        b.addEventListener('click', async () => {
          await apiDelete(`/api/v1/workspace/catalog/${encodeURIComponent(b.dataset.sku)}`);
          showToast(`Đã xóa sản phẩm ${b.dataset.sku}`, 'ok');
          await refreshAll();
        });
      });
    }
    const kbDocs = kbRes.docs || [];
    const kbCnt = document.getElementById('ws-kb-count');
    if (kbCnt) kbCnt.textContent = kbDocs.length;
    const kbList = document.getElementById('ws-kb-list');
    if (kbList) {
      kbList.innerHTML = kbDocs.map((d) => {
        const dImg = resolveUiImg(d.image_url);
        return `<div class="row-card">
          <div class="row-top">
            <div class="thumb-cell">${dImg ? `<img class="prod-thumb zoomable-thumb" src="${esc(dImg)}" alt="${esc(d.title)}" data-title="${esc(d.title)}" data-cap="${esc(d.content)}" />` : ''}<strong>${esc(d.title)}</strong></div>
            <div class="action-row" style="gap:6px;"><span class="badge-chip">${esc(d.doc_id)}</span><button type="button" class="btn-xs-del ws-del-kb" data-doc-id="${esc(d.doc_id)}">Xóa</button></div>
          </div>
          <div class="row-meta">${esc(d.content)}</div>
        </div>`;
      }).join('') || '<div class="row-meta">Chưa có quy định nào. Bấm 1 nút "+ ..." phía trên để thêm nhanh!</div>';
      kbList.querySelectorAll('.zoomable-thumb').forEach((img) => {
        img.addEventListener('click', () => openWsLightbox(img.src, img.dataset.title, img.dataset.cap));
      });
      kbList.querySelectorAll('.ws-del-kb').forEach((b) => {
        b.addEventListener('click', async () => {
          await apiDelete(`/api/v1/workspace/kb/${encodeURIComponent(b.dataset.docId)}`);
          showToast(`Đã xóa quy định ${b.dataset.docId}`, 'ok');
          await refreshAll();
        });
      });
    }

    // Inbox: Customer Orders & Chat Logs
    const orders = (ordersRes && ordersRes.orders) || [];
    const pendingOrd = Number((ordersRes && ordersRes.pending_count) || 0);
    document.querySelectorAll('[data-view="inbox"] .nav-badge').forEach((el) => { el.textContent = orders.length; });
    const ordCnt = document.getElementById('inbox-orders-count');
    if (ordCnt) ordCnt.textContent = `${orders.length} đơn (${pendingOrd} mới)`;
    const ordList = document.getElementById('inbox-orders-list');
    const ordBadge = (st) => st === 'hoan_tat' ? 'badge-green' : st === 'da_goi' ? '' : 'badge-amber';
    const ordText = (st) => st === 'hoan_tat' ? 'Hoàn tất' : st === 'da_goi' ? 'Đã gọi chốt' : 'Đơn mới';
    if (ordList) {
      ordList.innerHTML = orders.map((o) => `
        <div class="row-card">
          <div class="row-top">
            <strong>${esc(o.customer_name)} · <span class="mono">${esc(o.phone)}</span></strong>
            <span class="badge-chip ${ordBadge(o.status)}">${ordText(o.status)}</span>
          </div>
          <div class="row-meta"><span class="badge-chip" style="padding:1px 6px;font-size:11px;margin-right:4px;">${Number(o.quantity || 1)} ×</span><strong>${esc(o.product_name)}</strong> (${esc(o.sku)}) · ${Number(o.price_vnd || 0).toLocaleString('vi-VN')}đ${o.note ? ` · Ghi chú: ${esc(o.note)}` : ''}</div>
          <div class="action-row">
            ${o.status === 'moi' ? `<button type="button" class="btn-primary ord-status-btn" data-oid="${esc(o.order_id)}" data-st="da_goi">✓ Đã gọi chốt</button>` : ''}
            ${o.status !== 'hoan_tat' ? `<button type="button" class="btn-subtle ord-status-btn" data-oid="${esc(o.order_id)}" data-st="hoan_tat">✓ Hoàn tất</button>` : ''}
            <span class="row-meta mono">${esc(o.order_id)}</span>
          </div>
        </div>
      `).join('') || '<div class="row-meta">Chưa có khách đặt hàng. Khách vào Khung Chat bấm "Đặt mua / Tư vấn ngay" là đơn sẽ hiện tại đây!</div>';
      ordList.querySelectorAll('.ord-status-btn').forEach((b) => {
        b.addEventListener('click', async () => {
          await apiPost(`/api/v1/workspace/orders/${encodeURIComponent(b.dataset.oid)}/status`, { status: b.dataset.st });
          showToast(`Đã cập nhật đơn ${b.dataset.oid}`, 'ok');
          await refreshAll();
        });
      });
    }

    const cLogs = (logsRes && logsRes.logs) || [];
    const logsCnt = document.getElementById('inbox-logs-count');
    if (logsCnt) logsCnt.textContent = `${cLogs.length} lượt hỏi`;
    const logsBox = document.getElementById('inbox-chat-logs');
    if (logsBox) {
      logsBox.innerHTML = cLogs.slice(0, 12).map((l) => {
        const rawMsg = String(l.message_redacted || '');
        const imgMatch = rawMsg.match(/\[Kèm ảnh:\s*([^\]]+)\]/i);
        const cleanMsg = rawMsg.replace(/\s*\[Kèm ảnh:\s*[^\]]+\]/i, '').trim();
        const imgSrc = imgMatch ? resolveUiImg(imgMatch[1].trim()) : '';
        return `
        <div class="row-card">
          <div class="row-top">
            <div class="thumb-cell">
              ${imgSrc ? `<img class="prod-thumb zoomable-thumb" src="${esc(imgSrc)}" alt="Ảnh khách gửi" data-title="Ảnh khách hàng gửi" data-cap="${esc(cleanMsg)}" />` : ''}
              <strong>Khách hỏi: "${esc(cleanMsg)}"</strong>
            </div>
            <span class="badge-chip badge-green">${l.latency_ms}ms</span>
          </div>
          <div class="row-meta">Sản phẩm khớp: ${(l.matched_skus || []).join(', ') || 'Không'} ${l.pii_redacted > 0 ? `· Đã che ${l.pii_redacted} SĐT/Email` : ''} ${l.hitl_created ? `· HITL: ${esc(l.hitl_created)}` : ''}</div>
        </div>
      `;
      }).join('') || '<div class="row-meta">Chưa có câu hỏi nào từ khách hàng.</div>';
      logsBox.querySelectorAll('.zoomable-thumb').forEach((img) => {
        img.addEventListener('click', () => openWsLightbox(img.src, img.dataset.title, img.dataset.cap));
      });
    }
    const llmStatus = document.getElementById('ws-llm-status');
    if (llmStatus && llmRes) {
      llmStatus.textContent = llmRes.has_api_key ? `${llmRes.provider} (${llmRes.api_key_hint})` : `${llmRes.provider} (Free)`;
      const provSel = document.getElementById('ws-llm-provider');
      const modIn = document.getElementById('ws-llm-model');
      const baseIn = document.getElementById('ws-llm-base');
      if (provSel && document.activeElement !== provSel && llmRes.provider) provSel.value = llmRes.provider;
      if (modIn && document.activeElement !== modIn) modIn.value = llmRes.model || '';
      if (baseIn && document.activeElement !== baseIn) baseIn.value = llmRes.base_url || '';
    }
    const ctList = document.getElementById('ct-list');
    const ctCount = document.getElementById('ct-count-label');
    const customTools = ctRes.tools || [];
    if (ctCount) ctCount.textContent = customTools.length;
    if (ctList) {
      ctList.innerHTML = customTools.map((t) => `
        <div class="row-card">
          <div class="row-top">
            <strong>${esc(t.name)} (${esc(t.method)})</strong>
            <div class="action-row">
              <span class="badge-chip">${esc(t.required_scope)}</span>
              <button type="button" class="btn-subtle ct-test-btn" data-tool="${esc(t.name)}">Test</button>
              <button type="button" class="btn-warn ct-del-btn" data-tool="${esc(t.name)}">Xóa</button>
            </div>
          </div>
          <div class="row-meta mono">${esc(t.url_template)}</div>
        </div>
      `).join('') || '<div class="row-meta">Chưa có REST API riêng nào. Dán URL bên trái để tạo MCP Tool ngay!</div>';
      ctList.querySelectorAll('.ct-test-btn').forEach((b) => {
        b.addEventListener('click', () => {
          syncMcpSelection(b.dataset.tool, true);
          document.getElementById('mcp-exec-btn')?.scrollIntoView({ behavior: 'smooth', block: 'center' });
        });
      });
      ctList.querySelectorAll('.ct-del-btn').forEach((b) => {
        b.addEventListener('click', async () => {
          await apiDelete(`/api/v1/custom-tools/${encodeURIComponent(b.dataset.tool)}`);
          showToast(`Deleted MCP tool ${b.dataset.tool}`, 'ok');
          await refreshAll();
        });
      });
    }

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

    // Audit table & 50 clickable feature toggles
    document.getElementById('gov-chain-status').textContent = audit.chain_valid ? `Intact (${audit.total_entries} rows)` : 'Invalid';
    document.getElementById('audit-table-body').innerHTML = (audit.events || []).slice(0, 12).map((e) =>
      `<tr><td class="mono">${e.seq}</td><td>${esc(e.actor)}</td><td><code>${esc(e.action)}</code></td><td>${esc(e.target)}</td><td>${e.pii_redactions}</td><td class="mono">${e.latency_ms}</td></tr>`
    ).join('');

    document.getElementById('feat-count-label').textContent = feats.enabled;
    document.getElementById('feature-catalog-box').innerHTML = (feats.features || []).map((f) =>
      `<button type="button" class="feat-item" data-slug="${esc(f.slug)}" data-enabled="${f.enabled}"><span>#${f.id} ${esc(f.name)}</span><span class="badge-chip ${f.enabled ? 'badge-green' : 'badge-amber'}">${f.enabled ? 'ON' : 'OFF'}</span></button>`
    ).join('');
    document.querySelectorAll('#feature-catalog-box .feat-item').forEach((btn) => {
      btn.addEventListener('click', async () => {
        const next = btn.dataset.enabled !== 'true';
        btn.disabled = true;
        try {
          await apiPost(`/api/v1/features/${encodeURIComponent(btn.dataset.slug)}/toggle`, { enabled: next });
          showToast(`${btn.dataset.slug} ${next ? 'enabled' : 'disabled'}`, 'ok');
          await refreshAll();
        } catch (err) {
          showToast(`Feature toggle failed: ${err.message}`, 'err');
        } finally {
          btn.disabled = false;
        }
      });
    });
  }

  function renderMcpTools(q = '') {
    const ql = q.toLowerCase();
    const box = document.getElementById('mcp-tools-list');
    box.innerHTML = allMcpTools
      .filter((t) => t.name.toLowerCase().includes(ql) || t.description.toLowerCase().includes(ql))
      .map((t) => `<button type="button" class="tool-card ${t.name === selectedMcpTool ? 'selected' : ''}" data-tool="${esc(t.name)}"><strong>${esc(t.name)}</strong><span>${esc(t.description)}</span></button>`)
      .join('');
    box.querySelectorAll('.tool-card').forEach((card) => {
      card.addEventListener('click', () => {
        syncMcpSelection(card.dataset.tool, true);
      });
    });
  }
  document.getElementById('mcp-search-input').addEventListener('input', (e) => renderMcpTools(e.target.value));
  document.getElementById('mcp-tool-select').addEventListener('change', (e) => syncMcpSelection(e.target.value, true));

  document.getElementById('mcp-exec-btn').addEventListener('click', async (e) => {
    const btn = e.currentTarget;
    const name = document.getElementById('mcp-tool-select').value;
    const profile = document.getElementById('mcp-profile-select')?.value || 'cto-admin';
    let args = {};
    try {
      args = JSON.parse(document.getElementById('mcp-args-input').value || '{}');
    } catch (err) {
      document.getElementById('mcp-result-pre').textContent = `Invalid JSON arguments: ${err.message}`;
      showToast('Invalid JSON in MCP arguments', 'err');
      return;
    }
    btn.disabled = true;
    try {
      const res = await apiPost(
        '/mcp',
        { jsonrpc: '2.0', id: Date.now(), method: 'tools/call', params: { name, arguments: args } },
        { 'X-MCP-Profile': profile }
      );
      document.getElementById('mcp-result-pre').textContent = JSON.stringify(res.result || res.error || res, null, 2);
      const denied = Boolean(res.error || res.result?.isError);
      showToast(denied ? `MCP ${name} denied/error (${profile})` : `Executed ${name} (${profile})`, denied ? 'warn' : 'ok');
      await refreshAll();
    } catch (err) {
      showToast(`MCP call failed: ${err.message}`, 'err');
    } finally {
      btn.disabled = false;
    }
  });

  // A2A actions
  document.querySelectorAll('[data-preset]').forEach((b) => {
    b.addEventListener('click', () => {
      document.getElementById('a2a-prompt').value = b.dataset.preset;
    });
  });

  function deriveEvalKeywords(promptText) {
    if (/meridian/i.test(promptText)) return ['Meridian', 'Logistics'];
    if (/ord-1001|nova retail/i.test(promptText)) return ['ORD-1001', 'Nova Retail'];
    const tokens = (promptText.match(/[A-Za-z0-9_-]{4,}/g) || [])
      .filter((w) => !/^(check|status|research|recommend|investigate|verify|about|with|from|that|this)$/i.test(w))
      .slice(0, 3);
    return tokens.length ? tokens : ['ORD-1001', 'Nova Retail'];
  }

  async function dispatchA2A() {
    const btn = document.getElementById('a2a-send-btn');
    const text = document.getElementById('a2a-prompt').value;
    if (btn) btn.disabled = true;
    try {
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
      hasDispatchedA2A = true;
      const hops = task.metadata?.delegationTrace || [];
      document.getElementById('a2a-hops-box').innerHTML = hops.map((h) =>
        `<div class="row-card"><div class="row-top"><strong>${esc(h.fromAgent)} → ${esc(h.toAgent)}</strong><span class="badge-chip">${h.latencyMs}ms</span></div><div class="row-meta">${esc(h.summary)} · Tools: <code>${esc((h.mcpToolsUsed || []).join(', '))}</code></div></div>`
      ).join('');
      showToast(`A2A dispatched across ${hops.length} specialist hops`, 'ok');
      await refreshAll();
    } catch (err) {
      showToast(`A2A dispatch failed: ${err.message}`, 'err');
    } finally {
      if (btn) btn.disabled = false;
    }
  }

  document.getElementById('a2a-send-btn').addEventListener('click', dispatchA2A);
  document.getElementById('quick-dispatch-btn').addEventListener('click', async () => {
    await dispatchA2A();
    switchView('a2a');
  });
  document.getElementById('refresh-all-btn').addEventListener('click', async () => {
    await refreshAll();
    showToast('Control Plane state synced', 'ok');
  });

  document.getElementById('a2a-eval-btn').addEventListener('click', async () => {
    if (!hasDispatchedA2A) {
      showToast('Dispatch an A2A task first before evaluating.', 'warn');
      return;
    }
    const text = document.getElementById('a2a-reply-box').textContent;
    const promptText = document.getElementById('a2a-prompt').value || '';
    const ev = await apiPost('/api/v1/evals/run', {
      case_name: 'ui-eval',
      output: text,
      keywords: deriveEvalKeywords(promptText),
    });
    const badge = document.getElementById('a2a-eval-badge');
    badge.textContent = ev.passed ? `PASS (${ev.groundedness_score})` : `CHECK (${ev.groundedness_score})`;
    badge.className = `badge-chip ${ev.passed ? 'badge-green' : 'badge-amber'}`;
    showToast(`Groundedness Eval: ${badge.textContent}`, ev.passed ? 'ok' : 'warn');
  });

  document.getElementById('wf-start-paused-btn').addEventListener('click', async () => {
    await apiPost('/api/v1/workflows/start', { name: 'interactive-sla-playbook', pause_at_step: 2 });
    showToast('Started checkpointed DAG run (paused at step 3)', 'ok');
    await refreshAll();
  });

  document.getElementById('adapter-search-btn').addEventListener('click', async () => {
    const q = encodeURIComponent(document.getElementById('adapter-query-input').value || '');
    const [crm, rag] = await Promise.all([
      apiGet(`/api/v1/crm/accounts?q=${q}`),
      apiGet(`/api/v1/rag/query?q=${q}`),
    ]);
    document.getElementById('adapter-query-pre').textContent = JSON.stringify({ crm, rag }, null, 2);
  });

  // Voice Wave + HTTP Turn + Live WebSocket Turn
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
      const mag = (Math.sin(i * 0.42 + Date.now() * 0.006) * 0.5 + 0.5) * activeAmp;
      const bh = Math.max(8, mag * (h - 20));
      ctx.fillRect(i * step + 3, (h - bh) / 2, step - 6, bh);
    }
  }
  function animateWave(durationMs = 1500) {
    if (waveAnimHandle) cancelAnimationFrame(waveAnimHandle);
    const start = performance.now();
    const tick = (now) => {
      if (now - start < durationMs) {
        drawWave(0.85);
        waveAnimHandle = requestAnimationFrame(tick);
      } else {
        drawWave(0.35);
      }
    };
    waveAnimHandle = requestAnimationFrame(tick);
  }
  drawWave(0.45);

  function renderVoiceResult(res) {
    document.getElementById('voice-state-badge').textContent = `State: ${res.state} (interrupted=${res.metrics.interrupted})`;
    document.getElementById('voice-latency-badge').textContent = `STT ${res.metrics.sttLatencyMs}ms · A2A ${res.metrics.agentLatencyMs}ms · Chunks ${res.metrics.audioChunksEmitted}`;
    document.getElementById('voice-reply-box').innerHTML = md(res.reply);
  }

  async function runVoiceTurn(barge) {
    const transcript = document.getElementById('voice-transcript-input').value;
    animateWave(1400);
    const res = await apiPost('/api/v1/voice/turn', {
      sessionId: 'web-voice-1',
      transcript,
      bargeInAfterChunks: barge ? 1 : null,
    });
    renderVoiceResult(res);
    showToast(barge ? 'Voice barge-in interrupt handled cleanly' : 'Voice turn completed', 'ok');
    await refreshAll();
  }
  document.getElementById('voice-turn-btn').addEventListener('click', () => runVoiceTurn(false));
  document.getElementById('voice-barge-btn').addEventListener('click', () => runVoiceTurn(true));

  document.getElementById('voice-ws-btn')?.addEventListener('click', (e) => {
    const btn = e.currentTarget;
    const transcript = document.getElementById('voice-transcript-input').value;
    const wsProto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
    const wsUrl = `${wsProto}//${window.location.host}${BASE}/ws/voice/web-ws-1`;
    btn.disabled = true;
    animateWave(1800);
    const sock = new WebSocket(wsUrl);
    sock.addEventListener('open', () => {
      sock.send(JSON.stringify({ type: 'audio_frame', data: 'pcm16-voice-activity-frame' }));
      sock.send(JSON.stringify({ type: 'end_of_turn', transcript }));
    });
    sock.addEventListener('message', async (ev) => {
      const msg = JSON.parse(ev.data);
      if (msg.type === 'voice_turn_result' && msg.turn) {
        renderVoiceResult(msg.turn);
        showToast('Live WSS voice turn streamed & archived', 'ok');
        sock.close();
        btn.disabled = false;
        await refreshAll();
      } else if (msg.type === 'error') {
        showToast(`WebSocket error: ${msg.detail}`, 'err');
        sock.close();
        btn.disabled = false;
      }
    });
    sock.addEventListener('error', () => {
      showToast('WebSocket connection failed', 'err');
      btn.disabled = false;
    });
  });

  document.getElementById('verify-chain-btn').addEventListener('click', async () => {
    const res = await apiPost('/api/v1/audit/verify', {});
    document.getElementById('gov-chain-status').textContent = res.chain_valid ? `Intact (${res.entries_verified} verified)` : 'Invalid';
    showToast(`Audit SHA-256 chain intact (${res.entries_verified} rows)`, 'ok');
  });

  document.getElementById('copy-sdk-btn')?.addEventListener('click', async (e) => {
    const btn = e.currentTarget;
    await copyTextSafe(document.getElementById('rust-sdk-snippet')?.textContent || '');
    btn.textContent = 'Copied!';
    showToast('Rust SDK snippet copied', 'ok');
    setTimeout(() => { btn.textContent = 'Copy Rust SDK'; }, 1800);
  });

  const I18N = {
    vi: {
      top_home: 'Giới thiệu',
      top_docs: 'Hướng dẫn',
      top_cmd: 'Tìm nhanh',
      top_mcp: 'Cắm Chatbot (MCP)',
      top_install: 'Cài về máy',
      rail_biz: 'CHO QUẢN LÝ & KINH DOANH',
      rail_it: 'CHO KỸ THUẬT & IT',
      nav_overview: 'Kịch bản mẫu',
      nav_workspace: 'Thiết lập Shop & Bot',
      nav_a2a: 'Hỏi Trợ lý AI',
      nav_workflows: 'Chờ bạn duyệt',
      nav_traces: 'Lịch sử AI xử lý',
      nav_mcp: 'Cắm Claude / Cursor',
      nav_adapters: 'Dữ liệu đang nối',
      nav_voice: 'Tổng đài Giọng nói',
      nav_governance: 'Bảo mật & SDK',
      hero_badge: 'Đang chạy Dữ liệu Công ty Mẫu · Trải nghiệm An toàn',
      hero_zero_deps: 'Luôn có Quản lý Duyệt · Tự ẩn Email/SĐT',
      hero_title: 'Đội ngũ Trợ lý AI hiểu rõ khách hàng, đơn hàng và quy định của riêng công ty bạn',
      hero_desc: 'Thay vì AI chỉ trả lời lý thuyết chung chung, hệ thống này nối AI vào Đơn hàng, Hồ sơ Khách hàng (CRM) và Tài liệu nội bộ để tự động chăm sóc khách, tư vấn bán hàng & nghe tổng đài — luôn có sếp duyệt trước khi thực hiện lệnh quan trọng.',
      hero_cta_try: 'Chạy thử 1 tình huống ngay (10 giây)',
      hero_cta_ws: 'Thiết lập Bot 3 Click (Web / Zalo / QR) →',
      hero_cta_chat: 'Mở Khung Chat Khách (/chat)',
      hero_cta_install: 'Tải về chạy trên máy riêng',
      hero_cta_mcp: 'Cách cắm vào Claude / Cursor',
      pil1_title: '1. Nối vào dữ liệu thật của công ty',
      pil1_desc: 'Đọc trạng thái đơn hàng, thông tin khách hàng CRM và quy định nội bộ (không đoán mò).',
      pil2_title: '2. Phục vụ đa kênh tức thì',
      pil2_desc: 'AI tự phối hợp trả lời khách, nghe gọi tổng đài giọng nói, hoặc cắm vào chatbot sẵn có.',
      pil3_title: '3. Có người duyệt & Chống lộ thông tin',
      pil3_desc: 'Việc nhạy cảm (bù tiền SLA, giảm giá) dừng chờ duyệt; tự ẩn email/SĐT & khóa lịch sử.',
      scen_heading: 'Chọn 1 tình huống thực tế bên dưới để bấm thử ngay (không cần biết kỹ thuật)',
      scen_sub: 'Mỗi nút dưới đây chạy trực tiếp lên server thật trên VPS và hiện kết quả từng bước ngay bên dưới.',
      scen1_tag: 'Tình huống 1 · Chăm sóc khách',
      scen1_title: 'Khách hỏi đơn hàng bị giao trễ',
      scen1_desc: 'AI tự tra mã đơn ORD-1001, kiểm tra chính sách đền bù SLA, đề xuất hướng xử lý và gói nâng cấp phù hợp.',
      scen1_btn: 'Thử tình huống này →',
      scen2_tag: 'Tình huống 2 · Bán hàng',
      scen2_title: 'Rà soát khách sắp rời bỏ & tuân thủ',
      scen2_desc: 'AI quét hồ sơ Meridian Logistics, đối chiếu nhật ký an toàn và đề xuất phương án giữ chân khách VIP.',
      scen2_btn: 'Thử tình huống này →',
      scen3_tag: 'Tình huống 3 · Tổng đài Voice AI',
      scen3_title: 'Khách gọi điện thoại trực tiếp',
      scen3_desc: 'Mô phỏng luồng âm thanh WebSocket thật: nhận giọng nói → hỏi dữ liệu công ty → trả lời trong vài mili-giây.',
      scen3_btn: 'Thử cuộc gọi Voice AI →',
      demo_res_title: 'Kết quả thực tế khi chạy thử sẽ hiện tại đây',
      demo_res_idle: 'Chưa chạy tình huống nào',
      demo_res_hint: 'Hãy bấm một nút "Thử tình huống này →" ở trên để xem AI tra cứu dữ liệu mẫu (Acme Enterprise) và trả lời ra sao.',
      demo_step1: '1. Câu hỏi của khách hàng:',
      demo_step2: '2. Hệ thống nội bộ AI vừa tự động kiểm tra:',
      demo_step3: '3. Câu trả lời hoàn chỉnh AI gửi lại:',
      demo_jump_hitl: 'Xem hàng chờ sếp duyệt →',
      demo_jump_trace: 'Xem chi tiết tốc độ chạy →',
      demo_jump_mcp: 'Thử gọi từng công cụ MCP →',
      kpi_val_lbl: 'Giá trị xử lý ước tính',
      kpi_val_hint: 'Tổng giá trị đơn/cơ hội AI đã hỗ trợ',
      kpi_roi_lbl: 'Hiệu suất hoàn vốn (ROI)',
      kpi_roi_hint: 'So với chi phí token AI tiêu tốn',
      kpi_hrs_lbl: 'Số giờ nhân viên tiết kiệm',
      kpi_hrs_hint: 'Thời gian tra cứu & soạn phản hồi tự động',
      kpi_cost_lbl: 'Chi phí mô hình AI',
      kpi_cost_hint: 'Chi phí tính theo lượng dữ liệu đã chạy',
      eng_heading: 'Bảng theo dõi chi tiết hệ thống (Dành cho Kỹ sư / CTO)',
      eng_sub: 'Kiến trúc luồng xử lý đa Agent, hàng đợi duyệt lệnh, log chatbot MCP và chuỗi nhật ký chống sửa đổi.',
      eng_btn_a2a: 'Mở phòng thí nghiệm AI',
      eng_btn_sync: 'Làm mới số liệu',
      v2_title: 'Trợ lý AI Đa nhiệm (Giao tiếp nhiều AI cùng lúc)',
      v2_sub: 'Nhập câu hỏi bất kỳ — hệ thống tự phân công chuyên gia Chăm sóc khách, Bán hàng & Pháp chế cùng kiểm tra dữ liệu và tổng hợp câu trả lời.',
      v3_title: 'Yêu cầu Chờ Chủ Shop Duyệt',
      v3_sub: 'Khi khách xin giảm giá sâu (>10%), hoàn tiền hoặc có lệnh nhạy cảm, Bot luôn dừng lại chờ bạn bấm Đồng ý hoặc Từ chối.',
      v3_btn: 'Tạo 1 quy trình mẫu tạm dừng',
      v4_title: 'Nhật ký chi tiết từng bước AI đã chạy',
      v4_sub: 'Giống bảng soi X-quang: giúp bạn biết AI mất bao nhiêu mili-giây ở bước nào và tiêu hết bao nhiêu token.',
      v5_title: 'Cổng kết nối Chatbot ngoài qua chuẩn MCP',
      v5_sub: 'Biến hệ thống thành "bộ đồ nghề" 26 công cụ để Claude Desktop, Cursor, Windsurf hay ChatGPT tự tra cứu dữ liệu công ty bạn theo đúng quyền hạn.',
      v5_btn: 'Lấy file cấu hình cho Chatbot',
      v6_title: 'Kho dữ liệu Doanh nghiệp đang kết nối',
      v6_sub: 'Dữ liệu mẫu bên trong gồm CRM Khách hàng, Đơn hàng ERP và Kho tài liệu quy định công ty (RAG). Hãy thử gõ tên công ty để tìm thử.',
      v7_title: 'Tổng đài Giọng nói AI (Hỗ trợ ngắt lời giữa chừng)',
      v7_sub: 'Mô phỏng khách hàng gọi điện nói chuyện trực tiếp với AI qua WebSocket: nhận diện giọng nói, cho phép khách nói xen vào (Barge-In) và lưu lại lịch sử cuộc gọi.',
      v8_title: 'Sổ cái Bảo mật, 50 Tính năng & Code tích hợp',
      v8_sub: 'Mọi hành động của AI đều được khóa bằng chữ ký SHA-256 chống giả mạo. Kỹ sư có thể bật/tắt 50 tính năng bên dưới hoặc nhúng thẳng bằng Rust SDK.',
      v8_btn: 'Kiểm tra chữ ký SHA-256',
      dlg_install_title: 'Tải & Chạy AgentMesh-RS ngay trên máy của bạn',
      dlg_install_sub: 'Không cần cài sẵn Rust: mở Terminal / PowerShell trên máy bạn và dán 1 dòng lệnh dưới đây để tải bản chạy trực tiếp:',
    },
    en: {
      top_home: 'Overview',
      top_docs: 'Guide',
      top_cmd: 'Command Palette',
      top_mcp: 'MCP Config',
      top_install: 'Install Local',
      rail_biz: 'BUSINESS & OPERATIONS',
      rail_it: 'IT & DEVELOPERS',
      nav_overview: 'Quick Start',
      nav_workspace: 'Shop CSV & Chat Setup',
      nav_a2a: 'Ask AI Team',
      nav_workflows: 'Approvals Queue',
      nav_traces: 'Activity History',
      nav_mcp: 'Connect Chatbots',
      nav_adapters: 'Company Data',
      nav_voice: 'Voice AI Hotline',
      nav_governance: 'Security & SDK',
      hero_badge: 'Interactive Sandbox · Sample Company Data (Acme Enterprise)',
      hero_zero_deps: '100% Pure Rust · Audited & Human-Approved',
      hero_title: 'Connect AI Directly to Your Company Data & Operations',
      hero_desc: 'Instead of generic answers, AgentMesh-RS wires AI directly into ERP orders, CRM customer profiles, and internal policies to automate support, sales advisory, and voice calls — with human approval gates before sensitive actions.',
      hero_cta_try: 'Try a Live Scenario (10 sec)',
      hero_cta_ws: 'Import CSV & Launch Chat →',
      hero_cta_chat: 'Open Customer Chat (/chat)',
      hero_cta_install: 'Install & Run Locally',
      hero_cta_mcp: 'Connect Claude / Cursor (MCP)',
      pil1_title: '1. Real Company Data',
      pil1_desc: 'Reads live ERP orders, CRM customer records, and policy docs instead of guessing.',
      pil2_title: '2. Omnichannel Automation',
      pil2_desc: 'Runs specialist AI agents, full-duplex Voice AI, and external MCP chatbots from one core.',
      pil3_title: '3. Human Approval & Security',
      pil3_desc: 'High-impact actions pause for sign-off; PII is redacted and every hop is SHA-256 audited.',
      scen_heading: 'Pick a real-world business scenario to test right now (zero setup required)',
      scen_sub: 'Each button triggers the live Pure-Rust backend on this VPS and shows the step-by-step output below.',
      scen1_tag: 'Scenario 1 · Customer Care',
      scen1_title: 'Delayed Order & SLA Inquiry',
      scen1_desc: 'AI inspects order ORD-1001, checks SLA credit rules, drafts support action, and recommends an Enterprise upgrade.',
      scen1_btn: 'Run This Scenario →',
      scen2_tag: 'Scenario 2 · Sales & Compliance',
      scen2_title: 'VIP Churn Risk & Audit Check',
      scen2_desc: 'AI scans Meridian Logistics CRM profile, verifies compliance ledger, and prepares an executive save plan.',
      scen2_btn: 'Run This Scenario →',
      scen3_tag: 'Scenario 3 · Voice AI Hotline',
      scen3_title: 'Live Customer Phone Call',
      scen3_desc: 'Streams real WebSocket audio frames: speech recognition → company data lookup → sub-second voice reply.',
      scen3_btn: 'Stream Voice Call →',
      demo_res_title: 'Live Scenario Result',
      demo_res_idle: 'Ready to run',
      demo_res_hint: 'Click any "Run This Scenario →" button above to see AI query sample company systems and answer.',
      demo_step1: '1. Customer Request:',
      demo_step2: '2. Internal Systems AI Checked Automatically:',
      demo_step3: '3. Final Synthesized Response:',
      demo_jump_hitl: 'Inspect Approval Queue →',
      demo_jump_trace: 'Inspect Trace Timings →',
      demo_jump_mcp: 'Try 26 MCP Tools →',
      kpi_val_lbl: 'Business Value Attributed',
      kpi_val_hint: 'Estimated order/upsell value handled by AI',
      kpi_roi_lbl: 'Net ROI Multiple',
      kpi_roi_hint: 'Value generated relative to LLM token spend',
      kpi_hrs_lbl: 'Operator Hours Saved',
      kpi_hrs_hint: 'Automated lookup & drafting time saved',
      kpi_cost_lbl: 'LLM Token Spend',
      kpi_cost_hint: 'Simulated model token cost across runs',
      eng_heading: 'Engineering & CTO Telemetry Deck',
      eng_sub: 'Multi-agent delegation topology, human-in-the-loop queue, MCP feed, and SHA-256 audit log.',
      eng_btn_a2a: 'Open Multi-Agent Lab',
      eng_btn_sync: 'Sync State',
      v2_title: 'A2A v1.0 Multi-Agent Studio',
      v2_sub: 'Ask any cross-functional question — Supervisor delegates safely across CustomerCare, Research, Sales & Compliance.',
      v3_title: 'Durable Workflows & Human Approvals (HITL)',
      v3_sub: 'High-impact mutations pause automatically for a human operator to Approve, Reject, or Steer.',
      v3_btn: 'Start Checkpointed Run (Pause Step 3)',
      v4_title: 'Nested Execution Trace Waterfall',
      v4_sub: 'Inspect exact millisecond latency per hop, W3C trace IDs, and token attribution.',
      v5_title: 'MCP 2025-03-26 Chatbot Intervention Hub',
      v5_sub: 'Expose 26 scoped enterprise tools over Streamable HTTP (POST /mcp) or agentmesh mcp-stdio.',
      v5_btn: 'Copy Chatbot Configs',
      v6_title: 'Connected Enterprise Data Adapters',
      v6_sub: 'Includes sample CRM accounts, ERP orders, Hybrid RAG docs, and SQL sandbox.',
      v7_title: 'Full-Duplex Voice AI Studio',
      v7_sub: 'Simulate live phone calls over WebSocket with RMS VAD, barge-in interruption, and call archive.',
      v8_title: 'Governance Ledger, 50 Features & Rust SDK',
      v8_sub: 'Tamper-evident SHA-256 audit log, live toggleable capabilities, and Rust SDK integration.',
      v8_btn: 'Verify SHA-256 Chain',
      dlg_install_title: 'Install & Run AgentMesh-RS Locally',
      dlg_install_sub: 'No Rust toolchain required — paste one command in your terminal to download and run locally:',
    },
  };

  let currentLang = 'vi';
  function applyLanguage(lang) {
    currentLang = lang === 'en' ? 'en' : 'vi';
    const dict = I18N[currentLang];
    document.documentElement.lang = currentLang;
    document.querySelectorAll('[data-i18n]').forEach((el) => {
      const k = el.getAttribute('data-i18n');
      if (dict[k]) el.textContent = dict[k];
    });
    const langBtn = document.getElementById('lang-toggle-btn');
    if (langBtn) langBtn.textContent = currentLang === 'vi' ? 'EN' : 'VI';
    const wLbl = document.getElementById('agentmesh-widget-host')?.shadowRoot?.getElementById('am-launcher-label');
    if (wLbl) wLbl.textContent = currentLang === 'en' ? 'Need help?' : 'Cần hướng dẫn?';
    try { localStorage.setItem('am_lang', currentLang); } catch (_) {}
  }

  document.getElementById('lang-toggle-btn')?.addEventListener('click', () => {
    applyLanguage(currentLang === 'vi' ? 'en' : 'vi');
    showToast(currentLang === 'vi' ? 'Đã chuyển sang Tiếng Việt' : 'Switched to English', 'ok');
  });

  function renderScenarioOutput(badgeText, promptText, hopsHtml, replyText) {
    document.getElementById('demo-res-badge').textContent = badgeText;
    document.getElementById('demo-res-badge').className = 'badge-chip badge-green';
    document.getElementById('demo-res-empty').hidden = true;
    document.getElementById('demo-res-body').hidden = false;
    document.getElementById('demo-res-prompt').textContent = promptText;
    document.getElementById('demo-res-hops').innerHTML = hopsHtml;
    document.getElementById('demo-res-answer').innerHTML = md(replyText);
  }

  async function runQuickScenario(kind, btn) {
    document.querySelectorAll('.scenario-card').forEach((c) => {
      c.classList.toggle('active-scenario', c.dataset.scenarioCard === kind);
    });
    if (btn) btn.disabled = true;
    try {
      if (kind === 'voice') {
        const prompt = 'Hello, check order ORD-1001 SLA breach and Nova Retail Enterprise upgrade.';
        const wsProto = window.location.protocol === 'https:' ? 'wss:' : 'ws:';
        const wsUrl = `${wsProto}//${window.location.host}${BASE}/ws/voice/demo-quickstart`;
        const turn = await new Promise((resolve, reject) => {
          const sock = new WebSocket(wsUrl);
          const timer = setTimeout(() => { sock.close(); reject(new Error('WebSocket timeout')); }, 5000);
          sock.addEventListener('open', () => {
            sock.send(JSON.stringify({ type: 'audio_frame', data: 'pcm16-demo-frame' }));
            sock.send(JSON.stringify({ type: 'end_of_turn', transcript: prompt }));
          });
          sock.addEventListener('message', (ev) => {
            const msg = JSON.parse(ev.data);
            if (msg.type === 'voice_turn_result' && msg.turn) {
              clearTimeout(timer);
              sock.close();
              resolve(msg.turn);
            }
          });
          sock.addEventListener('error', () => {
            clearTimeout(timer);
            reject(new Error('WebSocket fallback'));
          });
        }).catch(() => apiPost('/api/v1/voice/turn', { sessionId: 'demo-quickstart', transcript: prompt, bargeInAfterChunks: null }));

        const m = turn.metrics || {};
        const hopsHtml = `
          <span class="badge-chip badge-green">WS Voice VAD → STT (${m.sttLatencyMs ?? 1}ms)</span>
          <span class="badge-chip">A2A + ERP/CRM (${m.agentLatencyMs ?? 2}ms)</span>
          <span class="badge-chip">TTS Audio Chunks: ${m.audioChunksEmitted ?? 2}</span>`;
        const badge = currentLang === 'vi' ? 'Hoàn tất · Tổng đài Voice AI' : 'Completed · Voice AI Hotline';
        renderScenarioOutput(badge, prompt, hopsHtml, turn.reply || JSON.stringify(turn));
        showToast(currentLang === 'vi' ? 'Đã mô phỏng xong cuộc gọi Voice AI!' : 'Live Voice AI call completed!', 'ok');
      } else {
        const prompt = kind === 'sales'
          ? 'Investigate Meridian Logistics churn risk and verify audit compliance'
          : 'Check order ORD-1001 status, research SLA policy, and recommend Nova Retail Enterprise upgrade';
        const res = await apiPost('/a2a/jsonrpc', {
          jsonrpc: '2.0',
          id: Date.now(),
          method: 'message/send',
          params: { message: { role: 'ROLE_USER', parts: [{ text: prompt }] } },
        });
        const task = res.result || {};
        const reply = task.history?.[1]?.parts?.[0]?.text || JSON.stringify(res);
        const hops = task.metadata?.delegationTrace || [];
        const friendlyAgent = {
          CustomerCareAgent: currentLang === 'vi' ? 'Chuyên viên CSKH & Đơn hàng' : 'Customer Care Specialist',
          DeepResearchAgent: currentLang === 'vi' ? 'Chuyên viên Tra cứu Quy định' : 'Policy Research Specialist',
          SalesAdvisorAgent: currentLang === 'vi' ? 'Chuyên viên Tư vấn Khách hàng' : 'Sales Advisory Specialist',
          OpsComplianceAgent: currentLang === 'vi' ? 'Chuyên viên Kiểm soát An toàn' : 'Compliance Specialist',
        };
        const hopsHtml = hops.map((h) =>
          `<span class="badge-chip badge-green">${esc(friendlyAgent[h.toAgent] || h.toAgent)} · ${h.latencyMs}ms</span>`
        ).join('');
        const badge = currentLang === 'vi'
          ? `Hoàn tất · ${hops.length} AI phối hợp`
          : `Completed · ${hops.length} AI agents`;
        renderScenarioOutput(badge, prompt, hopsHtml, reply);
        showToast(currentLang === 'vi' ? 'Đã chạy xong tình huống thực tế!' : 'Scenario completed live!', 'ok');
      }
      document.getElementById('demo-result-panel')?.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
      await refreshAll();
    } catch (err) {
      showToast(`Demo error: ${err.message}`, 'err');
    } finally {
      if (btn) btn.disabled = false;
    }
  }

  document.querySelectorAll('[data-demo-scenario]').forEach((b) => {
    b.addEventListener('click', () => runQuickScenario(b.dataset.demoScenario, b));
  });
  document.getElementById('hero-try-btn')?.addEventListener('click', (e) => {
    runQuickScenario('support', e.currentTarget);
  });
  document.getElementById('hero-mcp-btn')?.addEventListener('click', openMcpConfigModal);

  // Workspace CSV, 1-Click Presets, Quick Policies, Embed Tabs, BYOK LLM & REST-to-MCP Presets
  document.querySelectorAll('.ws-preset-btn').forEach((b) => {
    b.addEventListener('click', async () => {
      try {
        document.querySelectorAll('.ws-preset-btn').forEach((btn) => btn.classList.remove('is-selected'));
        b.classList.add('is-selected');
        const res = await apiPost('/api/v1/workspace/catalog/preset', { preset: b.dataset.presetId });
        showToast(`Đã nạp mẫu ${res.preset} (${res.catalog_count} SP, ${res.kb_count} quy định)`, 'ok');
        await refreshAll();
      } catch (err) {
        showToast(err.message, 'err');
      }
    });
  });

  document.querySelectorAll('.ws-quick-policy').forEach((b) => {
    b.addEventListener('click', async () => {
      try {
        await apiPost('/api/v1/workspace/kb', { title: b.dataset.title, content: b.dataset.content });
        showToast(`Đã thêm quy định: ${b.dataset.title}`, 'ok');
        await refreshAll();
      } catch (err) {
        showToast(err.message, 'err');
      }
    });
  });

  document.getElementById('ws-item-add-btn')?.addEventListener('click', async () => {
    try {
      const name = document.getElementById('ws-item-name')?.value || '';
      const price_vnd = Number(document.getElementById('ws-item-price')?.value || 0);
      const stock = Number(document.getElementById('ws-item-stock')?.value || 20);
      let image_url = document.getElementById('ws-item-image-url')?.value.trim() || '';
      const fileInp = document.getElementById('ws-item-image-file');
      if (fileInp && fileInp.files && fileInp.files[0]) {
        const up = await uploadImageFile(fileInp.files[0]);
        image_url = up.path;
        fileInp.value = '';
      }
      const res = await apiPost('/api/v1/workspace/catalog/item', { name, price_vnd, stock, image_url });
      document.getElementById('ws-item-name').value = '';
      document.getElementById('ws-item-price').value = '';
      const uEl = document.getElementById('ws-item-image-url');
      if (uEl) uEl.value = '';
      showToast(`Đã thêm món ${res.item.name} (${res.item.sku})`, 'ok');
      await refreshAll();
    } catch (err) {
      showToast(err.message, 'err');
    }
  });

  const embedTabs = Array.from(document.querySelectorAll('[data-embed-tab]'));
  embedTabs.forEach((tab, idx) => {
    tab.addEventListener('click', () => activateEmbedTab(tab.dataset.embedTab));
    tab.addEventListener('keydown', (e) => {
      if (e.key === 'ArrowRight' || e.key === 'ArrowLeft') {
        e.preventDefault();
        const nextIdx = e.key === 'ArrowRight' ? (idx + 1) % embedTabs.length : (idx - 1 + embedTabs.length) % embedTabs.length;
        const nextTab = embedTabs[nextIdx];
        activateEmbedTab(nextTab.dataset.embedTab);
        nextTab.focus();
      }
    });
  });

  document.getElementById('ws-csv-file')?.addEventListener('change', (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = async () => {
      const csv = String(reader.result || '');
      const box = document.getElementById('ws-csv-input');
      if (box) box.value = csv;
      try {
        const res = await apiPost('/api/v1/workspace/catalog/import-csv', { csv });
        showToast(`Đã tự động nạp ${res.imported} sản phẩm từ ${file.name}`, 'ok');
        await refreshAll();
      } catch (err) {
        showToast(`Lỗi đọc CSV ${file.name}: ${err.message}`, 'err');
      }
    };
    reader.readAsText(file);
  });

  document.getElementById('ws-copy-widget-btn')?.addEventListener('click', async () => {
    await copyTextSafe(document.getElementById('ws-widget-code')?.textContent || '');
    showToast('Đã copy 1 dòng mã gắn Website (widget.js)', 'ok');
  });

  document.getElementById('ws-copy-chat-url-btn')?.addEventListener('click', async () => {
    await copyTextSafe(document.getElementById('ws-chat-url')?.textContent || '');
    showToast('Đã copy link Chat gửi Zalo / Facebook / TikTok', 'ok');
  });

  document.getElementById('ws-preview-widget-btn')?.addEventListener('click', () => {
    if (window.AgentMeshWidget && typeof window.AgentMeshWidget.openCustomerPreview === 'function') {
      window.AgentMeshWidget.openCustomerPreview();
    } else {
      window.open(`${BASE}/chat`, '_blank', 'noopener');
    }
  });

  document.getElementById('ws-open-mcp-cfg-btn')?.addEventListener('click', openMcpConfigModal);

  const CT_PRESETS = {
    github: {
      name: 'lookup_github_repo',
      method: 'GET',
      scope: 'read:*',
      url: 'https://api.github.com/repos/{{owner}}/{{repo}}',
      desc: 'Tra cứu stars, mô tả và ngôn ngữ của 1 GitHub repository',
    },
    httpbin: {
      name: 'check_public_order_api',
      method: 'GET',
      scope: 'read:*',
      url: 'https://httpbin.org/get?order={{order_id}}',
      desc: 'Kiểm tra kết nối REST API đơn hàng trực tuyến (Live HTTP)',
    },
    erp: {
      name: 'sync_crm_lead_note',
      method: 'POST',
      scope: 'crm:write',
      url: 'https://httpbin.org/post',
      desc: 'Ghi chú lịch sử chăm sóc khách hàng (yêu cầu scope ghi)',
    },
  };
  document.querySelectorAll('.ct-preset-btn').forEach((b) => {
    b.addEventListener('click', () => {
      const p = CT_PRESETS[b.dataset.ctPreset];
      if (!p) return;
      document.getElementById('ct-name').value = p.name;
      document.getElementById('ct-method').value = p.method;
      document.getElementById('ct-scope').value = p.scope;
      document.getElementById('ct-url').value = p.url;
      document.getElementById('ct-desc').value = p.desc;
      showToast(`Đã điền sẵn mẫu ${p.name} — bấm "+ Đăng ký MCP Tool"`, 'ok');
    });
  });

  document.getElementById('ws-csv-btn')?.addEventListener('click', async () => {
    try {
      const csv = document.getElementById('ws-csv-input')?.value || '';
      const res = await apiPost('/api/v1/workspace/catalog/import-csv', { csv });
      showToast(`Đã nạp thành công ${res.imported} sản phẩm CSV`, 'ok');
      await refreshAll();
    } catch (err) {
      showToast(err.message, 'err');
    }
  });

  document.getElementById('ws-kb-btn')?.addEventListener('click', async () => {
    try {
      const title = document.getElementById('ws-kb-title')?.value || '';
      const content = document.getElementById('ws-kb-content')?.value || '';
      let image_url = document.getElementById('ws-kb-image-url')?.value.trim() || '';
      const fileInp = document.getElementById('ws-kb-image-file');
      if (fileInp && fileInp.files && fileInp.files[0]) {
        const up = await uploadImageFile(fileInp.files[0]);
        image_url = up.path;
        fileInp.value = '';
      }
      await apiPost('/api/v1/workspace/kb', { title, content, image_url });
      document.getElementById('ws-kb-title').value = '';
      document.getElementById('ws-kb-content').value = '';
      const uEl = document.getElementById('ws-kb-image-url');
      if (uEl) uEl.value = '';
      showToast('Đã lưu quy định & ảnh vào bộ nhớ AI', 'ok');
      await refreshAll();
    } catch (err) {
      showToast(err.message, 'err');
    }
  });

  document.getElementById('ws-llm-save-btn')?.addEventListener('click', async () => {
    try {
      const res = await apiPost('/api/v1/llm/config', {
        provider: document.getElementById('ws-llm-provider')?.value || 'builtin-fast',
        model: document.getElementById('ws-llm-model')?.value || '',
        base_url: document.getElementById('ws-llm-base')?.value || '',
        api_key: document.getElementById('ws-llm-key')?.value || null,
      });
      showToast(`Đã lưu AI Provider: ${res.provider}`, 'ok');
      await refreshAll();
    } catch (err) {
      showToast(err.message, 'err');
    }
  });

  document.getElementById('ws-copy-zalo-msg-btn')?.addEventListener('click', async () => {
    await copyTextSafe(document.getElementById('ws-zalo-quick-reply')?.textContent || '');
    showToast('Đã copy Mẫu Tin Nhắn Nhanh gửi khách Zalo!', 'ok');
  });

  document.getElementById('ws-copy-zalo-hook-btn')?.addEventListener('click', async () => {
    await copyTextSafe(document.getElementById('ws-zalo-webhook-url')?.textContent || '');
    showToast('Đã copy Webhook URL cho Zalo OA!', 'ok');
  });

  document.getElementById('ws-zalo-save-btn')?.addEventListener('click', async () => {
    try {
      const res = await apiPost('/api/v1/integrations/zalo', {
        oa_id: document.getElementById('ws-zalo-oa-id')?.value || '',
        access_token: document.getElementById('ws-zalo-token')?.value || null,
        secret_key: document.getElementById('ws-zalo-secret')?.value || null,
        auto_reply: true,
      });
      showToast(
        res.config?.has_access_token
          ? `Đã kết nối Zalo OA (${res.config.token_hint})`
          : 'Đã lưu cấu hình Zalo OA',
        'ok'
      );
      await refreshAll();
    } catch (err) {
      showToast(err.message, 'err');
    }
  });

  document.getElementById('ws-zalo-sim-btn')?.addEventListener('click', async () => {
    const out = document.getElementById('ws-zalo-sim-out');
    const simText = (document.getElementById('ws-zalo-sim-input')?.value || '').trim() || 'Cho mình xem bảng giá sản phẩm nhé!';
    if (out) out.textContent = 'Đang gửi webhook Zalo giả lập...';
    try {
      const res = await apiPost('/api/v1/webhooks/zalo', {
        event_name: 'user_send_text',
        app_id: 'demo-zalo-app',
        timestamp: String(Date.now()),
        sender: { id: 'zalo-user-8801' },
        message: { text: simText },
      });
      if (out) {
        out.textContent = `📥 Khách Zalo nhắn: "${simText}"\n📤 Bot tự động trả lời Zalo:\n\n${res.reply}\n\n[Trạng thái gửi Zalo OA: ${res.zalo_delivery?.mode || (res.zalo_delivery?.delivered ? 'Đã gửi thành công' : 'Dry-run')}]`;
      }
      renderSimMedia('ws-zalo-sim-media', res.attachments);
      showToast('Bot đã xử lý tin nhắn Zalo OA thành công!', 'ok');
      await refreshAll();
    } catch (err) {
      if (out) out.textContent = `Lỗi giả lập: ${err.message}`;
      showToast(err.message, 'err');
    }
  });

  document.getElementById('ws-preview-widget-btn-wp')?.addEventListener('click', () => {
    if (window.AgentMeshWidget && typeof window.AgentMeshWidget.openCustomerPreview === 'function') {
      window.AgentMeshWidget.openCustomerPreview();
    } else {
      window.open(`${BASE}/chat`, '_blank', 'noopener');
    }
  });

  // Facebook Messenger & Telegram Handlers
  document.getElementById('ws-copy-fb-hook-btn')?.addEventListener('click', async () => {
    await copyTextSafe(document.getElementById('ws-fb-webhook-url')?.textContent || '');
    showToast('Đã copy Webhook Facebook Messenger!', 'ok');
  });
  document.getElementById('ws-copy-fb-token-btn')?.addEventListener('click', async () => {
    await copyTextSafe(document.getElementById('ws-fb-verify-token')?.textContent || '');
    showToast('Đã copy Verify Token!', 'ok');
  });
  document.getElementById('ws-fb-save-btn')?.addEventListener('click', async () => {
    try {
      const res = await apiPost('/api/v1/integrations/facebook', {
        page_id: document.getElementById('ws-fb-page-id')?.value || '',
        page_access_token: document.getElementById('ws-fb-token')?.value || null,
        app_secret: document.getElementById('ws-fb-secret')?.value || null,
        verify_token: document.getElementById('ws-fb-verify-token')?.textContent || 'agentmesh-fb-verify',
        auto_reply: true,
      });
      showToast(res.config?.has_page_token ? `Đã kết nối Fanpage (${res.config.token_hint})` : 'Đã lưu cấu hình Messenger', 'ok');
      await refreshAll();
    } catch (err) {
      showToast(err.message, 'err');
    }
  });
  document.getElementById('ws-fb-sim-btn')?.addEventListener('click', async () => {
    const out = document.getElementById('ws-fb-sim-out');
    const simText = (document.getElementById('ws-fb-sim-input')?.value || '').trim() || 'Cho mình xem bảng giá sản phẩm nhé!';
    if (out) out.textContent = 'Đang gửi sự kiện Messenger giả lập...';
    try {
      const res = await apiPost('/api/v1/webhooks/facebook', {
        object: 'page',
        entry: [{
          messaging: [{
            sender: { id: 'fb-psid-9901' },
            message: { text: simText },
          }],
        }],
      });
      if (out) {
        out.textContent = `📥 Khách Messenger inbox: "${simText}"\n📤 Bot tự động trả lời Fanpage:\n\n${res.reply}\n\n[Trạng thái gửi Meta API: ${res.facebook_delivery?.mode || (res.facebook_delivery?.delivered ? 'Đã gửi thật' : 'Dry-run')}]`;
      }
      renderSimMedia('ws-fb-sim-media', res.attachments);
      showToast('Bot đã xử lý tin nhắn Facebook Messenger!', 'ok');
      await refreshAll();
    } catch (err) {
      if (out) out.textContent = `Lỗi: ${err.message}`;
      showToast(err.message, 'err');
    }
  });

  document.getElementById('ws-copy-tg-hook-btn')?.addEventListener('click', async () => {
    await copyTextSafe(document.getElementById('ws-tg-webhook-url')?.textContent || '');
    showToast('Đã copy Webhook Telegram!', 'ok');
  });
  document.getElementById('ws-tg-save-btn')?.addEventListener('click', async () => {
    try {
      const res = await apiPost('/api/v1/integrations/telegram', {
        bot_token: document.getElementById('ws-tg-token')?.value || null,
        bot_username: '',
        secret_token: 'agentmesh-tg-secret',
        auto_reply: true,
      });
      const regOk = res.webhook_registration?.registered;
      showToast(
        regOk ? 'Đã lưu Bot Token & Tự gắn Webhook Telegram thành công!' : `Đã lưu Bot Token (${res.config?.token_hint || 'ok'})`,
        'ok'
      );
      await refreshAll();
    } catch (err) {
      showToast(err.message, 'err');
    }
  });
  document.getElementById('ws-tg-sim-btn')?.addEventListener('click', async () => {
    const out = document.getElementById('ws-tg-sim-out');
    const simText = (document.getElementById('ws-tg-sim-input')?.value || '').trim() || 'Cho mình xem bảng giá sản phẩm nhé!';
    if (out) out.textContent = 'Đang gửi sự kiện Telegram giả lập...';
    try {
      const res = await apiPost('/api/v1/webhooks/telegram', {
        update_id: Date.now(),
        message: {
          chat: { id: 88001122 },
          from: { first_name: 'Khách Telegram' },
          text: simText,
        },
      });
      if (out) {
        out.textContent = `📥 Khách nhắn trên Telegram: "${simText}"\n📤 Bot tự động trả lời Telegram:\n\n${res.reply}\n\n[Trạng thái Telegram sendMessage: ${res.telegram_delivery?.mode || (res.telegram_delivery?.delivered ? 'Đã gửi thật' : 'Dry-run')}]`;
      }
      renderSimMedia('ws-tg-sim-media', res.attachments);
      showToast('Bot đã xử lý tin nhắn Telegram!', 'ok');
      await refreshAll();
    } catch (err) {
      if (out) out.textContent = `Lỗi: ${err.message}`;
      showToast(err.message, 'err');
    }
  });

  document.getElementById('ws-copy-iframe-btn')?.addEventListener('click', async () => {
    await copyTextSafe(document.getElementById('ws-iframe-code')?.textContent || '');
    showToast('Đã copy mã nhúng iframe', 'ok');
  });

  document.getElementById('ct-add-btn')?.addEventListener('click', async () => {
    try {
      const payload = {
        name: document.getElementById('ct-name')?.value || '',
        description: document.getElementById('ct-desc')?.value || 'Custom Enterprise REST API',
        method: document.getElementById('ct-method')?.value || 'GET',
        url_template: document.getElementById('ct-url')?.value || '',
        required_scope: document.getElementById('ct-scope')?.value || 'read:*',
        requires_approval: Boolean(document.getElementById('ct-approval')?.checked),
        sample_args: {},
      };
      const res = await apiPost('/api/v1/custom-tools', payload);
      showToast(`Đã biến API thành MCP Tool: ${res.tool.name}`, 'ok');
      await refreshAll();
    } catch (err) {
      showToast(`Không thể đăng ký MCP tool: ${err.message}`, 'err');
    }
  });

  // Dual-Mode Switcher (Chủ Shop vs Kỹ sư / CTO) & Shop Profile save
  function applyAppMode(mode) {
    const next = mode === 'engineer' ? 'engineer' : 'business';
    document.body.dataset.appMode = next;
    document.querySelectorAll('.mode-btn[data-app-mode]').forEach((b) => {
      b.classList.toggle('active', b.dataset.appMode === next);
    });
    try { localStorage.setItem('am_mode', next); } catch (_) {}
  }

  document.querySelectorAll('.mode-btn[data-app-mode]').forEach((b) => {
    b.addEventListener('click', () => {
      applyAppMode(b.dataset.appMode);
      if (b.dataset.appMode === 'business') {
        const curActive = document.querySelector('.view.active')?.id;
        if (['view-mcp', 'view-a2a', 'view-adapters', 'view-traces', 'view-governance', 'view-voice'].includes(curActive)) {
          switchView('workspace');
        }
      }
    });
  });

  document.getElementById('ws-profile-save-btn')?.addEventListener('click', async () => {
    try {
      const shop_name = document.getElementById('ws-shop-name')?.value || '';
      const hotline = document.getElementById('ws-shop-hotline')?.value || '';
      let existing = window.__amShopProfile;
      if (!existing) {
        try { existing = await apiGet('/api/v1/workspace/profile'); } catch (_) { existing = {}; }
      }
      const saved = await apiPost('/api/v1/workspace/profile', {
        shop_name,
        tagline: (existing?.tagline || '').trim() || 'Tư vấn & Đặt hàng 24/7',
        hotline,
        greeting: existing?.greeting || '',
        accent_color: existing?.accent_color || '#0284c7',
        active_preset: window.__amActivePreset || existing?.active_preset || '',
      });
      window.__amShopProfile = saved;
      showToast(`Đã cập nhật tên Shop: ${saved.shop_name}`, 'ok');
      await refreshAll();
    } catch (err) {
      showToast(err.message, 'err');
    }
  });

  // URL ?view=, ?theme=, and ?lang= deep-link & initial load
  const qs = new URLSearchParams(window.location.search);
  const initialTheme = qs.get('theme');
  let storedTheme = 'light';
  try { storedTheme = localStorage.getItem('am_theme') || 'light'; } catch (_) {}
  applyAppTheme(initialTheme === 'light' || initialTheme === 'dark' ? initialTheme : storedTheme);
  const qsLang = qs.get('lang');
  let storedLang = 'vi';
  try { storedLang = localStorage.getItem('am_lang') || 'vi'; } catch (_) {}
  applyLanguage(qsLang === 'en' || qsLang === 'vi' ? qsLang : storedLang);
  const initialView = qs.get('view');
  let storedMode = 'business';
  try { storedMode = localStorage.getItem('am_mode') || 'business'; } catch (_) {}
  const engViews = ['mcp', 'a2a', 'adapters', 'traces', 'governance', 'voice'];
  applyAppMode(engViews.includes(initialView) ? 'engineer' : storedMode);
  if (initialView) {
    switchView(initialView);
  } else {
    switchView(storedMode === 'engineer' ? 'overview' : 'workspace');
  }
  refreshAll();
})();
