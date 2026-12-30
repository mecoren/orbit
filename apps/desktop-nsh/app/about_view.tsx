// 独立关于视图（GPUI 1:1 信息架构）：208 左导航 + 四标签（应用信息/更新日志/开源许可/开源组件）。
import { appInfo, Clipboard, computed, effect, Image, openUrl, platform, signal, Text, token, View } from "nsh";
import appIcon from "../assets/icon.png";
import { Button, Card, Icon, ScrollArea, SettingsTitle, Spinner, TextField, UiText } from "./kit";
import { checkForUpdate, promptForUpdate } from "nsh/updater";
import { resolveReleaseFallbackUrl } from "./update_fallback";
import {
  changelogCountsText,
  databaseModeDetail,
  databaseModeLabel,
  formatChangelogCategory,
  LICENSE_ROWS,
  NSH_SHELL_LABEL,
  ORBIT_LICENSE,
  ORBIT_STACK_LABEL,
  platformArchLabel,
} from "./about";
import {
  changelog,
  loadChangelog,
  loadOssComponents,
  loadRuntimeInfo,
  ossComponents,
  runtimeInfo,
  showToast,
} from "./store";

const TABS = [
  { key: "info", label: "应用信息", icon: "Info" },
  { key: "changelog", label: "更新日志", icon: "ScrollText" },
  { key: "licenses", label: "开源许可", icon: "BookOpen" },
  { key: "components", label: "开源组件", icon: "Code" },
] as const;

function Row(props: {
  title: string;
  summary?: string;
  icon?: string;
  children?: unknown;
}) {
  return (
    <View class="min-h-[68px] py-[10px] flex-row items-center gap-[12px] px-[16px]">
      <If when={props.icon != null}>
        <View class="w-[20px] shrink-0 items-center justify-center">
          <Icon name={props.icon!} size="md" color={token("muted-foreground")} />
        </View>
      </If>
      <View class="flex-1 min-w-0 flex-col gap-[2px]">
        <Text class="text-[14px] text-foreground">{props.title}</Text>
        <If when={props.summary != null}>
          <Text class="text-[12px] text-muted-foreground">{props.summary}</Text>
        </If>
      </View>
      {props.children as never}
    </View>
  );
}

