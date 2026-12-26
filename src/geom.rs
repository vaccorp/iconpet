//! 창 자리 계산 — 화면 단위(맥: 포인트, 윈도우: 물리 픽셀), 원점은 주 모니터 왼쪽 위, 아래로 +y.
//! OS 를 부르지 않는 계산만 두어 시험할 수 있게 한다.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }
    pub fn right(&self) -> f64 {
        self.x + self.w
    }
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }
    pub fn center(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn contains(&self, p: (f64, f64)) -> bool {
        p.0 >= self.x && p.0 < self.right() && p.1 >= self.y && p.1 < self.bottom()
    }
    fn overlap(&self, o: &Rect) -> f64 {
        let w = (self.right().min(o.right()) - self.x.max(o.x)).max(0.0);
        let h = (self.bottom().min(o.bottom()) - self.y.max(o.y)).max(0.0);
        w * h
    }
    pub fn round(&self) -> Rect {
        Rect::new(self.x.round(), self.y.round(), self.w.round(), self.h.round())
    }
}

/// 모니터 하나: 전체(frame)와 작업 표시줄·메뉴 막대를 뺀 곳(work)
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    pub frame: Rect,
    pub work: Rect,
}

/// 창이 가장 많이 걸친 모니터(없으면 가운데가 가까운 것)
pub fn screen_for(screens: &[Screen], r: &Rect) -> Option<Screen> {
    let best = screens.iter().max_by(|a, b| a.frame.overlap(r).total_cmp(&b.frame.overlap(r)))?;
    if best.frame.overlap(r) > 0.0 {
        return Some(*best);
    }
    let (cx, cy) = r.center();
    let d = |s: &Screen| {
        let (x, y) = s.frame.center();
        (x - cx).powi(2) + (y - cy).powi(2)
    };
    screens.iter().min_by(|a, b| d(a).total_cmp(&d(b))).copied()
}

/// 작업 영역 안으로 밀어 넣기(창이 더 크면 왼쪽 위를 맞춤)
pub fn clamp_into(r: Rect, work: &Rect) -> Rect {
    let x = r.x.min(work.right() - r.w).max(work.x);
    let y = r.y.min(work.bottom() - r.h).max(work.y);
    Rect::new(x, y, r.w, r.h)
}

/// 어느 모니터에든 조금(가로세로 24 단위 넘게)이라도 보이는가
pub fn visible_on_any(screens: &[Screen], r: &Rect) -> bool {
    screens.iter().any(|s| {
        let w = (r.right().min(s.work.right()) - r.x.max(s.work.x)).max(0.0);
        let h = (r.bottom().min(s.work.bottom()) - r.y.max(s.work.y)).max(0.0);
        w >= 24.0 && h >= 24.0
    })
}

/// 처음 자리: 작업 영역 오른쪽 아래
pub fn default_spot(w: f64, h: f64, work: &Rect, margin: f64) -> Rect {
    Rect::new(work.right() - w - margin, work.bottom() - h - margin, w, h)
}

/// 크기를 바꾸되 아래 가운데(펫 발)를 그 자리에 — 말풍선이 생기면 위로 자람
pub fn resize_keep_feet(cur: Rect, w: f64, h: f64) -> Rect {
    let (cx, bottom) = (cur.x + cur.w / 2.0, cur.bottom());
    Rect::new((cx - w / 2.0).round(), (bottom - h).round(), w, h)
}

/// 대화창 자리: 펫이 화면 오른쪽 반에 있으면 펫 왼쪽, 아니면 오른쪽. 아래쪽을 펫 발에 맞추고 작업 영역 안으로.
pub fn beside(pet: &Rect, w: f64, h: f64, work: &Rect, gap: f64) -> Rect {
    let (pcx, _) = pet.center();
    let (wcx, _) = work.center();
    let x = if pcx >= wcx { pet.x - gap - w } else { pet.right() + gap };
    let y = pet.bottom() - h;
    let w = w.min(work.w);
    let h = h.min(work.h);
    clamp_into(Rect::new(x, y, w, h), work)
}

