//! The host with what it needs of this device.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{anyhow, Context};
use aperio_host::{Host, HostObserver, LogSink, Setup};
use cal_core::failure_words::Failure;
use plugin_core::PluginManager;
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::runtime::Runtime;

use crate::{adapters, FileSecrets};

/// As many as the tablets with the fewest cores have.
const WORKERS: usize = 2;
/// How long the app may take to send what is new before it ends.
const LEAVES_WITHIN: Duration = Duration::from_secs(5);

/// The host with the runtime it lives in.
pub struct Engine {
    host: Arc<Host>,
    runtime: Runtime,
}

/// What became of a call.
pub type Answer<T> = Result<T, Failure>;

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
                licences: include_str!(concat!(env!("OUT_DIR"), "/licences.json")),
            })
            .map_err(|err| anyhow!(err.message))?
        };
        Ok(Self { host, runtime })
    }

    /// Do what the call `name` asks, and wait until it is done: for what this device knows.
    pub fn ask<T: DeserializeOwned>(&self, name: &str, arguments: &Value) -> Answer<T> {
        let arguments = arguments.to_string();
        read(&self.runtime.block_on(self.host.call(name, &arguments)))
    }

    /// The same once for each of `asked`, all at once and for what may go over the network.
    /// Whatever takes longer than `within` is `None`, as is what failed; it still goes on.
    pub fn ask_each<T: DeserializeOwned>(
        &self,
        name: &'static str,
        asked: impl Iterator<Item = Value>,
        within: Duration,
    ) -> Vec<Option<T>> {
        let calls = asked.map(|arguments| {
            let host = self.host.clone();
            let call = async move { host.call(name, &arguments.to_string()).await };
            self.runtime.spawn(call)
        });
        let calls: Vec<_> = calls.collect();
        self.runtime.block_on(async {
            let until = tokio::time::Instant::now() + within;
            let mut answers = Vec::new();
            for call in calls {
                let answer = tokio::time::timeout_at(until, call).await;
                let answer = answer.ok().and_then(Result::ok);
                answers.push(answer.and_then(|answer| read(&answer).ok()));
            }
            answers
        })
    }

    /// Do what the call `name` asks while the app goes on, and hand its answer to `then`: for
    /// what goes over the network.
    pub fn send(
        &self,
        name: &'static str,
        arguments: &Value,
        then: impl FnOnce(Answer<Value>) + Send + 'static,
    ) {
        let (host, arguments) = (self.host.clone(), arguments.to_string());
        self.runtime.spawn(async move {
            then(read(&host.call(name, &arguments).await));
        });
    }

    /// Do `then` after a while.
    pub fn later(&self, wait: Duration, then: impl FnOnce() + Send + 'static) {
        self.runtime.spawn(async move {
            tokio::time::sleep(wait).await;
            then();
        });
    }

    /// Somebody looks at the app from now on: a round of the sync begins, and what the
    /// accounts have is fetched, again and again.
    pub fn is_looked_at(&self) {
        self.send("app_in_front", &json!({ "yes": true }), |_| {});
    }

    /// Send what is new here before the app ends. Whoever closed it does not wait for a network
    /// that is not there: the next start sends it.
    pub fn leave(&self) {
        let sent = self.host.send_before_leaving();
        self.runtime.block_on(async {
            let _ = tokio::time::timeout(LEAVES_WITHIN, sent).await;
        });
    }
}

/// What came back of a call, as `aperio_host::HostAnswer` writes it.
fn read<T: DeserializeOwned>(answer: &str) -> Answer<T> {
    #[derive(Deserialize)]
    #[serde(rename_all = "snake_case")]
    enum Came<T> {
        Ok(T),
        Error(Failure),
    }
    match serde_json::from_str(answer) {
        Ok(Came::Ok(answer)) => Ok(answer),
        Ok(Came::Error(failure)) => Err(failure),
        Err(err) => Err(unknown(&err)),
    }
}

/// What an answer of [`Engine::send`] holds.
pub fn taken<T: DeserializeOwned>(answer: Value) -> Answer<T> {
    serde_json::from_value(answer).map_err(|err| unknown(&err))
}

/// The core answers in another way than this app was written for.
fn unknown(err: &serde_json::Error) -> Failure {
    Failure {
        message: err.to_string(),
        ..Failure::default()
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
