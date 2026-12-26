//! 关于页：信息 / 更新日志 / 开源许可 / 开源组件。
//!
//! 拆自 `app.rs`（R5）：只搬运渲染，版本与日志数据来自 orbit-core。

use super::*;

impl OrbitApp {
    pub(super) fn about_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current(cx);
        let mut nav = div()
            .w(px(theme::NAV_WIDTH))
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(px(8.))
            .border_r_1()
            .border_color(p.stroke)
            .child(
                div()
                    .px(px(8.))
                    .pt(px(8.))
                    .pb(px(12.))
                    .text_size(crate::theme::font(FONT_XXL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("关于"),
            );
        for tab in AboutTab::ALL {
            let selected = self.about_tab == tab;
            let mut row = div()
                .id(("about-tab", tab as usize))
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(32.))
                .px(px(8.))
                .rounded(px(crate::theme::radius_menu()))
                .text_size(crate::theme::font(FONT_XS))
                .cursor_pointer()
                .hover(|style| style.bg(p.hover))
                .on_click(cx.listener(move |this, _: &ClickEvent, _window, cx| {
                    this.about_tab = tab;
                    cx.notify();
                }))
                .child(widgets::icon(
                    tab.icon(),
                    ICON_SM,
                    if selected { p.accent } else { p.muted },
                ))
                .child(tab.label());
            row = if selected {
                row.bg(p.accent_soft()).text_color(p.accent)
            } else {
                row.text_color(p.ink)
            };
            nav = nav.child(row);
        }

        let content: AnyElement = match self.about_tab {
            AboutTab::Info => self.about_info(&p),
            AboutTab::Changelog => Self::about_changelog(&p),
            AboutTab::Licenses => Self::about_licenses(&p),
            AboutTab::Components => self.about_components(&p, cx),
        };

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
                        .px(px(24.))
                        .py(px(24.))
                        .child(content),
                )
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .min_w_0(),
            )
            .into_any_element()
    }
    /// 关于 → 应用信息：品牌块 + 信息行 + 产品能力。
    pub(super) fn about_info(&self, p: &Palette) -> AnyElement {
        // 用已在内存的加密状态，避免每帧对主密码文件做一次磁盘 stat。
        let encrypted = self.encrypted;
        let rows = [
            ("应用名称", "循迹（Orbit）".to_string()),
            ("版本号", format!("v{VERSION}")),
            (
                "数据库模式",
                if encrypted {
                    "加密（SQLCipher）".to_string()
                } else {
                    "明文（SQLite）".to_string()
                },
            ),
            ("技术栈", crate::about_data::TECH_STACK_LABEL.to_string()),
            ("界面框架", "GPUI Kit 组件 + 自绘原语".to_string()),
        ];
        let last = rows.len() - 1;
        let mut info = widgets::card(p).w_full().max_w(px(640.));
        for (index, (label, value)) in rows.into_iter().enumerate() {
            let mut row = div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.))
                .h(px(44.))
                .px(px(16.))
                .text_size(crate::theme::font(FONT_XS));
            if index != last {
                row = row.border_b_1().border_color(p.stroke);
            }
            info = info.child(
                row.child(div().text_color(p.muted).child(label)).child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(p.ink)
                        .child(value),
                ),
            );
        }

        let mut features: Vec<AnyElement> = Vec::new();
        for (icon, title, desc) in [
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
        ] {
            features.push(
                div()
                    .flex()
                    .items_start()
                    .gap(px(10.))
                    .py(px(8.))
                    .child(widgets::icon(icon, 16., p.accent))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(crate::theme::font(FONT_XS))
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
                    )
                    .into_any_element(),
            );
        }

        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .w_full()
            .child(img(APP_ICON).size(px(80.)))
            .child(
                div()
                    .font_family(theme::fonts::display())
                    .text_size(crate::theme::font(p.page_title_size()))
                    .font_weight(p.page_title_weight())
                    .text_color(p.ink)
                    .child("循迹"),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child("桌面优先 · 本地优先 · 端到端加密"),
            )
            .child(widgets::pill(
                format!("v{VERSION}"),
                p.accent.opacity(0.12),
                p.accent,
            ))
            .child(
                div()
                    .mt(px(16.))
                    .w_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(12.))
                    .child(info)
                    .child(
                        widgets::card(p)
                            .w_full()
                            .max_w(px(640.))
                            .p(px(16.))
                            .flex()
                            .flex_col()
                            .children(features),
                    ),
            )
            .into_any_element()
    }
    /// 关于 → 更新日志：core `models::changelog` 全量（与桌面/移动同源）。
    pub(super) fn about_changelog(p: &Palette) -> AnyElement {
        // core 的版本表是编译期常量：进程内缓存一份，滚动时不再逐帧深拷贝。
        static VERSIONS: std::sync::OnceLock<Vec<orbit_core::models::changelog::ChangelogVersion>> =
            std::sync::OnceLock::new();
        let versions = VERSIONS.get_or_init(orbit_core::models::changelog::all);
        let mut list = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .w_full()
            .max_w(px(760.));
        for version in versions.iter() {
            let mut card = widgets::card(p)
                .w_full()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(6.));
            card = card.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_LG))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(p.ink)
                            .child(format!("v{}", version.version)),
                    )
                    .child(
                        div()
                            .text_size(crate::theme::font(FONT_TINY))
                            .text_color(p.faint)
                            .child(version.date.clone()),
                    ),
            );
            if !version.summary.is_empty() {
                card = card.child(
                    div()
                        .text_size(crate::theme::font(FONT_XS))
                        .text_color(p.muted)
                        .child(version.summary.clone()),
                );
            }
            for change in &version.changes {
                let (label, color) = match change.category {
                    orbit_core::models::changelog::ChangelogCategory::Feature => ("新增", p.accent),
                    orbit_core::models::changelog::ChangelogCategory::Fix => ("修复", p.danger),
                    orbit_core::models::changelog::ChangelogCategory::Refactor => ("优化", p.muted),
                    orbit_core::models::changelog::ChangelogCategory::Chore => ("其他", p.faint),
                };
                card = card.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(8.))
                        .py(px(2.))
                        .child(widgets::pill(label, color.opacity(0.12), color))
                        .child(
                            div()
                                .flex_1()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.ink)
                                .child(change.description.clone()),
                        ),
                );
            }
            list = list.child(card);
        }
        list.into_any_element()
    }
    /// 关于 → 开源许可：GPUI 壳实际依赖的许可清单。
    pub(super) fn about_licenses(p: &Palette) -> AnyElement {
        let mut card = widgets::card(p).w_full().max_w(px(760.));
        let last = crate::about_data::LICENSES.len().saturating_sub(1);
        for (index, row) in crate::about_data::LICENSES.iter().enumerate() {
            let mut item = div()
                .flex()
                .items_center()
                .gap(px(12.))
                .h(px(48.))
                .px(px(16.))
                .hover(|style| style.bg(p.hover))
                .cursor_pointer()
                .id(("license", index))
                .on_click(move |_event, _window, cx: &mut App| cx.open_url(row.homepage))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(p.ink)
                                .child(row.name),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_TINY))
                                .text_color(p.accent)
                                .child(row.homepage.trim_start_matches("https://").to_string()),
                        ),
                )
                .child(div().flex_1());
            if index != last {
                item = item.border_b_1().border_color(p.stroke);
            }
            card = card.child(item.child(widgets::pill(row.license, p.control, p.muted)));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .w_full()
            .child(
                div()
                    .text_size(crate::theme::font(FONT_LG))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("开源许可"),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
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
        let mut card = widgets::card(p).w_full().max_w(px(760.));
        let last = rows.len().saturating_sub(1);
        for (index, row) in rows.iter().enumerate() {
            // F23：行可展开详情（主页 + 打开/复制链接）；筛选/排序后按名称记录展开态。
            let expanded = self.components_expanded == Some(row.name);
            let homepage = crate::about_data::component_homepage(row.name);
            let name = row.name;
            let mut block = div().flex().flex_col();
            let item = div()
                .id(("component-row", index))
                .flex()
                .items_start()
                .gap(px(12.))
                .py(px(10.))
                .px(px(16.))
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
                        .gap(px(2.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(crate::theme::font(FONT_XS))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.ink)
                                        .child(row.name),
                                )
                                .child(widgets::pill(row.version, p.control, p.muted)),
                        )
                        .child(
                            div()
                                .text_size(crate::theme::font(FONT_XS))
                                .text_color(p.muted)
                                .child(row.description),
                        ),
                )
                .child(widgets::pill(row.license, p.control, p.muted))
                .child(widgets::glyph(
                    if expanded {
                        icons::CHEVRON_DOWN
                    } else {
                        icons::CHEVRON_RIGHT
                    },
                    14.,
                ));
            block = block.child(item);
            if expanded {
                let mut detail = div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_MD))
                    .px(px(40.))
                    .pb(px(10.))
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
                    .py(px(24.))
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
            .gap(px(8.))
            .w_full()
            .child(
                div()
                    .text_size(crate::theme::font(FONT_LG))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.ink)
                    .child("开源组件"),
            )
            .child(
                div()
                    .text_size(crate::theme::font(FONT_XS))
                    .text_color(p.muted)
                    .child(format!(
                        "桌面壳共 {} 个 Rust 直接依赖。",
                        crate::about_data::COMPONENTS.len()
                    )),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(SPACE_SM))
                    .child(
                        div()
                            .w(px(240.))
                            .h(px(30.))
                            .rounded(px(crate::theme::radius_control()))
                            .border_1()
                            .border_color(p.stroke)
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
                            ButtonKind::Ghost,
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
