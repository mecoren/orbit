//! sync_config_repo — 同步配置仓储
//!
//! 取代 Drift 的 SyncConfigDao。
//! save_config 实现激活互斥逻辑：同一时刻只允许一条激活配置。

use sqlx::SqlitePool;

use crate::error::{CoreError, CoreResult};
use crate::models::sync_config::{SyncConfigRecord, SyncConfigSaveInput};

pub struct SyncConfigRepo {
    pool: SqlitePool,
}

impl SyncConfigRepo {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// 查询激活配置（is_active=1 且未软删除）
    pub async fn get_active_config(&self) -> CoreResult<Option<SyncConfigRecord>> {
        let row = sqlx::query_as::<_, SyncConfigRecord>(
            "SELECT * FROM sync_configs WHERE is_active = 1 AND deleted_at IS NULL LIMIT 1",
        )
        .fetch_optional(&self.pool)
        .await?;
        Ok(row)
    }

    /// 查询全部配置（排除软删除），按 updated_at DESC 排序
    pub async fn get_configs(&self) -> CoreResult<Vec<SyncConfigRecord>> {
        let rows = sqlx::query_as::<_, SyncConfigRecord>(
            "SELECT * FROM sync_configs WHERE deleted_at IS NULL ORDER BY updated_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;
        Ok(rows)
    }

    /// 保存配置（新建或更新）
    ///
    /// 激活互斥逻辑：若 is_active=1，先将其他配置置为非激活，再 INSERT/UPDATE。
    /// id 为 None 时新建，有值时更新现有记录。
    pub async fn save_config(&self, input: &SyncConfigSaveInput) -> CoreResult<SyncConfigRecord> {
        let now = chrono::Utc::now().timestamp_millis();
        // P3-4：激活互斥清零与本次 INSERT/UPDATE 必须在同一事务内，
        // 否则写入失败会留下无激活配置，并发保存可能出现两条 is_active=1。
        let mut tx = self.pool.begin().await?;

        // 激活互斥：若新配置为激活状态，先取消其他配置的激活
        if input.is_active == 1 {
            sqlx::query(
                "UPDATE sync_configs SET is_active = 0, updated_at = ? WHERE is_active = 1 AND deleted_at IS NULL",
            )
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }

        let record = match input.id {
            None => {
                // 新建
                sqlx::query_as::<_, SyncConfigRecord>(
                "INSERT INTO sync_configs (
                    protocol, endpoint, bucket, region, path, device_id, credential,
                    encryption_key_id, merge_strategy, sync_mode, max_update_age_hours,
                    is_encrypted, is_active, is_auto_sync, sync_interval, sync_on_change,
                    concurrent_reqs, timeout, skip_tls_verify, session_token,
                    created_at, updated_at, version, targets, local_path,
                    schedule_type, schedule_time, schedule_weekday, sync_scope,
                    full_sync_interval, history_keep_count, notify_progress
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, 1, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                RETURNING *",
            )
            .bind(&input.protocol)
            .bind(&input.endpoint)
            .bind(&input.bucket)
            .bind(&input.region)
            .bind(&input.path)
            .bind(&input.device_id)
            .bind(&input.credential)
            .bind(&input.encryption_key_id)
            .bind(&input.merge_strategy)
            .bind(&input.sync_mode)
            .bind(input.max_update_age_hours)
            .bind(input.is_encrypted)
            .bind(input.is_active)
            .bind(input.is_auto_sync)
            .bind(input.sync_interval)
            .bind(input.sync_on_change)
            .bind(input.concurrent_reqs)
            .bind(input.timeout)
            .bind(input.skip_tls_verify)
            .bind(&input.session_token)
            .bind(now)
            .bind(now)
            .bind(&input.targets)
            .bind(input.local_path.as_deref())
            .bind(&input.schedule_type)
            .bind(input.schedule_time.as_deref())
            .bind(input.schedule_weekday)
            .bind(&input.sync_scope)
            .bind(input.full_sync_interval)
            .bind(input.history_keep_count)
            .bind(input.notify_progress)
            .fetch_one(&mut *tx)
            .await?
            }
            Some(id) => {
                // 更新现有记录
                sqlx::query_as::<_, SyncConfigRecord>(
                    "UPDATE sync_configs SET
                    protocol = ?, endpoint = ?, bucket = ?, region = ?, path = ?,
                    device_id = ?, credential = ?, encryption_key_id = ?,
                    merge_strategy = ?, sync_mode = ?, max_update_age_hours = ?,
                    is_encrypted = ?, is_active = ?, is_auto_sync = ?,
                    sync_interval = ?, sync_on_change = ?, concurrent_reqs = ?,
                    timeout = ?, skip_tls_verify = ?, session_token = ?, targets = ?, local_path = ?,
                    schedule_type = ?, schedule_time = ?, schedule_weekday = ?,
                    sync_scope = ?, full_sync_interval = ?, history_keep_count = ?,
                    notify_progress = ?, updated_at = ?, version = version + 1
                WHERE id = ?
                RETURNING *",
                )
                .bind(&input.protocol)
                .bind(&input.endpoint)
                .bind(&input.bucket)
                .bind(&input.region)
                .bind(&input.path)
                .bind(&input.device_id)
                .bind(&input.credential)
                .bind(&input.encryption_key_id)
                .bind(&input.merge_strategy)
                .bind(&input.sync_mode)
                .bind(input.max_update_age_hours)
                .bind(input.is_encrypted)
                .bind(input.is_active)
                .bind(input.is_auto_sync)
                .bind(input.sync_interval)
                .bind(input.sync_on_change)
                .bind(input.concurrent_reqs)
                .bind(input.timeout)
                .bind(input.skip_tls_verify)
                .bind(&input.session_token)
                .bind(&input.targets)
                .bind(input.local_path.as_deref())
                .bind(&input.schedule_type)
                .bind(input.schedule_time.as_deref())
                .bind(input.schedule_weekday)
                .bind(&input.sync_scope)
                .bind(input.full_sync_interval)
                .bind(input.history_keep_count)
                .bind(input.notify_progress)
                .bind(now)
                .bind(id)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| CoreError::NotFound(format!("sync_config id={}", id)))?
            }
        };
        tx.commit().await?;

        Ok(record)
    }

