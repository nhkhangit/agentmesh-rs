//! Feature #17: HMAC-SHA256 Webhook Signer & Replay-Protected Verifier.

use chrono::Utc;
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::{MeshError, MeshResult};

type HmacSha256 = Hmac<Sha256>;

pub fn sign_webhook(secret: &str, timestamp_secs: i64, body: &[u8]) -> MeshResult<String> {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|e| MeshError::Internal(format!("hmac key init error: {e}")))?;
    mac.update(timestamp_secs.to_string().as_bytes());
    mac.update(b".");
    mac.update(body);
    let sig = hex::encode(mac.finalize().into_bytes());
    Ok(format!("t={timestamp_secs},v1={sig}"))
}

pub fn verify_webhook(
    secret: &str,
    signature_header: &str,
    body: &[u8],
    max_skew_secs: i64,
) -> MeshResult<()> {
    let mut ts_opt: Option<i64> = None;
    let mut sig_opt: Option<&str> = None;
    for part in signature_header.split(',') {
        if let Some(t) = part.trim().strip_prefix("t=") {
            ts_opt = t.parse::<i64>().ok();
        } else if let Some(s) = part.trim().strip_prefix("v1=") {
            sig_opt = Some(s);
        }
    }
    let ts = ts_opt.ok_or_else(|| MeshError::Unauthorized("missing webhook timestamp".into()))?;
    let provided =
        sig_opt.ok_or_else(|| MeshError::Unauthorized("missing webhook v1 signature".into()))?;

    let now = Utc::now().timestamp();
    if (now - ts).abs() > max_skew_secs {
        return Err(MeshError::Unauthorized(
            "webhook timestamp outside allowed replay window".into(),
        ));
    }

    let expected_header = sign_webhook(secret, ts, body)?;
    let expected_sig = expected_header
        .split("v1=")
        .nth(1)
        .unwrap_or_default();

    if constant_time_eq(provided.as_bytes(), expected_sig.as_bytes()) {
        Ok(())
    } else {
        Err(MeshError::Unauthorized("invalid webhook HMAC signature".into()))
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0_u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}
