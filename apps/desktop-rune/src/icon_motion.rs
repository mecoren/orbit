//! 图标一次性 hover 动效：移植 Argus `src-gpui/src/frontend/icon_motion.rs`。
//!
//! 指针进入控件时图标播一次短动作（转动/摆动/位移/缩放/眨动），播完回到静止；
//! 不随持久 hover 状态停在中途，也不循环。姿态按播放起点 clock 计算（`anim_t`
//! 秒），由 poll 续帧驱动；没有播放在跑时零动画开销。
//!
//! 与 Argus 的差异：Rune 没有闭包式 `with_animation`，这里用
//! `El::transform_matrix` 在每帧直接写入姿态矩阵（不经过弹簧，避免逐帧目标
//! 变化被插值拖尾）；摆动/位移曲线与时长逐字取 Argus 常量。

use std::f32::consts::PI;
use std::time::Duration;

/// 图标在指针进入时的动作。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    /// 从这些度转回原位（整圈或其对称角，起止观感相同）。
    Spin(f32),
    /// 摆过去再摆回来。
    Swing(f32),
    /// 位移出去再回来。
    Nudge(f32, f32),
    /// 鼓一下再落定。
    Pop,
    /// 像眼睛一样闭合再睁开。
    Blink,
    /// 换了图标时重新入场。
    Enter,
}

/// 某一时刻的绘制姿态。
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
        scale: (1.0, 1.0),
        turn: 0.0,
        shift: (0.0, 0.0),
        alpha: 1.0,
    };

    /// 姿态 → `transform_matrix` 的 `[a,b,c,d,tx,ty]`：
    /// `(x,y) -> (a*x + c*y + tx, b*x + d*y + ty)`，合成顺序 scale → rotate。
    pub fn matrix(&self) -> [f32; 6] {
        let (sx, sy) = self.scale;
        let (sin, cos) = self.turn.sin_cos();
        [
            cos * sx,
            sin * sx,
            -sin * sy,
            cos * sy,
            self.shift.0,
            self.shift.1,
        ]
    }
}

/// 一次播放：动作 + 起始时刻（`State::anim_t` 秒）。
#[derive(Clone, Copy, Debug)]
pub struct IconPlay {
    pub motion: Motion,
    pub since: f64,
}

/// 先快出去、再从容回来：两端为 0，行程 1/5 处为 1。
fn there_and_back(t: f32) -> f32 {
    (PI * ease_enter(t)).sin()
}

/// Argus 同款三次贝塞尔（二分求解 x(s)=t；这些曲线在 x 上单调）。
fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let curve = |a: f32, b: f32, s: f32| {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    };
    let (mut low, mut high) = (0.0f32, 1.0f32);
    for _ in 0..24 {
        let mid = (low + high) / 2.0;
        if curve(x1, x2, mid) < t {
            low = mid;
        } else {
            high = mid;
        }
    }
    let s = (low + high) / 2.0;
    curve(y1, y2, s)
}

fn ease_enter(t: f32) -> f32 {
    bezier(0.33, 1.0, 0.68, 1.0, t)
}

fn ease_out(t: f32) -> f32 {
    bezier(0.1, 0.9, 0.2, 1.0, t)
}

impl Motion {
    /// 按控件键取动作：有方向的跟随方向，真会转的转，其余鼓一下。
    pub fn of(key: &str) -> Motion {
        // 动态键（行内删除 / 我的一天）：按控件族归并到 Argus 同表动作。
        if key.starts_with("backup-del-")
            || key.starts_with("template-del-")
            || key.starts_with("relation-del-")
            || key.starts_with("reminder-del-")
            || key.starts_with("attachment-del-")
            || key.starts_with("comment-del-")
        {
            return Motion::Swing(-14.0);
        }
        if key.starts_with("table-myday-") || key == "detail-myday" {
            return Motion::Swing(18.0);
        }
        match key {
            // 齿轮/十字准星/刷新这类「有对称角」的图标转回自身。
            "settings" | "footer-settings" | "rail-settings" => Motion::Spin(-60.0),
            "refresh" | "cal-holiday-refresh" => Motion::Spin(-360.0),
            "theme" | "set-appearance" => Motion::Swing(180.0),
            "pin" | "window-pin" => Motion::Swing(-18.0),
            "sidebar-toggle" | "rail-expand" | "toggle-details" => Motion::Nudge(-2.0, 0.0),
            "sync" | "nav-review" | "rail-review" | "set-sync" => Motion::Swing(12.0),
            "footer-stats" | "set-data" | "rail-stats" => Motion::Swing(-40.0),
            "previous" | "next" | "chevron-left" | "chevron-right" | "picker-next" | "cal-next" => {
                Motion::Nudge(2.0, 0.0)
            }
            "picker-prev" | "cal-prev" => Motion::Nudge(-2.0, 0.0),
            // Argus 其余会动的控件名（回收站摆动、上下箭头跟随、下载/眼睛轻浮）。
            "trash" | "delete" | "footer-trash" | "rail-trash" | "detail-delete" => {
                Motion::Swing(-14.0)
            }
            "set-notify" => Motion::Swing(18.0),
            "set-keys" => Motion::Nudge(0.0, 1.0),
            "chevron-up" => Motion::Nudge(0.0, -2.0),
            "chevron-down" => Motion::Nudge(0.0, 2.0),
            "update" | "download" => Motion::Nudge(0.0, 2.0),
            _ => Motion::Pop,
        }
    }

