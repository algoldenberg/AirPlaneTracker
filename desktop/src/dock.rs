//! Где живёт табло: к какому краю экрана прилипло, куда прячется и где его ждёт мышь. Чистая геометрия, в пикселях.

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Area { pub l: i32, pub t: i32, pub r: i32, pub b: i32 }

impl Area {
    pub fn has(&self, x: i32, y: i32) -> bool { x >= self.l && x < self.r && y >= self.t && y < self.b }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edge { Left, Right, Top, Bottom }

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Dock {
    pub edge: Edge,
    /// Отступ вдоль края от его начала (верхнего или левого).
    pub along: i32,
}

/// Видимый кусок картинки: куда его поставить и откуда в картинке взять.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Slice { pub x: i32, pub y: i32, pub sx: i32, pub sy: i32, pub w: i32, pub h: i32 }

impl Dock {
    pub const HOME: Dock = Dock { edge: Edge::Left, along: 0 };

    /// Бросили табло w x h в точке (x, y): прилипает к ближайшему краю.
    pub fn drop(a: Area, x: i32, y: i32, w: i32, h: i32) -> Dock {
        let edges = [(x - a.l, Edge::Left), (a.r - x - w, Edge::Right), (y - a.t, Edge::Top), (a.b - y - h, Edge::Bottom)];
        let edge = edges.into_iter().min_by_key(|e| e.0).unwrap().1;
        let along = match edge {
            Edge::Left | Edge::Right => (y - a.t).min(a.b - a.t - h),
            _ => (x - a.l).min(a.r - a.l - w),
        };
        Dock { edge, along: along.max(0) }
    }

    /// Левый верхний угол полностью выехавшего табло; целиком на экране, если помещается.
    pub fn place(&self, a: Area, w: i32, h: i32) -> (i32, i32) {
        let x = (a.l + self.along).min(a.r - w).max(a.l);
        let y = (a.t + self.along).min(a.b - h).max(a.t);
        match self.edge {
            Edge::Left => (a.l, y),
            Edge::Right => (a.r - w, y),
            Edge::Top => (x, a.t),
            Edge::Bottom => (x, a.b - h),
        }
    }

    /// Выезд из-за края: на соседний монитор ничего не вылезает, потому что двигается не окно, а видимый кусок.
    pub fn slide(&self, a: Area, w: i32, h: i32, pos: f32) -> Slice {
        let (x, y) = self.place(a, w, h);
        let cut = |n: i32| ((n as f32 * pos) as i32).clamp(1, n);
        let (vw, vh) = (cut(w), cut(h));
        match self.edge {
            Edge::Left => Slice { x, y, sx: w - vw, sy: 0, w: vw, h },
            Edge::Right => Slice { x: a.r - vw, y, sx: 0, sy: 0, w: vw, h },
            Edge::Top => Slice { x, y, sx: 0, sy: h - vh, w, h: vh },
            Edge::Bottom => Slice { x, y: a.b - vh, sx: 0, sy: 0, w, h: vh },
        }
    }

    /// Полоса у края, за которым спряталось табло: сюда подводят мышь.
    pub fn zone(&self, a: Area, w: i32, h: i32, thick: i32) -> Area {
        let (x, y) = self.place(a, w, h);
        match self.edge {
            Edge::Left => Area { l: a.l, t: y, r: a.l + thick, b: y + h },
            Edge::Right => Area { l: a.r - thick, t: y, r: a.r, b: y + h },
            Edge::Top => Area { l: x, t: a.t, r: x + w, b: a.t + thick },
            Edge::Bottom => Area { l: x, t: a.b - thick, r: x + w, b: a.b },
        }
    }

    /// Угол табло, за который тянут размер (вправо?, вниз?): всегда тот, что смотрит внутрь экрана.
    pub fn grip(&self) -> (bool, bool) {
        match self.edge { Edge::Left | Edge::Top => (true, true), Edge::Right => (false, true), Edge::Bottom => (false, false) }
    }

    pub fn code(&self) -> u32 { self.edge as u32 }
    pub fn from_code(c: u32, along: i32) -> Dock {
        let edge = match c { 1 => Edge::Right, 2 => Edge::Top, 3 => Edge::Bottom, _ => Edge::Left };
        Dock { edge, along: along.max(0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Второй монитор слева от основного: координаты отрицательные.
    const A: Area = Area { l: -1920, t: 40, r: 0, b: 1040 };

    #[test]
    fn sticks_to_nearest_edge() {
        assert_eq!(Dock::drop(A, -1900, 300, 400, 150), Dock { edge: Edge::Left, along: 260 });
        assert_eq!(Dock::drop(A, -420, 300, 400, 150), Dock { edge: Edge::Right, along: 260 });
        assert_eq!(Dock::drop(A, -1200, 50, 400, 150), Dock { edge: Edge::Top, along: 720 });
        assert_eq!(Dock::drop(A, -1200, 880, 400, 150), Dock { edge: Edge::Bottom, along: 720 });
        // утащили за пределы экрана - вернётся целиком
        assert_eq!(Dock::drop(A, 100, 2000, 400, 150).place(A, 400, 150).1, 890);
    }

    #[test]
    fn slides_inside_its_screen() {
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            let d = Dock { edge, along: 900 };
            assert_eq!(Dock::from_code(d.code(), 900), d);
            for p in [0.0, 0.3, 1.0] {
                let s = d.slide(A, 400, 150, p);
                assert!(s.x >= A.l && s.y >= A.t && s.x + s.w <= A.r && s.y + s.h <= A.b, "{edge:?} {p} {s:?}");
                assert!(s.sx + s.w <= 400 && s.sy + s.h <= 150);
            }
            let s = d.slide(A, 400, 150, 1.0);
            assert_eq!((s.x, s.y), d.place(A, 400, 150));
            // зона мыши касается места, куда табло уехало
            let z = d.zone(A, 400, 150, 4);
            let s = d.slide(A, 400, 150, 0.0);
            assert!(z.has(s.x + s.w / 2, s.y + s.h / 2), "{edge:?} {z:?} {s:?}");
        }
    }

    #[test]
    fn grows_upwards_at_the_bottom() {
        let d = Dock { edge: Edge::Bottom, along: 0 };
        assert_eq!(d.place(A, 400, 400).1 + 400, A.b);
        let d = Dock { edge: Edge::Left, along: 850 };
        assert_eq!(d.place(A, 400, 400), (A.l, 640));
    }
}
