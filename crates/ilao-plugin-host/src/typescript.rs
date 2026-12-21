use std::{
    cell::{Cell, RefCell},
    collections::{BTreeMap, VecDeque},
    hash::{DefaultHasher, Hash, Hasher},
    path::PathBuf,
    rc::Rc,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use ilao_core::{
    FileHashes, Input, Toast, ToastId, ToastKind,
    protocol::{
        ActionRun, Answer, CommandRun, Manifest, Permission, Plugin, PluginFailure, QueryId, Request, ResultSpec,
        RootSearchAnswer, RootSearchQuery, RunId, SettingValues, ViewAnswer, ViewQuery, ViewSpec,
    },
    settings::plugin_values,
};
use rquickjs::{
    CatchResultExt, CaughtError, Context, Ctx, Exception, Function, Module, Object, Persistent, Runtime, Value,
    function::Opt, object::Accessor,
};

use crate::{
    ClipboardBusy, Desktop,
    network::{HttpRequest, HttpResponse, Network, Offline},
    outbox::Outbox,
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
    pub desktop: Option<Arc<dyn Desktop>>,
    pub data_folder: Option<PathBuf>,
    pub cache_folder: Option<PathBuf>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            network: Arc::new(Offline),
            desktop: None,
            data_folder: None,
            cache_folder: None,
        }
    }
}

pub struct TypeScriptPlugin {
    manifest: Manifest,
    worker: Option<Sender<Job>>,
    code: (Arc<str>, Deliver, Options),
    settings: String,
    files: FileHashes,
}

enum Job {
    RootSearch { query: QueryId, text: String },
    Cancel(QueryId),
    Command(CommandRun),
    Action(ActionRun),
    View(ViewQuery),
    DropdownChanged(String),
    CloseView { still_open: usize },
    Settings(String),
    Fetched { id: u32, answer: Result<HttpResponse, String> },
    Stop,
}

