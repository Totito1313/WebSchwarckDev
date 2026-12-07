//! El enlace público de un documento (`/documento/#token`), como lo crea el panel «Compartir»
//! (`Paneles.jsx:288`, `createShare` de `worker/index.js:844`) y como lo lee la función
//! `supabase/functions/public-doc`: un token de 32 caracteres (24 bytes en base64url), una sal de
//! 16 bytes en hexadecimal y, si lleva contraseña, su PBKDF2-SHA256 (100 000 vueltas, 32 bytes en
//! hexadecimal). La fila va a `crm_doc_shares` por la cola de sincronización (`crm_sync_push`).
//!
//! SHA-256, HMAC y PBKDF2 están escritos aquí (FIPS 180-4, RFC 2104, RFC 8018) para no depender
//! de ninguna librería nueva; las pruebas los comparan con los vectores publicados.

use crate::Result;
use crate::db::LocalDb;
use crate::models::now_iso;
use serde_json::{Value, json};

/// Dónde vive la página pública (`location.origin` del panel web).
pub const SHARE_ORIGIN: &str = "https://schwarckdev.com";
/// `SHARE_DAYS` del servidor: las caducidades que acepta.
pub const SHARE_DAYS: &[u32] = &[0, 7, 30, 90];
/// Vueltas de PBKDF2 de `hashSharePassword`.
const SHARE_ITERATIONS: u32 = 100_000;

/// `${location.origin}/documento/#${token}`.
pub fn share_url(token: &str) -> String {
    format!("{SHARE_ORIGIN}/documento/#{token}")
}

/// `?vista=panel`: la vista que abre «Abrir» desde el panel.
pub fn share_panel_url(token: &str) -> String {
    format!("{SHARE_ORIGIN}/documento/?vista=panel#{token}")
}

/* ── SHA-256 (FIPS 180-4) ─────────────────────────────────────────────── */

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3,
    0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13,
    0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208,
    0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

#[derive(Clone)]
struct Sha256 {
    h: [u32; 8],
    buf: [u8; 64],
    used: usize,
    len: u64,
}

impl Sha256 {
    fn new() -> Self {
        Self {
            h: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19],
            buf: [0; 64],
            used: 0,
            len: 0,
        }
    }

    fn compress(h: &mut [u32; 8], block: &[u8; 64]) {
        let mut w = [0u32; 64];
        for (i, chunk) in block.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.len = self.len.wrapping_add(data.len() as u64);
        while !data.is_empty() {
            let take = (64 - self.used).min(data.len());
            self.buf[self.used..self.used + take].copy_from_slice(&data[..take]);
            self.used += take;
            data = &data[take..];
            if self.used == 64 {
                let block = self.buf;
                Self::compress(&mut self.h, &block);
                self.used = 0;
            }
        }
    }

    fn finish(mut self) -> [u8; 32] {
        let bits = self.len.wrapping_mul(8);
        self.update(&[0x80]);
        while self.used != 56 {
            self.update(&[0]);
        }
        self.update(&bits.to_be_bytes());
        let mut out = [0u8; 32];
        for (chunk, word) in out.chunks_exact_mut(4).zip(self.h) {
            chunk.copy_from_slice(&word.to_be_bytes());
        }
        out
    }
}

/// SHA-256 de unos bytes.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut s = Sha256::new();
    s.update(data);
    s.finish()
}

/// HMAC-SHA256 con los estados interior y exterior ya preparados (para repetirlo en PBKDF2).
#[derive(Clone)]
struct Hmac {
    inner: Sha256,
    outer: Sha256,
}

impl Hmac {
    fn new(key: &[u8]) -> Self {
        let mut k = [0u8; 64];
        if key.len() > 64 {
            k[..32].copy_from_slice(&sha256(key));
        } else {
            k[..key.len()].copy_from_slice(key);
        }
        let mut inner = Sha256::new();
        let mut outer = Sha256::new();
        inner.update(&k.map(|b| b ^ 0x36));
        outer.update(&k.map(|b| b ^ 0x5c));
        Self { inner, outer }
    }

