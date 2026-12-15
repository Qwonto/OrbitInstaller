use crate::{Package, stage::State};
use egui::{
    Align2, Color32 as C, FontId, Painter, Pos2, Rect, Shape, Stroke, StrokeKind, pos2, vec2,
};

pub const W: usize = 940;
pub const H: usize = 590;
pub const PAGE: usize = 4;
const LIGHT: C = C::from_rgb(240, 245, 255);
const MID: C = C::from_rgb(174, 184, 204);
const BLUE: C = C::from_rgb(169, 207, 255);
const EDGE: C = C::from_rgb(48, 55, 72);
const MINT: C = C::from_rgb(116, 225, 199);
fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
fn row(i: usize) -> Rect {
    rect(373., 98. + (i % PAGE) as f32 * 84., 538., 75.)
}
fn previous_button() -> Rect {
    rect(841., 28., 30., 30.)
}
fn next_button() -> Rect {
    rect(881., 28., 30., 30.)
}
fn launch_button() -> Rect {
    rect(666., 490., 245., 55.)
}
fn back_button() -> Rect {
    rect(788., 490., 123., 55.)
}
fn confirm_button() -> Rect {
    rect(374., 490., 245., 55.)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    Entry(usize),
    Previous,
    Next,
    Launch,
    Back,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultAction {
    None,
    Open(usize),
    Close,
}

#[derive(Clone)]
pub struct View {
    pub packages: &'static [Package],
    pub selected: usize,
    pub status: State,
    pub confirm: bool,
    pub hover: Option<Hit>,
    pub focus: Option<Hit>,
    pub denied_close: bool,
    wheel_remainder: i32,
}

impl View {
    pub fn new(packages: &'static [Package]) -> Self {
        assert!(!packages.is_empty());
        Self {
            packages,
            selected: 0,
            status: State::Idle,
            confirm: false,
            hover: None,
            focus: None,
            denied_close: false,
            wheel_remainder: 0,
        }
    }
    fn pages(&self) -> usize {
        self.packages.len().div_ceil(PAGE)
    }
    fn page(&self) -> usize {
        self.selected / PAGE
    }
    fn current(&self) -> &Package {
        &self.packages[self.selected]
    }
    fn range(&self) -> std::ops::Range<usize> {
        let start = self.page() * PAGE;
        start..(start + PAGE).min(self.packages.len())
    }
    pub fn hit(&self, p: Pos2) -> Option<Hit> {
        if self.status.busy() {
            return None;
        }
        if self.confirm {
            // The first button's coordinates must never confirm a VPN double-click.
            if confirm_button().contains(p) {
                return Some(Hit::Launch);
            }
            return back_button().contains(p).then_some(Hit::Back);
        }
        if launch_button().contains(p) {
            return Some(Hit::Launch);
        }
        if self.page() > 0 && previous_button().contains(p) {
            return Some(Hit::Previous);
        }
        if self.page() + 1 < self.pages() && next_button().contains(p) {
            return Some(Hit::Next);
        }
        self.range().find(|&i| row(i).contains(p)).map(Hit::Entry)
    }
    pub fn tab(&mut self, back: bool) {
        if self.status.busy() {
            return;
        }
        let mut elements = if self.confirm {
            vec![Hit::Back]
        } else {
            self.range().map(Hit::Entry).collect::<Vec<_>>()
        };
        if !self.confirm && self.page() > 0 {
            elements.push(Hit::Previous);
        }
        if !self.confirm && self.page() + 1 < self.pages() {
            elements.push(Hit::Next);
        }
        elements.push(Hit::Launch);
        let n = elements.len();
        let index = elements.iter().position(|v| Some(*v) == self.focus);
        self.focus = Some(
            elements[match index {
                Some(i) if back => (i + n - 1) % n,
                Some(i) => (i + 1) % n,
                None if back => n - 1,
                None => 0,
            }],
        );
    }
    /// Accumulate high-resolution trackpad ticks instead of jumping a whole
    /// page for every tiny movement. Each wheel message moves at most one page.
    pub fn wheel(&mut self, delta: i16) -> bool {
        if self.confirm || self.status.busy() {
            self.wheel_remainder = 0;
            return false;
        }
        let movement = self.wheel_remainder + i32::from(delta);
        self.wheel_remainder = movement % 120;
        let nav = match movement {
            120.. => Hit::Previous,
            ..=-120 => Hit::Next,
            _ => return false,
        };
        let before = self.selected;
        self.activate(Some(nav));
        before != self.selected
    }
    pub fn choose(&mut self, i: usize) {
        if i >= self.packages.len() || self.confirm || self.status.busy() {
            return;
        }
        self.wheel_remainder = 0;
        self.selected = i;
        self.status = State::Idle;
        self.hover = None;
        self.focus = Some(Hit::Entry(i));
    }
    pub fn activate(&mut self, hit: Option<Hit>) -> ResultAction {
        if self.status.busy() {
            return ResultAction::None;
        }
        self.hover = None;
        // Only the two explicit dialog controls may act while a warning is open.
        if self.confirm && !matches!(hit, Some(Hit::Launch | Hit::Back)) {
            return ResultAction::None;
        }
        match hit {
            Some(Hit::Entry(i)) if self.range().contains(&i) => self.choose(i),
            Some(Hit::Previous) if self.page() > 0 => self.choose((self.page() - 1) * PAGE),
            Some(Hit::Next) if self.page() + 1 < self.pages() => {
                self.choose((self.page() + 1) * PAGE)
            }
            Some(Hit::Launch) => {
                self.wheel_remainder = 0;
                if !self.confirm && self.current().icon == "vpn" {
                    self.confirm = true;
                    self.focus = Some(Hit::Back);
                } else {
                    self.status = State::Verifying;
                    self.confirm = false;
                    self.focus = None;
                    return ResultAction::Open(self.selected);
                }
            }
            Some(Hit::Back) if self.confirm => {
                self.confirm = false;
                self.focus = Some(Hit::Launch);
            }
            _ => {}
        }
        ResultAction::None
    }
    pub fn escape(&mut self) -> ResultAction {
        if self.status.busy() {
            self.denied_close = true;
            ResultAction::None
        } else if self.confirm {
            self.activate(Some(Hit::Back))
        } else {
            ResultAction::Close
        }
    }
    pub fn change_status(&mut self, s: State) {
        self.status = s;
        if !s.busy() {
            self.denied_close = false;
            self.focus = Some(Hit::Entry(self.selected));
        }
    }
    fn selected_color(&self) -> C {
        package_tint(self.current())
    }

    pub fn paint(&self, p: &Painter) {
        p.line_segment(
            [pos2(345., 0.), pos2(345., H as f32)],
            Stroke::new(1.0_f32, C::from_rgb(49, 58, 78)),
        );
        // Left plate: permanent product identity and offline assurance.
        p.circle_filled(pos2(34., 38.), 4., BLUE);
        mono(p, 47., 38., 13., "Q W A N     /     O R B I T", BLUE);
        txt(p, 28., 82., 34., "Orbit Installer", LIGHT);
        txt(
            p,
            30.,
            119.,
            15.,
            &format!("Автономный комплект · {} программ", self.packages.len()),
            MID,
        );
        p.line_segment(
            [pos2(29., 483.), pos2(311., 483.)],
            Stroke::new(1.0_f32, C::from_rgb(53, 63, 82)),
        );
        txt(p, 29., 509., 16., "Каждая установка отдельно.", LIGHT);
        txt(p, 29., 533., 15., "Без загрузок и фоновых задач.", MID);
        mono(p, 29., 565., 12., "WIN  x64   /   1.1.0", BLUE);
        if self.confirm {
            self.paint_warning(p)
        } else {
            txt(
                p,
                373.,
                40.,
                28.,
                if self.page() == 0 {
                    "Приложения"
                } else {
                    "Утилиты"
                },
                LIGHT,
            );
            txt(
                p,
                374.,
                73.,
                15.,
                if self.pages() > 1 {
                    "Листайте колёсиком, кнопками сверху или Page Up / Page Down."
                } else {
                    "Выберите программу, чтобы открыть её мастер установки."
                },
                MID,
            );
            if self.pages() > 1 {
                mono(
                    p,
                    770.,
                    43.,
                    13.,
                    &format!("{:02} / {:02}", self.page() + 1, self.pages()),
                    MID,
                );
                for (bounds, hit, enabled, sign) in [
                    (previous_button(), Hit::Previous, self.page() > 0, -1.),
                    (next_button(), Hit::Next, self.page() + 1 < self.pages(), 1.),
                ] {
                    let c = if !enabled {
                        EDGE
                    } else if self.hover == Some(hit) {
                        BLUE
                    } else {
                        LIGHT
                    };
                    let center = bounds.center();
                    let line = vec![
                        center + vec2(-3. * sign, -5.),
                        center + vec2(2. * sign, 0.),
                        center + vec2(-3. * sign, 5.),
                    ];
                    p.rect_stroke(bounds, 9, Stroke::new(1.0_f32, EDGE), StrokeKind::Inside);
                    p.add(Shape::line(line, Stroke::new(1.7_f32, c)));
                    self.focus_ring(p, bounds, hit);
                }
            }
            for i in self.range() {
                self.paint_entry(p, i);
            }
            p.line_segment(
                [pos2(374., 452.), pos2(910., 452.)],
                Stroke::new(1.0_f32, EDGE),
            );
            let color = match self.status {
                State::Error(_) => C::from_rgb(255, 169, 152),
                State::Closed => MINT,
                _ => MID,
            };
            let caption = if self.denied_close {
                "Закройте мастер перед выходом."
            } else {
                self.status.text()
            };
            p.circle_filled(
                pos2(380., 505.),
                3.8,
                if self.status.busy() {
                    MINT
                } else {
                    self.selected_color()
                },
            );
            txt(p, 392., 505., 16., self.current().name, LIGHT);
            fit(p, 374., 531., 14., 279., caption, color);
            self.button(
                p,
                launch_button(),
                Hit::Launch,
                match self.status {
                    State::Verifying => "Проверка…",
                    State::Running => "Мастер открыт",
                    State::Closed | State::Error(_) => "Открыть снова",
                    State::Idle => "Открыть мастер",
                },
                false,
            );
            if tool_mark(self.current().id).is_some() {
                txt(
                    p,
                    375.,
                    568.,
                    12.5,
                    "Программа для терминала. После установки откройте START.txt.",
                    MID,
                );
            } else if matches!(self.current().icon, "pulse" | "browser") {
                txt(
                    p,
                    375.,
                    568.,
                    12.5,
                    "Для работы приложения нужен Microsoft Edge WebView2 Runtime.",
                    MID,
                );
            }
        }
    }

    fn paint_warning(&self, p: &Painter) {
        let color = C::from_rgb(255, 198, 134);
        txt(p, 374., 43., 27., "Перед запуском OrbitVPN", LIGHT);
        txt(
            p,
            374.,
            78.,
            15.,
            "Откройте мастер, только если готовы обновить приложение.",
            MID,
        );
        p.rect_filled(rect(374., 119., 537., 148.), 17, C::from_rgb(37, 34, 32));
        p.rect_stroke(
            rect(374., 119., 537., 148.),
            17,
            Stroke::new(1.0_f32, C::from_rgb(84, 69, 55)),
            StrokeKind::Inside,
        );
        icon(p, pos2(410., 157.), "vpn", color);
        txt(p, 443., 155., 18., "Запрос прав Windows", color);
        txt(
            p,
            397.,
            199.,
            16.,
            "При запуске OrbitVPN Windows запросит права",
            LIGHT,
        );
        txt(
            p,
            397.,
            224.,
            16.,
            "администратора (UAC). Сам выбор пакета их не требует.",
            LIGHT,
        );
        for (i, t) in [
            "Установщик может заменить текущую версию OrbitVPN.",
            "Отключите VPN и закройте приложение до обновления.",
            "Для подключения нужна действующая подписка.",
        ]
        .iter()
        .enumerate()
        {
            txt(p, 375., 310. + i as f32 * 32., 16., t, MID);
        }
        mono(p, 375., 427., 13., self.current().filename, BLUE);
        self.button(p, back_button(), Hit::Back, "Назад", true);
        self.button(p, confirm_button(), Hit::Launch, "Открыть мастер", false);
    }

    fn paint_entry(&self, p: &Painter, i: usize) {
        let package = &self.packages[i];
        let b = row(i);
        let y = b.center().y;
        let active = i == self.selected;
        let selected = package_tint(package);
        let hovered = self.hover == Some(Hit::Entry(i));
        let fill = if active {
            mix(C::from_rgb(23, 26, 34), selected, 0.11)
        } else if hovered {
            C::from_rgb(33, 38, 51)
        } else {
            C::from_rgb(26, 29, 39)
        };
        p.rect_filled(b, 16, fill);
        p.rect_stroke(
            b,
            16,
            Stroke::new(
                1.0_f32,
                if active {
                    mix(EDGE, selected, 0.70)
                } else if hovered {
                    MID
                } else {
                    EDGE
                },
            ),
            StrokeKind::Inside,
        );
        let mark = rect(389., y - 22., 44., 44.);
        p.rect_filled(mark, 13, mix(C::from_rgb(24, 27, 36), selected, 0.14));
        p.rect_stroke(
            mark,
            13,
            Stroke::new(1.0_f32, mix(EDGE, selected, 0.35)),
            StrokeKind::Inside,
        );
        if let Some((monogram, _)) = tool_mark(package.id) {
            p.text(
                mark.center(),
                Align2::CENTER_CENTER,
                monogram,
                FontId::monospace(17.),
                selected,
            );
        } else {
            icon(p, mark.center(), package.icon, selected);
        }
        fit(p, 448., y - 11., 18.5, 340., package.name, LIGHT);
        fit(p, 448., y + 13., 14., 313., package.description, MID);
        right(
            p,
            852.,
            y - 11.,
            13.,
            package.version,
            if active { selected } else { LIGHT },
        );
        let size = if package.bytes.is_empty() {
            String::from("—")
        } else {
            format!("{:.1} МиБ", package.bytes.len() as f64 / 1048576.).replace('.', ",")
        };
        right(p, 852., y + 13., 13., &size, MID);
        let dot = pos2(882., y);
        p.circle_stroke(
            dot,
            9.,
            Stroke::new(
                1.5_f32,
                if active {
                    selected
                } else {
                    C::from_rgb(93, 103, 127)
                },
            ),
        );
        if active {
            p.circle_filled(dot, 5., selected);
        }
        self.focus_ring(p, b, Hit::Entry(i));
    }
    fn button(&self, p: &Painter, r: Rect, hit: Hit, text: &str, secondary: bool) {
        let enabled = !self.status.busy();
        let hover = self.hover == Some(hit) && enabled;
        let bg = if !enabled {
            C::from_rgb(46, 52, 68)
        } else if secondary {
            if hover { EDGE } else { C::from_rgb(35, 39, 50) }
        } else if hover {
            C::WHITE
        } else {
            C::from_rgb(214, 231, 255)
        };
        let fg = if !enabled {
            MID
        } else if secondary {
            LIGHT
        } else {
            C::from_rgb(14, 24, 44)
        };
        p.rect_filled(r, 15, bg);
        let center = r.center();
        p.text(
            center - vec2(if secondary || !enabled { 0. } else { 13. }, 0.),
            Align2::CENTER_CENTER,
            text,
            FontId::proportional(17.),
            fg,
        );
        if !secondary && enabled {
            let end = center + vec2(83., 0.);
            p.line_segment([end - vec2(15., 0.), end], Stroke::new(1.8_f32, fg));
            p.add(Shape::line(
                vec![end - vec2(6., 6.), end, end - vec2(6., -6.)],
                Stroke::new(1.8_f32, fg),
            ));
        }
        self.focus_ring(p, r, hit);
    }
    fn focus_ring(&self, p: &Painter, r: Rect, h: Hit) {
        if self.focus == Some(h) {
            p.rect_stroke(
                r.expand(3.),
                15,
                Stroke::new(1.3_f32, BLUE),
                StrokeKind::Inside,
            );
        }
    }
}

fn mix(a: C, b: C, f: f32) -> C {
    let channel = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * f).round() as u8;
    C::from_rgb(
        channel(a.r(), b.r()),
        channel(a.g(), b.g()),
        channel(a.b(), b.b()),
    )
}
// Source catalog order stays independent of these optional visual accents.
include!("../assets/toolmarks.rs");
fn package_tint(pkg: &Package) -> C {
    tool_mark(pkg.id)
        .map(|(_, color)| color)
        .unwrap_or_else(|| tint(pkg.icon))
}
fn tint(icon: &str) -> C {
    match icon {
        "desk" => C::from_rgb(188, 163, 255),
        "pulse" => C::from_rgb(104, 226, 210),
        "browser" => C::from_rgb(125, 179, 255),
        "vpn" => C::from_rgb(163, 232, 193),
        _ => C::from_rgb(245, 174, 130),
    }
}
fn icon(p: &Painter, c: Pos2, key: &str, color: C) {
    let st = Stroke::new(1.8_f32, color);
    let at = |x, y| c + vec2(x, y);
    match key {
        "desk" => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(24., 20.)),
                5,
                st,
                StrokeKind::Inside,
            );
            p.line_segment([at(-4., -9.), at(-4., 9.)], st);
            p.line_segment([at(0., -3.), at(7., -3.)], st);
            p.line_segment([at(0., 2.), at(4., 2.)], st);
        }
        "pulse" => {
            p.add(Shape::line(
                vec![
                    at(-13., 1.),
                    at(-7., 1.),
                    at(-3., -9.),
                    at(2., 10.),
                    at(6., -3.),
                    at(8., 1.),
                    at(13., 1.),
                ],
                Stroke::new(2.0_f32, color),
            ));
        }
        "vpn" => {
            p.add(Shape::closed_line(
                vec![
                    at(0., -12.),
                    at(10., -8.),
                    at(9., 3.),
                    at(6., 8.),
                    at(0., 12.),
                    at(-6., 8.),
                    at(-9., 3.),
                    at(-10., -8.),
                ],
                st,
            ));
            p.add(Shape::line(vec![at(-4., 0.), at(-1., 3.), at(5., -4.)], st));
        }
        "browser" => {
            p.circle_stroke(c, 11., st);
            p.line_segment([at(-10., 0.), at(10., 0.)], st);
            let line = (0..36)
                .map(|i| {
                    let a = i as f32 * std::f32::consts::TAU / 36.;
                    at(5.2 * a.cos(), 11. * a.sin())
                })
                .collect();
            p.add(Shape::closed_line(line, st));
        }
        _ => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(22., 22.)),
                6,
                st,
                StrokeKind::Inside,
            );
            p.circle_filled(c, 3., color);
        }
    }
}
fn txt(p: &Painter, x: f32, y: f32, size: f32, text: &str, color: C) {
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(size),
        color,
    );
}
fn fit(p: &Painter, x: f32, y: f32, size: f32, width: f32, text: &str, color: C) {
    let font = FontId::proportional(size);
    let mut galley = p.layout_no_wrap(text.into(), font, color);
    if galley.size().x > width {
        galley = p.layout_no_wrap(
            text.into(),
            FontId::proportional(size * width / galley.size().x),
            color,
        );
    }
    p.galley(pos2(x, y - galley.size().y * 0.5), galley, color);
}
fn mono(p: &Painter, x: f32, y: f32, size: f32, text: &str, color: C) {
    p.text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        text,
        FontId::monospace(size),
        color,
    );
}
fn right(p: &Painter, x: f32, y: f32, size: f32, text: &str, color: C) {
    p.text(
        pos2(x, y),
        Align2::RIGHT_CENTER,
        text,
        FontId::monospace(size),
        color,
    );
}
