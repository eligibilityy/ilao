use std::{
    sync::{Arc, mpsc},
    thread,
};

use ilao_core::Input;
use ilao_plugin_host::typescript::Deliver;

pub fn queued(post: impl Fn(Input) + Send + 'static) -> Deliver {
    let (sender, inputs) = mpsc::channel();
    thread::spawn(move || {
        for input in inputs {
            post(input);
        }
    });
    Arc::new(move |input| {
        let _ = sender.send(input);
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        sync::{Mutex, mpsc},
        thread,
        time::Duration,
    };

    #[test]
    fn delivering_while_holding_a_lock_the_delivery_needs_does_not_wait_for_it() {
        let lock = Arc::new(Mutex::new(()));
        let (delivered, received) = mpsc::channel();
        let deliver = {
            let lock = lock.clone();
            queued(move |input| {
                let _held = lock.lock().unwrap();
                let _ = delivered.send(input);
            })
        };

        thread::spawn(move || {
            let _held = lock.lock().unwrap();
            deliver(Input::Hotkey);
        });

        assert_eq!(received.recv_timeout(Duration::from_secs(5)), Ok(Input::Hotkey));
    }

    #[test]
    fn inputs_arrive_in_the_order_they_were_delivered() {
        let (delivered, received) = mpsc::channel();
        let deliver = queued(move |input| {
            let _ = delivered.send(input);
        });

        deliver(Input::Hotkey);
        deliver(Input::FocusLost);
        deliver(Input::LaunchedAgain);

        let arrived: Vec<Input> = (0..3).map(|_| received.recv_timeout(Duration::from_secs(5)).unwrap()).collect();
        assert_eq!(arrived, [Input::Hotkey, Input::FocusLost, Input::LaunchedAgain]);
    }
}
