// 统计页：总览卡 / 连续完成 / 年度热力图 / 项目·优先级·星期分布（stats.aggregate 单次往返）。
import { computed, effect, Text, token, untracked, View } from "nsh";
import { Button, Card, UiText, ProgressIndicator, ScrollArea, SmallTitle } from "./kit";
import { loadStats, stats, statsError, statsLoading, statsYear } from "./store";
import type { StatsAggregate } from "./types";
import { PRIORITY_LABEL } from "./format";

const WEEKDAY_LABELS = ["一", "二", "三", "四", "五", "六", "日"];

/** 热力图 7 行 × N 列：把逐日 cells 按周一切齐补空。 */
function heatmapColumns(data: StatsAggregate): (string | null)[][] {
  const cells = data.heatmap.cells;
  if (cells.length === 0) return [];
  const first = new Date(`${cells[0].date}T00:00:00`).getDay();
  const lead = (first + 6) % 7;
  const flat: (string | null)[] = [];
  for (let i = 0; i < lead; i += 1) flat.push(null);
  for (const cell of cells) flat.push(cell.date);
  const columns: (string | null)[][] = [];
  for (let i = 0; i < flat.length; i += 7) {
    columns.push(flat.slice(i, i + 7));
  }
  return columns;
}

function heatColor(count: number, max: number): string {
  if (count === 0) return "bg-muted";
  const ratio = max <= 0 ? 0 : count / max;
  if (ratio > 0.75) return "bg-primary";
  if (ratio > 0.5) return "bg-primary/70";
  if (ratio > 0.25) return "bg-primary/45";
  return "bg-primary/25";
}

function StatCard(props: { label: string; value: number; tint?: string }) {
  return (
    <View class="flex-1 min-w-[120px] flex-col gap-[2px] p-[14px] rounded-[26px] bg-card border border-border shadow-[0_8px_18px_rgba(17,17,20,0.05)]">
      <Text class="text-[12px] text-muted-foreground">{props.label}</Text>
      <Text class="text-[24px] font-semibold" style={props.tint ? { color: props.tint } : {}}>
        {props.value}
      </Text>
    </View>
  );
}

function DistributionBar(props: {
  label: string;
  done: number;
  pending: number;
  color?: string | null;
}) {
  const total = props.done + props.pending;
  const ratio = total === 0 ? 0 : Math.round((props.done / total) * 100);
  return (
    <View class="flex-col gap-[3px] py-[3px]">
      <View class="flex-row items-center gap-[6px]">
        <If when={(props.color ?? "") !== ""}>
          <View class="w-[8px] h-[8px] rounded-full" style={{ backgroundColor: props.color! }} />
        </If>
        <Text class="flex-1 text-[12px] text-foreground">{props.label}</Text>
        <Text class="text-[12px] text-muted-foreground">
          {props.done}/{total} · {ratio}%
        </Text>
      </View>
      <ProgressIndicator variant="linear" value={total === 0 ? 0 : props.done / total} />
    </View>
  );
}