    /// 更新最后同步时间
    pub async fn update_last_synced_at(&self, id: i64, timestamp_ms: i64) -> CoreResult<()> {
        sqlx::query("UPDATE sync_configs SET last_synced_at = ?, updated_at = ? WHERE id = ?")
            .bind(timestamp_ms)
            .bind(timestamp_ms)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// 更新同步模式
    pub async fn update_sync_mode(&self, id: i64, mode: &str) -> CoreResult<()> {
        let now = chrono::Utc::now().timestamp_millis();
        sqlx::query("UPDATE sync_configs SET sync_mode = ?, updated_at = ? WHERE id = ?")
            .bind(mode)
            .bind(now)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// 更新同步模式字段（sync_on_change + sync_interval）
    ///
    /// 供"同步模式设置 UI"调用：用户选择"修改后立即同步"和"定时间隔"后，
    /// 通过此方法更新 DB 中的 sync_on_change / sync_interval 字段。
    /// - sync_on_change: 0=关闭, 非0=开启
    /// - sync_interval: 0=关闭定时同步, 10/30/60=分钟间隔
    pub async fn update_sync_mode_fields(
        &self,
        id: i64,
        sync_on_change: i64,
        sync_interval: i64,
    ) -> CoreResult<()> {
        let now = chrono::Utc::now().timestamp_millis();
        sqlx::query(
            "UPDATE sync_configs SET sync_on_change = ?, sync_interval = ?, updated_at = ?, version = version + 1 WHERE id = ?",
        )
        .bind(sync_on_change)
        .bind(sync_interval)
        .bind(now)
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// 重置最后同步时间为 NULL
    ///
    /// 协议变更时调用，确保下次同步全量拉取新云端数据。
    /// 替代 Dart 侧 `dbExecuteRaw('UPDATE sync_configs SET last_synced_at = NULL ...')`。
    pub async fn reset_last_synced_at(&self, id: i64) -> CoreResult<()> {
        let now = chrono::Utc::now().timestamp_millis();
        sqlx::query("UPDATE sync_configs SET last_synced_at = NULL, updated_at = ? WHERE id = ?")
            .bind(now)
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// 更新激活状态
    pub async fn update_active_status(&self, id: i64, is_active: bool) -> CoreResult<()> {
        let now = chrono::Utc::now().timestamp_millis();
        let mut tx = self.pool.begin().await?;
        // 激活互斥：若激活此配置，先取消其他配置的激活
        if is_active {
            sqlx::query(
                "UPDATE sync_configs SET is_active = 0, updated_at = ? WHERE id != ? AND is_active = 1",
            )
            .bind(now)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("UPDATE sync_configs SET is_active = ?, updated_at = ? WHERE id = ?")
            .bind(if is_active { 1 } else { 0 })
            .bind(now)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// 软删除配置
    pub async fn soft_delete_config(&self, id: i64) -> CoreResult<bool> {
        let now = chrono::Utc::now().timestamp_millis();
        let result = sqlx::query(
            "UPDATE sync_configs SET deleted_at = ?, updated_at = ?, is_active = 0, \
             credential = '', session_token = '' WHERE id = ? AND deleted_at IS NULL",
        )
        .bind(now)
        .bind(now)
        .bind(id)
        .execute(&self.pool)
        .await?;
        Ok(result.rows_affected() > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::sync_config::SyncConfigSaveInput;

    async fn migrated_pool() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!("./src/db/migrations")
            .run(&pool)
            .await
            .unwrap();
        pool
    }

    fn sample_input() -> SyncConfigSaveInput {
        SyncConfigSaveInput {
            id: None,
            protocol: "webdav".to_string(),
            endpoint: "https://dav-a.example".to_string(),
            bucket: "bucket-a".to_string(),
            region: "region-a".to_string(),
            path: "/path-a".to_string(),
            device_id: "device-a".to_string(),
            credential: "cred-a".to_string(),
            encryption_key_id: "key-a".to_string(),
            merge_strategy: "remote".to_string(),
            sync_mode: "full".to_string(),
            max_update_age_hours: 12,
            is_encrypted: 1,
            is_active: 1,
            is_auto_sync: 1,
            sync_interval: 30,
            sync_on_change: 60,
            concurrent_reqs: 3,
            timeout: 45,
            skip_tls_verify: 1,
            session_token: "sts-a".to_string(),
            targets: "todos,notes".to_string(),
            local_path: Some("/local/a".to_string()),
            schedule_type: "daily".to_string(),
            schedule_time: Some("03:30".to_string()),
            schedule_weekday: Some(2),
            sync_scope: "all".to_string(),
            full_sync_interval: 7,
            history_keep_count: 5,
            notify_progress: 1,
        }
    }

    /// P0-3：INSERT 的 ?? 占位符与绑定值必须逐列对齐（曾因少一个占位符整体错位）
    #[tokio::test]
    async fn save_config_roundtrips_every_sql_field_on_insert_and_update() {
        let pool = migrated_pool().await;
        let repo = SyncConfigRepo::new(pool.clone());

        let saved = repo.save_config(&sample_input()).await.unwrap();
        assert_eq!(saved.protocol, "webdav");
        assert_eq!(saved.endpoint, "https://dav-a.example");
        assert_eq!(saved.bucket, "bucket-a");
        assert_eq!(saved.region, "region-a");
        assert_eq!(saved.path, "/path-a");
        assert_eq!(saved.device_id, "device-a");
        assert_eq!(saved.credential, "cred-a");
        assert_eq!(saved.encryption_key_id, "key-a");
        assert_eq!(saved.merge_strategy, "remote");
        assert_eq!(saved.sync_mode, "full");
        assert_eq!(saved.max_update_age_hours, 12);
        assert_eq!(saved.is_encrypted, 1);
        assert_eq!(saved.is_active, 1);
        assert_eq!(saved.is_auto_sync, 1);
        assert_eq!(saved.sync_interval, 30);
        assert_eq!(saved.sync_on_change, 60);
        assert_eq!(saved.concurrent_reqs, 3);
        assert_eq!(saved.timeout, 45);
        assert_eq!(saved.skip_tls_verify, 1);
        assert_eq!(saved.session_token, "sts-a");
        assert_eq!(saved.targets, "todos,notes");
        assert_eq!(saved.local_path.as_deref(), Some("/local/a"));
        assert_eq!(saved.schedule_type, "daily");
        assert_eq!(saved.schedule_time.as_deref(), Some("03:30"));
        assert_eq!(saved.schedule_weekday, Some(2));
        assert_eq!(saved.sync_scope, "all");
        assert_eq!(saved.full_sync_interval, 7);
        assert_eq!(saved.history_keep_count, 5);
        assert_eq!(saved.notify_progress, 1);
        assert_eq!(saved.version, 1, "新建固定 version=1");

        let mut updated_input = sample_input();
        updated_input.id = Some(saved.id);
        updated_input.endpoint = "https://dav-b.example".to_string();
        updated_input.credential = "cred-b".to_string();
        updated_input.session_token = "sts-b".to_string();
        updated_input.timeout = 99;
        updated_input.notify_progress = 0;
        updated_input.local_path = None;
        updated_input.schedule_time = None;
        let updated = repo.save_config(&updated_input).await.unwrap();
        assert_eq!(updated.endpoint, "https://dav-b.example");
        assert_eq!(updated.credential, "cred-b");
        assert_eq!(updated.session_token, "sts-b");
        assert_eq!(updated.timeout, 99);
        assert_eq!(updated.notify_progress, 0);
        assert_eq!(updated.local_path, None);
        assert_eq!(updated.schedule_time, None);
        assert_eq!(updated.protocol, "webdav", "未改字段保持原值");
        assert_eq!(updated.version, 2, "更新 version 自增");

        let deleted = repo.soft_delete_config(saved.id).await.unwrap();
        assert!(deleted);
        let mut conn = pool.acquire().await.unwrap();
        let (cred, token): (String, String) =
            sqlx::query_as("SELECT credential, session_token FROM sync_configs WHERE id = ?")
                .bind(saved.id)
                .fetch_one(&mut *conn)
                .await
                .unwrap();
        assert_eq!(cred, "", "软删除必须清空凭据");
        assert_eq!(token, "", "软删除必须清空 STS 会话令牌");
    }
}
