/**
 * SyncSection — 同步与备份分区（M3，06 任务 3.2/3.3/3.4）
 *
 * 结构：
 * 1. 连接卡：WebDAV/S3 引擎切换 + 表单 + 测试连接/保存/断开
 * 2. 同步密码卡（E2E）：未设置 → 设置；已设置 → 解锁/锁定/修改 + 密钥包导出
 * 3. 同步执行卡：立即同步 + 进度事件 + 上次同步时间
 * 3b. 同步历史卡（P1-17）：增量同步成败/耗时/计数可回看（sync_history 表）
 * 3c. 同步账本卡：sync_state.json 的桶指纹与水位线（只读诊断，排障用）
 * 4. 自动备份卡：调度频率（core v4 调度器）+ 本地/云端开关 + 上次/下次时间
 * 5. 备份卡：.orfullsync 导出（可选云端副本）/ 导入恢复 / 本地历史备份列表
 * 6. 数据导出卡：明文 JSON/CSV（07 报告 #15，与 .orfullsync 加密包并列；
 *    未加密明示 + 系统保存对话框，隐私口径见 PRIVACY.md §七）
 *
 * sync-config-changed（保存/断开）→ 重挂连接与执行卡刷新配置视图。
 */
import { useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router";
import { useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import { toast } from "sonner";
import {
  CalendarClock,
  ChevronDown,
  Cloud,
  CloudUpload,
  DatabaseBackup,
  Download,
  Fingerprint,
  HardDrive,
  History,
  KeyRound,
  Lock,
  LockOpen,
  RefreshCw,
  ShieldCheck,
  Upload,
} from "lucide-react";

import { cn } from "@/lib/utils";
import { errMsg } from "@/lib/error-text";
import {
  countBuckets,
  formatClockMs,
  formatLastSynced,
  syncErrorAction,
  syncLedgerModules,
  syncResultSummary,
  type SyncLedgerModule,
} from "@/lib/sync-status";
import { Button } from "@/components/ui/button";
import { DangerousConfirmDialog } from "@/components/ui/dangerous-confirm-dialog";
import { Spinner } from "@/components/ui/spinner";
import { BackupPreviewBody, type BackupPreviewState } from "./backup-preview-body";
import { TimeHMSelect as SharedTimeHMSelect } from "@/components/business/time-hm-select";
import { formatBackupSize, formatBackupTime } from "./backup-list-format";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import {
  backupPrefsGet,
  backupPrefsSave,
  cloudSyncCancel,
  cloudSyncGetState,
  cloudSyncHistory,
  cloudSyncNow,
  fullBackupDeviceInfo,
  fullBackupExport,
  fullBackupImport,
  fullBackupListLocal,
  fullBackupListCloud,
  fullBackupPeekCloud,
  fullBackupPeekLocal,
  fullBackupRestoreCloud,
  syncConfigGet,
  syncConfigSave,
  syncCryptoChangePassword,
  syncCryptoExportBundle,
  syncCryptoForgetSession,
  syncCryptoInit,
  syncCryptoLock,
  syncCryptoStatus,
  syncCryptoUnlock,
  syncDisconnect,
  syncErrorTag,
  syncTestConnection,
  type AutoBackupFinishedEvent,
  type BackupEntryView,
  type BackupPrefs,
  type BackupScheduleType,
  type CloudBackupEntryView,
  type CsvImportPresetKey,
  type CsvImportPreviewView,
  type CsvImportStats,
  type SyncConfigView,
  type SyncCryptoStatus,
  type SyncEngineKind,
  type SyncHistoryEntry,
  type SyncStateJson,
} from "@/lib/tauri";

function SectionHeader({ title, desc }: { title: string; desc: string }) {
  return (
    <div>
      <h2 className="text-base font-semibold">{title}</h2>
      <p className="mt-0.5 text-sm text-muted-foreground">{desc}</p>
    </div>
  );
}

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

export function SyncSection() {
  // 配置保存/断开后重挂连接与执行卡（表单回读已保存值、刷新上次同步时间）
  const [version, setVersion] = useState(0);

  useEffect(() => {
    const unlisten = listen("sync-config-changed", () => {
      setVersion((v) => v + 1);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  return (
    <div className="space-y-6">
      <SectionHeader title="同步与备份" desc="E2E 加密云同步 · WebDAV / S3 · 全量备份 · 数据导出 · CSV 导入" />
      <ConnectionCard key={`conn-${version}`} />
      <SyncPasswordCard />
      <SyncRunCard key={`run-${version}`} />
      <SyncHistoryCard />
      <SyncLedgerCard />
      <AutoBackupCard />
      <BackupCard />
      <PlaintextExportCard />
      <CsvImportCard />
      <DbMaintenanceCard />
    </div>
  );
}

/* ============================ 1. 连接卡 ============================ */

function ConnectionCard() {
  const qc = useQueryClient();
  const [config, setConfig] = useState<SyncConfigView | null>(null);
  const [engine, setEngine] = useState<SyncEngineKind>("webdav");
  const [endpoint, setEndpoint] = useState("");
  const [bucket, setBucket] = useState("");
  const [region, setRegion] = useState("");
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [basePath, setBasePath] = useState("orbit");
  const [interval, setIntervalMin] = useState(60);
  const [autoEnabled, setAutoEnabled] = useState(true);
  const [onChange, setOnChange] = useState(false);
  const [skipTls, setSkipTls] = useState(false);
  const [timeoutSecs, setTimeoutSecs] = useState(30);
  // F80：S3 STS 会话令牌（留空 = 沿用已存，后端不回显令牌本身）
  const [sessionToken, setSessionToken] = useState("");
  const [busy, setBusy] = useState(false);
  const [testing, setTesting] = useState(false);
  // 断开前确认（断开只清本机配置，不动本地数据与云端文件）
  const [confirmDisconnect, setConfirmDisconnect] = useState(false);

  useEffect(() => {
    syncConfigGet()
      .then((c) => {
        if (!c) return;
        setConfig(c);
        setEngine(c.engine === "s3" ? "s3" : "webdav");
        setEndpoint(c.endpoint);
        setBucket(c.bucket);
        setRegion(c.region);
        setUsername(c.username);
        setBasePath(c.base_path || "orbit");
        setIntervalMin(c.interval_minutes);
        setAutoEnabled(c.auto_sync_enabled);
        setOnChange(c.sync_on_change);
        setSkipTls(c.skip_tls_verify);
        setTimeoutSecs(c.timeout_seconds || 30);
        // session_token 打码不下发，输入框保持空 = 保存时沿用已存令牌
      })
      .catch((err) => toast.error(`读取同步/备份设置失败：${errMsg(err)}`));
  }, []);

  /** 密码留空 = 沿用已保存凭据（后端语义：空串不覆盖 credential 列） */
  const buildInput = () => ({
    engine,
    endpoint: endpoint.trim(),
    bucket: engine === "s3" ? bucket.trim() : "",
    region: engine === "s3" ? region.trim() : "",
    username,
    password,
    base_path: basePath.trim() || "orbit",
    interval_minutes: interval,
    auto_sync_enabled: autoEnabled,
    sync_on_change: onChange,
    skip_tls_verify: skipTls,
    timeout_seconds: timeoutSecs,
    // F80：留空沿用已存令牌（与密码同语义）
    session_token: sessionToken,
  });

  const handleTest = async () => {
    setTesting(true);
    try {
      const n = await syncTestConnection({ ...buildInput(), password });
      toast.success(`连接成功（根目录 ${n} 个条目）`);
    } catch (err) {
      toast.error(`连接失败：${errMsg(err)}`);
    } finally {
      setTesting(false);
    }
  };

  const handleSave = async () => {
    // 明文 HTTP 不拦截（局域网自建 WebDAV 是真实用法），但必须让用户
    // 在保存这一刻知道凭据会以可被同网段嗅探的方式传输。
    const plainHttp = endpoint.trim().toLowerCase().startsWith("http://");
    setBusy(true);
    try {
      await syncConfigSave(buildInput());
      toast.success("同步配置已保存");
      if (plainHttp) {
        toast.warning("当前使用明文 HTTP", {
          description:
            "账号与密码会以明文经过网络，同网段可被嗅探。建议改用 https://；自建局域网服务请确认网络可信。",
          duration: 10_000,
        });
      }
      const c = await syncConfigGet();
      setConfig(c);
      void qc.invalidateQueries({ queryKey: ["sync-config"] });
    } catch (err) {
      toast.error(errMsg(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDisconnect = async () => {
    setBusy(true);
    try {
      await syncDisconnect();
      toast.success("已断开云同步（本地数据与云端文件均未删除）");
      setConfig(null);
      // 断开不会产生 sync-progress/sync-finished 事件，标题栏云图标与诊断卡
      // 的 ["sync-config"] 缓存只能靠这里显式失效（否则仍显示「已配置」）。
      void qc.invalidateQueries({ queryKey: ["sync-config"] });
      setConfirmDisconnect(false);
    } catch (err) {
      toast.error(errMsg(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-4 rounded-lg border p-5">
      <div className="flex items-center gap-2">
        <CloudUpload className="size-4 text-muted-foreground" />
        <span className="text-sm font-medium">云同步连接</span>
        {config && (
          <span className="ml-auto text-xs text-muted-foreground">
            已配置 · {config.engine.toUpperCase()}
          </span>
        )}
      </div>

      {/* 引擎选择 */}
      <div className="grid grid-cols-[80px_1fr] items-center gap-3">
        <Label htmlFor="sync-engine">引擎</Label>
        <Select value={engine} onValueChange={(v) => setEngine(v as SyncEngineKind)}>
          <SelectTrigger id="sync-engine">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="webdav">WebDAV</SelectItem>
            <SelectItem value="s3">S3 兼容存储</SelectItem>
          </SelectContent>
        </Select>
      </div>

      <div className="grid grid-cols-[80px_1fr] items-center gap-3">
        <Label htmlFor="sync-endpoint">{engine === "s3" ? "Endpoint" : "服务器地址"}</Label>
        <Input
          id="sync-endpoint"
          placeholder={engine === "s3" ? "https://s3.example.com" : "https://dav.example.com/dav"}
          value={endpoint}
          onChange={(e) => setEndpoint(e.target.value)}
        />
      </div>

      {engine === "s3" && (
        <>
          <div className="grid grid-cols-[80px_1fr] items-center gap-3">
            <Label htmlFor="sync-bucket">存储桶</Label>
            <Input id="sync-bucket" value={bucket} onChange={(e) => setBucket(e.target.value)} />
          </div>
          <div className="grid grid-cols-[80px_1fr] items-center gap-3">
            <Label htmlFor="sync-region">Region</Label>
            <Input
              id="sync-region"
              placeholder="us-east-1"
              value={region}
              onChange={(e) => setRegion(e.target.value)}
            />
          </div>
        </>
      )}

      <div className="grid grid-cols-[80px_1fr] items-center gap-3">
        <Label htmlFor="sync-user">{engine === "s3" ? "Access Key" : "用户名"}</Label>
        <Input id="sync-user" value={username} onChange={(e) => setUsername(e.target.value)} />
      </div>

      <div className="grid grid-cols-[80px_1fr] items-center gap-3">
        <Label htmlFor="sync-pass">{engine === "s3" ? "Secret Key" : "密码"}</Label>
        <Input
          id="sync-pass"
          type="password"
          placeholder={config?.password_set ? "已保存（修改请重新输入）" : ""}
          value={password}
          onChange={(e) => setPassword(e.target.value)}
        />
      </div>

      <div className="grid grid-cols-[80px_1fr] items-center gap-3">
        <Label htmlFor="sync-path">远端路径</Label>
        <Input id="sync-path" value={basePath} onChange={(e) => setBasePath(e.target.value)} />
      </div>

      <div className="grid grid-cols-[80px_1fr] items-center gap-3">
        <Label htmlFor="sync-interval">定时同步</Label>
        <div className="flex items-center gap-3">
          <Switch checked={autoEnabled} onCheckedChange={setAutoEnabled} aria-label="自动同步开关" />
          <Select
            value={String(interval)}
            onValueChange={(v) => setIntervalMin(Number(v))}
            disabled={!autoEnabled}
          >
            <SelectTrigger className="w-36" id="sync-interval">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="10">每 10 分钟</SelectItem>
              <SelectItem value="30">每 30 分钟</SelectItem>
              <SelectItem value="60">每 60 分钟</SelectItem>
              <SelectItem value="120">每 2 小时</SelectItem>
              <SelectItem value="360">每 6 小时</SelectItem>
            </SelectContent>
          </Select>
        </div>
      </div>

      <div className="grid grid-cols-[80px_1fr] items-center gap-3">
        <Label htmlFor="sync-on-change">修改后立即同步</Label>
        <div className="flex items-center gap-2">
          <Switch checked={onChange} onCheckedChange={setOnChange} aria-label="修改后立即同步开关" />
          <span className="text-xs text-muted-foreground">
            {onChange ? "编辑/删除任务后约 5 秒自动推送" : "仅按定时或手动同步"}
          </span>
        </div>
      </div>

      <div className="grid grid-cols-[80px_1fr] items-center gap-3">
        <Label htmlFor="sync-timeout">请求超时</Label>
        <div className="flex items-center gap-2">
          <Input
            id="sync-timeout"
            type="text"
            inputMode="numeric"
            className="h-8 w-24"
            value={timeoutSecs}
            onChange={(e) => setTimeoutSecs(Number(e.target.value) || 30)}
          />
          <span className="text-xs text-muted-foreground">秒（5–600）</span>
        </div>
      </div>

      {engine === "s3" && (
        <div className="grid grid-cols-[80px_1fr] items-center gap-3">
          <Label htmlFor="sync-session-token">会话令牌</Label>
          <Input
            id="sync-session-token"
            type="password"
            value={sessionToken}
            onChange={(e) => setSessionToken(e.target.value)}
            placeholder={config?.session_token_set ? "已设置，留空沿用" : "STS 临时凭据专用，长期密钥留空"}
            autoComplete="off"
          />
        </div>
      )}

      <div className="grid grid-cols-[80px_1fr] items-center gap-3">
        <Label htmlFor="sync-tls">跳过 TLS 验证</Label>
        <div className="flex items-center gap-2">
          <Switch
            id="sync-tls"
            checked={skipTls}
            onCheckedChange={setSkipTls}
            aria-label="跳过 TLS 证书验证开关"
          />
          <span className={cn("text-xs", skipTls ? "text-warning" : "text-muted-foreground")}>
            {skipTls ? "自签名证书场景专用，存在中间人风险" : "校验服务器证书（推荐）"}
          </span>
        </div>
      </div>

      <p className="text-xs text-muted-foreground">
        数据以 AES-256-GCM 端到端加密后上传，服务商无法读取内容。
      </p>

      <div className="flex justify-end gap-2 border-t pt-3">
        {config && (
          <Button
            variant="ghost"
            className="text-destructive"
            disabled={busy}
            onClick={() => setConfirmDisconnect(true)}
          >
            断开
          </Button>
        )}
        <Button variant="outline" disabled={testing || busy || !endpoint.trim()} onClick={() => void handleTest()}>
          {testing ? <Spinner className="mr-1 size-3" /> : null}
          测试连接
        </Button>
        <Button disabled={busy || !endpoint.trim()} onClick={() => void handleSave()}>
          {busy ? <Spinner className="mr-1 size-3" /> : null}
          保存
        </Button>
      </div>

      {/* 断开确认：断开仅清除本机连接配置，不删本地数据与云端文件 */}
      <AlertDialog open={confirmDisconnect} onOpenChange={setConfirmDisconnect}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>断开云同步？</AlertDialogTitle>
            <AlertDialogDescription>
              将清除本机保存的连接配置与凭据；本地数据与云端文件均不会删除，之后可随时重新配置。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              className="bg-destructive text-white hover:bg-destructive/90"
              disabled={busy}
              onClick={() => void handleDisconnect()}
            >
              {busy ? <Spinner className="mr-1 size-3" /> : null}
              断开
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}

/* ============================ 2. 同步密码卡 ============================ */

function SyncPasswordCard() {
  const qc = useQueryClient();
  const [status, setStatus] = useState<SyncCryptoStatus | null>(null);

  // 设置密码
  const [pw, setPw] = useState("");
  const [confirm, setConfirm] = useState("");
  const [busy, setBusy] = useState(false);

  // 解锁
  const [unlockPw, setUnlockPw] = useState("");

  // 修改密码
  const [changeOpen, setChangeOpen] = useState(false);
  const [oldPw, setOldPw] = useState("");
  const [newPw, setNewPw] = useState("");
  // 修改密码二次确认（v2 下改密即换 Key 并全量重传云端，不可撤销，走时停）
  const [changeConfirmOpen, setChangeConfirmOpen] = useState(false);
  // 忘记密码缓存二次确认（普通确认即可：不断同步，只清钥匙串缓存）
  const [forgetOpen, setForgetOpen] = useState(false);

  const refresh = () => {
    syncCryptoStatus().then(setStatus).catch((err) => toast.error(`读取同步/备份设置失败：${errMsg(err)}`));
    // P2-22：同步标题栏云图标的解锁/锁定状态缓存
    void qc.invalidateQueries({ queryKey: ["sync-crypto-status"] });
  };
  useEffect(refresh, []);

  const handleSetup = async () => {
    if (pw.length < 6) {
      toast.error("同步密码至少 6 位");
      return;
    }
    if (pw !== confirm) {
      toast.error("两次输入的密码不一致");
      return;
    }
    setBusy(true);
    try {
      await syncCryptoInit(pw, true);
      toast.success("同步密码已设置，端到端加密已就绪");
      setPw("");
      setConfirm("");
      refresh();
    } catch (err) {
      toast.error(errMsg(err));
    } finally {
      setBusy(false);
    }
  };

  const handleUnlock = async () => {
    setBusy(true);
    try {
      await syncCryptoUnlock(unlockPw, true);
      toast.success("已解锁");
      setUnlockPw("");
      refresh();
    } catch (err) {
      const tag = syncErrorTag(err);
      toast.error(tag === "wrong_password" ? "同步密码错误" : errMsg(err));
    } finally {
      setBusy(false);
    }
  };

  const handleLock = async () => {
    // 锁定失败不能静默：用户会以为 Data Key 已清出内存，实际仍可解密同步内容。
    try {
      await syncCryptoLock();
    } catch (err) {
      toast.error(`锁定同步密码失败：${errMsg(err)}`);
    }
    refresh();
  };

  /** 导出 crypto bundle：跨设备 Data Key 分发载体（恢复页可导入） */
  const handleExportBundle = async () => {
    try {
      const bundle = await syncCryptoExportBundle();
      const { save } = await import("@tauri-apps/plugin-dialog");
      const path = await save({
        defaultPath: `orbit-crypto-bundle-${new Date().toISOString().slice(0, 10)}.json`,
        filters: [{ name: "Crypto Bundle", extensions: ["json"] }],
      });
      if (!path) return;
      const { writeTextFile } = await import("@tauri-apps/plugin-fs");
      await writeTextFile(path, JSON.stringify(bundle, null, 2));
      toast.success("密钥包已导出。请妥善保管：在其他设备导入它即可恢复解密能力");
    } catch (err) {
      toast.error(errMsg(err));
    }
  };

  const handleForgetSession = async () => {
    try {
      await syncCryptoForgetSession();
      toast.success("已清除本机密码缓存（当前会话仍保持解锁）");
      setForgetOpen(false);
    } catch (err) {
      toast.error(errMsg(err));
    }
  };

  const handleChange = async () => {
    setBusy(true);
    try {
      await syncCryptoChangePassword(oldPw, newPw);
      // v2 密钥方案下改密即换 Key：命令内部已编排云端全量重传
      toast.success("同步密码已修改（云端数据已用新密钥重传，其他设备请用新密码同步）");
      setChangeConfirmOpen(false);
      setChangeOpen(false);
      setOldPw("");
      setNewPw("");
    } catch (err) {
      const tag = syncErrorTag(err);
      toast.error(tag === "wrong_password" ? "旧密码错误" : errMsg(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-4 rounded-lg border p-5">
      <div className="flex items-center gap-2">
        <KeyRound className="size-4 text-muted-foreground" />
        <span className="text-sm font-medium">同步密码（端到端加密密钥）</span>
      </div>

      {status === null && (
        <p className="text-xs text-muted-foreground">加载中…</p>
      )}

      {status !== null && !status.has_password && (
        <>
          <p className="text-xs text-muted-foreground">
            未设置。设置后所有上传数据将以该密码端到端加密；同一密码在任何设备
            派生同一把密钥，跨设备只需输入相同密码。
          </p>
          <div className="grid grid-cols-2 gap-3">
            <div className="space-y-1.5">
              <Label htmlFor="sync-pw">同步密码</Label>
              <Input id="sync-pw" type="password" value={pw} onChange={(e) => setPw(e.target.value)} />
            </div>
            <div className="space-y-1.5">
              <Label htmlFor="sync-confirm">确认密码</Label>
              <Input
                id="sync-confirm"
                type="password"
                value={confirm}
                onChange={(e) => setConfirm(e.target.value)}
              />
            </div>
          </div>
          <div className="flex justify-end">
            <Button size="sm" disabled={busy || !pw} onClick={() => void handleSetup()}>
              {busy ? <Spinner className="mr-1 size-3" /> : null}
              设置并解锁
            </Button>
          </div>
        </>
      )}

      {status !== null && status.has_password && (
        <div className="flex items-center gap-3">
          <div
            className={cn(
              "flex size-8 shrink-0 items-center justify-center rounded-full",
              status.is_unlocked ? "bg-success/15" : "bg-muted",
            )}
          >
            {status.is_unlocked ? (
              <ShieldCheck className="size-4 text-success" />
            ) : (
              <Lock className="size-4 text-muted-foreground" />
            )}
          </div>
          <div className="min-w-0 flex-1">
            <p className="text-sm font-medium">
              {status.is_unlocked ? "已解锁" : "已锁定"}
            </p>
            <p className="text-xs text-muted-foreground">
              {status.is_unlocked
                ? "Data Key 在内存中，可执行同步与备份"
                : "输入同步密码解锁后才能同步"}
            </p>
          </div>
          {!status.is_unlocked && (
            <div className="flex items-center gap-2">
              <Input
                type="password"
                placeholder="同步密码"
                className="h-8 w-40"
                value={unlockPw}
                onChange={(e) => setUnlockPw(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") void handleUnlock();
                }}
              />
              <Button size="sm" variant="outline" disabled={busy || !unlockPw} onClick={() => void handleUnlock()}>
                {busy ? <Spinner className="mr-1 size-3" /> : <LockOpen className="mr-1 size-3" />}
                解锁
              </Button>
            </div>
          )}
          {status.is_unlocked && (
            <div className="flex gap-2">
              <Button
                size="sm"
                variant="outline"
                onClick={() => {
                  setOldPw("");
                  setNewPw("");
                  setChangeOpen(true);
                }}
              >
                修改密码
              </Button>
              <Button size="sm" variant="ghost" onClick={() => void handleLock()}>
                <Lock className="mr-1 size-3" />
                锁定
              </Button>
            </div>
          )}
        </div>
      )}

      {status !== null && status.has_password && (
        <div className="flex items-center justify-between border-t pt-2">
          <Button
            variant="ghost"
            size="sm"
            className="h-7 text-xs text-muted-foreground"
            onClick={() => void handleExportBundle()}
            title="导出 crypto bundle，用于在其他设备恢复解密能力"
          >
            <Download className="mr-1 size-3" />
            导出密钥包
          </Button>
          <Button
            variant="ghost"
            size="sm"
            className="h-7 text-xs text-muted-foreground"
            onClick={() => setForgetOpen(true)}
          >
            忘记此设备的同步密码缓存
          </Button>
        </div>
      )}

      {changeOpen && (
        <div className="space-y-3 rounded-md border bg-muted/20 p-3">
          <p className="text-xs text-muted-foreground">
            v2 密钥方案下修改密码会更换数据密钥，云端数据将自动用新密钥全量重传
            （数据量较大时耗时稍长）；其他设备此后请使用新密码。
          </p>
          <div className="grid grid-cols-2 gap-3">
            <Input
              type="password"
              placeholder="旧密码"
              value={oldPw}
              onChange={(e) => setOldPw(e.target.value)}
            />
            <Input
              type="password"
              placeholder="新密码（至少 6 位）"
              value={newPw}
              onChange={(e) => setNewPw(e.target.value)}
            />
          </div>
          <div className="flex justify-end gap-2">
            <Button size="sm" variant="ghost" onClick={() => setChangeOpen(false)}>
              取消
            </Button>
            <Button
              size="sm"
              disabled={busy || !oldPw || newPw.length < 6}
              onClick={() => setChangeConfirmOpen(true)}
            >
              确认修改
            </Button>
          </div>
        </div>
      )}

      {/* 忘记密码缓存确认：普通确认（不断同步，只清钥匙串缓存） */}
      <AlertDialog open={forgetOpen} onOpenChange={setForgetOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>忘记此设备的同步密码缓存</AlertDialogTitle>
            <AlertDialogDescription>
              将清除系统钥匙串中缓存的同步密码，下次启动需手动输入解锁。
              当前会话仍保持解锁，本地数据与云端文件均不受影响。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction onClick={() => void handleForgetSession()}>
              确认
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      {/* 修改密码确认：换钥 + 云端全量重传不可撤销，确认钮 5 秒时停 */}
      <DangerousConfirmDialog
        open={changeConfirmOpen}
        onOpenChange={setChangeConfirmOpen}
        title="修改同步密码"
        description={
          <>
            修改密码将更换数据密钥并
            <strong className="text-destructive">用新密钥全量重传云端数据</strong>：
            传完之前请勿在其他设备同步，其他设备此后须用新密码。
            若旧设备仍用旧密码同步，可能造成云端数据混乱。
          </>
        }
        confirmLabel="确认修改"
        busy={busy}
        onConfirm={() => void handleChange()}
      />
    </div>
  );
}

/* ============================ 3. 同步执行卡 ============================ */

function SyncRunCard() {
  const qc = useQueryClient();
  const navigate = useNavigate();
  const [config, setConfig] = useState<SyncConfigView | null>(null);
  const [running, setRunning] = useState(false);
  /** N33：已下达取消、正在等在途分片收尾（最长约一片 ~5MiB） */
  const [cancelling, setCancelling] = useState(false);
  const [progressText, setProgressText] = useState<string | null>(null);

  useEffect(() => {
    syncConfigGet().then(setConfig).catch((err) => toast.error(`读取同步/备份设置失败：${errMsg(err)}`));
  }, []);

  // 后台同步完成（含定时触发）→ 刷新上次同步时间展示
  useEffect(() => {
    const unlisten = listen("sync-finished", () => {
      syncConfigGet().then(setConfig).catch((err) => toast.error(`读取同步/备份设置失败：${errMsg(err)}`));
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  // 手动同步进度（origin=manual；background 由标题栏左上角云图标展示）
  useEffect(() => {
    const unlisten = listen<{
      phase: string;
      origin: string;
      display_name?: string;
      current?: number;
      total?: number;
    }>("sync-progress", (evt) => {
      const p = evt.payload;
      if (p.origin !== "manual") return;
      const label =
        p.phase === "pushing" || p.phase === "pulling"
          ? `正在${p.phase === "pushing" ? "上传" : "下载"}${p.display_name ?? ""} ${p.current ?? 0}/${p.total ?? 0}`
          : p.phase === "merging"
            ? `正在合并${p.display_name ?? ""}`
            : null;
      if (label) setProgressText(label);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const handleSyncNow = async () => {
    setRunning(true);
    try {
      const result = await cloudSyncNow("manual");
      if (result.skipped) {
        toast.info("已有同步任务在进行中");
      } else {
        toast.success(syncResultSummary(result));
      }
    } catch (err) {
      const tag = syncErrorTag(err);
      // N33：用户主动取消不是故障——中性提示，不落红色错误
      if (tag === "cancelled") {
        toast.info("已取消同步");
        return;
      }
      // KeyMismatch → 引导恢复页（与后台调度器行为对齐）。
      // F44：payload_version（需升级应用）不在此列——后端 message 已含指引，
      // 落到 `toast.error(errMsg(err))` 展示，绝不跳恢复页误导用户
      if (syncErrorAction(tag) === "recovery") {
        navigate("/sync-recovery");
        return;
      }
      toast.error(errMsg(err));
    } finally {
      setRunning(false);
      setCancelling(false);
      setProgressText(null);
      void qc.invalidateQueries();
      syncConfigGet().then(setConfig).catch((err) => toast.error(`读取同步/备份设置失败：${errMsg(err)}`));
    }
  };

  /**
   * N33：协作式取消——只在边界停下，最多再等一片（~5MiB）在途分片收尾。
   * 取消请求发出后保持「取消中…」直到 `cloudSyncNow` reject 回到
   * `handleSyncNow` 的 finally（`running` 归位），不把按钮恢复成「同步」
   * 以免用户在收尾窗口内又点一次。
   */
  const handleCancel = async () => {
    setCancelling(true);
    setProgressText("正在取消…");
    try {
      const hit = await cloudSyncCancel();
      if (!hit) {
        toast.info("当前没有进行中的同步");
        setCancelling(false);
      }
    } catch (err) {
      toast.error(errMsg(err));
      setCancelling(false);
    }
  };

  return (
    <div className="flex items-center gap-4 rounded-lg border p-5">
      {running ? (
        <Spinner className="size-4 shrink-0 text-muted-foreground" />
      ) : (
        <RefreshCw className="size-4 shrink-0 text-muted-foreground" />
      )}
      <div className="min-w-0 flex-1">
        <p className="text-sm font-medium">立即同步</p>
        <p className="truncate text-xs text-muted-foreground">
          {running
            ? progressText ?? "正在同步…"
            : config?.last_synced_at
              ? `上次同步：${new Date(config.last_synced_at).toLocaleString()}`
              : "从未同步"}
        </p>
      </div>
      {running ? (
        // N33：运行中把「同步」换成「取消」——大附件分片上传可持续数十秒，
        // 无取消入口时用户只能干等（进度条只说明在推进，不提供处置）
        <Button
          size="sm"
          variant="outline"
          disabled={cancelling}
          onClick={() => void handleCancel()}
        >
          {cancelling && <Spinner className="mr-1 size-3" />}
          {cancelling ? "取消中" : "取消"}
        </Button>
      ) : (
        <Button size="sm" onClick={() => void handleSyncNow()}>
          同步
        </Button>
      )}
    </div>
  );
}

/* ============================ 3b. 同步历史卡（P1-17） ============================ */

/**
 * sync_type → 展示名（口径见 core cloud_sync_api::incremental_history）
 *
 * **真值源 = 移动端 `_SyncHistoryCard._typeLabels`**，两端逐字一致（2026-11-05
 * 收口）。此前桌面叫「即时推送 / 启动同步」，是按**触发场景**命名，而同一个
 * `sync_type` 恰恰有多种触发源——`push_only` 既可能是「修改后立即同步」也可能
 * 是排障页手动点，`pull_only` 既可能是进入应用时也可能手动点。按场景取名会让
 * 历史里同一种记录在不同设备/路径下读出不同含义；移动端按**行为**取名
 * （仅推送 / 先拉后推）没有这个歧义，故以移动端为准。
 */
const SYNC_TYPE_LABELS: Record<string, string> = {
  incremental: "完整同步",
  push_only: "仅推送",
  pull_only: "先拉后推",
};

/**
 * 同步历史筛选档（与移动端 `_SyncHistoryCard._scopes` 四档逐字一致）
 *
 * 键即 core `incremental_history(scope)` 的入参真值：`all` 不加类型谓词，
 * 其余三档按 `sync_type` 过滤。档位文案直接取 [SYNC_TYPE_LABELS] 的单点口径，
 * 避免同一类记录在筛选条与行内标签上叫两个名。
 */
type SyncHistoryScope = "all" | "incremental" | "push_only" | "pull_only";

const SYNC_SCOPE_LABELS: Record<SyncHistoryScope, string> = {
  all: "全部",
  // 三档逐字复用行内标签口径（单点真值，改一处两端筛选条与列表同步跟上）
  incremental: SYNC_TYPE_LABELS.incremental,
  push_only: SYNC_TYPE_LABELS.push_only,
  pull_only: SYNC_TYPE_LABELS.pull_only,
};

function SyncHistoryCard() {
  const [open, setOpen] = useState(false);
  const [entries, setEntries] = useState<SyncHistoryEntry[] | null>(null);
  const [loading, setLoading] = useState(false);
  /** 同步类型筛选（对齐移动端 `_SyncHistoryCard._scopes`；缺省 all） */
  const [scope, setScope] = useState<SyncHistoryScope>("all");

  const load = (nextScope: SyncHistoryScope = scope) => {
    setLoading(true);
    cloudSyncHistory(nextScope, 50)
      .then(setEntries)
      .catch((err) => {
        // 保留空列表以免面板卡在加载态，但错误必须可见：把「读取失败」
        // 伪装成「没有同步记录」会让用户误判同步是否真的跑过。
        toast.error(`读取同步历史失败：${errMsg(err)}`);
        setEntries([]);
      })
      .finally(() => setLoading(false));
  };

  // 展开才拉取；同步完成后刷新（打开状态下增量更新）
  useEffect(() => {
    if (open && entries === null) load();
  }, [open]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    const unlisten = listen("sync-finished", () => {
      // 以当前选中档重拉（闭包随 scope 重建，避免用旧 scope 覆盖筛选结果）
      if (open) load(scope);
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [open, scope]); // eslint-disable-line react-hooks/exhaustive-deps

  /**
   * 切档重新拉取。
   *
   * 先置 `null` 让「加载中」占位出来：不清空旧列表的话，切档瞬间会继续显示
   * 上一个 scope 的行，读起来像「筛选没生效」。
   */
  const switchScope = (next: SyncHistoryScope) => {
    if (next === scope) return;
    setScope(next);
    setEntries(null);
    load(next);
  };

  return (
    <div className="rounded-lg border">
      <button
        type="button"
        className="flex w-full items-center gap-4 p-5 text-left"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <History className="size-4 shrink-0 text-muted-foreground" />
        <p className="min-w-0 flex-1 text-sm font-medium">
          同步历史
          {entries !== null && (
            <span className="ml-2 text-xs text-muted-foreground">
              {/* 与移动端副标题「近 N 次」逐字一致：此前写「最近 N 次增量同步」，
                  而筛选条里另有一档就叫「完整同步」——「增量同步」在 core
                  `incremental_history` 里是含 `incremental` 的上位概念，并排出现
                  会被读成对立的两类。档位本身已在筛选条与行内标签说明类型，
                  副标题只报条数即可 */}
              近 {entries.length} 次
              {scope !== "all" && SYNC_SCOPE_LABELS[scope]}
            </span>
          )}
        </p>
        <ChevronDown
          className={cn("size-4 shrink-0 text-muted-foreground transition-transform", open && "rotate-180")}
        />
      </button>
      {open && (
        <div className="border-t p-3">
          {/* 类型筛选（与移动端四档逐字一致）：历史里混着完整同步/仅推送/先拉后推，
              排障时常要先看「只看失败的仅推送」这一类 */}
          <div className="mb-2 flex flex-wrap gap-1">
            {(Object.keys(SYNC_SCOPE_LABELS) as SyncHistoryScope[]).map((key) => (
              <button
                key={key}
                type="button"
                aria-pressed={scope === key}
                className={cn(
                  "rounded-full px-2.5 py-1 text-xs transition-colors",
                  scope === key
                    ? "bg-primary text-primary-foreground"
                    : "text-muted-foreground hover:bg-muted",
                )}
                onClick={() => switchScope(key)}
              >
                {SYNC_SCOPE_LABELS[key]}
              </button>
            ))}
          </div>
          <div className="max-h-72 space-y-1 overflow-auto">
            {loading && entries === null && (
              <p className="py-4 text-center text-xs text-muted-foreground">加载中…</p>
            )}
            {entries !== null && entries.length === 0 && (
              <p className="py-4 text-center text-xs text-muted-foreground">
                {scope === "all"
                  ? "暂无同步记录——首次同步后此处可回看每次成败与耗时"
                  : `暂无${SYNC_SCOPE_LABELS[scope]}记录`}
              </p>
            )}
            {entries?.map((h) => (
              <div key={h.id} className="flex items-center gap-3 rounded-md px-2 py-1.5 hover:bg-muted/50">
                <span
                  className={cn(
                    "size-1.5 shrink-0 rounded-full",
                    h.status === "success"
                      ? "bg-success"
                      : h.status === "cancelled"
                        ? // N33：主动取消不是故障，用中性灰点区分「失败」的红点
                          "bg-muted-foreground"
                        : "bg-destructive",
                  )}
                  aria-label={
                    h.status === "success" ? "成功" : h.status === "cancelled" ? "已取消" : "失败"
                  }
                />
                <span className="w-16 shrink-0 text-xs text-muted-foreground">
                  {SYNC_TYPE_LABELS[h.sync_type] ?? h.sync_type}
                </span>
                <span className="min-w-0 flex-1 truncate text-xs">
                  {new Date(h.started_at).toLocaleString()}
                  {h.finished_at != null && h.finished_at > h.started_at && (
                    <span className="ml-2 text-muted-foreground">
                      耗时 {((h.finished_at - h.started_at) / 1000).toFixed(1)}s
                    </span>
                  )}
                </span>
                <span
                  className="shrink-0 text-xs text-muted-foreground"
                  title="按「项」计：1 项 = 1 个数据模块或 1 个附件，不是行数"
                >
                  拉取 {h.pulled_count} 项 / 推送 {h.pushed_count} 项
                  {/* S28：冲突裁决数——多设备并发编辑被 LWW 裁决的记录数 */}
                  {h.conflict_count > 0 && ` / 冲突 ${h.conflict_count}`}
                </span>
                {h.error_message && h.status !== "cancelled" && (
                  <span className="max-w-40 shrink-0 truncate text-xs text-destructive" title={h.error_message}>
                    {h.error_message}
                  </span>
                )}
              </div>
            ))}
          </div>
          {entries !== null && entries.length > 0 && (
            <p className="mt-2 text-xs text-muted-foreground">
              拉取 / 推送按「项」计：1 项 = 1 个数据模块或 1 个附件，不是行数（一次全量同步的
              真实行数是万级）。
            </p>
          )}
        </div>
      )}
    </div>
  );
}

/* ============================ 3c. 同步账本卡 ============================ */

/**
 * 同步账本（`sync_state.json` 只读诊断）：桶指纹 + 水位线 + 设备/epoch。
 *
 * 为什么值得单独一张卡：同步成败在 UI 上历来只有一个「转/没转」+ 上次时间，
 * 出问题时看不到「引擎认为远端长什么样」。这里的指纹是桶内容的 sha256
 * （按 uuid 排序、排除时间戳/自增 id），两台设备同一桶指纹相等即内容一致；
 * 水位线（逻辑时钟）说明增量 push 从哪一刻起算。
 *
 * 展开才拉取（与历史卡同款：诊断信息不进设置页首屏 IPC），同步完成后刷新。
 */
function SyncLedgerCard() {
  const [open, setOpen] = useState(false);
  const [state, setState] = useState<SyncStateJson | null>(null);
  const [loading, setLoading] = useState(false);
  const [failed, setFailed] = useState(false);

  const load = () => {
    setLoading(true);
    setFailed(false);
    cloudSyncGetState()
      .then(setState)
      .catch(() => setFailed(true))
      .finally(() => setLoading(false));
  };

  useEffect(() => {
    if (open && state === null && !failed) load();
  }, [open]); // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => {
    const unlisten = listen("sync-finished", () => {
      if (open) load();
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, [open]);

  return (
    <div className="rounded-lg border">
      <button
        type="button"
        className="flex w-full items-center gap-4 p-5 text-left"
        aria-expanded={open}
        onClick={() => setOpen((v) => !v)}
      >
        <Fingerprint className="size-4 shrink-0 text-muted-foreground" />
        <p className="min-w-0 flex-1 text-sm font-medium">
          同步账本
          <span className="ml-2 text-xs font-normal text-muted-foreground">
            桶指纹与水位线（排障用）
          </span>
        </p>
        <ChevronDown
          className={cn("size-4 shrink-0 text-muted-foreground transition-transform", open && "rotate-180")}
        />
      </button>
      {open && (
        <div className="space-y-3 border-t p-5 text-xs">
          {loading && state === null && (
            <p className="py-2 text-center text-muted-foreground">加载中…</p>
          )}
          {failed && (
            <p className="py-2 text-center text-muted-foreground">
              读取失败——折叠后重新展开可重试
            </p>
          )}
          {state && (
            <>
              <dl className="grid grid-cols-[6rem_1fr] gap-x-4 gap-y-1.5">
                <dt className="text-muted-foreground">上次同步</dt>
                <dd>{formatLastSynced(state.last_synced_at)}</dd>
                <dt className="text-muted-foreground">推送水位线</dt>
                <dd title={String(state.last_pushed_clock_ms)}>
                  {formatClockMs(state.last_pushed_clock_ms)}
                </dd>
                <dt className="text-muted-foreground">拉取水位线</dt>
                <dd title={String(state.last_synced_clock_ms)}>
                  {formatClockMs(state.last_synced_clock_ms)}
                </dd>
                <dt className="text-muted-foreground">远端清单</dt>
                <dd>{state.manifest_epoch > 0 ? `epoch ${state.manifest_epoch}` : "未建立"}</dd>
                <dt className="text-muted-foreground">本机设备</dt>
                <dd className="truncate font-mono" title={state.device_id}>
                  {state.device_id || "—"}
                </dd>
              </dl>
              <LedgerBuckets title="远端数据桶" snapshot={state.remote_tables} />
              <LedgerBuckets title="远端墓碑桶" snapshot={state.remote_tombstones} />
              <p className="text-muted-foreground">
                指纹 = 桶内数据（按 uuid 排序、排除时间戳与自增 id）的 sha256 前 8 位；
                两台设备同一桶指纹相同即该桶内容一致。
              </p>
            </>
          )}
        </div>
      )}
    </div>
  );
}

/** 一张桶指纹表（表名 + 桶数 + 各桶「键:指纹前 8 位」） */
function LedgerBuckets({
  title,
  snapshot,
}: {
  title: string;
  snapshot: Record<string, Record<string, string>>;
}) {
  const modules: SyncLedgerModule[] = syncLedgerModules(snapshot);
  const total = countBuckets(snapshot);
  if (modules.length === 0) {
    return <p className="text-muted-foreground">{title}：暂无</p>;
  }
  return (
    <div className="space-y-1">
      <p className="text-muted-foreground">
        {title}（{modules.length} 表 / {total} 桶）
      </p>
      <ul className="space-y-0.5">
        {modules.map((m) => (
          <li key={m.table} className="flex flex-wrap items-baseline gap-x-2">
            <span className="font-medium">{m.table}</span>
            <span className="text-muted-foreground">{m.buckets} 桶</span>
            <span className="break-all font-mono text-[11px] text-muted-foreground">
              {m.entries.map((e) => `${e.key}:${e.fp}`).join("  ")}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}

/* ============================ 4. 自动备份卡 ============================ */

const SCHEDULE_LABELS: Record<BackupScheduleType, string> = {
  off: "关闭",
  hourly: "每小时",
  daily: "每天",
  weekly: "每周",
  monthly: "每月",
  yearly: "每年",
};

const WEEKDAY_LABELS = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];

/**
 * 时:分二段选择器（项目自有样式，替换原生 `<input type="time">`）。
 *
 * 原生 time 输入的下拉面板走浏览器/OS 原生渲染（截图里的灰白双列），
 * 不跟主题 token（bg-popover/border/primary）与全局 10px 滚动条，
 * 深浅主题下割裂。底层走共享 `TimeHMSelect`（手输 + 内联下拉二合一，
 * 见 components/business/time-hm-select.tsx），本函数只做 "HH:MM"
 * 字符串与时/分后缀外观的薄适配（调用点与 core 值格式不变）。
 */
function TimeHMSelect({ value, onChange }: { value: string; onChange: (v: string) => void }) {
  const [rawH, rawM] = (value || "03:00").split(":");
  const hh = (rawH ?? "03").padStart(2, "0");
  const mm = (rawM ?? "00").padStart(2, "0");

  return (
    <SharedTimeHMSelect
      hour={hh}
      minute={mm}
      hourSuffix="时"
      minuteSuffix="分"
      hourInputId="backup-hour"
      onHourChange={(h) => onChange(`${h}:${mm}`)}
      onMinuteChange={(m) => onChange(`${hh}:${m}`)}
    />
  );
}

function formatTsSecs(ts: number): string | null {
  return ts > 0 ? new Date(ts * 1000).toLocaleString() : null;
}

function AutoBackupCard() {
  const [prefs, setPrefs] = useState<BackupPrefs | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    backupPrefsGet()
      .then(setPrefs)
      .catch((err) => {
        toast.error(`读取定时备份设置失败：${errMsg(err)}`);
        setPrefs(null);
      });
  }, []);

  /**
   * “到点未执行”提示需要随真实时间推进：守护每 60s 一轮，故同周期刷新
   * 当前时刻即可。到点未执行时 next_backup_at **不会**被推进（见
   * backup_scheduler：同步密码未解锁按跳过处理），这正是提示要捕捉的状态。
   */
  const [nowMs, setNowMs] = useState(() => Date.now());
  useEffect(() => {
    const timer = setInterval(() => setNowMs(Date.now()), 60_000);
    return () => clearInterval(timer);
  }, []);

  // 定时备份完成事件 → 刷新上次/下次展示 + toast 提示
  useEffect(() => {
    const unlisten = listen<AutoBackupFinishedEvent>("auto-backup-finished", (evt) => {
      backupPrefsGet().then(setPrefs).catch((err) => toast.error(`读取同步/备份设置失败：${errMsg(err)}`));
      const p = evt.payload;
      if (!p.ok) {
        toast.warning(`自动备份失败：${p.error ?? "未知错误"}`);
        return;
      }
      // 本地写入失败（磁盘满等）不得报成功——P1-15 假成功口径修复
      if (p.local_error) {
        toast.warning(`自动备份本地写入失败：${p.local_error}`);
        if (p.cloud_error) toast.warning(`云端副本上传失败：${p.cloud_error}`);
        return;
      }
      if (p.local_path) {
        const name = p.local_path.split(/[\\/]/).pop();
        toast.success(`自动备份完成：${name ?? ""}`);
      } else if (p.cloud_uploaded) {
        toast.success("自动备份完成（仅云端）");
      } else {
        // 本地关闭且云端未成功：无任何副本落盘，按失败提示
        toast.warning(`自动备份未产生副本：${p.cloud_error ?? "云端未配置或未启用"}`);
      }
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const patch = (u: Partial<BackupPrefs>) =>
    setPrefs((p) => (p ? { ...p, ...u } : p));

  const handleSave = async () => {
    if (!prefs) return;
    setBusy(true);
    try {
      const saved = await backupPrefsSave(prefs);
      setPrefs(saved);
      toast.success(
        saved.schedule_type === "off"
          ? "已关闭定时自动备份"
          : `自动备份已保存，下次执行：${formatTsSecs(saved.next_backup_at) ?? "待调度"}`,
      );
    } catch (err) {
      toast.error(errMsg(err));
    } finally {
      setBusy(false);
    }
  };

  if (!prefs) {
    return (
      <div className="flex items-center gap-2 rounded-lg border p-5">
        <CalendarClock className="size-4 text-muted-foreground" />
        <span className="text-sm font-medium">自动备份</span>
        <span className="ml-auto text-xs text-muted-foreground">加载中…</span>
      </div>
    );
  }

  const st = prefs.schedule_type;

  /**
   * 已到执行时间但尚未执行：同步密码未解锁时守护静默跳过着本轮且不推进
   * next_backup_at，所以这一状态可长期停留——用它替代原先的失败 toast
   * （未解锁属「未就绪」而非故障，不该按失败打扰用户）。
   */
  const overdue = st !== "off" && prefs.next_backup_at > 0 && prefs.next_backup_at * 1000 <= nowMs;

  return (
    <div className="space-y-4 rounded-lg border p-5">
      <div className="flex items-center gap-2">
        <CalendarClock className="size-4 text-muted-foreground" />
        <span className="text-sm font-medium">自动备份</span>
        {st !== "off" && (
          <span className="ml-auto text-xs text-muted-foreground">
            已启用 · {SCHEDULE_LABELS[st]}
          </span>
        )}
      </div>

      {/* 调度频率 */}
      <div className="grid grid-cols-[80px_1fr] items-center gap-3">
        <Label htmlFor="backup-schedule">频率</Label>
        <Select
          value={st}
          onValueChange={(v) => patch({ schedule_type: v as BackupScheduleType })}
        >
          <SelectTrigger id="backup-schedule" className="w-40">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            {(Object.keys(SCHEDULE_LABELS) as BackupScheduleType[]).map((k) => (
              <SelectItem key={k} value={k}>
                {SCHEDULE_LABELS[k]}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>

      {/* 调度时刻（按类型显示对应字段；core 以 UTC 计算） */}
      {st !== "off" && (
        <div className="grid grid-cols-[80px_1fr] items-center gap-3">
          <Label htmlFor="backup-hour">时刻</Label>
          <div className="flex flex-wrap items-center gap-2">
            {st === "hourly" && (
              <>
                <span className="text-xs text-muted-foreground">每小时的第</span>
                <Input
                  id="backup-time"
                  type="text"
                  inputMode="numeric"
                  className="h-8 w-20"
                  value={prefs.schedule_minute}
                  onChange={(e) =>
                    patch({
                      schedule_minute: Math.min(59, Math.max(0, Number(e.target.value) || 0)),
                    })
                  }
                />
                <span className="text-xs text-muted-foreground">分</span>
              </>
            )}
            {st === "weekly" && (
              <Select
                value={String(prefs.schedule_weekday)}
                onValueChange={(v) => patch({ schedule_weekday: Number(v) })}
              >
                <SelectTrigger className="h-8 w-24">
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  {WEEKDAY_LABELS.map((label, i) => (
                    <SelectItem key={i} value={String(i)}>
                      {label}
                    </SelectItem>
                  ))}
                </SelectContent>
              </Select>
            )}
            {st === "monthly" && (
              <>
                <span className="text-xs text-muted-foreground">每月</span>
                <Select
                  value={String(prefs.schedule_day_of_month)}
                  onValueChange={(v) => patch({ schedule_day_of_month: Number(v) })}
                >
                  <SelectTrigger className="h-8 w-20">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {Array.from({ length: 28 }, (_, i) => i + 1).map((d) => (
                      <SelectItem key={d} value={String(d)}>
                        {d} 日
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </>
            )}
            {st === "yearly" && (
              <>
                <Select
                  value={String(prefs.schedule_month)}
                  onValueChange={(v) => patch({ schedule_month: Number(v) })}
                >
                  <SelectTrigger className="h-8 w-24">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {Array.from({ length: 12 }, (_, i) => i + 1).map((m) => (
                      <SelectItem key={m} value={String(m)}>
                        {m} 月
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
                <Select
                  value={String(prefs.schedule_day_of_month)}
                  onValueChange={(v) => patch({ schedule_day_of_month: Number(v) })}
                >
                  <SelectTrigger className="h-8 w-20">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {Array.from({ length: 28 }, (_, i) => i + 1).map((d) => (
                      <SelectItem key={d} value={String(d)}>
                        {d} 日
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </>
            )}
            {st !== "hourly" && (
              <TimeHMSelect
                value={prefs.schedule_time}
                onChange={(v) => patch({ schedule_time: v })}
              />
            )}
          </div>
        </div>
      )}

      {/* 阶段开关 */}
      <div className="space-y-2.5">
        <div className="flex items-center gap-2">
          <Switch
            id="backup-local-enabled"
            checked={prefs.local_backup_enabled}
            onCheckedChange={(v) => patch({ local_backup_enabled: v })}
            aria-label="本地备份开关"
          />
          <Label htmlFor="backup-local-enabled" className="text-xs font-normal">
            写入本地 backups 目录
          </Label>
        </div>
        <div className="flex items-center gap-2">
          <Switch
            id="backup-cloud-enabled"
            checked={prefs.cloud_backup_enabled}
            onCheckedChange={(v) => patch({ cloud_backup_enabled: v })}
            aria-label="云端备份开关"
          />
          <Label htmlFor="backup-cloud-enabled" className="text-xs font-normal">
            上传云端副本
          </Label>
          <span className="text-xs text-muted-foreground">需已配置云同步</span>
        </div>
        <div className="flex items-center gap-2">
          <Switch
            id="backup-keep-latest"
            checked={prefs.keep_latest}
            onCheckedChange={(v) => patch({ keep_latest: v })}
            aria-label="仅保留最新备份开关"
          />
          <Label htmlFor="backup-keep-latest" className="text-xs font-normal">
            仅保留最新一份（防堆积）
          </Label>
        </div>
        <p className="text-xs text-muted-foreground">
          开关同时作用于云同步前的自动备份；加密口令取自钥匙串缓存的同步密码。
        </p>
      </div>

      {/* 状态与保存 */}
      <p className="text-xs text-muted-foreground">
        上次备份：
        {formatTsSecs(prefs.last_backup_at) ?? "从未执行"}
        {" · "}
        下次：
        {st === "off"
          ? "未调度"
          : formatTsSecs(prefs.next_backup_at) ?? "待调度"}
        （时刻按 UTC 计算，展示为本地时间）
      </p>

      {overdue && (
        <p className="text-xs text-warning">
          已到执行时间但尚未执行：定时备份用同步密码加密，未解锁时会静默延后——解锁后 1 分钟内自动补跑。
        </p>
      )}

      <div className="flex justify-end border-t pt-3">
        <Button size="sm" disabled={busy} onClick={() => void handleSave()}>
          {busy ? <Spinner className="mr-1 size-3" /> : null}
          保存设置
        </Button>
      </div>
    </div>
  );
}

/* ============================ 5. 备份卡 ============================ */

/**
 * 待确认的恢复目标（三来源统一载荷，第一段预览确认与第二段最终确认共用）：
 * - file：文件选择器选中的本地备份路径
 * - local：本地历史备份条目
 * - cloud：云端副本条目
 */
type PendingRestoreTarget =
  | { kind: "file"; path: string; label: string }
  | { kind: "local"; entry: BackupEntryView }
  | { kind: "cloud"; entry: CloudBackupEntryView };

function BackupCard() {
  const [busy, setBusy] = useState<"export" | "import" | null>(null);
  const [historyOpen, setHistoryOpen] = useState(false);
  const [history, setHistory] = useState<BackupEntryView[] | null>(null);
  const [cloudOpen, setCloudOpen] = useState(false);
  const [cloudList, setCloudList] = useState<CloudBackupEntryView[] | null>(null);

  /** 本机设备标识（导出区展示；与备份清单 device_id 同源，读取失败不渲染） */
  const [deviceId, setDeviceId] = useState("");

  useEffect(() => {
    let cancelled = false;
    void fullBackupDeviceInfo()
      .then((r) => {
        if (!cancelled) setDeviceId(r.device_id);
      })
      .catch((err) => {
        // 设备标识非必需：UI 不渲染该行即可，但留错误日志便于排障，
        // 不能让「读不到」和「本来就没有」在日志里一样安静。
        console.error("[BackupCard] 读取本机设备标识失败", err);
      });
    return () => {
      cancelled = true;
    };
  }, []);

  /**
   * 第一段确认的恢复目标（看预览 + 5 秒时停；确认后只递交不执行）：
   * 全量恢复会完全覆盖当前全部待办数据，不可撤销，故走两段式确认，
   * 本段确认后把目标递交给 `pendingRestoreFinal`，由第二段最终确认执行。
   */
  const [pendingRestore, setPendingRestore] = useState<PendingRestoreTarget | null>(null);
  /** 第二段最终确认的恢复目标（第一段确认后递交；本段再走 5 秒时停） */
  const [pendingRestoreFinal, setPendingRestoreFinal] =
    useState<PendingRestoreTarget | null>(null);
  /** schema 不一致时的强制恢复二次确认（忽略版本差异更危险，同走时停） */
  const [pendingSchemaForce, setPendingSchemaForce] = useState<
    | { kind: "local"; path: string; label: string }
    | { kind: "cloud"; entry: CloudBackupEntryView }
    | null
  >(null);
  /**
   * 恢复预览三态（确认框 body 展示）：
   * 弹层打开即解密读取；5 秒时停与解密串行——预览 loading 期间倒计时
   * 不起算（ready / error 落定后才从满格计时），保证点恢复到真正可确认
   * 之间必有完整 5 秒预览阅读期；失败不阻塞确认（预览仅供决策参考）。
   */
  const [previewState, setPreviewState] = useState<BackupPreviewState>({ status: "loading" });

  // 待确认目标变化 → 重置并拉取预览（本地读文件 / 云端先下载）
  useEffect(() => {
    if (pendingRestore == null) {
      setPreviewState({ status: "loading" });
      return;
    }
    let cancelled = false;
    setPreviewState({ status: "loading" });
    const load =
      pendingRestore.kind === "cloud"
        ? fullBackupPeekCloud(pendingRestore.entry.cloud_path)
        : fullBackupPeekLocal(
            pendingRestore.kind === "file" ? pendingRestore.path : pendingRestore.entry.file_path,
          );
    load.then(
      (preview) => {
        if (!cancelled) setPreviewState({ status: "ready", preview });
      },
      (err) => {
        if (!cancelled) setPreviewState({ status: "error", message: errMsg(err) });
      },
    );
    return () => {
      cancelled = true;
    };
  }, [pendingRestore]);

  const loadHistory = () => {
    fullBackupListLocal()
      .then(setHistory)
      .catch((err) => {
        // 空列表 ≠ 没有备份：恢复/回滚决策依赖这份列表，读取失败必须明示。
        toast.error(`读取本地备份历史失败：${errMsg(err)}`);
        setHistory([]);
      });
  };

  const loadCloud = () => {
    fullBackupListCloud()
      .then(setCloudList)
      .catch((err) => {
        toast.error(`读取云端备份列表失败：${errMsg(err)}`);
        setCloudList([]);
      });
  };

  // 首次展开时懒加载；导出成功后由 handleExport 调 loadHistory 刷新
  useEffect(() => {
    if (historyOpen && history === null) loadHistory();
  }, [historyOpen]);

  // 定时自动备份完成 → 静默刷新历史列表（含未展开时的计数）
  useEffect(() => {
    const unlisten = listen<AutoBackupFinishedEvent>("auto-backup-finished", () => {
      loadHistory();
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  // 云端为准的默认导出；本地导出为显式独立动作（恒写本地，不受本地开关约束）
  const runExport = async (cloud: boolean) => {
    setBusy("export");
    try {
      const r = await fullBackupExport(cloud);
      if (r.local_path) {
        const name = r.local_path.split(/[\\/]/).pop();
        toast.success(cloud ? `已备份到云端 + 本地：${name ?? r.local_path}` : `已导出本地：${name ?? r.local_path}`);
        if (cloud && r.cloud_error) toast.warning(`云端副本上传失败：${r.cloud_error}`);
      } else {
        toast.error(r.local_error ?? "导出失败");
      }
      if (historyOpen) loadHistory();
    } catch (err) {
      toast.error(errMsg(err));
    } finally {
      setBusy(null);
    }
  };
  const handleExportCloud = () => runExport(true);
  const handleExportLocal = () => runExport(false);

  const doImport = async (path: string, ignoreSchemaMismatch: boolean) => {
    setBusy("import");
    try {
      const r = await fullBackupImport(path, ignoreSchemaMismatch);
      toast.success(
        `导入完成：成功 ${r.success_count} 条${r.error_count ? `，失败 ${r.error_count} 条` : ""}`,
      );
    } catch (err) {
      // schema 版本不一致 → 时停二次确认后以忽略版本差异重试
      if (/schema/i.test(String(err)) && !ignoreSchemaMismatch) {
        const name = path.split(/[\\/]/).pop() ?? path;
        setPendingSchemaForce({ kind: "local", path, label: name });
        return;
      }
      toast.error(errMsg(err));
    } finally {
      setBusy(null);
    }
  };

  const handleImportFile = async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selected = await open({
      filters: [
        { name: "Orbit 备份", extensions: ["orfullsync", "waitfullsync", "orsync"] },
      ],
      multiple: false,
    });
    if (!selected || typeof selected !== "string") return;
    const name = selected.split(/[\\/]/).pop() ?? selected;
    setPendingRestore({ kind: "file", path: selected, label: name });
  };

  const handleRestoreEntry = (entry: BackupEntryView) => {
    setPendingRestore({ kind: "local", entry });
  };

  /** 第一段确认：只递交给第二段最终确认，不执行恢复 */
  const confirmPendingRestore = () => {
    const pending = pendingRestore;
    setPendingRestore(null);
    if (!pending) return;
    setPendingRestoreFinal(pending);
  };

  /** 第二段最终确认后真正执行恢复（含文件导入、本地历史与云端副本） */
  const confirmRestoreFinal = async () => {
    const pending = pendingRestoreFinal;
    setPendingRestoreFinal(null);
    if (!pending) return;
    if (pending.kind === "cloud") {
      await doRestoreCloud(pending.entry, false);
      return;
    }
    const path = pending.kind === "file" ? pending.path : pending.entry.file_path;
    await doImport(path, false);
  };

  const doRestoreCloud = async (entry: CloudBackupEntryView, ignoreSchemaMismatch: boolean) => {
    try {
      setBusy("import");
      const r = await fullBackupRestoreCloud(entry.cloud_path, ignoreSchemaMismatch);
      toast.success(
        `云端恢复完成：成功 ${r.success_count} 条${r.error_count ? `，失败 ${r.error_count} 条` : ""}`,
      );
    } catch (err) {
      if (/schema/i.test(String(err)) && !ignoreSchemaMismatch) {
        setPendingSchemaForce({ kind: "cloud", entry });
        return;
      }
      toast.error(errMsg(err));
    } finally {
      setBusy(null);
    }
  };

  const handleRestoreCloud = (entry: CloudBackupEntryView) => {
    setPendingRestore({ kind: "cloud", entry });
  };

  /** 时停确认后执行忽略版本差异的强制恢复 */
  const confirmSchemaForce = async () => {
    const pending = pendingSchemaForce;
    setPendingSchemaForce(null);
    if (!pending) return;
    if (pending.kind === "cloud") {
      await doRestoreCloud(pending.entry, true);
      return;
    }
    await doImport(pending.path, true);
  };

  /** 恢复目标展示名（三来源统一口径，第一段与第二段弹框共用） */
  const restoreTargetLabel = (t: PendingRestoreTarget | null) =>
    t == null
      ? ""
      : t.kind === "file"
        ? t.label
        : t.kind === "local"
          ? t.entry.filename
          : t.entry.name;

  const pendingLabel = restoreTargetLabel(pendingRestore);
  const pendingFinalLabel = restoreTargetLabel(pendingRestoreFinal);

  return (
    <div className="space-y-3 rounded-lg border p-5">
      <div className="flex items-center gap-2">
        <DatabaseBackup className="size-4 text-muted-foreground" />
        <span className="text-sm font-medium">全量备份（.orfullsync）</span>
      </div>
      <p className="text-xs text-muted-foreground">
        导出包含全部待办表数据的加密备份包（AES-256-GCM）；口令取自已解锁的同步密码，
        无需另行输入。恢复可从本地文件、本地历史或云端副本选源。
      </p>
      {deviceId ? (
        <p className="text-[11px] text-muted-foreground">
          本机设备标识：{deviceId}
          （与备份包清单同源，恢复预览里的「来源设备」即此值）
        </p>
      ) : null}
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" variant="outline" disabled={!!busy} onClick={() => void handleExportCloud()}>
          {busy === "export" ? <Spinner className="mr-1 size-3" /> : null}
          <CloudUpload className="mr-1 size-3" />
          备份到云端
        </Button>
        <Button size="sm" variant="outline" disabled={!!busy} onClick={() => void handleExportLocal()}>
          {busy === "export" ? <Spinner className="mr-1 size-3" /> : null}
          导出本地备份
        </Button>
        <Button size="sm" variant="outline" disabled={!!busy} onClick={() => void handleImportFile()}>
          {busy === "import" ? <Spinner className="mr-1 size-3" /> : null}
          导入本地文件
        </Button>
      </div>
      <div className="flex flex-wrap items-center justify-between gap-2">
        <p className="text-[11px] text-muted-foreground">
          默认以云端为准：备份上传到云端副本；需要写入本地 backups 目录时点「导出本地备份」。
        </p>
        <div className="flex items-center gap-1">
          <Button
            variant="ghost"
            size="sm"
            className="h-7 text-xs text-muted-foreground"
            onClick={() => {
              if (!cloudOpen && cloudList === null) loadCloud();
              setCloudOpen((v) => !v);
            }}
          >
            <Cloud className="mr-1 size-3" />
            云端副本{cloudList ? `（${cloudList.length}）` : ""}
          </Button>
          <Button
            variant="ghost"
            size="sm"
            className="h-7 text-xs text-muted-foreground"
            onClick={() => {
              if (!historyOpen && history === null) loadHistory();
              setHistoryOpen((v) => !v);
            }}
          >
            <History className="mr-1 size-3" />
            历史备份{history ? `（${history.length}）` : ""}
          </Button>
        </div>
      </div>

      {cloudOpen && (
        <div className="space-y-1 rounded-md border border-sky-500/25 bg-sky-500/[0.04] p-2">
          <div className="flex items-center gap-1.5 px-1 pt-0.5 pb-1">
            <Cloud className="size-3.5 text-sky-600 dark:text-sky-400" />
            <span className="text-xs font-medium">云端副本</span>
            <span className="rounded-full bg-sky-500/15 px-1.5 py-px text-[10px] text-sky-700 dark:text-sky-300">
              云端
            </span>
            <span className="ml-auto text-[11px] text-muted-foreground">云端 backups 目录</span>
          </div>
          {cloudList === null && (
            <p className="px-1 py-0.5 text-xs text-muted-foreground">加载中…</p>
          )}
          {cloudList !== null && cloudList.length === 0 && (
            <p className="px-1 py-0.5 text-xs text-muted-foreground">云端暂无备份副本</p>
          )}
          {cloudList?.map((e) => (
            <div key={e.cloud_path} className="flex items-center gap-2 rounded px-1 py-0.5 hover:bg-accent/40">
              <Cloud className="size-3.5 shrink-0 text-sky-600/70 dark:text-sky-400/70" />
              <div className="min-w-0 flex-1">
                <p className="truncate text-xs font-medium">{e.name}</p>
                <p className="text-[11px] text-muted-foreground">
                  {formatBackupTime(e.modified_at)} · {formatBackupSize(e.size_bytes)}
                </p>
              </div>
              <Button
                variant="ghost"
                size="sm"
                className="h-7 text-xs"
                disabled={!!busy}
                onClick={() => void handleRestoreCloud(e)}
              >
                恢复
              </Button>
            </div>
          ))}
        </div>
      )}

      {historyOpen && (
        <div className="space-y-1 rounded-md border bg-muted/20 p-2">
          <div className="flex items-center gap-1.5 px-1 pt-0.5 pb-1">
            <HardDrive className="size-3.5 text-muted-foreground" />
            <span className="text-xs font-medium">本地历史</span>
            <span className="rounded-full bg-muted px-1.5 py-px text-[10px] text-muted-foreground">
              本地
            </span>
            <span className="ml-auto text-[11px] text-muted-foreground">本地 backups 目录</span>
          </div>
          {history === null && (
            <p className="px-1 py-0.5 text-xs text-muted-foreground">加载中…</p>
          )}
          {history !== null && history.length === 0 && (
            <p className="px-1 py-0.5 text-xs text-muted-foreground">暂无本地备份</p>
          )}
          {history?.map((e) => (
            <div key={e.file_path} className="flex items-center gap-2 rounded px-1 py-0.5 hover:bg-accent/40">
              <HardDrive className="size-3.5 shrink-0 text-muted-foreground/70" />
              <div className="min-w-0 flex-1">
                <p className="truncate text-xs font-medium">{e.filename}</p>
                <p className="text-[11px] text-muted-foreground">
                  {formatBackupTime(e.modified_at)} · {formatBackupSize(e.size_bytes)}
                </p>
              </div>
              <Button
                variant="ghost"
                size="sm"
                className="h-7 text-xs"
                disabled={!!busy}
                onClick={() => handleRestoreEntry(e)}
              >
                恢复
              </Button>
            </div>
          ))}
        </div>
      )}

      {/* 全量恢复第一段确认：先看预览（前 10 条 + 统计）再确认；时停自预览解密落定起算，解密中确认钮显示等待且不走字。确认后只递交不执行 */}
      <DangerousConfirmDialog
        open={pendingRestore != null}
        onOpenChange={(o) => !o && setPendingRestore(null)}
        holdPaused={previewState.status === "loading"}
        holdPendingLabel="正在解密预览…"
        title="从备份恢复全部数据"
        description={
          <>
            将用备份「{pendingLabel}」的内容
            <strong className="text-destructive">完全覆盖当前全部待办数据</strong>：
            当前新增或修改后尚未备份的内容将
            <strong className="text-destructive">永久丢失</strong>，此操作不可撤销。
            请先核对下方备份预览，确认选对来源。确认后还需最终确认一次才会真正恢复。
          </>
        }
        body={<BackupPreviewBody state={previewState} />}
        contentClassName="sm:max-w-xl"
        confirmLabel="确认恢复"
        busy={busy != null}
        onConfirm={confirmPendingRestore}
      />

      {/* 全量恢复第二段最终确认：独立再走 5 秒时停，第二次点击才真正执行覆盖 */}
      <DangerousConfirmDialog
        open={pendingRestoreFinal != null}
        onOpenChange={(o) => !o && setPendingRestoreFinal(null)}
        title="最后确认：立即覆盖恢复"
        description={
          <>
            最后一次确认：将用备份「{pendingFinalLabel}」的内容
            <strong className="text-destructive">立即覆盖当前全部待办数据</strong>，
            未备份的内容将<strong className="text-destructive">永久丢失</strong>且不可撤销。
            确认选对了备份来源再点，点取消可中止。
          </>
        }
        confirmLabel="确认并恢复"
        busy={busy != null}
        onConfirm={() => void confirmRestoreFinal()}
      />

      {/* schema 不一致强制恢复：忽略版本差异风险更高，同走时停 */}
      <DangerousConfirmDialog
        open={pendingSchemaForce != null}
        onOpenChange={(o) => !o && setPendingSchemaForce(null)}
        title="版本不一致仍要恢复"
        description={
          <>
            备份「
            {pendingSchemaForce?.kind === "cloud"
              ? pendingSchemaForce.entry.name
              : (pendingSchemaForce?.label ?? "")}
            」的 schema 版本与当前应用不同，忽略差异强制恢复可能导致部分字段丢失或展示异常。
            建议先升级应用到最新版本；仍要继续请等待倒计时结束。
          </>
        }
        confirmLabel="仍要恢复"
        busy={busy != null}
        onConfirm={() => void confirmSchemaForce()}
      />
    </div>
  );
}

/* ============================ 6. 数据导出卡（明文） ============================ */

/**
 * 明文数据导出（07 报告 #15）：与 .orfullsync 加密备份并列的数据主权通道。
 *
 * - JSON：8 张业务表结构化全量（默认排除墓碑行）
 * - CSV：任务主视图（含项目名/标签聚合列），UTF-8 BOM，Excel 直开
 *
 * 保存路径由系统保存对话框选择；导出内容为**未加密明文**，
 * 卡头文案明示（PRIVACY.md §七口径）。
 */
function PlaintextExportCard() {
  const [busy, setBusy] = useState<"json" | "csv" | "ics" | null>(null);
  const [excludeDeleted, setExcludeDeleted] = useState(true);
  // 明文导出二次确认：未加密隐私风险，普通确认即可（无数据覆盖）
  const [pendingKind, setPendingKind] = useState<"json" | "csv" | null>(null);

  const doExport = async (kind: "json" | "csv" | "ics") => {
    setBusy(kind);
    try {
      if (kind === "ics") return doIcsExport();
      const { plaintextExportJson, plaintextExportCsv } = await import("@/lib/tauri");
      const r =
        kind === "json"
          ? await plaintextExportJson(excludeDeleted)
          : await plaintextExportCsv(excludeDeleted);

      const { save } = await import("@tauri-apps/plugin-dialog");
      const path = await save({
        title: "导出明文数据",
        defaultPath: r.suggested_filename,
        filters: [
          kind === "json"
            ? { name: "JSON 文档", extensions: ["json"] }
            : { name: "CSV 表格", extensions: ["csv"] },
        ],
      });
      if (!path) return; // 用户取消

      const { writeTextFile } = await import("@tauri-apps/plugin-fs");
      await writeTextFile(path, r.content);

      const tasks = r.table_counts["todo_tasks"] ?? 0;
      toast.success(`已导出 ${kind.toUpperCase()}（任务 ${tasks} 条）到：${path}`);
    } catch (err) {
      toast.error(errMsg(err));
    } finally {
      setBusy(null);
    }
  };

  /** ICS 导出（#4）：VTODO 日历——系统日历/其他日历软件导入或订阅；
   *  独立处理链（不经 excludeDeleted：日历侧无墓碑概念） */
  const doIcsExport = async () => {
    try {
      const { icsExport } = await import("@/lib/tauri");
      const r = await icsExport();
      const { save } = await import("@tauri-apps/plugin-dialog");
      const path = await save({
        title: "导出日历文件",
        defaultPath: r.suggested_filename,
        filters: [{ name: "iCalendar 日历", extensions: ["ics"] }],
      });
      if (!path) return; // 用户取消
      const { writeTextFile } = await import("@tauri-apps/plugin-fs");
      await writeTextFile(path, r.content);
      const tasks = r.table_counts["todo_tasks"] ?? 0;
      toast.success(`已导出 ICS 日历（任务 ${tasks} 条）到：${path}`);
    } catch (err) {
      toast.error(errMsg(err));
    } finally {
      setBusy(null);
    }
  };

  const confirmExport = (kind: "json" | "csv") => {
    setPendingKind(kind);
  };

  return (
    <div className="space-y-3 rounded-lg border p-5">
      <div className="flex items-center gap-2">
        <Download className="size-4 text-muted-foreground" />
        <span className="text-sm font-medium">数据导出（明文）</span>
      </div>
      <p className="text-xs text-muted-foreground">
        将待办数据导出为开放格式：JSON 为 8 张业务表结构化全量，CSV 为任务主视图
        （含项目名与标签列，Excel 可直接打开），ICS 为标准日历文件（任务以
        VTODO 输出，可导入系统日历或其他日历软件）。文件为未加密明文，请妥善保管。
      </p>
      <div className="flex items-center justify-between">
        <div className="flex items-center gap-2">
          <Switch
            id="export-exclude-deleted"
            checked={excludeDeleted}
            onCheckedChange={setExcludeDeleted}
            aria-label="排除已删除数据开关"
          />
          <Label htmlFor="export-exclude-deleted" className="text-xs text-normal">
            排除已删除数据
          </Label>
          <span className="text-xs text-muted-foreground">
            {excludeDeleted ? "仅导出有效数据" : "包含墓碑行（同步语义）"}
          </span>
        </div>
        <div className="flex items-center gap-2">
          <Button
            size="sm"
            variant="outline"
            disabled={!!busy}
            onClick={() => confirmExport("json")}
          >
            {busy === "json" ? <Spinner className="mr-1 size-3" /> : null}
            导出 JSON
          </Button>
          <Button size="sm" variant="outline" disabled={!!busy} onClick={() => confirmExport("csv")}>
            {busy === "csv" ? <Spinner className="mr-1 size-3" /> : null}
            导出 CSV
          </Button>
          <Button
            size="sm"
            variant="outline"
            disabled={!!busy}
            onClick={() => {
              setBusy("ics");
              void doIcsExport();
            }}
          >
            {busy === "ics" ? <Spinner className="mr-1 size-3" /> : null}
            导出日历
          </Button>
        </div>
      </div>

      {/* 明文导出确认：未加密隐私风险提示（普通确认，无需时停） */}
      <AlertDialog open={pendingKind != null} onOpenChange={(o) => !o && setPendingKind(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>导出明文数据</AlertDialogTitle>
            <AlertDialogDescription>
              导出内容为未加密明文，任何拿到该文件的人都能读取。请妥善保管导出文件。
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                const kind = pendingKind;
                setPendingKind(null);
                if (kind) void doExport(kind);
              }}
            >
              继续导出
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}

/* ============================ 7. CSV 导入卡（迁移路径） ============================ */

/**
 * CSV 导入（迁移路径）：与明文导出对称的导入方向。
 *
 * 三档预设——orbit（自家导出格式，往返一致）/ Todoist / TickTick 模板。
 * 两段式：选文件 → 预览（映射行 + 统计，不写库）→ 确认执行（项目自动
 * 创建、逐行独立成败、每行生成新 uuid）。
 */
function CsvImportCard() {
  const queryClient = useQueryClient();
  const [busy, setBusy] = useState<"preview" | "execute" | null>(null);
  const [preset, setPreset] = useState<CsvImportPresetKey>("orbit");
  const [fileName, setFileName] = useState<string | null>(null);
  const [content, setContent] = useState<string | null>(null);
  const [preview, setPreview] = useState<CsvImportPreviewView | null>(null);
  const [result, setResult] = useState<CsvImportStats | null>(null);
  // 导入执行二次确认：批量写库（普通确认即可，增量写入非覆盖）
  const [importConfirmOpen, setImportConfirmOpen] = useState(false);
  // 可取消导入的进度（null = 未在跑）；jobRef 持 job_id 供取消钮使用
  const [progress, setProgress] = useState<{
    processed: number;
    total: number | null;
  } | null>(null);
  const jobRef = useRef<string | null>(null);

  const pickFile = async () => {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const isIcs = preset === "ics";
      const path = await open({
        title: isIcs ? "选择要导入的 ICS 文件" : "选择要导入的 CSV 文件",
        multiple: false,
        filters: isIcs
          ? [{ name: "iCalendar 日历", extensions: ["ics"] }]
          : [{ name: "CSV 表格", extensions: ["csv", "txt"] }],
      });
      if (!path) return; // 用户取消
      // 先 stat 比对大小上限：超限即拦，不把整份内容读进内存再拒绝
      // （docs/13 §6.2 M2；上限单一来源在 orbit-core）
      const { stat, readTextFile } = await import("@tauri-apps/plugin-fs");
      const info = await stat(path);
      const { csvImportLimits } = await import("@/lib/tauri");
      const limits = await csvImportLimits();
      if (info.size > limits.max_bytes) {
        toast.error(
          `文件过大（${(info.size / 1024 / 1024).toFixed(1)} MB，` +
            `上限 ${Math.round(limits.max_bytes / 1024 / 1024)} MB），` +
            "请拆分后分批导入",
        );
        return;
      }
      const text = await readTextFile(path);
      setFileName(path.split(/[\\/]/).pop() ?? String(path));
      setContent(text);
      setPreview(null);
      setResult(null);
    } catch (err) {
      toast.error(errMsg(err));
    }
  };

  const doPreview = async () => {
    if (content == null) return;
    setBusy("preview");
    try {
      const { csvImportPreview } = await import("@/lib/tauri");
      const p = await csvImportPreview(content, preset, 10);
      setPreview(p);
      setResult(null);
      if (p.stats.success === 0 && p.stats.skipped > 0) {
        toast.warning("未识别到可导入行，请检查预设档位是否匹配文件格式");
      }
    } catch (err) {
      toast.error(errMsg(err));
    } finally {
      setBusy(null);
    }
  };

  const doExecute = async () => {
    if (content == null) return;
    setBusy("execute");
    setProgress(null);
    // 本轮任务 id：失败/异常路径也要回收（否则 job 与 jobRef 双残留，
    // 下次「取消」会打到已结束的任务上）
    let jobId: string | null = null;
    try {
      // 走可取消任务：先 start 拿 job_id，再轮询进度（docs/13 §6.2 M2 第 3/5 点）
      const { csvImportJobStart, csvImportJobStatus, csvImportJobDrop } =
        await import("@/lib/tauri");
      jobId = await csvImportJobStart(content, preset);
      jobRef.current = jobId;
      let status = await csvImportJobStatus(jobId);
      while (!status.finished) {
        setProgress({ processed: status.processed, total: status.total });
        await new Promise((r) => setTimeout(r, 200));
        status = await csvImportJobStatus(jobId);
      }
      setProgress({ processed: status.processed, total: status.total });
      await csvImportJobDrop(jobId);
      jobRef.current = null;

      if (status.error) {
        toast.error(status.error);
        return;
      }
      const stats = status.stats;
      if (!stats) {
        toast.error("导入未返回统计");
        return;
      }
      setResult(stats);
      setPreview(null);
      const parts = [`成功 ${stats.success} 条`];
      if (stats.skipped) parts.push(`跳过 ${stats.skipped} 条`);
      if (stats.failed) parts.push(`失败 ${stats.failed} 条`);
      if (status.cancelled) parts.push("已取消（已写入的行保留）");
      if (stats.failed || status.cancelled) {
        toast.warning(`导入结束：${parts.join("，")}`);
      } else {
        toast.success(`导入完成：${parts.join("，")}`);
      }
      // 写库后失效任务/项目缓存（事件面在真实 Tauri 下也会广播，此处兜底）
      queryClient.invalidateQueries();
    } catch (err) {
      toast.error(errMsg(err));
    } finally {
      if (jobId != null && jobRef.current === jobId) {
        try {
          const { csvImportJobDrop } = await import("@/lib/tauri");
          await csvImportJobDrop(jobId);
        } catch {
          /* 回收失败不影响用户可见结果，下次 start 会覆盖 jobRef */
        }
        jobRef.current = null;
      }
      setBusy(null);
    }
  };

  const cancelImport = async () => {
    const jobId = jobRef.current;
    if (!jobId) return;
    try {
      const { csvImportJobCancel } = await import("@/lib/tauri");
      await csvImportJobCancel(jobId);
    } catch (err) {
      toast.error(errMsg(err));
    }
  };

  return (
    <div className="space-y-3 rounded-lg border p-5">
      <div className="flex items-center gap-2">
        <Upload className="size-4 text-muted-foreground" />
        <span className="text-sm font-medium">导入（迁移）</span>
      </div>
      <p className="text-xs text-muted-foreground">
        从其他应用迁入任务：支持 Orbit 自有导出格式（往返一致）、Todoist
        TickTick 模板与 ICS 日历文件（只收 VTODO 待办）。导入前先预览映射结果；项目不存在会自动创建，每行独立成败互不阻断。
      </p>
      <div className="flex flex-wrap items-center gap-2">
        <Select
          value={preset}
          onValueChange={(v) => {
            setPreset(v as CsvImportPresetKey);
            setPreview(null);
            setResult(null);
          }}
        >
          <SelectTrigger className="h-8 w-36 text-xs" aria-label="导入预设档位">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="orbit">Orbit 导出格式</SelectItem>
            <SelectItem value="todoist">Todoist 模板</SelectItem>
            <SelectItem value="ticktick">TickTick 模板</SelectItem>
            <SelectItem value="ics">ICS 日历（VTODO）</SelectItem>
          </SelectContent>
        </Select>
        <Button size="sm" variant="outline" onClick={() => void pickFile()}>
          选择文件
        </Button>
        {fileName ? (
          <span className="max-w-56 truncate text-xs text-muted-foreground">{fileName}</span>
        ) : null}
        <Button
          size="sm"
          disabled={content == null || busy != null}
          onClick={() => void doPreview()}
        >
          {busy === "preview" ? <Spinner className="mr-1 size-3" /> : null}
          预览
        </Button>
        {preview && preview.stats.success > 0 ? (
          <Button
            size="sm"
            disabled={busy != null}
            onClick={() => setImportConfirmOpen(true)}
          >
            {busy === "execute" ? <Spinner className="mr-1 size-3" /> : null}
            导入
          </Button>
        ) : null}
        {busy === "execute" ? (
          <Button size="sm" variant="outline" onClick={() => void cancelImport()}>
            取消导入
          </Button>
        ) : null}
      </div>

      {/* 导入进度：行级进度条 + 已处理/总数（可取消，行边界生效） */}
      {busy === "execute" && progress ? (
        <div className="space-y-1" aria-live="polite">
          <div className="flex items-center justify-between text-xs text-muted-foreground">
            <span>
              正在导入 {progress.processed}
              {progress.total != null ? ` / ${progress.total}` : ""} 行
            </span>
            {progress.total != null && progress.total > 0 ? (
              <span>{Math.round((progress.processed / progress.total) * 100)}%</span>
            ) : null}
          </div>
          <div className="h-1.5 overflow-hidden rounded-full bg-muted">
            <div
              className="h-full rounded-full bg-primary transition-[width] duration-200"
              style={{
                width:
                  progress.total != null && progress.total > 0
                    ? `${Math.min(100, (progress.processed / progress.total) * 100)}%`
                    : "0%",
              }}
            />
          </div>
        </div>
      ) : null}

      {/* 导入执行确认：批量写库前核对条数（普通确认，无需时停） */}
      <AlertDialog open={importConfirmOpen} onOpenChange={setImportConfirmOpen}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>确认导入</AlertDialogTitle>
            <AlertDialogDescription>
              将导入 {preview?.stats.success ?? 0} 条任务（跳过 {preview?.stats.skipped ?? 0}{" "}
              行），项目不存在会自动创建。确定继续？
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>取消</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                setImportConfirmOpen(false);
                void doExecute();
              }}
            >
              导入
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>

      {preview ? (
        <div className="space-y-2">
          <div className="text-xs text-muted-foreground">
            待导入 {preview.stats.success} 条 · 跳过 {preview.stats.skipped} 行
            （前 {preview.rows.length} 行预览）
          </div>
          <div className="overflow-hidden rounded-md border text-xs">
            <table className="w-full">
              <thead className="bg-muted/50 text-muted-foreground">
                <tr>
                  <th className="px-2 py-1.5 text-left font-medium">标题</th>
                  <th className="px-2 py-1.5 text-left font-medium">项目</th>
                  <th className="px-2 py-1.5 text-left font-medium">截止</th>
                  <th className="px-2 py-1.5 text-left font-medium">状态</th>
                </tr>
              </thead>
              <tbody>
                {preview.rows.map((r) => (
                  <tr key={r.source_line} className="border-t">
                    <td className="max-w-48 truncate px-2 py-1.5">
                      {r.input.title}
                    </td>
                    <td className="px-2 py-1.5 text-muted-foreground">
                      {r.project_title ?? "未分组"}
                    </td>
                    <td className="px-2 py-1.5 text-muted-foreground">
                      {r.input.due_date != null ? "有" : "—"}
                    </td>
                    <td className="px-2 py-1.5 text-muted-foreground">
                      {r.skip_reason ? (
                        <span className="text-destructive">跳过：{r.skip_reason}</span>
                      ) : r.input.done === 1 ? (
                        "已完成"
                      ) : (
                        "待办"
                      )}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      ) : null}

      {result ? (
        <div className="text-xs text-muted-foreground">
          导入完成：成功 {result.success} 条
          {result.skipped ? ` · 跳过 ${result.skipped} 行` : ""}
          {result.failed ? ` · 失败 ${result.failed} 条` : ""}
          {result.notes.length > 0 ? (
            <details className="mt-1">
              <summary className="cursor-pointer">逐行说明（{result.notes.length}）</summary>
              <ul className="mt-1 list-disc pl-4">
                {result.notes.slice(0, 20).map((n, i) => (
                  <li key={i}>{n}</li>
                ))}
              </ul>
            </details>
          ) : null}
        </div>
      ) : null}
    </div>
  );
}

/* ============================ 8. 数据库维护卡（性能批次） ============================ */

/**
 * 一键数据库维护（性能批次）：WAL checkpoint 回收日志 → 附件 GC 清孤儿文件
 * → PRAGMA optimize 更新查询统计 → VACUUM 整库重写回收碎片页。
 *
 * 只读维护：不产生 db-change（列表缓存不受影响）、不触碰同步数据。
 * 建议低频手动触发（大库 VACUUM 秒级耗时），量化结果就地展示。
 */
function DbMaintenanceCard() {
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<
    import("@/lib/tauri").DbMaintenanceResult | null
  >(null);

  const runMaintenance = async () => {
    setBusy(true);
    setResult(null);
    try {
      const { dbMaintenance } = await import("@/lib/tauri");
      const r = await dbMaintenance();
      setResult(r);
      toast.success("数据库维护完成");
    } catch (err) {
      toast.error(errMsg(err));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-3 rounded-lg border p-5">
      <div className="flex items-center gap-2">
        <DatabaseBackup className="size-4 text-muted-foreground" />
        <span className="text-sm font-medium">数据库维护</span>
      </div>
      <p className="text-xs text-muted-foreground">
        一键优化本地数据库：回收 WAL 日志与磁盘碎片、清理无引用附件文件、
        收敛附件缓存上限、清理过期日志（30 天前通知/活动记录）、
        更新查询统计（列表/搜索提速）。不改动任何数据与同步状态，建议偶发卡顿时手动执行。
      </p>
      <div className="flex items-center justify-between">
        {result ? (
          <span className="text-xs text-muted-foreground">
            回收碎片页 {result.pages_reclaimed} · 附件清理 {result.attachments_cleaned} ·
            日志清理 {result.log_rows_pruned} ·
            WAL 残留 {formatBytes(result.wal_bytes_after_checkpoint)}
          </span>
        ) : (
          <span className="text-xs text-muted-foreground">上次维护结果将在此显示</span>
        )}
        <Button size="sm" variant="outline" disabled={busy} onClick={() => void runMaintenance()}>
          {busy ? <Spinner className="mr-1 size-3" /> : null}
          立即维护
        </Button>
      </div>
    </div>
  );
}
