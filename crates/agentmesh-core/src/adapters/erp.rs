//! Feature #22: ERP & Order Fulfillment Adapter (Orders, Inventory, SLA & Refunds).

use std::collections::HashMap;

use parking_lot::RwLock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::adapters::sdk::{BoxFuture, EnterpriseAdapter};
use crate::kernel::tenant::TenantContext;
use crate::{MeshError, MeshResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErpOrder {
    pub order_id: String,
    pub account_id: String,
    pub sku: String,
    pub amount_usd: f64,
    pub status: String,
    pub eta_hours: u32,
    pub sla_breached: bool,
}

#[derive(Debug)]
pub struct ErpAdapter {
    orders: RwLock<HashMap<String, ErpOrder>>,
    inventory: RwLock<HashMap<String, u32>>,
}

impl Default for ErpAdapter {
    fn default() -> Self {
        Self::new_seeded()
    }
}

impl ErpAdapter {
    pub fn new_seeded() -> Self {
        let mut orders = HashMap::new();
        for o in [
            ErpOrder {
                order_id: "ORD-1001".into(),
                account_id: "ACC-901".into(),
                sku: "ENT-SEAT-100".into(),
                amount_usd: 12_500.0,
                status: "delayed_customs".into(),
                eta_hours: 18,
                sla_breached: true,
            },
            ErpOrder {
                order_id: "ORD-1002".into(),
                account_id: "ACC-902".into(),
                sku: "EDGE-GW-20".into(),
                amount_usd: 8_400.0,
                status: "shipped_in_transit".into(),
                eta_hours: 6,
                sla_breached: false,
            },
            ErpOrder {
                order_id: "ORD-1003".into(),
                account_id: "ACC-903".into(),
                sku: "SOC2-AUDIT-PACK".into(),
                amount_usd: 15_000.0,
                status: "fulfilled".into(),
                eta_hours: 0,
                sla_breached: false,
            },
        ] {
            orders.insert(o.order_id.clone(), o);
        }
        let mut inv = HashMap::new();
        inv.insert("ENT-SEAT-100".into(), 450);
        inv.insert("EDGE-GW-20".into(), 32);
        inv.insert("SOC2-AUDIT-PACK".into(), 999);
        Self {
            orders: RwLock::new(orders),
            inventory: RwLock::new(inv),
        }
    }

    pub fn lookup_order(&self, order_id: &str) -> MeshResult<ErpOrder> {
        self.orders
            .read()
            .get(order_id)
            .cloned()
            .ok_or_else(|| MeshError::NotFound(format!("order '{order_id}' not found")))
    }

    pub fn list_orders(&self) -> Vec<ErpOrder> {
        let mut out: Vec<ErpOrder> = self.orders.read().values().cloned().collect();
        out.sort_by(|a, b| a.order_id.cmp(&b.order_id));
        out
    }

    pub fn reserve_inventory(&self, sku: &str, qty: u32) -> MeshResult<u32> {
        let mut guard = self.inventory.write();
        let avail = guard
            .get_mut(sku)
            .ok_or_else(|| MeshError::NotFound(format!("SKU '{sku}' not found")))?;
        if *avail < qty {
            return Err(MeshError::Validation(format!(
                "insufficient stock for '{sku}' (available={avail}, requested={qty})"
            )));
        }
        *avail -= qty;
        Ok(*avail)
    }

    pub fn issue_credit(&self, order_id: &str, credit_usd: f64) -> MeshResult<ErpOrder> {
        let mut guard = self.orders.write();
        let ord = guard
            .get_mut(order_id)
            .ok_or_else(|| MeshError::NotFound(format!("order '{order_id}' not found")))?;
        if credit_usd <= 0.0 || credit_usd > ord.amount_usd {
            return Err(MeshError::Validation("invalid credit amount".into()));
        }
        ord.status = format!("credit_issued_${credit_usd:.0}");
        Ok(ord.clone())
    }
}

impl EnterpriseAdapter for ErpAdapter {
    fn id(&self) -> &str {
        "erp"
    }

    fn description(&self) -> &str {
        "ERP orders, inventory reservation, SLA breach tracking & credit issuance"
    }

    fn actions(&self) -> Vec<String> {
        vec![
            "lookup_order".into(),
            "list_orders".into(),
            "reserve_inventory".into(),
            "issue_credit".into(),
        ]
    }

    fn invoke<'a>(
        &'a self,
        _tenant: &'a TenantContext,
        action: &'a str,
        params: Value,
    ) -> BoxFuture<'a, MeshResult<Value>> {
        Box::pin(async move {
            match action {
                "lookup_order" => {
                    let id = params["order_id"]
                        .as_str()
                        .ok_or_else(|| MeshError::Validation("missing order_id".into()))?;
                    Ok(serde_json::to_value(self.lookup_order(id)?).unwrap_or(Value::Null))
                }
                "list_orders" => Ok(json!({ "orders": self.list_orders() })),
                "reserve_inventory" => {
                    let sku = params["sku"]
                        .as_str()
                        .ok_or_else(|| MeshError::Validation("missing sku".into()))?;
                    let qty = params["qty"].as_u64().unwrap_or(1) as u32;
                    let remaining = self.reserve_inventory(sku, qty)?;
                    Ok(json!({ "sku": sku, "remaining": remaining }))
                }
                "issue_credit" => {
                    let id = params["order_id"]
                        .as_str()
                        .ok_or_else(|| MeshError::Validation("missing order_id".into()))?;
                    let amount = params["credit_usd"].as_f64().unwrap_or(0.0);
                    let updated = self.issue_credit(id, amount)?;
                    Ok(serde_json::to_value(updated).unwrap_or(Value::Null))
                }
                _ => Err(MeshError::Validation(format!(
                    "unsupported ERP action '{action}'"
                ))),
            }
        })
    }
}
