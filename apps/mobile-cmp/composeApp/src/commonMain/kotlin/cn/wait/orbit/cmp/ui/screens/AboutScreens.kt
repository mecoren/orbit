package cn.wait.orbit.cmp.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import cn.wait.orbit.cmp.core.platform.UpdateInstallPlatform
import cn.wait.orbit.cmp.core.theme.OrbitDimens
import cn.wait.orbit.cmp.core.theme.OrbitShapes
import cn.wait.orbit.cmp.core.theme.OrbitTheme
import cn.wait.orbit.cmp.core.ui.OrbitIcon
import cn.wait.orbit.cmp.core.ui.OrbitIconName
import cn.wait.orbit.cmp.data.AboutContent
import cn.wait.orbit.cmp.data.OssSort
import cn.wait.orbit.cmp.data.OssSource
import cn.wait.orbit.cmp.navigation.OrbitAppState
import cn.wait.orbit.cmp.navigation.Screen
import cn.wait.orbit.cmp.ui.components.OrbitCardBox
import cn.wait.orbit.cmp.ui.components.OrbitCardEdge
import cn.wait.orbit.cmp.ui.components.OrbitCardSegment
import cn.wait.orbit.cmp.ui.components.OrbitEmptyState
import cn.wait.orbit.cmp.ui.components.OrbitGlassDropdownPreference
import cn.wait.orbit.cmp.ui.components.OrbitGlassHeaderPage
import cn.wait.orbit.cmp.ui.components.OrbitPageHeader
import cn.wait.orbit.cmp.ui.components.OrbitSettingsCard
import cn.wait.orbit.cmp.ui.components.OrbitSettingsDivider
import cn.wait.orbit.cmp.ui.components.OrbitSettingsRow
import cn.wait.orbit.cmp.ui.components.OrbitSettingsTitle
import cn.wait.orbit.cmp.ui.components.OrbitTextField
import cn.wait.orbit.cmp.ui.components.orbitClickable
import cn.wait.orbit.cmp.ui.components.orbitHoverFocusRing
import cn.wait.orbit.cmp.ui.components.orbitPressHighlight
import cn.wait.orbit.cmp.ui.components.segmentShape
import top.yukonga.miuix.kmp.basic.Text

/** 更新日志列表（对齐 Flutter changelog_list_page.dart：版本分段行 + 日期/条目数右列）。 */
@Composable
fun ChangelogScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val entries = AboutContent.changelog
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "更新日志", onBack = { state.back() })
        },
    ) {
        if (entries.isEmpty()) {
            OrbitEmptyState(OrbitIconName.fileText, "暂无更新日志")
            return@OrbitGlassHeaderPage
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 56.dp),
        ) {
            itemsIndexed(entries, key = { _, e -> e.version }) { index, entry ->
                val interaction = remember { MutableInteractionSource() }
                val shape = OrbitCardEdge.of(index, entries.size).segmentShape()
                Box(modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
                    OrbitCardSegment(
                        edge = OrbitCardEdge.of(index, entries.size),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clip(shape)
                                .orbitPressHighlight(interaction, shape)
                                .orbitHoverFocusRing(interaction, shape)
                                .orbitClickable(
                                    onClick = { state.navigate(Screen.ChangelogDetail(entry.version)) },
                                    interactionSource = interaction,
                                ).padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.Top,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(
                                    "v${entry.version}",
                                    color = colors.titleText,
                                    fontSize = 16.sp,
                                    fontWeight = FontWeight.Medium,
                                )
                                Spacer(Modifier.height(2.dp))
                                Text(
                                    entry.summary,
                                    color = colors.secondaryText,
                                    fontSize = 13.sp,
                                    lineHeight = 18.sp,
                                    maxLines = 2,
                                    overflow = TextOverflow.Ellipsis,
                                )
                            }
                            Spacer(Modifier.width(12.dp))
                            Column(horizontalAlignment = Alignment.End) {
                                Text(entry.date, color = colors.accent, fontSize = 12.sp)
                                Spacer(Modifier.height(2.dp))
                                Text("${entry.changes.size} 项更新", color = colors.secondaryText, fontSize = 11.sp)
                            }
                        }
                    }
                }
            }
        }
    }
}

