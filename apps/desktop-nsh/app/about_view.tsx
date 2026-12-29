// 独立关于视图：应用信息与更新、开源组件、更新日志（设置页不再包含关于分区）。
import { appInfo, Clipboard, effect, platform, signal, Text, View } from "nsh";
import { Button, Card, ScrollArea, SettingsTitle, Spinner, UiText } from "./kit";
import { checkForUpdate, promptForUpdate } from "nsh/updater";
import { resolveReleaseFallbackUrl } from "./update_fallback";
import {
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
  const checking = signal(false);
  const updateText = signal("");
  effect(() => {
    void loadChangelog();
    void loadOssComponents();
    void loadRuntimeInfo();
  });
  return (
    <ScrollArea testID="about-scroll" class="flex-1 min-h-0">
      <View class="w-full flex-col items-center">
        <View class="w-full max-w-[1000px] px-[24px] py-[24px] flex-col gap-[16px]">
          <View class="flex-col gap-[6px]">
            <SettingsTitle text="关于" />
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
              <Row
                title="许可证"
                summary={`${ORBIT_LICENSE} License · 第三方开源组件许可见下方清单`}
              />
              <View class="h-[48px] flex-row items-center gap-[8px] px-[12px] border-t border-border">
                <Button
                  size="sm"
                  disabled={checking()}
                  onPress={async () => {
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
                  }}
                >
                  检查更新
                </Button>
                <Text class="text-[12px] text-muted-foreground">{updateText()}</Text>
              </View>
            </Card>
            <SettingsTitle text="开源组件" />
            <Card>
              <If when={ossComponents().length === 0}>
                <View class="p-[12px] flex-row items-center gap-[8px]">
                  <Spinner size={14} />
                  <UiText textType="body2" tone="muted">
                    开源组件清单加载中…
                  </UiText>
                </View>
              </If>
              <ScrollArea class="max-h-[320px] w-full">
                <View class="flex-col">
                  <Each of={ossComponents()} key={(item) => `${item.name}@${item.version}`}>
                    {(item) => (
                      <View class="px-[12px] py-[8px] flex-row items-center gap-[8px] border-b border-border">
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
                </View>
              </ScrollArea>
            </Card>
            <SettingsTitle text="更新日志" />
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
                  <View class="px-[12px] py-[10px] flex-col gap-[4px] border-b border-border">
                    <View class="flex-row items-center gap-[8px]">
                      <Text class="text-[15px] font-semibold text-foreground">
                        {`v${entry().version}`}
                      </Text>
                      <Text class="text-[12px] text-muted-foreground">{entry().date}</Text>
                    </View>
                    <Text class="text-[12px] text-muted-foreground">{entry().summary}</Text>
                    <Each of={entry().changes} key={(change) => change.description}>
                      {(change) => (
                        <Text class="text-[12px] text-foreground">{`· ${change().description}`}</Text>
                      )}
                    </Each>
                  </View>
                )}
              </Each>
            </Card>
          </View>
        </View>
      </View>
    </ScrollArea>
  );
}
