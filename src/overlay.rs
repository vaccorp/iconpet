//! 화면 판 — 펫들이 돌아다니는 투명한 창 하나.
//!
//! · 모니터 하나의 작업 영역(작업 표시줄·메뉴 막대를 뺀 곳) 전체를 덮는 투명 창 하나 — 펫들은 그 안에서 바닥을 걷고 눕고 벽을 탐.
//! · 빈 곳 클릭은 아래 프로그램으로. 맥: 창은 평소 마우스를 통과시키고(set_ignore_cursor_events), 마우스가 페이지가 알려 준 칸
//!   (펫·말풍선) 안에 들어올 때만 받음 — 가까우면 40ms, 멀면 120ms 마다 봄. 윈도우: 창 모양(SetWindowRgn)을 그려지는 칸만 남김
//!   (WebView2 는 마우스 통과를 켰다 끄면 펫을 눌러도 받지 않았음).
//! · 칸은 창 안 CSS px. 걷는 펫은 "받은 때부터 ms 동안 dx 만큼 같은 빠르기로" 움직이는 칸.
//! 여기엔 OS 를 부르지 않는 계산만(시험할 수 있게).

use crate::geom::{Rect, Screen};
use serde_json::Value;

pub const MAX_HITS: usize = 24;
/// 마우스가 칸에서 이만큼(CSS px) 안이면 자주 봄
pub const NEAR: f64 = 160.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// 걷는 중: 받은 때부터 ms 동안 x 가 dx 만큼(같은 빠르기)
    pub dx: f64,
    pub ms: f64,
}

impl Hit {
    /// 받은 지 since_ms 지난 지금의 x
    fn x_at(&self, since_ms: f64) -> f64 {
        if self.ms <= 0.0 || self.dx == 0.0 {
            return self.x;
        }
        self.x + self.dx * (since_ms / self.ms).clamp(0.0, 1.0)
    }
}

fn num(v: &Value, k: &str) -> Option<f64> {
    v.get(k).and_then(Value::as_f64).filter(|n| n.is_finite())
}

/// 페이지가 보낸 칸 → 모양이 맞는 것만(최대 24개, 크기 0·터무니없는 값은 뺌)
pub fn parse_hits(v: &Value) -> Vec<Hit> {
    let Some(list) = v.as_array() else { return Vec::new() };
    list.iter()
        .filter_map(|r| {
            let (x, y, w, h) = (num(r, "x")?, num(r, "y")?, num(r, "w")?, num(r, "h")?);
            let ok = |n: f64| n.abs() <= 100_000.0;
            if !(w > 0.0 && h > 0.0 && ok(x) && ok(y) && ok(w) && ok(h)) {
                return None;
            }
            let dx = num(r, "dx").filter(|d| ok(*d)).unwrap_or(0.0);
            let ms = num(r, "ms").unwrap_or(0.0).clamp(0.0, 600_000.0);
            Some(Hit { x, y, w, h, dx, ms })
        })
        .take(MAX_HITS)
        .collect()
}

/// 판 넓이의 이 몫을 넘는 칸은 버림 — 페이지가 잘못해 판 전체를 칸으로 보내도 다른 프로그램을 누를 수 있게(대화창은 커도 판의 절반 남짓)
pub const MAX_HIT_SHARE: f64 = 0.7;

pub fn drop_huge(hits: &mut Vec<Hit>, board_area: f64) {
    if board_area > 0.0 {
        hits.retain(|h| h.w * h.h <= board_area * MAX_HIT_SHARE);
    }
}

/// 마우스(창 안 CSS px)가 칸 안인가
pub fn hit_at(hits: &[Hit], since_ms: f64, p: (f64, f64)) -> bool {
    hits.iter().any(|h| {
        let x = h.x_at(since_ms);
        p.0 >= x && p.0 < x + h.w && p.1 >= h.y && p.1 < h.y + h.h
    })
}

/// 칸 가까이(margin 안)인가 — 자주 볼지
pub fn near(hits: &[Hit], since_ms: f64, p: (f64, f64), margin: f64) -> bool {
    hits.iter().any(|h| {
        let x = h.x_at(since_ms);
        // 걷는 칸은 갈 길 전체를 가까운 곳으로
        let (x0, x1) = if h.ms > 0.0 { (x.min(h.x + h.dx), x.max(h.x + h.dx) + h.w) } else { (x, x + h.w) };
        p.0 >= x0 - margin && p.0 < x1 + margin && p.1 >= h.y - margin && p.1 < h.y + h.h + margin
    })
}

