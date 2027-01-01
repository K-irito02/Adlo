//! Extension wire snapshot types (ported from OpenCode `extensions/mod.rs`, MIT).
//! The MV3 extension host itself is ported with the CEF OSR slice.
#![allow(dead_code)] // dead-code-allow: extension manifest/registry surface shared with CEF extension host

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtensionActionSnapshot {
    pub ext_id: String,
    pub name: String,
    pub version: String,
    pub title: String,
    pub popup: Option<String>,
    pub options: Option<String>,
    pub icon: Option<String>,
    pub badge_text: String,
    pub badge_color: Option<String>,
    pub badge_text_color: Option<String>,
    pub enabled: bool,
}

/// One verified unpacked extension registered with the engine host.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ExtensionManifest {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub action: Option<ExtensionActionSnapshot>,
}

/// Permissions the extension host currently recognizes (MV3 subset).
pub const KNOWN_PERMISSIONS: &[&str] = &[
    "tabs",
    "storage",
    "notifications",
    "scripting",
    "activeTab",
    "alarms",
];

/// Validate a Chromium extension id: 32 lowercase letters in `a..=p`.
pub fn validate_extension_id(id: &str) -> Result<(), String> {
    if id.len() == 32 && id.bytes().all(|b| (b'a'..=b'p').contains(&b)) {
        Ok(())
    } else {
        Err(format!("invalid extension id: {id}"))
    }
}

/// Minimal CRX container validation: magic `Cr24`, supported version (2 or 3)
/// and non-empty header. Cryptographic CRX3 proof verification is in `verify_crx3_production`.
pub fn validate_crx_header(bytes: &[u8]) -> Result<u32, String> {
    if bytes.len() < 12 || &bytes[..4] != b"Cr24" {
        return Err("not a CRX archive (missing Cr24 magic)".into());
    }
    let version = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if version != 2 && version != 3 {
        return Err(format!("unsupported CRX version {version}"));
    }
    let header_size = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    if header_size == 0 || bytes.len() < 12 + header_size as usize {
        return Err("CRX header is empty or truncated".into());
    }
    Ok(version)
}

/// Derive the Chromium extension id from a CRX public key: first 16 bytes of
/// SHA-256(pubkey), each hex nibble mapped to `a..=p`.
pub fn extension_id_from_public_key(public_key: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(public_key);
    let mut id = String::with_capacity(32);
    for byte in &digest[..16] {
        id.push((b'a' + (byte >> 4)) as char);
        id.push((b'a' + (byte & 0x0f)) as char);
    }
    id
}

/// Parsed CRX3 protobuf header proof summary (counts and signed_header_data presence).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Crx3Header {
    pub rsa_proofs: usize,
    pub ecdsa_proofs: usize,
    pub has_signed_header_data: bool,
}

fn read_varint(data: &[u8], pos: &mut usize) -> Result<u64, String> {
    let mut result = 0u64;
    let mut shift = 0u32;
    loop {
        let byte = *data
            .get(*pos)
            .ok_or_else(|| "truncated varint".to_string())?;
        *pos += 1;
        result |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return Ok(result);
        }
        shift += 7;
        if shift >= 64 {
            return Err("varint overflow".into());
        }
    }
}

/// Validate CRX3 header structure: `Cr24` v3 + protobuf header carrying at
/// least one RSA/ECDSA proof (`sha256_with_rsa`=2 / `sha256_with_ecdsa`=3)
/// and `signed_header_data` (10000).
pub fn parse_crx3_header(bytes: &[u8]) -> Result<Crx3Header, String> {
    let version = validate_crx_header(bytes)?;
    if version != 3 {
        return Err(format!("CRX version {version} is not CRX3"));
    }
    let header_size = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let header = &bytes[12..12 + header_size];
    let mut pos = 0usize;
    let mut parsed = Crx3Header {
        rsa_proofs: 0,
        ecdsa_proofs: 0,
        has_signed_header_data: false,
    };
    while pos < header.len() {
        let key = read_varint(header, &mut pos)?;
        let field = key >> 3;
        let wire = key & 0x7;
        if wire != 2 {
            return Err(format!("unexpected wire type {wire} in CRX3 header"));
        }
        let len = read_varint(header, &mut pos)? as usize;
        if pos + len > header.len() {
            return Err("truncated CRX3 header field".into());
        }
        match field {
            2 => parsed.rsa_proofs += 1,
            3 => parsed.ecdsa_proofs += 1,
            10000 => parsed.has_signed_header_data = true,
            _ => {}
        }
        pos += len;
    }
    if parsed.rsa_proofs + parsed.ecdsa_proofs == 0 || !parsed.has_signed_header_data {
        return Err("CRX3 header lacks proof or signed_header_data".into());
    }
    Ok(parsed)
}

fn read_len_bytes<'a>(data: &'a [u8], pos: &mut usize) -> Result<&'a [u8], String> {
    let len = read_varint(data, pos)? as usize;
    let end = pos
        .checked_add(len)
        .ok_or_else(|| "length overflow".to_string())?;
    let slice = data
        .get(*pos..end)
        .ok_or_else(|| "truncated length field".to_string())?;
    *pos = end;
    Ok(slice)
}

