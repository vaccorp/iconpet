//! 아이콘펫 새 판 서명 도구. 서명하는 글과 공개키는 앱의 src/sign.rs 를 그대로 함께 쓴다.
//!
//!   iconpet-sign newkey <비밀키 파일>                   새 키를 만들어 파일(권한 600)에 쓰고 공개키만 보여 줌
//!   iconpet-sign pubkey <비밀키 파일>                   그 비밀키의 공개키
//!   iconpet-sign sign <비밀키 파일> <latest.json> <폴더>  폴더 안 실제 파일로 크기·sha256 을 다시 재고 칸마다 sig 를 넣음
//!   iconpet-sign check <latest.json> <폴더>             앱에 박힌 공개키로 확인(올리기 직전에)
//!
//! 비밀키 파일 = 32바이트를 16진수로 적은 한 줄. 값은 어디에도 보여 주지 않는다.

#[path = "../../../src/sign.rs"]
mod sign;

use ed25519_dalek::{Signer, SigningKey};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;

const OSES: [&str; 2] = ["win", "mac"];

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn load(path: &str) -> Result<SigningKey, String> {
    let s = std::fs::read_to_string(path).map_err(|e| format!("비밀키 파일을 읽지 못함({path}): {e}"))?;
    Ok(SigningKey::from_bytes(&sign::hex_bytes::<32>(&s).ok_or("비밀키 파일 모양이 다름(16진수 64자)")?))
}

fn newkey(path: &str) -> Result<(), String> {
    let mut seed = [0u8; 32];
    std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut seed)).map_err(|e| e.to_string())?;
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true); // 있는 키는 덮지 않음
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    let mut f = o.open(path).map_err(|e| format!("비밀키 파일을 만들지 못함({path}): {e}"))?;
    writeln!(f, "{}", hex(&seed)).map_err(|e| e.to_string())?;
    println!("{}", hex(SigningKey::from_bytes(&seed).verifying_key().as_bytes()));
    Ok(())
}

fn read_json(path: &str) -> Result<Value, String> {
    serde_json::from_slice(&std::fs::read(path).map_err(|e| format!("{path}: {e}"))?).map_err(|e| format!("{path}: {e}"))
}

/// 칸 하나: (서명할 글, 크기, sha256) — 크기·sha256 은 늘 폴더 안 실제 파일에서
fn entry(v: &Value, os: &str, dir: &str) -> Result<(String, u64, String), String> {
    let version = v["version"].as_str().ok_or("latest.json 에 version 이 없음")?;
    let file = v[os]["file"].as_str().ok_or_else(|| format!("latest.json 에 {os} 파일 이름이 없음"))?;
    let bytes = std::fs::read(Path::new(dir).join(file)).map_err(|e| format!("{dir}/{file}: {e}"))?;
    let (size, sha) = (bytes.len() as u64, hex(&Sha256::digest(&bytes)));
    Ok((sign::message(version, os, file, size, &sha), size, sha))
}

fn sign_all(key: &str, json_path: &str, dir: &str) -> Result<(), String> {
    let key = load(key)?;
    let mut v = read_json(json_path)?;
    let oses: Vec<&str> = OSES.into_iter().filter(|os| v[*os].is_object()).collect();
    for os in oses {
        let (msg, size, sha) = entry(&v, os, dir)?;
        v[os]["size"] = json!(size);
        v[os]["sha256"] = json!(sha);
        v[os]["sig"] = json!(hex(&key.sign(msg.as_bytes()).to_bytes()));
        println!("서명함: {os}");
    }
    std::fs::write(json_path, format!("{v}\n")).map_err(|e| e.to_string())
}

fn check_all(json_path: &str, dir: &str) -> Result<(), String> {
    let v = read_json(json_path)?;
    let mut n = 0;
    for os in OSES.into_iter().filter(|os| v[*os].is_object()) {
        let (msg, size, sha) = entry(&v, os, dir)?;
        if v[os]["size"] != json!(size) || v[os]["sha256"] != json!(sha) {
            return Err(format!("{os}: 크기나 sha256 이 폴더 안 파일과 다름"));
        }
        if !sign::check(sign::PUBLIC_KEYS, &msg, v[os]["sig"].as_str().unwrap_or("")) {
            return Err(format!("{os}: 서명이 앱에 박힌 공개키와 맞지 않음"));
        }
        println!("맞음: {os}");
        n += 1;
    }
    if n == 0 { Err("확인할 칸이 없음".into()) } else { Ok(()) }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let r = match a.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["newkey", p] => newkey(p),
        ["pubkey", p] => load(p).map(|k| println!("{}", hex(k.verifying_key().as_bytes()))),
        ["sign", k, j, d] => sign_all(k, j, d),
        ["check", j, d] => check_all(j, d),
        _ => Err("쓰는 법: iconpet-sign newkey|pubkey <키> · sign <키> <latest.json> <폴더> · check <latest.json> <폴더>".into()),
    };
    if let Err(e) = r {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
