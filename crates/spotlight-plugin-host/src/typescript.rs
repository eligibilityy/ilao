use std::{
    cell::RefCell,
    collections::VecDeque,
    path::PathBuf,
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
        RootSearchAnswer, RootSearchQuery, RunId, SettingValues, ViewAnswer, ViewQuery, ViewSpec,
    },
    settings::plugin_values,
};

use crate::{
    network::{HttpRequest, Network, Offline},
    storage::Store,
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

#[derive(Clone)]
pub struct Options {
    pub limits: Limits,
    pub network: Arc<dyn Network>,
    pub data_folder: Option<PathBuf>,
    pub cache_folder: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self { limits: Limits::default(), network: Arc::new(Offline), data_folder: None, cache_folder: None }
    }
}

pub struct TypeScriptPlugin {
    manifest: Manifest,
    worker: Option<Sender<Job>>,
    not_started: Option<(String, Deliver, Options)>,
    settings: String,
}

enum Job {
    RootSearch { query: QueryId, text: String },
    Cancel(QueryId),
    Command(CommandRun),
    Action(ActionRun),
    View { query: QueryId, command_id: String, text: String, depth: usize },
    CloseView { still_open: usize },
    Settings(String),
}

impl TypeScriptPlugin {
    pub fn new(manifest: Manifest, source: String, deliver: Deliver) -> Self {
        Self::with_options(manifest, source, deliver, Options::default())
    }

    pub fn with_limits(manifest: Manifest, source: String, deliver: Deliver, limits: Limits) -> Self {
        Self::with_options(manifest, source, deliver, Options { limits, ..Options::default() })
    }

    pub fn with_options(manifest: Manifest, source: String, deliver: Deliver, options: Options) -> Self {
        let answers_root_search = manifest.root_search || manifest.bangs;
        let settings = defaults_of(&manifest);
        let mut plugin = Self { manifest, worker: None, not_started: Some((source, deliver, options)), settings };
        if answers_root_search {
            plugin.worker();
        }
        plugin
    }

    pub fn loaded(
        manifest: Manifest,
        source: String,
        deliver: Deliver,
        options: Options,
    ) -> Result<Self, PluginFailure> {
        let (report, outcome) = channel();
        let settings = defaults_of(&manifest);
        let worker = Some(spawn(manifest.clone(), source, deliver, options, settings.clone(), Some(report)));
        let loaded = outcome.recv().unwrap_or_else(|_| Err(PluginFailure::Threw("it stopped while loading".into())));
        loaded.map(|()| Self { manifest, worker, not_started: None, settings })
    }

    fn worker(&mut self) -> &Sender<Job> {
        let manifest = &self.manifest;
        let not_started = &mut self.not_started;
        let settings = &self.settings;
        self.worker.get_or_insert_with(|| {
            let (source, deliver, options) = not_started.take().expect("a Plugin not started has its source");
            spawn(manifest.clone(), source, deliver, options, settings.clone(), None)
        })
    }

    fn send(&mut self, job: Job) {
        let _ = self.worker().send(job);
    }
}

fn defaults_of(manifest: &Manifest) -> String {
    serde_json::to_string(&plugin_values(&manifest.settings, None).0).expect("settings are JSON")
}

fn spawn(
    manifest: Manifest,
    source: String,
    deliver: Deliver,
    options: Options,
    settings: String,
    report_load: Option<Sender<Result<(), PluginFailure>>>,
) -> Sender<Job> {
    let (jobs, inbox) = channel();
    std::thread::Builder::new()
        .name(format!("plugin {}", manifest.id))
        .spawn(move || {
            let worker = Worker::new(manifest, source, deliver, options, settings);
            if let Some(report) = report_load {
                let loaded =
                    worker.runtime.as_ref().map_or(Ok(()), |r| r.definition.as_ref().map(|_| ()).map_err(Clone::clone));
                let _ = report.send(loaded);
            }
            worker.serve(inbox)
        })
        .expect("a Plugin thread starts");
    jobs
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

    fn view_results(&mut self, query: &ViewQuery) -> ViewAnswer {
        let (command_id, text) = (query.command_id.clone(), query.text.clone());
        self.send(Job::View { query: query.id, command_id, text, depth: query.depth });
        ViewAnswer::Later
    }

    fn close_view(&mut self, still_open: usize) {
        self.send(Job::CloseView { still_open });
    }

    fn settings_changed(&mut self, values: &SettingValues) {
        self.settings = serde_json::to_string(values).expect("settings are JSON");
        if let Some(worker) = &self.worker {
            let _ = worker.send(Job::Settings(self.settings.clone()));
        }
    }
}

