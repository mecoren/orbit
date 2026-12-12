// 无头验收：壳层首屏 + 经 orbit-core 桥新建任务（ORBIT_DATA_DIR 指向临时库）。
import { expect, open, test } from "nsh/test";

test("boots the Orbit shell", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 832 });
  await app.waitFor("text:今天");
  expect(app.texts()).toContain("Orbit");
  expect(app.texts()).toContain("收件箱");
  expect(app.texts()).toContain("全部任务");
});

test("creates a task through the core bridge", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 832 });
  await app.waitFor("text:今天");

  await app.press("label:新建任务");
  await app.waitFor("text:创建");

  const title = `NSH 验收任务 ${Date.now()}`;
  await app.type("label:任务标题", title);
  await app.press("text:创建");

  // 新建后详情自动打开；输入框里的值即 core 落库后的标题。
  await app.waitFor("label:任务标题", { timeout: 15000 });
  expect(app.value("label:任务标题")).toBe(title);

  // 切到「全部任务」，列表应出现同一行（无日期分组）。
  await app.press("text:全部任务");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  expect(app.texts()).toContain(title);
});

test("quick-adds in the current view", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 832 });
  await app.waitFor("text:今天");

  const title = `快捷任务 ${Date.now()}`;
  await app.type("label:快速添加", title);
  await app.submit("label:快速添加");
  await app.waitFor(`text:${title}`, { timeout: 15000 });
  expect(app.texts()).toContain(title);
});

test("switches list layouts", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 832 });
  await app.waitFor("text:今天");

  await app.press("label:更多操作");
  await app.waitFor("text:看板");
  await app.press("text:看板");
  await app.waitFor("text:未开始");

  await app.press("label:更多操作");
  await app.press("text:列表");
  await app.waitFor("text:添加任务，回车创建");
});

test("creates a project from the sidebar", async () => {
  const app = await open("./App.tsx", { width: 1280, height: 832 });
  await app.waitFor("text:今天");

  const name = `项目 ${Date.now()}`;
  await app.press("label:新建项目");
  await app.waitFor("label:项目名称");
  await app.type("label:项目名称", name);
  await app.press("text:创建");
  await app.waitFor(`text:${name}`, { timeout: 15000 });
  expect(app.texts()).toContain(name);

  await app.press(`text:${name}`);
  await app.waitFor(`text:${name}`);
});
