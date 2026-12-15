//! Pure-Rust ACID persistence repository backed by `redb`.
//!
//! Encapsulates all local storage concerns: saved accounts, last-used environments,
//! user settings, offline API response caching, and notification deduplication keys.

use std::path::PathBuf;

use anyhow::{Context, Result};
use chrono::Utc;
use directories::ProjectDirs;
use redb::{Database, ReadableTable, TableDefinition};
use serde::{de::DeserializeOwned, Serialize};

use super::config::{AppSettings, RecentSite, SavedAccount};

const ACCOUNTS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("accounts");
const RECENT_SITES_TABLE: TableDefinition<&str, &str> = TableDefinition::new("recent_sites");
const SETTINGS_TABLE: TableDefinition<&str, &str> = TableDefinition::new("kv_settings");
const CACHE_TABLE: TableDefinition<&str, &str> = TableDefinition::new("api_cache");
const SEEN_ALERTS_TABLE: TableDefinition<&str, i64> = TableDefinition::new("seen_alerts");

/// Encapsulated local database repository for accounts, settings, and offline cache.
pub struct StorageRepository {
    db: Database,
    data_dir: PathBuf,
}

impl StorageRepository {
    /// Opens or creates the local `redb` database in the OS user data directory.
    pub fn open() -> Result<Self> {
        let data_dir = ProjectDirs::from("org", "MoodleDesktop", "MoodleDesktop")
            .map(|p| p.data_local_dir().to_path_buf())
            .unwrap_or_else(|| PathBuf::from(".moodle-desktop"));

        Self::open_in_dir(data_dir)
    }

    /// Opens an isolated ephemeral `redb` database in the OS temp directory (used by `--demo`).
    pub fn open_ephemeral() -> Result<Self> {
        let data_dir =
            std::env::temp_dir().join(format!("moodle-desktop-demo-{}", std::process::id()));
        Self::open_in_dir(data_dir)
    }

    fn open_in_dir(data_dir: PathBuf) -> Result<Self> {
        std::fs::create_dir_all(&data_dir)
            .with_context(|| format!("Failed to create app data dir {:?}", data_dir))?;

        let db_path = data_dir.join("moodle_desktop.redb");
        let db = Database::create(&db_path)
            .with_context(|| format!("Failed to open database {:?}", db_path))?;

        let repo = Self { db, data_dir };
        repo.init_tables()?;
        Ok(repo)
    }

    /// Returns the local application data directory path (used for toast icons and DB files).
    pub fn data_dir(&self) -> &PathBuf {
        &self.data_dir
    }

