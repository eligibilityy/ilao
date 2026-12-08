use std::{
    collections::BTreeMap,
    fs,
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};
use spotlight_core::{
    Accessory, Conversion, Input, Quantity, Shortcut, Symbol, Timestamp,
    protocol::{
        ActionRun, ActionSpec, Answer, Manifest, Permission, Plugin, QueryId, Ranking, Request, ResultSpec,
        RootSearchAnswer, RootSearchQuery, RunId,
    },
};

use crate::{
    network::{HttpRequest, Network},
    typescript::Deliver,
};

const ID: &str = "calculator";
const CALCULATION_TIME_LIMIT: Duration = Duration::from_millis(if cfg!(debug_assertions) { 50 } else { 5 });
const RATES_URL: &str = "https://api.frankfurter.dev/v2/rates?base=EUR";
const RATES_KEPT_FOR: Duration = Duration::from_secs(12 * 3600);
const RETRY_AFTER: Duration = Duration::from_secs(60);
const COPY: &str = "copy";
const REFRESH_RATES: &str = "refresh-rates";

#[derive(Default)]
pub struct CalculatorPlugin {
    currency: Option<Currency>,
}

struct Currency {
    known: Arc<Mutex<Known>>,
    jobs: Sender<Job>,
    local: Option<String>,
}

#[derive(Default)]
struct Known {
    rates: Option<Rates>,
    tried_at: Option<Timestamp>,
    last_query: String,
    queued_answers: usize,
}

impl Known {
    fn stale(&self, at: Timestamp) -> bool {
        self.rates.as_ref().is_none_or(|r| at.since(r.fetched_at) >= RATES_KEPT_FOR)
    }

