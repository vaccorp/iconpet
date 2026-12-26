//! 읽을 글 다듬기 — 숫자·영어·기호를 한국어 읽기로(목소리 모델은 글자 그대로 읽으므로).
//! "3시 30분" → "세 시 삼십 분", "5개" → "다섯 개", "2026년" → "이천이십육 년", "AI" → "에이아이", "50%" → "오십 퍼센트".

/// 고유어로 세는 말(1~99) — 긴 것부터
const NATIVE_COUNTERS: &[&str] = &[
    "번째", "시간", "군데", "가지", "마리", "사람", "켤레", "송이", "그루", "개", "명", "살", "시", "잔", "권", "장", "달", "곳", "병", "통", "벌",
];

const DIGIT: [&str; 10] = ["영", "일", "이", "삼", "사", "오", "육", "칠", "팔", "구"];

/// 자주 나오는 영어 낱말(작은 글자로 찾음)
const WORDS: &[(&str, &str)] = &[
    ("claude", "클로드"),
    ("chatgpt", "챗지피티"),
    ("gpt", "지피티"),
    ("codex", "코덱스"),
    ("openai", "오픈에이아이"),
    ("anthropic", "앤트로픽"),
    ("google", "구글"),
    ("gmail", "지메일"),
    ("github", "깃허브"),
    ("git", "깃"),
    ("python", "파이썬"),
    ("rust", "러스트"),
    ("javascript", "자바스크립트"),
    ("windows", "윈도우"),
    ("window", "윈도우"),
    ("mac", "맥"),
    ("macos", "맥 오에스"),
    ("iphone", "아이폰"),
    ("android", "안드로이드"),
    ("excel", "엑셀"),
    ("word", "워드"),
    ("powerpoint", "파워포인트"),
    ("chrome", "크롬"),
    ("safari", "사파리"),
    ("youtube", "유튜브"),
    ("notion", "노션"),
    ("slack", "슬랙"),
    ("kakao", "카카오"),
    ("kakaotalk", "카카오톡"),
    ("naver", "네이버"),
    ("zoom", "줌"),
    ("email", "이메일"),
    ("mail", "메일"),
    ("file", "파일"),
    ("folder", "폴더"),
    ("app", "앱"),
    ("web", "웹"),
    ("ok", "오케이"),
    ("okay", "오케이"),
    ("wifi", "와이파이"),
    ("bluetooth", "블루투스"),
    ("json", "제이슨"),
    ("mypet", "마이펫"),
    ("looky", "루키"),
    ("rooki", "루키"),
    ("hello", "헬로"),
    ("hi", "하이"),
    ("thanks", "땡스"),
    ("sorry", "쏘리"),
    ("yes", "예스"),
    ("no", "노"),
];

const LETTER: [&str; 26] = [
    "에이", "비", "씨", "디", "이", "에프", "지", "에이치", "아이", "제이", "케이", "엘", "엠", "엔", "오", "피", "큐", "알", "에스", "티", "유", "브이",
    "더블유", "엑스", "와이", "지",
];

/// 한자어 수(일·이·삼…)
pub fn sino(mut n: u64) -> String {
    if n == 0 {
        return "영".into();
    }
    const BIG: [&str; 5] = ["", "만", "억", "조", "경"];
    let mut groups = Vec::new();
    while n > 0 {
        groups.push(n % 10_000);
        n /= 10_000;
    }
    let mut s = String::new();
    for (gi, &g) in groups.iter().enumerate().rev() {
        if g == 0 {
            continue;
        }
        if !(gi == 1 && g == 1) {
            for (k, unit) in [(1000, "천"), (100, "백"), (10, "십"), (1, "")] {
                let d = (g / k % 10) as usize;
                if d == 0 {
                    continue;
                }
                if d != 1 || k == 1 {
                    s.push_str(DIGIT[d]);
                }
                s.push_str(unit);
            }
        }
        s.push_str(BIG[gi.min(4)]);
    }
    s
}

/// 고유어 수(세는 말 앞 꼴: 한·두·세·네·스무) — 1~99
fn native(n: u64) -> Option<String> {
    if !(1..=99).contains(&n) {
        return None;
    }
    const TENS: [&str; 10] = ["", "열", "스물", "서른", "마흔", "쉰", "예순", "일흔", "여든", "아흔"];
    const ONES: [&str; 10] = ["", "한", "두", "세", "네", "다섯", "여섯", "일곱", "여덟", "아홉"];
    if n == 20 {
        return Some("스무".into());
    }
    Some(format!("{}{}", TENS[(n / 10) as usize], ONES[(n % 10) as usize]))
}