export function StatsView() {
  const data = () => stats();
  effect(() => {
    // 进入统计页拉一次（untracked：loadStats 会写 statsYear，避免自触发）。
    untracked(() => void loadStats());
  });
  // 派生缓存：heatmap 查找/列/最大值与星期最大条只随 data 变化重建。
  const heatmapIndex = computed(() => {
    const map = new Map<string, number>();
    for (const cell of data()?.heatmap.cells ?? []) map.set(cell.date, cell.count);
    return map;
  });
  const heatmapMax = computed(() => {
    let max = 1;
    for (const count of heatmapIndex().values()) {
      if (count > max) max = count;
    }
    return max;
  });
  const heatmapCols = computed(() => {
    const rows = data();
    return rows ? heatmapColumns(rows) : [];
  });
  const weekdayMax = computed(() => {
    let max = 1;
    for (const row of data()?.by_weekday ?? []) {
      if (row.done_count > max) max = row.done_count;
    }
    return max;
  });
  const isEmpty = () => data() != null && data()!.overview.total === 0;

  return (
    <ScrollArea class="flex-1 min-h-0" testID="stats-scroll">
      <View class="p-[16px] flex-col gap-[12px] max-w-[960px]">
        <If when={statsLoading() && data() == null}>
          <View class="flex-row items-center gap-[8px]">
            <ProgressIndicator variant="infinite" class="w-[120px]" />
            <UiText textType="body2" tone="muted">
              正在聚合统计…
            </UiText>
          </View>
        </If>

        <If when={statsError() !== "" && data() == null}>
          <Card>
            <View class="p-[16px] flex-col items-start gap-[8px]">
              <Text class="text-[15px] font-semibold text-foreground">统计加载失败</Text>
              <Text class="text-[13px] text-muted-foreground">{statsError()}</Text>
              <Button size="sm" variant="primary" onPress={() => void loadStats(statsYear())}>
                重试
              </Button>
            </View>
          </Card>
        </If>

        <If when={data() != null}>
          <If when={isEmpty()}>
            <Card>
              <View class="p-[20px] items-center gap-[6px]">
                <Text class="text-[17px] font-semibold text-foreground">还没有可统计的任务</Text>
                <Text class="text-[13px] text-muted-foreground">
                  先创建并完成一些任务，这里会出现热力图与分布
                </Text>
              </View>
            </Card>
          </If>
          <If when={!isEmpty()}>
            <View class="flex-row items-center justify-between">
              <SmallTitle text="总览" />
              <If when={statsLoading()}>
                <Text class="text-[12px] text-muted-foreground">更新中…</Text>
              </If>
            </View>
            <View class="flex-row flex-wrap gap-[8px]">
              <StatCard label="全部任务" value={data()?.overview.total ?? 0} />
              <StatCard label="未完成" value={data()?.overview.pending ?? 0} />
              <StatCard
                label="已完成"
                value={data()?.overview.done ?? 0}
                tint={token("jade")}
              />
              <StatCard label="近 7 天完成" value={data()?.overview.done_last_7d ?? 0} />
              <StatCard label="近 30 天完成" value={data()?.overview.done_last_30d ?? 0} />
            </View>

            <SmallTitle text="连续完成" />
            <Card>
              <View class="p-[12px] flex-row items-center gap-[16px]">
                <View class="flex-col gap-[2px]">
                  <Text class="text-[24px] font-semibold text-primary">
                    {data()?.streak.current ?? 0}
                  </Text>
                  <Text class="text-[12px] text-muted-foreground">当前连续天数</Text>
                </View>
                <View class="flex-col gap-[2px]">
                  <Text class="text-[24px] font-semibold text-foreground">
                    {data()?.streak.best ?? 0}
                  </Text>
                  <Text class="text-[12px] text-muted-foreground">历史最长</Text>
                </View>
                <View class="flex-1" />
                <UiText textType="body2" tone="muted">
                  {data()?.streak.done_today ? "今天已完成任务" : "今天还没有完成记录"}
                </UiText>
              </View>
            </Card>

            <View class="flex-row items-center justify-between">
              <SmallTitle text="完成热力图" />
              <View class="flex-row items-center gap-[6px]">
                <Button size="sm" onPress={() => void loadStats(statsYear())}>
                  刷新
                </Button>
                <Each of={data()?.available_years ?? []} key={(year) => year}>
                  {(year) => (
                    <Button
                      size="sm"
                      variant={statsYear() === year() ? "primary" : "default"}
                      selected={statsYear() === year()}
                      onPress={() => void loadStats(year())}
                    >
                      {year()}
                    </Button>
                  )}
                </Each>
              </View>
            </View>
            <Card>
              <View class="p-[12px] flex-col gap-[8px]">
                <UiText textType="body2" tone="muted">
                  {data()?.heatmap.start_date} → {data()?.heatmap.end_date}
                </UiText>
                <ScrollArea orientation="horizontal" class="w-full">
                  <View class="flex-row gap-[3px]">
                    <View class="w-[24px] flex-col gap-[3px] pt-[0px]">
                      <Each of={WEEKDAY_LABELS} key={(label) => label}>
                        {(label) => (
                          <View class="h-[10px] items-end pr-[2px]">
                            <Text class="text-[12px] leading-[10px] text-muted-foreground">
                              {label()}
                            </Text>
                          </View>
                        )}
                      </Each>
                    </View>
                    <Each of={heatmapCols()} key={(column) => column.join("|")}>
                      {(column) => (
                        <View class="flex-col gap-[3px]">
                          <Each of={column()} key={(date) => date ?? "pad"}>
                            {(date) => (
                              <If when={date() != null} else={<View class="w-[12px] h-[12px]" />}>
                                <View
                                  class={`w-[12px] h-[12px] rounded-[3px] ${heatColor(
                                    heatmapIndex().get(date()!) ?? 0,
                                    heatmapMax(),
                                  )}`}
                                  accessibilityLabel={`${date()} 完成 ${heatmapIndex().get(date()!) ?? 0} 项`}
                                />
                              </If>
                            )}
                          </Each>
                        </View>
                      )}
                    </Each>
                  </View>
                </ScrollArea>
                <View class="flex-row items-center justify-end gap-[4px]">
                  <Text class="text-[12px] text-muted-foreground">少</Text>
                  <View class="w-[10px] h-[10px] rounded-[3px] bg-muted" />
                  <View class="w-[10px] h-[10px] rounded-[3px] bg-primary/25" />
                  <View class="w-[10px] h-[10px] rounded-[3px] bg-primary/45" />
                  <View class="w-[10px] h-[10px] rounded-[3px] bg-primary/70" />
                  <View class="w-[10px] h-[10px] rounded-[3px] bg-primary" />
                  <Text class="text-[12px] text-muted-foreground">多</Text>
                </View>
              </View>
            </Card>

            <SmallTitle text="项目分布" />
            <Card>
              <View class="p-[12px] flex-col gap-[2px]">
                <If when={(data()?.by_project.length ?? 0) === 0}>
                  <UiText textType="body2" tone="muted">
                    还没有已完成任务
                  </UiText>
                </If>
                <Each of={data()?.by_project ?? []} key={(row) => row.project_uuid ?? "none"}>
                  {(row) => (
                    <DistributionBar
                      label={row().project_title ?? "未分组"}
                      done={row().done_count}
                      pending={row().pending_count}
                      color={row().project_hex_color}
                    />
                  )}
                </Each>
              </View>
            </Card>

            <SmallTitle text="优先级分布" />
            <Card>
              <View class="p-[12px] flex-col gap-[2px]">
                <Each of={data()?.by_priority ?? []} key={(row) => row.priority}>
                  {(row) => (
                    <DistributionBar
                      label={PRIORITY_LABEL[row().priority] ?? `P${row().priority}`}
                      done={row().done_count}
                      pending={row().pending_count}
                    />
                  )}
                </Each>
              </View>
            </Card>

            <SmallTitle text="星期分布" />
            <Card>
              <View class="p-[12px] flex-col gap-[2px]">
                <Each of={data()?.by_weekday ?? []} key={(row) => row.weekday}>
                  {(row) => (
                    <View class="flex-row items-center gap-[8px] py-[2px]">
                      <Text class="w-[28px] text-[12px] text-foreground">
                        {WEEKDAY_LABELS[row().weekday] ?? "?"}
                      </Text>
                      <View
                        class="h-[10px] rounded-full bg-primary/60"
                        style={{
                          width: Math.max(
                            2,
                            Math.round((row().done_count / weekdayMax()) * 240),
                          ),
                        }}
                      />
                      <Text class="text-[12px] text-muted-foreground">{row().done_count}</Text>
                    </View>
                  )}
                </Each>
              </View>
            </Card>
          </If>
        </If>
      </View>
    </ScrollArea>
  );
}
