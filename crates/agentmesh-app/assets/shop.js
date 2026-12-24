/* AgentMesh-RS v0.113.0 — Clean Shop Owner App (/app) */
(() => {
  const $ = (id) => document.getElementById(id);
  const esc = (s) =>
    String(s ?? '')
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');

  const MAX_UPLOAD_BYTES = 3 * 1024 * 1024;
  const CHANNEL_LABELS = {
    web_chat: 'Web Chat',
    chat: 'Web Chat',
    zalo_oa: 'Zalo OA',
    facebook_messenger: 'Messenger',
    telegram: 'Telegram',
  };
  const STATUS_LABELS = {
    moi: 'Đơn mới',
    da_goi: 'Đã gọi',
    hoan_tat: 'Hoàn tất',
    huy: 'Đã hủy',
  };

  const I18N = {
    vi: {
      top_open_chat: 'Xem Khung Chat ↗',
      rail_heading: 'QUẢN LÝ CỬA HÀNG',
      nav_catalog: 'Sản phẩm & Quy định',
      nav_channels: 'Kênh bán hàng',
      nav_orders: 'Đơn hàng & Tin nhắn',
      nav_approvals: 'Chờ duyệt',
      nav_settings: 'Cài đặt',
      link_dev_portal: 'Cổng Kỹ thuật / MCP →',
      link_docs: 'Hướng dẫn sử dụng',
      link_home: 'Trang giới thiệu',
      btn_logout: 'Đăng xuất',
      cat_title: 'Sản phẩm & Quy định',
      cat_sub: 'Quản lý bảng giá, hình ảnh và chính sách mà Trợ lý AI dùng để tư vấn khách hàng.',
      preset_fashion: 'Mẫu: Shop Thời Trang',
      preset_coffee: 'Mẫu: Quán Cà Phê / F&B',
      preset_spa: 'Mẫu: Spa & Thẩm mỹ',
      preset_b2b: 'Mẫu: Doanh nghiệp B2B',
      btn_switch_preset: 'Áp dụng mẫu',
      tab_products: 'Sản phẩm',
      tab_policies: 'Quy định & FAQ',
      btn_add_prod: '+ Thêm sản phẩm',
      btn_import_csv: 'Nhập CSV',
      btn_sample_csv: 'Tải CSV mẫu',
      btn_add_policy: '+ Thêm quy định / FAQ',
      th_img: 'Ảnh',
      th_product: 'Sản phẩm',
      th_price: 'Giá bán',
      th_stock: 'Tồn kho',
      th_category: 'Danh mục',
      th_actions: 'Thao tác',
      ch_title: 'Kênh bán hàng',
      ch_sub: 'Kết nối Trợ lý AI với nơi khách hàng đang nhắn tin. Chạy thử ngay không ảnh hưởng token thật.',
      ord_title: 'Đơn hàng & Tin nhắn',
      ord_sub: 'Theo dõi đơn khách đặt và toàn bộ hội thoại hỏi — đáp từ Web, Zalo, Messenger, Telegram.',
      btn_export_csv: 'Xuất CSV',
      stat_total_orders: 'Tổng đơn',
      stat_new_orders: 'Đơn mới chờ gọi',
      stat_revenue: 'Tổng giá trị đơn',
      stat_chats: 'Lượt tư vấn',
      tab_orders: 'Đơn đặt hàng',
      tab_messages: 'Lịch sử hội thoại',
      filter_all: 'Tất cả trạng thái',
      st_moi: 'Đơn mới',
      st_da_goi: 'Đã gọi xác nhận',
      st_hoan_tat: 'Hoàn tất',
      st_huy: 'Đã hủy',
      th_order_id: 'Mã đơn',
      th_customer: 'Khách hàng',
      th_item_qty: 'Sản phẩm & SL',
      th_total: 'Tổng tiền',
      th_status: 'Trạng thái',
      app_title: 'Chờ duyệt',
      app_sub: 'Các yêu cầu giảm giá >10%, hoàn tiền hoặc bồi thường do AI tạm dừng chờ bạn quyết định.',
      set_title: 'Cài đặt cửa hàng',
      set_sub: 'Chỉnh thông tin thương hiệu, kết nối AI riêng (mã hóa AES-256) và mật khẩu quản trị.',
      set_profile_head: 'Thông tin Shop & Lời chào',
      lbl_shop_name: 'Tên Shop',
      lbl_hotline: 'Hotline / Zalo',
      lbl_tagline: 'Mô tả ngắn',
      lbl_greeting: 'Lời chào mở đầu trên Khung Chat',
      lbl_color: 'Màu thương hiệu',
      btn_save_profile: 'Lưu thông tin Shop',
      set_ai_head: 'AI Engine (Tùy chọn BYOK)',
      lbl_provider: 'Nhà cung cấp',
      lbl_model: 'Model',
      lbl_base_url: 'Base URL (tùy chọn)',
      lbl_api_key: 'API Key (mã hóa AES-256 trên đĩa)',
      btn_save_ai: 'Lưu cấu hình AI',
      set_auth_head: 'Bảo mật quản trị (Mật khẩu Admin)',
      set_auth_desc: 'Khi đặt mật khẩu, mọi người lạ không thể xem SĐT đơn hàng, sửa bảng giá hay đổi token Zalo/Messenger/Telegram. Mặc định để trống khi dùng thử cục bộ.',
      btn_set_pw: 'Đặt mật khẩu',
      btn_clear_pw: 'Gỡ mật khẩu',
    },
    en: {
      top_open_chat: 'Open Shop Chat ↗',
      rail_heading: 'SHOP MANAGEMENT',
      nav_catalog: 'Products & Policies',
      nav_channels: 'Sales Channels',
      nav_orders: 'Orders & Messages',
      nav_approvals: 'Approvals',
      nav_settings: 'Settings',
      link_dev_portal: 'Dev / MCP Gateway →',
      link_docs: 'Documentation',
      link_home: 'Overview',
      btn_logout: 'Sign out',
      cat_title: 'Products & Policies',
      cat_sub: 'Manage catalog prices, photos, and FAQ rules your AI assistant uses to reply to shoppers.',
      preset_fashion: 'Preset: Fashion Shop',
      preset_coffee: 'Preset: Coffee / F&B',
      preset_spa: 'Preset: Spa & Clinic',
      preset_b2b: 'Preset: B2B Enterprise',
      btn_switch_preset: 'Apply preset',
      tab_products: 'Products',
      tab_policies: 'Policies & FAQ',
      btn_add_prod: '+ Add product',
      btn_import_csv: 'Import CSV',
      btn_sample_csv: 'Sample CSV',
      btn_add_policy: '+ Add policy / FAQ',
      th_img: 'Photo',
      th_product: 'Product',
      th_price: 'Price',
      th_stock: 'Stock',
      th_category: 'Category',
      th_actions: 'Actions',
      ch_title: 'Sales Channels',
      ch_sub: 'Connect your AI assistant where customers message you. Test safely without touching live tokens.',
      ord_title: 'Orders & Messages',
      ord_sub: 'Track shopper orders and full Q&A conversations from Web, Zalo, Messenger, and Telegram.',
      btn_export_csv: 'Export CSV',
      stat_total_orders: 'Total orders',
      stat_new_orders: 'New orders',
      stat_revenue: 'Total value',
      stat_chats: 'Conversations',
      tab_orders: 'Orders',
      tab_messages: 'Chat history',
      filter_all: 'All statuses',
      st_moi: 'New',
      st_da_goi: 'Called',
      st_hoan_tat: 'Completed',
      st_huy: 'Cancelled',
      th_order_id: 'Order ID',
      th_customer: 'Customer',
      th_item_qty: 'Item & Qty',
      th_total: 'Total',
      th_status: 'Status',
      app_title: 'Approvals',
      app_sub: 'Discount (>10%), refund, or compensation requests paused by AI waiting for your decision.',
      set_title: 'Shop Settings',
      set_sub: 'Configure branding, encrypted BYOK AI key (AES-256), and optional admin password.',
      set_profile_head: 'Shop Profile & Greeting',
      lbl_shop_name: 'Shop Name',
      lbl_hotline: 'Hotline / Zalo',
      lbl_tagline: 'Short tagline',
      lbl_greeting: 'Welcome greeting in Chat',
      lbl_color: 'Brand color',
      btn_save_profile: 'Save profile',
      set_ai_head: 'AI Engine (Optional BYOK)',
      lbl_provider: 'Provider',
      lbl_model: 'Model',
      lbl_base_url: 'Base URL (optional)',
      lbl_api_key: 'API Key (AES-256 encrypted on disk)',
      btn_save_ai: 'Save AI config',
      set_auth_head: 'Admin Security (Password Lock)',
      set_auth_desc: 'When set, strangers cannot view customer phone numbers, edit prices, or change channel tokens. Leave empty for local trial.',
      btn_set_pw: 'Set password',
      btn_clear_pw: 'Remove password',
    },
  };

  let lang = 'vi';
  let state = {
    catalog: [],
    policies: [],
    orders: [],
    logs: [],
    hitl: [],
    profile: null,
    zalo: null,
    fb: null,
    tg: null,
    editingSku: null,
    simChannel: 'zalo',
  };

  function resolveUrl(u) {
    if (!u) return '';
    if (/^https?:\/\//i.test(u) || u.startsWith('data:')) return u;
    return u.startsWith('/') ? `.${u}` : u;
  }
  function fmtVnd(n) {
    return `${Number(n || 0).toLocaleString('vi-VN')}đ`;
  }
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
      throw new Error('Cần đăng nhập quản trị');
    }
    const text = await res.text();
    let data = null;
    try { data = text ? JSON.parse(text) : {}; } catch { data = { error: text }; }
    if (!res.ok) throw new Error(data.error || `HTTP ${res.status}`);
    return data;
  }

  function applyLang(next) {
    lang = next === 'en' ? 'en' : 'vi';
    MeshUI.savePreference('am_lang', lang);
    document.documentElement.lang = lang;
    $('lang-toggle-btn').textContent = lang === 'vi' ? 'EN' : 'VI';
    const dict = I18N[lang];
    document.querySelectorAll('[data-i18n]').forEach((el) => {
      const k = el.dataset.i18n;
      if (dict[k]) el.textContent = dict[k];
    });
  }

  function applyTheme(theme) {
    const t = theme === 'dark' ? 'dark' : 'light';
    document.documentElement.dataset.theme = t;
    MeshUI.savePreference('am_theme', t);
  }

  function switchView(view) {
    const valid = ['catalog', 'channels', 'orders', 'approvals', 'settings'];
    const target = valid.includes(view) ? view : 'catalog';
    document.querySelectorAll('.view-section').forEach((s) => {
      s.hidden = s.id !== `view-${target}`;
    });
    MeshUI.updateNavigation('view', target);
    const drawer = $('mobile-drawer');
    if (drawer?.open) drawer.close();
    const url = new URL(location.href);
    url.searchParams.set('view', target);
    history.replaceState(null, '', url);
  }

  async function uploadImageFile(file) {
    if (!file) return null;
    if (file.size > MAX_UPLOAD_BYTES) {
      throw new Error('Ảnh vượt quá giới hạn 3 MB');
    }
    const b64 = await new Promise((resolve, reject) => {
      const r = new FileReader();
      r.onload = () => resolve(r.result);
      r.onerror = () => reject(new Error('Không đọc được file ảnh'));
      r.readAsDataURL(file);
    });
    const out = await apiJson('./api/v1/workspace/media/upload', {
      method: 'POST',
      body: JSON.stringify({
        filename: file.name || 'image.png',
        content_type: file.type || 'image/png',
        data_base64: b64,
      }),
    });
    return out.path;
  }

  function openLightbox(src, title) {
    if (!src) return;
    $('ws-lightbox-img').src = src;
    $('ws-lightbox-title').textContent = title || 'Xem ảnh';
    $('ws-img-lightbox').showModal();
  }

  function renderCatalog() {
    const tbody = $('catalog-tbody');
    if (!state.catalog.length) {
      tbody.innerHTML = `<tr><td colspan="6"><div class="empty-state">Chưa có sản phẩm nào. Bấm <strong>+ Thêm sản phẩm</strong> hoặc <strong>Nhập CSV</strong> để bắt đầu.</div></td></tr>`;
      return;
    }
    tbody.innerHTML = state.catalog
      .map((item) => {
        const imgSrc = item.image_url ? resolveUrl(item.image_url) : '';
        const thumb = imgSrc
          ? `<img src="${esc(imgSrc)}" alt="${esc(item.name)}" class="prod-thumb" data-lb-src="${esc(imgSrc)}" data-lb-title="${esc(item.name)}" style="cursor:zoom-in" />`
          : `<span class="badge-chip">—</span>`;
        return `<tr>
          <td>
            <div class="thumb-cell">
              ${thumb}
              <button type="button" class="upload-pill-btn" data-upload-sku="${esc(item.sku)}" title="Tải ảnh mới">📷</button>
            </div>
          </td>
          <td>
            <div style="font-weight:700">${esc(item.name)}</div>
            <div style="font-size:11.5px;color:var(--muted)" class="mono">${esc(item.sku)}</div>
          </td>
          <td style="font-weight:700;color:var(--cyan)">${esc(fmtVnd(item.price_vnd))}</td>
          <td><span class="mobile-field-label">${lang === 'en' ? 'Stock' : 'Tồn kho'} </span>${esc(item.stock)}</td>
          <td><span class="badge-chip">${esc(item.category || 'Sản phẩm')}</span></td>
          <td>
            <div class="action-row">
              <button type="button" class="btn-subtle btn-sm" data-edit-sku="${esc(item.sku)}">Sửa</button>
              <button type="button" class="btn-danger btn-sm" data-del-sku="${esc(item.sku)}">Xóa</button>
            </div>
          </td>
        </tr>`;
      })
      .join('');
  }

  function renderPolicies() {
    const box = $('policies-list');
    if (!state.policies.length) {
      box.innerHTML = `<div class="empty-state">Chưa có quy định hoặc FAQ nào. Bấm <strong>+ Thêm quy định / FAQ</strong> để dạy AI chính sách của bạn.</div>`;
      return;
    }
    box.innerHTML = state.policies
      .map((d) => {
        const img = d.image_url
          ? `<img src="${esc(resolveUrl(d.image_url))}" alt="${esc(d.title)}" class="prod-thumb" data-lb-src="${esc(resolveUrl(d.image_url))}" data-lb-title="${esc(d.title)}" style="cursor:zoom-in;width:72px;height:52px" />`
          : '';
        return `<div class="row-card">
          <div class="row-top">
            <div style="display:flex;align-items:center;gap:12px;min-width:0">
              ${img}
              <strong>${esc(d.title)}</strong>
            </div>
            <button type="button" class="btn-danger btn-sm" data-del-doc="${esc(d.doc_id)}">Xóa</button>
          </div>
          <div class="row-meta">${esc(d.content)}</div>
        </div>`;
      })
      .join('');
  }

  function renderChannels() {
    const base = new URL('.', location.href).href.replace(/\/$/, '');
    const chatUrl = `${base}/chat`;
    const zaloOn = Boolean(state.zalo?.config?.has_access_token);
    const fbOn = Boolean(state.fb?.config?.has_page_token);
    const tgOn = Boolean(state.tg?.config?.has_bot_token);

    const cards = [
      {
        id: 'web',
        icon: '🌐',
        title: 'Website Widget',
        status: true,
        statusLabel: 'Sẵn sàng dùng ngay',
        desc: 'Dán 1 dòng mã vào Haravan, Sapo, Shopify hoặc bất kỳ website nào để hiện bong bóng chat.',
        actions: `<button type="button" class="btn-primary btn-sm" data-ch-cfg="web">Lấy mã nhúng</button>
                  <a href="${esc(chatUrl)}" target="_blank" rel="noopener" class="btn-subtle btn-sm" style="display:inline-flex;align-items:center;text-decoration:none">Mở /chat ↗</a>`,
      },
      {
        id: 'wp',
        icon: 'WP',
        title: 'WordPress Plugin (.zip)',
        status: true,
        statusLabel: 'Tải 1-Click',
        desc: 'Tải file plugin .zip cài sẵn link shop của bạn — vào WP Admin → Plugins → Add New là xong.',
        actions: `<a href="./downloads/agentmesh-wordpress-plugin.zip" class="btn-primary btn-sm" style="display:inline-flex;align-items:center;text-decoration:none">Tải Plugin .zip ↓</a>`,
      },
      {
        id: 'zalo',
        icon: 'Z',
        title: 'Zalo Cá nhân & Zalo OA',
        status: zaloOn,
        statusLabel: zaloOn ? 'Đã gắn OA Token' : 'Dùng QR / Link ngay',
        desc: 'Tải mã QR gửi khách trên Zalo cá nhân, hoặc gắn OA Access Token để bot tự trả lời tin nhắn Zalo OA.',
        actions: `<button type="button" class="btn-primary btn-sm" data-ch-cfg="zalo">Cấu hình / QR</button>
                  <button type="button" class="btn-subtle btn-sm" data-ch-sim="zalo">Chạy thử</button>`,
      },
      {
        id: 'facebook',
        icon: 'f',
        title: 'Facebook Messenger',
        status: fbOn,
        statusLabel: fbOn ? 'Đã gắn Page Token' : 'Chưa gắn token',
        desc: 'Kết nối Fanpage qua Meta Webhook Graph API v21.0 — tự động trả lời inbox kèm ảnh sản phẩm.',
        actions: `<button type="button" class="btn-primary btn-sm" data-ch-cfg="facebook">Cấu hình Fanpage</button>
                  <button type="button" class="btn-subtle btn-sm" data-ch-sim="facebook">Chạy thử</button>`,
      },
      {
        id: 'telegram',
        icon: 'TG',
        title: 'Telegram Bot',
        status: tgOn,
        statusLabel: tgOn ? 'Đã kết nối Bot' : 'Chưa gắn token',
        desc: 'Dán token từ @BotFather — hệ thống tự đăng ký webhook và gửi ảnh sản phẩm bằng sendPhoto.',
        actions: `<button type="button" class="btn-primary btn-sm" data-ch-cfg="telegram">Cấu hình Bot</button>
                  <button type="button" class="btn-subtle btn-sm" data-ch-sim="telegram">Chạy thử</button>`,
      },
    ];

    $('channels-grid').innerHTML = cards
      .map(
        (c) => `<div class="channel-card">
          <div class="channel-card-head">
            <div class="channel-card-title">
              <span class="channel-badge-icon">${esc(c.icon)}</span>
              <div>
                <div style="font-weight:700;font-size:14.5px">${esc(c.title)}</div>
                <span class="badge-chip ${c.status ? 'badge-green' : 'badge-amber'}" style="margin-top:4px">${esc(c.statusLabel)}</span>
              </div>
            </div>
          </div>
          <p>${esc(c.desc)}</p>
          <div class="channel-card-actions">${c.actions}</div>
        </div>`
      )
      .join('');
  }

  function renderOrders() {
    const filter = $('orders-status-filter').value;
    const list = state.orders.filter((o) => !filter || o.status === filter);
    const pendingCount = state.orders.filter((o) => o.status === 'moi').length;
    const revenue = state.orders
      .filter((o) => o.status !== 'huy')
      .reduce((acc, o) => acc + Number(o.price_vnd || 0), 0);

    $('stat-orders-total').textContent = state.orders.length;
    $('stat-orders-new').textContent = pendingCount;
    $('stat-orders-rev').textContent = fmtVnd(revenue);
    $('stat-chats-total').textContent = state.logs.length;

    const badge = $('badge-orders');
    badge.textContent = pendingCount;
    badge.hidden = pendingCount === 0;

    const tbody = $('orders-tbody');
    if (!list.length) {
      tbody.innerHTML = `<tr><td colspan="6"><div class="empty-state">Chưa có đơn hàng phù hợp. Khách đặt từ trang <strong>/chat</strong> sẽ xuất hiện ngay tại đây.</div></td></tr>`;
      return;
    }
    tbody.innerHTML = list
      .map((o) => {
        const digits = String(o.phone || '').replace(/\D/g, '');
        const qty = Number(o.quantity || 1);
        return `<tr>
          <td class="mono" style="font-weight:600">${esc(o.order_id)}</td>
          <td>
            <div style="font-weight:700">${esc(o.customer_name)}</div>
            <div style="font-size:12px;color:var(--muted)">${esc(o.phone)}</div>
          </td>
          <td>
            <div><strong>${qty} ×</strong> ${esc(o.product_name)}</div>
            ${o.note ? `<div style="font-size:11.5px;color:var(--muted)">${esc(o.note)}</div>` : ''}
          </td>
          <td style="font-weight:700;color:var(--cyan)">${esc(fmtVnd(o.price_vnd))}</td>
          <td>
            <select class="compact-input" style="min-width:130px" data-ord-status="${esc(o.order_id)}">
              ${Object.entries(STATUS_LABELS)
                .map(([k, v]) => `<option value="${k}" ${o.status === k ? 'selected' : ''}>${v}</option>`)
                .join('')}
            </select>
          </td>
          <td>
            <div class="action-row">
              ${digits ? `<a href="tel:${esc(digits)}" class="btn-subtle btn-sm" style="display:inline-flex;align-items:center;text-decoration:none">Gọi</a>` : ''}
              ${digits ? `<a href="https://zalo.me/${esc(digits)}" target="_blank" rel="noopener" class="btn-subtle btn-sm" style="display:inline-flex;align-items:center;text-decoration:none">Zalo</a>` : ''}
              <button type="button" class="btn-danger btn-sm" data-del-ord="${esc(o.order_id)}">Xóa</button>
            </div>
          </td>
        </tr>`;
      })
      .join('');
  }

  function renderMessages() {
    const box = $('chat-logs-list');
    if (!state.logs.length) {
      box.innerHTML = `<div class="empty-state">Chưa có hội thoại nào. Thử gửi tin nhắn trên <strong>/chat</strong> hoặc <strong>Chạy thử</strong> ở mục Kênh bán hàng.</div>`;
      return;
    }
    box.innerHTML = state.logs
      .map((l) => {
        const ch = CHANNEL_LABELS[l.channel] || l.channel || 'Web Chat';
        const ts = l.created_at ? new Date(l.created_at).toLocaleString('vi-VN') : '';
        return `<div class="qa-log-card">
          <div class="row-top">
            <div class="action-row">
              <span class="badge-chip">${esc(ch)}</span>
              ${l.pii_redacted ? `<span class="badge-chip badge-green">Đã che ${l.pii_redacted} SĐT/Email</span>` : ''}
              ${l.hitl_created ? `<span class="badge-chip badge-amber">Đã chuyển duyệt</span>` : ''}
            </div>
            <span style="font-size:11.5px;color:var(--muted)">${esc(ts)}</span>
          </div>
          <div class="qa-line user"><strong>Khách:</strong> ${esc(l.message_redacted)}</div>
          <div class="qa-line bot"><strong>Bot:</strong> ${esc(l.reply_preview || '—')}</div>
        </div>`;
      })
      .join('');
  }

  function renderApprovals() {
    const pending = state.hitl.filter((i) => i.state === 'needs_approval');
    const badge = $('badge-approvals');
    badge.textContent = pending.length;
    badge.hidden = pending.length === 0;

    const box = $('approvals-list');
    if (!state.hitl.length) {
      box.innerHTML = `<div class="empty-state">Hộp duyệt đang trống. Khi khách xin giảm giá &gt;10% hoặc hoàn tiền, yêu cầu sẽ hiện ở đây để bạn bấm Duyệt.</div>`;
      return;
    }
    box.innerHTML = state.hitl
      .map((item) => {
        const msg =
          item.diff_preview?.tin_nhan_khach_da_che_sdt ||
          item.diff_preview?.tool ||
          item.title;
        const ch = CHANNEL_LABELS[item.channel] || item.channel || '';
        const simulated = item.recipient_id === 'simulator-user';
        const isPending = item.state === 'needs_approval';
        const stateBadge =
          item.state === 'approved'
            ? '<span class="badge-chip badge-green">Đã duyệt</span>'
            : item.state === 'rejected'
              ? '<span class="badge-chip badge-red">Đã từ chối</span>'
              : '<span class="badge-chip badge-amber">Chờ duyệt</span>';
        return `<div class="hitl-card">
          <div class="row-top">
            <strong>${esc(item.title)}</strong>
            <div class="action-row">
              ${ch ? `<span class="badge-chip">${esc(ch)}</span>` : ''}
              ${simulated ? '<span class="badge-chip">Chạy thử</span>' : ''}
              ${stateBadge}
            </div>
          </div>
          <div class="hitl-msg-box">${esc(msg)}</div>
          ${item.action_result ? `<div class="row-meta">${esc(item.action_result)}</div>` : ''}
          ${
            isPending
              ? `<div class="action-row">
                  <input type="text" placeholder="Ghi chú phản hồi (tùy chọn)" data-hitl-note="${esc(item.item_id)}" style="flex:1;min-width:180px" />
                  <button type="button" class="btn-success btn-sm" data-hitl-act="approved" data-hitl-id="${esc(item.item_id)}">✓ Đồng ý duyệt</button>
                  <button type="button" class="btn-danger btn-sm" data-hitl-act="rejected" data-hitl-id="${esc(item.item_id)}">✕ Từ chối</button>
                </div>`
              : item.reviewer_note
                ? `<div class="row-meta">Ghi chú: ${esc(item.reviewer_note)}</div>`
                : ''
          }
        </div>`;
      })
      .join('');
  }

  function renderProfileAndSettings(llm, auth) {
    if (state.profile) {
      $('top-shop-name').textContent = state.profile.shop_name || 'AgentMesh-RS';
      $('drawer-shop-name').textContent = state.profile.shop_name || 'Quản lý Shop';
      $('prof-name').value = state.profile.shop_name || '';
      $('prof-hotline').value = state.profile.hotline || '';
      $('prof-tagline').value = state.profile.tagline || '';
      $('prof-greeting').value = state.profile.greeting || '';
      $('prof-color').value = state.profile.accent_color || '#2563eb';
      if (state.profile.active_preset) {
        $('preset-select').value = state.profile.active_preset;
      }
    }
    if (llm) {
      $('llm-provider').value = llm.provider || 'builtin-fast';
      $('llm-model').value = llm.model || '';
      $('llm-base').value = llm.base_url || '';
      $('llm-status-badge').textContent = llm.has_api_key
        ? `${llm.provider} · ${llm.api_key_hint}`
        : `${llm.provider}`;
    }
    if (auth) {
      const locked = Boolean(auth.enabled);
      $('auth-status-badge').textContent = locked
        ? auth.source === 'env' ? 'Đã khóa (ENV)' : 'Đã khóa mật khẩu'
        : 'Chưa khóa';
      $('auth-status-badge').className = `badge-chip ${locked ? 'badge-green' : 'badge-amber'}`;
      $('admin-clear-pw-btn').hidden = !(locked && auth.source === 'config');
      document.querySelectorAll('[data-logout]').forEach((button) => {
        button.hidden = !locked;
      });
      $('auth-overlay').hidden = !(locked && !auth.authenticated);
    }
  }

  async function refreshAll() {
    try {
      const auth = await fetch('./api/v1/auth/status', { credentials: 'same-origin' }).then((r) => r.json());
      if (auth.enabled && !auth.authenticated) {
        renderProfileAndSettings(null, auth);
        return;
      }
      const [prof, cat, kb, ord, logs, hitl, zalo, fb, tg, llm] = await Promise.all([
        apiJson('./api/v1/workspace/profile'),
        apiJson('./api/v1/workspace/catalog'),
        apiJson('./api/v1/workspace/kb'),
        apiJson('./api/v1/workspace/orders'),
        apiJson('./api/v1/workspace/chat-logs'),
        apiJson('./api/v1/hitl'),
        apiJson('./api/v1/integrations/zalo'),
        apiJson('./api/v1/integrations/facebook'),
        apiJson('./api/v1/integrations/telegram'),
        apiJson('./api/v1/llm/config'),
      ]);
      state.profile = prof;
      state.catalog = cat.items || [];
      state.policies = kb.docs || [];
      state.orders = ord.orders || [];
      state.logs = logs.logs || [];
      state.hitl = hitl.items || [];
      state.zalo = zalo;
      state.fb = fb;
      state.tg = tg;
      renderCatalog();
      renderPolicies();
      renderChannels();
      renderOrders();
      renderMessages();
      renderApprovals();
      renderProfileAndSettings(llm, auth);
    } catch (err) {
      if (String(err.message).includes('đăng nhập')) return;
      showToast(err.message || 'Lỗi tải dữ liệu', 'error');
    }
  }

  function openChannelConfig(ch) {
    const body = $('channel-dialog-body');
    const base = new URL('.', location.href).href.replace(/\/$/, '');
    const chatUrl = `${base}/chat`;
    if (ch === 'web') {
      const snippet = `<script src="${base}/widget.js" data-label="Chat với Shop" defer><\/script>`;
      body.innerHTML = `<div class="dialog-head"><h1>Nhúng Bong bóng Chat Website</h1><button type="button" class="icon-btn" data-close-dialog="channel-dialog">✕</button></div>
        <p class="row-meta">Dán 1 dòng này trước thẻ <code>&lt;/body&gt;</code> trên Haravan, Sapo, Shopify hoặc website bất kỳ:</p>
        <div class="code-card"><div class="code-card-head"><span>HTML Footer</span><button type="button" class="copy-mini-btn" id="copy-snippet-btn">Copy</button></div><pre>${esc(snippet)}</pre></div>
        <div class="dialog-actions"><button type="button" class="btn-primary btn-sm" data-close-dialog="channel-dialog">Xong</button></div>`;
      $('channel-dialog').showModal();
      $('copy-snippet-btn').onclick = () => MeshUI.copyCode(body.querySelector('pre'));
      return;
    }
    if (ch === 'zalo') {
      const cfg = state.zalo?.config || {};
      body.innerHTML = `<div class="dialog-head"><h1>Zalo Cá nhân &amp; Zalo OA</h1><button type="button" class="icon-btn" data-close-dialog="channel-dialog">✕</button></div>
        <div style="display:flex;gap:14px;align-items:center;flex-wrap:wrap;background:var(--surface2);padding:12px;border-radius:12px">
          <img src="./api/v1/workspace/qr.svg?url=${encodeURIComponent(chatUrl)}" alt="QR Zalo" width="110" height="110" style="border-radius:8px;background:#fff;padding:4px" />
          <div style="flex:1;min-width:180px">
            <div style="font-weight:700;font-size:13.5px">Zalo Cá nhân (10 giây, không cần OA)</div>
            <p class="row-meta" style="margin:4px 0 8px">Gửi link hoặc in mã QR để khách quét vào chat ngay:</p>
            <code class="mono" style="font-size:11.5px;word-break:break-all">${esc(chatUrl)}</code>
          </div>
        </div>
        <form id="zalo-cfg-form" class="form-grid-2">
          <div class="field field-full"><label>Webhook URL (dán vào Zalo Developers)</label><input type="text" readonly value="${esc(state.zalo?.webhook_url || `${base}/api/v1/webhooks/zalo`)}" /></div>
          <div class="field"><label>OA ID</label><input type="text" id="z-oa-id" value="${esc(cfg.oa_id || '')}" /></div>
          <div class="field"><label>Secret Key</label><input type="password" id="z-secret" placeholder="${cfg.has_secret_key ? 'Đã lưu' : 'Tùy chọn'}" /></div>
          <div class="field field-full"><label>OA Access Token</label><input type="password" id="z-token" placeholder="${cfg.has_access_token ? esc(cfg.token_hint) : 'Dán OA Access Token'}" /></div>
          <div class="field field-full"><div class="dialog-actions"><button type="button" class="btn-subtle btn-sm" data-close-dialog="channel-dialog">Đóng</button><button type="submit" class="btn-primary btn-sm">Lưu cấu hình Zalo</button></div></div>
        </form>`;
      $('channel-dialog').showModal();
      $('zalo-cfg-form').onsubmit = async (e) => {
        e.preventDefault();
        try {
          await apiJson('./api/v1/integrations/zalo', {
            method: 'POST',
            body: JSON.stringify({ oa_id: $('z-oa-id').value, access_token: $('z-token').value || null, secret_key: $('z-secret').value || null, auto_reply: true }),
          });
          showToast('Đã lưu cấu hình Zalo (mã hóa Vault)!', 'success');
          $('channel-dialog').close();
          refreshAll();
        } catch (err) { showToast(err.message, 'error'); }
      };
      return;
    }
    if (ch === 'facebook') {
      const cfg = state.fb?.config || {};
      body.innerHTML = `<div class="dialog-head"><h1>Facebook Messenger (Fanpage)</h1><button type="button" class="icon-btn" data-close-dialog="channel-dialog">✕</button></div>
        <form id="fb-cfg-form" class="form-grid-2">
          <div class="field field-full"><label>Callback Webhook URL</label><input type="text" readonly value="${esc(state.fb?.webhook_url || `${base}/api/v1/webhooks/facebook`)}" /></div>
          <div class="field"><label>Verify Token</label><input type="text" id="fb-verify" value="${esc(cfg.verify_token || 'agentmesh-fb-verify')}" /></div>
          <div class="field"><label>Page ID</label><input type="text" id="fb-page-id" value="${esc(cfg.page_id || '')}" /></div>
          <div class="field field-full"><label>Page Access Token</label><input type="password" id="fb-token" placeholder="${cfg.has_page_token ? esc(cfg.token_hint) : 'Dán Page Access Token'}" /></div>
          <div class="field field-full"><label>App Secret (tùy chọn xác thực chữ ký)</label><input type="password" id="fb-secret" placeholder="${cfg.has_app_secret ? 'Đã lưu' : 'App Secret'}" /></div>
          <div class="field field-full"><div class="dialog-actions"><button type="button" class="btn-subtle btn-sm" data-close-dialog="channel-dialog">Đóng</button><button type="submit" class="btn-primary btn-sm">Lưu cấu hình Messenger</button></div></div>
        </form>`;
      $('channel-dialog').showModal();
      $('fb-cfg-form').onsubmit = async (e) => {
        e.preventDefault();
        try {
          await apiJson('./api/v1/integrations/facebook', {
            method: 'POST',
            body: JSON.stringify({ page_id: $('fb-page-id').value, verify_token: $('fb-verify').value, page_access_token: $('fb-token').value || null, app_secret: $('fb-secret').value || null, auto_reply: true }),
          });
          showToast('Đã lưu cấu hình Messenger (mã hóa Vault)!', 'success');
          $('channel-dialog').close();
          refreshAll();
        } catch (err) { showToast(err.message, 'error'); }
      };
      return;
    }
    if (ch === 'telegram') {
      const cfg = state.tg?.config || {};
      body.innerHTML = `<div class="dialog-head"><h1>Telegram Bot</h1><button type="button" class="icon-btn" data-close-dialog="channel-dialog">✕</button></div>
        <form id="tg-cfg-form" class="form-grid-2">
          <div class="field field-full"><label>Webhook URL (tự động setWebhook khi lưu token)</label><input type="text" readonly value="${esc(state.tg?.webhook_url || `${base}/api/v1/webhooks/telegram`)}" /></div>
          <div class="field"><label>Bot Username</label><input type="text" id="tg-user" value="${esc(cfg.bot_username || '')}" placeholder="@myshop_bot" /></div>
          <div class="field"><label>Secret Token</label><input type="text" id="tg-secret" value="${esc(cfg.secret_token || 'agentmesh-tg-secret')}" /></div>
          <div class="field field-full"><label>Bot Token (từ @BotFather)</label><input type="password" id="tg-token" placeholder="${cfg.has_bot_token ? esc(cfg.token_hint) : '123456:ABC...'}" /></div>
          <div class="field field-full"><div class="dialog-actions"><button type="button" class="btn-subtle btn-sm" data-close-dialog="channel-dialog">Đóng</button><button type="submit" class="btn-primary btn-sm">Lưu &amp; kết nối Bot</button></div></div>
        </form>`;
      $('channel-dialog').showModal();
      $('tg-cfg-form').onsubmit = async (e) => {
        e.preventDefault();
        try {
          await apiJson('./api/v1/integrations/telegram', {
            method: 'POST',
            body: JSON.stringify({ bot_username: $('tg-user').value, secret_token: $('tg-secret').value, bot_token: $('tg-token').value || null, auto_reply: true }),
          });
          showToast('Đã lưu cấu hình Telegram Bot (mã hóa Vault)!', 'success');
          $('channel-dialog').close();
          refreshAll();
        } catch (err) { showToast(err.message, 'error'); }
      };
    }
  }

  function bindEvents() {
    document.querySelectorAll('[data-view]').forEach((btn) => {
      btn.addEventListener('click', () => switchView(btn.dataset.view));
    });
    $('mobile-menu-btn').onclick = () => $('mobile-drawer').showModal();
    $('theme-toggle-btn').onclick = () => applyTheme(document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark');
    $('lang-toggle-btn').onclick = () => applyLang(lang === 'vi' ? 'en' : 'vi');

    MeshUI.tabs($('tab-products').parentElement, (tab) => {
      const products = tab.dataset.catTab === 'products';
      $('products-toolbar').hidden = !products;
      $('policies-toolbar').hidden = products;
    });

    MeshUI.tabs(document.querySelector('[data-ord-tab]').parentElement, (tab) => {
      $('orders-status-filter').hidden = tab.dataset.ordTab !== 'orders';
    });
    $('orders-status-filter').onchange = renderOrders;

    $('preset-apply-btn').onclick = () => $('preset-confirm-dialog').showModal();
    $('preset-confirm-ok-btn').onclick = async () => {
      try {
        await apiJson('./api/v1/workspace/catalog/preset', {
          method: 'POST',
          body: JSON.stringify({ preset: $('preset-select').value }),
        });
        $('preset-confirm-dialog').close();
        showToast('Đã đổi bộ mẫu ngành hàng!', 'success');
        refreshAll();
      } catch (err) { showToast(err.message, 'error'); }
    };

    $('btn-open-add-prod').onclick = () => {
      state.editingSku = null;
      $('product-dialog-title').textContent = 'Thêm sản phẩm';
      $('prod-sku').disabled = false;
      $('product-form').reset();
      $('prod-stock').value = 20;
      $('product-dialog').showModal();
    };
    $('prod-upload-btn').onclick = () => $('prod-image-file').click();
    $('prod-image-file').onchange = async (e) => {
      try {
        const path = await uploadImageFile(e.target.files?.[0]);
        if (path) { $('prod-image-url').value = path; showToast('Đã tải ảnh sản phẩm!', 'success'); }
      } catch (err) { showToast(err.message, 'error'); }
      e.target.value = '';
    };
    $('product-form').onsubmit = async (e) => {
      e.preventDefault();
      const payload = {
        sku: $('prod-sku').value.trim(),
        name: $('prod-name').value.trim(),
        price_vnd: Number($('prod-price').value || 0),
        stock: Number($('prod-stock').value || 0),
        category: $('prod-category').value.trim(),
        notes: $('prod-notes').value.trim(),
        image_url: $('prod-image-url').value.trim(),
      };
      try {
        if (state.editingSku) {
          await apiJson(`./api/v1/workspace/catalog/${encodeURIComponent(state.editingSku)}`, { method: 'PUT', body: JSON.stringify(payload) });
          showToast('Đã cập nhật sản phẩm!', 'success');
        } else {
          await apiJson('./api/v1/workspace/catalog/item', { method: 'POST', body: JSON.stringify(payload) });
          showToast('Đã thêm sản phẩm mới!', 'success');
        }
        $('product-dialog').close();
        refreshAll();
      } catch (err) { showToast(err.message, 'error'); }
    };

    $('btn-import-csv').onclick = () => $('csv-file-input').click();
    $('csv-file-input').onchange = async (e) => {
      const file = e.target.files?.[0];
      if (!file) return;
      try {
        const csv = await file.text();
        const res = await apiJson('./api/v1/workspace/catalog/import-csv', { method: 'POST', body: JSON.stringify({ csv }) });
        showToast(`Đã nhập ${res.imported} sản phẩm từ CSV!`, 'success');
        refreshAll();
      } catch (err) { showToast(err.message, 'error'); }
      e.target.value = '';
    };

    $('btn-open-add-policy').onclick = () => {
      $('policy-form').reset();
      $('policy-dialog').showModal();
    };
    $('pol-upload-btn').onclick = () => $('pol-image-file').click();
    $('pol-image-file').onchange = async (e) => {
      try {
        const path = await uploadImageFile(e.target.files?.[0]);
        if (path) { $('pol-image-url').value = path; showToast('Đã tải ảnh minh họa!', 'success'); }
      } catch (err) { showToast(err.message, 'error'); }
      e.target.value = '';
    };
    $('policy-form').onsubmit = async (e) => {
      e.preventDefault();
      try {
        await apiJson('./api/v1/workspace/kb', {
          method: 'POST',
          body: JSON.stringify({
            title: $('pol-title').value.trim(),
            content: $('pol-content').value.trim(),
            image_url: $('pol-image-url').value.trim(),
          }),
        });
        $('policy-dialog').close();
        showToast('Đã lưu quy định / FAQ!', 'success');
        refreshAll();
      } catch (err) { showToast(err.message, 'error'); }
    };

    document.body.addEventListener('click', async (e) => {
      const close = e.target.closest('[data-close-dialog]');
      if (close) {
        $(close.dataset.closeDialog)?.close();
        return;
      }

      const lb = e.target.closest('[data-lb-src]');
      if (lb) { openLightbox(lb.dataset.lbSrc, lb.dataset.lbTitle); return; }

      const editBtn = e.target.closest('[data-edit-sku]');
      if (editBtn) {
        const item = state.catalog.find((c) => c.sku === editBtn.dataset.editSku);
        if (!item) return;
        state.editingSku = item.sku;
        $('product-dialog-title').textContent = `Sửa sản phẩm (${item.sku})`;
        $('prod-sku').value = item.sku;
        $('prod-sku').disabled = true;
        $('prod-name').value = item.name;
        $('prod-price').value = item.price_vnd;
        $('prod-stock').value = item.stock;
        $('prod-category').value = item.category || '';
        $('prod-notes').value = item.notes || '';
        $('prod-image-url').value = item.image_url || '';
        $('product-dialog').showModal();
        return;
      }

      const upBtn = e.target.closest('[data-upload-sku]');
      if (upBtn) {
        const input = document.createElement('input');
        input.type = 'file';
        input.accept = 'image/*';
        input.onchange = async () => {
          try {
            const path = await uploadImageFile(input.files?.[0]);
            if (!path) return;
            await apiJson(`./api/v1/workspace/catalog/${encodeURIComponent(upBtn.dataset.uploadSku)}/image`, {
              method: 'POST',
              body: JSON.stringify({ image_url: path }),
            });
            showToast('Đã cập nhật ảnh sản phẩm!', 'success');
            refreshAll();
          } catch (err) { showToast(err.message, 'error'); }
        };
        input.click();
        return;
      }

      const delSku = e.target.closest('[data-del-sku]');
      if (delSku) {
        try {
          await apiJson(`./api/v1/workspace/catalog/${encodeURIComponent(delSku.dataset.delSku)}`, { method: 'DELETE' });
          showToast('Đã xóa sản phẩm', 'info');
          refreshAll();
        } catch (err) { showToast(err.message, 'error'); }
        return;
      }

      const delDoc = e.target.closest('[data-del-doc]');
      if (delDoc) {
        try {
          await apiJson(`./api/v1/workspace/kb/${encodeURIComponent(delDoc.dataset.delDoc)}`, { method: 'DELETE' });
          showToast('Đã xóa quy định', 'info');
          refreshAll();
        } catch (err) { showToast(err.message, 'error'); }
        return;
      }

      const delOrd = e.target.closest('[data-del-ord]');
      if (delOrd) {
        try {
          await apiJson(`./api/v1/workspace/orders/${encodeURIComponent(delOrd.dataset.delOrd)}`, { method: 'DELETE' });
          showToast('Đã xóa đơn hàng', 'info');
          refreshAll();
        } catch (err) { showToast(err.message, 'error'); }
        return;
      }

      const cfgBtn = e.target.closest('[data-ch-cfg]');
      if (cfgBtn) { openChannelConfig(cfgBtn.dataset.chCfg); return; }

      const simBtn = e.target.closest('[data-ch-sim]');
      if (simBtn) {
        state.simChannel = simBtn.dataset.chSim;
        $('sim-output').textContent = 'Nhập tin nhắn để xem câu trả lời của trợ lý.';
        $('sim-dialog-title').textContent = `Chạy thử ${state.simChannel.toUpperCase()} (không cần token)`;
        $('sim-media').innerHTML = '';
        $('sim-dialog').showModal();
        return;
      }

      const hitlBtn = e.target.closest('[data-hitl-act]');
      if (hitlBtn) {
        const id = hitlBtn.dataset.hitlId;
        const decision = hitlBtn.dataset.hitlAct;
        const card = hitlBtn.closest('.hitl-card');
        const noteEl = card.querySelector('[data-hitl-note]');
        const buttons = card.querySelectorAll('[data-hitl-act]');
        buttons.forEach((button) => { button.disabled = true; });
        try {
          await apiJson(`./api/v1/hitl/${encodeURIComponent(id)}/decide`, {
            method: 'POST',
            body: JSON.stringify({ decision, note: noteEl?.value || '' }),
          });
          showToast(decision === 'approved' ? 'Đã duyệt yêu cầu' : 'Đã từ chối yêu cầu', 'success');
        } catch (err) {
          showToast(err.message, 'error');
        } finally {
          await refreshAll();
          buttons.forEach((button) => { button.disabled = false; });
        }
      }
    });

    document.body.addEventListener('change', async (e) => {
      const sel = e.target.closest('[data-ord-status]');
      if (sel) {
        try {
          await apiJson(`./api/v1/workspace/orders/${encodeURIComponent(sel.dataset.ordStatus)}/status`, {
            method: 'POST',
            body: JSON.stringify({ status: sel.value }),
          });
          showToast('Đã cập nhật trạng thái đơn!', 'success');
          refreshAll();
        } catch (err) { showToast(err.message, 'error'); }
      }
    });

    $('sim-form').onsubmit = async (e) => {
      e.preventDefault();
      try {
        const res = await apiJson(`./api/v1/workspace/simulate/${state.simChannel}`, {
          method: 'POST',
          body: JSON.stringify({ message: $('sim-input').value }),
        });
        $('sim-output').textContent = res.reply || '';
        const atts = res.attachments || [];
        $('sim-media').innerHTML = atts
          .map(
            (a) => `<div class="sim-media-card"><img src="${esc(resolveUrl(a.url))}" alt="${esc(a.title)}" class="sim-media-thumb" data-lb-src="${esc(resolveUrl(a.url))}" data-lb-title="${esc(a.title)}" style="cursor:zoom-in" /><strong>${esc(a.title)}</strong><span>${esc(a.caption || '')}</span></div>`
          )
          .join('');
        refreshAll();
      } catch (err) { showToast(err.message, 'error'); }
    };

    $('profile-form').onsubmit = async (e) => {
      e.preventDefault();
      try {
        await apiJson('./api/v1/workspace/profile', {
          method: 'POST',
          body: JSON.stringify({
            shop_name: $('prof-name').value,
            hotline: $('prof-hotline').value,
            tagline: $('prof-tagline').value,
            greeting: $('prof-greeting').value,
            accent_color: $('prof-color').value,
          }),
        });
        showToast('Đã lưu thông tin Shop!', 'success');
        refreshAll();
      } catch (err) { showToast(err.message, 'error'); }
    };

    $('llm-form').onsubmit = async (e) => {
      e.preventDefault();
      try {
        await apiJson('./api/v1/llm/config', {
          method: 'POST',
          body: JSON.stringify({
            provider: $('llm-provider').value,
            model: $('llm-model').value,
            base_url: $('llm-base').value,
            api_key: $('llm-key').value || null,
          }),
        });
        $('llm-key').value = '';
        showToast('Đã lưu cấu hình AI (mã hóa Vault)!', 'success');
        refreshAll();
      } catch (err) { showToast(err.message, 'error'); }
    };

    $('auth-pw-form').onsubmit = async (e) => {
      e.preventDefault();
      try {
        await apiJson('./api/v1/auth/password', {
          method: 'POST',
          body: JSON.stringify({ action: 'set', password: $('admin-new-pw').value }),
        });
        $('admin-new-pw').value = '';
        showToast('Đã bật khóa mật khẩu quản trị!', 'success');
        refreshAll();
      } catch (err) { showToast(err.message, 'error'); }
    };
    $('admin-clear-pw-btn').onclick = async () => {
      try {
        await apiJson('./api/v1/auth/password', { method: 'POST', body: JSON.stringify({ action: 'clear' }) });
        showToast('Đã gỡ mật khẩu quản trị', 'info');
        refreshAll();
      } catch (err) { showToast(err.message, 'error'); }
    };
    $('auth-login-form').onsubmit = async (e) => {
      e.preventDefault();
      $('auth-login-err').hidden = true;
      try {
        await apiJson('./api/v1/auth/login', { method: 'POST', body: JSON.stringify({ password: $('auth-login-pw').value }) });
        $('auth-login-pw').value = '';
        $('auth-overlay').hidden = true;
        refreshAll();
      } catch (err) {
        $('auth-login-err').textContent = err.message;
        $('auth-login-err').hidden = false;
      }
    };
    document.querySelectorAll('[data-logout]').forEach((button) => {
      button.onclick = async () => {
        try {
          await apiJson('./api/v1/auth/logout', { method: 'POST' });
          location.reload();
        } catch (error) {
          showToast(error.message, 'error');
        }
      };
    });
  }

  const storedTheme = MeshUI.readPreference('am_theme');
  if (storedTheme) applyTheme(storedTheme);
  applyLang(new URLSearchParams(location.search).get('lang') || MeshUI.readPreference('am_lang') || 'vi');
  bindEvents();
  switchView(new URLSearchParams(location.search).get('view') || 'catalog');
  refreshAll();
})();
