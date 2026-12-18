# Hướng Dẫn Từng Bước Sử Dụng AgentMesh-RS

> **Cổng Sản phẩm & Video Giới thiệu:** https://geometal.store/agentmesh/  
> **Live Interactive Demo App:** https://geometal.store/agentmesh/app  
> **Trang Docs Online:** https://geometal.store/agentmesh/docs  
> **Mã nguồn GitHub (MIT):** https://github.com/nhkhangit/agentmesh-rs

---

## 1. AgentMesh-RS là gì? (Giải thích đơn giản)

**AgentMesh-RS** là cầu nối phần mềm viết 100% bằng **Rust** giúp AI làm việc trực tiếp với dữ liệu thật và quy trình thật của doanh nghiệp — thay vì chỉ chat lý thuyết chung chung:

- **Trợ lý AI Đa nhiệm (A2A v1.0):** Tự phân công nhiều chuyên gia AI (Chăm sóc khách hàng, Nghiên cứu chính sách, Tư vấn bán hàng, Tuân thủ) phối hợp kiểm tra dữ liệu và tổng hợp câu trả lời có dẫn chứng.
- **Cổng Chatbot Ngoài (MCP `2025-03-26`):** Đóng gói 26 công cụ dữ liệu công ty (ERP, CRM, RAG, SQL) để cắm trực tiếp vào **Claude Desktop, Cursor, Windsurf, Antigravity** theo phân quyền RBAC (`cto-admin`, `ops-copilot`, `readonly-analyst`).
- **Quy trình Bền vững & Sếp Duyệt (HITL):** Khi AI đề xuất thao tác nhạy cảm (bù tiền SLA, sửa dữ liệu khách hàng), quy trình tạm dừng kèm Diff Preview chờ người thật bấm **Approve / Reject**.
- **Tổng đài Giọng nói AI (WebSocket):** Nhận giọng nói, tra dữ liệu công ty và phản hồi qua `WS /ws/voice/{session}`, hỗ trợ khách nói ngắt lời giữa chừng (*Barge-In*).
- **Bảo mật & Chữ ký SHA-256:** Tự động ẩn email/SĐT (*PII Redaction*) và khóa lịch sử hành động bằng chuỗi băm SHA-256 chống giả mạo.

---

## 2. Bước 1 — Dùng thử ngay trên Web (Không cần cài đặt)