    pub fn duration(self) -> Duration {
        Duration::from_millis(match self {
            Motion::Spin(degrees) if degrees.abs() >= 180.0 => 620,
            Motion::Spin(_) => 420,
            Motion::Swing(_) => 460,
            Motion::Nudge(..) => 420,
            Motion::Pop => 320,
            Motion::Blink => 240,
            Motion::Enter => 260,
        })
    }

    /// 播放进度 0..1；没有播放或已结束返回 None（静止）。
    pub fn played(self, since: Option<f64>, now: f64) -> Option<f32> {
        let elapsed = now - since?;
        let t = (elapsed.max(0.0) / self.duration().as_secs_f64()) as f32;
        (t < 1.0).then_some(t)
    }

    /// 进度 `t` 处的姿态；结束后回到静止。
    pub fn pose(self, t: f32) -> Pose {
        if t >= 1.0 {
            return Pose::REST;
        }
        let t = t.max(0.0);
        match self {
            Motion::Spin(degrees) => Pose {
                turn: degrees.to_radians() * (1.0 - ease_move(t)),
                ..Pose::REST
            },
            Motion::Swing(degrees) => Pose {
                turn: degrees.to_radians() * there_and_back(t),
                ..Pose::REST
            },
            Motion::Nudge(x, y) => {
                let far = there_and_back(t);
                Pose {
                    shift: (x * far, y * far),
                    ..Pose::REST
                }
            }
            Motion::Pop => {
                let scale = 1.0 + 0.14 * there_and_back(t);
                Pose {
                    scale: (scale, scale),
                    ..Pose::REST
                }
            }
            Motion::Blink => Pose {
                scale: (1.0, 1.0 - 0.82 * (PI * t).sin()),
                ..Pose::REST
            },
            Motion::Enter => {
                // 落脚前略过尺寸一点。
                let scale = 0.6 + 0.4 * bezier(0.34, 1.56, 0.64, 1.0, t);
                Pose {
                    scale: (scale, scale),
                    alpha: ease_out((t / 0.5).min(1.0)),
                    ..Pose::REST
                }
            }
        }
    }
}

fn ease_move(t: f32) -> f32 {
    bezier(0.33, 0.0, 0.1, 1.0, t)
}

#[cfg(test)]
mod tests {
    use super::{Motion, Pose};
    use std::time::Duration;

    fn at_rest(pose: Pose) -> bool {
        (pose.scale.0 - 1.0).abs() < 1e-4
            && (pose.scale.1 - 1.0).abs() < 1e-4
            && pose.turn.abs() < 1e-4
            && pose.shift.0.abs() < 1e-4
            && pose.shift.1.abs() < 1e-4
            && pose.alpha > 0.9999
    }

    const ALL: [Motion; 8] = [
        Motion::Spin(-60.0),
        Motion::Spin(360.0),
        Motion::Swing(-18.0),
        Motion::Nudge(2.0, 0.0),
        Motion::Nudge(1.5, -1.5),
        Motion::Pop,
        Motion::Blink,
        Motion::Enter,
    ];

    #[test]
    fn a_play_runs_once_and_ends_at_rest() {
        let since = Some(100.0);
        assert_eq!(Motion::Spin(-60.0).played(None, 100.0), None);
        let t = Motion::Spin(-60.0).played(since, 100.21).expect("mid");
        assert!((t - 0.5).abs() < 1e-3, "{t}");
        // 播完后再画（切页回来/弹层重开）：静止，不重播。
        assert_eq!(Motion::Spin(-60.0).played(since, 100.42), None);
        assert_eq!(Motion::Spin(-60.0).played(since, 160.0), None);
        for motion in ALL {
            assert_eq!(motion.pose(1.0), Pose::REST, "{motion:?}");
            assert_eq!(motion.pose(1.5), Pose::REST, "{motion:?}");
            assert!(motion.duration().as_millis() <= 700, "{motion:?}");
            let last = motion.pose(0.995);
            assert!((last.scale.0 - 1.0).abs() < 0.02, "{motion:?}");
            assert!((last.scale.1 - 1.0).abs() < 0.02, "{motion:?}");
            assert!(last.turn.abs() < 0.03, "{motion:?}");
            assert!(
                last.shift.0.abs() < 0.1 && last.shift.1.abs() < 0.1,
                "{motion:?}"
            );
            assert!(last.alpha > 0.99, "{motion:?}");
        }
    }