impl Drop for TypeScriptPlugin {
    fn drop(&mut self) {
        self.stop();
    }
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
        let mut plugin = Self::not_started(manifest, source, deliver, options);
        if answers_root_search {
            plugin.worker();
        }
        plugin
    }

    pub fn not_started(manifest: Manifest, source: String, deliver: Deliver, options: Options) -> Self {
        let settings = defaults_of(&manifest);
        Self { manifest, worker: None, code: (source.into(), deliver, options), settings, files: FileHashes::new() }
    }

    pub(crate) fn read_from(mut self, files: FileHashes) -> Self {
        self.files = files;
        self
    }

    pub fn loaded(
        manifest: Manifest,
        source: String,
        deliver: Deliver,
        options: Options,
    ) -> Result<Self, PluginFailure> {
        let (report, outcome) = channel();
        let mut plugin = Self::not_started(manifest, source, deliver, options);
        plugin.worker = Some(plugin.spawned(Some(report)));
        let loaded = outcome.recv().unwrap_or_else(|_| Err(PluginFailure::Threw("it stopped while loading".into())));
        loaded.map(|()| plugin)
    }

    fn worker(&mut self) -> &Sender<Job> {
        if self.worker.is_none() {
            self.worker = Some(self.spawned(None));
        }
        self.worker.as_ref().expect("a started worker")
    }

    fn spawned(&self, report_load: Option<Sender<Result<(), PluginFailure>>>) -> Sender<Job> {
        let (source, deliver, options) = self.code.clone();
        spawn(self.manifest.clone(), source, deliver, options, self.settings.clone(), report_load)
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
    source: Arc<str>,
    deliver: Deliver,
    options: Options,
    settings: String,
    report_load: Option<Sender<Result<(), PluginFailure>>>,
) -> Sender<Job> {
    let (jobs, inbox) = channel();
    let answers = jobs.clone();
    std::thread::Builder::new()
        .name(format!("plugin {}", manifest.id))
        .spawn(move || {
            let worker = Worker::new(manifest, source, deliver, options, settings, answers);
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
    fn files(&self) -> FileHashes {
        self.files.clone()
    }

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
        self.send(Job::View(query.clone()));
        ViewAnswer::Later
    }

    fn dropdown_changed(&mut self, value: &str) {
        self.send(Job::DropdownChanged(value.into()));
    }

    fn close_view(&mut self, still_open: usize) {
        self.send(Job::CloseView { still_open });
    }

    fn stop(&mut self) {
        if let Some(worker) = self.worker.take() {
            let _ = worker.send(Job::Stop);
        }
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
    source: Arc<str>,
    deliver: Deliver,
    desktop: Option<Arc<dyn Desktop>>,
    limits: Limits,
    outbox: Outbox,
    next_id: Rc<Cell<u32>>,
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
    selected_text: Rc<RefCell<Option<Arc<str>>>>,
}

struct OpenView {
    command_id: String,
    query: QueryId,
    drawn: Option<ViewSpec>,
    requests_running: bool,
}

struct PluginRuntime {
    tasks: RefCell<Vec<Task>>,
    in_flight: BTreeMap<u32, InFlight>,
    working_toasts: BTreeMap<u32, WorkingToast>,
    context: Context,
    definition: Result<Persistent<Object<'static>>, PluginFailure>,
    asked: Rc<Asked>,
    quickjs: Runtime,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Owner {
    Task(u32),
    View { level: Option<u32> },
}

struct InFlight {
    owner: Owner,
    level: Option<u32>,
}

struct Task {
    id: u32,
    kind: TaskKind,
    level: Option<u32>,
    value: Option<Persistent<Value<'static>>>,
    outcome: Option<Result<Option<String>, PluginFailure>>,
    requests: Vec<Request>,
    spent: Duration,
}

enum TaskKind {
    Run { run: RunId, in_view: bool },
    RootSearch { query: QueryId, aborted: Rc<Cell<bool>> },
}

static NEXT_TOAST: AtomicU32 = AtomicU32::new(0);

struct WorkingToast {
    owner: Owner,
    failure: Option<PluginFailure>,
}

struct AskedToast {
    owner: Owner,
    toast: Toast,
    news: bool,
}

struct Asked {
    owner: Cell<Option<Owner>>,
    drawing: Cell<Option<u32>>,
    open_level: Cell<Option<u32>>,
    next_id: Rc<Cell<u32>>,
    requests: RefCell<Vec<Request>>,
    fetches: RefCell<Vec<(u32, Owner, HttpRequest)>>,
    toasts: RefCell<BTreeMap<u32, AskedToast>>,
    unhandled: RefCell<Vec<(u64, PluginFailure)>>,
}

impl Asked {
    fn owner_now(&self) -> Option<Owner> {
        let drawing = self.drawing.get().map(|level| Owner::View { level: Some(level) });
        drawing.or(self.owner.get())
    }

    fn toast(&self, id: u32, json: &str, news: bool) -> Result<(), String> {
        let owner = self.owner_now().ok_or("showToast can't be used while the Plugin is loading")?;
        let toast = serde_json::from_str(json).map_err(|e| format!("the toast doesn't fit: {e}"))?;
        let mut toasts = self.toasts.borrow_mut();
        let news = news || toasts.get(&id).is_some_and(|asked| asked.news);
        toasts.insert(id, AskedToast { owner, toast, news });
        Ok(())
    }

    fn fetch(&self, json: &str) -> Result<u32, String> {
        let owner = self.owner_now().ok_or("fetch can't be used while the Plugin is loading")?;
        let request = http_request(json)?;
        let id = next(&self.next_id);
        self.fetches.borrow_mut().push((id, owner, request));
        Ok(id)
    }

    fn draws(&self, level: Option<u32>) {
        self.drawing.set(level);
        self.open_level.set(level.or(self.open_level.get()));
        if let (Some(_), Some(Owner::View { level: None })) = (level, self.owner.get()) {
            self.owner.set(Some(Owner::View { level }));
        }
    }
}

fn next(id: &Cell<u32>) -> u32 {
    id.replace(id.get().wrapping_add(1))
}

enum Redrawn {
    Changed(String),
    Same,
    NotNeeded,
}

struct Turn {
    value: Result<Option<String>, PluginFailure>,
    drawn: Result<Option<String>, PluginFailure>,
    unhandled: Option<PluginFailure>,
    rejected: Option<PluginFailure>,
}

impl Worker {
    fn new(
        manifest: Manifest,
        source: Arc<str>,
        deliver: Deliver,
        options: Options,
        settings: String,
        jobs: Sender<Job>,
    ) -> Self {
        let deadline = Arc::new(Mutex::new(None));
        let interrupted = Arc::new(AtomicBool::new(false));
        let open =
            |folder: Option<PathBuf>, file: &str| Rc::new(RefCell::new(Store::open(folder.map(|f| f.join(file)))));
        let stores = Stores {
            storage: open(options.data_folder, "storage.json"),
            cache: open(options.cache_folder, "cache.json"),
            settings: Rc::new(RefCell::new(settings)),
            selected_text: Rc::default(),
        };
        let answered = move |id, answer| {
            let _ = jobs.send(Job::Fetched { id, answer });
        };
        let mut worker = Self {
            manifest,
            source,
            deliver,
            limits: options.limits,
            desktop: options.desktop,
            outbox: Outbox::new(options.network, Arc::new(answered)),
            next_id: Rc::default(),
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
        let asked = Rc::new(Asked {
            owner: Cell::new(None),
            drawing: Cell::new(None),
            open_level: Cell::new(None),
            next_id: self.next_id.clone(),
            requests: RefCell::default(),
            fetches: RefCell::default(),
            toasts: RefCell::default(),
            unhandled: RefCell::default(),
        });
        self.start_clock(self.limits.run);
        let definition = context.with(|ctx| {
            install_api(&ctx, &self.manifest.permissions, &asked, &self.stores, self.desktop.clone())
                .and_then(|()| load(&ctx, &self.source))
                .catch(&ctx)
                .map(|definition| Persistent::save(&ctx, definition))
                .map_err(failure_of)
        });
        *self.deadline.lock().unwrap() = None;
        let definition = definition.map_err(|failure| self.classify(failure, self.limits.run, &runtime));
        let tracked = asked.clone();
        runtime.set_host_promise_rejection_tracker(Some(Box::new(move |_, promise, reason, handled| {
            let promise = identity(&promise);
            let mut unhandled = tracked.unhandled.borrow_mut();
            if handled {
                unhandled.retain(|(rejected, _)| *rejected != promise);
            } else {
                unhandled.push((promise, failure_of(rejection(reason))));
            }
        })));
        PluginRuntime {
            tasks: RefCell::default(),
            in_flight: BTreeMap::new(),
            working_toasts: BTreeMap::new(),
            context,
            definition,
            asked,
            quickjs: runtime,
        }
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
            match job {
                Job::Stop => {
                    self.view = None;
                    let toasts = self.take_working_toasts();
                    self.end_toasts(toasts, None);
                    self.give_up(&PluginFailure::Threw("It was reloaded before it finished.".into()));
                    return;
                }
                Job::Cancel(query) => self.cancel_root_search(query),
                Job::Settings(json) => *self.stores.settings.borrow_mut() = json,
                Job::Fetched { id, answer } => self.fetched(id, answer),
                Job::RootSearch { query, text } => {
                    let replaced_or_cancelled = self.backlog.iter().any(|j| match j {
                        Job::RootSearch { .. } => true,
                        Job::Cancel(cancelled) => *cancelled == query,
                        _ => false,
                    });
                    if !replaced_or_cancelled {
                        self.root_search(query, text);
                    }
                }
                Job::Command(run) => {
                    self.keep_selected_text(&run.command_id, run.selected_text.clone());
                    self.begin(TaskKind::Run { run: run.id, in_view: false }, |ctx, definition| {
                        let commands: Object = definition.get("commands")?;
                        let command: Function = commands.get(run.command_id.as_str())?;
                        let arguments = Object::new(ctx.clone())?;
                        for (name, value) in run.arguments {
                            arguments.set(name, value)?;
                        }
                        command.call((run.query, arguments))
                    });
                }
                Job::Action(run) if run.in_view && self.view.is_none() => {
                    self.answer(run.id, Err(PluginFailure::Threw("its View had closed".into())));
                }
                Job::Action(run) if run.in_view => {
                    let values =
                        run.form.as_ref().map(|form| serde_json::to_string(form).expect("form values as JSON"));
                    self.begin(TaskKind::Run { run: run.id, in_view: true }, |_, definition| {
                        view_host(&definition, "act")?.call((run.result_id, run.action_id, values))
                    });
                }
                Job::Action(run) => {
                    self.begin(TaskKind::Run { run: run.id, in_view: false }, |_, definition| {
                        let run_action: Function = definition.get("runAction")?;
                        run_action.call((run.result_id, run.action_id))
                    });
                }
                Job::View(query) => {
                    let replaced = self.backlog.iter().any(|j| matches!(j, Job::View(_) | Job::CloseView { .. }));
                    if !replaced {
                        self.draw_view(query);
                    }
                }
                Job::DropdownChanged(value) => self.dropdown_changed(value),
                Job::CloseView { still_open } => self.close_view(still_open),
            }
        }
    }

    fn root_search(&mut self, query: QueryId, text: String) {
        let aborted = Rc::new(Cell::new(false));
        self.begin(TaskKind::RootSearch { query, aborted: aborted.clone() }, |ctx, definition| {
            let root_search: Function = definition.get("rootSearch")?;
            let signal = Object::new(ctx.clone())?;
            signal.prop("aborted", Accessor::from(move || aborted.get()).enumerable())?;
            let options = Object::new(ctx.clone())?;
            options.set("signal", signal)?;
            root_search.call((text, options))
        });
    }

    fn cancel_root_search(&mut self, cancelled: QueryId) {
        let Some(runtime) = &self.runtime else { return };
        runtime.tasks.borrow_mut().retain(|task| match &task.kind {
            TaskKind::RootSearch { query, aborted } if *query == cancelled => {
                aborted.set(true);
                false
            }
            _ => true,
        });
    }

    fn fetched(&mut self, id: u32, answer: Result<HttpResponse, String>) {
        self.outbox.one_answered();
        let Some(InFlight { owner, .. }) = self.runtime.as_mut().and_then(|r| r.in_flight.remove(&id)) else { return };
        let (answer, problem) = match answer {
            Ok(HttpResponse { status, body }) => {
                (Some(serde_json::json!({ "status": status, "body": body }).to_string()), None)
            }
            Err(problem) => (None, Some(problem)),
        };
        let turn = self.turn(owner, self.view.is_some(), |_, definition| {
            view_host(&definition, "fetched")?.call((id, answer, problem))
        });
        if let Some(turn) = turn {
            self.redraw(turn);
        }
    }

    fn keep_selected_text(&mut self, command_id: &str, text: Option<Arc<str>>) {
        if self.manifest.commands.iter().any(|c| c.id == command_id && c.selected_text) {
            *self.stores.selected_text.borrow_mut() = text;
        }
    }

    fn draw_view(&mut self, query: ViewQuery) {
        let ViewQuery { id: query, command_id, text, pushed, selected_text, .. } = query;
        let opening = self.view.as_ref().is_none_or(|v| v.command_id != command_id);
        if opening {
            self.keep_selected_text(&command_id, selected_text);
        }
        self.view = Some(OpenView { command_id: command_id.clone(), query, drawn: None, requests_running: false });
        let turn = self.turn(Owner::View { level: None }, true, |_, definition| {
            if opening {
                let commands: Object = definition.get("commands")?;
                let component: Value = commands.get(command_id.as_str())?;
                view_host(&definition, "open")?.call((component, text, command_id))
            } else {
                view_host(&definition, "search")?.call((text, pushed))
            }
        });
        let Some(Turn { value, drawn, unhandled, .. }) = turn else { return };
        let missing = || PluginFailure::Threw("the View is missing".into());
        match value.and_then(|value| drawn?.or(value).ok_or_else(missing)).and_then(|json| view_spec(&json)) {
            Ok(list) => {
                self.show(list);
                if let Some(failure) = unhandled {
                    self.redraw_failed(failure);
                }
            }
            Err(failure) => self.view_failed(failure),
        }
    }

    fn open_view_has_requests(&self) -> bool {
        self.runtime.as_ref().is_some_and(PluginRuntime::open_view_has_requests)
    }

    fn show(&mut self, drawn: ViewSpec) {
        let requests_running = self.open_view_has_requests();
        let Some(view) = &mut self.view else { return };
        let list = ViewSpec { loading: drawn.loading.or(Some(requests_running)), ..drawn.clone() };
        view.requests_running = requests_running;
        view.drawn = Some(drawn);
        (self.deliver)(Input::ViewResults { plugin: self.manifest.id.clone(), query: view.query, list });
    }

    fn show_whether_loading(&mut self) {
        let requests_running = self.open_view_has_requests();
        let Some(view) = self.view.as_mut().filter(|v| v.requests_running != requests_running) else { return };
        if let Some(drawn) = view.drawn.take() {
            self.show(drawn);
        }
    }

    fn redraw(&mut self, turn: Turn) {
        match turn.drawn.and_then(|json| json.map(|json| view_spec(&json)).transpose()) {
            Ok(Some(list)) => self.show(list),
            Ok(None) => self.show_whether_loading(),
            Err(failure) => {
                self.show_whether_loading();
                self.redraw_failed(failure);
            }
        }
        if let Some(failure) = turn.unhandled {
            self.redraw_failed(failure);
        }
    }

    fn redraw_failed(&self, failure: PluginFailure) {
        let Some(view) = &self.view else { return };
        let plugin = self.manifest.id.clone();
        log::warn!("Plugin {plugin} failed in its open View: {failure:?}");
        (self.deliver)(Input::RedrawFailed { plugin, query: view.query, failure });
    }

    fn view_failed(&mut self, failure: PluginFailure) {
        let Some(view) = self.view.take() else { return };
        let plugin = self.manifest.id.clone();
        log::warn!("Plugin {plugin} failed to show its View: {failure:?}");
        (self.deliver)(Input::ViewFailed { plugin, query: view.query, failure });
    }

    fn dropdown_changed(&mut self, value: String) {
        if self.view.is_none() {
            return;
        }
        let turn = self.turn(Owner::View { level: None }, true, |_, definition| {
            view_host(&definition, "dropdownChanged")?.call((value,))
        });
        let Some(turn) = turn else { return };
        let failed = turn.value.as_ref().err().cloned();
        self.redraw(turn);
        if let Some(failure) = failed {
            self.redraw_failed(failure);
        }
    }

    fn close_view(&mut self, still_open: usize) {
        if self.view.is_none() {
            return;
        }
        let closed = self.turn(Owner::View { level: None }, false, |_, definition| {
            view_host(&definition, "close")?.call((still_open,))
        });
        if still_open == 0 || closed.is_none_or(|turn| turn.value.is_err()) {
            self.view = None;
        }
    }

    fn answer(&self, run: RunId, outcome: Result<Vec<Request>, PluginFailure>) {
        let plugin = self.manifest.id.clone();
        (self.deliver)(match outcome {
            Ok(requests) => Input::Answered { plugin, run, requests },
            Err(failure) => {
                log::warn!("Plugin {plugin} failed: {failure:?}");
                Input::RunFailed { plugin, run, failure }
            }
        });
    }

    fn answer_root_search(&self, query: QueryId, outcome: Result<Option<String>, PluginFailure>) {
        let plugin = self.manifest.id.clone();
        (self.deliver)(match outcome {
            Ok(json) => {
                let results = json.and_then(|json| {
                    serde_json::from_str::<Vec<ResultSpec>>(&json)
                        .inspect_err(|e| log::warn!("Plugin {plugin} gave Results that don't fit: {e}"))
                        .ok()
                });
                Input::RootSearchResults { plugin, query, results: results.unwrap_or_default() }
            }
            Err(failure) => {
                log::warn!("Plugin {plugin} failed in rootSearch: {failure:?}");
                Input::RootSearchFailed { plugin, query, failure }
            }
        });
    }

    fn begin<F>(&mut self, kind: TaskKind, f: F)
    where
        F: for<'js> FnOnce(&Ctx<'js>, Object<'js>) -> rquickjs::Result<Value<'js>>,
    {
        let id = next(&self.next_id);
        let in_view = matches!(kind, TaskKind::Run { in_view: true, .. });
        let level = self.runtime().asked.open_level.get().filter(|_| in_view);
        let task = Task { id, kind, level, value: None, outcome: None, requests: vec![], spent: Duration::ZERO };
        self.runtime().tasks.borrow_mut().push(task);
        if let Some(turn) = self.turn(Owner::Task(id), self.view.is_some(), f) {
            self.redraw(turn);
        }
    }

    fn turn<F>(&mut self, owner: Owner, draws: bool, f: F) -> Option<Turn>
    where
        F: for<'js> FnOnce(&Ctx<'js>, Object<'js>) -> rquickjs::Result<Value<'js>>,
    {
        let definition = match self.runtime().definition.clone() {
            Ok(definition) => definition,
            Err(failure) => {
                self.give_up(&failure);
                return None;
            }
        };
        let (limit, spent) = self.time_for(owner);
        let runtime = self.runtime.as_ref().expect("a runtime was just started");
        runtime.asked.owner.set(Some(owner));
        let started = Instant::now();
        self.start_clock(limit.saturating_sub(spent));
        let mut turn = runtime.context.with(|ctx| self.take_turn(&ctx, runtime, definition, owner, draws, f));
        *self.deadline.lock().unwrap() = None;
        if let Some(failure) = self.why_stopped(&mut turn, limit) {
            self.give_up(&failure);
            return None;
        }
        let failure = [&turn.rejected, &turn.drawn.as_ref().err().cloned(), &turn.value.as_ref().err().cloned()];
        let failure = failure.into_iter().flatten().next().cloned();
        self.settle(owner, started.elapsed(), failure);
        Some(turn)
    }

    fn time_for(&self, owner: Owner) -> (Duration, Duration) {
        let tasks = self.runtime.as_ref().expect("a runtime").tasks.borrow();
        match tasks.iter().find(|t| Owner::Task(t.id) == owner) {
            Some(Task { kind: TaskKind::RootSearch { .. }, spent, .. }) => (self.limits.root_search, *spent),
            Some(task) => (self.limits.run, task.spent),
            None => (self.limits.run, Duration::ZERO),
        }
    }

    fn take_turn<'js, F>(
        &self,
        ctx: &Ctx<'js>,
        runtime: &PluginRuntime,
        definition: Persistent<Object<'static>>,
        owner: Owner,
        draws: bool,
        f: F,
    ) -> Turn
    where
        F: FnOnce(&Ctx<'js>, Object<'js>) -> rquickjs::Result<Value<'js>>,
    {
        let definition = match definition.restore(ctx).catch(ctx).map_err(failure_of) {
            Ok(definition) => definition,
            Err(failure) => return Turn { value: Err(failure), drawn: Ok(None), unhandled: None, rejected: None },
        };
        let value = f(ctx, definition.clone()).catch(ctx).map_err(failure_of);
        let value = runtime.keep(ctx, owner, value);
        self.run_waiting_code(ctx);
        let mut drawn = Ok(runtime.take_outcomes(ctx));
        if draws {
            loop {
                match rendered(ctx, &definition) {
                    Ok(Redrawn::Changed(json)) => drawn = Ok(Some(json)),
                    Ok(Redrawn::Same) => {}
                    Ok(Redrawn::NotNeeded) => break,
                    Err(failure) => {
                        drawn = Err(failure);
                        break;
                    }
                }
                self.run_waiting_code(ctx);
                if let Some(json) = runtime.take_outcomes(ctx) {
                    drawn = Ok(Some(json));
                }
            }
        }
        let rejected = runtime.asked.unhandled.take().into_iter().next().map(|(_, failure)| failure);
        let unhandled = rejected.clone().filter(|failure| match runtime.asked.owner.get() {
            Some(Owner::View { level }) => level.is_none_or(|level| is_open(ctx, &definition, level)),
            _ => {
                log::warn!("Plugin {} left an error unhandled: {failure:?}", self.manifest.id);
                false
            }
        });
        Turn { value, drawn, unhandled, rejected }
    }

    fn run_waiting_code(&self, ctx: &Ctx<'_>) {
        while ctx.drain_jobs().is_err() && !self.interrupted.load(Ordering::Relaxed) {}
    }

    fn why_stopped(&self, turn: &mut Turn, limit: Duration) -> Option<PluginFailure> {
        if self.interrupted.load(Ordering::Relaxed) {
            return Some(PluginFailure::TookTooLong(limit));
        }
        let runtime = self.runtime.as_ref().expect("a runtime");
        let mut tasks = runtime.tasks.borrow_mut();
        let failures = tasks.iter_mut().filter_map(|t| t.outcome.as_mut()?.as_mut().err());
        let failures = failures.chain(turn.value.as_mut().err()).chain(turn.drawn.as_mut().err());
        for failure in failures.chain(turn.unhandled.as_mut()).chain(turn.rejected.as_mut()) {
            *failure = self.classify(failure.clone(), limit, &runtime.quickjs);
            if failure.stopped() {
                return Some(failure.clone());
            }
        }
        None
    }

    fn settle(&mut self, owner: Owner, took: Duration, failure: Option<PluginFailure>) {
        let runtime = self.runtime.as_mut().expect("a runtime");
        let mut tasks = runtime.tasks.take();
        let requests = runtime.asked.requests.take();
        if let Some(task) = tasks.iter_mut().find(|t| Owner::Task(t.id) == owner) {
            task.spent += took;
        }
        if !requests.is_empty() {
            match asked_by(&mut tasks, owner) {
                Some(task) => task.requests.extend(requests),
                None => log::warn!("Plugin {} asked for {requests:?} outside of a run", self.manifest.id),
            }
        }
        for (id, owner, request) in runtime.asked.fetches.take() {
            let level = match owner {
                Owner::View { level } => level,
                Owner::Task(task) => tasks.iter().find(|t| t.id == task).and_then(|t| t.level),
            };
            runtime.in_flight.insert(id, InFlight { owner, level });
            self.outbox.send(id, request);
        }
        let in_flight = &runtime.in_flight;
        let waits = |task: &Task| in_flight.values().any(|request| request.owner == Owner::Task(task.id));
        let (done, going): (Vec<Task>, Vec<Task>) = tasks.into_iter().partition(|task| match &task.outcome {
            Some(Ok(_)) => matches!(task.kind, TaskKind::RootSearch { .. }) || !waits(task),
            Some(Err(_)) => true,
            None => in_flight.is_empty(),
        });
        runtime.tasks.replace(going);
        let mut failed: Vec<(Owner, PluginFailure)> = vec![];
        let owner_now = runtime.asked.owner.get();
        for task in done {
            let never = || Err(PluginFailure::Threw("It waits for something that never happens.".into()));
            let outcome = task.outcome.unwrap_or_else(never);
            failed.extend(outcome.as_ref().err().map(|failure| (Owner::Task(task.id), failure.clone())));
            match task.kind {
                TaskKind::Run { run, .. } => self.answer(run, outcome.map(|_| task.requests)),
                TaskKind::RootSearch { query, .. } => self.answer_root_search(query, outcome),
            }
        }
        self.show_toasts();
        self.settle_toasts(&failed, owner_now.zip(failure));
    }

    fn show_toasts(&mut self) {
        let Some(runtime) = self.runtime.as_mut() else { return };
        for (id, AskedToast { owner, toast, news }) in runtime.asked.toasts.take() {
            match toast.kind {
                ToastKind::Working => runtime.working_toasts.insert(id, WorkingToast { owner, failure: None }),
                ToastKind::Done | ToastKind::Problem => runtime.working_toasts.remove(&id),
            };
            (self.deliver)(Input::Toast { plugin: self.manifest.id.clone(), id: ToastId(id), toast, news });
        }
    }

    fn take_working_toasts(&mut self) -> BTreeMap<u32, WorkingToast> {
        self.show_toasts();
        self.runtime.as_mut().map(|r| std::mem::take(&mut r.working_toasts)).unwrap_or_default()
    }

    fn end_toasts(&self, toasts: BTreeMap<u32, WorkingToast>, failure: Option<&PluginFailure>) {
        for id in toasts.into_keys() {
            (self.deliver)(Input::ToastEnded { id: ToastId(id), failure: failure.cloned() });
        }
    }

    fn settle_toasts(&mut self, failed_runs: &[(Owner, PluginFailure)], failed: Option<(Owner, PluginFailure)>) {
        let runtime = self.runtime.as_mut().expect("a runtime");
        let tasks = runtime.tasks.borrow();
        let in_flight = &runtime.in_flight;
        let idle = tasks.is_empty() && in_flight.is_empty();
        let goes_on = |owner: Owner| {
            tasks.iter().any(|t| Owner::Task(t.id) == owner) || in_flight.values().any(|r| r.owner == owner)
        };
        runtime.working_toasts.retain(|&id, toast| {
            let run = failed_runs.iter().find(|(owner, _)| *owner == toast.owner);
            if let Some((_, failure)) = failed.as_ref().filter(|(owner, _)| *owner == toast.owner || idle) {
                toast.failure.get_or_insert_with(|| failure.clone());
            }
            let ended = idle || run.is_some() || (toast.failure.is_some() && !goes_on(toast.owner));
            if ended {
                let failure = run.map(|(_, failure)| failure.clone()).or(toast.failure.take());
                (self.deliver)(Input::ToastEnded { id: ToastId(id), failure });
            }
            !ended
        });
    }

    fn give_up(&mut self, failure: &PluginFailure) {
        let toasts = self.take_working_toasts();
        let tasks = self.runtime.as_ref().map(|r| r.tasks.take()).unwrap_or_default();
        let kinds: Vec<TaskKind> = tasks.into_iter().map(|task| task.kind).collect();
        self.runtime = None;
        self.outbox.forget_waiting();
        self.view_failed(failure.clone());
        for kind in kinds {
            match kind {
                TaskKind::Run { run, .. } => self.answer(run, Err(failure.clone())),
                TaskKind::RootSearch { query, .. } => self.answer_root_search(query, Err(failure.clone())),
            }
        }
        self.end_toasts(toasts, Some(failure));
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

impl PluginRuntime {
    fn open_view_has_requests(&self) -> bool {
        let open = self.asked.open_level.get();
        open.is_some() && self.in_flight.values().any(|request| request.level == open)
    }

    fn keep<'js>(
        &self,
        ctx: &Ctx<'js>,
        owner: Owner,
        value: Result<Value<'js>, PluginFailure>,
    ) -> Result<Option<String>, PluginFailure> {
        let mut tasks = self.tasks.borrow_mut();
        let just_begun = |t: &&mut Task| Owner::Task(t.id) == owner && t.value.is_none() && t.outcome.is_none();
        let Some(task) = tasks.iter_mut().find(just_begun) else {
            return value.and_then(|value| text_of(value).catch(ctx).map_err(failure_of));
        };
        match value {
            Ok(value) => task.value = Some(Persistent::save(ctx, value)),
            Err(failure) => task.outcome = Some(Err(failure)),
        }
        Ok(None)
    }

    fn take_outcomes(&self, ctx: &Ctx<'_>) -> Option<String> {
        let mut drawn = None;
        for task in self.tasks.borrow_mut().iter_mut() {
            let Some(Ok(value)) = task.value.clone().map(|saved| saved.restore(ctx)) else { continue };
            let settled = match value.as_promise() {
                Some(promise) => promise.result::<Value>(),
                None => Some(Ok(value.clone())),
            };
            let Some(settled) = settled else { continue };
            let text = settled.and_then(|value| match task.kind {
                TaskKind::RootSearch { .. } => ctx.json_stringify(value)?.map(|s| s.to_string()).transpose(),
                TaskKind::Run { .. } => text_of(value),
            });
            let outcome = text.catch(ctx).map_err(failure_of);
            if let (TaskKind::Run { in_view: true, .. }, Ok(Some(json))) = (&task.kind, &outcome) {
                drawn = Some(json.clone());
            }
            let answered = identity(&value);
            self.asked.unhandled.borrow_mut().retain(|(promise, _)| *promise != answered);
            task.value = None;
            task.outcome = Some(outcome);
        }
        drawn
    }
}

fn asked_by(tasks: &mut [Task], owner: Owner) -> Option<&mut Task> {
    let is_run = |t: &Task| matches!(t.kind, TaskKind::Run { .. });
    let at = tasks
        .iter()
        .position(|t| is_run(t) && Owner::Task(t.id) == owner)
        .or_else(|| tasks.iter().position(|t| is_run(t) && matches!(t.outcome, Some(Ok(_)))))
        .or_else(|| tasks.iter().rposition(is_run))?;
    tasks.get_mut(at)
}

fn view_spec(json: &str) -> Result<ViewSpec, PluginFailure> {
    serde_json::from_str(json).map_err(|e| PluginFailure::Threw(format!("its View doesn't fit: {e}")))
}

fn view_host<'js>(definition: &Object<'js>, function: &str) -> rquickjs::Result<Function<'js>> {
    definition.get::<_, Object>("__view")?.get(function)
}

fn rendered<'js>(ctx: &Ctx<'js>, definition: &Object<'js>) -> Result<Redrawn, PluginFailure> {
    let rendered = definition.get::<_, Object>("__view").and_then(|host| host.get::<_, Option<Function>>("rendered"));
    let drawn = rendered.and_then(|rendered| {
        let Some(rendered) = rendered else { return Ok(Redrawn::NotNeeded) };
        let drawn: Value = rendered.call(())?;
        if drawn.is_undefined() {
            return Ok(Redrawn::NotNeeded);
        }
        Ok(text_of(drawn)?.map_or(Redrawn::Same, Redrawn::Changed))
    });
    drawn.catch(ctx).map_err(failure_of)
}