    fn tried_lately(&self, at: Timestamp) -> bool {
        self.tried_at.is_some_and(|tried| at.since(tried) < RETRY_AFTER)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Rates {
    date: String,
    fetched_at: Timestamp,
    rates: BTreeMap<String, f64>,
}

enum Job {
    Answer { query: QueryId, text: String, at: Timestamp, missing_rate: bool },
    Refresh { run: RunId, at: Timestamp },
}

impl CalculatorPlugin {
    pub fn with_currency(
        network: Arc<dyn Network>,
        folder: Option<PathBuf>,
        local: Option<String>,
        deliver: Deliver,
    ) -> Self {
        let file = folder.map(|folder| folder.join("rates.json"));
        let rates = file.as_ref().and_then(|f| fs::read_to_string(f).ok()).and_then(|t| serde_json::from_str(&t).ok());
        let known = Arc::new(Mutex::new(Known { rates, ..Known::default() }));
        let (jobs, inbox) = channel();
        let fetcher = Fetcher { network, file, known: known.clone(), local: local.clone(), deliver };
        std::thread::Builder::new()
            .name("exchange rates".into())
            .spawn(move || fetcher.serve(&inbox))
            .expect("the exchange rates thread starts");
        Self { currency: Some(Currency { known, jobs, local }) }
    }
}

struct Fetcher {
    network: Arc<dyn Network>,
    file: Option<PathBuf>,
    known: Arc<Mutex<Known>>,
    local: Option<String>,
    deliver: Deliver,
}

impl Fetcher {
    fn serve(&self, inbox: &Receiver<Job>) {
        while let Ok(job) = inbox.recv() {
            let (mut latest_answer, mut refreshes, mut answers) = (None, vec![], 0);
            for job in std::iter::once(job).chain(inbox.try_iter()) {
                match job {
                    Job::Answer { query, text, at, missing_rate } => {
                        answers += 1;
                        latest_answer = Some((query, text, at, missing_rate));
                    }
                    Job::Refresh { run, at } => refreshes.push((run, at)),
                }
            }
            if let Some(&(_, at)) = refreshes.last() {
                self.fetch(at);
                let text = self.known.lock().unwrap().last_query.clone();
                for (run, _) in refreshes {
                    let requests = vec![Request::SetQuery { text: text.clone() }];
                    (self.deliver)(Input::Answered { plugin: ID.into(), run, requests });
                }
            }
            if let Some((query, text, at, missing_rate)) = latest_answer {
                let needed = {
                    let known = self.known.lock().unwrap();
                    (known.stale(at) || missing_rate) && !known.tried_lately(at)
                };
                if needed {
                    self.fetch(at);
                }
                let rates = self.known.lock().unwrap().rates.clone();
                let results = answer_to(&text, rates.as_ref(), self.local.as_deref()).into_iter().collect();
                self.known.lock().unwrap().queued_answers -= answers;
                (self.deliver)(Input::RootSearchResults { plugin: ID.into(), query, results });
            }
        }
    }

    fn fetch(&self, at: Timestamp) {
        self.known.lock().unwrap().tried_at = Some(at);
        let fetched = self.network.send(&HttpRequest::get(RATES_URL)).and_then(|response| {
            #[derive(Deserialize)]
            struct Quote {
                date: String,
                quote: String,
                rate: f64,
            }
            let quotes: Vec<Quote> = serde_json::from_str(&response.body).map_err(|e| e.to_string())?;
            let date = quotes.iter().map(|q| q.date.clone()).max().ok_or("no rates")?;
            let rates = quotes.into_iter().map(|q| (q.quote, q.rate)).collect();
            Ok(Rates { date, fetched_at: at, rates })
        });
        match fetched {
            Ok(rates) => {
                if let Some(file) = &self.file {
                    let _ = fs::create_dir_all(file.parent().expect("a folder"));
                    let _ = fs::write(file, serde_json::to_string(&rates).expect("rates are JSON"));
                }
                self.known.lock().unwrap().rates = Some(rates);
            }
            Err(problem) => eprintln!("could not fetch exchange rates: {problem}"),
        }
    }
}

impl Plugin for CalculatorPlugin {
    fn manifest(&self) -> Manifest {
        let network = self.currency.as_ref().map(|_| Permission::Network);
        Manifest {
            id: ID.into(),
            name: "Calculator".into(),
            commands: vec![],
            root_search: true,
            permissions: [Some(Permission::ClipboardWrite), network].into_iter().flatten().collect(),
            ..Manifest::default()
        }
        .described("Answers sums, unit and currency conversions and other calculations as you type them.")
        .with_icon_and_color(Symbol::Calculator, "#636e7b")
    }

    fn root_search(&mut self, query: &RootSearchQuery) -> RootSearchAnswer {
        let Some(currency) = &self.currency else {
            return RootSearchAnswer::Now(answer_to(&query.text, None, None).into_iter().collect());
        };
        let mut known = currency.known.lock().unwrap();
        let rates = known.rates.clone();
        let Some(Calculated { result, used_currency, missing_rate }) =
            calculated(&query.text, rates.as_ref(), currency.local.as_deref())
        else {
            return RootSearchAnswer::Now(vec![]);
        };
        if !used_currency {
            return RootSearchAnswer::Now(result.into_iter().collect());
        }
        known.last_query = query.text.clone();
        let fetching = known.queued_answers > 0;
        if (known.stale(query.at) || missing_rate) && (fetching || !known.tried_lately(query.at)) {
            known.queued_answers += 1;
            let (id, text, at) = (query.id, query.text.clone(), query.at);
            let _ = currency.jobs.send(Job::Answer { query: id, text, at, missing_rate });
            return RootSearchAnswer::Later;
        }
        RootSearchAnswer::Now(result.into_iter().collect())
    }

    fn run_action(&mut self, run: &ActionRun) -> Answer {
        match (run.action_id.as_str(), &self.currency) {
            (REFRESH_RATES, Some(currency)) => {
                let _ = currency.jobs.send(Job::Refresh { run: run.id, at: run.at });
                Answer::Later
            }
            _ => Answer::Now(vec![Request::CopyToClipboard { text: run.result_id.clone() }]),
        }
    }
}

struct Calculated {
    result: Option<ResultSpec>,
    used_currency: bool,
    missing_rate: bool,
}

fn answer_to(query: &str, rates: Option<&Rates>, local: Option<&str>) -> Option<ResultSpec> {
    calculated(query, rates, local)?.result
}

fn calculated(written: &str, rates: Option<&Rates>, local: Option<&str>) -> Option<Calculated> {
    let query = &amount_first(&with_currency_codes(written));
    let measured = measurement(query);
    let expression = match (local.and_then(|local| in_local_currency(query, local)), &measured) {
        (Some(conversion), _) => conversion,
        (None, Some(measured)) => measured.expression(),
        (None, None) if looks_like_an_expression(query) => as_people_mean_it(query),
        (None, None) => return None,
    };
    let mut context = fend_core::Context::new();
    let used_currency = Arc::new(AtomicBool::new(false));
    let missing_rate = Arc::new(AtomicBool::new(false));
    context.set_exchange_rate_handler_v2(ExchangeRates {
        rates: rates.map(|r| r.rates.clone()).unwrap_or_default(),
        asked: used_currency.clone(),
        missing: missing_rate.clone(),
    });
    for (code, rate) in rates.iter().flat_map(|r| &r.rates).filter(|(code, _)| crypto_named(code).is_some()) {
        let worth = format!("(1 / {rate}) EUR");
        context.define_custom_unit_v1(code, code, &worth, &fend_core::CustomUnitAttribute::None);
        let lower = code.to_ascii_lowercase();
        if !CRYPTO_FEND_READS_AS_UNITS.contains(&lower.as_str()) {
            context.define_custom_unit_v1(&lower, &lower, &worth, &fend_core::CustomUnitAttribute::None);
        }
    }
    let give_up_at = GiveUpAt(Instant::now() + CALCULATION_TIME_LIMIT);
    let answer = fend_core::evaluate_with_interrupt(&expression, &mut context, &give_up_at);
    let used_currency = used_currency.load(Ordering::Relaxed);
    let result = answer.ok().and_then(|answer| {
        let answer = answer.get_main_result();
        if answer.is_empty() || answer == written.trim() {
            return None;
        }
        let exact = answer.strip_prefix("approx. ").unwrap_or(answer);
        let conversion = match (amount_in(exact).filter(|_| used_currency), &measured) {
            (Some(answer), _) => {
                Some(Conversion { asked: asked_amount(query).map(Amount::quantity), answer: answer.quantity() })
            }
            (None, Some(measured)) => measured.answered(exact),
            (None, None) => None,
        };
        let (title, to_copy) = match &conversion {
            Some(Conversion { answer: Quantity::Money { amount, currency }, .. }) => {
                let written = format!("{amount:.2} {currency}");
                (written.clone(), written)
            }
            Some(Conversion { answer: Quantity::Measure { text, .. }, .. }) => (text.clone(), text.clone()),
            None => (answer.to_string(), exact.to_string()),
        };
        let mut actions = vec![ActionSpec::new(COPY, "Copy Answer").with_icon(Symbol::Copy)];
        let mut accessories = vec![];
        if let Some(rates) = rates.filter(|_| used_currency) {
            accessories.push(Accessory::Text { text: format!("Rates updated {}", day_and_month(&rates.date)) });
            actions.push(
                ActionSpec::new(REFRESH_RATES, "Refresh Rates")
                    .with_icon(Symbol::Refresh)
                    .with_shortcut(Shortcut::ctrl("R")),
            );
        }
        Some(ResultSpec {
            subtitle: as_written(written),
            ranking: Ranking::FromQuery,
            actions,
            answer: true,
            conversion,
            accessories,
            ..ResultSpec::new(&to_copy, &title)
        })
    });
    Some(Calculated { result, used_currency, missing_rate: missing_rate.load(Ordering::Relaxed) })
}

struct ExchangeRates {
    rates: BTreeMap<String, f64>,
    asked: Arc<AtomicBool>,
    missing: Arc<AtomicBool>,
}

impl fend_core::ExchangeRateFnV2 for ExchangeRates {
    fn relative_to_base_currency(
        &self,
        currency: &str,
        _options: &fend_core::ExchangeRateFnV2Options,
    ) -> Result<f64, Box<dyn std::error::Error + Send + Sync + 'static>> {
        self.asked.store(true, Ordering::Relaxed);
        match currency {
            "EUR" => Ok(1.0),
            _ => self.rates.get(currency).copied().ok_or_else(|| {
                self.missing.store(true, Ordering::Relaxed);
                format!("no rate for {currency}").into()
            }),
        }
    }
}

fn day_and_month(date: &str) -> String {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut parts = date.split('-').skip(1).map(|p| p.parse::<usize>().ok());
    match (parts.next().flatten(), parts.next().flatten()) {
        (Some(month @ 1..=12), Some(day)) => format!("{day} {}", MONTHS[month - 1]),
        _ => date.to_string(),
    }
}

fn as_written(query: &str) -> String {
    let chars: Vec<char> = query.chars().collect();
    let neighbour = |from: usize, step: isize| {
        let mut at = from as isize + step;
        while at >= 0 && (at as usize) < chars.len() && chars[at as usize] == ' ' {
            at += step;
        }
        usize::try_from(at).ok().and_then(|at| chars.get(at).copied())
    };
    let numberish = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit() || "().".contains(c));
    let mut written = String::new();
    for (at, &c) in chars.iter().enumerate() {
        let operator = match c {
            '*' => Some('×'),
            '/' if numberish(neighbour(at, -1)) && numberish(neighbour(at, 1)) => Some('÷'),
            _ => None,
        };
        match operator {
            Some(sign) => {
                written.truncate(written.trim_end().len());
                written.push_str(&format!(" {sign} "));
            }
            None if c == ' ' && written.ends_with(' ') => {}
            None => written.push(c),
        }
    }
    written.split_whitespace().collect::<Vec<_>>().join(" ")
}