/// 마우스를 받을지 — 단추를 누른 채면 그대로(끌다가 칸을 벗어나도 놓지 않게, 밖에서 누른 채 들어오면 받지 않게), 아니면 칸 안일 때만
/// 윈도우 창 모양(SetWindowRgn)으로 쓸 칸(CSS px) — 창 모양 밖은 그려지지도 눌리지도 않음(아래 프로그램으로).
/// 페이지가 보낸 그림 칸(shape)이 있으면 그것, 없으면(옛 페이지) 누르기 칸을 넉넉히. 걷는 칸은 갈 길 전체.
pub fn shape_rects(shape: &[Hit], hits: &[Hit]) -> Vec<Rect> {
    let span = |h: &Hit| if h.ms > 0.0 && h.dx != 0.0 { (h.x.min(h.x + h.dx), h.x.max(h.x + h.dx) + h.w) } else { (h.x, h.x + h.w) };
    if !shape.is_empty() {
        return shape.iter().map(|h| { let (x0, x1) = span(h); Rect::new(x0, h.y, x1 - x0, h.h) }).collect();
    }
    hits.iter()
        .map(|h| {
            let (x0, x1) = span(h);
            let (mx, my) = (h.w * 0.3 + 6.0, h.h * 0.3 + 6.0);
            Rect::new(x0 - mx, h.y - my, x1 - x0 + mx * 2.0, h.h + my * 2.0)
        })
        .collect()
}

/// 점이 칸들(margin 만큼 넓혀) 안인가
pub fn in_rects(rects: &[Rect], p: (f64, f64), margin: f64) -> bool {
    rects.iter().any(|r| p.0 >= r.x - margin && p.0 < r.x + r.w + margin && p.1 >= r.y - margin && p.1 < r.y + r.h + margin)
}

pub fn want_capture(capturing: bool, inside: bool, pressed: bool) -> bool {
    if pressed { capturing } else { inside }
}

/// 판을 깔 모니터: 기억한 자리(작업 영역 가운데)가 들어 있는 모니터 → 지금 창이 걸친 모니터 → 첫 번째(주 모니터)
pub fn pick_screen(screens: &[Screen], remembered: Option<(f64, f64)>, cur: &Rect) -> Option<usize> {
    if screens.is_empty() {
        return None;
    }
    if let Some(p) = remembered {
        if let Some(i) = screens.iter().position(|s| s.frame.contains(p)) {
            return Some(i);
        }
    }
    let best = crate::geom::screen_for(screens, cur)?;
    Some(screens.iter().position(|s| *s == best).unwrap_or(0))
}

/// 트레이 [다른 모니터로]: 다음 모니터(끝이면 처음)
pub fn next_screen(count: usize, cur: Option<usize>) -> usize {
    match (count, cur) {
        (0, _) => 0,
        (n, Some(i)) => (i + 1) % n,
        (_, None) => 0,
    }
}

