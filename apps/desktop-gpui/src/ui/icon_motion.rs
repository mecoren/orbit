//! 图标动效原语：Argus `frontend/icon_motion.rs` 的行为移植。
//!
//! 规则（与 Argus 同口径）：
//! - 指针进入控件时，图标播一次短动效：有方向的图标按方向动（齿轮转 60°、
//!   刷新转一圈、箭头轻推、眼睛眨），其余鼓一下；不循环、结束后回到静止像素；
//! - 控件换了图标（如亮暗主题切换的太阳/月亮）时，新图标弹入；
//! - 减少动效开启时一律不启动，图标保持静止；
//! - 注册表按控件 `ElementId` 记忆，超过 [`MAX_CONTROLS`] 整体清空——通知/
//!   对话框会不断带来新控件名，不能让它无限增长。
//!
//! 与 Argus 的差异：Argus 用一层 hover 探针覆盖在控件上；本仓 `icon_button`
//! 自身已吃 hover 样式，直接把 `on_hover` 挂在同一个 div 上，避免探针抢走
//! 父级 hover（GPUI 命中测试只把事件给最上层元素）。

use std::cell::RefCell;
use std::collections::HashMap;
use std::f32::consts::PI;
use std::time::{Duration, Instant};

use gpui_kit::component::Icon;
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::theme::reduced_motion;

/// 注册表上限：超过后整体清空（与 Argus 的 512 同值）。
const MAX_CONTROLS: usize = 512;

/// 一帧的姿态。`REST` 即静止（不挂动画、不产生帧）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub scale: (f32, f32),
    /// 顺时针弧度。
    pub turn: f32,
    pub shift: (f32, f32),
    pub alpha: f32,
}

impl Pose {
    pub const REST: Pose = Pose {
        scale: (1., 1.),
        turn: 0.,
        shift: (0., 0.),
        alpha: 1.,
    };
}

/// 一次播放的曲线：0 与 1 两端都在静止位，第 1/5 进度处偏离最大。
fn there_and_back(t: f32) -> f32 {
    (PI * crate::ui::motion::ease_enter()(t)).sin()
}

/// 图标按名字选择动效（名字 = lucide 文件名去扩展名）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    Spin(f32),
    Swing(f32),
    Nudge(f32, f32),
    Pop,
    Blink,
    Enter,
}

impl Motion {
    pub fn of(name: &str) -> Self {
        match name {
            // 齿轮六齿：转 1/6 圈正好回到自身。
            "settings" => Self::Spin(-60.),
            "refresh-cw" | "rotate-cw" | "loader" => Self::Spin(-360.),
            "refresh-ccw" | "rotate-ccw" => Self::Spin(360.),
            "history" | "database" => Self::Swing(-40.),
            "sun" | "moon" => Self::Swing(180.),
            "pin" | "pin-off" => Self::Swing(-18.),
            "timer" | "sparkles" => Self::Swing(18.),
            "trash" | "trash-2" => Self::Swing(-10.),
            "download" | "chevron-down" | "arrow-up-down" | "chevrons-up-down" => {
                Self::Nudge(0., 2.)
            }
            "chevron-up" => Self::Nudge(0., -2.),
            "external-link" => Self::Nudge(1.5, -1.5),
            "chevron-right" | "arrow-right" | "panel-left" => Self::Nudge(2., 0.),
            "eye" | "eye-off" => Self::Blink,
            _ => Self::Pop,
        }
    }

    pub fn duration(self) -> Duration {
        Duration::from_millis(match self {
            Self::Spin(degrees) if degrees.abs() >= 180. => 620,
            Self::Spin(_) => 420,
            Self::Swing(_) => 460,
            Self::Nudge(..) => 420,
            Self::Pop => 320,
            Self::Blink => 240,
            Self::Enter => 260,
        })
    }

    /// 从 `since` 起播到 `now` 的进度（0..1）；未开始或已结束返回 `None`。
    pub fn played(self, since: Option<Instant>, now: Instant) -> Option<f32> {
        let t = now.saturating_duration_since(since?).as_secs_f32() / self.duration().as_secs_f32();
        (t < 1.).then_some(t)
    }

