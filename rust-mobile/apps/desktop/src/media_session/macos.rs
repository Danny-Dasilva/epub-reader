//! Now Playing metadata and remote commands for the macOS reader.
use super::{cover_thumbnail, rate_preset, track_id, Action, Command, Playback, View, SENTENCE_US};
use block2::RcBlock;
use objc2::{rc::Retained, runtime::AnyObject, AnyThread, MainThreadMarker};
use objc2_app_kit::NSImage;
use objc2_foundation::{
    NSArray, NSCopying, NSData, NSMutableDictionary, NSNumber, NSSize, NSString,
};
use objc2_media_player::{
    MPChangePlaybackPositionCommandEvent, MPChangePlaybackRateCommandEvent, MPMediaItemArtwork,
    MPMediaItemPropertyAlbumTitle, MPMediaItemPropertyArtist, MPMediaItemPropertyArtwork,
    MPMediaItemPropertyPlaybackDuration, MPMediaItemPropertyTitle, MPNowPlayingInfoCenter,
    MPNowPlayingInfoPropertyElapsedPlaybackTime, MPNowPlayingInfoPropertyPlaybackRate,
    MPNowPlayingPlaybackState, MPRemoteCommand, MPRemoteCommandCenter, MPRemoteCommandEvent,
    MPRemoteCommandHandlerStatus,
};
use reader_library::Library;
use std::{
    cell::Cell,
    ptr::NonNull,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub struct Session {
    info: Retained<MPNowPlayingInfoCenter>,
    artwork: Option<Retained<MPMediaItemArtwork>>,
    view: Arc<Mutex<View>>,
    last_position: Cell<Instant>,
    commands: Vec<(Retained<MPRemoteCommand>, Retained<AnyObject>)>,
    previous: Retained<MPRemoteCommand>,
    next: Retained<MPRemoteCommand>,
    _main_thread: MainThreadMarker,
}

impl Session {
    pub fn new(
        view: View,
        cover: Option<(Arc<Library>, String)>,
    ) -> Option<(Self, flume::Receiver<Command>)> {
        let main = MainThreadMarker::new()?;
        let center = unsafe { MPRemoteCommandCenter::sharedCommandCenter() };
        let (sender, receiver) = flume::bounded(16);
        let mut session = Self {
            info: unsafe { MPNowPlayingInfoCenter::defaultCenter() },
            artwork: cover
                .and_then(|(library, id)| artwork(&cover_thumbnail(&library, &id, &view.book)?)),
            view: Arc::new(Mutex::new(view.clone())),
            last_position: Cell::new(Instant::now()),
            commands: Vec::new(),
            previous: unsafe { center.previousTrackCommand() },
            next: unsafe { center.nextTrackCommand() },
            _main_thread: main,
        };
        unsafe {
            session.register(center.playCommand(), &sender, |_, _| Some(Action::Play));
            session.register(center.pauseCommand(), &sender, |_, _| Some(Action::Pause));
            session.register(center.togglePlayPauseCommand(), &sender, |_, _| {
                Some(Action::PlayPause)
            });
            session.register(center.stopCommand(), &sender, |_, _| Some(Action::Stop));
            session.register(session.next.clone(), &sender, |view, _| {
                view.next.then_some(Action::Adjacent(true))
            });
            session.register(session.previous.clone(), &sender, |view, _| {
                view.previous.then_some(Action::Adjacent(false))
            });

            let intervals = NSArray::from_retained_slice(&[NSNumber::numberWithDouble(15.0)]);
            let forward = center.skipForwardCommand();
            let backward = center.skipBackwardCommand();
            forward.setPreferredIntervals(&intervals);
            backward.setPreferredIntervals(&intervals);
            session.register(forward.into_super(), &sender, |_, _| {
                Some(Action::Seek(15_000_000))
            });
            session.register(backward.into_super(), &sender, |_, _| {
                Some(Action::Seek(-15_000_000))
            });

            session.register(
                center.changePlaybackPositionCommand().into_super(),
                &sender,
                |view, event| {
                    let event = event.downcast_ref::<MPChangePlaybackPositionCommandEvent>()?;
                    let seconds = event.positionTime();
                    (seconds.is_finite() && seconds >= 0.0).then(|| {
                        Action::SetPosition(
                            track_id(&view.book, view.chapter),
                            (seconds * 1_000_000.0).round() as i64,
                        )
                    })
                },
            );

            let rate = center.changePlaybackRateCommand();
            let rates = crate::playback_speed::PRESETS
                .map(|rate| NSNumber::numberWithDouble(f64::from(rate) / 100.0));
            rate.setSupportedPlaybackRates(&NSArray::from_retained_slice(&rates));
            session.register(rate.into_super(), &sender, |_, event| {
                let event = event.downcast_ref::<MPChangePlaybackRateCommandEvent>()?;
                rate_preset(f64::from(event.playbackRate())).map(Action::SetRate)
            });
        }
        session.update(None, &view, true);
        Some((session, receiver))
    }

    fn register(
        &mut self,
        command: Retained<MPRemoteCommand>,
        sender: &flume::Sender<Command>,
        action: impl Fn(&View, &MPRemoteCommandEvent) -> Option<Action> + Send + Sync + 'static,
    ) {
        let sender = sender.clone();
        let view = self.view.clone();
        let handler = RcBlock::new(move |event: NonNull<MPRemoteCommandEvent>| {
            // MediaPlayer owns the event for the duration of this callback.
            let event = unsafe { event.as_ref() };
            let view = view
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .clone();
            let Some(action) = action(&view, event) else {
                return MPRemoteCommandHandlerStatus::NoSuchContent;
            };
            match sender.try_send(Command {
                book: view.book,
                action,
                applied: None,
            }) {
                Ok(()) => MPRemoteCommandHandlerStatus::Success,
                Err(_) => MPRemoteCommandHandlerStatus::CommandFailed,
            }
        });
        let target = unsafe { command.addTargetWithHandler(&handler) };
        unsafe { command.setEnabled(true) };
        self.commands.push((command, target));
    }

    pub fn publish(&self, next: View, explicit_seek: bool) {
        let previous = {
            let mut view = self.view.lock().unwrap_or_else(|error| error.into_inner());
            std::mem::replace(&mut *view, next.clone())
        };
        let discontinuity = explicit_seek
            || next.position_us < previous.position_us
            || next.position_us.saturating_sub(previous.position_us) > SENTENCE_US;
        self.update(Some(&previous), &next, discontinuity);
    }

    fn update(&self, previous: Option<&View>, view: &View, seeked: bool) {
        if previous.is_none_or(|old| old.previous != view.previous) {
            unsafe { self.previous.setEnabled(view.previous) };
        }
        if previous.is_none_or(|old| old.next != view.next) {
            unsafe { self.next.setEnabled(view.next) };
        }
        let state_changed = previous.is_none_or(|old| old.playback != view.playback);
        let changed = previous.is_none_or(|old| {
            !old.same_track(view) || old.speed != view.speed || old.length_us != view.length_us
        });
        let position_due = previous.is_some_and(|old| old.position_us != view.position_us)
            && self.last_position.get().elapsed() >= Duration::from_secs(5);
        if seeked || state_changed || changed || position_due {
            let info = NSMutableDictionary::<NSString, AnyObject>::new();
            let rate = if view.playback == Playback::Playing {
                f64::from(view.speed) / 100.0
            } else {
                0.0
            };
            // Use typed Foundation values for the keys defined by MediaPlayer.
            unsafe {
                info.insert(MPMediaItemPropertyTitle, &NSString::from_str(view.title()));
                info.insert(
                    MPMediaItemPropertyAlbumTitle,
                    &NSString::from_str(&view.book.title),
                );
                info.insert(
                    MPMediaItemPropertyArtist,
                    &NSString::from_str(&view.book.author),
                );
                info.insert(
                    MPMediaItemPropertyPlaybackDuration,
                    &NSNumber::numberWithDouble(view.length_us as f64 / 1_000_000.0),
                );
                info.insert(
                    MPNowPlayingInfoPropertyElapsedPlaybackTime,
                    &NSNumber::numberWithDouble(view.position_us as f64 / 1_000_000.0),
                );
                info.insert(
                    MPNowPlayingInfoPropertyPlaybackRate,
                    &NSNumber::numberWithDouble(rate),
                );
                if let Some(artwork) = &self.artwork {
                    info.insert(MPMediaItemPropertyArtwork, artwork);
                }
                self.info.setNowPlayingInfo(Some(&info));
            }
            self.last_position.set(Instant::now());
        }
        if state_changed {
            unsafe {
                self.info.setPlaybackState(match view.playback {
                    Playback::Playing => MPNowPlayingPlaybackState::Playing,
                    Playback::Paused => MPNowPlayingPlaybackState::Paused,
                    Playback::Stopped => MPNowPlayingPlaybackState::Stopped,
                })
            };
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        unsafe {
            for (command, target) in &self.commands {
                command.removeTarget(Some(target));
                command.setEnabled(false);
            }
            self.info
                .setPlaybackState(MPNowPlayingPlaybackState::Stopped);
            self.info.setNowPlayingInfo(None);
        }
    }
}

fn artwork(cover: &[u8]) -> Option<Retained<MPMediaItemArtwork>> {
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(cover))?;
    let size = image.size();
    // The copied block keeps the original image alive and gives MediaPlayer a
    // separately sized image for each request.
    let request = RcBlock::new(move |requested: NSSize| {
        if !(0.0 < requested.width
            && requested.width <= size.width
            && 0.0 < requested.height
            && requested.height <= size.height)
            || requested == size
        {
            return NonNull::from(&*image);
        }
        let resized = image.copy();
        resized.setSize(requested);
        // The caller's autorelease pool owns the returned +0 reference.
        NonNull::new(Retained::autorelease_ptr(resized)).expect("retained NSImage is non-null")
    });
    Some(unsafe {
        MPMediaItemArtwork::initWithBoundsSize_requestHandler(
            MPMediaItemArtwork::alloc(),
            size,
            &request,
        )
    })
}
