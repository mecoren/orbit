// 统计页：vitals 卡 / 连续完成条 / 年度热力图 / 项目·优先级·星期分布（stats.aggregate 单次往返）。
// 结构与版式对齐 GPUI `views/stats.rs`（Arke：内容区 1000、卡片 8 圆角、11px 热力格）。
import { computed, effect, Text, token, untracked, View } from "nsh";
import { Button, Card, DropdownMenu, DropdownMenuItem, ScrollArea, Spinner, UiText } from "./kit";
import {
  counts,
  loadStats,
  projects,
  stats,
  statsError,
  statsLoading,
  statsYear,
  tasks,
  todayZero,
} from "./store";
import type { StatsAggregate } from "./types";
import { DAY, PRIORITY_LABEL } from "./format";

const WEEKDAY_LABELS = ["一", "二", "三", "四", "五", "六", "日"];
const CHART_LIGHT = ["#3482FF", "#00a28e", "#133c9a", "#7f3bf5", "#de7802"];
const CHART_DARK = ["#277AF7", "#5DAAFF", "#4CB782", "#F0BF4C", "#F2784B"];

function isDark(): boolean {
  return token("background").toLowerCase() === "#0e0e10";
}

function chartColor(index: number): string {
  return (isDark() ? CHART_DARK : CHART_LIGHT)[index] ?? token("primary");
}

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
  if (count === 0) return "bg-border";
  const ratio = max <= 0 ? 0 : count / max;
  if (ratio > 0.75) return "bg-primary";
  if (ratio > 0.5) return "bg-primary/70";
  if (ratio > 0.25) return "bg-primary/45";
  return "bg-primary/25";
}

/** 单张 vitals 卡（GPUI `vital_card`）：色点 + 名称 + 28px 数值 + 次行说明 + 迷你柱。 */
function VitalCard(props: {
  label: string;
  value: string;
  unit: string;
  sub: string;
  color: string;
  series: number[];
  danger?: boolean;
}) {
  const max = Math.max(1, ...props.series);
  const danger = props.danger === true && !/^0+$/.test(props.value);
  return (
    <View class="flex-1 min-w-0 h-[128px] flex-col gap-[4px] p-[12px] rounded-[8px] border border-border bg-card">
      <View class="flex-row items-center gap-[6px]">
        <View class="w-[6px] h-[6px] rounded-full" style={{ backgroundColor: props.color }} />
        <Text class="flex-1 text-[12px] font-medium text-muted-foreground">{props.label}</Text>
      </View>
      <View class="flex-row items-baseline gap-[4px] mt-[2px]">
        <Text
          class="text-[28px] font-semibold leading-[33.6px]"
          style={{ color: danger ? token("destructive") : token("foreground") }}
        >
          {props.value}
        </Text>
        <Text class="text-[12px] text-muted-foreground">{props.unit}</Text>
      </View>
      <Text class="text-[11px] text-muted-foreground opacity-70">{props.sub}</Text>
      <View class="flex-1 min-h-[2px]" />
      <View class="flex-row items-end gap-[3px] h-[22px] w-full">
        {props.series.map((count) => {
          const ratio = count / max;
          return (
            <View
              class="flex-1 rounded-[1px]"
              style={{
                height: 2 + ratio * 20,
                backgroundColor: props.color,
                opacity: 0.25 + ratio * 0.75,
              }}
            />
          );
        })}
      </View>
    </View>
  );
}

function CardHeader(props: { title: string; pill?: string; children?: any }) {
  return (
    <View class="flex-row items-center gap-[8px] w-full">
      <Text class="text-[15px] font-semibold text-foreground">{props.title}</Text>
      <View class="flex-1" />
      {props.pill != null ? (
        <View class="h-[20px] px-[8px] rounded-[10px] bg-muted items-center justify-center">
          <Text class="text-[11px] font-medium text-muted-foreground">{props.pill}</Text>
        </View>
      ) : null}
      {props.children}
    </View>
  );
}

function SegmentBar(props: { done: number; pending: number; color: string }) {
  const total = Math.max(1, props.done + props.pending);
  return (
    <View class="flex-1 h-[6px] rounded-[3px] overflow-hidden bg-muted flex-row">
      <View style={{ width: `${(props.done / total) * 100}%`, backgroundColor: props.color }} />
      <View
        style={{
          width: `${(props.pending / total) * 100}%`,
          backgroundColor: props.color,
          opacity: 0.28,
        }}
      />
    </View>
  );
}

