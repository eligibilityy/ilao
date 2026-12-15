use std::{collections::VecDeque, sync::Arc};

use crate::network::{HttpRequest, HttpResponse, Network};

const AT_ONCE: usize = 8;

pub(crate) type Answered = Arc<dyn Fn(u32, Result<HttpResponse, String>) + Send + Sync>;

pub(crate) struct Outbox {
    network: Arc<dyn Network>,
    answered: Answered,
    waiting: VecDeque<(u32, HttpRequest)>,
    sending: usize,
}

impl Outbox {
    pub(crate) fn new(network: Arc<dyn Network>, answered: Answered) -> Self {
        Self { network, answered, waiting: VecDeque::new(), sending: 0 }
    }

    pub(crate) fn send(&mut self, id: u32, request: HttpRequest) {
        self.waiting.push_back((id, request));
        self.send_next();
    }

    pub(crate) fn one_answered(&mut self) {
        self.sending -= 1;
        self.send_next();
    }

    pub(crate) fn forget_waiting(&mut self) {
        self.waiting.clear();
    }

    fn send_next(&mut self) {
        if self.sending == AT_ONCE {
            return;
        }
        let Some((id, request)) = self.waiting.pop_front() else { return };
        self.sending += 1;
        let (network, answered) = (self.network.clone(), self.answered.clone());
        let thread = std::thread::Builder::new().name("web request".into());
        if let Err(e) = thread.spawn(move || answered(id, network.send(&request))) {
            (self.answered)(id, Err(format!("the request couldn't be sent: {e}")));
        }
    }
}