    fn init_tables(&self) -> Result<()> {
        let write_txn = self.db.begin_write()?;
        {
            let accounts = write_txn.open_table(ACCOUNTS_TABLE)?;
            let mut recent = write_txn.open_table(RECENT_SITES_TABLE)?;
            let mut settings = write_txn.open_table(SETTINGS_TABLE)?;
            let _ = write_txn.open_table(CACHE_TABLE)?;
            let _ = write_txn.open_table(SEEN_ALERTS_TABLE)?;

            // One-time cleanup: remove legacy pre-seeded site if user never signed into it.
            if settings.get("v2_removed_default_seed")?.is_none() {
                let has_vsemba = accounts
                    .iter()?
                    .filter_map(|r| r.ok())
                    .filter_map(|(_, v)| serde_json::from_str::<SavedAccount>(v.value()).ok())
                    .any(|a| a.site_url.contains("moodle.vsemba.sk"));
                if !has_vsemba {
                    recent.remove("https://moodle.vsemba.sk")?;
                }
                settings.insert("v2_removed_default_seed", "1")?;
            }
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn load_settings(&self) -> AppSettings {
        let Ok(read_txn) = self.db.begin_read() else {
            return AppSettings::default();
        };
        let Ok(table) = read_txn.open_table(SETTINGS_TABLE) else {
            return AppSettings::default();
        };
        table
            .get("app_settings")
            .ok()
            .flatten()
            .and_then(|v| serde_json::from_str(v.value()).ok())
            .unwrap_or_default()
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<()> {
        let json = serde_json::to_string(settings)?;
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(SETTINGS_TABLE)?;
            table.insert("app_settings", json.as_str())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn upsert_recent_site(&self, site_url: &str, site_name: &str) -> Result<()> {
        let key = site_url.trim_end_matches('/').to_string();
        let entry = RecentSite {
            site_url: key.clone(),
            site_name: site_name.to_string(),
            last_used_at: Utc::now().timestamp(),
        };
        let json = serde_json::to_string(&entry)?;
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(RECENT_SITES_TABLE)?;
            table.insert(key.as_str(), json.as_str())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn remove_recent_site(&self, site_url: &str) -> Result<()> {
        let key = site_url.trim_end_matches('/');
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(RECENT_SITES_TABLE)?;
            table.remove(key)?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn list_recent_sites(&self) -> Result<Vec<RecentSite>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(RECENT_SITES_TABLE)?;
        let mut sites = Vec::new();
        for item in table.iter()? {
            let (_, val) = item?;
            if let Ok(site) = serde_json::from_str::<RecentSite>(val.value()) {
                sites.push(site);
            }
        }
        sites.sort_by(|a, b| b.last_used_at.cmp(&a.last_used_at));
        sites.truncate(12);
        Ok(sites)
    }

    pub fn list_accounts(&self) -> Result<Vec<SavedAccount>> {
        let read_txn = self.db.begin_read()?;
        let table = read_txn.open_table(ACCOUNTS_TABLE)?;
        let mut accounts = Vec::new();
        for item in table.iter()? {
            let (_, val) = item?;
            if let Ok(acc) = serde_json::from_str::<SavedAccount>(val.value()) {
                accounts.push(acc);
            }
        }
        accounts.sort_by(|a, b| {
            b.is_active
                .cmp(&a.is_active)
                .then_with(|| b.last_used_at.cmp(&a.last_used_at))
        });
        Ok(accounts)
    }

    pub fn get_active_account(&self) -> Result<Option<SavedAccount>> {
        Ok(self.list_accounts()?.into_iter().find(|a| a.is_active))
    }

    pub fn upsert_account(&self, account: &SavedAccount, make_active: bool) -> Result<()> {
        let existing = self.list_accounts()?;
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(ACCOUNTS_TABLE)?;
            for mut acc in existing {
                if acc.site_url == account.site_url
                    && acc.user_id == account.user_id
                    && acc.id != account.id
                {
                    table.remove(acc.id.as_str())?;
                    continue;
                }
                if make_active && acc.is_active && acc.id != account.id {
                    acc.is_active = false;
                    let json = serde_json::to_string(&acc)?;
                    table.insert(acc.id.as_str(), json.as_str())?;
                }
            }

            let mut to_save = account.clone();
            if make_active {
                to_save.is_active = true;
            }
            let json = serde_json::to_string(&to_save)?;
            table.insert(to_save.id.as_str(), json.as_str())?;
        }
        write_txn.commit()?;
        self.upsert_recent_site(&account.site_url, &account.site_name)?;
        Ok(())
    }

    pub fn set_active_account(&self, account_id: &str) -> Result<()> {
        let existing = self.list_accounts()?;
        let now = Utc::now().timestamp();
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(ACCOUNTS_TABLE)?;
            for mut acc in existing {
                acc.is_active = acc.id == account_id;
                if acc.is_active {
                    acc.last_used_at = now;
                }
                let json = serde_json::to_string(&acc)?;
                table.insert(acc.id.as_str(), json.as_str())?;
            }
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn deactivate_all_accounts(&self) -> Result<()> {
        let existing = self.list_accounts()?;
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(ACCOUNTS_TABLE)?;
            for mut acc in existing {
                if acc.is_active {
                    acc.is_active = false;
                    let json = serde_json::to_string(&acc)?;
                    table.insert(acc.id.as_str(), json.as_str())?;
                }
            }
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn delete_account(&self, account_id: &str) -> Result<()> {
        self.clear_cache(account_id)?;
        let prefix = format!("{account_id}::");
        let write_txn = self.db.begin_write()?;
        {
            let mut accounts = write_txn.open_table(ACCOUNTS_TABLE)?;
            accounts.remove(account_id)?;

            let mut seen = write_txn.open_table(SEEN_ALERTS_TABLE)?;
            let keys: Vec<String> = seen
                .iter()?
                .filter_map(|r| r.ok())
                .map(|(k, _)| k.value().to_string())
                .filter(|k| k.starts_with(&prefix))
                .collect();
            for k in keys {
                seen.remove(k.as_str())?;
            }
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn save_cache<T: Serialize>(&self, account_id: &str, key: &str, value: &T) -> Result<()> {
        let full_key = format!("{account_id}::{key}");
        let json = serde_json::to_string(value)?;
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(CACHE_TABLE)?;
            table.insert(full_key.as_str(), json.as_str())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn load_cache<T: DeserializeOwned>(&self, account_id: &str, key: &str) -> Option<T> {
        let full_key = format!("{account_id}::{key}");
        let read_txn = self.db.begin_read().ok()?;
        let table = read_txn.open_table(CACHE_TABLE).ok()?;
        let val = table.get(full_key.as_str()).ok()??;
        serde_json::from_str(val.value()).ok()
    }

    pub fn clear_cache(&self, account_id: &str) -> Result<()> {
        let prefix = format!("{account_id}::");
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(CACHE_TABLE)?;
            let keys: Vec<String> = table
                .iter()?
                .filter_map(|r| r.ok())
                .map(|(k, _)| k.value().to_string())
                .filter(|k| k.starts_with(&prefix))
                .collect();
            for k in keys {
                table.remove(k.as_str())?;
            }
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn has_seen_alert(&self, account_id: &str, alert_key: &str) -> bool {
        let full_key = format!("{account_id}::{alert_key}");
        let Ok(read_txn) = self.db.begin_read() else {
            return false;
        };
        let Ok(table) = read_txn.open_table(SEEN_ALERTS_TABLE) else {
            return false;
        };
        table.get(full_key.as_str()).ok().flatten().is_some()
    }

    pub fn mark_alert_seen(&self, account_id: &str, alert_key: &str) -> Result<()> {
        let full_key = format!("{account_id}::{alert_key}");
        let now = Utc::now().timestamp();
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(SEEN_ALERTS_TABLE)?;
            table.insert(full_key.as_str(), now)?;
        }
        write_txn.commit()?;
        Ok(())
    }
}
