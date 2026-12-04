use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use rquickjs::{CatchResultExt, CaughtError, Context, Ctx, Function, Module, Object, Persistent, Runtime, Value};
use spotlight_core::{
    Input,
    protocol::{
        ActionRun, Answer, CommandRun, Manifest, Permission, Plugin, PluginFailure, QueryId, Request, ResultSpec,
        RootSearchAnswer, RootSearchQuery, RunId,
    },
};

pub type Deliver = Arc<dyn Fn(Input) + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    pub root_search: Duration,
    pub run: Duration,
    pub memory: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { root_search: Duration::from_secs(1), run: Duration::from_secs(5), memory: 64 * 1024 * 1024 }
    }
}

pub struct TypeScriptPlugin {
    manifest: Manifest,
    worker: Option<Sender<Job>>,
    not_started: Option<(String, Deliver, Limits)>,
}

enum Job {
    RootSearch { query: QueryId, text: String },
    Cancel(QueryId),
    Command(CommandRun),
    Action(ActionRun),
}

impl TypeScriptPlugin {
    pub fn new(manifest: Manifest, source: String, deliver: Deliver) -> Self {
        Self::with_limits(manifest, source, deliver, Limits::default())
    }

    pub fn with_limits(manifest: Manifest, source: String, deliver: Deliver, limits: Limits) -> Self {
        let answers_root_search = manifest.root_search || manifest.bangs;
        let mut plugin = Self { manifest, worker: None, not_started: Some((source, deliver, limits)) };
        if answers_root_search {
            plugin.worker();
        }
        plugin
    }

    fn worker(&mut self) -> &Sender<Job> {
        let manifest = &self.manifest;
        let not_started = &mut self.not_started;
        self.worker.get_or_insert_with(|| {
            let (source, deliver, limits) = not_started.take().expect("a Plugin not started has its source");
            let (jobs, inbox) = channel();
            let worker_manifest = manifest.clone();
            std::thread::Builder::new()
                .name(format!("plugin {}", manifest.id))
                .spawn(move || Worker::new(worker_manifest, source, deliver, limits).serve(inbox))
                .expect("a Plugin thread starts");
            jobs
        })
    }

    fn send(&mut self, job: Job) {
        let _ = self.worker().send(job);
    }
}

impl Plugin for TypeScriptPlugin {
    fn manifest(&self) -> Manifest {
        self.manifest.clone()
    }

    fn root_search(&mut self, query: &RootSearchQuery) -> RootSearchAnswer {
        self.send(Job::RootSearch { query: query.id, text: query.text.clone() });
        RootSearchAnswer::Later
    }

    fn cancel_root_search(&mut self, query: QueryId) {
        self.send(Job::Cancel(query));
    }

    fn run_command(&mut self, run: &CommandRun) -> Answer {
        self.send(Job::Command(run.clone()));
        Answer::Later
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        self.send(Job::Action(run.clone()));
        Answer::Later
    }
}

struct Worker {
    manifest: Manifest,
    source: String,
    deliver: Deliver,
    limits: Limits,
    deadline: Arc<Mutex<Option<Instant>>>,
    interrupted: Arc<AtomicBool>,
    runtime: Option<PluginRuntime>,
    backlog: VecDeque<Job>,
}

struct PluginRuntime {
    context: Context,
    definition: Result<Persistent<Object<'static>>, PluginFailure>,
    requests: Rc<RefCell<Vec<Request>>>,
    quickjs: Runtime,
}

impl Worker {
    fn new(manifest: Manifest, source: String, deliver: Deliver, limits: Limits) -> Self {
        let deadline = Arc::new(Mutex::new(None));
        let interrupted = Arc::new(AtomicBool::new(false));
        let mut worker =
            Self { manifest, source, deliver, limits, deadline, interrupted, runtime: None, backlog: VecDeque::new() };
        worker.runtime();
        worker
    }

    fn runtime(&mut self) -> &PluginRuntime {
        if self.runtime.is_none() {
            let runtime = self.start_runtime();
            self.runtime = Some(runtime);
        }
        self.runtime.as_ref().expect("a runtime was just started")
    }