fn is_open<'js>(ctx: &Ctx<'js>, definition: &Object<'js>, level: u32) -> bool {
    let open = view_host(definition, "isOpen").and_then(|is_open| is_open.call::<_, bool>((level,)));
    open.catch(ctx).unwrap_or(false)
}

fn identity(value: &Value<'_>) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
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

fn rejection(reason: Value<'_>) -> CaughtError<'_> {
    match reason.clone().into_object().and_then(Exception::from_object) {
        Some(exception) => CaughtError::Exception(exception),
        None => CaughtError::Value(reason),
    }
}

fn text_of(value: Value<'_>) -> rquickjs::Result<Option<String>> {
    value.as_string().map(|s| s.to_string()).transpose()
}

fn load<'js>(ctx: &Ctx<'js>, source: &str) -> rquickjs::Result<Object<'js>> {
    let (module, done) = Module::declare(ctx.clone(), "plugin", source)?.eval()?;
    done.finish::<()>()?;
    module.get("default")
}

fn needs(permission: Permission, given: &[Permission]) -> impl Fn(&Ctx<'_>) -> rquickjs::Result<()> + use<> {
    let given = given.contains(&permission);
    move |ctx| {
        let missing = || Exception::throw_message(ctx, &format!("missing Permission: {}", permission.name()));
        if given { Ok(()) } else { Err(missing()) }
    }
}

