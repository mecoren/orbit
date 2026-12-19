// 延迟提交删除（对齐 Tauri features/todo/shared/undo-delete.ts）：
// 撤销窗口内只做乐观隐藏，超时才真正落库；窗口内退出应用 = 未删除（安全方向）。
// 无后端 restore 语义时（项目删除）复用同一调度，不把壳层逻辑写进 core。

export const UNDO_DELETE_MS = 5000;

export interface TimerApi {
  setTimeout: (fn: () => void, ms: number) => unknown;
  clearTimeout: (id: unknown) => void;
}

export interface DelayedRun {
  /** 拦截待执行删除；返回 true = 确实拦截了一次 */
  cancel(): boolean;
  /** 立即执行并作废计时（卸载/退出兜底） */
  flush(): void;
}

const DEFAULT_TIMERS: TimerApi = {
  setTimeout: (fn, ms) => setTimeout(fn, ms),
  clearTimeout: (id) => clearTimeout(id as Parameters<typeof clearTimeout>[0]),
};

export function createDelayedRun(
  run: () => Promise<unknown> | unknown,
  delayMs: number,
  timers: TimerApi = DEFAULT_TIMERS,
): DelayedRun {
  let cancelled = false;
  let ran = false;
  const fire = () => {
    if (!cancelled && !ran) {
      ran = true;
      void run();
    }
  };
  const id = timers.setTimeout(fire, delayMs);
  return {
    cancel() {
      if (cancelled || ran) return false;
      cancelled = true;
      timers.clearTimeout(id);
      return true;
    },
    flush() {
      if (cancelled || ran) return;
      cancelled = true;
      timers.clearTimeout(id);
      void run();
    },
  };
}