    fn start_runtime(&self) -> PluginRuntime {
        let runtime = Runtime::new().expect("a QuickJS runtime");
        runtime.set_memory_limit(self.limits.memory);
        let (deadline, interrupted) = (self.deadline.clone(), self.interrupted.clone());
        runtime.set_interrupt_handler(Some(Box::new(move || {
            let over = deadline.lock().unwrap().is_some_and(|deadline| Instant::now() >= deadline);
            if over {
                interrupted.store(true, Ordering::Relaxed);
            }
            over
        })));
        let context = Context::full(&runtime).expect("a QuickJS context");
        let requests = Rc::new(RefCell::new(vec![]));
        self.start_clock(self.limits.run);
        let definition = context.with(|ctx| {
            install_api(&ctx, &self.manifest.permissions, &requests)
                .and_then(|()| load(&ctx, &self.source))
                .catch(&ctx)
                .map(|definition| Persistent::save(&ctx, definition))
                .map_err(failure_of)
        });
        *self.deadline.lock().unwrap() = None;
        let definition = definition.map_err(|failure| self.classify(failure, self.limits.run, &runtime));
        PluginRuntime { context, definition, requests, quickjs: runtime }
    }

    fn serve(mut self, inbox: Receiver<Job>) {
        loop {
            self.backlog.extend(inbox.try_iter());
            let job = match self.backlog.pop_front() {
                Some(job) => job,
                None => match inbox.recv() {
                    Ok(job) => job,
                    Err(_) => return,
                },
            };
            self.backlog.extend(inbox.try_iter());
            let plugin = self.manifest.id.clone();
            match job {
                Job::Cancel(_) => {}
                Job::RootSearch { query, text } => {
                    let replaced_or_cancelled = self.backlog.iter().any(|j| match j {
                        Job::RootSearch { .. } => true,
                        Job::Cancel(cancelled) => *cancelled == query,
                        _ => false,
                    });
                    if replaced_or_cancelled {
                        continue;
                    }
                    let answer = self.root_search(&text);
                    (self.deliver)(match answer {
                        Ok(results) => Input::RootSearchResults { plugin, query, results },
                        Err(failure) => {
                            eprintln!("Plugin {plugin} failed in rootSearch: {failure:?}");
                            Input::RootSearchFailed { plugin, query, failure }
                        }
                    });
                }
                Job::Command(run) => {
                    let outcome = self.call(|definition| {
                        let commands: Object = definition.get("commands")?;
                        let command: Function = commands.get(run.command_id.as_str())?;
                        command.call((run.query,))
                    });
                    self.answer(run.id, outcome);
                }
                Job::Action(run) => {
                    let outcome = self.call(|definition| {
                        let run_action: Function = definition.get("runAction")?;
                        run_action.call((run.result_id, run.action_id))
                    });
                    self.answer(run.id, outcome);
                }
            }
        }
    }

    fn answer(&self, run: RunId, outcome: Result<Vec<Request>, PluginFailure>) {
        let plugin = self.manifest.id.clone();
        (self.deliver)(match outcome {
            Ok(requests) => Input::Answered { plugin, run, requests },
            Err(failure) => {
                eprintln!("Plugin {plugin} failed: {failure:?}");
                Input::RunFailed { plugin, run, failure }
            }
        });
    }

    fn root_search(&mut self, text: &str) -> Result<Vec<ResultSpec>, PluginFailure> {
        let id = self.manifest.id.clone();
        let answer = self.within(self.limits.root_search, |runtime, definition| {
            runtime.context.with(|ctx| {
                (|| {
                    let definition = definition.restore(&ctx)?;
                    let root_search: Function = definition.get("rootSearch")?;
                    let signal = Object::new(ctx.clone())?;
                    signal.set("aborted", false)?;
                    let options = Object::new(ctx.clone())?;
                    options.set("signal", signal)?;
                    let value: Value = root_search.call((text, options))?;
                    let value = settle(value)?;
                    ctx.json_stringify(value)?.map(|s| s.to_string()).transpose()
                })()
                .catch(&ctx)
                .map_err(failure_of)
            })
        })?;
        Ok(match answer {
            Some(json) => serde_json::from_str(&json)
                .inspect_err(|e| eprintln!("Plugin {id} gave Results that don't fit: {e}"))
                .unwrap_or_default(),
            None => vec![],
        })
    }