/// beside 와 같되 이미 떠 있는 대화창(taken)을 덜 덮는 자리 — 대화창 여럿일 때 서로 가리지 않게.
/// 겹친 넓이 + 펫을 덮은 넓이(4배) + 펫에서 떨어진 거리로 가장 나은 곳(펫 옆이 같으면 앞의 것)
pub fn beside_free(pet: &Rect, w: f64, h: f64, work: &Rect, gap: f64, taken: &[Rect]) -> Rect {
    let first = beside(pet, w, h, work, gap);
    if taken.is_empty() {
        return first;
    }
    let (w, h) = (first.w, first.h);
    let mut xs = vec![first.x, pet.right() + gap, pet.x - gap - w];
    for t in taken {
        xs.push(t.right() + gap);
        xs.push(t.x - gap - w);
    }
    let cost = |r: &Rect| {
        let away = (pet.x - r.right()).max(r.x - pet.right()).max(0.0);
        taken.iter().map(|t| r.overlap(t)).sum::<f64>() + r.overlap(pet) * 4.0 + away * h * 0.25
    };
    let mut best = first;
    let mut best_c = cost(&first);
    for x in xs {
        let r = clamp_into(Rect::new(x, first.y, w, h), work);
        let c = cost(&r);
        if c + 1.0 < best_c {
            best = r;
            best_c = c;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_chat_leaves_first_visible() {
        // 1920 화면, 첫 대화창이 가운데, 둘째 펫은 그 오른쪽 아래 — 둘째 창이 첫 창을 덮지 않는 쪽으로
        let work = Rect::new(0.0, 30.0, 1920.0, 970.0);
        let first = Rect::new(668.0, 396.0, 760.0, 600.0);
        let pet = Rect::new(1180.0, 900.0, 96.0, 96.0);
        let r = beside_free(&pet, 760.0, 600.0, &work, 12.0, &[first]);
        assert!(r.overlap(&first) < beside(&pet, 760.0, 600.0, &work, 12.0).overlap(&first));
        assert!(r.overlap(&first) <= 100.0 * 600.0, "첫 창 대부분이 보여야: {r:?}");
        // 떠 있는 창이 없으면 예전과 같은 자리
        assert_eq!(beside_free(&pet, 760.0, 600.0, &work, 12.0, &[]), beside(&pet, 760.0, 600.0, &work, 12.0));
    }

    const WORK: Rect = Rect::new(0.0, 25.0, 1920.0, 1055.0);

    #[test]
    fn clamp_keeps_inside() {
        let r = clamp_into(Rect::new(1900.0, 1050.0, 100.0, 100.0), &WORK);
        assert_eq!(r, Rect::new(1820.0, 980.0, 100.0, 100.0));
        let r = clamp_into(Rect::new(-50.0, 0.0, 100.0, 100.0), &WORK);
        assert_eq!(r, Rect::new(0.0, 25.0, 100.0, 100.0));
    }

    #[test]
    fn feet_stay_put() {
        let cur = Rect::new(1000.0, 900.0, 100.0, 110.0);
        let r = resize_keep_feet(cur, 240.0, 220.0);
        assert_eq!(r.bottom(), cur.bottom());
        assert_eq!(r.center().0, cur.center().0);
    }

    #[test]
    fn chat_opens_on_free_side() {
        let pet = Rect::new(1700.0, 900.0, 100.0, 110.0);
        let r = beside(&pet, 400.0, 600.0, &WORK, 12.0);
        assert!(r.right() <= pet.x, "오른쪽 펫이면 왼쪽에");
        assert_eq!(r.bottom(), pet.bottom());
        let pet = Rect::new(100.0, 900.0, 100.0, 110.0);
        let r = beside(&pet, 400.0, 600.0, &WORK, 12.0);
        assert!(r.x >= pet.right(), "왼쪽 펫이면 오른쪽에");
        let pet = Rect::new(1700.0, 100.0, 100.0, 110.0);
        let r = beside(&pet, 400.0, 600.0, &WORK, 12.0);
        assert!(r.y >= WORK.y, "위쪽 펫이면 작업 영역 안으로");
    }

    #[test]
    fn visibility() {
        let s = [Screen { frame: Rect::new(0.0, 0.0, 1920.0, 1080.0), work: WORK }];
        assert!(visible_on_any(&s, &Rect::new(1800.0, 900.0, 100.0, 100.0)));
        assert!(!visible_on_any(&s, &Rect::new(3000.0, 900.0, 100.0, 100.0)));
    }
}