fn protobuf_fields(data: &[u8]) -> Result<Vec<(u64, &[u8])>, String> {
    let mut pos = 0usize;
    let mut out = Vec::new();
    while pos < data.len() {
        let key = read_varint(data, &mut pos)?;
        if key & 0x7 != 2 {
            return Err("expected length-delimited field".into());
        }
        out.push((key >> 3, read_len_bytes(data, &mut pos)?));
    }
    Ok(out)
}

/// Signature verifier plug-point for CRX3 proofs (RSA/ECDSA cryptography is
/// supplied by the host's crypto backend; tests can inject a deterministic fake).
pub trait Crx3SignatureVerifier {
    fn verify(&self, public_key: &[u8], signature: &[u8], signed_header_data: &[u8]) -> bool;
    /// Verify a proof in the context of its CRX3 protobuf field number (2=RSA, 3=ECDSA).
    fn verify_for_field(
        &self,
        _field: u64,
        public_key: &[u8],
        signature: &[u8],
        signed_header_data: &[u8],
    ) -> bool {
        self.verify(public_key, signature, signed_header_data)
    }
}

const CRX3_SIGNED_DATA_PREFIX: &[u8] = b"CRX3 SignedData\0";

fn crx3_id_from_crx_id(crx_id: &[u8]) -> String {
    let mut id = String::with_capacity(32);
    for byte in crx_id {
        id.push((b'a' + (byte >> 4)) as char);
        id.push((b'a' + (byte & 0x0f)) as char);
    }
    id
}

/// Iterate the CRX3 RSA/ECDSA proofs in header order, verify each proof's
/// signature over `"CRX3 SignedData\0" || le32(len) || signed_header_data ||
/// archive` with the algorithm bound to its proof field (2 = RSA, 3 = ECDSA),
/// and return the first public key that verifies. Requires
/// `signed_header_data.crx_id` (16 bytes) to match that public key's id.
pub fn verify_crx3_with(
    bytes: &[u8],
    verifier: &impl Crx3SignatureVerifier,
) -> Result<String, String> {
    let _ = parse_crx3_header(bytes)?;
    let header_size = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let fields = protobuf_fields(&bytes[12..12 + header_size])?;
    let proofs: Vec<(u64, &[u8])> = fields
        .iter()
        .filter(|(field, _)| *field == 2 || *field == 3)
        .copied()
        .collect();
    if proofs.is_empty() {
        return Err("CRX3 header has no RSA/ECDSA proof".to_string());
    }
    let signed_payload = fields
        .iter()
        .find(|(field, _)| *field == 10000)
        .map(|(_, payload)| *payload)
        .ok_or_else(|| "CRX3 header lacks signed_header_data".to_string())?;
    let archive = &bytes[12 + header_size..];
    if archive.is_empty() {
        return Err("CRX3 archive payload is empty".into());
    }
    let signed_len = u32::try_from(signed_payload.len())
        .map_err(|_| "CRX3 signed_header_data is too large".to_string())?;
    let mut signed_message = Vec::with_capacity(
        CRX3_SIGNED_DATA_PREFIX.len() + 4 + signed_payload.len() + archive.len(),
    );
    signed_message.extend_from_slice(CRX3_SIGNED_DATA_PREFIX);
    signed_message.extend_from_slice(&signed_len.to_le_bytes());
    signed_message.extend_from_slice(signed_payload);
    signed_message.extend_from_slice(archive);
    let signed_fields = protobuf_fields(signed_payload)?;
    let crx_id = signed_fields
        .iter()
        .find(|(field, _)| *field == 1)
        .map(|(_, payload)| *payload)
        .ok_or_else(|| "CRX3 signed_header_data lacks crx_id".to_string())?;
    if crx_id.len() != 16 {
        return Err("CRX3 crx_id must be 16 bytes".into());
    }
    let mut verified_key: Option<&[u8]> = None;
    for (field, proof) in proofs {
        let proof_fields = protobuf_fields(proof)?;
        let Some(public_key) = proof_fields
            .iter()
            .find(|(field, _)| *field == 1)
            .map(|(_, payload)| *payload)
            .filter(|key| !key.is_empty())
        else {
            continue;
        };
        let Some(signature) = proof_fields
            .iter()
            .find(|(field, _)| *field == 2)
            .map(|(_, payload)| *payload)
            .filter(|sig| !sig.is_empty())
        else {
            continue;
        };
        if verifier.verify_for_field(field, public_key, signature, &signed_message) {
            verified_key = Some(public_key);
            break;
        }
    }
    let Some(public_key) = verified_key else {
        return Err("CRX3 signature verification failed".into());
    };
    let derived = extension_id_from_public_key(public_key);
    if crx3_id_from_crx_id(crx_id) != derived {
        return Err("CRX3 crx_id does not match public key".into());
    }
    Ok(derived)
}

/// Production RSA verifier for CRX3 `sha256_with_rsa` proofs (RSASSA-PKCS1-v1_5
/// with SHA-256 over the CRX3 SignedData message, public key as X.509 SPKI DER).
pub struct RsaPkcs1Sha256Verifier;