function DistributionBar(props: {
  label?: string;
  done: number;
  pending: number;
  color: string;
}) {
  const total = props.done + props.pending;
  return (
    <View class="flex-row items-center gap-[8px] w-full">
      {props.label != null ? (
        <Text class="w-[112px] shrink-0 text-[12px] text-foreground truncate">{props.label}</Text>
      ) : null}
      <SegmentBar done={props.done} pending={props.pending} color={props.color} />
      <Text class="w-[64px] shrink-0 text-right text-[11px] text-muted-foreground">
        {props.done}/{total}
      </Text>
    </View>
  );
}

function priorityColor(priority: number): string {
  const light = ["#DEE0E3", "#8F959E", "#3482FF", "#7F3BF5", "#DE7802", "#D93025"];
  const dark = ["#2A2A30", "#75757D", "#5DAAFF", "#F0BF4C", "#F2784B", "#D6503A"];
  return (isDark() ? dark : light)[priority] ?? token("primary");
}

function WeekdayBars(props: { rows: { weekday: number; done_count: number }[] }) {
  const values = () => {
    const counts = [0, 0, 0, 0, 0, 0, 0];
    for (const row of props.rows) {
      if (row.weekday >= 0 && row.weekday < 7) counts[row.weekday] = row.done_count;
    }
    return counts;
  };
  const max = () => Math.max(1, ...values());
  return (
    <View class="flex-row items-end gap-[6px] h-[96px] w-full">
      {values().map((count, index) => (
        <View class="flex-1 flex-col items-center justify-end gap-[4px]">
          <Text class="text-[11px] text-muted-foreground">{count > 0 ? String(count) : ""}</Text>
          <View
            class="w-[18px] rounded-[4px]"
            style={{
              height: 8 + 72 * (count / max()),
              backgroundColor: count > 0 ? token("primary") : token("border"),
            }}
          />
          <Text class="text-[11px] text-muted-foreground">{WEEKDAY_LABELS[index]}</Text>
        </View>
      ))}
    </View>
  );
}

