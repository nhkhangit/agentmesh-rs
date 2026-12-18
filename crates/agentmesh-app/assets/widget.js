(function () {
  if (typeof window === 'undefined' || typeof document === 'undefined') return;
  if (document.getElementById('agentmesh-widget-host')) return;

  const curScript = document.currentScript;
  const mode = (curScript && curScript.getAttribute('data-mode')) || 'customer';
  const docLang = (document.documentElement.lang || '').toLowerCase();
  const customLabel =
    (curScript && curScript.getAttribute('data-label')) ||
    (mode === 'guide' ? (docLang === 'en' ? 'Need help?' : 'Cần hướng dẫn?') : 'Chat với Shop');
  const shopTitle =
    (curScript && curScript.getAttribute('data-title')) ||
    (mode === 'guide' ? 'Trợ lý Hướng dẫn AgentMesh' : 'Trợ lý Khách hàng 24/7');

  function resolveBase() {
    const explicit = curScript && curScript.getAttribute('data-base-url');
    if (explicit) return explicit.replace(/\/+$/, '');
    if (curScript && curScript.src) {
      try {
        const u = new URL(curScript.src, window.location.href);
        return u.href.replace(/\/widget\.js(\?.*)?$/, '').replace(/\/+$/, '');
      } catch (_) {}
    }
    return window.location.pathname.startsWith('/agentmesh')
      ? `${window.location.origin}/agentmesh`
      : window.location.origin;
  }

  function esc(s) {
    return String(s ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  const BASE = resolveBase();
  const host = document.createElement('div');
  host.id = 'agentmesh-widget-host';
  host.style.cssText = 'position:fixed;bottom:18px;right:18px;z-index:2147483000;font-family:"Plus Jakarta Sans",system-ui,-apple-system,Segoe UI,Roboto,sans-serif;';
  document.body.appendChild(host);

  const shadow = host.attachShadow({ mode: 'open' });
  shadow.innerHTML = `
    <style>
      :host { all: initial; font-family: "Plus Jakarta Sans", system-ui, -apple-system, "Segoe UI", Roboto, sans-serif; color: #0f172a; }
      * { box-sizing: border-box; }
      .wrap { display: flex; flex-direction: column; align-items: flex-end; gap: 10px; }
      .panel {
        width: min(392px, calc(100vw - 24px));
        height: min(560px, calc(100vh - 96px));
        background: #ffffff;
        color: #0f172a;
        border: 1px solid rgba(15, 23, 42, 0.12);
        border-radius: 20px;
        box-shadow: 0 24px 54px -12px rgba(15, 23, 42, 0.28);
        display: none;
        flex-direction: column;
        overflow: hidden;
      }
      .panel.open { display: flex; }
      .panel-head {
        background: linear-gradient(135deg, #2563eb 0%, #4f46e5 100%);
        color: #ffffff;
        padding: 13px 15px;
        display: flex;
        align-items: center;
        justify-content: space-between;
        gap: 10px;
      }
      .head-title { display: flex; flex-direction: column; gap: 2px; min-width: 0; }
      .head-title strong { font-size: 14px; font-weight: 700; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
      .head-title span { font-size: 11.5px; opacity: 0.92; }
      .close-btn {
        background: rgba(255,255,255,0.2);
        color: #ffffff;
        border: 0;
        width: 32px;
        height: 32px;
        border-radius: 999px;
        cursor: pointer;
        font-size: 14px;
        display: inline-flex;
        align-items: center;
        justify-content: center;
        flex-shrink: 0;
      }
      .close-btn:hover { background: rgba(255,255,255,0.34); }
      .feed {
        flex: 1;
        overflow-y: auto;
        padding: 13px;
        display: flex;
        flex-direction: column;
        gap: 10px;
        background: #f6f8fc;
        scrollbar-width: thin;
      }
      .msg {
        max-width: 90%;
        padding: 10px 13px;
        border-radius: 14px;
        font-size: 13px;
        line-height: 1.52;
        white-space: pre-wrap;
        word-break: break-word;
      }
      .msg.bot {
        align-self: flex-start;
        background: #ffffff;
        border: 1px solid #e2e8f0;
        color: #0f172a;
        border-bottom-left-radius: 4px;
        box-shadow: 0 2px 6px rgba(15, 23, 42, 0.04);
      }
      .msg.user {
        align-self: flex-end;
        background: linear-gradient(135deg, #2563eb 0%, #4f46e5 100%);
        color: #ffffff;
        border-bottom-right-radius: 4px;
      }
      .actions-row, .chips-row { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 7px; }
      .action-btn {
        background: linear-gradient(135deg, #2563eb 0%, #4f46e5 100%);
        color: #ffffff;
        border: 0;
        border-radius: 9px;
        padding: 7px 11px;
        font-size: 12px;
        font-weight: 600;
        cursor: pointer;
        text-decoration: none;
        display: inline-flex;
        align-items: center;
        gap: 4px;
      }
      .action-btn:hover { filter: brightness(1.08); }
      .chip-btn {
        background: #eef2ff;
        color: #3730a3;
        border: 1px solid #c7d2fe;
        border-radius: 999px;
        padding: 6px 10px;
        font-size: 11.5px;
        font-weight: 600;
        cursor: pointer;
        text-align: left;
      }
      .chip-btn:hover { background: #e0e7ff; }
      .compose {
        padding: 10px;
        background: #ffffff;
        border-top: 1px solid #e2e8f0;
        display: flex;
        gap: 7px;
      }
      .compose input {
        flex: 1;
        border: 1px solid #cbd5e1;
        border-radius: 10px;
        padding: 8px 11px;
        font-size: 13px;
        color: #0f172a;
        background: #ffffff;
        min-width: 0;
      }
      .compose input:focus { outline: 2px solid #2563eb; border-color: #2563eb; }
      .compose button {
        background: linear-gradient(135deg, #2563eb 0%, #4f46e5 100%);
        color: #ffffff;
        border: 0;
        border-radius: 10px;
        padding: 8px 14px;
        font-size: 13px;
        font-weight: 600;
        cursor: pointer;
        white-space: nowrap;
      }
      .launcher-row { display: flex; gap: 8px; align-items: center; }
      .launcher {
        min-height: 46px;
        padding: 0 17px;
        border-radius: 999px;
        border: 1px solid rgba(255,255,255,0.22);
        background: linear-gradient(135deg, #2563eb 0%, #4f46e5 100%);
        color: #ffffff;
        font-size: 13.5px;
        font-weight: 700;
        cursor: pointer;
        display: inline-flex;
        align-items: center;
        gap: 8px;
        box-shadow: 0 12px 28px -6px rgba(37, 99, 235, 0.5);
        white-space: nowrap;
        transition: transform 140ms ease, filter 140ms ease;
      }
      .launcher:hover { filter: brightness(1.08); transform: translateY(-1px); }
      .launcher:active { transform: scale(0.98); }
      .launcher svg { flex-shrink: 0; }
      iframe { width: 100%; height: 100%; border: 0; flex: 1; background: #ffffff; }
      @media (prefers-reduced-motion: reduce) { * { transition: none !important; animation: none !important; } }
    </style>
    <div class="wrap">
      <section class="panel" id="am-panel" role="dialog" aria-label="${esc(shopTitle)}">
        <div class="panel-head">
          <div class="head-title">
            <strong id="am-panel-title">${esc(shopTitle)}</strong>
            <span id="am-panel-sub">${mode === 'guide' ? 'Bấm 1 câu hỏi gợi ý — không cần gõ' : 'Trả lời tức thì từ dữ liệu Shop'}</span>
          </div>
          <button type="button" class="close-btn" id="am-close-btn" aria-label="Đóng">✕</button>
        </div>
        <div id="am-body" style="display:flex;flex-direction:column;flex:1;min-height:0;"></div>
      </section>
      <div class="launcher-row">
        <button type="button" class="launcher" id="am-launcher" aria-expanded="false" aria-controls="am-panel">
          <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/></svg>
          <span id="am-launcher-label">${esc(customLabel)}</span>
        </button>
      </div>
    </div>
  `;

  const panel = shadow.getElementById('am-panel');
  const body = shadow.getElementById('am-body');
  const launcher = shadow.getElementById('am-launcher');
  const closeBtn = shadow.getElementById('am-close-btn');
  const panelTitle = shadow.getElementById('am-panel-title');
  const panelSub = shadow.getElementById('am-panel-sub');

  let activePanelMode = null;

  function renderCustomerIframe() {
    panelTitle.textContent = mode === 'guide' ? 'Xem thử Bong bóng Chat Khách' : shopTitle;
    panelSub.textContent = 'Đang tải thông tin cửa hàng...';
    body.innerHTML = `<iframe src="${BASE}/chat?embed=1" title="Khung Chat Khách Hàng"></iframe>`;
    activePanelMode = 'customer';
    panel.classList.add('open');
    launcher.setAttribute('aria-expanded', 'true');
    fetch(`${BASE}/api/v1/workspace/profile`)
      .then((r) => (r.ok ? r.json() : null))
      .then((p) => {
        if (!p || activePanelMode !== 'customer') return;
        panelTitle.textContent = mode === 'guide' ? `Xem thử: ${p.shop_name}` : p.shop_name;
        panelSub.textContent = p.hotline ? `Hotline: ${p.hotline} · Trả lời tức thì` : 'Trả lời tức thì từ dữ liệu Shop';
      })
      .catch(() => {});
  }

  let guideFeed = null;
  let guideBooted = false;

  function handleGuideAction(act) {
    if (act.trigger === 'preview-widget') {
      renderCustomerIframe();
      return;
    }
    if (act.view && typeof window.agentmeshJumpView === 'function') {
      window.agentmeshJumpView(act.view, act.trigger || null);
      closePanel();
      return;
    }
    if (act.href && act.href !== '#') {
      window.location.href = act.href;
    }
  }

  function appendGuideBot(data) {
    const wrap = document.createElement('div');
    wrap.className = 'msg bot';
    wrap.innerHTML = `<div>${esc(data.reply)}</div>`;
    if (Array.isArray(data.actions) && data.actions.length) {
      const aRow = document.createElement('div');
      aRow.className = 'actions-row';
      data.actions.forEach((act) => {
        const b = document.createElement('button');
        b.type = 'button';
        b.className = 'action-btn';
        b.textContent = act.label;
        b.addEventListener('click', () => handleGuideAction(act));
        aRow.appendChild(b);
      });
      wrap.appendChild(aRow);
    }
    if (Array.isArray(data.quick_replies) && data.quick_replies.length) {
      const cRow = document.createElement('div');
      cRow.className = 'chips-row';
      data.quick_replies.forEach((q) => {
        const c = document.createElement('button');
        c.type = 'button';
        c.className = 'chip-btn';
        c.textContent = q;
        c.addEventListener('click', () => askGuide(q));
        cRow.appendChild(c);
      });
      wrap.appendChild(cRow);
    }
    guideFeed.appendChild(wrap);
    guideFeed.scrollTop = guideFeed.scrollHeight;
  }

  async function askGuide(text) {
    const trimmed = String(text || '').trim();
    if (!trimmed || !guideFeed) return;
    const u = document.createElement('div');
    u.className = 'msg user';
    u.textContent = trimmed;
    guideFeed.appendChild(u);
    guideFeed.scrollTop = guideFeed.scrollHeight;
    try {
      const resp = await fetch(`${BASE}/api/v1/guide-chat`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ message: trimmed }),
      });
      const data = await resp.json();
      appendGuideBot(data);
    } catch (err) {
      appendGuideBot({
        reply: 'Không thể kết nối máy chủ hướng dẫn lúc này: ' + err.message,
        actions: [],
        quick_replies: ['Bắt đầu nhanh trong 3 Click'],
      });
    }
  }

  function renderGuideUi() {
    panelTitle.textContent = 'Trợ lý Hướng dẫn AgentMesh';
    panelSub.textContent = 'Bấm 1 câu hỏi gợi ý bên dưới (không cần gõ)';
    if (!guideBooted || !guideFeed || activePanelMode !== 'guide') {
      body.innerHTML = `
        <div class="feed" id="am-guide-feed"></div>
        <form class="compose" id="am-guide-form">
          <input type="text" id="am-guide-input" placeholder="Hoặc gõ câu hỏi của bạn..." autocomplete="off" />
          <button type="submit">Hỏi</button>
        </form>
      `;
      guideFeed = shadow.getElementById('am-guide-feed');
      const form = shadow.getElementById('am-guide-form');
      const input = shadow.getElementById('am-guide-input');
      form.addEventListener('submit', (e) => {
        e.preventDefault();
        const val = input.value;
        input.value = '';
        askGuide(val);
      });
      appendGuideBot({
        reply:
          'Chào bạn! Mình là Trợ lý Hướng dẫn dùng AgentMesh-RS.\nBạn muốn biết gắn bot lên Zalo, Facebook Messenger, Telegram hay cách nạp sản phẩm nhanh bằng 3 Click? Bấm 1 câu bên dưới nhé:',
        actions: [],
        quick_replies: [
          'Không có website dùng Zalo sao?',
          'Gắn lên Facebook Messenger sao?',
          'Gắn lên Telegram thì sao?',
          'Nhúng lên WordPress thì sao?',
          'Cách thêm sản phẩm không cần gõ?',
        ],
      });
      guideBooted = true;
    }
    activePanelMode = 'guide';
    panel.classList.add('open');
    launcher.setAttribute('aria-expanded', 'true');
  }

  function closePanel() {
    panel.classList.remove('open');
    activePanelMode = null;
    launcher.setAttribute('aria-expanded', 'false');
    launcher.focus();
  }

  launcher.addEventListener('click', () => {
    if (panel.classList.contains('open')) {
      closePanel();
    } else if (mode === 'guide') {
      renderGuideUi();
    } else {
      renderCustomerIframe();
    }
  });

  closeBtn.addEventListener('click', closePanel);
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape' && panel.classList.contains('open')) closePanel();
  });

  window.AgentMeshWidget = {
    openCustomerPreview: renderCustomerIframe,
    closeCustomerPreview: closePanel,
    openGuide: renderGuideUi,
    closeGuide: closePanel,
    shadowRoot: shadow,
  };
})();
