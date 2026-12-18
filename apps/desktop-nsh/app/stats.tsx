// 统计页：总览卡 / 连续完成 / 年度热力图 / 项目·优先级·星期分布（stats.aggregate 单次往返）。
import { Text, View } from "nsh";
import { Button, Card, UiText, ProgressIndicator, ScrollArea, SmallTitle } from "./kit";
import { loadStats, stats, statsLoading, statsYear } from "./store";
import type { StatsAggregate } from "./types";
import { PRIORITY_LABEL } from "./format";

const WEEKDAY_LABELS = ["一", "二", "三", "四", "五", "六", "日"];

// 首次进入统计页拉一次聚合；切年份走按钮显式 loadStats。
let statsLoaded = false;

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

function countOf(data: StatsAggregate, date: string): number {
  return data.heatmap.cells.find((cell) => cell.date === date)?.count ?? 0;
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

function DistributionBar(props: { label: string; done: number; pending: number; color?: string | null }) {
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
      <ProgressIndicator variant="linear" value={ratio} />
    </View>
  );
}

export function StatsView() {
  const data = () => stats();
  const max = () =>
    Math.max(1, ...(data()?.heatmap.cells.map((cell) => cell.count) ?? [1]));

  if (!statsLoaded) {
    statsLoaded = true;
    void loadStats();
  }

  return (
    <ScrollArea class="flex-1 min-h-0">
      <View class="p-[16px] flex-col gap-[12px] max-w-[960px]">
        <If when={statsLoading() && data() == null}>
          <UiText textType="body2" tone="muted">
            正在聚合统计…
          </UiText>
        </If>

        <If when={data() != null}>
          <SmallTitle text="总览" />
          <View class="flex-row flex-wrap gap-[8px]">
            <StatCard label="全部任务" value={data()?.overview.total ?? 0} />
            <StatCard label="未完成" value={data()?.overview.pending ?? 0} />
            <StatCard label="已完成" value={data()?.overview.done ?? 0} tint="#1a9e6f" />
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
                    onPress={() => void loadStats(year())}
                  >
                    {year()}
                  </Button>
                )}
              </Each>
            </View>
          </View>
          <Card>
            <View class="p-[12px] flex-col gap-[6px]">
              <UiText textType="body2" tone="muted">
                {data()?.heatmap.start_date} → {data()?.heatmap.end_date}
              </UiText>
              <View class="flex-row gap-[3px]">
                <View class="w-[18px] flex-col gap-[3px] pt-[0px]">
                  <Each of={WEEKDAY_LABELS} key={(label) => label}>
                    {(label) => (
                      <View class="h-[10px] items-end pr-[2px]">
                        <Text class="text-[8px] text-muted-foreground">{label()}</Text>
                      </View>
                    )}
                  </Each>
                </View>
                <Each of={heatmapColumns(data()!)} key={(column) => column.join("|")}>
                  {(column) => (
                    <View class="flex-col gap-[3px]">
                      <Each of={column()} key={(date) => date ?? "pad"}>
                        {(date) =>
                          date() != null ? (
                            <View
                              class={`w-[10px] h-[10px] rounded-[2px] ${heatColor(countOf(data()!, date()!), max())}`}
                            />
                          ) : (
                            <View class="w-[10px] h-[10px]" />
                          )
                        }
                      </Each>
                    </View>
                  )}
                </Each>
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
                          Math.round(
                            (row().done_count /
                              Math.max(1, ...(data()?.by_weekday.map((r) => r.done_count) ?? [1]))) *
                              240,
                          ),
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
      </View>
    </ScrollArea>
  );
}
