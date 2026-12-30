// 独立关于视图（GPUI 1:1 信息架构）：208 左导航 + 四标签（应用信息/更新日志/开源许可/开源组件）。
import { appInfo, Clipboard, effect, platform, signal, Text, token, View } from "nsh";
import { Button, Card, Icon, ScrollArea, SettingsTitle, Spinner, UiText } from "./kit";
import { checkForUpdate, promptForUpdate } from "nsh/updater";
import { resolveReleaseFallbackUrl } from "./update_fallback";
import {
  changelogCountsText,
  databaseModeDetail,
  databaseModeLabel,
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

function Row(props: { title: string; summary?: string; children?: unknown }) {
  return (
    <View class="min-h-[68px] py-[10px] flex-row items-center gap-[10px] px-[16px]">
      <View class="flex-1 min-w-0 flex-col">
        <Text class="text-[15px] text-foreground">{props.title}</Text>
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
              <Card>
                <View class="p-[12px] flex-col gap-[4px] border-b border-border">
                  <UiText textType="body2">
                    {info.name ?? "Orbit"} · {info.version ?? ""} ({info.build ?? 0})
                  </UiText>
                  <Text class="text-[12px] text-muted-foreground">
                    {NSH_SHELL_LABEL} · 本地优先 · 无账号 · 无遥测
                  </Text>
                  <Text class="text-[12px] text-muted-foreground">
                    {info.development ? "开发构建" : "发布构建"} ·{" "}
                    {platformArchLabel(runtimeInfo()?.platform ?? platform.name, runtimeInfo()?.arch)} ·
                    许可证 {ORBIT_LICENSE}
                  </Text>
                </View>
                <Row title="数据库模式" summary={databaseModeDetail(runtimeInfo()?.encrypted)}>
                  <Text class="text-[12px] text-muted-foreground">
                    {databaseModeLabel(runtimeInfo()?.encrypted)}
                  </Text>
                </Row>
                <Row title="技术栈" summary={ORBIT_STACK_LABEL} />
                <Row title="许可证" summary={`${ORBIT_LICENSE} License · 第三方开源组件许可见左导航「开源许可」`}>
                  <Text class="text-[12px] text-muted-foreground">MIT</Text>
                </Row>
                <View class="h-[48px] flex-row items-center gap-[8px] px-[16px] border-t border-border">
                  <Button size="sm" disabled={checking()} onPress={() => void checkUpdate()}>
                    检查更新
                  </Button>
                  <Text class="text-[12px] text-muted-foreground">{updateText()}</Text>
                </View>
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
                        <If when={entry().version === (changelog()[0]?.version ?? "")}>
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
                            {(change) => (
                              <Text class="text-[12px] text-foreground">
                                {`· ${change().description}`}
                              </Text>
                            )}
                          </Each>
                        </View>
                      </If>
                    </View>
                  )}
                </Each>
              </Card>
            </If>

            <If when={tab() === 2}>
              <Card>
                <Row title="循迹（Orbit）" summary={`${ORBIT_LICENSE} License · © 2026 Orbit Authors`} />
                <Row title="Native Shell（nsh）" summary="Apache-2.0 · 原生界面与窗口承载" />
                <Row title="Rust / orbit-core 依赖" summary="各第三方组件许可证见「开源组件」标签" />
              </Card>
            </If>

            <If when={tab() === 3}>
              <Card>
                <If when={ossComponents().length === 0}>
                  <View class="p-[12px] flex-row items-center gap-[8px]">
                    <Spinner size={14} />
                    <UiText textType="body2" tone="muted">
                      开源组件清单加载中…
                    </UiText>
                  </View>
                </If>
                <Each of={ossComponents()} key={(item) => `${item.name}@${item.version}`}>
                  {(item) => (
                    <View class="px-[16px] py-[8px] flex-row items-center gap-[8px] border-b border-border">
                      <View class="flex-1 min-w-0 flex-col">
                        <Text class="text-[13px] text-foreground">
                          {item().name} {item().version}
                        </Text>
                        <Text class="text-[12px] text-muted-foreground line-clamp-1">
                          {item().description}
                        </Text>
                      </View>
                      <Text class="text-[12px] text-muted-foreground">{item().license}</Text>
                    </View>
                  )}
                </Each>
              </Card>
            </If>
          </View>
        </View>
      </ScrollArea>
    </View>
  );
}