    fn mac(&self, msg: &[u8]) -> [u8; 32] {
        let mut i = self.inner.clone();
        i.update(msg);
        let mut o = self.outer.clone();
        o.update(&i.finish());
        o.finish()
    }
}

/// HMAC-SHA256 (RFC 2104).
pub fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    Hmac::new(key).mac(msg)
}

/// PBKDF2-HMAC-SHA256 (RFC 8018) con una clave derivada de 32 bytes (un solo bloque, `deriveBits(…, 256)`).
pub fn pbkdf2_sha256(password: &[u8], salt: &[u8], iterations: u32) -> [u8; 32] {
    let prf = Hmac::new(password);
    let mut first = Vec::with_capacity(salt.len() + 4);
    first.extend_from_slice(salt);
    first.extend_from_slice(&1u32.to_be_bytes());
    let mut u = prf.mac(&first);
    let mut out = u;
    for _ in 1..iterations.max(1) {
        u = prf.mac(&u);
        for (o, x) in out.iter_mut().zip(u) {
            *o ^= x;
        }
    }
    out
}

/// `hex(bytes)` en minúsculas.
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// `b64url(bytes)`: base64 «url-safe» sin relleno.
pub fn b64url(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        let take = chunk.len() + 1;
        for i in 0..take {
            out.push(A[((n >> (18 - 6 * i)) & 63) as usize] as char);
        }
    }
    out
}

/// `hashSharePassword(password, salt)`: la sal va como texto (el hexadecimal), igual que en el servidor.
pub fn hash_share_password(password: &str, salt: &str) -> String {
    hex(&pbkdf2_sha256(password.as_bytes(), salt.as_bytes(), SHARE_ITERATIONS))
}

/// Bytes aleatorios del sistema (`crypto.getRandomValues`). Si el sistema no responde, mezcla la
/// hora y un contador con SHA-256 para no quedarse nunca sin token.
fn random_bytes(n: usize) -> Vec<u8> {
    let mut out = vec![0u8; n];
    if getrandom::getrandom(&mut out).is_ok() {
        return out;
    }
    let seed = format!("{}|{}", crate::models::gen_crm_id("rnd"), chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default());
    let mut block = sha256(seed.as_bytes());
    for (i, b) in out.iter_mut().enumerate() {
        if i % 32 == 0 && i > 0 {
            block = sha256(&block);
        }
        *b = block[i % 32];
    }
    out
}

/// Lo que devuelve `createShare` y se guarda en `doc.share`.
pub fn share_record(token: &str, expires_ms: i64, has_password: bool, created_at: &str) -> Value {
    json!({ "token": token, "expiresAt": expires_ms, "hasPassword": has_password, "createdAt": created_at })
}

/// Comprueba la contraseña y la caducidad como el formulario y el servidor.
pub fn check_share_input(password: &str, days: u32) -> std::result::Result<(), &'static str> {
    let n = password.chars().count();
    if n > 0 && n < 4 {
        return Err("La contraseña necesita al menos 4 caracteres.");
    }
    if n > 100 {
        return Err("La contraseña debe tener entre 4 y 100 caracteres.");
    }
    if !SHARE_DAYS.contains(&days) {
        return Err("Caducidad no válida.");
    }
    Ok(())
}

