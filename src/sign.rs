//! 새 판 서명(Ed25519) — 공식 배포판만 스스로 깔리게 하는 확인.
//!
//! latest.json 의 운영체제 칸마다 `sig` 가 하나씩 있고, 서명한 글은 `message()` 가 만드는 여섯 줄이다.
//! 판 번호·운영체제·파일 이름·크기·sha256 이 모두 들어가므로, 서버가 뚫려 파일이나 숫자를 바꿔도
//! 비밀키가 없으면 맞는 서명을 만들 수 없다. 예전에 서명한 파일을 더 높은 판 번호로 속여 내보내는 것도 막힌다.
//!
//! 비밀키는 저장소에 없다. 서명은 tools/sign(이 파일을 그대로 함께 씀)이 한다.

use ed25519_dalek::{Signature, VerifyingKey};

/// 받아들이는 공개키(32바이트, 16진수). 키를 바꿀 때는 새 키를 먼저 더한 판을 내보낸 뒤 예전 키를 뺀다
pub const PUBLIC_KEYS: &[&str] = &["e101878b2841ba8022c1b0b597cbfe5e8378f70952cd1a35115285406fb80f83"];

/// 서명하는 글. 첫 줄은 다른 쓰임의 서명과 섞이지 않게 하는 이름표
pub fn message(version: &str, os: &str, file: &str, size: u64, sha256: &str) -> String {
    format!("iconpet-update-v1\n{version}\n{os}\n{file}\n{size}\n{}\n", sha256.to_ascii_lowercase())
}

pub fn hex_bytes<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.trim().as_bytes();
    if s.len() != N * 2 {
        return None;
    }
    let nib = |c: u8| (c as char).to_digit(16);
    let mut out = [0u8; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = (nib(s[i * 2])? * 16 + nib(s[i * 2 + 1])?) as u8;
    }
    Some(out)
}

/// sig(16진수 128자)가 keys 가운데 하나로 msg 에 한 서명인가
pub fn check(keys: &[&str], msg: &str, sig: &str) -> bool {
    let Some(sig) = hex_bytes::<64>(sig).map(|b| Signature::from_bytes(&b)) else { return false };
    keys.iter().filter_map(|k| VerifyingKey::from_bytes(&hex_bytes::<32>(k)?).ok()).any(|k| k.verify_strict(msg.as_bytes(), &sig).is_ok())
}