impl Crx3SignatureVerifier for RsaPkcs1Sha256Verifier {
    fn verify(&self, public_key: &[u8], signature: &[u8], signed_header_data: &[u8]) -> bool {
        use rsa::RsaPublicKey;
        use rsa::pkcs1v15::{Signature, VerifyingKey};
        use rsa::pkcs8::DecodePublicKey;
        use rsa::signature::Verifier;
        let Ok(key) = RsaPublicKey::from_public_key_der(public_key) else {
            return false;
        };
        let Ok(signature) = Signature::try_from(signature) else {
            return false;
        };
        VerifyingKey::<sha2::Sha256>::new(key)
            .verify(signed_header_data, &signature)
            .is_ok()
    }
}

/// Production ECDSA P-256 SHA-256 verifier for CRX3 `sha256_with_ecdsa` proofs
/// (public key SPKI DER, ASN.1 DER signature over the CRX3 SignedData message).
pub struct EcdsaP256Sha256Verifier;

impl Crx3SignatureVerifier for EcdsaP256Sha256Verifier {
    fn verify(&self, public_key: &[u8], signature: &[u8], signed_header_data: &[u8]) -> bool {
        use p256::ecdsa::signature::Verifier;
        use p256::ecdsa::{Signature, VerifyingKey};
        use p256::pkcs8::DecodePublicKey;
        let Ok(key) = VerifyingKey::from_public_key_der(public_key) else {
            return false;
        };
        let Ok(signature) = Signature::from_der(signature) else {
            return false;
        };
        key.verify(signed_header_data, &signature).is_ok()
    }
}

/// Production CRX3 verifier: accepts either RSA PKCS#1 v1.5 SHA-256 or ECDSA
/// P-256 SHA-256 proofs.
pub struct AdloCrx3Verifier;

impl Crx3SignatureVerifier for AdloCrx3Verifier {
    fn verify(&self, public_key: &[u8], signature: &[u8], signed_header_data: &[u8]) -> bool {
        RsaPkcs1Sha256Verifier.verify(public_key, signature, signed_header_data)
            || EcdsaP256Sha256Verifier.verify(public_key, signature, signed_header_data)
    }

    fn verify_for_field(
        &self,
        field: u64,
        public_key: &[u8],
        signature: &[u8],
        signed_header_data: &[u8],
    ) -> bool {
        match field {
            2 => RsaPkcs1Sha256Verifier.verify(public_key, signature, signed_header_data),
            3 => EcdsaP256Sha256Verifier.verify(public_key, signature, signed_header_data),
            _ => false,
        }
    }
}

/// Verify a CRX archive with the production RSA/ECDSA verifier and return the
/// trusted extension id.
pub fn verify_crx3_production(bytes: &[u8]) -> Result<String, String> {
    verify_crx3_with(bytes, &AdloCrx3Verifier)
}

/// Register a verified CRX3 archive's extension id (crypto verification must
/// succeed before the manifest can be registered).
pub fn verify_and_register_extension(
    registry: &mut ExtensionRegistry,
    bytes: &[u8],
    manifest: ExtensionManifest,
) -> Result<String, String> {
    let id = verify_crx3_production(bytes)?;
    if manifest.id != id {
        return Err("manifest id does not match CRX public key id".into());
    }
    if !registry.register(manifest) {
        return Err("extension manifest rejected".into());
    }
    Ok(id)
}

/// Extract the first CRX3 proof public key (X.509 SPKI DER).
pub fn crx3_public_key(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let _ = parse_crx3_header(bytes)?;
    let header_size = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let fields = protobuf_fields(&bytes[12..12 + header_size])?;
    let proof = fields
        .iter()
        .find(|(field, _)| *field == 2 || *field == 3)
        .map(|(_, payload)| *payload)
        .ok_or_else(|| "CRX3 header has no RSA/ECDSA proof".to_string())?;
    let proof_fields = protobuf_fields(proof)?;
    proof_fields
        .iter()
        .find(|(field, _)| *field == 1)
        .map(|(_, payload)| payload.to_vec())
        .filter(|key| !key.is_empty())
        .ok_or_else(|| "CRX3 proof lacks public key".to_string())
}

/// Make the unpacked `manifest.json` carry the CRX public key so Chromium
/// derives the same extension id for the loaded directory. A differing
/// existing key is rejected.
pub fn ensure_manifest_key(
    manifest_path: &std::path::Path,
    public_key: &[u8],
) -> Result<(), String> {
    let raw =
        std::fs::read(manifest_path).map_err(|e| format!("read unpacked manifest.json: {e}"))?;
    let mut value: serde_json::Value =
        serde_json::from_slice(&raw).map_err(|e| format!("parse unpacked manifest.json: {e}"))?;
    let expected = crate::protocol::base64_encode(public_key);
    if let Some(existing) = value.get("key").and_then(|v| v.as_str()) {
        if existing.trim() != expected {
            return Err("extension manifest key does not match CRX public key".into());
        }
        return Ok(());
    }
    let object = value
        .as_object_mut()
        .ok_or_else(|| "extension manifest.json is not an object".to_string())?;
    object.insert("key".to_string(), serde_json::Value::String(expected));
    let patched = serde_json::to_vec_pretty(&value)
        .map_err(|e| format!("serialize unpacked manifest.json: {e}"))?;
    std::fs::write(manifest_path, patched)
        .map_err(|e| format!("write unpacked manifest.json: {e}"))?;
    Ok(())
}