/// 지금 판이 놓인 모니터(판 가운데가 들어 있는 것)
pub fn screen_of(screens: &[Screen], work: &Rect) -> Option<usize> {
    let c = work.center();
    screens.iter().position(|s| s.frame.contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_from_page_or_hits() {
        let walk = Hit { x: 100.0, y: 50.0, w: 40.0, h: 60.0, dx: -80.0, ms: 2000.0 };
        let r = shape_rects(&[walk], &[]);
        assert_eq!((r[0].x, r[0].w), (20.0, 120.0)); // 갈 길 전체
        let hit = Hit { x: 100.0, y: 100.0, w: 50.0, h: 50.0, dx: 0.0, ms: 0.0 };
        let r = shape_rects(&[], &[hit]);
        assert!(r[0].x < 100.0 && r[0].x + r[0].w > 150.0 && r[0].y < 100.0); // 옛 페이지: 넉넉히
        assert!(in_rects(&r, (125.0, 125.0), 0.0));
        assert!(!in_rects(&r, (400.0, 400.0), 10.0));
        assert!(shape_rects(&[], &[]).is_empty());
    }
    use serde_json::json;

    #[test]
    fn parses_hits() {
        let v = json!([
            { "x": 10, "y": 20, "w": 30, "h": 40 },
            { "x": 0, "y": 0, "w": 0, "h": 5 },
            { "x": "a", "y": 0, "w": 5, "h": 5 },
            { "x": 100, "y": 0, "w": 50, "h": 50, "dx": -200, "ms": 4000 },
            { "x": 1e9, "y": 0, "w": 5, "h": 5 }
        ]);
        let h = parse_hits(&v);
        assert_eq!(h.len(), 2, "크기 0·글자·터무니없는 값은 뺌");
        assert_eq!(h[0], Hit { x: 10.0, y: 20.0, w: 30.0, h: 40.0, dx: 0.0, ms: 0.0 });
        assert_eq!((h[1].dx, h[1].ms), (-200.0, 4000.0));
        let many: Vec<Value> = (0..40).map(|i| json!({ "x": i, "y": 0, "w": 1, "h": 1 })).collect();
        assert_eq!(parse_hits(&Value::Array(many)).len(), MAX_HITS);
        assert!(parse_hits(&json!({ "x": 1 })).is_empty());
        // 판(1280×760)만 한 칸은 버리고 대화창 크기는 둠
        let mut v = parse_hits(&json!([{ "x": 0, "y": 0, "w": 1280, "h": 760 }, { "x": 500, "y": 200, "w": 400, "h": 540 }]));
        drop_huge(&mut v, 1280.0 * 760.0);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].w, 400.0);
    }

    #[test]
    fn inside_and_moving() {
        let still = Hit { x: 100.0, y: 500.0, w: 80.0, h: 80.0, dx: 0.0, ms: 0.0 };
        assert!(hit_at(&[still], 0.0, (120.0, 520.0)));
        assert!(!hit_at(&[still], 0.0, (99.0, 520.0)));
        assert!(!hit_at(&[still], 0.0, (120.0, 600.0)), "아래 끝은 밖");
        // 4초 동안 오른쪽으로 400 — 2초 뒤엔 200 옮겨 가 있음
        let walk = Hit { dx: 400.0, ms: 4000.0, ..still };
        assert!(!hit_at(&[walk], 2000.0, (120.0, 520.0)), "떠난 자리");
        assert!(hit_at(&[walk], 2000.0, (320.0, 520.0)));
        assert!(hit_at(&[walk], 9000.0, (520.0, 520.0)), "다 간 뒤엔 끝 자리");
        assert!(near(&[walk], 0.0, (560.0, 520.0), 10.0), "갈 길도 가까운 곳");
        assert!(!near(&[still], 0.0, (400.0, 520.0), NEAR));
        assert!(near(&[still], 0.0, (300.0, 520.0), NEAR));
    }

    #[test]
    fn capture_rules() {
        assert!(want_capture(false, true, false), "칸 안 — 받음");
        assert!(!want_capture(true, false, false), "칸 밖 — 놓음");
        assert!(want_capture(true, false, true), "끄는 중엔 칸 밖이어도 그대로");
        assert!(!want_capture(false, true, true), "밖에서 누른 채 들어옴 — 받지 않음(다른 창을 끄는 중)");
    }

    #[test]
    fn screens() {
        let a = Screen { frame: Rect::new(0.0, 0.0, 1920.0, 1080.0), work: Rect::new(0.0, 0.0, 1920.0, 1040.0) };
        let b = Screen { frame: Rect::new(1920.0, 0.0, 2560.0, 1440.0), work: Rect::new(1920.0, 0.0, 2560.0, 1400.0) };
        let list = [a, b];
        let small = Rect::new(2000.0, 500.0, 120.0, 120.0);
        assert_eq!(pick_screen(&list, None, &small), Some(1), "창이 있는 모니터");
        assert_eq!(pick_screen(&list, Some((960.0, 520.0)), &small), Some(0), "기억한 모니터");
        assert_eq!(pick_screen(&list, Some((9000.0, 0.0)), &small), Some(1), "기억한 모니터를 뺐으면 창이 있는 곳");
        assert_eq!(pick_screen(&[], None, &small), None);
        assert_eq!(next_screen(2, Some(0)), 1);
        assert_eq!(next_screen(2, Some(1)), 0);
        assert_eq!(next_screen(1, Some(0)), 0);
        assert_eq!(screen_of(&list, &b.work), Some(1));
    }
}
