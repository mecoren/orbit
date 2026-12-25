// 快照刷新合并器：并发/连续 refresh 共用一个在途请求，期间的新请求合并为一次尾随刷新。
// 所有调用方等待同一个 Promise（包含尾随刷新），保证写后读到的仍是收敛后的状态。

export function createRefreshCoalescer(
  run: (detail: boolean) => Promise<void>,
): (detail?: boolean) => Promise<void> {
  let inFlight: Promise<void> | null = null;
  let pending = false;
  let pendingDetail = false;

  const start = (detail: boolean): Promise<void> => {
    const loop = async () => {
      let wantDetail = detail;
      do {
        pending = false;
        pendingDetail = false;
        await run(wantDetail);
        wantDetail = pendingDetail;
      } while (pending);
    };
    const promise = loop().finally(() => {
      if (inFlight === promise) inFlight = null;
      // 极端竞态：尾随标志在 finally 前刚被置位且没有循环接住时，保证还有一次收敛。
      if (pending) {
        pending = false;
        const nextDetail = pendingDetail;
        pendingDetail = false;
        void start(nextDetail);
      }
    });
    inFlight = promise;
    return promise;
  };

  return (detail = true) => {
    if (inFlight != null) {
      pending = true;
      pendingDetail = pendingDetail || detail;
      return inFlight;
    }
    return start(detail);
  };
}
