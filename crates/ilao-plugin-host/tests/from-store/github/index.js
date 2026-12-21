// plugins/github/node_modules/@ilao/api/packages/api/src/requests.js
var waiting = new Map;
function send(request) {
  const id = __ilao.fetch(request);
  return new Promise((resolve, reject) => waiting.set(id, { resolve, reject }));
}
function fetched(id, answer, problem) {
  const request = waiting.get(id);
  waiting.delete(id);
  if (answer === undefined)
    request?.reject(new Error(problem));
  else
    request?.resolve(answer);
}

// plugins/github/node_modules/@ilao/api/packages/api/src/jsx-runtime.js
function jsx(type, props, key) {
  return { type, props: props ?? {}, key: key === undefined ? undefined : String(key) };
}
var jsxDEV = jsx;

// plugins/github/node_modules/@ilao/api/packages/api/src/views.js
var DRAWN = Symbol("drawn");
function drawn(name) {
  const component = () => null;
  return Object.assign(component, { [DRAWN]: name });
}
function filterDropdown() {
  return Object.assign(drawn("dropdown"), {
    Item: drawn("dropdown-item"),
    Section: drawn("section")
  });
}
var List = Object.assign(drawn("list"), {
  Item: Object.assign(drawn("list-item"), { Detail: drawn("item-detail") }),
  Section: drawn("section"),
  Dropdown: filterDropdown(),
  EmptyView: drawn("empty-view")
});
var Detail = drawn("detail");
var Grid = Object.assign(drawn("grid"), {
  Item: drawn("grid-item"),
  Section: drawn("section"),
  Dropdown: filterDropdown(),
  EmptyView: drawn("empty-view")
});
var Field = drawn("field");
function field(kind) {
  return (props) => jsx(Field, { ...props, kind: kind(props) });
}
var Form = Object.assign(drawn("form"), {
  TextField: field(() => ({ type: "text" })),
  TextArea: field(() => ({ type: "textArea" })),
  Dropdown: Object.assign(field(() => ({ type: "dropdown", options: [] })), { Item: drawn("dropdown-item") }),
  Checkbox: field(({ label }) => ({ type: "checkbox", label })),
  DatePicker: field(() => ({ type: "date" })),
  FilePicker: field(({ multiple, folders }) => ({ type: "filePicker", multiple, folders })),
  HotkeyField: field(() => ({ type: "hotkey" }))
});
var ActionPanel = Object.assign(drawn("action-panel"), {
  Section: drawn("section")
});
var Action = Object.assign(drawn("action"), {
  SubmitForm: ({ title = "Submit", icon = symbol("check"), onSubmit, ...rest }) => jsx(Action, { title, icon, ...rest, onAction: onSubmit }),
  Push: ({ target, ...rest }) => jsx(Action, { ...rest, onAction: () => push(target) }),
  Paste: ({ content, title = "Paste", icon = symbol("clipboardPaste"), ...rest }) => jsx(Action, { title, icon, ...rest, onAction: () => __ilao.paste(content) }),
  CopyToClipboard: ({ content, title = "Copy to Clipboard", icon = symbol("copy"), ...rest }) => jsx(Action, { title, icon, ...rest, onAction: () => __ilao.copy(content) }),
  Open: ({ target, title = "Open", icon = symbol("externalLink"), ...rest }) => jsx(Action, { title, icon, ...rest, onAction: () => __ilao.open(target) }),
  OpenInBrowser: ({ url, title = "Open in Browser", icon = symbol("globe"), ...rest }) => jsx(Action, { title, icon, ...rest, onAction: () => openInBrowser(url) })
});
function openInBrowser(url) {
  if (!/^https?:\/\//i.test(url)) {
    throw new Error(`Action.OpenInBrowser only opens http and https addresses, not "${url}"`);
  }
  __ilao.open(url);
}
function symbol(name) {
  return { type: "symbol", symbol: name };
}
var levels = [];
var offered = new Map;
var nextLevel = 0;
var openCommand = "";
var instances = new Map;
var visited = new Set;
var current;
var hookIndex = 0;
var dirty = false;
var effects = [];
function hook(make) {
  if (!current)
    throw new Error("Hooks can only be called while a View renders");
  const index = hookIndex++;
  if (index >= current.hooks.length)
    current.hooks.push(make());
  return current.hooks[index];
}
function useState(initial) {
  const slot = hook(() => ({
    value: typeof initial === "function" ? initial() : initial
  }));
  const set = (next) => {
    const value = typeof next === "function" ? next(slot.value) : next;
    if (!Object.is(value, slot.value)) {
      slot.value = value;
      dirty = true;
    }
  };
  return [slot.value, set];
}
function useEffect(effect, deps) {
  let fresh = false;
  const slot = hook(() => {
    fresh = true;
    return { deps, cleanup: undefined };
  });
  const changed = fresh || !deps || !slot.deps || deps.some((d, i) => !Object.is(d, slot.deps[i]));
  if (!changed)
    return;
  slot.deps = deps;
  effects.push(() => {
    if (slot.cleanup)
      slot.cleanup();
    slot.cleanup = effect();
  });
}
function render(node, path) {
  if (node === null || node === undefined || typeof node === "boolean")
    return [];
  if (Array.isArray(node))
    return node.flatMap((child, i) => render(child, `${path}[${keyOf(child) ?? i}]`));
  if (typeof node !== "object")
    return [];
  const element = node;
  const name = element.type[DRAWN];
  if (name) {
    return [
      {
        drawn: name,
        key: element.key,
        props: element.props,
        children: render(element.props.children, `${path}/${name}`),
        actions: render(element.props.actions, `${path}/${name}.actions`),
        detail: render(element.props.detail, `${path}/${name}.detail`),
        dropdown: render(element.props.searchBarAccessory, `${path}/${name}.dropdown`)
      }
    ];
  }
  const id = `${path}/${element.type.name || "component"}`;
  visited.add(id);
  let instance = instances.get(id);
  if (!instance) {
    instance = { hooks: [] };
    instances.set(id, instance);
  }
  const [outer, outerIndex] = [current, hookIndex];
  current = instance;
  hookIndex = 0;
  try {
    return render(element.type(element.props), id);
  } finally {
    current = outer;
    hookIndex = outerIndex;
  }
}
function keyOf(node) {
  return node && typeof node === "object" && !Array.isArray(node) ? node.key : undefined;
}
var EMPTY = { results: [], filtering: true };
var searchHandler;
var dropdownHandler;
var handlers = new Map;
var shown = "";
var defaultSearch;
var searchText;
function push(view) {
  if (nextLevel === 0)
    throw new Error("push() can only be called from a View");
  const id = nextLevel++;
  offered.set(id, view);
  __ilao.pushView(id);
}
function addLevel(id, root) {
  levels.push({ id, root, instances: new Map });
}
function drawing(work) {
  __ilao.drawing(levels[levels.length - 1]?.id);
  try {
    return work();
  } finally {
    __ilao.drawing();
  }
}
function search(text) {
  drawing(() => searchHandler?.(text));
}
function flush() {
  return drawing(draw);
}
function redrawn() {
  if (levels.length === 0)
    return null;
  const before = shown;
  const after = flush();
  return after === before ? null : after;
}
function draw() {
  let list = EMPTY;
  for (let round = 0;; round++) {
    if (round === 50)
      throw new Error("The View kept changing its state while rendering");
    dirty = false;
    visited = new Set;
    effects = [];
    const top = levels[levels.length - 1];
    instances = top?.instances ?? new Map;
    const tree = top ? render(top.root, "") : [];
    for (const [id, instance] of instances) {
      if (!visited.has(id)) {
        cleanUp(instance);
        instances.delete(id);
      }
    }
    list = read(tree);
    for (const effect of effects)
      effect();
    if (!dirty)
      break;
  }
  shown = JSON.stringify(list);
  return shown;
}
function cleanUp(instance) {
  for (const slot of instance.hooks) {
    const cleanup = slot.cleanup;
    if (typeof cleanup === "function")
      cleanup();
  }
}
function read(tree) {
  const views = ["list", "grid", "detail", "form"];
  const view = tree.find((node) => views.includes(node.drawn));
  handlers = new Map;
  defaultSearch = view?.props?.defaultSearchText;
  searchHandler = view?.props.onSearchTextChange;
  dropdownHandler = undefined;
  if (!view)
    return EMPTY;
  const { isLoading: loading } = view.props;
  if (view.drawn === "form")
    return { ...formOf(view), loading };
  if (view.drawn === "detail") {
    const props = view.props;
    const detail = detailOf(props);
    const result = { id: "detail", title: props.title ?? "", actions: actionsOf("detail", view), detail };
    return { results: [result], filtering: false, layout: { type: "detail" }, loading };
  }
  const grid = view.drawn === "grid";
  const items = inSections(view.children, grid ? "grid-item" : "list-item");
  const seen = new Set;
  const results = items.map(({ node: item, props, section }, i) => {
    const id = props.id ?? item.key ?? String(i);
    if (seen.has(id))
      throw new Error(`Two List.Items or Grid.Items have the id "${id}". Give each one its own id or key.`);
    seen.add(id);
    const icon = props.content ? iconOf(props.content) : props.icon;
    const detailProps = item.detail.find((node) => node.drawn === "item-detail")?.props;
    const detail = detailProps && detailOf(detailProps);
    const { title, subtitle, accessories, done } = props;
    return { id, title, subtitle, icon, accessories, done, actions: actionsOf(id, item), detail, section };
  });
  const emptyView = view.children.find((node) => node.drawn === "empty-view");
  const empty = emptyView && emptyOf(emptyView);
  const placeholder = view.props.searchBarPlaceholder;
  const layout = grid ? { type: "grid", columns: Math.min(12, Math.max(1, Math.round(view.props.columns ?? 5))) } : { type: "list", detailPane: Boolean(view.props.isShowingDetail) };
  const dropdown = dropdownOf(view.dropdown.find((node) => node.drawn === "dropdown"));
  return { results, filtering: !searchHandler, layout, loading, empty, placeholder, searchText, dropdown };
}
function inSections(nodes, drawn) {
  return nodes.flatMap((node) => {
    const inSection = node.drawn === "section";
    const section = inSection ? node.props.title : undefined;
    const members = (inSection ? node.children : [node]).filter((member) => member.drawn === drawn);
    return members.map((member) => ({ node: member, props: member.props, section }));
  });
}
function dropdownOf(node) {
  const level = levels[levels.length - 1];
  if (!node) {
    level.dropdown = undefined;
    return;
  }
  const { value, defaultValue, onChange, storeValue } = node.props;
  const items = inSections(node.children, "dropdown-item").map(({ props, section }) => ({ value: props.value, title: props.title, section }));
  if (items.length === 0)
    return;
  const isOffered = (value) => items.some((item) => item.value === value);
  const key = `ilao:dropdown:${openCommand}`;
  const dropdown = level.dropdown ??= { picked: storeValue ? stored(key) : undefined, told: undefined };
  if (dropdown.told === dropdown.picked && !isOffered(dropdown.picked))
    dropdown.picked = undefined;
  const chosen = [dropdown.picked, value, defaultValue].find(isOffered) ?? items[0].value;
  if (chosen !== dropdown.told) {
    dropdown.told = chosen;
    if (chosen !== value)
      effects.push(() => onChange?.(chosen));
  }
  const shown = value !== undefined && isOffered(value) ? value : chosen;
  dropdownHandler = (picked) => {
    if (picked === shown)
      return;
    level.dropdown = { picked, told: picked };
    dirty = true;
    onChange?.(picked);
    if (storeValue)
      __ilao.storageSet(key, JSON.stringify(picked));
  };
  return { items, value: shown };
}
function stored(key) {
  const json = __ilao.storageGet(key);
  return json === undefined ? undefined : JSON.parse(json);
}
var EMPTY_VIEW = `
empty`;
function emptyOf(node) {
  const { title, description, icon } = node.props;
  return { id: EMPTY_VIEW, title, subtitle: description, icon, actions: actionsOf(EMPTY_VIEW, node) };
}
function formOf(view) {
  const { title } = view.props;
  const fields = view.children.filter((node) => node.drawn === "field").map((node) => {
    const props = node.props;
    let kind = props.kind;
    if (kind.type === "dropdown") {
      const items = node.children.filter((child) => child.drawn === "dropdown-item");
      kind = { type: "dropdown", options: items.map((item) => item.props) };
    }
    const { id, title, placeholder, defaultValue: value, error } = props;
    return { id, title, kind, placeholder, value, error };
  });
  const result = { id: "form", title: title ?? "", actions: actionsOf("form", view) };
  return { results: [result], filtering: false, layout: { type: "form" }, title, form: fields };
}
function actionsOf(id, node) {
  const panel = node.actions.find((child) => child.drawn === "action-panel");
  let group = 0;
  let last;
  return (panel?.children ?? []).flatMap((child) => {
    const section = child.drawn === "section" ? child : undefined;
    const members = (section ? section.children : [child]).filter((member) => member.drawn === "action");
    return members.map((action) => ({ action, section }));
  }).map(({ action, section }, a) => {
    if (a > 0 && section !== last)
      group++;
    last = section;
    const { title, icon, shortcut, confirm, style, onAction } = action.props;
    const groupTitle = section?.props?.title;
    handlers.set(`${id}
${a}`, onAction);
    return { id: String(a), title, icon, shortcut, confirm, style, group, groupTitle };
  });
}
function detailOf({ markdown, metadata }) {
  return { markdown, metadata };
}
function iconOf(content) {
  return "source" in content ? { type: "image", path: content.source } : content;
}
function close(stillOpen = 0) {
  while (levels.length > stillOpen) {
    const top = levels.pop();
    for (const instance of top?.instances.values() ?? [])
      cleanUp(instance);
  }
  if (levels.length > 0) {
    flush();
    return;
  }
  offered.clear();
  instances = new Map;
  searchHandler = undefined;
  dropdownHandler = undefined;
  handlers = new Map;
  shown = "";
}
var viewHost = {
  open(component, text, command) {
    close();
    openCommand = command;
    addLevel(nextLevel++, jsx(component, null));
    flush();
    if (text)
      search(text);
    else if (defaultSearch)
      search(searchText = defaultSearch);
    const opened = flush();
    searchText = undefined;
    return opened;
  },
  search(text, pushed) {
    const same = levels.slice(1).filter((level, i) => level.id === pushed[i]).length;
    if (levels.length > 1 + same)
      close(1 + same);
    for (const id of pushed.slice(same)) {
      if (offered.has(id))
        addLevel(id, offered.get(id));
      offered.delete(id);
    }
    if (levels.length > 1 + same)
      flush();
    search(text);
    return flush();
  },
  dropdownChanged(value) {
    drawing(() => dropdownHandler?.(value));
  },
  async act(resultId, actionId, values) {
    const handler = handlers.get(`${resultId}
${actionId}`);
    if (handler)
      await handler(values === undefined ? undefined : JSON.parse(values));
    return redrawn();
  },
  rendered() {
    return dirty && levels.length > 0 ? redrawn() : undefined;
  },
  isOpen(level) {
    return levels.some((open) => open.id === level);
  },
  close
};

