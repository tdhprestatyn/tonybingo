use crate::config::{GpioCfg, PayoutCfg};
use std::sync::mpsc::{Receiver, Sender};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button {
    Accept,
    Reject,
    Coin,
}

/// Raspberry Pi GPIO buttons, sampled on a background thread so short coin pulses aren't missed.
pub struct GpioInput {
    rx: Receiver<Button>,
}

impl GpioInput {
    /// Returns None when disabled or when not running on a Raspberry Pi.
    pub fn start(cfg: &GpioCfg) -> Option<Self> {
        if !cfg.enabled {
            return None;
        }
        #[cfg(target_os = "linux")]
        match imp::start(cfg) {
            Ok(rx) => {
                println!("GPIO inputs active: accept={} reject={} coin={}", cfg.accept, cfg.reject, cfg.coin);
                Some(GpioInput { rx })
            }
            Err(e) => {
                eprintln!("GPIO inputs unavailable ({e}); using keyboard only");
                None
            }
        }
        #[cfg(not(target_os = "linux"))]
        None
    }

    pub fn poll(&self) -> impl Iterator<Item = Button> + '_ {
        self.rx.try_iter()
    }
}

/// Drives the payout hopper one coin at a time, waiting for the hopper's coin-out confirmation.
pub struct PayoutOutput {
    tx: Sender<PayoutCmd>,
    done: Receiver<PayoutEvent>,
}

pub enum PayoutCmd {
    Pay(u32),
    /// Clear a fault so further Pay commands are accepted.
    Retry,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PayoutEvent {
    Paid,
    /// No confirmation before the timeout; remaining coins in the batch were not attempted.
    Fault,
}

impl PayoutOutput {
    /// Returns None when disabled or when not running on a Raspberry Pi.
    pub fn start(cfg: &PayoutCfg) -> Option<Self> {
        if !cfg.enabled {
            return None;
        }
        #[cfg(target_os = "linux")]
        match imp::start_payout(cfg) {
            Ok((tx, done)) => {
                println!("GPIO payout active: pulse pin {}, confirm pin {}", cfg.pin, cfg.confirm_pin);
                Some(PayoutOutput { tx, done })
            }
            Err(e) => {
                eprintln!("GPIO payout unavailable ({e}); winnings will stay pending");
                None
            }
        }
        #[cfg(not(target_os = "linux"))]
        None
    }

    pub fn pay(&self, coins: u32) {
        let _ = self.tx.send(PayoutCmd::Pay(coins));
    }

    pub fn retry(&self) {
        let _ = self.tx.send(PayoutCmd::Retry);
    }

    pub fn events(&self) -> impl Iterator<Item = PayoutEvent> + '_ {
        self.done.try_iter()
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{Button, PayoutCmd, PayoutEvent};
    use crate::config::{GpioCfg, PayoutCfg};
    use rppal::gpio::Gpio;
    use std::sync::mpsc::{channel, Receiver, Sender};
    use std::thread;
    use std::time::{Duration, Instant};

    pub fn start(cfg: &GpioCfg) -> Result<Receiver<Button>, rppal::gpio::Error> {
        let gpio = Gpio::new()?;
        // The external 10k pull-up / RC debounce circuit means no internal pull resistors are needed.
        let pins = [
            (Button::Accept, gpio.get(cfg.accept)?.into_input()),
            (Button::Reject, gpio.get(cfg.reject)?.into_input()),
            (Button::Coin, gpio.get(cfg.coin)?.into_input()),
        ];
        let active_low = cfg.active_low;
        let debounce = cfg.debounce_ms.max(1);
        let (tx, rx) = channel();

        thread::spawn(move || {
            let is_pressed = |p: &rppal::gpio::InputPin| if active_low { p.is_low() } else { p.is_high() };
            // Start from the current level so a stuck/held button doesn't fire at boot.
            let mut stable: Vec<bool> = pins.iter().map(|(_, p)| is_pressed(p)).collect();
            let mut changing = vec![0u32; pins.len()];
            loop {
                for (i, (button, pin)) in pins.iter().enumerate() {
                    let now = is_pressed(pin);
                    if now == stable[i] {
                        changing[i] = 0;
                        continue;
                    }
                    changing[i] += 1;
                    if changing[i] >= debounce {
                        stable[i] = now;
                        changing[i] = 0;
                        if now && tx.send(*button).is_err() {
                            return;
                        }
                    }
                }
                thread::sleep(Duration::from_millis(1));
            }
        });
        Ok(rx)
    }

    pub fn start_payout(cfg: &PayoutCfg) -> Result<(Sender<PayoutCmd>, Receiver<PayoutEvent>), rppal::gpio::Error> {
        let gpio = Gpio::new()?;
        let mut out = gpio.get(cfg.pin)?.into_output();
        let confirm = gpio.get(cfg.confirm_pin)?.into_input();
        let active_high = cfg.active_high;
        let confirm_active_low = cfg.confirm_active_low;
        let set = move |pin: &mut rppal::gpio::OutputPin, on: bool| {
            if on == active_high { pin.set_high() } else { pin.set_low() }
        };
        set(&mut out, false);
        let high = Duration::from_millis(cfg.pulse_high_ms);
        let gap = Duration::from_millis(cfg.pulse_low_ms);
        let timeout = Duration::from_millis(cfg.confirm_timeout_ms);
        let debounce = cfg.confirm_debounce_ms.max(1);
        let (tx, rx) = channel::<PayoutCmd>();
        let (done_tx, done_rx) = channel();

        thread::spawn(move || {
            let dropped = |p: &rppal::gpio::InputPin| if confirm_active_low { p.is_low() } else { p.is_high() };
            let mut faulted = false;
            for cmd in rx {
                let coins = match cmd {
                    PayoutCmd::Retry => {
                        faulted = false;
                        continue;
                    }
                    PayoutCmd::Pay(_) if faulted => continue,
                    PayoutCmd::Pay(n) => n,
                };
                for _ in 0..coins {
                    let mut stable = dropped(&confirm);
                    let mut changing = 0;
                    let mut confirmed = false;
                    let start = Instant::now();
                    set(&mut out, true);
                    // Watch for the coin-out signal from the start of the pulse.
                    while start.elapsed() < timeout {
                        if start.elapsed() >= high {
                            set(&mut out, false);
                        }
                        let now = dropped(&confirm);
                        if now == stable {
                            changing = 0;
                        } else {
                            changing += 1;
                            if changing >= debounce {
                                stable = now;
                                changing = 0;
                                if now {
                                    confirmed = true;
                                    break;
                                }
                            }
                        }
                        thread::sleep(Duration::from_millis(1));
                    }
                    if let Some(rest) = high.checked_sub(start.elapsed()) {
                        thread::sleep(rest);
                    }
                    set(&mut out, false);

                    let event = if confirmed { PayoutEvent::Paid } else { PayoutEvent::Fault };
                    if done_tx.send(event).is_err() {
                        return;
                    }
                    if !confirmed {
                        faulted = true;
                        break;
                    }
                    thread::sleep(gap);
                }
            }
        });
        Ok((tx, done_rx))
    }
}
