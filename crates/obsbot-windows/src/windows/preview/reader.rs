use super::format::preview_error;
use crate::preview::PreviewError;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Media::MediaFoundation::{
    IMFAttributes, IMFMediaEvent, IMFMediaSource, IMFSample, IMFSourceReader,
    IMFSourceReaderCallback, IMFSourceReaderCallback_Impl, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READER_ASYNC_CALLBACK, MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING,
    MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED, MF_SOURCE_READERF_ENDOFSTREAM,
    MF_SOURCE_READERF_ERROR, MFCreateAttributes, MFCreateSourceReaderFromMediaSource,
};
use windows::core::{HRESULT, Ref, implement};

const WAIT_STEP: Duration = Duration::from_millis(100);

pub(crate) struct Sample(pub(crate) IMFSample);

unsafe impl Send for Sample {}

struct ReadResult {
    status: HRESULT,
    flags: u32,
    sample: Option<Sample>,
}

#[derive(Default)]
struct MailboxState {
    pending: bool,
    ready: bool,
    cancelled: bool,
    result: Option<ReadResult>,
}

#[derive(Default)]
struct Mailbox {
    state: Mutex<MailboxState>,
    ready: Condvar,
}

impl Mailbox {
    fn lock(&self) -> MutexGuard<'_, MailboxState> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn begin(&self) -> bool {
        let mut state = self.lock();
        if state.cancelled || state.pending || state.ready {
            return false;
        }
        state.pending = true;
        true
    }

    fn deliver(&self, result: ReadResult) {
        let mut state = self.lock();
        if state.cancelled || !state.pending {
            return;
        }
        state.result = Some(result);
        state.pending = false;
        state.ready = true;
        self.ready.notify_all();
    }

    fn wait(&self, stop: impl Fn() -> bool) -> Option<ReadResult> {
        let mut state = self.lock();
        loop {
            if state.cancelled || stop() {
                return None;
            }
            if state.ready {
                state.ready = false;
                return state.result.take();
            }
            state = self
                .ready
                .wait_timeout(state, WAIT_STEP)
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .0;
        }
    }

    fn cancel(&self) {
        let discarded = {
            let mut state = self.lock();
            state.cancelled = true;
            self.ready.notify_all();
            state.result.take()
        };
        drop(discarded);
    }
}

#[implement(IMFSourceReaderCallback)]
struct ReaderCallback {
    mailbox: Arc<Mailbox>,
}

impl IMFSourceReaderCallback_Impl for ReaderCallback_Impl {
    fn OnReadSample(
        &self,
        status: HRESULT,
        _stream: u32,
        flags: u32,
        _timestamp: i64,
        sample: Ref<'_, IMFSample>,
    ) -> windows::core::Result<()> {
        self.mailbox.deliver(ReadResult {
            status,
            flags,
            sample: sample.cloned().map(Sample),
        });
        Ok(())
    }

    fn OnFlush(&self, _stream: u32) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnEvent(&self, _stream: u32, event: Ref<'_, IMFMediaEvent>) -> windows::core::Result<()> {
        if let Some(event) = event.as_ref() {
            let status = unsafe { event.GetStatus() };
            if let Ok(status) = status
                && status.is_err()
            {
                self.mailbox.deliver(ReadResult {
                    status,
                    flags: 0,
                    sample: None,
                });
            }
        }
        Ok(())
    }
}

pub(crate) struct ReadOutcome {
    pub(crate) sample: Option<Sample>,
    pub(crate) media_type_changed: bool,
}

pub(crate) struct Reader {
    reader: IMFSourceReader,
    mailbox: Arc<Mailbox>,
}

impl Reader {
    pub(crate) fn open(source: &IMFMediaSource) -> Result<Self, PreviewError> {
        let mailbox = Arc::new(Mailbox::default());
        let callback: IMFSourceReaderCallback = ReaderCallback {
            mailbox: Arc::clone(&mailbox),
        }
        .into();
        let mut attributes: Option<IMFAttributes> = None;
        unsafe { MFCreateAttributes(&mut attributes, 2) }.map_err(|error| {
            PreviewError::Unavailable(format!("Media Foundation attributes: {error}"))
        })?;
        let attributes = attributes.ok_or_else(|| {
            PreviewError::Unavailable("Media Foundation returned no attributes".into())
        })?;
        unsafe {
            attributes
                .SetUnknown(&MF_SOURCE_READER_ASYNC_CALLBACK, &callback)
                .map_err(|error| {
                    PreviewError::Unavailable(format!("Media Foundation reader callback: {error}"))
                })?;
            attributes
                .SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)
                .map_err(|error| {
                    PreviewError::Unavailable(format!(
                        "Media Foundation video conversion setting: {error}"
                    ))
                })?;
        }
        let reader = unsafe { MFCreateSourceReaderFromMediaSource(source, &attributes) }.map_err(
            |error| {
                PreviewError::Unavailable(format!(
                    "creating the Media Foundation source reader: {error}"
                ))
            },
        )?;
        Ok(Reader { reader, mailbox })
    }

    pub(crate) fn raw(&self) -> &IMFSourceReader {
        &self.reader
    }

    pub(crate) fn read(
        &self,
        stream: u32,
        cancel: &AtomicBool,
    ) -> Result<Option<ReadOutcome>, PreviewError> {
        if cancel.load(Ordering::SeqCst) {
            return Ok(None);
        }
        if !self.mailbox.begin() {
            return Err(PreviewError::Io("preview mailbox is not ready".into()));
        }
        if let Err(error) = unsafe { self.reader.ReadSample(stream, 0, None, None, None, None) } {
            if cancel.load(Ordering::SeqCst) {
                return Ok(None);
            }
            return Err(preview_error(&error));
        }
        let Some(result) = self.mailbox.wait(|| cancel.load(Ordering::SeqCst)) else {
            return Ok(None);
        };
        if result.status.is_err() {
            return Err(preview_error(&windows::core::Error::from(result.status)));
        }
        if result.flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
            return Err(PreviewError::Io(format!(
                "Preview failed: {}",
                windows::core::Error::from(E_FAIL).message()
            )));
        }
        if result.flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            return Err(PreviewError::Unavailable("the camera stream ended".into()));
        }
        Ok(Some(ReadOutcome {
            sample: result.sample,
            media_type_changed: result.flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32
                != 0,
        }))
    }

    pub(crate) fn close(&mut self) {
        self.mailbox.cancel();
        let _ = unsafe { self.reader.Flush(MF_SOURCE_READER_ALL_STREAMS.0 as u32) };
    }
}