// plugins/github/node_modules/@ilao/api/packages/api/src/toasts.js
function described({ style, title, message }) {
  return JSON.stringify({ kind: style, title, message });
}
function showToast({ style, title, message }) {
  const shown = { style, title, message };
  const id = __ilao.showToast(described(shown));
  return new Proxy(shown, {
    set(toast, property, value) {
      const wasWorking = toast.style === "working";
      const set = Reflect.set(toast, property, value);
      __ilao.changeToast(id, described(toast), wasWorking);
      return set;
    }
  });
}

// plugins/github/node_modules/@ilao/api/packages/api/src/index.js
function definePlugin(plugin) {
  return { ...plugin, __view: { ...viewHost, fetched } };
}
function settings() {
  return JSON.parse(__ilao.settings());
}
function openSettings() {
  __ilao.openSettings();
}
function store(get, set, remove) {
  return {
    get(key) {
      const json = get(key);
      return json === undefined ? undefined : JSON.parse(json);
    },
    set(key, value) {
      const json = JSON.stringify(value);
      if (json === undefined)
        throw new TypeError(`"${key}" can only be stored as a value JSON can hold`);
      set(key, json);
    },
    remove
  };
}
var storage = store((key) => __ilao.storageGet(key), (key, json) => __ilao.storageSet(key, json), (key) => __ilao.storageRemove(key));
var cache = store((key) => __ilao.cacheGet(key), (key, json) => __ilao.cacheSet(key, json), (key) => __ilao.cacheRemove(key));
async function fetch(url, options = {}) {
  const headers = Object.entries(options.headers ?? {});
  const answer = JSON.parse(await send(JSON.stringify({ url, ...options, headers })));
  return {
    status: answer.status,
    ok: answer.status >= 200 && answer.status < 300,
    text: async () => answer.body,
    json: async () => JSON.parse(answer.body)
  };
}