const CALCULATION_WORDS: &[&str] = &[
    "to", "in", "as", "of", "sqrt", "cbrt", "log", "ln", "exp", "abs", "sin", "cos", "tan", "asin", "acos", "atan",
    "floor", "ceil", "round",
];

const CODES_FEND_READS_AS_UNITS: &[&str] = &["khr", "mwk", "php"];

fn with_currency_codes(query: &str) -> String {
    let mut out = String::with_capacity(query.len());
    let mut word = String::new();
    let flush = |word: &mut String, out: &mut String| {
        if CODES_FEND_READS_AS_UNITS.contains(&word.to_ascii_lowercase().as_str()) {
            out.push_str(&word.to_ascii_uppercase());
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in query.chars() {
        if c.is_ascii_alphabetic() {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    out
}

fn amount_first(query: &str) -> String {
    let trimmed = query.trim_start();
    let Some((code, rest)) = trimmed.split_once(char::is_whitespace) else { return query.to_string() };
    let rest = rest.trim_start();
    let amount_ends = rest.find(|c: char| !(c.is_ascii_digit() || ".,".contains(c))).unwrap_or(rest.len());
    let (amount, after) = rest.split_at(amount_ends);
    let is_code = (3..=5).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphabetic());
    if amount.is_empty() || !is_code || !is_currency(code) {
        return query.to_string();
    }
    format!("{amount} {code}{after}")
}

struct Amount {
    amount: f64,
    currency: String,
}

impl Amount {
    fn new(amount: f64, currency: &str) -> Self {
        Self { amount, currency: currency.into() }
    }

    fn quantity(self) -> Quantity {
        match crypto_named(&self.currency) {
            Some(name) => Quantity::measure(&format!("{} {}", rounded(self.amount, 8), self.currency), name),
            None => Quantity::Money { amount: self.amount, currency: self.currency },
        }
    }
}

struct Unit {
    called: &'static [&'static str],
    fend: &'static str,
    symbol: &'static str,
    name: &'static str,
    usually_into: &'static str,
}

const fn unit(
    called: &'static [&'static str],
    fend: &'static str,
    symbol: &'static str,
    name: &'static str,
    usually_into: &'static str,
) -> Unit {
    Unit { called, fend, symbol, name, usually_into }
}

const UNITS: &[Unit] = &[
    unit(&["mm", "millimeter", "millimeters", "millimetre", "millimetres"], "mm", "mm", "Millimeters", "in"),
    unit(&["cm", "centimeter", "centimeters", "centimetre", "centimetres"], "cm", "cm", "Centimeters", "in"),
    unit(&["m", "meter", "meters", "metre", "metres"], "m", "m", "Meters", "ft"),
    unit(&["km", "kilometer", "kilometers", "kilometre", "kilometres"], "km", "km", "Kilometers", "mi"),
    unit(&["in", "inch", "inches", "\""], "inches", "in", "Inches", "cm"),
    unit(&["ft", "foot", "feet", "'"], "ft", "ft", "Feet", "m"),
    unit(&["yd", "yds", "yard", "yards"], "yd", "yd", "Yards", "m"),
    unit(&["mi", "mile", "miles"], "mi", "mi", "Miles", "km"),
    unit(&["g", "gram", "grams", "gramme", "grammes"], "g", "g", "Grams", "oz"),
    unit(&["kg", "kgs", "kilo", "kilos", "kilogram", "kilograms"], "kg", "kg", "Kilograms", "lb"),
    unit(&["oz", "ounce", "ounces"], "oz", "oz", "Ounces", "g"),
    unit(&["lb", "lbs", "pound", "pounds"], "lb", "lb", "Pounds", "kg"),
    unit(&["stone", "stones"], "stone", "st", "Stones", "kg"),
    unit(&["ml", "milliliter", "milliliters", "millilitre", "millilitres"], "mL", "mL", "Milliliters", "fl oz"),
    unit(&["l", "liter", "liters", "litre", "litres"], "L", "L", "Liters", "gal"),
    unit(&["gal", "gallon", "gallons"], "gal", "gal", "Gallons", "L"),
    unit(&["fl oz", "floz", "fluid ounce", "fluid ounces"], "floz", "fl oz", "Fluid Ounces", "mL"),
    unit(&["cup", "cups"], "cup", "cup", "Cups", "mL"),
    unit(&["tbsp", "tablespoon", "tablespoons"], "tbsp", "tbsp", "Tablespoons", "mL"),
    unit(&["tsp", "teaspoon", "teaspoons"], "tsp", "tsp", "Teaspoons", "mL"),
    unit(&["c", "°c", "celsius", "degc", "degrees celsius"], "°C", "°C", "Celsius", "°F"),
    unit(&["f", "°f", "fahrenheit", "degf", "degrees fahrenheit"], "°F", "°F", "Fahrenheit", "°C"),
    unit(&["kelvin", "kelvins"], "K", "K", "Kelvin", "°C"),
    unit(&["km/h", "kmh", "kph", "kmph", "kilometers per hour"], "km/h", "km/h", "Kilometers per Hour", "mph"),
    unit(&["mph", "miles per hour"], "mph", "mph", "Miles per Hour", "km/h"),
    unit(
        &["m2", "m²", "m^2", "sqm", "square meter", "square meters", "square metre", "square metres"],
        "m^2",
        "m²",
        "Square Meters",
        "ft²",
    ),
    unit(&["ft2", "ft²", "ft^2", "sqft", "sq ft", "square foot", "square feet"], "ft^2", "ft²", "Square Feet", "m²"),
    unit(&["ha", "hectare", "hectares"], "hectare", "ha", "Hectares", "ac"),
    unit(&["ac", "acre", "acres"], "acre", "ac", "Acres", "ha"),
];

fn unit_called(name: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|unit| unit.called.contains(&name))
}

