//! A plugin's life: `step(event)` moves it and says what the host must do.

/// How many times a plugin that fails to start is tried again before it stays errored.
pub const RESTARTS: u8 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Life {
    #[default]
    Stopped,
    /// Booting; `attempt` counts retries after a failed start.
    Starting { attempt: u8 },
    Running,
    /// Failed to start with its retries spent, or overran its time budget. Reload tries again.
    Errored,
    /// Turned off by the user.
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Start,
    /// The VM started.
    Booted,
    /// The VM failed to start.
    Failed,
    /// The retry delay passed.
    Retry,
    Reload,
    Disable,
    Enable,
    /// A running plugin used more time than its budget.
    Overran,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Effect {
    /// Start a VM.
    Boot,
    /// Drop the VM and withdraw what it contributed.
    Shutdown,
    /// Send [`Event::Retry`] after a delay.
    RetryLater,
}

impl Life {
    pub fn step(&mut self, event: Event) -> Vec<Effect> {
        use Effect::*;
        let (next, effects) = match (*self, event) {
            (Life::Disabled, Event::Enable) => (Life::Starting { attempt: 0 }, vec![Boot]),
            (Life::Disabled, _) => return Vec::new(),
            (Life::Running | Life::Starting { .. }, Event::Disable) => (Life::Disabled, vec![Shutdown]),
            (_, Event::Disable) => (Life::Disabled, Vec::new()),
            (Life::Stopped | Life::Errored, Event::Start | Event::Reload) => (Life::Starting { attempt: 0 }, vec![Boot]),
            (Life::Running, Event::Reload) => (Life::Starting { attempt: 0 }, vec![Shutdown, Boot]),
            // No retry: it would only overrun again.
            (Life::Running, Event::Overran) => (Life::Errored, vec![Shutdown]),
            (Life::Starting { .. }, Event::Booted) => (Life::Running, Vec::new()),
            (Life::Starting { attempt }, Event::Failed) if attempt < RESTARTS => {
                (Life::Starting { attempt: attempt + 1 }, vec![RetryLater])
            }
            (Life::Starting { .. }, Event::Failed) => (Life::Errored, Vec::new()),
            (Life::Starting { attempt }, Event::Retry) if attempt > 0 => (Life::Starting { attempt }, vec![Boot]),
            _ => return Vec::new(),
        };
        *self = next;
        effects
    }
}
