//! 시험에만 씀: 바깥(AI 답·웹 페이지·받은 파일)에서 올 수 있는 뒤죽박죽 글.
//! 만든 앱은 한 곳만 멈춰도 통째로 꺼지므로(panic = abort), 바깥 글을 읽는 함수마다 넣어 멈추지 않는지 봄

const PARTS: [&str; 76] = [
    "0", "1", "9", "12", "007", "1,234", "99999999999999999999", "18446744073709551615", "3.5", ".", "..", "-", "--", ":", "10:30", "24:00", "99:99", "$", "$9", "%", "~", "010-1234-5678",
    " ", "  ", "\n", "\r\n", "\t", "\0", "\u{7f}", "\u{200b}", "\u{202e}", "\u{feff}", "\u{2028}", "İ", "ẞ", "K", "Σ", "ﬁ", "e\u{301}", "각", "\u{1100}\u{1161}\u{11a8}", "힣", "ㅎ", "🐶", "👨‍👩‍👧",
    "{", "}", "[", "]", "\"", "'", "\\", "`", "```", "<", ">", "</string>", "<string>", "<link rel=icon href=", "URL=", "[움직임]", "{\"act\":\"run\",\"until\":\"", "h\"}", "루키야", "걸어", "내일", "오후", "시", "분", "매주", "초 뒤에", "까지", "resets in ",
    "https://", "a.b", "|",
];

/// 처음은 늘 같은 자리에서 시작 — 멈춘 글이 다시 나옴. 오래 돌리려면 FUZZ=<개수> SEED=<처음 수>
pub fn each(mut f: impl FnMut(&str)) {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let mut x = env("SEED", 1).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut rnd = move |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    for _ in 0..env("FUZZ", 200) {
        let mut s = String::new();
        for _ in 0..1 + rnd(9) {
            match rnd(12) {
                0 => s.extend(char::from_u32(rnd(0x11_0000) as u32)),
                1 => s.push_str(&PARTS[rnd(PARTS.len())].repeat(1 + rnd(40))),
                _ => s.push_str(PARTS[rnd(PARTS.len())]),
            }
        }
        if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&s))) {
            eprintln!("멈춘 글: {s:?}");
            std::panic::resume_unwind(e);
        }
    }
}