struct Worker {
    manifest: Manifest,
    source: String,
    deliver: Deliver,
    limits: Limits,
    network: Arc<dyn Network>,
    deadline: Arc<Mutex<Option<Instant>>>,
    interrupted: Arc<AtomicBool>,
    runtime: Option<PluginRuntime>,
    backlog: VecDeque<Job>,
    stores: Stores,
    view: Option<OpenView>,
}

#[derive(Clone)]
struct Stores {
    storage: Rc<RefCell<Store>>,
    cache: Rc<RefCell<Store>>,
    settings: Rc<RefCell<String>>,
}

struct OpenView {
    command_id: String,
    query: QueryId,
}

struct PluginRuntime {
    context: Context,
    definition: Result<Persistent<Object<'static>>, PluginFailure>,
    requests: Rc<RefCell<Vec<Request>>>,
    quickjs: Runtime,
}

impl Worker {
    fn new(manifest: Manifest, source: String, deliver: Deliver, options: Options, settings: String) -> Self {
        let deadline = Arc::new(Mutex::new(None));
        let interrupted = Arc::new(AtomicBool::new(false));
        let open =
            |folder: Option<PathBuf>, file: &str| Rc::new(RefCell::new(Store::open(folder.map(|f| f.join(file)))));
        let stores = Stores {
            storage: open(options.data_folder, "storage.json"),
            cache: open(options.cache_folder, "cache.json"),
            settings: Rc::new(RefCell::new(settings)),
        };
        let mut worker = Self {
            manifest,
            source,
            deliver,
            limits: options.limits,
            network: options.network,
            deadline,
            interrupted,
            runtime: None,
            backlog: VecDeque::new(),
            stores,
            view: None,
        };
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
            let network = Fetching { network: self.network.clone(), deadline: self.deadline.clone() };
            install_api(&ctx, &self.manifest.permissions, &requests, &self.stores, network)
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
                Job::Settings(json) => *self.stores.settings.borrow_mut() = json,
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
                Job::Action(run) if run.in_view && self.view.is_none() => {
                    self.answer(run.id, Err(PluginFailure::Threw("its View had closed".into())));
                }
                Job::Action(run) if run.in_view => {
                    let values =
                        run.form.as_ref().map(|form| serde_json::to_string(form).expect("form values as JSON"));
                    let outcome = self.call_for_text(
                        |definition| {
                            let host: Object = definition.get("__view")?;
                            host.get::<_, Function>("act")?.call((run.result_id, run.action_id, values))
                        },
                        true,
                    );
                    let (outcome, view) = match outcome {
                        Ok((requests, view)) => (Ok(requests), view),
                        Err(failure) => (Err(failure), None),
                    };
                    self.answer(run.id, outcome);
                    if let (Some(json), Some(open)) = (view, &self.view) {
                        let query = open.query;
                        self.deliver_view(query, Ok(json));
                    }
                }
                Job::Action(run) => {
                    let outcome = self.call(|definition| {
                        let run_action: Function = definition.get("runAction")?;
                        run_action.call((run.result_id, run.action_id))
                    });
                    self.answer(run.id, outcome);
                }
                Job::View { query, command_id, text, depth } => {
                    let replaced = self.backlog.iter().any(|j| matches!(j, Job::View { .. } | Job::CloseView { .. }));
                    if replaced {
                        continue;
                    }
                    let opening = self.view.as_ref().is_none_or(|v| v.command_id != command_id);
                    let id = command_id.clone();
                    let outcome = self.call_for_text(
                        |definition| {
                            let host: Object = definition.get("__view")?;
                            if opening {
                                let commands: Object = definition.get("commands")?;
                                let component: Value = commands.get(id.as_str())?;
                                host.get::<_, Function>("open")?.call((component, text))
                            } else {
                                host.get::<_, Function>("search")?.call((text, depth))
                            }
                        },
                        true,
                    );
                    self.view = outcome.is_ok().then_some(OpenView { command_id, query });
                    let json =
                        outcome.and_then(|(_, json)| json.ok_or(PluginFailure::Threw("the View is missing".into())));
                    self.deliver_view(query, json);
                }
                Job::CloseView { still_open } => {
                    if self.view.is_some() {
                        let still_open = self.within(self.limits.run, |runtime, definition| {
                            runtime.context.with(|ctx| {
                                let closed = definition.restore(&ctx).and_then(|definition| {
                                    let host: Object = definition.get("__view")?;
                                    host.get::<_, Function>("close")?.call::<_, bool>((still_open,))
                                });
                                closed.catch(&ctx).map_err(failure_of)
                            })
                        });
                        if !still_open.unwrap_or(false) {
                            self.view = None;
                        }
                    }
                }
            }
            if self.runtime.is_none() {
                self.view = None;
            }
        }
    }

    fn deliver_view(&self, query: QueryId, json: Result<String, PluginFailure>) {
        let plugin = self.manifest.id.clone();
        let list = json.and_then(|json| {
            serde_json::from_str::<ViewSpec>(&json)
                .map_err(|e| PluginFailure::Threw(format!("its View doesn't fit: {e}")))
        });
        (self.deliver)(match list {
            Ok(list) => Input::ViewResults { plugin, query, list },
            Err(failure) => {
                eprintln!("Plugin {plugin} failed to show its View: {failure:?}");
                Input::ViewFailed { plugin, query, failure }
            }
        });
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
        self.call_for_text(f, false).map(|(requests, _)| requests)
    }

    fn call_for_text<F>(&mut self, f: F, view: bool) -> Result<(Vec<Request>, Option<String>), PluginFailure>
    where
        F: for<'js> FnOnce(Object<'js>) -> rquickjs::Result<Value<'js>>,
    {
        self.within(self.limits.run, |runtime, definition| {
            runtime.requests.borrow_mut().clear();
            let text = runtime.context.with(|ctx| {
                let called = definition.clone().restore(&ctx).and_then(f);
                called.and_then(settle).and_then(text_of).catch(&ctx).map_err(failure_of)
            })?;
            if !view {
                return Ok((std::mem::take(&mut *runtime.requests.borrow_mut()), text));
            }
            let rendered = runtime.context.with(|ctx| {
                if let Ok((never, _, _)) = ctx.promise() {
                    let _ = never.finish::<Value>();
                    let _ = ctx.catch();
                }
                let rendered = definition.restore(&ctx).and_then(|definition| {
                    let host: Object = definition.get("__view")?;
                    match host.get::<_, Option<Function>>("rendered")? {
                        Some(rendered) => rendered.call(()),
                        None => Ok(Value::new_null(ctx.clone())),
                    }
                });
                rendered.and_then(text_of).catch(&ctx).map_err(failure_of)
            })?;
            Ok((std::mem::take(&mut *runtime.requests.borrow_mut()), rendered.or(text)))
        })
    }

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