/// 한 자리씩(전화번호·긴 번호) — 0 은 "공"
fn digits(s: &str) -> String {
    s.chars().filter_map(|c| c.to_digit(10)).map(|d| if d == 0 { "공" } else { DIGIT[d as usize] }).collect::<Vec<_>>().join(" ")
}

fn spell(w: &str) -> String {
    w.chars()
        .map(|c| match c {
            'a'..='z' => LETTER[(c as u8 - b'a') as usize].to_owned(),
            'A'..='Z' => LETTER[(c as u8 - b'A') as usize].to_owned(),
            d if d.is_ascii_digit() => sino(u64::from(d.to_digit(10).unwrap_or(0))),
            _ => String::new(),
        })
        .collect()
}

fn english(w: &str) -> String {
    let low = w.to_ascii_lowercase();
    if let Some((_, k)) = WORDS.iter().find(|(e, _)| *e == low) {
        return (*k).to_owned();
    }
    let letters = w.chars().filter(|c| c.is_ascii_alphabetic()).count();
    // 대문자 약어(AI·PDF·API·USB) 또는 아주 짧은 낱말은 글자 이름으로
    if (w.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) && letters <= 6) || letters <= 2 {
        return spell(w);
    }
    // 나머지는 영어 그대로(모델이 영어도 읽음)
    w.to_owned()
}

