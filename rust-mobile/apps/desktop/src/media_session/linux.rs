//! Linux desktop media controls over MPRIS.
use super::{track_id, Action, Command, Playback, View, SENTENCE_US};
use std::{
    collections::HashMap,
    sync::{atomic::{AtomicBool, AtomicU64, Ordering}, Arc, Mutex},
};
use reader_epub::Book;
use reader_library::Library;
use zbus::{
    fdo::{Error, Properties, Result},
    object_server::SignalEmitter,
    zvariant::{OwnedObjectPath, OwnedValue, Value},
};

const PATH: &str = "/org/mpris/MediaPlayer2";
const PLAYER: &str = "org.mpris.MediaPlayer2.Player";

impl Playback {
    fn label(self) -> &'static str {
        match self {
            Self::Stopped => "Stopped",
            Self::Paused => "Paused",
            Self::Playing => "Playing",
        }
    }
}

impl View {
    fn same_properties(&self, other: &Self) -> bool {
        self.same_track(other) && self.length_us == other.length_us
            && self.playback == other.playback && self.speed == other.speed
            && self.volume == other.volume && self.previous == other.previous && self.next == other.next
    }

    fn metadata(&self, artwork: Option<&str>) -> HashMap<&'static str, OwnedValue> {
        let mut metadata = HashMap::from([
            ("mpris:trackid", Value::from(OwnedObjectPath::try_from(track_id(&self.book, self.chapter))
                .expect("hashed book and chapter form a D-Bus path"))),
            ("mpris:length", Value::from(self.length_us)),
            ("xesam:title", Value::from(self.title())),
            ("xesam:album", Value::from(self.book.title.as_str())),
            ("xesam:artist", Value::from(vec![self.book.author.as_str()])),
        ]);
        if let Some(artwork) = artwork { metadata.insert("mpris:artUrl", Value::from(artwork)); }
        metadata.into_iter().map(|(key, value)| {
            (key, value.try_to_owned().expect("metadata contains only transferable values"))
        }).collect()
    }
}

pub struct Session {
    view: Arc<Mutex<View>>,
    wake: flume::Sender<()>,
    seeked: Arc<AtomicBool>,
}

impl Session {
    pub fn new(view: View) -> (Self, Service, flume::Receiver<Command>) {
        let (commands, receiver) = flume::bounded(16);
        let (wake, changes) = flume::bounded(1);
        let view = Arc::new(Mutex::new(view));
        let seeked = Arc::new(AtomicBool::new(false));
        let service = Service { player: Player { view: view.clone(), commands, artwork: None }, changes, seeked: seeked.clone() };
        (Self { view, wake, seeked }, service, receiver)
    }

    pub fn publish(&self, next: View, explicit_seek: bool) {
        let mut view = self.view.lock().unwrap_or_else(|error| error.into_inner());
        let changed = !view.same_properties(&next);
        let discontinuity = view.same_track(&next) && (explicit_seek || next.position_us < view.position_us
            || next.position_us.saturating_sub(view.position_us) > SENTENCE_US);
        if discontinuity { self.seeked.store(true, Ordering::Release); }
        *view = next;
        drop(view);
        if changed || discontinuity { let _ = self.wake.try_send(()); }
    }
}

pub struct Service {
    player: Player,
    changes: flume::Receiver<()>,
    seeked: Arc<AtomicBool>,
}

impl Service {
    pub async fn run(mut self, cover: Option<(Arc<Library>, String)>) -> zbus::Result<()> {
        static NEXT_INSTANCE: AtomicU64 = AtomicU64::new(0);
        let instance = NEXT_INSTANCE.fetch_add(1, Ordering::Relaxed);
        let view = self.player.view.clone();
        let mut previous = view.lock().unwrap_or_else(|error| error.into_inner()).clone();
        let artwork = cover.and_then(|(library, id)| cover_uri(&library, &id, &previous.book));
        self.player.artwork = artwork.clone();
        let connection = zbus::connection::Builder::session()?
            .name(format!("org.mpris.MediaPlayer2.narrator.instance{}_{instance}", std::process::id()))?
            .serve_at(PATH, MediaPlayer)?
            .serve_at(PATH, self.player)?
            .build().await?;
        let emitter = SignalEmitter::new(&connection, PATH)?;
        while self.changes.recv_async().await.is_ok() {
            let (next, seeked) = {
                let view = view.lock().unwrap_or_else(|error| error.into_inner());
                (view.clone(), self.seeked.swap(false, Ordering::AcqRel))
            };
            let mut properties = HashMap::new();
            if previous.playback != next.playback { properties.insert("PlaybackStatus", Value::from(next.playback.label())); }
            if previous.speed != next.speed { properties.insert("Rate", Value::from(f64::from(next.speed) / 100.0)); }
            if previous.volume != next.volume { properties.insert("Volume", Value::from(f64::from(next.volume) / 100.0)); }
            if previous.previous != next.previous { properties.insert("CanGoPrevious", Value::from(next.previous)); }
            if previous.next != next.next { properties.insert("CanGoNext", Value::from(next.next)); }
            if !previous.same_track(&next) || previous.length_us != next.length_us {
                properties.insert("Metadata", Value::from(next.metadata(artwork.as_deref())));
            }
            if !properties.is_empty() {
                Properties::properties_changed(&emitter, PLAYER.try_into()?, properties, Default::default()).await?;
            }
            if seeked && previous.same_track(&next) { Player::seeked(&emitter, next.position_us).await?; }
            previous = next;
        }
        connection.close().await
    }
}

