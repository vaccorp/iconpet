// 빌드 스크립트 — 윈도우 대상일 때만 일한다.
//  1) 실행 파일 안에 매니페스트(공용 컨트롤 v6·모니터마다 DPI·UTF-8)를 넣는다(embed-manifest, 리소스 컴파일러 없이 Rust 로 만듦).
//  2) gnullvm(맥에서 교차 빌드)일 때 웹뷰2 로더를 실행 파일 안에 묶는다.
//     webview2-com-sys 는 msvc 가 아니면 WebView2Loader.dll 을 따로 들고 다니게 링크한다.
//     우리는 같은 크레이트에 들어 있는 마이크로소프트 정적 로더(WebView2LoaderStatic.lib)를 함께 링크하고,
//     src/wv2loader.rs 가 MSVC 런타임 조각 몇 개와 __imp_ 주소를 채워 exe 하나로 돌게 한다.
use std::{env, fs, path::PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(wv2_static)");
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    pack_assets(&os);
    if os != "windows" {
        return;
    }

    // 기본값이 이미 공용 컨트롤 v6·UTF-8·모니터마다 DPI v2·asInvoker(관리자 권한 창 없음)
    // 앱 아이콘도 실행 파일에 — 탐색기·작업 표시줄·바탕화면에서 exe 가 이 그림으로 보임.
    // 아이콘은 리소스 컴파일러(llvm-windres)로 매니페스트와 한 묶음으로 만들고, 없으면 예전처럼 매니페스트만 넣는다.
    if let Err(e) = embed_icon_and_manifest() {
        println!("cargo:warning=앱 아이콘을 실행 파일에 넣지 못해 매니페스트만 넣습니다: {e}");
        embed_manifest::embed_manifest(embed_manifest::new_manifest("kr.co.vaccorp.mypet"))
            .expect("매니페스트를 넣지 못했습니다");
    }

    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if target_env == "msvc" {
        return; // msvc 는 webview2-com-sys 가 이미 정적 로더를 쓴다
    }
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default().as_str() {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        "x86" => "x86",
        other => panic!("웹뷰2 정적 로더가 없는 칩: {other}"),
    };
    let lib = find_static_loader(arch).expect(
        "webview2-com-sys 의 WebView2LoaderStatic.lib 를 찾지 못했습니다 — `cargo fetch` 뒤 다시, 또는 MYPET_WV2_STATIC_LIB=<경로>",
    );
    println!("cargo:rerun-if-changed={}", lib.display());
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    // 이름을 lib<이름>.a 로 — mingw 링커가 -l 로 바로 찾게
    fs::copy(&lib, out.join("libwv2loader_static.a")).expect("정적 로더 복사 실패");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=wv2loader_static");
    println!("cargo:rustc-cfg=wv2_static");
}

/// assets/ 아래 그림을 실행 파일 안에 넣을 목록(OUT_DIR/assets.rs)으로 만든다.
/// 움직이는 그림(move-*)은 운영체제마다 하나만 — 윈도우 웹뷰2 는 webm(VP9 알파, 작음), 맥 WKWebView 는 webm 알파를 못 그려 APNG.
fn pack_assets(os: &str) {
    let root = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets");
    println!("cargo:rerun-if-changed={}", root.display());
    let mut files = Vec::new();
    walk(&root, &mut files);
    files.sort();
    let mut out = String::from("pub static FILES: &[(&str, &[u8])] = &[\n");
    for p in files {
        let rel = p.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
        let name = p.file_name().unwrap().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        if rel.starts_with("app-icon/mac-") {
            continue; // 맥 앱 묶음 아이콘(build-mac.sh 가 .icns 로) — 실행 파일엔 안 넣음
        }
        if name.starts_with("move-") {
            let webm = name.ends_with(".webm");
            if (os == "windows") != webm {
                continue;
            }
        }
        println!("cargo:rerun-if-changed={}", p.display());
        out.push_str(&format!("    ({rel:?}, include_bytes!({:?})),\n", p.to_string_lossy()));
    }
    // 펫 공방 — site/ 원본 그대로를 studio/ 아래로(앱 창에서 엶)
    let site = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("site");
    println!("cargo:rerun-if-changed={}", site.display());
    let mut files = Vec::new();
    walk(&site, &mut files);
    files.sort();
    for p in files {
        let rel = p.strip_prefix(&site).unwrap().to_string_lossy().replace('\\', "/");
        if p.file_name().unwrap().to_string_lossy().starts_with('.') {
            continue;
        }
        println!("cargo:rerun-if-changed={}", p.display());
        out.push_str(&format!("    ({:?}, include_bytes!({:?})),\n", format!("studio/{rel}"), p.to_string_lossy()));
    }
    out.push_str("];\n");
    let dest = PathBuf::from(env::var("OUT_DIR").unwrap()).join("assets.rs");
    fs::write(dest, out).expect("그림 목록을 쓰지 못했습니다");
}