    fn call<F>(&mut self, f: F) -> Result<Vec<Request>, PluginFailure>
    where
        F: for<'js> FnOnce(Object<'js>) -> rquickjs::Result<Value<'js>>,
    {
        self.within(self.limits.run, |runtime, definition| {
            runtime.requests.borrow_mut().clear();
            runtime.context.with(|ctx| {
                definition.restore(&ctx).and_then(f).and_then(settle).catch(&ctx).map(drop).map_err(failure_of)
            })?;
            Ok(std::mem::take(&mut *runtime.requests.borrow_mut()))
        })
    }

    // A Plugin stopped for time or memory loses its runtime, and so does one that didn't load,
    // so the next job starts afresh.
    fn within<T>(
        &mut self,
        limit: Duration,
        job: impl FnOnce(&PluginRuntime, Persistent<Object<'static>>) -> Result<T, PluginFailure>,
    ) -> Result<T, PluginFailure> {
        let definition = self.runtime().definition.clone();
        let outcome = match definition {
            Ok(definition) => {
                self.start_clock(limit);
                let runtime = self.runtime.as_ref().expect("a runtime was just started");
                let outcome = job(runtime, definition);
                *self.deadline.lock().unwrap() = None;
                outcome.map_err(|failure| self.classify(failure, limit, &runtime.quickjs))
            }
            Err(failure) => {
                self.runtime = None;
                Err(failure)
            }
        };
        if outcome.as_ref().is_err_and(PluginFailure::stopped) {
            self.runtime = None;
        }
        outcome
    }

    fn start_clock(&self, limit: Duration) {
        self.interrupted.store(false, Ordering::Relaxed);
        *self.deadline.lock().unwrap() = Some(Instant::now() + limit);
    }

    // A Plugin can catch running out of memory and throw something else, so the heap itself
    // is checked too.
    fn classify(&self, failure: PluginFailure, limit: Duration, runtime: &Runtime) -> PluginFailure {
        if self.interrupted.load(Ordering::Relaxed) {
            return PluginFailure::TookTooLong(limit);
        }
        runtime.run_gc();
        let near_cap = runtime.memory_usage().malloc_size as usize >= self.limits.memory / 10 * 9;
        match failure {
            PluginFailure::Threw(error) if near_cap || error == QUICKJS_OUT_OF_MEMORY => {
                PluginFailure::TooMuchMemory(self.limits.memory)
            }
            failure => failure,
        }
    }
}

const QUICKJS_OUT_OF_MEMORY: &str = "InternalError: out of memory";

fn failure_of(error: CaughtError<'_>) -> PluginFailure {
    PluginFailure::Threw(match error {
        CaughtError::Exception(e) => {
            let name: Option<String> = e.as_object().get("name").ok();
            let message = e.message().unwrap_or_default();
            match name {
                Some(name) if !message.is_empty() => format!("{name}: {message}"),
                Some(name) => name,
                None => message,
            }
        }
        CaughtError::Value(v) => v
            .ctx()
            .json_stringify(v.clone())
            .ok()
            .flatten()
            .map(|s| s.to_string().unwrap_or_default())
            .unwrap_or_else(|| format!("{v:?}")),
        CaughtError::Error(e) => e.to_string(),
    })
}

fn settle(value: Value<'_>) -> rquickjs::Result<Value<'_>> {
    match value.as_promise() {
        Some(promise) => promise.finish(),
        None => Ok(value),
    }
}

fn load<'js>(ctx: &Ctx<'js>, source: &str) -> rquickjs::Result<Object<'js>> {
    let (module, done) = Module::declare(ctx.clone(), "plugin", source)?.eval()?;
    done.finish::<()>()?;
    module.get("default")
}

fn install_api(
    ctx: &Ctx<'_>,
    permissions: &[Permission],
    requests: &Rc<RefCell<Vec<Request>>>,
) -> rquickjs::Result<()> {
    let api = Object::new(ctx.clone())?;
    let ask = |permission: Option<Permission>, make: fn(String) -> Request| {
        let requests = requests.clone();
        let allowed = permission.is_none_or(|p| permissions.contains(&p));
        move |ctx: Ctx<'_>, text: String| -> rquickjs::Result<()> {
            match permission {
                Some(p) if !allowed => {
                    Err(rquickjs::Exception::throw_message(&ctx, &format!("missing Permission: {}", p.name())))
                }
                _ => {
                    requests.borrow_mut().push(make(text));
                    Ok(())
                }
            }
        }
    };
    api.set("open", Function::new(ctx.clone(), ask(Some(Permission::Open), |target| Request::Open { target }))?)?;
    api.set(
        "copy",
        Function::new(ctx.clone(), ask(Some(Permission::ClipboardWrite), |text| Request::CopyToClipboard { text }))?,
    )?;
    api.set("setQuery", Function::new(ctx.clone(), ask(None, |text| Request::SetQuery { text }))?)?;
    ctx.globals().set("__spotlight", api)
}