export function StatsView() {
  const data = () => stats();
  effect(() => {
    // 进入统计页拉一次（untracked：loadStats 会写 statsYear，避免自触发）。
    untracked(() => void loadStats());
  });
  const daily = computed(() => {
    const today = todayZero();
    const created = [0, 0, 0, 0, 0, 0, 0];
    const done = [0, 0, 0, 0, 0, 0, 0];
    let doneToday = 0;
    let overdue = 0;
    for (const task of tasks()) {
      if (task.created_at >= today - 6 * DAY) {
        const index = Math.floor((task.created_at - (today - 6 * DAY)) / DAY);
        if (index >= 0 && index < 7) created[index] += 1;
      }
      if (task.done === 0 && task.due_date != null && task.due_date < today) overdue += 1;
      if (task.done_at != null && task.done_at >= today - 6 * DAY) {
        const index = Math.floor((task.done_at - (today - 6 * DAY)) / DAY);
        if (index >= 0 && index < 7) done[index] += 1;
        if (task.done_at >= today && task.done_at < today + DAY) doneToday += 1;
      }
    }
    return { created, done, doneToday, overdue };
  });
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
  const monthLabels = computed(() => {
    const labels: { col: number; label: string }[] = [];
    heatmapCols().forEach((column, col) => {
      for (const date of column) {
        if (date != null && date.endsWith("-01")) {
          labels.push({ col, label: `${Number(date.slice(5, 7))}月` });
          break;
        }
      }
    });
    return labels;
  });
  const isEmpty = () => data() != null && data()!.overview.total === 0;
  const displayYear = () => statsYear() ?? data()?.heatmap.year ?? new Date().getFullYear();
  const years = () => data()?.available_years ?? [];
  const stepYear = (delta: number) => {
    const current = displayYear();
    const sorted = years().slice().sort((a, b) => a - b);
    const target =
      delta < 0
        ? sorted.filter((year) => year < current).pop()
        : sorted.find((year) => year > current);
    if (target != null) void loadStats(target);
  };
  const done = () => data()?.overview.done ?? 0;
  const total = () => data()?.overview.total ?? 0;
  const rate = () => (total() === 0 ? 0 : Math.round((done() / total()) * 100));
  const streakHint = () =>
    `最长 ${data()?.streak.best ?? 0} 天 · ${
      data()?.streak.done_today ? "今天已完成任务" : "今天还没有完成记录"
    }`;

  return (
    <View class="flex-1 min-h-0 flex-col">
      <View class="w-full shrink-0 flex-col gap-[4px] px-[24px] pt-[20px] pb-[16px] border-b border-border">
        <Text class="text-[24px] font-semibold text-foreground">统计</Text>
        <Text class="text-[14px] text-muted-foreground">完成趋势与分布</Text>
      </View>
      <ScrollArea class="flex-1 min-h-0" testID="stats-scroll">
        <View class="p-[24px] py-[16px] flex-col gap-[24px] max-w-[1000px]">
          <If when={statsLoading() && data() == null}>
            <View class="flex-row items-center gap-[8px]">
              <Spinner size={16} />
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
              <View class="flex-row gap-[12px] w-full">
                <VitalCard
                  label="今日"
                  value={String(counts().today)}
                  unit="项"
                  sub={`已完成 ${daily().doneToday} · 逾期 ${daily().overdue}`}
                  color={chartColor(0)}
                  series={daily().done}
                />
                <VitalCard
                  label="全部任务"
                  value={String(counts().all)}
                  unit="项"
                  sub={`未完成 ${counts().undone} · 项目 ${projects().length}`}
                  color={chartColor(3)}
                  series={daily().created}
                />
                <VitalCard
                  label="完成率"
                  value={String(rate())}
                  unit="%"
                  sub={`已完成 ${done()} · 本周 ${counts().week}`}
                  color={chartColor(1)}
                  series={daily().done}
                />
                <VitalCard
                  label="逾期"
                  value={String(daily().overdue)}
                  unit="项"
                  sub="需要尽快处理"
                  color={token("destructive")}
                  series={daily().done}
                  danger
                />
                <VitalCard
                  label="收藏"
                  value={String(counts().favorite)}
                  unit="项"
                  sub="标记为星标的关注任务"
                  color={chartColor(4)}
                  series={daily().done}
                />
              </View>

              <Card>
                <View class="px-[16px] py-[12px] flex-row items-center gap-[20px]">
                  <View class="flex-row items-baseline gap-[6px]">
                    <Text class="text-[12px] text-muted-foreground">连续完成</Text>
                    <Text class="text-[20px] font-semibold text-foreground">
                      {data()?.streak.current ?? 0} 天
                    </Text>
                    <Text class="text-[11px] text-muted-foreground opacity-70">{streakHint()}</Text>
                  </View>
                  <View class="w-[1px] h-[24px] bg-border" />
                  <View class="flex-row items-baseline gap-[6px]">
                    <Text class="text-[12px] text-muted-foreground">近 30 天完成</Text>
                    <Text class="text-[20px] font-semibold text-foreground">
                      {data()?.overview.done_last_30d ?? 0}
                    </Text>
                    <Text class="text-[11px] text-muted-foreground opacity-70">
                      近 7 天 {data()?.overview.done_last_7d ?? 0}
                    </Text>
                  </View>
                </View>
              </Card>

              <Card>
                <View class="p-[16px] flex-col gap-[12px]">
                  <CardHeader title="完成热力图">
                    <View class="flex-row items-center gap-[4px]">
                      <Button size="sm" onPress={() => stepYear(-1)}>
                        ◀
                      </Button>
                      <DropdownMenu trigger={<Button size="sm">{displayYear()} 年</Button>}>
                        {years()
                          .slice()
                          .sort((a, b) => b - a)
                          .map((year) => (
                            <DropdownMenuItem
                              checked={displayYear() === year}
                              onSelect={() => void loadStats(year)}
                            >
                              {year} 年
                            </DropdownMenuItem>
                          ))}
                      </DropdownMenu>
                      <Button size="sm" onPress={() => stepYear(1)}>
                        ▶
                      </Button>
                    </View>
                  </CardHeader>
                  <View class="flex-row gap-[6px] w-full">
                    <View class="w-[30px] flex-col gap-[2px] shrink-0">
                      {["周一", "", "周三", "", "周五", "", ""].map((label) => (
                        <View class="h-[11px] items-end justify-center pr-[2px]">
                          <Text class="text-[11px] leading-[11px] text-muted-foreground">
                            {label}
                          </Text>
                        </View>
                      ))}
                    </View>
                    <ScrollArea orientation="horizontal" class="flex-1 min-w-0">
                      <View class="flex-col gap-[6px]">
                        <View class="relative h-[14px] w-full">
                          {monthLabels().map((entry) => (
                            <Text
                              class="absolute top-0 text-[11px] text-muted-foreground"
                              style={{ left: entry.col * 13 }}
                            >
                              {entry.label}
                            </Text>
                          ))}
                        </View>
                        <View
                          class="flex-row gap-[2px]"
                          style={{ width: heatmapCols().length * 13 }}
                        >
                          {heatmapCols().map((column) => (
                            <View class="flex-col gap-[2px]">
                              <Each of={column} key={(date) => date ?? "pad"}>
                                {(date) => (
                                  <If when={date() != null} else={<View class="w-[11px] h-[11px]" />}>
                                    <View
                                      class={`w-[11px] h-[11px] rounded-[2px] ${heatColor(
                                        heatmapIndex().get(date()!) ?? 0,
                                        heatmapMax(),
                                      )}`}
                                      accessibilityLabel={`${date()} 完成 ${heatmapIndex().get(date()!) ?? 0} 项`}
                                    />
                                  </If>
                                )}
                              </Each>
                            </View>
                          ))}
                        </View>
                        <View class="flex-row items-center gap-[4px]">
                          <Text class="text-[11px] text-muted-foreground">少</Text>
                          <View class="w-[11px] h-[11px] rounded-[2px] bg-border" />
                          <View class="w-[11px] h-[11px] rounded-[2px] bg-primary/25" />
                          <View class="w-[11px] h-[11px] rounded-[2px] bg-primary/45" />
                          <View class="w-[11px] h-[11px] rounded-[2px] bg-primary/70" />
                          <View class="w-[11px] h-[11px] rounded-[2px] bg-primary" />
                          <Text class="text-[11px] text-muted-foreground">多</Text>
                        </View>
                      </View>
                    </ScrollArea>
                  </View>
                </View>
              </Card>

              <Card>
                <View class="p-[16px] flex-col gap-[12px]">
                  <CardHeader title="项目分布" pill={`${data()?.by_project.length ?? 0} 个项目`} />
                  <If when={(data()?.by_project.length ?? 0) === 0}>
                    <View class="py-[20px] items-center">
                      <Text class="text-[12px] text-muted-foreground">暂无项目分布</Text>
                    </View>
                  </If>
                  <View class="flex-col gap-[12px]">
                    {(data()?.by_project ?? []).map((row) => (
                      <View class="flex-col gap-[4px]">
                        <View class="flex-row items-center gap-[8px]">
                          <Text class="flex-1 text-[12px] text-foreground truncate">
                            {(row.project_title ?? "未分组").slice(0, 16)}
                          </Text>
                          <Text class="text-[11px] text-muted-foreground">
                            {row.done_count}/{row.done_count + row.pending_count}
                          </Text>
                        </View>
                        <SegmentBar
                          done={row.done_count}
                          pending={row.pending_count}
                          color={
                            row.project_hex_color && row.project_hex_color.trim() !== ""
                              ? row.project_hex_color
                              : token("primary")
                          }
                        />
                      </View>
                    ))}
                  </View>
                </View>
              </Card>

              <Card>
                <View class="p-[16px] flex-col gap-[12px]">
                  <CardHeader
                    title="优先级分布"
                    pill={`${(data()?.by_priority ?? []).reduce(
                      (sum, row) => sum + row.done_count + row.pending_count,
                      0,
                    )} 个任务`}
                  />
                  <If
                    when={(data()?.by_priority ?? []).every(
                      (row) => row.done_count + row.pending_count === 0,
                    )}
                  >
                    <View class="py-[20px] items-center">
                      <Text class="text-[12px] text-muted-foreground">暂无优先级分布</Text>
                    </View>
                  </If>
                  <View class="flex-col gap-[8px]">
                    {(data()?.by_priority ?? [])
                      .slice()
                      .sort((a, b) => a.priority - b.priority)
                      .map((row) => (
                        <If when={row.done_count + row.pending_count > 0}>
                          <DistributionBar
                            label={PRIORITY_LABEL[row.priority] ?? `P${row.priority}`}
                            done={row.done_count}
                            pending={row.pending_count}
                            color={priorityColor(row.priority)}
                          />
                        </If>
                      ))}
                  </View>
                </View>
              </Card>

              <Card>
                <View class="p-[16px] flex-col gap-[12px]">
                  <CardHeader
                    title="星期分布"
                    pill={`已完成 ${(data()?.by_weekday ?? []).reduce(
                      (sum, row) => sum + row.done_count,
                      0,
                    )}`}
                  />
                  <WeekdayBars rows={data()?.by_weekday ?? []} />
                </View>
              </Card>
            </If>
          </If>
        </View>
      </ScrollArea>
    </View>
  );
}