// plugins/github/src/github.ts
var API = "https://api.github.com";
var AT_MOST = 50;
var PAGE = 100;
var MOST_PAGES = 10;
var MOST_REPOSITORIES = PAGE * MOST_PAGES;

class TokenRefused extends Error {
  constructor() {
    super("GitHub doesn't accept your token");
  }
}

class NoAnswer extends Error {
}
function currentToken() {
  return settings().token.trim();
}
async function reasonIn(response) {
  try {
    const { message, errors = [] } = await response.json();
    return errors.find((error) => error.message)?.message ?? message;
  } catch {
    return `GitHub answered with ${response.status}`;
  }
}
async function ask(token, path, post) {
  if (!/^[!-~]+$/.test(token))
    throw new TokenRefused;
  const response = await fetch(API + path, {
    method: post ? "POST" : "GET",
    headers: {
      Accept: "application/vnd.github+json",
      Authorization: `Bearer ${token}`,
      "Content-Type": "application/json",
      "X-GitHub-Api-Version": "2022-11-28"
    },
    body: post && JSON.stringify(post)
  }).catch((problem) => {
    throw new NoAnswer(problem.message);
  });
  if (response.status === 401)
    throw new TokenRefused;
  if (!response.ok)
    throw new Error(await reasonIn(response));
  return response.json();
}
function issueFrom(answer) {
  return {
    number: answer.number,
    title: answer.title,
    url: answer.html_url,
    repository: answer.repository_url.slice(`${API}/repos/`.length),
    author: answer.user?.login ?? "ghost",
    body: answer.body ?? "",
    labels: answer.labels.map(({ name, color }) => ({ name, color: color ? `#${color}` : undefined })),
    comments: answer.comments,
    draft: answer.draft ?? false,
    updated: Date.parse(answer.updated_at)
  };
}
async function findOpen(token, kind, relation) {
  const query = encodeURIComponent(`is:open is:${kind} archived:false ${relation}:@me`);
  const path = `/search/issues?q=${query}&sort=updated&order=desc&per_page=${AT_MOST}`;
  const { total_count, items } = await ask(token, path);
  return { total: total_count, issues: items.map(issueFrom) };
}
function repositoryFrom(answer) {
  return {
    name: answer.full_name,
    description: answer.description ?? "",
    url: answer.html_url,
    cloneUrl: answer.clone_url,
    private: answer.private,
    archived: answer.archived,
    hasIssues: answer.has_issues,
    pushed: Date.parse(answer.pushed_at ?? "")
  };
}
async function allRepositories(token) {
  const all = new Map;
  for (let page = 1;page <= MOST_PAGES; page++) {
    const answers = await ask(token, `/user/repos?sort=pushed&per_page=${PAGE}&page=${page}`);
    for (const answer of answers)
      all.set(answer.full_name, repositoryFrom(answer));
    if (answers.length < PAGE)
      break;
  }
  return [...all.values()];
}
async function createIssue(repository, title, body) {
  return issueFrom(await ask(currentToken(), `/repos/${repository}/issues`, { title, body }));
}