/** 单版本明细（对齐 Flutter changelog_detail_page.dart：标题/信息/摘要/变更分类徽标）。 */
@Composable
fun ChangelogDetailScreen(state: OrbitAppState, version: String) {
    val colors = OrbitTheme.colors
    val entry = AboutContent.changelog.firstOrNull { it.version == version }
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "v${entry?.version ?: version}", onBack = { state.back() })
        },
    ) {
        if (entry == null) {
            OrbitEmptyState(OrbitIconName.fileText, "版本记录不存在或加载失败")
            return@OrbitGlassHeaderPage
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "title") {
                Box(modifier = Modifier.padding(horizontal = 12.dp)) {
                    OrbitCardBox {
                        Column {
                            Text(
                                "v${entry.version}",
                                color = colors.titleText,
                                fontSize = 22.sp,
                                lineHeight = 28.sp,
                            )
                            Spacer(Modifier.height(4.dp))
                            Text("发布于 ${entry.date}", color = colors.secondaryText, fontSize = 13.sp)
                        }
                    }
                }
            }
            item(key = "info") {
                Column {
                    OrbitSettingsTitle("信息")
                    OrbitSettingsCard {
                        OrbitSettingsRow(title = "版本", value = "v${entry.version}")
                        OrbitSettingsDivider()
                        OrbitSettingsRow(title = "发布日期", value = entry.date)
                        OrbitSettingsDivider()
                        OrbitSettingsRow(title = "变更条目", value = "${entry.changes.size} 项")
                    }
                }
            }
            item(key = "summary") {
                Column {
                    OrbitSettingsTitle("摘要")
                    OrbitSettingsCard {
                        Text(
                            entry.summary.ifEmpty { "本版本未提供摘要。" },
                            color = if (entry.summary.isEmpty()) colors.secondaryText else colors.bodyText,
                            fontSize = 15.sp,
                            lineHeight = 24.sp,
                            modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 16.dp),
                        )
                    }
                }
            }
            item(key = "changes") {
                Column {
                    OrbitSettingsTitle("变更（${entry.changes.size} 项）")
                    OrbitSettingsCard {
                        if (entry.changes.isEmpty()) {
                            Text(
                                "本版本未逐条记录变更。",
                                color = colors.secondaryText,
                                fontSize = 15.sp,
                                modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 16.dp),
                            )
                        } else {
                            entry.changes.forEachIndexed { index, change ->
                                if (index > 0) OrbitSettingsDivider()
                                Row(
                                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 12.dp),
                                    verticalAlignment = Alignment.Top,
                                ) {
                                    Box(modifier = Modifier.padding(top = 2.dp)) {
                                        ChangelogCategoryBadge(entry.categories.getOrNull(index) ?: "chore")
                                    }
                                    Spacer(Modifier.width(8.dp))
                                    Text(
                                        change,
                                        color = colors.bodyText,
                                        fontSize = 15.sp,
                                        lineHeight = 22.sp,
                                        modifier = Modifier.weight(1f),
                                    )
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/** 变更类别徽标（feature/fix/refactor/chore → 新增蓝 / 修复红 / 优化灰 / 其他描边）。 */
@Composable
private fun ChangelogCategoryBadge(category: String) {
    val colors = OrbitTheme.colors
    val label: String
    val fg: androidx.compose.ui.graphics.Color
    val bg: androidx.compose.ui.graphics.Color
    val borderColor: androidx.compose.ui.graphics.Color?
    when (category) {
        "feature" -> {
            label = "新增"
            fg = colors.accent
            bg = fg.copy(alpha = 0.12f)
            borderColor = null
        }
        "fix" -> {
            label = "修复"
            fg = colors.destructive
            bg = fg.copy(alpha = 0.12f)
            borderColor = null
        }
        "refactor" -> {
            label = "优化"
            fg = colors.secondaryText
            bg = colors.surfaceSecondary
            borderColor = null
        }
        "chore" -> {
            label = "其他"
            fg = colors.secondaryText
            bg = androidx.compose.ui.graphics.Color.Transparent
            borderColor = colors.outline
        }
        else -> {
            label = category
            fg = colors.secondaryText
            bg = colors.surfaceSecondary
            borderColor = null
        }
    }
    val shape = RoundedCornerShape(OrbitShapes.radiusXs.dp)
    Box(
        modifier = Modifier
            .widthIn(min = 38.dp)
            .clip(shape)
            .background(bg)
            .then(if (borderColor != null) Modifier.border(1.dp, borderColor, shape) else Modifier)
            .padding(horizontal = 8.dp, vertical = 2.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(label, color = fg, fontSize = 11.sp, fontWeight = FontWeight.Medium, textAlign = TextAlign.Center)
    }
}

/** 开源组件列表（对齐 Flutter oss_components_page.dart：来源/排序下拉偏好 + 分段行）。 */
@Composable
fun OssComponentsScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    var source by remember { mutableStateOf<OssSource?>(null) }
    var sort by remember { mutableStateOf(OssSort.DEFAULT) }
    var query by remember { mutableStateOf("") }
    val filtered = remember(source, sort, query) {
        AboutContent.filteredComponents(source, query, sort)
    }
    val sourceOptions = listOf<OssSource?>(null) + OssSource.entries
    val sourceLabels = sourceOptions.map { it?.label ?: "全部来源" }
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "开源组件", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
        ) {
            item(key = "filters") {
                Column {
                    OrbitSettingsTitle("筛选与排序")
                    OrbitTextField(
                        value = query,
                        onValueChange = { query = it },
                        placeholder = "搜索组件名称或说明",
                        singleLine = true,
                    )
                    Spacer(Modifier.height(12.dp))
                    OrbitSettingsCard {
                        OrbitGlassDropdownPreference(
                            title = "来源",
                            items = sourceLabels,
                            selectedIndex = sourceOptions.indexOf(source).coerceAtLeast(0),
                            onSelectedIndexChange = { index -> source = sourceOptions[index] },
                        )
                        OrbitSettingsDivider()
                        OrbitGlassDropdownPreference(
                            title = "排序",
                            items = OssSort.entries.map { it.label },
                            selectedIndex = OssSort.entries.indexOf(sort).coerceAtLeast(0),
                            onSelectedIndexChange = { index -> sort = OssSort.entries[index] },
                        )
                    }
                    Spacer(Modifier.height(12.dp))
                }
            }
            if (filtered.isEmpty()) {
                item(key = "empty") {
                    OrbitEmptyState(OrbitIconName.search, "没有符合当前筛选的组件")
                }
            } else {
                itemsIndexed(filtered, key = { _, c -> c.name }) { index, component ->
                    val interaction = remember { MutableInteractionSource() }
                    val shape = OrbitCardEdge.of(index, filtered.size).segmentShape()
                    Box(modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
                        OrbitCardSegment(
                            edge = OrbitCardEdge.of(index, filtered.size),
                        ) {
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .heightIn(min = 48.dp)
                                    .clip(shape)
                                    .orbitPressHighlight(interaction, shape)
                                    .orbitHoverFocusRing(interaction, shape)
                                    .orbitClickable(
                                        onClick = { state.navigate(Screen.OssDetail(component.name)) },
                                        interactionSource = interaction,
                                    ).padding(horizontal = 16.dp, vertical = 12.dp),
                                verticalAlignment = Alignment.Top,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(
                                        component.name,
                                        color = colors.titleText,
                                        fontSize = 16.sp,
                                        fontWeight = FontWeight.Medium,
                                        maxLines = 1,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    if (component.note.isNotEmpty()) {
                                        Spacer(Modifier.height(2.dp))
                                        Text(
                                            component.note,
                                            color = colors.secondaryText,
                                            fontSize = 13.sp,
                                            lineHeight = 18.sp,
                                            maxLines = 2,
                                            overflow = TextOverflow.Ellipsis,
                                        )
                                    }
                                }
                                Spacer(Modifier.width(12.dp))
                                Column(horizontalAlignment = Alignment.End) {
                                    Text(component.source.label, color = colors.accent, fontSize = 12.sp)
                                    Spacer(Modifier.height(2.dp))
                                    Text("v${component.version}", color = colors.secondaryText, fontSize = 11.sp)
                                }
                            }
                        }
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
            OrbitPageHeader(title = "组件详情", onBack = { state.back() })
        },
    ) {
        if (component == null) {
            OrbitEmptyState(OrbitIconName.search, "未登记该组件")
            return@OrbitGlassHeaderPage
        }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "title") {
                Box(modifier = Modifier.padding(horizontal = 12.dp)) {
                    OrbitCardBox {
                        Column {
                            Text(
                                component.name,
                                color = colors.titleText,
                                fontSize = 22.sp,
                                lineHeight = 28.sp,
                                fontWeight = FontWeight.Medium,
                            )
                            Spacer(Modifier.height(12.dp))
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                OssTag(component.source.label)
                                OssTag("v${component.version}")
                                OssTag(component.license)
                            }
                        }
                    }
                }
            }
            item(key = "info") {
                Column {
                    OrbitSettingsTitle("基础信息")
                    OrbitSettingsCard {
                        OrbitSettingsRow(title = "来源", value = component.source.label)
                        OrbitSettingsDivider()
                        OrbitSettingsRow(title = "版本", value = component.version)
                        OrbitSettingsDivider()
                        OrbitSettingsRow(title = "许可证", value = component.license)
                    }
                }
            }
            if (component.note.isNotEmpty()) {
                item(key = "desc") {
                    Column {
                        OrbitSettingsTitle("说明")
                        OrbitSettingsCard {
                            Text(
                                component.note,
                                color = colors.bodyText,
                                fontSize = 15.sp,
                                lineHeight = 24.sp,
                                modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 16.dp),
                            )
                        }
                    }
                }
            }
            if (component.homepage.isNotEmpty()) {
                item(key = "links") {
                    Column {
                        OrbitSettingsTitle("链接")
                        OrbitSettingsCard {
                            OrbitSettingsRow(
                                title = "主页",
                                summary = component.homepage,
                                onClick = { openExternalLink(component.homepage) },
                            )
                        }
                    }
                }
            }
        }
    }
}

