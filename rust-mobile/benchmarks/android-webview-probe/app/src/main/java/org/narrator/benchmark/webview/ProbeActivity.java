package org.narrator.benchmark.webview;

import android.app.Activity;
import android.os.Bundle;
import android.webkit.WebView;
import android.webkit.WebViewClient;

/** Disposable debug probe, not a production reader or a Chrome replacement. */
public final class ProbeActivity extends Activity {
    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        WebView.setWebContentsDebuggingEnabled(true);
        WebView view = new WebView(this);
        // Keep app redirects inside the isolated probe instead of launching
        // the system browser (which may be at its first-run screen).
        view.setWebViewClient(new WebViewClient());
        view.getSettings().setJavaScriptEnabled(true);
        view.getSettings().setDomStorageEnabled(true);
        setContentView(view);
        view.loadUrl("http://127.0.0.1:3417/");
    }
}
