use std::{
    cell::RefCell,
    collections::VecDeque,
    rc::Rc,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
};

use rquickjs::{CatchResultExt, Context, Ctx, Function, Module, Object, Persistent, Runtime, Value};
use spotlight_core::{
    Input,
    protocol::{
        ActionRun, Answer, CommandRun, Manifest, Permission, Plugin, QueryId, Request, ResultSpec, RootSearchAnswer,
        RootSearchQuery,
    },
};

pub type Deliver = Arc<dyn Fn(Input) + Send + Sync>;

pub struct TypeScriptPlugin {
    manifest: Manifest,
    worker: Option<Sender<Job>>,
    not_started: Option<(String, Deliver)>,
}

enum Job {
    RootSearch { query: QueryId, text: String },
    Cancel(QueryId),
    Command(CommandRun),
    Action(ActionRun),
}

impl TypeScriptPlugin {
    pub fn new(manifest: Manifest, source: String, deliver: Deliver) -> Self {
        let answers_root_search = manifest.root_search || manifest.bangs;
        let mut plugin = Self { manifest, worker: None, not_started: Some((source, deliver)) };
        if answers_root_search {
            plugin.worker();
        }
        plugin
    }

    fn worker(&mut self) -> &Sender<Job> {
        let manifest = &self.manifest;
        let not_started = &mut self.not_started;
        self.worker.get_or_insert_with(|| {
            let (source, deliver) = not_started.take().expect("a Plugin not started has its source");
            let (jobs, inbox) = channel();
            let worker_manifest = manifest.clone();
            std::thread::Builder::new()
                .name(format!("plugin {}", manifest.id))
                .spawn(move || Worker::new(worker_manifest, &source, deliver).serve(inbox))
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
    id: String,
    deliver: Deliver,
    context: Context,
    definition: Option<Persistent<Object<'static>>>,
    requests: Rc<RefCell<Vec<Request>>>,
    backlog: VecDeque<Job>,
    _runtime: Runtime,
}

impl Worker {
    fn new(manifest: Manifest, source: &str, deliver: Deliver) -> Self {
        let runtime = Runtime::new().expect("a QuickJS runtime");
        let context = Context::full(&runtime).expect("a QuickJS context");
        let requests = Rc::new(RefCell::new(vec![]));
        let definition = context.with(|ctx| {
            install_api(&ctx, &manifest.permissions, &requests)
                .and_then(|()| load(&ctx, source))
                .catch(&ctx)
                .inspect_err(|e| eprintln!("Plugin {} didn't load: {e}", manifest.id))
                .ok()
                .map(|definition| Persistent::save(&ctx, definition))
        });
        Self { id: manifest.id, deliver, context, definition, requests, backlog: VecDeque::new(), _runtime: runtime }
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
                    let results = self.root_search(&text);
                    (self.deliver)(Input::RootSearchResults { plugin: self.id.clone(), query, results });
                }
                Job::Command(run) => {
                    let requests = self.call(|definition| {
                        let commands: Object = definition.get("commands")?;
                        let command: Function = commands.get(run.command_id.as_str())?;
                        command.call((run.query,))
                    });
                    (self.deliver)(Input::Answered { plugin: self.id.clone(), run: run.id, requests });
                }
                Job::Action(run) => {
                    let requests = self.call(|definition| {
                        let run_action: Function = definition.get("runAction")?;
                        run_action.call((run.result_id, run.action_id))
                    });
                    (self.deliver)(Input::Answered { plugin: self.id.clone(), run: run.id, requests });
                }
            }
        }
    }

    fn root_search(&mut self, text: &str) -> Vec<ResultSpec> {
        let Some(definition) = self.definition.clone() else { return vec![] };
        self.context.with(|ctx| {
            let answer = (|| {
                let definition = definition.restore(&ctx)?;
                let root_search: Function = definition.get("rootSearch")?;
                let signal = Object::new(ctx.clone())?;
                signal.set("aborted", false)?;
                let options = Object::new(ctx.clone())?;
                options.set("signal", signal)?;
                let value: Value = root_search.call((text, options))?;
                let value = settle(value)?;
                let json = ctx.json_stringify(value)?.map(|s| s.to_string()).transpose()?;
                Ok(json)
            })()
            .catch(&ctx);
            match answer {
                Ok(Some(json)) => serde_json::from_str(&json)
                    .inspect_err(|e| eprintln!("Plugin {} gave Results that don't fit: {e}", self.id))
                    .unwrap_or_default(),
                Ok(None) => vec![],
                Err(e) => {
                    eprintln!("Plugin {} failed in rootSearch: {e}", self.id);
                    vec![]
                }
            }
        })
    }

    fn call<F>(&mut self, f: F) -> Vec<Request>
    where
        F: for<'js> FnOnce(Object<'js>) -> rquickjs::Result<Value<'js>>,
    {
        let Some(definition) = self.definition.clone() else { return vec![] };
        self.requests.borrow_mut().clear();
        self.context.with(|ctx| {
            let outcome = definition.restore(&ctx).and_then(f).and_then(settle).catch(&ctx);
            if let Err(e) = outcome {
                eprintln!("Plugin {} failed: {e}", self.id);
            }
        });
        std::mem::take(&mut self.requests.borrow_mut())
    }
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