// plugins/github/src/icons.ts
var symbol2 = (name, color) => ({ type: "symbol", symbol: name, color });

// plugins/github/src/empty.tsx
function OpenSettings() {
  return /* @__PURE__ */ jsxDEV(Action, {
    title: "Open Settings",
    icon: symbol2("settings"),
    onAction: openSettings
  }, undefined, false, undefined, this);
}
function EmptyView({ problem, tryAgain, title }) {
  if (problem instanceof TokenRefused) {
    return /* @__PURE__ */ jsxDEV(List.EmptyView, {
      title: problem.message,
      description: "It's wrong or has expired. Press Enter to change it in Settings",
      icon: symbol2("lock"),
      actions: /* @__PURE__ */ jsxDEV(ActionPanel, {
        children: /* @__PURE__ */ jsxDEV(OpenSettings, {}, undefined, false, undefined, this)
      }, undefined, false, undefined, this)
    }, undefined, false, undefined, this);
  }
  if (problem) {
    return /* @__PURE__ */ jsxDEV(List.EmptyView, {
      title: "Couldn't load from GitHub",
      description: problem.message,
      actions: /* @__PURE__ */ jsxDEV(ActionPanel, {
        children: /* @__PURE__ */ jsxDEV(Action, {
          title: "Try Again",
          icon: symbol2("refresh"),
          onAction: tryAgain
        }, undefined, false, undefined, this)
      }, undefined, false, undefined, this)
    }, undefined, false, undefined, this);
  }
  return /* @__PURE__ */ jsxDEV(List.EmptyView, {
    title
  }, undefined, false, undefined, this);
}