/// 크기별 PNG 를 그대로 담은 .ico(윈도우 비스타부터 PNG 칸을 읽음). 작은 칸(16·24·32)은 글자 없는 루키, 큰 칸은 아이콘 전체
fn app_ico() -> Result<Vec<u8>, String> {
    let dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("assets/app-icon");
    let mut imgs = Vec::new();
    for (n, f) in [(16u32, "small-16"), (24, "small-24"), (32, "small-32"), (48, "full-48"), (64, "full-64"), (256, "full-256")] {
        let p = dir.join(format!("{f}.png"));
        println!("cargo:rerun-if-changed={}", p.display());
        imgs.push((n, fs::read(&p).map_err(|e| format!("{}: {e}", p.display()))?));
    }
    let mut out = vec![0, 0, 1, 0];
    out.extend_from_slice(&(imgs.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * imgs.len() as u32;
    for (n, b) in &imgs {
        let side = if *n >= 256 { 0 } else { *n as u8 };
        out.extend_from_slice(&[side, side, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&(b.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += b.len() as u32;
    }
    for (_, b) in imgs {
        out.extend_from_slice(&b);
    }
    Ok(out)
}

/// 아이콘 + 매니페스트 리소스를 COFF 조각으로 만들어 실행 파일에 링크
fn embed_icon_and_manifest() -> Result<(), String> {
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    fs::write(out.join("mypet.ico"), app_ico()?).map_err(|e| e.to_string())?;
    fs::write(out.join("mypet.manifest"), embed_manifest::new_manifest("kr.co.vaccorp.mypet").to_string()).map_err(|e| e.to_string())?;
    // 1 ICON = 탐색기가 쓰는 첫 아이콘, 1 24 = RT_MANIFEST(실행 파일 매니페스트)
    // 1 VERSIONINFO = 작업 관리자·속성 창에 보이는 이름 '아이콘펫'(한글은 rc 가 깨지지 않게 UTF-16 \x 로)
    let ver = env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let n: Vec<&str> = ver.split('.').chain(["0", "0", "0"]).take(3).collect();
    let name = r#"L"\xC544\xC774\xCF58\xD3AB""#;
    // 저작권 — src/config.rs COPYRIGHT 와 같은 글(아이콘펫)(© = \x00A9)
    let legal = r#"L"\x00A9 2026 \xC544\xC774\xCF58\xD3AB""#;
    let rc = format!(
        "1 ICON \"mypet.ico\"\r\n1 24 \"mypet.manifest\"\r\n1 VERSIONINFO\r\nFILEVERSION {a},{b},{c},0\r\nPRODUCTVERSION {a},{b},{c},0\r\nFILEOS 0x40004\r\nFILETYPE 0x1\r\nBEGIN\r\n BLOCK \"StringFileInfo\"\r\n BEGIN\r\n  BLOCK \"041204B0\"\r\n  BEGIN\r\n   VALUE \"FileDescription\", {name}\r\n   VALUE \"ProductName\", {name}\r\n   VALUE \"FileVersion\", \"{ver}\"\r\n   VALUE \"ProductVersion\", \"{ver}\"\r\n   VALUE \"OriginalFilename\", \"IconPet.exe\"\r\n   VALUE \"CompanyName\", {name}\r\n   VALUE \"LegalCopyright\", {legal}\r\n  END\r\n END\r\n BLOCK \"VarFileInfo\"\r\n BEGIN\r\n  VALUE \"Translation\", 0x412, 1200\r\n END\r\nEND\r\n",
        a = n[0], b = n[1], c = n[2]
    );
    fs::write(out.join("mypet.rc"), rc).map_err(|e| e.to_string())?;
    println!("cargo:rerun-if-env-changed=MYPET_WINDRES");
    let tools: Vec<String> = env::var("MYPET_WINDRES").ok().into_iter()
        .chain(["x86_64-w64-mingw32-windres", "/opt/homebrew/opt/llvm/bin/llvm-windres", "llvm-windres", "windres"].map(String::from))
        .collect();
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default().as_str() {
        "aarch64" => "pe-aarch64",
        "x86" => "pe-i386",
        _ => "pe-x86-64",
    };
    let obj = out.join("mypet-res.o");
    let mut why = Vec::new();
    for t in &tools {
        let mut cmd = std::process::Command::new(t);
        if t.contains("llvm-windres") {
            cmd.arg(format!("--target={arch}"));
        }
        match cmd.current_dir(&out).args(["-i", "mypet.rc", "-O", "coff", "-o"]).arg(&obj).output() {
            Ok(o) if o.status.success() && obj.is_file() => {
                println!("cargo:rustc-link-arg-bins={}", obj.display());
                return Ok(());
            }
            Ok(o) => why.push(format!("{t}: {}", String::from_utf8_lossy(&o.stderr).trim())),
            Err(e) => why.push(format!("{t}: {e}")),
        }
    }
    Err(why.join(" / "))
}

fn walk(dir: &std::path::Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            println!("cargo:rerun-if-changed={}", p.display());
            walk(&p, out);
        } else {
            out.push(p);
        }
    }
}

/// Cargo.lock 의 webview2-com-sys 판을 읽고, 받아 둔 크레이트 소스에서 정적 로더를 찾는다.
fn find_static_loader(arch: &str) -> Option<PathBuf> {
    println!("cargo:rerun-if-env-changed=MYPET_WV2_STATIC_LIB");
    if let Ok(p) = env::var("MYPET_WV2_STATIC_LIB") {
        return Some(PathBuf::from(p));
    }
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").ok()?);
    let lock = fs::read_to_string(manifest_dir.join("Cargo.lock")).ok()?;
    let mut version = None;
    let mut it = lock.lines();
    while let Some(line) = it.next() {
        if line.trim() == "name = \"webview2-com-sys\"" {
            version = it.next().and_then(|v| v.trim().strip_prefix("version = \"")?.strip_suffix('"').map(str::to_owned));
            break;
        }
    }
    let version = version?;
    let cargo_home = env::var("CARGO_HOME").map(PathBuf::from).ok().or_else(|| {
        env::var("HOME").or_else(|_| env::var("USERPROFILE")).ok().map(|h| PathBuf::from(h).join(".cargo"))
    })?;
    let src = cargo_home.join("registry").join("src");
    for reg in fs::read_dir(&src).ok()?.flatten() {
        let p = reg.path().join(format!("webview2-com-sys-{version}")).join(arch).join("WebView2LoaderStatic.lib");
        if p.is_file() {
            return Some(p);
        }
    }
    None
}