    #[test]
    fn go_and_return_motions_start_at_rest() {
        assert!(super::there_and_back(0.0).abs() < 1e-5);
        assert!(super::there_and_back(0.2) > 0.9);
        for motion in [
            Motion::Swing(-18.0),
            Motion::Nudge(2.0, 0.0),
            Motion::Pop,
            Motion::Blink,
        ] {
            assert!(at_rest(motion.pose(0.0)), "{motion:?}");
        }
        // 位移最远正好到达目标，不越过。
        let far = (0..=100)
            .map(|step| Motion::Nudge(2.0, -1.0).pose(step as f32 / 100.0).shift)
            .fold((0f32, 0f32), |far, at| (far.0.max(at.0), far.1.min(at.1)));
        assert!(far.0 > 1.9 && far.0 <= 2.0);
        assert!(far.1 < -0.95 && far.1 >= -1.0);
    }

    #[test]
    fn spin_starts_on_a_symmetry_and_turns_one_way() {
        let start = Motion::Spin(-60.0).pose(0.0).turn;
        assert!((start + std::f32::consts::FRAC_PI_3).abs() < 1e-4);
        let mut last = start;
        for step in 1..=100 {
            let turn = Motion::Spin(-60.0).pose(step as f32 / 100.0).turn;
            assert!(turn >= last - 1e-4);
            last = turn;
        }
        assert!(Motion::Spin(360.0).pose(0.0).turn > 6.2);
    }

    #[test]
    fn matrix_composes_scale_rotate_and_shift() {
        // 2 倍缩放不转动：对角矩阵；90° 旋转交换轴。
        let scaled = Pose {
            scale: (2.0, 2.0),
            ..Pose::REST
        };
        assert_eq!(scaled.matrix(), [2.0, 0.0, 0.0, 2.0, 0.0, 0.0]);
        let turned = Pose {
            turn: std::f32::consts::FRAC_PI_2,
            ..Pose::REST
        };
        let m = turned.matrix();
        assert!(m[0].abs() < 1e-6 && (m[1] - 1.0).abs() < 1e-6);
        assert!((m[2] + 1.0).abs() < 1e-6 && m[3].abs() < 1e-6);
        let shifted = Pose {
            shift: (2.0, -1.0),
            ..Pose::REST
        };
        assert_eq!(shifted.matrix(), [1.0, 0.0, 0.0, 1.0, 2.0, -1.0]);
    }

    #[test]
    fn icons_get_the_motion_their_shape_asks_for() {
        assert_eq!(Motion::of("settings"), Motion::Spin(-60.0));
        assert_eq!(Motion::of("refresh"), Motion::Spin(-360.0));
        assert_eq!(Motion::of("theme"), Motion::Swing(180.0));
        assert_eq!(Motion::of("window-pin"), Motion::Swing(-18.0));
        assert_eq!(Motion::of("previous"), Motion::Nudge(2.0, 0.0));
        // 侧栏/页脚/设置分区轨控件名与主工具栏同表（Argus 全控件图标动效）。
        assert_eq!(Motion::of("footer-settings"), Motion::Spin(-60.0));
        assert_eq!(Motion::of("footer-trash"), Motion::Swing(-14.0));
        assert_eq!(Motion::of("set-appearance"), Motion::Swing(180.0));
        assert_eq!(Motion::of("set-keys"), Motion::Nudge(0.0, 1.0));
        // 内容区小图标钮 / 视图段 / 侧栏 rail / 详情动作键（R41）。
        assert_eq!(Motion::of("view-list"), Motion::Pop);
        assert_eq!(Motion::of("rail-settings"), Motion::Spin(-60.0));
        assert_eq!(Motion::of("rail-trash"), Motion::Swing(-14.0));
        assert_eq!(Motion::of("rail-stats"), Motion::Swing(-40.0));
        assert_eq!(Motion::of("cal-holiday-refresh"), Motion::Spin(-360.0));
        assert_eq!(Motion::of("cal-prev"), Motion::Nudge(-2.0, 0.0));
        assert_eq!(Motion::of("cal-next"), Motion::Nudge(2.0, 0.0));
        assert_eq!(Motion::of("detail-delete"), Motion::Swing(-14.0));
        assert_eq!(Motion::of("detail-myday"), Motion::Swing(18.0));
        assert_eq!(Motion::of("backup-del-a.orbak"), Motion::Swing(-14.0));
        assert_eq!(Motion::of("template-del-7"), Motion::Swing(-14.0));
        assert_eq!(Motion::of("comment-del-9"), Motion::Swing(-14.0));
        assert_eq!(Motion::of("table-myday-3"), Motion::Swing(18.0));
        assert_eq!(Motion::of("no-such-icon"), Motion::Pop);
        let coming = Motion::Enter.pose(0.0);
        assert!(coming.scale.0 < 0.7 && coming.alpha < 0.1);
        assert_eq!(Duration::from_millis(240), Motion::Blink.duration());
    }
}
