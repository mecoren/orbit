package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.BuildInfo
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.AboutContent
import cn.wait.orbit.cmp.data.OssSort
import cn.wait.orbit.cmp.data.OssSource
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitChip
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitIconButton
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitSectionLabel
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import top.yukonga.miuix.kmp.basic.Text
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage

/** 更新日志列表（版本 → 明细）。 */
@Composable
fun ChangelogScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(
            title = "更新日志",
            subtitle = "当前 ${BuildInfo.VERSION} · 共 ${AboutContent.changelog.size} 个版本",
            onBack = { state.back() },
        )
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 56.dp + 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            items(AboutContent.changelog, key = { it.version }) { entry ->
                OrbitCardBox(onClick = { state.navigate(Screen.ChangelogDetail(entry.version)) }) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            "v${entry.version}",
                            color = colors.titleText,
                            fontSize = 16.sp,
                            fontWeight = FontWeight.SemiBold,
                            modifier = Modifier.weight(1f),
                        )
                        if (entry.version == BuildInfo.VERSION) {
                            OrbitChip("当前", true, onClick = {})
                            Spacer(Modifier.width(8.dp))
                        }
                        Text(entry.date, color = colors.deactivatedText, fontSize = 11.sp)
                    }
                    Spacer(Modifier.height(6.dp))
                    Text(entry.summary, color = colors.secondaryText, fontSize = 12.sp, maxLines = 3)
                }
            }
        }
    }
}

/** 单版本明细。 */
@Composable
fun ChangelogDetailScreen(state: OrbitAppState, version: String) {
    val colors = OrbitTheme.colors
    val entry = AboutContent.changelog.firstOrNull { it.version == version }
    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(
            title = "v$version",
            subtitle = entry?.date ?: "未知版本",
            onBack = { state.back() },
        )
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 56.dp + 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (entry == null) {
                item { Text("未找到该版本日志", color = colors.secondaryText, fontSize = 13.sp) }
            } else {
                item {
                    OrbitCardBox {
                        Text(entry.summary, color = colors.bodyText, fontSize = 13.sp)
                    }
                }
                item { OrbitSectionLabel("变更要点") }
                items(entry.changes) { change ->
                    OrbitCardBox {
                        Row(verticalAlignment = Alignment.Top) {
                            OrbitIcon(OrbitIconName.checkCircle2, colors.accent, size = 16.dp)
                            Spacer(Modifier.width(10.dp))
                            Text(change, color = colors.bodyText, fontSize = 13.sp)
                        }
                    }
                }
            }
        }
    }
}

/** 开源组件列表：搜索 + 来源筛选 + 排序（对齐 Flutter 开源页；状态不持久化）。 */
@Composable
fun OssComponentsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    var query by remember { mutableStateOf("") }
    var source by remember { mutableStateOf<OssSource?>(null) }
    var sort by remember { mutableStateOf(OssSort.DEFAULT) }
    val filtered = remember(query, source, sort) {
        AboutContent.filteredComponents(source, query, sort)
    }
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(
            title = "开源组件",
            subtitle = "构建直接依赖 ${filtered.size}/${AboutContent.components.size} 项",
            onBack = { state.back() },
            )
        },
    ) {
        Column(modifier = Modifier.fillMaxSize().padding(top = 56.dp)) {
        Box(modifier = Modifier.padding(horizontal = 16.dp)) {
            OrbitTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = "搜索组件名或用途",
                leading = { OrbitIcon(OrbitIconName.search, colors.iconText, size = 18.dp) },
            )
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OrbitChip("全部", source == null, onClick = { source = null })
            OssSource.entries.forEach { entry ->
                OrbitChip(entry.label, source == entry, onClick = { source = entry })
            }
        }
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState())
                .padding(horizontal = 16.dp),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OssSort.entries.forEach { entry ->
                OrbitChip(entry.label, sort == entry, onClick = { sort = entry })
            }
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            items(filtered, key = { it.name }) { component ->
                OrbitCardBox(onClick = { state.navigate(Screen.OssDetail(component.name)) }) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(component.name, color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                        Text("v${component.version}", color = colors.secondaryText, fontSize = 12.sp)
                    }
                    Spacer(Modifier.height(4.dp))
                    Text("${component.source.label} · ${component.license} · ${component.note}", color = colors.secondaryText, fontSize = 11.sp)
                }
            }
            if (filtered.isEmpty()) {
                item(key = "none") {
                    OrbitEmptyState(icon = OrbitIconName.search, title = "没有匹配的组件")
                }
            }
        }
        }
    }
}

