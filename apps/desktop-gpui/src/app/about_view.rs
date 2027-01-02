//! 关于页：应用信息 / 更新日志 / 开源许可 / 开源组件。
//!
//! 拆自 `app.rs`（R5）：只搬运渲染，版本与日志数据来自 orbit-core。
//! 布局对照 Arke `settings_panel/about.rs`：208px 左导航（无标题、32px 行高、
//! 10% 墨色选中底）+ 居中内容列（max-w 1000、24 边距、H1 24px 置顶）；
//! 应用信息页为左图右文的品牌头块 + 卡外分组标题 + 设置页同源行原语。

use super::*;

/// 关于页左导航宽度（Arke `nav_w = width_for_text(208)`）。
const ABOUT_NAV_WIDTH: f32 = 208.0;
/// 关于页内容列最大宽度（Arke `page_max_w = 1000`）。
const ABOUT_CONTENT_MAX_WIDTH: f32 = 1000.0;

impl OrbitApp {
    pub(super) fn about_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        // 左导航：Arke `nav_category` 同款 32px 行 / 14px 字号 / 10% 墨色选中底。
        let mut nav_items: Vec<AnyElement> = Vec::new();
        for tab in AboutTab::ALL {
            let selected = self.about_tab == tab;
            let active_bg = crate::ui::settings::nav_selection(&p);
            let hover_bg = if selected { active_bg } else { p.hover };
            let mut row = div()
                .id(("about-tab", tab as usize))
                .role(Role::Button)
                .aria_label(tab.label())
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .h(px(32.))
                .px(px(SPACE_LG))
                .rounded(px(crate::theme::radius_control()))
                .text_size(crate::theme::font(FONT_SM))
                .cursor_pointer()
                .hover(move |style| style.bg(hover_bg).text_color(p.ink))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.about_tab = tab;
                    cx.notify();
                }))
                .child(widgets::icon(
                    tab.icon(),
                    ICON_MD,
                    if selected { p.ink } else { p.faint },
                ))
                .child(tab.label());
            row = if selected {
                row.bg(active_bg)
                    .text_color(p.ink)
                    .font_weight(FontWeight::MEDIUM)
            } else {
                row.text_color(p.muted)
            };
            nav_items.push(widgets::keyboard_focus(row, p.accent).into_any_element());
        }
        let nav = div()
            .w(px(ABOUT_NAV_WIDTH))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(SPACE_XXS))
            .p(px(SPACE_MD))
            .border_r_1()
            .border_color(p.stroke)
            .children(nav_items);

        let content: AnyElement = match self.about_tab {
            AboutTab::Info => self.about_info(&p, cx),
            AboutTab::Changelog => self.about_changelog(&p, cx),
            AboutTab::Licenses => Self::about_licenses(&p),
            AboutTab::Components => self.about_components(&p, cx),
        };
        // R76：标签切换轻过渡（160ms 淡入 + 4px 上移，与设置分区/详情换任务同档
        // `switch_reveal`；动画 id 带标签序号，切档即重播；减弱动效直接落位）。
        let content = if crate::theme::reduced_motion() {
            content
        } else {
            div()
                .relative()
                .w_full()
                .child(content)
                .with_animation(
                    ElementId::Name(format!("about-tab-switch-{}", self.about_tab as usize).into()),
                    Animation::new(std::time::Duration::from_millis(motion::SWITCH_MS)),
                    |panel, progress| {
                        let (opacity, offset) = motion::switch_reveal(progress);
                        panel.opacity(opacity).top(px(offset))
                    },
                )
                .into_any_element()
        };

        // 内容区：居中列 max-w 1000，H1 24px 置顶（与设置页同一排版语言）。
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .child(nav)
            .child(
                crate::ui::scrollbar::scrolled(
                    &self.about_scroll,
                    crate::ui::smooth_scroll::glide_key("about"),
                    p.dark,
                    cx.entity().entity_id(),
                    "about-scrollbar",
                    div()
                        .id("about-scroll")
                        .flex()
                        .flex_col()
                        .w_full()
                        .h_full()
                        .track_scroll(&self.about_scroll)
                        .overflow_y_scroll()
                        .items_center()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .w_full()
                                .max_w(px(ABOUT_CONTENT_MAX_WIDTH))
                                .px(px(SPACE_XXXL))
                                .pt(px(SPACE_XXXL))
                                .pb(px(SPACE_XXXL))
                                .gap(px(SPACE_MD))
                                .child(
                                    div()
                                        .w_full()
                                        .pb(px(SPACE_MD))
                                        .text_size(crate::theme::font(FONT_TITLE))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.ink)
                                        .child(self.about_tab.label()),
                                )
                                .child(content),
                        ),
                )
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .min_w_0(),
            )
            .into_any_element()
    }

    /// 关于 → 应用信息：Arke 式品牌头块（图标左、文字右）+ 信息行 + 产品能力。
    pub(super) fn about_info(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        // 用已在内存的加密状态，避免每帧对主密码文件做一次磁盘 stat。
        let encrypted = self.encrypted;
        let db_mode = if encrypted {
            "加密（SQLCipher）"
        } else {
            "明文（SQLite）"
        };
        let header = div()
            .flex()
            .items_center()
            .gap(px(SPACE_XL))
            .pt(px(SPACE_XS))
            .pb(px(SPACE_MD))
            .px(px(SPACE_XS))
            .child(img(APP_ICON).size(px(64.)).flex_none())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_XXS))
                    .child(
                        div()
                            .font_family(theme::fonts::display())
                            .text_size(crate::theme::font(FONT_XL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child("循迹"),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(13.))
                            .text_color(p.muted)
                            .child("桌面优先 · 本地优先 · 端到端加密"),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(13.))
                            .text_color(p.muted)
                            .child(format!(
                                "版本 v{VERSION} · {}",
                                crate::about_data::ENGINE_LABEL
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .gap_x(px(SPACE_LG))
                            .pt(px(SPACE_XS))
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child("MIT License · © 2026 Orbit Authors")
                            .child(widgets::keyboard_focus(
                                div()
                                    .id("about-source-link")
                                    .role(Role::Button)
                                    .aria_label("源码仓库")
                                    .cursor_pointer()
                                    .text_color(p.accent)
                                    .hover(|style| style.text_color(p.accent_ink))
                                    .child("源码仓库")
                                    .on_click(cx.listener(|_this, _: &ClickEvent, _window, cx| {
                                        cx.open_url("https://github.com/mecoren/orbit");
                                    })),
                                p.accent,
                            ))
                            .child(widgets::keyboard_focus(
                                div()
                                    .id("about-licenses-link")
                                    .role(Role::Button)
                                    .aria_label("开源许可")
                                    .cursor_pointer()
                                    .text_color(p.accent)
                                    .hover(|style| style.text_color(p.accent_ink))
                                    .child("开源许可")
                                    .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                                        this.about_tab = AboutTab::Licenses;
                                        cx.notify();
                                    })),
                                p.accent,
                            )),
                    ),
            );

        let rows = [
            (
                "应用名称",
                "循迹（Orbit）".to_string(),
                "icons/info.svg",
                "应用展示名称",
            ),
            (
                "版本号",
                format!("v{VERSION}"),
                "icons/info.svg",
                "当前构建版本",
            ),
            (
                "数据库模式",
                db_mode.to_string(),
                "icons/database.svg",
                "本机数据加密状态",
            ),
            (
                "技术栈",
                crate::about_data::TECH_STACK_LABEL.to_string(),
                "icons/layers.svg",
                "核心与界面运行时",
            ),
            (
                "界面框架",
                "GPUI Kit 组件 + 自绘原语".to_string(),
                "icons/layout.svg",
                "桌面壳渲染层",
            ),
            (
                "数据策略",
                "全部本地存储 · 无账号 · 无遥测".to_string(),
                "icons/shield.svg",
                "数据留在本机，不上报任何遥测",
            ),
        ];
        let last = rows.len().saturating_sub(1);
        let mut info = widgets::card(p).w_full();
        for (index, (label, value, icon, desc)) in rows.into_iter().enumerate() {
            info = info.child(
                crate::ui::settings::row_frame(p, index == last)
                    .child(
                        div()
                            .w(px(20.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(widgets::icon(icon, ICON_MD, p.muted)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(SPACE_XXS))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_SM))
                                    .text_color(p.ink)
                                    .child(label),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(desc),
                            ),
                    )
                    .child(
                        div()
                            .flex_shrink_0()
                            .max_w(px(420.))
                            .truncate()
                            .text_size(crate::theme::font(FONT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.ink)
                            .child(value),
                    ),
            );
        }

        let features = [
            (
                icons::LIST,
                "本地优先",
                "待办数据存在本机 SQLCipher 数据库里，不注册账号。",
            ),
            (
                icons::CALENDAR_CLOCK,
                "日期与重复",
                "快速添加支持「明天下午 3 点」「每天」「每周一」等口语。",
            ),
            (
                icons::TAG,
                "项目与标签",
                "按项目清单组织任务，星标进入收藏，回收站保留删除记录。",
            ),
            (
                "icons/cloud.svg",
                "云同步与备份",
                "WebDAV / S3 / 阿里云 OSS 加密同步，本地全量备份与恢复。",
            ),
        ];
        let last_feature = features.len().saturating_sub(1);
        let mut feature_card = widgets::card(p).w_full();
        for (index, (icon, title, desc)) in features.into_iter().enumerate() {
            feature_card = feature_card.child(
                crate::ui::settings::row_frame(p, index == last_feature)
                    .child(
                        div()
                            .w(px(20.))
                            .flex_shrink_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(widgets::icon(icon, ICON_MD, p.accent)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(SPACE_XXS))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_SM))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(p.ink)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
                                    .text_color(p.muted)
                                    .child(desc),
                            ),
                    ),
            );
        }

        let update_card = self.about_update_card(p, cx);

        div()
            .flex()
            .flex_col()
            .w_full()
            .gap(px(SPACE_MD))
            .child(header)
            .child(info)
            .child(crate::ui::settings::group_box(
                p,
                "更新与运行时",
                "",
                update_card,
            ))
            .child(crate::ui::settings::group_box(
                p,
                "产品能力",
                "",
                feature_card,
            ))
            .into_any_element()
    }

    /// 关于 → 应用信息：运行时（立即重启）与检查更新（手动检查/下载安装/复制链接）。
    fn about_update_card(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let label_block = |title: &'static str, desc: &'static str| {
            div()
                .w(px(crate::ui::settings::LABEL_WIDTH))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap(px(SPACE_XXS))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_SM))
                        .text_color(p.ink)
                        .child(title),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(desc),
                )
        };

        let runtime_row = crate::ui::settings::row_frame(p, false)
            .child(
                div()
                    .w(px(20.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(widgets::icon("icons/layers.svg", ICON_MD, p.muted)),
            )
            .child(label_block("运行时", "GPUI + GPUI Kit + orbit-core"))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .justify_end()
                    .child(
                        widgets::button(p, "about-restart", "立即重启", ButtonKind::Secondary)
                            .on_click(cx.listener(|_this, _: &ClickEvent, _window, cx| {
                                crate::updater::relaunch_app();
                                cx.quit();
                            })),
                    ),
            );

        // 检查更新：在途走转圈 + 文案；终态才用静态着色文案（不自动轮询、不上报）。
        let status = if self.update_downloading || self.update_checking {
            None
        } else {
            match &self.update_check {
                None => None,
                Some(Ok(None)) => Some(("已是最新版本", p.ok)),
                Some(Ok(Some(_))) => Some(("", p.accent)),
                Some(Err(_)) => Some(("检查失败（可稍后重试）", p.danger)),
            }
        };
        let latest_newer = matches!(&self.update_check, Some(Ok(Some(_))));
        let mut controls = div()
            .flex()
            .flex_1()
            .min_w_0()
            .flex_wrap()
            .items_center()
            .justify_end()
            .gap(px(SPACE_MD));

        if self.update_downloading {
            controls = controls.child(
                crate::ui::spinner::spinner_text(p, "正在下载更新…")
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.accent),
            );
        } else if self.update_checking {
            controls = controls.child(
                crate::ui::spinner::spinner_text(p, "正在检查…")
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted),
            );
        }
        if let Some((text, color)) = status
            && !text.is_empty()
        {
            controls = controls.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(color)
                    .truncate()
                    .child(SharedString::from(text)),
            );
        }
        if let Some(checked_at) = self.update_checked_at {
            controls = controls.child(
                div()
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.faint)
                    .child(format!(
                        "上次检查 {}",
                        crate::views::settings::format_time_ms(checked_at)
                    )),
            );
        }
        if matches!(self.update_check, Some(Err(_))) {
            // 检查失败兜底：复制 Release 页链接，让用户改走浏览器下载。
            controls = controls.child(
                widgets::button(
                    p,
                    "about-update-copy-link",
                    "复制下载链接",
                    ButtonKind::Ghost,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| {
                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                        "https://github.com/mecoren/orbit/releases/latest".to_string(),
                    ));
                    this.update_message = Some("已复制 Release 下载链接".into());
                    cx.notify();
                })),
            );
        }
        if latest_newer && let Some(Ok(Some(info))) = &self.update_check {
            controls = controls.child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.accent)
                    .truncate()
                    .child(SharedString::from(format!(
                        "发现新版本 v{}",
                        info.version.trim_start_matches('v')
                    ))),
            );
            controls = controls.child(
                widgets::button_with_icon(
                    p,
                    "about-install-update",
                    if self.update_downloading {
                        "下载中"
                    } else {
                        "下载并安装"
                    },
                    "icons/download.svg",
                    ButtonKind::Primary,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.install_update(cx))),
            );
        }
        controls = controls.child(
            widgets::button_with_icon(
                p,
                "about-check-update",
                if self.update_checking {
                    "检查中"
                } else {
                    "检查更新"
                },
                icons::REFRESH,
                ButtonKind::Ghost,
            )
            .on_click(cx.listener(|this, _: &ClickEvent, _window, cx| this.start_update_check(cx))),
        );

        let update_row = crate::ui::settings::row_frame(p, self.update_message.is_none())
            .child(
                div()
                    .w(px(20.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(widgets::icon(icons::REFRESH, ICON_MD, p.muted)),
            )
            .child(label_block("检查更新", "手动检查应用更新（不自动轮询）"))
            .child(controls);

        let mut card = widgets::card(p)
            .w_full()
            .child(runtime_row)
            .child(update_row);
        if let Some(message) = &self.update_message {
            card = card.child(crate::ui::settings::message_line(p, message));
        }
        card.into_any_element()
    }

    /// 启动一次「检查更新」：只在用户点击时发请求，不轮询、不上报。
    /// 与「下载并安装」共用 `updater::check_available`（`latest-gpui.json`）。
    fn start_update_check(&mut self, cx: &mut Context<Self>) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.update_message = None;
        cx.notify();
        // 不 spawn 到 core runtime：`check_available` 是纯网络调用，
        // 直接用 GPUI 的 executor 更省一次跨 runtime 调度。
        cx.spawn(async move |this, cx| {
            let result = crate::updater::check_available().await;
            this.update(cx, |this, cx| {
                this.update_checking = false;
                this.update_check = Some(result);
                this.update_checked_at = Some(chrono::Local::now().timestamp_millis());
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// 下载并安装更新：拉清单 → 下载 → 验签 → 启动 NSIS `/UPDATE` → 退出进程。
    fn install_update(&mut self, cx: &mut Context<Self>) {
        if self.update_downloading {
            return;
        }
        self.update_downloading = true;
        self.update_message = Some("正在下载更新包…".into());
        cx.notify();
        let handle = self.service.handle();
        cx.spawn(async move |this, cx| {
            let result = handle
                .spawn(async move {
                    let Some(update) = crate::updater::check_available().await? else {
                        return Err("当前已是最新版本".to_string());
                    };
                    let bytes = crate::updater::download_and_verify(&update).await?;
                    Ok::<(Vec<u8>, String), String>((bytes, update.version))
                })
                .await
                .unwrap_or_else(|error| Err(format!("更新任务失败：{error}")));
            this.update(cx, |this, cx| match result {
                Ok((bytes, version)) => {
                    this.update_message =
                        Some(format!("下载完成（v{version}），正在启动安装程序…"));
                    cx.notify();
                    // 直接把安装器拉起结果回传 UI：启动失败（临时目录不可写、
                    // NSIS 被策略拦截等）不再只进日志。成功拉起后本进程退出，
                    // 安装器 /UPDATE 等待旧进程退出并覆盖安装、再重启新版本。
                    match crate::updater::install_and_exit(&bytes, &version) {
                        Ok(()) => std::process::exit(0),
                        Err(error) => {
                            this.update_downloading = false;
                            this.update_message = Some(format!("更新安装失败：{error}"));
                            cx.notify();
                        }
                    }
                }
                Err(error) => {
                    this.update_downloading = false;
                    this.update_message = Some(format!("更新失败：{error}"));
                    cx.notify();
                }
            })
            .ok();
        })
        .detach();
    }

    /// 关于 → 更新日志：参考 Arke「新功能」页——当前版本头 + 版本折叠行，
    /// 默认只展开最新版本，点版本行可展开/收起（可多开）。
    pub(super) fn about_changelog(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        // core 的版本表是编译期常量：进程内缓存一份，滚动时不再逐帧深拷贝。
        static VERSIONS: std::sync::OnceLock<Vec<orbit_core::models::changelog::ChangelogVersion>> =
            std::sync::OnceLock::new();
        let versions = VERSIONS.get_or_init(orbit_core::models::changelog::all);
        let brand = div()
            .flex()
            .items_center()
            .gap(px(SPACE_LG))
            .pb(px(SPACE_XS))
            .child(img(APP_ICON).size(px(40.)).flex_none())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex_col()
                    .gap(px(SPACE_XXS))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_SM))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(p.ink)
                            .child(format!("当前版本 v{VERSION}")),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_XS))
                            .text_color(p.muted)
                            .child(format!(
                                "共 {} 个版本 · 点击版本行展开或收起",
                                versions.len()
                            )),
                    ),
            );
        let mut list = div()
            .flex()
            .flex_col()
            .gap(px(SPACE_MD))
            .w_full()
            .child(brand);
        for (index, version) in versions.iter().enumerate() {
            let open = self.about_changelog_open.contains(&index);
            let hover_bg = p.hover;
            let counts = if index == 0 {
                changelog_counts(version)
            } else {
                String::new()
            };
            let mut row = div()
                .id(("about-changelog-row", index))
                .role(Role::Button)
                .aria_label(format!(
                    "v{} 更新日志（{}），点击{}",
                    version.version,
                    version.date,
                    if open { "收起" } else { "展开" }
                ))
                .flex()
                .items_center()
                .gap(px(SPACE_MD))
                .min_h(px(44.))
                .px(px(SPACE_XL))
                .py(px(SPACE_MD))
                .cursor_pointer()
                .hover(move |style| style.bg(hover_bg))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    if !this.about_changelog_open.remove(&index) {
                        this.about_changelog_open.insert(index);
                    }
                    cx.notify();
                }))
                .child(widgets::icon(
                    if open {
                        icons::CHEVRON_DOWN
                    } else {
                        icons::CHEVRON_RIGHT
                    },
                    ICON_SM,
                    p.muted,
                ))
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_MD))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.ink)
                        .child(format!("v{}", version.version)),
                )
                .child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(version.date.clone()),
                );
            if !counts.is_empty() {
                row = row.child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(counts),
                );
            }
            let mut card = widgets::card(p)
                .w_full()
                .child(widgets::keyboard_focus(row, p.accent));
            if open {
                let mut body = div()
                    .flex()
                    .flex_col()
                    .gap(px(SPACE_SM))
                    .px(px(SPACE_XL))
                    .pb(px(SPACE_XL));
                if !version.summary.trim().is_empty() {
                    body = body.child(
                        div()
                            .text_size(crate::theme::font(13.))
                            .text_color(p.muted)
                            .child(version.summary.clone()),
                    );
                }
                for change in &version.changes {
                    let (label, color) = match change.category {
                        orbit_core::models::changelog::ChangelogCategory::Feature => {
                            ("新增", p.accent)
                        }
                        orbit_core::models::changelog::ChangelogCategory::Fix => ("修复", p.danger),
                        orbit_core::models::changelog::ChangelogCategory::Refactor => {
                            ("优化", p.muted)
                        }
                        orbit_core::models::changelog::ChangelogCategory::Chore => {
                            ("其他", p.faint)
                        }
                    };
                    body = body.child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(SPACE_MD))
                            .py(px(SPACE_XXS))
                            .child(widgets::pill(label, color.opacity(0.12), color))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_size(crate::theme::font(13.))
                                    .text_color(p.ink)
                                    .child(change.description.clone()),
                            ),
                    );
                }
                card = card.child(body);
            }
            list = list.child(card);
        }
        list.into_any_element()
    }

    /// 关于 → 开源许可：GPUI 壳实际依赖的许可清单。
    pub(super) fn about_licenses(p: &Palette) -> AnyElement {
        let mut card = widgets::card(p).w_full();
        let last = crate::about_data::LICENSES.len().saturating_sub(1);
        for (index, row) in crate::about_data::LICENSES.iter().enumerate() {
            let mut item = div()
                .flex()
                .items_center()
                .gap(px(SPACE_LG))
                .min_h(px(64.))
                .px(px(SPACE_XL))
                .py(px(SPACE_LG))
                .hover(|style| style.bg(p.hover))
                .cursor_pointer()
                .id(("license", index))
                .role(Role::Button)
                .aria_label(format!("{} 开源许可，打开项目主页", row.name))
                .on_click(move |_event, _window, cx: &mut App| cx.open_url(row.homepage))
                .child(
                    div()
                        .flex()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(SPACE_XXS))
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_SM))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.ink)
                                .child(row.name),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.accent)
                                .child(row.homepage.trim_start_matches("https://").to_string()),
                        ),
                )
                .child(widgets::pill(row.license, p.hover_strong, p.muted));
            if index != last {
                item = item.border_b_1().border_color(p.stroke);
            }
            card = card.child(widgets::keyboard_focus(item, p.accent));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(SPACE_SM))
            .w_full()
            .child(
                div()
                    .text_size(crate::theme::font(13.))
                    .text_color(p.muted)
                    .child(
                        "循迹基于以下开源项目构建，感谢原作者们的贡献。单击条目可打开项目主页。",
                    ),
            )
            .child(card)
            .into_any_element()
    }

    /// 关于 → 开源组件：GPUI 壳的 Rust 直接依赖（版本 / 许可 / 用途），
    /// 带名称/用途筛选与名称排序（Tauri 组件页同能力）。
    pub(super) fn about_components(&self, p: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let query = self.components_filter.read(cx).value().to_lowercase();
        let mut rows: Vec<&crate::about_data::ComponentRow> = crate::about_data::COMPONENTS
            .iter()
            .filter(|row| {
                query.is_empty()
                    || row.name.to_lowercase().contains(&query)
                    || row.description.to_lowercase().contains(&query)
                    || row.license.to_lowercase().contains(&query)
            })
            .collect();
        rows.sort_by(|a, b| {
            if self.components_sort_desc {
                b.name.cmp(a.name)
            } else {
                a.name.cmp(b.name)
            }
        });
        let mut card = widgets::card(p).w_full();
        let last = rows.len().saturating_sub(1);
        for (index, row) in rows.iter().enumerate() {
            // F23：行可展开详情（主页 + 打开/复制链接）；筛选/排序后按名称记录展开态。
            let expanded = self.components_expanded == Some(row.name);
            let homepage = crate::about_data::component_homepage(row.name);
            let name = row.name;
            let mut block = div().flex().flex_col();
            let item = div()
                .id(("component-row", index))
                .role(Role::Button)
                .aria_label(format!(
                    "{} {}，许可 {}，点击{}",
                    row.name,
                    row.version,
                    row.license,
                    if expanded { "收起" } else { "展开详情" }
                ))
                .flex()
                .items_start()
                .gap(px(SPACE_XL))
                .min_h(px(64.))
                .px(px(SPACE_XL))
                .py(px(SPACE_LG))
                .cursor_pointer()
                .hover(move |style| style.bg(p.hover))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.components_expanded = if this.components_expanded == Some(name) {
                        None
                    } else {
                        Some(name)
                    };
                    cx.notify();
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(SPACE_XXS))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(SPACE_MD))
                                .child(
                                    div()
                                        .text_size(crate::theme::font(FONT_SM))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.ink)
                                        .child(row.name),
                                )
                                .child(widgets::pill(row.version, p.hover_strong, p.muted)),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(row.description),
                        ),
                )
                .child(widgets::pill(row.license, p.hover_strong, p.muted))
                .child(widgets::glyph(
                    if expanded {
                        icons::CHEVRON_DOWN
                    } else {
                        icons::CHEVRON_RIGHT
                    },
                    14.,
                ));
            block = block.child(widgets::keyboard_focus(item, p.accent));
            if expanded {
                let mut detail = div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(40.))
                    .pb(px(SPACE_LG))
                    .text_size(crate::theme::font(FONT_TINY))
                    .text_color(p.muted)
                    .child("主页");
                match homepage {
                    Some(url) => {
                        let url_for_open = url;
                        let url_for_copy = url;
                        detail = detail
                            .child(div().flex_1().min_w_0().truncate().child(url))
                            .child(
                                widgets::button(
                                    p,
                                    ("component-open", index),
                                    "打开主页",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    move |_this, _: &ClickEvent, _window, _cx| {
                                        open_url_with_shell(url_for_open);
                                    },
                                )),
                            )
                            .child(
                                widgets::button(
                                    p,
                                    ("component-copy", index),
                                    "复制链接",
                                    ButtonKind::Ghost,
                                )
                                .on_click(cx.listener(
                                    move |_this, _: &ClickEvent, _window, cx| {
                                        cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                            url_for_copy.to_string(),
                                        ));
                                    },
                                )),
                            );
                    }
                    None => {
                        detail = detail.child(div().flex_1().child("未收录主页"));
                    }
                }
                block = block.child(detail);
            }
            if index != last {
                block = block.border_b_1().border_color(p.stroke);
            }
            card = card.child(block);
        }
        if rows.is_empty() {
            card = card.child(
                div()
                    .py(px(SPACE_XXXL))
                    .flex()
                    .justify_center()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("没有匹配的组件"),
            );
        }
        div()
            .flex()
            .flex_col()
            .gap(px(SPACE_SM))
            .w_full()
            .child(
                div()
                    .text_size(crate::theme::font(13.))
                    .text_color(p.muted)
                    .child(format!(
                        "桌面壳共 {} 个 Rust 直接依赖，点击条目展开主页。",
                        crate::about_data::COMPONENTS.len()
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .child(
                        div()
                            .w(px(260.))
                            .h(px(32.))
                            .rounded(px(crate::theme::radius_control()))
                            .border_1()
                            .border_color(p.stroke)
                            .bg(p.control)
                            .px(px(SPACE_SM))
                            .child(
                                crate::ui::field::input(&self.components_filter)
                                    .appearance(false)
                                    .bordered(false),
                            ),
                    )
                    .child(
                        widgets::button(
                            p,
                            "components-sort",
                            if self.components_sort_desc {
                                "名称 Z→A"
                            } else {
                                "名称 A→Z"
                            },
                            ButtonKind::Secondary,
                        )
                        .on_click(cx.listener(
                            |this, _: &ClickEvent, _window, cx| {
                                this.components_sort_desc = !this.components_sort_desc;
                                cx.notify();
                            },
                        )),
                    ),
            )
            .child(card)
            .into_any_element()
    }
}

/// 更新日志分类计数（Arke 版本行口径）：「新增 N · 修复 N · 优化 N · 其他 N」。
fn changelog_counts(version: &orbit_core::models::changelog::ChangelogVersion) -> String {
    use orbit_core::models::changelog::ChangelogCategory as C;
    let mut counts = [0usize; 4];
    for change in &version.changes {
        let slot = match change.category {
            C::Feature => 0,
            C::Fix => 1,
            C::Refactor => 2,
            C::Chore => 3,
        };
        counts[slot] += 1;
    }
    const LABELS: [&str; 4] = ["新增", "修复", "优化", "其他"];
    counts
        .iter()
        .zip(LABELS)
        .filter(|(n, _)| **n > 0)
        .map(|(n, label)| format!("{label} {n}"))
        .collect::<Vec<_>>()
        .join(" · ")
}
