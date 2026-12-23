package dev.gpui.mobile;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.content.pm.ServiceInfo;
import android.content.Context;
import android.content.Intent;
import android.content.BroadcastReceiver;
import android.content.IntentFilter;
import android.media.AudioManager;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import androidx.annotation.Nullable;
import androidx.media3.common.C;
import androidx.media3.common.MediaItem;
import androidx.media3.common.MediaMetadata;
import androidx.media3.common.Player;
import androidx.media3.common.PlaybackParameters;
import androidx.media3.common.SimpleBasePlayer;
import androidx.media3.common.util.UnstableApi;
import androidx.media3.session.MediaSession;
import androidx.media3.session.MediaSessionService;
import androidx.media3.session.DefaultMediaNotificationProvider;
import com.google.common.collect.ImmutableList;
import com.google.common.util.concurrent.Futures;
import com.google.common.util.concurrent.ListenableFuture;
import java.util.HashSet;
import java.util.Set;

/** Owns the synthesis worker and media session beyond the reader Activity. */
@UnstableApi
public final class NarratorPlaybackService extends MediaSessionService {
    static { System.loadLibrary("narrator_android"); }
    private static final String ACTION_START = "app.narrator.reader.START_SPEECH";
    private static final String EXTRA_JOB = "job";
    private static final String EXTRA_CHAPTER = "chapter";
    private static final String EXTRA_BOOK = "book";
    private static final String EXTRA_AUTHOR = "author";
    private static final String EXTRA_START_PAUSED = "start_paused";
    private static volatile NarratorPlaybackService instance;
    // Activity lifecycle and service callbacks are serialized on the main thread.
    private static boolean readerVisible;
    /** The reader is going away for good. */
    static void end(Context context) {
        context.stopService(new Intent(context, NarratorPlaybackService.class));
        context.getSystemService(NotificationManager.class).cancel(DefaultMediaNotificationProvider.DEFAULT_NOTIFICATION_ID);
    }
    /** Publish speed changes made by the reader on Media3's application thread. */
    static void playbackSpeedChanged() {
        NarratorPlaybackService service = instance;
        if (service != null) service.main.post(() -> {
            if (instance == service && service.player != null) service.player.speedChanged();
        });
    }
    // Sequence only UI-posted commands. Audio-focus changes still flow from
    // the actual output state, independently of this acknowledgement.
    private static final PlaybackCommandAcks playbackCommandAcks = new PlaybackCommandAcks();
    // At most one active decode and one latest pending decode, even during rapid seeks.
    private static final java.util.concurrent.ThreadPoolExecutor artworkWorker =
        new java.util.concurrent.ThreadPoolExecutor(1, 1, 0L, java.util.concurrent.TimeUnit.MILLISECONDS,
            new java.util.concurrent.ArrayBlockingQueue<>(1), task -> {
                Thread thread = new Thread(task, "narrator-media-artwork");
                thread.setDaemon(true);
                return thread;
            }, new java.util.concurrent.ThreadPoolExecutor.DiscardOldestPolicy());
    private static final SleepPauseGate sleepPauseGate = new SleepPauseGate();
    private final Handler main = new Handler(Looper.getMainLooper());
    private MediaSession session;
    private SpeechPlayer player;
    private final PlaybackJobGate jobs = new PlaybackJobGate();
    private final PendingResume pendingResume = new PendingResume();
    private long lastAcceptedJob;
    /** The job that another app's sound interrupted, to go on when that ends. */
    private long focusJob;
    private final VisibilityPlaybackGate visibilityPlayback = new VisibilityPlaybackGate();
    // Mutated on the service main thread, including delayed worker callbacks.
    private final Set<Long> ownedJobs = new HashSet<>();
    private android.os.PowerManager.WakeLock wakeLock;
    private final BroadcastReceiver becomingNoisy = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) {
            // The receiver runs on the service main thread. Apply the pause in
            // this callback so a delayed post cannot pause a replacement job.
            if (AudioManager.ACTION_AUDIO_BECOMING_NOISY.equals(intent.getAction()) && player!=null) { focusJob=0; player.pauseForFocus(); }
        }
    };
    private void acquireWakeLock() {
        if(wakeLock==null) {android.os.PowerManager power=(android.os.PowerManager)getSystemService(Context.POWER_SERVICE);wakeLock=power.newWakeLock(android.os.PowerManager.PARTIAL_WAKE_LOCK,"Narrator:Playback");}
        if(!wakeLock.isHeld())wakeLock.acquire();
    }
    private void releaseWakeLock() {if(wakeLock!=null && wakeLock.isHeld())wakeLock.release();}

    private static native void nativeRun(long id);
    private static native void nativeCancel();
    private static native void nativeCancelJob(long id);
    private static native boolean nativeClaim(long id);
    private static native void nativeNavigate(long id, int command);
    private static native void nativeInvalidateNavigation();

    /** Called while the Activity is visible; Android may reject background starts. */
    public static boolean begin(Activity activity, long id, String chapter, String book, String author, boolean startPaused) {
        try {
            Intent intent = new Intent(activity, NarratorPlaybackService.class).setAction(ACTION_START)
                    .putExtra(EXTRA_JOB, id).putExtra(EXTRA_CHAPTER, chapter)
                    .putExtra(EXTRA_BOOK, book).putExtra(EXTRA_AUTHOR, author).putExtra(EXTRA_START_PAUSED, startPaused);
            activity.startForegroundService(intent);
            return true;
        } catch (RuntimeException error) {
            android.util.Log.e("Narrator", "Could not start playback service", error);
            return false;
        }
    }

    @Override public void onCreate() {
        super.onCreate();
        instance=this;
        PlaybackState.active=true;
        IntentFilter noisyFilter=new IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY);
        if(Build.VERSION.SDK_INT>=33) registerReceiver(becomingNoisy,noisyFilter,Context.RECEIVER_EXPORTED);
        else registerReceiver(becomingNoisy,noisyFilter);
        NarratorAudio.attachService(this);
        player=new SpeechPlayer(this);
        MediaSession.Builder builder=new MediaSession.Builder(this,player);
        Intent reader=getPackageManager().getLaunchIntentForPackage(getPackageName());
        if(reader!=null) builder.setSessionActivity(PendingIntent.getActivity(this,0,reader,PendingIntent.FLAG_IMMUTABLE|PendingIntent.FLAG_UPDATE_CURRENT));
        session=builder.build();
        DefaultMediaNotificationProvider notifications=new DefaultMediaNotificationProvider(this);
        notifications.setSmallIcon(app.narrator.reader.R.drawable.ic_notification);
        setMediaNotificationProvider(notifications);
        addSession(session);
    }

    /** Promote a newly started service before claiming a job or loading audio.
     * Media3 replaces this notification with its media controls once the player
     * state is published. A job that is playing keeps its media notification; a
     * paused one may have lost its foreground state, which Android requires here.
     */
    private void promoteStartingPlayback() {
        String channel = DefaultMediaNotificationProvider.DEFAULT_CHANNEL_ID;
        NotificationManager manager = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        manager.createNotificationChannel(new NotificationChannel(channel, "Playback", NotificationManager.IMPORTANCE_LOW));
        Notification notification = new Notification.Builder(this, channel)
                .setSmallIcon(app.narrator.reader.R.drawable.ic_notification)
                .setContentTitle("Narrator")
                .setContentText("Preparing playback…")
                .setCategory(Notification.CATEGORY_TRANSPORT)
                .setOngoing(true)
                .build();
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(DefaultMediaNotificationProvider.DEFAULT_NOTIFICATION_ID, notification,
                    ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK);
        } else {
            startForeground(DefaultMediaNotificationProvider.DEFAULT_NOTIFICATION_ID, notification);
        }
    }

    @Override public int onStartCommand(@Nullable Intent intent, int flags, int startId) {
        if (intent != null && ACTION_START.equals(intent.getAction())
                && (jobs.current() == 0 || !player.playing)) {
            try {
                promoteStartingPlayback();
            } catch (RuntimeException error) {
                android.util.Log.e("Narrator", "Could not promote playback service", error);
                stopSelfResult(startId);
                return START_NOT_STICKY;
            }
        }
        int result=super.onStartCommand(intent,flags,startId);
        jobs.observeStart(startId);
        if (intent != null && ACTION_START.equals(intent.getAction())) {
            long job=intent.getLongExtra(EXTRA_JOB,0);
            // Start intents can arrive after their Rust caller has cancelled.
            // A stale intent must not replace a newer, still-running session.
            if (jobs.accept(job, job != 0 && nativeClaim(job))) {
                pendingResume.cancel();
                focusJob = 0;
                ownedJobs.add(job);
                lastAcceptedJob = job;
                NarratorAudio.newSession(job);
                boolean startPaused = intent.getBooleanExtra(EXTRA_START_PAUSED, false);
                if (!startPaused) acquireWakeLock();
                player.begin(intent.getStringExtra(EXTRA_CHAPTER), intent.getStringExtra(EXTRA_BOOK),
                        intent.getStringExtra(EXTRA_AUTHOR), startPaused);
                if (startPaused) visibilityPlayback.playbackChanged();
                else applyVisibilityAction(visibilityPlayback.sessionStarted(readerVisible,
                        ReaderPreferences.backgroundPlayback(this), job));
                new Thread(() -> {
                    try {nativeRun(job);} finally {
                        main.post(() -> { ownedJobs.remove(job); if(instance!=this)return; int stopId=jobs.complete(job); if(stopId!=0) {visibilityPlayback.sessionCompleted(job);player.complete();releaseWakeLock();stopSelfResult(stopId);} });
                    }
                },"narrator-synthesis-"+job).start();
            } else {
                int stopId=jobs.stopIfIdle();
                if(stopId!=0) stopSelfResult(stopId);
            }
        }
        return result;
    }
    @Nullable @Override public MediaSession onGetSession(MediaSession.ControllerInfo info) { return session; }
    @Override public void onTrimMemory(int level) {
        super.onTrimMemory(level);
        NarratorAudio.requestCacheTrim(level);
    }
    @Override public void onLowMemory() {
        super.onLowMemory();
        NarratorAudio.requestCacheTrim(android.content.ComponentCallbacks2.TRIM_MEMORY_COMPLETE);
    }
    @Override public void onDestroy() {
        boolean current = instance == this;
        if(current) { instance=null; PlaybackState.active=false; }
        if(current && !readerVisible) AppUpdate.appHidden(this);
        unregisterReceiver(becomingNoisy);
        for (long job : ownedJobs) nativeCancelJob(job);
        ownedJobs.clear();
        if(current) NarratorAudio.interrupt();
        releaseWakeLock();
        if(session!=null)session.release();
        if(player!=null)player.release();
        if(current) NarratorAudio.detachService(this);
        super.onDestroy();
    }
    /** Called on the main thread for the first started or last stopped reader Activity. */
    static void readerVisibilityChanged(Context context, boolean visible) {
        readerVisible = visible;
        NarratorPlaybackService service = instance;
        if (service != null) service.applyVisibilityAction(service.visibilityPlayback.visibilityChanged(
                visible, ReaderPreferences.backgroundPlayback(context), service.jobs.current(), service.player.playing));
    }

    private void applyVisibilityAction(VisibilityPlaybackGate.Action action) {
        if (action == VisibilityPlaybackGate.Action.PAUSE) player.pauseForVisibility();
        else if (action == VisibilityPlaybackGate.Action.RESUME) {
            boolean resumed = player.resumeForVisibility();
            // A replacement worker can still be waiting for the previous
            // worker to release PLAYBACK and clear its interruption flag.
            if (resumed || !NarratorAudio.isInterrupted()) visibilityPlayback.resumeFinished();
        }
    }

    /** Retry an automatic resume only for the worker that just prepared output. */
    static void outputPrepared(long job) {
        NarratorPlaybackService service = instance;
        if (service != null) service.main.post(() -> {
            if (instance == service && service.jobs.isCurrent(job)) {
                if (service.pendingResume.take(job)) {
                    if (readerVisible || ReaderPreferences.backgroundPlayback(service)) service.player.resumeAfterPreparation();
                    else service.player.pauseForVisibility();
                }
                if (!readerVisible) return;
                service.applyVisibilityAction(service.visibilityPlayback.visibilityChanged(
                        readerVisible, ReaderPreferences.backgroundPlayback(service), job, service.player.playing));
            }
        });
    }

    /** The reader shows the requested playing state while audio is preparing. */
    static boolean resumePendingForCurrentJob() {
        NarratorPlaybackService service = instance;
        return service != null && service.pendingResume.isFor(service.jobs.current());
    }

    /** Read active playback time only for the service's still-current job. */
    public static long activeMillisForJob(long job) {
        NarratorPlaybackService service = instance;
        if (service == null) return -1;
        return NarratorAudio.activeMillisForJob(job, service.jobs::current, () -> instance == service);
    }

    /** Update only the still-current job, using the chapter actually presented. */
    public static boolean updateChapter(long job, String chapter) {
        NarratorPlaybackService service = instance;
        if (service == null || job == 0) return false;
        return service.main.post(() -> {
            if (instance == service) service.jobs.runIfCurrent(job, () -> service.player.setChapter(chapter));
        });
    }

    /** Decode a bounded thumbnail without delaying synthesis or UI rendering. */
    public static void scheduleArtwork(long job, String dataUrl) {
        NarratorPlaybackService service = instance;
        if (service == null || job == 0 || dataUrl == null || dataUrl.length() > MediaArtwork.MAX_DATA_URL_CHARS) return;
        artworkWorker.execute(() -> {
            if (instance != service || !service.jobs.isCurrent(job)) return;
            byte[] image = MediaArtwork.thumbnail(dataUrl);
            if (image == null) return;
            service.main.post(() -> {
                if (instance == service) service.jobs.runIfCurrent(job, () -> service.player.setArtwork(image));
            });
        });
    }

    /** Route in-app controls through the same player as notification controls. */
    public static long requestPlayback(long job, boolean play) {
        NarratorPlaybackService service=instance;
        if(service==null || !service.jobs.isCurrent(job))return 0;
        return playbackCommandAcks.post(service.main::post, () -> {
            if(instance==service) service.jobs.runIfCurrent(job, () -> {
                if(play)service.player.play();else service.player.pause();
            });
        });
    }
    /** Acknowledges processing, including rejected focus and stale jobs. */
    public static long appliedPlaybackCommand() { return playbackCommandAcks.applied(); }
    /** A timer belonging to an old worker must not pause a replacement job. */
    public static void setSleepRevision(long revision) { sleepPauseGate.setRevision(revision); }
    public static boolean requestPauseForJob(long job, long revision) {
        NarratorPlaybackService service=instance;
        if(service==null)return false;
        return service.main.post(() -> {
            sleepPauseGate.runIfCurrent(revision, () -> {
                if(instance==service && service.jobs.isCurrent(job)) service.player.pause();
            });
        });
    }
    /** Focus loss is delivered on the main thread and updates the session. */
    static void focusLost(long generation, boolean forGood) {
        NarratorPlaybackService service=instance;
        FocusLossGate.Ticket ticket = NarratorAudio.captureFocusLoss(generation);
        if(service!=null && ticket!=null)service.main.post(() -> NarratorAudio.runIfFocusCurrent(ticket, () -> {
            if(instance!=service) return;
            boolean interrupted = service.player.playing && !forGood;
            service.player.pauseForFocus();
            if(interrupted) service.focusJob = service.jobs.current(); else if(forGood) service.focusJob = 0;
        }));
    }
    /** A call or a spoken direction has ended. Anything the listener did meanwhile takes precedence. */
    static void focusGained(long generation) {
        NarratorPlaybackService service=instance;
        if(service==null || NarratorAudio.captureFocusLoss(generation)==null) return;
        service.main.post(() -> {
            long job = service.focusJob;
            service.focusJob = 0;
            if(instance==service && job!=0 && service.jobs.isCurrent(job)
                    && (readerVisible || ReaderPreferences.backgroundPlayback(service))) service.player.resumeForVisibility();
        });
    }

    private static final class SpeechPlayer extends SimpleBasePlayer {
        private final Context context;
        private boolean ready=false;
        private boolean playing=false;
        private MediaPositionSupplier position;
        private String bookTitle = "Narrator";
        private MediaMetadata metadata = MediaMetadata.EMPTY;
        private static final Object ITEM = new Object();
        SpeechPlayer(Context context){super(Looper.getMainLooper());this.context=context.getApplicationContext();}
        private static String label(String value, String fallback) {
            return value == null || value.trim().isEmpty() ? fallback : value.trim();
        }
        void begin(String chapter, String book, String author, boolean startPaused){
            bookTitle=label(book, "Narrator");
            metadata=new MediaMetadata.Builder().setTitle(label(chapter, bookTitle))
                .setArtist(author == null || author.trim().isEmpty() ? bookTitle : bookTitle + " · " + author.trim())
                .setAlbumTitle(bookTitle).build();
            position=new MediaPositionSupplier(NarratorAudio.currentTrackIdentity(), NarratorAudio::currentTrackIdentity, NarratorAudio::positionMillis);
            ready=true;playing=!startPaused;
            if (startPaused) NarratorAudio.pauseOutput();
            invalidateState();
        }
        void setChapter(String chapter){metadata=metadata.buildUpon().setTitle(label(chapter, bookTitle)).build();invalidateState();}
        void speedChanged(){invalidateState();}
        void setArtwork(byte[] image){metadata=metadata.buildUpon().setArtworkData(image, MediaMetadata.PICTURE_TYPE_FRONT_COVER).build();invalidateState();}
        void complete(){NarratorPlaybackService service=instance;if(service!=null)service.pendingResume.cancel();ready=false;playing=false;invalidateState();}
        void pauseForVisibility(){if(playing){playing=false;NarratorAudio.pauseOutput();NarratorPlaybackService service=instance;if(service!=null){service.pendingResume.cancel();service.releaseWakeLock();}invalidateState();}}
        void resumeAfterPreparation(){
            if(!ready || !playing)return;
            playing=NarratorAudio.resumeOutput();
            NarratorPlaybackService service=instance;
            if(service!=null){if(playing)service.acquireWakeLock();else service.releaseWakeLock();}
            invalidateState();
        }
        boolean resumeForVisibility(){if(ready && !playing){playing=NarratorAudio.resumeOutput();NarratorPlaybackService service=instance;if(playing && service!=null)service.acquireWakeLock();invalidateState();}return playing;}
        void pauseForFocus(){NarratorPlaybackService service=instance;if(service!=null)service.visibilityPlayback.playbackChanged();pauseForVisibility();}
        @Override protected State getState(){
            Player.Commands commands=new Player.Commands.Builder().add(Player.COMMAND_PLAY_PAUSE).add(Player.COMMAND_STOP)
                .add(Player.COMMAND_GET_CURRENT_MEDIA_ITEM).add(Player.COMMAND_GET_METADATA).add(Player.COMMAND_GET_TIMELINE)
                .add(Player.COMMAND_SEEK_TO_PREVIOUS).add(Player.COMMAND_SEEK_TO_NEXT)
                .add(Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM).add(Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM)
                .add(Player.COMMAND_SEEK_BACK).add(Player.COMMAND_SEEK_FORWARD).build();
            State.Builder state=new State.Builder().setAvailableCommands(commands)
                .setSeekBackIncrementMs(15000).setSeekForwardIncrementMs(15000)
                .setPlaybackParameters(new PlaybackParameters(NarratorAudio.configuredPlaybackSpeed(context) / 100f))
                .setPlayWhenReady(playing,Player.PLAY_WHEN_READY_CHANGE_REASON_USER_REQUEST)
                .setPlaybackState(ready?Player.STATE_READY:Player.STATE_IDLE);
            if(ready){
                MediaItem item=new MediaItem.Builder().setMediaId("narrator-current")
                    .setMediaMetadata(metadata).build();
                state.setPlaylist(ImmutableList.of(new MediaItemData.Builder(ITEM).setMediaItem(item).setDurationUs(C.TIME_UNSET).build()));
                // The scalar overload extrapolates against wall time while
                // playing, including model load and output underruns. Read
                // the cached confirmed AudioTrack position on each request.
                state.setCurrentMediaItemIndex(0).setContentPositionMs(position::get);
            }
            return state.build();
        }
        @Override protected ListenableFuture<?> handleSeek(int mediaItemIndex, long positionMs, int seekCommand) {
            int command;
            switch (seekCommand) {
                case Player.COMMAND_SEEK_TO_PREVIOUS:
                case Player.COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM: command=1; break;
                case Player.COMMAND_SEEK_TO_NEXT:
                case Player.COMMAND_SEEK_TO_NEXT_MEDIA_ITEM: command=2; break;
                case Player.COMMAND_SEEK_BACK: command=3; break;
                case Player.COMMAND_SEEK_FORWARD: command=4; break;
                default: return Futures.immediateVoidFuture();
            }
            NarratorPlaybackService service=instance;
            if (service!=null) {
                service.pendingResume.cancel();
                service.focusJob=0;
                service.visibilityPlayback.playbackChanged();
                long job=service.jobs.current();
                nativeNavigate(job != 0 ? job : service.lastAcceptedJob, command);
            }
            return Futures.immediateVoidFuture();
        }
        @Override protected ListenableFuture<?> handleSetPlayWhenReady(boolean requested){
            nativeInvalidateNavigation();
            NarratorPlaybackService service=instance;
            // An explicit Pause also supersedes an automatic visibility pause.
            if(service!=null) { service.visibilityPlayback.playbackChanged(); service.focusJob=0; }
            if(requested){
                if(service!=null && NarratorAudio.isInterrupted() && service.jobs.current()!=0){
                    service.pendingResume.arm(service.jobs.current());
                    playing=true;
                    service.acquireWakeLock();
                } else {playing=NarratorAudio.resumeOutput();if(playing && service!=null)service.acquireWakeLock();}
            }
            else {playing=false;NarratorAudio.pauseOutput();if(service!=null){service.pendingResume.cancel();service.releaseWakeLock();}}
            return Futures.immediateVoidFuture();
        }
        @Override protected ListenableFuture<?> handleStop(){
            nativeInvalidateNavigation();
            NarratorPlaybackService current=instance;if(current!=null){current.visibilityPlayback.playbackChanged();current.focusJob=0;}
            nativeCancel();NarratorAudio.interrupt();NarratorPlaybackService service=instance;if(service!=null){service.pendingResume.cancel();service.releaseWakeLock();}ready=false;playing=false;
            return Futures.immediateVoidFuture();
        }
    }
}