fn cover_uri(library: &Library, id: &str, book: &Book) -> Option<String> {
    super::cover_thumbnail(library, id, book)?;
    let path = crate::data_dir()?.join("covers").join(format!("{id}.jpg")).canonicalize().ok()?;
    url::Url::from_file_path(path).ok().map(Into::into)
}

struct MediaPlayer;

#[zbus::interface(name = "org.mpris.MediaPlayer2")]
impl MediaPlayer {
    fn raise(&self) {}
    fn quit(&self) {}

    #[zbus(property(emits_changed_signal = "const"))]
    fn can_quit(&self) -> bool { false }
    #[zbus(property(emits_changed_signal = "const"))]
    fn can_raise(&self) -> bool { false }
    #[zbus(property(emits_changed_signal = "const"))]
    fn has_track_list(&self) -> bool { false }
    #[zbus(property(emits_changed_signal = "const"))]
    fn identity(&self) -> &str { "Narrator" }
    #[zbus(property(emits_changed_signal = "const"))]
    fn supported_uri_schemes(&self) -> Vec<&str> { Vec::new() }
    #[zbus(property(emits_changed_signal = "const"))]
    fn supported_mime_types(&self) -> Vec<&str> { Vec::new() }
}

struct Player {
    view: Arc<Mutex<View>>,
    commands: flume::Sender<Command>,
    artwork: Option<String>,
}

impl Player {
    fn read(&self) -> std::sync::MutexGuard<'_, View> {
        self.view.lock().unwrap_or_else(|error| error.into_inner())
    }

    fn send(&self, action: Action) -> Result<()> {
        self.enqueue(action, None)
    }

    async fn send_property(&self, action: Action) -> Result<()> {
        let (applied, reply) = flume::bounded(1);
        self.enqueue(action, Some(applied))?;
        if reply.recv_async().await == Ok(true) { return Ok(()); }
        Err(Error::Failed("The reader closed before applying the media property".into()))
    }

    fn enqueue(&self, action: Action, applied: Option<flume::Sender<bool>>) -> Result<()> {
        let command = Command { book: self.read().book.clone(), action, applied };
        self.commands.try_send(command).map_err(|error| match error {
            flume::TrySendError::Full(_) => Error::LimitsExceeded("Narrator media controls are busy".into()),
            flume::TrySendError::Disconnected(_) => Error::Failed("Narrator media controls are closed".into()),
        })
    }
}

#[zbus::interface(name = "org.mpris.MediaPlayer2.Player")]
impl Player {
    fn play(&self) -> Result<()> { self.send(Action::Play) }
    fn pause(&self) -> Result<()> { self.send(Action::Pause) }
    fn play_pause(&self) -> Result<()> { self.send(Action::PlayPause) }
    fn stop(&self) -> Result<()> { self.send(Action::Stop) }
    fn next(&self) -> Result<()> { self.send(Action::Adjacent(true)) }
    fn previous(&self) -> Result<()> { self.send(Action::Adjacent(false)) }
    fn seek(&self, offset: i64) -> Result<()> { self.send(Action::Seek(offset)) }
    fn set_position(&self, track_id: OwnedObjectPath, position: i64) -> Result<()> {
        self.send(Action::SetPosition(track_id.as_str().to_owned(), position))
    }
    fn open_uri(&self, _uri: &str) -> Result<()> {
        Err(Error::NotSupported("Open EPUB files from the Narrator library".into()))
    }
    #[zbus(signal)]
    async fn seeked(emitter: &SignalEmitter<'_>, position: i64) -> zbus::Result<()>;

    #[zbus(property)]
    fn playback_status(&self) -> &str { self.read().playback.label() }
    #[zbus(property)]
    fn metadata(&self) -> HashMap<&'static str, OwnedValue> {
        let view = self.read().clone();
        view.metadata(self.artwork.as_deref())
    }
    #[zbus(property(emits_changed_signal = "false"))]
    fn position(&self) -> i64 { self.read().position_us }
    #[zbus(property)]
    fn rate(&self) -> f64 { f64::from(self.read().speed) / 100.0 }
    #[zbus(property)]
    async fn set_rate(&self, rate: f64) -> Result<()> {
        let speed = super::rate_preset(rate)
            .ok_or_else(|| Error::InvalidArgs("Rate must be between 0.5 and 2".into()))?;
        self.send_property(Action::SetRate(speed)).await
    }
    #[zbus(property)]
    fn volume(&self) -> f64 { f64::from(self.read().volume) / 100.0 }
    #[zbus(property)]
    async fn set_volume(&self, volume: f64) -> Result<()> {
        if !volume.is_finite() { return Err(Error::InvalidArgs("Volume must be finite".into())); }
        self.send_property(Action::SetVolume((volume.clamp(0.0, 1.0) * 100.0).round() as u32)).await
    }
    #[zbus(property(emits_changed_signal = "const"))]
    fn minimum_rate(&self) -> f64 { 0.5 }
    #[zbus(property(emits_changed_signal = "const"))]
    fn maximum_rate(&self) -> f64 { 2.0 }
    #[zbus(property)]
    fn can_go_next(&self) -> bool { self.read().next }
    #[zbus(property)]
    fn can_go_previous(&self) -> bool { self.read().previous }
    #[zbus(property(emits_changed_signal = "const"))]
    fn can_play(&self) -> bool { true }
    #[zbus(property(emits_changed_signal = "const"))]
    fn can_pause(&self) -> bool { true }
    #[zbus(property(emits_changed_signal = "const"))]
    fn can_seek(&self) -> bool { true }
    #[zbus(property(emits_changed_signal = "const"))]
    fn can_control(&self) -> bool { true }
}