fn text_of(value: Value<'_>) -> rquickjs::Result<Option<String>> {
    value.as_string().map(|s| s.to_string()).transpose()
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
    stores: &Stores,
    network: Fetching,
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
        "showInExplorer",
        Function::new(ctx.clone(), ask(Some(Permission::Open), |path| Request::ShowInExplorer { path }))?,
    )?;
    api.set(
        "copy",
        Function::new(ctx.clone(), ask(Some(Permission::ClipboardWrite), |text| Request::CopyToClipboard { text }))?,
    )?;
    api.set("setQuery", Function::new(ctx.clone(), ask(None, |text| Request::SetQuery { text }))?)?;
    api.set("paste", Function::new(ctx.clone(), ask(Some(Permission::Paste), |text| Request::Paste { text }))?)?;
    api.set("hud", Function::new(ctx.clone(), ask(None, |message| Request::Hud { message }))?)?;
    let (system_requests, may_use_system) = (requests.clone(), permissions.contains(&Permission::System));
    api.set(
        "system",
        Function::new(ctx.clone(), move |ctx: Ctx<'_>, name: String| -> rquickjs::Result<()> {
            if !may_use_system {
                return Err(rquickjs::Exception::throw_message(&ctx, "missing Permission: system"));
            }
            let action = serde_json::from_value(serde_json::Value::String(name.clone()))
                .map_err(|_| rquickjs::Exception::throw_message(&ctx, &format!("no such system action: {name}")))?;
            system_requests.borrow_mut().push(Request::System { action });
            Ok(())
        })?,
    )?;
    for (name, request) in [("pushView", Request::PushView), ("popView", Request::PopView)] {
        let requests = requests.clone();
        api.set(name, Function::new(ctx.clone(), move || requests.borrow_mut().push(request.clone()))?)?;
    }
    for (prefix, store) in [("storage", &stores.storage), ("cache", &stores.cache)] {
        let (get, set, remove) = (store.clone(), store.clone(), store.clone());
        api.set(format!("{prefix}Get"), Function::new(ctx.clone(), move |key: String| get.borrow().get(&key))?)?;
        api.set(
            format!("{prefix}Set"),
            Function::new(ctx.clone(), move |ctx: Ctx<'_>, key: String, json: String| {
                set.borrow_mut()
                    .set(key, &json)
                    .map_err(|e| rquickjs::Exception::throw_message(&ctx, &format!("could not store {json}: {e}")))
            })?,
        )?;
        api.set(
            format!("{prefix}Remove"),
            Function::new(ctx.clone(), move |key: String| remove.borrow_mut().remove(&key))?,
        )?;
    }
    let may_fetch = permissions.contains(&Permission::Network);
    api.set(
        "fetch",
        Function::new(ctx.clone(), move |ctx: Ctx<'_>, request: String| -> rquickjs::Result<String> {
            if !may_fetch {
                return Err(rquickjs::Exception::throw_message(&ctx, "missing Permission: network"));
            }
            let request = network.request(&request).map_err(|e| rquickjs::Exception::throw_message(&ctx, &e))?;
            let response = network.send(&request).map_err(|e| rquickjs::Exception::throw_message(&ctx, &e))?;
            Ok(serde_json::json!({ "status": response.status, "body": response.body }).to_string())
        })?,
    )?;
    let settings = stores.settings.clone();
    api.set("settings", Function::new(ctx.clone(), move || settings.borrow().clone())?)?;
    ctx.globals().set("__spotlight", api)
}

struct Fetching {
    network: Arc<dyn Network>,
    deadline: Arc<Mutex<Option<Instant>>>,
}

impl Fetching {
    fn request(&self, json: &str) -> Result<HttpRequest, String> {
        #[derive(serde::Deserialize)]
        struct Asked {
            url: String,
            method: Option<String>,
            #[serde(default)]
            headers: Vec<(String, String)>,
            body: Option<String>,
        }
        let asked: Asked = serde_json::from_str(json).map_err(|e| format!("fetch was asked for oddly: {e}"))?;
        let method = asked.method.map_or("GET".into(), |m| m.to_uppercase());
        Ok(HttpRequest { method, url: asked.url, headers: asked.headers, body: asked.body })
    }

    fn send(&self, request: &HttpRequest) -> Result<crate::HttpResponse, String> {
        let started = Instant::now();
        let paused = self.deadline.lock().unwrap().take();
        let response = self.network.send(request);
        *self.deadline.lock().unwrap() = paused.map(|deadline| deadline + started.elapsed());
        response
    }
}