// plugins/github/src/saved.ts
var loads = 0;
var answered = new Map;
function hashOf(token) {
  let hash = 0;
  for (const char of token)
    hash = Math.imul(hash, 31) + char.charCodeAt(0) | 0;
  return hash;
}
function useSaved(key, load) {
  const [loaded, setLoaded] = useState({});
  const [tries, setTries] = useState(0);
  useEffect(() => {
    if (!key)
      return;
    let showing = true;
    const change = (part) => setLoaded((all) => ({ ...all, [key]: { ...all[key], ...part } }));
    const token = currentToken();
    const tokenHash = hashOf(token);
    const entry = cache.get(key);
    const saved = entry?.tokenHash === tokenHash ? entry.data : undefined;
    change({ data: saved, problem: undefined });
    const turn = ++loads;
    const isLatest = () => {
      if (turn < (answered.get(key) ?? 0) || token !== currentToken())
        return false;
      answered.set(key, turn);
      return true;
    };
    load(token).then((data) => {
      if (!isLatest())
        return;
      cache.set(key, { tokenHash, data });
      change({ data, problem: undefined });
    }, (problem) => {
      if (!isLatest())
        return;
      change({ problem });
      if (showing && saved && !(problem instanceof TokenRefused)) {
        showToast({ style: "problem", title: "Couldn't refresh", message: problem.message });
      }
    });
    return () => {
      showing = false;
    };
  }, [key, tries]);
  return { ...key ? loaded[key] : undefined, tryAgain: () => setTries((n) => n + 1) };
}
function toShow({ data, problem }) {
  if (problem instanceof TokenRefused)
    return { problem };
  return data ? { data } : { problem };
}