/// 글 → 읽을 글
pub fn read(s: &str) -> String {
    let cs: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let at = |k: usize| cs.get(k).copied().unwrap_or('\0');
    while i < cs.len() {
        let c = cs[i];
        // ----- 숫자
        if c.is_ascii_digit() {
            // 전화번호 꼴(숫자-숫자-숫자)은 통째로 한 자리씩
            let mut j = i;
            while at(j).is_ascii_digit() || (at(j) == '-' && at(j + 1).is_ascii_digit() && j > i) {
                j += 1;
            }
            let run: String = cs[i..j].iter().collect();
            if run.matches('-').count() >= 2 {
                out.push_str(&digits(&run));
                i = j;
                continue;
            }
            // 정수 부분(1,234 의 쉼표 포함)
            let mut j = i;
            let mut int = String::new();
            while at(j).is_ascii_digit() || (at(j) == ',' && at(j + 1).is_ascii_digit() && at(j + 2).is_ascii_digit() && at(j + 3).is_ascii_digit()) {
                if at(j) != ',' {
                    int.push(at(j));
                }
                j += 1;
            }
            // 시각 10:30
            if at(j) == ':' && at(j + 1).is_ascii_digit() && at(j + 2).is_ascii_digit() && !at(j + 3).is_ascii_digit() {
                let h: u64 = int.parse().unwrap_or(0);
                let m: u64 = format!("{}{}", at(j + 1), at(j + 2)).parse().unwrap_or(0);
                if h <= 24 && m < 60 {
                    out.push_str(&native(h).unwrap_or_else(|| sino(h)));
                    out.push_str(" 시");
                    if m > 0 {
                        out.push(' ');
                        out.push_str(&sino(m));
                        out.push_str(" 분");
                    }
                    i = j + 3;
                    continue;
                }
            }
            // 소수·판 번호(3.5, 0.5.0)
            if at(j) == '.' && at(j + 1).is_ascii_digit() {
                out.push_str(&sino(int.parse().unwrap_or(0)));
                while at(j) == '.' && at(j + 1).is_ascii_digit() {
                    out.push_str(" 점 ");
                    j += 1;
                    let mut frac = String::new();
                    while at(j).is_ascii_digit() {
                        frac.push(at(j));
                        j += 1;
                    }
                    out.push_str(&frac.chars().filter_map(|c| c.to_digit(10)).map(|d| DIGIT[d as usize]).collect::<String>());
                }
                i = j;
                continue;
            }
            // 아주 긴 번호나 0 으로 시작하는 번호는 한 자리씩
            if int.len() > 12 || (int.len() > 1 && int.starts_with('0')) {
                out.push_str(&digits(&int));
                i = j;
                continue;
            }
            let n: u64 = int.parse().unwrap_or(0);
            // 뒤에 오는 말(한 칸 띄어도)
            let k = if at(j) == ' ' { j + 1 } else { j };
            let rest: String = cs[k.min(cs.len())..cs.len().min(k + 4)].iter().collect();
            let counter = NATIVE_COUNTERS.iter().find(|w| rest.starts_with(*w));
            if let (Some(w), Some(nat)) = (counter, native(n)) {
                // 1번째 → 첫 번째
                out.push_str(if *w == "번째" && n == 1 { "첫" } else { &nat });
                out.push(' ');
                i = k;
                continue;
            }
            if rest.starts_with('월') {
                match n {
                    6 => out.push_str("유"),
                    10 => out.push_str("시"),
                    _ => out.push_str(&sino(n)),
                }
                i = k;
                continue;
            }
            out.push_str(&sino(n));
            if at(j) == '%' {
                out.push_str(" 퍼센트");
                j += 1;
            } else if !at(j).is_ascii() && at(j).is_alphabetic() {
                out.push(' '); // "5년" → "오 년"
            }
            i = j;
            continue;
        }
        // ----- 영어 낱말
        if c.is_ascii_alphabetic() {
            let mut j = i;
            while at(j).is_ascii_alphanumeric() || (at(j) == '\'' && at(j + 1).is_ascii_alphabetic()) {
                j += 1;
            }
            let w: String = cs[i..j].iter().collect();
            out.push_str(&english(&w));
            i = j;
            continue;
        }
        // ----- 기호
        match c {
            '$' if at(i + 1).is_ascii_digit() => {
                // $5 → 오 달러
                let mut j = i + 1;
                let mut int = String::new();
                while at(j).is_ascii_digit() || at(j) == ',' {
                    if at(j) != ',' {
                        int.push(at(j));
                    }
                    j += 1;
                }
                out.push_str(&sino(int.parse().unwrap_or(0)));
                out.push_str(" 달러");
                i = j;
                continue;
            }
            '%' => out.push_str(" 퍼센트"),
            '&' => out.push_str(" 앤 "),
            '+' => out.push_str(" 플러스 "),
            '=' => out.push_str(" 는 "),
            '~' if at(i + 1).is_ascii_digit() => out.push_str("에서 "),
            '~' | '*' | '#' | '_' | '`' | '|' | '<' | '>' | '[' | ']' | '{' | '}' | '\\' | '^' | '/' => out.push(' '),
            '℃' => out.push_str(" 도"),
            '…' => out.push_str(". "),
            '\n' | '\r' | '\t' => out.push(' '),
            '“' | '”' => out.push('"'),
            '‘' | '’' => out.push('\''),
            '–' | '—' => out.push_str(", "),
            _ => out.push(c),
        }
        i += 1;
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 뒤죽박죽 글에도 멈추지 않음
    #[test]
    fn odd_text() {
        crate::oddtext::each(|s| {
            read(s);
        });
    }

    #[test]
    fn numbers() {
        assert_eq!(sino(0), "영");
        assert_eq!(sino(10), "십");
        assert_eq!(sino(11), "십일");
        assert_eq!(sino(105), "백오");
        assert_eq!(sino(2026), "이천이십육");
        assert_eq!(sino(10_000), "만");
        assert_eq!(sino(15_000), "만오천");
        assert_eq!(sino(1_000_000), "백만");
        assert_eq!(sino(100_000_000), "일억");
        assert_eq!(sino(123_456_789), "일억이천삼백사십오만육천칠백팔십구");
        assert_eq!(native(1).as_deref(), Some("한"));
        assert_eq!(native(20).as_deref(), Some("스무"));
        assert_eq!(native(24).as_deref(), Some("스물네"));
        assert_eq!(native(100), None);
    }

    #[test]
    fn reading() {
        assert_eq!(read("3시 30분에 만나요"), "세 시 삼십 분에 만나요");
        assert_eq!(read("10:30 회의"), "열 시 삼십 분 회의");
        assert_eq!(read("9:00"), "아홉 시");
        assert_eq!(read("메일 5개, 사람 12명"), "메일 다섯 개, 사람 열두 명");
        assert_eq!(read("120개"), "백이십 개");
        assert_eq!(read("2026년 6월 10일"), "이천이십육 년 유월 십 일");
        assert_eq!(read("10월"), "시월");
        assert_eq!(read("50%"), "오십 퍼센트");
        assert_eq!(read("1,234원"), "천이백삼십사 원");
        assert_eq!(read("3.5배"), "삼 점 오배");
        assert_eq!(read("0.5.0 판"), "영 점 오 점 영 판");
        assert_eq!(read("010-1234-5678"), "공 일 공 일 이 삼 사 오 육 칠 팔");
        assert_eq!(read("1번째"), "첫 번째");
        assert_eq!(read("3시간"), "세 시간");
        assert_eq!(read("$5"), "오 달러");
        assert_eq!(read("3~5일"), "삼에서 오 일");
    }

    #[test]
    fn english_words() {
        assert_eq!(read("AI 가 PDF 를"), "에이아이 가 피디에프 를");
        assert_eq!(read("Claude와 ChatGPT"), "클로드와 챗지피티");
        assert_eq!(read("GitHub에 올림"), "깃허브에 올림");
        assert_eq!(read("Hello world"), "헬로 world");
    }
}