fn unit_written(symbol: &str) -> Option<&'static Unit> {
    UNITS.iter().find(|unit| unit.symbol == symbol)
}

struct Measurement {
    amount: String,
    from: &'static Unit,
    into: &'static Unit,
}

impl Measurement {
    fn expression(&self) -> String {
        format!("{} {} to {}", self.amount, self.from.fend, self.into.fend)
    }

    fn answered(&self, exact: &str) -> Option<Conversion> {
        let value: f64 = exact.split_whitespace().next()?.parse().ok()?;
        let asked = format!("{} {}", self.amount, self.from.symbol);
        let answer = format!("{} {}", rounded(value, 6), self.into.symbol);
        Some(Conversion {
            asked: Some(Quantity::measure(&asked, self.from.name)),
            answer: Quantity::measure(&answer, self.into.name),
        })
    }
}

fn measurement(query: &str) -> Option<Measurement> {
    let lower = query.trim().to_lowercase();
    let (asked, into) = match lower.split_once(" to ").or_else(|| lower.rsplit_once(" in ")) {
        Some((asked, into)) => (asked.trim(), Some(into.trim())),
        None => (lower.as_str(), None),
    };
    let number_ends = asked.find(|c: char| !(c.is_ascii_digit() || ".,-".contains(c)))?;
    let amount = asked[..number_ends].replace(',', "");
    amount.parse::<f64>().ok()?;
    let from = unit_called(asked[number_ends..].trim())?;
    let into = match into {
        Some(name) => unit_called(name)?,
        None => unit_written(from.usually_into)?,
    };
    Some(Measurement { amount, from, into })
}

