// 可复用日期/日期时间选择器（对齐 Tauri DatePicker 的日历 + 时刻 + 快捷档）：
// 任意日期时刻可改；「今天/明天」快捷档；清除走 null。详情截止/开始共用同一原语。
import { linkedSignal, Text, View } from "nsh";
import { Button, Dialog, IconButton, TextField } from "./kit";
import { DAY, localDayZero } from "./format";

const WEEKDAYS = ["一", "二", "三", "四", "五", "六", "日"];

function pad2(value: number): string {
  return String(value).padStart(2, "0");
}

function ymd(date: Date): string {
  return `${date.getFullYear()}-${pad2(date.getMonth() + 1)}-${pad2(date.getDate())}`;
}

function monthCells(year: number, month: number): (Date | null)[] {
  const first = new Date(year, month, 1);
  const lead = (first.getDay() + 6) % 7;
  const cells: (Date | null)[] = [];
  for (let i = 0; i < lead; i += 1) cells.push(null);
  const daysInMonth = new Date(year, month + 1, 0).getDate();
  for (let day = 1; day <= daysInMonth; day += 1) cells.push(new Date(year, month, day));
  while (cells.length % 7 !== 0) cells.push(null);
  while (cells.length < 42) cells.push(null);
  return cells;
}

function parseTimeText(raw: string): { hour: number; minute: number } | null {
  const match = /^(\d{1,2}):(\d{2})$/.exec(raw.trim());
  if (!match) return null;
  const hour = Number(match[1]);
  const minute = Number(match[2]);
  if (hour > 23 || minute > 59) return null;
  return { hour, minute };
}

/** 日期/日期时间选择弹层（始终挂载，open 切换；Dialog 约束见 kit）。 */
export function DatePickerDialog(props: {
  open: boolean;
  title?: string;
  testID?: string;
  /** 当前值（毫秒）；null = 未设置 */
  value: number | null;
  withTime?: boolean;
  /** 未设值时的默认时刻 */
  defaultHour?: number;
  defaultMinute?: number;
  /** 是否提供「清除」快捷档 */
  clearable?: boolean;
  onOpenChange: (open: boolean) => void;
  onPick: (ms: number | null) => void;
}) {
  const cursor = linkedSignal(() => {
    props.open;
    props.value;
    const base = props.value != null ? new Date(props.value) : new Date();
    return { year: base.getFullYear(), month: base.getMonth() };
  });
  const pickedDay = linkedSignal(() => {
    props.open;
    return localDayZero(props.value ?? Date.now());
  });
  const timeText = linkedSignal(() => {
    props.open;
    props.value;
    if (props.withTime !== true) return "";
    if (props.value != null) {
      const d = new Date(props.value);
      return `${pad2(d.getHours())}:${pad2(d.getMinutes())}`;
    }
    return `${pad2(props.defaultHour ?? 18)}:${pad2(props.defaultMinute ?? 0)}`;
  });

  const shiftMonth = (delta: number) => {
    const next = new Date(cursor().year, cursor().month + delta, 1);
    cursor.set({ year: next.getFullYear(), month: next.getMonth() });
  };

  const confirm = () => {
    const day = localDayZero(pickedDay());
    if (props.withTime === true) {
      const parsed =
        parseTimeText(timeText()) ?? {
          hour: props.defaultHour ?? 18,
          minute: props.defaultMinute ?? 0,
        };
      const next = new Date(day);
      next.setHours(parsed.hour, parsed.minute, 0, 0);
      props.onPick(next.getTime());
    } else {
      props.onPick(day);
    }
    props.onOpenChange(false);
  };

  const clear = () => {
    props.onPick(null);
    props.onOpenChange(false);
  };

  const pickQuickDay = (offsetDays: number) => {
    pickedDay.set(localDayZero(Date.now()) + offsetDays * DAY);
    const d = new Date(Date.now() + offsetDays * DAY);
    cursor.set({ year: d.getFullYear(), month: d.getMonth() });
  };

  return (
    <Dialog
      open={props.open}
      testID={props.testID ?? "date-picker-dialog"}
      title={props.title ?? "选择日期"}
      cancelText="取消"
      confirmText="确定"
      onOpenChange={(event) => props.onOpenChange(event.open)}
      onConfirm={confirm}
    >
      <View class="flex-col gap-[8px]">
        <View class="flex-row items-center justify-between">
          <IconButton
            icon="ChevronLeft"
            size="xs"
            accessibilityLabel="上个月"
            onPress={() => shiftMonth(-1)}
          />
          <Text class="text-[15px] font-semibold text-foreground">
            {cursor().year}年{cursor().month + 1}月
          </Text>
          <IconButton
            icon="ChevronRight"
            size="xs"
            accessibilityLabel="下个月"
            onPress={() => shiftMonth(1)}
          />
        </View>
        <View class="flex-row">
          <Each of={WEEKDAYS} key={(label) => label}>
            {(label) => (
              <Text class="flex-1 text-center text-[12px] text-muted-foreground">{label()}</Text>
            )}
          </Each>
        </View>
        <View class="flex-col gap-[4px]">
          <Each of={[0, 1, 2, 3, 4, 5]} key={(row) => row}>
            {(row) => (
              <View class="flex-row gap-[4px]">
                <Each
                  of={monthCells(cursor().year, cursor().month).slice(row() * 7, row() * 7 + 7)}
                  key={(date, index) => (date ? ymd(date) : `picker-pad-${row()}-${index}`)}
                >
                  {(date) => {
                    if (date() == null) return <View class="flex-1 h-[30px]" />;
                    const dayMs = localDayZero(date()!.getTime());
                    const selected = () => dayMs === pickedDay();
                    const isToday = () => dayMs === localDayZero(Date.now());
                    return (
                      <View
                        testID={`picker-day-${ymd(date()!)}`}
                        class={
                          selected()
                            ? "flex-1 h-[30px] items-center justify-center rounded-[10px] bg-primary"
                            : isToday()
                              ? "flex-1 h-[30px] items-center justify-center rounded-[10px] border border-primary"
                              : "flex-1 h-[30px] items-center justify-center rounded-[10px] hover:bg-muted active:bg-muted"
                        }
                        role="button"
                        accessibilityLabel={`选择 ${date()!.getMonth() + 1}月${date()!.getDate()}日`}
                        accessibilityState={{ selected: selected() }}
                        onPress={() => pickedDay.set(dayMs)}
                      >
                        <Text
                          class={
                            selected()
                              ? "text-[12px] font-semibold text-primary-foreground"
                              : "text-[12px] text-foreground"
                          }
                        >
                          {date()!.getDate()}
                        </Text>
                      </View>
                    );
                  }}
                </Each>
              </View>
            )}
          </Each>
        </View>
        <View class="flex-row items-center gap-[6px]">
          <Button size="xs" onPress={() => pickQuickDay(0)}>
            今天
          </Button>
          <Button size="xs" onPress={() => pickQuickDay(1)}>
            明天
          </Button>
          <Button size="xs" onPress={() => pickQuickDay(7)}>
            下周
          </Button>
          <View class="flex-1" />
          {props.clearable === true ? (
            <Button size="xs" variant="destructive" onPress={clear}>
              清除
            </Button>
          ) : null}
        </View>
        {props.withTime === true ? (
          <TextField
            label="时间"
            size="sm"
            placeholder="HH:mm"
            accessibilityLabel="时间（HH:mm）"
            value={timeText()}
            onChange={(event) => timeText.set(event.value)}
          />
        ) : null}
      </View>
    </Dialog>
  );
}