impl LocalDb {
    /// `createShare`: crea el enlace del documento (fila de `crm_doc_shares`, a la cola) y devuelve
    /// el `share` que la hoja guarda. La contraseña ya viene recortada (`password.trim()`).
    pub fn create_doc_share(&self, doc_id: &str, password: &str, days: u32) -> Result<std::result::Result<Value, &'static str>> {
        if let Err(msg) = check_share_input(password, days) {
            return Ok(Err(msg));
        }
        if !self.list_docs()?.iter().any(|d| d.id == doc_id) {
            return Ok(Err("Guarda el documento antes de compartirlo."));
        }
        let token = b64url(&random_bytes(24));
        let salt = hex(&random_bytes(16));
        let hash = if password.is_empty() { String::new() } else { hash_share_password(password, &salt) };
        let now = chrono::Utc::now();
        let created_at = now_iso();
        let (expires_ms, expires_iso) = if days > 0 {
            let at = now + chrono::Duration::days(i64::from(days));
            (at.timestamp_millis(), at.to_rfc3339())
        } else {
            (0, String::new())
        };
        self.upsert_crm_local(
            "crm_doc_shares",
            &token,
            &json!({
                "id": token,
                "doc_id": doc_id,
                "salt": salt,
                "password_hash": hash,
                "expires_at": expires_iso,
                "revoked_at": "",
                "data": { "docId": doc_id, "salt": salt, "hash": hash, "expiresAt": expires_ms, "createdAt": created_at },
            }),
        )?;
        Ok(Ok(share_record(&token, expires_ms, !password.is_empty(), &created_at)))
    }

    /// «Desactivar enlace» (`DELETE /crm/share/:token`): quien lo tenga ya no podrá abrirlo.
    pub fn revoke_doc_share(&self, token: &str) -> Result<()> {
        self.delete_crm_local("crm_doc_shares", token)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_hmac_and_pbkdf2_match_published_vectors() {
        assert_eq!(hex(&sha256(b"")), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(hex(&sha256(b"abc")), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert_eq!(
            hex(&sha256(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq")),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // RFC 4231, caso 2.
        assert_eq!(hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
        // PBKDF2-HMAC-SHA256 con «password» / «salt».
        assert_eq!(hex(&pbkdf2_sha256(b"password", b"salt", 1)), "120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b");
        assert_eq!(hex(&pbkdf2_sha256(b"password", b"salt", 2)), "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43");
        assert_eq!(hex(&pbkdf2_sha256(b"password", b"salt", 4096)), "c5e478d59288c841aa530db6845c4c8d962893a001ce4e11a4963873aa98134a");
    }

    #[test]
    fn tokens_and_rows_follow_create_share() {
        assert_eq!(b64url(&[0xfb, 0xff]), "-_8");
        assert_eq!(b64url(b"Man"), "TWFu");
        let token = b64url(&random_bytes(24));
        assert_eq!(token.len(), 32);
        assert!(token.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_eq!(check_share_input("abc", 0), Err("La contraseña necesita al menos 4 caracteres."));
        assert_eq!(check_share_input("", 15), Err("Caducidad no válida."));
        assert!(check_share_input("", 7).is_ok());

        let db = LocalDb::open_in_memory().unwrap();
        let s = db.load_settings().unwrap();
        let doc = db.save_doc_value(&crate::editor::new_doc("invoice", None, &s, &[])).unwrap();
        assert_eq!(db.create_doc_share("nope", "", 0).unwrap(), Err("Guarda el documento antes de compartirlo."));
        let share = db.create_doc_share(&doc.id, "clave1", 7).unwrap().unwrap();
        let token = share["token"].as_str().unwrap().to_string();
        assert_eq!(token.len(), 32);
        assert_eq!(share["hasPassword"], true);
        assert!(share["expiresAt"].as_i64().unwrap() > chrono::Utc::now().timestamp_millis());
        let row = db.get_crm_row("crm_doc_shares", &token).unwrap().unwrap();
        assert_eq!(row["doc_id"], doc.id.as_str());
        let salt = row["salt"].as_str().unwrap();
        assert_eq!(salt.len(), 32);
        assert_eq!(row["password_hash"], hash_share_password("clave1", salt));
        assert_eq!(share_url(&token), format!("https://schwarckdev.com/documento/#{token}"));
        db.revoke_doc_share(&token).unwrap();
        assert!(db.get_crm_row("crm_doc_shares", &token).unwrap().is_none());
    }
}