// plugins/github/src/text.ts
var MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
var FENCED = /^[ \t>]*(?:(?:[-*+]|\d+[.)])[ \t]+)?(?<fence>`{3,}|~{3,})[^`\n]*\n(?:[\s\S]*?^[ \t>]*\k<fence>[`~]*[ \t]*$|[\s\S]*)/;
var INLINE_CODE = /(?<!`)(?<ticks>`+)(?!`)(?:(?!\n[ \t]*\n)[\s\S])*?(?<!`)\k<ticks>(?!`)/;
var COMMENT = /<!--[\s\S]*?-->/;
var LINE_END = /(?<=\S)[ \t]*\n/;
var PARTS = new RegExp([FENCED, INLINE_CODE, COMMENT, LINE_END].map(({ source }) => source).join("|"), "gm");
function dayOf(time) {
  return new Date(time).setHours(12, 0, 0, 0);
}
function whenTitle(time) {
  const days = Math.round((dayOf(Date.now()) - dayOf(time)) / 86400000);
  if (days <= 0)
    return "Today";
  if (days === 1)
    return "Yesterday";
  const at = new Date(time);
  const thisYear = at.getFullYear() === new Date().getFullYear();
  return `${at.getDate()} ${MONTHS[at.getMonth()]}${thisYear ? "" : ` ${at.getFullYear()}`}`;
}
function wordsOf(search) {
  return search.toLowerCase().split(/\s+/).filter(Boolean);
}
function matches(text, words) {
  const lower = text.toLowerCase();
  return words.every((word) => lower.includes(word));
}
function escaped(text) {
  return text.replace(/[\\`*_[\]<>~#&|]/g, "\\$&");
}
function asMarkdown(text) {
  const shown = text.replace(/\r\n/g, `
`).replace(PARTS, (part) => {
    if (part.startsWith("<!--"))
      return "";
    return part.trim() ? part : `  
`;
  });
  return shown.trim();
}

// plugins/github/src/issues.tsx
var OPEN = "#1a7f37";
var DRAFT = "#6e7781";
var PULL_REQUESTS = {
  kind: "pr",
  many: "pull requests",
  relations: [
    { value: "author", title: "Opened by Me" },
    { value: "review-requested", title: "Waiting for My Review" },
    { value: "assignee", title: "Assigned to Me" }
  ]
};
var ISSUES = {
  kind: "issue",
  many: "issues",
  relations: [
    { value: "assignee", title: "Assigned to Me" },
    { value: "author", title: "Opened by Me" },
    { value: "mentions", title: "Mentioning Me" }
  ]
};
var nameOf = (issue) => `${issue.repository} #${issue.number}`;
function CopyLink({ issue }) {
  return /* @__PURE__ */ jsxDEV(Action.CopyToClipboard, {
    title: "Copy Link",
    icon: symbol2("link"),
    content: issue.url,
    shortcut: { ctrl: true, shift: true, alt: false, key: "C" }
  }, undefined, false, undefined, this);
}
function IssueDetail({ issue }) {
  return /* @__PURE__ */ jsxDEV(Detail, {
    title: nameOf(issue),
    markdown: `# ${escaped(issue.title)}

${asMarkdown(issue.body) || "*No text*"}`,
    metadata: [
      { label: "Where", text: nameOf(issue) },
      { label: "Opened by", text: issue.author },
      ...issue.labels.length > 0 ? [{ label: "Labels", text: issue.labels.map(({ name }) => name).join(", ") }] : [],
      { label: "Comments", text: String(issue.comments) },
      { label: "Changed", text: whenTitle(issue.updated) }
    ],
    actions: /* @__PURE__ */ jsxDEV(ActionPanel, {
      children: [
        /* @__PURE__ */ jsxDEV(ActionPanel.Section, {
          children: /* @__PURE__ */ jsxDEV(Action.OpenInBrowser, {
            url: issue.url
          }, undefined, false, undefined, this)
        }, undefined, false, undefined, this),
        /* @__PURE__ */ jsxDEV(ActionPanel.Section, {
          children: /* @__PURE__ */ jsxDEV(CopyLink, {
            issue
          }, undefined, false, undefined, this)
        }, undefined, false, undefined, this)
      ]
    }, undefined, true, undefined, this)
  }, undefined, false, undefined, this);
}
function accessories(issue) {
  const labels = issue.labels.map(({ name, color }) => ({ type: "tag", text: name, color }));
  return [
    ...issue.draft ? [{ type: "tag", text: "Draft" }] : [],
    ...labels.slice(0, 2),
    { type: "text", text: whenTitle(issue.updated) }
  ];
}
function searched(issue) {
  return [issue.title, nameOf(issue), ...issue.labels.map(({ name }) => name)].join(" ");
}
function Issues({ kind, many, relations }) {
  const [relation, setRelation] = useState();
  const [search, setSearch] = useState("");
  const saved = useSaved(relation && `${kind}:${relation}`, (token) => findOpen(token, kind, relation));
  const { data, problem } = toShow(saved);
  const words = wordsOf(search);
  const leftOut = data !== undefined && data.total > data.issues.length;
  return /* @__PURE__ */ jsxDEV(List, {
    onSearchTextChange: setSearch,
    searchBarPlaceholder: `Search ${many}…`,
    searchBarAccessory: /* @__PURE__ */ jsxDEV(List.Dropdown, {
      storeValue: true,
      onChange: (value) => setRelation(value),
      children: relations.map(({ value, title }) => /* @__PURE__ */ jsxDEV(List.Dropdown.Item, {
        value,
        title
      }, value, false, undefined, this))
    }, undefined, false, undefined, this),
    children: [
      /* @__PURE__ */ jsxDEV(EmptyView, {
        problem,
        tryAgain: saved.tryAgain,
        title: words.length > 0 ? `No ${many} found` : `No open ${many}`
      }, undefined, false, undefined, this),
      /* @__PURE__ */ jsxDEV(List.Section, {
        title: leftOut ? `Latest ${data.issues.length} of ${data.total}` : undefined,
        children: data?.issues.filter((issue) => matches(searched(issue), words)).map((issue) => /* @__PURE__ */ jsxDEV(List.Item, {
          title: issue.title,
          subtitle: nameOf(issue),
          icon: symbol2(kind === "pr" ? "gitPullRequest" : "circleDot", issue.draft ? DRAFT : OPEN),
          accessories: accessories(issue),
          actions: /* @__PURE__ */ jsxDEV(ActionPanel, {
            children: [
              /* @__PURE__ */ jsxDEV(ActionPanel.Section, {
                children: [
                  /* @__PURE__ */ jsxDEV(Action.OpenInBrowser, {
                    url: issue.url
                  }, undefined, false, undefined, this),
                  /* @__PURE__ */ jsxDEV(Action.Push, {
                    title: "Show Text",
                    icon: symbol2("text"),
                    target: /* @__PURE__ */ jsxDEV(IssueDetail, {
                      issue
                    }, undefined, false, undefined, this)
                  }, undefined, false, undefined, this)
                ]
              }, undefined, true, undefined, this),
              /* @__PURE__ */ jsxDEV(ActionPanel.Section, {
                children: /* @__PURE__ */ jsxDEV(CopyLink, {
                  issue
                }, undefined, false, undefined, this)
              }, undefined, false, undefined, this)
            ]
          }, undefined, true, undefined, this)
        }, issue.url, false, undefined, this))
      }, undefined, false, undefined, this)
    ]
  }, undefined, true, undefined, this);
}
function MyPullRequests() {
  return /* @__PURE__ */ jsxDEV(Issues, {
    ...PULL_REQUESTS
  }, undefined, false, undefined, this);
}
function MyIssues() {
  return /* @__PURE__ */ jsxDEV(Issues, {
    ...ISSUES
  }, undefined, false, undefined, this);
}

// plugins/github/src/repositories.tsx
var useRepositories = () => useSaved("repositories", allRepositories);
function accessories2(repository) {
  const tags = [repository.private && "Private", repository.archived && "Archived"].filter((tag) => tag !== false);
  return [
    ...tags.map((text) => ({ type: "tag", text })),
    ...repository.pushed ? [{ type: "text", text: whenTitle(repository.pushed) }] : []
  ];
}
function MyRepositories() {
  const [search, setSearch] = useState("");
  const saved = useRepositories();
  const { data = [], problem } = toShow(saved);
  const words = wordsOf(search);
  return /* @__PURE__ */ jsxDEV(List, {
    onSearchTextChange: setSearch,
    searchBarPlaceholder: "Search repositories…",
    children: [
      /* @__PURE__ */ jsxDEV(EmptyView, {
        problem,
        tryAgain: saved.tryAgain,
        title: words.length > 0 ? "No repositories found" : "No repositories"
      }, undefined, false, undefined, this),
      /* @__PURE__ */ jsxDEV(List.Section, {
        title: data.length >= MOST_REPOSITORIES ? `Latest ${data.length}` : undefined,
        children: data.filter(({ name, description }) => matches(`${name} ${description}`, words)).map((repository) => /* @__PURE__ */ jsxDEV(List.Item, {
          title: repository.name,
          subtitle: repository.description,
          icon: symbol2("bookMarked"),
          accessories: accessories2(repository),
          actions: /* @__PURE__ */ jsxDEV(ActionPanel, {
            children: [
              /* @__PURE__ */ jsxDEV(ActionPanel.Section, {
                children: [
                  /* @__PURE__ */ jsxDEV(Action.OpenInBrowser, {
                    url: repository.url
                  }, undefined, false, undefined, this),
                  repository.hasIssues && /* @__PURE__ */ jsxDEV(Action.OpenInBrowser, {
                    title: "Open Issues",
                    icon: symbol2("circleDot"),
                    url: `${repository.url}/issues`,
                    shortcut: { ctrl: true, shift: false, alt: false, key: "I" }
                  }, undefined, false, undefined, this),
                  /* @__PURE__ */ jsxDEV(Action.OpenInBrowser, {
                    title: "Open Pull Requests",
                    icon: symbol2("gitPullRequest"),
                    url: `${repository.url}/pulls`,
                    shortcut: { ctrl: true, shift: true, alt: false, key: "P" }
                  }, undefined, false, undefined, this)
                ]
              }, undefined, true, undefined, this),
              /* @__PURE__ */ jsxDEV(ActionPanel.Section, {
                children: /* @__PURE__ */ jsxDEV(Action.CopyToClipboard, {
                  title: "Copy Clone Address",
                  content: repository.cloneUrl,
                  shortcut: { ctrl: true, shift: true, alt: false, key: "C" }
                }, undefined, false, undefined, this)
              }, undefined, false, undefined, this)
            ]
          }, undefined, true, undefined, this)
        }, repository.name, false, undefined, this))
      }, undefined, false, undefined, this)
    ]
  }, undefined, true, undefined, this);
}

// plugins/github/src/create.tsx
function reasonOf(problem) {
  if (problem instanceof TokenRefused)
    return `${problem.message}. Change it in Settings (Ctrl+,)`;
  return problem instanceof Error ? problem.message : String(problem);
}
function IssueForm({
  atFirst,
  repositories,
  refused,
  onCreated
}) {
  const [error, setError] = useState();
  const [creating, setCreating] = useState(false);
  const now = new Set(repositories.map(({ name }) => name));
  const offered = [
    ...repositories,
    ...atFirst.filter(({ name }) => !now.has(name))
  ];
  const create = async ({ repository, title, text }) => {
    if (creating)
      return;
    const trimmed = String(title).trim();
    setError(trimmed ? undefined : "Enter a title");
    if (!trimmed)
      return;
    setCreating(true);
    const toast = showToast({ style: "working", title: "Creating issue…" });
    try {
      const issue = await createIssue(String(repository), trimmed, String(text));
      toast.style = "done";
      toast.title = "Issue created";
      toast.message = nameOf(issue);
      onCreated(issue);
    } catch (problem) {
      toast.style = "problem";
      const unsure = problem instanceof NoAnswer;
      toast.title = unsure ? "GitHub didn't answer" : "Couldn't create the issue";
      toast.message = unsure ? `It may have been created, so look before trying again: ${problem.message}` : reasonOf(problem);
    }
    setCreating(false);
  };
  return /* @__PURE__ */ jsxDEV(Form, {
    title: "Create Issue",
    actions: /* @__PURE__ */ jsxDEV(ActionPanel, {
      children: [
        /* @__PURE__ */ jsxDEV(Action.SubmitForm, {
          title: "Create Issue",
          onSubmit: create
        }, undefined, false, undefined, this),
        /* @__PURE__ */ jsxDEV(OpenSettings, {}, undefined, false, undefined, this)
      ]
    }, undefined, true, undefined, this),
    children: [
      /* @__PURE__ */ jsxDEV(Form.Dropdown, {
        id: "repository",
        title: "Repository",
        defaultValue: atFirst[0].name,
        error: refused && reasonOf(refused),
        children: offered.map(({ name }) => /* @__PURE__ */ jsxDEV(Form.Dropdown.Item, {
          value: name,
          title: name
        }, name, false, undefined, this))
      }, undefined, false, undefined, this),
      /* @__PURE__ */ jsxDEV(Form.TextField, {
        id: "title",
        title: "Title",
        error
      }, undefined, false, undefined, this),
      /* @__PURE__ */ jsxDEV(Form.TextArea, {
        id: "text",
        title: "Text",
        placeholder: "Markdown works here"
      }, undefined, false, undefined, this)
    ]
  }, undefined, true, undefined, this);
}
function CreateIssue() {
  const { data = [], problem, tryAgain } = useRepositories();
  const [created, setCreated] = useState();
  const repositories = data.filter(({ archived, hasIssues }) => hasIssues && !archived);
  const [atFirst, setAtFirst] = useState();
  if (!atFirst && repositories.length > 0)
    setAtFirst(repositories);
  if (created)
    return /* @__PURE__ */ jsxDEV(IssueDetail, {
      issue: created
    }, undefined, false, undefined, this);
  if (atFirst) {
    const refused = problem instanceof TokenRefused ? problem : undefined;
    return /* @__PURE__ */ jsxDEV(IssueForm, {
      atFirst,
      repositories,
      refused,
      onCreated: setCreated
    }, undefined, false, undefined, this);
  }
  return /* @__PURE__ */ jsxDEV(List, {
    searchBarPlaceholder: "Loading your repositories…",
    children: /* @__PURE__ */ jsxDEV(EmptyView, {
      problem,
      tryAgain,
      title: "None of your repositories take issues"
    }, undefined, false, undefined, this)
  }, undefined, false, undefined, this);
}

// plugins/github/src/index.tsx
var src_default = definePlugin({
  commands: {
    "my-pull-requests": MyPullRequests,
    "my-issues": MyIssues,
    "my-repositories": MyRepositories,
    "create-issue": CreateIssue
  }
});
export {
  src_default as default
};
