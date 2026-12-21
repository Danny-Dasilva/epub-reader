//! System media transport controls for the native Windows reader window.
use super::{cover_thumbnail, rate_preset, track_id, Action, Command, Playback, View};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use reader_library::Library;
use std::{
    cell::Cell,
    marker::PhantomData,
    rc::Rc,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use windows::{
    core::{factory, Result, HSTRING},
    Foundation::{TimeSpan, TypedEventHandler},
    Media::{
        MediaPlaybackStatus, MediaPlaybackType, PlaybackPositionChangeRequestedEventArgs,
        PlaybackRateChangeRequestedEventArgs, SystemMediaTransportControls,
        SystemMediaTransportControlsButton as Button,
        SystemMediaTransportControlsButtonPressedEventArgs,
        SystemMediaTransportControlsTimelineProperties,
    },
    Storage::Streams::{IRandomAccessStream, RandomAccessStreamReference},
    Win32::{
        Foundation::{HWND, RPC_E_CHANGED_MODE},
        System::WinRT::{
            CreateRandomAccessStreamOverStream, ISystemMediaTransportControlsInterop, RoInitialize,
            RoUninitialize, BSOS_DEFAULT, RO_INIT_MULTITHREADED, RO_INIT_SINGLETHREADED,
        },
        UI::Shell::SHCreateMemStream,
    },
};

pub fn window_id(window: &gpui_kit::Window) -> Option<isize> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

// Held on the GPUI thread and dropped after the Windows objects.
struct Runtime(PhantomData<Rc<()>>);

impl Runtime {
    fn enter() -> Result<Self> {
        // Match the apartment if another Windows component already initialized it.
        unsafe {
            match RoInitialize(RO_INIT_SINGLETHREADED) {
                Err(error) if error.code() == RPC_E_CHANGED_MODE => {
                    RoInitialize(RO_INIT_MULTITHREADED)?
                }
                result => result?,
            }
        }
        Ok(Self(PhantomData))
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        unsafe { RoUninitialize() };
    }
}

pub struct Session {
    controls: SystemMediaTransportControls,
    view: Arc<Mutex<View>>,
    artwork: Option<RandomAccessStreamReference>,
    last_position: Cell<Instant>,
    button_token: Option<i64>,
    position_token: Option<i64>,
    rate_token: Option<i64>,
    _runtime: Runtime,
}

impl Session {
    pub fn new(
        window: isize,
        view: View,
        cover: Option<(Arc<Library>, String)>,
    ) -> Result<(Self, flume::Receiver<Command>)> {
        let runtime = Runtime::enter()?;
        let interop =
            factory::<SystemMediaTransportControls, ISystemMediaTransportControlsInterop>()?;
        // GPUI supplied the live top-level HWND for this reader.
        let controls = unsafe { interop.GetForWindow(HWND(window as *mut _))? };
        let artwork = cover.and_then(|(library, id)| {
            let thumbnail = cover_thumbnail(&library, &id, &view.book)?;
            // WinRT can read the bounded, copied JPEG independently of the library file.
            let stream = unsafe { SHCreateMemStream(Some(&thumbnail)) }?;
            let stream: IRandomAccessStream =
                unsafe { CreateRandomAccessStreamOverStream(&stream, BSOS_DEFAULT) }.ok()?;
            RandomAccessStreamReference::CreateFromStream(&stream).ok()
        });
        let (commands, receiver) = flume::bounded(16);
        let mut session = Self {
            controls,
            view: Arc::new(Mutex::new(view.clone())),
            artwork,
            last_position: Cell::new(Instant::now()),
            button_token: None,
            position_token: None,
            rate_token: None,
            _runtime: runtime,
        };

        let buttons = session.handler(
            &commands,
            |view, args: &SystemMediaTransportControlsButtonPressedEventArgs| {
                Ok(match args.Button()? {
                    Button::Play => Some(Action::Play),
                    Button::Pause => Some(Action::Pause),
                    Button::Stop => Some(Action::Stop),
                    Button::Next if view.next => Some(Action::Adjacent(true)),
                    Button::Previous if view.previous => Some(Action::Adjacent(false)),
                    Button::FastForward => Some(Action::Seek(15_000_000)),
                    Button::Rewind => Some(Action::Seek(-15_000_000)),
                    _ => None,
                })
            },
        );
        session.button_token = Some(session.controls.ButtonPressed(&buttons)?);
        let position = session.handler(
            &commands,
            |view, args: &PlaybackPositionChangeRequestedEventArgs| {
                let ticks = args.RequestedPlaybackPosition()?.Duration;
                Ok((ticks >= 0)
                    .then(|| Action::SetPosition(track_id(&view.book, view.chapter), ticks / 10)))
            },
        );
        session.position_token = Some(
            session
                .controls
                .PlaybackPositionChangeRequested(&position)?,
        );
        let rate = session.handler(
            &commands,
            |_, args: &PlaybackRateChangeRequestedEventArgs| {
                Ok(rate_preset(args.RequestedPlaybackRate()?).map(Action::SetRate))
            },
        );
        session.rate_token = Some(session.controls.PlaybackRateChangeRequested(&rate)?);
        session.controls.SetIsPlayEnabled(true)?;
        session.controls.SetIsPauseEnabled(true)?;
        session.controls.SetIsStopEnabled(true)?;
        session.controls.SetIsFastForwardEnabled(true)?;
        session.controls.SetIsRewindEnabled(true)?;
        session.update(None, &view, true)?;
        session.controls.SetIsEnabled(true)?;
        Ok((session, receiver))
    }

    fn handler<T: windows::core::RuntimeType + 'static>(
        &self,
        commands: &flume::Sender<Command>,
        action: impl Fn(&View, &T) -> Result<Option<Action>> + Send + 'static,
    ) -> TypedEventHandler<SystemMediaTransportControls, T> {
        let commands = commands.clone();
        let view = self.view.clone();
        TypedEventHandler::<SystemMediaTransportControls, T>::new(move |_, args| {
            if let Some(args) = args.as_ref() {
                let view = view
                    .lock()
                    .unwrap_or_else(|error| error.into_inner())
                    .clone();
                if let Some(action) = action(&view, args)? {
                    let _ = commands.try_send(Command {
                        book: view.book,
                        action,
                        applied: None,
                    });
                }
            }
            Ok(())
        })
    }

    pub fn publish(&self, next: View, explicit_seek: bool) {
        let previous = {
            let mut view = self.view.lock().unwrap_or_else(|error| error.into_inner());
            std::mem::replace(&mut *view, next.clone())
        };
        let discontinuity = explicit_seek
            || next.position_us < previous.position_us
            || next.position_us.saturating_sub(previous.position_us) > super::SENTENCE_US;
        if let Err(error) = self.update(Some(&previous), &next, discontinuity) {
            eprintln!("Could not update Windows media controls: {error}");
        }
    }

    fn update(&self, previous: Option<&View>, view: &View, seeked: bool) -> Result<()> {
        let track_changed = previous.is_none_or(|old| !old.same_track(view));
        let status_changed =
            previous.is_none_or(|old| old.playback != view.playback || old.speed != view.speed);
        if track_changed {
            let updater = self.controls.DisplayUpdater()?;
            updater.ClearAll()?;
            updater.SetType(MediaPlaybackType::Music)?;
            let music = updater.MusicProperties()?;
            music.SetTitle(&HSTRING::from(view.title()))?;
            music.SetArtist(&HSTRING::from(view.book.author.as_str()))?;
            music.SetAlbumTitle(&HSTRING::from(view.book.title.as_str()))?;
            if let Some(artwork) = &self.artwork {
                let _ = updater.SetThumbnail(artwork);
            }
            updater.Update()?;
        }
        if status_changed {
            self.controls.SetPlaybackStatus(match view.playback {
                Playback::Playing => MediaPlaybackStatus::Playing,
                Playback::Paused => MediaPlaybackStatus::Paused,
                Playback::Stopped => MediaPlaybackStatus::Stopped,
            })?;
            self.controls
                .SetPlaybackRate(f64::from(view.speed) / 100.0)?;
        }
        if previous.is_none_or(|old| old.previous != view.previous) {
            self.controls.SetIsPreviousEnabled(view.previous)?;
        }
        if previous.is_none_or(|old| old.next != view.next) {
            self.controls.SetIsNextEnabled(view.next)?;
        }
        let position_due = previous.is_some_and(|old| old.position_us != view.position_us)
            && self.last_position.get().elapsed() >= Duration::from_secs(5);
        if seeked
            || track_changed
            || status_changed
            || position_due
            || previous.is_some_and(|old| old.length_us != view.length_us)
        {
            let timeline = SystemMediaTransportControlsTimelineProperties::new()?;
            let end = time_span(view.length_us);
            timeline.SetStartTime(time_span(0))?;
            timeline.SetMinSeekTime(time_span(0))?;
            timeline.SetEndTime(end)?;
            timeline.SetMaxSeekTime(end)?;
            timeline.SetPosition(time_span(view.position_us.clamp(0, view.length_us)))?;
            self.controls.UpdateTimelineProperties(&timeline)?;
            self.last_position.set(Instant::now());
        }
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.controls.SetIsEnabled(false);
        if let Some(token) = self.button_token {
            let _ = self.controls.RemoveButtonPressed(token);
        }
        if let Some(token) = self.position_token {
            let _ = self.controls.RemovePlaybackPositionChangeRequested(token);
        }
        if let Some(token) = self.rate_token {
            let _ = self.controls.RemovePlaybackRateChangeRequested(token);
        }
        if let Ok(updater) = self.controls.DisplayUpdater() {
            let _ = updater.ClearAll();
            let _ = updater.Update();
        }
    }
}

fn time_span(microseconds: i64) -> TimeSpan {
    TimeSpan {
        Duration: microseconds.saturating_mul(10),
    }
}
