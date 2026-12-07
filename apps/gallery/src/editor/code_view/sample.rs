//! The Rust file the Code view page shows: a small job queue with retries, written to look like
//! what a person opens in an editor (doc comments, strings, generics, a test), not to be built.

/// A file of about 170 lines, `queue.rs`.
pub const SAMPLE: &str = r#"//! A queue of jobs that retries the ones that fail.
//!
//! Jobs are taken in the order they were pushed. A job that fails is put back
//! after a delay that grows with each attempt, until it has no attempts left.

use std::collections::VecDeque;
use std::fmt;
use std::time::{Duration, Instant};

/// How many times a job is tried before it is given up on.
pub const MAX_ATTEMPTS: u32 = 5;
/// The delay after the first failure; each one after it doubles.
const BASE_DELAY: Duration = Duration::from_millis(250);
/// The longest a job waits to be tried again.
const MAX_DELAY: Duration = Duration::from_secs(30);

/// What a job's run came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// It worked: the job is done.
    Done,
    /// It did not, and may be tried again.
    Retry(String),
    /// It did not, and never will: the job is dropped.
    Fatal(String),
}

/// One unit of work and how often it has been tried.
pub struct Job<T> {
    pub id: u64,
    pub payload: T,
    attempts: u32,
    ready_at: Instant,
}

impl<T> Job<T> {
    pub fn new(id: u64, payload: T) -> Self {
        Self { id, payload, attempts: 0, ready_at: Instant::now() }
    }

    /// How many times it has been tried.
    pub fn attempts(&self) -> u32 {
        self.attempts
    }

    /// Whether it is time to try it.
    pub fn ready(&self, now: Instant) -> bool {
        now >= self.ready_at
    }
}

impl<T> fmt::Debug for Job<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "job {} (attempt {})", self.id, self.attempts + 1)
    }
}

/// The delay before attempt `attempt` (1-based) is made again.
///
/// ```
/// # use queue::backoff;
/// assert_eq!(backoff(1).as_millis(), 250);
/// assert_eq!(backoff(3).as_millis(), 1000);
/// ```
pub fn backoff(attempt: u32) -> Duration {
    let doublings = attempt.saturating_sub(1).min(16);
    BASE_DELAY.saturating_mul(1 << doublings).min(MAX_DELAY)
}

/// Jobs waiting to run, and the ones given up on.
pub struct Queue<T> {
    waiting: VecDeque<Job<T>>,
    failed: Vec<(Job<T>, String)>,
    next_id: u64,
}

impl<T> Default for Queue<T> {
    fn default() -> Self {
        Self { waiting: VecDeque::new(), failed: Vec::new(), next_id: 1 }
    }
}

impl<T> Queue<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a job at the back and says what to call it.
    pub fn push(&mut self, payload: T) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.waiting.push_back(Job::new(id, payload));
        id
    }

    /// How many jobs wait, ready or not.
    pub fn len(&self) -> usize {
        self.waiting.len()
    }

    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    /// The jobs given up on, with the reason each gave.
    pub fn failed(&self) -> &[(Job<T>, String)] {
        &self.failed
    }

    /// Takes the first job that is ready at `now`, if there is one.
    pub fn take(&mut self, now: Instant) -> Option<Job<T>> {
        let at = self.waiting.iter().position(|job| job.ready(now))?;
        self.waiting.remove(at)
    }

    /// Puts a job back after its run came to `outcome`.
    pub fn settle(&mut self, mut job: Job<T>, outcome: Outcome, now: Instant) {
        job.attempts += 1;
        match outcome {
            Outcome::Done => {}
            Outcome::Fatal(why) => self.failed.push((job, why)),
            Outcome::Retry(why) if job.attempts >= MAX_ATTEMPTS => {
                self.failed.push((job, format!("gave up after {MAX_ATTEMPTS} tries: {why}")));
            }
            Outcome::Retry(_) => {
                job.ready_at = now + backoff(job.attempts);
                self.waiting.push_back(job);
            }
        }
    }

    /// Runs every job that is ready, once, with `run`; how many ran.
    pub fn drain(&mut self, now: Instant, mut run: impl FnMut(&Job<T>) -> Outcome) -> usize {
        let mut ran = 0;
        for _ in 0..self.waiting.len() {
            let Some(job) = self.take(now) else { break };
            let outcome = run(&job);
            self.settle(job, outcome, now);
            ran += 1;
        }
        ran
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delays_double_and_stop_at_the_longest() {
        let delays: Vec<u128> = (1..=4).map(|n| backoff(n).as_millis()).collect();
        assert_eq!(delays, [250, 500, 1000, 2000]);
        assert_eq!(backoff(40), MAX_DELAY);
    }

    #[test]
    fn a_failing_job_is_given_up_on_after_five_tries() {
        let mut queue = Queue::new();
        queue.push("flaky");
        let mut now = Instant::now();
        for _ in 0..MAX_ATTEMPTS {
            queue.drain(now, |_| Outcome::Retry("timed out".to_owned()));
            now += MAX_DELAY;
        }
        assert!(queue.is_empty());
        assert_eq!(queue.failed().len(), 1);
    }
}
"#;