export function AboutView() {
  const info = appInfo();
  const tab = signal(0);
  const checking = signal(false);
  const updateText = signal("");
  const componentsQuery = signal("");
  const componentsAsc = signal(true);
  const expandedComponent = signal<string | null>(null);
  const filteredComponents = computed(() => {
    const q = componentsQuery().trim().toLowerCase();
    const rows = ossComponents().filter(
      (item) =>
        q === "" ||
        item.name.toLowerCase().includes(q) ||
        item.license.toLowerCase().includes(q) ||
        (item.description ?? "").toLowerCase().includes(q),
    );
    return rows
      .slice()
      .sort((a, b) =>
        componentsAsc()
          ? a.name.localeCompare(b.name)
          : b.name.localeCompare(a.name),
      );
  });
  // null = 默认只展开最新版本；用户点选后写死展开的版本集合（可多开）。
  const openVersions = signal<string[] | null>(null);
  const expandedVersions = () =>
    openVersions() ?? (changelog().length > 0 ? [changelog()[0].version] : []);
  const toggleVersion = (version: string) => {
    const current = expandedVersions();
    openVersions.set(
      current.includes(version) ? current.filter((v) => v !== version) : [...current, version],
    );
  };
  effect(() => {
    void loadChangelog();
    void loadOssComponents();
    void loadRuntimeInfo();
  });
  const checkUpdate = async () => {
    checking.set(true);
    updateText.set("正在检查…");
    const copyFallbackLink = async (version: string | null) => {
      const url = resolveReleaseFallbackUrl(version);
      try {
        await Clipboard.writeText(url);
        showToast("下载链接已复制");
      } catch {
        showToast(`请手动打开下载页：${url}`);
      }
    };
    try {
      const update = await checkForUpdate();
      if (update) {
        updateText.set(`发现新版本 ${update.version}`);
        try {
          await promptForUpdate();
        } catch (err) {
          updateText.set(`升级失败：${String(err)}`);
          showToast("更新失败，可复制下载链接手动安装", "复制下载链接", () => {
            void copyFallbackLink(update.version);
          });
        }
      } else {
        updateText.set("已是最新版本（或当前构建未配置更新源）");
      }
    } catch (err) {
      updateText.set(`检查失败：${String(err)}`);
      showToast("检查更新失败，可复制下载链接手动下载", "复制下载链接", () => {
        void copyFallbackLink(null);
      });
    } finally {
      checking.set(false);
    }
  };
  return (
    <View testID="about-page" class="flex-1 min-h-0 flex-row">
      <View
        testID="about-nav"
        class="w-[208px] shrink-0 flex-col gap-[2px] p-[8px] border-r border-border"
      >
        <Each of={TABS} key={(item) => item.key}>
          {(item) => (
            <View
              testID={`about-tab-${item().key}`}
              class={`h-[32px] flex-row items-center gap-[8px] px-[12px] rounded-[8px] transition-colors duration-150 motion-reduce:transition-none ${
                tab() === TABS.findIndex((entry) => entry.key === item().key)
                  ? "bg-muted text-foreground font-medium"
                  : "text-muted-foreground hover:bg-muted/60"
              }`}
              role="button"
              accessibilityLabel={item().label}
              onPress={() => {
                const index = TABS.findIndex((entry) => entry.key === item().key);
                tab.set(index < 0 ? 0 : index);
              }}
            >
              <Icon
                name={item().icon}
                size="md"
                color={tab() === TABS.findIndex((entry) => entry.key === item().key) ? token("foreground") : token("muted-foreground")}
              />
              <Text class="text-[14px]">{item().label}</Text>
            </View>
          )}
        </Each>
      </View>
      <ScrollArea testID="about-scroll" class="flex-1 min-h-0">
        <View class="w-full flex-col items-center">
          <View class="w-full max-w-[1000px] px-[24px] py-[24px] flex-col gap-[16px]">
            <SettingsTitle text={TABS[tab()]?.label ?? "应用信息"} />

            <If when={tab() === 0}>
              <View class="flex-row items-center gap-[16px] pt-[4px] pb-[8px] px-[4px]">
                <Image src={appIcon} class="w-[64px] h-[64px] shrink-0" />
                <View class="flex-1 min-w-0 flex-col gap-[2px]">
                  <Text class="text-[20px] font-semibold text-foreground">循迹</Text>
                  <Text class="text-[13px] text-muted-foreground">桌面优先 · 本地优先 · 端到端加密</Text>
                  <Text class="text-[13px] text-muted-foreground">
                    版本 v{info.version ?? ""} · {NSH_SHELL_LABEL}
                  </Text>
                  <View class="flex-row flex-wrap items-center gap-x-[12px] pt-[4px]">
                    <Text class="text-[12px] text-muted-foreground">
                      MIT License · © 2026 Orbit Authors
                    </Text>
                    <View
                      role="button"
                      accessibilityLabel="源码仓库"
                      onPress={() => void openUrl("https://github.com/mecoren/orbit")}
                    >
                      <Text class="text-[12px] text-primary">源码仓库</Text>
                    </View>
                    <View role="button" accessibilityLabel="开源许可" onPress={() => tab.set(2)}>
                      <Text class="text-[12px] text-primary">开源许可</Text>
                    </View>
                  </View>
                </View>
              </View>
              <Card>
                <Row title="应用名称" summary="应用展示名称" icon="Info">
                  <Text class="text-[14px] font-medium text-foreground">循迹（Orbit）</Text>
                </Row>
                <Row title="版本号" summary="当前构建版本" icon="Info">
                  <Text class="text-[14px] font-medium text-foreground">v{info.version ?? ""}</Text>
                </Row>
                <Row
                  title="数据库模式"
                  summary={databaseModeDetail(runtimeInfo()?.encrypted)}
                  icon="Database"
                >
                  <Text class="text-[14px] font-medium text-foreground">
                    {databaseModeLabel(runtimeInfo()?.encrypted)}
                  </Text>
                </Row>
                <Row title="技术栈" summary="核心与界面运行时" icon="Code">
                  <Text class="text-[14px] font-medium text-foreground">{ORBIT_STACK_LABEL}</Text>
                </Row>
                <Row title="界面框架" summary="桌面壳渲染层" icon="Monitor">
                  <Text class="text-[14px] font-medium text-foreground">
                    NSH 原生原语 + nsh/base
                  </Text>
                </Row>
                <Row title="数据策略" summary="数据留在本机，不上报任何遥测" icon="Shield">
                  <Text class="text-[14px] font-medium text-foreground">
                    全部本地存储 · 无账号 · 无遥测
                  </Text>
                </Row>
              </Card>
              <Text class="px-[4px] text-[13px] font-semibold text-muted-foreground">
                更新与运行时
              </Text>
              <Card>
                <Row
                  title="检查更新"
                  summary={`应用内检查最新版本（当前 v${info.version ?? ""}）`}
                  icon="Download"
                >
                  <Button size="sm" disabled={checking()} onPress={() => void checkUpdate()}>
                    检查
                  </Button>
                </Row>
                <Row
                  title="运行时"
                  summary={`${platformArchLabel(runtimeInfo()?.platform ?? platform.name, runtimeInfo()?.arch)} · ${info.development ? "开发构建" : "发布构建"}`}
                  icon="Monitor"
                >
                  <Text class="text-[12px] text-muted-foreground">{updateText()}</Text>
                </Row>
              </Card>
              <Text class="px-[4px] text-[13px] font-semibold text-muted-foreground">
                产品能力
              </Text>
              <Card>
                <Row title="本地优先" summary="待办数据存在本机数据库里，不注册账号。" icon="Check" />
                <Row title="日期与重复" summary="快速添加支持「明天下午 3 点」「每天」「每周一」等口语。" icon="Schedule" />
                <Row title="项目与标签" summary="按项目清单组织任务，星标进入收藏，回收站保留删除记录。" icon="Tags" />
                <Row title="云同步与备份" summary="WebDAV / S3 / 阿里云 OSS 加密同步，本地全量备份与恢复。" icon="Cloud" />
              </Card>
            </If>

            <If when={tab() === 1}>
              <View class="flex-col gap-[6px]">
                <Text class="text-[12px] text-muted-foreground">
                  {`当前版本 v${info.version ?? ""} · 共 ${changelog().length} 个版本 · 点击版本行展开或收起`}
                </Text>
              </View>
              <Card>
                <If when={changelog().length === 0}>
                  <View class="p-[12px] flex-row items-center gap-[8px]">
                    <Spinner size={14} />
                    <UiText textType="body2" tone="muted">
                      更新日志加载中…
                    </UiText>
                  </View>
                </If>
                <Each of={changelog()} key={(entry) => entry.version}>
                  {(entry) => (
                    <View class="flex-col border-b border-border">
                      <View
                        class="min-h-[44px] px-[12px] py-[8px] flex-row items-center gap-[8px] hover:bg-muted"
                        role="button"
                        accessibilityLabel={`${expandedVersions().includes(entry().version) ? "收起" : "展开"} v${entry().version} 更新日志`}
                        onPress={() => toggleVersion(entry().version)}
                      >
                        <Icon
                          name={
                            expandedVersions().includes(entry().version)
                              ? "ChevronDown"
                              : "ChevronRight"
                          }
                          size="xs"
                        />
                        <Text class="text-[15px] font-semibold text-foreground">
                          {`v${entry().version}`}
                        </Text>
                        <Text class="text-[12px] text-muted-foreground">{entry().date}</Text>
                        <If when={changelogCountsText(entry().changes) !== ""}>
                          <Text class="text-[12px] text-muted-foreground">
                            {changelogCountsText(entry().changes)}
                          </Text>
                        </If>
                      </View>
                      <If when={expandedVersions().includes(entry().version)}>
                        <View class="px-[12px] pb-[10px] flex-col gap-[4px]">
                          <If when={entry().summary !== ""}>
                            <Text class="text-[12px] text-muted-foreground">
                              {entry().summary}
                            </Text>
                          </If>
                          <Each of={entry().changes} key={(change) => change.description}>
                            {(change) => {
                              const cat = computed(() => formatChangelogCategory(change().category));
                              const fg = () => {
                                const tone = cat().tone;
                                if (tone === "primary") return token("primary");
                                if (tone === "destructive") return token("destructive");
                                if (tone === "success") return token("success");
                                return token("muted-foreground");
                              };
                              return (
                                <View class="flex-row items-start gap-[8px]">
                                  <View
                                    class="h-[18px] w-[40px] shrink-0 rounded-[4px] items-center justify-center bg-muted"
                                  >
                                    <Text class="text-[11px] font-medium" style={{ color: fg() }}>
                                      {cat().label}
                                    </Text>
                                  </View>
                                  <Text class="flex-1 min-w-0 text-[12px] text-foreground">
                                    {change().description}
                                  </Text>
                                </View>
                              );
                            }}
                          </Each>
                        </View>
                      </If>
                    </View>
                  )}
                </Each>
              </Card>
            </If>

            <If when={tab() === 2}>
              <Text class="px-[4px] text-[13px] text-muted-foreground">
                循迹基于以下开源项目构建，感谢原作者们的贡献。单击条目可打开项目主页。
              </Text>
              <Card>
                <Each of={LICENSE_ROWS} key={(row) => row.name}>
                  {(row) => (
                    <View
                      class="min-h-[64px] px-[16px] py-[12px] flex-row items-center gap-[12px] border-b border-border hover:bg-muted"
                      role="button"
                      accessibilityLabel={`打开 ${row().name} 主页`}
                      onPress={() => void openUrl(row().homepage)}
                    >
                      <View class="flex-1 min-w-0 flex-col gap-[2px]">
                        <Text class="text-[14px] font-medium text-foreground">{row().name}</Text>
                        <Text class="text-[12px] text-primary line-clamp-1">
                          {row().homepage.replace(/^https?:\/\//, "")}
                        </Text>
                      </View>
                      <View class="h-[20px] px-[8px] rounded-[4px] bg-muted items-center justify-center">
                        <Text class="text-[11px] font-medium text-muted-foreground">
                          {row().license}
                        </Text>
                      </View>
                    </View>
                  )}
                </Each>
              </Card>
            </If>

            <If when={tab() === 3}>
              <View class="flex-row items-center gap-[8px]">
                <View class="w-[260px]">
                  <TextField
                    size="sm"
                    placeholder="筛选组件（名称/许可/用途）"
                    accessibilityLabel="筛选开源组件"
                    value={componentsQuery()}
                    onChange={(e) => componentsQuery.set(e.value)}
                  />
                </View>
                <Button
                  size="sm"
                  onPress={() => componentsAsc.set(!componentsAsc())}
                >
                  {componentsAsc() ? "名称 A→Z" : "名称 Z→A"}
                </Button>
                <Text class="text-[12px] text-muted-foreground">{filteredComponents().length} 项</Text>
              </View>
              <Card>
                <If when={ossComponents().length === 0}>
                  <View class="p-[12px] flex-row items-center gap-[8px]">
                    <Spinner size={14} />
                    <UiText textType="body2" tone="muted">
                      开源组件清单加载中…
                    </UiText>
                  </View>
                </If>
                <If when={ossComponents().length > 0 && filteredComponents().length === 0}>
                  <View class="p-[16px]">
                    <Text class="text-[14px] text-muted-foreground">没有匹配的组件</Text>
                  </View>
                </If>
                <Each of={filteredComponents()} key={(item) => `${item.name}@${item.version}`}>
                  {(item) => {
                    const key = `${item().name}@${item().version}`;
                    const expanded = () => expandedComponent() === key;
                    const link = () => item().homepage ?? item().repository ?? "";
                    return (
                      <View class="flex-col border-b border-border">
                        <View
                          class="px-[16px] py-[10px] flex-row items-center gap-[8px] hover:bg-muted"
                          role="button"
                          accessibilityLabel={`${item().name} 详情`}
                          onPress={() => expandedComponent.set(expanded() ? null : key)}
                        >
                          <View class="flex-1 min-w-0 flex-col gap-[2px]">
                            <Text class="text-[13px] font-medium text-foreground">
                              {item().name} <Text class="text-[12px] text-muted-foreground">{item().version}</Text>
                            </Text>
                            <Text class="text-[12px] text-muted-foreground line-clamp-1">
                              {item().description}
                            </Text>
                          </View>
                          <Text class="text-[12px] text-muted-foreground">{item().license}</Text>
                          <Icon name={expanded() ? "ChevronDown" : "ChevronRight"} size="xs" />
                        </View>
                        <If when={expanded()}>
                          <View class="px-[16px] pb-[12px] flex-col gap-[6px]">
                            <Text class="text-[12px] text-muted-foreground">
                              许可证：{item().license}
                              {link() !== "" ? ` · ${link()}` : ""}
                            </Text>
                            <View class="flex-row items-center gap-[8px]">
                              <Button
                                size="sm"
                                variant="ghost"
                                disabled={link() === ""}
                                onPress={() => {
                                  if (link() !== "") void openUrl(link());
                                }}
                              >
                                打开主页
                              </Button>
                              <Button
                                size="sm"
                                variant="ghost"
                                disabled={link() === ""}
                                onPress={() => {
                                  if (link() === "") return;
                                  void Clipboard.writeText(link()).then(() => showToast("链接已复制"));
                                }}
                              >
                                复制链接
                              </Button>
                            </View>
                          </View>
                        </If>
                      </View>
                    );
                  }}
                </Each>
              </Card>
            </If>
          </View>
        </View>
      </ScrollArea>
    </View>
  );
}