fn rounded(value: f64, places: usize) -> String {
    let written = format!("{value:.places$}");
    let written = written.trim_end_matches('0').trim_end_matches('.');
    if written == "-0" { "0".into() } else { written.into() }
}

fn in_local_currency(query: &str, local: &str) -> Option<String> {
    let Amount { amount, currency } = amount_in(query)?;
    let into = match () {
        _ if !currency.eq_ignore_ascii_case(local) => local,
        _ if currency != "USD" => "USD",
        _ => "EUR",
    };
    Some(format!("{amount} {currency} to {into}"))
}

fn asked_amount(query: &str) -> Option<Amount> {
    let lower = query.to_ascii_lowercase();
    let asked = [" to ", " in "].iter().filter_map(|word| lower.find(word)).min().map_or(query, |at| &query[..at]);
    amount_in(asked)
}

fn amount_in(text: &str) -> Option<Amount> {
    let text = text.trim();
    let code_at = text.find(|c: char| c.is_ascii_alphabetic())?;
    let (amount, code) = (text[..code_at].trim().replace(',', ""), text[code_at..].trim());
    let is_code = (3..=5).contains(&code.len()) && code.chars().all(|c| c.is_ascii_alphabetic());
    let amount = amount.parse::<f64>().ok().filter(|_| is_code && is_currency(code))?;
    Some(Amount::new(amount, &code.to_ascii_uppercase()))
}

