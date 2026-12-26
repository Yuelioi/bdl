//! Download permits and the single post-processing permit have independent
//! lifetimes. A continuing multi-part task gets priority on its next transfer.
use crate::state::AppState;
use bdl_core::fetcher::FetchCancelToken;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::sync::{Notify, Semaphore, SemaphorePermit};

const CONCURRENT_POST_PROCESSING: usize = 1;

pub(crate) struct QueueSlots<'a> {
    state: &'a AppState,
    download_limit: AtomicUsize,
    downloading: AtomicUsize,
    continuing: AtomicUsize,
    download_available: Notify,
    post_processing: Semaphore,
}

impl<'a> QueueSlots<'a> {
    pub(crate) fn new(state: &'a AppState) -> Self {
        Self {
            state,
            download_limit: AtomicUsize::new(0),
            downloading: AtomicUsize::new(0),
            continuing: AtomicUsize::new(0),
            download_available: Notify::new(),
            post_processing: Semaphore::new(CONCURRENT_POST_PROCESSING),
        }
    }

    pub(crate) fn try_start(&self) -> Option<TaskSlots<'_>> {
        self.try_download().map(|download| TaskSlots {
            slots: self,
            download: Some(download),
        })
    }

    pub(crate) fn set_download_limit(&self, limit: usize) {
        if self.download_limit.swap(limit, Ordering::Relaxed) < limit {
            self.download_available.notify_waiters();
        }
    }

    fn try_download(&self) -> Option<DownloadSlot<'_>> {
        let limit = self.download_limit.load(Ordering::Relaxed);
        self.downloading
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |active| {
                (active < limit).then_some(active + 1)
            })
            .ok()
            .map(|_| DownloadSlot(self))
    }

    pub(crate) fn can_start_new_download(&self) -> bool {
        // Give later parts of an existing attempt the next available download slot.
        self.continuing.load(Ordering::Relaxed) == 0
            && self.downloading.load(Ordering::Relaxed)
                < self.download_limit.load(Ordering::Relaxed)
    }
}

struct DownloadSlot<'a>(&'a QueueSlots<'a>);

impl Drop for DownloadSlot<'_> {
    fn drop(&mut self) {
        self.0.downloading.fetch_sub(1, Ordering::Relaxed);
        self.0.download_available.notify_one();
        self.0.state.notify_queue_changed();
    }
}

// A dropped wait future releases its priority just like a cancelled one.
struct ContinuationWait<'a>(&'a QueueSlots<'a>);

impl Drop for ContinuationWait<'_> {
    fn drop(&mut self) {
        self.0.continuing.fetch_sub(1, Ordering::Relaxed);
        self.0.state.notify_queue_changed();
    }
}

pub(crate) struct TaskSlots<'a> {
    slots: &'a QueueSlots<'a>,
    download: Option<DownloadSlot<'a>>,
}

impl<'a> TaskSlots<'a> {
    pub(crate) async fn continue_download(&mut self, cancel: &FetchCancelToken) -> bool {
        if self.download.is_some() {
            return true;
        }
        self.slots.continuing.fetch_add(1, Ordering::Relaxed);
        let _waiting = ContinuationWait(self.slots);
        self.download = tokio::select! {
            biased;
            () = cancel.cancelled() => None,
            slot = async {
                loop {
                    let available = self.slots.download_available.notified();
                    if let Some(slot) = self.slots.try_download() {
                        break slot;
                    }
                    available.await;
                }
            } => Some(slot),
        };
        self.download.is_some()
    }

    pub(crate) fn try_post_process(&mut self) -> Option<SemaphorePermit<'a>> {
        self.download.take();
        self.slots.post_processing.try_acquire().ok()
    }

    pub(crate) async fn wait_for_post_process(
        &self,
        cancel: &FetchCancelToken,
    ) -> Option<SemaphorePermit<'a>> {
        tokio::select! {
            biased;
            () = cancel.cancelled() => None,
            permit = self.slots.post_processing.acquire() => permit.ok(),
        }
    }
}
