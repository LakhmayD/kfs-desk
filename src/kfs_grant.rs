//! KFS Desk: подключение без «Принять» по пропуску сервера KFS.
//!
//! Техник (вошёл с паролем и кодом) перед подключением просит у сервера KFS пропуск
//! на конкретный ID. Пропуск — записка, подписанная ключом KafeSoft (Ed25519):
//! кто, на какой ID, до какого времени, одноразовый номер.
//!
//! Касса пускает без нажатия «Принять», только если ВСЁ сразу:
//! * на самой кассе стоит галочка клиента (файл в закрытой папке службы KFS Desk,
//!   писать туда могут только система и администраторы);
//! * подпись верна (открытый ключ вшит в программу);
//! * пропуск на этот ID, не просрочен и ещё не использовался.
//! Иначе — обычный путь: окно «Принять / Отклонить». Окно сеанса с кнопкой
//! «Отключить» на кассе показывается всегда.

use hbb_common::{
    base64::{engine::general_purpose::STANDARD, Engine as _},
    config::{Config, LocalConfig},
    log,
    sodiumoxide::crypto::sign,
};
use serde_derive::Deserialize;
use std::collections::HashMap;
use std::sync::Mutex;

/// Открытый ключ подписи пропусков (закрытый — только на сервере KFS).
const GRANT_PUBLIC_KEY: &str = "PqoNaxyJb+99TMbHQM4JT6e1fSKli2uuOsHXhF0NtFI=";
/// Пропуск живёт не дольше 5 минут, даже если сервер написал больше.
const MAX_TTL_SECS: i64 = 300;
/// Галочка клиента: файл в папке данных службы KFS Desk.
const CONSENT_FILE: &str = "no-confirm.json";

lazy_static::lazy_static! {
    static ref USED: Mutex<HashMap<String, i64>> = Default::default();
}

#[derive(Deserialize, Debug)]
pub struct Grant {
    pub v: u32,
    pub id: String,
    pub tech: String,
    #[serde(default)]
    pub name: String,
    pub iat: i64,
    pub exp: i64,
    pub nonce: String,
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Сторона техника: попросить пропуск. Нет входа, нет галочки, сервер молчит — пусто.
pub async fn fetch(target_id: &str) -> Vec<u8> {
    let token = LocalConfig::get_option("access_token");
    if token.is_empty() || target_id.is_empty() {
        return vec![];
    }
    let pure_id = target_id.split(|c| c == '@' || c == '?').next().unwrap_or("");
    let url = format!("{}/api/kfs/connect-grant", crate::ui_interface::get_api_server());
    let body = serde_json::json!({ "id": pure_id }).to_string();
    let fut = crate::post_request(url, body, &format!("Authorization: Bearer {}", token));
    match hbb_common::tokio::time::timeout(std::time::Duration::from_secs(5), fut).await {
        Ok(Ok(text)) => serde_json::from_str::<serde_json::Value>(&text)
            .ok()
            .and_then(|v| v["grant"].as_str().map(|s| s.to_owned()))
            .filter(|s| !s.is_empty())
            .and_then(|s| STANDARD.decode(s).ok())
            .unwrap_or_default(),
        Ok(Err(e)) => {
            log::warn!("kfs grant: {}", e);
            vec![]
        }
        Err(_) => {
            log::warn!("kfs grant: timeout");
            vec![]
        }
    }
}

/// Галочка клиента на этой кассе.
pub fn consent_given() -> bool {
    #[cfg(windows)]
    {
        let base = std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".to_owned());
        let p = std::path::Path::new(&base).join("KFS Desk").join(CONSENT_FILE);
        return p.is_file();
    }
    #[cfg(not(windows))]
    false
}

/// Проверка подписи и содержимого (без галочки и без учёта одноразовости).
pub fn verify(raw: &[u8], my_id: &str, now: i64, pk_b64: &str) -> Result<Grant, String> {
    let pk = STANDARD.decode(pk_b64).map_err(|_| "ключ")?;
    let pk = sign::PublicKey::from_slice(&pk).ok_or("ключ")?;
    let payload = sign::verify(raw, &pk).map_err(|_| "подпись не сходится")?;
    let g: Grant = serde_json::from_slice(&payload).map_err(|_| "формат")?;
    if g.v != 1 {
        return Err("версия".into());
    }
    if g.id != my_id {
        return Err("пропуск на другой компьютер".into());
    }
    if g.exp < now || g.exp - g.iat > MAX_TTL_SECS || g.iat > now + 60 {
        return Err("пропуск просрочен".into());
    }
    if g.tech.is_empty() || g.nonce.len() < 16 {
        return Err("формат".into());
    }
    Ok(g)
}

/// Сторона кассы: можно ли пустить без «Принять». Возвращает пропуск, если да.
pub fn accept(raw: &[u8]) -> Option<Grant> {
    if raw.is_empty() {
        return None;
    }
    if !consent_given() {
        log::info!("kfs grant: галочки клиента нет — нужно «Принять»");
        return None;
    }
    let t = now();
    let g = match verify(raw, &Config::get_id(), t, GRANT_PUBLIC_KEY) {
        Ok(g) => g,
        Err(e) => {
            log::warn!("kfs grant отклонён: {}", e);
            return None;
        }
    };
    let mut used = USED.lock().unwrap();
    used.retain(|_, exp| *exp >= t);
    if used.insert(g.nonce.clone(), g.exp).is_some() {
        log::warn!("kfs grant отклонён: уже использован");
        return None;
    }
    log::info!("kfs grant: техник {} подключается без подтверждения", g.tech);
    Some(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make(sk: &sign::SecretKey, json: &str) -> Vec<u8> {
        sign::sign(json.as_bytes(), sk)
    }

    #[test]
    fn grant_checks() {
        let (pk, sk) = sign::gen_keypair();
        let pk_b64 = STANDARD.encode(pk.as_ref());
        let ok = r#"{"v":1,"id":"123","tech":"ivan","name":"Иван","iat":1000,"exp":1120,"nonce":"0123456789abcdef0123456789abcdef"}"#;
        assert_eq!(verify(&make(&sk, ok), "123", 1010, &pk_b64).unwrap().tech, "ivan");
        assert!(verify(&make(&sk, ok), "124", 1010, &pk_b64).is_err());
        assert!(verify(&make(&sk, ok), "123", 1200, &pk_b64).is_err());
        let long = ok.replace("1120", "5000");
        assert!(verify(&make(&sk, &long), "123", 1010, &pk_b64).is_err());
        let (_, other) = sign::gen_keypair();
        assert!(verify(&make(&other, ok), "123", 1010, &pk_b64).is_err());
        let mut bad = make(&sk, ok);
        let n = bad.len();
        bad[n - 3] ^= 1;
        assert!(verify(&bad, "123", 1010, &pk_b64).is_err());
    }

    #[test]
    fn real_key_parses() {
        let pk = STANDARD.decode(GRANT_PUBLIC_KEY).unwrap();
        assert!(sign::PublicKey::from_slice(&pk).is_some());
    }
}