const CRYPTO: &[(&str, &str)] = &[
    ("AAVE", "Aave"),
    ("ADA", "Cardano"),
    ("ALGO", "Algorand"),
    ("APT", "Aptos"),
    ("ARB", "Arbitrum"),
    ("ATOM", "Cosmos"),
    ("AVAX", "Avalanche"),
    ("AXS", "Axie Infinity"),
    ("BCH", "Bitcoin Cash"),
    ("BTC", "Bitcoin"),
    ("CHZ", "Chiliz"),
    ("CRV", "Curve"),
    ("DOT", "Polkadot"),
    ("ENA", "Ethena"),
    ("ETC", "Ethereum Classic"),
    ("ETH", "Ethereum"),
    ("FIL", "Filecoin"),
    ("HBAR", "Hedera"),
    ("ICP", "Internet Computer"),
    ("LINK", "Chainlink"),
    ("LTC", "Litecoin"),
    ("MANA", "Decentraland"),
    ("NEAR", "NEAR Protocol"),
    ("ONDO", "Ondo"),
    ("POL", "Polygon"),
    ("SNX", "Synthetix"),
    ("SOL", "Solana"),
    ("SUI", "Sui"),
    ("UNI", "Uniswap"),
    ("USDC", "USD Coin"),
    ("USDT", "Tether"),
    ("XLM", "Stellar"),
    ("XRP", "XRP"),
    ("XTZ", "Tezos"),
    ("ZEC", "Zcash"),
];

const CRYPTO_FEND_READS_AS_UNITS: &[&str] = &["ada", "chz", "link", "sol"];

fn crypto_named(code: &str) -> Option<&'static str> {
    CRYPTO.iter().find(|(known, _)| *known == code).map(|(_, name)| *name)
}

fn is_currency(code: &str) -> bool {
    if crypto_named(code).is_some()
        || (crypto_named(&code.to_ascii_uppercase()).is_some()
            && !CRYPTO_FEND_READS_AS_UNITS.contains(&code.to_ascii_lowercase().as_str()))
    {
        return true;
    }
    let mut context = fend_core::Context::new();
    let asked = Arc::new(AtomicBool::new(false));
    context.set_exchange_rate_handler_v2(ExchangeRates {
        rates: BTreeMap::new(),
        asked: asked.clone(),
        missing: Arc::default(),
    });
    let _ = fend_core::evaluate(&format!("1 {code}"), &mut context);
    asked.load(Ordering::Relaxed)
}

fn looks_like_an_expression(query: &str) -> bool {
    let has_number = query.chars().any(|c| c.is_ascii_digit());
    let has_operator = query.chars().any(|c| "+-*/^%()!".contains(c));
    let has_calculation_word =
        query.split_whitespace().any(|word| CALCULATION_WORDS.contains(&word.to_lowercase().as_str()));
    has_number && (has_operator || has_calculation_word) && !looks_like_a_date(query)
}

fn looks_like_a_date(query: &str) -> bool {
    let parts: Vec<&str> = query.trim().split('-').collect();
    let only_digits = parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    only_digits && (parts.len() > 2 || parts[1..].iter().any(|p| p.len() > 1 && p.starts_with('0')))
}

fn as_people_mean_it(query: &str) -> String {
    let words: Vec<String> = query
        .split_whitespace()
        .map(|word| {
            let unit_at = word.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(word.len());
            let (number, unit) = word.split_at(unit_at);
            match (number, as_people_mean_unit(unit)) {
                ("", Some(unit)) => unit.to_string(),
                (number, Some(unit)) => format!("{number} {unit}"),
                (_, None) => word.to_string(),
            }
        })
        .collect();
    words.join(" ")
}

fn as_people_mean_unit(unit: &str) -> Option<&'static str> {
    Some(match unit {
        "kb" => "KB",
        "mb" => "MB",
        "gb" => "GB",
        "tb" => "TB",
        "pb" => "PB",
        "f" | "F" => "°F",
        "c" | "C" => "°C",
        _ => return None,
    })
}

struct GiveUpAt(Instant);

impl fend_core::Interrupt for GiveUpAt {
    fn should_interrupt(&self) -> bool {
        Instant::now() >= self.0
    }
}