@Composable
private fun OssTag(text: String) {
    val colors = OrbitTheme.colors
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(OrbitShapes.radiusXs.dp))
            .background(colors.surfaceSecondary)
            .padding(horizontal = 8.dp, vertical = 4.dp),
    ) {
        Text(text, color = colors.secondaryText, fontSize = 12.sp)
    }
}

private fun openExternalLink(url: String) {
    UpdateInstallPlatform.openReleasePage(url)
}

/** 开源许可列表（CMP 静态许可源；按 SPDX 分组，行右显示使用组件数）。 */
@Composable
fun LicenseListScreen(state: OrbitAppState) {
    val colors = OrbitTheme.colors
    val licenses = AboutContent.licenses
    OrbitGlassHeaderPage(
        header = {
            OrbitPageHeader(title = "开源许可", onBack = { state.back() })
        },
    ) {
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
        ) {
            itemsIndexed(licenses, key = { _, l -> l.spdx }) { index, license ->
                val interaction = remember { MutableInteractionSource() }
                val shape = OrbitCardEdge.of(index, licenses.size).segmentShape()
                Box(modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp)) {
                    OrbitCardSegment(
                        edge = OrbitCardEdge.of(index, licenses.size),
                    ) {
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .heightIn(min = 48.dp)
                                .clip(shape)
                                .orbitPressHighlight(interaction, shape)
                                .orbitHoverFocusRing(interaction, shape)
                                .orbitClickable(
                                    onClick = { state.navigate(Screen.LicenseDetail(license.spdx)) },
                                    interactionSource = interaction,
                                ).padding(horizontal = 16.dp, vertical = 12.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            Column(modifier = Modifier.weight(1f)) {
                                Text(license.name, color = colors.titleText, fontSize = 16.sp, fontWeight = FontWeight.Medium)
                                Text(license.spdx, color = colors.secondaryText, fontSize = 12.sp)
                            }
                            val count = AboutContent.components.count { it.license == license.spdx }
                            Text("$count 项许可", color = colors.secondaryText, fontSize = 12.sp)
                            Spacer(Modifier.width(4.dp))
                            OrbitIcon(OrbitIconName.chevronRight, colors.iconText, size = 18.dp)
                        }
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
            OrbitPageHeader(title = "许可详情", onBack = { state.back() })
        },
    ) {
        if (license == null) {
            OrbitEmptyState(OrbitIconName.fileText, "许可记录不存在或加载失败")
            return@OrbitGlassHeaderPage
        }
        val count = AboutContent.components.count { it.license == license.spdx }
        LazyColumn(
            modifier = Modifier.fillMaxSize(),
            contentPadding = PaddingValues(top = 56.dp + 16.dp, bottom = 32.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item(key = "title") {
                Box(modifier = Modifier.padding(horizontal = 12.dp)) {
                    OrbitCardBox {
                        Column {
                            Text(license.name, color = colors.titleText, fontSize = 22.sp, lineHeight = 28.sp)
                            Spacer(Modifier.height(4.dp))
                            Text("$count 项许可", color = colors.secondaryText, fontSize = 13.sp)
                        }
                    }
                }
            }
            item(key = "text") {
                Column {
                    OrbitSettingsTitle("许可全文")
                    OrbitSettingsCard {
                        Text(
                            license.text,
                            color = colors.bodyText,
                            fontSize = 13.sp,
                            lineHeight = 20.sp,
                            modifier = Modifier.padding(start = 16.dp, top = 12.dp, end = 16.dp, bottom = 16.dp),
                        )
                    }
                }
            }
        }
    }
}