    /// 进度 `t` 处的姿态；结束后恒为静止。
    pub fn pose(self, t: f32) -> Pose {
        if t >= 1. {
            return Pose::REST;
        }
        let t = t.max(0.);
        match self {
            Self::Spin(degrees) => Pose {
                turn: degrees.to_radians() * (1. - crate::ui::motion::ease_move()(t)),
                ..Pose::REST
            },
            Self::Swing(degrees) => Pose {
                turn: degrees.to_radians() * there_and_back(t),
                ..Pose::REST
            },
            Self::Nudge(x, y) => {
                let far = there_and_back(t);
                Pose {
                    shift: (x * far, y * far),
                    ..Pose::REST
                }
            }
            Self::Pop => {
                let scale = 1. + 0.14 * there_and_back(t);
                Pose {
                    scale: (scale, scale),
                    ..Pose::REST
                }
            }
            Self::Blink => Pose {
                scale: (1., 1. - 0.82 * (PI * t).sin()),
                ..Pose::REST
            },
            Self::Enter => {
                // Argus：0.6+0.4*back-out（0.34,1.56,0.64,1）带轻微过冲。
                let scale = 0.6 + 0.4 * crate::ui::motion::ease_back_out()(t);
                Pose {
                    scale: (scale, scale),
                    alpha: crate::ui::motion::ease_out()((t / 0.5).min(1.)),
                    ..Pose::REST
                }
            }
        }
    }
}

/// 一个控件的播放记录。
struct Play {
    plays: u64,
    /// 上次播放起点；进度按这个时钟算，避免绘制期重挂动画时从头开始。
    since: Option<Instant>,
    name: String,
    /// 上次播放是「换了图标」而非指针进入。
    entered: bool,
}

thread_local! {
    /// 按控件 ElementId 记忆的播放表。
    // bounded: 512 个控件条目；超过后整体清空（Argus 同口径），不随通知/对话框无限增长。
    static PLAYS: RefCell<HashMap<ElementId, Play>> = RefCell::new(HashMap::new());
}

/// 指针进入控件：该控件的图标播一次动效（减少动效时不播）。
pub fn hover(control: &ElementId) {
    if reduced_motion() {
        return;
    }
    PLAYS.with(|plays| {
        if let Some(play) = plays.borrow_mut().get_mut(control) {
            play.plays += 1;
            play.since = Some(Instant::now());
            play.entered = false;
        }
    });
}

fn icon_name(path: &str) -> &str {
    path.rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".svg")
}

/// 控件 `control` 的图标：按名字选动效，播放期挂一次性动画，播完回静态。
///
/// `color` 为 `None` 时继承外层文字色（与 [`super::widgets::glyph`] 同口径）。
pub fn moving_icon(
    control: ElementId,
    path: &'static str,
    side: f32,
    color: Option<Hsla>,
) -> AnyElement {
    let still = reduced_motion();
    let name = icon_name(path);
    let (plays, motion, since) = PLAYS.with(|all| {
        let mut all = all.borrow_mut();
        if all.len() > MAX_CONTROLS && !all.contains_key(&control) {
            all.clear();
        }
        let play = all.entry(control).or_insert_with(|| Play {
            plays: 0,
            since: None,
            name: name.to_owned(),
            entered: false,
        });
        if play.name != name {
            play.name = name.to_owned();
            if !still {
                play.plays += 1;
                play.since = Some(Instant::now());
                play.entered = true;
            }
        }
        let motion = if play.entered {
            Motion::Enter
        } else {
            Motion::of(name)
        };
        (play.plays, motion, play.since)
    });

    let glyph = match color {
        Some(color) => Icon::empty().path(path).size(px(side)).text_color(color),
        None => Icon::empty().path(path).size(px(side)),
    };
    let now = Instant::now();
    let Some(since) = since.filter(|&at| !still && motion.played(Some(at), now).is_some()) else {
        return glyph.into_any_element();
    };
    glyph
        .with_animation(
            ElementId::NamedInteger("icon-motion".into(), plays),
            Animation::new(motion.duration()),
            move |glyph, _| {
                let t = motion.played(Some(since), Instant::now()).unwrap_or(1.);
                let pose = motion.pose(t);
                if pose == Pose::REST {
                    return glyph;
                }
                let glyph = glyph.transform(
                    Transformation::scale(size(pose.scale.0, pose.scale.1))
                        .with_rotation(radians(pose.turn))
                        .with_translation(point(px(pose.shift.0), px(pose.shift.1))),
                );
                match color {
                    Some(color) if pose.alpha < 1. => glyph.text_color(color.opacity(pose.alpha)),
                    _ => glyph,
                }
            },
        )
        .into_any_element()
}
