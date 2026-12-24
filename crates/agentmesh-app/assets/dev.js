/* AgentMesh-RS v0.113.0 — Independent Pure-Rust MCP Security Gateway (/dev) */
(() => {
  const $ = (id) => document.getElementById(id);
  const esc = (s) =>
    String(s ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');

  let allTools = [];

  function showToast(msg, type = 'info') {
    const region = $('toast-region');
    if (!region) return;
    while (region.children.length >= 3) region.firstElementChild?.remove();
    const el = document.createElement('div');
    el.className = `toast toast-${type}`;
    el.textContent = msg;
    region.appendChild(el);
    setTimeout(() => el.remove(), 3400);
  }

  async function apiJson(path, opts = {}) {
    const res = await fetch(path, {
      ...opts,
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json', ...(opts.headers || {}) },
    });
    if (res.status === 401) {
      $('auth-overlay').hidden = false;
      throw new Error('Authentication required');
    }
    const txt = await res.text();
    let data = {};
    try { data = txt ? JSON.parse(txt) : {}; } catch { data = { error: txt }; }
    if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
    return data;
  }

  function switchView(v) {
    const valid = ['studio', 'playground', 'security'];
    const target = valid.includes(v) ? v : 'studio';
    document.querySelectorAll('.dev-section').forEach((s) => { s.hidden = s.id !== `dev-${target}`; });
    MeshUI.updateNavigation('devView', target);
    const drawer = $('dev-drawer');
    if (drawer?.open) drawer.close();
    const url = new URL(location.href);
    url.searchParams.set('view', target);
    history.replaceState(null, '', url);
  }

  function renderToolsList() {
    const q = ($('tool-search').value || '').trim().toLowerCase();
    const filtered = allTools.filter((t) => !q || t.name.toLowerCase().includes(q) || (t.description || '').toLowerCase().includes(q));
    $('tool-list').innerHTML = filtered
      .map(
        (t) => `<button type="button" class="tool-card" data-pick-tool="${esc(t.name)}">
          <strong>${esc(t.name)}</strong>
          <span>${esc(t.description || '')}</span>
          <div style="margin-top:5px"><span class="badge-chip">${esc(t.required_scope || 'read:*')}</span></div>
        </button>`
      )
      .join('');
  }

  function renderCustomTools(tools) {
    const tbody = $('ct-tbody');
    if (!tools.length) {
      tbody.innerHTML = `<tr><td colspan="6"><div class="empty-state">No custom REST-to-MCP tools registered yet.</div></td></tr>`;
      return;
    }
    tbody.innerHTML = tools
      .map(
        (t) => `<tr>
          <td class="mono" style="font-weight:700">${esc(t.name)}</td>
          <td><span class="badge-chip">${esc(t.method)}</span></td>
          <td class="mono" style="font-size:11.5px;max-width:280px;overflow:hidden;text-overflow:ellipsis">${esc(t.url_template)}</td>
          <td><span class="badge-chip">${esc(t.required_scope)}</span></td>
          <td>${t.requires_approval ? '<span class="badge-chip badge-amber">HITL</span>' : '<span class="badge-chip badge-green">Direct</span>'}</td>
          <td>
            <div class="action-row">
              <button type="button" class="btn-subtle btn-sm" data-test-ct="${esc(t.name)}">Test</button>
              <button type="button" class="btn-danger btn-sm" data-del-ct="${esc(t.name)}">Delete</button>
            </div>
          </td>
        </tr>`
      )
      .join('');
  }

  function renderInspector(calls) {
    const box = $('inspector-list');
    if (!calls.length) {
      box.innerHTML = `<div class="empty-state">No MCP calls recorded yet.</div>`;
      return;
    }
    box.innerHTML = calls
      .slice(0, 12)
      .map(
        (c) => `<div class="row-card">
          <div class="row-top">
            <strong class="mono">${esc(c.target || c.method)}</strong>
            <div class="action-row">
              <span class="badge-chip">${esc(c.profile || '')}</span>
              <span class="badge-chip ${c.ok ? 'badge-green' : 'badge-red'}">${c.ok ? 'OK' : 'ERR'}</span>
              <span style="font-size:11.5px;color:var(--muted)">${esc(c.duration_ms ?? 0)}ms</span>
            </div>
          </div>
        </div>`
      )
      .join('');
  }

  function renderSecurity(audit, keys, rl) {
    $('sec-chain-state').textContent = audit.chain_valid ? 'VALID ✓' : 'BROKEN!';
    $('sec-chain-state').style.color = audit.chain_valid ? 'var(--green)' : '#dc2626';
    $('sec-audit-count').textContent = audit.total_entries ?? 0;
    $('sec-rl-rpm').textContent = rl.rpm_limit ?? '—';
    $('sec-rl-ab').textContent = `${rl.total_allowed ?? 0} / ${rl.total_blocked ?? 0}`;

    const akList = keys.keys || [];
    $('ak-list').innerHTML = akList.length
      ? akList
          .map(
            (k) => `<div class="row-card">
              <div class="row-top">
                <div><strong class="mono">${esc(k.id)}</strong> <span class="mono" style="font-size:11.5px;color:var(--muted)">${esc(k.prefix)}...</span></div>
                <div class="action-row">
                  <span class="badge-chip">${esc(k.role)}</span>
                  <button type="button" class="btn-danger btn-sm" data-del-ak="${esc(k.id)}">Revoke &amp; Delete</button>
                </div>
              </div>
            </div>`
          )
          .join('')
      : `<div class="empty-state">No API keys issued yet.</div>`;

    const events = audit.events || [];
    $('audit-list').innerHTML = events.length
      ? events
          .slice(0, 18)
          .map(
            (ev) => `<div class="row-card">
              <div class="row-top">
                <strong class="mono">#${ev.seq} · ${esc(ev.action)} → ${esc(ev.target)}</strong>
                <div class="action-row">
                  <span class="badge-chip">${esc(ev.actor)}</span>
                  <span class="badge-chip ${ev.outcome === 'ok' ? 'badge-green' : 'badge-amber'}">${esc(ev.outcome)}</span>
                </div>
              </div>
              <div class="row-meta mono" style="font-size:11px;word-break:break-all">hash: ${esc((ev.entry_hash || '').slice(0, 32))}…</div>
            </div>`
          )
          .join('')
      : `<div class="empty-state">Audit log is empty.</div>`;
  }

  async function refreshAll() {
    try {
      const auth = await fetch('./api/v1/auth/status', { credentials: 'same-origin' }).then((r) => r.json());
      if (auth.enabled && !auth.authenticated) {
        $('auth-overlay').hidden = false;
        return;
      }
      const [toolsRes, ctRes, inspRes, auditRes, akRes, rlRes] = await Promise.all([
        apiJson('./api/v1/mcp/tools'),
        apiJson('./api/v1/custom-tools'),
        apiJson('./api/v1/mcp/inspector'),
        apiJson('./api/v1/audit/recent'),
        apiJson('./api/v1/dev/apikeys'),
        apiJson('./api/v1/dev/ratelimit'),
      ]);
      allTools = toolsRes.tools || [];
      $('dev-tool-count').textContent = `${allTools.length} tools`;
      renderToolsList();
      renderCustomTools(ctRes.tools || []);
      renderInspector(inspRes.calls || []);
      renderSecurity(auditRes, akRes, rlRes);
    } catch (err) {
      if (String(err.message).includes('Authentication')) return;
      showToast(err.message || 'Load error', 'error');
    }
  }

  document.querySelectorAll('[data-dev-view]').forEach((b) => b.addEventListener('click', () => switchView(b.dataset.devView)));
  document.querySelectorAll('[data-close-dialog]').forEach((b) => b.addEventListener('click', () => $(b.dataset.closeDialog)?.close()));
  $('dev-mobile-btn').onclick = () => $('dev-drawer').showModal();
  $('dev-theme-btn').onclick = () => {
    const next = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
    document.documentElement.dataset.theme = next;
    MeshUI.savePreference('am_theme', next);
  };
  $('tool-search').oninput = renderToolsList;

  $('ct-form').onsubmit = async (e) => {
    e.preventDefault();
    try {
      await apiJson('./api/v1/custom-tools', {
        method: 'POST',
        body: JSON.stringify({
          name: $('ct-name').value.trim(),
          method: $('ct-method').value,
          url_template: $('ct-url').value.trim(),
          description: $('ct-desc').value.trim(),
          required_scope: $('ct-scope').value,
          requires_approval: $('ct-approval').checked,
        }),
      });
      $('ct-form').reset();
      showToast('Custom MCP tool registered!', 'success');
      refreshAll();
    } catch (err) { showToast(err.message, 'error'); }
  };

  $('pg-form').onsubmit = async (e) => {
    e.preventDefault();
    let parsedArgs = {};
    try { parsedArgs = JSON.parse($('pg-args').value || '{}'); } catch {
      showToast('Arguments must be valid JSON', 'error');
      return;
    }
    try {
      const res = await apiJson('./mcp', {
        method: 'POST',
        headers: { 'X-MCP-Profile': $('pg-profile').value },
        body: JSON.stringify({
          jsonrpc: '2.0',
          id: Date.now(),
          method: 'tools/call',
          params: { name: $('pg-tool-name').value.trim(), arguments: parsedArgs },
        }),
      });
      $('pg-output').textContent = JSON.stringify(res, null, 2);
      refreshAll();
    } catch (err) { showToast(err.message, 'error'); }
  };

  $('pg-list-btn').onclick = async () => {
    try {
      const res = await apiJson('./mcp', {
        method: 'POST',
        headers: { 'X-MCP-Profile': $('pg-profile').value },
        body: JSON.stringify({ jsonrpc: '2.0', id: Date.now(), method: 'tools/list' }),
      });
      $('pg-output').textContent = JSON.stringify(res, null, 2);
    } catch (err) { showToast(err.message, 'error'); }
  };

  $('open-cfg-btn').onclick = async () => {
    try {
      const cfg = await apiJson('./api/v1/mcp/configs');
      const httpStr = JSON.stringify(cfg.http_cursor_windsurf_antigravity, null, 2);
      const stdioStr = JSON.stringify(cfg.stdio_claude_desktop, null, 2);
      $('cfg-http-pre').textContent = httpStr;
      $('cfg-stdio-pre').textContent = stdioStr;
      $('copy-http-cfg').onclick = () => MeshUI.copyCode($('cfg-http-pre'));
      $('copy-stdio-cfg').onclick = () => MeshUI.copyCode($('cfg-stdio-pre'));
      $('mcp-config-dialog').showModal();
    } catch (err) { showToast(err.message, 'error'); }
  };

  $('verify-chain-btn').onclick = async () => {
    try {
      const res = await apiJson('./api/v1/audit/verify', { method: 'POST', body: '{}' });
      showToast(res.chain_valid ? `Hash chain valid (${res.entries_verified} entries)` : 'Hash chain integrity failed!', res.chain_valid ? 'success' : 'error');
      refreshAll();
    } catch (err) { showToast(err.message, 'error'); }
  };

  $('ak-form').onsubmit = async (e) => {
    e.preventDefault();
    try {
      const res = await apiJson('./api/v1/dev/apikeys', {
        method: 'POST',
        body: JSON.stringify({ id: $('ak-id').value.trim(), role: $('ak-role').value }),
      });
      $('ak-new-token').textContent = res.token;
      $('ak-new-banner').hidden = false;
      $('ak-copy-btn').onclick = () => MeshUI.copyCode($('ak-new-token'));
      $('ak-id').value = '';
      showToast('API key issued (stored SHA-256 hashed)!', 'success');
      refreshAll();
    } catch (err) { showToast(err.message, 'error'); }
  };

  $('dev-login-form').onsubmit = async (e) => {
    e.preventDefault();
    $('dev-login-err').hidden = true;
    try {
      await apiJson('./api/v1/auth/login', { method: 'POST', body: JSON.stringify({ password: $('dev-login-pw').value }) });
      $('auth-overlay').hidden = true;
      refreshAll();
    } catch (err) {
      $('dev-login-err').textContent = err.message;
      $('dev-login-err').hidden = false;
    }
  };

  document.body.addEventListener('click', async (e) => {
    const pick = e.target.closest('[data-pick-tool]');
    if (pick) {
      $('pg-tool-name').value = pick.dataset.pickTool;
      showToast(`Selected ${pick.dataset.pickTool}`, 'info');
      return;
    }
    const testCt = e.target.closest('[data-test-ct]');
    if (testCt) {
      $('pg-tool-name').value = testCt.dataset.testCt;
      switchView('playground');
      return;
    }
    const delCt = e.target.closest('[data-del-ct]');
    if (delCt) {
      try {
        await apiJson(`./api/v1/custom-tools/${encodeURIComponent(delCt.dataset.delCt)}`, { method: 'DELETE' });
        showToast('Deleted custom tool', 'info');
        refreshAll();
      } catch (err) { showToast(err.message, 'error'); }
      return;
    }
    const delAk = e.target.closest('[data-del-ak]');
    if (delAk) {
      try {
        await apiJson(`./api/v1/dev/apikeys/${encodeURIComponent(delAk.dataset.delAk)}`, { method: 'DELETE' });
        showToast('API key revoked & deleted', 'info');
        refreshAll();
      } catch (err) { showToast(err.message, 'error'); }
    }
  });

  const savedTheme = MeshUI.readPreference('am_theme');
  if (savedTheme) document.documentElement.dataset.theme = savedTheme;
  switchView(new URLSearchParams(location.search).get('view') || 'studio');
  refreshAll();
})();