@Composable
fun OssDetailScreen(state: OrbitAppState, name: String) {
    val colors = OrbitTheme.colors
    val component = AboutContent.components.firstOrNull { it.name == name }
    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(title = "组件详情", subtitle = name, onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 56.dp + 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (component == null) {
                item { Text("未登记该组件", color = colors.secondaryText, fontSize = 13.sp) }
            } else {
                item {
                    OrbitCardBox {
                        Text(component.name, color = colors.titleText, fontSize = 17.sp, fontWeight = FontWeight.SemiBold)
                        Spacer(Modifier.height(6.dp))
                        Text("版本 ${component.version}", color = colors.bodyText, fontSize = 13.sp)
                        Text("许可 ${component.license}", color = colors.bodyText, fontSize = 13.sp)
                        Text(component.note, color = colors.secondaryText, fontSize = 12.sp)
                        Spacer(Modifier.height(6.dp))
                        Text(component.homepage, color = colors.accent, fontSize = 12.sp)
                    }
                }
                item {
                    val license = AboutContent.licenses.firstOrNull { it.spdx == component.license }
                    OrbitCardBox(onClick = { license?.let { state.navigate(Screen.LicenseDetail(it.spdx)) } }) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text("查看许可全文", color = colors.bodyText, fontSize = 14.sp, modifier = Modifier.weight(1f))
                            OrbitIconButton(OrbitIconName.chevronRight, "查看许可", onClick = {
                                license?.let { state.navigate(Screen.LicenseDetail(it.spdx)) }
                            }, size = 16.dp)
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun LicenseListScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(title = "开源许可", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 56.dp + 16.dp, bottom = 16.dp),
            verticalArrangement = Arrangement.spacedBy(10.dp),
        ) {
            items(AboutContent.licenses, key = { it.spdx }) { license ->
                OrbitCardBox(onClick = { state.navigate(Screen.LicenseDetail(license.spdx)) }) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(license.name, color = colors.titleText, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                        Text(license.spdx, color = colors.secondaryText, fontSize = 12.sp)
                    }
                }
            }
        }
    }
}

@Composable
fun LicenseDetailScreen(state: OrbitAppState, spdx: String) {
    val colors = OrbitTheme.colors
    val license = AboutContent.licenses.firstOrNull { it.spdx == spdx }
    OrbitGlassHeaderPage(
        header = {
        OrbitPageHeader(title = license?.name ?: "许可", subtitle = spdx, onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(start = 16.dp, end = 16.dp, top = 56.dp + 16.dp, bottom = 16.dp),
        ) {
            item {
                OrbitCardBox {
                    Text(license?.text ?: "未登记该许可", color = colors.bodyText, fontSize = 12.sp)
                }
            }
        }
    }
}

/** 关于页品牌卡（版本取构建期常量，不写死）。 */
@Composable
fun AboutBrandCard() {
    val colors = OrbitTheme.colors
    OrbitCardBox {
        Column(Modifier.fillMaxWidth(), horizontalAlignment = Alignment.CenterHorizontally) {
            Text("循迹 Orbit", color = colors.titleText, fontSize = 18.sp, fontWeight = FontWeight.SemiBold)
            Text("版本 ${BuildInfo.VERSION} (${BuildInfo.VERSION_CODE}) · Compose Multiplatform", color = colors.secondaryText, fontSize = 12.sp)
        }
    }
}