const MAX_EXTENSION_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const MAX_EXTENSION_TOTAL_BYTES: u64 = 128 * 1024 * 1024;

/// Byte offset where the ZIP payload starts after the CRX3 header.
pub fn crx_payload_offset(bytes: &[u8]) -> Result<usize, String> {
    validate_crx_header(bytes)?;
    let header_size = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    let offset = 12usize
        .checked_add(header_size)
        .ok_or_else(|| "CRX header offset overflow".to_string())?;
    if offset >= bytes.len() {
        return Err("CRX payload is empty".into());
    }
    Ok(offset)
}

/// Read `manifest.json` directly from a CRX3 ZIP payload without extracting it.
pub fn crx_manifest_bytes(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let offset = crx_payload_offset(bytes)?;
    let cursor = std::io::Cursor::new(&bytes[offset..]);
    let mut archive =
        zip::ZipArchive::new(cursor).map_err(|e| format!("invalid CRX zip payload: {e}"))?;
    let mut file = archive
        .by_name("manifest.json")
        .map_err(|e| format!("CRX payload lacks manifest.json: {e}"))?;
    let mut out = Vec::new();
    std::io::Read::read_to_end(&mut file, &mut out)
        .map_err(|e| format!("read extension manifest.json: {e}"))?;
    Ok(out)
}

fn icon_value(value: &serde_json::Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return Some(text.to_string());
    }
    let object = value.as_object()?;
    object
        .values()
        .find_map(|value| value.as_str())
        .map(str::to_string)
}

/// Build an `ExtensionManifest` from a Chromium `manifest.json` and the trusted
/// extension id derived from the CRX public key.
pub fn manifest_from_chrome_json(id: &str, json: &[u8]) -> Result<ExtensionManifest, String> {
    validate_extension_id(id)?;
    let value: serde_json::Value =
        serde_json::from_slice(json).map_err(|e| format!("parse extension manifest.json: {e}"))?;
    let name = value
        .get("name")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "extension manifest lacks name".to_string())?
        .to_string();
    let version = value
        .get("version")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "extension manifest lacks version".to_string())?
        .to_string();
    let permissions = value
        .get("permissions")
        .and_then(|v| v.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str())
                .map(str::to_string)
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    let options = value
        .get("options_ui")
        .and_then(|v| v.get("page"))
        .or_else(|| value.get("options_page"))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let action = value
        .get("action")
        .or_else(|| value.get("browser_action"))
        .and_then(|v| v.as_object())
        .map(|action| {
            let title = action
                .get("default_title")
                .and_then(|v| v.as_str())
                .unwrap_or(&name)
                .to_string();
            let popup = action
                .get("default_popup")
                .and_then(|v| v.as_str())
                .map(str::to_string);
            let icon = action
                .get("default_icon")
                .and_then(icon_value)
                .or_else(|| value.get("icons").and_then(icon_value));
            ExtensionActionSnapshot {
                ext_id: id.to_string(),
                name: name.clone(),
                version: version.clone(),
                title,
                popup,
                options: options.clone(),
                icon,
                badge_text: String::new(),
                badge_color: None,
                badge_text_color: None,
                enabled: true,
            }
        });
    Ok(ExtensionManifest {
        id: id.to_string(),
        name,
        version,
        permissions,
        action,
    })
}

/// Extract the ZIP payload of a verified CRX3 archive into `dest_dir`.
pub fn unpack_crx_payload(bytes: &[u8], dest_dir: &std::path::Path) -> Result<(), String> {
    let offset = crx_payload_offset(bytes)?;
    let cursor = std::io::Cursor::new(&bytes[offset..]);
    let mut archive =
        zip::ZipArchive::new(cursor).map_err(|e| format!("invalid CRX zip payload: {e}"))?;
    let mut total = 0u64;
    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|e| format!("read CRX zip entry {index}: {e}"))?;
        let size = entry.size();
        if size > MAX_EXTENSION_ENTRY_BYTES {
            return Err(format!("CRX entry exceeds size limit: {}", entry.name()));
        }
        total = total.saturating_add(size);
        if total > MAX_EXTENSION_TOTAL_BYTES {
            return Err("CRX payload exceeds total size limit".into());
        }
    }
    std::fs::create_dir_all(dest_dir).map_err(|e| format!("create extension dir: {e}"))?;
    archive
        .extract(dest_dir)
        .map_err(|e| format!("extract extension payload: {e}"))?;
    Ok(())
}

/// Validate an extension's requested permissions against the known allowlist.
pub fn validate_permissions(permissions: &[String]) -> Result<(), String> {
    for permission in permissions {
        if !KNOWN_PERMISSIONS.contains(&permission.as_str()) {
            return Err(format!("unknown extension permission: {permission}"));
        }
    }
    Ok(())
}

/// In-memory extension registry (MV3 host state comes with the CEF extension
/// host slice; this owns listing/unregistering snapshots for `EngineMsg::ExtensionsState`).
#[derive(Debug, Default)]
pub struct ExtensionRegistry {
    extensions: std::collections::BTreeMap<String, ExtensionManifest>,
}

