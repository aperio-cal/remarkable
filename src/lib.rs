//! Aperio on the reMarkable Paper Pro Move: what lies between the core and the tablet.
//!
//! Everything Aperio decides is in the core (`core/`). This crate opens it and hands over what only
//! the tablet has: where the database is, where passwords are kept, which adapters are there.

mod adapters;
mod secrets;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{anyhow, Context};
use aperio_host::{Host, HostObserver, LogSink, Setup};
use plugin_core::PluginManager;
use serde_json::Value;
use tokio::runtime::Runtime;

pub use secrets::FileSecrets;

/// The tablet has two cores.
const WORKERS: usize = 2;

/// The host with the runtime it lives in.
pub struct Engine {
    host: Arc<Host>,
    runtime: Runtime,
}

impl Engine {
    /// Open the database in `dir`, which is created where it is not there yet.
    pub fn open(dir: &Path, observer: Arc<dyn HostObserver>) -> anyhow::Result<Self> {
        std::fs::create_dir_all(dir).with_context(|| format!("create {}", dir.display()))?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(WORKERS)
            .enable_all()
            .build()?;
        let plugins = Arc::new(PluginManager::new(cal_core::VERSION));
        adapters::take_in(&plugins)?;
        let host = {
            let _inside = runtime.enter();
            Host::open(Setup {
                db_path: dir.join("aperio.sqlite"),
                secrets: Arc::new(FileSecrets::in_dir(dir)),
                plugins,
                logs: Arc::new(NoLog),
                observer,
            })
            .map_err(|err| anyhow!(err.message))?
        };
        Ok(Self { host, runtime })
    }

    /// Do what the call `name` asks, and wait until it is done.
    pub fn call(&self, name: &str, arguments: &Value) -> anyhow::Result<Value> {
        let answer = self
            .runtime
            .block_on(self.host.call(name, &arguments.to_string()));
        let mut answer: Value = serde_json::from_str(&answer)?;
        match answer.get_mut("ok") {
            Some(ok) => Ok(ok.take()),
            None => Err(anyhow!("{name}: {}", answer["error"])),
        }
    }

    pub fn host(&self) -> &Arc<Host> {
        &self.host
    }

    pub fn runtime(&self) -> &Runtime {
        &self.runtime
    }
}

/// No log yet.
struct NoLog;

impl LogSink for NoLog {
    fn dir(&self) -> Option<PathBuf> {
        None
    }

    fn set_level(&self, _: &str) {}
}