fn install_api(
    ctx: &Ctx<'_>,
    permissions: &[Permission],
    asked: &Rc<Asked>,
    stores: &Stores,
    desktop: Option<Arc<dyn Desktop>>,
) -> rquickjs::Result<()> {
    let api = Object::new(ctx.clone())?;
    let ask = |permission: Option<Permission>, make: fn(String) -> Request| {
        let asked = asked.clone();
        let allowed = permission.map(|p| needs(p, permissions));
        move |ctx: Ctx<'_>, text: String| -> rquickjs::Result<()> {
            allowed.as_ref().map_or(Ok(()), |allowed| allowed(&ctx))?;
            asked.requests.borrow_mut().push(make(text));
            Ok(())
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
    let may_read_clipboard = needs(Permission::ClipboardRead, permissions);
    api.set(
        "readClipboard",
        Function::new(ctx.clone(), move |ctx: Ctx<'_>| -> rquickjs::Result<Option<String>> {
            may_read_clipboard(&ctx)?;
            let text = desktop.as_ref().map_or(Ok(None), |d| d.clipboard_text());
            text.map_err(|ClipboardBusy| Exception::throw_message(&ctx, "the clipboard is busy with another app"))
        })?,
    )?;
    let (selected_text, may_read_selected) =
        (stores.selected_text.clone(), needs(Permission::SelectedText, permissions));
    api.set(
        "selectedText",
        Function::new(ctx.clone(), move |ctx: Ctx<'_>| -> rquickjs::Result<Option<String>> {
            may_read_selected(&ctx)?;
            Ok(selected_text.borrow().as_deref().map(String::from))
        })?,
    )?;
    let (showing, changing) = (asked.clone(), asked.clone());
    api.set(
        "showToast",
        Function::new(ctx.clone(), move |ctx: Ctx<'_>, toast: String| -> rquickjs::Result<u32> {
            let id = NEXT_TOAST.fetch_add(1, Ordering::Relaxed);
            showing.toast(id, &toast, true).map_err(|e| Exception::throw_message(&ctx, &e))?;
            Ok(id)
        })?,
    )?;
    api.set(
        "changeToast",
        Function::new(ctx.clone(), move |ctx: Ctx<'_>, id: u32, toast: String, news: bool| -> rquickjs::Result<()> {
            changing.toast(id, &toast, news).map_err(|e| Exception::throw_message(&ctx, &e))
        })?,
    )?;
    let (system_asked, may_use_system) = (asked.clone(), needs(Permission::System, permissions));
    api.set(
        "system",
        Function::new(ctx.clone(), move |ctx: Ctx<'_>, name: String| -> rquickjs::Result<()> {
            may_use_system(&ctx)?;
            let action = serde_json::from_value(serde_json::Value::String(name.clone()))
                .map_err(|_| Exception::throw_message(&ctx, &format!("no such system action: {name}")))?;
            system_asked.requests.borrow_mut().push(Request::System { action });
            Ok(())
        })?,
    )?;
    let (volume_asked, may_set_volume) = (asked.clone(), needs(Permission::System, permissions));
    api.set(
        "setVolume",
        Function::new(ctx.clone(), move |ctx: Ctx<'_>, level: f64| -> rquickjs::Result<()> {
            may_set_volume(&ctx)?;
            if !(0.0..=100.0).contains(&level) {
                return Err(Exception::throw_message(&ctx, &format!("a volume goes from 0 to 100, not {level}")));
            }
            volume_asked.requests.borrow_mut().push(Request::SetVolume { level: level.round() as u8 });
            Ok(())
        })?,
    )?;
    let (pushing, popping, opening) = (asked.clone(), asked.clone(), asked.clone());
    let push = move |id: u32| pushing.requests.borrow_mut().push(Request::PushView { id });
    api.set("pushView", Function::new(ctx.clone(), push)?)?;
    api.set("popView", Function::new(ctx.clone(), move || popping.requests.borrow_mut().push(Request::PopView))?)?;
    for (prefix, store) in [("storage", &stores.storage), ("cache", &stores.cache)] {
        let (get, set, remove) = (store.clone(), store.clone(), store.clone());
        api.set(format!("{prefix}Get"), Function::new(ctx.clone(), move |key: String| get.borrow().get(&key))?)?;
        api.set(
            format!("{prefix}Set"),
            Function::new(ctx.clone(), move |ctx: Ctx<'_>, key: String, json: String| {
                set.borrow_mut()
                    .set(key, &json)
                    .map_err(|e| Exception::throw_message(&ctx, &format!("could not store {json}: {e}")))
            })?,
        )?;
        api.set(
            format!("{prefix}Remove"),
            Function::new(ctx.clone(), move |key: String| remove.borrow_mut().remove(&key))?,
        )?;
    }
    let (fetching, may_fetch) = (asked.clone(), needs(Permission::Network, permissions));
    api.set(
        "fetch",
        Function::new(ctx.clone(), move |ctx: Ctx<'_>, request: String| -> rquickjs::Result<u32> {
            may_fetch(&ctx)?;
            fetching.fetch(&request).map_err(|e| Exception::throw_message(&ctx, &e))
        })?,
    )?;
    let drawing = asked.clone();
    api.set("drawing", Function::new(ctx.clone(), move |level: Opt<Option<u32>>| drawing.draws(level.0.flatten()))?)?;
    let settings = stores.settings.clone();
    let open_settings = move || opening.requests.borrow_mut().push(Request::OpenSettings);
    api.set("openSettings", Function::new(ctx.clone(), open_settings)?)?;
    api.set("settings", Function::new(ctx.clone(), move || settings.borrow().clone())?)?;
    ctx.globals().set("__ilao", api)
}

fn http_request(json: &str) -> Result<HttpRequest, String> {
    #[derive(serde::Deserialize)]
    struct FetchOptions {
        url: String,
        method: Option<String>,
        #[serde(default)]
        headers: Vec<(String, String)>,
        body: Option<String>,
    }
    let options: FetchOptions = serde_json::from_str(json).map_err(|e| format!("fetch was asked for oddly: {e}"))?;
    let method = options.method.map_or("GET".into(), |m| m.to_uppercase());
    Ok(HttpRequest { method, url: options.url, headers: options.headers, body: options.body })
}
