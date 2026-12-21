package dev.gpui.mobile;

import java.io.IOException;
import java.util.concurrent.CountDownLatch;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

/** Host test for cancellation before dispatch and between download stages. */
public final class ModelInstallSessionTest {
    public static void main(String[] args) throws Exception {
        ModelInstallSession session = new ModelInstallSession();
        AtomicInteger stages = new AtomicInteger();
        if (!session.begin() || session.begin()) throw new AssertionError("reservation");
        session.cancel();
        String cancelled = session.run(token -> stages.incrementAndGet());
        if (!"Model installation cancelled".equals(cancelled) || stages.get() != 0)
            throw new AssertionError("early cancellation was lost");
        if (!session.begin()) throw new AssertionError("reservation not released");
        CountDownLatch firstFinished = new CountDownLatch(1), proceed = new CountDownLatch(1);
        AtomicReference<String> result = new AtomicReference<>();
        Thread worker = new Thread(() -> result.set(session.run(token -> {
            stages.incrementAndGet();
            firstFinished.countDown();
            proceed.await();
            if (token.get()) throw new IOException("Model installation cancelled");
            stages.incrementAndGet();
        })));
        worker.start();
        firstFinished.await();
        session.cancel();
        proceed.countDown();
        worker.join();
        if (!"Model installation cancelled".equals(result.get()) || stages.get() != 1)
            throw new AssertionError("between-stage cancellation was lost");
        if (!session.begin()) throw new AssertionError("cancelled reservation retained");
        if (session.run(token -> stages.incrementAndGet()) != null || stages.get() != 2)
            throw new AssertionError("subsequent installation failed");
        if (!session.begin()) throw new AssertionError("completed reservation retained");
        session.abandon();
        if (!session.begin()) throw new AssertionError("abandoned reservation retained");
        session.abandon();
    }
}