1. Mở Landing Page & Video Giới thiệu tại **https://geometal.store/agentmesh/**.
2. Bấm **Mở Live Demo App →** (hoặc vào thẳng **https://geometal.store/agentmesh/app**).
3. Ở đầu trang, chọn **1 trong 3 tình huống thực tế** (ví dụ *Tình huống 1: Khách hỏi đơn hàng `ORD-1001` giao trễ*) và bấm **Thử tình huống này →**.
4. Quan sát kết quả hiện ngay tại chỗ qua 3 bước:
   - Câu hỏi của khách hàng.
   - Hệ thống nội bộ AI vừa tra cứu kèm tốc độ xử lý (ms).
   - Câu trả lời hoàn chỉnh AI đề xuất.
5. Chuyển qua các tab bên trái để trải nghiệm sâu hơn:
   - **Quy trình & Duyệt:** Bấm **Approve / Reject** cho yêu cầu đang chờ.
   - **Cắm Chatbot (MCP):** Bấm vào bất kỳ trong 26 tool (ví dụ `crm_lookup_account`), đổi Profile sang `readonly-analyst` rồi thử `crm_upsert_account` để thấy hệ thống chặn quyền ghi tức thì.
   - **Tổng đài Giọng nói:** Bấm **Stream Live WebSocket** để chạy giọng nói qua `wss://` thật.
   - **Bảo mật & SDK:** Bấm **Kiểm tra chữ ký SHA-256** hoặc bật/tắt bất kỳ tính năng nào trong 50 tính năng.

---

## 3. Bước 2 — Cài đặt & Chạy Local trên Máy cá nhân

Không cần cài sẵn Rust Toolchain. Mở Terminal / PowerShell và chạy đúng **1 dòng lệnh**:

### Windows (PowerShell)
```powershell
irm https://geometal.store/agentmesh/install.ps1 | iex
agentmesh serve --port 8090 --demo --open
```
> *Lưu ý nếu Windows chặn ExecutionPolicy khi chạy file `.ps1` tải về:* dùng lệnh `irm https://geometal.store/agentmesh/install.ps1 | iex` (chạy trực tiếp trong phiên PowerShell) hoặc `powershell -ExecutionPolicy Bypass -File .\install.ps1`.

### Linux x86_64 / WSL2 Ubuntu
```sh
curl -fsSL https://geometal.store/agentmesh/install.sh | sh
agentmesh serve --port 8090 --demo --open
```

### macOS / ARM64 (Biên dịch từ mã nguồn)
```sh
git clone https://github.com/nhkhangit/agentmesh-rs && cd agentmesh-rs
cargo run --release --bin agentmesh -- serve --port 8090 --demo --open
```

Kiểm tra nhanh tình trạng hệ thống trên máy:
```sh
agentmesh --version
agentmesh doctor
agentmesh benchmark --iters 500
```

---

## 4. Bước 3 — Cắm AgentMesh-RS vào Claude Desktop, Cursor, Windsurf, Antigravity

### Cách A: Qua Stdio (Khi chạy Local)
Thêm vào file cấu hình MCP của Claude Desktop (`claude_desktop_config.json`):
```json
{
  "mcpServers": {
    "agentmesh-rs": {
      "command": "agentmesh",
      "args": ["mcp-stdio", "--profile", "cto-admin"],
      "env": {
        "AGENTMESH_TENANT": "acme-enterprise"
      }
    }
  }
}
```

### Cách B: Qua Streamable HTTP (Kết nối từ xa tới VPS hoặc Server công ty)
```json
{
  "mcpServers": {
    "agentmesh-rs-http": {
      "transport": "streamable-http",
      "url": "https://geometal.store/agentmesh/mcp",
      "headers": {
        "X-MCP-Profile": "cto-admin"
      }
    }
  }
}
```
Đổi header `X-MCP-Profile` sang `ops-copilot` hoặc `readonly-analyst` để giới hạn quyền tool theo vai trò người dùng.

---

## 5. Bước 4 — Tích hợp bằng Code (Rust SDK, REST/JSON-RPC, WebSocket)

### Rust SDK (Embedded Không Độ Trễ hoặc Remote HTTP)
```rust
use agentmesh_sdk::{AgentMeshClient, EmbeddedAgentMesh};

let mesh = EmbeddedAgentMesh::boot(true)?;
let res = mesh.ask_agents("Check ORD-1001 SLA")?;

let client = AgentMeshClient::connect("https://geometal.store/agentmesh");
let tools = client.list_mcp_tools().await?;
```

### Gọi A2A Multi-Agent qua HTTP JSON-RPC
```sh
curl -X POST https://geometal.store/agentmesh/a2a/jsonrpc \
  -H "Content-Type: application/json" \
  -d '{"jsonrpc":"2.0","id":1,"method":"message/send","params":{"prompt":"Check order ORD-1001 SLA"}}'
```

### Gọi MCP Tool trực tiếp qua HTTP
```sh
curl -X POST https://geometal.store/agentmesh/mcp \
  -H "Content-Type: application/json" \
  -H "X-MCP-Profile: cto-admin" \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"erp_lookup_order","arguments":{"order_id":"ORD-1001"}}}'
```

---

## 6. Bước 5 — Tự Host Production lên VPS riêng (Systemd + Nginx + HTTPS)

1. Tải binary bản phát hành về `/opt/agentmesh-rs/agentmesh`:
   ```sh
   mkdir -p /opt/agentmesh-rs/data /opt/agentmesh-rs/media
   curl -fsSL https://github.com/nhkhangit/agentmesh-rs/releases/latest/download/agentmesh-linux-x86_64 -o /opt/agentmesh-rs/agentmesh
   chmod +x /opt/agentmesh-rs/agentmesh
   ```
2. Cài systemd unit [deploy/systemd/agentmesh-rs.service](../deploy/systemd/agentmesh-rs.service) (giới hạn RAM `MemoryMax=128M`, thực tế tiêu thụ chỉ ~1.5 MB):
   ```sh
   sudo cp deploy/systemd/agentmesh-rs.service /etc/systemd/system/agentmesh-rs.service
   sudo systemctl daemon-reload && sudo systemctl enable --now agentmesh-rs
   ```
3. Gắn cấu hình Nginx reverse proxy [deploy/nginx/agentmesh-subpath.conf](../deploy/nginx/agentmesh-subpath.conf) (hỗ trợ WebSocket `/ws/voice/*`, header `X-Forwarded-Prefix`, và static MP4 streaming `/agentmesh/media/`), sau đó chạy `sudo nginx -t && sudo systemctl reload nginx`.