impl ExtensionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, manifest: ExtensionManifest) -> bool {
        if validate_extension_id(&manifest.id).is_err()
            || manifest.version.trim().is_empty()
            || self.extensions.contains_key(&manifest.id)
        {
            return false;
        }
        if validate_permissions(&manifest.permissions).is_err() {
            return false;
        }
        self.extensions.insert(manifest.id.clone(), manifest);
        true
    }

    /// Replace an installed extension manifest with a freshly verified one.
    pub fn replace(&mut self, manifest: ExtensionManifest) -> bool {
        if validate_extension_id(&manifest.id).is_err()
            || manifest.version.trim().is_empty()
            || validate_permissions(&manifest.permissions).is_err()
        {
            return false;
        }
        self.extensions.insert(manifest.id.clone(), manifest);
        true
    }

    pub fn unregister(&mut self, ext_id: &str) -> bool {
        self.extensions.remove(ext_id).is_some()
    }

    pub fn get(&self, ext_id: &str) -> Option<&ExtensionManifest> {
        self.extensions.get(ext_id)
    }

    pub fn is_empty(&self) -> bool {
        self.extensions.is_empty()
    }

    pub fn actions(&self) -> Vec<ExtensionActionSnapshot> {
        self.extensions
            .values()
            .filter_map(|manifest| manifest.action.clone())
            .collect()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ShimMetrics {
    pub sw_boots: u64,
    pub sw_attach_to_resume_us: Vec<u64>,
    pub sw_shim_eval_us: Vec<u64>,
    pub page_boots: u64,
    pub page_attach_to_resume_us: Vec<u64>,
    pub page_shim_eval_us: Vec<u64>,
    pub rpc_calls: u64,
    pub sw_restarts: u64,
    #[serde(default)]
    pub sw_uncaught_exceptions: u64,
    #[serde(default)]
    pub sw_exception_samples: Vec<String>,
    #[serde(default)]
    pub sw_wakes: u64,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn manifest(id: &str) -> ExtensionManifest {
        ExtensionManifest {
            id: id.into(),
            name: "Demo".into(),
            version: "1.0.0".into(),
            permissions: vec!["tabs".into()],
            action: Some(ExtensionActionSnapshot {
                ext_id: id.into(),
                name: "Demo".into(),
                version: "1.0.0".into(),
                title: "Demo".into(),
                popup: None,
                options: None,
                icon: None,
                badge_text: String::new(),
                badge_color: None,
                badge_text_color: None,
                enabled: true,
            }),
        }
    }

    fn crx3_with_header_and_payload(header: &[u8], payload: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::from(*b"Cr24");
        bytes.extend_from_slice(&3u32.to_le_bytes());
        bytes.extend_from_slice(&(header.len() as u32).to_le_bytes());
        bytes.extend_from_slice(header);
        bytes.extend_from_slice(payload);
        bytes
    }

    fn crx3_with_header(header: &[u8]) -> Vec<u8> {
        crx3_with_header_and_payload(header, b"PK\x03\x04archive")
    }

    fn push_varint(out: &mut Vec<u8>, mut value: u64) {
        loop {
            let mut byte = (value & 0x7f) as u8;
            value >>= 7;
            if value > 0 {
                byte |= 0x80;
            }
            out.push(byte);
            if value == 0 {
                break;
            }
        }
    }

    fn pb_bytes(field: u64, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        push_varint(&mut out, (field << 3) | 2);
        push_varint(&mut out, payload.len() as u64);
        out.extend_from_slice(payload);
        out
    }

    fn crx3_signed_message(signed_header_data: &[u8], archive: &[u8]) -> Vec<u8> {
        let mut message = Vec::from(*b"CRX3 SignedData\0");
        message.extend_from_slice(&(signed_header_data.len() as u32).to_le_bytes());
        message.extend_from_slice(signed_header_data);
        message.extend_from_slice(archive);
        message
    }

    #[test]
    fn manifest_from_chrome_json_parses_permissions_action_and_options() {
        let id = "abcdefghijklmnopabcdefghijklmnop";
        let json = br#"{"manifest_version":3,"name":"Demo Ext","version":"1.2.3","permissions":["tabs","alarms"],"options_page":"options.html","action":{"default_title":"Demo","default_popup":"popup.html","default_icon":{"16":"icon16.png"}}}"#;
        let manifest = manifest_from_chrome_json(id, json).unwrap();
        assert_eq!(manifest.id, id);
        assert_eq!(manifest.name, "Demo Ext");
        assert_eq!(manifest.version, "1.2.3");
        assert_eq!(
            manifest.permissions,
            vec!["tabs".to_string(), "alarms".to_string()]
        );
        let action = manifest.action.unwrap();
        assert_eq!(action.ext_id, id);
        assert_eq!(action.title, "Demo");
        assert_eq!(action.popup.as_deref(), Some("popup.html"));
        assert_eq!(action.options.as_deref(), Some("options.html"));
        assert_eq!(action.icon.as_deref(), Some("icon16.png"));
        assert!(manifest_from_chrome_json("bad", br#"{"name":"x","version":"1"}"#).is_err());
        assert!(manifest_from_chrome_json(id, br#"{"version":"1"}"#).is_err());
    }

    #[test]
    fn crx3_identity_binds_public_key_crx_id_and_signed_payload() {
        use sha2::{Digest, Sha256};
        let pubkey = b"hello";
        let derived = extension_id_from_public_key(pubkey);
        let digest = Sha256::digest(pubkey);
        let crx_id = &digest[..16];
        let archive = b"PK\x03\x04archive";
        let signed = pb_bytes(1, crx_id);
        let message = crx3_signed_message(&signed, archive);
        let mut proof = pb_bytes(1, pubkey);
        proof.extend(pb_bytes(2, b"signature-bytes"));
        let mut header = pb_bytes(2, &proof);
        header.extend(pb_bytes(10000, &signed));
        let crx = crx3_with_header_and_payload(&header, archive);
        struct Deny;
        impl Crx3SignatureVerifier for Deny {
            fn verify(&self, _k: &[u8], _s: &[u8], _d: &[u8]) -> bool {
                false
            }
        }
        struct Allow;
        impl Crx3SignatureVerifier for Allow {
            fn verify(&self, _k: &[u8], _s: &[u8], _d: &[u8]) -> bool {
                true
            }
        }
        assert!(verify_crx3_with(&crx, &Deny).is_err());
        assert_eq!(verify_crx3_with(&crx, &Allow).unwrap(), derived);
        assert!(message.starts_with(b"CRX3 SignedData\0"));
        // mismatched crx_id is rejected
        let mut bad_header = pb_bytes(2, &proof);
        bad_header.extend(pb_bytes(10000, &pb_bytes(1, &[0u8; 16])));
        assert!(
            verify_crx3_with(&crx3_with_header(&bad_header), &Allow)
                .unwrap_err()
                .contains("crx_id does not match")
        );
        // missing/short crx_id is rejected
        let mut short_header = pb_bytes(2, &proof);
        short_header.extend(pb_bytes(10000, &pb_bytes(1, b"x")));
        assert!(
            verify_crx3_with(&crx3_with_header(&short_header), &Allow)
                .unwrap_err()
                .contains("crx_id must be 16 bytes")
        );
        // missing signature is rejected
        let no_sig = pb_bytes(1, &pb_bytes(1, pubkey));
        let mut header2 = pb_bytes(2, &no_sig);
        header2.extend(pb_bytes(10000, &signed));
        assert!(verify_crx3_with(&crx3_with_header(&header2), &Allow).is_err());

        // Invalid SPKI/signature must be rejected by the production verifier.
        assert!(!RsaPkcs1Sha256Verifier.verify(b"not-der", b"not-sig", b"data"));
        assert!(!EcdsaP256Sha256Verifier.verify(b"not-der", b"not-sig", b"data"));

        // ECDSA P-256 positive/negative verification with a deterministic key.
        {
            use p256::ecdsa::signature::Signer;
            use p256::ecdsa::{SigningKey, VerifyingKey};
            use p256::pkcs8::EncodePublicKey;
            let signing = SigningKey::from_slice(&[7u8; 32]).unwrap();
            let verifying = VerifyingKey::from(&signing);
            let public_key_der = verifying.to_public_key_der().unwrap().as_bytes().to_vec();
            let payload = b"signed-header-data";
            let sig: p256::ecdsa::DerSignature = signing.sign(payload);
            assert!(EcdsaP256Sha256Verifier.verify(&public_key_der, sig.as_bytes(), payload));
            assert!(!EcdsaP256Sha256Verifier.verify(&public_key_der, sig.as_bytes(), b"tampered"));
        }
    }

    #[test]
    fn production_verifier_accepts_real_ecdsa_crx3_and_registers_manifest() {
        use p256::ecdsa::signature::Signer;
        use p256::ecdsa::{SigningKey, VerifyingKey};
        use p256::pkcs8::EncodePublicKey;
        use sha2::{Digest, Sha256};
        let signing = SigningKey::from_slice(&[9u8; 32]).unwrap();
        let verifying = VerifyingKey::from(&signing);
        let public_key_der = verifying.to_public_key_der().unwrap().as_bytes().to_vec();
        let digest = Sha256::digest(&public_key_der);
        let crx_id = &digest[..16];
        let archive = b"PK\x03\x04archive";
        let signed_header_data = pb_bytes(1, crx_id);
        let message = crx3_signed_message(&signed_header_data, archive);
        let sig: p256::ecdsa::DerSignature = signing.sign(&message);
        let mut proof = pb_bytes(1, &public_key_der);
        proof.extend(pb_bytes(2, sig.as_bytes()));
        let mut header = pb_bytes(3, &proof);
        header.extend(pb_bytes(10000, &signed_header_data));
        let crx = crx3_with_header_and_payload(&header, archive);
        let derived = verify_crx3_production(&crx).unwrap();
        assert_eq!(derived, extension_id_from_public_key(&public_key_der));
        let mut registry = ExtensionRegistry::new();
        let mut manifest = self::tests::manifest(&derived);
        manifest.action.as_mut().unwrap().ext_id = derived.clone();
        assert_eq!(
            verify_and_register_extension(&mut registry, &crx, manifest).unwrap(),
            derived
        );
        assert!(registry.get(&derived).is_some());
        // wrong manifest id rejected
        let mut wrong = self::tests::manifest("abcdefghijklmnopabcdefghijklmnop");
        wrong.action.as_mut().unwrap().ext_id = wrong.id.clone();
        let mut registry2 = ExtensionRegistry::new();
        assert!(verify_and_register_extension(&mut registry2, &crx, wrong).is_err());
        // valid proof over a mismatched crx_id is rejected after signature verification
        let bad_id_data = pb_bytes(1, &[0u8; 16]);
        let bad_message = crx3_signed_message(&bad_id_data, archive);
        let bad_sig: p256::ecdsa::DerSignature = signing.sign(&bad_message);
        let mut bad_id_proof = pb_bytes(1, &public_key_der);
        bad_id_proof.extend(pb_bytes(2, bad_sig.as_bytes()));
        let mut bad_id_header = pb_bytes(3, &bad_id_proof);
        bad_id_header.extend(pb_bytes(10000, &bad_id_data));
        let bad_id_crx = crx3_with_header_and_payload(&bad_id_header, archive);
        assert!(
            verify_crx3_production(&bad_id_crx)
                .unwrap_err()
                .contains("crx_id does not match")
        );
        // tampered archive with unchanged header/signature rejected
        let tampered = crx3_with_header_and_payload(&header, b"PK\x03\x04tampered");
        assert!(verify_crx3_production(&tampered).is_err());
        // tampered proof signature rejected
        let mut bad_header = pb_bytes(3, &pb_bytes(1, &public_key_der));
        bad_header.extend(pb_bytes(10000, &signed_header_data));
        assert!(verify_crx3_production(&crx3_with_header(&bad_header)).is_err());
    }

    #[test]
    fn crx3_field_binding_rsa_positive_and_multi_proof() {
        use p256::ecdsa::signature::Signer as _;
        use p256::ecdsa::{SigningKey as EcdsaSigningKey, VerifyingKey as EcdsaVerifyingKey};
        use p256::pkcs8::EncodePublicKey as _;
        use rsa::pkcs1v15::{Signature as RsaSignature, SigningKey as RsaSigningKey};
        use rsa::rand_core::OsRng;
        use rsa::signature::SignatureEncoding as _;
        use rsa::{RsaPrivateKey, RsaPublicKey};
        use sha2::{Digest, Sha256};

        let rsa_private = RsaPrivateKey::new(&mut OsRng, 2048).expect("rsa keygen");
        let rsa_public = RsaPublicKey::from(&rsa_private);
        let rsa_der = rsa_public.to_public_key_der().unwrap().as_bytes().to_vec();
        let rsa_signing = RsaSigningKey::<Sha256>::new(rsa_private);
        let ecdsa_private = EcdsaSigningKey::from_slice(&[11u8; 32]).unwrap();
        let ecdsa_verifying = EcdsaVerifyingKey::from(&ecdsa_private);
        let ecdsa_der = ecdsa_verifying
            .to_public_key_der()
            .unwrap()
            .as_bytes()
            .to_vec();

        let archive = b"PK\x03\x04archive";
        let rsa_signed_header = pb_bytes(1, &Sha256::digest(&rsa_der)[..16]);
        let rsa_message = crx3_signed_message(&rsa_signed_header, archive);
        let rsa_sig: RsaSignature = rsa_signing.sign(&rsa_message);
        let mut rsa_proof = pb_bytes(1, &rsa_der);
        rsa_proof.extend(pb_bytes(2, &rsa_sig.to_bytes()));
        let mut rsa_header = pb_bytes(2, &rsa_proof);
        rsa_header.extend(pb_bytes(10000, &rsa_signed_header));
        let rsa_crx = crx3_with_header_and_payload(&rsa_header, archive);
        assert_eq!(
            verify_crx3_production(&rsa_crx).unwrap(),
            extension_id_from_public_key(&rsa_der)
        );

        // Real ECDSA proof under the RSA field (2) must be rejected: the proof
        // field binds the signature algorithm.
        let ecdsa_signed_header = pb_bytes(1, &Sha256::digest(&ecdsa_der)[..16]);
        let ecdsa_message = crx3_signed_message(&ecdsa_signed_header, archive);
        let ecdsa_sig: p256::ecdsa::DerSignature = ecdsa_private.sign(&ecdsa_message);
        let mut ecdsa_proof = pb_bytes(1, &ecdsa_der);
        ecdsa_proof.extend(pb_bytes(2, ecdsa_sig.as_bytes()));
        let mut wrong_field_header = pb_bytes(2, &ecdsa_proof);
        wrong_field_header.extend(pb_bytes(10000, &ecdsa_signed_header));
        assert!(verify_crx3_production(&crx3_with_header(&wrong_field_header)).is_err());
        // RSA proof under the ECDSA field (3) is rejected as well.
        let mut rsa_wrong_field = pb_bytes(3, &rsa_proof);
        rsa_wrong_field.extend(pb_bytes(10000, &rsa_signed_header));
        assert!(verify_crx3_production(&crx3_with_header(&rsa_wrong_field)).is_err());

        // First proof carries a real key but an invalid signature; the second
        // ECDSA proof is valid, so verification must continue and accept it.
        let mut invalid_first = pb_bytes(1, &rsa_der);
        invalid_first.extend(pb_bytes(2, b"not-a-valid-signature"));
        let mut multi_header = pb_bytes(2, &invalid_first);
        multi_header.extend(pb_bytes(3, &ecdsa_proof));
        multi_header.extend(pb_bytes(10000, &ecdsa_signed_header));
        let multi_crx = crx3_with_header_and_payload(&multi_header, archive);
        assert_eq!(
            verify_crx3_production(&multi_crx).unwrap(),
            extension_id_from_public_key(&ecdsa_der)
        );
    }

    #[test]
    fn crx3_header_requires_rsa_or_ecdsa_proof_and_signed_header_data() {
        // field 2 RSA proof and field 10000 signed_header_data
        let header = [0x12, 0x03, 1, 2, 3, 0x82, 0xf1, 0x04, 0x02, 4, 5];
        let parsed = parse_crx3_header(&crx3_with_header(&header)).unwrap();
        assert_eq!(parsed.rsa_proofs, 1);
        assert_eq!(parsed.ecdsa_proofs, 0);
        assert!(parsed.has_signed_header_data);
        // field 3 ECDSA proof and field 10000 signed_header_data
        let ecdsa = [0x1a, 0x03, 1, 2, 3, 0x82, 0xf1, 0x04, 0x02, 4, 5];
        let parsed = parse_crx3_header(&crx3_with_header(&ecdsa)).unwrap();
        assert_eq!(parsed.rsa_proofs, 0);
        assert_eq!(parsed.ecdsa_proofs, 1);
        // only signed_header_data -> rejected
        let no_proof = [0x82, 0xf1, 0x04, 0x02, 4, 5];
        assert!(parse_crx3_header(&crx3_with_header(&no_proof)).is_err());
        // only proof -> rejected
        let no_signed = [0x12, 0x03, 1, 2, 3];
        assert!(parse_crx3_header(&crx3_with_header(&no_signed)).is_err());
        // truncated field length -> rejected
        let truncated = [0x12, 0x09, 1];
        assert!(parse_crx3_header(&crx3_with_header(&truncated)).is_err());
    }

    #[test]
    fn extension_id_is_derived_from_public_key_sha256() {
        let id = extension_id_from_public_key(b"hello");
        assert_eq!(id, "cmpcenlkfplakdaocgoidlckmfljocjo");
        assert!(validate_extension_id(&id).is_ok());
        assert_eq!(id.len(), 32);
    }

    #[test]
    fn crx_header_validation_accepts_v2_v3_and_rejects_bad_archives() {
        let mut v3 = Vec::from(*b"Cr24");
        v3.extend_from_slice(&3u32.to_le_bytes());
        v3.extend_from_slice(&4u32.to_le_bytes());
        v3.extend_from_slice(&[1, 2, 3, 4]);
        assert_eq!(validate_crx_header(&v3).unwrap(), 3);
        assert!(validate_crx_header(b"not-a-crx").is_err());
        let mut bad_version = v3.clone();
        bad_version[4] = 9;
        assert!(validate_crx_header(&bad_version).is_err());
        let mut truncated = v3.clone();
        truncated.truncate(14);
        assert!(validate_crx_header(&truncated).is_err());
    }

    #[test]
    fn extension_id_must_be_32_chromium_letters() {
        let valid = "abcdefghijklmnopabcdefghijklmnop";
        assert!(validate_extension_id(valid).is_ok());
        assert!(validate_extension_id("ext-a").is_err());
        assert!(validate_extension_id("ABCDEFGHIJKLMNOPABCDEFGHIJKLMNOP").is_err());
        let mut registry = ExtensionRegistry::new();
        let mut bad = manifest("ext-a");
        bad.id = "ext-a".into();
        assert!(!registry.register(bad));
        let mut ok = manifest(valid);
        ok.action.as_mut().unwrap().ext_id = valid.into();
        assert!(registry.register(ok));
    }

    const ID_A: &str = "abcdefghijklmnopabcdefghijklmnop";

    #[test]
    fn registry_registers_lists_and_unregisters_extensions() {
        let mut registry = ExtensionRegistry::new();
        assert!(registry.is_empty());
        assert!(registry.register(manifest(ID_A)));
        assert!(!registry.register(manifest(ID_A)));
        assert!(!registry.register(manifest("")));
        assert_eq!(registry.actions().len(), 1);
        assert_eq!(registry.get(ID_A).unwrap().name, "Demo");
        assert!(registry.unregister(ID_A));
        assert!(!registry.unregister(ID_A));
        assert!(registry.is_empty());
    }

    #[test]
    fn registry_rejects_unknown_permissions() {
        let mut registry = ExtensionRegistry::new();
        let mut bad = manifest("abcdefghijklmnopabcdefghijklmnop");
        bad.permissions = vec!["<all_urls>".into()];
        assert!(!registry.register(bad));
        assert!(registry.is_empty());
        assert!(validate_permissions(&["tabs".into(), "storage".into()]).is_ok());
        assert!(validate_permissions(&["bogus".into()]).is_err());
    }
}
