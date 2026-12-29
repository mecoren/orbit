// Spinner 原语几何口径：HyperOS / Miuix InfiniteProgressIndicator（与移动端
// orbit_spinner.dart 同源）的比例锁定。
// vitest 为 node 环境（vitest.config.ts），组件渲染由 e2e 覆盖，这里只校验纯数据。
import { describe, expect, it } from "vitest";

import { SPINNER_GEOMETRY } from "./spinner";

describe("SPINNER_GEOMETRY", () => {
  const { viewBox, strokeWidth, dotRadius, dotCenterY } = SPINNER_GEOMETRY;
  const radius = (viewBox - strokeWidth) / 2;
  const orbit = viewBox / 2 - dotCenterY;

  it("描边宽度按边长 8% 推导", () => {
    expect(strokeWidth).toBeCloseTo(viewBox * 0.08, 6);
  });

  it("绕行点半径按边长 10% 推导（HyperOS 口径）", () => {
    expect(dotRadius).toBeCloseTo(viewBox * 0.10, 6);
  });

  it("点心落在 12 点方向，轨道半径 = 环半径 − 2×点半径", () => {
    expect(dotCenterY).toBeLessThan(viewBox / 2);
    expect(orbit).toBeCloseTo(radius - 2 * dotRadius, 6);
  });

  it("点与外环不重叠（点不压环描边）", () => {
    expect(orbit + dotRadius).toBeLessThan(radius - strokeWidth / 2);
  });
});
